//! Chat: 201 Delete Chat through 222 Get Chat DCC Addresses.

use super::user::UserId;
use super::{DecodeError, EncodeError};
use crate::wire::{len_u32, len_u8, Reader, Writer};

/// The ID of Public Chat, which always exists.
#[deprecated(note = "use `ChatId::PUBLIC`")]
pub const PUBLIC_CHAT: ChatId = ChatId::PUBLIC;

/// A chat's number. It is the whole payload of 201 Delete Chat, 204 Leave Chat,
/// 218 Get Chat, and 222 Get Chat DCC Addresses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChatId(pub u32);

impl ChatId {
    /// Public Chat, which always exists.
    pub const PUBLIC: Self = Self(1);

    /// Payload length.
    pub const LEN: usize = 4;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self(r.u32()?))
    }

    /// Encodes the payload.
    pub const fn encode(&self) -> [u8; Self::LEN] {
        self.0.to_be_bytes()
    }
}

/// 202 Join Chat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JoinChat {
    /// Chat ID.
    pub chat_id: ChatId,
    /// Key, needed for private chats.
    pub key: u32,
}

impl JoinChat {
    /// Payload length.
    pub const LEN: usize = 8;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            chat_id: ChatId(r.u32()?),
            key: r.u32()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut out = [0; Self::LEN];
        out[..4].copy_from_slice(&self.chat_id.0.to_be_bytes());
        out[4..].copy_from_slice(&self.key.to_be_bytes());
        out
    }
}

/// 203 Chat Window Info, the reply to 202 Join Chat, and 216 Create Private
/// Chat (R), the reply to 200 Create Private Chat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatWindowInfo {
    /// When the topic was last set, in milliseconds.
    pub time: u64,
    /// Chat ID.
    pub chat_id: ChatId,
    /// Key.
    pub key: u32,
    /// Bytes 0x10 to 0x13; unused, 0 from the server.
    pub ignored_10: [u8; 4],
    /// Flags: [`ChatRecord::PRIVATE`], [`ChatRecord::VOICE`], and [`ChatRecord::INTERVIEW`].
    pub flags: u16,
    /// Bytes 0x18 to 0x1d; unused, 0 from the server.
    pub ignored_18: [u8; 6],
    /// Byte 0x23; 0 from the server, and the client counts it as a string length.
    pub ignored_23: u8,
    /// User IDs of the members, the joiner included.
    pub members: Vec<UserId>,
    /// The chat's name.
    pub name: Vec<u8>,
    /// The topic.
    pub topic: Vec<u8>,
    /// The nick that set the topic.
    pub topic_setter: Vec<u8>,
    /// The IRC server.
    pub irc_server: Vec<u8>,
    /// The IRC channel.
    pub irc_channel: Vec<u8>,
}

impl ChatWindowInfo {
    /// Size of the fixed part before the member IDs.
    pub const HEADER_LEN: usize = 0x24;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let time = r.u64()?;
        let chat_id = ChatId(r.at(8).u32()?);
        let key = r.at(0x0c).u32()?;
        let ignored_10 = r.at(0x10).array()?;
        let flags = r.at(0x14).u16()?;
        let count = usize::from(r.at(0x16).u16()?);
        let ignored_18 = r.at(0x18).array()?;
        let [irc_server_len, irc_channel_len, name_len, topic_len, topic_setter_len] =
            r.at(0x1e).array::<5>()?.map(usize::from);
        let ignored_23 = r.at(0x23).u8()?;
        r.at(Self::HEADER_LEN);
        let members = (0..count)
            .map(|_| r.u32().map(UserId))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            time,
            chat_id,
            key,
            ignored_10,
            flags,
            ignored_18,
            ignored_23,
            members,
            name: r.vec(name_len)?,
            topic: r.vec(topic_len)?,
            topic_setter: r.vec(topic_setter_len)?,
            irc_server: r.vec(irc_server_len)?,
            irc_channel: r.vec(irc_channel_len)?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let count =
            u16::try_from(self.members.len()).map_err(|_| EncodeError::TooLong("members"))?;
        let mut w = Writer::new();
        w.u64(self.time)
            .u32(self.chat_id.0)
            .u32(self.key)
            .at(0x10)
            .bytes(&self.ignored_10)
            .u16(self.flags)
            .u16(count)
            .at(0x18)
            .bytes(&self.ignored_18)
            .at(0x1e)
            .u8(len_u8(&self.irc_server, "IRC server")?)
            .u8(len_u8(&self.irc_channel, "IRC channel")?)
            .u8(len_u8(&self.name, "chat name")?)
            .u8(len_u8(&self.topic, "chat topic")?)
            .u8(len_u8(&self.topic_setter, "topic setter")?)
            .u8(self.ignored_23)
            .at(Self::HEADER_LEN);
        for &id in &self.members {
            w.u32(id.0);
        }
        for s in [
            &self.name,
            &self.topic,
            &self.topic_setter,
            &self.irc_server,
            &self.irc_channel,
        ] {
            w.bytes(s);
        }
        Ok(w.finish())
    }
}

