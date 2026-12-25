//! News: 600 to 614, from Create Newsgroup to News Message Deleted.

use super::{DecodeError, EncodeError};
use crate::wire::{len_u16, len_u32, len_u8, Reader, Writer};

/// An entry of 606 Newsgroup List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewsgroupEntry {
    /// Time of the last post in milliseconds.
    pub time: u64,
    /// Newsgroup ID.
    pub group_id: NewsgroupId,
    /// Bytes 0x0c to 0x0f; unused, and 0 from the server.
    pub ignored_0c: [u8; 4],
    /// Number of messages in the group.
    pub message_count: u16,
    /// Bytes 0x12 to 0x15; unused, and 0 from the server.
    pub ignored_12: [u8; 4],
    /// Newsgroup name.
    pub name: Vec<u8>,
    /// Description.
    pub description: Vec<u8>,
    /// Bytes after the description up to the next multiple of 4, as received; empty in a new entry.
    pub padding: Vec<u8>,
}

impl NewsgroupEntry {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x18;

    /// Decodes the payload of 606 Newsgroup List.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        let mut list_reader = Reader::new(buf);
        let count = list_reader.len32()?;
        let mut rest = list_reader.rest();
        let mut list = Vec::with_capacity(count.min(buf.len()));
        for _ in 0..count {
            let mut r = Reader::new(rest);
            r.need(Self::HEADER_LEN)?;
            let time = r.u64()?;
            let group_id = NewsgroupId(r.at(8).u32()?);
            let ignored_0c = r.at(0x0c).array()?;
            let message_count = r.at(0x10).u16()?;
            let ignored_12 = r.at(0x12).array()?;
            let name_len = r.at(0x16).u8()?;
            let description_len = r.u8()?;
            r.at(Self::HEADER_LEN);
            list.push(Self {
                time,
                group_id,
                ignored_0c,
                message_count,
                ignored_12,
                name: r.vec(usize::from(name_len))?,
                description: r.vec(usize::from(description_len))?,
                padding: r.padding(),
            });
            rest = r.rest();
        }
        Ok(list)
    }

    /// Encodes the payload of 606 Newsgroup List.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.u32(len_u32(list.len(), "list")?);
        for entry in list {
            let start = w.len();
            w.u64(entry.time)
                .u32(entry.group_id.0)
                .bytes(&entry.ignored_0c)
                .u16(entry.message_count)
                .bytes(&entry.ignored_12)
                .u8(len_u8(&entry.name, "newsgroup name")?)
                .u8(len_u8(&entry.description, "newsgroup description")?)
                .at(start.saturating_add(Self::HEADER_LEN))
                .bytes(&entry.name)
                .bytes(&entry.description)
                .bytes(&entry.padding)
                .pad4();
        }
        Ok(w.finish())
    }
}

/// 603 Newsgroup Info, and the request of 600 Create Newsgroup and 604 Set Newsgroup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewsgroupInfo {
    /// Newsgroup ID.
    pub group_id: NewsgroupId,
    /// Bytes 0x04 to 0x0f; unused, and 0 from both ends.
    pub ignored_04: [u8; 0x0c],
    /// Time of the last post in milliseconds.
    pub time: u64,
    /// Classes that may read, class 0 in the top bit.
    pub read_classes: u32,
    /// Classes that may post, class 0 in the top bit.
    pub post_classes: u32,
    /// Unused; the server keeps and echoes it, `01 00 00 00` for General News, and the client sends 0.
    pub ignored_20: [u8; 4],
    /// Bytes 0x24 to 0x2f; unused, and 0 from both ends.
    pub ignored_24: [u8; 0x0c],
    /// Number of messages in the group; the server ignores it in a request.
    pub message_count: u16,
    /// Archive size in KiB, which the server clamps to 4 to 1024; 50 by default.
    pub size_limit_kib: u16,
    /// Bytes 0x34 to 0x3b; unused, and 0 from both ends.
    pub ignored_34: [u8; 8],
    /// Bytes 0x3e and 0x3f; unused, and 0 from both ends.
    pub ignored_3e: [u8; 2],
    /// Newsgroup name.
    pub name: Vec<u8>,
    /// Description.
    pub description: Vec<u8>,
}

