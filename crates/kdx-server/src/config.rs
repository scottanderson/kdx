//! The server's settings that clients see.

use std::time::Duration;

/// Settings that a running server can change through
/// [`SharedState::set_config`](crate::SharedState::set_config).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    /// Name, at most 0x3f bytes.
    pub name: Vec<u8>,
    /// Description, at most 0xff bytes.
    pub description: Vec<u8>,
    /// The address clients should use, or empty for the one they connected to.
    pub address: Vec<u8>,
    /// Greeting text, or empty for none.
    pub greeting: Vec<u8>,
    /// Whether the greeting is turned on.
    pub greeting_enabled: bool,
    /// The icon bitmap, or empty for none.
    pub icon: Vec<u8>,
    /// The port for file transfers, or 0 for the main port.
    pub file_transfer_port: u32,
    /// How long a connection may wait for its handshake.
    pub handshake_timeout: Duration,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            name: b"New Server".to_vec(),
            description: Vec::new(),
            address: Vec::new(),
            greeting: Vec::new(),
            greeting_enabled: true,
            icon: Vec::new(),
            file_transfer_port: 0,
            handshake_timeout: Duration::from_secs(30),
        }
    }
}
