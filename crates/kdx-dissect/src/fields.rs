//! Prints each field of a decoded struct on its own line, in wire order, under its doc name.
//!
//! `fields!` lists a struct's fields next to its type, and [`Value`] says how each
//! field type prints: numbers in decimal, byte strings quoted, and keys and blobs as hex.
//! A field can name a formatter with `as`, such as `flags as hex`.

use std::fmt::{Display, LowerHex, Write as _};
use std::net::Ipv4Addr;

use kdx_proto::handshake::{self, Hello, Proof};
use kdx_proto::msg::admin::{
    Account, AccountClass, AccountClassIndex, AccountListEntry, AccountLogin, ChangeOwnPassword,
    DisconnectMessage, DisconnectUser, ExitTerminateProcess, ExtraServerInfo, FolderAccess,
    FolderAccessItem, FolderAccessName, GetFolderAccessList, HistoryList, HistoryRecord,
    MonitoredConnection, Process, ProcessList, RcvBroadcast, SendBroadcast, ShutdownServer,
    YourAddress,
};
use kdx_proto::msg::chat::{
    ChatDeleted, ChatId, ChatInvitation, ChatInvite, ChatListEntry, ChatRecord, ChatText,
    ChatTopicChanged, ChatUserChange, ChatWindowInfo, DccAddress, JoinChat, SetChatTopic,
};
use kdx_proto::msg::dcc::{Skpk, StartVoiceReply, VoiceFormat};
use kdx_proto::msg::file::{
    CatalogStatus, CreateFolder, FileData, FileInfo, FileListEntry, FileSearch, FileSearchEntry,
    GenerateCatalog, LaunchFile, MoveItems, MoveToTrash, SetFileInfo, SetVolumeInfo, VolumeInfo,
};
use kdx_proto::msg::gconsole::{
    Draw, DrawRecord, GConsoleColor, Key, Mouse, OpenWindow, Point, Rect,
};
use kdx_proto::msg::news::{
    NewsMessage, NewsMessageChange, NewsMessageId, NewsMessages, NewsgroupEntry, NewsgroupId,
    NewsgroupInfo, PostNewsMessage,
};
use kdx_proto::msg::server_info::{
    AddressRule, MainSettings, ServerGreeting, ServerIcon, ServerSettings, TrackerEntry,
};
use kdx_proto::msg::tracker::{
    AdminSettings, GeneralSettings, GetServerList, GroupListEntry, ServerListEntry, SettingsGroup,
    TrackerSettings, TrackerStats,
};
use kdx_proto::msg::transfer::{
    DownloadFile, DownloadInfo, FileStrings, NotifySpeedLimit, UploadFile, UploadReply,
};
use kdx_proto::msg::user::{
    MiniUserIcon, MiniUserIconChanged, RegistrationNotice, UserDeparted, UserId,
};
use kdx_proto::msg::user_info::{GetUserInfo, UserTransfer};
use kdx_proto::msg::view_display::{
    ViewDisplayKeyboard, ViewDisplayMouse, ViewDisplayParams, ViewDisplayUpdate,
};
use kdx_proto::msg::{
    Color, FilePath, PrivateMessage, Privileges, ServerInfo, Status, UserInfo, UserRecord,
};
use kdx_proto::registration::{Registration, ServerId};
use kdx_proto::{AccountKey, ErrorCode, MessageType};

use crate::{quoted, time_1900};

/// The lines of a struct's fields, each indented to its depth.
pub struct Out {
    text: String,
    indent: String,
}

impl Out {
    /// An empty printer whose top-level lines start with `indent`.
    pub fn new(indent: &str) -> Self {
        Self {
            text: String::new(),
            indent: indent.to_owned(),
        }
    }

    /// The lines printed so far.
    pub fn finish(self) -> String {
        self.text
    }

    /// Prints one field whose value fits on its line.
    pub fn line(&mut self, name: &str, value: impl Display) {
        let _ = writeln!(self.text, "{}{name:<20} {value}", self.indent);
    }

