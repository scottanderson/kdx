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
| 0x04 | 4 | `u8[4]` | `ignored_04` |  |
| 0x08 | 4 | `u32` | `ban_seconds` | At most 0x80000. 0 means no ban. |
| 0x0c | 5 | `u8[5]` | `ignored_0c` |  |
| 0x11 | 1 | `u8` | `options` | Bit 0: disconnect without a notice. |
| 0x12 | 2 | `u8[2]` | `ignored_12` |  |
| 0x14 | 1 | `u8` | `message_len` |  |
| 0x15 | 3 | `u8[3]` | `ignored_15` |  |
| 0x18 | `message_len` | `str` | `message` |  |

If the user does not exist, the reply is [1 Status](status.md#m1) 0x1000c. If
the target has Cannot Be Disconnected, the requester must have Override or the
same login, else the reply is 0x10014. <!-- [S `FUN_0804c42c`] -->

A ban needs Ban Users, else the reply is 0x10014. The server cuts `ban_seconds`
to 0x80000 and adds a deny rule to the end of the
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
0x96, with the target's nick as its detail. <!-- [S `FUN_0804c42c`] -->

In `captures/linux-chat-admin.pcapng`, the GUI (user 2) disconnected itself with
the message `test` and no ban. The [150 Disconnect User](#m150) at frame 159 is
28 bytes. <!-- [O] --> `kdx_proto::msg::admin::DisconnectUser` re-encodes it
byte for byte.

## <a id="m151"></a>151 Disconnect Message
Initiator: Server.

The server sends this to the target of [150 Disconnect User](#m150), and
broadcasts it for [174 Shutdown Server](#m174) and [175 Upgrade Server
Software](#m175):

Struct `DisconnectMessage` (dynamic):<a id="sDisconnectMessage"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `user_id` |  |
| 0x04 | 8 | `u8[8]` | `ignored` | 0 as sent. |
| 0x0c | 2 | `u16` | `flags` | 2: banned. 4: the server is shutting down or upgrading. |
| 0x0e | 2 | `u16` | `value_0e` | Unknown. 0 in the lab. |
| 0x10 | 2 | `u16` | `value_10` | Unknown. 0 in the lab. |
| 0x12 | 1 | `u8` | `message_len` |  |
| 0x13 | 1 | `u8` | `name_len` |  |
| 0x14 | `message_len` | `str` | `message` |  |
|  | `name_len` | `str` | `name` |  |

In the same capture, the [151 Disconnect Message](#m151) at frame 161 has user
ID 2, flags 0, and the name `kdx-lab-linux`. <!-- [O] --> The sender was also
the target, so the capture does not show which of them 0x00 names.
`kdx_proto::msg::admin::DisconnectMessage` re-encodes it byte for byte.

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

This is the reply to [152 Get User Info](#m152), padded to a multiple of 4. It
is 120 bytes when the prober asks about itself. Each string is cut to 0xff
bytes. <!-- [S `FUN_0804c8a8`] -->

Struct `UserInfo` (dynamic):<a id="sUserInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `user_id` |  |
| 0x04 | 4 | `u8[4]` | `ignored_04` |  |
| 0x08 | 8 | `u64` | `login_time` |  |
| 0x10 | 8 | `u64` | `time_10` | Probably the user's last activity. <!-- [I] --> |
| 0x18 | 8 | `u64` | `time_18` | The server's time when it answers. <!-- [S `FUN_0804c8a8`] --> |
| 0x20 | 27 | `u8[27]` | `ignored_20` |  |
| 0x3b | 1 | `u8` | `address_len` |  |
| 0x3c | 1 | `u8` | `transfer_count` | The number of transfer records after the padding. <!-- [S `FUN_0804c8a8`] --> |
| 0x3d | 1 | `u8` | `nick_len` |  |
| 0x3e | 1 | `u8` | `info_len` |  |
| 0x3f | 1 | `u8` | `account_name_len` |  |
| 0x40 | 1 | `u8` | `login_len` |  |
| 0x41 | 1 | `u8` | `class_name_len` |  |
| 0x42 | 2 | `u8[2]` | `ignored_42` |  |
| 0x44 | `address_len` | `str` | `address` |  |
|  | `nick_len` | `str` | `nick` |  |
|  | `info_len` | `str` | `info` | The info text of the user's [100 Set Identity](session.md#m100). <!-- [S `FUN_0804c8a8`] --> |
|  | `account_name_len` | `str` | `account_name` | `Administrator`. <!-- [O] --> The name of the account with the user's login. <!-- [S `FUN_0804c8a8`] --> |
|  | `login_len` | `str` | `login` |  |
|  | `class_name_len` | `str` | `class_name` | `Administrator`. <!-- [O] --> The name of that account's class. <!-- [S `FUN_0804c8a8`] --> |
|  | pad4 | `u8[]` | `padding` | Padding to a multiple of 4, then the transfer records. |

`account_name` and `class_name` are `?` if the server cannot find the account
or the class. For a connection that has not logged in, `account_name`, `login`
and `class_name` are all `(not logged in)`. Each transfer record is 0x28 bytes
and a path, padded to a multiple of 4. <!-- [S `FUN_0804c8a8`] --> The fields of
a transfer record are not described yet.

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
| 0x00 | 2 | `u16` | `value_0` | Unknown. 0 in the lab. |
| 0x02 | 2 | `u16` | `value_2` | Copied to 0x0e of [155 Rcv Broadcast Message](#m155). |
| 0x04 | rest | `str` | `text` |  |

Everyone receives [155 Rcv Broadcast Message](#m155). The server cuts the text
to 0x800 bytes, and sends the sender no reply. A payload shorter than 5 bytes
gets [1 Status](status.md#m1) 0x10002. <!-- [S `FUN_0804d1a8`] -->

The GUI (user 2) sent `00 00 00 00` and `test broadcast` (frame 129). <!-- [O] -->
`kdx_proto::msg::admin::SendBroadcast` re-encodes it.

## <a id="m155"></a>155 Rcv Broadcast Message
Initiator: Server. Part of the [flood ban sequence](../sequences.md#flood-ban).

The server sends this to everyone for a [154 Send Broadcast Message](#m154):

Struct `RcvBroadcast` (dynamic):<a id="sRcvBroadcast"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `user_id` | 0 for the server's own notices. |
| 0x04 | 10 | `u8[10]` | `ignored` | 0 as sent. |
| 0x0e | 2 | `u16` | `value_0e` | Copied from 0x02 of the request. |
| 0x10 | rest | `str` | `text` |  |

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
| 0x08 | 2 | `u16` | `version` | 1 |
| 0x0a | 2 | `u8[2]` | `ignored` |  |
| 0x0c | 88 | [`SettingsSection`](#sSettingsSection)`[11]` | `sections` | not stored. Derived on encode from Rust `layout` and Rust `placeholders`; see below. |
| 0x64 | 11 | `u8[11]` | `value_64` | `01 01 01 01 00 01 00 02 00 00 00` in a [171 Server Settings Info](#m171); see below for a [172 Set Server Settings](#m172). |
| 0x6f | 1 | `u8` | `tracker_count` | The number of records in section 1. See below. |
| 0x70 | rest | `u8[]` | `main` | Section 0, then Rust `trackers`, Rust `allow_deny`, Rust `greeting`, Rust `icon`, Rust `chats`, Rust `other`, Rust `trailing`. |

In a [172 Set Server Settings](#m172), byte 0x6b of `value_64` is 0, and so
is byte 0x69 if the icon is absent. The `sections` table is not stored. On
encode it comes from the sections and Rust `layout`. An empty section gets an
offset where Rust `placeholders` says so, and else 0 and 0.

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
| 7 | `chats` | Probably [219 Chat Info](chat.md#m219) records back to back; empty in every [171 Server Settings Info](#m171) captured. <!-- [I] --> |
| 4, 6, 8 to 10 | `other` | Never seen non-empty. |

Struct `SettingsSection` (8 bytes):<a id="sSettingsSection"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `offset` | From the start of the blob. |
| 0x04 | 4 | `u32` | `len` | 0 for an empty or absent section. |

The main section is entry 0. It starts at 0x70 and is 0x68 bytes in the
captures. Its offsets below are from its own start; add 0x70 to get the offset
in the blob. The rows that cite a capture show what it holds; the meanings of
the other named fields are probable. <!-- [I] -->

Struct `MainSettings` (dynamic):<a id="sMainSettings"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 18 | `u8[18]` | `ignored_00` |  |
| 0x12 | 2 | `u16` | `file_transfer_port` | 0 when not set. |
| 0x14 | 2 | `u8[2]` | `ignored_14` |  |
| 0x16 | 2 | `u16` | `alternate_port` | 0 when not set. |
| 0x18 | 4 | `u32` | `history_kinds` | Server History, "Record Server History to File"; one bit for each kind, see below. |
| 0x1c | 4 | `u32` | `history_max_file_size` | "Start new file when size exceeds", in bytes; 0x100000 by default. |
| 0x20 | 3 | `u8[3]` | `ignored_20` |  |
| 0x23 | 1 | `u8` | `flags` | Bit 0: register with trackers. Bit 1: the greeting is on. 0x93 in the blob. 0x02 or 0x03 in a capture; see below. |
| 0x24 | 2 | `u8[2]` | `ignored_24` |  |
| 0x26 | 2 | `u16` | `port` | 10700 by default. 0x96 in the blob, `29 cc` in every [171 Server Settings Info](#m171) and [172 Set Server Settings](#m172) captured. <!-- [O `captures/linux-tracker.pcapng` frames 18, 20, 209, 252] --> |
| 0x28 | 4 | `u8[4]` | `ignored_28` |  |
| 0x2c | 12 | `u8[12]` | `ignored_2c` | Differs per server directory; probably an identifier. <!-- [I] --> |
| 0x38 | 4 | `u32` | `total_outgoing_speed_limit` | Bytes per second. 0x5000, or 0 when off. 0xa8 in the blob. |
| 0x3c | 22 | `u8[22]` | `ignored_3c` |  |
| 0x52 | 1 | `u8` | `name_len` | 0xc2 in the blob. 0x0a in the [172 Set Server Settings](#m172) that sets the name `Lab Server`; see below. |
| 0x53 | 1 | `u8` | `description_len` |  |
| 0x54 | 1 | `u8` | `ignored_54` | 0. The server neither reads nor writes it. <!-- [S `FUN_08060268`, `FUN_0805f754`] --> |
| 0x55 | 1 | `u8` | `address_len` |  |
| 0x56 | 6 | `u8[6]` | `ignored_56` |  |
| 0x5c | `name_len` | `str` | `name` | 0xcc in the blob. |
|  | `description_len` | `str` | `description` |  |
|  | `address_len` | `str` | `address` |  |
|  | pad4 | `u8[]` | `padding` | Zeros; kept when they are not or when the section ends first. |

The bits of `history_kinds` are: bit 0 login, 1 disconnected, 2 download,
3 upload, 4 delete, 5 file list, 6 other file, 7 modify account, 8 other
account, 9 server settings, 10 other.

The [172 Set Server Settings](#m172) that sets the 10-byte name `Lab Server` has
`name_len` 0x0a. The server answers it with
[173 Set Server Settings Done](#m173), and the next login's
[105 Server Info](session.md#m105) reads that name back in full.
<!-- [O `captures/linux-server-settings.pcapng` frames 40, 41, 80] -->

`flags` is 0 in the first [171 Server Settings Info](#m171) of a new server, so
the greeting is off. <!-- [O `captures/linux-server-settings.pcapng` frame 36]
--> It is 0x02 in the [171 Server Settings Info](#m171) at frame 18 of
`captures/linux-tracker.pcapng`, and 0x03 in the
[172 Set Server Settings](#m172) at frame 20, which adds the tracker. <!-- [O
`captures/linux-tracker.pcapng` frames 18, 20] --> In the same capture,
`history_max_file_size` is 0x8c in the blob and 0x00100000 in every
[171 Server Settings Info](#m171) and [172 Set Server Settings](#m172).
<!-- [O `captures/linux-tracker.pcapng` frames 18, 20, 209, 252] -->

The layouts of the tracker and allow/deny records are from the server's parser
and builder. <!-- [S `FUN_08061c10`, `FUN_08060268`, `FUN_0805f754`] -->
`captures/linux-tracker.pcapng` has a tracker record from both sides: in the
[172 Set Server Settings](#m172) messages that Client 1.620 sent at frames 20
and 252, and in the server's own [171 Server Settings Info](#m171) at
frame 209. The rows that cite it show what it holds, and the other seven strings
are empty there. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252]
--> No capture has an allow/deny record. The meanings of the other strings are
probable. <!-- [I] -->

Struct `TrackerEntry` (dynamic):<a id="sTrackerEntry"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 20 | `u8[20]` | `ignored_00` |  |
| 0x14 | 1 | `u8` | `name_len` |  |
| 0x15 | 1 | `u8` | `comments_len` |  |
| 0x16 | 1 | `u8` | `address_len` |  |
| 0x17 | 1 | `u8` | `login_len` |  |
| 0x18 | 1 | `u8` | `str_18_len` |  |
| 0x19 | 1 | `u8` | `str_19_len` |  |
| 0x1a | 1 | `u8` | `groups_len` |  |
| 0x1b | 1 | `u8` | `str_1b_len` |  |
| 0x1c | 1 | `u8` | `str_1c_len` |  |
| 0x1d | 1 | `u8` | `str_1d_len` |  |
| 0x1e | 1 | `u8` | `str_1e_len` |  |
| 0x1f | 1 | `u8` | `str_1f_len` |  |
| 0x20 | `name_len` | `str` | `name` | `lab` in frames 20, 209 and 252. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252] --> |
|  | `comments_len` | `str` | `comments` | `comments` in frames 20, 209 and 252. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252] --> |
|  | `address_len` | `str` | `address` | `127.0.0.1` in frames 20, 209 and 252. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252] --> |
|  | `login_len` | `str` | `login` | `trk-login` in frames 20, 209 and 252. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252] --> |
|  | `str_18_len` | `str` | `str_18` |  |
|  | `str_19_len` | `str` | `str_19` |  |
|  | `groups_len` | `str` | `groups` | As typed in the dialog: `Lab, Lab2` in frames 20 and 209, `Lab` in 252. <!-- [O `captures/linux-tracker.pcapng` frames 20, 209, 252] --> |
|  | `str_1b_len` | `str` | `str_1b` |  |
|  | `str_1c_len` | `str` | `str_1c` |  |
|  | `str_1d_len` | `str` | `str_1d` |  |
|  | `str_1e_len` | `str` | `str_1e` |  |
|  | `str_1f_len` | `str` | `str_1f` |  |
|  | pad4 | `u8[]` | `padding` | Zeros; kept when they are not or when the section ends first. |

Struct `AddressRule` (dynamic):<a id="sAddressRule"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `expires` | Milliseconds since 1900; 0 for never. |
| 0x08 | 8 | `u8[8]` | `ignored_08` |  |
| 0x10 | 2 | `u16` | `allow_raw` | Bit 0 set: allow. Clear: deny. The server copies it as it is. <!-- [S `FUN_08061398`] --> |
| 0x12 | 6 | `u8[6]` | `ignored_12` |  |
| 0x18 | 1 | `u8` | `address_len` |  |
| 0x19 | 1 | `u8` | `name_len` |  |
| 0x1a | 1 | `u8` | `comments_len` |  |
| 0x1b | 1 | `u8` | `str_1b_len` | The builder leaves it 0; the parser counts it in the record length. |
| 0x1c | `address_len` | `str` | `address` |  |
|  | `name_len` | `str` | `name` |  |
|  | `comments_len` | `str` | `comments` |  |
|  | `str_1b_len` | `str` | `str_1b` |  |
|  | pad4 | `u8[]` | `padding` | Zeros; kept when they are not or when the section ends first. |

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
the icon section holds the bytes of [106 Server Icon](session.md#m106). A [172
Set Server Settings](#m172) without the icon gives the icon section length 0
and byte 0x69 the value 0, and the server then keeps its icon: in
`captures/linux-server-settings.pcapng`, frames 56 and 225 sent no icon, and
the [171 Server Settings Info](#m171) at frame 221 still holds it. <!-- [O] -->

`kdx_proto::msg::server_info::ServerSettings` types sections 0, 1, 2, 3, 5 and
7 and keeps the others as bytes. It re-encodes all six blobs of
`captures/linux-server-settings.pcapng`, the four of
`captures/linux-tracker.pcapng`, and the [171 Server Settings Info](#m171) at
frame 116 of `captures/probe.pcapng` byte for byte.

## <a id="m172"></a>172 Set Server Settings
Initiator: Client. Privilege: Modify Server Settings (61). <!-- [S `FUN_0805f638`] -->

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

The server takes the blob only if it starts with `%KDX` and `SSTG` and its
version is 1. It takes a section only if the section fits in the blob and its
byte in `value_64` is 1: byte 0x64 for the main section, 0x65 for the trackers,
0x66 for the rules, 0x67 for the greeting and 0x69 for the icon. A section that
it does not take keeps its old value, except the greeting. Whatever the blob
holds, the server saves its settings, writes history record 0xac, and replies.
<!-- [S `FUN_0805f638`, `FUN_08060268`] -->

From the main section: <!-- [S `FUN_08060268`] -->

- A port is 32 bits, with `ignored_24` as its high half. A port outside 1 to
  0xfffe becomes 10700.
- The alternate port and the file transfer port have `ignored_14` and the last
  two bytes of `ignored_00` as their high halves. A port of 0xffff or more
  becomes 0.
- The name is cut to 0x3f bytes, the description to 0xff, and the address to
  0x7f. With an empty name, the server stops registering with trackers.
- A `history_max_file_size` of 0 becomes 0x100000. Other values are kept
  between 0x4000 and 0x40000000.

The server reads `tracker_count` tracker records. If no tracker it keeps has an
address, or the blob has no tracker section, it stops registering. It takes
each rule's `expires`, `allow_raw` and strings. <!-- [S `FUN_08060268`] -->

It keeps the greeting only if the section is there and its text is not empty,
and otherwise clears it. It keeps an icon of at most 0x4000 bytes. An icon
section that it takes with length 0 clears the icon. <!-- [S `FUN_08060268`] -->
Frame 56 of `captures/linux-server-settings.pcapng` has length 0 and byte 0x69
0, so the server leaves the old icon, which the reply at frame 221 still holds.
<!-- [O `captures/linux-server-settings.pcapng` frames 56, 221] -->

## <a id="m173"></a>173 Set Server Settings Done
Initiator: Server. Reply to [172 Set Server Settings](#m172). <!-- [O] -->

No payload.

The reply is empty. <!-- [O `captures/linux-server-settings.pcapng` frames 41,
57] -->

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
88; O `captures/linux-chat-admin.pcapng` frame 134] -->

The server writes record 0xb4 first, then adds the client, so the reply ends
with that record. If the client has already joined, the reply is
[1 Status](status.md#m1) 0x1000d. <!-- [S `FUN_08062674`] -->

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
| 0x10 | 50 | `u8[50]` | `ignored_10` | 0 in every capture. |
| 0x42 | 2 | `u16` | `path_len` |  |
| 0x44 | 1 | `u8` | `ignored_44` | 0 in every capture. |
| 0x45 | 1 | `u8` | `class_index` | The user's class, or 0xff before the login. <!-- [S `FUN_08061d80`, `FUN_08052ad0`] --> 0 for the admin. <!-- [O] --> |
| 0x46 | 1 | `u8` | `address_len` |  |
| 0x47 | 1 | `u8` | `nick_len` |  |
| 0x48 | 1 | `u8` | `login_len` |  |
| 0x49 | 1 | `u8` | `detail_len` |  |
| 0x4a | 2 | `u8[2]` | `ignored_4a` | 0 in every capture. |
| 0x4c | `address_len` | `str` | `address` |  |
|  | `nick_len` | `str` | `nick` | The nick before the event. |
|  | `login_len` | `str` | `login` |  |
|  | `detail_len` | `str` | `detail` | Depends on the kind; see below. At most 0xff bytes. |
|  | `path_len` | [`FilePath`](../encodings.md#sFilePath) | `path` |  |
|  | pad4 | `u8[]` | `padding` |  |

The path is a [FilePath](../encodings.md#file-paths), as in the file messages.
It is `speed.bin` for [412 Download File](files.md#m412) and [188 Finished File
Download](#m188) (frames 108 and 190). Saving the settings logs [170 Get Server
Settings](#m170) and [172 Set Server Settings](#m172) (frames 38 and 43).
`kdx_proto::msg::admin::HistoryList` ([181 Server History Join (R)](#m181)) and
`HistoryRecord` ([183 Server History Added](#m183)) re-encode every payload byte
for byte, with the unnamed bytes and the padding.

### When the server writes a record
<!-- [S `FUN_08061d80`] -->

A record holds the time, the kind, and the user's ID, class, address as
`ip:port`, nick and login. The server keeps at most 0x32000 bytes of records.
When a new record does not fit, it drops the oldest records until it has
dropped at least 0x8000 bytes. <!-- [S `FUN_08061d80`] -->

For a request, the server writes the record after it sends the reply, so the
requester gets the reply and then the [183 Server History Added](#m183). The
records of [180 Server History Join](#m180) and
[182 Server History Leave](#m182) are the exceptions. <!-- [S; O
`captures/linux-server-settings.pcapng` frames 36, 38] -->

Many requests write a record whose kind is the request's type, with no detail.
These write a detail: <!-- [S] -->

- [100 Set Identity](session.md#m100) after the login: the new nick if the
  user sent a nick and has Use Any Name, else none. The record has the old
  nick. <!-- [S `FUN_0804b304`; O `captures/linux-server-settings.pcapng`
  frame 197] -->
- [150 Disconnect User](#m150) and [152 Get User Info](#m152): the target's
  nick.
- [200 Create Private Chat](chat.md#m200),
  [201 Delete Chat](chat.md#m201),
  [202 Join Chat](chat.md#m202),
  [209 Set Chat Topic](chat.md#m209),
  [211 Chat Invite](chat.md#m211),
  [217 Create Chat](chat.md#m217),
  [218 Get Chat](chat.md#m218) and
  [220 Set Chat](chat.md#m220): the chat's name. So does
  [204 Leave Chat](chat.md#m204) if the user was in the chat. <!-- [O
  `captures/linux-server-settings.pcapng` frame 208] -->
- [502 Get Account Class](accounts.md#m502) and
  [504 Set Account Class](accounts.md#m504): the class's name.
- [507 Create Account](accounts.md#m507),
  [508 Delete Account](accounts.md#m508) and
  [509 Get Account](accounts.md#m509): the login.
- [511 Set Account](accounts.md#m511): the login before the change.
- [600 Create Newsgroup](news.md#m600),
  [601 Delete Newsgroup](news.md#m601),
  [602 Get Newsgroup](news.md#m602),
  [604 Set Newsgroup](news.md#m604),
  [607 Get News Messages](news.md#m607) and
  [611 Post News Message](news.md#m611): the newsgroup's name. So does
  [612 Delete News Message](news.md#m612) when the group exists and the user
  may use it. [607 Get News Messages](news.md#m607) writes no record if the
  user may only post. <!-- [S `FUN_0805d2e8`] -->

[609 Get News Message](news.md#m609) writes no record. The server writes the
records of [184 to 191](#m184) at these times: <!-- [S] -->

- [184 Login](#m184): after the reply to the first
  [100 Set Identity](session.md#m100). <!-- [S `FUN_0804b304`] -->
- [185 Disconnected](#m185): when the server removes a connection, with its
  address as the detail.
- [190 Server Started](#m190): when the server starts, with user ID 0 and no
  user.
- [191 Login Failed](#m191): in place of [185 Disconnected](#m185) for a
  connection whose login failed.

## <a id="m181"></a>181 Server History Join (R)
Initiator: Server.

This is the reply to [180 Server History Join](#m180). It holds the buffered
records, each padded to a multiple of 4.

Struct `HistoryList` (dynamic):<a id="sHistoryList"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `ignored` | 0 as sent. |
| 0x04 | 4 | `u32` | `records_count` |  |
| 0x08 | `records_count` | [`HistoryRecord`](#sHistoryRecord)`[]` | `records` | Each is padded to a multiple of 4. |

## <a id="m182"></a>182 Server History Leave
Initiator: Client. No privilege. <!-- [S `FUN_080627f8`] -->

No payload.

The request is empty. <!-- [O `captures/linux-chat-admin.pcapng` frame 137] -->
The client leaves the history that it joined with [180 Server History
Join](#m180). If the client had joined, the server writes record 0xb6 after it
removes the client. There is no reply. <!-- [S `FUN_080627f8`] -->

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

The four file kinds carry the file's path, and name the user of the transfer
connection's parent. A download or upload that ends writes [188 Finished File
Download](#m188) or [189 Finished File Upload](#m189). If its transfer
connection closes first, the record is [186 Abort File Download](#m186) or
[187 Abort File Upload](#m187). <!-- [S `FUN_080512b4`, `FUN_08051dec`,
`FUN_0804a930`; O `captures/linux-server-settings.pcapng` frame 190] -->
