//! 105 Server Info, 106 Server Icon, 107 Server Greeting, and the server
//! settings of 171 Server Settings Info and 172 Set Server Settings.

use super::chat::ChatRecord;
use super::user::UserId;
use super::{DecodeError, EncodeError};
use crate::account::AccountKey;
use crate::handshake::SUB_PROTOCOL_KDX;
use crate::registration::ServerId;
use crate::wire::{clamp_u32, len_u8, pad4, widen, Reader, Writer};

/// What the server tells a client right after it logs in.
#[derive(Clone, PartialEq, Eq)]
pub struct ServerInfo {
    /// Key for transfer connections: the account key's first 16 bytes, then 16 random bytes.
    ///
    /// See `Connection::attach` in kdx-client.
    pub session_key: AccountKey,
    /// The server's optional File Transfer port; 0 if it has none.
    pub file_transfer_port: u32,
    /// The client's own user ID.
    pub user_id: UserId,
    /// Server version, 1620 for 1.620.
    pub version: u16,
    /// 1 if the user may change the server settings, else 0.
    pub can_modify_settings: u16,
    /// Bytes 0x2c to 0x45; 0 as sent.
    pub ignored_2c: [u8; 0x1a],
    /// 2 from Servers 1.600 and 1.620, which stops the client's version warning; 0 from 1.520.
    pub compat_level: u16,
    /// Byte 0x4b; 0 as sent, and the client ignores it.
    pub ignored_4b: u8,
    /// Server name.
    pub name: Vec<u8>,
    /// Server description.
    pub description: Vec<u8>,
    /// The server's address from its settings, or empty for the address the client used.
    pub address: Vec<u8>,
}

impl Default for ServerInfo {
    fn default() -> Self {
        Self {
            session_key: AccountKey::from_bytes([0; AccountKey::LEN]),
            file_transfer_port: 0,
            user_id: UserId(0),
            version: 0,
            can_modify_settings: 0,
            ignored_2c: [0; 0x1a],
            compat_level: 2,
            ignored_4b: 0,
            name: Vec::new(),
            description: Vec::new(),
            address: Vec::new(),
        }
    }
}

impl ServerInfo {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x4c;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let session_key = AccountKey::from_bytes(r.array()?);
        let file_transfer_port = r.at(0x20).u32()?;
        let user_id = UserId(r.u32()?);
        let version = r.u16()?;
        let can_modify_settings = r.u16()?;
        let ignored_2c = r.array()?;
        let compat_level = r.at(0x46).u16()?;
        let [name_len, description_len, address_len] = r.at(0x48).array::<3>()?.map(usize::from);
        let ignored_4b = r.u8()?;
        r.at(Self::HEADER_LEN);
        Ok(Self {
            session_key,
            file_transfer_port,
            user_id,
            version,
            can_modify_settings,
            ignored_2c,
            compat_level,
            ignored_4b,
            name: r.vec(name_len)?,
            description: r.vec(description_len)?,
            address: r.vec(address_len)?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .bytes(self.session_key.as_bytes())
            .at(0x20)
            .u32(self.file_transfer_port)
            .u32(self.user_id.0)
            .u16(self.version)
            .u16(self.can_modify_settings)
            .bytes(&self.ignored_2c)
            .at(0x46)
            .u16(self.compat_level)
            .u8(len_u8(&self.name, "server name")?)
            .u8(len_u8(&self.description, "server description")?)
            .u8(len_u8(&self.address, "address")?)
            .u8(self.ignored_4b)
            .at(Self::HEADER_LEN)
            .bytes(&self.name)
            .bytes(&self.description)
            .bytes(&self.address)
            .finish())
    }
}

impl std::fmt::Debug for ServerInfo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ServerInfo")
            .field("session_key", &self.session_key)
            .field("file_transfer_port", &self.file_transfer_port)
            .field("user_id", &self.user_id)
            .field("version", &self.version)
            .field("can_modify_settings", &self.can_modify_settings)
            .field("ignored_2c", &self.ignored_2c)
            .field("compat_level", &self.compat_level)
            .field("ignored_4b", &self.ignored_4b)
            .field("name", &String::from_utf8_lossy(&self.name))
            .field("description", &String::from_utf8_lossy(&self.description))
            .field("address", &String::from_utf8_lossy(&self.address))
            .finish()
    }
}

/// 106 Server Icon: the server's icon bitmap, as in the settings icon section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerIcon(pub Vec<u8>);

impl ServerIcon {
    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        Ok(Self(buf.to_vec()))
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Vec<u8> {
        self.0.clone()
    }
}