    /// Prints `name` alone, then what `inner` prints, indented under it.
    pub fn nested(&mut self, name: &str, inner: impl FnOnce(&mut Self)) {
        let _ = writeln!(self.text, "{}{name}", self.indent);
        let depth = self.indent.len();
        self.indent.push_str("  ");
        inner(self);
        self.indent.truncate(depth);
    }

    /// Prints a field of type `T`.
    pub fn field<T: Value>(&mut self, name: &str, value: &T) {
        value.value(name, self);
    }

    /// Prints each record of a list as `[i]` with its fields under it.
    pub fn records<T: Fields>(&mut self, list: &[T]) {
        for (i, record) in list.iter().enumerate() {
            self.nested(&format!("[{i}]"), |out| record.fields(out));
        }
    }

    /// Prints a problem line, which `tests/captures.rs` collects.
    pub fn error(&mut self, err: impl Display) {
        let _ = writeln!(self.text, "{}! {err}", self.indent);
    }
}

/// A struct whose fields print one per line.
pub trait Fields {
    fn fields(&self, out: &mut Out);
}

/// How a field of this type prints under `name`.
pub trait Value {
    fn value(&self, name: &str, out: &mut Out);
}

/// Text already formatted for one line.
pub struct Raw(String);

impl Value for Raw {
    fn value(&self, name: &str, out: &mut Out) {
        out.line(name, &self.0);
    }
}

/// A blob longer than this prints only its length and its first [`BLOB_PREFIX`] bytes;
/// `--export` writes the whole stream.
const INLINE_BLOB: usize = 64;
const BLOB_PREFIX: usize = 32;

/// Bytes with no text meaning, as hex.
struct Blob<'a>(&'a [u8]);

impl Value for Blob<'_> {
    fn value(&self, name: &str, out: &mut Out) {
        match self.0.len() {
            0 => out.line(name, "(empty)"),
            n if n <= INLINE_BLOB => out.line(name, hex::encode(self.0)),
            n => {
                let prefix = self.0.get(..BLOB_PREFIX).unwrap_or(self.0);
                out.line(name, format_args!("{n} bytes: {}…", hex::encode(prefix)));
            }
        }
    }
}

// Formatters a field can name with `as`.

fn hex<T: LowerHex>(value: &T) -> Raw {
    Raw(format!("{value:#x}"))
}

fn chat(id: &ChatId) -> Raw {
    hex(&id.0)
}

fn number<T: Display>(value: &T) -> Raw {
    Raw(value.to_string())
}

const fn blob(bytes: &[u8]) -> Blob<'_> {
    Blob(bytes)
}

fn opt_blob(bytes: &Option<Vec<u8>>) -> Option<Blob<'_>> {
    bytes.as_deref().map(Blob)
}

fn time(ms: &u64) -> Raw {
    Raw(if *ms == 0 {
        "0".to_owned()
    } else {
        time_1900(*ms)
    })
}

fn text(bytes: &[u8]) -> Raw {
    Raw(quoted(bytes))
}

fn hex_list(values: &[u32]) -> Raw {
    let items: Vec<String> = values.iter().map(|v| format!("{v:#x}")).collect();
    Raw(format!("[{}]", items.join(", ")))
}

/// 503 Account Class Info and 504 Set Account Class, which have no `ignored_2e`.
pub struct AccountClassInfo(pub AccountClass);

/// An entry of 506 Account Class List, which leaves out the bytes at 0x28 and the editor login.
pub struct AccountClassListEntry(pub AccountClass);

impl std::ops::Deref for AccountClassInfo {
    type Target = AccountClass;
    fn deref(&self) -> &AccountClass {
        &self.0
    }
}

impl std::ops::Deref for AccountClassListEntry {
    type Target = AccountClass;
    fn deref(&self) -> &AccountClass {
        &self.0
    }
}

/// 510 Account Info, which has the has-password flag where 507 and 511 have the key.
pub struct AccountInfo(pub Account);

