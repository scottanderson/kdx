//! Tracker browsing and administration: 701 Tracker Group List, 702 Get Tracker Server List,
//! 703 Tracker Server List, 711 and 712 TrackerServ Settings, and 721 TrackerServ Statistics.
//!
//! The requests 700, 710, and 720 and the reply 713 have no payload. Layouts are in
//! `docs/protocol/messages/tracker.md`.

use std::net::{Ipv4Addr, SocketAddrV4};

use super::server_info::ServerGreeting;
use super::{DecodeError, EncodeError};
use crate::handshake::SUB_PROTOCOL_KDX;
use crate::registration::ServerId;
use crate::wire::{len_u8, Reader, Writer};
use crate::AccountKey;

/// An entry of 701 Tracker Group List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupListEntry {
    /// Servers listed in the group.
    pub servers: u16,
    /// Bytes 0x02 to 0x05; zero from the tracker, and the client ignores them.
    pub ignored_02: [u8; 4],
    /// Group name.
    pub name: Vec<u8>,
    /// Group description.
    pub description: Vec<u8>,
    /// Bytes after the description up to the next multiple of 4, as received; empty in a new entry.
    pub padding: Vec<u8>,
}

impl GroupListEntry {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 8;

    /// Decodes the payload of 701 Tracker Group List.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        Reader::new(buf).counted(|r| {
            r.need(Self::HEADER_LEN)?;
            let servers = r.u16()?;
            let ignored_02 = r.array()?;
            let name_len = r.u8()?;
            let description_len = r.u8()?;
            Ok(Self {
                servers,
                ignored_02,
                name: r.vec(usize::from(name_len))?,
                description: r.vec(usize::from(description_len))?,
                padding: r.padding(),
            })
        })
    }

    /// Encodes the payload of 701 Tracker Group List.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.counted(list, "group list", |w, group| {
            w.u16(group.servers)
                .bytes(&group.ignored_02)
                .u8(len_u8(&group.name, "group name")?)
                .u8(len_u8(&group.description, "group description")?)
                .bytes(&group.name)
                .bytes(&group.description)
                .bytes(&group.padding);
            Ok(())
        })?;
        Ok(w.finish())
    }
}

/// The request of 702 Get Tracker Server List.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GetServerList {
    /// Bytes 0x00 and 0x01; zero from the client, and the tracker ignores them.
    pub ignored_00: [u8; 2],
    /// Byte 0x03; zero from the client, and the tracker ignores it.
    pub ignored_03: u8,
    /// Group name; an unknown group gives 0x1000c.
    pub group: Vec<u8>,
}

impl GetServerList {
    /// Size of the fixed part before the name.
    pub const HEADER_LEN: usize = 4;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let ignored_00 = r.array()?;
        let group_len = r.u8()?;
        let ignored_03 = r.u8()?;
        Ok(Self {
            ignored_00,
            ignored_03,
            group: r.vec(usize::from(group_len))?,
        })
    }

    /// Encodes the payload, without padding.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        Ok(Writer::new()
            .bytes(&self.ignored_00)
            .u8(len_u8(&self.group, "group name")?)
            .u8(self.ignored_03)
            .bytes(&self.group)
            .finish())
    }
}

/// An entry of 703 Tracker Server List.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerListEntry {
    /// When the tracker first heard from the server, in milliseconds since 1900.
    pub first_seen: u64,
    /// Bytes 0x08 to 0x0d; zero from the tracker, and the client ignores them.
    pub ignored_08: [u8; 6],
    /// The registration's flags.
    pub flags: u16,
    /// Users logged in.
    pub users: u16,
    /// Bytes 0x12 to 0x17; zero from the tracker, and the client ignores them.
    pub ignored_12: [u8; 6],
    /// The registration's source IP address.
    pub address: Ipv4Addr,
    /// The registration's server port.
    pub port: u16,
    /// Server name.
    pub name: Vec<u8>,
    /// Server description.
    pub description: Vec<u8>,
    /// Bytes after the description; empty from Tracker 1.110, and the client skips them.
    pub extra: Vec<u8>,
    /// Bytes after `extra` up to the next multiple of 4, as received; empty in a new entry.
    pub padding: Vec<u8>,
}

impl ServerListEntry {
    /// Size of the fixed part before the address.
    pub const HEADER_LEN: usize = 0x1c;
    /// The only address length: an IPv4 address and a port.
    pub const ADDR_LEN: u8 = 6;

