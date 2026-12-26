//! File listings, folder changes, volumes, launching, the catalog, and search.

use super::{DecodeError, EncodeError, FilePath};
use crate::wire::{len_u16, len_u32, len_u8, widen, Reader, Writer};

/// In `attributes`, a file.
#[deprecated(note = "use `FileListEntry::FILE`")]
pub const ATTR_FILE: u32 = FileListEntry::FILE;
/// In `attributes`, a folder.
#[deprecated(note = "use `FileListEntry::FOLDER`")]
pub const ATTR_FOLDER: u32 = FileListEntry::FOLDER;

/// The well-known kinds and their codes, as in `kind_code` of 401 File List.
const KIND_CODES: &[(&[u8], u8)] = &[
    (b"data", 0x01),
    (b"data/truncated", 0x02),
    (b"folder", 0x03),
    (b"folder/dropbox", 0x04),
    (b"folder/uploads", 0x05),
    (b"alias", 0x06),
    (b"alias/unattached", 0x07),
    (b"alias/folder", 0x08),
    (b"text/plain", 0x10),
    (b"text/source", 0x11),
    (b"text/html", 0x12),
    (b"executable/program", 0x14),
    (b"executable/library", 0x15),
    (b"image/jpeg", 0x1f),
    (b"image/tiff", 0x20),
    (b"image/gif", 0x21),
    (b"image/bmp", 0x22),
    (b"image/png", 0x23),
    (b"image/photoshop", 0x24),
    (b"audio/wav", 0x29),
    (b"audio/aiff", 0x2a),
    (b"audio/mpeg", 0x2c),
    (b"audio/mpeg4", 0x2d),
    (b"video/mpeg", 0x33),
    (b"video/quicktime", 0x34),
    (b"video/avi", 0x35),
    (b"video/mpeg4", 0x36),
    (b"archive/zip", 0x3d),
    (b"archive/gzip", 0x3e),
    (b"archive/tar", 0x3f),
    (b"archive/stuffit", 0x40),
    (b"archive/rar", 0x42),
    (b"font/standard", 0x46),
    (b"font/ttf", 0x47),
    (b"app/pdf", 0x4b),
    (b"app/msword", 0x4d),
    (b"app/msexcel", 0x4e),
    (b"app/mspowerpoint", 0x4f),
    (b"system/appearance", 0x64),
];

/// The kind that `code` stands for in a 401 File List entry, such as `text/plain` for 0x10.
pub fn kind_for_code(code: u8) -> Option<&'static [u8]> {
    KIND_CODES.iter().find(|k| k.1 == code).map(|k| k.0)
}

/// The code of a well-known kind, which a 401 File List entry sends in place of the text.
pub fn code_for_kind(kind: &[u8]) -> Option<u8> {
    KIND_CODES.iter().find(|k| k.0 == kind).map(|k| k.1)
}

/// The payload of 414 Download File (D) and 417 Upload File (D): the bytes of one fork, unframed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileData(pub Vec<u8>);

impl FileData {
    /// Takes the payload as it is; any bytes are valid.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        Ok(Self(buf.to_vec()))
    }

    /// The payload.
    pub fn encode(&self) -> Vec<u8> {
        self.0.clone()
    }
}
/// An entry of 401 File List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileListEntry {
    /// Size in bytes; 0x1000 for folders.
    pub size: u64,
    /// Creation time in milliseconds.
    pub created: u64,
    /// Modification time in milliseconds.
    pub modified: u64,
    /// Bytes 0x18 to 0x1f; meaning unknown.
    pub ignored_18: [u8; 8],
    /// What the item is, as bits such as [`Self::FILE`] and [`Self::FOLDER`].
    pub attributes: u32,
    /// Bytes 0x24 to 0x2d; meaning unknown.
    pub ignored_24: [u8; 10],
    /// The number of items in a folder; 0xffff when not counted, as for every folder in a list.
    pub item_count: u16,
    /// The folder access item that applies, as in 1107 Folder Access List.
    pub access_item: u16,
    /// Bytes 0x32 and 0x33; meaning unknown.
    pub ignored_32: [u8; 2],
    /// The code of a well-known kind, which then leaves `kind` empty; 0 for any other kind.
    pub kind_code: u8,
    /// Item name.
    pub name: Vec<u8>,
    /// The kind, such as `exttype/bin`; empty when `kind_code` gives it.
    pub kind: Vec<u8>,
    /// Probably the comments, as in 410 File/Folder Info; always empty.
    pub comments: Vec<u8>,
    /// Bytes after the comments up to the next multiple of 4, uninitialized on the wire; empty in a new entry.
    pub padding: Vec<u8>,
}

