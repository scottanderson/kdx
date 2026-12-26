//! 152 Get User Info and its reply, 153 User Info.

use super::user::UserId;
use super::{DecodeError, EncodeError, FilePath};
use crate::wire::{len_u16, len_u8, Reader, Writer};

/// 152 Get User Info.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GetUserInfo {
    /// The user to describe.
    pub user_id: UserId,
}

impl GetUserInfo {
    /// Payload length.
    pub const LEN: usize = 4;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            user_id: UserId(r.u32()?),
        })
    }

    /// Encodes the payload.
    pub const fn encode(&self) -> [u8; Self::LEN] {
        self.user_id.0.to_be_bytes()
    }
}

/// 153 User Info: what the server tells an administrator about one user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserInfo {
    /// User ID.
    pub user_id: UserId,
    /// Bytes 0x04 to 0x07; 0 from the server, and the client never reads them.
    pub ignored_04: [u8; 4],
    /// Login time in milliseconds.
    pub login_time: u64,
    /// When the user last sent a request other than 108, 142, or 609, in milliseconds.
    pub last_active: u64,
    /// The server's current time in milliseconds.
    pub now: u64,
    /// Bytes 0x20 to 0x3a; 0 from the server, and the client never reads them.
    pub ignored_20: [u8; 0x1b],
    /// Address as `ip:port`.
    pub address: Vec<u8>,
    /// Nick.
    pub nick: Vec<u8>,
    /// The info text of the user's 100 Set Identity.
    pub info: Vec<u8>,
    /// The name of the user's account; `?` if there is none.
    pub account_name: Vec<u8>,
    /// Login.
    pub login: Vec<u8>,
    /// The name of the account's class; `?` if there is none.
    pub class_name: Vec<u8>,
    /// The string that the length at 0x42 counts; no server writes one.
    pub ignored_42: Vec<u8>,
    /// The string that the length at 0x43 counts; no server writes one.
    pub ignored_43: Vec<u8>,
    /// The padding to 4 after the strings, as received; empty in a new message.
    pub padding: Vec<u8>,
    /// The user's file transfers, which follow the padding.
    pub transfers: Vec<UserTransfer>,
}

impl UserInfo {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x44;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let user_id = UserId(r.u32()?);
        let ignored_04 = r.array()?;
        let login_time = r.u64()?;
        let last_active = r.u64()?;
        let now = r.u64()?;
        let ignored_20 = r.array()?;
        let address_len = r.u8()?;
        let transfer_count = r.u8()?;
        let [nick, info, account_name, login, class_name, ignored_42, ignored_43] =
            r.array::<7>()?.map(usize::from);
        Ok(Self {
            user_id,
            ignored_04,
            login_time,
            last_active,
            now,
            ignored_20,
            address: r.vec(usize::from(address_len))?,
            nick: r.vec(nick)?,
            info: r.vec(info)?,
            account_name: r.vec(account_name)?,
            login: r.vec(login)?,
            class_name: r.vec(class_name)?,
            ignored_42: r.vec(ignored_42)?,
            ignored_43: r.vec(ignored_43)?,
            padding: r.padding(),
            transfers: r.counted_by(usize::from(transfer_count), UserTransfer::read)?,
        })
    }

    /// Encodes the payload, padding the strings and each transfer to 4 with zeros past the stored padding.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let transfer_count =
            u8::try_from(self.transfers.len()).map_err(|_| EncodeError::TooLong("transfers"))?;
        let mut w = Writer::new();
        w.u32(self.user_id.0)
            .bytes(&self.ignored_04)
            .u64(self.login_time)
            .u64(self.last_active)
            .u64(self.now)
            .bytes(&self.ignored_20)
            .u8(len_u8(&self.address, "address")?)
            .u8(transfer_count);
        let strings = [
            ("nick", &self.nick),
            ("info", &self.info),
            ("account name", &self.account_name),
            ("login", &self.login),
            ("class name", &self.class_name),
            ("string at 0x42", &self.ignored_42),
            ("string at 0x43", &self.ignored_43),
        ];
        for (what, s) in strings {
            w.u8(len_u8(s, what)?);
        }
        w.bytes(&self.address);
        for (_, s) in strings {
            w.bytes(s);
        }
        w.bytes(&self.padding).pad4();
        w.uncounted(&self.transfers, UserTransfer::write)?;
        Ok(w.finish())
    }
}

/// A file transfer of the user in 153 User Info.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserTransfer {
    /// Bytes moved so far.
    pub bytes_done: u64,
    /// Bytes to move in all.
    pub bytes_total: u64,
    /// Bytes 0x10 to 0x13; 0 from the server.
    pub ignored_10: [u8; 4],
    /// Bytes per second since the start.
    pub rate: u32,
    /// Seconds until the transfer ends.
    pub seconds_left: u32,
    /// Bytes 0x1c to 0x23; 0 from the server.
    pub ignored_1c: [u8; 8],
    /// Byte 0x26; 0 from the server.
    pub ignored_26: u8,
    /// [`Self::UPLOAD`], [`Self::DRAINING`], or 0.
    pub flags: u8,
    /// The transferred file.
    pub path: FilePath,
    /// Bytes after the path up to the next multiple of 4, as received; empty in a new record.
    pub padding: Vec<u8>,
}

impl UserTransfer {
    /// Size of the fixed part before the path.
    pub const HEADER_LEN: usize = 0x28;
    /// In `flags`, bit 0: an upload.
    pub const UPLOAD: u8 = 1;
    /// In `flags`, bit 2: the request ended while data is still in the send queue.
    pub const DRAINING: u8 = 4;

    fn read(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.need(Self::HEADER_LEN)?;
        let bytes_done = r.u64()?;
        let bytes_total = r.u64()?;
        let ignored_10 = r.array()?;
        let rate = r.u32()?;
        let seconds_left = r.u32()?;
        let ignored_1c = r.array()?;
        let path_len = r.at(0x24).u16()?;
        let ignored_26 = r.u8()?;
        let flags = r.u8()?;
        Ok(Self {
            bytes_done,
            bytes_total,
            ignored_10,
            rate,
            seconds_left,
            ignored_1c,
            ignored_26,
            flags,
            path: FilePath::decode(r.at(Self::HEADER_LEN).bytes(usize::from(path_len))?)?,
            padding: r.padding(),
        })
    }

    fn write(w: &mut Writer, record: &Self) -> Result<(), EncodeError> {
        let path = record.path.encode()?;
        w.u64(record.bytes_done)
            .u64(record.bytes_total)
            .bytes(&record.ignored_10)
            .u32(record.rate)
            .u32(record.seconds_left)
            .bytes(&record.ignored_1c)
            .u16(len_u16(&path, "path")?)
            .u8(record.ignored_26)
            .u8(record.flags)
            .at(Self::HEADER_LEN)
            .bytes(&path)
            .bytes(&record.padding);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_string_is_named() {
        let info = UserInfo {
            class_name: vec![b'c'; 0x100],
            ..UserInfo::default()
        };
        assert_eq!(info.encode(), Err(EncodeError::TooLong("class name")));
    }
}