    /// The address and port together.
    pub const fn socket_addr(&self) -> SocketAddrV4 {
        SocketAddrV4::new(self.address, self.port)
    }

    /// Decodes the payload of 703 Tracker Server List; an empty payload is an empty group.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        if buf.is_empty() {
            return Ok(Vec::new());
        }
        Reader::new(buf).counted(|r| {
            r.need(Self::HEADER_LEN)?;
            let first_seen = r.u64()?;
            let ignored_08 = r.array()?;
            let flags = r.at(0x0e).u16()?;
            let users = r.u16()?;
            let ignored_12 = r.array()?;
            if r.at(0x18).u8()? != Self::ADDR_LEN {
                return Err(DecodeError::Invalid("tracker server address length"));
            }
            let [name_len, description_len, extra_len] = r.array::<3>()?.map(usize::from);
            let address = Ipv4Addr::from(r.at(Self::HEADER_LEN).array::<4>()?);
            Ok(Self {
                first_seen,
                ignored_08,
                flags,
                users,
                ignored_12,
                address,
                port: r.u16()?,
                name: r.vec(name_len)?,
                description: r.vec(description_len)?,
                extra: r.vec(extra_len)?,
                padding: r.padding(),
            })
        })
    }

    /// Encodes the payload of 703 Tracker Server List, which is empty for no servers.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        if list.is_empty() {
            return Ok(w.finish());
        }
        w.counted(list, "server list", |w, server| {
            w.u64(server.first_seen)
                .bytes(&server.ignored_08)
                .u16(server.flags)
                .u16(server.users)
                .bytes(&server.ignored_12)
                .u8(Self::ADDR_LEN)
                .u8(len_u8(&server.name, "server name")?)
                .u8(len_u8(&server.description, "server description")?)
                .u8(len_u8(&server.extra, "server extra")?)
                .at(Self::HEADER_LEN)
                .bytes(&server.address.octets())
                .u16(server.port)
                .bytes(&server.name)
                .bytes(&server.description)
                .bytes(&server.extra)
                .bytes(&server.padding);
            Ok(())
        })?;
        Ok(w.finish())
    }
}

/// 721 TrackerServ Statistics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrackerStats {
    /// When the tracker started, in milliseconds since 1900.
    pub start_time: u64,
    /// TCP connections accepted.
    pub connections_accepted: u64,
    /// UDP datagrams received.
    pub datagrams_received: u64,
    /// Bytes 0x18 to 0x1f; zero from the tracker, and the client ignores them.
    pub ignored_18: [u8; 8],
    /// Hours since start.
    pub hours: u32,
    /// TCP connections open now.
    pub connections: u32,
    /// Servers listed.
    pub servers: u32,
    /// Bytes 0x2c to 0x37; zero from the tracker, and the client ignores them.
    pub ignored_2c: [u8; 0x0c],
}

impl TrackerStats {
    /// Payload length.
    pub const LEN: usize = 0x38;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            start_time: r.u64()?,
            connections_accepted: r.u64()?,
            datagrams_received: r.u64()?,
            ignored_18: r.array()?,
            hours: r.u32()?,
            connections: r.u32()?,
            servers: r.u32()?,
            ignored_2c: r.array()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        Writer::with_capacity(Self::LEN)
            .u64(self.start_time)
            .u64(self.connections_accepted)
            .u64(self.datagrams_received)
            .bytes(&self.ignored_18)
            .u32(self.hours)
            .u32(self.connections)
            .u32(self.servers)
            .bytes(&self.ignored_2c)
            .finish_array()
    }
}

/// The `%KDXTSTG` settings of 711 TrackerServ Settings Info and 712 Set TrackerServ Settings.
///
/// Sections are kept as raw bytes, so a decoded blob encodes to the same bytes. The typed
/// accessors read a section only where the tracker would. `Debug` shows only the size of each
/// section, since the trackers and admin sections hold keys.
#[derive(Clone, PartialEq, Eq)]
pub struct TrackerSettings {
    /// Version; 1 from Tracker 1.110 and Client 1.620 beta 5.
    pub version: u16,
    /// Bytes 0x0a and 0x0b; meaning unknown.
    pub ignored: [u8; 2],
    /// The present bytes at 0x6c, one per section; the tracker reads a section only when 1.
    pub present: [u8; Self::SECTIONS],
    /// Each section's bytes, or `None` for offset and size 0.
    pub sections: [Option<Vec<u8>>; Self::SECTIONS],
}