/// 205 Chat User Joined and 206 Chat User Departed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChatUserChange {
    /// Chat ID.
    pub chat_id: ChatId,
    /// The user who joined or left.
    pub user_id: UserId,
    /// [`Self::JOINED`] in 205 and [`Self::DEPARTED`] in 206: the low byte of a little-endian u32.
    pub kind: u8,
    /// Bytes 0x09 to 0x0b; the high bytes of `kind`, 0 from the server.
    pub ignored_09: [u8; 3],
}

impl ChatUserChange {
    /// Payload length.
    pub const LEN: usize = 0x0c;
    /// The `kind` of 205 Chat User Joined.
    pub const JOINED: u8 = 0;
    /// The `kind` of 206 Chat User Departed.
    pub const DEPARTED: u8 = 1;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            chat_id: ChatId(r.u32()?),
            user_id: UserId(r.u32()?),
            kind: r.u8()?,
            ignored_09: r.array()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut out = [0; Self::LEN];
        out[..4].copy_from_slice(&self.chat_id.0.to_be_bytes());
        out[4..8].copy_from_slice(&self.user_id.0.to_be_bytes());
        out[8] = self.kind;
        out[9..].copy_from_slice(&self.ignored_09);
        out
    }
}

/// 207 Send Chat Text and 208 Receive Chat Text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatText {
    /// Chat ID.
    pub chat_id: ChatId,
    /// The sender in 208 Receive Chat Text; the server ignores it in 207.
    pub user_id: UserId,
    /// Flags: [`Self::ACTION`] or 0.
    pub flags: u16,
    /// Bytes 0x0a and 0x0b; unused, 0 from the client.
    pub ignored_0a: [u8; 2],
    /// Message text.
    pub text: Vec<u8>,
}

impl ChatText {
    /// Size of the fixed part before the text.
    pub const HEADER_LEN: usize = 0x0c;
    /// Longest text the server forwards whole: it cuts the payload to 0x1000 bytes.
    pub const MAX_TEXT_LEN: usize = 0x1000 - Self::HEADER_LEN;
    /// In `flags`, bit 0: the text is an action, as `/me` sends.
    pub const ACTION: u16 = 1;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        Ok(Self {
            chat_id: ChatId(r.u32()?),
            user_id: UserId(r.u32()?),
            flags: r.u16()?,
            ignored_0a: r.array()?,
            text: r.at(Self::HEADER_LEN).rest().to_vec(),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        if self.text.len() > Self::MAX_TEXT_LEN {
            return Err(EncodeError::TooLong("chat text"));
        }
        Ok(Writer::new()
            .u32(self.chat_id.0)
            .u32(self.user_id.0)
            .u16(self.flags)
            .bytes(&self.ignored_0a)
            .at(Self::HEADER_LEN)
            .bytes(&self.text)
            .finish())
    }
}

/// 209 Set Chat Topic.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetChatTopic {
    /// Chat ID.
    pub chat_id: ChatId,
    /// Bytes 0x04 to 0x09; unused, 0 from the client.
    pub ignored_04: [u8; 6],
    /// Byte 0x0b; unused, 0 from the client.
    pub ignored_0b: u8,
    /// New topic.
    pub topic: Vec<u8>,
    /// Bytes after the topic, which the server ignores; empty from the client.
    pub rest: Vec<u8>,
}

