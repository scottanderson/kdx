//! Storage for the server's settings.

use std::sync::Mutex;

use async_trait::async_trait;

use crate::config::ServerConfig;
use crate::error::StoreError;

/// Keeps the settings from one run of the server to the next.
///
/// The server holds its settings in memory while it runs. It reads them from
/// the provider when it starts, and gives the provider all of them after an
/// administrator changes them or a user is banned.
/// [`SharedState::set_config`](crate::SharedState::set_config) does not save;
/// the application does that if it wants the change kept.
#[async_trait]
pub trait SettingsProvider: Send + Sync {
    /// The settings the server starts with: the kept ones put over `config`.
    ///
    /// `config` is what the application gave [`Server::new`](crate::Server::new).
    /// A setting that the provider does not keep stays as it is there, and so
    /// do all of them if nothing was saved yet. The server calls this once,
    /// before it takes a connection. If it fails, the server does not start,
    /// so it never saves over settings it did not read.
    fn load(&self, config: ServerConfig) -> Result<ServerConfig, StoreError>;

    /// Keeps `config`, which replaces the settings kept before.
    async fn save(&self, config: &ServerConfig) -> Result<(), StoreError>;
}

/// Settings held in memory.
#[derive(Debug, Default)]
pub struct InMemorySettingsProvider {
    saved: Mutex<Option<ServerConfig>>,
}

impl InMemorySettingsProvider {
    /// The settings saved last, if any.
    pub fn saved(&self) -> Option<ServerConfig> {
        self.saved.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

#[async_trait]
impl SettingsProvider for InMemorySettingsProvider {
    fn load(&self, config: ServerConfig) -> Result<ServerConfig, StoreError> {
        Ok(self.saved().unwrap_or(config))
    }

    async fn save(&self, config: &ServerConfig) -> Result<(), StoreError> {
        *self.saved.lock().unwrap_or_else(|e| e.into_inner()) = Some(config.clone());
        Ok(())
    }
}
