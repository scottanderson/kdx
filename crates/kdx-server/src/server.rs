//! The server: a listener and a session per connection.

use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use kdx_proto::ChallengeTable;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpListener, ToSocketAddrs};

use crate::config::ServerConfig;
use crate::error::StartError;
use crate::providers::Providers;
use crate::session;
use crate::state::SharedState;

/// How long to wait after a failed accept, which fails again at once when no file descriptor is free.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

/// A KDX server.
///
/// ```no_run
/// # async fn run(table: kdx_proto::ChallengeTable) -> Result<(), Box<dyn std::error::Error>> {
/// use kdx_server::{Providers, Server, ServerConfig};
///
/// let server = Server::new(ServerConfig::default(), Providers::kdx(b"secret"), table)?;
/// let mut events = server.state().subscribe();
/// tokio::spawn(async move {
///     while let Ok(event) = events.recv().await {
///         println!("{event:?}");
///     }
/// });
/// server.run("0.0.0.0:10700").await?;
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone)]
pub struct Server {
    state: Arc<SharedState>,
}

impl Server {
    /// A server with `config` and `providers` that proves itself with `table`.
    ///
    /// `config` holds the settings of a server that has kept none yet; the ones
    /// that [`SettingsProvider::load`](crate::settings::SettingsProvider::load)
    /// returns go over it. It refuses the settings that
    /// [`SharedState::set_config`] refuses, and it fails if a provider can't
    /// read the records the server starts with.
    pub fn new(
        config: ServerConfig,
        providers: Providers,
        table: ChallengeTable,
    ) -> Result<Self, StartError> {
        let state = SharedState::new(config, providers, table)?;
        Ok(Self {
            state: Arc::new(state),
        })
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
        self.accept_from(|| async {
            let (stream, peer) = listener.accept().await?;
            let _ = stream.set_nodelay(true);
            Ok((stream, peer))
        })
        .await;
        drop(listener);
        let _ = self.state.shutdown_signal().wait_for(|&down| down).await;
        Ok(())
    }

    /// Serves the connections that `accept` gives until [`SharedState::stop_listening`].
    async fn accept_from<S, F>(&self, mut accept: impl FnMut() -> F)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
        F: Future<Output = std::io::Result<(S, SocketAddr)>>,
    {
        let mut closing = self.state.closing_signal();
        let accepting = async {
            loop {
                match accept().await {
                    Ok((stream, peer)) => {
                        // The list has the connection before the next event, so a shutdown counts it.
                        if let Some(admitted) = session::admit(&self.state, peer) {
                            tokio::spawn(session::serve(stream, admitted));
                        }
                    }
                    Err(err) => {
                        tracing::warn!("accept: {err}");
                        tokio::time::sleep(ACCEPT_RETRY).await;
                    }
                }
            }
        };
        tokio::select! {
            () = accepting => {}
            _ = closing.wait_for(|&closing| closing) => {}
        }
    }

    /// Serves one connection from `peer` to its end, over any stream.
    ///
    /// An IPv4-mapped IPv6 address, as a dual-stack listener gives, counts as its IPv4 address.
    pub async fn serve<S>(&self, stream: S, peer: SocketAddr)
    where
        S: AsyncRead + AsyncWrite + Unpin + Send,
    {
        if let Some(admitted) = session::admit(&self.state, peer) {
            session::serve(stream, admitted).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use tokio::io::DuplexStream;
    use tokio::time::timeout;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_failing_accept_waits_and_still_sees_the_close() {
        let table = ChallengeTable::default();
        let server = Server::new(ServerConfig::default(), Providers::kdx(b""), table).unwrap();
        let tries = Cell::new(0);
        let mut accepting = std::pin::pin!(server.accept_from(|| async {
            tries.set(tries.get() + 1);
            Err::<(DuplexStream, SocketAddr), _>(std::io::Error::other("no descriptors"))
        }));
        let running = timeout(ACCEPT_RETRY * 5 / 2, &mut accepting).await;
        assert!(running.is_err(), "an error does not end the server");
        assert_eq!(tries.get(), 3);
        server.state().stop_listening();
        accepting.await;
        assert_eq!(tries.get(), 3);
    }
}
