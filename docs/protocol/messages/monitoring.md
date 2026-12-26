# Connection monitor messages

For hex and field notation, see [Conventions](../README.md#conventions).

Message types [140 to 143](#m140) watch the list of connections to the server.

## <a id="m140"></a>140 Open Connection Monitor
Initiator: Client. Privilege: Get User Info (40). <!-- [S `FUN_0804b92c`] -->

The client opens the monitor, polls it any number of times, and closes it:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 140 Open Connection Monitor
    loop while the monitor is open
        C->>S: 142 Get Connection Monitor Info
        S->>C: 143 Connection Monitor Info
    end
    C->>S: 141 Close Connection Monitor
```

No payload.

Client 1.620 sends it with no payload, and the server reads none.
<!-- [S client `FUN_0806e738`, server `FUN_0804fdac`] --> The request needs Get User
Info (bit 40). If the monitor is already open, the server does nothing.
Otherwise it sets a flag on the user and writes a history record of kind
[140 Open Connection Monitor](#m140). There is no reply.
<!-- [S `FUN_0804fdac`, `FUN_0804b92c`] -->

## <a id="m141"></a>141 Close Connection Monitor
Initiator: Client. No privilege. <!-- [S `FUN_0804b97c`] -->

No payload.

Client 1.620 sends it with no payload, and the server reads none.
<!-- [S client `FUN_0806e920`, server `FUN_0804fdac`] --> If the monitor is open,
the server clears the flag that [140 Open Connection Monitor](#m140) set and
writes a history record of kind [141 Close Connection Monitor](#m141). Else it
does nothing. It checks no privilege, and there is no reply.
<!-- [S `FUN_0804fdac`, `FUN_0804b97c`] -->

## <a id="m142"></a>142 Get Connection Monitor Info
Initiator: Client. <!-- [S `FUN_0804b9b0`; O] -->

No payload.

The request needs Get User Info (bit 40). If the client did not send [140 Open
Connection Monitor](#m140) first, the server replies with [1
Status](status.md#m1) 0x10003 (protocol breach). <!-- [O] -->

## <a id="m143"></a>143 Connection Monitor Info
Initiator: Server. <!-- [S `FUN_0804b9b0`; O] -->

This is the reply to [142 Get Connection Monitor Info](#m142). It has one record
for each connection, and after each, one record for each file transfer of that
user. There is no count, and each record is padded to a multiple of 4. Each
string is cut to 0xff bytes: <!-- [S `FUN_0804b9b0`] -->

Struct `ConnectionMonitorInfo` (dynamic):<a id="sConnectionMonitorInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | rest | [`MonitoredConnection`](#sMonitoredConnection)`[]` | `records` |  |

Struct `MonitoredConnection` (dynamic):<a id="sMonitoredConnection"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `user_id` |  |
| 0x04 | 4 | `u32` | `transfer_id` | 0 in a connection record. The transfer's ID in a transfer record. <!-- [S] --> |
| 0x08 | 8 | `u64` | `login_time` | When the transfer connection opened, in a transfer record. <!-- [S `FUN_08052ad0`] --> |
| 0x10 | 8 | `u64` | `last_active` | 0 in a transfer record. See below. <!-- [S] --> |
| 0x18 | 8 | `u64` | `now` | The server's current time. <!-- [S] --> |
| 0x20 | 8 | `u64` | `bytes_done` | Transfer record only: the bytes moved, less the bytes still in the send queue. <!-- [S] --> |
| 0x28 | 8 | `u64` | `bytes_total` | Transfer record only. <!-- [S] --> |
| 0x30 | 4 | `u32` | `rate` | Transfer record only: bytes per second since the start, not counting a resumed offset. <!-- [S] --> 0x51a1 with a limit of 0x5000. <!-- [O] --> |
| 0x34 | 4 | `u32` | `seconds_left` | Transfer record only: (total − done) / rate. <!-- [S] --> |
| 0x38 | 4 | `u32` | `speed_limit` | Transfer record only: the download's speed limit in bytes per second. See below. <!-- [S] --> |
| 0x3c | 4 | `u32` | `request_type` | Transfer record only: the type of the request that the transfer serves. See below. <!-- [S] --> |
| 0x40 | 2 | `u8[2]` | `ignored_40` | 0 from the server. <!-- [S] --> |
| 0x42 | 1 | `u8` | `class_index` | 0xff before the login. <!-- [S `FUN_08052ad0`] --> The client does not read it. <!-- [S client `FUN_0806cda0`] --> |
| 0x43 | 29 | `u8[29]` | `ignored_43` | 0 from the server. <!-- [S] --> |
| 0x60 | 1 | `u8` | `nick_len` |  |
| 0x61 | 1 | `u8` | `login_len` |  |
| 0x62 | 1 | `u8` | `class_name_len` |  |
| 0x63 | 1 | `u8` | `address_len` |  |
| 0x64 | 1 | `u8` | `ignored_64_len` | 0 from the server. <!-- [S] --> |
| 0x65 | 1 | `u8` | `ignored_65_len` | 0 from the server. <!-- [S] --> |
| 0x66 | 2 | `u16` | `path_len` |  |
| 0x68 | `nick_len` | `str` | `nick` | `probe` <!-- [O] --> |
|  | `login_len` | `str` | `login` | `admin`. <!-- [O] --> `(not logged in)` before the login ends. <!-- [S] --> |
|  | `class_name_len` | `str` | `class_name` | The class name: `Administrator`. <!-- [O] --> `?` if the class no longer exists, and `(not logged in)` before the login ends. <!-- [S] --> |
|  | `address_len` | `str` | `address` | `127.0.0.1:50984`. <!-- [O] --> The peer address of the connection, or of the transfer connection in a transfer record. <!-- [S] --> |
|  | `path_len` | [`FilePath`](../encodings.md#sFilePath) | `path` | Transfer record only. In a connection record, it is the root, as in the file messages. <!-- [S; O] --> |
|  | `ignored_64_len` | `str` | `ignored_64` |  |
|  | `ignored_65_len` | `str` | `ignored_65` |  |
|  | pad4 | `u8[]` | `padding` | Padding to a multiple of 4. |

The strings follow in the order that the table shows. <!-- [S `FUN_0804b9b0`] -->

The server zeroes the first 0x68 bytes of each record, then writes the fields
and the strings. It does not write the padding, so the padding is uninitialized
memory. <!-- [S `FUN_0804b9b0`] --> The captures show bytes other than 0 there:
0x93 is 02 in `captures/linux-catalog-volumes.pcapng` frames 78 and 81,
0x12a..0x12b is `20 43` in `captures/linux-chat-admin.pcapng` frames 143, 146,
and 149, and 0x8e..0x8f is `6e 88` in `captures/probe.pcapng` frame 239.
<!-- [O] -->
`kdx-proto` keeps the padding on a round trip. The fields for transfer records
only are 0 in a connection record.

A transfer record has the user fields, the class index, and the strings of
the parent connection, but the address of the transfer connection. Each
transfer connection of the user has a record, in the order the connections
attached, whether a transfer runs on it or not.
<!-- [S `FUN_0804b9b0`, `FUN_0805270c`] -->
A transfer connection that never ran a transfer probably has 0 in each count,
and the root as its path.
<!-- [I] -->
When a transfer ends, the server clears its request type and path, but keeps
its counts and speed limit. So the record of a transfer connection after a
transfer shows the bytes of that transfer, and a rate that goes down while the
connection waits.
<!-- [S `FUN_080512b4`, `FUN_08051dec`, `FUN_0804b9b0`] -->

`bytes_done` and `bytes_total` count both forks. A download starts
`bytes_done` at the sum of its two resume points, and `bytes_total` is the sum
of the sizes of the two forks. An upload starts `bytes_done` at the resume
point of the data fork plus the resource fork size from the request, as if
that fork were already moved.
<!-- [S `FUN_08050984`, `FUN_08051750`] -->
`rate` is the bytes moved since the start, less the bytes before the resume
points, divided by the whole seconds since the start. It is 0 in the first
second. `seconds_left` is (`bytes_total` − `bytes_done`) / `rate`, or 0 when
`rate` is 0. Each keeps the low 32 bits of the quotient.
<!-- [S `FUN_0804b9b0`, `FUN_080839e8`, `FUN_08090e90`] -->

Client 1.620 counts the lengths at 0x64 and 0x65 in the size of the record, but
it reads the path directly after the address and does not read those two
strings. <!-- [S client `FUN_0806cda0`] --> They are probably strings after the
path that the server never fills. The client also does not read 0x40 to 0x5f.

`last_active` is the time of the user's last request. The server sets it to the
login time when the connection opens, and again for each request except
[108 Ping](session.md#m108),
[142 Get Connection Monitor Info](#m142), and
[609 Get News Message](news.md#m609). <!-- [S `FUN_08052ad0`, `FUN_0804fdac`] -->
A request on a transfer connection sets it too, except
[108 Ping](session.md#m108). <!-- [S `FUN_08052194`] --> The client shows
`(now − last_active) / 1000` as the idle time in seconds.
<!-- [S client `FUN_0806cda0`] -->

`speed_limit` is the limit that [419 Notify Speed Limit](files.md#m419) sends:
the user's class limit in KiB per second, times 0x400, cut to the server's total
limit shared among the downloads, but at least 0x400. It is 0 when the user has
Ignore Speed Limits (26), or when neither the class nor the server sets a limit.
The server sets it only for a download. It stays after the download ends, and
the server sends [419 Notify Speed Limit](files.md#m419) only when a running
download's limit changes. So a new download on the same connection at the same
limit gets no new [419 Notify Speed Limit](files.md#m419).
<!-- [S `FUN_08052440`, `FUN_08050984`] --> It is 0x5000 in every transfer record of
`captures/linux-catalog-volumes.pcapng`. <!-- [O] -->

`request_type` is 0x19c ([412 Download File](files.md#m412)), 0x19f
([415 Upload File](files.md#m415)), or 0x384
([900 Open View Display](view-display.md#m900)) while the transfer runs. When
the request ends, the server sets it to 0. If data is still in the send queue
then, the record shows 0x90 instead. <!-- [S `FUN_08050984`, `FUN_08051750`,
`FUN_0805c0f0`, `FUN_080512b4`, `FUN_08051dec`, `FUN_0804b9b0`] --> The client
counts a record with 0x19c as a download and with 0x19f as an upload, and adds
its rate to the totals it shows.
<!-- [S client `FUN_0806cda0`] --> It is 0x19c in every transfer record of
`captures/linux-catalog-volumes.pcapng`. <!-- [O] -->

In `captures/linux-catalog-volumes.pcapng`, the replies in frames 104 to 161
hold three records: the operator's connection, the `kdx-get` connection (user
2), and its download of `speed.bin` (transfer 3). <!-- [O] --> In frame 104, the
transfer has done 0x14000 of 0x200000 bytes, at 0x6aaa bytes per second, with
0x49 seconds left. In frame 161, it has done 0x1f4000 at 0x51a1, with 2 seconds
left.
