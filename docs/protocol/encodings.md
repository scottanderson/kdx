# Common encodings

For hex and field notation, see [Conventions](README.md#conventions).

This page describes the strings, times, paths, user and chat records, and icons
that many messages share.

## Strings

A string has no terminator, and its length is not stored beside it. Instead, a
fixed-size part of the record holds the lengths, usually as u8. The strings
follow that part in a fixed order. Most records of variable size are then padded
to a multiple of 4. The padding bytes are uninitialized memory, so ignore them,
such as the `86 ab` at the end of the first entry in the [401 File
List](messages/files.md#m401) example. <!-- [O] --> `kdx-proto` still keeps
them, with any other bytes that it does not model, and writes them back, so a
decoded payload encodes to the same bytes. <!-- [O] kdx-dissect --audit over
every capture -->

Text is UTF-8 in the 1.6 builds, but the Linux server passes file names through
as raw bytes:

- Server 1.600 for Windows lists files with `FindFirstFileW`, and encodes each
  UTF-16 name as UTF-8. <!-- [S `FUN_00428640`, `FUN_00428380`] --> It decodes
  an incoming path as UTF-8 before `CreateFileW`, so an invalid byte becomes
  U+FFFD and the server does not find the file. <!-- [S `FUN_0042a740`,
  `FUN_004286e0`] -->
- Client 1.600 for Windows keeps text as UTF-8. <!-- [S] decoder at
  0x00457190 -->
- All three Windows builds (client, server, and tracker) use only the wide Win32
  calls, and `CF_UNICODETEXT` (0xd) for the clipboard. Their only
  `MultiByteToWideChar` calls convert font and device names, so no Windows code
  page touches protocol text. <!-- [S client `FUN_0045ecd0`, server
  `FUN_0041b460`] -->
- Server 1.600 for Mac OS X converts `readdir` names to NFC UTF-8 with
  `ConvertFromUnicodeToText` (encoding 0x08000100). <!-- [S `FUN_000348cc`] -->
  The Carbon client 1.600 converts HFS+ names in the same way. <!-- [S] -->
- The Carbon server 1.600 (PEF) reads names with `FSGetCatalogInfoBulk` and
  makes files with `FSCreateFileUnicode`, so it gets UTF-16 names from the File
  Manager, even on Mac OS 9. It normalizes a name to NFC
  (`CreateTextEncoding(0x100,3,0)`) and encodes it as UTF-8. If the Text
  Encoding Converter is older than 0x1020, it encodes the name without
  normalizing it. <!-- [S `FUN_10032a80`] --> The Mac builds use the system
  script encoding (`UpgradeScriptInfoToTextEncoding`) only for local keyboard
  and clipboard text. <!-- [S `FUN_10060990`] -->
- Client 1.620 beta 5 for Linux reads keys with `Xutf8LookupString`, reads the
  clipboard as `UTF8_STRING`, and has no other codec. <!-- [S] --> It keeps
  local file names as raw bytes, from `readdir64`. <!-- [S `FUN_0810e6c0`] -->
- Server 1.620 for Linux copies `readdir64` names without change, so a name is
  the bytes on disk. <!-- [S `FUN_08091b6c`] --> Names copied from a classic
  Mac, or uploaded by an older client, can be Mac OS Roman, such as `Erik’s`
  with byte 0xd5. <!-- [O] user report --> The Mach-O and Linux trackers also
  read their folders with raw `readdir`. <!-- [S] -->

Chat, nicks, and news follow from this. Each client makes text from UTF-16 or
UTF-8 input and has no other codec, so it sends UTF-8. <!-- [I] --> Servers
relay chat bytes without decoding them. [207 Send Chat
Text](messages/chat.md#m207) copies the text into [208 Receive Chat
Text](messages/chat.md#m208) after it cuts the message to 0x1000 bytes, which
can split a multi-byte character. <!-- [S] FUN_08058d74 -->

The Linux client and server confirm this. Client 1.620 beta 5 sends UTF-8 in
[207 Send Chat Text](messages/chat.md#m207), [300 Send Private
Message](messages/private-messages.md#m300), [611 Post News
Message](messages/news.md#m611), [100 Set Identity](messages/session.md#m100),
[402 Create Folder](messages/files.md#m402), and [415 Upload
File](messages/files.md#m415). Server 1.620 stores the bytes on disk and relays
them without change in [208 Receive Chat Text](messages/chat.md#m208), [301
Incoming Private Message](messages/private-messages.md#m301), [610 News
Message](messages/news.md#m610), and [102 User
Changed](messages/session.md#m102). <!-- [O
`captures/linux-text-encoding.pcapng` frames 90, 103, 118 to 121, 249 to 250,
319 to 325, 327 to 330] --> String lengths count bytes. A name matches only its
own bytes: with `caf\xc3\xa9.txt` and `caf\x8e.txt` in one folder, [401 File
List](messages/files.md#m401) lists both, and [412 Download
File](messages/files.md#m412) gets each one by its own spelling. <!-- [O frames
41, 52, 71] -->

The decoders never fail. Each invalid sequence becomes one U+FFFD:

- A stray continuation byte (0x80 to 0xbf), or a lead byte of 0xf8 or more, uses
  1 byte.
- A lead byte with bad continuations, or an overlong form, uses the whole length
  that it claims.
- A sequence cut off at the end uses the rest.

So `Erik\xd5s` shows as `Erik�`, and the `s` is lost. <!-- [S] Windows client
0x00457190, Windows server FUN_00428490, Linux client FUN_080e75d8 --> The Linux
client shows `caf\x8e \xd5 \xd1` as `caf� ��`: the 0xd5 lead byte uses the space
after it, so the client draws three boxes. <!-- [O
`captures/linux-text-encoding.pcapng` frames 195, 302] --> In the other
direction, a lone UTF-16 surrogate becomes U+FFFD. <!-- [S `FUN_00428640`] -->

KDX changed to Unicode in 1.2. Each client and server archive in
`vendor/MANIFEST.md` holds Haxial's release notes, as `UPGRADE WARNINGS.html`
(clients) or `NEW UPGRADE WARNINGS.html` (servers). Their "KDX 1.2 -- UNICODE"
entry says three things: earlier versions supported only Latin text; 1.2 can
still connect to the previous version, but the text can be "somewhat mutilated";
and text made by earlier versions has the same problem. <!-- [S] --> The Windows
client's `WINDOWS XP REQUIRED.html` gives Unicode as the reason that it needs
Windows NT. <!-- [S] --> The notes in the tracker archives are older than that
entry.

Before 1.2, the wire carried one 8-bit charset on all platforms. The Mac builds
from 0.921 to 1.000 hold the same two tables: <!-- [S server `FUN_100554d0`,
server `FUN_10018ac0`] Server 1.000; the same tables are in Client 0.921, Server
0.921, and Client 1.000 -->

- One changes Mac OS Roman to the wire charset. The server uses it on the names
  of processes, and on typed keys.
- One changes the wire charset to UTF-16, for the names of files.

The wire charset is Latin-1 (ISO 8859-1), with some changes:

- 0x83, 0x85 to 0x87, 0x91 to 0x95, 0x97, and 0x99 are the Windows-1252
  characters `ƒ … † ‡ ‘ ’ “ ” • — ™`. The other bytes from 0x80 to 0x9f stay
  C1 controls, so 0x80 is not `€`.
- The control bytes 0x12, 0x13, and 0x19 to 0x1f carry Mac OS Roman characters
  that Latin-1 does not have: `√ ◊ ∞ π ∆ ≠ ≈ ≤ ≥`.
- The Mac OS Roman characters with no place, `∂ ∑ ∫ Ω Œ œ ﬁ ﬂ ˘ ˇ`, become
  `*` (0x2a). So do the control bytes other than 0x00, 0x09, 0x0b, 0x0d, 0x10,
  0x12, and 0x13.

So text from a pre-1.2 Windows client is Windows-1252, which almost matches, and
a pre-1.2 Mac converts its text to match. <!-- [I] -->

Nothing negotiates the charset. The handshake's sub-version is 0x10 for all 1.6
clients, and Server 1.620 accepts only 0x10; see [handshake.md](handshake.md).
Because 1.2 could still connect to 1.1, the change probably kept that
byte. <!-- [I] --> No build changes how it handles text for the peer's version.
So a client of 1.2 or later decodes the bytes of an older peer as UTF-8, and
shows U+FFFD as above. A client older than 1.2 shows UTF-8 as two or three Latin
characters for each letter. <!-- [I] --> Old text stored on a server, such as
file names or news, can still hold bytes from before 1.2.

No 1.6 build has a Mac OS Roman table. No capture has non-ASCII text from an
older peer yet.

### Filtered text

<!-- [S `FUN_08081ffc`, `FUN_08081f60`] -->

Server 1.620 cleans some of the text that a client sends before it keeps it:
nicks, the info text of [100 Set Identity](messages/session.md#m100), class
names, and account names. It removes each `\r`, `\n`, and `\t`, and stops at a
maximum length. Then it drops a UTF-8 sequence that the end cuts off:

- A lead byte (0xc0 or more) at the end goes.
- Continuation bytes (0x80 to 0xbf) at the end go, with their lead byte, unless
  that lead byte starts a sequence of exactly that length. The server looks
  back at most 4 bytes, and does not check the bytes before them.

So `caf\xc3` becomes `caf`, but `caf\xc3\xa9` stays as it is.

## Times

A time is a u64 count of milliseconds since 1900-01-01 00:00 UTC. The server
makes it as (tv_sec + 2208988800) × 1000 + ms, <!-- [S `FUN_08090eb0`] --> so
0x3a36c4895ba is 2026-10-08. <!-- [O] -->

## Colors

A color is three bytes: red, green, then blue. <!-- [S client `FUN_0804d654`] -->

Struct `Color` (3 bytes):<a id="sColor"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 1 | `u8` | `r` |  |
| 0x01 | 1 | `u8` | `g` |  |
| 0x02 | 1 | `u8` | `b` |  |

## File paths

A path is a list of names. Each name is one folder level below the user's base
folder. <!-- [S `FUN_08069880`, `FUN_08096b4c`; O] -->

Struct `FilePath` (dynamic):<a id="sFilePath"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 2 | `u16` | `names_count` |  |
| 0x02 | `names_count` | [`PathName`](#sPathName)`[]` | `names` | 1 to 0x400 |

Struct `PathName` (dynamic):<a id="sPathName"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 2 | `u16` | `ignored` | 0 as sent. |
| 0x02 | 1 | `u8` | `name_len` |  |
| 0x03 | `name_len` | `str` | `name` | nonzero |

The root is an empty payload, not a count of 0. A path with names must be at
least 6 bytes; if not, the server gives 0x1000a. A [400 Get File
List](messages/files.md#m400) of `00 00` gets this error, so `kdx-dissect` flags
that request as invalid. <!-- [O `captures/probe.pcapng` frames 106, 107] -->
The server joins the names with `/` and checks each one. <!-- [S `FUN_08094084`]
--> For example, `00 01 00 00 0c "Uploads [UL]"` is the folder `Uploads [UL]` at
the root. <!-- [O] -->

Struct `DelimitedFilePath` (dynamic):<a id="sDelimitedFilePath"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 2 | `u16` | `names_count` |  |
| 0x02 | `names_count` | [`PathName`](#sPathName)`[]` | `names` | 0 for the root, otherwise 1 to 0x400 |

A `DelimitedFilePath` is a `FilePath` with more fields after it in the same
payload, so it must show where it ends. Its root is `00 00`, not an empty
payload. `kdx_proto::msg::FilePath::decode_delimited` reads it.

## User record

<!-- [S `FUN_0804af04`, `FUN_0804b304`; O `captures/first-connect.pcapng`
frames 22, 23] -->

[100 Set Identity](messages/session.md#m100) (from the client, with user ID 0),
[101 User List](messages/session.md#m101), [102 User
Changed](messages/session.md#m102), and [103 User
Joined](messages/session.md#m103) use this record.

Struct `UserRecord` (dynamic):<a id="sUserRecord"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `user_id` | The server assigns it. 0 in [100 Set Identity](messages/session.md#m100). |
| 0x04 | 1 | `u8` | `mini_icon` | The index of the user's mini icon, which [110 Set Mini User Icon](messages/session.md#m110) sets. |
| 0x05 | 5 | `u8[5]` | `ignored_05` | 0 as sent, and unused; see below. |
| 0x0a | 2 | `u16` | `client_port` | The port of the client's DCC listener, 10600 by default, or 0 if it has none. <!-- [S client `FUN_0804d654`; O] 10600 in the capture --> |
| 0x0c | 2 | `u16` | `icon_len` |  |
| 0x0e | 3 | [`Color`](#sColor) | `text_color` | The [color](#colors) of the nick and info text in the user list. The client chooses it. <!-- [S client `FUN_0804d654`, `FUN_080542b4`] --> `00 00 00` in the capture. <!-- [O] --> |
| 0x11 | 3 | [`Color`](#sColor) | `background_color` | The background of the user's row in the user list. The client chooses it. <!-- [S client `FUN_0804d654`, `FUN_080542b4`] --> `ff cc 00` in the capture. <!-- [O] --> |
| 0x14 | 3 | [`Color`](#sColor) | `account_color` | The strip at the left of the row: the server sets the class's color, or the account's under Color Overrides Class. <!-- [S `FUN_0804af04`, `FUN_08054900`, client `FUN_080542b4`] --> |
| 0x17 | 1 | `u8` | `flags` | Bit 2, from the client: a gradient from `background_color` to `text_color` at the right of the row. <!-- [S client `FUN_080542b4`] --> Bit 1: see below. |
| 0x18 | 1 | `u8` | `extra_len` | 0 as sent. |
| 0x19 | 1 | `u8` | `nick_len` |  |
| 0x1a | 1 | `u8` | `info_len` |  |
| 0x1b | 1 | `u8` | `ignored_1b` | 0 as sent, and unused. |
| 0x1c | `icon_len` | `u8[]` | `icon` | A [`UserIcon`](#sUserIcon), less than 0x709 bytes. |
|  | `extra_len` | `u8[]` | `extra` | Empty as sent. The server and the client skip it. |
|  | `nick_len` | `str` | `nick` | The client keeps at most 0x3f bytes. <!-- [S client `FUN_08056a54`] --> |
|  | `info_len` | `str` | `info` | At most 0x7f bytes. |
|  | pad4 | `u8[]` | `padding` | Zeros from the server. The client sends none. |

The strings follow in the order that the table shows.
<!-- [S server `FUN_0804af04`, `FUN_0804b304`, client `FUN_0808fbc0`] -->

- The client sends [100 Set Identity](messages/session.md#m100) without padding:
  565 bytes in the capture. The server pads each record of [101 User
  List](messages/session.md#m101) with zeros to a multiple of 4: 568 bytes. <!--
  [O] --> `kdx_proto::msg::UserRecord` encodes both again.
- The server clears the record's first 0x1c bytes and the last word of the
  padded record before it writes the fields, so the padding is always zero in
  [101 User List](messages/session.md#m101), [102 User
  Changed](messages/session.md#m102), and [103 User
  Joined](messages/session.md#m103). <!-- [S `FUN_0804af04`] --> The 1 to 3
  bytes after the records in `linux-server-settings` frames 199 and 201 are
  zero. <!-- [O] -->
- The client builds the record in memory that it clears first, so `ignored_05`
  and `ignored_1b` are 0 from both sides. It writes 0 in `extra_len`, and the
  server writes 0 in `extra_len` and sends no `extra`. <!-- [S client
  `FUN_0804d654`, `FUN_0804af04`] --> No reader looks at `ignored_05`,
  `ignored_1b`, or `extra`: the server reads only `mini_icon`, `client_port`,
  `icon_len`, the two colors from the client, flag bit 2, and the strings. The
  client also reads `user_id`, `account_color`, and the whole `flags` byte. <!--
  [S `FUN_0804b304`, client `FUN_080561c0`, client `FUN_08056a54`] -->
- The client sends 0 in `account_color`, and the server sends `ff 00 00` for
  admin. <!-- [O] -->
- The server [filters](#filtered-text) the info text.
- If the filtered info text ends with 0xac, the server hashes its last 0x17
  bytes (FNV-1, seed 0x496c). If the result is 0x9652a79d, the bytes are a
  hidden marker: the server removes them and sets flag bit 1. It clears the bit
  for any other info text. <!-- [S `FUN_0804b304`] --> The filter runs first, so
  the marker must end with a whole UTF-8 sequence, such as `e2 82 ac` (€). <!--
  [S `FUN_08081f60`] -->

The client reads flag bit 1 only in [102 User
Changed](messages/session.md#m102). With the bit set, it starts a timer that
changes the user's row every 100 ms, probably: the background and the strip go
round the color wheel in steps of 0x20, and the text takes the inverse color.
<!-- [S client `FUN_080561c0`, `FUN_08056c78`, `FUN_08096d98`] --> A [102 User
Changed](messages/session.md#m102) without the bit, for any user, stops the
timer. The client reads no other bit of `flags` than bits 1 and 2, and the
server sets no other bit. <!-- [S client `FUN_080542b4`, `FUN_0804b304`] -->

No client build that we have sends the marker. All server builds from 0.949 to
1.620 check it, but no client build has the hash constants, and no extracted
file of the archives in `vendor/MANIFEST.md` holds 0x17 bytes that end with 0xac
and give the hash. <!-- [S] a scan of every file under vendor/haxial/ --> So the
marker is probably a string that a user types at the end of the info text, and
that only Haxial knew. <!-- [I] --> Its bytes are not decidable from the builds,
because many strings give the same hash. <!-- [I] -->

## Icons

### User icon

<!-- [S client `FUN_0804c444`, `FUN_080672ec`; O `captures/first-connect.pcapng`
frame 22] -->

The `icon` of a [user record](#user-record) is a 32×32 bitmap with a palette.

Struct `UserIcon` (dynamic):<a id="sUserIcon"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 1 | `u8` | `kind` | 1 or 2: 4 bits per pixel. 3 or 4: 8 bits per pixel. The client rejects other values. |
| 0x01 | 1 | `u8` | `more_colors_count` | The number of palette colors after `first_color`. |
| 0x02 | 3 | [`Color`](#sColor) | `first_color` | Palette index 0. |
| 0x05 | `more_colors_count` | [`Color`](#sColor)`[]` | `more_colors` | Palette indexes 1 and up. |
|  | rest | `u8[]` | `pixels` | 32 rows, 0x10 bytes each with 4 bits per pixel, or 0x20 bytes with 8. |

- The client draws a 4-bit row from the high nibble of each byte to the low
  nibble. <!-- [S client `FUN_080cda2c`] -->
- The client reads 0x200 or 0x400 bytes of `pixels`, and ignores any bytes
  after them. It rejects an icon that is too short. <!-- [S client
  `FUN_0804c444`] -->
- The client's encoder draws the user's picture into 32×32 pixels and counts
  its colors. With 16 colors or fewer it writes kind 1, and with more it writes
  kind 3. <!-- [S client `FUN_080672ec`] --> Client 1.600 for Windows does the
  same. <!-- [S `FUN_00412bb0`, `FUN_00402c50`] --> Neither writes kinds 2
  and 4, and both readers treat them as 1 and 3. So their meaning is not
  decidable from these builds.
- The icon in `first-connect` frame 22 is 523 bytes: kind 1,
  `more_colors_count` 2 (white, `ff cc 00`, and black), and 0x200 bytes of
  pixels. <!-- [O] -->

The server does not look into the icon. It only checks that `icon_len` is less
than 0x709. <!-- [S `FUN_0804b304`] -->

### Icon bitmap

<!-- [S client `FUN_0808bbb8`, `FUN_0808e90c`; O
`captures/linux-server-settings.pcapng` frames 83, 221] -->

[106 Server Icon](messages/session.md#m106) and the icon section of the server
settings use a bitmap with its own size.

Struct `IconBitmap` (dynamic):<a id="sIconBitmap"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 1 | `u8` | `format` | 1. The client rejects other values. |
| 0x01 | 1 | `u8` | `width` | In pixels, not 0. |
| 0x02 | 1 | `u8` | `height` | In pixels, not 0. |
| 0x03 | 1 | `u8` | `depth` | Bits per pixel: 4 or 8. The client rejects other values. |
| 0x04 | 1 | `u8` | `ignored_04` | 0 as sent, and unused. |
| 0x05 | 1 | `u8` | `more_colors_count` | The number of palette colors after `first_color`. |
| 0x06 | 3 | [`Color`](#sColor) | `first_color` | Palette index 0. |
| 0x09 | `more_colors_count` | [`Color`](#sColor)`[]` | `more_colors` | Palette indexes 1 and up. |
|  | pad4 | `u8[]` | `padding` | Uninitialized memory from the client. |
|  | rest | `u8[]` | `pixels` | `height` rows. |

- A row with 4 bits per pixel is `(width + 7) / 8 × 4` bytes, and a row with 8
  bits per pixel is `width` rounded up to a multiple of 4. <!-- [S client
  `FUN_0808bbb8`] -->
- The client's encoder cuts the picture to at most 0x98 × 0x28 pixels. With 16
  colors or fewer it writes depth 4, and with more it writes depth 8. It takes
  the memory for the bitmap without clearing it, so up to 3 bytes of `padding`
  are uninitialized. <!-- [S client `FUN_0808e90c`, `FUN_08108ba0`] -->
- In `linux-server-settings` frame 83, the server icon is 524 bytes: `01 20 20
  04 00 01`, a 32×32 bitmap with 4 bits per pixel and two colors, black and `ff
  cc 00`, then 0x200 bytes of pixels. <!-- [O] -->

The server sends the stored bytes as they are. <!-- [S `FUN_0804b114`] -->

## Chat record

<!-- [S `FUN_08059944`, `FUN_08059be8`, `FUN_08059e24`; O] -->

[217 Create Chat](messages/chat.md#m217), [219 Chat
Info](messages/chat.md#m219), and [220 Set Chat](messages/chat.md#m220) use this
record.

Struct `ChatRecord` (dynamic):<a id="sChatRecord"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `chat_id` | The server ignores it in [217 Create Chat](messages/chat.md#m217). |
| 0x04 | 4 | `u32` | `key` | 0 from the client. |
| 0x08 | 12 | `u8[12]` | `ignored_08` | Unused. 0 as sent. |
| 0x14 | 4 | `u32` | `join_classes` | A bitmap of account classes. The MSB is class 0. |
| 0x18 | 4 | `u32` | `send_classes` | The same, for [207 Send Chat Text](messages/chat.md#m207). |
| 0x1c | 4 | `u32` | `topic_classes` | The same, for [209 Set Chat Topic](messages/chat.md#m209). |
| 0x20 | 8 | `u8[8]` | `ignored_20` | Unused. 0 as sent. |
| 0x28 | 2 | `u16` | `flags` | Bit 0 is private, bit 1 is voice, and bit 2 is Interview Mode. |
| 0x2a | 1 | `u8` | `name_len` |  |
| 0x2b | 1 | `u8` | `description_len` |  |
| 0x2c | 1 | `u8` | `irc_server_len` |  |
| 0x2d | 1 | `u8` | `irc_channel_len` |  |
| 0x2e | 2 | `u8[2]` | `ignored_2e` | Unused. 0 as sent. |
| 0x30 | `name_len` | `str` | `name` | At most 0x3f bytes. |
|  | `description_len` | `str` | `description` | At most 0x7f bytes. |
|  | `irc_server_len` | `str` | `irc_server` | At most 0x7f bytes. `host:port`; if there is no port, the client adds `:6667`. <!-- [S client `FUN_080823a0`] --> |
|  | `irc_channel_len` | `str` | `irc_channel` | At most 0x3f bytes. If the name has no channel prefix, the client adds `#`. <!-- [S] --> |

The strings follow in the order that the table shows. <!-- [S `FUN_08059be8`, `FUN_08059944`, `FUN_08059e24`] -->

In
[217 Create Chat](messages/chat.md#m217) and
[220 Set Chat](messages/chat.md#m220),
the server reads the key, the three class bitmaps, the flags, the four lengths
at 0x2a to 0x2d, and the strings. The name must not be empty.
[217 Create Chat](messages/chat.md#m217) picks a new random chat ID of at least
2, and [220 Set Chat](messages/chat.md#m220) finds the chat by its ID.
For [219 Chat Info](messages/chat.md#m219), the server clears the 0x30-byte
header and fills in the same fields. It never reads or writes `ignored_08`,
`ignored_20`, or `ignored_2e`. <!-- [S `FUN_08059944`, `FUN_08059e24`,
`FUN_08059be8`] -->

The client's chat editor also clears the header. It writes the chat ID (0 for a
new chat), the class bitmaps, the flags, and the lengths, and leaves the key at
0. So the client makes each chat with key 0, and its [220 Set
Chat](messages/chat.md#m220) sets the key to 0 again. The editor has two check
boxes, and it never sets bit 0. The first check box sets bit 1 and the second
sets bit 2. <!-- [S client `FUN_080823a0`, `FUN_080846b0`] --> The editor's
window lists Name, Description, Voice Chat, Interview Mode, IRC Server, and
Channel in the same order as the editor's fields for them. So bit 1 is Voice
Chat and bit 2 is Interview Mode. <!-- [S client `0x08141c6c`] --> The server
uses only bits 0 and 1. With bit 2, the client writes no join, departure, or
nick change lines in the chat window. <!-- [S client `FUN_08082fe4`,
`FUN_08083208`, `FUN_08056004`] -->

`captures/linux-chat-rooms.pcapng` frames 42 to 62 and 85 hold zeros in all
three unused ranges and in the key. <!-- [O] -->

The two IRC strings make the chat an IRC gateway. The client's chat editor calls
them Make IRC Gateway: IRC Server, Channel. The server only stores them. Each
client that joins the chat opens its own connection to the IRC server and joins
the channel, with a nick made from the user's nick (at most 9 characters). The
client's IRC sender sends a line that starts with `/` as an IRC command, and a
line that starts with `\` as raw IRC. How a chat window divides text between KDX
and IRC is not traced. <!-- [I] --> The client answers CTCP VERSION with "Unholy
Haxial KDX/IRC Client". <!-- [S client `FUN_08082b90`, `FUN_0809767c`,
`FUN_08097c30`, `FUN_08097f78`] --> So the IRC bridge is in the client. Server
1.620 has no IRC code.

A new server starts with three chats: <!-- [S `FUN_08058140`] -->

1. Public Chat, "For all users"
2. Voice Chat, with the voice flag
3. Admin Lounge, "For the administrators only!", for class 0 only

Each time the server starts, there is a chance of 10 in 300 that it sets the
topic of Public Chat to one of ten joke lines, from a made-up user such as
`Kevin`, `A. Beaver`, or `Diskartes`.

Chat 1, Public Chat, always exists and cannot be deleted. Privilege bit 0
overrides the class bitmaps.
