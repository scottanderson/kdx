//! Bytes from the system's random source.

use std::io;

/// `N` random bytes, or an error if the system can't give any.
pub(crate) fn random<const N: usize>() -> io::Result<[u8; N]> {
    #[cfg(test)]
    tests::take_call()?;
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::net::SocketAddr;
    use std::time::Duration;

    use kdx_client::{Client, Login, ServerError};
    use kdx_proto::{ChallengeTable, MessageType};
    use tokio::net::TcpListener;

    use super::io;
    use crate::error::code;
    use crate::{Providers, Server, ServerConfig};

    std::thread_local! {
        /// How many more calls succeed on this thread before the source fails; `None` for all.
        static CALLS_LEFT: Cell<Option<usize>> = const { Cell::new(None) };
    }

    /// Counts one call, and fails it if a test allows no more.
    pub(super) fn take_call() -> io::Result<()> {
        if let Some(left) = CALLS_LEFT.get() {
            let left = left
                .checked_sub(1)
                .ok_or_else(|| io::Error::other("a test stopped the source"))?;
            CALLS_LEFT.set(Some(left));
        }
        Ok(())
    }

    /// Runs a new server on this thread, so that [`CALLS_LEFT`] reaches it.
    async fn start() -> (Server, SocketAddr) {
        let table = ChallengeTable::default();
        let server = Server::new(ServerConfig::default(), Providers::kdx(b"pw"), table).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let running = server.clone();
        tokio::spawn(async move { running.run_on(listener).await });
        (server, addr)
    }

    async fn login(addr: SocketAddr) -> anyhow::Result<Client> {
        let admin = Login {
            name: b"admin".to_vec(),
            password: b"pw".to_vec(),
        };
        Client::login(addr, &admin, &Default::default(), ChallengeTable::default()).await
    }

    #[tokio::test]
    async fn a_login_without_random_bytes_closes_its_connection() {
        let (server, addr) = start().await;
        let accounts = server.state().providers().accounts.clone();
        // The hello takes three calls, the session key one, and the transaction IDs one.
        for calls in 0..5 {
            CALLS_LEFT.set(Some(calls));
            assert!(login(addr).await.is_err(), "{calls} calls");
            let gone = async {
                while !server.state().users().is_empty() {
                    tokio::task::yield_now().await;
                }
            };
            tokio::time::timeout(Duration::from_secs(10), gone)
                .await
                .expect("the user is still listed");
            let account = accounts.account(b"admin").await.unwrap().unwrap();
            assert_eq!(account.last_login != 0, calls == 4, "{calls} calls");
        }
        CALLS_LEFT.set(Some(5));
        login(addr).await.unwrap();
        CALLS_LEFT.set(None);
    }

    #[tokio::test]
    async fn a_chat_without_random_bytes_is_refused_and_the_session_goes_on() {
        let (_server, addr) = start().await;
        let mut admin = login(addr).await.unwrap();
        // The chat ID takes one call, and the key another.
        for calls in 0..2 {
            CALLS_LEFT.set(Some(calls));
            let err = admin
                .request(MessageType::CREATE_PRIVATE_CHAT, &[])
                .await
                .unwrap_err();
            let err = err.downcast_ref::<ServerError>().unwrap();
            assert_eq!(err.code, code::UNKNOWN, "{calls} calls");
        }
        CALLS_LEFT.set(None);
        admin
            .request(MessageType::CREATE_PRIVATE_CHAT, &[])
            .await
            .unwrap();
    }
}