impl std::ops::Deref for AccountInfo {
    type Target = Account;
    fn deref(&self) -> &Account {
        &self.0
    }
}

/// A value that prints inside a one-line list.
trait Inline {
    fn inline(&self) -> String;
}

macro_rules! scalars {
    ($($t:ty)*) => {$(
        impl Value for $t {
            fn value(&self, name: &str, out: &mut Out) {
                out.line(name, self);
            }
        }
    )*};
}

macro_rules! inline {
    ($($t:ty)*) => {$(
        impl Inline for $t {
            fn inline(&self) -> String {
                self.to_string()
            }
        }
    )*};
}

scalars!(u8 u16 u32 u64 i16 bool ErrorCode UserId MessageType Ipv4Addr Color GConsoleColor);
inline!(u16 i16 bool UserId);

impl Inline for Vec<u8> {
    fn inline(&self) -> String {
        quoted(self)
    }
}

impl Inline for Point {
    fn inline(&self) -> String {
        format!("({}, {})", self.x, self.y)
    }
}

fn inline_list<T: Inline>(items: &[T]) -> String {
    let items: Vec<String> = items.iter().map(Inline::inline).collect();
    format!("[{}]", items.join(", "))
}

impl Value for Vec<u8> {
    fn value(&self, name: &str, out: &mut Out) {
        out.line(name, quoted(self));
    }
}

impl<const N: usize> Value for [u8; N] {
    fn value(&self, name: &str, out: &mut Out) {
        Blob(self).value(name, out);
    }
}

impl<T: Inline, const N: usize> Value for [T; N] {
    fn value(&self, name: &str, out: &mut Out) {
        out.line(name, inline_list(self));
    }
}

impl Value for Vec<UserId> {
    fn value(&self, name: &str, out: &mut Out) {
        out.line(name, inline_list(self));
    }
}

impl Value for Vec<Vec<u8>> {
    fn value(&self, name: &str, out: &mut Out) {
        out.line(name, inline_list(self));
    }
}

impl Value for Vec<Point> {
    fn value(&self, name: &str, out: &mut Out) {
        out.line(name, inline_list(self));
    }
}

impl<T: Fields> Value for Vec<T> {
    fn value(&self, name: &str, out: &mut Out) {
        if self.is_empty() {
            out.line(name, "(none)");
        } else {
            out.nested(name, |out| out.records(self));
        }
    }
}

impl<T: Value> Value for Option<T> {
    fn value(&self, name: &str, out: &mut Out) {
        match self {
            Some(value) => value.value(name, out),
            None => out.line(name, "(none)"),
        }
    }
}

impl Value for Point {
    fn value(&self, name: &str, out: &mut Out) {
        out.line(name, self.inline());
    }
}

impl Value for Rect {
    fn value(&self, name: &str, out: &mut Out) {
        let Self {
            left,
            top,
            right,
            bottom,
        } = self;
        out.line(name, format_args!("({left}, {top})-({right}, {bottom})"));
    }
}

impl Value for FilePath {
    fn value(&self, name: &str, out: &mut Out) {
        out.line(name, crate::path(self));
    }
}

/// A payload that is only a path prints its names; a path inside a struct prints as one.
impl Fields for FilePath {
    fn fields(&self, out: &mut Out) {
        out.field("names", &self.0);
    }
}

impl Value for Privileges {
    fn value(&self, name: &str, out: &mut Out) {
        out.line(name, format_args!("{self:x} {self:?}"));
    }
}

/// A status shows its byte, then its meaning if the binaries give one.
impl Value for handshake::ProofStatus {
    fn value(&self, name: &str, out: &mut Out) {
        match self {
            Self::Other(byte) => out.line(name, format_args!("{byte:#x}")),
            known => out.line(name, format_args!("{:#x} {known:?}", known.to_byte())),
        }
    }
}

impl Value for ServerId {
    fn value(&self, name: &str, out: &mut Out) {
        self.0.value(name, out);
    }
}

