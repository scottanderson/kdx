//! The client against a fake server built on `kdx-server`, with the default challenge table.

use std::io::Cursor;

use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use kdx_codec::{Frame, SessionCodec};
use kdx_proto::msg::tracker::{GetServerList, GroupListEntry};
use kdx_proto::msg::transfer::{DownloadFile, DownloadInfo, UploadFile, UploadReply};
use kdx_proto::msg::user::UserId;
use kdx_proto::msg::{FilePath, ServerInfo, Status, UserRecord};
use kdx_proto::session::{Header, MessageType};
use kdx_proto::{AccountKey, ChallengeTable, ErrorCode};
use kdx_server::Acceptor;
use tokio::io::{duplex, AsyncRead, AsyncWrite, DuplexStream};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::codec::Framed;

use crate::{Client, Login, ServerError, TrackerClient};

const SESSION_KEY: AccountKey = AccountKey::from_bytes([9; AccountKey::LEN]);
const USER_ID: UserId = UserId(7);

type Session<S = TcpStream> = Framed<S, SessionCodec>;

/// Accepts a connection and runs the server side of the handshake for `key`.
async fn accept(listener: &TcpListener, key: &AccountKey) -> (Session, Vec<u8>) {
    let (stream, _) = listener.accept().await.unwrap();
    accept_over(stream, key).await
}

/// Runs the server side of the handshake over `stream`.
async fn accept_over<S>(stream: S, key: &AccountKey) -> (Session<S>, Vec<u8>)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let table = ChallengeTable::default();
    let accepted = Acceptor::new(&table)
        .accept(stream, |_| Ok(Some(key.clone())))
        .await
        .unwrap();
    let session = accepted.framed.map_codec(|_| SessionCodec::server(key));
    (session, accepted.client.name)
}

async fn recv<S>(session: &mut Session<S>) -> (Header, Bytes)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    match session.next().await.unwrap().unwrap() {
        Frame::Message(header, payload) => (header, payload),
        other => panic!("expected a message, got {other:?}"),
    }
}

async fn send<S>(
    session: &mut Session<S>,
    txid: u32,
    kind: MessageType,
    reply: bool,
    payload: Vec<u8>,
) where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let header = Header {
        txid,
        kind,
        flags: if reply { Header::FLAG_REPLY } else { 0 },
        len: 0,
    };
    session
        .send(Frame::Message(header, payload.into()))
        .await
        .unwrap();
}

/// Answers a login with an event, the user list, and the server info.
async fn serve_login<S>(session: &mut Session<S>)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (header, payload) = recv(session).await;
    assert_eq!(header.kind, MessageType::SET_IDENTITY);
    let (me, _) = UserRecord::decode(&payload).unwrap();
    // An event before the replies must wait in the queue.
    send(session, 1, MessageType::RECEIVE_CHAT_TEXT, false, vec![1]).await;
    let users = UserRecord::encode_list(&[UserRecord {
        user_id: USER_ID,
        ..me
    }])
    .unwrap();
    send(session, header.txid, MessageType::USER_LIST, true, users).await;
    let info = ServerInfo {
        session_key: SESSION_KEY,
        user_id: USER_ID,
        name: b"Fake".to_vec(),
        ..ServerInfo::default()
    };
    let info = info.encode().unwrap();
    send(session, header.txid, MessageType::SERVER_INFO, true, info).await;
}

/// The login and the identity that every test client uses.
fn admin() -> (Login, UserRecord) {
    let login = Login {
        name: b"admin".to_vec(),
        password: b"pw".to_vec(),
    };
    let me = UserRecord {
        nick: b"me".to_vec(),
        ..UserRecord::default()
    };
    (login, me)
}

