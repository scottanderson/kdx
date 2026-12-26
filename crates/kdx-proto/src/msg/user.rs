//! The user record of 100 Set Identity, 101 User List, 102 User Changed and
//! 103 User Joined, and the small user messages 104, 110, 111 and 118.

use super::{Color, DecodeError, EncodeError};
use crate::wire::{len_u16, len_u8, pad4, Reader, Writer};

/// The number that the server gives each connection, which names its user in every message.
///
/// 0 stands for the server itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UserId(pub u32);

/// One user, as the client describes itself and as the server lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserRecord {
    /// Server-assigned user ID; 0 in 100 Set Identity.
    pub user_id: UserId,
    /// Index of the user's mini icon, which 110 Set Mini User Icon sets.
    pub mini_icon: u8,
    /// Bytes 0x05 to 0x09; 0 from both sides, and no reader looks at them.
    pub ignored_05: [u8; 5],
    /// TCP port of the client's client-to-client (DCC) listener; 0 if it has none.
    pub client_port: u16,
    /// Color of the nick and info text in the user list; the client chooses it.
    pub text_color: Color,
    /// Background of the user's row in the user list; the client chooses it.
    pub background_color: Color,
    /// Color of the strip at the left of the row; the server sets it from the class or account.
    pub account_color: Color,
    /// Flag bits: [`Self::FADE`] from the client and [`Self::MARKER`] from the server.
    pub flags: u8,
    /// Byte 0x1b; 0 from both sides, and no reader looks at it.
    pub ignored_1b: u8,
    /// User icon, a 32x32 bitmap with a palette; empty when the server leaves it out.
    pub icon: Vec<u8>,
    /// Extra data, empty from both sides and skipped by both.
    pub extra: Vec<u8>,
    /// Nickname.
    pub nick: Vec<u8>,
    /// Info text.
    pub info: Vec<u8>,
    /// Bytes after the info text up to the next multiple of 4, as received; empty in a new record.
    pub padding: Vec<u8>,
}

impl UserRecord {
    /// Size of the fixed part before the icon.
    pub const HEADER_LEN: usize = 0x1c;
    /// Longest icon the server accepts.
    pub const MAX_ICON_LEN: usize = 0x708;
    /// In `flags`, bit 2, which the client sets: fade the background to the text color.
    pub const FADE: u8 = 0x04;
    /// In `flags`, bit 1, which the server sets: the info text ended with the hidden marker.
    pub const MARKER: u8 = 0x02;

    /// Decodes the payload of 100 Set Identity, 102 User Changed, or 103 User Joined.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        Ok(Self::decode_prefix(buf)?.0)
    }

    /// Decodes the record at the start of `buf` and returns it with its padded length.
    pub fn decode_prefix(buf: &[u8]) -> Result<(Self, usize), DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let user_id = UserId(r.u32()?);
        let mini_icon = r.at(4).u8()?;
        let ignored_05 = r.array()?;
        let client_port = r.at(0x0a).u16()?;
        let icon_len = r.at(0x0c).u16()?;
        let text_color = Color::read(r.at(0x0e))?;
        let background_color = Color::read(r.at(0x11))?;
        let account_color = Color::read(r.at(0x14))?;
        let flags = r.at(0x17).u8()?;
        let extra_len = r.at(0x18).u8()?;
        let nick_len = r.u8()?;
        let info_len = r.u8()?;
        let ignored_1b = r.at(0x1b).u8()?;
        r.at(Self::HEADER_LEN);
        let record = Self {
            user_id,
            mini_icon,
            ignored_05,
            client_port,
            text_color,
            background_color,
            account_color,
            flags,
            ignored_1b,
            icon: r.vec(usize::from(icon_len))?,
            extra: r.vec(usize::from(extra_len))?,
            nick: r.vec(usize::from(nick_len))?,
            info: r.vec(usize::from(info_len))?,
            padding: r.padding(),
        };
        Ok((record, r.pos()))
    }

    /// Decodes the records of 101 User List, each padded to 4 bytes.
    pub fn decode_list(mut buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        let mut list = Vec::new();
        while !buf.is_empty() {
            let (record, len) = Self::decode_prefix(buf)?;
            list.push(record);
            buf = buf.get(pad4(len)..).unwrap_or_default();
        }
        Ok(list)
    }

    /// Encodes the record with its stored padding; without any, as the client sends it.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        if self.icon.len() > Self::MAX_ICON_LEN {
            return Err(EncodeError::TooLong("icon"));
        }
        let mut w = Writer::new();
        w.u32(self.user_id.0)
            .u8(self.mini_icon)
            .bytes(&self.ignored_05)
            .at(0x0a)
            .u16(self.client_port)
            .u16(len_u16(&self.icon, "icon")?)
            .at(0x0e)
            .bytes(&self.text_color.encode())
            .bytes(&self.background_color.encode())
            .bytes(&self.account_color.encode())
            .at(0x17)
            .u8(self.flags)
            .u8(len_u8(&self.extra, "extra data")?)
            .u8(len_u8(&self.nick, "nick")?)
            .u8(len_u8(&self.info, "info text")?)
            .u8(self.ignored_1b)
            .at(Self::HEADER_LEN);
        for part in [
            &self.icon,
            &self.extra,
            &self.nick,
            &self.info,
            &self.padding,
        ] {
            w.bytes(part);
        }
        Ok(w.finish())
    }

    /// Encodes records as the server lists them, each padded with zeros to 4 bytes.
    pub fn encode_list(records: &[Self]) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        for record in records {
            w.bytes(&record.encode()?).pad4();
        }
        Ok(w.finish())
    }
}