impl std::fmt::Debug for TrackerSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let sizes = self.sections.each_ref().map(|s| s.as_ref().map(Vec::len));
        f.debug_struct("TrackerSettings")
            .field("version", &self.version)
            .field("ignored", &self.ignored)
            .field("present", &self.present)
            .field("section_sizes", &sizes)
            .finish()
    }
}

impl Default for TrackerSettings {
    fn default() -> Self {
        Self {
            version: Self::VERSION,
            ignored: [0; 2],
            present: [0; Self::SECTIONS],
            sections: Default::default(),
        }
    }
}

impl TrackerSettings {
    /// The protocol at 0x00.
    #[deprecated(note = "use `handshake::SUB_PROTOCOL_KDX`")]
    pub const PROTOCOL: [u8; 4] = SUB_PROTOCOL_KDX;
    /// The sub-protocol at 0x04.
    pub const SUB_PROTOCOL: [u8; 4] = *b"TSTG";
    /// The version Tracker 1.110 writes.
    pub const VERSION: u16 = 1;
    /// Size of the header, where the first section starts.
    pub const HEADER_LEN: usize = 0x78;
    /// Entries in the section table.
    pub const SECTIONS: usize = 12;
    /// Index of the general section, [`GeneralSettings`].
    pub const GENERAL: usize = 0;
    /// Index of the upstream trackers section.
    pub const TRACKERS: usize = 1;
    /// Index of the groups section, a run of [`SettingsGroup`] records.
    pub const GROUPS: usize = 2;
    /// Index of the greeting section, in the layout of 107 Server Greeting.
    pub const GREETING: usize = 4;
    /// Index of the admin section, [`AdminSettings`].
    pub const ADMIN: usize = 5;
    /// The order sections are laid out in by both programs.
    const LAYOUT: [usize; Self::SECTIONS] = [0, 1, 2, 3, 5, 4, 6, 7, 8, 9, 10, 11];
    const TABLE_AT: usize = 0x0c;
    const PRESENT_AT: usize = 0x6c;

    /// Decodes the blob.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        if r.array()? != SUB_PROTOCOL_KDX || r.array()? != Self::SUB_PROTOCOL {
            return Err(DecodeError::Invalid("tracker settings protocol"));
        }
        let version = r.u16()?;
        let ignored = r.array()?;
        r.at(Self::TABLE_AT);
        let mut sections: [Option<Vec<u8>>; Self::SECTIONS] = Default::default();
        for section in &mut sections {
            let offset = r.len32()?;
            let len = r.len32()?;
            if offset == 0 && len == 0 {
                continue;
            }
            if offset < Self::HEADER_LEN {
                return Err(DecodeError::Invalid("tracker settings section offset"));
            }
            let mut at = Reader::new(buf);
            at.seek(offset)?;
            *section = Some(at.vec(len)?);
        }
        Ok(Self {
            version,
            ignored,
            present: r.at(Self::PRESENT_AT).array()?,
            sections,
        })
    }

    /// Encodes the blob, with the sections back to back in the order the programs use.
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.bytes(&SUB_PROTOCOL_KDX)
            .bytes(&Self::SUB_PROTOCOL)
            .u16(self.version)
            .bytes(&self.ignored)
            .at(Self::TABLE_AT)
            .zeros(8 * Self::SECTIONS)
            .at(Self::PRESENT_AT)
            .bytes(&self.present)
            .at(Self::HEADER_LEN);
        for i in Self::LAYOUT {
            let Some(Some(section)) = self.sections.get(i) else {
                continue;
            };
            let entry = Self::TABLE_AT.saturating_add(i.saturating_mul(8));
            let [offset, len] =
                [w.len(), section.len()].map(|n| u32::try_from(n).unwrap_or(u32::MAX));
            w.put(entry, &offset.to_be_bytes())
                .put(entry.saturating_add(4), &len.to_be_bytes())
                .bytes(section);
        }
        w.finish()
    }

    /// The bytes of section `index` if the tracker would read it: present is 1 and size not 0.
    ///
    /// An `index` past the last section gives `None`.
    pub fn section(&self, index: usize) -> Option<&[u8]> {
        let section = self.sections.get(index)?.as_deref()?;
        (self.present.get(index) == Some(&1) && !section.is_empty()).then_some(section)
    }

    /// Sets section `index` and marks it present.
    ///
    /// An `index` past the last section changes nothing.
    pub fn set_section(&mut self, index: usize, bytes: Vec<u8>) {
        if let (Some(section), Some(present)) =
            (self.sections.get_mut(index), self.present.get_mut(index))
        {
            *section = Some(bytes);
            *present = 1;
        }
    }

    /// The general section.
    pub fn general(&self) -> Result<Option<GeneralSettings>, DecodeError> {
        self.section(Self::GENERAL)
            .map(GeneralSettings::decode)
            .transpose()
    }

    /// The groups section, which replaces the tracker's whole list.
    pub fn groups(&self) -> Result<Option<Vec<SettingsGroup>>, DecodeError> {
        self.section(Self::GROUPS)
            .map(SettingsGroup::decode_list)
            .transpose()
    }

    /// The greeting section.
    pub fn greeting(&self) -> Result<Option<ServerGreeting>, DecodeError> {
        self.section(Self::GREETING)
            .map(ServerGreeting::decode)
            .transpose()
    }

    /// The admin section.
    pub fn admin(&self) -> Result<Option<AdminSettings>, DecodeError> {
        self.section(Self::ADMIN)
            .map(AdminSettings::decode)
            .transpose()
    }
}