/// Logs a client in to a server task that runs `serve` after the login replies.
async fn login<F>(serve: impl FnOnce(TcpListener, Session) -> F + Send + 'static) -> Client
where
    F: std::future::Future<Output = ()> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut session, name) = accept(&listener, &AccountKey::from_password(b"pw")).await;
        assert_eq!(name, b"admin");
        serve_login(&mut session).await;
        serve(listener, session).await;
    });
    let (login, me) = admin();
    // Nothing listens on port 1, so the client must go on to the second address.
    let addrs = [([127, 0, 0, 1], 1).into(), addr];
    Client::login(&addrs[..], &login, &me, ChallengeTable::default())
        .await
        .unwrap()
}

#[tokio::test]
async fn login_and_requests() {
    let mut client = login(|_, mut session| async move {
        let (header, _) = recv(&mut session).await;
        assert_eq!(header.kind, MessageType::GET_MY_ADDRESS);
        send(&mut session, 2, MessageType::PING, false, Vec::new()).await;
        let address = vec![127, 0, 0, 1];
        send(
            &mut session,
            header.txid,
            MessageType::YOUR_ADDRESS,
            true,
            address,
        )
        .await;

        let (header, _) = recv(&mut session).await;
        assert_eq!(header.kind, MessageType::DELETE_ACCOUNT);
        let error = Status::Error {
            code: ErrorCode::NOT_FOUND,
            request: header.kind,
            module: 0,
            line: 0,
            extra: 0,
            ignored: 0,
        };
        send(
            &mut session,
            header.txid,
            MessageType::STATUS,
            true,
            error.encode(),
        )
        .await;
        let (header, _) = recv(&mut session).await;
        assert_eq!(header.kind, MessageType::GET_MY_ADDRESS);
        send(
            &mut session,
            header.txid,
            MessageType::YOUR_ADDRESS,
            true,
            Vec::new(),
        )
        .await;
    })
    .await;

    assert_eq!(client.info.name, b"Fake");
    assert_eq!(client.users[0].nick, b"me");
    let address = client
        .request(MessageType::GET_MY_ADDRESS, &[])
        .await
        .unwrap();
    assert_eq!(address, [127, 0, 0, 1]);
    let err = client.delete_account(b"nobody").await.unwrap_err();
    assert_eq!(
        err.downcast_ref::<ServerError>(),
        Some(&ServerError {
            request: MessageType::DELETE_ACCOUNT,
            code: ErrorCode::NOT_FOUND
        })
    );
    // The events arrive in order, after the replies that overtook them.
    let kinds = [
        client.next_event().await.unwrap().0.kind,
        client.next_event().await.unwrap().0.kind,
    ];
    assert_eq!(kinds, [MessageType::RECEIVE_CHAT_TEXT, MessageType::PING]);
}

#[tokio::test]
async fn late_replies_are_dropped() {
    let (canceled, go) = tokio::sync::oneshot::channel();
    let mut client = login(|_, mut session| async move {
        let (dropped, _) = recv(&mut session).await;
        let (refused, _) = recv(&mut session).await;
        go.await.unwrap();
        let kind = MessageType::NEWSGROUP_LIST;
        send(&mut session, dropped.txid, kind, true, Vec::new()).await;
        let error = Status::Error {
            code: ErrorCode::ACCESS_DENIED,
            request: refused.kind,
            module: 0,
            line: 0,
            extra: 0,
            ignored: 0,
        };
        let kind = MessageType::STATUS;
        send(&mut session, refused.txid, kind, true, error.encode()).await;
        send(&mut session, 2, MessageType::PING, false, Vec::new()).await;

        let (header, _) = recv(&mut session).await;
        assert_eq!(header.kind, MessageType::GET_MY_ADDRESS);
        // The second late reply arrives while a request waits.
        let kind = MessageType::NEWSGROUP_LIST;
        send(&mut session, dropped.txid, kind, true, Vec::new()).await;
        let kind = MessageType::YOUR_ADDRESS;
        send(&mut session, header.txid, kind, true, vec![1, 2, 3, 4]).await;
        send(&mut session, 3, MessageType::PING, false, vec![3]).await;
    })
    .await;

    for _ in 0..2 {
        let request = client.request(MessageType::GET_NEWSGROUP_LIST, &[]);
        let timeout = tokio::time::timeout(std::time::Duration::from_millis(20), request);
        assert!(timeout.await.is_err());
    }
    canceled.send(()).unwrap();

    let mut kinds = Vec::new();
    for _ in 0..3 {
        kinds.push(client.next_event().await.unwrap().0.kind);
    }
    let expected = [
        MessageType::RECEIVE_CHAT_TEXT,
        MessageType::STATUS,
        MessageType::PING,
    ];
    assert_eq!(kinds, expected);

    let address = client.request(MessageType::GET_MY_ADDRESS, &[]).await;
    assert_eq!(address.unwrap(), [1, 2, 3, 4]);
    let (header, payload) = client.next_event().await.unwrap();
    assert_eq!((header.kind, &payload[..]), (MessageType::PING, &[3][..]));
}

