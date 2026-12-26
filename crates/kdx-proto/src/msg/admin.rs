//! Administration: the connection monitor, disconnects, broadcasts, server
//! history, accounts, processes, and folder access.

use crate::{AccountKey, ErrorCode, MessageType};

use super::user::UserId;
use super::{Color, DecodeError, EncodeError, FilePath, Privileges};
use crate::wire::{len_u16, len_u8, Reader, Writer};

/// 114 Extra Server Info.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExtraServerInfo {
    /// Bytes 0x00 to 0x0f; 0 as sent.
    pub ignored_00: [u8; 0x10],
    /// Server start time in milliseconds since 1900, UTC.
    pub start_time: u64,
    /// Server local time in milliseconds since 1900.
    pub now: u64,
    /// Uptime in seconds.
    pub uptime: u32,
    /// Operating system family, such as [`Self::OS_UNIX`].
    pub os_kind: u32,
    /// Operating system version, such as 5001 for Windows 5.1.
    pub os_version: u32,
    /// Bytes 0x2d to 0x2f; 0 as sent.
    pub ignored_2d: [u8; 3],
    /// Operating system name and version, such as `uname` gives.
    pub os: Vec<u8>,
}

impl ExtraServerInfo {
    /// `os_kind` of classic Mac OS.
    pub const OS_MAC: u32 = 0x10;
    /// `os_kind` of Win32s.
    pub const OS_WIN32S: u32 = 0x100;
    /// `os_kind` of Windows 95, 98, and Me.
    pub const OS_WIN9X: u32 = 0x300;
    /// `os_kind` of Windows NT.
    pub const OS_WINNT: u32 = 0x500;
    /// `os_kind` of Linux and Mac OS X.
    pub const OS_UNIX: u32 = 0x1000;

    /// Size of the fixed part before the string.
    pub const HEADER_LEN: usize = 0x30;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let ignored_00 = r.array()?;
        let start_time = r.at(0x10).u64()?;
        let now = r.u64()?;
        let uptime = r.at(0x20).u32()?;
        let os_kind = r.u32()?;
        let os_version = r.u32()?;
        let os_len = r.at(0x2c).u8()?;
        let ignored_2d = r.array()?;
        Ok(Self {
            ignored_00,
            start_time,
            now,
            uptime,
            os_kind,
            os_version,
            ignored_2d,
            os: r.at(Self::HEADER_LEN).vec(usize::from(os_len))?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .bytes(&self.ignored_00)
            .u64(self.start_time)
            .u64(self.now)
            .u32(self.uptime)
            .u32(self.os_kind)
            .u32(self.os_version)
            .at(0x2c)
            .u8(len_u8(&self.os, "OS string")?)
            .bytes(&self.ignored_2d)
            .at(Self::HEADER_LEN)
            .bytes(&self.os)
            .finish())
    }
}

/// 116 Your Address: the client's address as the server sees it, as `ip:port`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct YourAddress(pub Vec<u8>);

impl YourAddress {
    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(1)?;
        let len = r.u8()?;
        Ok(Self(r.vec(usize::from(len))?))
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .u8(len_u8(&self.0, "address")?)
            .bytes(&self.0)
            .finish())
    }
}

/// A record of 143 Connection Monitor Info: a connection, or one of its file transfers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitoredConnection {
    /// User ID.
    pub user_id: UserId,
    /// Transfer ID; 0 in a connection record.
    pub transfer_id: u32,
    /// Login time in milliseconds; the start time in a transfer record.
    pub login_time: u64,
    /// When the user last sent a request other than 108, 142, or 609, in milliseconds; 0 in a transfer record.
    pub last_active: u64,
    /// The server's current time in milliseconds.
    pub now: u64,
    /// Bytes moved so far.
    pub bytes_done: u64,
    /// Bytes to move in all.
    pub bytes_total: u64,
    /// Bytes per second since the start.
    pub rate: u32,
    /// Seconds until the transfer ends.
    pub seconds_left: u32,
    /// A download's speed limit in bytes per second, as in 419 Notify Speed Limit; 0 for none.
    pub speed_limit: u32,
    /// The request the transfer serves (412, 415, or 900); 0 or [`Self::DRAINING`] once it ends.
    pub request_type: MessageType,
    /// Bytes 0x40 and 0x41; 0 from the server.
    pub ignored_40: [u8; 2],
    /// Account class index.
    pub class_index: AccountClassIndex,
    /// Bytes 0x43 to 0x5f; 0 from the server.
    pub ignored_43: [u8; 0x1d],
    /// Nick.
    pub nick: Vec<u8>,
    /// Login.
    pub login: Vec<u8>,
    /// The name of the account's class, as in 153 User Info.
    pub class_name: Vec<u8>,
    /// Address as `ip:port`; the transfer connection's in a transfer record.
    pub address: Vec<u8>,
    /// The transferred file; the root in a connection record.
    pub path: FilePath,
    /// The string that the length at 0x64 counts; no server writes one.
    pub ignored_64: Vec<u8>,
    /// The string that the length at 0x65 counts; no server writes one.
    pub ignored_65: Vec<u8>,
    /// Bytes after the strings up to the next multiple of 4, as received; empty in a new record.
    pub padding: Vec<u8>,
}

impl Default for MonitoredConnection {
    fn default() -> Self {
        Self {
            user_id: UserId(0),
            transfer_id: 0,
            login_time: 0,
            last_active: 0,
            now: 0,
            bytes_done: 0,
            bytes_total: 0,
            rate: 0,
            seconds_left: 0,
            speed_limit: 0,
            request_type: MessageType(0),
            ignored_40: [0; 2],
            class_index: AccountClassIndex(0),
            ignored_43: [0; 0x1d],
            nick: Vec::new(),
            login: Vec::new(),
            class_name: Vec::new(),
            address: Vec::new(),
            path: FilePath::default(),
            ignored_64: Vec::new(),
            ignored_65: Vec::new(),
            padding: Vec::new(),
        }
    }
}

impl MonitoredConnection {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x68;
    /// The `request_type` of a transfer whose request ended while data is still in its send queue.
    pub const DRAINING: MessageType = MessageType(0x90);

