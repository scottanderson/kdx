# Status

For hex and field notation, see [Conventions](../README.md#conventions).

Message type 1 is the reply that carries a result code, for an error or a
success. [Error codes](#error-codes) lists the codes.

## <a id="m1"></a>1 Status
Initiator: Server. A tracker and a DCC peer send it too. It is always a
reply. <!-- [S `FUN_08086640`, `FUN_080865c0`; O] -->

The server's dispatcher runs each handler in a C++ `try`. The catch changes the
exception into a [1 Status](#m1) reply to the request's txid. <!-- [S
`FUN_0804fdac`] catch at 0x0805090c --> Some handlers also send [1 Status](#m1)
when they succeed.

Each form starts with two u32 words. The server's error form adds 16 more bytes,
so the payload is 8 or 24 bytes.

Struct `Status` (dynamic):<a id="sStatus"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `code` | 0 in the success form. If not, an error code; see [Error codes](#error-codes). |
| 0x04 | 4 | `u32` | `request_type_or_value` | In an error, the request type, such as 0x98 for a failed [152 Get User Info](administration.md#m152). <!-- [O] --> In the success form, the value. |
| 0x08 | rest | [`StatusDetail`](#sStatusDetail)`[]` | `detail` | Only in the server's 24-byte error form, not in the success form or the tracker form. It holds at most one `StatusDetail`. |

Struct `StatusDetail` (16 bytes):<a id="sStatusDetail"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `module` | The module tag of the code that gave the error, as packed ASCII: `0x54524e` is `TRN`, and 0x46 is the path code. |
| 0x04 | 4 | `u32` | `line` | The source line of the code that gave the error. |
| 0x08 | 4 | `u32` | `extra` | A value from the code that gave the error. |
| 0x0c | 4 | `u32` | `ignored` | 0 as sent, and unused. <!-- [S `FUN_08086640`, `FUN_08086760`, client `FUN_080eb4c4`] --> |

The error form is 24 bytes: `code`, `request_type_or_value` (Rust
`request`), and one `StatusDetail` in `detail`. For example: <!-- [O] -->

- `152:00000003` (there is no user 3) gets `00 01 00 0c 00 00 00 98 00…`, which
  is 0x1000c, item does not exist.
- `400:0000` (a malformed path) gets `00 01 00 0a 00 00 01 90 00 00 00 46 00 00
  00 98…`, which is 0x1000a, corrupt, from module 0x46 at line 0x98 of the path
  decoder. <!-- [S `FUN_080969f8`] -->

The success form is 8 bytes: `code` is 0, and `request_type_or_value` (Rust
`value`) is the value, which is often the request type. <!-- [S `FUN_080865c0`] --> [507 Create
Account](accounts.md#m507) gets the value 0x1fb, and [511 Set
Account](accounts.md#m511) gets 0x1ff. <!-- [O `captures/kdx-accounts.pcapng`
frames 235, 413] --> [201 Delete Chat](chat.md#m201) gets 0xc9, [217 Create
Chat](chat.md#m217) 0xd9, [220 Set Chat](chat.md#m220) 0xdc, and [504 Set
Account Class](accounts.md#m504) 0x1f8. <!-- [O
`captures/linux-chat-rooms.pcapng` frames 81, 45, 55, 148] -->

The client shows an error as `ID ^0/^1 [^2] @ ^3 #^4`, with the class and number
of the code, the module, and the line. <!-- [S] -->

### Tracker form

The tracker's error Status is 8 bytes: only `code` and `request_type_or_value`,
the same as the first 8 bytes of the server's error form. <!-- [O
`captures/linux-tracker.pcapng` frames 61, 164; O
`captures/kdx-cli-tracker.pcapng` frames 39, 53] -->

```
00 01 00 14  00 00 02 c6    0x10014 for 710
```

`kdx-proto` decodes frame 61 as `Status::TrackerError`, and encodes it again
byte for byte. <!-- [O] -->

### Client to client

A DCC primary connection handles 1 as a status reply; see
[dcc.md](../dcc.md#primary-connection). <!-- [S] --> On a voice connection,
the client's error Status is 8 bytes, the same as the tracker form: the error
code, then the type of the message that failed. <!-- [S `FUN_080eb324`] -->
In `captures/linux-dcc-voice-failed.pcapng`, frames 139 and 141 are
`00010004 000003ea`, 0x10004 for [1002 Set Voice Format](voice.md#m1002). <!--
[O] -->

## Error codes

These are the codes in [1 Status](#m1). `kdx-proto` names them in `ErrorCode`.

The server's table of error names has 79 entries. <!-- [S `FUN_08066d04`] codes
at 0x080b1dc0, text pointers at 0x080b1f00 --> The high 16 bits give the class.

| Code | Meaning |
|---|---|
| 0x10001 | unknown error |
| 0x10002 | invalid value |
| 0x10003 | protocol breach |
| 0x10004 | unimplemented |
| 0x10005 | unsupported |
| 0x10006 | timed out |
| 0x10007 | aborted |
| 0x10008 | data version incompatible |
| 0x10009 | data format incompatible |
| 0x1000a | corrupt data |
| 0x1000b | out of range |
| 0x1000c | item does not exist |
| 0x1000d | item already exists |
| 0x1000e | limit cannot be exceeded |
| 0x1000f | locked |
| 0x10010 | data file missing |
| 0x10011 | resource missing |
| 0x10012 | process does not exist |
| 0x10013 | IPC queue full |
| 0x10014 | Access Denied (a missing privilege) |
| 0x10015 | hardware error |
| 0x10016 | hardware busy |
| 0x10017 | unknown view class |
| 0x10018 | view does not exist |
| 0x10019 | invalid object |
| 0x1001a | buffer too small |
| 0x1001b | unknown OS error |
| 0x1001c | not initialized |
| 0x1001d | re-entry not allowed |
| 0x1001e | invalid name |
| 0x20064 | unknown memory error |
| 0x20065 | out of memory |
| 0x20066 | invalid memory block |
| 0x30064 | unknown file system error |
| 0x30065 | bad file system reference |
| 0x30066 | file, folder, or item missing |
| 0x30067 | file missing |
| 0x30068 | folder missing |
| 0x30069 | alias missing |
| 0x3006a | expected a file |
| 0x3006b | expected a folder |
| 0x3006c | expected an alias |
| 0x3006d | alias target missing |
| 0x3006e | read-only volume |
| 0x3006f | volume closed |
| 0x30070 | no space |
| 0x30071 | volume limit |
| 0x30072 | wrong passphrase |
| 0x30073 | name already exists |
| 0x30074 | end of file |
| 0x30075 | file is open |
| 0x30076 | invalid file name |
| 0x30077 | access denied by the file system |
| 0x30078 | cross-volume operation |
| 0x30079 | folder too deep or alias loop |
| 0x3007a | volume missing |
| 0x40064 | unknown network error |
| 0x40065 | bad network reference |
| 0x40066 | wrong network state |
| 0x40067 | bad network address |
| 0x40068 | out of network resources |
| 0x40069 | address or port in use |
| 0x4006a | connection closed by the peer |
| 0x4006b | connection refused by the peer |
| 0x4006c | the connection took too long |
| 0x4006d | connection aborted |
| 0x4006e | disconnected by this end |
| 0x4006f | no route to the peer |
| 0x40070 | Incorrect login and/or password. |
| 0x40071 | The network protocol is unknown. |
| 0x40072 | the peer's protocol is too old |
| 0x40073 | the peer's protocol is more recent |
| 0x40074 | Received data that was invalid according to the protocol. |
| 0x40075 | A limit in the net protocol was exceeded. |
| 0x40076 | can't send fast enough |
| 0x40077 | Banned for flooding. |
| 0x50064 | unknown sound error |
| 0x50065 | can't open the sound output |
| 0x50066 | can't open the sound input |

Some codes are not in the table. [507 Create Account](accounts.md#m507) and [511
Set Account](accounts.md#m511) give 0x640005 if the account would get a
privilege that the requester does not have. <!-- [S `FUN_080551b0`] -->

The client has its own text for the codes in class 0x64: <!-- [S client
`FUN_0804c550`] -->

| Code | Meaning |
|---|---|
| 0x640001 | no file catalog on the server yet |
| 0x640002 | the server did not answer a KDX ping |
| 0x640003 | downloads must be queued |
| 0x640004 | flooding |
| 0x640005 | more access than the requester has |
| 0x640006 | View Display failed, maybe because no user is logged in at the server's computer |
| 0x640007 | Voice Controls not shown; see [1001 Start Voice (R)](voice.md#m1001) |