#[tokio::test]
async fn download() {
    let (start, sink, file) = download_from(5000, 0).await;
    assert_eq!(start, 0x1000);
    assert!(sink[0x1000..] == file[0x1000..]);
}

#[tokio::test]
async fn download_starting_late() {
    // As seen once from kdx.erb.pw past 4 GiB.
    let (start, sink, file) = download_from(0x2000, 0xf000).await;
    assert_eq!(start, 0x11000);
    assert!(sink[0x11000..] == file[0x11000..]);
}

/// The bytes of a file to download.
fn test_file() -> Vec<u8> {
    (0..200_000u32).map(|i| (i % 251) as u8).collect()
}

/// Answers a download of `served`, starting `late` bytes past where it should.
async fn serve_download<S>(transfer: &mut Session<S>, served: &[u8], late: usize)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (header, payload) = recv(transfer).await;
    assert_eq!(header.kind, MessageType::DOWNLOAD_FILE);
    let request = DownloadFile::decode(&payload).unwrap();
    assert_eq!(request.path, FilePath::new(["a", "b"]));
    let start = (request.data_offset & !0xfff) as usize + late;
    let info = DownloadInfo {
        data_size: served.len() as u64,
        ..DownloadInfo::default()
    };
    let info = info.encode().unwrap();
    send(
        transfer,
        header.txid,
        MessageType::DOWNLOAD_FILE,
        true,
        info,
    )
    .await;
    let data = Header {
        txid: header.txid,
        kind: MessageType::DOWNLOAD_FILE_DATA,
        flags: Header::FLAG_REPLY,
        len: (served.len() - start) as u64,
    };
    transfer.feed(Frame::DataHeader(data)).await.unwrap();
    for chunk in served[start..].chunks(30_000) {
        let chunk = Bytes::copy_from_slice(chunk);
        transfer.feed(Frame::Data(chunk)).await.unwrap();
    }
    let rsrc = Header {
        txid: 99,
        flags: 0,
        len: 0,
        ..data
    };
    transfer.send(Frame::DataHeader(rsrc)).await.unwrap();
}

/// Downloads a 200000-byte file from `offset` off a server that starts `late` bytes past where it should.
async fn download_from(offset: u64, late: usize) -> (u64, Vec<u8>, Vec<u8>) {
    let file = test_file();
    let served = file.clone();
    let mut client = login(move |listener, _session| async move {
        let (mut transfer, name) = accept(&listener, &SESSION_KEY).await;
        assert_eq!(name, [0, 0, 0, 0, USER_ID.0 as u8]);
        serve_download(&mut transfer, &served, late).await;
    })
    .await;

    let mut sink = Cursor::new(Vec::new());
    let path = FilePath::new(["a", "b"]);
    let (info, start) = client.download(&path, offset, &mut sink).await.unwrap();
    assert_eq!(info.data_size, file.len() as u64);
    (start, sink.into_inner(), file)
}