    /// Decodes the payload of 143 Connection Monitor Info, which has no count.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        Reader::new(buf).uncounted(Self::read)
    }

    fn read(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.need(Self::HEADER_LEN)?;
        let user_id = UserId(r.u32()?);
        let transfer_id = r.u32()?;
        let login_time = r.u64()?;
        let last_active = r.u64()?;
        let now = r.u64()?;
        let bytes_done = r.u64()?;
        let bytes_total = r.u64()?;
        let rate = r.at(0x30).u32()?;
        let seconds_left = r.u32()?;
        let speed_limit = r.u32()?;
        let request_type = MessageType(r.u32()?);
        let ignored_40 = r.at(0x40).array()?;
        let class_index = AccountClassIndex(r.u8()?);
        let ignored_43 = r.array()?;
        let [nick, login, class_name, address, ignored_64, ignored_65] =
            r.at(0x60).array::<6>()?.map(usize::from);
        let path_len = r.at(0x66).u16()?;
        r.at(Self::HEADER_LEN);
        Ok(Self {
            user_id,
            transfer_id,
            login_time,
            last_active,
            now,
            bytes_done,
            bytes_total,
            rate,
            seconds_left,
            speed_limit,
            request_type,
            ignored_40,
            class_index,
            ignored_43,
            nick: r.vec(nick)?,
            login: r.vec(login)?,
            class_name: r.vec(class_name)?,
            address: r.vec(address)?,
            path: FilePath::decode(r.bytes(usize::from(path_len))?)?,
            ignored_64: r.vec(ignored_64)?,
            ignored_65: r.vec(ignored_65)?,
            padding: r.padding(),
        })
    }

    /// Encodes records as 143 Connection Monitor Info, padding with zeros past the stored padding.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        let what = "connection string";
        let mut w = Writer::new();
        w.uncounted(list, |w, record| {
            let path = record.path.encode()?;
            w.u32(record.user_id.0)
                .u32(record.transfer_id)
                .u64(record.login_time)
                .u64(record.last_active)
                .u64(record.now)
                .u64(record.bytes_done)
                .u64(record.bytes_total)
                .u32(record.rate)
                .u32(record.seconds_left)
                .u32(record.speed_limit)
                .u32(record.request_type.0)
                .bytes(&record.ignored_40)
                .u8(record.class_index.0)
                .bytes(&record.ignored_43)
                .at(0x60)
                .u8(len_u8(&record.nick, what)?)
                .u8(len_u8(&record.login, what)?)
                .u8(len_u8(&record.class_name, what)?)
                .u8(len_u8(&record.address, what)?)
                .u8(len_u8(&record.ignored_64, what)?)
                .u8(len_u8(&record.ignored_65, what)?)
                .u16(len_u16(&path, "path")?)
                .at(Self::HEADER_LEN)
                .bytes(&record.nick)
                .bytes(&record.login)
                .bytes(&record.class_name)
                .bytes(&record.address)
                .bytes(&path)
                .bytes(&record.ignored_64)
                .bytes(&record.ignored_65)
                .bytes(&record.padding);
            Ok(())
        })?;
        Ok(w.finish())
    }
}

/// 150 Disconnect User.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisconnectUser {
    /// The user to disconnect.
    pub user_id: UserId,
    /// Bytes 0x04 to 0x07; Client 1.620 writes 0 and the server never reads them.
    pub ignored_04: [u8; 4],
    /// How long to ban the user's address, in seconds; 0 for no ban.
    pub ban_seconds: u32,
    /// Bytes 0x0c to 0x10; Client 1.620 writes 0 and the server never reads them.
    pub ignored_0c: [u8; 5],
    /// [`Self::SILENT`] or 0.
    pub options: u8,
    /// Bytes 0x12 and 0x13; Client 1.620 writes 0 and the server never reads them.
    pub ignored_12: [u8; 2],
    /// Bytes 0x15 to 0x17; Client 1.620 writes 0 and the server never reads them.
    pub ignored_15: [u8; 3],
    /// Message for the user.
    pub message: Vec<u8>,
}

impl DisconnectUser {
    /// Size of the fixed part before the message.
    pub const HEADER_LEN: usize = 0x18;
    /// Longest ban the server accepts.
    pub const MAX_BAN_SECONDS: u32 = 0x80000;
    /// Disconnects without sending 151 Disconnect Message.
    pub const SILENT: u8 = 1;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let user_id = UserId(r.u32()?);
        let ignored_04 = r.array()?;
        let ban_seconds = r.at(8).u32()?;
        let ignored_0c = r.array()?;
        let options = r.at(0x11).u8()?;
        let ignored_12 = r.array()?;
        let message_len = r.at(0x14).u8()?;
        let ignored_15 = r.array()?;
        Ok(Self {
            user_id,
            ignored_04,
            ban_seconds,
            ignored_0c,
            options,
            ignored_12,
            ignored_15,
            message: r.at(Self::HEADER_LEN).vec(usize::from(message_len))?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .u32(self.user_id.0)
            .bytes(&self.ignored_04)
            .u32(self.ban_seconds)
            .bytes(&self.ignored_0c)
            .at(0x11)
            .u8(self.options)
            .bytes(&self.ignored_12)
            .u8(len_u8(&self.message, "message")?)
            .bytes(&self.ignored_15)
            .at(Self::HEADER_LEN)
            .bytes(&self.message)
            .finish())
    }
}

/// 151 Disconnect Message, the notice a user gets before the server disconnects it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisconnectMessage {
    /// The user who sent it.
    pub user_id: UserId,
    /// Bytes 0x04 to 0x0b; 0 from the server, and the client never reads them.
    pub ignored: [u8; 8],
    /// [`Self::BANNED`], [`Self::SHUTDOWN`], or 0.
    pub flags: u16,
    /// Bytes 0x0e to 0x11; 0 from the server, and the client never reads them.
    pub ignored_0e: [u8; 4],
    /// Message text.
    pub message: Vec<u8>,
    /// The sender's name.
    pub name: Vec<u8>,
}

