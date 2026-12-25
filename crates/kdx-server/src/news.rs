//! Storage for newsgroups and their messages.

use std::sync::RwLock;

use async_trait::async_trait;
use kdx_proto::msg::news::{NewsMessage, NewsgroupId};

use crate::error::StoreError;

/// A newsgroup with its messages.
///
/// The default is a group as Server 1.620 makes one: an archive size of 50
/// KiB, and a last message ID of 1, so that the first post gets ID 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newsgroup {
    /// Newsgroup ID.
    pub group_id: NewsgroupId,
    /// Time of the last post, as a KDX time.
    pub time: u64,
    /// Classes that may read, class 0 in the top bit.
    pub read_classes: u32,
    /// Classes that may post.
    pub post_classes: u32,
    /// Bytes 0x20 to 0x23 of the record, which the server keeps and sends back.
    pub ignored_20: [u8; 4],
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

impl Default for Newsgroup {
    fn default() -> Self {
        Self {
            group_id: NewsgroupId(0),
            time: 0,
            read_classes: 0,
            post_classes: 0,
            ignored_20: [0; 4],
            size_limit_kib: 50,
            name: Vec::new(),
            description: Vec::new(),
            messages: Vec::new(),
            last_message_id: 1,
        }
    }
}

/// Keeps the newsgroups from one run of the server to the next.
///
/// The server holds its newsgroups in memory while it runs. It reads them
/// from the provider when it starts, and gives the provider all of them after
/// each change, as Server 1.620 writes its one news file again.
#[async_trait]
pub trait NewsProvider: Send + Sync {
    /// The newsgroups the server starts with, in list order.
    ///
    /// The server calls this once, before it takes a connection. If it fails,
    /// the server does not start, so it never saves over news it did not read.
    /// A store with no groups yet returns an empty list, or a new server's groups.
    fn groups(&self) -> Result<Vec<Newsgroup>, StoreError>;

    /// Keeps `groups`, which replace the groups kept before.
    async fn save(&self, groups: Vec<Newsgroup>) -> Result<(), StoreError>;

    /// Takes the oldest messages of a group that grew to one and a half times its archive size.
    ///
    /// The server removes them from the group once this succeeds, and `group`
    /// lacks them already. If this fails, or the session that posted ends
    /// first, they stay, and the next post passes them again. The default
    /// drops them.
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
    fn groups(&self) -> Result<Vec<Newsgroup>, StoreError> {
        Ok(self
            .groups
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone())
    }

    async fn save(&self, groups: Vec<Newsgroup>) -> Result<(), StoreError> {
        *self.groups.write().unwrap_or_else(|e| e.into_inner()) = groups;
        Ok(())
    }
}
