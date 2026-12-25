//! An async KDX client on tokio.
//!
//! [`Client::login`] logs in and offers typed requests, and [`TrackerClient::login`]
//! does the same for a tracker. Underneath, [`Connection::connect`] runs the
//! handshake and returns a connection that sends and receives raw session
//! messages through `kdx-codec`.
//!
//! Each of them connects over TCP. Its `_over` function takes a connected
//! stream instead, such as a proxy's tunnel or [`tokio::io::duplex`].

use anyhow::{bail, Context, Result};
use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use kdx_codec::{Frame, Handshake, HandshakeCodec, SessionCodec};
use kdx_proto::handshake::{
    Hello, Proof, CLIENT_SUB_VERSION, NONCE_LEN, SUB_PROTOCOL_KDX, VERSION,
};
use kdx_proto::msg::user::UserId;
use kdx_proto::session::{Header, MessageType, Txids};
use kdx_proto::{AccountKey, ChallengeTable};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpStream, ToSocketAddrs};
use tokio_util::codec::Framed;

mod client;
#[cfg(test)]
mod tests;
mod tracker;

pub use client::{Client, Event, ServerError};
pub use tracker::TrackerClient;

/// The earlier name of [`TrackerClient`].
#[deprecated(note = "use `TrackerClient`")]
pub type Tracker<S = TcpStream> = TrackerClient<S>;

/// Login details for [`Connection::connect`].
#[derive(Debug, Clone, Default)]
pub struct Login {
    /// Account login; empty for a guest login.
    pub name: Vec<u8>,
    /// Account password; empty for a guest login.
    pub password: Vec<u8>,
}

/// An authenticated connection to a KDX server.
///
/// It runs over TCP unless it was given another stream.
#[derive(Debug)]
pub struct Connection<S = TcpStream> {
    framed: Framed<S, SessionCodec>,
    txids: Txids,
    /// The server's hello.
    pub server_hello: Hello,
}

impl Connection {
    /// Connects over TCP and runs the handshake.
    pub async fn connect(
        addr: impl ToSocketAddrs,
        login: &Login,
        table: &ChallengeTable,
    ) -> Result<Self> {
        Self::connect_over(open_tcp(addr).await?, login, table).await
    }