impl FileListEntry {
    /// Size of the fixed part before the name.
    pub const HEADER_LEN: usize = 0x38;
    /// In `attributes`: a file.
    pub const FILE: u32 = 1;
    /// In `attributes`: a folder.
    pub const FOLDER: u32 = 2;
    /// In `attributes`: an alias.
    pub const ALIAS: u32 = 4;
    /// In `attributes`: a device.
    pub const DEVICE: u32 = 0x10;
    /// In `attributes`, with [`Self::ALIAS`]: the original is missing.
    pub const UNATTACHED: u32 = 0x20;
    /// In `attributes`, with [`Self::ALIAS`]: the original is a folder.
    pub const ALIAS_FOLDER: u32 = 0x40;
    /// In `attributes` of 401 File List: the folder's tag names a folder access item.
    pub const HAS_ITEM: u32 = 0x0100_0000;

    /// Whether the entry is a folder: it has [`Self::FOLDER`].
    pub const fn is_folder(&self) -> bool {
        self.attributes & Self::FOLDER != 0
    }

    /// Decodes the payload of 401 File List; an empty payload is an empty folder.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        if buf.is_empty() {
            return Ok(Vec::new());
        }
        let mut list_reader = Reader::new(buf);
        let count = list_reader.len32()?;
        let mut rest = list_reader.rest();
        let mut list = Vec::with_capacity(count.min(buf.len()));
        for _ in 0..count {
            let mut r = Reader::new(rest);
            r.need(Self::HEADER_LEN)?;
            let size = r.u64()?;
            let created = r.at(8).u64()?;
            let modified = r.at(0x10).u64()?;
            let ignored_18 = r.at(0x18).array()?;
            let attributes = r.at(0x20).u32()?;
            let ignored_24 = r.at(0x24).array()?;
            let item_count = r.at(0x2e).u16()?;
            let access_item = r.at(0x30).u16()?;
            let ignored_32 = r.at(0x32).array()?;
            let kind_code = r.at(0x34).u8()?;
            let name_len = r.u8()?;
            let kind_len = r.u8()?;
            let comments_len = r.u8()?;
            r.at(Self::HEADER_LEN);
            list.push(Self {
                size,
                created,
                modified,
                ignored_18,
                attributes,
                ignored_24,
                item_count,
                access_item,
                ignored_32,
                kind_code,
                name: r.vec(usize::from(name_len))?,
                kind: r.vec(usize::from(kind_len))?,
                comments: r.vec(usize::from(comments_len))?,
                padding: r.padding(),
            });
            rest = r.rest();
        }
        Ok(list)
    }

    /// Encodes the payload of 401 File List, padding with zeros past each stored padding.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        if list.is_empty() {
            return Ok(Vec::new());
        }
        let mut w = Writer::new();
        w.u32(len_u32(list.len(), "file list")?);
        for entry in list {
            let start = w.len();
            w.u64(entry.size)
                .u64(entry.created)
                .u64(entry.modified)
                .bytes(&entry.ignored_18)
                .u32(entry.attributes)
                .bytes(&entry.ignored_24)
                .u16(entry.item_count)
                .u16(entry.access_item)
                .bytes(&entry.ignored_32)
                .u8(entry.kind_code)
                .u8(len_u8(&entry.name, "file name")?)
                .u8(len_u8(&entry.kind, "kind")?)
                .u8(len_u8(&entry.comments, "comments")?)
                .at(start.saturating_add(Self::HEADER_LEN))
                .bytes(&entry.name)
                .bytes(&entry.kind)
                .bytes(&entry.comments)
                .bytes(&entry.padding)
                .pad4();
        }
        Ok(w.finish())
    }
}