/// 107 Server Greeting, also the layout of the settings greeting section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerGreeting {
    /// Bytes 0x00 to 0x03; 0 from the server.
    pub ignored: [u8; 4],
    /// Greeting text, to the end of the payload, with no terminator.
    pub text: Vec<u8>,
}

impl ServerGreeting {
    /// Size of the fixed part before the text.
    pub const HEADER_LEN: usize = 4;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        Ok(Self {
            ignored: r.array()?,
            text: r.rest().to_vec(),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = self.ignored.to_vec();
        out.extend_from_slice(&self.text);
        out
    }
}

/// An entry of the settings section table: where a section is in the blob.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SettingsSection {
    /// Offset from the start of the blob.
    pub offset: u32,
    /// Length; 0 for an empty or absent section.
    pub len: u32,
}

/// Where the sections of a [`ServerSettings`] blob sit; not a wire field.
///
/// The server reads each section at its table offset, in any order, so a
/// blob may lay them out in any way. [`ServerSettings::decode`] records the
/// layout it found and [`ServerSettings::encode`] replays it. Each `None`
/// stands for Server 1.620's own layout: sections in table order, each
/// starting where the previous one ended, padded with zeros to 4 after every
/// section but the icon. That is also the [`Default`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsLayout {
    /// Section indexes in the order they sit in the blob. Sections not
    /// listed follow in table order.
    pub order: Vec<usize>,
    /// The bytes before each section, after the previous one; `None` when
    /// they are the server's padding.
    pub gaps: [Option<Vec<u8>>; ServerSettings::SECTIONS],
    /// The bytes after the last section, before [`ServerSettings::trailing`];
    /// `None` when they are the server's padding.
    pub trailing_pad: Option<Vec<u8>>,
    /// The table offset of an empty section that has a placeholder, when it
    /// is not where the server would put it.
    pub empty_offsets: [Option<u32>; ServerSettings::SECTIONS],
    /// The tracker count at 0x6f when it is not the number of
    /// [`ServerSettings::trackers`]; the server reads the records whatever
    /// it says.
    pub tracker_count_raw: Option<u8>,
}

/// The server settings blob of 171 Server Settings Info and 172 Set Server Settings.
///
/// Sections 0 main, 1 trackers, 2 allow/deny list, 3 greeting, 5 icon and
/// 7 chat rooms are typed. No build reads or writes sections 4, 6 and 8 to
/// 10 ([`Self::OTHER`]), which are kept as bytes. A decoded blob encodes to
/// the same bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerSettings {
    /// Format version; 1 in the lab.
    pub version: u16,
    /// Bytes 0x0a and 0x0b; unused, and 0 from the server and the client.
    pub ignored: [u8; 2],
    /// One format byte for each section, at 0x64 to 0x6e. A reader skips a
    /// section whose byte is not 1 (sections 0 to 3 and 5) or 2 (section 7).
    /// The server writes `01 01 01 01 00 01 00 02 00 00 00`. The byte at 0x6f
    /// is the tracker count.
    pub section_versions: [u8; 11],
    /// Whether an empty section still gets an offset in the table
    /// (the server does this for 1, 2, 3, 5 and 7) or `(0, 0)`.
    pub placeholders: [bool; Self::SECTIONS],
    /// Section 0.
    pub main: MainSettings,
    /// Section 1.
    pub trackers: Vec<TrackerEntry>,
    /// Section 2.
    pub allow_deny: Vec<AddressRule>,
    /// Section 3, in the layout of 107 Server Greeting; `None` when empty.
    pub greeting: Option<ServerGreeting>,
    /// Section 5, the bytes of 106 Server Icon; `None` when empty.
    pub icon: Option<Vec<u8>>,
    /// Section 7: the chat rooms the server saves in its settings file, as
    /// 219 Chat Info records padded to 4; empty on the wire.
    pub chats: Vec<ChatRecord>,
    /// Sections [`Self::OTHER`], by index; the typed ones stay empty here.
    pub other: [Vec<u8>; Self::SECTIONS],
    /// Bytes after the last section and its padding; never seen non-empty.
    pub trailing: Vec<u8>,
    /// Where the sections sit in the blob.
    pub layout: SettingsLayout,
}