/// Key material shows as hex: the session it decrypts is already open to the reader.
impl Value for AccountKey {
    fn value(&self, name: &str, out: &mut Out) {
        out.line(name, hex::encode(self.as_bytes()));
    }
}

/// The name of field `$f`: `$name` if given, else `$f`.
macro_rules! name {
    ($f:tt) => {
        stringify!($f)
    };
    ($f:tt $name:ident) => {
        stringify!($name)
    };
}

/// Prints field `$value` under `$name`, through formatter `$m` if given.
macro_rules! put {
    ($out:ident, $name:expr, $value:expr) => {
        $out.field($name, $value)
    };
    ($out:ident, $name:expr, $value:expr, $m:ident) => {
        $out.field($name, &$m($value))
    };
}

/// Implements [`Fields`] and [`Value`] for structs from their fields in wire order.
///
/// Each field is `field`, `field as formatter`, or `field => doc_name`, as in `0 => chat_id`.
macro_rules! fields {
    ($($t:ty { $($f:tt $(=> $name:ident)? $(as $m:ident)?),* $(,)? })*) => {
        $(
            impl Fields for $t {
                fn fields(&self, out: &mut Out) {
                    $(put!(out, name!($f $($name)?), &self.$f $(, $m)?);)*
                }
            }
            impl Value for $t {
                fn value(&self, name: &str, out: &mut Out) {
                    out.nested(name, |out| self.fields(out));
                }
            }
        )*
        /// Each struct's name and the names of its fields, in the order they print.
        #[cfg(test)]
        pub const LISTS: &[(&str, &[&str])] = &[$((stringify!($t), &[$(name!($f $($name)?)),*])),*];
    };
}

/// Implements [`Fields`] for an enum: a line naming the variant, then its fields.
macro_rules! variants {
    ($t:ident, |$this:ident| $kind:expr, {
        $($v:ident { $($f:ident $(as $m:ident)?),* $(,)? })*
    }) => {
        impl Fields for $t {
            fn fields(&self, out: &mut Out) {
                let $this = self;
                out.line("kind", $kind);
                match self {
                    $($t::$v { $($f,)* .. } => {
                        $(put!(out, stringify!($f), $f $(, $m)?);)*
                    })*
                    other => out.line("fields", format_args!("{other:?}")),
                }
            }
        }
    };
}