/// A stream that can move between threads but not be shared, so it is the hardest case for `Send`.
type Boxed = Box<dyn Stream + Send>;

trait Stream: AsyncRead + AsyncWrite + Unpin {}
impl Stream for DuplexStream {}

#[tokio::test]
async fn sessions_over_given_streams() {
    let (near, far) = duplex(0x1000);
    let (near_download, far_download) = duplex(0x1000);
    let (near_upload, far_upload) = duplex(0x1000);
    let file = test_file();
    let served = file.clone();
    let server = tokio::spawn(async move {
        let (mut session, name) = accept_over(far, &AccountKey::from_password(b"pw")).await;
        assert_eq!(name, b"admin");
        serve_login(&mut session).await;
        let (mut transfer, name) = accept_over(far_download, &SESSION_KEY).await;
        assert_eq!(name, [0, 0, 0, 0, USER_ID.0 as u8]);
        serve_download(&mut transfer, &served, 0).await;
        let (mut transfer, _) = accept_over(far_upload, &SESSION_KEY).await;
        serve_upload(&mut transfer).await;
    });

    // Spawning checks that the futures are `Send`.
    let client = tokio::spawn(async move {
        let (login, me) = admin();
        let near: Boxed = Box::new(near);
        let mut client = Client::login_over(near, &login, &me, ChallengeTable::default())
            .await
            .unwrap();
        let (event, _) = client.next_event().await.unwrap();
        assert_eq!(event.kind, MessageType::RECEIVE_CHAT_TEXT);
        let near: Boxed = Box::new(near_download);
        let mut sink = Cursor::new(Vec::new());
        let path = FilePath::new(["a", "b"]);
        client
            .download_over(near, &path, 0, &mut sink)
            .await
            .unwrap();
        assert!(sink.into_inner() == file);
        let near: Boxed = Box::new(near_upload);
        let (folder, mut source) = upload_args();
        let start = client
            .upload_over(near, &folder, b"f", UPLOAD_LEN as u64, &mut source)
            .await
            .unwrap();
        assert_eq!(start, 0x2000);
    });
    client.await.unwrap();
    server.await.unwrap();
}

const UPLOAD_LEN: usize = 100_000;

/// The bytes of a file to upload.
fn upload_file() -> Vec<u8> {
    (0..UPLOAD_LEN).map(|i| (i % 253) as u8).collect()
}

/// Takes the upload of [`upload_args`], as a server that has its first 0x2345 bytes.
async fn serve_upload<S>(transfer: &mut Session<S>)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (header, payload) = recv(transfer).await;
    assert_eq!(header.kind, MessageType::UPLOAD_FILE);
    let request = UploadFile::decode(&payload).unwrap();
    assert_eq!(
        (request.data_size, &request.strings.name[..]),
        (UPLOAD_LEN as u64, &b"f"[..])
    );
    let reply = UploadReply {
        data_offset: 0x2345,
        rsrc_offset: u64::MAX,
        ..UploadReply::default()
    };
    let reply = reply.encode().to_vec();
    send(transfer, header.txid, MessageType::UPLOAD_FILE, true, reply).await;

    let mut forks = Vec::new();
    while forks.len() < 2 {
        let Some(Ok(Frame::DataHeader(data))) = transfer.next().await else {
            panic!("no data header");
        };
        assert_eq!(data.kind, MessageType::UPLOAD_FILE_DATA);
        let mut fork = Vec::new();
        while fork.len() < data.len as usize {
            let Some(Ok(Frame::Data(chunk))) = transfer.next().await else {
                panic!("data ended at {}", fork.len());
            };
            fork.extend_from_slice(&chunk);
        }
        forks.push(fork);
    }
    assert!(forks[0] == upload_file()[0x2000..] && forks[1].is_empty());
    send(
        transfer,
        5,
        MessageType::UPLOAD_FILE_COMPLETE,
        false,
        Vec::new(),
    )
    .await;
}