/// 410 File/Folder Info.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileInfo {
    /// What the server's file system supports; 0x39 on Linux.
    pub capabilities: u32,
    /// What the user may change: 0xbe with Set File/Folder Attributes, and 1 with Rename.
    pub rights: u32,
    /// Size in bytes.
    pub size: u64,
    /// Creation time in milliseconds.
    pub created: u64,
    /// Modification time in milliseconds.
    pub modified: u64,
    /// Bytes 0x20 to 0x27; meaning unknown.
    pub ignored_20: [u8; 8],
    /// Attributes, as in 401 File List: 1 for a file and 2 for a folder.
    pub attributes: u32,
    /// Bytes 0x2c to 0x35; meaning unknown.
    pub ignored_2c: [u8; 0x0a],
    /// The number of items in a folder.
    pub item_count: u16,
    /// Bytes 0x38 to 0x3c; meaning unknown.
    pub ignored_38: [u8; 5],
    /// Item name.
    pub name: Vec<u8>,
    /// Kind, such as `folder`.
    pub kind: Vec<u8>,
    /// The Finder comments on a Mac server; always empty on Linux.
    pub comments: Vec<u8>,
    /// Bytes after the comments, as received; empty in a new message.
    pub rest: Vec<u8>,
}

impl FileInfo {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x40;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let capabilities = r.u32()?;
        let rights = r.u32()?;
        let size = r.at(8).u64()?;
        let created = r.at(0x10).u64()?;
        let modified = r.at(0x18).u64()?;
        let ignored_20 = r.at(0x20).array()?;
        let attributes = r.at(0x28).u32()?;
        let ignored_2c = r.at(0x2c).array()?;
        let item_count = r.at(0x36).u16()?;
        let ignored_38 = r.at(0x38).array()?;
        let name_len = r.at(0x3d).u8()?;
        let kind_len = r.u8()?;
        let comments_len = r.u8()?;
        r.at(Self::HEADER_LEN);
        Ok(Self {
            capabilities,
            rights,
            size,
            created,
            modified,
            ignored_20,
            attributes,
            ignored_2c,
            item_count,
            ignored_38,
            name: r.vec(usize::from(name_len))?,
            kind: r.vec(usize::from(kind_len))?,
            comments: r.vec(usize::from(comments_len))?,
            rest: r.rest().to_vec(),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .u32(self.capabilities)
            .u32(self.rights)
            .u64(self.size)
            .u64(self.created)
            .u64(self.modified)
            .at(0x20)
            .bytes(&self.ignored_20)
            .u32(self.attributes)
            .bytes(&self.ignored_2c)
            .at(0x36)
            .u16(self.item_count)
            .bytes(&self.ignored_38)
            .at(0x3d)
            .u8(len_u8(&self.name, "file name")?)
            .u8(len_u8(&self.kind, "kind")?)
            .u8(len_u8(&self.comments, "comments")?)
            .at(Self::HEADER_LEN)
            .bytes(&self.name)
            .bytes(&self.kind)
            .bytes(&self.comments)
            .bytes(&self.rest)
            .finish())
    }
}

/// 402 Create Folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CreateFolder {
    /// Bytes 0x00 to 0x12; meaning unknown.
    pub ignored: [u8; 0x13],
    /// The parent folder, or the new folder itself if `name` is empty.
    pub path: FilePath,
    /// The new folder's name.
    pub name: Vec<u8>,
    /// A folder access tag, such as `DB`, that the server appends as ` [tag]`.
    pub access: Vec<u8>,
    /// An owner login that the server appends to the tag.
    pub owner: Vec<u8>,
}