fields! {
    // Handshake.
    Hello { sub_protocol as text, version, sub_version as hex, challenge, nonce, name }
    Proof { auth, response as blob, status }

    // Session.
    UserRecord {
        user_id, mini_icon, ignored_05, client_port, text_color, background_color, account_color,
        flags as hex, ignored_1b, icon as blob, extra as blob, nick, info, padding as blob,
    }
    UserDeparted { user_id, kind, ignored }
    ServerInfo {
        session_key, file_transfer_port, user_id, version, can_modify_settings, ignored_2c,
        compat_level, ignored_4b, name, description, address,
    }
    ServerIcon { 0 => icon as blob }
    ServerGreeting { ignored, text }
    MiniUserIcon { index, ignored }
    MiniUserIconChanged { user_id, icon }
    RegistrationNotice { certificate_len }
    YourAddress { 0 => address }
    Skpk { key, dcc_port, connection_id, client_version, ignored }
    StartVoiceReply { result as hex }
    VoiceFormat { ignored_00, sample_rate, codec as text, buffer_ms, channels, bits_per_sample }

    // Chat and private messages.
    PrivateMessage { user_id, ignored, text }
    ChatId { 0 => chat_id as hex }
    JoinChat { chat_id as chat, key as hex }
    ChatWindowInfo {
        time as time, chat_id as chat, key as hex, ignored_10, flags as hex, ignored_18, ignored_23,
        members, name, topic, topic_setter, irc_server, irc_channel,
    }
    ChatUserChange { chat_id as chat, user_id, kind, ignored_09 }
    ChatText { chat_id as chat, user_id, flags as hex, ignored_0a, text }
    SetChatTopic { chat_id as chat, ignored_04, ignored_0b, topic, rest as blob }
    ChatTopicChanged { time as time, chat_id as chat, user_id, ignored_10, ignored_1a, topic, nick }
    ChatInvite { chat_id as chat, ignored_04, ignored_0a, user_ids, message }
    ChatInvitation {
        chat_id as chat, key as hex, user_id, ignored_0c, invitee_count, member_count, ignored_12,
        ignored_1b, message, name, topic,
    }
    ChatListEntry {
        chat_id as chat, key as hex, ignored, flags as hex, member_count, name, description,
        padding as blob,
    }
    DccAddress { user_id, ignored_04, address, ignored_0f, padding as blob }
    ChatRecord {
        chat_id as chat, key as hex, ignored_08, join_classes as hex, send_classes as hex,
        topic_classes as hex, ignored_20, flags as hex, ignored_2e, name, description,
        irc_server, irc_channel,
    }
    ChatDeleted { chat_id as chat, user_id }

    // Administration and monitoring.
    ExtraServerInfo {
        ignored_00, start_time as time, now as time, uptime, os_kind, os_version, ignored_2d, os,
    }
    MonitoredConnection {
        user_id, transfer_id, login_time as time, last_active as time, now as time, bytes_done,
        bytes_total, rate, seconds_left, speed_limit, request_type, ignored_40, class_index as number,
        ignored_43, nick, login, class_name, address, path, ignored_64, ignored_65, padding as blob,
    }
    DisconnectUser {
        user_id, ignored_04, ban_seconds, ignored_0c, options as hex, ignored_12, ignored_15,
        message,
    }
    DisconnectMessage { user_id, ignored, flags as hex, ignored_0e, message, name }
    SendBroadcast { ignored_00, relayed as hex, text }
    RcvBroadcast { user_id, ignored, relayed as hex, text }
    ShutdownServer { ignored_00, mode as hex, ignored_02, message }
    HistoryRecord {
        time as time, kind, user_id, error_code, ignored_14, ignored_44, class_index as number,
        address, nick, login, detail, ignored_4a, ignored_4b, path, padding as blob,
    }
    HistoryList { ignored, records }
    ProcessList { memory_used, memory_total, ignored, processes }
    Process {
        pid, pid_high, start_time as time, memory_used, memory_size, cpu_time, background,
        cpu_percent, memory_percent, ignored_2a, command, string_3b, user, padding as blob,
    }
    ExitTerminateProcess { flags as hex, pid, value_08 as hex }

    // Accounts.
    AccountLogin { 0 => login }
    AccountClassIndex { 0 => class_index }
    ChangeOwnPassword { 0 => account_key }
    AccountClassInfo {
        privileges, modified as time, ignored_18, flood_protection, speed_limit, ignored_28,
        index => class_index as number, color, ignored_37, name, comments,
        editor => editor_login, padding as blob,
    }
    AccountClassListEntry {
        privileges, modified as time, ignored_18, flood_protection, speed_limit,
        index => class_index as number, color, ignored_2e, ignored_37, name, comments, padding as blob,
    }
    Account {
        privileges, privilege_mask, key, created as time, modified as time,
        last_login as time, ignored_58, class_index as number, color, ignored_7e, login, name, comments,
        editor, padding as blob,
    }
    AccountInfo {
        privileges, privilege_mask, has_password, ignored_21, created as time, modified as time,
        last_login as time, ignored_58, class_index as number, color, ignored_7e, login, name, comments,
        editor, padding as blob,
    }
    AccountListEntry {
        modified as time, last_login as time, ignored_10, overrides as hex, ignored_1c,
        class_index as number, color, ignored_26, login, name, padding as blob,
    }

    // Folder access.
    FolderAccessName { 0 => name }
    GetFolderAccessList { flags, rest as blob }
    FolderAccessItem {
        flags as hex, icon, ignored_08, ignored_10, name, owner, description, padding as blob,
    }
    FolderAccess {
        ignored_00, flags as hex, icon, class_rules as hex_list, owner_rule as hex, ignored_90,
        name, owner, description, ignored_b0, current_name, ignored_b2, padding as blob,
    }

    // Files and transfers.
    FileData { 0 => data as blob }
    FileListEntry {
        size, created as time, modified as time, ignored_18, attributes as hex, ignored_24,
        item_count, access_item, ignored_32, kind_code, name, kind, comments, padding as blob,
    }
    FileInfo {
        capabilities as hex, rights as hex, size, created as time, modified as time, ignored_20,
        attributes as hex, ignored_2c, item_count, ignored_38, name, kind, comments,
        rest as blob,
    }
    CreateFolder { ignored, name, access, owner, path }
    MoveItems { destination, source, names }
    MoveToTrash { folder, names }
    SetFileInfo {
        ignored_00, color, ignored_19, flags as hex, ignored_2c, ignored_30, path, name, kind,
        comments,
    }
    VolumeInfo {
        total, free, modified as time, created as time, item_count, ignored_24, disk_type,
        ignored_27, ignored_2c, icon, ignored_34, flags as hex, flags_mask as hex, ignored_4c,
        ignored_4f, ignored_52, name, format, comments,
    }
    SetVolumeInfo {
        ignored_00, flags as hex, ignored_48, ignored_52, name, new_name, format, comments,
    }
    LaunchFile { ignored, path }
    GenerateCatalog { flags as hex }
    CatalogStatus { flags as hex, items }
    FileSearch { ignored_00, ignored_55, query }
    FileSearchEntry {
        size, created as time, modified as time, ignored_1c, attributes as hex, ignored_24,
        item_count, ignored_30, kind_code, name, kind, comments, path, padding as blob,
    }
    FileStrings { name, kind, comments, fourth }
    DownloadFile { data_offset, rsrc_offset, ignored, options as hex, path }
    DownloadInfo {
        data_size, rsrc_size, ignored_10, created as time, modified as time, ignored_28,
        attributes as hex, ignored_34, strings,
    }
    UploadFile {
        data_size, rsrc_size, ignored_10, options as hex, created as time, modified as time,
        ignored_28, attributes as hex, ignored_34, strings, folder, rest as blob,
    }
    UploadReply { data_offset, rsrc_offset, ignored }
    NotifySpeedLimit { bytes_per_second }

    // Users.
    GetUserInfo { user_id }
    UserInfo {
        user_id, ignored_04, login_time as time, last_active as time, now as time, ignored_20,
        address, nick, info, account_name, login, class_name, ignored_42, ignored_43,
        padding as blob, transfers,
    }
    UserTransfer {
        bytes_done, bytes_total, ignored_10, rate, seconds_left, ignored_1c, ignored_26,
        flags as hex, path, padding as blob,
    }

    // News.
    NewsgroupId { 0 => group_id }
    NewsMessageId { group_id as number, message_id }
    NewsgroupEntry {
        time as time, group_id as number, ignored_0c, message_count, ignored_12, name, description,
        padding as blob,
    }
    NewsgroupInfo {
        group_id as number, ignored_04, time as time, read_classes as hex, post_classes as hex,
        ignored_20, ignored_24, message_count, size_limit_kib, ignored_34, ignored_3e, name,
        description,
    }
    NewsMessage {
        time as time, group_id as number, message_id, ignored_10, ignored_1a, ignored_1f, poster, login,
        subject, body, padding as blob,
    }
    NewsMessages { group_id as number, permissions as hex, ignored, messages }
    PostNewsMessage { group_id as number, ignored_04, ignored_0f, subject, body, rest as blob }
    NewsMessageChange { group_id as number, message_id, message_count }

    // Server settings.
    MainSettings {
        window_bounds, ignored_08, file_transfer_port, alternate_port, history_kinds as hex,
        history_max_file_size, ignored_20, flags as hex, port, ignored_28, server_id,
        total_outgoing_speed_limit, ignored_3c, ignored_54, ignored_56, name, description,
        address, padding as opt_blob,
    }
    TrackerEntry {
        ignored_00, name, comments, address, login, password_key as blob, ignored_19 as blob,
        groups, padding as opt_blob,
    }
    AddressRule {
        expires as time, ignored_08, flags as hex, ignored_12, address, name, comments,
        ignored_1b as blob, padding as opt_blob,
    }

    // Tracker.
    GroupListEntry { servers, ignored_02, name, description, padding as blob }
    GetServerList { ignored_00, ignored_03, group }
    ServerListEntry {
        first_seen as time, ignored_08, flags as hex, users, ignored_12, address, port, name,
        description, extra as blob, padding as blob,
    }
    TrackerStats {
        start_time as time, connections_accepted, datagrams_received, ignored_18, hours,
        connections, servers, ignored_2c,
    }
    GeneralSettings {
        limits, ignored_08, flags as hex, tracker_port, ignored_28, server_id, ignored_38,
        ignored_48, name, description, padding as blob,
    }
    SettingsGroup {
        ignored_00, ignored_0c, ignored_10, ignored_12, ignored_14, name, description, ignored_1a,
        ignored_1b, padding as blob,
    }
    AdminSettings { ignored_00, flags_07 as hex, key, ignored_28, ignored_91, login, padding as blob }
    Registration {
        flags as hex, server_id, server_port, ignored_1c, users, ignored_26, ignored_33, login,
        name, description, ignored_37, groups, ignored_3e, ignored_3f, padding as blob,
    }

    // View display.
    ViewDisplayParams { flags as hex, ignored }
    ViewDisplayUpdate { screen_width, screen_height, left, top, right, bottom, pixels as blob }
    ViewDisplayMouse { modifiers as hex, x, y, wheel, button, kind }
    ViewDisplayKeyboard { modifiers as hex, character as hex, key_code as hex, ignored, kind }

    // GConsole.
    OpenWindow { width, height, color, rest }
    Key { time, modifiers as hex, character as hex, usage as hex, kind, value_0f as hex }
    Mouse { time, value_04 as hex, x, y, button, kind, wheel }
}

