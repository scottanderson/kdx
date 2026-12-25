//! A library for writing KDX servers.
//!
//! [`Server`] runs a KDX server that behaves like KDX Server 1.620. It
//! leaves storage and some choices to [`Providers`]: accounts and a
//! [`ServerPolicy`]. [`Providers::kdx`] holds everything in memory and
//! starts as a new KDX Server does. An application such as a GUI watches
//! and controls a running server through [`Server::state`]: it lists users,
//! follows [`ServerEvent`]s, and changes the [`ServerConfig`].
//!
//! [`Acceptor`] runs the server's side of the handshake on any async stream.

mod accept;
pub mod account;
mod config;
pub mod defaults;
pub mod error;
mod event;
mod handlers;
pub mod policy;
mod providers;
mod server;
mod session;
mod state;
mod text;
pub mod time;

pub use accept::{AcceptError, Accepted, Acceptor, Pending};
pub use config::{ConfigError, ServerConfig};
pub use event::ServerEvent;
pub use policy::{KdxPolicy, OsInfo, ServerPolicy};
pub use providers::Providers;
pub use server::Server;
pub use state::{Registration, SharedState, User};