impl CreateFolder {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x18;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let ignored = r.array()?;
        let access_len = r.at(0x13).u8()?;
        let path_len = r.at(0x14).u16()?;
        let name_len = r.at(0x16).u8()?;
        let owner_len = r.u8()?;
        r.at(Self::HEADER_LEN);
        let name = r.vec(usize::from(name_len))?;
        let access = r.vec(usize::from(access_len))?;
        let owner = r.vec(usize::from(owner_len))?;
        let path = r.bytes(usize::from(path_len))?;
        Ok(Self {
            ignored,
            path: FilePath::decode(path)?,
            name,
            access,
            owner,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let path = self.path.encode()?;
        let mut w = Writer::new();
        w.bytes(&self.ignored)
            .at(0x13)
            .u8(len_u8(&self.access, "folder access tag")?)
            .u16(len_u16(&path, "path")?)
            .u8(len_u8(&self.name, "folder name")?)
            .u8(len_u8(&self.owner, "owner login")?)
            .at(Self::HEADER_LEN);
        for part in [&self.name, &self.access, &self.owner, &path] {
            w.bytes(part);
        }
        Ok(w.finish())
    }
}

/// Decodes a name list that fills `buf`.
fn decode_names(buf: &[u8]) -> Result<Vec<Vec<u8>>, DecodeError> {
    let (names, len) = FilePath::decode_delimited(buf)?;
    if len != buf.len() {
        return Err(DecodeError::Invalid("bytes after name list"));
    }
    Ok(names.0)
}

/// 403 Create Alias and 407 Move File/Folder: items of one folder, and the folder they go to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MoveItems {
    /// The folder the items, or their aliases, go to.
    pub destination: FilePath,
    /// The folder that holds the items.
    pub source: FilePath,
    /// The items' names.
    pub names: Vec<Vec<u8>>,
}

impl MoveItems {
    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let (destination, at) = FilePath::decode_delimited(buf)?;
        let rest = buf.get(at..).unwrap_or_default();
        let (source, len) = FilePath::decode_delimited(rest)?;
        Ok(Self {
            destination,
            source,
            names: decode_names(rest.get(len..).unwrap_or_default())?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut out = self.destination.encode_delimited()?;
        out.extend(self.source.encode_delimited()?);
        out.extend(FilePath(self.names.clone()).encode_delimited()?);
        Ok(out)
    }
}

/// 405 Move To Trash.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MoveToTrash {
    /// The folder that holds the items.
    pub folder: FilePath,
    /// The items' names.
    pub names: Vec<Vec<u8>>,
}

impl MoveToTrash {
    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let (folder, at) = FilePath::decode_delimited(buf)?;
        Ok(Self {
            folder,
            names: decode_names(buf.get(at..).unwrap_or_default())?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut out = self.folder.encode_delimited()?;
        out.extend(FilePath(self.names.clone()).encode_delimited()?);
        Ok(out)
    }
}

/// 411 Set File/Folder Info.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetFileInfo {
    /// Bytes 0x00 to 0x17; unused.
    pub ignored_00: [u8; 0x18],
    /// The new color label in the top 4 bits, with [`Self::COLOR`].
    pub color: u8,
    /// Bytes 0x19 to 0x27; unused.
    pub ignored_19: [u8; 0x0f],
    /// Which fields to change: [`Self::RENAME`], [`Self::COMMENTS`], [`Self::KIND`], [`Self::COLOR`].
    pub flags: u32,
    /// Bytes 0x2c and 0x2d; unused.
    pub ignored_2c: [u8; 2],
    /// Byte 0x30; unused.
    pub ignored_30: u8,
    /// The item to change.
    pub path: FilePath,
    /// The new name, with [`Self::RENAME`].
    pub name: Vec<u8>,
    /// The new kind, with [`Self::KIND`].
    pub kind: Vec<u8>,
    /// The new comments, with [`Self::COMMENTS`].
    pub comments: Vec<u8>,
}

impl SetFileInfo {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x34;
    /// Renames the item to `name`.
    pub const RENAME: u32 = 1;
    /// Sets the comments.
    pub const COMMENTS: u32 = 2;
    /// Sets the kind.
    pub const KIND: u32 = 4;
    /// Sets the color label.
    pub const COLOR: u32 = 0x80;

    /// The color label, 0 to 15, from the top 4 bits of `color`.
    pub const fn color_label(&self) -> u8 {
        self.color >> 4
    }

