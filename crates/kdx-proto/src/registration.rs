//! The UDP datagram a server sends to register with a tracker.
//!
//! The layout, cipher, and checksum are in `docs/protocol/udp.md`.

use crate::handshake::SUB_PROTOCOL_KDX;
use crate::msg::{DecodeError, EncodeError};
use crate::wire::{len_u8, Reader, Writer};

/// The ID that a server or a tracker registers with: random words from its first run.
///
/// It stays in the settings file. No tracker reads it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ServerId(pub [u8; Self::LEN]);

impl ServerId {
    /// Length in bytes.
    pub const LEN: usize = 12;
}

/// A registration datagram, decrypted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Registration {
    /// Bit 0 is [`Self::FROM_TRACKER`].
    pub flags: u16,
    /// The sender's ID, which no tracker reads.
    pub server_id: ServerId,
    /// The sender's TCP port; part of the server's identity on the tracker.
    pub server_port: u32,
    /// Bytes 0x1c to 0x23; zero from every sender, and no tracker reads them.
    pub ignored_1c: [u8; 8],
    /// Users logged in; a tracker sends the number of servers it lists.
    pub users: u16,
    /// Bytes 0x26 to 0x32; zero from every sender, and no tracker reads them.
    pub ignored_26: [u8; 0x0d],
    /// The string of length byte 0x33; no sender fills it, and no tracker reads it.
    pub ignored_33: Vec<u8>,
    /// The Login of the server's tracker entry; the tracker skips it.
    pub login: Vec<u8>,
    /// Server name.
    pub name: Vec<u8>,
    /// Server description.
    pub description: Vec<u8>,
    /// The string of length byte 0x37; no sender fills it, and no tracker reads it.
    pub ignored_37: Vec<u8>,
    /// Group names; Server 1.620 sends the entry's Groups field as group 0.
    pub groups: [Vec<u8>; 6],
    /// The string of length byte 0x3e; no sender fills it, and no tracker reads it.
    pub ignored_3e: Vec<u8>,
    /// The string of length byte 0x3f; no sender fills it, and no tracker reads it.
    pub ignored_3f: Vec<u8>,
    /// The bytes after the strings; Server 1.620 doesn't clear its padding.
    pub padding: Vec<u8>,
}

impl Registration {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x40;
    /// The protocol at 0x00.
    #[deprecated(note = "use `handshake::SUB_PROTOCOL_KDX`")]
    pub const PROTOCOL: [u8; 4] = SUB_PROTOCOL_KDX;
    /// The only version the tracker accepts.
    pub const VERSION: u16 = 0x10;
    /// Flag bit: the sender is a tracker.
    pub const FROM_TRACKER: u16 = 1;
    /// The checksum field's bytes while the CRC runs.
    const CHECKSUM_PLACEHOLDER: [u8; 4] = [0xca, 0xd3, 0x1e, 0xcc];
    const LENS_AT: usize = 0x33;
    const MIN_LEN: usize = Self::HEADER_LEN + 1;

    /// Decrypts and checks a datagram as Tracker 1.110 does.
    pub fn decode(datagram: &[u8]) -> Result<Self, DecodeError> {
        Reader::new(datagram).need(Self::MIN_LEN)?;
        let mut buf = datagram.to_vec();
        crypt(&mut buf);
        let mut r = Reader::new(&buf);
        if r.array()? != SUB_PROTOCOL_KDX {
            return Err(DecodeError::Invalid("registration protocol"));
        }
        if r.u16()? != Self::VERSION {
            return Err(DecodeError::Invalid("registration version"));
        }
        let flags = r.u16()?;
        let stored = r.u32()?;
        let server_id = ServerId(r.array()?);
        let server_port = r.u32()?;
        let ignored_1c = r.at(0x1c).array()?;
        let users = r.u16()?;
        let ignored_26 = r.array()?;
        let lens: [u8; 13] = r.seek(Self::LENS_AT)?.array()?;
        if lens.iter().all(|&len| len == 0) {
            return Err(DecodeError::Invalid("registration string lengths"));
        }
        let strings_len: usize = lens.iter().map(|&len| usize::from(len)).sum();
        r.need(Self::HEADER_LEN.saturating_add(strings_len))?;
        let mut strings = Vec::with_capacity(lens.len());
        for len in lens {
            strings.push(r.vec(usize::from(len))?);
        }
        let padding = r.rest().to_vec();
        if let Some(field) = buf.get_mut(8..0x0c) {
            field.copy_from_slice(&Self::CHECKSUM_PLACEHOLDER);
        }
        if checksum(&buf) != stored {
            return Err(DecodeError::Invalid("registration checksum"));
        }

        let mut strings = strings.into_iter();
        let mut next = || strings.next().unwrap_or_default();
        Ok(Self {
            flags,
            server_id,
            server_port,
            ignored_1c,
            users,
            ignored_26,
            ignored_33: next(),
            login: next(),
            name: next(),
            description: next(),
            ignored_37: next(),
            groups: std::array::from_fn(|_| next()),
            ignored_3e: next(),
            ignored_3f: next(),
            padding,
        })
    }