impl SetChatTopic {
    /// Size of the fixed part before the topic.
    pub const HEADER_LEN: usize = 0x0c;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let chat_id = ChatId(r.u32()?);
        let ignored_04 = r.array()?;
        let topic_len = r.at(0x0a).u8()?;
        let ignored_0b = r.u8()?;
        Ok(Self {
            chat_id,
            ignored_04,
            ignored_0b,
            topic: r.at(Self::HEADER_LEN).vec(usize::from(topic_len))?,
            rest: r.rest().to_vec(),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .u32(self.chat_id.0)
            .bytes(&self.ignored_04)
            .at(0x0a)
            .u8(len_u8(&self.topic, "topic")?)
            .u8(self.ignored_0b)
            .at(Self::HEADER_LEN)
            .bytes(&self.topic)
            .bytes(&self.rest)
            .finish())
    }
}

/// 210 Chat Topic Changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatTopicChanged {
    /// When the topic was set, in milliseconds.
    pub time: u64,
    /// Chat ID.
    pub chat_id: ChatId,
    /// The user who set the topic.
    pub user_id: UserId,
    /// Bytes 0x10 to 0x17; unused, 0 from the server.
    pub ignored_10: [u8; 8],
    /// Bytes 0x1a and 0x1b; unused, 0 from the server.
    pub ignored_1a: [u8; 2],
    /// New topic.
    pub topic: Vec<u8>,
    /// The setter's nick.
    pub nick: Vec<u8>,
}

impl ChatTopicChanged {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x1c;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let time = r.u64()?;
        let chat_id = ChatId(r.at(8).u32()?);
        let user_id = UserId(r.at(0x0c).u32()?);
        let ignored_10 = r.at(0x10).array()?;
        let topic_len = r.at(0x18).u8()?;
        let nick_len = r.u8()?;
        let ignored_1a = r.at(0x1a).array()?;
        r.at(Self::HEADER_LEN);
        Ok(Self {
            time,
            chat_id,
            user_id,
            ignored_10,
            ignored_1a,
            topic: r.vec(usize::from(topic_len))?,
            nick: r.vec(usize::from(nick_len))?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .u64(self.time)
            .u32(self.chat_id.0)
            .u32(self.user_id.0)
            .at(0x10)
            .bytes(&self.ignored_10)
            .at(0x18)
            .u8(len_u8(&self.topic, "topic")?)
            .u8(len_u8(&self.nick, "nick")?)
            .bytes(&self.ignored_1a)
            .at(Self::HEADER_LEN)
            .bytes(&self.topic)
            .bytes(&self.nick)
            .finish())
    }
}

/// 211 Chat Invite.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatInvite {
    /// Chat ID.
    pub chat_id: ChatId,
    /// Bytes 0x04 to 0x07; unused, 0 from the client.
    pub ignored_04: [u8; 4],
    /// Bytes 0x0a to 0x0e; unused, 0 from the client.
    pub ignored_0a: [u8; 5],
    /// User IDs of the invitees.
    pub user_ids: Vec<UserId>,
    /// Message to the invitees.
    pub message: Vec<u8>,
}