    /// Puts `label`, 0 to 15, in the top 4 bits of `color`; higher bits of `label` are dropped.
    pub const fn set_color_label(&mut self, label: u8) {
        self.color = (self.color & 0x0f) | (label << 4);
    }

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let ignored_00 = r.array()?;
        let color = r.at(0x18).u8()?;
        let ignored_19 = r.array()?;
        let flags = r.at(0x28).u32()?;
        let ignored_2c = r.at(0x2c).array()?;
        let path_len = r.at(0x2e).u16()?;
        let ignored_30 = r.at(0x30).u8()?;
        let name_len = r.u8()?;
        let kind_len = r.u8()?;
        let comments_len = r.u8()?;
        r.at(Self::HEADER_LEN);
        let path = r.bytes(usize::from(path_len))?;
        Ok(Self {
            ignored_00,
            color,
            ignored_19,
            flags,
            ignored_2c,
            ignored_30,
            path: FilePath::decode(path)?,
            name: r.vec(usize::from(name_len))?,
            kind: r.vec(usize::from(kind_len))?,
            comments: r.vec(usize::from(comments_len))?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let path = self.path.encode()?;
        Ok(Writer::new()
            .bytes(&self.ignored_00)
            .u8(self.color)
            .bytes(&self.ignored_19)
            .u32(self.flags)
            .bytes(&self.ignored_2c)
            .u16(len_u16(&path, "path")?)
            .u8(self.ignored_30)
            .u8(len_u8(&self.name, "new name")?)
            .u8(len_u8(&self.kind, "kind")?)
            .u8(len_u8(&self.comments, "comments")?)
            .at(Self::HEADER_LEN)
            .bytes(&path)
            .bytes(&self.name)
            .bytes(&self.kind)
            .bytes(&self.comments)
            .finish())
    }
}

/// 422 Volume Info, the reply to 409 Get File/Folder Info for a volume.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VolumeInfo {
    /// Total size in bytes; all ones if unknown.
    pub total: u64,
    /// Free space in bytes; all ones if unknown.
    pub free: u64,
    /// Modification time in milliseconds.
    pub modified: u64,
    /// Creation time in milliseconds.
    pub created: u64,
    /// Item count; 0xffffffff if unknown.
    pub item_count: u32,
    /// Bytes 0x24 and 0x25; meaning unknown.
    pub ignored_24: [u8; 2],
    /// Disk type: 1 RAM, 2 Network, 3 Cartridge, 4 Hard Disk, 5 CD, 6 DVD, 7 Floppy.
    pub disk_type: u8,
    /// Bytes 0x27 to 0x2b; meaning unknown.
    pub ignored_27: [u8; 5],
    /// Meaning unknown; 0x88 in the lab.
    pub ignored_2c: u32,
    /// Icon.
    pub icon: u32,
    /// Bytes 0x34 to 0x43; meaning unknown.
    pub ignored_34: [u8; 0x10],
    /// Bit 0: name editable; bit 1: comments editable.
    pub flags: u32,
    /// The bits of `flags` that apply.
    pub flags_mask: u32,
    /// Bytes 0x4c and 0x4d; meaning unknown.
    pub ignored_4c: [u8; 2],
    /// Byte 0x4f; meaning unknown.
    pub ignored_4f: u8,
    /// Bytes 0x52 and 0x53; meaning unknown.
    pub ignored_52: [u8; 2],
    /// Volume name, such as `/kdx`.
    pub name: Vec<u8>,
    /// Format, such as the file system name.
    pub format: Vec<u8>,
    /// Comments.
    pub comments: Vec<u8>,
}

