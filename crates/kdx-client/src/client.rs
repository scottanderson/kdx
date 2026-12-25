//! A logged-in session with typed requests.

use std::collections::VecDeque;

use anyhow::{bail, Context, Result};
use kdx_proto::msg::admin::{Account, AccountClass, AccountListEntry};
use kdx_proto::msg::chat::{ChatId, ChatListEntry, ChatText, ChatWindowInfo, JoinChat};
use kdx_proto::msg::file::FileListEntry;
use kdx_proto::msg::news::{
    NewsMessage, NewsMessageId, NewsMessages, NewsgroupEntry, NewsgroupId, PostNewsMessage,
};
use kdx_proto::msg::transfer::{DownloadFile, DownloadInfo, FileStrings, UploadFile, UploadReply};
use kdx_proto::msg::user::UserId;
use kdx_proto::msg::user_info::GetUserInfo;
use kdx_proto::msg::{FilePath, Payload, PrivateMessage, ServerInfo, Status, UserInfo, UserRecord};
use kdx_proto::session::{Header, MessageType};
use kdx_proto::{AccountKey, ChallengeTable, ErrorCode};
use tokio::io::{AsyncRead, AsyncSeek, AsyncSeekExt, AsyncWrite};
use tokio::net::{TcpStream, ToSocketAddrs};

use crate::{open_tcp, Connection, Login, Responses};

/// A request the server refused with 1 Status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("server refused {request}: error {code}")]
pub struct ServerError {
    /// The refused request's type.
    pub request: MessageType,
    /// Why the server refused it.
    pub code: ErrorCode,
}

/// A message that no request waits for: one the server sent on its own, such as
/// 208 Receive Chat Text, or a late error.
pub type Event = (Header, Vec<u8>);

/// A logged-in user session, over TCP unless it was given another stream.
///
/// # Cancel safety
///
/// A request can be dropped before it finishes, for example by
/// [`tokio::time::timeout`], and the client stays usable. The server may still
/// carry the request out. Its reply is dropped when it arrives, except for a
/// 1 Status error, which becomes an event. [`Self::next_event`] loses nothing
/// when it is dropped.
///
/// [`Client::download`] and [`Client::upload`] use a connection of their own,
/// and so do their `_over` forms. Dropping one closes that connection and cuts
/// the transfer short, but does not affect the client.
#[derive(Debug)]
pub struct Client<S = TcpStream> {
    conn: Connection<S>,
    responses: Responses,
    events: VecDeque<Event>,
    /// The 105 Server Info received at login.
    pub info: ServerInfo,
    /// The 101 User List received at login.
    pub users: Vec<UserRecord>,
}

impl Client {
    /// Connects over TCP, logs in, and sends `me` as 100 Set Identity.
    pub async fn login(
        addr: impl ToSocketAddrs,
        login: &Login,
        me: &UserRecord,
        table: ChallengeTable,
    ) -> Result<Self> {
        Self::login_over(open_tcp(addr).await?, login, me, table).await
    }

    /// Downloads a file's data fork from `offset` into `sink` on a new transfer connection.
    ///
    /// The server resumes at `offset` rounded down to 0x1000, or so it
    /// should. The data is written at the start the server's length implies,
    /// which is also returned.
    ///
    /// The new connection goes to the address at the other end of this one, so
    /// a client behind a proxy needs [`Self::download_over`].
    pub async fn download(
        &mut self,
        path: &FilePath,
        offset: u64,
        sink: &mut (impl AsyncWrite + AsyncSeek + Unpin),
    ) -> Result<(DownloadInfo, u64)> {
        let stream = self.open_transfer().await?;
        self.download_over(stream, path, offset, sink).await
    }