impl Fields for Status {
    fn fields(&self, out: &mut Out) {
        match *self {
            Self::Success { value } => {
                out.line("code", "0x0");
                out.field("value", &hex(&value));
            }
            Self::Error {
                code,
                request,
                module,
                line,
                extra,
                ignored,
            } => {
                out.line("code", code);
                out.field("request", &request);
                out.field("module", &hex(&module));
                out.field("line", &line);
                out.field("extra", &hex(&extra));
                out.field("ignored", &hex(&ignored));
            }
            Self::TrackerError { code, request } => {
                out.line("code", code);
                out.field("request", &request);
            }
        }
    }
}

variants!(DrawRecord, |record| format_args!("{} ({})", record.kind(), variant(record)), {
    Create { rect, value_08 as hex, id, flags as hex, value_10 as hex, object_type, value_13 as hex }
    Delete { id }
    Move { id, to }
    Fill { id, value_02, rect, color }
    Gradient { id, value_02, rect, from, to }
    Frame { id, width, rect, color }
    Pixel { id, value_02, at, color }
    Line { id, value_02, width, from, to, color }
    Text { id, value_02, rect, value_0c, text }
    Polygon { id, value_02, color, origin, points }
    FloodFill { id, value_02, at, color }
    Copy { id, value_02, to, from, width, height }
    Other { body as blob }
});