/// The arguments of an upload of [`upload_file`] that [`serve_upload`] takes.
fn upload_args() -> (FilePath, Cursor<Vec<u8>>) {
    (FilePath::new(["up"]), Cursor::new(upload_file()))
}

#[tokio::test]
async fn upload() {
    let mut client = login(|listener, _session| async move {
        let (mut transfer, _) = accept(&listener, &SESSION_KEY).await;
        serve_upload(&mut transfer).await;
    })
    .await;

    let (folder, mut source) = upload_args();
    let start = client
        .upload(&folder, b"f", UPLOAD_LEN as u64, &mut source)
        .await
        .unwrap();
    assert_eq!(start, 0x2000);
}

/// Answers the requests of [`check_tracker`].
async fn serve_tracker<S>(session: &mut Session<S>)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    send(session, 1, MessageType::SERVER_GREETING, false, vec![0; 5]).await;

    let (header, _) = recv(session).await;
    assert_eq!(header.kind, MessageType::GET_TRACKER_GROUP_LIST);
    let groups = GroupListEntry::encode_list(&[GroupListEntry {
        servers: 1,
        name: b"General".to_vec(),
        ..GroupListEntry::default()
    }])
    .unwrap();
    let kind = MessageType::TRACKER_GROUP_LIST;
    send(session, header.txid, kind, true, groups).await;

    let (header, payload) = recv(session).await;
    assert_eq!(header.kind, MessageType::GET_TRACKER_SERVER_LIST);
    assert_eq!(GetServerList::decode(&payload).unwrap().group, b"Lab");
    let kind = MessageType::TRACKER_SERVER_LIST;
    send(session, header.txid, kind, true, Vec::new()).await;

    // A guest's 720 gives the tracker's 8-byte error Status.
    let (header, _) = recv(session).await;
    assert_eq!(header.kind, MessageType::GET_TRACKERSERV_STATISTICS);
    let status = vec![0, 1, 0, 0x14, 0, 0, 2, 0xd0];
    send(session, header.txid, MessageType::STATUS, true, status).await;
}

#[tokio::test]
async fn tracker() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut session, name) = accept(&listener, &AccountKey::from_password(b"")).await;
        assert!(name.is_empty());
        serve_tracker(&mut session).await;
    });

    let tracker = TrackerClient::login(addr, &Login::default(), ChallengeTable::default())
        .await
        .unwrap();
    check_tracker(tracker).await;
}

#[tokio::test]
async fn tracker_over_a_given_stream() {
    let (near, far) = duplex(0x1000);
    let server = tokio::spawn(async move {
        let (mut session, _) = accept_over(far, &AccountKey::from_password(b"")).await;
        serve_tracker(&mut session).await;
    });

    let client = tokio::spawn(async move {
        let near: Boxed = Box::new(near);
        let tracker = TrackerClient::login_over(near, &Login::default(), ChallengeTable::default())
            .await
            .unwrap();
        check_tracker(tracker).await;
    });
    client.await.unwrap();
    server.await.unwrap();
}

/// Checks each request that [`serve_tracker`] answers.
async fn check_tracker<S>(mut tracker: TrackerClient<S>)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let groups = tracker.groups().await.unwrap();
    assert_eq!(
        (groups[0].servers, &groups[0].name[..]),
        (1, &b"General"[..])
    );
    assert!(tracker.servers(b"Lab").await.unwrap().is_empty());
    let err = tracker.stats().await.unwrap_err();
    assert_eq!(
        err.downcast_ref::<ServerError>(),
        Some(&ServerError {
            request: MessageType::GET_TRACKERSERV_STATISTICS,
            code: ErrorCode::ACCESS_DENIED
        })
    );
    let (greeting, _) = tracker.next_event().await.unwrap();
    assert_eq!(greeting.kind, MessageType::SERVER_GREETING);
}