impl DisconnectMessage {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x14;
    /// The user's address is banned.
    pub const BANNED: u16 = 2;
    /// The server is shutting down or upgrading.
    pub const SHUTDOWN: u16 = 4;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let user_id = UserId(r.u32()?);
        let ignored = r.array()?;
        let flags = r.at(0x0c).u16()?;
        let ignored_0e = r.array()?;
        let message_len = r.at(0x12).u8()?;
        let name_len = r.u8()?;
        r.at(Self::HEADER_LEN);
        Ok(Self {
            user_id,
            ignored,
            flags,
            ignored_0e,
            message: r.vec(usize::from(message_len))?,
            name: r.vec(usize::from(name_len))?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .u32(self.user_id.0)
            .bytes(&self.ignored)
            .u16(self.flags)
            .bytes(&self.ignored_0e)
            .u8(len_u8(&self.message, "message")?)
            .u8(len_u8(&self.name, "name")?)
            .at(Self::HEADER_LEN)
            .bytes(&self.message)
            .bytes(&self.name)
            .finish())
    }
}

/// 154 Send Broadcast Message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SendBroadcast {
    /// Bytes 0x00 and 0x01; Client 1.620 writes 0 and the server never reads them.
    pub ignored_00: [u8; 2],
    /// Copied as is to 155 Rcv Broadcast Message; Client 1.620 writes 0 and never reads it.
    pub relayed: u16,
    /// Message text, to the end of the payload.
    pub text: Vec<u8>,
}

impl SendBroadcast {
    /// Size of the fixed part before the text.
    pub const HEADER_LEN: usize = 4;
    /// Longest text the server accepts.
    pub const MAX_TEXT_LEN: usize = 0x800;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        Ok(Self {
            ignored_00: r.array()?,
            relayed: r.u16()?,
            text: r.rest().to_vec(),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        if self.text.len() > Self::MAX_TEXT_LEN {
            return Err(EncodeError::TooLong("broadcast text"));
        }
        Ok(Writer::new()
            .bytes(&self.ignored_00)
            .u16(self.relayed)
            .bytes(&self.text)
            .finish())
    }
}

/// 155 Rcv Broadcast Message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RcvBroadcast {
    /// The sender; 0 for the server's own notices.
    pub user_id: UserId,
    /// Bytes 0x04 to 0x0d; 0 from the server, and the client never reads them.
    pub ignored: [u8; 0x0a],
    /// Copied from `relayed` of 154 Send Broadcast Message; 0 in the server's own notices.
    pub relayed: u16,
    /// Message text, to the end of the payload.
    pub text: Vec<u8>,
}

impl RcvBroadcast {
    /// Size of the fixed part before the text.
    pub const HEADER_LEN: usize = 0x10;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        Ok(Self {
            user_id: UserId(r.u32()?),
            ignored: r.array()?,
            relayed: r.u16()?,
            text: r.rest().to_vec(),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Vec<u8> {
        Writer::new()
            .u32(self.user_id.0)
            .bytes(&self.ignored)
            .u16(self.relayed)
            .bytes(&self.text)
            .finish()
    }
}

/// 174 Shutdown Server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShutdownServer {
    /// Byte 0x00; Client 1.620 writes 0 and the server never reads it.
    pub ignored_00: u8,
    /// [`Self::EXIT`], [`Self::RESTART_COMPUTER`], or [`Self::SHUT_DOWN_COMPUTER`].
    pub mode: u8,
    /// Bytes 0x02 and 0x03; Client 1.620 writes 0 and the server never reads them.
    pub ignored_02: [u8; 2],
    /// Message for the users, to the end of the payload.
    pub message: Vec<u8>,
}

impl ShutdownServer {
    /// Size of the fixed part before the message.
    pub const HEADER_LEN: usize = 4;
    /// Longest message the server accepts.
    pub const MAX_MESSAGE_LEN: usize = 0xff;
    /// Exits the server program.
    pub const EXIT: u8 = 1;
    /// Runs `/sbin/shutdown -r now` before exiting.
    pub const RESTART_COMPUTER: u8 = 2;
    /// Runs `/sbin/shutdown -h now` before exiting.
    pub const SHUT_DOWN_COMPUTER: u8 = 4;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        Ok(Self {
            ignored_00: r.u8()?,
            mode: r.u8()?,
            ignored_02: r.array()?,
            message: r.rest().to_vec(),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        if self.message.len() > Self::MAX_MESSAGE_LEN {
            return Err(EncodeError::TooLong("shutdown message"));
        }
        Ok(Writer::new()
            .u8(self.ignored_00)
            .u8(self.mode)
            .bytes(&self.ignored_02)
            .bytes(&self.message)
            .finish())
    }
}

/// A server history record, as in 181 Server History Join (R) and 183 Server History Added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryRecord {
    /// When it happened, in milliseconds.
    pub time: u64,
    /// One of 184 to 191, or the type of the logged request.
    pub kind: MessageType,
    /// The user it is about; 0 for the server itself.
    pub user_id: UserId,
    /// An error code that the client shows as text; Server 1.620 always writes 0.
    pub error_code: ErrorCode,
    /// Bytes 0x14 to 0x41; 0 from the server, and the client never reads them.
    pub ignored_14: [u8; 0x2e],
    /// Byte 0x44; 0 from the server, and the client never reads it.
    pub ignored_44: u8,
    /// The user's account class index.
    pub class_index: AccountClassIndex,
    /// The user's address as `ip:port`.
    pub address: Vec<u8>,
    /// The user's nick.
    pub nick: Vec<u8>,
    /// The user's login.
    pub login: Vec<u8>,
    /// A detail of the event, such as the new nick of 100 or the chat name of 202.
    pub detail: Vec<u8>,
    /// The string that the length at 0x4a counts; no server writes one.
    pub ignored_4a: Vec<u8>,
    /// The string that the length at 0x4b counts; no server writes one.
    pub ignored_4b: Vec<u8>,
    /// The file of a file event; the root otherwise.
    pub path: FilePath,
    /// Bytes after the path (to the next multiple of 4 in 181), as received; empty in a new record.
    pub padding: Vec<u8>,
}

impl HistoryRecord {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x4c;

    /// Decodes 183 Server History Added, one record.
    pub fn decode_added(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        let mut record = Self::read(&mut r)?;
        record.padding.extend_from_slice(r.rest());
        Ok(record)
    }

