//! The server's settings, and the blob of 171 Server Settings Info that carries them.

use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use kdx_proto::msg::server_info::{
    AddressRule, MainSettings, ServerGreeting, ServerSettings, TrackerEntry,
};

use crate::error::StoreError;

/// The port a new server listens on.
pub const DEFAULT_PORT: u16 = 10700;

/// Settings that a running server can change through
/// [`SharedState::set_config`](crate::SharedState::set_config) or 172 Set Server Settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    /// Name, at most 0x3f bytes.
    pub name: Vec<u8>,
    /// Description, at most 0xff bytes.
    pub description: Vec<u8>,
    /// The address clients should use, or empty for the one they connected to; at most 0x7f bytes.
    pub address: Vec<u8>,
    /// Greeting text, or empty for none.
    pub greeting: Vec<u8>,
    /// Whether the greeting is turned on.
    pub greeting_enabled: bool,
    /// The icon bitmap, at most 0x4000 bytes, or empty for none.
    pub icon: Vec<u8>,
    /// The port that the settings name; the application decides what to listen on.
    pub port: u16,
    /// A second port, or 0 for none.
    pub alternate_port: u16,
    /// The port for file transfers, or 0 for the main port.
    pub file_transfer_port: u16,
    /// Whether to register with the trackers.
    pub register_with_trackers: bool,
    /// The trackers to register with.
    pub trackers: Vec<TrackerEntry>,
    /// The addresses that may or may not connect, with the bans of 150 Disconnect User.
    pub address_rules: Vec<AddressRule>,
    /// Total outgoing speed limit in bytes per second, or 0 for none.
    ///
    /// Each user's limit, [`User::speed_limit`](crate::User::speed_limit), is in KiB per second.
    pub speed_limit: u32,
    /// The kinds of history record to write to a file, one bit each.
    pub history_kinds: u32,
    /// The size in bytes after which the history goes on in a new file.
    pub history_max_file_size: u32,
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
            greeting_enabled: false,
            icon: Vec::new(),
            port: DEFAULT_PORT,
            alternate_port: 0,
            file_transfer_port: 0,
            register_with_trackers: false,
            trackers: Vec::new(),
            address_rules: Vec::new(),
            speed_limit: 0,
            history_kinds: 0,
            history_max_file_size: 0x10_0000,
            handshake_timeout: Duration::from_secs(30),
        }
    }
}

/// The bytes of [`ServerSettings::value_64`] that mark each section as present: 1 if it is.
mod present {
    pub const MAIN: usize = 0;
    pub const TRACKERS: usize = 1;
    pub const ADDRESS_RULES: usize = 2;
    pub const GREETING: usize = 3;
    pub const ICON: usize = 5;
}

/// The longest greeting text the server keeps: a section of 0xffff bytes, less its header.
const MAX_GREETING: usize = 0xffff - ServerGreeting::HEADER_LEN;

/// The longest icon the server keeps.
const MAX_ICON: usize = 0x4000;

impl ServerConfig {
    /// The blob of 171 Server Settings Info, laid out as Server 1.620 lays it out.
    pub fn to_settings(&self) -> ServerSettings {
        let mut flags = 0;
        if self.register_with_trackers {
            flags |= MainSettings::REGISTER;
        }
        if self.greeting_enabled {
            flags |= MainSettings::GREETING_ENABLED;
        }
        let main = MainSettings {
            file_transfer_port: self.file_transfer_port,
            alternate_port: self.alternate_port,
            history_kinds: self.history_kinds,
            history_max_file_size: self.history_max_file_size,
            flags,
            port: self.port,
            total_outgoing_speed_limit: self.speed_limit,
            name: self.name.clone(),
            description: self.description.clone(),
            address: self.address.clone(),
            ..MainSettings::default()
        };
        ServerSettings {
            main,
            trackers: self.trackers.clone(),
            allow_deny: self.address_rules.clone(),
            greeting: (!self.greeting.is_empty()).then(|| ServerGreeting {
                text: self.greeting.clone(),
                ..ServerGreeting::default()
            }),
            icon: (!self.icon.is_empty()).then(|| self.icon.clone()),
            ..ServerSettings::default()
        }
    }