impl ServerSettings {
    /// The protocol at 0x00.
    #[deprecated(note = "use `handshake::SUB_PROTOCOL_KDX`")]
    pub const PROTOCOL: [u8; 4] = SUB_PROTOCOL_KDX;
    /// The sub-protocol at 0x04.
    pub const SUB_PROTOCOL: [u8; 4] = *b"SSTG";
    /// Size of the header, which ends where the main section starts.
    pub const HEADER_LEN: usize = 0x70;
    /// Entries in the section table.
    pub const SECTIONS: usize = 11;
    /// Index of the main section.
    pub const MAIN: usize = 0;
    /// Index of the tracker section.
    pub const TRACKERS: usize = 1;
    /// Index of the allow/deny list.
    pub const ALLOW_DENY: usize = 2;
    /// Index of the greeting section.
    pub const GREETING: usize = 3;
    /// Index of the icon section.
    pub const ICON: usize = 5;
    /// Index of the chat room section.
    pub const CHATS: usize = 7;
    /// Indexes of the sections kept as bytes in [`Self::other`].
    pub const OTHER: [usize; 5] = [4, 6, 8, 9, 10];
    const TABLE_AT: usize = 0x0c;
    /// The table entries the server writes for empty sections.
    const SERVER_PLACEHOLDERS: [bool; Self::SECTIONS] = [
        true, true, true, true, false, true, false, true, false, false, false,
    ];
    /// Whether the server pads a section to 4; it leaves the icon unpadded.
    const PADDED: [bool; Self::SECTIONS] = [
        true, true, true, true, true, false, true, true, true, true, true,
    ];

