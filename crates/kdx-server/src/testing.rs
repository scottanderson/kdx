//! A client over an in-memory stream, for tests that control what it reads and the clock.

use std::net::SocketAddr;
use std::path::PathBuf;

use futures_util::{SinkExt, StreamExt};
use kdx_codec::{Frame, Handshake, HandshakeCodec, SessionCodec};
use kdx_proto::handshake::{Hello, Proof, CLIENT_SUB_VERSION, SUB_PROTOCOL_KDX, VERSION};
use kdx_proto::msg::user::UserId;
use kdx_proto::session::{Header, Txids};
use kdx_proto::{AccountKey, ChallengeTable, MessageType};
use tokio::io::DuplexStream;
use tokio::task::JoinHandle;
use tokio_util::codec::Framed;

use crate::{Providers, Server, ServerConfig};

/// How many bytes the stream holds before a write waits.
const BUFFER: usize = 0x400;

/// The address of a client that names none.
const PEER: &str = "192.0.2.1:5";

/// A server with an `admin` without a password.
pub(crate) fn server() -> Server {
    server_with(Providers::kdx(b""))
}

pub(crate) fn server_with(providers: Providers) -> Server {
    Server::new(
        ServerConfig::default(),
        providers,
        ChallengeTable::default(),
    )
    .unwrap()
}

/// A connection that passed the handshake.
pub(crate) struct TestClient {
    pub framed: Framed<DuplexStream, SessionCodec>,
    /// The server's side, which ends with the connection.
    pub serving: JoinHandle<()>,
    pub user_id: UserId,
    txids: Txids,
}

impl TestClient {
    /// Logs in to `server` as account `name`, which has no password.
    pub(crate) async fn login(server: &Server, name: &[u8]) -> Self {
        Self::login_from(PEER, server, name).await
    }

    /// Logs in from address `peer`.
    pub(crate) async fn login_from(peer: &str, server: &Server, name: &[u8]) -> Self {
        let key = AccountKey::from_password(b"");
        let peer = peer.parse().unwrap();
        let mut client = Self::connect(server, peer, name.to_vec(), &key).await;
        // The server answers the handshake just before it logs the user in.
        client.request(MessageType::PING, &[]).await;
        client.user_id = server.state().users().last().unwrap().user_id;
        client
    }

    /// A transfer connection of `user`, who counts as having sent 100 Set Identity.
    pub(crate) async fn attach(server: &Server, user: &Self) -> Self {
        let state = server.state();
        let parent = state.update_user(user.user_id, |u| u.identified = true);
        let parent = parent.expect("the user is connected");
        let mut name = vec![0];
        name.extend_from_slice(&user.user_id.0.to_be_bytes());
        Self::connect(server, parent.address, name, &parent.session_key).await
    }

    async fn connect(server: &Server, peer: SocketAddr, name: Vec<u8>, key: &AccountKey) -> Self {
        let (ours, theirs) = tokio::io::duplex(BUFFER);
        let serving = tokio::spawn({
            let server = server.clone();
            async move { server.serve(theirs, peer).await }
        });
        let mut framed = Framed::new(ours, HandshakeCodec::new());
        let hello = Hello {
            sub_protocol: SUB_PROTOCOL_KDX,
            version: VERSION,
            sub_version: CLIENT_SUB_VERSION,
            challenge: 5,
            nonce: [1; 12],
            name,
        };
        framed
            .send(Handshake::Hello { hello, key: 0 })
            .await
            .unwrap();
        let Some(Ok(Handshake::Hello { hello, .. })) = framed.next().await else {
            panic!("no hello");
        };
        let table = ChallengeTable::default();
        let response = table.response(hello.challenge).unwrap();
        let proof = Proof::new_ok(key, &hello.nonce, response);
        framed.send(Handshake::Proof(proof)).await.unwrap();
        framed.next().await.unwrap().expect("a proof");
        Self {
            framed: framed.map_codec(|_| SessionCodec::client(key)),
            serving,
            user_id: UserId(0),
            txids: Txids::new(1),
        }
    }

    pub(crate) async fn send(&mut self, kind: MessageType, payload: &[u8]) {
        let message = Frame::Message(self.txids.next(kind), payload.to_vec().into());
        self.framed.send(message).await.unwrap();
    }

    /// Starts a 417 Upload File (D) of `len` bytes, and sends the first of them.
    pub(crate) async fn send_data(&mut self, len: u64, data: &[u8]) {
        let header = Header {
            len,
            ..self.txids.next(MessageType::UPLOAD_FILE_DATA)
        };
        self.framed.send(Frame::DataHeader(header)).await.unwrap();
        for block in data.chunks(0x100) {
            let data = Frame::Data(block.to_vec().into());
            self.framed.send(data).await.unwrap();
        }
    }

    /// The next message, or `None` when the server closed.
    pub(crate) async fn recv(&mut self) -> Option<(MessageType, Vec<u8>)> {
        match self.framed.next().await?.unwrap() {
            Frame::Message(header, payload) => Some((header.kind, payload.into())),
            frame => panic!("unexpected {frame:?}"),
        }
    }

    /// Sends a request and returns the next message.
    pub(crate) async fn request(
        &mut self,
        kind: MessageType,
        payload: &[u8],
    ) -> (MessageType, Vec<u8>) {
        self.send(kind, payload).await;
        self.recv().await.expect("an answer")
    }
}

/// A folder that goes with the test.
pub(crate) struct TempDir(pub PathBuf);

impl TempDir {
    /// An empty folder; `name` keeps it apart from those of other tests.
    pub(crate) fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("kdx-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