    /// Uploads `len` bytes from `source` as `name` into `folder` on a new transfer connection.
    ///
    /// If an earlier upload of the same name was cut short, the server resumes
    /// it at the partial file's size rounded down to 0x1000; `source` is then
    /// read from the returned offset onward, so it must support skipping there.
    ///
    /// The new connection goes to the address at the other end of this one, so
    /// a client behind a proxy needs [`Self::upload_over`].
    pub async fn upload(
        &mut self,
        folder: &FilePath,
        name: &[u8],
        len: u64,
        source: &mut (impl AsyncRead + AsyncSeek + Unpin),
    ) -> Result<u64> {
        let stream = self.open_transfer().await?;
        self.upload_over(stream, folder, name, len, source).await
    }

    /// Opens a TCP connection to the server for a transfer.
    async fn open_transfer(&self) -> Result<TcpStream> {
        let addr = self.conn.framed.get_ref().peer_addr();
        let addr = addr.context("opening a transfer connection")?;
        open_tcp(addr)
            .await
            .context("opening a transfer connection")
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> Client<S> {
    /// Logs in over `stream`, as [`Connection::connect_over`] does, and sends `me` as 100 Set Identity.
    pub async fn login_over(
        stream: S,
        login: &Login,
        me: &UserRecord,
        table: ChallengeTable,
    ) -> Result<Self> {
        let mut conn = Connection::connect_over(stream, login, &table).await?;
        conn.send(MessageType::SET_IDENTITY, &me.encode()?).await?;

        let mut events = VecDeque::new();
        let (mut users, mut info) = (None, None);
        while users.is_none() || info.is_none() {
            let (header, payload) = conn.recv().await.context("waiting for the login replies")?;
            match header.kind {
                MessageType::USER_LIST => users = Some(UserRecord::decode_list(&payload)?),
                MessageType::SERVER_INFO => info = Some(ServerInfo::decode(&payload)?),
                MessageType::STATUS => bail!(status_error(MessageType::SET_IDENTITY, &payload)),
                _ => queue_event(&mut events, header, payload),
            }
        }
        Ok(Self {
            conn,
            responses: Responses::Table(table),
            events,
            info: info.expect("set above"),
            users: users.expect("set above"),
        })
    }

    /// Sends a request that has no reply.
    ///
    /// If the server refuses it, its 1 Status becomes an event. Any other reply is dropped.
    pub async fn send(&mut self, kind: MessageType, payload: &[u8]) -> Result<()> {
        self.conn.send(kind, payload).await?;
        Ok(())
    }

    /// Sends a request and waits for its reply, queueing other messages as events.
    ///
    /// A 1 Status error reply becomes a [`ServerError`].
    pub async fn request(&mut self, kind: MessageType, payload: &[u8]) -> Result<Vec<u8>> {
        let txid = self.conn.send(kind, payload).await?;
        wait_reply(&mut self.conn, kind, txid, &mut self.events).await
    }

    /// The next message the server sent on its own, waiting if there is none.
    ///
    /// It also returns the 1 Status error of a request that nothing waits for
    /// any more, but drops other late replies. This is cancel-safe.
    pub async fn next_event(&mut self) -> Result<Event> {
        next_event(&mut self.conn, &mut self.events).await
    }

    /// 214 Get Chat List.
    pub async fn chat_list(&mut self) -> Result<Vec<ChatListEntry>> {
        let reply = self.request(MessageType::GET_CHAT_LIST, &[]).await?;
        Ok(ChatListEntry::decode_list(&reply)?)
    }

    /// 202 Join Chat.
    pub async fn join_chat(&mut self, chat_id: ChatId, key: u32) -> Result<ChatWindowInfo> {
        let request = JoinChat { chat_id, key }.encode();
        let reply = self.request(MessageType::JOIN_CHAT, &request).await?;
        Ok(ChatWindowInfo::decode(&reply)?)
    }

    /// 204 Leave Chat.
    pub async fn leave_chat(&mut self, chat_id: ChatId) -> Result<()> {
        self.send(MessageType::LEAVE_CHAT, &chat_id.encode()).await
    }

    /// 207 Send Chat Text.
    pub async fn send_chat(&mut self, chat_id: ChatId, text: &[u8]) -> Result<()> {
        let message = ChatText {
            chat_id,
            user_id: UserId(0),
            text: text.to_vec(),
            ..ChatText::default()
        };
        self.send(MessageType::SEND_CHAT_TEXT, &message.encode()?)
            .await
    }

    /// 300 Send Private Message.
    pub async fn send_private_message(&mut self, user_id: UserId, text: &[u8]) -> Result<()> {
        let message = PrivateMessage {
            user_id,
            text: text.to_vec(),
            ..PrivateMessage::default()
        };
        self.send(MessageType::SEND_PRIVATE_MESSAGE, &message.encode())
            .await
    }

    /// 152 Get User Info.
    pub async fn user_info(&mut self, user_id: UserId) -> Result<UserInfo> {
        let request = GetUserInfo { user_id };
        let (_, info) = exchange(&mut self.conn, &request, &mut self.events).await?;
        Ok(info)
    }

    /// 400 Get File List.
    pub async fn file_list(&mut self, path: &FilePath) -> Result<Vec<FileListEntry>> {
        let reply = self
            .request(MessageType::GET_FILE_LIST, &path.encode()?)
            .await?;
        Ok(FileListEntry::decode_list(&reply)?)
    }

    /// 605 Get Newsgroup List.
    pub async fn newsgroups(&mut self) -> Result<Vec<NewsgroupEntry>> {
        let reply = self.request(MessageType::GET_NEWSGROUP_LIST, &[]).await?;
        Ok(NewsgroupEntry::decode_list(&reply)?)
    }

    /// 607 Get News Messages.
    pub async fn news(&mut self, group_id: NewsgroupId) -> Result<NewsMessages> {
        let reply = self
            .request(MessageType::GET_NEWS_MESSAGES, &group_id.encode())
            .await?;
        Ok(NewsMessages::decode(&reply)?)
    }

    /// 609 Get News Message.
    pub async fn news_message(
        &mut self,
        group_id: NewsgroupId,
        message_id: u32,
    ) -> Result<NewsMessage> {
        let request = NewsMessageId {
            group_id,
            message_id,
        }
        .encode();
        let reply = self
            .request(MessageType::GET_NEWS_MESSAGE, &request)
            .await?;
        Ok(NewsMessage::decode(&reply)?)
    }

    /// 611 Post News Message.
    pub async fn post_news(
        &mut self,
        group_id: NewsgroupId,
        subject: &[u8],
        body: &[u8],
    ) -> Result<()> {
        let request = PostNewsMessage {
            group_id,
            subject: subject.to_vec(),
            body: body.to_vec(),
            ..PostNewsMessage::default()
        };
        self.send_checked(MessageType::POST_NEWS_MESSAGE, &request.encode()?)
            .await
    }

    /// 612 Delete News Message.
    pub async fn delete_news(&mut self, group_id: NewsgroupId, message_id: u32) -> Result<()> {
        let request = NewsMessageId {
            group_id,
            message_id,
        }
        .encode();
        self.send_checked(MessageType::DELETE_NEWS_MESSAGE, &request)
            .await
    }

    /// Sends a request that has no reply on success and checks that no error came back.
    ///
    /// The server handles requests in order, so an error reply arrives before
    /// the reply to a 115 Get My Address sent after the request.
    pub async fn send_checked(&mut self, kind: MessageType, payload: &[u8]) -> Result<()> {
        let txid = self.conn.send(kind, payload).await?;
        let marker = self.conn.send(MessageType::GET_MY_ADDRESS, &[]).await?;
        let mut result = Ok(());
        loop {
            let (header, payload) = self.conn.recv().await?;
            if !header.is_reply() || ![txid, marker].contains(&header.txid) {
                queue_event(&mut self.events, header, payload);
            } else if header.txid == marker {
                return match header.kind {
                    MessageType::STATUS => {
                        result.and(Err(status_error(MessageType::GET_MY_ADDRESS, &payload)))
                    }
                    _ => result,
                };
            } else {
                result = Err(match header.kind {
                    MessageType::STATUS => status_error(kind, &payload),
                    other => anyhow::anyhow!("unexpected {other} reply to {kind}"),
                });
            }
        }
    }

    /// 505 Get Account Class List.
    pub async fn account_classes(&mut self) -> Result<Vec<AccountClass>> {
        let reply = self
            .request(MessageType::GET_ACCOUNT_CLASS_LIST, &[])
            .await?;
        Ok(AccountClass::decode_list(&reply)?)
    }

    /// 512 Get Account List.
    pub async fn accounts(&mut self) -> Result<Vec<AccountListEntry>> {
        let reply = self.request(MessageType::GET_ACCOUNT_LIST, &[]).await?;
        Ok(AccountListEntry::decode_list(&reply)?)
    }

    /// 509 Get Account. The reply has `has_password` in place of the key.
    pub async fn account(&mut self, login: &[u8]) -> Result<Account> {
        let reply = self.request(MessageType::GET_ACCOUNT, login).await?;
        Ok(Account::decode_info(&reply)?)
    }

    /// 507 Create Account; it needs a key, such as [`AccountKey::EMPTY_PASSWORD`] for no password.
    pub async fn create_account(&mut self, account: &Account) -> Result<()> {
        self.request(MessageType::CREATE_ACCOUNT, &account.encode_create()?)
            .await?;
        Ok(())
    }

    /// 511 Set Account; `account.editor` names the account to change, and a key of `None` keeps its password.
    pub async fn set_account(&mut self, account: &Account) -> Result<()> {
        self.request(MessageType::SET_ACCOUNT, &account.encode_set()?)
            .await?;
        Ok(())
    }

    /// 508 Delete Account.
    pub async fn delete_account(&mut self, login: &[u8]) -> Result<()> {
        self.send_checked(MessageType::DELETE_ACCOUNT, login).await
    }

    /// 550 Change Own Password.
    pub async fn change_password(&mut self, password: &[u8]) -> Result<()> {
        let key = AccountKey::from_password(password);
        self.request(MessageType::CHANGE_OWN_PASSWORD, key.as_bytes())
            .await?;
        Ok(())
    }

    /// Runs [`Client::download`] over `stream`, a new connection to the same server.
    pub async fn download_over(
        &mut self,
        stream: impl AsyncRead + AsyncWrite + Unpin,
        path: &FilePath,
        offset: u64,
        sink: &mut (impl AsyncWrite + AsyncSeek + Unpin),
    ) -> Result<(DownloadInfo, u64)> {
        let mut conn = attach(stream, &self.info, &self.responses).await?;
        let request = DownloadFile {
            data_offset: offset,
            rsrc_offset: 0,
            options: 0,
            path: path.clone(),
            ..DownloadFile::default()
        };
        let (txid, info): (_, DownloadInfo) =
            exchange(&mut conn, &request, &mut VecDeque::new()).await?;

        let data = conn.recv_data_header().await?;
        if data.kind != MessageType::DOWNLOAD_FILE_DATA || data.txid != txid {
            bail!("expected the data fork, got {}", data.kind);
        }
        let start = info
            .data_size
            .checked_sub(data.len)
            .context("more data than the file holds")?;
        sink.seek(std::io::SeekFrom::Start(start)).await?;
        conn.recv_data_body(&data, sink).await?;
        conn.recv_data(&mut tokio::io::sink()).await?;
        Ok((info, start))
    }

    /// Runs [`Client::upload`] over `stream`, a new connection to the same server.
    pub async fn upload_over(
        &mut self,
        stream: impl AsyncRead + AsyncWrite + Unpin,
        folder: &FilePath,
        name: &[u8],
        len: u64,
        source: &mut (impl AsyncRead + AsyncSeek + Unpin),
    ) -> Result<u64> {
        let mut conn = attach(stream, &self.info, &self.responses).await?;
        let request = UploadFile {
            data_size: len,
            rsrc_size: 0,
            options: 0,
            strings: FileStrings {
                name: name.to_vec(),
                ..FileStrings::default()
            },
            folder: folder.clone(),
            ..UploadFile::default()
        };
        let (_, reply): (_, UploadReply) =
            exchange(&mut conn, &request, &mut VecDeque::new()).await?;
        let partial = reply.data_offset;
        let start = if partial < len {
            partial - partial % 0x1000
        } else {
            len
        };

        source.seek(std::io::SeekFrom::Start(start)).await?;
        let left = len - start;
        if left > Header::MAX_LEN {
            bail!("file too large for one transfer");
        }
        conn.send_data(MessageType::UPLOAD_FILE_DATA, left, source)
            .await?;
        conn.send_data(MessageType::UPLOAD_FILE_DATA, 0, &mut tokio::io::empty())
            .await?;
        loop {
            let (header, payload) = conn.recv().await?;
            match header.kind {
                MessageType::UPLOAD_FILE_COMPLETE => return Ok(start),
                MessageType::STATUS => bail!(status_error(MessageType::UPLOAD_FILE, &payload)),
                _ => {}
            }
        }
    }
}

/// Runs the handshake of a transfer connection for the user that `info` logged in.
async fn attach<S: AsyncRead + AsyncWrite + Unpin>(
    stream: S,
    info: &ServerInfo,
    responses: &Responses,
) -> Result<Connection<S>> {
    Connection::attach_with(stream, info.user_id, &info.session_key, responses)
        .await
        .context("opening a transfer connection")
}

/// Queues a message that no request waits for, or drops it if it is a late reply.
///
/// The original client does the same: it ignores a late reply but shows a late error.
fn queue_event(events: &mut VecDeque<Event>, header: Header, payload: Vec<u8>) {
    let late_error = || {
        header.kind == MessageType::STATUS
            && !matches!(Status::decode(&payload), Ok(Status::Success { .. }))
    };
    if !header.is_reply() || late_error() {
        events.push_back((header, payload));
    }
}

/// The next queued event, or the next one that arrives.
pub(crate) async fn next_event<S: AsyncRead + AsyncWrite + Unpin>(
    conn: &mut Connection<S>,
    events: &mut VecDeque<Event>,
) -> Result<Event> {
    loop {
        if let Some(event) = events.pop_front() {
            return Ok(event);
        }
        let (header, payload) = conn.recv().await?;
        queue_event(events, header, payload);
    }
}

/// Sends `request` and decodes its reply, which it returns with the request's transaction ID.
async fn exchange<S: AsyncRead + AsyncWrite + Unpin, Q: Payload, R: Payload>(
    conn: &mut Connection<S>,
    request: &Q,
    events: &mut VecDeque<Event>,
) -> Result<(u32, R)> {
    let txid = conn.send(Q::TYPE, &request.encode()?).await?;
    let reply = wait_reply(conn, Q::TYPE, txid, events).await?;
    Ok((txid, R::decode(&reply)?))
}

pub(crate) async fn wait_reply<S: AsyncRead + AsyncWrite + Unpin>(
    conn: &mut Connection<S>,
    kind: MessageType,
    txid: u32,
    events: &mut VecDeque<Event>,
) -> Result<Vec<u8>> {
    loop {
        let (header, payload) = conn.recv().await?;
        if header.txid != txid || !header.is_reply() {
            queue_event(events, header, payload);
        } else if header.kind == MessageType::STATUS {
            match Status::decode(&payload)? {
                Status::Success { .. } => return Ok(Vec::new()),
                Status::Error { code, .. } | Status::TrackerError { code, .. } => {
                    bail!(ServerError {
                        request: kind,
                        code
                    })
                }
            }
        } else {
            return Ok(payload);
        }
    }
}

fn status_error(request: MessageType, payload: &[u8]) -> anyhow::Error {
    match Status::decode(payload) {
        Ok(Status::Error { code, .. } | Status::TrackerError { code, .. }) => {
            ServerError { request, code }.into()
        }
        Ok(Status::Success { .. }) => anyhow::anyhow!("unexpected 1 Status success"),
        Err(err) => err.into(),
    }
}