    /// Decodes the blob.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        if r.array()? != SUB_PROTOCOL_KDX || r.array()? != Self::SUB_PROTOCOL {
            return Err(DecodeError::Invalid("settings protocol"));
        }
        let version = r.u16()?;
        let ignored = r.array()?;
        r.at(Self::TABLE_AT);
        let mut table = [SettingsSection::default(); Self::SECTIONS];
        for section in &mut table {
            *section = SettingsSection {
                offset: r.u32()?,
                len: r.u32()?,
            };
        }
        let section_versions = r.at(0x64).array()?;
        let tracker_count = r.u8()?;
        r.at(Self::HEADER_LEN);
        let placeholders = table.map(|section| section.offset != 0);
        let mut placed: Vec<(usize, SettingsSection)> = table
            .into_iter()
            .enumerate()
            .filter(|(_, section)| section.len > 0)
            .collect();
        placed.sort_by_key(|&(_, section)| section.offset);
        let mut layout = SettingsLayout::default();
        let mut sections: [&[u8]; Self::SECTIONS] = [&[]; Self::SECTIONS];
        // Each section is at its table offset, in any order, as long as none overlap.
        let mut at = Self::HEADER_LEN;
        let mut prev = None;
        for &(i, section) in &placed {
            let start = widen(section.offset);
            let body = start
                .checked_add(widen(section.len))
                .filter(|_| start >= at)
                .and_then(|end| buf.get(start..end))
                .ok_or(DecodeError::Invalid("settings section offset"))?;
            let gap = buf.get(at..start).unwrap_or_default();
            if gap != Self::server_gap(at, prev) {
                set(&mut layout.gaps, i, Some(gap.to_vec()));
            }
            set(&mut sections, i, body);
            at = start.saturating_add(body.len());
            prev = Some(i);
        }
        let pad = Self::server_gap(at, prev);
        let mut tail = Reader::new(buf);
        tail.seek(at)?;
        let trailing = match tail.peek_rest().strip_prefix(pad.as_slice()) {
            Some(rest) => rest.to_vec(),
            None => {
                layout.trailing_pad = Some(tail.padding());
                tail.rest().to_vec()
            }
        };
        let main = MainSettings::decode(sections[Self::MAIN])?;
        let trackers = records(sections[Self::TRACKERS], TrackerEntry::decode_prefix)?;
        if usize::from(tracker_count) != trackers.len().min(255) {
            layout.tracker_count_raw = Some(tracker_count);
        }
        let allow_deny = records(sections[Self::ALLOW_DENY], AddressRule::decode_prefix)?;
        let greeting = match sections[Self::GREETING] {
            [] => None,
            bytes => Some(ServerGreeting::decode(bytes)?),
        };
        let icon = match sections[Self::ICON] {
            [] => None,
            bytes => Some(bytes.to_vec()),
        };
        let chats = records(sections[Self::CHATS], ChatRecord::decode_prefix)?;
        let mut other: [Vec<u8>; Self::SECTIONS] = Default::default();
        for (i, (slot, section)) in other.iter_mut().zip(sections).enumerate() {
            if Self::OTHER.contains(&i) {
                *slot = section.to_vec();
            }
        }
        let server = Self::empty_offsets(&table);
        for (((slot, section), placeholder), server) in layout
            .empty_offsets
            .iter_mut()
            .zip(table)
            .zip(placeholders)
            .zip(server)
        {
            if section.len == 0 && placeholder && section.offset != server {
                *slot = Some(section.offset);
            }
        }
        let order: Vec<usize> = placed.iter().map(|&(i, _)| i).collect();
        // Table order needs no list.
        if !order.is_sorted() {
            layout.order = order;
        }
        Ok(Self {
            version,
            ignored,
            section_versions,
            placeholders,
            main,
            trackers,
            allow_deny,
            greeting,
            icon,
            chats,
            other,
            trailing,
            layout,
        })
    }

    /// Encodes the blob.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let bodies = self.bodies()?;
        let (table, order) = self.place(&bodies);
        let tracker_count = u8::try_from(self.trackers.len()).unwrap_or(u8::MAX);
        let mut w = Writer::new();
        w.bytes(&SUB_PROTOCOL_KDX)
            .bytes(&Self::SUB_PROTOCOL)
            .u16(self.version)
            .bytes(&self.ignored)
            .at(Self::TABLE_AT);
        for section in &table {
            w.u32(section.offset).u32(section.len);
        }
        w.at(0x64)
            .bytes(&self.section_versions)
            .u8(self.layout.tracker_count_raw.unwrap_or(tracker_count))
            .at(Self::HEADER_LEN);
        let mut prev = None;
        for i in order {
            match self.layout.gaps.get(i) {
                Some(Some(gap)) => w.bytes(gap),
                _ => w.bytes(&Self::server_gap(w.len(), prev)),
            };
            w.bytes(bodies.get(i).map_or(&[][..], Vec::as_slice));
            prev = Some(i);
        }
        match &self.layout.trailing_pad {
            Some(pad) => w.bytes(pad),
            None => w.bytes(&Self::server_gap(w.len(), prev)),
        };
        Ok(w.bytes(&self.trailing).finish())
    }

    /// The section table as [`Self::encode`] writes it.
    ///
    /// # Errors
    ///
    /// If a section does not encode; see [`Self::encode`].
    pub fn sections(&self) -> Result<[SettingsSection; Self::SECTIONS], EncodeError> {
        let bodies = self.bodies()?;
        Ok(self.place(&bodies).0)
    }

    /// The bytes of section `index`; empty when it is empty or absent, or
    /// when `index` is not below [`Self::SECTIONS`].
    ///
    /// # Errors
    ///
    /// If the section does not encode; see [`Self::encode`].
    pub fn section(&self, index: usize) -> Result<Vec<u8>, EncodeError> {
        fn concat<T>(
            items: &[T],
            one: impl Fn(&T) -> Result<Vec<u8>, EncodeError>,
        ) -> Result<Vec<u8>, EncodeError> {
            let mut out = Vec::new();
            for item in items {
                out.extend(one(item)?);
            }
            Ok(out)
        }
        Ok(match index {
            Self::MAIN => self.main.encode()?,
            Self::TRACKERS => concat(&self.trackers, TrackerEntry::encode)?,
            Self::ALLOW_DENY => concat(&self.allow_deny, AddressRule::encode)?,
            Self::GREETING => self
                .greeting
                .as_ref()
                .map(ServerGreeting::encode)
                .unwrap_or_default(),
            Self::ICON => self.icon.clone().unwrap_or_default(),
            Self::CHATS => concat(&self.chats, ChatRecord::encode)?,
            _ => self.other.get(index).cloned().unwrap_or_default(),
        })
    }

    fn bodies(&self) -> Result<[Vec<u8>; Self::SECTIONS], EncodeError> {
        let mut bodies: [Vec<u8>; Self::SECTIONS] = Default::default();
        for (i, body) in bodies.iter_mut().enumerate() {
            *body = self.section(i)?;
        }
        Ok(bodies)
    }

    /// The section table and the order of the non-empty sections in the blob.
    fn place(
        &self,
        bodies: &[Vec<u8>; Self::SECTIONS],
    ) -> ([SettingsSection; Self::SECTIONS], Vec<usize>) {
        let mut order = Vec::new();
        for i in self.layout.order.iter().copied().chain(0..Self::SECTIONS) {
            if bodies.get(i).is_some_and(|b| !b.is_empty()) && !order.contains(&i) {
                order.push(i);
            }
        }
        let mut table = [SettingsSection::default(); Self::SECTIONS];
        let mut at = Self::HEADER_LEN;
        let mut prev = None;
        for &i in &order {
            at = at.saturating_add(match self.layout.gaps.get(i) {
                Some(Some(gap)) => gap.len(),
                _ => Self::server_gap(at, prev).len(),
            });
            let len = bodies.get(i).map_or(0, Vec::len);
            let section = SettingsSection {
                offset: clamp_u32(at),
                len: clamp_u32(len),
            };
            set(&mut table, i, section);
            at = at.saturating_add(len);
            prev = Some(i);
        }
        let server = Self::empty_offsets(&table);
        for ((((section, body), server), placeholder), empty_offset) in table
            .iter_mut()
            .zip(bodies)
            .zip(server)
            .zip(self.placeholders)
            .zip(self.layout.empty_offsets)
        {
            if body.is_empty() && placeholder {
                section.offset = empty_offset.unwrap_or(server);
            }
        }
        (table, order)
    }

    /// The zeros the server writes at `at` after section `prev`.
    fn server_gap(at: usize, prev: Option<usize>) -> Vec<u8> {
        if prev.is_none_or(|i| Self::PADDED.get(i).copied().unwrap_or(true)) {
            vec![0; pad4(at).saturating_sub(at)]
        } else {
            Vec::new()
        }
    }

    /// Where the server puts each empty section: after the non-empty
    /// section before it in the table, padded as the server pads it.
    fn empty_offsets(table: &[SettingsSection; Self::SECTIONS]) -> [u32; Self::SECTIONS] {
        let mut out = [0; Self::SECTIONS];
        let mut at = Self::HEADER_LEN;
        for ((slot, section), padded) in out.iter_mut().zip(table).zip(Self::PADDED) {
            if section.len == 0 {
                *slot = clamp_u32(at);
            } else {
                at = widen(section.offset).saturating_add(widen(section.len));
                if padded {
                    at = pad4(at);
                }
            }
        }
        out
    }

    /// The flags byte of the main section.
    #[deprecated(note = "use `main.flags`")]
    pub const fn flags(&self) -> u8 {
        self.main.flags
    }

    /// Whether the greeting is enabled.
    #[deprecated(note = "use `main.greeting_enabled()`")]
    pub const fn greeting_enabled(&self) -> bool {
        self.main.greeting_enabled()
    }

    /// The total outgoing speed limit in bytes per second; 0 when off.
    #[deprecated(note = "use `main.total_outgoing_speed_limit`")]
    pub const fn speed_limit(&self) -> u32 {
        self.main.total_outgoing_speed_limit
    }

    /// The server name.
    #[deprecated(note = "use `main.name`")]
    pub fn name(&self) -> &[u8] {
        &self.main.name
    }

    /// The greeting section; `None` when no greeting is set.
    #[deprecated(note = "use `greeting`")]
    pub fn greeting(&self) -> Option<ServerGreeting> {
        self.greeting.clone()
    }

    /// The icon section; empty when the blob has no icon.
    #[deprecated(note = "use `icon`")]
    pub fn icon(&self) -> &[u8] {
        self.icon.as_deref().unwrap_or(&[])
    }
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            version: 1,
            ignored: [0; 2],
            section_versions: [1, 1, 1, 1, 0, 1, 0, 2, 0, 0, 0],
            placeholders: Self::SERVER_PLACEHOLDERS,
            main: MainSettings::default(),
            trackers: Vec::new(),
            allow_deny: Vec::new(),
            greeting: None,
            icon: None,
            chats: Vec::new(),
            other: Default::default(),
            trailing: Vec::new(),
            layout: SettingsLayout::default(),
        }
    }
}