impl ChatInvite {
    /// Size of the fixed part before the user IDs.
    pub const HEADER_LEN: usize = 0x10;
    /// Most invitees the server accepts.
    pub const MAX_INVITEES: usize = 20;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let chat_id = ChatId(r.u32()?);
        let ignored_04 = r.at(4).array()?;
        let count = usize::from(r.at(8).u16()?);
        let ignored_0a = r.at(0x0a).array()?;
        let message_len = r.at(0x0f).u8()?;
        r.at(Self::HEADER_LEN);
        let user_ids = (0..count)
            .map(|_| r.u32().map(UserId))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            chat_id,
            ignored_04,
            ignored_0a,
            user_ids,
            message: r.vec(usize::from(message_len))?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        if self.user_ids.len() > Self::MAX_INVITEES {
            return Err(EncodeError::TooLong("invitees"));
        }
        let count =
            u16::try_from(self.user_ids.len()).map_err(|_| EncodeError::TooLong("invitees"))?;
        let mut w = Writer::new();
        w.u32(self.chat_id.0)
            .bytes(&self.ignored_04)
            .u16(count)
            .bytes(&self.ignored_0a)
            .at(0x0f)
            .u8(len_u8(&self.message, "invite message")?)
            .at(Self::HEADER_LEN);
        for &id in &self.user_ids {
            w.u32(id.0);
        }
        Ok(w.bytes(&self.message).finish())
    }
}

/// 212 Chat Invitation, sent to each invitee of 211 Chat Invite.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatInvitation {
    /// Chat ID.
    pub chat_id: ChatId,
    /// Key, for 202 Join Chat.
    pub key: u32,
    /// The inviter.
    pub user_id: UserId,
    /// Bytes 0x0c and 0x0d; unused, 0 from the server.
    pub ignored_0c: [u8; 2],
    /// The invitee count of the 211 Chat Invite, copied as sent.
    pub invitee_count: u16,
    /// Number of members in the chat.
    pub member_count: u16,
    /// Bytes 0x12 to 0x17; unused, 0 from the server.
    pub ignored_12: [u8; 6],
    /// Byte 0x1b; unused, 0 from the server.
    pub ignored_1b: u8,
    /// The inviter's message.
    pub message: Vec<u8>,
    /// Chat name.
    pub name: Vec<u8>,
    /// Chat topic.
    pub topic: Vec<u8>,
}

impl ChatInvitation {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x1c;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let chat_id = ChatId(r.u32()?);
        let key = r.u32()?;
        let user_id = UserId(r.u32()?);
        let ignored_0c = r.at(0x0c).array()?;
        let invitee_count = r.u16()?;
        let member_count = r.u16()?;
        let ignored_12 = r.array()?;
        let [message_len, name_len, topic_len] = r.at(0x18).array::<3>()?.map(usize::from);
        let ignored_1b = r.u8()?;
        r.at(Self::HEADER_LEN);
        Ok(Self {
            chat_id,
            key,
            user_id,
            ignored_0c,
            invitee_count,
            member_count,
            ignored_12,
            ignored_1b,
            message: r.vec(message_len)?,
            name: r.vec(name_len)?,
            topic: r.vec(topic_len)?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .u32(self.chat_id.0)
            .u32(self.key)
            .u32(self.user_id.0)
            .bytes(&self.ignored_0c)
            .u16(self.invitee_count)
            .u16(self.member_count)
            .bytes(&self.ignored_12)
            .at(0x18)
            .u8(len_u8(&self.message, "invite message")?)
            .u8(len_u8(&self.name, "chat name")?)
            .u8(len_u8(&self.topic, "chat topic")?)
            .u8(self.ignored_1b)
            .at(Self::HEADER_LEN)
            .bytes(&self.message)
            .bytes(&self.name)
            .bytes(&self.topic)
            .finish())
    }
}

/// An entry of 215 Chat List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatListEntry {
    /// Chat ID.
    pub chat_id: ChatId,
    /// Key.
    pub key: u32,
    /// Bytes 0x08 to 0x0d; unused, 0 from the server.
    pub ignored: [u8; 6],
    /// Flags: bit 1 voice.
    pub flags: u16,
    /// Number of members.
    pub member_count: u16,
    /// Chat name.
    pub name: Vec<u8>,
    /// Description.
    pub description: Vec<u8>,
    /// Bytes after the description up to the next multiple of 4, 0 from the server; empty in a new entry.
    pub padding: Vec<u8>,
}

impl ChatListEntry {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x14;