    fn read(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.need(Self::HEADER_LEN)?;
        let time = r.u64()?;
        let kind = MessageType(r.u32()?);
        let user_id = UserId(r.u32()?);
        let error_code = ErrorCode(r.u32()?);
        let ignored_14 = r.array()?;
        let path_len = r.at(0x42).u16()?;
        let ignored_44 = r.u8()?;
        let class_index = AccountClassIndex(r.u8()?);
        let [address, nick, login, detail, ignored_4a, ignored_4b] =
            r.at(0x46).array::<6>()?.map(usize::from);
        r.at(Self::HEADER_LEN);
        Ok(Self {
            time,
            kind,
            user_id,
            error_code,
            ignored_14,
            ignored_44,
            class_index,
            address: r.vec(address)?,
            nick: r.vec(nick)?,
            login: r.vec(login)?,
            detail: r.vec(detail)?,
            ignored_4a: r.vec(ignored_4a)?,
            ignored_4b: r.vec(ignored_4b)?,
            path: FilePath::decode(r.bytes(usize::from(path_len))?)?,
            padding: r.padding(),
        })
    }

    /// Encodes 183 Server History Added, padded to 4 with zeros past the stored padding.
    pub fn encode_added(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        self.write(&mut w)?;
        Ok(w.pad4().finish())
    }

    fn write(&self, w: &mut Writer) -> Result<(), EncodeError> {
        let what = "history string";
        let path = self.path.encode()?;
        w.u64(self.time)
            .u32(self.kind.0)
            .u32(self.user_id.0)
            .u32(self.error_code.0)
            .bytes(&self.ignored_14)
            .u16(len_u16(&path, "path")?)
            .u8(self.ignored_44)
            .u8(self.class_index.0)
            .u8(len_u8(&self.address, what)?)
            .u8(len_u8(&self.nick, what)?)
            .u8(len_u8(&self.login, what)?)
            .u8(len_u8(&self.detail, what)?)
            .u8(len_u8(&self.ignored_4a, what)?)
            .u8(len_u8(&self.ignored_4b, what)?)
            .at(Self::HEADER_LEN)
            .bytes(&self.address)
            .bytes(&self.nick)
            .bytes(&self.login)
            .bytes(&self.detail)
            .bytes(&self.ignored_4a)
            .bytes(&self.ignored_4b)
            .bytes(&path)
            .bytes(&self.padding);
        Ok(())
    }
}

/// 181 Server History Join (R).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryList {
    /// Bytes 0x00 to 0x03; 0 from the server, and the client never reads them.
    pub ignored: [u8; 4],
    /// The records.
    pub records: Vec<HistoryRecord>,
}

impl HistoryList {
    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(8)?;
        let ignored = r.array()?;
        let records = r.counted(HistoryRecord::read)?;
        Ok(Self { ignored, records })
    }

    /// Encodes the payload, padding each record to 4 with zeros past its stored padding.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.bytes(&self.ignored)
            .counted(&self.records, "history", |w, record| record.write(w))?;
        Ok(w.finish())
    }
}

/// An account login with no length byte: 508 Delete Account, 509 Get Account and 515 Account Deleted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountLogin(pub Vec<u8>);

impl AccountLogin {
    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        Ok(Self(buf.to_vec()))
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Vec<u8> {
        self.0.clone()
    }
}

/// The number of an account class. It is the whole payload of 502 Get Account Class.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountClassIndex(pub u8);

impl AccountClassIndex {
    /// Payload length.
    pub const LEN: usize = 1;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self(r.u8()?))
    }

    /// Encodes the payload.
    pub const fn encode(&self) -> [u8; Self::LEN] {
        [self.0]
    }
}

/// The key of the new password: 550 Change Own Password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeOwnPassword(pub AccountKey);

impl ChangeOwnPassword {
    /// Payload length.
    pub const LEN: usize = 32;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self(AccountKey::from_bytes(r.array()?)))
    }

    /// Encodes the payload.
    pub const fn encode(&self) -> [u8; Self::LEN] {
        *self.0.as_bytes()
    }
}

/// An account class, as in 503 Account Class Info, 504 Set Account Class and 506 Account Class List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountClass {
    /// Privileges of the class's users.
    pub privileges: Privileges,
    /// When the class was last saved, in milliseconds; the server sets it on 504.
    pub modified: u64,
    /// Bytes 0x18 to 0x24; the server never stores them.
    pub ignored_18: [u8; 0x0d],
    /// Flood protection in commands per 2 minutes; 0 for off, and 0 in 506.
    pub flood_protection: u8,
    /// Download speed limit in KiB per second; 0 for none, and 0 in 506.
    pub speed_limit: u16,
    /// The 8 bytes at 0x28 of 503 and 504, which 506 leaves out.
    pub ignored_28: [u8; 8],
    /// Class index.
    pub index: AccountClassIndex,
    /// The color of the class's users in the user list.
    pub color: Color,
    /// Byte 0x2e of 506, where 503 has the editor login length; 0 as sent, and no reader looks at it.
    pub ignored_2e: u8,
    /// Byte 0x37 of 503 and 504, and 0x2f of 506; 0 as sent, and no reader looks at it.
    pub ignored_37: u8,
    /// Class name.
    pub name: Vec<u8>,
    /// Comments, stored as given; the server sends none in 506.
    pub comments: Vec<u8>,
    /// The login of whoever last saved the class; the server sets it on 504, and it is not in 506.
    pub editor: Vec<u8>,
    /// Bytes after the strings (to the next multiple of 4 in 506), uninitialized on the wire; empty in a new record.
    pub padding: Vec<u8>,
}

impl AccountClass {
    /// Offset of the index in 503 Account Class Info.
    const INFO_INDEX_AT: usize = 0x30;
    /// Offset of the index in an entry of 506 Account Class List.
    const LIST_INDEX_AT: usize = 0x28;

    /// Decodes 503 Account Class Info.
    pub fn decode_info(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        let mut class = Self::read(&mut r, true)?;
        class.padding.extend_from_slice(r.rest());
        Ok(class)
    }

    /// Decodes 504 Set Account Class, which has the layout of 503.
    pub fn decode_set(buf: &[u8]) -> Result<Self, DecodeError> {
        Self::decode_info(buf)
    }