    /// Takes the settings of a 172 Set Server Settings blob, as Server 1.620 does.
    ///
    /// Only the sections that the blob marks as present change, except the
    /// greeting, which a blob without one clears. Strings are cut to their
    /// limits and ports out of range fall back. The server stops registering
    /// with trackers if it has no name or no tracker with an address.
    pub fn apply(&mut self, settings: &ServerSettings) {
        let present = |i: usize| settings.value_64[i] == 1;
        if present(present::MAIN) {
            let main = &settings.main;
            let wide = |high: &[u8], low: u16| {
                (u32::from(u16::from_be_bytes([high[0], high[1]])) << 16) | u32::from(low)
            };
            self.register_with_trackers = main.register_with_trackers();
            self.greeting_enabled = main.greeting_enabled();
            self.port = match u16::try_from(wide(&main.ignored_24, main.port)) {
                Ok(port @ 1..=0xfffe) => port,
                _ => DEFAULT_PORT,
            };
            self.alternate_port = u16::try_from(wide(&main.ignored_14, main.alternate_port))
                .ok()
                .filter(|&port| port != 0xffff)
                .unwrap_or(0);
            self.file_transfer_port =
                u16::try_from(wide(&main.ignored_00[0x10..], main.file_transfer_port))
                    .ok()
                    .filter(|&port| port != 0xffff)
                    .unwrap_or(0);
            self.speed_limit = main.total_outgoing_speed_limit;
            self.name = cut(&main.name, 0x3f);
            self.description = cut(&main.description, 0xff);
            self.address = cut(&main.address, 0x7f);
            if self.name.is_empty() {
                self.register_with_trackers = false;
            }
            self.history_kinds = main.history_kinds;
            self.history_max_file_size = match main.history_max_file_size {
                0 => 0x10_0000,
                size => size.clamp(0x4000, 0x4000_0000),
            };
        }
        let mut has_tracker = false;
        if present(present::TRACKERS) {
            let count = settings
                .layout
                .tracker_count_raw
                .map_or(settings.trackers.len(), usize::from);
            self.trackers = settings
                .trackers
                .iter()
                .take(count)
                .map(|t| {
                    let mut kept = TrackerEntry {
                        padding: None,
                        ..t.clone()
                    };
                    kept.ignored_00[..8].fill(0);
                    kept
                })
                .collect();
            has_tracker = self.trackers.iter().any(|t| !t.address.is_empty());
        }
        if !has_tracker {
            self.register_with_trackers = false;
        }
        if present(present::ADDRESS_RULES) {
            self.address_rules = settings
                .allow_deny
                .iter()
                .map(|r| AddressRule {
                    expires: r.expires,
                    allow_raw: r.allow_raw,
                    address: r.address.clone(),
                    name: r.name.clone(),
                    comments: r.comments.clone(),
                    ..AddressRule::default()
                })
                .collect();
        }
        self.greeting = match &settings.greeting {
            Some(greeting) if present(present::GREETING) && !greeting.text.is_empty() => {
                cut(&greeting.text, MAX_GREETING)
            }
            _ => Vec::new(),
        };
        if present(present::ICON) {
            self.icon = cut(settings.icon(), MAX_ICON);
        }
    }
}

fn cut(bytes: &[u8], max: usize) -> Vec<u8> {
    bytes[..bytes.len().min(max)].to_vec()
}

/// Keeps the settings from one run of the server to the next.
#[async_trait]
pub trait SettingsProvider: Send + Sync {
    /// Keeps `config` after 172 Set Server Settings changed it.
    async fn save(&self, config: &ServerConfig) -> Result<(), StoreError>;
}

/// Keeps the last settings saved, in memory.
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
    async fn save(&self, config: &ServerConfig) -> Result<(), StoreError> {
        *self.saved.lock().unwrap_or_else(|e| e.into_inner()) = Some(config.clone());
        Ok(())
    }
}

