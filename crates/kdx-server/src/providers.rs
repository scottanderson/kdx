//! The backends a server runs on.

use std::sync::Arc;

use kdx_proto::AccountKey;

use crate::account::{AccountProvider, InMemoryAccountProvider};
use crate::chat::{ChatProvider, InMemoryChatProvider};
use crate::files::FileStore;
use crate::folder_access::{FolderAccessProvider, InMemoryFolderAccessProvider};
use crate::news::{InMemoryNewsProvider, NewsProvider};
use crate::policy::{KdxPolicy, ServerPolicy};
use crate::settings::{InMemorySettingsProvider, SettingsProvider};
use crate::{defaults, time};

/// The pluggable backends of a [`Server`](crate::Server), each supplied by the application.
///
/// Start from [`Providers::kdx`] and replace the ones you have, so your code
/// still builds when a backend is added:
///
/// ```
/// use std::sync::Arc;
///
/// use kdx_server::chat::InMemoryChatProvider;
/// use kdx_server::Providers;
///
/// let providers = Providers {
///     chats: Arc::new(InMemoryChatProvider::new(Vec::new())),
///     ..Providers::kdx(b"secret")
/// };
/// ```
#[derive(Clone)]
pub struct Providers {
    /// See [`AccountProvider`].
    pub accounts: Arc<dyn AccountProvider>,
    /// See [`ChatProvider`].
    pub chats: Arc<dyn ChatProvider>,
    /// See [`NewsProvider`].
    pub news: Arc<dyn NewsProvider>,
    /// See [`FolderAccessProvider`].
    pub folder_access: Arc<dyn FolderAccessProvider>,
    /// The files that users browse, or `None` for a server without files.
    ///
    /// Unlike the other fields, this is not pluggable: [`FileStore`] always
    /// serves folders of the local file system.
    pub files: Option<FileStore>,
    /// See [`SettingsProvider`].
    pub settings: Arc<dyn SettingsProvider>,
    /// See [`ServerPolicy`].
    pub policy: Arc<dyn ServerPolicy>,
}

impl Providers {
    /// In-memory storage that starts as a new KDX Server 1.620 does, with
    /// `admin_password` for the `admin` account, and KDX's behavior.
    ///
    /// It has no files; set [`Self::files`] to share some.
    pub fn kdx(admin_password: &[u8]) -> Self {
        let now = time::now();
        let admin = defaults::admin(&AccountKey::from_password(admin_password), now);
        Self {
            accounts: Arc::new(InMemoryAccountProvider::new(
                vec![admin, defaults::guest(now)],
                defaults::classes(now),
            )),
            chats: Arc::new(InMemoryChatProvider::new(defaults::chats())),
            news: Arc::new(InMemoryNewsProvider::new(defaults::newsgroups(now))),
            folder_access: Arc::new(InMemoryFolderAccessProvider::new(defaults::folder_access())),
            files: None,
            settings: Arc::new(InMemorySettingsProvider::default()),
            policy: Arc::new(KdxPolicy),
        }
    }
}

impl std::fmt::Debug for Providers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Providers").finish_non_exhaustive()
    }
}