    /// Decodes 506 Account Class List.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        Reader::new(buf).counted(|r| Self::read(r, false))
    }

    /// Encodes 503 Account Class Info, padded to 4 with zeros past the stored padding.
    pub fn encode_info(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        self.write(&mut w, true)?;
        Ok(w.pad4().finish())
    }

    /// Encodes 504 Set Account Class: the 503 layout with only the stored padding.
    pub fn encode_set(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        self.write(&mut w, true)?;
        Ok(w.finish())
    }

    /// Encodes 506 Account Class List.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.counted(list, "class list", |w, class| class.write(w, false))?;
        Ok(w.finish())
    }

    fn read(r: &mut Reader<'_>, info: bool) -> Result<Self, DecodeError> {
        let index_at = if info {
            Self::INFO_INDEX_AT
        } else {
            Self::LIST_INDEX_AT
        };
        r.need(index_at.saturating_add(8))?;
        let privileges = Privileges::read(r)?;
        let modified = r.at(0x10).u64()?;
        let ignored_18 = r.array()?;
        let flood_protection = r.at(0x25).u8()?;
        let speed_limit = r.u16()?;
        let ignored_28 = if info { r.array()? } else { [0; 8] };
        let index = r.at(index_at).u8()?;
        let color = Color::read(r)?;
        let name_len = r.u8()?;
        let comments_len = r.u8()?;
        let editor_len = r.u8()?;
        let (editor_len, ignored_2e) = if info {
            (usize::from(editor_len), 0)
        } else {
            (0, editor_len)
        };
        let ignored_37 = r.u8()?;
        Ok(Self {
            privileges,
            modified,
            ignored_18,
            flood_protection,
            speed_limit,
            ignored_28,
            index: AccountClassIndex(index),
            color,
            ignored_2e,
            ignored_37,
            name: r.vec(usize::from(name_len))?,
            comments: r.vec(usize::from(comments_len))?,
            editor: r.vec(editor_len)?,
            padding: r.padding(),
        })
    }

    fn write(&self, w: &mut Writer, info: bool) -> Result<(), EncodeError> {
        w.bytes(&self.privileges.encode())
            .u64(self.modified)
            .bytes(&self.ignored_18)
            .u8(self.flood_protection)
            .u16(self.speed_limit);
        if info {
            w.bytes(&self.ignored_28);
        }
        w.u8(self.index.0)
            .bytes(&self.color.encode())
            .u8(len_u8(&self.name, "class name")?)
            .u8(len_u8(&self.comments, "class comments")?);
        if info {
            w.u8(len_u8(&self.editor, "editor login")?);
        } else {
            w.u8(self.ignored_2e);
        }
        w.u8(self.ignored_37)
            .bytes(&self.name)
            .bytes(&self.comments);
        if info {
            w.bytes(&self.editor);
        }
        w.bytes(&self.padding);
        Ok(())
    }
}

/// An account record: the request of 507 Create Account and 511 Set Account, and 510 Account Info.
///
/// The layout is the same in all three, but the key field differs, so each has its own functions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    /// Values of the privileges set in the mask.
    pub privileges: Privileges,
    /// Privileges the account sets itself, overriding its class.
    pub privilege_mask: Privileges,
    /// The key of a new account in 507, or the new key in 511, where `None` keeps the current one.
    ///
    /// 510 never holds the key, so [`Self::decode_info`] gives `None`.
    pub key: Option<AccountKey>,
    /// In 510, whether the account has a password; 507 and 511 leave it out.
    pub has_password: bool,
    /// Bytes 0x21 to 0x3f of 510, where 507 and 511 have the rest of the key; 0 as sent.
    pub ignored_21: [u8; 0x1f],
    /// Creation time in milliseconds; the server sets it.
    pub created: u64,
    /// Modification time in milliseconds; the server sets it.
    pub modified: u64,
    /// Last login time in milliseconds; 0 if never.
    pub last_login: u64,
    /// Bytes 0x58 to 0x75; 0 as the server sends them, and no reader looks at them.
    pub ignored_58: [u8; 0x1e],
    /// Class index.
    pub class_index: AccountClassIndex,
    /// The color in the user list, used with Color Overrides Class.
    pub color: Color,
    /// Bytes 0x7e and 0x7f; 0 as the server sends them, and no reader looks at them.
    pub ignored_7e: [u8; 2],
    /// Login.
    pub login: Vec<u8>,
    /// Account name.
    pub name: Vec<u8>,
    /// Comments, stored as given.
    pub comments: Vec<u8>,
    /// In 511, the login of the account to change; in 510, the login of whoever last saved it.
    pub editor: Vec<u8>,
    /// Bytes after the strings up to the next multiple of 4, uninitialized on the wire; empty in a new record.
    pub padding: Vec<u8>,
}

impl Account {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x80;

    /// Decodes 507 Create Account.
    pub fn decode_create(buf: &[u8]) -> Result<Self, DecodeError> {
        let (key, account) = Self::read(buf)?;
        Ok(Self {
            key: Some(AccountKey::from_bytes(key)),
            ..account
        })
    }

    /// Decodes 510 Account Info.
    pub fn decode_info(buf: &[u8]) -> Result<Self, DecodeError> {
        let ([has_password, ignored_21 @ ..], account) = Self::read(buf)?;
        Ok(Self {
            has_password: has_password != 0,
            ignored_21,
            ..account
        })
    }

    /// Decodes 511 Set Account, where a key of all zeros keeps the current one.
    pub fn decode_set(buf: &[u8]) -> Result<Self, DecodeError> {
        let (key, account) = Self::read(buf)?;
        Ok(Self {
            key: (key != [0; AccountKey::LEN]).then_some(AccountKey::from_bytes(key)),
            ..account
        })
    }

    /// Encodes 507 Create Account; fails if there is no key.
    pub fn encode_create(&self) -> Result<Vec<u8>, EncodeError> {
        let key = self
            .key
            .as_ref()
            .ok_or(EncodeError::Invalid("account key"))?;
        self.write(key.as_bytes())
    }

    /// Encodes 510 Account Info, which leaves out the key.
    pub fn encode_info(&self) -> Result<Vec<u8>, EncodeError> {
        let mut field = [0; AccountKey::LEN];
        let [has_password, ignored_21 @ ..] = &mut field;
        *has_password = u8::from(self.has_password);
        *ignored_21 = self.ignored_21;
        self.write(&field)
    }

    /// Encodes 511 Set Account; `editor` names the account to change. Fails if the key is all
    /// zeros, which would keep the current one.
    pub fn encode_set(&self) -> Result<Vec<u8>, EncodeError> {
        const KEEP: AccountKey = AccountKey::from_bytes([0; AccountKey::LEN]);
        match &self.key {
            None => self.write(KEEP.as_bytes()),
            Some(key) if *key == KEEP => Err(EncodeError::Invalid("account key")),
            Some(key) => self.write(key.as_bytes()),
        }
    }

