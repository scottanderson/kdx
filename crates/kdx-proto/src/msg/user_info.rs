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

/// What the server tells an administrator about one user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserInfo {
    /// User ID.
    pub user_id: u32,
    /// Bytes 0x04 to 0x07; meaning unknown.
    pub ignored_04: [u8; 4],
    /// Login time in milliseconds.
    pub login_time: u64,
    /// A time in milliseconds; probably the user's last activity.
    pub time_10: u64,
    /// The server's time when it answered, in milliseconds.
    pub time_18: u64,
    /// Bytes 0x20 to 0x3a; meaning unknown.
    pub ignored_20: [u8; 0x1b],
    /// The number of the user's file transfers, whose records follow the strings and padding.
    pub transfer_count: u8,
    /// Bytes 0x42 and 0x43; meaning unknown.
    pub ignored_42: [u8; 2],
    /// Address as `ip:port`.
    pub address: Vec<u8>,
    /// Nick.
    pub nick: Vec<u8>,
    /// The info text of the user's 100 Set Identity.
    pub info: Vec<u8>,
    /// The name of the user's account.
    pub account_name: Vec<u8>,
    /// Login.
    pub login: Vec<u8>,
    /// The name of the account's class.
    pub class_name: Vec<u8>,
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
        let login_time = r.at(8).u64()?;
        let time_10 = r.at(0x10).u64()?;
        let time_18 = r.at(0x18).u64()?;
        let ignored_20 = r.at(0x20).array()?;
        let address_len = r.at(0x3b).u8()?;
        let transfer_count = r.u8()?;
        let nick_len = r.u8()?;
        let info_len = r.u8()?;
        let account_name_len = r.u8()?;
        let login_len = r.u8()?;
        let class_name_len = r.u8()?;
        let ignored_42 = r.at(0x42).array()?;
        r.at(Self::HEADER_LEN);
        let mut string = |len: u8| r.vec(usize::from(len));
        Ok(Self {
            user_id,
            ignored_04,
            login_time,
            time_10,
            time_18,
            ignored_20,
            transfer_count,
            ignored_42,
            address: string(address_len)?,
            nick: string(nick_len)?,
            info: string(info_len)?,
            account_name: string(account_name_len)?,
            login: string(login_len)?,
            class_name: string(class_name_len)?,
            padding: r.rest().to_vec(),
        })
    }

    /// Encodes the payload, padded to 4 with zeros past the stored padding.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.u32(self.user_id)
            .bytes(&self.ignored_04)
            .at(8)
            .u64(self.login_time)
            .at(0x10)
            .u64(self.time_10)
            .at(0x18)
            .u64(self.time_18)
            .at(0x20)
            .bytes(&self.ignored_20)
            .at(0x3b)
            .u8(len_u8(&self.address, "address")?)
            .u8(self.transfer_count)
            .u8(len_u8(&self.nick, "nick")?)
            .u8(len_u8(&self.info, "info")?)
            .u8(len_u8(&self.account_name, "account name")?)
            .u8(len_u8(&self.login, "login")?)
            .u8(len_u8(&self.class_name, "class name")?)
            .at(0x42)
            .bytes(&self.ignored_42)
            .at(Self::HEADER_LEN);
        for s in [
            &self.address,
            &self.nick,
            &self.info,
            &self.account_name,
            &self.login,
            &self.class_name,
            &self.padding,
        ] {
            w.bytes(s);
        }
        Ok(w.pad4().finish())
    }
}