/// Sets `array[i]`, if `i` is in range.
fn set<T>(array: &mut [T], i: usize, value: T) {
    if let Some(slot) = array.get_mut(i) {
        *slot = value;
    }
}

/// Decodes records back to back until `buf` is used up; `one` returns a record and its length.
fn records<T>(
    buf: &[u8],
    mut one: impl FnMut(&[u8]) -> Result<(T, usize), DecodeError>,
) -> Result<Vec<T>, DecodeError> {
    let mut rest = buf;
    let mut out = Vec::new();
    while !rest.is_empty() {
        let (record, len) = one(rest)?;
        if len == 0 {
            return Err(DecodeError::Invalid("empty settings record"));
        }
        out.push(record);
        rest = rest.get(len..).unwrap_or_default();
    }
    Ok(out)
}

/// Reads a record's padding to the next multiple of 4, or to the end of the
/// section when it ends first; `None` when it is the zeros the encoder
/// writes anyway.
fn record_padding(r: &mut Reader<'_>) -> Option<Vec<u8>> {
    let end = r.pos();
    let pad = r.padding();
    if r.pos() == pad4(end) && pad.iter().all(|&b| b == 0) {
        None
    } else {
        Some(pad)
    }
}

/// Appends `padding` if it was kept, else zeros up to the next multiple of 4.
fn pad_record(w: &mut Writer, padding: Option<&[u8]>) {
    match padding {
        Some(padding) => w.bytes(padding),
        None => w.pad4(),
    };
}