    /// Encodes, pads with zeros past [`Self::padding`], checksums, and encrypts the datagram.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let strings: Vec<_> = [
            (&self.ignored_33, "registration string at 0x33"),
            (&self.login, "registration login"),
            (&self.name, "server name"),
            (&self.description, "server description"),
            (&self.ignored_37, "registration string at 0x37"),
        ]
        .into_iter()
        .chain(self.groups.iter().map(|g| (g, "group name")))
        .chain([
            (&self.ignored_3e, "registration string at 0x3e"),
            (&self.ignored_3f, "registration string at 0x3f"),
        ])
        .collect();
        let mut w = Writer::new();
        w.bytes(&SUB_PROTOCOL_KDX)
            .u16(Self::VERSION)
            .u16(self.flags)
            .bytes(&Self::CHECKSUM_PLACEHOLDER)
            .bytes(&self.server_id.0)
            .u32(self.server_port)
            .bytes(&self.ignored_1c)
            .u16(self.users)
            .bytes(&self.ignored_26);
        for (s, what) in &strings {
            w.u8(len_u8(s, what)?);
        }
        for (s, _) in &strings {
            w.bytes(s);
        }
        let mut out = w.bytes(&self.padding).pad4().finish();
        let sum = checksum(&out);
        if let Some(field) = out.get_mut(8..0x0c) {
            field.copy_from_slice(&sum.to_be_bytes());
        }
        crypt(&mut out);
        Ok(out)
    }
}

/// Applies the registration XOR stream in place; it is its own inverse.
///
/// Bytes past the last whole word are left as they are.
pub fn crypt(buf: &mut [u8]) {
    let mut s: u32 = 0xa5a1_6c4a;
    for word in buf.as_chunks_mut::<4>().0 {
        *word = (u32::from_be_bytes(*word) ^ s).to_be_bytes();
        s = s.wrapping_mul(0x41d2_8485).wrapping_add(0x322b);
    }
}

/// CRC-32, polynomial 0x04c11db7 MSB first, initial value 0xdeadbeef, no final XOR.
pub fn checksum(buf: &[u8]) -> u32 {
    buf.iter().fold(0xdead_beef, |crc, &byte| {
        let mut crc = crc ^ (u32::from(byte) << 24);
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04c1_1db7
            } else {
                crc << 1
            };
        }
        crc
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Registration {
        Registration {
            server_port: 10700,
            users: 3,
            name: b"Test".to_vec(),
            groups: [
                b"General".to_vec(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Vec::new(),
            ],
            ..Registration::default()
        }
    }

    #[test]
    fn round_trip() {
        let wire = sample().encode().unwrap();
        assert_eq!(wire.len(), 0x40 + 12);
        let decoded = Registration::decode(&wire).unwrap();
        assert_eq!(decoded.padding, [0]);
        assert_eq!(
            decoded,
            Registration {
                padding: vec![0],
                ..sample()
            }
        );
    }

    #[test]
    fn keeps_unread_bytes() {
        let reg = Registration {
            ignored_1c: [0x81; 8],
            ignored_26: [0x82; 0x0d],
            ignored_33: b"s33".to_vec(),
            ignored_37: b"s37".to_vec(),
            ignored_3e: b"s3e".to_vec(),
            ignored_3f: b"s3f".to_vec(),
            ..sample()
        };
        let decoded = Registration::decode(&reg.encode().unwrap()).unwrap();
        assert_eq!(
            decoded,
            Registration {
                padding: vec![0],
                ..reg
            }
        );
    }

    #[test]
    fn checks() {
        let wire = sample().encode().unwrap();
        let invalid = |what| Err(DecodeError::Invalid(what));

        assert!(matches!(
            Registration::decode(&wire[..0x40]),
            Err(DecodeError::TooShort { .. })
        ));

        // Flip a plaintext byte, keeping the rest of the stream aligned.
        let flip = |at: usize, bit: u8| {
            let mut wire = wire.clone();
            wire[at] ^= bit;
            Registration::decode(&wire)
        };
        assert_eq!(flip(0, 1), invalid("registration protocol"));
        assert_eq!(flip(5, 1), invalid("registration version"));
        assert_eq!(flip(0x40, 1), invalid("registration checksum"));
        assert_eq!(
            flip(0x35, 0x80),
            Err(DecodeError::TooShort {
                need: 0x40 + 0x84 + 7,
                have: 0x4c
            })
        );

        let empty = Registration::default().encode().unwrap();
        assert_eq!(
            Registration::decode(&empty),
            Err(DecodeError::TooShort {
                need: 0x41,
                have: 0x40
            })
        );
        let mut padded = empty;
        padded.extend_from_slice(&[0; 4]);
        assert_eq!(
            Registration::decode(&padded),
            invalid("registration string lengths")
        );
    }
}