/// The name of a draw record's kind.
const fn variant(record: &DrawRecord) -> &'static str {
    match record {
        DrawRecord::Create { .. } => "create",
        DrawRecord::Delete { .. } => "delete",
        DrawRecord::Move { .. } => "move",
        DrawRecord::Fill { .. } => "fill",
        DrawRecord::Gradient { .. } => "gradient",
        DrawRecord::Frame { .. } => "frame",
        DrawRecord::Pixel { .. } => "pixel",
        DrawRecord::Line { .. } => "line",
        DrawRecord::Text { .. } => "text",
        DrawRecord::Polygon { .. } => "polygon",
        DrawRecord::FloodFill { .. } => "flood fill",
        DrawRecord::Copy { .. } => "copy",
        _ => "other",
    }
}

/// Each record, then the padding after it.
impl Fields for Draw {
    fn fields(&self, out: &mut Out) {
        for (i, record) in self.records.iter().enumerate() {
            out.nested(&format!("[{i}]"), |out| {
                record.fields(out);
                let padding = self.padding.get(i).map_or(&[][..], Vec::as_slice);
                out.field("padding", &blob(padding));
            });
        }
    }
}

/// The header, then each section in table order.
impl Fields for ServerSettings {
    fn fields(&self, out: &mut Out) {
        out.field("version", &self.version);
        out.field("ignored", &self.ignored);
        match self.sections() {
            Ok(table) => {
                let entries: Vec<String> = table
                    .iter()
                    .map(|s| format!("{:#x}+{}", s.offset, s.len))
                    .collect();
                out.line("sections", format_args!("[{}]", entries.join(", ")));
            }
            Err(err) => out.error(err),
        }
        out.field("section_versions", &self.section_versions);
        let count = u8::try_from(self.trackers.len()).unwrap_or(u8::MAX);
        out.field(
            "tracker_count",
            &self.layout.tracker_count_raw.unwrap_or(count),
        );
        out.field("main", &self.main);
        out.field("trackers", &self.trackers);
        out.field("allow_deny", &self.allow_deny);
        out.field("greeting", &self.greeting);
        out.field("icon", &opt_blob(&self.icon));
        out.field("chats", &self.chats);
        for i in ServerSettings::OTHER {
            if let Some(bytes) = self.other.get(i).filter(|b| !b.is_empty()) {
                out.field(&format!("section {i}"), &blob(bytes));
            }
        }
        if !self.trailing.is_empty() {
            out.field("trailing", &blob(&self.trailing));
        }
    }
}