/// Section 0 of the settings: ports, history, flags, speed limit, name, description, address.
///
/// Offsets are from the section's start; the strings follow the 0x5c-byte
/// header in order and the section is padded to 4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MainSettings {
    /// The server window's bounds, which only the settings file holds; 0 on the wire.
    pub window_bounds: [i16; 4],
    /// Bytes 0x08 to 0x0f; unused, and 0 as sent.
    pub ignored_08: [u8; 8],
    /// The File Transfer port; 0 when off.
    pub file_transfer_port: u32,
    /// The alternate port; 0 when off.
    pub alternate_port: u32,
    /// Server History, "Record Server History to File": bit 0 login, 1
    /// disconnected, 2 download, 3 upload, 4 delete, 5 file list, 6 other
    /// file, 7 modify account, 8 other account, 9 server settings, 10 other.
    pub history_kinds: u32,
    /// "Start new file when size exceeds", in bytes; 1 MiB by default.
    pub history_max_file_size: u32,
    /// Bytes 0x20 to 0x22, the high bytes of the flags word; unused, and 0 as sent.
    pub ignored_20: [u8; 3],
    /// Bit 0: register with trackers. Bit 1: the greeting is on.
    pub flags: u8,
    /// The main port, 10700 by default.
    pub port: u32,
    /// Bytes 0x28 to 0x2b; unused, and 0 as sent.
    pub ignored_28: [u8; 4],
    /// The server ID of the tracker registration, which only the settings
    /// file holds; 0 on the wire.
    pub server_id: ServerId,
    /// Bytes per second; 0 when off.
    pub total_outgoing_speed_limit: u32,
    /// Bytes 0x3c to 0x51; unused, and 0 as sent.
    pub ignored_3c: [u8; 22],
    /// Byte 0x54, between the length bytes; the server neither reads nor writes it.
    pub ignored_54: u8,
    /// Bytes 0x56 to 0x5b; unused, and 0 as sent.
    pub ignored_56: [u8; 6],
    /// Server name.
    pub name: Vec<u8>,
    /// Server description.
    pub description: Vec<u8>,
    /// Server address, as shown to clients.
    pub address: Vec<u8>,
    /// The bytes after the strings as read when they are not zeros to 4,
    /// which includes a section that ends before them; `None` otherwise.
    pub padding: Option<Vec<u8>>,
}

impl MainSettings {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x5c;
    /// Flag bit: register with the trackers.
    pub const REGISTER: u8 = 1;
    /// Flag bit: the greeting is enabled.
    pub const GREETING_ENABLED: u8 = 2;

    /// Whether the greeting is enabled.
    pub const fn greeting_enabled(&self) -> bool {
        self.flags & Self::GREETING_ENABLED != 0
    }

    /// Whether the server registers with its trackers.
    pub const fn register_with_trackers(&self) -> bool {
        self.flags & Self::REGISTER != 0
    }

    /// Decodes the section.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let window_bounds = [r.i16()?, r.i16()?, r.i16()?, r.i16()?];
        let ignored_08 = r.array()?;
        let file_transfer_port = r.at(0x10).u32()?;
        let alternate_port = r.u32()?;
        let history_kinds = r.u32()?;
        let history_max_file_size = r.u32()?;
        let ignored_20 = r.at(0x20).array()?;
        let flags = r.at(0x23).u8()?;
        let port = r.u32()?;
        let ignored_28 = r.array()?;
        let server_id = ServerId(r.at(0x2c).array()?);
        let total_outgoing_speed_limit = r.at(0x38).u32()?;
        let ignored_3c = r.array()?;
        let name_len = r.at(0x52).u8()?;
        let description_len = r.u8()?;
        let ignored_54 = r.u8()?;
        let address_len = r.u8()?;
        let ignored_56 = r.array()?;
        r.at(Self::HEADER_LEN);
        let name = r.vec(usize::from(name_len))?;
        let description = r.vec(usize::from(description_len))?;
        let address = r.vec(usize::from(address_len))?;
        let padding = record_padding(&mut r);
        if r.remaining() != 0 {
            return Err(DecodeError::Invalid("main settings length"));
        }
        Ok(Self {
            window_bounds,
            ignored_08,
            file_transfer_port,
            alternate_port,
            history_kinds,
            history_max_file_size,
            ignored_20,
            flags,
            port,
            ignored_28,
            server_id,
            total_outgoing_speed_limit,
            ignored_3c,
            ignored_54,
            ignored_56,
            name,
            description,
            address,
            padding,
        })
    }

    /// Encodes the section, padded to 4.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let what = "server settings string";
        let mut w = Writer::new();
        for bound in self.window_bounds {
            w.i16(bound);
        }
        w.bytes(&self.ignored_08)
            .u32(self.file_transfer_port)
            .u32(self.alternate_port)
            .u32(self.history_kinds)
            .u32(self.history_max_file_size)
            .bytes(&self.ignored_20)
            .u8(self.flags)
            .u32(self.port)
            .bytes(&self.ignored_28)
            .bytes(&self.server_id.0)
            .u32(self.total_outgoing_speed_limit)
            .bytes(&self.ignored_3c)
            .at(0x52)
            .u8(len_u8(&self.name, what)?)
            .u8(len_u8(&self.description, what)?)
            .u8(self.ignored_54)
            .u8(len_u8(&self.address, what)?)
            .bytes(&self.ignored_56)
            .at(Self::HEADER_LEN)
            .bytes(&self.name)
            .bytes(&self.description)
            .bytes(&self.address);
        pad_record(&mut w, self.padding.as_deref());
        Ok(w.finish())
    }
}