    /// Reads the record, and gives its key field as it is.
    fn read(buf: &[u8]) -> Result<([u8; AccountKey::LEN], Self), DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let privileges = Privileges::read(&mut r)?;
        let privilege_mask = Privileges::read(&mut r)?;
        let key = r.at(0x20).array()?;
        let created = r.at(0x40).u64()?;
        let modified = r.u64()?;
        let last_login = r.u64()?;
        let ignored_58 = r.at(0x58).array()?;
        let class_index = AccountClassIndex(r.at(0x76).u8()?);
        let color = Color::read(&mut r)?;
        let [login, name, comments, editor] = r.at(0x7a).array::<4>()?.map(usize::from);
        let ignored_7e = r.array()?;
        r.at(Self::HEADER_LEN);
        let account = Self {
            privileges,
            privilege_mask,
            created,
            modified,
            last_login,
            ignored_58,
            class_index,
            color,
            ignored_7e,
            login: r.vec(login)?,
            name: r.vec(name)?,
            comments: r.vec(comments)?,
            editor: r.vec(editor)?,
            padding: r.rest().to_vec(),
            ..Self::default()
        };
        Ok((key, account))
    }

    /// Writes the record with `key` as its key field, padded to 4 with zeros past the stored padding.
    fn write(&self, key: &[u8; AccountKey::LEN]) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .bytes(&self.privileges.encode())
            .bytes(&self.privilege_mask.encode())
            .bytes(key)
            .u64(self.created)
            .u64(self.modified)
            .u64(self.last_login)
            .bytes(&self.ignored_58)
            .u8(self.class_index.0)
            .bytes(&self.color.encode())
            .u8(len_u8(&self.login, "login")?)
            .u8(len_u8(&self.name, "account name")?)
            .u8(len_u8(&self.comments, "account comments")?)
            .u8(len_u8(&self.editor, "editor login")?)
            .bytes(&self.ignored_7e)
            .at(Self::HEADER_LEN)
            .bytes(&self.login)
            .bytes(&self.name)
            .bytes(&self.comments)
            .bytes(&self.editor)
            .bytes(&self.padding)
            .pad4()
            .finish())
    }
}

/// An entry of 513 Account List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountListEntry {
    /// Modification time in milliseconds.
    pub modified: u64,
    /// Last login time in milliseconds; 0 if never.
    pub last_login: u64,
    /// Bytes 0x10 to 0x17; 0 as sent.
    pub ignored_10: [u8; 8],
    /// [`Self::TURNS_ON`] and [`Self::TURNS_OFF`].
    pub overrides: u32,
    /// Bytes 0x1c to 0x1f; 0 as sent.
    pub ignored_1c: [u8; 4],
    /// Class index.
    pub class_index: AccountClassIndex,
    /// The color in the user list: the account's with Color Overrides Class, else its class's.
    pub color: Color,
    /// Bytes 0x26 and 0x27; 0 as sent.
    pub ignored_26: [u8; 2],
    /// Login.
    pub login: Vec<u8>,
    /// Account name.
    pub name: Vec<u8>,
    /// Bytes after the name up to the next multiple of 4, as received; empty in a new entry.
    pub padding: Vec<u8>,
}

impl AccountListEntry {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x28;
    /// In `overrides`, bit 0: the account turns on a privilege that its class does not grant.
    pub const TURNS_ON: u32 = 1;
    /// In `overrides`, bit 1: the account turns off a privilege that its class grants.
    pub const TURNS_OFF: u32 = 2;

    /// Decodes the payload of 513 Account List.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        Reader::new(buf).counted(|r| {
            r.need(Self::HEADER_LEN)?;
            let modified = r.u64()?;
            let last_login = r.u64()?;
            let ignored_10 = r.array()?;
            let overrides = r.u32()?;
            let ignored_1c = r.array()?;
            let class_index = AccountClassIndex(r.at(0x20).u8()?);
            let color = Color::read(r)?;
            let login_len = r.at(0x24).u8()?;
            let name_len = r.u8()?;
            let ignored_26 = r.array()?;
            r.at(Self::HEADER_LEN);
            Ok(Self {
                modified,
                last_login,
                ignored_10,
                overrides,
                ignored_1c,
                class_index,
                color,
                ignored_26,
                login: r.vec(usize::from(login_len))?,
                name: r.vec(usize::from(name_len))?,
                padding: r.padding(),
            })
        })
    }

    /// Encodes the payload of 513 Account List.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.counted(list, "account list", |w, account| {
            w.u64(account.modified)
                .u64(account.last_login)
                .bytes(&account.ignored_10)
                .u32(account.overrides)
                .bytes(&account.ignored_1c)
                .u8(account.class_index.0)
                .bytes(&account.color.encode())
                .u8(len_u8(&account.login, "login")?)
                .u8(len_u8(&account.name, "account name")?)
                .bytes(&account.ignored_26)
                .at(Self::HEADER_LEN)
                .bytes(&account.login)
                .bytes(&account.name)
                .bytes(&account.padding);
            Ok(())
        })?;
        Ok(w.finish())
    }
}

/// 803 Process List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcessList {
    /// Bytes of memory in use on the host.
    pub memory_used: u64,
    /// Bytes of memory on the host.
    pub memory_total: u64,
    /// Bytes 0x10 to 0x1b; meaning unknown.
    pub ignored: [u8; 0x0c],
    /// The processes.
    pub processes: Vec<Process>,
}

/// A process in 803 Process List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Process {
    /// Process ID; on a Mac, the low word of the process serial number.
    pub pid: u32,
    /// 0 on Linux; on a Mac, the high word of the process serial number.
    pub pid_high: u32,
    /// Start time in milliseconds.
    pub start_time: u64,
    /// 0 on Linux; on a Mac, the bytes in use of the process's memory partition.
    pub memory_used: u64,
    /// 0 on Linux; on a Mac, the size of the process's memory partition.
    pub memory_size: u64,
    /// CPU time in seconds, from `ps`; 0 on a Mac.
    pub cpu_time: u32,
    /// 0 on Linux; on a Mac, 1 for a background-only process.
    pub background: u32,
    /// `%CPU` from `ps`, or 0xff if unknown.
    pub cpu_percent: u8,
    /// `%MEM` from `ps`, or 0xff if unknown.
    pub memory_percent: u8,
    /// Bytes 0x2a to 0x38; 0 as sent.
    pub ignored_2a: [u8; 0x0f],
    /// Command line, cut at 0xff bytes.
    pub command: Vec<u8>,
    /// Third string, between the command and the user name; always empty on Linux.
    pub string_3b: Vec<u8>,
    /// User name.
    pub user: Vec<u8>,
    /// Bytes after the user name up to the next multiple of 4, as received; empty in a new entry.
    pub padding: Vec<u8>,
}

