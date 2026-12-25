//! Error codes of 1 Status, and the errors of providers and of a server that cannot start.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use crate::config::ConfigError;

/// Error codes that the server sends in 1 Status.
pub mod code {
    /// Unknown error.
    pub const UNKNOWN: u32 = 0x1_0001;
    /// Invalid value.
    pub const INVALID_VALUE: u32 = 0x1_0002;
    /// Protocol breach, such as a change that a private chat does not allow.
    pub const PROTOCOL_BREACH: u32 = 0x1_0003;
    /// Unsupported.
    pub const UNSUPPORTED: u32 = 0x1_0005;
    /// Corrupt data, such as a payload that is too short.
    pub const CORRUPT: u32 = 0x1_000a;
    /// Item does not exist.
    pub const NOT_FOUND: u32 = 0x1_000c;
    /// Item already exists.
    pub const EXISTS: u32 = 0x1_000d;
    /// Limit cannot be exceeded.
    pub const LIMIT: u32 = 0x1_000e;
    /// Access Denied: a missing privilege.
    pub const ACCESS_DENIED: u32 = 0x1_0014;
    /// Hardware busy.
    pub const BUSY: u32 = 0x1_0016;
    /// Unknown OS error.
    pub const OS_ERROR: u32 = 0x1_001b;
    /// Invalid name.
    pub const INVALID_NAME: u32 = 0x1_001e;
    /// Out of memory.
    pub const NO_MEMORY: u32 = 0x2_0065;
    /// File, folder, or item missing.
    pub const ITEM_MISSING: u32 = 0x3_0066;
    /// File missing.
    pub const FILE_MISSING: u32 = 0x3_0067;
    /// Folder missing.
    pub const FOLDER_MISSING: u32 = 0x3_0068;
    /// Expected a file.
    pub const NOT_A_FILE: u32 = 0x3_006a;
    /// Expected a folder.
    pub const NOT_A_FOLDER: u32 = 0x3_006b;
    /// Read-only volume.
    pub const READ_ONLY: u32 = 0x3_006e;
    /// Name already exists.
    pub const NAME_EXISTS: u32 = 0x3_0073;
    /// End of file.
    pub const END_OF_FILE: u32 = 0x3_0074;
    /// Invalid file name.
    pub const BAD_NAME: u32 = 0x3_0076;
    /// Incorrect login and/or password.
    pub const BAD_LOGIN: u32 = 0x4_0070;
    /// Data that the protocol does not allow, such as a fork of the wrong length.
    pub const BAD_DATA: u32 = 0x4_0074;
    /// A large download while the user has one running.
    pub const DOWNLOAD_RUNNING: u32 = 0x64_0003;
    /// The requester would grant a privilege that it does not have.
    pub const PRIVILEGE_NOT_HELD: u32 = 0x64_0005;
}

/// Why a provider refused a change or could not read.
#[derive(Debug, Clone, thiserror::Error)]
#[non_exhaustive]
pub enum StoreError {
    /// The item does not exist.
    #[error("item does not exist")]
    NotFound,
    /// An item with that name or ID already exists.
    #[error("item already exists")]
    Exists,
    /// A value is not valid.
    #[error("invalid {0}")]
    Invalid(&'static str),
    /// The storage failed, such as a disk write; see [`StoreError::failed`].
    #[error("storage failed")]
    Failed(#[source] Arc<dyn Error + Send + Sync>),
}

/// Two [`StoreError::Failed`] are equal only if they share one cause.
impl PartialEq for StoreError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::NotFound, Self::NotFound) | (Self::Exists, Self::Exists) => true,
            (Self::Invalid(a), Self::Invalid(b)) => a == b,
            (Self::Failed(a), Self::Failed(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Eq for StoreError {}

impl StoreError {
    /// A [`StoreError::Failed`] with `cause`, which may be an error or a message.
    pub fn failed(cause: impl Into<Box<dyn Error + Send + Sync>>) -> Self {
        Self::Failed(Arc::from(cause.into()))
    }

    /// The 1 Status error code for this error.
    pub const fn code(&self) -> u32 {
        match self {
            Self::NotFound => code::NOT_FOUND,
            Self::Exists => code::EXISTS,
            Self::Invalid(_) => code::INVALID_VALUE,
            Self::Failed(_) => code::UNKNOWN,
        }
    }
}

/// Why [`Server::new`](crate::Server::new) failed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum StartError {
    /// The settings are not valid.
    #[error("the settings are not valid")]
    Config(#[from] ConfigError),
    /// A provider could not read what it keeps.
    #[error("cannot read the stored records")]
    Store(#[from] StoreError),
}

/// Prints an error with every error below it, for the log.
pub(crate) struct Causes<'a>(pub &'a dyn Error);

impl fmt::Display for Causes<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)?;
        let mut source = self.0.source();
        while let Some(err) = source {
            write!(f, ": {err}")?;
            source = err.source();
        }
        Ok(())
    }
}

/// A request that the server refuses with 1 Status and this error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Refusal(pub u32);

impl From<StoreError> for Refusal {
    fn from(err: StoreError) -> Self {
        if let StoreError::Failed(cause) = &err {
            tracing::warn!("provider failed: {}", Causes(cause));
        }
        Self(err.code())
    }
}

impl From<kdx_proto::msg::DecodeError> for Refusal {
    fn from(_: kdx_proto::msg::DecodeError) -> Self {
        Self(code::CORRUPT)
    }
}

impl From<kdx_proto::msg::EncodeError> for Refusal {
    fn from(_: kdx_proto::msg::EncodeError) -> Self {
        Self(code::INVALID_VALUE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_keeps_its_cause() {
        let io = std::io::Error::other("disk full");
        let err = StoreError::failed(io);
        assert_eq!(err.source().unwrap().to_string(), "disk full");
        assert_eq!(Causes(&err).to_string(), "storage failed: disk full");
        assert_eq!(err.code(), code::UNKNOWN);
        assert_eq!(err, err.clone());
        assert_ne!(err, StoreError::failed("disk full"));
    }
}