/// The general section of [`TrackerSettings`]. Offsets below are from the section start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GeneralSettings {
    /// Four signed values that only the settings file keeps; 0 in 711, and nothing reads them.
    /// Provisional name.
    pub limits: [i16; 4],
    /// Bytes 0x08 to 0x1f; zero from the tracker and the client, and neither reads them.
    pub ignored_08: [u8; 0x18],
    /// [`Self::REGISTER`] and [`Self::GREETING_ENABLED`].
    pub flags: u32,
    /// Tracker port, for both TCP and UDP; 0 or above 0xfffe means 10800.
    pub tracker_port: u32,
    /// Bytes 0x28 to 0x2b; zero from the tracker and the client, and neither reads them.
    pub ignored_28: [u8; 4],
    /// Server ID for upstream registrations, taken from the settings file only.
    pub server_id: ServerId,
    /// Bytes 0x38 to 0x45; zero from the tracker and the client, and neither reads them.
    pub ignored_38: [u8; 0x0e],
    /// Bytes 0x48 to 0x4b; zero from the tracker and the client, and neither reads them.
    pub ignored_48: [u8; 4],
    /// Tracker name.
    pub name: Vec<u8>,
    /// Tracker description.
    pub description: Vec<u8>,
    /// Bytes after the strings, padding to 4 as received; empty in a new section.
    pub padding: Vec<u8>,
}

impl GeneralSettings {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x4c;
    /// Flag bit: Register with Trackers.
    pub const REGISTER: u32 = 1;
    /// Flag bit: Enable Greeting.
    pub const GREETING_ENABLED: u32 = 2;

    /// Decodes the section.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let limits = [r.i16()?, r.i16()?, r.i16()?, r.i16()?];
        let ignored_08 = r.array()?;
        let flags = r.at(0x20).u32()?;
        let tracker_port = r.u32()?;
        let ignored_28 = r.array()?;
        let server_id = ServerId(r.at(0x2c).array()?);
        let ignored_38 = r.at(0x38).array()?;
        let name_len = r.at(0x46).u8()?;
        let description_len = r.u8()?;
        let ignored_48 = r.array()?;
        Ok(Self {
            limits,
            ignored_08,
            flags,
            tracker_port,
            ignored_28,
            server_id,
            ignored_38,
            ignored_48,
            name: r.vec(usize::from(name_len))?,
            description: r.vec(usize::from(description_len))?,
            padding: r.rest().to_vec(),
        })
    }

    /// Encodes the section, padded to 4 with zeros past the stored padding.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        for &limit in &self.limits {
            w.i16(limit);
        }
        Ok(w.bytes(&self.ignored_08)
            .at(0x20)
            .u32(self.flags)
            .u32(self.tracker_port)
            .bytes(&self.ignored_28)
            .bytes(&self.server_id.0)
            .bytes(&self.ignored_38)
            .at(0x46)
            .u8(len_u8(&self.name, "tracker name")?)
            .u8(len_u8(&self.description, "tracker description")?)
            .bytes(&self.ignored_48)
            .bytes(&self.name)
            .bytes(&self.description)
            .bytes(&self.padding)
            .pad4()
            .finish())
    }
}