impl VolumeInfo {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x54;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let total = r.u64()?;
        let free = r.at(8).u64()?;
        let modified = r.at(0x10).u64()?;
        let created = r.at(0x18).u64()?;
        let item_count = r.at(0x20).u32()?;
        let ignored_24 = r.at(0x24).array()?;
        let disk_type = r.at(0x26).u8()?;
        let ignored_27 = r.at(0x27).array()?;
        let ignored_2c = r.at(0x2c).u32()?;
        let icon = r.at(0x30).u32()?;
        let ignored_34 = r.at(0x34).array()?;
        let flags = r.at(0x44).u32()?;
        let flags_mask = r.at(0x48).u32()?;
        let ignored_4c = r.at(0x4c).array()?;
        let name_len = r.at(0x4e).u8()?;
        let ignored_4f = r.u8()?;
        let format_len = r.u8()?;
        let comments_len = r.u8()?;
        let ignored_52 = r.at(0x52).array()?;
        r.at(Self::HEADER_LEN);
        Ok(Self {
            total,
            free,
            modified,
            created,
            item_count,
            ignored_24,
            disk_type,
            ignored_27,
            ignored_2c,
            icon,
            ignored_34,
            flags,
            flags_mask,
            ignored_4c,
            ignored_4f,
            ignored_52,
            name: r.vec(usize::from(name_len))?,
            format: r.vec(usize::from(format_len))?,
            comments: r.vec(usize::from(comments_len))?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .u64(self.total)
            .u64(self.free)
            .u64(self.modified)
            .u64(self.created)
            .at(0x20)
            .u32(self.item_count)
            .bytes(&self.ignored_24)
            .u8(self.disk_type)
            .bytes(&self.ignored_27)
            .at(0x2c)
            .u32(self.ignored_2c)
            .u32(self.icon)
            .bytes(&self.ignored_34)
            .at(0x44)
            .u32(self.flags)
            .u32(self.flags_mask)
            .bytes(&self.ignored_4c)
            .at(0x4e)
            .u8(len_u8(&self.name, "volume name")?)
            .u8(self.ignored_4f)
            .u8(len_u8(&self.format, "volume format")?)
            .u8(len_u8(&self.comments, "volume comments")?)
            .bytes(&self.ignored_52)
            .at(Self::HEADER_LEN)
            .bytes(&self.name)
            .bytes(&self.format)
            .bytes(&self.comments)
            .finish())
    }
}

/// 423 Set Volume Info, in the 422 layout with a second name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetVolumeInfo {
    /// Bytes 0x00 to 0x43, which the server ignores.
    pub ignored_00: [u8; 0x44],
    /// [`Self::RENAME`] and [`Self::SET_COMMENTS`]: the fields to change.
    pub flags: u32,
    /// Bytes 0x48 to 0x4d, which the server ignores.
    pub ignored_48: [u8; 6],
    /// Bytes 0x52 and 0x53, which the server ignores.
    pub ignored_52: [u8; 2],
    /// The volume's current name.
    pub name: Vec<u8>,
    /// The new name.
    pub new_name: Vec<u8>,
    /// The format; the server ignores it.
    pub format: Vec<u8>,
    /// The new comments.
    pub comments: Vec<u8>,
}

impl Default for SetVolumeInfo {
    fn default() -> Self {
        Self {
            ignored_00: [0; 0x44],
            flags: 0,
            ignored_48: [0; 6],
            ignored_52: [0; 2],
            name: Vec::new(),
            new_name: Vec::new(),
            format: Vec::new(),
            comments: Vec::new(),
        }
    }
}

impl SetVolumeInfo {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = VolumeInfo::HEADER_LEN;
    /// Renames the volume to `new_name`.
    pub const RENAME: u32 = 1;
    /// Sets the comments.
    pub const SET_COMMENTS: u32 = 2;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let ignored_00 = r.array()?;
        let flags = r.at(0x44).u32()?;
        let ignored_48 = r.at(0x48).array()?;
        let [name, new_name, format, comments] = r.at(0x4e).array::<4>()?.map(usize::from);
        let ignored_52 = r.at(0x52).array()?;
        r.at(Self::HEADER_LEN);
        Ok(Self {
            ignored_00,
            flags,
            ignored_48,
            ignored_52,
            name: r.vec(name)?,
            new_name: r.vec(new_name)?,
            format: r.vec(format)?,
            comments: r.vec(comments)?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.bytes(&self.ignored_00)
            .at(0x44)
            .u32(self.flags)
            .bytes(&self.ignored_48)
            .at(0x4e)
            .u8(len_u8(&self.name, "volume name")?)
            .u8(len_u8(&self.new_name, "new volume name")?)
            .u8(len_u8(&self.format, "volume format")?)
            .u8(len_u8(&self.comments, "volume comments")?)
            .bytes(&self.ignored_52)
            .at(Self::HEADER_LEN);
        for part in [&self.name, &self.new_name, &self.format, &self.comments] {
            w.bytes(part);
        }
        Ok(w.finish())
    }
}

/// 420 Launch File.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchFile {
    /// Bytes 0x00 to 0x07, 0 from the client.
    pub ignored: [u8; 8],
    /// The file to run.
    pub path: FilePath,
}

