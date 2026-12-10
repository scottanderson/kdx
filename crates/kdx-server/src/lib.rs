//! A library for writing KDX servers.
//!
//! [`Acceptor`] runs the server's side of the handshake on any async stream.

mod accept;

pub use accept::{AcceptError, Accepted, Acceptor};