impl NewsgroupInfo {
    /// Size of the fixed part before the name.
    pub const HEADER_LEN: usize = 0x40;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let group_id = NewsgroupId(r.u32()?);
        let ignored_04 = r.array()?;
        let time = r.at(0x10).u64()?;
        let read_classes = r.at(0x18).u32()?;
        let post_classes = r.at(0x1c).u32()?;
        let ignored_20 = r.at(0x20).array()?;
        let ignored_24 = r.at(0x24).array()?;
        let message_count = r.at(0x30).u16()?;
        let size_limit_kib = r.at(0x32).u16()?;
        let ignored_34 = r.at(0x34).array()?;
        let name_len = r.at(0x3c).u8()?;
        let description_len = r.u8()?;
        let ignored_3e = r.at(0x3e).array()?;
        r.at(Self::HEADER_LEN);
        Ok(Self {
            group_id,
            ignored_04,
            time,
            read_classes,
            post_classes,
            ignored_20,
            ignored_24,
            message_count,
            size_limit_kib,
            ignored_34,
            ignored_3e,
            name: r.vec(usize::from(name_len))?,
            description: r.vec(usize::from(description_len))?,
        })
    }

    /// Encodes the payload, without padding.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .u32(self.group_id.0)
            .bytes(&self.ignored_04)
            .at(0x10)
            .u64(self.time)
            .u32(self.read_classes)
            .u32(self.post_classes)
            .at(0x20)
            .bytes(&self.ignored_20)
            .bytes(&self.ignored_24)
            .at(0x30)
            .u16(self.message_count)
            .u16(self.size_limit_kib)
            .bytes(&self.ignored_34)
            .at(0x3c)
            .u8(len_u8(&self.name, "newsgroup name")?)
            .u8(len_u8(&self.description, "newsgroup description")?)
            .bytes(&self.ignored_3e)
            .at(Self::HEADER_LEN)
            .bytes(&self.name)
            .bytes(&self.description)
            .finish())
    }
}

/// A news message, as in 608 News Messages and 610 News Message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewsMessage {
    /// Post time in milliseconds.
    pub time: u64,
    /// Newsgroup ID.
    pub group_id: NewsgroupId,
    /// Message ID within the group.
    pub message_id: u32,
    /// Bytes 0x10 to 0x17; unused, and 0 from the server.
    pub ignored_10: [u8; 8],
    /// Bytes 0x1a and 0x1b; unused, and 0 from the server.
    pub ignored_1a: [u8; 2],
    /// Byte 0x1f; unused, and 0 from the server.
    pub ignored_1f: u8,
    /// Poster's name.
    pub poster: Vec<u8>,
    /// Poster's login, which 612 Delete News Message checks.
    pub login: Vec<u8>,
    /// Subject.
    pub subject: Vec<u8>,
    /// Body text.
    pub body: Vec<u8>,
    /// Bytes after the body up to the next multiple of 4, often uninitialized memory; empty in a new message.
    pub padding: Vec<u8>,
}

impl NewsMessage {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x20;

    /// Decodes the payload of 610 News Message.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        Ok(Self::decode_prefix(buf)?.0)
    }

    /// Decodes the message at the start of `buf` and returns it with its padded length.
    pub fn decode_prefix(buf: &[u8]) -> Result<(Self, usize), DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let time = r.u64()?;
        let group_id = NewsgroupId(r.at(8).u32()?);
        let message_id = r.at(0x0c).u32()?;
        let ignored_10 = r.at(0x10).array()?;
        let body_len = r.at(0x18).u16()?;
        let ignored_1a = r.at(0x1a).array()?;
        let poster_len = r.at(0x1c).u8()?;
        let login_len = r.u8()?;
        let subject_len = r.u8()?;
        let ignored_1f = r.at(0x1f).u8()?;
        r.at(Self::HEADER_LEN);
        let message = Self {
            time,
            group_id,
            message_id,
            ignored_10,
            ignored_1a,
            ignored_1f,
            poster: r.vec(usize::from(poster_len))?,
            login: r.vec(usize::from(login_len))?,
            subject: r.vec(usize::from(subject_len))?,
            body: r.vec(usize::from(body_len))?,
            padding: r.padding(),
        };
        Ok((message, r.pos()))
    }

    /// Encodes the message, padded to 4 with zeros past the stored padding.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.u64(self.time)
            .u32(self.group_id.0)
            .u32(self.message_id)
            .at(0x10)
            .bytes(&self.ignored_10)
            .u16(len_u16(&self.body, "body")?)
            .bytes(&self.ignored_1a)
            .at(0x1c)
            .u8(len_u8(&self.poster, "poster")?)
            .u8(len_u8(&self.login, "login")?)
            .u8(len_u8(&self.subject, "subject")?)
            .u8(self.ignored_1f)
            .at(Self::HEADER_LEN);
        for part in [
            &self.poster,
            &self.login,
            &self.subject,
            &self.body,
            &self.padding,
        ] {
            w.bytes(part);
        }
        Ok(w.pad4().finish())
    }
}

/// In [`NewsMessages::permissions`], the user may post.
#[deprecated(note = "use `NewsMessages::POST`")]
pub const NEWS_POST: u32 = NewsMessages::POST;
/// In [`NewsMessages::permissions`], the user may delete any message.
#[deprecated(note = "use `NewsMessages::DELETE`")]
pub const NEWS_DELETE: u32 = NewsMessages::DELETE;
/// In [`NewsMessages::permissions`], the user may read.
#[deprecated(note = "use `NewsMessages::READ`")]
pub const NEWS_READ: u32 = NewsMessages::READ;