/// The header, then each section in the order the programs lay them out.
impl Fields for TrackerSettings {
    fn fields(&self, out: &mut Out) {
        out.field("version", &self.version);
        out.field("ignored", &self.ignored);
        out.field("present", &self.present);
        for i in [0, 1, 2, 3, 5, 4, 6, 7, 8, 9, 10, 11] {
            let Some(Some(bytes)) = self.sections.get(i) else {
                continue;
            };
            let name = match i {
                TrackerSettings::GENERAL => "general",
                TrackerSettings::GROUPS => "groups",
                TrackerSettings::GREETING => "greeting",
                TrackerSettings::ADMIN => "admin",
                _ => "",
            };
            let label = if name.is_empty() {
                format!("section {i}")
            } else {
                format!("section {i} {name}")
            };
            let typed = match i {
                TrackerSettings::GENERAL => self.general().map(|s| s.map(|s| s.fields_text(out))),
                TrackerSettings::GROUPS => self.groups().map(|s| s.map(|s| s.fields_text(out))),
                TrackerSettings::GREETING => self.greeting().map(|s| s.map(|s| s.fields_text(out))),
                TrackerSettings::ADMIN => self.admin().map(|s| s.map(|s| s.fields_text(out))),
                _ => Ok(None),
            };
            match typed {
                Ok(Some(text)) => out.nested(&label, |out| out.text.push_str(&text)),
                Ok(None) => out.field(&label, &blob(bytes)),
                Err(err) => {
                    out.error(format_args!("{label}: {err}"));
                    out.field(&label, &blob(bytes));
                }
            }
        }
    }
}

/// Fields printed apart, at the depth under the current line.
trait FieldsText {
    fn fields_text(&self, out: &Out) -> String;
}

impl<T: Fields> FieldsText for T {
    fn fields_text(&self, out: &Out) -> String {
        let mut inner = Out::new(&format!("{}  ", out.indent));
        self.fields(&mut inner);
        inner.finish()
    }
}

impl<T: Fields> Fields for Vec<T> {
    fn fields(&self, out: &mut Out) {
        out.records(self);
    }
}
