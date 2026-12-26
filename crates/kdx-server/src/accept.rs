//! The server's side of the handshake.

use futures_util::{SinkExt, StreamExt};
use kdx_codec::{Handshake, HandshakeCodec};
use kdx_proto::handshake::{
    Hello, Proof, ProofStatus, SERVER_SUB_VERSION, SUB_PROTOCOL_KDX, VERSION,
};
use kdx_proto::{AccountKey, ChallengeTable};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio_util::codec::Framed;

use crate::random::random;

/// How a server answers a connecting client.
///
/// [`Acceptor::new`] answers as KDX Server 1.620 does; the `with_` methods
/// change that for a tracker, a GConsole, or a test peer.
///
/// ```no_run
/// # async fn run(stream: tokio::io::DuplexStream, key: kdx_proto::AccountKey) {
/// use kdx_codec::SessionCodec;
/// use kdx_proto::ChallengeTable;
/// use kdx_server::Acceptor;
///
/// let table = ChallengeTable::default();
/// let acceptor = Acceptor::new(&table);
/// let accepted = acceptor.accept(stream, |_client| Ok(Some(key))).await.unwrap();
/// let session = accepted.framed.map_codec(|_| SessionCodec::server(&accepted.key));
/// # }
/// ```
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct Acceptor<'a> {
    /// The sub-protocol of the server's hello, such as `SUB_PROTOCOL_KDX`.
    pub sub_protocol: [u8; 4],
    /// The sub-version of the server's hello.
    pub sub_version: u8,
    /// The table that the server's challenge and its response to the client's come from.
    pub table: &'a ChallengeTable,
    /// The proof status for a failed login; `None` closes the connection without a proof.
    pub reject: Option<ProofStatus>,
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
#[non_exhaustive]
pub enum AcceptError {
    /// The stream or the codec failed.
    #[error(transparent)]
    Codec(#[from] kdx_codec::Error),
    /// The system gave no random bytes for the server's hello.
    #[error("no random bytes for the hello")]
    Random(#[source] std::io::Error),
    /// The client closed the connection.
    #[error("closed during the handshake")]
    Closed,
    /// The key lookup refused the client's hello; the client got this status.
    #[error("refused login \"{}\" with status {status:?}", .client.name.escape_ascii())]
    Refused {
        /// The client's hello.
        client: Hello,
        /// The status sent.
        status: ProofStatus,
    },
    /// The login is unknown, its proof does not match, or the client echoed the server's nonce.
    #[error("login \"{}\" failed", .client.name.escape_ascii())]
    LoginFailed {
        /// The client's hello.
        client: Hello,
    },
}

/// A handshake waiting for the account's key, after the server's hello.
///
/// [`Acceptor::begin`] returns it, so the key can come from an async lookup.
#[derive(Debug)]
pub struct Pending<'a, S> {
    acceptor: Acceptor<'a>,
    framed: Framed<S, HandshakeCodec>,
    client: Hello,
    ours: Hello,
}

impl<'a> Acceptor<'a> {
    /// An acceptor with the hello of a KDX server, `%KDX` and [`SERVER_SUB_VERSION`],
    /// that closes the connection on a failed login.
    pub const fn new(table: &'a ChallengeTable) -> Self {
        Self {
            sub_protocol: SUB_PROTOCOL_KDX,
            sub_version: SERVER_SUB_VERSION,
            table,
            reject: None,
        }
    }

    /// Sends `sub_protocol` in the server's hello.
    #[must_use]
    pub const fn with_sub_protocol(self, sub_protocol: [u8; 4]) -> Self {
        Self {
            sub_protocol,
            ..self
        }
    }

    /// Sends `sub_version` in the server's hello.
    #[must_use]
    pub const fn with_sub_version(self, sub_version: u8) -> Self {
        Self {
            sub_version,
            ..self
        }
    }

    /// Answers a failed login with a proof that has `status`.
    #[must_use]
    pub const fn with_reject(self, status: ProofStatus) -> Self {
        Self {
            reject: Some(status),
            ..self
        }
    }

    /// Runs the handshake.
    ///
    /// After the server's hello, `key_for` sees the client's hello. It
    /// returns the account's key, `Ok(None)` for an unknown login, or a
    /// status that refuses the hello before the client's proof.
    pub async fn accept<S, F>(&self, stream: S, key_for: F) -> Result<Accepted<S>, AcceptError>
    where
        S: AsyncRead + AsyncWrite + Unpin,
        F: FnOnce(&Hello) -> Result<Option<AccountKey>, ProofStatus>,
    {
        let pending = self.begin(stream).await?;
        let key = key_for(pending.client());
        pending.finish(key).await
    }

    /// Reads the client's hello and sends the server's.
    pub async fn begin<S>(&self, stream: S) -> Result<Pending<'a, S>, AcceptError>
    where
        S: AsyncRead + AsyncWrite + Unpin,
    {
        let mut framed = Framed::new(stream, HandshakeCodec::new());
        let Handshake::Hello { hello: client, .. } = next(&mut framed).await? else {
            unreachable!("the codec reads a hello first");
        };
        let ours = Hello {
            sub_protocol: self.sub_protocol,
            version: VERSION,
            sub_version: self.sub_version,
            challenge: u16::from_be_bytes(random().map_err(AcceptError::Random)?)
                % self.table.offsets(),
            nonce: random().map_err(AcceptError::Random)?,
            name: Vec::new(),
        };
        let key = u32::from_be_bytes(random().map_err(AcceptError::Random)?);
        framed
            .send(Handshake::Hello {
                hello: ours.clone(),
                key,
            })
            .await?;
        Ok(Pending {
            acceptor: *self,
            framed,
            client,
            ours,
        })
    }
}

impl<S> Pending<'_, S>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    /// The client's hello.
    pub const fn client(&self) -> &Hello {
        &self.client
    }

    /// Checks the client's proof against `key` and answers it.
    ///
    /// `key` is the account's key, `Ok(None)` for an unknown login, or a
    /// status that refuses the hello before the client's proof.
    pub async fn finish(
        self,
        key: Result<Option<AccountKey>, ProofStatus>,
    ) -> Result<Accepted<S>, AcceptError> {
        let Self {
            acceptor,
            mut framed,
            client,
            ours,
        } = self;
        let key = match key {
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
        let expected = acceptor
            .table
            .response(ours.challenge)
            .expect("challenge in range");
        let key = key
            .filter(|key| proof.verify(key, &ours.nonce, &expected).is_ok())
            .filter(|_| client.nonce != ours.nonce);
        let (Some(key), Some(response)) = (key, acceptor.table.response(client.challenge)) else {
            if let Some(status) = acceptor.reject {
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
