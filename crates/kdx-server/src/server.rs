//! The server: a listener and a session per connection.

use std::net::SocketAddr;
use std::sync::Arc;

use kdx_proto::ChallengeTable;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, ToSocketAddrs};

use crate::config::ServerConfig;
use crate::providers::Providers;
use crate::session;
use crate::state::SharedState;

/// A KDX server.
///
/// ```no_run
/// # async fn run(table: kdx_proto::ChallengeTable) -> std::io::Result<()> {
/// use kdx_server::{Providers, Server, ServerConfig};
///
/// let server = Server::new(ServerConfig::default(), Providers::kdx(b"secret"), table);
/// let mut events = server.state().subscribe();
/// tokio::spawn(async move {
///     while let Ok(event) = events.recv().await {
///         println!("{event:?}");
///     }
/// });
/// server.run("0.0.0.0:10700").await
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct Server {
    state: Arc<SharedState>,
}

impl Server {
    /// A server with `config` and `providers` that proves itself with `table`.
    ///
    /// The strings in `config` must keep to their limits, which only
    /// [`SharedState::set_config`] checks.
    pub fn new(config: ServerConfig, providers: Providers, table: ChallengeTable) -> Self {
        Self {
            state: Arc::new(SharedState::new(config, providers, table)),
        }
    }

    /// The shared state, for an application to watch and control the server.
    pub const fn state(&self) -> &Arc<SharedState> {
        &self.state
    }

    /// Listens on `addr` and serves until [`SharedState::shutdown`].
    pub async fn run(&self, addr: impl ToSocketAddrs) -> std::io::Result<()> {
        self.run_on(TcpListener::bind(addr).await?).await
    }

    /// Serves the connections of `listener` until [`SharedState::shutdown`].
    ///
    /// It stops taking connections at [`SharedState::stop_listening`].
    pub async fn run_on(&self, listener: TcpListener) -> std::io::Result<()> {
        tracing::info!("listening on {}", listener.local_addr()?);
        let mut closing = self.state.closing_signal();
        loop {
            tokio::select! {
                accepted = listener.accept() => {
                    let (stream, peer) = match accepted {
                        Ok(accepted) => accepted,
                        Err(err) => {
                            tracing::warn!("accept: {err}");
                            continue;
                        }
                    };
                    let _ = stream.set_nodelay(true);
                    let server = self.clone();
                    tokio::spawn(async move { server.serve(stream, peer).await });
                }
                _ = closing.wait_for(|&closing| closing) => break,
            }
        }
        drop(listener);
        let _ = self.state.shutdown_signal().wait_for(|&down| down).await;
        Ok(())
    }

    /// Serves one connection from `peer` to its end, over any stream.
    pub async fn serve<S>(&self, stream: S, peer: SocketAddr)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send,
    {
        session::serve(self.state.clone(), stream, peer).await;
    }
}
