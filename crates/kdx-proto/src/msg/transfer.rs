//! File transfers: 412 Download File through 419 Notify Speed Limit.
//!
//! These run on a transfer connection, except 419, which comes on the
//! session; see `Connection::attach` in kdx-client.

use super::{DecodeError, EncodeError, FilePath};
use crate::wire::{len_u16, len_u8, Reader, Writer};

/// Option bit for a plain (unencrypted) transfer.
#[deprecated(note = "use `DownloadFile::PLAIN` or `UploadFile::PLAIN`")]
pub const OPTION_PLAIN: u8 = DownloadFile::PLAIN;

/// 412 Download File.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadFile {
    /// Where to resume the data fork; the server rounds it down to 0x1000.
    pub data_offset: u64,
    /// Where to resume the resource fork; the server rounds it down to 0x1000.
    pub rsrc_offset: u64,
    /// Bytes 0x10 to 0x16; unused.
    pub ignored: [u8; 7],
    /// Option bits such as [`Self::PLAIN`].
    pub options: u8,
    /// The file.
    pub path: FilePath,
}

impl DownloadFile {
    /// Size of the fixed part before the path.
    pub const HEADER_LEN: usize = 0x18;
    /// In `options`: send the file unencrypted.
    pub const PLAIN: u8 = 1;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        Ok(Self {
            data_offset: r.u64()?,
            rsrc_offset: r.at(8).u64()?,
            ignored: r.at(0x10).array()?,
            options: r.at(0x17).u8()?,
            path: FilePath::decode(r.at(Self::HEADER_LEN).rest())?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .u64(self.data_offset)
            .u64(self.rsrc_offset)
            .at(0x10)
            .bytes(&self.ignored)
            .u8(self.options)
            .at(Self::HEADER_LEN)
            .bytes(&self.path.encode()?)
            .finish())
    }
}

/// The name and the three strings that follow it in 413 and 415.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileStrings {
    /// File name.
    pub name: Vec<u8>,
    /// The kind, such as `exttype/bin`, as in 401 File List.
    pub kind: Vec<u8>,
    /// The comments, as in 410 File/Folder Info.
    pub comments: Vec<u8>,
    /// Meaning unknown; always empty, and at most 0x41 bytes.
    pub fourth: Vec<u8>,
}

impl FileStrings {
    /// Reads the lengths at `at` and the strings at `at + 4`; returns the end offset.
    fn read(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let lens: [u8; 4] = r.array()?;
        let mut string = |i: usize| r.vec(lens.get(i).copied().map_or(0, usize::from));
        Ok(Self {
            name: string(0)?,
            kind: string(1)?,
            comments: string(2)?,
            fourth: string(3)?,
        })
    }

    /// Writes the lengths at `at` of `out` and appends the strings.
    fn write(&self, w: &mut Writer) -> Result<(), EncodeError> {
        let parts = [&self.name, &self.kind, &self.comments, &self.fourth];
        for s in parts {
            w.u8(len_u8(s, "file string")?);
        }
        for s in parts {
            w.bytes(s);
        }
        Ok(())
    }
}

/// 413 Download File (R): the file's details, sent before its data.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DownloadInfo {
    /// Full size of the data fork.
    pub data_size: u64,
    /// Full size of the resource fork.
    pub rsrc_size: u64,
    /// Bytes 0x10 to 0x17; unused.
    pub ignored_10: [u8; 8],
    /// Creation time in milliseconds.
    pub created: u64,
    /// Modification time in milliseconds.
    pub modified: u64,
    /// Bytes 0x28 to 0x2f; unused.
    pub ignored_28: [u8; 8],
    /// Attributes, as in 401 File List.
    pub attributes: u32,
    /// Bytes 0x34 to 0x47; unused.
    pub ignored_34: [u8; 0x14],
    /// Name, kind, and comments.
    pub strings: FileStrings,
}

