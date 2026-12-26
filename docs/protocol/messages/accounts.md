# Account messages

For hex and field notation, see [Conventions](../README.md#conventions).

Message types [502 to 551](#m502) manage accounts, user classes, privileges, and
passwords.

Each request first checks the privilege on its `Initiator:` line. A user
without it gets [1 Status](status.md#m1) 0x10014. <!-- [S `FUN_080552b8`,
`FUN_080553c8`, `FUN_0805572c`, `FUN_08055928`, `FUN_08055d50`, `FUN_08055e98`,
`FUN_08055ff4`, `FUN_080566bc`, `FUN_08056a04`] --> The other errors of a
request come in the order that its section lists them.

## <a id="m502"></a>502 Get Account Class
Initiator: Client. Privilege: View Accounts (50). <!-- [S `FUN_080552b8`; O] -->

The client reads a class with [502 Get Account Class](#m502), and the server
replies with [503 Account Class Info](#m503):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 502 Get Account Class
    S->>C: 503 Account Class Info
```

Struct `AccountClassIndex` (1 bytes):<a id="sAccountClassIndex"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 1 | `u8` | `class_index` |  |

These are the errors: <!-- [S `FUN_080552b8`] -->

- 0x10002 for an empty request.
- 0x1000c for a class that does not exist.

## <a id="m503"></a>503 Account Class Info
Initiator: Server. Reply to [502 Get Account Class](#m502).

The payload is the stored class record, padded to a multiple of 4:

Struct `AccountClassInfo` (dynamic):<a id="sAccountClassInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 16 | [`Privileges`](../privileges.md#sPrivileges) | `privileges` | See [privileges.md](../privileges.md). |
| 0x10 | 8 | `u64` | `modified` | When the class was last saved. The client shows it as Modified. <!-- [S `FUN_080553c8`, client `FUN_0805c398`] --> |
| 0x18 | 13 | `u8[13]` | `ignored_18` | 0 as sent. No reader looks at them. <!-- [S `FUN_080553c8`, client `FUN_0805c398`] --> |
| 0x25 | 1 | `u8` | `flood_protection` | Commands per 2 minutes; see [Flood ban](../sequences.md#flood-ban) and the defaults below. |
| 0x26 | 2 | `u16` | `speed_limit` | KiB per second for each download, unless the user has Ignore Speed Limits (26). 0 means no limit. <!-- [S `FUN_08054900`, `FUN_08052440`] --> |
| 0x28 | 8 | `u8[8]` | `ignored_28` | 0 as sent. No reader looks at them. <!-- [S `FUN_080553c8`, client `FUN_0805c398`] --> |
| 0x30 | 1 | `u8` | `class_index` | 0, 2 |
| 0x31 | 3 | [`Color`](../encodings.md#sColor) | `color` | The [color](../encodings.md#colors) of the class's users, unless an account has Color Overrides Class (3). <!-- [S `FUN_08054900`] --> |
| 0x34 | 1 | `u8` | `name_len` |  |
| 0x35 | 1 | `u8` | `comments_len` |  |
| 0x36 | 1 | `u8` | `editor_login_len` |  |
| 0x37 | 1 | `u8` | `ignored_37` | 0 as sent. No reader looks at it. <!-- [S `FUN_080553c8`, client `FUN_0805c398`] --> |
| 0x38 | `name_len` | `str` | `name` |  |
|  | `comments_len` | `str` | `comments` | The Comments box of the client's class window. Stored as given. <!-- [S `FUN_080553c8`, client `FUN_0805c398`] --> |
|  | `editor_login_len` | `str` | `editor_login` | The server sets it on [504 Set Account Class](#m504). The client shows it as Last Modified By. <!-- [S `FUN_080553c8`, client `FUN_0805c398`] --> |
|  | pad4 | `u8[]` | `padding` |  |

The strings follow in the order that the table shows. <!-- [S `FUN_080553c8`] -->

The default flood protection is 0x50 (Relaxed) for Administrator, and 0x28
(Strict) for Guest. <!-- [S] --> It is 0x3c (Average) for User, which [504 Set
Account Class](#m504) sets to 0x14 (Very Strict) in
`linux-accounts-folder-access` frame 43. The default color is `ff 00 00` for
Administrator, and 0 for Guest. <!-- [O] -->

The padding after the strings holds old bytes, such as `@` and `.` in the lab.
<!-- [O] --> The server stores each record padded to a multiple of 4, but it
writes only up to the end of the editor login. When it inserts or resizes a
record in its store, the bytes after that keep what was there before.
<!-- [S `FUN_080553c8`, `FUN_08054394`, `FUN_0808e010`, `FUN_0808e590`] --> These old
bytes are the one non-zero byte in the last 3 of some replies, such as
`linux-accounts-news` frame 18 and `probe` frame 196 at 0x3d, and `probe` frame
193 at 0x45. <!-- [O] --> The client does not read the padding. `kdx-proto`
keeps it on a round trip.

## <a id="m504"></a>504 Set Account Class
Initiator: Client. Privilege: Modify Accounts (52). <!-- [S `FUN_080553c8`; O] -->

The server answers with [1 Status](status.md#m1):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 504 Set Account Class
    S->>C: 1 Status (success 0x1f8)
```

The request is a [503 Account Class Info](#m503) record of at least 0x38 bytes,
with the class index at 0x30.

Struct `SetAccountClass` (dynamic):<a id="sSetAccountClass"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`AccountClassInfo`](#sAccountClassInfo) | `class` |  |

Client 1.620 for Linux sends it with no padding, with the time and the ignored
bytes 0, and with the editor login empty. <!-- [S client `FUN_0805b518`] --> It is 69 bytes for Administrator
(`captures/linux-catalog-volumes.pcapng` frames 40 and 59), and 61 bytes for
Guest (`captures/linux-accounts-news.pcapng` frames 20 and 30).

These are the errors: <!-- [S `FUN_080553c8`] -->

- 0x10002 if the request is shorter than 0x38 bytes, or if the name and the
  second string run past its end. The server does not count the editor login.
- 0x640005 if the class would have a privilege that the requester does not
  have. This is the check of [507 Create Account](#m507), on the class's
  privileges alone. <!-- [S `FUN_080551b0`] -->
- 0x1000c for a class that does not exist.

The server stores a new record for the class: the privileges, the flood
protection, the speed limit, and the color from the request, the name
[filtered](../encodings.md#filtered-text), and the second string as given. It
sets the time at 0x10 to now, and the editor to the requester's login, cut to
0x40 bytes. <!-- [S `FUN_080553c8`] --> The reply is [1 Status](status.md#m1)
0x1f8 (frames 43 and 62), and the history record 0x1f8 holds the old class
name. Each user of the class who is logged in gets the
[account change](#account-changes) at once. <!-- [S `FUN_080553c8`,
`FUN_08054900`] -->

## <a id="m505"></a>505 Get Account Class List
Initiator: Client. Privilege: View Folder Access (27), Create/Modify Chats
(37), View Accounts (50), or Create/Modify Newsgroups (73). Any one of them is
enough, because all class list editors use this message. <!-- [S
`FUN_0805572c`; O] -->

The class list is one request and one reply:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 505 Get Account Class List
    S->>C: 506 Account Class List
```

No payload.

Client 1.620 for Linux and `kdx-client` send an empty request.

## <a id="m506"></a>506 Account Class List
Initiator: Server. Reply to [505 Get Account Class List](#m505).

The payload is a u32 count (12 classes in the lab), then one record for each
class, padded to a multiple of 4 with zeros. A record is the [503 Account Class
Info](#m503) record without the 8 bytes at 0x28 and the editor login. The server
fills in only the privileges, the time, the index, the color, and the name.
<!-- [O `captures/probe.pcapng` frame 46] port 50770; [S `FUN_0805572c`] --> The
client adds the comments length to the size of each record, so a record can hold
comments after the name, but the server never sends them. <!-- [S client
`FUN_0805bfa4`] -->

Struct `AccountClassList` (dynamic):<a id="sAccountClassList"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `classes_count` |  |
| 0x04 | `classes_count` | [`AccountClassListEntry`](#sAccountClassListEntry)`[]` | `classes` |  |

Struct `AccountClassListEntry` (dynamic):<a id="sAccountClassListEntry"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 16 | [`Privileges`](../privileges.md#sPrivileges) | `privileges` |  |
| 0x10 | 8 | `u64` | `modified` |  |
| 0x18 | 13 | `u8[13]` | `ignored_18` | 0 as sent. <!-- [S `FUN_0805572c`] --> |
| 0x25 | 1 | `u8` | `flood_protection` | 0 in this list. <!-- [S `FUN_0805572c`] --> |
| 0x26 | 2 | `u16` | `speed_limit` | 0 in this list. <!-- [S `FUN_0805572c`] --> |
| 0x28 | 1 | `u8` | `class_index` | 0 to 11, in list order. The client uses the position in the list instead. <!-- [S client `FUN_0805bfa4`] --> |
| 0x29 | 3 | [`Color`](../encodings.md#sColor) | `color` | `ff 00 00` for Administrator, `00 00 ff` for User, and 0 for the others. |
| 0x2c | 1 | `u8` | `name_len` |  |
| 0x2d | 1 | `u8` | `comments_len` | 0 as sent. <!-- [S `FUN_0805572c`] --> |
| 0x2e | 1 | `u8` | `ignored_2e` | 0 as sent. No reader looks at it. <!-- [S `FUN_0805572c`, client `FUN_0805bfa4`] --> |
| 0x2f | 1 | `u8` | `ignored_37` | Byte 0x2f here. 0 as sent. No reader looks at it. <!-- [S `FUN_0805572c`, client `FUN_0805bfa4`] --> |
| 0x30 | `name_len` | `str` | `name` |  |
|  | `comments_len` | `str` | `comments` | Empty as sent. The client skips it. <!-- [S client `FUN_0805bfa4`] --> |
|  | pad4 | `u8[]` | `padding` |  |

`kdx_proto::msg::admin::AccountClass` decodes these entries too, so
`ignored_37` has the name of the same byte in
[503 Account Class Info](#m503).

These are the privilege bytes in the lab: <!-- [O] -->

- Admin: `28 31 e8 5b f4 d0 3c 0d c3 e0 80`
- User: `28 30 00 03 f0 c0 04 08 03 20`
- Guest: `28 30 00 03 80 00 00 08 02`

## <a id="m507"></a>507 Create Account
Initiator: Client. Privilege: Create Accounts (51). <!-- [S `FUN_08055928`; O] -->

If it succeeds, the reply is [1 Status](status.md#m1):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 507 Create Account
    S->>C: 1 Status (success 0x1fb)
```

The request is an account record, which [511 Set Account](#m511) uses too. [510
Account Info](#m510) has the same layout, but a flag in place of the key.
<!-- [S `FUN_08055928`, `FUN_08055ff4`, `FUN_08055e98`; O] -->

Struct `Account` (dynamic):<a id="sAccount"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 16 | [`Privileges`](../privileges.md#sPrivileges) | `privileges` | The values of the bits set in the mask. `80 00 00 00 00 00 02 00…` for admin, and 0 for new accounts. <!-- [S `FUN_080551b0`] --> |
| 0x10 | 16 | [`Privileges`](../privileges.md#sPrivileges) | `privilege_mask` | The bits that the account sets itself. The other bits come from its class. <!-- [S `FUN_080551b0`] --> |
| 0x20 | 32 | `u8[32]` | `key` | See below. [510 Account Info](#m510) has Rust `has_password` and Rust `ignored_21` here. |
| 0x40 | 8 | `u64` | `created` | The server sets it. |
| 0x48 | 8 | `u64` | `modified` | The server sets it. |
| 0x50 | 8 | `u64` | `last_login` | 0 if never. |
| 0x58 | 30 | `u8[30]` | `ignored_58` | 0 as sent. No reader looks at them. <!-- [S `FUN_08055928`, `FUN_08055ff4`, client `FUN_0805c6ec`, `FUN_0805b6ac`] --> |
| 0x76 | 1 | `u8` | `class_index` | Must be a class that exists, or the server gives 0x10002. |
| 0x77 | 3 | [`Color`](../encodings.md#sColor) | `color` | Used instead of the class's color if the account has Color Overrides Class (3). <!-- [S `FUN_08054900`] --> |
| 0x7a | 1 | `u8` | `login_len` |  |
| 0x7b | 1 | `u8` | `name_len` |  |
| 0x7c | 1 | `u8` | `comments_len` |  |
| 0x7d | 1 | `u8` | `editor_len` |  |
| 0x7e | 2 | `u8[2]` | `ignored_7e` | 0 as sent. No reader looks at them. <!-- [S `FUN_08055928`, `FUN_08055ff4`, client `FUN_0805c6ec`, `FUN_0805b6ac`] --> |
| 0x80 | `login_len` | `str` | `login` |  |
|  | `name_len` | `str` | `name` | The server filters the name. <!-- [S `FUN_08081ffc`] --> |
|  | `comments_len` | `str` | `comments` | The Comments box of the client's account window, at most 255 bytes. Stored as given. <!-- [S `FUN_08055928`, client `FUN_0805c6ec`, `FUN_0805b6ac`] --> |
|  | `editor_len` | `str` | `editor` | See below. |
|  | pad4 | `u8[]` | `padding` |  |

The strings follow in the order that the table shows. <!-- [S `FUN_08055928`, `FUN_08055ff4`] -->

In a request, the server does not read the three times. Client 1.620 for Linux
sends them as 0. <!-- [S `FUN_08055928`, `FUN_08055ff4`, client `FUN_0805b6ac`]
-->

The key field holds:

- In [507 Create Account](#m507), the new account's key; see
  [handshake.md](../handshake.md). For an account with no password, the CLI
  sends the key of the empty password.
- In [511 Set Account](#m511), the new key. A key of all zeros keeps the current
  key.

The editor field holds:

- In a request, nothing for [507 Create Account](#m507), which ignores it. In
  [511 Set Account](#m511), the account to change.
- In the stored record, the requester's login. [510 Account Info](#m510) shows
  `admin` for the accounts that admin made (frame 253). The `admin` account that
  setup made has an empty editor.

Struct `CreateAccount` (dynamic):<a id="sCreateAccount"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`Account`](#sAccount) | `account` |  |

These are the errors: <!-- [S `FUN_08055928`] -->

- 0x10002 if the request is shorter than 0x80 bytes, or if the login, the name,
  and the third string run past its end.
- 0x640005 if the account would get a privilege that the requester does not
  have; see below.
- 0x10002 for an invalid login; see below. <!-- [S `FUN_08057f88`] -->
- 0x1000d if the login already exists (frame 289).
- 0x10002 for a class that does not exist.

This is the privilege check: <!-- [S `FUN_080551b0`] --> the account's
privileges are the bits of its class, except that the bits in the mask come from
the record. If the class does not exist, they are the record's values alone.
Override does not expand them here. Bits 3 and 36 are ignored, and so is bit 23
if the requester has bit 24. The request fails if the requester does not have
one of the other bits. A requester with Override (0) always passes.

A valid login has 1 to 0x3f bytes, and no space, tab, LF, VT, or CR at either
end. It holds no tab, LF, CR, 0x1a, or no-break space (`c2 a0`) anywhere.
<!-- [S `FUN_08057f88`, `FUN_080821a8`] --> Logins compare byte for byte, so
`Admin` and `admin` are two accounts. <!-- [S `FUN_08053a88`] -->

The server stores the privileges, the mask, the key, the class, the color, the
login, the [filtered](../encodings.md#filtered-text) name, and the third string.
It sets the creation and modification times to now, the last login to 0, and
the editor to the requester's login. The other bytes are 0. It replies with [1
Status](status.md#m1) success 0x1fb (frame 235). <!-- [S `FUN_08055928`; O] -->

## <a id="m508"></a>508 Delete Account
Initiator: Client. Privilege: Modify Accounts (52). <!-- [S `FUN_08055d50`; O] -->

There is no reply, only [515 Account Deleted](#m515) to the requester:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 508 Delete Account
    S-->>C: 515 Account Deleted
```

The request is the login, with no length byte:

Struct `AccountLogin` (dynamic):<a id="sAccountLogin"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | rest | `str` | `login` | No length byte. |

If it succeeds, the server sends [515 Account Deleted](#m515) to the requester,
and no reply (frames 607 to 610).

These are the errors: <!-- [S `FUN_08055d50`] -->

- 0x1000c for an empty or unknown login (frame 630).
- 0x10014 if the target has privilege 0 set in both its mask and its values.
- 0x10014 if the target has Protected Account (54) set in both, and the
  requester does not have privilege 0.

## <a id="m509"></a>509 Get Account
Initiator: Client. Privilege: View Accounts (50). <!-- [S `FUN_08055e98`; O] -->

The reply is [510 Account Info](#m510):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 509 Get Account
    S->>C: 510 Account Info
```

The request is the account's login, with no length byte. This is the
`AccountLogin` of [508 Delete Account](#m508) and [515 Account Deleted](#m515):

Struct `GetAccount` (dynamic):<a id="sGetAccount"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`AccountLogin`](#sAccountLogin) | `login` |  |

An empty or unknown login gets [1 Status](status.md#m1) 0x1000c. <!-- [O
`captures/kdx-accounts.pcapng` frame 554] [S `FUN_08055e98`] -->

## <a id="m510"></a>510 Account Info
Initiator: Server. Reply to [509 Get Account](#m509).

The payload is the stored account record, with a flag in place of the key. The
bytes after the flag are zero (frames 253 and 590). <!-- [O] --> [507 Create
Account](#m507) describes the other fields. The padding is uninitialized memory
(frame 590). <!-- [O] --> `kdx-proto` keeps it on a round trip.

Struct `AccountInfo` (dynamic):<a id="sAccountInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 16 | [`Privileges`](../privileges.md#sPrivileges) | `privileges` |  |
| 0x10 | 16 | [`Privileges`](../privileges.md#sPrivileges) | `privilege_mask` |  |
| 0x20 | 1 | `u8` | `has_password` | 1 if the account has a password, and 0 if not; see below. <!-- [S `FUN_08055e98`; O] --> |
| 0x21 | 31 | `u8[31]` | `ignored_21` | 0 as sent. <!-- [S `FUN_08055e98`; O] --> |
| 0x40 | 8 | `u64` | `created` |  |
| 0x48 | 8 | `u64` | `modified` |  |
| 0x50 | 8 | `u64` | `last_login` | 0 if never. |
| 0x58 | 30 | `u8[30]` | `ignored_58` | 0 as sent. No reader looks at them. <!-- [S `FUN_08055928`, `FUN_08055ff4`, client `FUN_0805c6ec`, `FUN_0805b6ac`] --> |
| 0x76 | 1 | `u8` | `class_index` |  |
| 0x77 | 3 | [`Color`](../encodings.md#sColor) | `color` |  |
| 0x7a | 1 | `u8` | `login_len` |  |
| 0x7b | 1 | `u8` | `name_len` |  |
| 0x7c | 1 | `u8` | `comments_len` |  |
| 0x7d | 1 | `u8` | `editor_len` |  |
| 0x7e | 2 | `u8[2]` | `ignored_7e` | 0 as sent. No reader looks at them. <!-- [S `FUN_08055928`, `FUN_08055ff4`, client `FUN_0805c6ec`, `FUN_0805b6ac`] --> |
| 0x80 | `login_len` | `str` | `login` |  |
|  | `name_len` | `str` | `name` |  |
|  | `comments_len` | `str` | `comments` |  |
|  | `editor_len` | `str` | `editor` | The login of whoever last saved the account. |
|  | pad4 | `u8[]` | `padding` |  |

The strings follow in the order that the table shows, as in [507 Create
Account](#m507). An account has a password if its key is not the key of the
empty password. <!-- [S `FUN_08055e98`, `FUN_08066a90`] -->

## <a id="m511"></a>511 Set Account
Initiator: Client. Privilege: Modify Accounts (52). <!-- [S `FUN_08055ff4`; O] -->

If it succeeds, the reply is [1 Status](status.md#m1):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 511 Set Account
    S->>C: 1 Status (success 0x1ff)
```

The request is an account record whose editor field holds the current login:

Struct `SetAccount` (dynamic):<a id="sSetAccount"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`Account`](#sAccount) | `account` | `editor` holds the current login. |

If the login field is different, the server renames the account. If the new
login already exists, it fails with 0x1000d. The server stores the sender's
login in `editor`, so in [510 Account Info](#m510) `editor` is the last editor,
not the account. <!-- [S `FUN_08055ff4`, `FUN_08055e98`] --> It is `admin`
before and after a [511 Set Account](#m511) sent by `admin`. <!-- [O
`captures/kdx-accounts.pcapng` frames 411, 412, 431] --> So a client that sends
a [510 Account Info](#m510) record back unchanged asks to rename `admin` to the
record's login, and gets 0x1000d because that login exists. <!-- [S
`FUN_08055ff4`] --> The server keeps the creation and last-login times, sets the
modified time, and replies with [1 Status](status.md#m1) success 0x1ff (frames
412 and 413). Users who are logged in to the account get the new login and
privileges at once.

[507 Create Account](#m507) and [511 Set Account](#m511) need no padding after
the record: the server pads the record that it stores to a multiple of 4.
<!-- [S `FUN_08055928`, `FUN_08055ff4`] -->

These are the errors: <!-- [S `FUN_08055ff4`] -->

- 0x10002 if the request is shorter than 0x80 bytes, or if its strings run past
  its end.
- 0x640005 if the account would get a privilege that the requester does not
  have, as in [507 Create Account](#m507).
- 0x1000c for an empty or unknown editor field.
- 0x10014 if the account has Protected Account (54) set in both the mask and the
  values, and the requester does not have privilege 0.
- 0x10002 for a class that does not exist.
- For a new login, 0x10002 if it is not valid, and 0x1000d if it exists.

The server stores a new record, as [507 Create Account](#m507) does, but keeps
the creation time, the last login, and, for a key of all zeros, the key. Each
user who is logged in to the account takes the new login, and gets the
[account change](#account-changes) at once. <!-- [S `FUN_08055ff4`,
`FUN_08054900`] -->

## <a id="m512"></a>512 Get Account List
Initiator: Client. Privilege: View Accounts (50). <!-- [S `FUN_080566bc`; O] -->

The account list is one request and one reply:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 512 Get Account List
    S->>C: 513 Account List
```

No payload.

Client 1.620 for Linux and `kdx-client` send an empty request.

## <a id="m513"></a>513 Account List
Initiator: Server. Reply to [512 Get Account List](#m512).

The payload is a u32 count, then one entry for each account, each padded to a
multiple of 4:

Struct `AccountList` (dynamic):<a id="sAccountList"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `accounts_count` |  |
| 0x04 | `accounts_count` | [`AccountListEntry`](#sAccountListEntry)`[]` | `accounts` |  |

Struct `AccountListEntry` (dynamic):<a id="sAccountListEntry"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `modified` | The modification time, not the creation time. <!-- [S `FUN_080566bc`; O] --> |
| 0x08 | 8 | `u64` | `last_login` | 0 if never. |
| 0x10 | 8 | `u8[8]` | `ignored_10` | 0 as sent. No reader looks at them. <!-- [S `FUN_080566bc`, client `FUN_08059424`] --> |
| 0x18 | 4 | `u32` | `overrides` | Bit 0: the account turns on a privilege. Bit 1: it turns one off. 1 for admin, and 0 for guest. <!-- [S `FUN_080566bc`; O] --> |
| 0x1c | 4 | `u8[4]` | `ignored_1c` | 0 as sent. No reader looks at them. <!-- [S `FUN_080566bc`, client `FUN_08059424`] --> |
| 0x20 | 1 | `u8` | `class_index` | 0 for admin, and 2 for guest. |
| 0x21 | 3 | [`Color`](../encodings.md#sColor) | `color` | `ff 00 00` for admin. See below. <!-- [S `FUN_080566bc`; O] --> |
| 0x24 | 1 | `u8` | `login_len` |  |
| 0x25 | 1 | `u8` | `name_len` |  |
| 0x26 | 2 | `u8[2]` | `ignored_26` | 0 as sent. No reader looks at them. <!-- [S `FUN_080566bc`, client `FUN_08059424`] --> |
| 0x28 | `login_len` | `str` | `login` |  |
|  | `name_len` | `str` | `name` |  |
|  | pad4 | `u8[]` | `padding` |  |

The strings follow in the order that the table shows. <!-- [S `FUN_080566bc`] -->

The server zeroes the payload before it fills it in, so the padding is 0.
<!-- [S `FUN_080566bc`] --> The accounts come in byte order of their logins.
<!-- [S `FUN_0808eb54`, `FUN_08053a88`] -->

An account turns on a privilege if a bit is set in both its mask and its values,
and turns one off if a bit is set in its mask but not in its values. The client
shows `+`, `-`, or `±` (both) before the class name. <!-- [S `FUN_080566bc`,
client `FUN_08059424`] --> The `admin` account that setup makes turns on
Override (0) and Protected Account (54), so its value is 1. <!-- [S
`FUN_08054394`; O `captures/kdx-accounts.pcapng` frame 271] -->

The color is the account's own if it sets Color Overrides Class (3) in both its
mask and its values. If not, the color is its class's, or 0 if the class does
not exist. <!-- [S `FUN_080566bc`] --> In frame 271, `rs-test` in class 1 (User)
has `00 00 ff`, so byte 0x97 of the payload is `ff`. <!-- [O
`captures/kdx-accounts.pcapng` frame 271] -->

The modification time is the time that [507 Create Account](#m507) or [511 Set
Account](#m511) last saved the account. In frame 536, `rs-test2` has a time
later than the modification time in its [510 Account Info](#m510) of frame 431,
because of the [511 Set Account](#m511) of frame 466. <!-- [O
`captures/kdx-accounts.pcapng` frames 431, 466, 536] -->

## <a id="m514"></a>514 Account Changed
Initiator: Server. No server build that we have sends it, and the clients that
we read do not handle it.

None of the server builds uses type 0x202 for a message. <!-- [S] scan of
all server builds --> Client 1.620 beta 5 (`FUN_0804d7b4`) and Client 1.600 for
Windows (`FUN_00404100`) have no case for it in their dispatchers. <!-- [S
client `FUN_0804d7b4`, client `FUN_00404100`] --> The name comes from the
message name table of Server 1.300 for Windows. <!-- [S `FUN_00414d10`] --> The
payload is not decidable from these builds, because none of them writes or
reads one.

Struct `AccountChanged` (dynamic):<a id="sAccountChanged"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | rest | `u8[]` | `ignored` |  |

## <a id="m515"></a>515 Account Deleted
Initiator: Server. It follows a successful [508 Delete Account](#m508).

The payload is the deleted login:

Struct `AccountDeleted` (dynamic):<a id="sAccountDeleted"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`AccountLogin`](#sAccountLogin) | `login` |  |

The server sends it to the requester as a notification, with its own txid and
the reply bit clear (frames 607 to 610).

## <a id="m550"></a>550 Change Own Password
Initiator: Client. Privilege: Change Own Password (53). <!-- [S `FUN_08056a04`; O] -->

A password change is one request and one reply:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 550 Change Own Password
    S->>C: 551 Change Own Password Done
```

The request is the 32-byte key of the new password, not the password itself
(`kdx_proto::msg::admin::ChangeOwnPassword`):

Struct `ChangeOwnPassword` (32 bytes):<a id="sChangeOwnPassword"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 32 | `u8[32]` | `account_key` | The key of the new password. |

A request shorter than 32 bytes gets 0x10002, and a login whose account no
longer exists gets 0x1000c. Otherwise the server stores the key, and replies
with [551 Change Own Password Done](#m551). The old password stops working at
once. The modification time stays as it was. <!-- [S `FUN_08056a04`] -->

## <a id="m551"></a>551 Change Own Password Done
Initiator: Server. Reply to [550 Change Own Password](#m550).

No payload.

The reply is empty (frames 323 and 324).

## Account changes

<!-- [S `FUN_08054900`] -->

After [504 Set Account Class](#m504) and [511 Set Account](#m511), the server
gives each user of the changed class or account the account's current state, as
at login:

- The class index and the privileges, with Override expanded; see
  [privileges.md](../privileges.md#at-login).
- If the class exists, the account color: the class's color, or the account's
  if the user now has Color Overrides Class (3).
- The account's name as the nick, if the user does not have Use Any Name (60)
  and the name is not empty; see [Nicks](session.md#nicks).
- The same privileges for each transfer connection of the user.

If the account color changes, and the user has sent [100 Set
Identity](session.md#m100), every user gets [102 User
Changed](session.md#m102), with no icon. A change of nick alone sends nothing.
If the account no longer exists, the user keeps their old state.
