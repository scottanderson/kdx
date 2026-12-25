//! Errors from opening a data folder.

use std::path::{Path, PathBuf};

use kdx_proto::msg::{DecodeError, EncodeError};

/// Why a data folder or one of its record files could not be opened or made.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// There are no accounts yet, and no password was given for the `admin` account.
    #[error("there are no accounts yet; give a password for the admin account")]
    AdminPasswordNeeded,
    /// Reading or writing a file or folder failed.
    #[error("cannot use {}", path.display())]
    Io {
        /// The file or folder.
        path: PathBuf,
        /// The cause.
        #[source]
        source: std::io::Error,
    },
    /// The file does not start with `KDXD`.
    #[error("{} is not a kdx-daemon file", .0.display())]
    NotKdxdFile(PathBuf),
    /// The file has a format version that this crate does not read.
    #[error("{} has format version {found}, not {}", path.display(), crate::store::VERSION)]
    Version {
        /// The file.
        path: PathBuf,
        /// Its format version.
        found: u32,
    },
    /// The file ends inside its header or a record, or before a record that it must hold.
    #[error("{} ends too early", .0.display())]
    Truncated(PathBuf),
    /// The file holds a record with a tag that does not belong there.
    #[error("{}: unexpected record {tag:#x}", path.display())]
    BadRecord {
        /// The file.
        path: PathBuf,
        /// The tag of the record.
        tag: u8,
    },
    /// A record does not decode.
    #[error("{}: bad record", path.display())]
    Decode {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: DecodeError,
    },
    /// The records for a new file do not encode.
    #[error("{}: cannot encode the records", path.display())]
    Encode {
        /// The file.
        path: PathBuf,
        /// The cause.
        #[source]
        source: EncodeError,
    },
}

impl Error {
    pub(crate) fn io(path: &Path) -> impl FnOnce(std::io::Error) -> Self + '_ {
        |source| Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn decode(path: &Path) -> impl FnOnce(DecodeError) -> Self + '_ {
        |source| Self::Decode {
            path: path.to_path_buf(),
            source,
        }
    }

    pub(crate) fn encode(path: &Path) -> impl FnOnce(EncodeError) -> Self + '_ {
        |source| Self::Encode {
            path: path.to_path_buf(),
            source,
        }
    }
}