/// A group record of the groups section of [`TrackerSettings`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SettingsGroup {
    /// Bytes 0x00 to 0x0b; zero from the tracker and the client, and neither reads them.
    pub ignored_00: [u8; 0x0c],
    /// Bytes 0x0c to 0x0f; zero from the tracker and the client, and neither reads them.
    pub ignored_0c: [u8; 4],
    /// Zero from the tracker, from a group field that nothing sets; nothing reads it.
    pub ignored_10: [u8; 2],
    /// Zero from the tracker, from a group field that nothing sets; nothing reads it.
    pub ignored_12: [u8; 2],
    /// Bytes 0x14 to 0x17; zero from the tracker and the client, and neither reads them.
    pub ignored_14: [u8; 4],
    /// Group name.
    pub name: Vec<u8>,
    /// Group description.
    pub description: Vec<u8>,
    /// The string that the length at 0x1a counts; the readers step over it, and the writers leave it empty.
    pub ignored_1a: Vec<u8>,
    /// The string that the length at 0x1b counts; the readers step over it, and the writers leave it empty.
    pub ignored_1b: Vec<u8>,
    /// Bytes after the strings up to the next multiple of 4, as received; empty in a new record.
    pub padding: Vec<u8>,
}

impl SettingsGroup {
    /// Size of the fixed part before the strings.
    pub const HEADER_LEN: usize = 0x1c;

    /// Decodes a groups section: records back to back, each padded to 4.
    pub fn decode_list(buf: &[u8]) -> Result<Vec<Self>, DecodeError> {
        Reader::new(buf).uncounted(|r| {
            r.need(Self::HEADER_LEN)?;
            let ignored_00 = r.array()?;
            let ignored_0c = r.array()?;
            let ignored_10 = r.array()?;
            let ignored_12 = r.array()?;
            let ignored_14 = r.array()?;
            let [name, description, ignored_1a, ignored_1b] =
                r.at(0x18).array::<4>()?.map(usize::from);
            r.at(Self::HEADER_LEN);
            Ok(Self {
                ignored_00,
                ignored_0c,
                ignored_10,
                ignored_12,
                ignored_14,
                name: r.vec(name)?,
                description: r.vec(description)?,
                ignored_1a: r.vec(ignored_1a)?,
                ignored_1b: r.vec(ignored_1b)?,
                padding: r.padding(),
            })
        })
    }

    /// Encodes a groups section.
    pub fn encode_list(list: &[Self]) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        w.uncounted(list, |w, group| {
            w.bytes(&group.ignored_00)
                .bytes(&group.ignored_0c)
                .bytes(&group.ignored_10)
                .bytes(&group.ignored_12)
                .bytes(&group.ignored_14)
                .u8(len_u8(&group.name, "group name")?)
                .u8(len_u8(&group.description, "group description")?)
                .u8(len_u8(&group.ignored_1a, "group string at 0x1a")?)
                .u8(len_u8(&group.ignored_1b, "group string at 0x1b")?)
                .bytes(&group.name)
                .bytes(&group.description)
                .bytes(&group.ignored_1a)
                .bytes(&group.ignored_1b)
                .bytes(&group.padding);
            Ok(())
        })?;
        Ok(w.finish())
    }
}

/// The admin section of [`TrackerSettings`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminSettings {
    /// Bytes 0x00 to 0x06; zero from the tracker and the client, and neither reads them.
    pub ignored_00: [u8; 7],
    /// The bits of the flags byte at 0x07 other than the key's; zero, and nothing reads them.
    pub flags_07: u8,
    /// The admin password's key, when flags bit 0 at 0x07 is set; 711 leaves it out.
    pub key: Option<AccountKey>,
    /// Bytes 0x28 to 0x8f; zero from the tracker and the client, and neither reads them.
    pub ignored_28: [u8; 0x68],
    /// Bytes 0x91 to 0x93; zero from the tracker and the client, and neither reads them.
    pub ignored_91: [u8; 3],
    /// Admin login.
    pub login: Vec<u8>,
    /// Bytes after the login, padding to 4 as received; empty in a new section.
    pub padding: Vec<u8>,
}

impl Default for AdminSettings {
    fn default() -> Self {
        Self {
            ignored_00: [0; 7],
            flags_07: 0,
            key: None,
            ignored_28: [0; 0x68],
            ignored_91: [0; 3],
            login: Vec::new(),
            padding: Vec::new(),
        }
    }
}