impl Default for MainSettings {
    fn default() -> Self {
        Self {
            window_bounds: [0; 4],
            ignored_08: [0; 8],
            file_transfer_port: 0,
            alternate_port: 0,
            history_kinds: 0,
            history_max_file_size: 0x10_0000,
            ignored_20: [0; 3],
            flags: 0,
            port: 10700,
            ignored_28: [0; 4],
            server_id: ServerId::default(),
            total_outgoing_speed_limit: 0,
            ignored_3c: [0; 22],
            ignored_54: 0,
            ignored_56: [0; 6],
            name: b"New Server".to_vec(),
            description: Vec::new(),
            address: Vec::new(),
            padding: None,
        }
    }
}

/// A tracker the server registers with: a record of section 1.
///
/// Twelve length bytes at 0x14 to 0x1f, and the strings after the fixed part
/// in the same order: name, comments, address, login, password key, an unused
/// string, and six groups. The record is padded to 4.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct TrackerEntry {
    /// Bytes 0x00 to 0x13; unused. The client sends 0, and the server sends
    /// 0x08 to 0x13 back as it read them.
    pub ignored_00: [u8; 20],
    /// Display name; length at 0x14.
    pub name: Vec<u8>,
    /// Comments; length at 0x15.
    pub comments: Vec<u8>,
    /// Tracker address; length at 0x16.
    pub address: Vec<u8>,
    /// Login at the tracker; length at 0x17.
    pub login: Vec<u8>,
    /// The 32-byte account key of the tracker password; length at 0x18.
    /// Client 1.620 beta 5 never sends it.
    pub password_key: Vec<u8>,
    /// Length at 0x19; unused, and empty as sent.
    pub ignored_19: Vec<u8>,
    /// Groups to register in, one for each line of the Groups field;
    /// lengths at 0x1a to 0x1f.
    pub groups: [Vec<u8>; 6],
    /// The padding as read when it is not zeros to 4, which includes the
    /// last record of a section that ends before it; `None` otherwise.
    pub padding: Option<Vec<u8>>,
}

impl std::fmt::Debug for TrackerEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TrackerEntry")
            .field("ignored_00", &self.ignored_00)
            .field("name", &String::from_utf8_lossy(&self.name))
            .field("comments", &String::from_utf8_lossy(&self.comments))
            .field("address", &String::from_utf8_lossy(&self.address))
            .field("login", &String::from_utf8_lossy(&self.login))
            .field("password_key", &"<redacted>")
            .field("ignored_19", &self.ignored_19)
            .field(
                "groups",
                &self.groups.each_ref().map(|g| String::from_utf8_lossy(g)),
            )
            .field("padding", &self.padding)
            .finish()
    }
}

impl TrackerEntry {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x20;

    /// The password key as an [`AccountKey`], or `None` if it is not 32 bytes long.
    pub fn as_key(&self) -> Option<AccountKey> {
        let bytes = self.password_key.as_slice().try_into().ok()?;
        Some(AccountKey::from_bytes(bytes))
    }

