# News messages

For hex and field notation, see [Conventions](../README.md#conventions).

Message types [600 to 614](#m600) manage newsgroups and their messages.

## <a id="m600"></a>600 Create Newsgroup
Initiator: Client. Privilege: Create/Modify Newsgroups (73).
<!-- [S `FUN_0805c8f8`, client `FUN_08089034`;
O `captures/linux-accounts-news.pcapng` frames 58 to 63] -->

The client makes or changes a group, and then loads the list again:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 600 Create Newsgroup
    S->>C: 1 Status (success 0x258)
    C->>S: 605 Get Newsgroup List
    S->>C: 606 Newsgroup List
```

Struct `CreateNewsgroup` (dynamic):<a id="sCreateNewsgroup"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`NewsgroupInfo`](#sNewsgroupInfo) | `group` |  |

Struct `NewsgroupInfo` (dynamic):<a id="sNewsgroupInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `group_id` |  |
| 0x04 | 12 | `u8[12]` | `ignored_04` | Unused. 0. <!-- [S `FUN_0805cc24`, client `FUN_08089034`] --> |
| 0x10 | 8 | `u64` | `time` | The time of the last post. [611 Post News Message](#m611) sets it. <!-- [S `FUN_0805d758`] --> |
| 0x18 | 4 | `u32` | `read_classes` | A class bitmap, with class 0 in the top bit. `ffffffff`. |
| 0x1c | 4 | `u32` | `post_classes` | The same. `ffffffff`. |
| 0x20 | 4 | `u8[4]` | `ignored_20` | Unused. `01 00 00 00` for General News. The client sends 0. <!-- [S `FUN_080535b4`, client `FUN_08089034`; O] --> |
| 0x24 | 12 | `u8[12]` | `ignored_24` | Unused. 0. <!-- [S `FUN_0805cc24`, client `FUN_08089034`] --> |
| 0x30 | 2 | `u16` | `message_count` | The number of messages in the group. <!-- [S `FUN_0805cc24`] --> |
| 0x32 | 2 | `u16` | `size_limit_kib` | The archive size in KiB, clamped to 4 to 1024. 0x32 (50 KiB) by default. <!-- [S `FUN_0805c8f8`] --> |
| 0x34 | 8 | `u8[8]` | `ignored_34` | Unused. 0. <!-- [S `FUN_0805cc24`, client `FUN_08089034`] --> |
| 0x3c | 1 | `u8` | `name_len` |  |
| 0x3d | 1 | `u8` | `description_len` |  |
| 0x3e | 2 | `u8[2]` | `ignored_3e` | Unused. 0. <!-- [S `FUN_0805cc24`, client `FUN_08089034`] --> |
| 0x40 | `name_len` | `str` | `name` | `General News`. At most 0x3f bytes. |
|  | `description_len` | `str` | `description` | At most 0x7f bytes. |

The strings follow in the order that the table shows. <!-- [S `FUN_0805c8f8`, `FUN_0805cc24`, `FUN_0805ce60`] -->

The request is a [603 Newsgroup Info](#m603) record, which this section defines
as `NewsgroupInfo`. The server ignores the ID at 0x00, and picks one. If it
succeeds, the reply is [1 Status](status.md#m1) 0x258, and the server writes a
history record.

The server checks the request in this order: <!-- [S `FUN_0805c8f8`] -->

1. A payload shorter than 0x40 bytes, or than 0x40 bytes and its strings, gets
   0x10002.
2. An empty name gets 0x10002.

The server counts up from a stored value until it finds an unused group ID. On
a new server, the first new group gets ID 2. <!-- [S `FUN_0805c8f8`] [O frame 63] -->
The value comes from the news file, and making a group does not change it. Thus
the ID of a deleted group can go to a new one, but ID 1 of a new server's own
group never does. <!-- [S `FUN_0805c8f8`, `FUN_0805e324`, `FUN_0805e790`] -->

The server keeps the two bitmaps at 0x18 and 0x1c, the 4 bytes at 0x20, and the
archive size, clamped to 4 to 1024 KiB. It cuts the name to 0x3f bytes and the
description to 0x7f bytes. The new group has no messages and time 0, and its
last message ID is 1, so its first post gets ID 2. Then the server saves the
newsgroups. <!-- [S `FUN_0805c8f8`] -->

The client's editor has Name, Description, Archive Size, and the class access
list. It sends [600 Create Newsgroup](#m600) or [604 Set Newsgroup](#m604), and
then [605 Get Newsgroup List](#m605).

Both ends clear the 0x40 bytes before the strings, and then fill in only the
fields that have names. <!-- [S `FUN_0805cc24`, client `FUN_08089034`] --> The
client sends 0 for the time and the message count, and the server ignores
them. <!-- [S `FUN_0805c8f8`, `FUN_0805ce60`] --> No reader looks at 0x04, 0x20,
0x24, 0x34, or 0x3e: neither the server's handlers for [600 Create
Newsgroup](#m600) and [604 Set Newsgroup](#m604), nor the client's reader of
[603 Newsgroup Info](#m603), which reads only the ID, the two class bitmaps, the
archive size, and the strings. <!-- [S `FUN_0805c8f8`, `FUN_0805ce60`, client
`FUN_080898d0`] -->

The server keeps the 4 bytes at 0x20 with the group, saves them to the news
file, and sends them back in [603 Newsgroup Info](#m603), but it never reads
them. <!-- [S `FUN_0805c8f8`, `FUN_0805e790`, `FUN_0805cc24`] --> Only the read
bitmap at 0x18 chooses who gets [613 News Message
Posted](#m613). <!-- [S `FUN_0805c87c`] --> The General News group of a new
server holds the integer 1 there, in the host's byte order, so `01 00 00 00` on
Linux. <!-- [S `FUN_080535b4`; O `captures/linux-first-connect.pcapng` frame
134] --> The client sends 0, so [604 Set Newsgroup](#m604) from the client
clears it. <!-- [S client `FUN_08089034`] --> Client 1.600 for Windows sends 0
too. <!-- [S client `FUN_004347c0`] -->

Frame 58 makes `test newsgroup`, with the description `desc`, archive size
0x1a4, and read and post classes `80000000`, so Administrator only. It is 82
bytes with no padding, and the ID, time, message count, and the bytes at 0x20
are all 0. The server gives it ID 2 (frame 63). <!-- [O] --> `NewsgroupInfo`
encodes [600 Create Newsgroup](#m600), [603 Newsgroup Info](#m603), and [604 Set
Newsgroup](#m604) again byte for byte (test `linux_accounts_news`).

When the stored messages of a group reach 1.5 times the archive size, the server
moves the oldest ones into a file under `News Archives`, named for the
group. <!-- [S `FUN_0805ed88`] --> It takes messages from the oldest until the
ones it took fill the archive size, so the last one it takes can pass the
size. The size of a message is its record, padded to a multiple of 4. The
server checks after each [611 Post News Message](#m611). <!-- [S `FUN_0805ed88`] -->

The server keeps all the groups and their messages in one file. It reads the
file when it starts, and it writes the whole file again after each change to a
group or its messages. <!-- [S `FUN_0805e324`, `FUN_0805e790`] -->

A new server starts with one group: General News (1), with the read and post
bitmaps `ffffffff`, `01 00 00 00` at 0x20, and an archive size of 50 KiB. It
holds one message, ID 1, from the poster and login `KDX` with the subject
`Welcome`, and the group's next post gets ID 2. <!-- [S `FUN_080535b4`] -->

## <a id="m601"></a>601 Delete Newsgroup
Initiator: Client. Privilege: Create/Modify Newsgroups (73).
<!-- [S `FUN_0805caf4`;
O `captures/linux-accounts-news.pcapng` frames 81 to 84] -->

If it succeeds, the reply is [1 Status](status.md#m1):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 601 Delete Newsgroup
    S->>C: 1 Status (success 0x259)
```

Struct `DeleteNewsgroup` (4 bytes):<a id="sDeleteNewsgroup"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `group_id` | As `NewsgroupId` encodes it. <!-- [O frame 81] --> |

A payload shorter than 4 bytes gets [1 Status](status.md#m1) 0x10002, and an
unknown group gets 0x1000c. If it succeeds, the reply is [1
Status](status.md#m1) 0x259 (frame 84), and the server writes history record
0x259. The group's messages go with it, and no user gets a notice. Then the
server saves the newsgroups. <!-- [S `FUN_0805caf4`] -->

## <a id="m602"></a>602 Get Newsgroup
Initiator: Client. Privilege: Create/Modify Newsgroups (73). 76 bytes as
seen. <!-- [S `FUN_0805cc24`; O `captures/linux-accounts-news.pcapng` frames 68
to 69] -->

The reply is [603 Newsgroup Info](#m603):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 602 Get Newsgroup
    S->>C: 603 Newsgroup Info
```

Struct `GetNewsgroup` (4 bytes):<a id="sGetNewsgroup"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `group_id` | No padding. `NewsgroupId` encodes it. <!-- [O `captures/linux-accounts-news.pcapng` frame 68; O `captures/linux-first-connect.pcapng` frame 130] --> |

A payload shorter than 4 bytes gets [1 Status](status.md#m1) 0x10002, and an
unknown group gets 0x1000c. <!-- [S `FUN_0805cc24`] -->

## <a id="m603"></a>603 Newsgroup Info
Initiator: Server. Reply to [602 Get Newsgroup](#m602).

The reply is the `NewsgroupInfo` record of [600 Create Newsgroup](#m600), with
no padding. Frame 69 of `captures/linux-accounts-news.pcapng` is 82 bytes, for
the 14-byte name `test newsgroup` and the description `desc`. <!-- [O] --> The
server fills in the group ID, the time of the last post, the two bitmaps, the
4 bytes at 0x20, the message count, the archive size, the name, and the
description. The other bytes are 0. <!-- [S `FUN_0805cc24`] -->

Struct `NewsgroupInfoReply` (dynamic):<a id="sNewsgroupInfoReply"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`NewsgroupInfo`](#sNewsgroupInfo) | `group` |  |

[607 Get News Messages](#m607) and [611 Post News Message](#m611) check the read
and post class bitmaps. <!-- [S] -->

## <a id="m604"></a>604 Set Newsgroup
Initiator: Client. Privilege: Create/Modify Newsgroups (73).
<!-- [S `FUN_0805ce60`;
O `captures/linux-accounts-news.pcapng` frames 71 to 74] -->

The request is a [603 Newsgroup Info](#m603) record, with the group ID at 0x00.

Struct `SetNewsgroup` (dynamic):<a id="sSetNewsgroup"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`NewsgroupInfo`](#sNewsgroupInfo) | `group` |  |

If it succeeds, the reply is [1 Status](status.md#m1) 0x25c (frame 74). Frame 71
renames group 2 to `Lab Group`, with the description `edited description` and
archive size 0x32. It is 91 bytes, with no padding. <!-- [O] -->

The server checks the record as [600 Create Newsgroup](#m600) does. Then an
unknown group gets 0x1000c. The server changes the two bitmaps, the 4 bytes at
0x20, the archive size, the name, and the description, with the same clamp and
cuts, and keeps the messages and the time. Then it saves the newsgroups.
<!-- [S `FUN_0805ce60`] -->

## <a id="m605"></a>605 Get Newsgroup List
Initiator: Client. Privilege: View News (70).
<!-- [S `FUN_0805d038`; O `captures/linux-accounts-news.pcapng` frame 55] -->

The newsgroup list is one request and one reply:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 605 Get Newsgroup List
    S->>C: 606 Newsgroup List
```

No payload.

The list holds each group that the user's class may read or post to. A user
with Create/Modify Newsgroups (73) sees every group. <!-- [S `FUN_0805d038`] -->

## <a id="m606"></a>606 Newsgroup List
Initiator: Server. Reply to [605 Get Newsgroup List](#m605).

The payload is a u32 count, then one entry for each group, each padded to a
multiple of 4:

Struct `NewsgroupList` (dynamic):<a id="sNewsgroupList"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `groups_count` |  |
| 0x04 | `groups_count` | [`NewsgroupEntry`](#sNewsgroupEntry)`[]` | `groups` |  |

Struct `NewsgroupEntry` (dynamic):<a id="sNewsgroupEntry"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `time` | The time of the last post. <!-- [S `FUN_0805d038`, `FUN_0805d758`] --> |
| 0x08 | 4 | `u32` | `group_id` |  |
| 0x0c | 4 | `u8[4]` | `ignored_0c` | Unused. 0. |
| 0x10 | 2 | `u16` | `message_count` | The number of messages in the group. <!-- [S `FUN_0805d038`; O] --> |
| 0x12 | 4 | `u8[4]` | `ignored_12` | Unused. 0. |
| 0x16 | 1 | `u8` | `name_len` |  |
| 0x17 | 1 | `u8` | `description_len` | <!-- [S `FUN_0805d038`; O] --> |
| 0x18 | `name_len` | `str` | `name` | `General News` |
|  | `description_len` | `str` | `description` |  |
|  | pad4 | `u8[]` | `padding` | Padding to a multiple of 4. 0. |

The server builds the list in a buffer that it clears first, and writes only
the named fields, so the bytes at 0x0c and 0x12 and the padding are always
0. <!-- [S `FUN_0805d038`] --> The client reads the group ID, the message count,
and the strings, and not the time or the bytes at 0x0c and 0x12. <!-- [S client
`FUN_08089bb4`] -->

In `captures/linux-accounts-news.pcapng`, the count is 3 for General News in
frames 56 and 105, and [608 News Messages](#m608) in frame 108 lists three
messages, with IDs 1, 6, and 7. So it is a count, not the highest ID. In
`captures/kdx-news.pcapng`, it changes between 1 and 2 as messages are posted
and deleted (frames 59, 321, and 460). The description length is 4 for `desc`
(`captures/linux-accounts-news.pcapng` frame 63), and 0x12 for `edited
description` (frame 76). <!-- [O] -->

The strings follow in the order that the table shows. <!-- [S `FUN_0805d038`] -->

## <a id="m607"></a>607 Get News Messages
Initiator: Client. <!-- [S `FUN_0805d2e8`; O] -->

A group's messages are one request and one reply:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 607 Get News Messages
    S->>C: 608 News Messages
```

Struct `GetNewsMessages` (4 bytes):<a id="sGetNewsMessages"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `group_id` | `NewsgroupId` encodes it. <!-- [O `captures/kdx-news.pcapng` frame 76; O `captures/linux-accounts-news.pcapng` frames 65, 78, 107] --> |

## <a id="m608"></a>608 News Messages
Initiator: Server. Reply to [607 Get News Messages](#m607).

Struct `NewsMessages` (dynamic):<a id="sNewsMessages"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `group_id` |  |
| 0x04 | 4 | `u32` | `permissions` | 1 post, 2 delete any message, 4 read. 7 for admin, and 4 for guest. |
| 0x08 | 4 | `u8[4]` | `ignored` | Unused. 0. <!-- [S `FUN_0805f09c`, client `FUN_08089f4c`] --> |
| 0x0c | 4 | `u32` | `messages_count` |  |
| 0x10 | `messages_count` | [`NewsMessage`](#sNewsMessage)`[]` | `messages` | Each as in [610 News Message](#m610). |

Struct `NewsMessage` (dynamic):<a id="sNewsMessage"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `time` | The time of the post. |
| 0x08 | 4 | `u32` | `group_id` |  |
| 0x0c | 4 | `u32` | `message_id` |  |
| 0x10 | 8 | `u8[8]` | `ignored_10` | Unused. 0. <!-- [S `FUN_0805d758`, client `FUN_08089f4c`] --> |
| 0x18 | 2 | `u16` | `body_len` |  |
| 0x1a | 2 | `u8[2]` | `ignored_1a` | Unused. 0. <!-- [S `FUN_0805d758`, client `FUN_08089f4c`] --> |
| 0x1c | 1 | `u8` | `poster_len` |  |
| 0x1d | 1 | `u8` | `login_len` |  |
| 0x1e | 1 | `u8` | `subject_len` |  |
| 0x1f | 1 | `u8` | `ignored_1f` | Unused. 0. <!-- [S `FUN_0805d758`, client `FUN_08089f4c`] --> |
| 0x20 | `poster_len` | `str` | `poster` | The poster's nick. `KDX`. |
|  | `login_len` | `str` | `login` | `KDX`, and `admin` in `captures/kdx-news.pcapng` frame 138. <!-- [S `FUN_0805d758`; O] --> |
|  | `subject_len` | `str` | `subject` | `Welcome` |
|  | `body_len` | `str` | `body` | 0x82c |
|  | pad4 | `u8[]` | `padding` | Padding to a multiple of 4. Uninitialized memory, or 0. |

The strings come in the order poster, login, subject, body, but the body length
comes before the other three. <!-- [S `FUN_0805d758`; O `captures/kdx-news.pcapng` frame 138] -->

The server computes the permissions from the user's privileges and the group's
class bitmaps. <!-- [S `FUN_0805d2e8`; O `captures/kdx-news.pcapng` frames 77,
204] --> If the user can post but not read, the reply is only the 16-byte
header, with permissions 1 and count 0, and the server writes no history
record. When it sends the messages, it writes history record 0x25f. <!-- [S] -->

The server checks the request in this order: <!-- [S `FUN_0805d2e8`] -->

1. A payload shorter than 4 bytes gets [1 Status](status.md#m1) 0x10002.
2. An unknown group gets 0x1000c.
3. A user whose class is in neither the read nor the post bitmap gets 0x10014.
   Override (0) counts as the read class.

A user with Override gets permissions 7. For another user who may read, the
permissions are 4, with 1 added if the user has Post News (71) and the class
may post, and 2 if the user has Delete News Messages (72). <!-- [S `FUN_0805d2e8`] -->

The messages are the group's stored records, oldest first. Unless the user has
See Logins In News (74), the server leaves out each login and sets its length
to 0. <!-- [S `FUN_0805f09c`] -->

The server sets the u32 at 0x08 to 0, and the client does not read
it. <!-- [S `FUN_0805f09c`, client `FUN_08089f4c`] --> The client reads only the
low byte of the permissions. <!-- [S client `FUN_08089f4c`] -->

When the server stores a post, it clears the first 0x20 bytes of the record and
then fills in the named fields, so 0x10, 0x1a, and 0x1f are always 0. The
General News message of a new server is made in the same way. <!-- [S
`FUN_0805d758`, `FUN_080535b4`] --> The client's readers of [608 News
Messages](#m608) and [610 News Message](#m610) read the time, the message ID,
the lengths, and the strings, and not those bytes. The reader of [610 News
Message](#m610) also reads the group ID. <!-- [S client `FUN_08089f4c`,
`FUN_0808a300`] -->

The server does not clear the padding after a stored record: it is the old
contents of the group's message buffer, which grows by `realloc`. <!-- [S
`FUN_0805d758`, `FUN_0808e010`] --> A user with See Logins In News (74) gets the
stored records as they are, padding too, such as `a~` after the body in
`captures/linux-first-connect.pcapng` frame 100. <!-- [S `FUN_0805f09c`,
`FUN_0805d54c`; O] --> For another user, the server copies each record without
the login. In [608 News Messages](#m608), the new padding is uninitialized
memory too, but in [610 News Message](#m610) it is 0. <!-- [S `FUN_0805f09c`,
`FUN_0805f230`] --> So ignore the padding. `NewsMessage::padding` keeps it, so
that a record encodes again byte for byte.

## <a id="m609"></a>609 Get News Message
Initiator: Client. <!-- [S `FUN_0805d54c`; O] -->

The client reads one message with [609 Get News Message](#m609), and the reply
is [610 News Message](#m610):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 609 Get News Message
    S->>C: 610 News Message
```

`NewsMessageId` encodes the request: <!-- [O `captures/kdx-news.pcapng` frame
137; O `captures/linux-first-connect.pcapng` frames 99, 112] -->

Struct `GetNewsMessage` (8 bytes):<a id="sGetNewsMessage"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `group_id` |  |
| 0x04 | 4 | `u32` | `message_id` |  |

[609 Get News Message](#m609) does not reset the idle timer.

The server checks the request in this order: <!-- [S `FUN_0805d54c`] -->

1. A payload shorter than 8 bytes gets [1 Status](status.md#m1) 0x10002.
2. An unknown group gets 0x1000c.
3. A user whose class may not read gets 0x10014, unless the user has Override
   (0).
4. An unknown message gets 0x1000c.

As in [608 News Messages](#m608), the login is left out unless the user has See
Logins In News (74). <!-- [S `FUN_0805d54c`] -->

## <a id="m610"></a>610 News Message
Initiator: Server. Reply to [609 Get News Message](#m609).

The payload is one news message record, the `NewsMessage` of [608 News
Messages](#m608), padded to a multiple of 4:

Struct `NewsMessageReply` (dynamic):<a id="sNewsMessageReply"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`NewsMessage`](#sNewsMessage) | `message` |  |

## <a id="m611"></a>611 Post News Message
Initiator: Client. Privilege: Post News (71). Unless the user has privilege 0,
the user's class must also be in the group's post classes. <!-- [S
`FUN_0805d758`; O `captures/kdx-news.pcapng` frames 181, 182] --> Part of the
[news posting sequence](../sequences.md#posting-news).

A post gets no reply. Each user whose class can read the group, the poster too,
gets [613 News Message Posted](#m613):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    participant O as Client
    C->>S: 611 Post News Message
    S-->>C: 613 News Message Posted
    S-->>O: 613 News Message Posted
```

Struct `PostNewsMessage` (dynamic):<a id="sPostNewsMessage"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `group_id` |  |
| 0x04 | 8 | `u8[8]` | `ignored_04` | Unused. 0. <!-- [S `FUN_0805d758`, client `FUN_0808889c`; O] --> |
| 0x0c | 2 | `u16` | `body_len` |  |
| 0x0e | 1 | `u8` | `subject_len` |  |
| 0x0f | 1 | `u8` | `ignored_0f` | Unused. 0. <!-- [S `FUN_0805d758`, client `FUN_0808889c`; O] --> |
| 0x10 | `subject_len` | `str` | `subject` | The server keeps at most 0x80 bytes. |
|  | `body_len` | `str` | `body` | Lines end in LF; see below. The server keeps at most 0x4000 bytes. |
|  | rest | `u8[]` | `rest` | Any bytes after the body. |

The subject comes before the body, but the body length comes first. <!-- [S
`FUN_0805d758`] -->

A LF separates two lines of the body, as in the first message of a new Server
1.620. <!-- [O `captures/linux-first-connect.pcapng` frame 127] -->
Client 1.620 beta 5 sends LF too. <!-- [O `captures/kdx-daemon-gui.pcapng` frame 97] -->

The client clears the 0x10 bytes before the strings, and then fills in the group
ID and the two lengths, so 0x04 to 0x0b and 0x0f are 0. The server reads only
the group ID, the lengths, and the strings. <!-- [S client `FUN_0808889c`,
`FUN_0805d758`] --> Every captured post has 0 there. <!-- [O] -->

Client 1.620 beta 5 for Linux sends the request with no padding: 39, 18, and 23
bytes in `captures/linux-first-connect.pcapng` frames 94, 107, and 115, and 66
bytes in `captures/linux-text-encoding.pcapng` frame 319. <!-- [O] -->
`kdx-proto` encodes it in the same way. Earlier posts from the `kdx` CLI, in
`captures/kdx-news.pcapng` frames 32 and 112, were padded to a multiple of 4
with zeros. The server accepted them with [613 News Message Posted](#m613) in
frames 35 and 115. <!-- [O] -->

If the post succeeds, there is no reply (frames 356 to 361). The server stores a
[610 News Message](#m610) record, with the user's nick and login, under the
group's next message ID. Then it sends [613 News Message Posted](#m613) to each
user whose class can read the group, the poster too. An unknown group gets
0x1000c (frame 160), and a guest gets 0x10014 (frame 182). <!-- [O] -->

The server checks the request in this order: <!-- [S `FUN_0805d758`] -->

1. A payload shorter than 0x10 bytes, or than 0x10 bytes and its strings, gets
   0x10002.
2. An unknown group gets 0x1000c.
3. A user whose class may not post gets 0x10014, unless the user has Override
   (0).

The message ID is one more than the group's last, and never 0. IDs are not
used again after a delete. The message and the group both get the current time.
The login is at most 0x40 bytes. [613 News Message Posted](#m613) also goes to
users with Override. Then the server archives old messages if it must, and
saves the newsgroups. <!-- [S `FUN_0805d758`] [S `FUN_0805c87c`] -->

## <a id="m612"></a>612 Delete News Message
Initiator: Client. <!-- [S `FUN_0805db44`; O] -->

A delete gets no reply. All users get [614 News Message Deleted](#m614):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    participant O as Client
    C->>S: 612 Delete News Message
    S-->>C: 614 News Message Deleted
    S-->>O: 614 News Message Deleted
```

`NewsMessageId` encodes the request: <!-- [O
`captures/linux-first-connect.pcapng` frame 102; O `captures/kdx-news.pcapng`
frames 225, 406] -->

Struct `DeleteNewsMessage` (8 bytes):<a id="sDeleteNewsMessage"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `group_id` |  |
| 0x04 | 4 | `u32` | `message_id` |  |

Unless the user has privilege 0, the user's class must be in the group's read
classes. Without Delete News Messages (72), a user can delete only the group's
last message, and only if they posted it: the login at 0x1d must match. If not,
the reply is [1 Status](status.md#m1) 0x10014. <!-- [O
`captures/kdx-news.pcapng` frame 226] a guest -->

The request needs no privilege. A payload shorter than 8 bytes gets 0x10002. A
user logged in as `guest` cannot delete a message as its poster, even when the
logins match; the comparison probably ignores case. <!-- [S `FUN_0805db44`] -->

If the delete succeeds, there is no reply. The server sends [614 News Message
Deleted](#m614) to all users (frames 409 to 411). An unknown group or message
gets no reply, and no [614 News Message Deleted](#m614) (frame 435).

## <a id="m613"></a>613 News Message Posted
Initiator: Server. It follows a successful
[611 Post News Message](#m611). <!-- [S; O] -->

Struct `NewsMessageChange` (12 bytes):<a id="sNewsMessageChange"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `group_id` |  |
| 0x04 | 4 | `u32` | `message_id` | The message that was posted or deleted. |
| 0x08 | 4 | `u32` | `message_count` | The number of messages in the group after the change. |

## <a id="m614"></a>614 News Message Deleted
Initiator: Server. It goes to all users after a
[612 Delete News Message](#m612). <!-- [S; O] -->

The layout is the same as [613 News Message Posted](#m613):

Struct `NewsMessageDeleted` (12 bytes):<a id="sNewsMessageDeleted"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 12 | [`NewsMessageChange`](#sNewsMessageChange) | `change` | The message ID is that of the deleted message. |
