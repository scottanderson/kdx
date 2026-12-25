//! The backends a server runs on.

use std::sync::Arc;

use kdx_proto::AccountKey;

use crate::account::{AccountProvider, InMemoryAccountProvider};
use crate::chat::{ChatProvider, InMemoryChatProvider};
use crate::news::{InMemoryNewsProvider, NewsProvider};
use crate::policy::{KdxPolicy, ServerPolicy};
use crate::settings::{InMemorySettingsProvider, SettingsProvider};
use crate::{defaults, time};

/// The pluggable backends of a [`Server`](crate::Server), each supplied by the application.
#[derive(Clone)]
pub struct Providers {
    /// See [`AccountProvider`].
    pub accounts: Arc<dyn AccountProvider>,
    /// See [`ChatProvider`].
    pub chats: Arc<dyn ChatProvider>,
    /// See [`NewsProvider`].
    pub news: Arc<dyn NewsProvider>,
    /// See [`SettingsProvider`].
    pub settings: Arc<dyn SettingsProvider>,
    /// See [`ServerPolicy`].
    pub policy: Arc<dyn ServerPolicy>,
}

impl Providers {
    /// In-memory storage that starts as a new KDX Server 1.620 does, with
    /// `admin_password` for the `admin` account, and KDX's behavior.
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