impl DownloadInfo {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x4c;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        Ok(Self {
            data_size: r.u64()?,
            rsrc_size: r.at(8).u64()?,
            ignored_10: r.at(0x10).array()?,
            created: r.at(0x18).u64()?,
            modified: r.at(0x20).u64()?,
            ignored_28: r.at(0x28).array()?,
            attributes: r.at(0x30).u32()?,
            ignored_34: r.at(0x34).array()?,
            strings: FileStrings::read(r.at(0x48))?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.u64(self.data_size)
            .u64(self.rsrc_size)
            .at(0x10)
            .bytes(&self.ignored_10)
            .at(0x18)
            .u64(self.created)
            .u64(self.modified)
            .at(0x28)
            .bytes(&self.ignored_28)
            .at(0x30)
            .u32(self.attributes)
            .bytes(&self.ignored_34)
            .at(0x48);
        self.strings.write(&mut w)?;
        Ok(w.finish())
    }
}

/// 415 Upload File.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UploadFile {
    /// Size of the data fork.
    pub data_size: u64,
    /// Size of the resource fork; this build expects 0.
    pub rsrc_size: u64,
    /// Bytes 0x10 to 0x16; unused.
    pub ignored_10: [u8; 7],
    /// Option bits such as [`Self::PLAIN`].
    pub options: u8,
    /// Creation time in milliseconds, as in 413; the server ignores it.
    pub created: u64,
    /// Modification time in milliseconds, as in 413; the server ignores it.
    pub modified: u64,
    /// Bytes 0x28 to 0x2f; unused.
    pub ignored_28: [u8; 8],
    /// Attributes, as in 413; the server ignores them.
    pub attributes: u32,
    /// Bytes 0x34 to 0x45; unused.
    pub ignored_34: [u8; 0x12],
    /// Name, kind, and comments; the name must not be empty.
    pub strings: FileStrings,
    /// The destination folder.
    pub folder: FilePath,
    /// Bytes after the folder path, as received; empty in a new message.
    pub rest: Vec<u8>,
}

impl UploadFile {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x4c;
    /// In `options`: send the file unencrypted.
    pub const PLAIN: u8 = 1;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let data_size = r.u64()?;
        let rsrc_size = r.at(8).u64()?;
        let ignored_10 = r.at(0x10).array()?;
        let options = r.at(0x17).u8()?;
        let created = r.at(0x18).u64()?;
        let modified = r.u64()?;
        let ignored_28 = r.array()?;
        let attributes = r.u32()?;
        let ignored_34 = r.array()?;
        let path_len = usize::from(r.at(0x46).u16()?);
        let strings = FileStrings::read(r.at(0x48))?;
        if strings.name.is_empty() {
            return Err(DecodeError::Invalid("empty upload name"));
        }
        Ok(Self {
            data_size,
            rsrc_size,
            ignored_10,
            options,
            created,
            modified,
            ignored_28,
            attributes,
            ignored_34,
            strings,
            folder: FilePath::decode(r.bytes(path_len)?)?,
            rest: r.rest().to_vec(),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let folder = self.folder.encode()?;
        let mut w = Writer::new();
        w.u64(self.data_size)
            .u64(self.rsrc_size)
            .at(0x10)
            .bytes(&self.ignored_10)
            .u8(self.options)
            .at(0x18)
            .u64(self.created)
            .u64(self.modified)
            .bytes(&self.ignored_28)
            .u32(self.attributes)
            .bytes(&self.ignored_34)
            .at(0x46)
            .u16(len_u16(&folder, "path")?)
            .at(0x48);
        self.strings.write(&mut w)?;
        Ok(w.bytes(&folder).bytes(&self.rest).finish())
    }
}

/// 416 Upload File (R): where the server will resume.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UploadReply {
    /// Data-fork bytes already on the server from a partial upload.
    pub data_offset: u64,
    /// Resource-fork offset; all ones, since resource forks don't resume.
    pub rsrc_offset: u64,
    /// Bytes 0x10 to 0x17; unused.
    pub ignored: [u8; 8],
}

impl UploadReply {
    /// Payload length.
    pub const LEN: usize = 0x18;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            data_offset: r.u64()?,
            rsrc_offset: r.at(8).u64()?,
            ignored: r.at(0x10).array()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut out = [0; Self::LEN];
        out[0..8].copy_from_slice(&self.data_offset.to_be_bytes());
        out[8..0x10].copy_from_slice(&self.rsrc_offset.to_be_bytes());
        out[0x10..].copy_from_slice(&self.ignored);
        out
    }
}

/// 419 Notify Speed Limit, sent on the session when a download starts under a limit.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NotifySpeedLimit {
    /// The total outgoing speed limit in bytes per second.
    pub bytes_per_second: u32,
}

impl NotifySpeedLimit {
    /// Payload length.
    pub const LEN: usize = 4;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            bytes_per_second: r.u32()?,
        })
    }

    /// Encodes the payload.
    pub const fn encode(&self) -> [u8; Self::LEN] {
        self.bytes_per_second.to_be_bytes()
    }
}