/// Why [`SharedState::set_config`](crate::SharedState::set_config) refused a [`ServerConfig`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// A string is longer than its limit.
    #[error("the {field} is longer than {max:#x} bytes")]
    TooLong {
        /// The field, such as "name".
        field: &'static str,
        /// The longest it may be.
        max: usize,
    },
}

impl ServerConfig {
    /// Checks the limits of the strings that 105 Server Info carries.
    pub(crate) fn check(&self) -> Result<(), ConfigError> {
        for (field, value, max) in [
            ("name", &self.name, 0x3f),
            ("description", &self.description, 0xff),
            ("address", &self.address, 0x7f),
        ] {
            if value.len() > max {
                return Err(ConfigError::TooLong { field, max });
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registered() -> ServerConfig {
        ServerConfig {
            register_with_trackers: true,
            trackers: vec![TrackerEntry {
                address: b"tracker.example".to_vec(),
                ..TrackerEntry::default()
            }],
            greeting: b"hello".to_vec(),
            ..ServerConfig::default()
        }
    }

    #[test]
    fn ports_out_of_range_fall_back() {
        let mut settings = ServerConfig::default().to_settings();
        settings.main.port = 0;
        settings.main.alternate_port = 0xffff;
        settings.main.ignored_00[0x10..].copy_from_slice(&[0, 1]);
        settings.main.file_transfer_port = 0x10;
        let mut config = ServerConfig::default();
        config.apply(&settings);
        assert_eq!(config.port, DEFAULT_PORT);
        assert_eq!(config.alternate_port, 0);
        assert_eq!(config.file_transfer_port, 0);
    }

    #[test]
    fn ports_survive_the_blob() {
        let sent = ServerConfig {
            port: 0x1234,
            alternate_port: 0x2345,
            file_transfer_port: 0xfffe,
            ..ServerConfig::default()
        };
        let mut config = ServerConfig::default();
        config.apply(&sent.to_settings());
        assert_eq!(config, sent);
    }

    #[test]
    fn strings_and_sizes_are_cut_to_their_limits() {
        let mut settings = ServerConfig::default().to_settings();
        settings.main.name = vec![b'n'; 0x50];
        settings.main.description = vec![b'd'; 0x150];
        settings.main.address = vec![b'a'; 0x90];
        settings.main.history_max_file_size = 1;
        settings.icon = Some(vec![0; 0x5000]);
        let mut config = ServerConfig::default();
        config.apply(&settings);
        assert_eq!(config.name.len(), 0x3f);
        assert_eq!(config.description.len(), 0xff);
        assert_eq!(config.address.len(), 0x7f);
        assert_eq!(config.history_max_file_size, 0x4000);
        assert_eq!(config.icon.len(), MAX_ICON);
        settings.main.history_max_file_size = 0;
        config.apply(&settings);
        assert_eq!(config.history_max_file_size, 0x10_0000);
    }

    #[test]
    fn registering_needs_a_name_and_a_tracker_address() {
        let mut config = registered();
        config.apply(&config.to_settings());
        assert!(config.register_with_trackers);

        let mut settings = registered().to_settings();
        settings.main.name.clear();
        let mut config = registered();
        config.apply(&settings);
        assert!(!config.register_with_trackers);

        let mut settings = registered().to_settings();
        settings.value_64[present::TRACKERS] = 0;
        let mut config = registered();
        config.apply(&settings);
        assert!(!config.register_with_trackers);
        assert_eq!(config.trackers, registered().trackers);
    }

    #[test]
    fn a_blob_without_a_greeting_clears_it() {
        let mut settings = registered().to_settings();
        settings.value_64[present::GREETING] = 0;
        let mut config = registered();
        config.apply(&settings);
        assert!(config.greeting.is_empty());
    }

    #[test]
    fn sections_marked_absent_stay_as_they_were() {
        let settings = ServerSettings {
            value_64: [0; 11],
            ..ServerSettings::default()
        };
        let mut config = registered();
        config.name = b"Kept".to_vec();
        config.port = 5000;
        config.apply(&settings);
        assert_eq!(config.name, b"Kept");
        assert_eq!(config.port, 5000);
        assert_eq!(config.trackers, registered().trackers);
    }
}
