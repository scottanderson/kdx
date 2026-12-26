//! Message payloads.
//!
//! Each payload type decodes from and encodes to the bytes that follow a
//! session [`Header`](crate::session::Header). Layouts are documented in
//! `docs/protocol/messages/README.md`.
//!
//! `decode` reads a whole payload and gives the value. Where the type also occurs
//! inside other data, `decode_prefix` reads it from the start of the bytes and
//! also gives its length. `decode_list` reads a payload that is a list.
//! [`Payload`] gives the message type of each payload that has only one.
//!
//! Set the fields you need and fill the rest from the default:
//!
//! ```
//! use kdx_proto::msg::chat::{ChatId, ChatText};
//!
//! let line = ChatText {
//!     chat_id: ChatId::PUBLIC,
//!     text: b"hello".to_vec(),
//!     ..Default::default()
//! };
//! assert_eq!(ChatText::decode(&line.encode()?)?, line);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The defaults are what the programs write in the bytes that nobody reads,
//! and code written this way still builds when a type gets a new field. A new
//! field is not a breaking change here, so code that lists every field, or
//! matches on them without `..`, can stop building. The few types with no
//! default, such as those that hold a key, need every field.

pub mod admin;
pub mod chat;
pub mod color;
pub mod dcc;
pub mod file;
pub mod gconsole;
pub mod news;
pub mod path;
mod payload;
pub mod private_message;
pub mod privileges;
pub mod server_info;
pub mod status;
pub mod tracker;
pub mod transfer;
pub mod user;
pub mod user_info;
pub mod view_display;

pub use color::Color;
pub use path::FilePath;
pub use payload::Payload;
pub use private_message::PrivateMessage;
pub use privileges::{Privilege, Privileges};
pub use server_info::ServerInfo;
pub use status::Status;
pub use user::{UserId, UserRecord};
pub use user_info::{UserInfo, UserTransfer};

/// Shows each ID type as its number.
macro_rules! display_as_number {
    ($($id:ty),*) => {
        $(
            impl std::fmt::Display for $id {
                fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    std::fmt::Display::fmt(&self.0, f)
                }
            }
        )*
    };
}

display_as_number!(
    UserId,
    chat::ChatId,
    news::NewsgroupId,
    admin::AccountClassIndex
);

/// Errors from decoding a payload.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum DecodeError {
    /// The payload ends before a field or string it declares.
    #[error("payload too short: need {need} bytes, have {have}")]
    TooShort {
        /// Bytes needed.
        need: usize,
        /// Bytes available.
        have: usize,
    },
    /// A field holds a value the layout doesn't allow.
    #[error("invalid {0}")]
    Invalid(&'static str),
    /// [`Decoded::decode`] could not encode the decoded value again.
    #[error("the decoded value does not encode again")]
    Unencodable(#[source] EncodeError),
}

/// Errors from encoding a payload.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum EncodeError {
    /// A string or list is longer than its length field can hold.
    #[error("{0} too long")]
    TooLong(&'static str),
    /// A field holds a value the layout doesn't allow.
    #[error("invalid {0}")]
    Invalid(&'static str),
}

/// A decoded value with the bytes that followed it on the wire.
///
/// Message types model only their wire fields. Wrap one in `Decoded` where the
/// payload must come back byte for byte even if something follows the message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Decoded<T> {
    /// The message.
    pub value: T,
    /// The bytes after the message's own encoding.
    pub rest: Vec<u8>,
}

impl<T> Decoded<T> {
    /// Decodes `wire`, then keeps what `encode` does not reproduce as `rest`.
    ///
    /// Fails if `wire` does not start with the value's encoding, which means
    /// the codec is not lossless for it, or with [`DecodeError::Unencodable`]
    /// if the value has no encoding.
    pub fn decode(
        wire: &[u8],
        decode: impl FnOnce(&[u8]) -> Result<T, DecodeError>,
        encode: impl FnOnce(&T) -> Result<Vec<u8>, EncodeError>,
    ) -> Result<Self, DecodeError> {
        let value = decode(wire)?;
        let own = encode(&value).map_err(DecodeError::Unencodable)?;
        let rest = wire
            .strip_prefix(own.as_slice())
            .ok_or(DecodeError::Invalid(
                "payload that does not re-encode to itself",
            ))?;
        Ok(Self {
            value,
            rest: rest.to_vec(),
        })
    }

    /// The value's encoding followed by `rest`.
    pub fn encode(
        &self,
        encode: impl FnOnce(&T) -> Result<Vec<u8>, EncodeError>,
    ) -> Result<Vec<u8>, EncodeError> {
        let mut out = encode(&self.value)?;
        out.extend_from_slice(&self.rest);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoded_keeps_the_encode_error() {
        let err = EncodeError::TooLong("nick");
        let decoded = Decoded::decode(&[1], |_| Ok(()), |()| Err(err.clone()));
        assert_eq!(decoded, Err(DecodeError::Unencodable(err)));
    }
}