    /// Decodes the payload of 215 Chat List.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        let mut list_reader = Reader::new(buf);
        let count = list_reader.len32()?;
        let mut rest = list_reader.rest();
        let mut list = Vec::with_capacity(count.min(buf.len()));
        for _ in 0..count {
            let mut r = Reader::new(rest);
            r.need(Self::HEADER_LEN)?;
            let chat_id = ChatId(r.u32()?);
            let key = r.u32()?;
            let ignored = r.at(8).array()?;
            let flags = r.at(0x0e).u16()?;
            let member_count = r.at(0x10).u16()?;
            let name_len = r.at(0x12).u8()?;
            let description_len = r.u8()?;
            r.at(Self::HEADER_LEN);
            list.push(Self {
                chat_id,
                key,
                ignored,
                flags,
                member_count,
                name: r.vec(usize::from(name_len))?,
                description: r.vec(usize::from(description_len))?,
                padding: r.padding(),
            });
            rest = r.rest();
        }
        Ok(list)
    }

    /// Encodes the payload of 215 Chat List.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.u32(len_u32(list.len(), "chat list")?);
        for entry in list {
            let start = w.len();
            w.u32(entry.chat_id.0)
                .u32(entry.key)
                .bytes(&entry.ignored)
                .u16(entry.flags)
                .u16(entry.member_count)
                .u8(len_u8(&entry.name, "chat name")?)
                .u8(len_u8(&entry.description, "chat description")?)
                .at(start.saturating_add(Self::HEADER_LEN))
                .bytes(&entry.name)
                .bytes(&entry.description)
                .bytes(&entry.padding)
                .pad4();
        }
        Ok(w.finish())
    }
}

/// One member's entry in 223 Chat DCC Addresses.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DccAddress {
    /// User ID.
    pub user_id: UserId,
    /// Bytes 0x04 to 0x0d; unused, 0 from the server.
    pub ignored_04: [u8; 10],
    /// `ip:port` text of the member's DCC listener.
    pub address: Vec<u8>,
    /// The string that the length at 0x0f counts; no server writes one.
    pub ignored_0f: Vec<u8>,
    /// Bytes after the strings up to the next multiple of 4: uninitialized memory from the server.
    pub padding: Vec<u8>,
}

impl DccAddress {
    /// Size of the fixed part before the address.
    pub const HEADER_LEN: usize = 0x10;

    /// Decodes the payload of 223 Chat DCC Addresses: entries until the end.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        let mut rest = buf;
        let mut list = Vec::new();
        while !rest.is_empty() {
            let mut r = Reader::new(rest);
            r.need(Self::HEADER_LEN)?;
            let user_id = UserId(r.u32()?);
            let ignored_04 = r.array()?;
            let address_len = r.at(0x0e).u8()?;
            let ignored_0f_len = r.u8()?;
            r.at(Self::HEADER_LEN);
            list.push(Self {
                user_id,
                ignored_04,
                address: r.vec(usize::from(address_len))?,
                ignored_0f: r.vec(usize::from(ignored_0f_len))?,
                padding: r.padding(),
            });
            rest = r.rest();
        }
        Ok(list)
    }

    /// Encodes the payload of 223 Chat DCC Addresses.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        for entry in list {
            w.u32(entry.user_id.0)
                .bytes(&entry.ignored_04)
                .u8(len_u8(&entry.address, "DCC address")?)
                .u8(len_u8(&entry.ignored_0f, "string at 0x0f")?)
                .bytes(&entry.address)
                .bytes(&entry.ignored_0f)
                .bytes(&entry.padding)
                .pad4();
        }
        Ok(w.finish())
    }
}