impl LaunchFile {
    /// Size of the fixed part before the path.
    pub const HEADER_LEN: usize = 8;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN + 1)?;
        Ok(Self {
            ignored: r.array()?,
            path: FilePath::decode(r.at(Self::HEADER_LEN).rest())?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut out = self.ignored.to_vec();
        out.extend_from_slice(&self.path.encode()?);
        Ok(out)
    }
}

/// 450 Generate Catalog.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GenerateCatalog {
    /// [`Self::CANCEL`] or 0.
    pub flags: u32,
}

impl GenerateCatalog {
    /// Cancels a running catalog; only its starter may.
    pub const CANCEL: u32 = 1;

    /// Decodes the payload; an empty payload has no flags.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        if buf.is_empty() {
            return Ok(Self::default());
        }
        let mut r = Reader::new(buf);
        r.need(4)?;
        Ok(Self { flags: r.u32()? })
    }

    /// Encodes the payload; no flags encode as nothing, as the client sends it.
    pub fn encode(&self) -> Vec<u8> {
        if self.flags == 0 {
            Vec::new()
        } else {
            self.flags.to_be_bytes().to_vec()
        }
    }
}

/// 451 Generate Catalog (S), the progress of a catalog.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CatalogStatus {
    /// [`Self::DONE`] or 0.
    pub flags: u32,
    /// Items indexed so far.
    pub items: u32,
}

impl CatalogStatus {
    /// Size of the payload.
    pub const LEN: usize = 8;
    /// Set on the last status, when the catalog is built.
    pub const DONE: u32 = 1;

    /// Whether the catalog is built.
    pub const fn is_done(&self) -> bool {
        self.flags & Self::DONE != 0
    }

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            flags: r.u32()?,
            items: r.u32()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut out = [0; Self::LEN];
        out[0..4].copy_from_slice(&self.flags.to_be_bytes());
        out[4..8].copy_from_slice(&self.items.to_be_bytes());
        out
    }
}

/// 452 File Search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSearch {
    /// Bytes 0x00 to 0x53, which the server ignores.
    pub ignored_00: [u8; 0x54],
    /// Bytes 0x55 to 0x57, which the server ignores.
    pub ignored_55: [u8; 3],
    /// Text to find in item names; at least 3 bytes.
    pub query: Vec<u8>,
}

impl Default for FileSearch {
    fn default() -> Self {
        Self {
            ignored_00: [0; 0x54],
            ignored_55: [0; 3],
            query: Vec::new(),
        }
    }
}

impl FileSearch {
    /// Size of the fixed part before the query.
    pub const HEADER_LEN: usize = 0x58;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let ignored_00 = r.array()?;
        let query_len = r.at(0x54).u8()?;
        let ignored_55 = r.array()?;
        Ok(Self {
            ignored_00,
            ignored_55,
            query: r.at(Self::HEADER_LEN).vec(usize::from(query_len))?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .bytes(&self.ignored_00)
            .at(0x54)
            .u8(len_u8(&self.query, "search query")?)
            .bytes(&self.ignored_55)
            .at(Self::HEADER_LEN)
            .bytes(&self.query)
            .finish())
    }
}