impl ProcessList {
    /// Size of the fixed part before the count.
    pub const HEADER_LEN: usize = 0x1c;
    const ENTRY_LEN: usize = 0x3c;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let memory_used = r.u64()?;
        let memory_total = r.u64()?;
        let ignored = r.array()?;
        let processes = r.at(Self::HEADER_LEN).counted(|r| {
            r.need(Self::ENTRY_LEN)?;
            let pid = r.u32()?;
            let pid_high = r.u32()?;
            let start_time = r.u64()?;
            let memory_used = r.u64()?;
            let memory_size = r.u64()?;
            let cpu_time = r.u32()?;
            let background = r.u32()?;
            let cpu_percent = r.at(0x28).u8()?;
            let memory_percent = r.u8()?;
            let ignored_2a = r.array()?;
            let user_len = r.at(0x39).u8()?;
            let command_len = r.u8()?;
            let string_3b_len = r.u8()?;
            r.at(Self::ENTRY_LEN);
            Ok(Process {
                pid,
                pid_high,
                start_time,
                memory_used,
                memory_size,
                cpu_time,
                background,
                cpu_percent,
                memory_percent,
                ignored_2a,
                command: r.vec(usize::from(command_len))?,
                string_3b: r.vec(usize::from(string_3b_len))?,
                user: r.vec(usize::from(user_len))?,
                padding: r.padding(),
            })
        })?;
        Ok(Self {
            memory_used,
            memory_total,
            ignored,
            processes,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.u64(self.memory_used)
            .u64(self.memory_total)
            .bytes(&self.ignored)
            .at(Self::HEADER_LEN)
            .counted(&self.processes, "process list", |w, process| {
                w.u32(process.pid)
                    .u32(process.pid_high)
                    .u64(process.start_time)
                    .u64(process.memory_used)
                    .u64(process.memory_size)
                    .u32(process.cpu_time)
                    .u32(process.background)
                    .u8(process.cpu_percent)
                    .u8(process.memory_percent)
                    .bytes(&process.ignored_2a)
                    .u8(len_u8(&process.user, "user")?)
                    .u8(len_u8(&process.command, "command")?)
                    .u8(len_u8(&process.string_3b, "string_3b")?)
                    .at(Self::ENTRY_LEN)
                    .bytes(&process.command)
                    .bytes(&process.string_3b)
                    .bytes(&process.user)
                    .bytes(&process.padding);
                Ok(())
            })?;
        Ok(w.finish())
    }
}

/// 804 Exit/Terminate Process.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ExitTerminateProcess {
    /// [`Self::KILL`] or [`Self::EXIT`], optionally with [`Self::RESTART`].
    pub flags: u32,
    /// Process ID.
    pub pid: u32,
    /// Must be 0 on Linux; on a Mac, the low half of the process serial number.
    pub value_08: u32,
}

impl ExitTerminateProcess {
    /// Payload length.
    pub const LEN: usize = 0x0c;
    /// Sends SIGKILL on Linux.
    pub const KILL: u32 = 1;
    /// Sends SIGTERM on Linux.
    pub const EXIT: u32 = 2;
    /// Starts the process again after it quits; unsupported (0x10005) on Linux.
    pub const RESTART: u32 = 4;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            flags: r.u32()?,
            pid: r.u32()?,
            value_08: r.u32()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        Writer::with_capacity(Self::LEN)
            .u32(self.flags)
            .u32(self.pid)
            .u32(self.value_08)
            .finish_array()
    }
}

/// 1101, 1102 and 1103: an item name with no length byte or padding.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderAccessName(pub Vec<u8>);

impl FolderAccessName {
    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        Ok(Self(buf.to_vec()))
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Vec<u8> {
        self.0.clone()
    }
}

/// 1106 Get Folder Access List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GetFolderAccessList {
    /// The optional u32; Client 1.620 sends 1 when it opens the file window.
    pub flags: Option<u32>,
    /// Bytes after the u32, or all of a payload under 4 bytes (under 4 long when `flags` is `None`).
    pub rest: Vec<u8>,
}

impl GetFolderAccessList {
    /// Length of the u32 when present.
    pub const FLAGS_LEN: usize = 4;

    /// Decodes the payload: a u32 if there are 4 bytes, then the rest.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        let flags = if buf.len() < Self::FLAGS_LEN {
            None
        } else {
            Some(r.u32()?)
        };
        Ok(Self {
            flags,
            rest: r.rest().to_vec(),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        if let Some(flags) = self.flags {
            w.u32(flags);
        }
        w.bytes(&self.rest).finish()
    }
}

/// An item of 1107 Folder Access List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderAccessItem {
    /// [`FolderAccess::BUILT_IN`] and [`FolderAccess::OWNER_IN_NAME`]; 1, 2 and 0 in the lab.
    pub flags: u32,
    /// Icon, as in a 401 File List entry; 0 for `[Default]`.
    pub icon: u32,
    /// Bytes 0x08 to 0x0f; never read, and 0 from the server.
    pub ignored_08: [u8; 8],
    /// Never read; a copy of byte 0xac of the item's record.
    pub ignored_10: u8,
    /// Item name.
    pub name: Vec<u8>,
    /// The item's owner login.
    pub owner: Vec<u8>,
    /// Description.
    pub description: Vec<u8>,
    /// Bytes after the description up to the next multiple of 4, as received; empty in a new item.
    pub padding: Vec<u8>,
}

impl FolderAccessItem {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x14;