/// The chat record of 217 Create Chat, 219 Chat Info and 220 Set Chat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChatRecord {
    /// Chat ID.
    pub chat_id: ChatId,
    /// Key; 0 from the client.
    pub key: u32,
    /// Bytes 0x08 to 0x13; unused, 0 from the client and the server.
    pub ignored_08: [u8; 0x0c],
    /// Account classes that may join, most significant bit = class 0.
    pub join_classes: u32,
    /// Account classes that may send text.
    pub send_classes: u32,
    /// Account classes that may set the topic.
    pub topic_classes: u32,
    /// Bytes 0x20 to 0x27; unused, 0 from the client and the server.
    pub ignored_20: [u8; 8],
    /// Flags: [`ChatRecord::PRIVATE`], [`ChatRecord::VOICE`], and [`ChatRecord::INTERVIEW`].
    pub flags: u16,
    /// Bytes 0x2e and 0x2f; unused, 0 from the client and the server.
    pub ignored_2e: [u8; 2],
    /// Chat name.
    pub name: Vec<u8>,
    /// Description.
    pub description: Vec<u8>,
    /// IRC server, `host:port`; the client adds `:6667` when the port is missing.
    pub irc_server: Vec<u8>,
    /// IRC channel; the client adds `#` if the name has none.
    pub irc_channel: Vec<u8>,
}

impl ChatRecord {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x30;
    /// In `flags`, bit 0: only invited users may join.
    pub const PRIVATE: u16 = 1;
    /// In `flags`, bit 1: the chat has voice.
    pub const VOICE: u16 = 2;
    /// In `flags`, bit 2: Interview Mode.
    pub const INTERVIEW: u16 = 4;

    /// Decodes the record.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        Ok(Self::decode_prefix(buf)?.0)
    }

    /// Decodes the record at the start of `buf` and returns it with its length.
    pub fn decode_prefix(buf: &[u8]) -> Result<(Self, usize), DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let chat_id = ChatId(r.u32()?);
        let key = r.u32()?;
        let ignored_08 = r.at(8).array()?;
        let join_classes = r.at(0x14).u32()?;
        let send_classes = r.at(0x18).u32()?;
        let topic_classes = r.at(0x1c).u32()?;
        let ignored_20 = r.at(0x20).array()?;
        let flags = r.at(0x28).u16()?;
        let [name, description, irc_server, irc_channel] =
            r.at(0x2a).array::<4>()?.map(usize::from);
        let ignored_2e = r.at(0x2e).array()?;
        r.at(Self::HEADER_LEN);
        let record = Self {
            chat_id,
            key,
            ignored_08,
            join_classes,
            send_classes,
            topic_classes,
            ignored_20,
            flags,
            ignored_2e,
            name: r.vec(name)?,
            description: r.vec(description)?,
            irc_server: r.vec(irc_server)?,
            irc_channel: r.vec(irc_channel)?,
        };
        Ok((record, r.pos()))
    }

    /// The earlier name of [`Self::decode_prefix`].
    #[deprecated(note = "use `decode_prefix`")]
    pub fn decode_with_len(buf: &[u8]) -> Result<(Self, usize), DecodeError> {
        Self::decode_prefix(buf)
    }

    /// Encodes the record.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.u32(self.chat_id.0)
            .u32(self.key)
            .bytes(&self.ignored_08)
            .at(0x14)
            .u32(self.join_classes)
            .u32(self.send_classes)
            .u32(self.topic_classes)
            .bytes(&self.ignored_20)
            .at(0x28)
            .u16(self.flags)
            .u8(len_u8(&self.name, "chat name")?)
            .u8(len_u8(&self.description, "chat description")?)
            .u8(len_u8(&self.irc_server, "irc_server string")?)
            .u8(len_u8(&self.irc_channel, "irc_channel string")?)
            .bytes(&self.ignored_2e)
            .at(Self::HEADER_LEN);
        for s in [
            &self.name,
            &self.description,
            &self.irc_server,
            &self.irc_channel,
        ] {
            w.bytes(s);
        }
        Ok(w.finish())
    }
}

/// 221 Chat Deleted, sent to each member of a chat that 201 Delete Chat removes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ChatDeleted {
    /// Chat ID.
    pub chat_id: ChatId,
    /// The user who deleted it.
    pub user_id: UserId,
}

impl ChatDeleted {
    /// Payload length.
    pub const LEN: usize = 8;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            chat_id: ChatId(r.u32()?),
            user_id: UserId(r.u32()?),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut out = [0; Self::LEN];
        out[..4].copy_from_slice(&self.chat_id.0.to_be_bytes());
        out[4..].copy_from_slice(&self.user_id.0.to_be_bytes());
        out
    }
}
