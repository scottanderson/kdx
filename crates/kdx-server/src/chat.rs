//! Storage for the chats in the chat list.

use std::sync::RwLock;

use async_trait::async_trait;
use kdx_proto::msg::chat::ChatRecord;

use crate::error::StoreError;

/// Keeps the chats of the chat list from one run of the server to the next.
///
/// The server holds its chats in memory while it runs. It reads them from the
/// provider when it starts, and gives the provider the whole list after each
/// change. Private chats never reach the provider.
#[async_trait]
pub trait ChatProvider: Send + Sync {
    /// The chats the server starts with, in list order.
    ///
    /// The server calls this once, before it takes a connection. If it fails,
    /// the server does not start, so it never saves over chats it did not read.
    /// A store with no chats yet returns an empty list, or a new server's chats.
    fn chats(&self) -> Result<Vec<ChatRecord>, StoreError>;

    /// Keeps `chats`, which replace the chats kept before.
    async fn save(&self, chats: Vec<ChatRecord>) -> Result<(), StoreError>;
}

/// Chats held in memory.
#[derive(Debug, Default)]
pub struct InMemoryChatProvider {
    chats: RwLock<Vec<ChatRecord>>,
}

impl InMemoryChatProvider {
    /// A provider that holds `chats`.
    pub const fn new(chats: Vec<ChatRecord>) -> Self {
        Self {
            chats: RwLock::new(chats),
        }
    }
}

#[async_trait]
impl ChatProvider for InMemoryChatProvider {
    fn chats(&self) -> Result<Vec<ChatRecord>, StoreError> {
        Ok(self.chats.read().unwrap_or_else(|e| e.into_inner()).clone())
    }

    async fn save(&self, chats: Vec<ChatRecord>) -> Result<(), StoreError> {
        *self.chats.write().unwrap_or_else(|e| e.into_inner()) = chats;
        Ok(())
    }
}
