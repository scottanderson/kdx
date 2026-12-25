//! The queue of notifications for one connection, with a cap on its bytes.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use bytes::Bytes;
use kdx_proto::MessageType;
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::{mpsc, Notify};

/// The most payload bytes a connection's queue holds; one more ends the connection.
///
/// Server 1.620 has no cap. This value is the one at which its View Display drops a viewer.
pub(crate) const MAX_QUEUED: usize = 0x80_0000;

/// What a session gets from the rest of the server.
#[derive(Debug)]
pub(crate) enum Outgoing {
    /// A notification.
    Message(MessageType, Bytes),
    /// The reply to the request that the session runs now, which does not count against the cap.
    Reply(MessageType, Bytes),
    /// Close the connection after what is queued.
    Close,
}

#[derive(Debug, Default)]
struct Shared {
    queued: AtomicUsize,
    full: Notify,
}

/// The sending side, held by the server state.
#[derive(Debug, Clone)]
pub(crate) struct Sender {
    tx: mpsc::UnboundedSender<Outgoing>,
    shared: Arc<Shared>,
}

/// The receiving side, held by the session.
#[derive(Debug)]
pub(crate) struct Receiver {
    rx: mpsc::UnboundedReceiver<Outgoing>,
    shared: Arc<Shared>,
}

/// Resolves when a connection's queue goes over [`MAX_QUEUED`].
#[derive(Debug)]
pub(crate) struct Full(Arc<Shared>);

/// A new queue.
pub(crate) fn channel() -> (Sender, Receiver, Full) {
    let (tx, rx) = mpsc::unbounded_channel();
    let shared = Arc::new(Shared::default());
    let full = Full(Arc::clone(&shared));
    (
        Sender {
            tx,
            shared: Arc::clone(&shared),
        },
        Receiver { rx, shared },
        full,
    )
}

impl Sender {
    /// Queues `out`, or drops it and signals [`Full`] if the queue would go over its cap.
    pub(crate) fn send(&self, out: Outgoing) {
        if let Outgoing::Message(_, payload) = &out {
            let len = payload.len();
            let before = self.shared.queued.fetch_add(len, Ordering::Relaxed);
            if before.saturating_add(len) > MAX_QUEUED {
                self.shared.queued.fetch_sub(len, Ordering::Relaxed);
                self.shared.full.notify_one();
                return;
            }
        }
        let _ = self.tx.send(out);
    }
}

impl Receiver {
    /// The next item, or `None` when every sender has gone.
    pub(crate) async fn recv(&mut self) -> Option<Outgoing> {
        let out = self.rx.recv().await;
        self.taken(out.as_ref());
        out
    }

    /// The next item if one is queued.
    pub(crate) fn try_recv(&mut self) -> Result<Outgoing, TryRecvError> {
        let out = self.rx.try_recv();
        self.taken(out.as_ref().ok());
        out
    }

    fn taken(&self, out: Option<&Outgoing>) {
        if let Some(Outgoing::Message(_, payload)) = out {
            self.shared
                .queued
                .fetch_sub(payload.len(), Ordering::Relaxed);
        }
    }
}

impl Full {
    /// Waits until the queue goes over its cap.
    pub(crate) async fn wait(&self) {
        self.0.full.notified().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(len: usize) -> Outgoing {
        Outgoing::Message(MessageType(0), Bytes::from(vec![0; len]))
    }

    #[tokio::test]
    async fn over_the_cap_signals_full_and_drops_the_message() {
        let (tx, mut rx, full) = channel();
        tx.send(message(MAX_QUEUED));
        tx.send(message(1));
        full.wait().await;
        assert!(matches!(rx.try_recv(), Ok(Outgoing::Message(_, p)) if p.len() == MAX_QUEUED));
        assert!(rx.try_recv().is_err());
    }

    #[tokio::test]
    async fn taking_a_message_frees_its_bytes() {
        let (tx, mut rx, _full) = channel();
        tx.send(message(MAX_QUEUED));
        assert!(rx.recv().await.is_some());
        tx.send(message(MAX_QUEUED));
        assert!(rx.try_recv().is_ok());
    }

    #[test]
    fn close_ignores_the_cap() {
        let (tx, mut rx, _full) = channel();
        tx.send(message(MAX_QUEUED));
        tx.send(Outgoing::Close);
        let _ = rx.try_recv();
        assert!(matches!(rx.try_recv(), Ok(Outgoing::Close)));
    }
}
