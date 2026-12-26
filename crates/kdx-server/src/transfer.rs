//! Transfer connections: file lists, new folders, downloads, and uploads, one transfer at a time.

use std::collections::VecDeque;
use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::SystemTime;

use bytes::{Bytes, BytesMut};
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{FutureExt, SinkExt, StreamExt};
use kdx_codec::Frame;
use kdx_proto::msg::user::UserId;
use kdx_proto::msg::FilePath;
use kdx_proto::session::{Header, Incoming, Request, Txids};
use kdx_proto::{ErrorCode, MessageType};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWrite, AsyncWriteExt};
use tokio::time::Instant;

use crate::error::Refusal;
use crate::handlers::transfers::{self, Download, Upload};
use crate::handlers::{self, Ctx, Reply};
use crate::limits;
use crate::queue::{self, Outgoing};
use crate::session::{self, Result, Session};
use crate::state::{SharedState, User};

/// The first chunk of a download, in bytes.
const FIRST_CHUNK: usize = 0x1_0000;

/// The largest chunk of a download, in bytes.
const MAX_CHUNK: usize = 0x8_0000;

/// The most requests a download holds to answer after it; more wait unread on the connection.
const MAX_WAITING: usize = 0x20;

type Sink<S> = SplitSink<Session<S>, Frame>;
type Stream<S> = SplitStream<Session<S>>;

/// One transfer connection, which acts for its parent user.
struct Connection<'a, S> {
    /// The parent's view of the server.
    ctx: Ctx<'a>,
    /// The transfer connection's own user ID.
    own: UserId,
    sink: Sink<S>,
    stream: Stream<S>,
    rx: queue::Receiver,
    txids: Txids,
    /// Requests that came while a download ran, to answer after it.
    waiting: VecDeque<(Request, Bytes)>,
}

/// Why a transfer stopped before its end.
enum Stop {
    /// The connection or its parent closed.
    Closed,
    /// The client broke the protocol; the connection closes after this error.
    Refused(ErrorCode),
    /// The connection failed.
    Failed(Box<dyn std::error::Error + Send + Sync>),
}

impl<E: std::error::Error + Send + Sync + 'static> From<E> for Stop {
    fn from(err: E) -> Self {
        Self::Failed(Box::new(err))
    }
}

/// Serves transfer connection `own` of user `parent` until it or its parent closes.
pub(crate) async fn run<S>(
    state: &Arc<SharedState>,
    own: UserId,
    parent: UserId,
    peer: SocketAddr,
    framed: Session<S>,
    rx: queue::Receiver,
) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (sink, stream) = framed.split();
    let mut conn = Connection {
        ctx: Ctx::new(state, parent, peer),
        own,
        sink,
        stream,
        rx,
        txids: session::random_txids()?,
        waiting: VecDeque::new(),
    };
    loop {
        if let Some((request, payload)) = conn.waiting.pop_front() {
            conn.mark_active(request.kind());
            if let Err(stop) = conn.answer(request, &payload, true).await {
                return conn.end(request, stop).await;
            }
            continue;
        }
        tokio::select! {
            frame = conn.stream.next() => {
                let (request, payload) = match message(frame) {
                    Ok(Some((header, payload))) => match header.classify() {
                        Incoming::Request(request) => (request, payload),
                        Incoming::Reply(_) => continue,
                    },
                    Ok(None) | Err(Stop::Closed | Stop::Refused(_)) => return Ok(()),
                    Err(Stop::Failed(err)) => return Err(err),
                };
                if let Err(stop) = conn.handle(request, payload).await {
                    return conn.end(request, stop).await;
                }
            }
            out = conn.rx.recv() => if closes(out.as_ref()) {
                return Ok(());
            },
        }
    }
}

/// The message in `frame`, or `None` when the connection closed.
fn message(
    frame: Option<std::result::Result<Frame, kdx_codec::Error>>,
) -> std::result::Result<Option<(Header, Bytes)>, Stop> {
    match frame {
        None | Some(Err(kdx_codec::Error::Truncated)) => Ok(None),
        Some(Err(err)) => Err(err.into()),
        Some(Ok(Frame::Message(header, payload))) => Ok(Some((header, payload))),
        Some(Ok(_)) => Err(Stop::Refused(ErrorCode::BAD_DATA)),
    }
}