/// An entry of 453 File Search (R).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileSearchEntry {
    /// Size in bytes.
    pub size: u64,
    /// Probably the creation time, as in 401.
    pub created: u64,
    /// Probably the modification time, as in 401.
    pub modified: u64,
    /// Bytes 0x1c to 0x1f; meaning unknown.
    pub ignored_1c: [u8; 4],
    /// As in [`FileListEntry::attributes`].
    pub attributes: u32,
    /// Bytes 0x24 to 0x2d; meaning unknown.
    pub ignored_24: [u8; 10],
    /// As in [`FileListEntry::item_count`].
    pub item_count: u16,
    /// Bytes 0x30 to 0x33; meaning unknown.
    pub ignored_30: [u8; 4],
    /// The code of a well-known kind, as in 401 File List.
    pub kind_code: u8,
    /// Probably the item name, as in 401 File List; always empty, since the path holds it.
    pub name: Vec<u8>,
    /// The kind; empty when `kind_code` gives it.
    pub kind: Vec<u8>,
    /// Probably the comments, as in 401 File List; always empty.
    pub comments: Vec<u8>,
    /// The item's full path, root first.
    pub path: FilePath,
    /// Bytes after the path up to the next multiple of 4, as received; empty in a new entry.
    pub padding: Vec<u8>,
}

impl FileSearchEntry {
    /// Size of the fixed part before the name.
    pub const HEADER_LEN: usize = 0x38;

    /// Decodes the payload of 453 File Search (R); an empty payload has no hits.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        if buf.is_empty() {
            return Ok(Vec::new());
        }
        let mut list_reader = Reader::new(buf);
        let count = list_reader.len32()?;
        let mut rest = list_reader.rest();
        let mut list = Vec::with_capacity(count.min(buf.len()));
        for _ in 0..count {
            let mut r = Reader::new(rest);
            r.need(Self::HEADER_LEN)?;
            let size = r.u64()?;
            let created = r.at(8).u64()?;
            let modified = r.at(0x10).u64()?;
            let path_len = r.at(0x18).u32()?;
            let ignored_1c = r.at(0x1c).array()?;
            let attributes = r.at(0x20).u32()?;
            let ignored_24 = r.at(0x24).array()?;
            let item_count = r.at(0x2e).u16()?;
            let ignored_30 = r.at(0x30).array()?;
            let kind_code = r.at(0x34).u8()?;
            let name_len = r.u8()?;
            let kind_len = r.u8()?;
            let comments_len = r.u8()?;
            r.at(Self::HEADER_LEN);
            let name = r.vec(usize::from(name_len))?;
            let kind = r.vec(usize::from(kind_len))?;
            let comments = r.vec(usize::from(comments_len))?;
            let path = FilePath::decode(r.bytes(widen(path_len))?)?;
            list.push(Self {
                size,
                created,
                modified,
                ignored_1c,
                attributes,
                ignored_24,
                item_count,
                ignored_30,
                kind_code,
                name,
                kind,
                comments,
                path,
                padding: r.padding(),
            });
            rest = r.rest();
        }
        Ok(list)
    }

    /// Encodes the payload of 453 File Search (R), padding with zeros past each stored padding.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        if list.is_empty() {
            return Ok(Vec::new());
        }
        let mut w = Writer::new();
        w.u32(len_u32(list.len(), "search results")?);
        for entry in list {
            let path = entry.path.encode()?;
            let start = w.len();
            w.u64(entry.size)
                .u64(entry.created)
                .u64(entry.modified)
                .u32(len_u32(path.len(), "path")?)
                .bytes(&entry.ignored_1c)
                .u32(entry.attributes)
                .bytes(&entry.ignored_24)
                .u16(entry.item_count)
                .bytes(&entry.ignored_30)
                .u8(entry.kind_code)
                .u8(len_u8(&entry.name, "file name")?)
                .u8(len_u8(&entry.kind, "kind")?)
                .u8(len_u8(&entry.comments, "comments")?)
                .at(start.saturating_add(Self::HEADER_LEN))
                .bytes(&entry.name)
                .bytes(&entry.kind)
                .bytes(&entry.comments)
                .bytes(&path)
                .bytes(&entry.padding)
                .pad4();
        }
        Ok(w.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_color_label_is_the_top_4_bits() {
        let mut info = SetFileInfo {
            color: 0x05,
            ..SetFileInfo::default()
        };
        info.set_color_label(3);
        assert_eq!((info.color, info.color_label()), (0x35, 3));
        info.set_color_label(0x1f);
        assert_eq!((info.color, info.color_label()), (0xf5, 15));
    }
}