    /// Decodes the record at the start of `buf` and returns it with its padded length.
    pub fn decode_prefix(buf: &[u8]) -> Result<(Self, usize), DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let ignored_00 = r.array()?;
        let lens: [u8; 12] = r.at(0x14).array()?;
        r.at(Self::HEADER_LEN);
        let mut strings = Vec::with_capacity(lens.len());
        for len in lens {
            strings.push(r.vec(usize::from(len))?);
        }
        let mut strings = strings.into_iter();
        let mut next = || strings.next().unwrap_or_default();
        let entry = Self {
            ignored_00,
            name: next(),
            comments: next(),
            address: next(),
            login: next(),
            password_key: next(),
            ignored_19: next(),
            groups: std::array::from_fn(|_| next()),
            padding: record_padding(&mut r),
        };
        Ok((entry, r.pos()))
    }

    /// The earlier name of [`Self::decode_prefix`].
    #[deprecated(note = "use `decode_prefix`")]
    pub fn decode(buf: &[u8]) -> Result<(Self, usize), DecodeError> {
        Self::decode_prefix(buf)
    }

    /// Encodes the record, padded to 4.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let [g0, g1, g2, g3, g4, g5] = &self.groups;
        let strings = [
            &self.name,
            &self.comments,
            &self.address,
            &self.login,
            &self.password_key,
            &self.ignored_19,
            g0,
            g1,
            g2,
            g3,
            g4,
            g5,
        ];
        let mut w = Writer::new();
        w.bytes(&self.ignored_00).at(0x14);
        for s in strings {
            w.u8(len_u8(s, "tracker entry string")?);
        }
        w.at(Self::HEADER_LEN);
        for s in strings {
            w.bytes(s);
        }
        pad_record(&mut w, self.padding.as_deref());
        Ok(w.finish())
    }
}

/// An allow or deny rule: a record of section 2.
///
/// Four length bytes at 0x18 to 0x1b, and the strings after the fixed part
/// in the same order. The record is padded to 4.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddressRule {
    /// When the rule expires, in milliseconds since 1900; 0 for never.
    pub expires: u64,
    /// Bytes 0x08 to 0x0f; unused, and 0 as sent.
    pub ignored_08: [u8; 8],
    /// Bit 0 set allows, clear denies; the server keeps the value as it is.
    pub flags: u16,
    /// Bytes 0x12 to 0x17; unused. The server sends 0.
    pub ignored_12: [u8; 6],
    /// Address or pattern; length at 0x18.
    pub address: Vec<u8>,
    /// Display name; length at 0x19.
    pub name: Vec<u8>,
    /// Comments; length at 0x1a.
    pub comments: Vec<u8>,
    /// Length at 0x1b; unused. The server counts it on read and sends 0.
    pub ignored_1b: Vec<u8>,
    /// The padding as read when it is not zeros to 4, which includes the
    /// last record of a section that ends before it; `None` otherwise.
    pub padding: Option<Vec<u8>>,
}

impl AddressRule {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x1c;

    /// Flag bit: the rule allows rather than denies.
    pub const ALLOW: u16 = 1;

    /// Whether the rule allows rather than denies.
    pub const fn allow(&self) -> bool {
        self.flags & Self::ALLOW != 0
    }

    /// Decodes the record at the start of `buf` and returns it with its padded length.
    pub fn decode_prefix(buf: &[u8]) -> Result<(Self, usize), DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let expires = r.u64()?;
        let ignored_08 = r.array()?;
        let flags = r.at(0x10).u16()?;
        let ignored_12 = r.array()?;
        let [address, name, comments, ignored_1b] = r.at(0x18).array::<4>()?.map(usize::from);
        r.at(Self::HEADER_LEN);
        let rule = Self {
            expires,
            ignored_08,
            flags,
            ignored_12,
            address: r.vec(address)?,
            name: r.vec(name)?,
            comments: r.vec(comments)?,
            ignored_1b: r.vec(ignored_1b)?,
            padding: record_padding(&mut r),
        };
        Ok((rule, r.pos()))
    }

    /// The earlier name of [`Self::decode_prefix`].
    #[deprecated(note = "use `decode_prefix`")]
    pub fn decode(buf: &[u8]) -> Result<(Self, usize), DecodeError> {
        Self::decode_prefix(buf)
    }

    /// Encodes the record, padded to 4.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let what = "allow/deny string";
        let mut w = Writer::new();
        w.u64(self.expires)
            .bytes(&self.ignored_08)
            .u16(self.flags)
            .bytes(&self.ignored_12)
            .u8(len_u8(&self.address, what)?)
            .u8(len_u8(&self.name, what)?)
            .u8(len_u8(&self.comments, what)?)
            .u8(len_u8(&self.ignored_1b, what)?)
            .at(Self::HEADER_LEN)
            .bytes(&self.address)
            .bytes(&self.name)
            .bytes(&self.comments)
            .bytes(&self.ignored_1b);
        pad_record(&mut w, self.padding.as_deref());
        Ok(w.finish())
    }
}
