//! 300 Send Private Message and 301 Incoming Private Message.

use super::user::UserId;
use super::DecodeError;
use crate::wire::{Reader, Writer};

/// A private message: to a user when sent, from a user when received.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrivateMessage {
    /// The target's ID in 300 Send Private Message; the sender's in 301.
    pub user_id: UserId,
    /// Bytes 0x04 to 0x0f; unused, 0 from the client, and the server forwards them unread.
    pub ignored: [u8; 0x0c],
    /// Message text.
    pub text: Vec<u8>,
}

impl PrivateMessage {
    /// Size of the fixed part before the text.
    pub const HEADER_LEN: usize = 0x10;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN + 1)?;
        Ok(Self {
            user_id: UserId(r.u32()?),
            ignored: r.array()?,
            text: r.at(Self::HEADER_LEN).rest().to_vec(),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Vec<u8> {
        Writer::with_capacity(Self::HEADER_LEN.saturating_add(self.text.len()))
            .u32(self.user_id.0)
            .bytes(&self.ignored)
            .at(Self::HEADER_LEN)
            .bytes(&self.text)
            .finish()
    }
}