    /// Decodes the payload of 1107 Folder Access List.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        Reader::new(buf).counted(|r| {
            r.need(Self::HEADER_LEN)?;
            let flags = r.u32()?;
            let icon = r.u32()?;
            let ignored_08 = r.array()?;
            let ignored_10 = r.u8()?;
            let [name, owner, description] = r.array::<3>()?.map(usize::from);
            r.at(Self::HEADER_LEN);
            Ok(Self {
                flags,
                icon,
                ignored_08,
                ignored_10,
                name: r.vec(name)?,
                owner: r.vec(owner)?,
                description: r.vec(description)?,
                padding: r.padding(),
            })
        })
    }

    /// Encodes the payload of 1107 Folder Access List.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.counted(list, "folder access list", |w, item| {
            w.u32(item.flags)
                .u32(item.icon)
                .bytes(&item.ignored_08)
                .u8(item.ignored_10)
                .u8(len_u8(&item.name, "item name")?)
                .u8(len_u8(&item.owner, "owner login")?)
                .u8(len_u8(&item.description, "description")?)
                .at(Self::HEADER_LEN);
            for s in [&item.name, &item.owner, &item.description, &item.padding] {
                w.bytes(s);
            }
            Ok(())
        })?;
        Ok(w.finish())
    }
}

/// A permission of a folder access rule, as in [`FolderAccess::class_rules`].
///
/// A rule holds the permissions in its top u16, with bit 0 in the top bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
#[non_exhaustive]
pub enum FolderRight {
    /// Can See Folder, which every other permission needs.
    SeeFolder = 0,
    /// See Folder Content: list the folder.
    SeeContent = 1,
    /// Read/Download Files.
    Read = 2,
    /// Create/Upload Files.
    CreateFiles = 3,
    /// Create/Upload Folders.
    CreateFolders = 4,
    /// Move In.
    MoveIn = 5,
    /// Move Out.
    MoveOut = 6,
    /// Alias In.
    AliasIn = 7,
    /// Alias Out.
    AliasOut = 8,
    /// Duplicate In.
    DuplicateIn = 9,
    /// Duplicate Out.
    DuplicateOut = 10,
    /// Delete Items.
    Delete = 11,
    /// Rename.
    Rename = 12,
    /// Set Item Attributes.
    SetAttributes = 13,
    /// Modify File Contents.
    ModifyContents = 14,
}

impl FolderRight {
    /// The bit of this permission in a rule.
    pub const fn mask(self) -> u32 {
        0x8000_0000 >> self as u8
    }

    /// Whether `rule` has this permission.
    pub const fn in_rule(self, rule: u32) -> bool {
        rule & self.mask() != 0
    }
}

/// A folder access record: 1100 Create Folder Access, 1104 Folder Access Info and 1105 Set Folder Access.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FolderAccess {
    /// Never read; 0 from the clients and the server's built-in items.
    pub ignored_00: u32,
    /// [`Self::BUILT_IN`] and [`Self::OWNER_IN_NAME`].
    pub flags: u32,
    /// Icon, such as 0x2c for Dropbox.
    pub icon: u32,
    /// One rule per account class, by class index: [`FolderRight`] bits in the top u16.
    pub class_rules: [u32; 32],
    /// The rule for a user whose login is the item's owner.
    pub owner_rule: u32,
    /// Bytes 0x90 to 0xac: never read, but 1107 copies byte 0xac.
    pub ignored_90: [u8; 0x1d],
    /// Item name, the tag in a folder name, such as `DB`.
    pub name: Vec<u8>,
    /// Owner login.
    pub owner: Vec<u8>,
    /// Description.
    pub description: Vec<u8>,
    /// A string between the description and the current name that nothing reads; empty as sent.
    pub ignored_b0: Vec<u8>,
    /// In 1105, the name of the item to change.
    pub current_name: Vec<u8>,
    /// Six strings after the current name that nothing reads; empty as sent.
    pub ignored_b2: [Vec<u8>; 6],
    /// Bytes after the strings, uninitialized padding to 4 on the wire; empty in a new record.
    pub padding: Vec<u8>,
}

impl FolderAccess {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0xb8;
    /// In [`Self::flags`], the item is built in, as `[Default]` is.
    pub const BUILT_IN: u32 = 1;
    /// In [`Self::flags`], folder names carry the owner login.
    pub const OWNER_IN_NAME: u32 = 2;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let ignored_00 = r.u32()?;
        let flags = r.u32()?;
        let icon = r.u32()?;
        let mut class_rules = [0; 32];
        for class_rule in &mut class_rules {
            *class_rule = r.u32()?;
        }
        let owner_rule = r.u32()?;
        let ignored_90 = r.array()?;
        let [name, owner, description, ignored_b0, current_name] = r.array::<5>()?.map(usize::from);
        let ignored_b2_len = r.array::<6>()?.map(usize::from);
        let name = r.vec(name)?;
        let owner = r.vec(owner)?;
        let description = r.vec(description)?;
        let ignored_b0 = r.vec(ignored_b0)?;
        let current_name = r.vec(current_name)?;
        let mut ignored_b2: [Vec<u8>; 6] = Default::default();
        for (s, len) in ignored_b2.iter_mut().zip(ignored_b2_len) {
            *s = r.vec(len)?;
        }
        Ok(Self {
            ignored_00,
            flags,
            icon,
            class_rules,
            owner_rule,
            ignored_90,
            name,
            owner,
            description,
            ignored_b0,
            current_name,
            ignored_b2,
            padding: r.rest().to_vec(),
        })
    }

    /// Encodes the payload, padded to 4 with zeros past the stored padding.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.u32(self.ignored_00).u32(self.flags).u32(self.icon);
        for &rule in &self.class_rules {
            w.u32(rule);
        }
        w.u32(self.owner_rule)
            .bytes(&self.ignored_90)
            .u8(len_u8(&self.name, "item name")?)
            .u8(len_u8(&self.owner, "owner login")?)
            .u8(len_u8(&self.description, "description")?)
            .u8(len_u8(&self.ignored_b0, "string at 0xb0")?)
            .u8(len_u8(&self.current_name, "current name")?);
        for s in &self.ignored_b2 {
            w.u8(len_u8(s, "string at 0xb2 to 0xb7")?);
        }
        for s in [
            &self.name,
            &self.owner,
            &self.description,
            &self.ignored_b0,
            &self.current_name,
        ] {
            w.bytes(s);
        }
        for s in &self.ignored_b2 {
            w.bytes(s);
        }
        Ok(w.bytes(&self.padding).pad4().finish())
    }
}