/// The payload of 608 News Messages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewsMessages {
    /// Newsgroup ID.
    pub group_id: NewsgroupId,
    /// What the user may do in the group: [`Self::POST`], [`Self::DELETE`], [`Self::READ`].
    pub permissions: u32,
    /// Bytes 0x08 to 0x0b; unused, and 0 from the server.
    pub ignored: [u8; 4],
    /// The messages.
    pub messages: Vec<NewsMessage>,
}

impl NewsMessages {
    /// Size of the fixed part before the messages.
    pub const HEADER_LEN: usize = 0x10;
    /// In `permissions`: the user may post.
    pub const POST: u32 = 1;
    /// In `permissions`: the user may delete any message.
    pub const DELETE: u32 = 2;
    /// In `permissions`: the user may read; without it the list is empty.
    pub const READ: u32 = 4;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let group_id = NewsgroupId(r.u32()?);
        let permissions = r.at(4).u32()?;
        let ignored = r.at(8).array()?;
        let count = r.at(0x0c).len32()?;
        let mut rest = r.at(Self::HEADER_LEN).rest();
        let mut messages = Vec::with_capacity(count.min(buf.len()));
        for _ in 0..count {
            let (message, len) = NewsMessage::decode_prefix(rest)?;
            messages.push(message);
            rest = rest.get(len..).unwrap_or_default();
        }
        Ok(Self {
            group_id,
            permissions,
            ignored,
            messages,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.u32(self.group_id.0)
            .u32(self.permissions)
            .bytes(&self.ignored)
            .u32(len_u32(self.messages.len(), "list")?);
        for message in &self.messages {
            w.bytes(&message.encode()?);
        }
        Ok(w.finish())
    }
}

/// The request of 611 Post News Message.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PostNewsMessage {
    /// Newsgroup ID.
    pub group_id: NewsgroupId,
    /// Bytes 0x04 to 0x0b; unused, and 0 from the client.
    pub ignored_04: [u8; 8],
    /// Byte 0x0f; unused, and 0 from the client.
    pub ignored_0f: u8,
    /// Subject; the server keeps at most 0x80 bytes.
    pub subject: Vec<u8>,
    /// Body text; the server keeps at most 0x4000 bytes.
    pub body: Vec<u8>,
    /// Bytes after the body, as received; empty in a new message, as Client 1.620 sends it.
    pub rest: Vec<u8>,
}

impl PostNewsMessage {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x10;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let group_id = NewsgroupId(r.u32()?);
        let ignored_04 = r.at(4).array()?;
        let body_len = r.at(0x0c).u16()?;
        let subject_len = r.at(0x0e).u8()?;
        let ignored_0f = r.at(0x0f).u8()?;
        r.at(Self::HEADER_LEN);
        Ok(Self {
            group_id,
            ignored_04,
            ignored_0f,
            subject: r.vec(usize::from(subject_len))?,
            body: r.vec(usize::from(body_len))?,
            rest: r.rest().to_vec(),
        })
    }

    /// Encodes the payload, unpadded unless [`Self::rest`] holds padding.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .u32(self.group_id.0)
            .bytes(&self.ignored_04)
            .at(0x0c)
            .u16(len_u16(&self.body, "body")?)
            .u8(len_u8(&self.subject, "subject")?)
            .u8(self.ignored_0f)
            .at(Self::HEADER_LEN)
            .bytes(&self.subject)
            .bytes(&self.body)
            .bytes(&self.rest)
            .finish())
    }
}

/// 613 News Message Posted and 614 News Message Deleted.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NewsMessageChange {
    /// Newsgroup ID.
    pub group_id: NewsgroupId,
    /// The message posted or deleted.
    pub message_id: u32,
    /// Messages in the group afterwards.
    pub message_count: u32,
}

impl NewsMessageChange {
    /// Size of the payload.
    pub const LEN: usize = 0x0c;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            group_id: NewsgroupId(r.u32()?),
            message_id: r.u32()?,
            message_count: r.u32()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut out = [0; Self::LEN];
        out[0..4].copy_from_slice(&self.group_id.0.to_be_bytes());
        out[4..8].copy_from_slice(&self.message_id.to_be_bytes());
        out[8..0x0c].copy_from_slice(&self.message_count.to_be_bytes());
        out
    }
}

/// A newsgroup's number. It is the whole payload of 601 Delete Newsgroup, 602 Get
/// Newsgroup, and 607 Get News Messages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NewsgroupId(pub u32);

impl NewsgroupId {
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

/// A news message's address: 609 Get News Message and 612 Delete News Message.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NewsMessageId {
    /// Newsgroup ID.
    pub group_id: NewsgroupId,
    /// Message ID within the group.
    pub message_id: u32,
}

impl NewsMessageId {
    /// Payload length.
    pub const LEN: usize = 8;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            group_id: NewsgroupId(r.u32()?),
            message_id: r.u32()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut out = [0; Self::LEN];
        out[0..4].copy_from_slice(&self.group_id.0.to_be_bytes());
        out[4..8].copy_from_slice(&self.message_id.to_be_bytes());
        out
    }
}
