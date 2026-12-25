//! The errors of providers and of a server that cannot start.

use std::error::Error;
use std::fmt;
use std::sync::Arc;

use kdx_proto::ErrorCode;

use crate::config::ConfigError;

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
    pub const fn code(&self) -> ErrorCode {
        match self {
            Self::NotFound => ErrorCode::NOT_FOUND,
            Self::Exists => ErrorCode::EXISTS,
            Self::Invalid(_) => ErrorCode::INVALID_VALUE,
            Self::Failed(_) => ErrorCode::UNKNOWN,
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
pub(crate) struct Refusal(pub ErrorCode);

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
        Self(ErrorCode::CORRUPT)
    }
}

impl From<kdx_proto::msg::EncodeError> for Refusal {
    fn from(_: kdx_proto::msg::EncodeError) -> Self {
        Self(ErrorCode::INVALID_VALUE)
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
        assert_eq!(err.code(), ErrorCode::UNKNOWN);
        assert_eq!(err, err.clone());
        assert_ne!(err, StoreError::failed("disk full"));
    }
}