impl AdminSettings {
    /// Size of the fixed part before the login; the tracker reads no shorter section.
    pub const HEADER_LEN: usize = 0x94;
    const KEY_PRESENT: u8 = 1;

    /// Decodes the section.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        let ignored_00 = r.array()?;
        let flags = r.u8()?;
        let key = r.array()?;
        let ignored_28 = r.at(0x28).array()?;
        let login_len = r.at(0x90).u8()?;
        let ignored_91 = r.array()?;
        r.at(Self::HEADER_LEN);
        Ok(Self {
            ignored_00,
            flags_07: flags & !Self::KEY_PRESENT,
            key: (flags & Self::KEY_PRESENT != 0).then_some(AccountKey::from_bytes(key)),
            ignored_28,
            ignored_91,
            login: r.vec(usize::from(login_len))?,
            padding: r.rest().to_vec(),
        })
    }

    /// Encodes the section, padded to 4 with zeros past the stored padding.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let key_flag = if self.key.is_some() {
            Self::KEY_PRESENT
        } else {
            0
        };
        let mut w = Writer::new();
        w.bytes(&self.ignored_00)
            .u8(self.flags_07 & !Self::KEY_PRESENT | key_flag);
        match &self.key {
            Some(key) => w.bytes(key.as_bytes()),
            None => w.zeros(0x20),
        };
        Ok(w.at(0x28)
            .bytes(&self.ignored_28)
            .u8(len_u8(&self.login, "admin login")?)
            .bytes(&self.ignored_91)
            .at(Self::HEADER_LEN)
            .bytes(&self.login)
            .bytes(&self.padding)
            .pad4()
            .finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_past_the_last_is_ignored() {
        let mut settings = TrackerSettings::default();
        settings.set_section(TrackerSettings::SECTIONS, vec![1]);
        assert_eq!(settings, TrackerSettings::default());
        assert_eq!(settings.section(TrackerSettings::SECTIONS), None);
    }

    #[test]
    fn settings_from_parts() {
        let mut settings = TrackerSettings::default();
        let general = GeneralSettings {
            tracker_port: 10800,
            name: b"T".to_vec(),
            ..GeneralSettings::default()
        };
        settings.set_section(TrackerSettings::GENERAL, general.encode().unwrap());
        settings.set_section(TrackerSettings::TRACKERS, Vec::new());
        let admin = AdminSettings {
            key: Some(AccountKey::from_password(b"pw")),
            login: b"admin".to_vec(),
            ..AdminSettings::default()
        };
        settings.set_section(TrackerSettings::ADMIN, admin.encode().unwrap());

        let section = settings.section(TrackerSettings::ADMIN).unwrap();
        let key = format!("{:?}", &section[0x08..0x28]);
        let shown = format!("{settings:?}");
        assert!(!shown.contains(key.trim_matches(['[', ']'])), "{shown}");

        let wire = settings.encode();
        assert_eq!(wire.len(), 0x78 + 0x50 + 0x9c);
        let decoded = TrackerSettings::decode(&wire).unwrap();
        assert_eq!(decoded, settings);
        // Decoding keeps the zero padding the encoder added: 3 bytes after each string.
        let general = GeneralSettings {
            padding: vec![0; 3],
            ..general
        };
        assert_eq!(decoded.general().unwrap(), Some(general));
        let admin = AdminSettings {
            padding: vec![0; 3],
            ..admin
        };
        assert_eq!(decoded.admin().unwrap(), Some(admin));
        // Present but empty, and absent, are both skipped.
        assert_eq!(decoded.section(TrackerSettings::TRACKERS), None);
        assert_eq!(decoded.groups().unwrap(), None);
    }

    #[test]
    fn server_list_address_length() {
        let server = ServerListEntry {
            first_seen: 0,
            flags: 0,
            users: 0,
            address: Ipv4Addr::LOCALHOST,
            port: 10700,
            name: b"S".to_vec(),
            description: Vec::new(),
            extra: Vec::new(),
            ignored_08: [0; 6],
            ignored_12: [0; 6],
            padding: Vec::new(),
        };
        let mut wire = ServerListEntry::encode_list(&[server]).unwrap();
        wire[4 + 0x18] = 18;
        assert_eq!(
            ServerListEntry::decode_list(&wire),
            Err(DecodeError::Invalid("tracker server address length"))
        );
    }
}
