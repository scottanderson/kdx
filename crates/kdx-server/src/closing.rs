//! The deadline by which a connection ends, even if its client reads nothing.

use std::future::pending;
use std::time::Duration;

use tokio::sync::watch;
use tokio::time::{sleep_until, Instant};

/// How long a closed connection may take to send what is queued.
pub(crate) const GRACE: Duration = Duration::from_secs(5);

/// The side that sets the deadline, held by the server state.
#[derive(Debug)]
pub(crate) struct Closer(watch::Sender<Option<Instant>>);

/// The side that waits for the deadline, held by the connection.
#[derive(Debug)]
pub(crate) struct Closing(watch::Receiver<Option<Instant>>);

/// A deadline that is not set yet.
pub(crate) fn channel() -> (Closer, Closing) {
    let (tx, rx) = watch::channel(None);
    (Closer(tx), Closing(rx))
}

impl Closer {
    /// Ends the connection after `grace` at the latest; it never moves an earlier deadline.
    pub(crate) fn close_within(&self, grace: Duration) {
        let new = Instant::now() + grace;
        self.0.send_if_modified(|at| {
            let sooner = at.is_none_or(|at| new < at);
            if sooner {
                *at = Some(new);
            }
            sooner
        });
    }
}

impl Closing {
    /// Waits until the deadline, which may be set or moved meanwhile.
    pub(crate) async fn wait(&mut self) {
        loop {
            let at = *self.0.borrow_and_update();
            let deadline = async {
                match at {
                    Some(at) => sleep_until(at).await,
                    None => pending().await,
                }
            };
            tokio::pin!(deadline);
            tokio::select! {
                () = &mut deadline => return,
                changed = self.0.changed() => {
                    if changed.is_err() {
                        return deadline.await;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn the_earliest_deadline_counts_even_after_the_closer_goes() {
        let (closer, mut closing) = channel();
        let start = Instant::now();
        closer.close_within(GRACE);
        closer.close_within(GRACE / 2);
        closer.close_within(GRACE);
        drop(closer);
        closing.wait().await;
        assert_eq!(start.elapsed(), GRACE / 2);
    }

    #[tokio::test(start_paused = true)]
    async fn a_deadline_set_during_the_wait_counts() {
        let (closer, mut closing) = channel();
        let start = Instant::now();
        tokio::join!(closing.wait(), async {
            tokio::time::sleep(GRACE).await;
            closer.close_within(Duration::ZERO);
        });
        assert_eq!(start.elapsed(), GRACE);
    }
}