    /// Opens a second connection on behalf of a logged-in user, as file
    /// transfers do.
    ///
    /// `user_id` and `session_key` come from the user's 105 Server Info.
    pub async fn attach(
        addr: impl ToSocketAddrs,
        user_id: UserId,
        session_key: &AccountKey,
        table: &ChallengeTable,
    ) -> Result<Self> {
        Self::attach_over(open_tcp(addr).await?, user_id, session_key, table).await
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> Connection<S> {
    /// Runs the handshake over `stream`, which is already connected and has carried nothing yet.
    ///
    /// A TCP stream should have [`TcpStream::set_nodelay`] set, as [`Self::connect`] does.
    pub async fn connect_over(stream: S, login: &Login, table: &ChallengeTable) -> Result<Self> {
        let key = AccountKey::from_password(&login.password);
        let responses = Responses::Table(table.clone());
        Self::handshake(stream, login.name.clone(), key, &responses).await
    }

    /// Runs the handshake of [`Self::attach`] over `stream`, as [`Self::connect_over`] does.
    pub async fn attach_over(
        stream: S,
        user_id: UserId,
        session_key: &AccountKey,
        table: &ChallengeTable,
    ) -> Result<Self> {
        let responses = Responses::Table(table.clone());
        Self::attach_with(stream, user_id, session_key, &responses).await
    }

    async fn attach_with(
        stream: S,
        user_id: UserId,
        session_key: &AccountKey,
        responses: &Responses,
    ) -> Result<Self> {
        let mut name = vec![0];
        name.extend_from_slice(&user_id.0.to_be_bytes());
        Self::handshake(stream, name, session_key.clone(), responses).await
    }

    async fn handshake(
        stream: S,
        name: Vec<u8>,
        key: AccountKey,
        responses: &Responses,
    ) -> Result<Self> {
        let mut framed = Framed::new(stream, HandshakeCodec::new());

        let hello = Hello {
            sub_protocol: SUB_PROTOCOL_KDX,
            version: VERSION,
            sub_version: CLIENT_SUB_VERSION,
            challenge: random_u32()? as u16 % responses.offsets(),
            nonce: random_bytes()?,
            name,
        };
        framed
            .send(Handshake::Hello {
                hello: hello.clone(),
                key: random_u32()?,
            })
            .await?;

        let server_hello = match framed.next().await.context("reading server hello")?? {
            Handshake::Hello { hello, .. } => hello,
            Handshake::Proof(_) => unreachable!("the codec reads a hello first"),
        };
        let response = responses
            .response(server_hello.challenge)
            .context("server challenge out of range")?;
        framed
            .send(Handshake::Proof(Proof::new_ok(
                &key,
                &server_hello.nonce,
                response,
            )))
            .await?;

        let Handshake::Proof(proof) = framed.next().await.context("reading server proof")?? else {
            unreachable!("the codec reads a proof after the hello");
        };
        let expected = responses
            .response(hello.challenge)
            .expect("challenge in range");
        proof
            .verify(&key, &hello.nonce, &expected)
            .context("server proof")?;

        Ok(Self {
            framed: framed.map_codec(|_| SessionCodec::client(&key)),
            txids: Txids::new(random_u32()?),
            server_hello,
        })
    }

    /// Sends a request and returns its transaction ID.
    ///
    /// If this is dropped before it finishes, the request may or may not go
    /// out. The connection stays usable, and any bytes left over go out first
    /// with the next send.
    pub async fn send(&mut self, kind: MessageType, payload: &[u8]) -> Result<u32> {
        let header = self.txids.next(kind);
        let payload = Bytes::copy_from_slice(payload);
        self.framed.send(Frame::Message(header, payload)).await?;
        Ok(header.txid)
    }

    /// Receives the next message.
    ///
    /// This is cancel-safe, so it can run under [`tokio::time::timeout`].
    pub async fn recv(&mut self) -> Result<(Header, Vec<u8>)> {
        match self.next_frame().await? {
            Frame::Message(header, payload) => Ok((header, payload.into())),
            Frame::DataHeader(header) => bail!("unexpected {} data stream", header.kind),
            Frame::Data(_) => bail!("unexpected transfer data"),
        }
    }

    /// Receives a transfer data header and streams its data into `sink`.
    ///
    /// The data is framed like a message, but its length can exceed the cap on
    /// normal payloads, so it comes in chunks rather than all at once.
    ///
    /// This is not cancel-safe: if it is dropped, the connection can't be used again.
    pub async fn recv_data(&mut self, sink: &mut (impl AsyncWrite + Unpin)) -> Result<Header> {
        let header = self.recv_data_header().await?;
        self.recv_data_body(&header, sink).await?;
        Ok(header)
    }

    /// Receives a transfer data header; its data must then go to [`Self::recv_data_body`].
    ///
    /// This is cancel-safe.
    pub async fn recv_data_header(&mut self) -> Result<Header> {
        match self.next_frame().await? {
            Frame::DataHeader(header) => Ok(header),
            Frame::Message(header, _) => bail!("expected transfer data, got {}", header.kind),
            Frame::Data(_) => bail!("transfer data without a header"),
        }
    }

    /// Streams the data that follows `header` into `sink`.
    ///
    /// This is not cancel-safe: if it is dropped, the connection can't be used again.
    pub async fn recv_data_body(
        &mut self,
        header: &Header,
        sink: &mut (impl AsyncWrite + Unpin),
    ) -> Result<()> {
        let mut left = header.len;
        while left > 0 {
            let Frame::Data(chunk) = self.next_frame().await? else {
                bail!("transfer data ended {left} bytes early");
            };
            sink.write_all(&chunk).await?;
            left -= chunk.len() as u64;
        }
        sink.flush().await?;
        Ok(())
    }

    /// Sends a transfer data header for `len` bytes, then the bytes from `source`.
    ///
    /// This is not cancel-safe: if it is dropped, the connection can't be used again.
    pub async fn send_data(
        &mut self,
        kind: MessageType,
        len: u64,
        source: &mut (impl AsyncRead + Unpin),
    ) -> Result<u32> {
        let header = Header {
            len,
            ..self.txids.next(kind)
        };
        self.framed.feed(Frame::DataHeader(header)).await?;
        let mut left = len;
        let mut chunk = vec![0; DATA_CHUNK];
        while left > 0 {
            let n = left.min(DATA_CHUNK as u64) as usize;
            source
                .read_exact(&mut chunk[..n])
                .await
                .context("reading upload source")?;
            self.framed
                .feed(Frame::Data(Bytes::copy_from_slice(&chunk[..n])))
                .await?;
            left -= n as u64;
        }
        self.framed.flush().await?;
        Ok(header.txid)
    }

    async fn next_frame(&mut self) -> Result<Frame> {
        Ok(self.framed.next().await.context("connection closed")??)
    }
}

/// Connects over TCP, without the delay that Nagle's algorithm adds to small messages.
async fn open_tcp(addr: impl ToSocketAddrs) -> Result<TcpStream> {
    let stream = TcpStream::connect(addr).await.context("connecting")?;
    stream.set_nodelay(true)?;
    Ok(stream)
}

/// Bytes of upload data read from the source at a time.
const DATA_CHUNK: usize = 0x10000;

/// Where the handshake gets its challenge responses.
#[derive(Debug, Clone)]
enum Responses {
    Table(ChallengeTable),
}

impl Responses {
    fn offsets(&self) -> u16 {
        match self {
            Self::Table(table) => table.offsets(),
        }
    }

    fn response(&self, offset: u16) -> Option<[u8; kdx_proto::challenge::RESPONSE_LEN]> {
        match self {
            Self::Table(table) => table.response(offset),
        }
    }
}

fn random_bytes<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|err| anyhow::anyhow!("random: {err}"))?;
    Ok(bytes)
}

fn random_u32() -> Result<u32> {
    Ok(u32::from_be_bytes(random_bytes()?))
}

const _: () = assert!(NONCE_LEN == 12);
