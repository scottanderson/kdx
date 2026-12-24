//! 152 Get User Info and its reply, 153 User Info.

use super::{DecodeError, EncodeError};
use crate::wire::{len_u8, Reader, Writer};

/// 152 Get User Info.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GetUserInfo {
    /// The user to describe.
    pub user_id: u32,
}

impl GetUserInfo {
    /// Payload length.
    pub const LEN: usize = 4;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self { user_id: r.u32()? })
    }

    /// Encodes the payload.
    pub const fn encode(&self) -> [u8; Self::LEN] {
        self.user_id.to_be_bytes()
    }
}

/// 153 User Info: what the server tells an administrator about one user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserInfo {
    /// User ID.
    pub user_id: u32,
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
    /// The number of the user's file transfers, whose records follow the strings and padding.
    pub transfer_count: u8,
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
    /// Bytes after the strings: the padding to 4, then any transfer records; empty in a new message.
    pub padding: Vec<u8>,
}

impl UserInfo {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x44;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let user_id = r.u32()?;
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
            transfer_count,
            address: r.vec(usize::from(address_len))?,
            nick: r.vec(nick)?,
            info: r.vec(info)?,
            account_name: r.vec(account_name)?,
            login: r.vec(login)?,
            class_name: r.vec(class_name)?,
            ignored_42: r.vec(ignored_42)?,
            ignored_43: r.vec(ignored_43)?,
            padding: r.rest().to_vec(),
        })
    }

    /// Encodes the payload, padded to 4 with zeros past the stored padding.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.u32(self.user_id)
            .bytes(&self.ignored_04)
            .u64(self.login_time)
            .u64(self.last_active)
            .u64(self.now)
            .bytes(&self.ignored_20)
            .u8(len_u8(&self.address, "address")?)
            .u8(self.transfer_count);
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
        Ok(w.bytes(&self.padding).pad4().finish())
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
