//! Storage for newsgroups and their messages.

use std::sync::RwLock;

use async_trait::async_trait;
use kdx_proto::msg::news::NewsMessage;

use crate::error::StoreError;

/// A newsgroup with its messages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Newsgroup {
    /// Newsgroup ID.
    pub group_id: u32,
    /// Time of the last post, as a KDX time.
    pub time: u64,
    /// Classes that may read, class 0 in the top bit.
    pub read_classes: u32,
    /// Classes that may post.
    pub post_classes: u32,
    /// Bytes 0x20 to 0x23 of the record, which the server keeps and sends back.
    pub classes_20: [u8; 4],
    /// The archive size in KiB, from 4 to 1024.
    pub size_limit_kib: u16,
    /// Name, at most 0x3f bytes.
    pub name: Vec<u8>,
    /// Description, at most 0x7f bytes.
    pub description: Vec<u8>,
    /// The messages, oldest first.
    pub messages: Vec<NewsMessage>,
    /// The ID of the last message posted; the next post gets the one after it.
    pub last_message_id: u32,
}

/// Keeps the newsgroups from one run of the server to the next.
///
/// The server holds its newsgroups in memory while it runs. It reads them
/// from the provider when it starts, and gives the provider all of them after
/// each change.
#[async_trait]
pub trait NewsProvider: Send + Sync {
    /// The newsgroups the server starts with, in list order.
    fn groups(&self) -> Vec<Newsgroup>;

    /// Keeps `groups`, which replace the groups kept before.
    async fn save(&self, groups: Vec<Newsgroup>) -> Result<(), StoreError>;

    /// Takes the oldest messages of a group, which the server removed because
    /// the group grew past one and a half times its archive size.
    ///
    /// The default drops them.
    async fn archive(
        &self,
        group: &Newsgroup,
        messages: Vec<NewsMessage>,
    ) -> Result<(), StoreError> {
        let _ = (group, messages);
        Ok(())
    }
}

/// Newsgroups held in memory.
#[derive(Debug, Default)]
pub struct InMemoryNewsProvider {
    groups: RwLock<Vec<Newsgroup>>,
}

impl InMemoryNewsProvider {
    /// A provider that holds `groups`.
    pub const fn new(groups: Vec<Newsgroup>) -> Self {
        Self {
            groups: RwLock::new(groups),
        }
    }
}

#[async_trait]
impl NewsProvider for InMemoryNewsProvider {
    fn groups(&self) -> Vec<Newsgroup> {
        self.groups
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    async fn save(&self, groups: Vec<Newsgroup>) -> Result<(), StoreError> {
        *self.groups.write().unwrap_or_else(|e| e.into_inner()) = groups;
        Ok(())
    }
}
