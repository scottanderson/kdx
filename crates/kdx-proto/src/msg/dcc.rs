//! Client-to-client (DCC) messages (`docs/protocol/dcc.md`).

use super::DecodeError;
use crate::wire::{Reader, Writer};
use crate::AccountKey;

/// 117 SKPK: what each client sends first on a primary connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skpk {
    /// The sender's key for secondary connections to it.
    pub key: AccountKey,
    /// The sender's DCC listener.
    pub dcc_port: u32,
    /// The sender's ID for this connection, which a secondary connection logs in with.
    pub connection_id: u32,
    /// The sender's client version, 1620 for 1.620.
    pub client_version: u16,
    /// Bytes 0x2a to 0x2f; meaning unknown.
    pub ignored: [u8; 6],
}

impl Skpk {
    /// Payload length.
    pub const LEN: usize = 0x30;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            key: AccountKey(r.array()?),
            dcc_port: r.at(0x20).u32()?,
            connection_id: r.at(0x24).u32()?,
            client_version: r.at(0x28).u16()?,
            ignored: r.at(0x2a).array()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Vec<u8> {
        Writer::with_capacity(Self::LEN)
            .bytes(&self.key.0)
            .at(0x20)
            .u32(self.dcc_port)
            .at(0x24)
            .u32(self.connection_id)
            .at(0x28)
            .u16(self.client_version)
            .at(0x2a)
            .bytes(&self.ignored)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let skpk = Skpk {
            key: AccountKey([7; AccountKey::LEN]),
            dcc_port: 10600,
            connection_id: 2,
            client_version: 1620,
            ignored: [0; 6],
        };
        let wire = skpk.encode();
        assert_eq!(wire.len(), Skpk::LEN);
        assert_eq!(&wire[0x20..0x2a], b"\0\0\x29\x68\0\0\0\x02\x06\x54");
        assert_eq!(Skpk::decode(&wire).unwrap(), skpk);
    }

    #[test]
    fn debug_hides_key() {
        let skpk = Skpk {
            key: AccountKey([7; AccountKey::LEN]),
            dcc_port: 0,
            connection_id: 0,
            client_version: 0,
            ignored: [0; 6],
        };
        assert!(format!("{skpk:?}").contains("key: AccountKey(..)"));
    }
}
