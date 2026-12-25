//! Client-to-client (DCC) and voice messages (`docs/protocol/dcc.md`).

use super::DecodeError;
use crate::wire::{Reader, Writer};
use crate::{AccountKey, ErrorCode};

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
    /// Bytes 0x2a to 0x2f; the sender writes 0, and the receiver reads none of them.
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
            key: AccountKey::from_bytes(r.array()?),
            dcc_port: r.at(0x20).u32()?,
            connection_id: r.at(0x24).u32()?,
            client_version: r.at(0x28).u16()?,
            ignored: r.at(0x2a).array()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        Writer::with_capacity(Self::LEN)
            .bytes(self.key.as_bytes())
            .at(0x20)
            .u32(self.dcc_port)
            .at(0x24)
            .u32(self.connection_id)
            .at(0x28)
            .u16(self.client_version)
            .at(0x2a)
            .bytes(&self.ignored)
            .finish_array()
    }
}

/// 1001 Start Voice (R): the reply to 1000 Start Voice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StartVoiceReply {
    /// 0 when the peer accepts the call; any other value refuses it.
    pub result: u32,
}

impl StartVoiceReply {
    /// Payload length.
    pub const LEN: usize = 4;
    /// The result when the peer's Voice Controls window is closed.
    pub const CONTROLS_CLOSED: u32 = ErrorCode::VOICE_NOT_SHOWN.0;

    /// Whether the peer accepts the call.
    pub const fn accepted(&self) -> bool {
        self.result == 0
    }

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self { result: r.u32()? })
    }

    /// Encodes the payload.
    pub const fn encode(&self) -> [u8; Self::LEN] {
        self.result.to_be_bytes()
    }
}

/// 1002 Set Voice Format: how the sender encodes its 1003 Voice Data.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VoiceFormat {
    /// Unused; the sender writes 0.
    pub ignored_00: [u8; 0x0c],
    /// Samples per second.
    pub sample_rate: u32,
    /// `ADPC` from every sender; the receiver doesn't read it.
    pub codec: [u8; 4],
    /// The sender's buffer length in ms.
    pub buffer_ms: u16,
    /// 1 from every sender; the receiver doesn't read it.
    pub channels: u8,
    /// 16 from every sender; the receiver doesn't read it.
    pub bits_per_sample: u8,
}

impl VoiceFormat {
    /// Payload length.
    pub const LEN: usize = 0x18;
    /// The only codec a client sends: IMA ADPCM.
    pub const ADPCM: [u8; 4] = *b"ADPC";

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            ignored_00: r.array()?,
            sample_rate: r.u32()?,
            codec: r.array()?,
            buffer_ms: r.u16()?,
            channels: r.u8()?,
            bits_per_sample: r.u8()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        Writer::with_capacity(Self::LEN)
            .bytes(&self.ignored_00)
            .u32(self.sample_rate)
            .bytes(&self.codec)
            .u16(self.buffer_ms)
            .u8(self.channels)
            .u8(self.bits_per_sample)
            .finish_array()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let skpk = Skpk {
            key: AccountKey::from_bytes([7; AccountKey::LEN]),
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
            key: AccountKey::from_bytes([7; AccountKey::LEN]),
            dcc_port: 0,
            connection_id: 0,
            client_version: 0,
            ignored: [0; 6],
        };
        assert!(format!("{skpk:?}").contains("key: AccountKey(..)"));
    }
}
