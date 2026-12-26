# Administration messages

For hex and field notation, see [Conventions](../README.md#conventions).

Message types [150 to 183](#m150) cover disconnects, user information,
broadcasts, server settings, shutdown, upgrades, and the server history. Types
[184 to 191](#m184) are the kinds of history record.

## <a id="m150"></a>150 Disconnect User
Initiator: Client. Privilege: Disconnect Users (41), and Ban Users (43) to ban.
<!-- [S `FUN_0804c42c`; O `captures/linux-chat-admin.pcapng` frames 159, 161]
-->

The server tells the target:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    participant O as Client
    C->>S: 150 Disconnect User
    S-->>O: 151 Disconnect Message
```

Struct `DisconnectUser` (dynamic):<a id="sDisconnectUser"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `user_id` | The user to disconnect. |
| 0x04 | 4 | `u8[4]` | `ignored_04` | 0 as sent. |
| 0x08 | 4 | `u32` | `ban_seconds` | At most 0x80000. 0 means no ban. |
| 0x0c | 5 | `u8[5]` | `ignored_0c` | 0 as sent. |
| 0x11 | 1 | `u8` | `options` | Bit 0: disconnect without a notice. |
| 0x12 | 2 | `u8[2]` | `ignored_12` | 0 as sent. |
| 0x14 | 1 | `u8` | `message_len` |  |
| 0x15 | 3 | `u8[3]` | `ignored_15` | 0 as sent. |
| 0x18 | `message_len` | `str` | `message` |  |

Client 1.620 writes 0 in the `ignored` bytes, and the server reads only
`user_id`, `ban_seconds`, bit 0 of `options`, and the message.
<!-- [S client `FUN_0804d2a0`, server `FUN_0804c42c`] -->

If the user does not exist, the reply is [1 Status](status.md#m1) 0x1000c. If
the target has Cannot Be Disconnected (42), the requester must have Override (0)
or the same login, else the reply is 0x10014. The server compares the two logins
byte for byte. <!-- [S `FUN_0804c42c`, `FUN_080857c0`, `FUN_0807a558`] -->

A ban needs Ban Users (43), else the reply is 0x10014. The server cuts
`ban_seconds` to 0x80000 and adds a deny rule to the end of the
[`AddressRule`](#sAddressRule) list of the settings: <!-- [S `FUN_0804c42c`,
`FUN_08061274`] -->

- `expires` is now plus `ban_seconds` × 1000.
- `address` is the target's address up to the first `:`, so only the IP.
- `name` is the target's nick.
- `comments` is a line feed, then `Banned by`, the requester's nick, and the
  requester's login in parentheses, with a full stop: `\nBanned by Boss
  (admin).`

Unless bit 0 of `options` is set or the target has not logged in, the target
receives [151 Disconnect Message](#m151) with the requester's user ID and nick,
the message, and flag 2 for a ban. The server then closes the target's
connection when its messages are sent. Otherwise it closes the connection at
once. <!-- [S `FUN_0804c42c`] -->

The reply is a [1 Status](status.md#m1) success with value 0x96, except when
the requester disconnects itself: then there is no reply. The history record is
[150 Disconnect User](#m150), with the target's nick as its detail. <!-- [S
`FUN_0804c42c`] -->

In `captures/linux-chat-admin.pcapng`, the GUI (user 2) disconnected itself with
the message `test` and no ban. The [150 Disconnect User](#m150) at frame 159 is
28 bytes. <!-- [O] --> `kdx_proto::msg::admin::DisconnectUser` re-encodes it
byte for byte. No capture has a ban yet.

## <a id="m151"></a>151 Disconnect Message
Initiator: Server.

The server sends this to the target of [150 Disconnect User](#m150), and
broadcasts it for [174 Shutdown Server](#m174) and [175 Upgrade Server
Software](#m175):

Struct `DisconnectMessage` (dynamic):<a id="sDisconnectMessage"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `user_id` | The user who sent the request. |
| 0x04 | 8 | `u8[8]` | `ignored` | 0 as sent. |
| 0x0c | 2 | `u16` | `flags` | 2: banned. 4: the server is shutting down or upgrading. |
| 0x0e | 4 | `u8[4]` | `ignored_0e` | 0 as sent. |
| 0x12 | 1 | `u8` | `message_len` |  |
| 0x13 | 1 | `u8` | `name_len` |  |
| 0x14 | `message_len` | `str` | `message` |  |
|  | `name_len` | `str` | `name` | The sender's nick. |

`user_id` and `name` are those of the user who sent [150 Disconnect
User](#m150), [174 Shutdown Server](#m174), or [175 Upgrade Server
Software](#m175). The server sets flag 2 for a ban and flag 4 for a shutdown or
an upgrade, and no other flags. <!-- [S `FUN_0804c42c`, `FUN_08061598`,
`FUN_0806172c`] --> Client 1.620 reads only flags 2 and 4, the message, and the
name. It shows "(no message)" for an empty message.
<!-- [S client `FUN_08052e60`] -->

The strings follow in the order that the table shows. <!-- [S `FUN_0804c42c`, `FUN_08061598`, `FUN_0806172c`] -->

In the same capture, the [151 Disconnect Message](#m151) at frame 161 has user
ID 2, flags 0, and the name `kdx-lab-linux`. <!-- [O] --> The sender was also
the target there. `kdx_proto::msg::admin::DisconnectMessage` re-encodes it byte
for byte.

## <a id="m152"></a>152 Get User Info
Initiator: Client. Privilege: Get User Info (40). <!-- [S `FUN_0804c8a8`; O] -->

The reply is [153 User Info](#m153):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 152 Get User Info
    S->>C: 153 User Info
```

Struct `GetUserInfo` (4 bytes):<a id="sGetUserInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `user_id` |  |

If the user does not exist, the server replies with [1 Status](status.md#m1)
0x1000c. <!-- [O] --> `kdx_proto::msg::user_info::GetUserInfo` encodes the
request. The history record is 0x98, with the target's nick as its detail.
<!-- [S `FUN_0804c8a8`] -->

## <a id="m153"></a>153 User Info
Initiator: Server. <!-- [S `FUN_0804c8a8`; O] -->

This is the reply to [152 Get User Info](#m152). It is 120 bytes when the
prober asks about itself. <!-- [O] --> Each string is cut to 0xff bytes. <!-- [S
`FUN_0804c8a8`] -->

Struct `UserInfo` (dynamic):<a id="sUserInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `user_id` |  |
| 0x04 | 4 | `u8[4]` | `ignored_04` | 0 as sent. |
| 0x08 | 8 | `u64` | `login_time` |  |
| 0x10 | 8 | `u64` | `last_active` | As in [`MonitoredConnection`](monitoring.md#sMonitoredConnection). |
| 0x18 | 8 | `u64` | `now` | The server's current time. |
| 0x20 | 27 | `u8[27]` | `ignored_20` | 0 as sent. |
| 0x3b | 1 | `u8` | `address_len` |  |
| 0x3c | 1 | `u8` | `transfers_count` |  |
| 0x3d | 1 | `u8` | `nick_len` |  |
| 0x3e | 1 | `u8` | `info_len` |  |
| 0x3f | 1 | `u8` | `account_name_len` |  |
| 0x40 | 1 | `u8` | `login_len` |  |
| 0x41 | 1 | `u8` | `class_name_len` |  |
| 0x42 | 1 | `u8` | `ignored_42_len` | 0 as sent. |
| 0x43 | 1 | `u8` | `ignored_43_len` | 0 as sent. |
| 0x44 | `address_len` | `str` | `address` |  |
|  | `nick_len` | `str` | `nick` |  |
|  | `info_len` | `str` | `info` | The info text of [100 Set Identity](session.md#m100). |
|  | `account_name_len` | `str` | `account_name` | `Administrator` in the captures. <!-- [O] --> |
|  | `login_len` | `str` | `login` |  |
|  | `class_name_len` | `str` | `class_name` | `Administrator` in the captures. <!-- [O] --> |
|  | `ignored_42_len` | `str` | `ignored_42` |  |
|  | `ignored_43_len` | `str` | `ignored_43` |  |
|  | pad4 | `u8[]` | `padding` | Zeros. |
|  | rest | [`UserTransfer`](#sUserTransfer)`[]` | `transfers` | `transfers_count` records. |

The strings follow in the order of their lengths. <!-- [S `FUN_0804c8a8`] -->
The server takes the string at 0x3e from the same field as the user record's
info text. <!-- [S `FUN_0804c8a8`, `FUN_0804af04`] -->

The server zeroes the first 0x44 bytes, writes the fields and the strings, and
pads them with zeros. <!-- [S `FUN_0804c8a8`] --> `account_name` is the name of
the account whose login the user gave, and `class_name` is the name of that
account's class. Each is `?` if there is none. Before the login ends, the
login and both names are `(not logged in)`. <!-- [S `FUN_0804c8a8`] --> Both are `Administrator` in the two
[153 User Info](#m153) messages on record (`captures/linux-chat-admin.pcapng`
frame 124, `captures/probe.pcapng` frame 230), since the `admin` account and
its class have the same name there. <!-- [O] -->

Client 1.620 counts the lengths at 0x42 and 0x43 in the size of the header and
strings, but shows only the address, account name, login, class name, and
times. It skips the nick and the info text, and its window title probably takes
the nick from its own user list. It does not read 0x04 to 0x07 or 0x20 to 0x3a.
It shows 0x10 as a time and `(now − last_active) / 1000` as the idle time, or
`-` if `last_active` is 0.
<!-- [S client `FUN_08052fd4`] -->

A record for each transfer connection of the user follows the padding, in the
order of [143 Connection Monitor Info](monitoring.md#m143), except one that
serves [900 Open View Display](view-display.md#m900). So a connection whose
request is [412 Download File](files.md#m412) or
[415 Upload File](files.md#m415) has a record, and so does one with no
request, whether its transfer ended or it never ran one. `transfers_count` gives
their number. The server then writes a history record of kind
[152 Get User Info](#m152) with the target's nick as its detail.
<!-- [S `FUN_0804c8a8`] -->

Struct `UserTransfer` (dynamic):<a id="sUserTransfer"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `bytes_done` | As in [`MonitoredConnection`](monitoring.md#sMonitoredConnection). |
| 0x08 | 8 | `u64` | `bytes_total` | As in [`MonitoredConnection`](monitoring.md#sMonitoredConnection). |
| 0x10 | 4 | `u8[4]` | `ignored_10` | 0 as sent. |
| 0x14 | 4 | `u32` | `rate` | Bytes per second, as in [`MonitoredConnection`](monitoring.md#sMonitoredConnection). |
| 0x18 | 4 | `u32` | `seconds_left` | As in [`MonitoredConnection`](monitoring.md#sMonitoredConnection). The client shows none for 0xffffffff. |
| 0x1c | 8 | `u8[8]` | `ignored_1c` | 0 as sent. |
| 0x24 | 2 | `u16` | `path_len` |  |
| 0x26 | 1 | `u8` | `ignored_26` | 0 as sent. |
| 0x27 | 1 | `u8` | `flags` | Bit 0: upload. Bit 2: ended with data still queued. |
| 0x28 | `path_len` | [`FilePath`](../encodings.md#sFilePath) | `path` | The transferred file. The root when no transfer runs. |
|  | pad4 | `u8[]` | `padding` | Uninitialized. |

The server zeroes the first 0x28 bytes of each transfer record but not its
padding. <!-- [S `FUN_0804c8a8`] --> For a transfer with an empty path, Client
1.620 shows one of two texts, by bit 2 of `flags`, and bit 0 picks the icon of
each row. <!-- [S client `FUN_08052fd4`, `FUN_08050724`] --> The server never
sets both bits. <!-- [S `FUN_0804c8a8`] --> The counts and the path are those of
the connection's record in [143 Connection Monitor Info](monitoring.md#m143). So
the counts stay after a transfer ends, and the path is then the root. <!-- [S `FUN_0804c8a8`, `FUN_0804b9b0`] -->

No capture has a transfer record in [153 User Info](#m153).
`kdx_proto::msg::UserInfo` decodes the records into `transfers`, keeps the
padding of each one, and re-encodes the two replies on record byte for byte.

## <a id="m154"></a>154 Send Broadcast Message
Initiator: Client. Privilege: Broadcast (33).
<!-- [S `FUN_0804d1a8`;
O `captures/linux-chat-admin.pcapng` frames 129, 130, 132] -->

Everyone receives the broadcast, the sender too:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    participant O as Client
    C->>S: 154 Send Broadcast Message
    S-->>C: 155 Rcv Broadcast Message
    S-->>O: 155 Rcv Broadcast Message
```

Struct `SendBroadcast` (dynamic):<a id="sSendBroadcast"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 2 | `u8[2]` | `ignored_00` | 0 as sent. |
| 0x02 | 2 | `u16` | `relayed` | 0 as sent. Copied to [155 Rcv Broadcast Message](#m155). |
| 0x04 | rest | `str` | `text` | At least 1 byte. The server keeps at most 0x800. |

Client 1.620 writes 0 in the first 4 bytes and at most 0x1000 bytes of text.
<!-- [S client `FUN_0804d56c`] --> The server needs at least 5 bytes, or it
replies 0x10002. It does not read bytes 0x00 and 0x01, and copies `relayed` as
it is. Everyone receives [155 Rcv Broadcast Message](#m155), and the server
writes a history record of kind [154 Send Broadcast Message](#m154) without the
text. There is no reply. <!-- [S `FUN_0804d1a8`] --> The GUI (user 2) sent `00 00 00 00` and
`test broadcast` (frame 129). <!-- [O] --> `kdx_proto::msg::admin::SendBroadcast`
re-encodes it.

## <a id="m155"></a>155 Rcv Broadcast Message
Initiator: Server. Part of the [flood ban sequence](../sequences.md#flood-ban).

The server sends this to everyone for a [154 Send Broadcast Message](#m154):

Struct `RcvBroadcast` (dynamic):<a id="sRcvBroadcast"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `user_id` | 0 for the server's own notices. |
| 0x04 | 10 | `u8[10]` | `ignored` | 0 as sent. |
| 0x0e | 2 | `u16` | `relayed` | Copied from the request. |
| 0x10 | rest | `str` | `text` |  |

The server writes 0 at 0x04 to 0x0d. <!-- [S `FUN_0804d1a8`] --> Client 1.620
reads only `user_id` and the text, and drops a payload of less than 0x11 bytes.
<!-- [S client `FUN_0807e084`] -->

For the [154 Send Broadcast Message](#m154) at frame 129, the peer (frame 130)
and the sender (frame 132) both got user ID 2, 12 zero bytes, and the text. <!--
[O] --> `kdx_proto::msg::admin::RcvBroadcast` re-encodes them.

## <a id="m170"></a>170 Get Server Settings
Initiator: Client. Privilege: Modify Server Settings (61).
<!-- [S `FUN_0805f598`; O `captures/linux-server-settings.pcapng` frames 35,
36] -->

No payload.

The reply is [171 Server Settings Info](#m171). Before it builds the reply, the
server drops each rule whose `expires` is not 0 and has passed. The history
record is 0xaa. <!-- [S `FUN_0805f598`] -->

## <a id="m171"></a>171 Server Settings Info
Initiator: Server. It is 216 or 764 bytes in the captures. <!-- [S `FUN_0805f598`; O] -->

This is the reply to [170 Get Server Settings](#m170). It holds the server's
settings file, which starts with the protocol `%KDX`, the sub-protocol `SSTG`,
and a version. A table of section offsets follows, and then the sections. The
server compares the protocol and the sub-protocol as two separate words. <!-- [S
`FUN_08060268`] -->

This is the layout in `captures/linux-server-settings.pcapng` frames 36, 40, 56,
221, and 225: <!-- [O] -->

Struct `ServerSettings` (dynamic):<a id="sServerSettings"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `char[4]` | `protocol` | not stored. `"%KDX"` (0x254b4458). <!-- [S `FUN_08060268`] --> |
| 0x04 | 4 | `char[4]` | `sub_protocol` | not stored. `"SSTG"` (0x53535447). <!-- [S `FUN_08060268`] --> |
| 0x08 | 2 | `u16` | `version` | 1. A reader drops a blob with another value. <!-- [S `FUN_08060268`, client `FUN_0808bf08`] --> |
| 0x0a | 2 | `u8[2]` | `ignored` | Unused. 0 from the server and the client. <!-- [S `FUN_0805f754`, client `FUN_0808c878`] --> |
| 0x0c | 88 | [`SettingsSection`](#sSettingsSection)`[11]` | `sections` | not stored. An offset and a length for each section. Derived from Rust `layout` and Rust `placeholders`. <!-- [S `FUN_08060268`, `FUN_0805f754`] --> |
| 0x64 | 11 | `u8[11]` | `section_versions` | One format byte for each section; see below. |
| 0x6f | 1 | `u8` | `tracker_count` | The number of records in section 1. See below. |
| 0x70 | rest | `u8[]` | `main` | Section 0, then Rust `trackers`, Rust `allow_deny`, Rust `greeting`, Rust `icon`, Rust `chats`, Rust `other`, Rust `trailing`. |

Each byte of `section_versions` belongs to the section with the same index, so
byte 0x64 is section 0 and byte 0x6b is section 7. A reader skips a section
whose byte is not 1, or 2 for section 7. <!-- [S `FUN_08060268`, client
`FUN_0808bf08`] --> When the server skips the greeting section this way, it
removes its greeting. <!-- [S `FUN_08060268`] --> The server writes 1 for
sections 0 to 3 and 5, and 2 for section 7: `01 01 01 01 00 01 00 02 00 00 00`.
<!-- [S `FUN_0805f754`; O] -->
Client 1.620 beta 5 writes 1 for sections 0 to 3, and 1 for section 5 only when
it sends an icon. <!-- [S client `FUN_0808c878`] --> So in a
[172 Set Server Settings](#m172), byte 0x6b is 0, and so is byte 0x69 if the
icon is absent. <!-- [O] --> No build writes or reads the bytes of sections 4,
6, and 8 to 10. <!-- [S `FUN_0805f754`, `FUN_08060268`, client `FUN_0808bf08`,
client `FUN_0808c878`] -->

The bytes from 0x70 on hold section 0 and then the other sections. Rust
`main` keeps section 0, and the Rust fields that the row names keep the others.

The `sections` table is not stored. On encode it comes from the sections,
Rust `layout`, and Rust `placeholders`. An empty section gets an offset where
Rust `placeholders` says so, and else 0 and 0.

The server writes `tracker_count` as the number of records in section 1.
<!-- [S `FUN_0805f754`] --> On read, the server reads that many records.
<!-- [S `FUN_08060268`] --> The codec decodes the records the section holds, and
keeps a count that differs in Rust `layout.tracker_count_raw`. <!-- [I] -->
`tracker_count` is 0 in the [171 Server Settings Info](#m171) at frame 18 of
`captures/linux-tracker.pcapng`, which has no tracker. It is 1 in the
[172 Set Server Settings](#m172) messages at frames 20 and 252 and the
[171 Server Settings Info](#m171) at frame 209, which each hold one tracker
record. <!-- [O `captures/linux-tracker.pcapng` frames 18, 20, 209, 252] -->

The server reads each section at its table offset and length, in any order.
<!-- [S `FUN_08060268`] --> When it builds the blob, it puts the sections in
table order and pads the main, tracker, allow/deny and greeting sections with
zeros to a multiple of 4, but not the icon: a blob whose icon length is not a
multiple of 4 ends unpadded. <!-- [S `FUN_0805f754`] --> Rust `layout` keeps
the order and the bytes between the sections of a blob laid out otherwise, so
it encodes back byte for byte. Bytes after the last section and its padding are
Rust `trailing`; they were never seen non-empty. A section's length comes from
the table, so its last record may end without its padding; the record keeps
the bytes it has. <!-- [I] -->

| Index | Rust field | Contents |
|---|---|---|
| 0 | `main` | A [`MainSettings`](#sMainSettings). |
| 1 | `trackers` | [`TrackerEntry`](#sTrackerEntry) records back to back. |
| 2 | `allow_deny` | [`AddressRule`](#sAddressRule) records back to back. |
| 3 | `greeting` | The layout of [107 Server Greeting](session.md#m107). |
| 5 | `icon` | The bytes of [106 Server Icon](session.md#m106). |
| 7 | `chats` | [`ChatRecord`](../encodings.md#sChatRecord) records, each padded to 4. Only in the settings file; see below. |
| 4, 6, 8 to 10 | `other` | Unused: no build writes or reads them. |

Section 7 holds the chats that the server keeps when it restarts: each chat
whose flags bit 0 (private) is clear, as a chat record padded with zeros to a
multiple of 4. <!-- [S `FUN_0805a2f0`, `FUN_0805a340`] --> The server writes
the section only to its settings file, `KDXServer.stg`, and reads it from there
only when byte 0x6b is 2. <!-- [S `FUN_0805f638`, `FUN_08060d9c`,
`FUN_0805a4d4`] --> In a [171 Server Settings Info](#m171) the section is empty,
at the offset of the end of the blob, and the server ignores it in a
[172 Set Server Settings](#m172). <!-- [S `FUN_0805f754`, `FUN_08060268`; O] -->

Struct `SettingsSection` (8 bytes):<a id="sSettingsSection"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `offset` | From the start of the blob. |
| 0x04 | 4 | `u32` | `len` | 0 for an empty or absent section. |

A reader limits each offset and length to the length of the blob, and skips
a section that does not fit in it. <!-- [S `FUN_08060268`, client
`FUN_0808bf08`] -->

The main section is entry 0. It starts at 0x70 and is 0x68 bytes in the
captures. Its offsets below are from its own start; add 0x70 to get the offset
in the blob. Server 1.620 and Client 1.620 beta 5 both read and write each
named field, except where the text after the table says otherwise. Neither
reads the `ignored` fields, and both write 0 there. <!-- [S `FUN_08060268`,
`FUN_0805f754`, client `FUN_0808bf08`, client `FUN_0808c878`] -->

Struct `MainSettings` (dynamic):<a id="sMainSettings"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `i16[4]` | `window_bounds` | Only in the settings file; 0 on the wire. See below. |
| 0x08 | 8 | `u8[8]` | `ignored_08` | Unused. |
| 0x10 | 4 | `u32` | `file_transfer_port` | 0 when off. |
| 0x14 | 4 | `u32` | `alternate_port` | 0 when off. |
| 0x18 | 4 | `u32` | `history_kinds` | Server History, "Record Server History to File"; one bit for each kind, see below. |
| 0x1c | 4 | `u32` | `history_max_file_size` | "Start new file when size exceeds", in bytes; 0x100000 by default. |
| 0x20 | 3 | `u8[3]` | `ignored_20` | Unused. The high bytes of a `u32` whose low byte is `flags`. |
| 0x23 | 1 | `u8` | `flags` | Bit 0: register with trackers. Bit 1: the greeting is on. 0x93 in the blob. 0x02 or 0x03 in a capture; see below. |
| 0x24 | 4 | `u32` | `port` | 10700 by default. 0x94 in the blob, `00 00 29 cc` in every [171 Server Settings Info](#m171) and [172 Set Server Settings](#m172) captured. <!-- [O] --> |
| 0x28 | 4 | `u8[4]` | `ignored_28` | Unused. |
| 0x2c | 12 | `u8[12]` | `server_id` | Only in the settings file; 0 on the wire. See below. |
| 0x38 | 4 | `u32` | `total_outgoing_speed_limit` | Bytes per second. 0x5000, or 0 when off. 0xa8 in the blob. |
| 0x3c | 22 | `u8[22]` | `ignored_3c` | Unused. |
| 0x52 | 1 | `u8` | `name_len` | 0xc2 in the blob. 0x0a in the [172 Set Server Settings](#m172) that sets the name `Lab Server`; see below. |
| 0x53 | 1 | `u8` | `description_len` |  |
| 0x54 | 1 | `u8` | `ignored_54` | Unused. The server neither reads nor writes it. |
| 0x55 | 1 | `u8` | `address_len` |  |
| 0x56 | 6 | `u8[6]` | `ignored_56` | Unused. |
| 0x5c | `name_len` | `str` | `name` | 0xcc in the blob. At most 0x3f bytes. |
|  | `description_len` | `str` | `description` | At most 0xff bytes. |
|  | `address_len` | `str` | `address` | At most 0x7f bytes. |
|  | pad4 | `u8[]` | `padding` | Zeros; kept when they are not or when the section ends first. |

The strings follow in the order that the table shows. <!-- [S `FUN_08060268`] -->

The server reads the main section only if it is at least 0x5c bytes long and
holds its three strings. It cuts the strings to the lengths in the table. <!--
[S `FUN_08060268`] -->

The ports are `u32` values. <!-- [S `FUN_08060268`, `FUN_0805f754`, client
`FUN_0808bf08`] --> The server takes a `port` of 0, or of 0xffff and more, as
10700, and a File Transfer or alternate port of 0xffff and more as 0, which is
off. When a [172 Set Server Settings](#m172) changes a port, the server opens
its listener again and logs the change, as in "Alternate port number change
to". <!-- [S `FUN_08060268`, `FUN_0805f34c`] --> The server keeps `port` at
settings +0x258, `alternate_port` at +0x25c, and `file_transfer_port` at
settings +0x260. The client shows a File Transfer or alternate port only when
it is not 0. <!-- [S client `FUN_0808bf08`] -->

The server reads only byte 0x23 of the flags word. Bit 0 is Register with
Trackers, at settings +0x27c, and bit 1 turns the greeting on, at settings
+0x27d. <!-- [S `FUN_08060268`] --> The server sends
[107 Server Greeting](session.md#m107) at login only when bit 1 is set, it has
a greeting, and the account does not have Don't Show Greeting. <!-- [S
`FUN_0804b114`] --> It clears
bit 0 when the name is empty, or when section 1 has no tracker with an
address. <!-- [S `FUN_08060268`] -->

`flags` is 0 in the first [171 Server Settings Info](#m171) of a new server, so
the greeting is off. <!-- [O `captures/linux-server-settings.pcapng` frame 36]
--> It is 0x02 in the [171 Server Settings Info](#m171) at frame 18 of
`captures/linux-tracker.pcapng`, and 0x03 in the
[172 Set Server Settings](#m172) at frame 20, which adds the tracker. <!-- [O
`captures/linux-tracker.pcapng` frames 18, 20] --> In the same capture,
`history_max_file_size` is 0x8c in the blob and 0x00100000 in every
[171 Server Settings Info](#m171) and [172 Set Server Settings](#m172).
<!-- [O `captures/linux-tracker.pcapng` frames 18, 20, 209, 252] -->

The bits of `history_kinds` are: bit 0 login, 1 disconnected, 2 download,
3 upload, 4 delete, 5 file list, 6 other file, 7 modify account, 8 other
account, 9 server settings, 10 other. The client has one check box for each of
the 11 bits. <!-- [S client `FUN_0808bf08`, client `FUN_0808c878`] --> The
server reads a `history_max_file_size` of 0 as 0x100000, and clamps any other
value to the range 0x4000 to 0x40000000. <!-- [S `FUN_08060268`] -->

The client edits `total_outgoing_speed_limit` and `history_max_file_size` in
units of 1024 bytes: it shows each value shifted right by 10 and sends the
number typed times 1024. It sends 0 for a speed limit whose check box is off.
<!-- [S client `FUN_0808bf08`, client `FUN_0808c878`] --> Before it sends the
address, the client adds `:` and the port if the address has no `:` and the
port is not 10700. <!-- [S client `FUN_0808c878`] -->

The [172 Set Server Settings](#m172) that sets the 10-byte name `Lab Server` has
`name_len` 0x0a. The server answers it with
[173 Set Server Settings Done](#m173), and the next login's
[105 Server Info](session.md#m105) reads that name back in full.
<!-- [O `captures/linux-server-settings.pcapng` frames 40, 41, 80] -->

The server reads `window_bounds` and `server_id` only from its settings file,
and writes them only to that file. It leaves them 0 in a
[171 Server Settings Info](#m171), and ignores them in a
[172 Set Server Settings](#m172). The client does not write them. <!-- [S
`FUN_0805f754`, `FUN_08060268`, client `FUN_0808c878`; O] --> `server_id` is the
`server_id` that the server sends in each tracker registration
([`Registration`](../udp.md#sRegistration)), three random words made on the
first run. <!-- [S `FUN_080535b4`, `FUN_08060e4c`] --> Server 1.620 for Linux
does nothing else with `window_bounds`. Server 1.600 for Windows reads and
writes it in the same place, and at start-up gives its window these bounds when
the value at 0x00 is less than the one at 0x04 and the value at 0x02 is less
than the one at 0x06. <!-- [S server `FUN_00413d00`, server `FUN_00412f60`,
server `FUN_00409390`] --> So the four values are probably top, left, bottom,
and right. <!-- [I] -->

The layouts of the tracker and allow/deny records are from the server's parser
and builder, and the client's. <!-- [S `FUN_08061c10`, `FUN_08060268`,
`FUN_0805f754`, client `FUN_0808ac18`, client `FUN_0808ae34`, client
`FUN_0808bf08`, client `FUN_0808c878`] --> `captures/linux-tracker.pcapng` has
a tracker record from both sides: in the [172 Set Server Settings](#m172)
messages that Client 1.620 sent at frames 20 and 252, and in the server's own
[171 Server Settings Info](#m171) at frame 209. The rows that cite it show what
it holds, and the other strings are empty there. <!-- [O
`captures/linux-tracker.pcapng` frames 20, 209, 252] --> No capture has an
allow/deny record.

Struct `TrackerEntry` (dynamic):<a id="sTrackerEntry"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 20 | `u8[20]` | `ignored_00` | Unused; see below. 0 in frames 20, 209 and 252. <!-- [O] --> |
| 0x14 | 1 | `u8` | `name_len` |  |
| 0x15 | 1 | `u8` | `comments_len` |  |
| 0x16 | 1 | `u8` | `address_len` |  |
| 0x17 | 1 | `u8` | `login_len` |  |
| 0x18 | 1 | `u8` | `password_key_len` | 32, or the client ignores the key. |
| 0x19 | 1 | `u8` | `ignored_19_len` |  |
| 0x1a | 6 | `u8[6]` | `groups_len` |  |
| 0x20 | `name_len` | `str` | `name` | `lab` in frames 20, 209 and 252. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252] --> |
|  | `comments_len` | `str` | `comments` | `comments` in frames 20, 209 and 252. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252] --> |
|  | `address_len` | `str` | `address` | `127.0.0.1` in frames 20, 209 and 252. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252] --> |
|  | `login_len` | `str` | `login` | `trk-login` in frames 20, 209 and 252. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252] --> |
|  | `password_key_len` | `u8[]` | `password_key` | The account key of the tracker password. |
|  | `ignored_19_len` | `str` | `ignored_19` | Unused. |
|  | `groups_len` | `str[6]` | `groups` | One line of the Groups field each: `Lab, Lab2` in frames 20 and 209, `Lab` in 252. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252] --> |
|  | pad4 | `u8[]` | `padding` | Zeros; kept when they are not or when the section ends first. |

The strings follow in the order that the table shows. <!-- [S `FUN_08061c10`] -->

These are the strings of the Edit Tracker dialog: Name, Comments, Address,
Login, Password, and Groups. <!-- [S client `FUN_0808b290`, client
`FUN_0808b4d4`] --> The client writes one group for each line of its Groups
field, and joins the groups with line feeds (0x0a) when it reads them back.
<!-- [S client `FUN_0808ae34`, client `FUN_0808ac18`] --> `Lab, Lab2` is one
line, so it is one group. <!-- [O] --> If `name` is empty, the client shows the
address as the name. <!-- [S client `FUN_0808ac18`] --> The server sends the
`login` and the `groups` in each registration, to the tracker at `address`;
see [Registration](../udp.md#sRegistration). <!-- [S `FUN_08060e4c`] -->

Client 1.620 beta 5 reads `password_key` only when it is 32 bytes, and else
uses the key of the empty password. It keeps the key that it makes from the
Password field, but does not write it, so its
[172 Set Server Settings](#m172) messages leave the key empty. <!-- [S client
`FUN_0808ac18`, client `FUN_0808ae34`, client `FUN_0808b4d4`] --> The server
keeps the key as it is, and does nothing else with it. No build reads
`ignored_19`, and the client writes it empty. <!-- [S `FUN_08061c10`,
`FUN_08060e4c`, client `FUN_0808ac18`, client `FUN_0808ae34`] -->

No build reads `ignored_00`. The client writes it as zeros. The server writes
0x00 to 0x07 as zeros, and keeps 0x08 to 0x13 from the record it read and writes
them back. <!-- [S client `FUN_0808ae34`, `FUN_08061c10`, `FUN_0805f754`] -->

Struct `AddressRule` (dynamic):<a id="sAddressRule"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `expires` | Milliseconds since 1900; 0 for never. |
| 0x08 | 8 | `u8[8]` | `ignored_08` | Unused. 0 as sent. |
| 0x10 | 2 | `u16` | `flags` | Bit 0: allow. Clear: deny. The server keeps the other bits as they are. <!-- [S `FUN_08061398`] --> |
| 0x12 | 6 | `u8[6]` | `ignored_12` | Unused. The server sends 0. |
| 0x18 | 1 | `u8` | `address_len` |  |
| 0x19 | 1 | `u8` | `name_len` |  |
| 0x1a | 1 | `u8` | `comments_len` |  |
| 0x1b | 1 | `u8` | `ignored_1b_len` | The parser counts it in the record length; both builders write 0. |
| 0x1c | `address_len` | `str` | `address` | The client keeps at most 0x7f bytes. |
|  | `name_len` | `str` | `name` | The client keeps at most 0x3f bytes. |
|  | `comments_len` | `str` | `comments` | The client keeps at most 0xff bytes. |
|  | `ignored_1b_len` | `str` | `ignored_1b` | Unused. |
|  | pad4 | `u8[]` | `padding` | Zeros; kept when they are not or when the section ends first. |

The strings follow in the order that the table shows. <!-- [S `FUN_08060268`] -->

When a client connects, the server takes the first rule that has not expired
and whose `address` matches the client's address. It refuses the connection if
the rule's `flags` bit 0 is clear, and logs "Rejected connection from banned".
It never refuses 127.0.0.1, and it deletes rules that have expired. <!-- [S
`FUN_08061398`, `FUN_08052ad0`, `FUN_080614cc`] --> A ban adds a deny rule with
the user's address, their nick as `name`, and a note as `comments`: a ban from
[150 Disconnect User](#m150) says who banned the user, and a flood ban lasts 2
hours and says "Auto-banned this bastard for flooding." <!-- [S `FUN_0804c42c`,
`FUN_0804fc40`, `FUN_08061274`] -->

In the client's allow/deny dialog, `address` must be a numeric IP address, and
an empty `name` gets the address. A check box sets `flags` bit 0, and another
gives `expires` a date. <!-- [S client `FUN_0808d97c`] --> The client keeps
the three `u16` values at 0x12 to 0x16 and writes them back, but sets none of
them. The server reads only 0x10, and writes 0 at 0x12 to 0x17. <!-- [S client
`FUN_0808bf08`, client `FUN_0808c878`, `FUN_08060268`, `FUN_0805f754`] -->

These are the section table entries in the captures without a tracker, as
offset and length: <!-- [O] -->

- Entry 0 (at 0x0c) is the main section: 0x70, 0x68.
- Entry 3 (at 0x24) is the greeting section: 0xd8, 0x17. The length is 0 when no
  greeting is set.
- Entry 5 (at 0x34) is the icon section: 0xf0, 0x20c. It is 0xd8, 0 when no icon
  is set, and 0xf0, 0 in a [172 Set Server Settings](#m172) without the icon.
- Entry 7 (at 0x44) has the offset of the blob's end and length 0 in a [171
  Server Settings Info](#m171). It is 0, 0 in a
  [172 Set Server Settings](#m172).

Entries 1 and 2 are 0xd8, 0 there, and entries 4, 6, and 8 to 10 are all zero
in every capture. With a tracker, entry 1 holds its record and the sections
after it move down. In `captures/linux-tracker.pcapng`, entry 1 is 0xd8, 0x48
in the [172 Set Server Settings](#m172) at frame 20 and the
[171 Server Settings Info](#m171) at frame 209, and the greeting is at 0x120.
At frame 252 the groups are shorter, entry 1 is 0xd8, 0x40, and the greeting is
at 0x118. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252] --> The
greeting section has the layout of [107 Server Greeting](session.md#m107), and
the icon section holds the bytes of [106 Server Icon](session.md#m106). The
client sends the greeting as 4 zero bytes and the text, and the section length
counts them but not the padding. <!-- [S client `FUN_0808c878`; O] -->

A section that the server reads replaces what it had: the tracker list, the
allow/deny list, the greeting, or the icon. A greeting section shorter than 5
bytes removes the greeting, and so does a byte 0x67 that is not 1. An icon
section of length 0 with byte 0x69 set to 1 removes the icon. The server keeps
at most 0x4000 bytes of icon and 0xffff bytes of greeting. <!-- [S
`FUN_08060268`] --> A [172 Set Server Settings](#m172) without an icon has byte
0x69 0, so the server keeps its icon: in
`captures/linux-server-settings.pcapng`, frames 56 and 225 sent no icon, and
the [171 Server Settings Info](#m171) at frame 221 still holds it. <!-- [O] -->

`kdx_proto::msg::server_info::ServerSettings` types sections 0, 1, 2, 3, 5 and
7 and keeps the others as bytes. It re-encodes all six blobs of
`captures/linux-server-settings.pcapng`, the four of
`captures/linux-tracker.pcapng`, and the [171 Server Settings Info](#m171) at
frame 116 of `captures/probe.pcapng` byte for byte.

## <a id="m172"></a>172 Set Server Settings
Initiator: Client. Privilege: Modify Server Settings (61).
<!-- [S `FUN_0805f638`] -->

The client reads the settings, then writes them back:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 170 Get Server Settings
    S->>C: 171 Server Settings Info
    C->>S: 172 Set Server Settings
    S->>C: 173 Set Server Settings Done
```

Struct `SetServerSettings` (dynamic):<a id="sSetServerSettings"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`ServerSettings`](#sServerSettings) | `settings` | The blob of [171 Server Settings Info](#m171). |

The client sends back a blob in the same layout as [171 Server Settings
Info](#m171), and the server replies with [173 Set Server Settings
Done](#m173). <!-- [O] -->

The server reads the sections that the blob holds, as
[171 Server Settings Info](#m171) describes, and then writes all its settings
to `KDXServer.stg`. It replies with
[173 Set Server Settings Done](#m173) even when it rejects the blob, for
example for a wrong version. It then adds a server history record whose kind
is the type of the request, and registers with its trackers at once if `flags`
bit 0 is set, or stops registering if it is clear. <!-- [S `FUN_0805f638`] -->
[170 Get Server Settings](#m170) adds a record the same way. The
[183 Server History Added](#m183) messages at frames 38 and 43 of
`captures/linux-server-settings.pcapng` carry the two records. <!-- [S
`FUN_0805f598`; O `captures/linux-server-settings.pcapng` frames 38, 43] -->

The parser and the builder handle only the fields on this page. So a control
of the client's Server Settings window that is not here keeps its value
somewhere else. <!-- [S `FUN_08060268`, `FUN_0805f754`] -->

The server takes the blob only if it starts with `%KDX` and `SSTG` and its
version is 1. It takes a section only if the section fits in the blob and its
byte in `section_versions` is 1. A section that it does not take keeps its old
value, except the greeting, which it clears. It reads `tracker_count` tracker
records, and takes each rule's `expires`, `flags`, and strings. <!-- [S
`FUN_0805f638`, `FUN_08060268`] -->

## <a id="m173"></a>173 Set Server Settings Done
Initiator: Server. Reply to [172 Set Server Settings](#m172). <!-- [O] -->

No payload.

The reply is empty. <!-- [S `FUN_0805f638`; O
`captures/linux-server-settings.pcapng` frames 41, 57, 226] -->

## <a id="m174"></a>174 Shutdown Server
Initiator: Client. Privilege: Shutdown Server (64). <!-- [S `FUN_08061598`] -->

The server tells the users before it exits:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    participant O as Client
    C->>S: 174 Shutdown Server
    S-->>C: 151 Disconnect Message (flag 4)
    S-->>O: 151 Disconnect Message (flag 4)
```

Struct `ShutdownServer` (dynamic):<a id="sShutdownServer"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 1 | `u8` | `ignored_00` | 0 as sent. |
| 0x01 | 1 | `u8` | `mode` | The low 3 bits must not all be 0, or the reply is 0x10002. |
| 0x02 | 2 | `u8[2]` | `ignored_02` | 0 as sent. |
| 0x04 | rest | `str` | `message` | No length byte. At most 0xff bytes. |

Client 1.620 writes 0 at 0x00 and 0x02 to 0x03, and mode 4, 2, or 1.
<!-- [S client `FUN_0808dfec`] --> The server reads neither. It keeps the whole
mode byte, but reads only bits 1 and 2, and whether the byte is 0: while it is
not, the server exits at once when the last connection closes, before the 5000
ms end. Bits 3 to 7 have no effect. <!-- [S `FUN_08061598`, `FUN_0806155c`,
`FUN_080528c8`] --> A connection counts from the moment the server accepts it,
so one that is still in its handshake keeps the server running. A transfer
connection stops counting when it attaches to its user. <!-- [S
`FUN_08052ad0`, `FUN_0805270c`] -->

The server broadcasts [151 Disconnect Message](#m151) with flag 4, the
requester's user ID and nick, and the message cut to 0xff bytes. It stops
taking connections, writes history record 0xae, and exits after 5000 ms. There
is no reply. <!-- [S `FUN_08061598`; O `captures/linux-shutdown.pcapng` frames
47, 48] --> Mode 1 only exits the program. Before it exits, mode bit 2 runs
`/sbin/shutdown -h now`, and bit 1 runs `/sbin/shutdown -r now`.
<!-- [S `FUN_0806155c`, `FUN_080916e4`] -->
`kdx_proto::msg::admin::ShutdownServer` re-encodes frame 47.

## <a id="m175"></a>175 Upgrade Server Software
Initiator: Client. Privileges: Shutdown Server (64) and Launch Programs
(82). <!-- [S `FUN_0806172c`] -->

The server tells the users before it restarts:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    participant O as Client
    C->>S: 175 Upgrade Server Software
    S-->>C: 151 Disconnect Message (flag 4)
    S-->>O: 151 Disconnect Message (flag 4)
```

No payload.

The handler reads no body. <!-- [S] --> The dialog's Restart KDX option does not
reach the server: the body is empty whether it is ticked or not. <!-- [O
`captures/linux-shutdown.pcapng` frame 19; O `captures/linux-upgrade.pcapng`
frame 19] -->

If `KDXServer.lexe` is not in the server's folder, the reply is [1
Status](status.md#m1) 0x1000c. The server then opens `KDXServer.lexe` in the
folder that it finds for `Bases`, and `KDXUpgradeHelper.lexe`. A missing file
gets 0x30067. <!-- [S `FUN_08092db8`] --> If the new program is not in `Bases`,
the first open fails its `stat` with 0x30067, module 0x46, line 0x198. <!-- [O
`captures/linux-shutdown.pcapng` frame 20] -->

If it succeeds, there is no [1 Status](status.md#m1). The server broadcasts [151
Disconnect Message](#m151) with flag 4 and "Upgrading server software, be back
in 5 seconds!". <!-- [O `captures/linux-upgrade.pcapng` frame 20] --> It starts
the helper, writes history record 0xaf, and exits after 0xd48 ms with mode 1 of
[174 Shutdown Server](#m174). <!-- [S] --> The helper moves
`Bases/KDXServer.lexe` over the server's program and starts it, whatever its
version. In the lab, [175 Upgrade Server Software](#m175) downgraded Server
1.620 to 1.600. The server was back about 5 s after the [151 Disconnect
Message](#m151), and the next login's [105 Server Info](session.md#m105) reports
version 1600. <!-- [O `captures/linux-upgrade.pcapng` frame 37] -->

## <a id="m180"></a>180 Server History Join
Initiator: Client. Privilege: View Server History (63). <!-- [S `FUN_08062674`, `FUN_080627f8`, `FUN_08061d80`] -->

A client joins the history, gets new records, and leaves:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 180 Server History Join
    S->>C: 181 Server History Join (R)
    S-->>C: 183 Server History Added (each new record)
    C->>S: 182 Server History Leave
```

No payload.

The request is empty. <!-- [O `captures/linux-server-settings.pcapng` frames 32,
88; O `captures/linux-chat-admin.pcapng` frame 134] --> Client 1.620 sends no
payload, and the server reads none. <!-- [S client `FUN_0806cadc`, server
`FUN_08062674`] --> A client that has already joined gets [1
Status](status.md#m1) 0x1000d. Else the server writes a history record of kind
[180 Server History Join](#m180), then adds the client, so that record is the
last one in its reply. <!-- [S `FUN_08062674`; O
`captures/linux-chat-admin.pcapng` frame 135] -->

The reply is [181 Server History Join (R)](#m181). While the client is joined,
it receives [183 Server History Added](#m183) for each new record. A record's
kind is one of [184 to 191](#m184) (Login, Disconnected, Abort File Download,
and so on), or the type of the logged request, such as
[400 Get File List](files.md#m400) for a file list that failed.

This is a record. The [183 Server History Added](#m183) messages in frames 38 to
228 use the same layout. <!-- [O `captures/linux-server-settings.pcapng` frames
33, 89; O `captures/linux-chat-admin.pcapng` frame 135] -->

Struct `HistoryRecord` (dynamic):<a id="sHistoryRecord"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `time` | Milliseconds. |
| 0x08 | 4 | `u32` | `kind` | 0xbe ([190 Server Started](#m190)) comes first in each join reply. |
| 0x0c | 4 | `u32` | `user_id` | 0 for Server Started. |
| 0x10 | 4 | `u32` | `error_code` | 0 as sent. See below. |
| 0x14 | 46 | `u8[46]` | `ignored_14` | 0 as sent. |
| 0x42 | 2 | `u16` | `path_len` | At most 0x2000. |
| 0x44 | 1 | `u8` | `ignored_44` | 0 as sent. |
| 0x45 | 1 | `u8` | `class_index` | The user's account class, or 0xff before the login. <!-- [S `FUN_08061d80`, `FUN_08052ad0`] --> 0 in every capture. <!-- [O] --> |
| 0x46 | 1 | `u8` | `address_len` |  |
| 0x47 | 1 | `u8` | `nick_len` |  |
| 0x48 | 1 | `u8` | `login_len` |  |
| 0x49 | 1 | `u8` | `detail_len` |  |
| 0x4a | 1 | `u8` | `ignored_4a_len` | 0 as sent. |
| 0x4b | 1 | `u8` | `ignored_4b_len` | 0 as sent. |
| 0x4c | `address_len` | `str` | `address` |  |
|  | `nick_len` | `str` | `nick` | The nick before the event. |
|  | `login_len` | `str` | `login` |  |
|  | `detail_len` | `str` | `detail` | The new nick for [100 Set Identity](session.md#m100) (frame 197), or the chat name for [202 Join Chat](chat.md#m202) (frame 208). At most 0xff bytes. |
|  | `ignored_4a_len` | `str` | `ignored_4a` |  |
|  | `ignored_4b_len` | `str` | `ignored_4b` |  |
|  | `path_len` | [`FilePath`](../encodings.md#sFilePath) | `path` |  |
|  | pad4 | `u8[]` | `padding` |  |

The strings follow in the order that the table shows. <!-- [S `FUN_08061d80`] -->

The server zeroes the first 0x4c bytes of each record and writes the fields and
the strings, but not the padding. It writes 0 as `error_code` in every record.
The user fields are those of the user that sent the request; for a transfer
connection, they are those of its parent connection.
<!-- [S `FUN_08061d80`] --> A record that the server writes for itself, such as
[190 Server Started](#m190), has user ID 0 and empty strings.
<!-- [S `FUN_080531f0`; O] -->

Client 1.620 reads the time, the kind, `error_code`, and the strings. It shows
`error_code` as the text of that error, or `0`. It counts the lengths at 0x4a
and 0x4b in the size of the record, and reads the path after those two strings,
but does not show them. It does not read 0x0c, 0x14 to 0x41, 0x44, or 0x45. If
the detail is empty, it shows the last name of the path, and for
[184 Login](#m184) without a path, the address. <!-- [S client `FUN_0806bf18`]
-->

The path is a [FilePath](../encodings.md#file-paths), as in the file messages.
It is `speed.bin` for [412 Download File](files.md#m412) and [188 Finished File
Download](#m188) (frames 108 and 190). Saving the settings logs [170 Get Server
Settings](#m170) and [172 Set Server Settings](#m172) (frames 38 and 43).
`kdx_proto::msg::admin::HistoryList` ([181 Server History Join (R)](#m181)) and
`HistoryRecord` ([183 Server History Added](#m183)) re-encode every payload byte
for byte, with the unnamed bytes and the padding.

### When the server writes a record
<!-- [S `FUN_08061d80`] -->

The server keeps at most 0x32000 bytes of records. When a new record does not
fit, it drops the oldest records until it has dropped at least 0x8000 bytes.
<!-- [S `FUN_08061d80`] -->

For a request, the server writes the record after it sends the reply, so the
requester gets the reply and then the [183 Server History Added](#m183). The
records of [180 Server History Join](#m180) and
[182 Server History Leave](#m182) are the exceptions. <!-- [S; O
`captures/linux-server-settings.pcapng` frames 36, 38] -->

[184 to 191](#m184) lists the kinds of record, with the detail and the path of
each. Some of them have conditions: <!-- [S] -->

- [100 Set Identity](session.md#m100) has the new nick as its detail only if
  the user sent a nick and has Use Any Name. The record has the old nick. <!--
  [S `FUN_0804b304`; O `captures/linux-server-settings.pcapng` frame 197] -->
- [204 Leave Chat](chat.md#m204) writes a record only if the user was in the
  chat. <!-- [O `captures/linux-server-settings.pcapng` frame 208] -->
- [511 Set Account](accounts.md#m511) has the login from before the change.
- [607 Get News Messages](news.md#m607) writes no record if the user may only
  post. <!-- [S `FUN_0805d2e8`] -->
- [612 Delete News Message](news.md#m612) writes a record only when the group
  exists and the user may use it.
- [609 Get News Message](news.md#m609) writes no record.

## <a id="m181"></a>181 Server History Join (R)
Initiator: Server. <!-- [S `FUN_08062674`] -->

This is the reply to [180 Server History Join](#m180). It holds the buffered
records, each padded to a multiple of 4. The server keeps at most 0x32000 bytes
of records, and drops the old ones to make room. <!-- [S `FUN_08061d80`] -->

Struct `HistoryList` (dynamic):<a id="sHistoryList"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `ignored` | 0 as sent. |
| 0x04 | 4 | `u32` | `records_count` |  |
| 0x08 | `records_count` | [`HistoryRecord`](#sHistoryRecord)`[]` | `records` | Each is padded to a multiple of 4. |

Client 1.620 skips the first 8 bytes and reads records up to the end of the
payload, so it uses neither `ignored` nor the count.
<!-- [S client `FUN_0806cbb4`] -->

## <a id="m182"></a>182 Server History Leave
Initiator: Client. <!-- [S `FUN_080627f8`] -->

No payload.

The request is empty. <!-- [O `captures/linux-chat-admin.pcapng` frame 137] -->
Client 1.620 sends no payload, and the server reads none and checks no
privilege. <!-- [S client `FUN_0806cb30`, server `FUN_080627f8`] --> The client
leaves the history that it joined with [180 Server History Join](#m180). If it
had joined, the server then writes a history record of kind [182 Server History
Leave](#m182). There is no reply. <!-- [S `FUN_080627f8`] -->

## <a id="m183"></a>183 Server History Added
Initiator: Server. <!-- [S `FUN_08061d80`] -->

While a client is joined with [180 Server History Join](#m180), the server sends
this for each new record. The payload is one record, padded to a multiple of 4.

Struct `HistoryAdded` (dynamic):<a id="sHistoryAdded"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`HistoryRecord`](#sHistoryRecord) | `record` |  |

## <a id="m184"></a><a id="m185"></a><a id="m186"></a><a id="m187"></a><a id="m188"></a><a id="m189"></a><a id="m190"></a><a id="m191"></a>184 to 191 History record kinds
Initiator: Server. <!-- [S] -->

These are kinds of history record in [181 Server History Join (R)](#m181) and
[183 Server History Added](#m183): [184 Login](#m184), [185
Disconnected](#m185), [186 Abort File Download](#m186), [187 Abort File
Upload](#m187), [188 Finished File Download](#m188), [189 Finished File
Upload](#m189), [190 Server Started](#m190), and [191 Login Failed](#m191). The
record layout is under [180 Server History Join](#m180).

The server writes these records: <!-- [S `FUN_0804a930`, `FUN_0804b304`,
`FUN_080512b4`, `FUN_08051dec`, `FUN_080531f0`; O] -->

- [184 Login](#m184) at the user's first [100 Set Identity](session.md#m100).
- [185 Disconnected](#m185) when a connection closes, with its address as the
  detail. The kind is [191 Login Failed](#m191) instead if bit 3 of the
  connection's state is set, probably when the login failed.
- [186 Abort File Download](#m186) and [187 Abort File Upload](#m187) when a
  transfer connection closes during its transfer, with the file as the path.
  A View Display connection gets
  [901 Close View Display](view-display.md#m901) instead.
- [188 Finished File Download](#m188) and [189 Finished File Upload](#m189) when
  a transfer ends, with the file as the path.
- The four file kinds name the user of the transfer connection's parent.
- [190 Server Started](#m190) when the server starts. Its detail is empty in
  every capture.

The server also writes a record for many requests, with the request's type as
the kind. It writes it after the request succeeds, unless the row says
otherwise. These are all the kinds that Server 1.620 writes:
<!-- [S `FUN_08061d80`] -->

| Kinds | Detail | Path |
|---|---|---|
| [100 Set Identity](session.md#m100), after the login | The new nick, if one was sent with Use Any Name | |
| [140 Open Connection Monitor](monitoring.md#m140)<br>[141 Close Connection Monitor](monitoring.md#m141) | | |
| [150 Disconnect User](#m150)<br>[152 Get User Info](#m152) | The target's nick | |
| [154 Send Broadcast Message](#m154)<br>[170 Get Server Settings](#m170)<br>[172 Set Server Settings](#m172) | | |
| [174 Shutdown Server](#m174)<br>[175 Upgrade Server Software](#m175) | | |
| [180 Server History Join](#m180), before the join<br>[182 Server History Leave](#m182) | | |
| [200 Create Private Chat](chat.md#m200)<br>[201 Delete Chat](chat.md#m201)<br>[202 Join Chat](chat.md#m202) | The chat's name | |
| [204 Leave Chat](chat.md#m204)<br>[209 Set Chat Topic](chat.md#m209)<br>[211 Chat Invite](chat.md#m211) | The chat's name | |
| [217 Create Chat](chat.md#m217)<br>[218 Get Chat](chat.md#m218)<br>[220 Set Chat](chat.md#m220) | The chat's name | |
| [214 Get Chat List](chat.md#m214) | | |
| [400 Get File List](files.md#m400) | | The folder; the root for the list of volumes |
| [402 Create Folder](files.md#m402) | The new folder's name | Probably the parent folder |
| [403 Create Alias](files.md#m403)<br>[407 Move File/Folder](files.md#m407)<br>[421 Empty Trash](files.md#m421) | | |
| [405 Move To Trash](files.md#m405), one record for each item | The item's name | |
| [409 Get File/Folder Info](files.md#m409)<br>[411 Set File/Folder Info](files.md#m411) | | The file |
| [412 Download File](files.md#m412)<br>[415 Upload File](files.md#m415)<br>[420 Launch File](files.md#m420) | | The file |
| [423 Set Volume Info](files.md#m423) | | The volume, as a path with one name |
| [450 Generate Catalog](files.md#m450) | | |
| [452 File Search](files.md#m452), with or without a match | The query | |
| [502 Get Account Class](accounts.md#m502)<br>[504 Set Account Class](accounts.md#m504) | The class's name | |
| [507 Create Account](accounts.md#m507)<br>[508 Delete Account](accounts.md#m508) | The account's login | |
| [509 Get Account](accounts.md#m509)<br>[511 Set Account](accounts.md#m511) | The account's login | |
| [505 Get Account Class List](accounts.md#m505)<br>[512 Get Account List](accounts.md#m512)<br>[550 Change Own Password](accounts.md#m550) | | |
| [600 Create Newsgroup](news.md#m600)<br>[601 Delete Newsgroup](news.md#m601)<br>[602 Get Newsgroup](news.md#m602) | The newsgroup's name | |
| [604 Set Newsgroup](news.md#m604)<br>[607 Get News Messages](news.md#m607) | The newsgroup's name | |
| [611 Post News Message](news.md#m611)<br>[612 Delete News Message](news.md#m612) | The newsgroup's name | |
| [605 Get Newsgroup List](news.md#m605) | | |
| [802 Get Process List](processes.md#m802)<br>[804 Exit/Terminate Process](processes.md#m804) | | |
| [900 Open View Display](view-display.md#m900) | | |
| [1100 Create Folder Access](folder-access.md#m1100)<br>[1101 Delete Folder Access](folder-access.md#m1101) | The entry's name | |
| [1103 Get Folder Access](folder-access.md#m1103)<br>[1105 Set Folder Access](folder-access.md#m1105) | The entry's name | |
| [1106 Get Folder Access List](folder-access.md#m1106) | | |

For [400 Get File List](files.md#m400) of a folder,
[409 Get File/Folder Info](files.md#m409), and
[420 Launch File](files.md#m420), the path is the request's own path. Other
types, such as [404 Delete File/Folder](files.md#m404) and
[406 Rename File/Folder](files.md#m406), write no record. The captures show
[100 Set Identity](session.md#m100), [152 Get User Info](#m152),
[154 Send Broadcast Message](#m154), [170 Get Server Settings](#m170),
[172 Set Server Settings](#m172), [180 Server History Join](#m180),
[200 Create Private Chat](chat.md#m200), [202 Join Chat](chat.md#m202),
[209 Set Chat Topic](chat.md#m209), [211 Chat Invite](chat.md#m211),
[214 Get Chat List](chat.md#m214), [400 Get File List](files.md#m400), and
[412 Download File](files.md#m412) as this table says.
<!-- [O `captures/linux-chat-admin.pcapng` frame 135; O
`captures/linux-server-settings.pcapng` frames 33, 89] -->
