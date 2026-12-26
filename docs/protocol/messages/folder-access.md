# Folder access messages

For hex and field notation, see [Conventions](../README.md#conventions).

Message types [1100 to 1107](#m1100) manage the access rules of folders.

A folder access item is a named set of rules. A folder names its item with a `
[tag]` suffix, such as `Uploads [UL]`. The item `[Default]` applies when neither
a folder nor its parents name an item. The u16 at offset 0x30 of a [401 File
List](files.md#m401) entry is the item's icon, not an ID. <!-- [S] -->

## The access check
<!-- [S `FUN_08057e5c`, `FUN_08057cfc`, `FUN_08057bb8`] -->

Each file request checks one permission bit on a folder. A user with Override
(privilege 0) passes every check. For anyone else, the server finds the
governing item of the folder:

1. It reads the tag of each name in the path. A tag is the text between the last
   `[` and a final `]`, when the name is longer than 3 bytes and the `[` is not
   its first byte. The text up to the first comma is the tag, and the text after
   it is the owner.
2. The deepest name whose tag names an item wins. The server compares tags
   without regard to case.
3. If no name has such a tag, `[Default]` governs.

The rule is the item's `owner_rule` when the item has an owner and it equals the
user's login, byte for byte. Otherwise it is the rule of the user's class, at
`class_rules[class & 0x1f]`. The owner comes from the folder's name if the item
has Owner Login In Folder Name, and from the item's `owner` field if not. The
check passes when the rule has both bit 0 (Can See Folder) and the bit of the
permission. So a folder that a user cannot see blocks every request into it.

A listing leaves out a subfolder with a tag when the subfolder's own item does
not let the user see it. <!-- [S `FUN_0804d938`] -->

## <a id="m1100"></a>1100 Create Folder Access
Initiator: Client. Privilege: Modify Folder Access (28).
<!-- [S `FUN_080572f0`; O `captures/linux-files.pcapng` frames 231 to 234] -->

If it succeeds, the reply is [1 Status](status.md#m1):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 1100 Create Folder Access
    S->>C: 1 Status (success 0x44c)
```

The request is a folder access record, which the client's folder access editor
also reads. [1100 Create Folder Access](#m1100), [1104 Folder Access
Info](#m1104), and [1105 Set Folder Access](#m1105) use it. <!-- [S
`FUN_080572f0`, `FUN_08057634`; O `captures/linux-files.pcapng` frames 226, 229,
231; O `captures/linux-accounts-folder-access.pcapng` frame 63; O
`captures/linux-folder-access-guest.pcapng` frames 30, 40] --> The last two
captures show the record in [1105 Set Folder Access](#m1105). Its total length,
padded to a multiple of 4, must equal the payload length.
`kdx_proto::msg::admin::FolderAccess` encodes the three captured records again
byte for byte, with their padding (test `linux_files`).

Struct `FolderAccess` (dynamic):<a id="sFolderAccess"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `ignored_00` | 0 as sent. <!-- [S] --> |
| 0x04 | 4 | `u32` | `flags` | In byte 7, bit 0 is built-in, and bit 1 is Owner Login In Folder Name. |
| 0x08 | 4 | `u32` | `icon` | 0x28 Normal, 0x2b Uploads, 0x2c Dropbox, 0x34 Pictures, 0x35 Audio |
| 0x0c | 128 | [`FolderAccessRule`](#sFolderAccessRule)`[32]` | `class_rules` | One rule for each class, at 0x0c + 4 × class index. User (class 1) is at 0x10, and Guest (class 2) at 0x14. <!-- [S `FUN_08057e5c`; O] --> |
| 0x8c | 4 | [`FolderAccessRule`](#sFolderAccessRule) | `owner_rule` | The rule for the owner; see [The access check](#the-access-check). 0xfffe0000 in `DB`. <!-- [S `FUN_08057e5c`; O] --> |
| 0x90 | 29 | `u8[29]` | `ignored_90` | 0 as sent. [1107 Folder Access List](#m1107) copies byte 0xac. <!-- [S `FUN_080578d8`] --> |
| 0xad | 1 | `u8` | `name_len` |  |
| 0xae | 1 | `u8` | `owner_len` |  |
| 0xaf | 1 | `u8` | `description_len` |  |
| 0xb0 | 1 | `u8` | `ignored_b0_len` | 0 as sent. <!-- [S] --> |
| 0xb1 | 1 | `u8` | `current_name_len` |  |
| 0xb2 | 6 | `u8[6]` | `ignored_b2_len` | 0 as sent. <!-- [S] --> |
| 0xb8 | `name_len` | `str` | `name` | The tag, such as `DB`. |
|  | `owner_len` | `str` | `owner` |  |
|  | `description_len` | `str` | `description` |  |
|  | `ignored_b0_len` | `str` | `ignored_b0` | No reader. <!-- [S] --> |
|  | `current_name_len` | `str` | `current_name` | Only in [1105 Set Folder Access](#m1105): the item to change. |
|  | `ignored_b2_len` | `str[6]` | `ignored_b2` | No reader. <!-- [S] --> |
|  | pad4 | `u8[]` | `padding` | Not initialized by the client. <!-- [S client `FUN_0805e6d4`] --> |

The strings follow in the order of their lengths. <!-- [S `FUN_080572f0`, `FUN_08057634`] -->

The 11 bytes at 0xad to 0xb7 are all string lengths. The server checks that the
payload length is 0xb8 plus their sum, padded to a multiple of 4, and gets
0x1000a if not. <!-- [S `FUN_080572f0`, `FUN_08057634`] --> No reader uses the
strings of 0xb0 and 0xb2 to 0xb7. [1105 Set Folder Access](#m1105) only skips
`ignored_b0` to find `current_name`, and the client counts `ignored_b0` and
`current_name` in its bounds check of [1104 Folder Access Info](#m1104). <!-- [S
`FUN_08057634`, client `FUN_0805ec20`] --> Client 1.620 for Linux and Client
1.600 for Windows send 0 in those lengths. <!-- [S client `FUN_0805e6d4`, client
`FUN_0044b650`] -->

Server 1.620 does not read `ignored_00` or `ignored_90`. It stores the record as
sent, with its padding, and [1104 Folder Access Info](#m1104) returns it. <!--
[S `FUN_080572f0`, `FUN_08057534`; O `captures/linux-folder-access-guest.pcapng`
frames 21, 28] --> The client sends `ignored_00` as 0, and bytes 0x94 to 0xb7 as
0 except for the lengths. It copies bytes 0x0c to 0x93 to and from its rule
table, so bytes 0x90 to 0x93 go back as [1104 Folder Access Info](#m1104) gave
them. No row of the table uses them. <!-- [S client `FUN_0805e6d4`,
`FUN_0805ec20`, `FUN_0805d760`] --> The server's built-in items have 0 in all
of these bytes. <!-- [S `FUN_0805707c`] --> The client writes the strings right
after the 0xb8 bytes that it sets to 0. So the pad bytes are what was in its
buffer before, such as `c1 01` in frames 21 and 28. <!-- [S client
`FUN_0805e6d4`; O] -->

Rule 0 applies to class 0, which is Administrator in the default classes. <!--
[S `FUN_08057e5c`] --> The built-in items `DB`, `UL`, and `[Default]` give
class 0 all of bits 0 to 14 (0xfffe0000), and `DB` gives its owner the same.
<!-- [S `FUN_0805707c`; O] -->

Struct `FolderAccessRule` (4 bytes):<a id="sFolderAccessRule"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 2 | `u16` | `permission_bits` | The MSB is bit 0. |
| 0x02 | 2 | `u16` | `ignored` | 0 as sent. <!-- [S] --> |

The permission bits come from the client's menu: <!-- [S] at file offset 0xf6448
-->

| Bit | Permission |
|---:|---|
| 0 | Can See Folder |
| 1 | See Folder Content |
| 2 | Read/Download Files |
| 3 | Create/Upload Files |
| 4 | Create/Upload Folders |
| 5 | Move In |
| 6 | Move Out |
| 7 | Alias In |
| 8 | Alias Out |
| 9 | Duplicate In |
| 10 | Duplicate Out |
| 11 | Delete Items |
| 12 | Rename |
| 13 | Set Item Attributes |
| 14 | Modify File Contents |

In the lab, `DB` gives 0x9d40 (bits 0, 3, 4, 5, 7, and 9: a drop box), and
`[Default]` gives 0xe0a0 (bits 0, 1, 2, 8, and 10), for classes 1 to 31. <!-- [O
frames 226, 229] --> The client's editor shows Name, Description, Owner Login,
Owner Login In Folder Name, the Access Privileges table, and Icon.

The client sets and clears only bits 0 to 14, one at a time or in groups. The
server tests only bits 0 to 8 and 11 to 13, so Server 1.620 does not enforce
Duplicate In, Duplicate Out, or Modify File Contents. Bit 15 and the low u16
have no reader. They are 0 unless a record that has them comes back from the
server. <!-- [S client `FUN_0805d030`, server `FUN_08057e5c`] -->

Struct `CreateFolderAccess` (dynamic):<a id="sCreateFolderAccess"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`FolderAccess`](#sFolderAccess) | `item` |  |

An invalid name gets 0x1001e, and a name that already exists gets 0x1000d. If it
succeeds, the reply is [1 Status](status.md#m1) 0x44c. Frame 231 makes `test`
with all other fields 0, and frame 234 is the success.

## <a id="m1101"></a>1101 Delete Folder Access
Initiator: Client. Privilege: Modify Folder Access (28).
<!-- [S `FUN_08057460`;
O `captures/linux-accounts-folder-access.pcapng` frames 70 to 71] -->

A delete gets no Status reply:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 1101 Delete Folder Access
    S-->>C: 1102 Folder Access Deleted
```

The request is the item name, with no length byte:

Struct `FolderAccessName` (dynamic):<a id="sFolderAccessName"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | rest | `str` | `name` | No length byte. |

An unknown name gets 0x1000c. If the delete succeeds, there is no Status reply.
Instead, the server sends [1102 Folder Access Deleted](#m1102) to the requester,
and writes history record 0x44d. `kdx_proto::msg::admin::FolderAccessName`
encodes frames 70 and 71 (`lab-item`, 8 bytes, with no padding) again. <!-- [O]
-->

## <a id="m1102"></a>1102 Folder Access Deleted
Initiator: Server. It follows a successful
[1101 Delete Folder Access](#m1101).

The payload is the name:

Struct `FolderAccessDeleted` (dynamic):<a id="sFolderAccessDeleted"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`FolderAccessName`](#sFolderAccessName) | `name` |  |

[1102 Folder Access Deleted](#m1102) has the server's own next txid, not the
request's: `f2cfecc3` in frame 71. <!-- [O] -->

## <a id="m1103"></a>1103 Get Folder Access
Initiator: Client. Privilege: View Folder Access (27).
<!-- [S `FUN_08057534`; O `captures/linux-files.pcapng` frames 225 to 229] -->

The reply is [1104 Folder Access Info](#m1104):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 1103 Get Folder Access
    S->>C: 1104 Folder Access Info
```

The request is the item name, with no length byte, such as `DB` in frame 225 and
`[Default]` in frame 228:

Struct `GetFolderAccess` (dynamic):<a id="sGetFolderAccess"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`FolderAccessName`](#sFolderAccessName) | `name` |  |

The request has no padding: 2 bytes and 9 bytes in `captures/linux-files.pcapng`
frames 225 and 228. <!-- [O] --> `kdx_proto::msg::admin::FolderAccessName`
encodes it again, and also `captures/linux-accounts-folder-access.pcapng` frame
60. <!-- [O] -->

## <a id="m1104"></a>1104 Folder Access Info
Initiator: Server. Reply to [1103 Get Folder Access](#m1103).

The payload is the stored folder access record:

Struct `FolderAccessInfo` (dynamic):<a id="sFolderAccessInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`FolderAccess`](#sFolderAccess) | `item` |  |

After a [1105 Set Folder Access](#m1105), this is the record that it sent,
with its current name. <!-- [O `captures/linux-folder-access-guest.pcapng`
frames 30, 38] -->

## <a id="m1105"></a>1105 Set Folder Access
Initiator: Client. Privilege: Modify Folder Access (28).
<!-- [S `FUN_08057634`;
O `captures/linux-accounts-folder-access.pcapng` frames 63, 66] -->

If it succeeds, the reply is [1 Status](status.md#m1):

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 1105 Set Folder Access
    S->>C: 1 Status (success 0x451)
```

The request is a folder access record:

Struct `SetFolderAccess` (dynamic):<a id="sSetFolderAccess"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`FolderAccess`](#sFolderAccess) | `item` | `current_name` selects the item. |

The current name (0xb1) selects the item. If the name is different, the server
renames the item. If it succeeds, the reply is [1 Status](status.md#m1) 0x451.
The client sends the name and the current name even when they are the same:
frame 63 is 200 bytes, with `lab-item` twice, and length 8 at 0xad and 0xb1. It
sets byte 0x14 to 0x80, which is bit 0 (Can See Folder) of the Guest
rule. <!-- [O] --> When the user ticks Can See Folder for Guest only, and then
for User only, the client sets 0x14 and then 0x10. <!-- [O
`captures/linux-folder-access-guest.pcapng` frames 30, 40] -->

## <a id="m1106"></a>1106 Get Folder Access List
Initiator: Client. Privilege: View Folder Access (27). <!-- [S `FUN_080578d8`; O] -->

The folder access list is one request and one reply:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 1106 Get Folder Access List
    S->>C: 1107 Folder Access List
```

The request is empty, or a u32 of flags:

Struct `GetFolderAccessList` (dynamic):<a id="sGetFolderAccessList"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | rest | `u8[]` | `rest` | Empty, or a u32 of flags and then any bytes. Rust `flags` is the first 4 bytes, if present. <!-- [S] --> |

If bit 0 of the u32 is set, a user without the privilege gets no reply, not [1
Status](status.md#m1) 0x10014. The server reads no other bit, and a payload of
less than 4 bytes counts as no flags. <!-- [S `FUN_080578d8`] --> Client 1.620
for Linux sends
`00000001` when it opens the file window, and an empty request after [1100
Create Folder Access](#m1100). <!-- [O `captures/linux-files.pcapng` frames 23,
232] --> `kdx_proto::msg::admin::GetFolderAccessList` keeps the u32 and any
bytes after it, or all of a payload of less than 4 bytes. It encodes again
frames 23 and 232, and the three empty requests of
`captures/linux-accounts-folder-access.pcapng` (frames 50, 54, and 64). <!-- [O]
-->

## <a id="m1107"></a>1107 Folder Access List
Initiator: Server. Reply to [1106 Get Folder Access List](#m1106).

The payload is a u32 count, then one entry for each item, each padded to a
multiple of 4:

Struct `FolderAccessList` (dynamic):<a id="sFolderAccessList"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `items_count` |  |
| 0x04 | `items_count` | [`FolderAccessItem`](#sFolderAccessItem)`[]` | `items` |  |

Struct `FolderAccessItem` (dynamic):<a id="sFolderAccessItem"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `flags` | 1 is built-in (`[Default]`), and 2 is Owner Login In Folder Name. 1, 2, and 0 in the lab. <!-- [S] --> |
| 0x04 | 4 | `u32` | `icon` | 0 for `[Default]`, 0x2c Dropbox (`DB`), 0x2b Uploads (`UL`). <!-- [S] --> |
| 0x08 | 8 | `u8[8]` | `ignored_08` | 0 as sent. <!-- [S] --> |
| 0x10 | 1 | `u8` | `ignored_10` | Byte 0xac of the item's record. <!-- [S] --> |
| 0x11 | 1 | `u8` | `name_len` |  |
| 0x12 | 1 | `u8` | `owner_len` |  |
| 0x13 | 1 | `u8` | `description_len` |  |
| 0x14 | `name_len` | `str` | `name` | `[Default]` in the lab. |
|  | `owner_len` | `str` | `owner` | The item's owner login. Empty in the lab. <!-- [S; O] --> |
|  | `description_len` | `str` | `description` | `If a folder and its parents…` |
|  | pad4 | `u8[]` | `padding` | 0 as sent. <!-- [S] --> |

The strings follow in the order that the table shows. <!-- [S `FUN_080578d8`] -->

The server copies `flags`, `icon`, byte 0xac, and the first three strings of
each record. It writes nothing else, so the rest of the entry keeps the zeros of
its new buffer. <!-- [S `FUN_080578d8`, `FUN_0808f788`] --> The client's list
window and item menu read `flags`, the lengths, and the strings, but not `icon`,
`ignored_08`, or `ignored_10`. <!-- [S client `FUN_0805efc8`, `FUN_0805dccc`,
`FUN_0805e188`, `FUN_0805e3d8`] --> Its list shows `[In Folder Name]` in the
owner column when `flags` has Owner Login In Folder Name. <!-- [S client `FUN_0805dccc`] -->
Client 1.620 sends byte 0xac of the record as 0, so `ignored_10` is 0 from a
Haxial client. <!-- [S client `FUN_0805e6d4`] -->

The entries come in the server's list order, which sorts names without regard
to case. <!-- [S `FUN_080578d8`, `FUN_080580c8`] --> Test `linux_files` of
`kdx-server` replays the capture and gets the same list. <!-- [O] -->
