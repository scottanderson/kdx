//! The server's side of the handshake.

use futures_util::{SinkExt, StreamExt};
use kdx_codec::{Handshake, HandshakeCodec};
use kdx_proto::handshake::{Hello, Proof, Status, VERSION};
use kdx_proto::{AccountKey, ChallengeTable};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_util::codec::Framed;

/// How a server answers a connecting client.
///
/// ```no_run
/// # async fn run(stream: tokio::io::DuplexStream, key: kdx_proto::AccountKey) {
/// use kdx_codec::SessionCodec;
/// use kdx_proto::handshake::{SERVER_SUB_VERSION, SUB_PROTOCOL_KDX};
/// use kdx_proto::ChallengeTable;
/// use kdx_server::Acceptor;
///
/// let table = ChallengeTable::default();
/// let acceptor = Acceptor {
///     sub_protocol: SUB_PROTOCOL_KDX,
///     sub_version: SERVER_SUB_VERSION,
///     table: &table,
///     reject: None,
/// };
/// let accepted = acceptor.accept(stream, |_client| Ok(Some(key))).await.unwrap();
/// let session = accepted.framed.map_codec(|_| SessionCodec::server(&accepted.key));
/// # }
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Acceptor<'a> {
    /// The sub-protocol of the server's hello, such as `SUB_PROTOCOL_KDX`.
    pub sub_protocol: [u8; 4],
    /// The sub-version of the server's hello.
    pub sub_version: u8,
    /// The table that the server's challenge and its response to the client's come from.
    pub table: &'a ChallengeTable,
    /// The proof status for a failed login; `None` closes the connection without a proof.
    pub reject: Option<Status>,
}

/// A client that passed the handshake.
#[derive(Debug)]
pub struct Accepted<S> {
    /// The connection; switch it to a session codec with `map_codec`.
    pub framed: Framed<S, HandshakeCodec>,
    /// The client's hello.
    pub client: Hello,
    /// The key that the client's proof matched.
    pub key: AccountKey,
}

/// Why a handshake failed.
#[derive(Debug, thiserror::Error)]
pub enum AcceptError {
    /// The stream or the codec failed.
    #[error(transparent)]
    Codec(#[from] kdx_codec::Error),
    /// The client closed the connection.
    #[error("closed during the handshake")]
    Closed,
    /// The key lookup refused the client's hello; the client got this status.
    #[error("refused login \"{}\" with status {status:?}", .client.name.escape_ascii())]
    Refused {
        /// The client's hello.
        client: Hello,
        /// The status sent.
        status: Status,
    },
    /// The login is unknown, its proof does not match, or the client echoed the server's nonce.
    #[error("login \"{}\" failed", .client.name.escape_ascii())]
    LoginFailed {
        /// The client's hello.
        client: Hello,
    },
}

impl Acceptor<'_> {
    /// Runs the handshake.
    ///
    /// After the server's hello, `key_for` sees the client's hello. It
    /// returns the account's key, `Ok(None)` for an unknown login, or a
    /// status that refuses the hello before the client's proof.
    pub async fn accept<S, F>(&self, stream: S, key_for: F) -> Result<Accepted<S>, AcceptError>
    where
        S: AsyncRead + AsyncWrite + Unpin,
        F: FnOnce(&Hello) -> Result<Option<AccountKey>, Status>,
    {
        let mut framed = Framed::new(stream, HandshakeCodec::new());
        let Handshake::Hello { hello: client, .. } = next(&mut framed).await? else {
            unreachable!("the codec reads a hello first");
        };
        let ours = Hello {
            sub_protocol: self.sub_protocol,
            version: VERSION,
            sub_version: self.sub_version,
            challenge: u16::from_be_bytes(random()) % self.table.offsets(),
            nonce: random(),
            name: Vec::new(),
        };
        let key = u32::from_be_bytes(random());
        framed
            .send(Handshake::Hello {
                hello: ours.clone(),
                key,
            })
            .await?;
        let key = match key_for(&client) {
            Ok(key) => key,
            Err(status) => {
                framed
                    .send(Handshake::Proof(Proof::new_error(&client.nonce, status)))
                    .await?;
                return Err(AcceptError::Refused { client, status });
            }
        };

        let Handshake::Proof(proof) = next(&mut framed).await? else {
            unreachable!("the codec reads a proof after the hello");
        };
        let expected = self
            .table
            .response(ours.challenge)
            .expect("challenge in range");
        let key = key
            .filter(|key| proof.verify(key, &ours.nonce, &expected).is_ok())
            .filter(|_| client.nonce != ours.nonce);
        let (Some(key), Some(response)) = (key, self.table.response(client.challenge)) else {
            if let Some(status) = self.reject {
                framed
                    .send(Handshake::Proof(Proof::new_error(&client.nonce, status)))
                    .await?;
            }
            return Err(AcceptError::LoginFailed { client });
        };
        framed
            .send(Handshake::Proof(Proof::new_ok(
                &key,
                &client.nonce,
                response,
            )))
            .await?;
        Ok(Accepted {
            framed,
            client,
            key,
        })
    }
}

async fn next<S>(framed: &mut Framed<S, HandshakeCodec>) -> Result<Handshake, AcceptError>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    match framed.next().await {
        Some(Ok(item)) => Ok(item),
        None | Some(Err(kdx_codec::Error::Truncated)) => Err(AcceptError::Closed),
        Some(Err(err)) => Err(err.into()),
    }
}

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("system random source");
    bytes
}
