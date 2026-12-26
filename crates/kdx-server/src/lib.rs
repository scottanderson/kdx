//! A library for writing KDX servers.
//!
//! [`Server`] runs a KDX server that behaves like KDX Server 1.620. It
//! leaves storage and some choices to [`Providers`]: accounts, chats,
//! news, folder access, files, settings, and a [`ServerPolicy`].
//! [`Providers::kdx`] holds everything in memory, serves no files, and
//! starts as a new KDX Server does. An
//! application such as a GUI watches and controls a running server
//! through [`Server::state`]: it lists users, follows [`ServerEvent`]s,
//! and changes the [`ServerConfig`].
//!
//! [`Acceptor`] runs the server's side of the handshake on any async stream.

mod accept;
pub mod account;
pub mod chat;
mod closing;
mod config;
pub mod defaults;
pub mod error;
mod event;
pub mod files;
pub mod folder_access;
mod handlers;
mod history;
mod limits;
pub mod news;
pub mod policy;
mod providers;
mod queue;
mod random;
mod server;
mod session;
pub mod settings;
mod state;
#[cfg(test)]
mod testing;
mod text;
pub mod time;
mod transfer;

pub use accept::{AcceptError, Accepted, Acceptor, Pending};
pub use config::{ConfigError, ServerConfig, DEFAULT_PORT};
pub use event::ServerEvent;
pub use limits::Rejection;
pub use policy::{KdxPolicy, OsInfo, ServerPolicy};
pub use providers::Providers;
pub use server::Server;
pub use state::{Registration, SharedState, User};

/// The attribute of the async provider traits, such as
/// [`AccountProvider`](account::AccountProvider); put it on each `impl` of one.
///
/// ```
/// use kdx_proto::msg::admin::{Account, AccountClass};
/// use kdx_server::account::AccountProvider;
/// use kdx_server::error::StoreError;
///
/// struct NoAccounts;
///
/// #[kdx_server::async_trait]
/// impl AccountProvider for NoAccounts {
///     async fn account(&self, _login: &[u8]) -> Result<Option<Account>, StoreError> {
///         Ok(None)
///     }
///     async fn accounts(&self) -> Result<Vec<Account>, StoreError> {
///         Ok(Vec::new())
///     }
///     async fn create(&self, _account: Account) -> Result<(), StoreError> {
///         Err(StoreError::Invalid("account"))
///     }
///     async fn update(&self, _login: &[u8], _account: Account) -> Result<(), StoreError> {
///         Err(StoreError::NotFound)
///     }
///     async fn delete(&self, _login: &[u8]) -> Result<Account, StoreError> {
///         Err(StoreError::NotFound)
///     }
///     async fn classes(&self) -> Result<Vec<AccountClass>, StoreError> {
///         Ok(Vec::new())
///     }
///     async fn set_class(&self, _class: AccountClass) -> Result<(), StoreError> {
///         Err(StoreError::NotFound)
///     }
/// }
/// ```
pub use async_trait::async_trait;

/// The README's example, compiled as a doctest.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctest;