/// Waits for `work` on the connection, or until the parent leaves.
///
/// Work that can end at once ends even if the parent has left.
async fn unless_closed(
    rx: &mut queue::Receiver,
    work: impl Future<Output = std::result::Result<(), kdx_codec::Error>>,
) -> std::result::Result<(), Stop> {
    tokio::pin!(work);
    loop {
        tokio::select! {
            biased;
            done = &mut work => return Ok(done?),
            out = rx.recv() => if closes(out.as_ref()) {
                return Err(Stop::Closed);
            },
        }
    }
}

/// Whether `out` from the queue ends the connection; notifications go to the parent instead.
const fn closes(out: Option<&Outgoing>) -> bool {
    matches!(out, None | Some(Outgoing::Close))
}

impl<S> Connection<'_, S>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    /// Handles a request with no transfer running.
    async fn handle(&mut self, request: Request, payload: Bytes) -> std::result::Result<(), Stop> {
        self.mark_active(request.kind());
        match request.kind() {
            MessageType::DOWNLOAD_FILE => {
                match transfers::download(&self.ctx, self.own, &payload, false).await {
                    Ok(download) => self.download(request, download).await,
                    Err(refusal) => self.refuse(request, refusal).await,
                }
            }
            MessageType::UPLOAD_FILE => match transfers::upload(&self.ctx, &payload, false).await {
                Ok(upload) => self.upload(request, upload).await,
                Err(refusal) => self.refuse(request, refusal).await,
            },
            _ => self.answer(request, &payload, false).await,
        }
    }

    /// Updates the parent's idle time, for any request but 108 Ping.
    fn mark_active(&self, kind: MessageType) {
        if kind != MessageType::PING {
            self.ctx
                .state
                .update_user(self.ctx.user_id, |u| u.active = SystemTime::now());
        }
    }

    /// Answers a request that starts no transfer: 400 Get File List and 402 Create Folder.
    ///
    /// While `busy`, a transfer request gets a refusal. Other types get no answer.
    async fn answer(
        &mut self,
        request: Request,
        payload: &[u8],
        busy: bool,
    ) -> std::result::Result<(), Stop> {
        let handled = match request.kind() {
            MessageType::GET_FILE_LIST | MessageType::CREATE_FOLDER => {
                handlers::dispatch(&self.ctx, request.kind(), payload).await
            }
            MessageType::DOWNLOAD_FILE if busy => {
                transfers::download(&self.ctx, self.own, payload, true)
                    .await
                    .err()
                    .map(Err)
            }
            MessageType::UPLOAD_FILE if busy => transfers::upload(&self.ctx, payload, true)
                .await
                .err()
                .map(Err),
            _ => None,
        };
        let (kind, payload) = match handled {
            None | Some(Ok(Reply::None | Reply::Queued)) => {
                self.ctx.flush_records();
                return Ok(());
            }
            Some(Ok(Reply::Message(kind, payload))) => (kind, payload),
            Some(Ok(Reply::Success(value))) => (MessageType::STATUS, handlers::success(value)),
            Some(Err(refusal)) => (
                MessageType::STATUS,
                handlers::error(refusal.0, request.kind()),
            ),
        };
        self.reply(request, kind, payload).await?;
        self.ctx.flush_records();
        Ok(())
    }

    /// Ends the connection after `stop`, sending its error in reply to `request` if it has one.
    async fn end(&mut self, request: Request, stop: Stop) -> Result<()> {
        let refused = match stop {
            Stop::Closed => return Ok(()),
            Stop::Failed(err) => return Err(err),
            Stop::Refused(code) => code,
        };
        let payload = handlers::error(refused, request.kind());
        match self.reply(request, MessageType::STATUS, payload).await {
            Err(Stop::Failed(err)) => Err(err),
            _ => Ok(()),
        }
    }

    async fn refuse(
        &mut self,
        request: Request,
        refusal: Refusal,
    ) -> std::result::Result<(), Stop> {
        self.reply(
            request,
            MessageType::STATUS,
            handlers::error(refusal.0, request.kind()),
        )
        .await
    }

    async fn reply(
        &mut self,
        request: Request,
        kind: MessageType,
        payload: Vec<u8>,
    ) -> std::result::Result<(), Stop> {
        self.send(Frame::Message(request.reply(kind), payload.into()))
            .await
    }

    /// Sends `frame`, unless the parent leaves before the client takes it.
    async fn send(&mut self, frame: Frame) -> std::result::Result<(), Stop> {
        unless_closed(&mut self.rx, self.sink.send(frame)).await
    }

    /// Streams a download that 412 Download File started, then records how it ended.
    async fn download(
        &mut self,
        request: Request,
        download: Download,
    ) -> std::result::Result<(), Stop> {
        let (user, path) = (self.ctx.user(), download.path.clone());
        let result = self.stream_download(request, download).await;
        let kind = if result.is_ok() {
            MessageType::HISTORY_FINISHED_FILE_DOWNLOAD
        } else {
            MessageType::HISTORY_ABORT_FILE_DOWNLOAD
        };
        self.record_end(user, kind, path);
        self.ctx.state.end_transfer(self.own);
        if self.ctx.state.config().speed_limit != 0 {
            self.ctx.state.apply_speed_limits(None);
        }
        result
    }

    /// Records the end of a transfer, about the parent as it is now, or as `user` if it has left.
    fn record_end(&self, user: Option<User>, kind: MessageType, path: FilePath) {
        if let Some(user) = self.ctx.user().or(user) {
            self.ctx.push_record(user, kind, &[], path);
        }
        self.ctx.flush_records();
    }

    async fn stream_download(
        &mut self,
        request: Request,
        download: Download,
    ) -> std::result::Result<(), Stop> {
        let Download {
            file,
            path,
            info,
            offset,
            len,
        } = download;
        self.reply(request, MessageType::DOWNLOAD_FILE_REPLY, info)
            .await?;
        let data = Header {
            len,
            ..request.reply(MessageType::DOWNLOAD_FILE_DATA)
        };
        unless_closed(&mut self.rx, self.sink.feed(Frame::DataHeader(data))).await?;
        self.ctx.flush_records();
        tracing::info!(
            "{}: user {} downloads \"{}\"",
            self.ctx.peer,
            self.ctx.user_id,
            path.0
                .last()
                .map(|n| n.escape_ascii().to_string())
                .unwrap_or_default()
        );
        let total = self.ctx.state.config().speed_limit;
        self.ctx
            .state
            .apply_speed_limits((total == 0).then_some(self.ctx.user_id));

        let mut file = tokio::fs::File::from_std(file);
        file.seek(std::io::SeekFrom::Start(offset)).await?;
        let mut left = len;
        let mut chunk = FIRST_CHUNK;
        let mut budget = 0;
        let mut refill = Instant::now();
        while left > 0 {
            self.take_waiting()?;
            let mut n = left.min(chunk as u64);
            let limit = self.ctx.state.download_limit(self.own);
            if limit != 0 {
                if Instant::now() >= refill {
                    budget = limits::download_budget(limit);
                    refill = Instant::now() + limits::BUDGET_PERIOD;
                }
                if budget == 0 {
                    unless_closed(&mut self.rx, self.sink.flush()).await?;
                    self.wait_until(refill).await?;
                    continue;
                }
                n = n.min(budget);
                budget -= n;
            }
            let mut buf = BytesMut::zeroed(usize::try_from(n).expect("at most a chunk"));
            if file.read_exact(&mut buf).await.is_err() {
                return Err(Stop::Failed("the file ended early".into()));
            }
            self.send(Frame::Data(buf.freeze())).await?;
            self.ctx.state.add_progress(self.own, n);
            left -= n;
            chunk = (chunk + FIRST_CHUNK).min(MAX_CHUNK);
        }
        let rsrc = self.txids.next(MessageType::DOWNLOAD_FILE_DATA);
        self.send(Frame::DataHeader(rsrc)).await
    }

    /// Keeps a message that came during a download to answer after it, unless it is a reply.
    fn keep(&mut self, (header, payload): (Header, Bytes)) {
        if let Incoming::Request(request) = header.classify() {
            self.waiting.push_back((request, payload));
        }
    }

    /// Keeps the requests that came during a download, and stops if the parent left.
    fn take_waiting(&mut self) -> std::result::Result<(), Stop> {
        while self.waiting.len() < MAX_WAITING {
            let Some(frame) = self.stream.next().now_or_never() else {
                break;
            };
            let Some(message) = message(frame)? else {
                return Err(Stop::Closed);
            };
            self.keep(message);
        }
        match self.rx.try_recv() {
            Ok(Outgoing::Close) | Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                Err(Stop::Closed)
            }
            _ => Ok(()),
        }
    }

    /// Waits until `deadline`, keeping the requests that come meanwhile.
    async fn wait_until(&mut self, deadline: Instant) -> std::result::Result<(), Stop> {
        let sleep = tokio::time::sleep_until(deadline);
        tokio::pin!(sleep);
        loop {
            tokio::select! {
                () = &mut sleep => return Ok(()),
                frame = self.stream.next(), if self.waiting.len() < MAX_WAITING => {
                    let Some(message) = message(frame)? else { return Err(Stop::Closed) };
                    self.keep(message);
                }
                out = self.rx.recv() => if closes(out.as_ref()) {
                    return Err(Stop::Closed);
                },
            }
        }
    }

    /// Receives an upload that 415 Upload File started, then records how it ended.
    async fn upload(&mut self, request: Request, upload: Upload) -> std::result::Result<(), Stop> {
        let (user, path) = (self.ctx.user(), upload.path.clone());
        let result = self.receive_upload(request, upload).await;
        self.ctx.state.end_transfer(self.own);
        if result.is_ok() {
            self.record_end(user, MessageType::HISTORY_FINISHED_FILE_UPLOAD, path);
            let complete = self.txids.next(MessageType::UPLOAD_FILE_COMPLETE);
            self.send(Frame::Message(complete, Bytes::new())).await?;
        } else {
            self.record_end(user, MessageType::HISTORY_ABORT_FILE_UPLOAD, path);
        }
        result
    }

    async fn receive_upload(
        &mut self,
        request: Request,
        upload: Upload,
    ) -> std::result::Result<(), Stop> {
        let Upload {
            file,
            partial,
            place,
            path,
            reply,
            len,
            progress,
        } = upload;
        self.reply(
            request,
            MessageType::UPLOAD_FILE_REPLY,
            reply.encode().to_vec(),
        )
        .await?;
        self.ctx.state.start_upload(self.own, &path, progress);
        self.ctx.flush_records();
        tracing::info!(
            "{}: user {} uploads \"{}\"",
            self.ctx.peer,
            self.ctx.user_id,
            path.0
                .last()
                .map(|n| n.escape_ascii().to_string())
                .unwrap_or_default()
        );
        let mut file = tokio::fs::File::from_std(file);
        file.seek(std::io::SeekFrom::End(0)).await?;
        let received = self.receive_forks(len, &mut file).await;
        // The last write must end before another upload may open the file.
        let written = file.flush().await;
        drop(file);
        received?;
        written?;
        tokio::task::spawn_blocking(move || partial.finish(&place))
            .await
            .map_err(|_| Stop::Refused(ErrorCode::OS_ERROR))?
            .map_err(|refusal| Stop::Refused(refusal.0))?;
        Ok(())
    }

    /// Receives the data fork of `len` bytes into `file`, then the empty resource fork.
    async fn receive_forks(
        &mut self,
        len: u64,
        file: &mut tokio::fs::File,
    ) -> std::result::Result<(), Stop> {
        self.receive_fork(len, file).await?;
        self.receive_fork(0, &mut tokio::io::sink()).await
    }

    /// Receives one 417 Upload File (D), which must hold `len` bytes, into `out`.
    ///
    /// Requests that come before it get their answers.
    async fn receive_fork(
        &mut self,
        len: u64,
        out: &mut (impl AsyncWrite + Unpin),
    ) -> std::result::Result<(), Stop> {
        let header = loop {
            let frame = tokio::select! {
                frame = self.stream.next() => frame,
                out = self.rx.recv() => if closes(out.as_ref()) {
                    return Err(Stop::Closed);
                } else {
                    continue;
                },
            };
            match frame {
                None | Some(Err(kdx_codec::Error::Truncated)) => return Err(Stop::Closed),
                Some(Err(err)) => return Err(err.into()),
                Some(Ok(Frame::DataHeader(header))) => break header,
                Some(Ok(Frame::Message(header, payload))) => {
                    if let Incoming::Request(request) = header.classify() {
                        self.mark_active(request.kind());
                        self.answer(request, &payload, true).await?;
                    }
                }
                Some(Ok(Frame::Data(_))) => return Err(Stop::Refused(ErrorCode::BAD_DATA)),
            }
        };
        if header.kind != MessageType::UPLOAD_FILE_DATA || header.len != len {
            return Err(Stop::Refused(ErrorCode::BAD_DATA));
        }
        let mut left = len;
        while left > 0 {
            let frame = tokio::select! {
                frame = self.stream.next() => frame,
                out = self.rx.recv() => if closes(out.as_ref()) {
                    return Err(Stop::Closed);
                } else {
                    continue;
                },
            };
            match frame {
                Some(Ok(Frame::Data(data))) => {
                    out.write_all(&data).await?;
                    self.ctx.state.add_progress(self.own, data.len() as u64);
                    left -= data.len() as u64;
                }
                None | Some(Err(kdx_codec::Error::Truncated)) => return Err(Stop::Closed),
                Some(Err(err)) => return Err(err.into()),
                Some(Ok(_)) => return Err(Stop::Refused(ErrorCode::BAD_DATA)),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use kdx_proto::msg::transfer::{DownloadFile, FileStrings, UploadFile, UploadReply};

    use super::*;
    use crate::files::{FileStore, DEFAULT_BASE};
    use crate::testing::{self, TempDir, TestClient};
    use crate::{Providers, Server};

    /// A server whose base folder holds 20 small files, and `big`, which the test's stream cannot hold.
    fn server(dir: &TempDir) -> Server {
        let store = FileStore::open(dir.0.join("Bases"), dir.0.join("Trash")).unwrap();
        let base = store.bases().join(DEFAULT_BASE);
        for n in 0..20 {
            std::fs::write(base.join(format!("file {n}")), "").unwrap();
        }
        std::fs::write(base.join("big"), [0; 0x1_0000]).unwrap();
        testing::server_with(Providers {
            files: Some(store),
            ..Providers::kdx(b"")
        })
    }

    #[tokio::test(start_paused = true)]
    async fn a_transfer_whose_client_does_not_read_ends_with_its_user() {
        let dir = TempDir::new("transfer-stalled");
        let download = DownloadFile {
            path: FilePath::new(["big"]),
            ..DownloadFile::default()
        };
        let download = download.encode().unwrap();
        let list = FilePath::default().encode().unwrap();
        for (kind, payload) in [
            (MessageType::DOWNLOAD_FILE, &download),
            (MessageType::GET_FILE_LIST, &list),
        ] {
            for shutdown in [false, true] {
                let server = server(&dir);
                let state = server.state();
                let user = TestClient::login(&server, b"admin").await;
                let mut transfer = TestClient::attach(&server, &user).await;
                transfer.send(kind, payload).await;
                // Once the first byte is there, the rest does not fit.
                transfer.framed.get_mut().read_u8().await.unwrap();
                let start = Instant::now();
                if shutdown {
                    state.shutdown();
                } else {
                    state.close(user.user_id);
                }
                transfer.serving.await.unwrap();
                assert_eq!(start.elapsed(), std::time::Duration::ZERO);
                if kind == MessageType::DOWNLOAD_FILE {
                    let records = state.lock().history.records();
                    let last = records.last().unwrap();
                    assert_eq!(last.kind, MessageType::HISTORY_ABORT_FILE_DOWNLOAD);
                    assert_eq!(last.path, FilePath::new(["big"]));
                }
            }
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_second_upload_waits_for_the_first_to_end_and_then_resumes_it() {
        let dir = TempDir::new("transfer-two-uploads");
        let server = server(&dir);
        let place = dir.0.join("Bases").join(DEFAULT_BASE).join("up.bin");
        let upload = UploadFile {
            data_size: 0x1800,
            strings: FileStrings {
                name: b"up.bin".to_vec(),
                ..FileStrings::default()
            },
            ..UploadFile::default()
        };
        let upload = upload.encode().unwrap();
        let user = TestClient::login(&server, b"admin").await;
        let mut first = TestClient::attach(&server, &user).await;
        let mut second = TestClient::attach(&server, &user).await;

        let (kind, _) = first.request(MessageType::UPLOAD_FILE, &upload).await;
        assert_eq!(kind, MessageType::UPLOAD_FILE_REPLY);
        first.send_data(0x1800, &[b'x'; 0x1200]).await;
        let (_, refused) = second.request(MessageType::UPLOAD_FILE, &upload).await;
        let expected = handlers::error(ErrorCode::NAME_EXISTS, MessageType::UPLOAD_FILE);
        assert_eq!(refused, expected);

        drop(first.framed);
        first.serving.await.unwrap();
        let (_, reply) = second.request(MessageType::UPLOAD_FILE, &upload).await;
        assert_eq!(UploadReply::decode(&reply).unwrap().data_offset, 0x1200);
        second.send_data(0x800, &[b'y'; 0x800]).await;
        second.send_data(0, &[]).await;
        let (kind, _) = second.recv().await.unwrap();
        assert_eq!(kind, MessageType::UPLOAD_FILE_COMPLETE);
        let file = std::fs::read(place).unwrap();
        assert!(file == [[b'x'; 0x800], [b'x'; 0x800], [b'y'; 0x800]].concat());
    }
}