/// 104 User Departed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UserDeparted {
    /// The user who left.
    pub user_id: UserId,
    /// How the client shows the departure, such as [`Self::KIND_NOTICE`].
    pub kind: u8,
    /// Bytes 0x05 to 0x07; 0 as sent.
    pub ignored: [u8; 3],
}

impl UserDeparted {
    /// Show a line in each shared chat and play the logout sound; every
    /// server sends it.
    pub const KIND_NOTICE: u8 = 7;
    /// Remove the user without a line or a sound.
    pub const KIND_QUIET: u8 = 9;

    /// Payload length.
    pub const LEN: usize = 8;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            user_id: UserId(r.u32()?),
            kind: r.u8()?,
            ignored: r.array()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut out = [0; Self::LEN];
        out[..4].copy_from_slice(&self.user_id.0.to_be_bytes());
        out[4] = self.kind;
        out[5..].copy_from_slice(&self.ignored);
        out
    }
}

/// 110 Set Mini User Icon.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MiniUserIcon {
    /// Index of the mini icon, 0 to 0x13, such as [`Self::AWAY`].
    pub index: u8,
    /// Bytes 0x01 to 0x03; 0 as sent, and the server ignores them.
    pub ignored: [u8; 3],
}

impl MiniUserIcon {
    /// No mini icon; what `/back` restores after `/away` or `/afk`.
    pub const NONE: u8 = 0;
    /// The icon that `/away` sets.
    pub const AWAY: u8 = 1;
    /// The icon that `/afk` sets.
    pub const AFK: u8 = 0x12;

    /// Payload length.
    pub const LEN: usize = 4;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            index: r.u8()?,
            ignored: r.array()?,
        })
    }

    /// Encodes the payload.
    pub const fn encode(&self) -> [u8; Self::LEN] {
        let [a, b, c] = self.ignored;
        [self.index, a, b, c]
    }
}

/// 111 Mini User Icon Changed: a user ID, then that user's 110 payload.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MiniUserIconChanged {
    /// The user whose mini icon changed.
    pub user_id: UserId,
    /// The 110 payload.
    pub icon: MiniUserIcon,
}

impl MiniUserIconChanged {
    /// Payload length.
    pub const LEN: usize = 8;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            user_id: UserId(r.u32()?),
            icon: MiniUserIcon::decode(r.rest())?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut out = [0; Self::LEN];
        out[..4].copy_from_slice(&self.user_id.0.to_be_bytes());
        out[4..].copy_from_slice(&self.icon.encode());
        out
    }
}

/// 118, which reports whether the client is registered. Provisional name.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RegistrationNotice {
    /// The length of the client's purchase certificate; 0 without one.
    pub certificate_len: u32,
}

impl RegistrationNotice {
    /// Payload length.
    pub const LEN: usize = 4;

    /// Whether the server counts the client as registered.
    pub const fn is_registered(&self) -> bool {
        self.certificate_len != 0
    }

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            certificate_len: r.u32()?,
        })
    }

    /// Encodes the payload.
    pub const fn encode(&self) -> [u8; Self::LEN] {
        self.certificate_len.to_be_bytes()
    }
}
