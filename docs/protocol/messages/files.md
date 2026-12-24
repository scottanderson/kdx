# File messages

For hex and field notation, see [Conventions](../README.md#conventions).

Message types [400 to 453](#m400) cover listings, folders, deletion, file
information, downloads and uploads, launching, the trash, volumes, the catalog,
and search.

File requests address items with a file path. Each user is confined to a base
folder.

## Base folders
<!-- [S `FUN_0804d454`, `FUN_080535b4`] -->

The server keeps its base folders in a folder named `Bases`. A user's base
folder is the first of these that applies:

1. With See All Volumes (22), the list of volumes.
2. With See All Bases (24), `Bases` itself.
3. With Has Custom Base Folder (23), `Bases/<login>` if it exists, else the
   folder that the user's class names.
4. `Bases/Default`.

If `Bases` does not exist at startup, the server makes `Bases/Default` with two
folders in it: `Uploads [UL]` and `Admin Dropbox [DB]`. Their tags name the
built-in folder access items `UL` and `DB`; see [1100 Create Folder
Access](folder-access.md#m1100).

A name in a path is 1 to 255 bytes, is not `.` or `..`, and holds no `/` and no
0 byte. A path that names no folder gets 0x30068, and a path that names a file
where a folder must be gets 0x3006b. <!-- [S `FUN_08094084`] --> Errors from the
file system map to codes such as 0x30066 (missing item), 0x30073 (the name
exists), 0x3006e (read-only), and 0x30076 (a bad name). <!-- [S `FUN_08091820`]
-->

Our server also refuses a path that leaves the base folder through a symbolic
link. It shows a link whose target is outside the base folder as an unattached
alias. <!-- [I] -->

## Kinds
<!-- [S `FUN_0806a1bc`, `FUN_08069b58`] -->

The server makes each item's kind from its attributes and its name. An
unattached alias is `alias/unattached`, an alias of a folder is `alias/folder`,
and a folder is `folder`. For anything else, it reads the last 4 bytes of the
name. If one of the last 2 to 4 bytes is a `.`, the 1 to 3 bytes after the
last such `.` are the extension. The server makes ASCII letters lower case, and
pads the extension with spaces to 3 bytes. A known extension, such as `txt`,
gives a kind such as `text/plain`. An unknown one gives the 3 padded bytes after
the prefix `exttype`, as in `exttype/bin`, or `exttype/xy ` for `a.xy`. A name
with no such `.` is `data`, so `page.html` is `data`.

Many kinds have a 1-byte code, such as 0x10 for `text/plain`, 3 for `folder`,
and 1 for `data`. The code goes in byte 0x34 of a [401 File List](#m401) entry.
When the code is not 0, the client takes the kind's text and icon from the code,
and ignores the kind string. <!-- [S client `FUN_08074a6c`, `FUN_080b06f0`] -->
`kdx_proto::msg::file::kind_for_code` and `code_for_kind` hold the whole table.

Each of the 54 kinds that the server knows also has one extension, which [415
Upload File](#m415) gives to a name that has none. Most are the extension that
gives the kind, such as `txt` for `text/plain`. `text/source` also has `txt`,
the aliases have `lnk`, and kinds with no extension of their own, such as
`folder`, have `dat`. <!-- [S `FUN_0806a10c`, `FUN_0806b130`] -->

## File path requests

A *name list* below has the same layout as a file path: a u16 count, then, for
each name, a u16 0, a u8 length, and the name. When a request holds paths back
to back, each one carries its own length, and the root is written as a count of
0 (`00 00`), not left empty (`captures/linux-files.pcapng` frames 206 and
241). <!-- [O] --> `kdx_proto::msg::FilePath::decode_delimited` reads such a
path. Each request also passes the [folder access
check](folder-access.md#the-access-check) with an access kind. If the check
fails, the reply is [1 Status](status.md#m1) 0x10014. <!-- [S
`FUN_08057e5c`] --> `kdx_proto::msg::file` re-encodes each request below byte
for byte (test `linux_files`).

## 400 to 409: Listings, folders and deletion

### <a id="m400"></a>400 Get File List
Initiator: Client. <!-- [S `FUN_0804d938`; O] -->

A folder listing is one request and one reply:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 400 Get File List
    S->>C: 401 File List
```

Struct `GetFileList` (dynamic):<a id="sGetFileList"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`FilePath`](../encodings.md#sFilePath) | `path` | Empty for the root. |

The server replies with [401 File List](#m401).

If the folder access check fails, or the server cannot read the folder, the
server also replies with an empty [401 File List](#m401). In each case it writes
a history record of kind [400 Get File List](#m400), with the path. The server
checks See Folder Content (bit 1). <!-- [S] -->

Server 1.620 lists the entries in the order that the file system gives them.
Our server sorts them by name. <!-- [I] -->

### <a id="m401"></a>401 File List
Initiator: Server. Reply to [400 Get File List](#m400).

A folder with no entries gets an empty reply. Otherwise, the reply is a u32
count, then one entry for each item, each padded to a multiple of 4:

Struct `FileList` (dynamic):<a id="sFileList"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `entries_count` |  |
| 0x04 | `entries_count` | [`FileListEntry`](#sFileListEntry)`[]` | `entries` |  |

Struct `FileListEntry` (dynamic):<a id="sFileListEntry"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `size` | 0x1000 for folders. |
| 0x08 | 8 | `u64` | `created` | Time. |
| 0x10 | 8 | `u64` | `modified` | Time. |
| 0x18 | 8 | `u8[8]` | `ignored_18` | Unused: 0. <!-- [S] --> |
| 0x20 | 4 | `u32` | `attributes` | 1 for a file, 2 for a folder, and 0x01000002 for a folder with a folder access item. <!-- [S; O] --> |
| 0x24 | 10 | `u8[10]` | `ignored_24` | Unused: 0. <!-- [S] --> |
| 0x2e | 2 | `u16` | `item_count` | The number of items in a folder: 0xffff for every folder, and 0 for a file. <!-- [S; O] --> |
| 0x30 | 2 | `u16` | `access_item` | The folder access entry's icon: 0x2c for Dropbox, 0x2b for Uploads, and 0 for a file; see [1100 Create Folder Access](folder-access.md#m1100). <!-- [S] --> |
| 0x32 | 2 | `u8[2]` | `ignored_32` | Unused: 0. <!-- [S] --> |
| 0x34 | 1 | `u8` | `kind_code` | The code of the kind; see [Kinds](#kinds). 0 if the kind has no code. <!-- [S] --> |
| 0x35 | 1 | `u8` | `name_len` |  |
| 0x36 | 1 | `u8` | `kind_len` |  |
| 0x37 | 1 | `u8` | `comments_len` | Always 0. <!-- [S] --> |
| 0x38 | `name_len` | `str` | `name` |  |
|  | `kind_len` | `str` | `kind` | Empty when `kind_code` gives the kind. `exttype/bin` for a `.bin` file. |
|  | `comments_len` | `str` | `comments` | Probably the comments, as in [410 File/Folder Info](#m410). <!-- [I] --> |
|  | pad4 | `u8[]` | `padding` | Uninitialized. <!-- [O] --> |

The attributes are 1 for a file, 2 for a folder, 4 for an alias, 0x10 for a
device, 0x20 for an alias whose original is missing, and 0x40 for an alias of a
folder, so an alias of a folder is 0x44. A folder that has a tag that names an
item also gets 0x01000000, and its `access_item` is the item's icon. <!-- [S
`FUN_08095830`, `FUN_0804d938`] -->

When the kind has a code, the server sends the code and an empty kind string.
Then an item whose icon is 0x2c gets code 4, and one whose icon is 0x2b gets
code 5. <!-- [S `FUN_0804d938`] --> So `Admin Dropbox [DB]` has code 4, `Uploads
[UL]` code 5, and `upload.txt` code 0x10 (`text/plain`) with no kind string,
while [410 File/Folder Info](#m410) gives `text/plain` as text. <!-- [O
`captures/linux-files.pcapng` frames 56, 87] --> Test `linux_files` of
`kdx-server` replays the capture and gets the same entries, apart from times
and folder sizes. <!-- [O] -->

The three strings follow in the order of their lengths. <!-- [S `FUN_0804d938`] -->

The server does not clear the entry. It writes 0 at 0x24 to 0x2d and at 0x32,
and copies 0x18 to 0x1f from the item's details, which the Linux server sets
to 0. It leaves the padding as it was. <!-- [S `FUN_0804d938`, `FUN_08095830`]
--> The Windows and MacUnix servers 1.600 leave the same bytes 0.
<!-- [S server `FUN_0042cfc0`, server `FUN_00023300`] --> The
Linux client reads none of them. <!-- [S client `FUN_08074a6c`, `FUN_0807a1fc`]
--> The servers do not count the items in a folder for a list, so `item_count`
is 0xffff, and the client then shows no count. With any other value, the client
shows the count after the name. <!-- [S client `FUN_08074a6c`] --> The client
skips the comments when it steps to the next entry, but does not show them.
<!-- [S client `FUN_08074a6c`] -->

The server reads `created` and `modified` from the file system. On Linux,
`created` is the time of the last modification (`st_mtime`), and `modified` is
the time of the last status change (`st_ctime`). <!-- [S `FUN_08095830`] -->
The Windows server 1.600 puts the last write time in `created` and the creation
time in `modified`. <!-- [S server `FUN_0042cfc0`] --> So the two names are
probably the wrong way round. The client's info window probably agrees: see [410
File/Folder Info](#m410). <!-- [I] -->

An alias appears as any other entry, with attributes 4 for a file alias:
`upload2 alias.txt`, in frame 100 of `captures/linux-files.pcapng`, has
attributes 4 at 0x20 and the same layout as a file. <!-- [O] -->

In `captures/kdx-cli.pcapng`, a 600000-byte `cli-big.bin` is listed with size
0x927c0 and kind `exttype/bin`. <!-- [O] -->
`kdx_proto::msg::file::FileListEntry` decodes both kinds of entry.

### <a id="m402"></a>402 Create Folder
Initiator: Client. Privilege: Upload (11). <!-- [S `FUN_0804e0f8`; O `captures/linux-files.pcapng` frames 26 to 29] -->

Struct `CreateFolder` (dynamic):<a id="sCreateFolder"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 19 | `u8[19]` | `ignored` | Unused: 0 from the client, and the server does not read it. <!-- [S `FUN_0804e0f8`, client `FUN_08073fbc`] --> |
| 0x13 | 1 | `u8` | `access_len` |  |
| 0x14 | 2 | `u16` | `path_len` |  |
| 0x16 | 1 | `u8` | `name_len` |  |
| 0x17 | 1 | `u8` | `owner_len` |  |
| 0x18 | `name_len` | `str` | `name` | If empty, the last name in the path is the new folder. |
|  | `access_len` | `str` | `access` | The tag, such as `DB`. Needs Modify Folder Access (28). |
|  | `owner_len` | `str` | `owner` |  |
|  | `path_len` | [`FilePath`](../encodings.md#sFilePath) | `path` | The parent folder. |

The strings come in the order name, access, owner, but the access length comes
first. <!-- [S `FUN_0804e0f8`] -->

With a tag, the folder is named `name [tag]`, or `name [tag,owner]` with an
owner login. Without a tag, the server ignores the owner. A name with the
extension `lnk` in any case gets 0x30076, and so does a name that already ends
in a ` [tag]`. If the full name is longer than 255 bytes, the server cuts it,
and a cut name that no longer ends in `]` gets 0x30076. The parent needs
Create/Upload Folders (bit 4). The new folder is private to the server's user.
<!-- [S `FUN_0804e0f8`, `FUN_08093504`] --> A payload of less than 0x18 bytes
gets 0x10002, and lengths that run past its end get 0x1000a. If the name is
empty and the path's last name is also empty, the reply is 0x30076.

If it succeeds, the reply is [1 Status](status.md#m1) 0x192 (frame 29). The
history record holds the name and the parent's path. <!-- [S] --> The
client's New Folder dialog has Name, a Folder Access menu, and Owner Login.
Frame 26 is 51 bytes: the name `lab-folder` and the path `Uploads [UL]`, with no
tag, no owner, and no padding (`CreateFolder`). <!-- [O] -->

### <a id="m403"></a>403 Create Alias
Initiator: Client. Privilege: Create Aliases (15).
<!-- [S `FUN_0804e4ec`; O `captures/linux-files.pcapng` frames 95 to 98] -->

The request is the destination folder path, the source folder path, then a name
list of items in the source folder. Frame 95 holds `Uploads [UL]`, `Uploads
[UL]`, and `upload2.txt`. If it succeeds, the reply is [1 Status](status.md#m1)
0x193 (frame 98). It has the layout of [407 Move File/Folder](#m407).

The source needs Alias Out (bit 8), and the destination Alias In (bit 7).
Without Modify Folder Access (28), an item whose name has a tag gets 0x10014. If
the name exists in the destination, the server tries once more with ` alias`
after the stem, as in `upload2 alias.txt`. It cuts the stem so that the name
stays within 255 bytes. If that name also exists, the reply is 0x30073. A
payload of less than 6 bytes gets 0x10002, and a path that does not parse gets
0x1000a. <!-- [S `FUN_0804e4ec`, `FUN_0806b060`] -->

Struct `MoveItems` (dynamic):<a id="sMoveItems"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`DelimitedFilePath`](../encodings.md#sDelimitedFilePath) | `destination` | The folder that the items, or their aliases, go to. |
|  |  | [`DelimitedFilePath`](../encodings.md#sDelimitedFilePath) | `source` | The folder that holds the items. |
|  |  | [`DelimitedFilePath`](../encodings.md#sDelimitedFilePath) | `names` | The items' names, as a name list. An empty list is `00 00`. |

### Unhandled requests

Server 1.620 has no handler for [404 Delete File/Folder](#m404), [406 Rename
File/Folder](#m406), or [408 Copy File/Folder](#m408). [405 Move To
Trash](#m405), [407 Move File/Folder](#m407), and [411 Set File/Folder
Info](#m411) do the same jobs. <!-- [S `FUN_0804fdac`] -->

The Windows server 1.600 and the Mac server 1.000 have no handler for them
either, and the Windows client 1.600 never sends them. <!-- [S server
`FUN_00406020`, server `FUN_10004a10`] --> So their
layouts are not decidable from the builds we have, and no capture can show them.

### <a id="m404"></a>404 Delete File/Folder
Initiator: Client. Unhandled; see [Unhandled requests](#unhandled-requests).

Struct `DeleteFileFolder` (dynamic):<a id="sDeleteFileFolder"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | rest | `u8[]` | `ignored` | Unknown, because the server has no handler. <!-- [S] --> |

### <a id="m405"></a>405 Move To Trash
Initiator: Client. Privilege: Delete (18).
<!-- [S `FUN_0804e980`; O `captures/linux-files.pcapng` frames 241 to 244] -->

The request is a folder path, then a name list. Frame 241 holds the root, then
`lab-folder`. Each item gets a history record with its name. If it succeeds,
the reply is [1 Status](status.md#m1) 0x195 (frame 244). The folder needs Delete
Items (bit 11). A payload of less than 4 bytes gets 0x10002. <!-- [S] -->

Struct `MoveToTrash` (dynamic):<a id="sMoveToTrash"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`DelimitedFilePath`](../encodings.md#sDelimitedFilePath) | `folder` | The folder that holds the items. |
|  |  | [`DelimitedFilePath`](../encodings.md#sDelimitedFilePath) | `names` | The items' names, as a name list. An empty list is `00 00`. |

### <a id="m406"></a>406 Rename File/Folder
Initiator: Client. Unhandled; see [Unhandled requests](#unhandled-requests).

Struct `RenameFileFolder` (dynamic):<a id="sRenameFileFolder"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | rest | `u8[]` | `ignored` | Unknown, because the server has no handler. <!-- [S] --> |

### <a id="m407"></a>407 Move File/Folder
Initiator: Client. Privilege: Move (16).
<!-- [S `FUN_0804ebd8`;
O `captures/linux-files.pcapng` frames 76, 80, 127, 131, 206, 210] -->

The request is the destination folder path, the source folder path, then a name
list. Frame 76 moves `upload.txt` from `Uploads [UL]/lab-folder` to `Uploads
[UL]`. Frame 127 moves `upload2.txt` back into `lab-folder`, and frame 206 moves
`lab-folder` to the root. If it succeeds, the reply is [1 Status](status.md#m1)
0x197 (frames 80, 131, and 210). The source needs Move Out (bit 6), and the
destination Move In (bit 5). An item that exists in the destination gets
0x30073. The short payload checks are those of [403 Create Alias](#m403). <!--
[S `FUN_0804ebd8`] -->

Struct `MoveFileFolder` (dynamic):<a id="sMoveFileFolder"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`MoveItems`](#sMoveItems) | `items` | See [403 Create Alias](#m403). |

### <a id="m408"></a>408 Copy File/Folder
Initiator: Client. Unhandled; see [Unhandled requests](#unhandled-requests).

Struct `CopyFileFolder` (dynamic):<a id="sCopyFileFolder"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | rest | `u8[]` | `ignored` | Unknown, because the server has no handler. <!-- [S] --> |

### <a id="m409"></a>409 Get File/Folder Info
Initiator: Client. <!-- [S `FUN_0804ef00`; O] -->

Struct `GetFileFolderInfo` (dynamic):<a id="sGetFileFolderInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`FilePath`](../encodings.md#sFilePath) | `path` |  |

The server replies with [410 File/Folder Info](#m410). If the path is a single
name that is a volume, and the user can see all volumes, it replies with [422
Volume Info](#m422) instead.

## 410 to 419: File info, downloads and uploads

### <a id="m410"></a>410 File/Folder Info
Initiator: Server. Reply to [409 Get File/Folder Info](#m409).

The parent folder needs Read/Download Files (bit 2). An alias gives its
original's size and times, unless the original is missing. A folder gives the
number of items in it. Times are whole seconds; the server writes the last
modification as `created`, and the last status change as `modified`. <!-- [S
`FUN_0804ef00`, `FUN_08095104`] --> The reply is 82 bytes for `Uploads [UL]`:

Struct `FileInfo` (dynamic):<a id="sFileInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `capabilities` | What the file system supports: 0x39 on Linux. <!-- [S `FUN_08096780`; O] --> |
| 0x04 | 4 | `u32` | `rights` | 0xbe with Set File/Folder Attributes (20), and 1 with Rename (17). <!-- [S; O] --> |
| 0x08 | 8 | `u64` | `size` |  |
| 0x10 | 8 | `u64` | `created` | The time of the last modification; see below. <!-- [S] --> |
| 0x18 | 8 | `u64` | `modified` | The time of the last status change. <!-- [S] --> |
| 0x20 | 8 | `u8[8]` | `ignored_20` | Unused: 0. <!-- [S] --> |
| 0x28 | 4 | `u32` | `attributes` | As in [401 File List](#m401), and a color in bits 28 to 31; see below. 2 (frame 138 of `captures/probe.pcapng`). |
| 0x2c | 10 | `u8[10]` | `ignored_2c` | Unused: 0. <!-- [S] --> |
| 0x36 | 2 | `u16` | `item_count` | The number of items in a folder, or 0xffff if unknown. <!-- [S] --> 2 for `Uploads [UL]` in frame 204 of `captures/linux-files.pcapng`. <!-- [O] --> |
| 0x38 | 5 | `u8[5]` | `ignored_38` | Unused: 0. <!-- [S] --> |
| 0x3d | 1 | `u8` | `name_len` |  |
| 0x3e | 1 | `u8` | `kind_len` |  |
| 0x3f | 1 | `u8` | `comments_len` | 0 on Linux. <!-- [S] --> |
| 0x40 | `name_len` | `str` | `name` |  |
|  | `kind_len` | `str` | `kind` | See [Kinds](#kinds), such as `folder`. |
|  | `comments_len` | `str` | `comments` | The item's comments. <!-- [S] --> |
|  | rest | `u8[]` | `rest` | Any bytes after the comments. None in the capture. |

The three strings follow in the order of their lengths. <!-- [S `FUN_0804ef00`] -->

The client shows the reply in its info window, and ANDs `capabilities` with
`rights` to choose what the user can edit. Bit 0x01 makes the name editable,
0x02 the comments, 0x04 the kind (the window's Type field), and 0x80 the Color
menu. The window shows `item_count` as "n/a" if it is 0xffff, and otherwise as a
count of items. <!-- [S client `FUN_08075268`] --> Byte 0x37, which was 1 or 2
in frames 180 to 217 of `captures/linux-files.pcapng`, is the low byte of
`item_count`. <!-- [O] -->

The low byte of `attributes` gives the window's Kind label: File, Folder,
Alias, Unattached Alias, Folder Alias, or Volume (8). If the top 4 bits of byte
0x28 hold a value n that is not 0, the client selects entry n + 1 of its Color
menu, which has 7 entries. <!-- [S client `FUN_08075268`] --> The Linux server never sets a
color. <!-- [S `FUN_08095104`] -->

The window has the fields Size, Created, and Modified, in that order. The client
probably fills Created from `modified` and Modified from `created`, which agrees
with the times that the servers write. <!-- [I] -->

The Linux server always sends empty comments. <!-- [S `FUN_0804ef00`] --> The
MacUnix server 1.600 fills them with the item's Finder comment. <!-- [S server
`FUN_00036520`, `FUN_00036d68`] -->

### <a id="m411"></a>411 Set File/Folder Info
Initiator: Client. <!-- [S `FUN_0804f684`; O `captures/linux-files.pcapng` frame 89] -->

Struct `SetFileInfo` (dynamic):<a id="sSetFileInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 24 | `u8[24]` | `ignored_00` | Unused: 0. <!-- [S] --> |
| 0x18 | 1 | `u8` | `color` | The new color label in bits 4 to 7, with flag 0x80. <!-- [S client `FUN_08074254`] --> |
| 0x19 | 15 | `u8[15]` | `ignored_19` | Unused: 0. <!-- [S] --> |
| 0x28 | 4 | `u32` | `flags` | The fields to change; see below. |
| 0x2c | 2 | `u8[2]` | `ignored_2c` | Unused: 0. <!-- [S] --> |
| 0x2e | 2 | `u16` | `path_len` |  |
| 0x30 | 1 | `u8` | `ignored_30` | Unused: 0. <!-- [S] --> |
| 0x31 | 1 | `u8` | `name_len` |  |
| 0x32 | 1 | `u8` | `kind_len` |  |
| 0x33 | 1 | `u8` | `comments_len` |  |
| 0x34 | `path_len` | [`FilePath`](../encodings.md#sFilePath) | `path` | Frame 89 renames `Uploads [UL]/upload.txt` to `upload2.txt`. |
|  | `name_len` | `str` | `name` | The new name, with flag 0x01. |
|  | `kind_len` | `str` | `kind` | The new kind, with flag 0x04. |
|  | `comments_len` | `str` | `comments` | The new comments, with flag 0x02. |

The client writes the name, kind, and comments after the path, in that order.
<!-- [S client `FUN_08074254`] --> The server counts all three lengths in its
bound on the payload. <!-- [S `FUN_0804f684`] -->

The client sends only the fields that the user changed in its info window
(see [410 File/Folder Info](#m410)), and sets a flag for each one <!-- [S client
`FUN_08074254`] -->:

- 0x01: rename to `name`. It needs Rename (17).
- 0x02: set the comments.
- 0x04: set the kind (the window's Type field).
- 0x80: set the color in `color`.

Flags 0x86 need Set File/Folder Attributes (20). <!-- [S `FUN_0804f684`] -->
The Linux server and the Windows server 1.600 check that privilege and the
folder access, and then ignore the values. <!-- [S `FUN_0804f684`, server
`FUN_00405970`] --> The MacUnix server 1.600 sets the item's Finder comment
from `comments`. <!-- [S server `FUN_000079a0`, `FUN_00036338`] --> No 1.600
or later server reads bytes 0x00 to 0x17, 0x19 to 0x27, 0x2c, 0x2d, or 0x30.
<!-- [S] --> The Mac server 1.000 has an older layout, with u16 flags at 0x28.
<!-- [S server `FUN_10004490`] -->

Only the low byte of the flags counts. A rename needs Rename (bit 12) on the
parent folder, and the root cannot be renamed. Without Modify Folder Access
(28), the new name must keep the old name's bracket text, tag and owner, byte
for byte. A name that exists gets 0x30073, and a bad name 0x30076. A payload
shorter than 0x34 bytes plus the path and string lengths gets 0x10002. <!-- [S
`FUN_0804f684`, `FUN_08057f2c`, `FUN_08093e58`] -->

If it succeeds, there is no reply: frame 89 gets no Status for its txid. Frame
89 is 93 bytes, with no padding. <!-- [O] --> If it fails, the reply is a [1
Status](status.md#m1) error. <!-- [S] -->

Downloads and uploads use their own connection; see
[transfers.md](../transfers.md).

### <a id="m412"></a>412 Download File
Initiator: Client, on a transfer connection. Privilege: Download (10). <!-- [S
`FUN_08050984`, `FUN_080512b4`; O] --> Part of the [download
sequence](../transfers.md#download).

Struct `DownloadFile` (dynamic):<a id="sDownloadFile"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `data_offset` | Where to resume. |
| 0x08 | 8 | `u64` | `rsrc_offset` |  |
| 0x10 | 7 | `u8[7]` | `ignored` | Unused: 0 from the client, and the server does not read it. <!-- [S] --> |
| 0x17 | 1 | `u8` | `options` | Bit 0: plain (unencrypted) transfer. <!-- [S] --> |
| 0x18 |  | [`FilePath`](../encodings.md#sFilePath) | `path` |  |

The server reads only the two offsets, `options`, and the path. <!-- [S
`FUN_08050984`] --> The Linux client clears the request, and sets bit 0 when its
connection has option bit 0x40 set. <!-- [S client `FUN_080771cc`] --> That
option is probably the bookmark's Encrypt File Transfers check box, cleared.
<!-- [I] --> All the captured requests have options 0. <!-- [O] -->

The server checks the request in this order, and refuses it with [1
Status](status.md#m1) and the code given: <!-- [S `FUN_08050984`] -->

1. The user needs Download (10): 0x10014.
2. The payload must be at least 0x1a bytes: 0x10002.
3. No transfer may run on the connection: 0x10003.
4. The user needs Read/Download Files access in the folder that holds the file;
   see [the access check](folder-access.md#the-access-check): 0x10014.
5. A plain transfer needs [Disable Encryption (65)](../privileges.md): 0x10014.
6. The file must exist under the user's base folder: 0x30067. <!-- [S
   `FUN_08092db8`] -->
7. A file over 0x40000 bytes must be the user's only running download; see
   below: 0x640003.

The server rounds each offset down to a multiple of 0x1000. An offset at or
past the end of its fork becomes the fork's size, and still gets its [414
Download File (D)](#m414), with length 0. An offset of 5000 resumed at 4096,
and the 65904 bytes that came back match the full download from 0x1000. An
offset of 70000 on the 70000-byte file got an empty [414 Download File
(D)](#m414) (`captures/probe.pcapng` frames 271 to 281, 383 to 389, and 348
to 351; test `downloads`). <!-- [O] -->

Offsets and sizes are 64-bit everywhere. The server rounds the offset down
within its 64-bit value, seeks to it with `lseek64`, and sends the remaining
length as a 48-bit header length. <!-- [S `FUN_08050984`, `FUN_080945e0`] -->
Server 1.600 for Windows seeks with the high half too. <!-- [S `FUN_0042c600`]
--> So the data should start exactly at the rounded offset past 4 GiB as well.
But once, a download from `kdx.erb.pw` with an offset above 4 GiB began 0xF000
bytes past the rounded offset. It was not captured. <!-- [O] --> That server's
build is unknown, and the cause is open. A client should take the start as the
data fork size minus the [414 Download File (D)](#m414) length, not as the
rounded offset. <!-- [I] -->

The server refuses a file over 0x40000 bytes with code 0x640003 while the same
user already has a download running on another transfer connection, unless the
user has [Allow Simultaneous Downloads (25)](../privileges.md). <!-- [S
`FUN_08050984`] -->

The server replies with [413 Download File (R)](#m413). Then it streams:

1. [414 Download File (D)](#m414) with the request's txid and the reply bit set.
   The length is the number of data fork bytes that remain. The data follows.
2. **[414 Download File (D)](#m414)** with the server's own txid and the reply
   bit clear. The length is the number of resource fork bytes that remain (0
   here). The data follows.

After the first [414 Download File (D)](#m414) header, the server writes a
[412 Download File](#m412) history record with the path, and logs `Download`
and the name in quotes. Then it sets the speed limits; see [Speed
limits](../transfers.md#speed-limits). <!-- [S `FUN_08050984`] --> At the end,
it writes a [188 Finished File Download](administration.md#m188) history
record with the path. If the connection closes before the end, the record is
[186 Abort File Download](administration.md#m186). <!-- [S `FUN_080512b4`,
`FUN_0804a930`] --> If the file cannot be read to its end, the transfer fails
with 0x30074. <!-- [S `FUN_080512b4`] -->

### <a id="m413"></a>413 Download File (R)
Initiator: Server. Reply to [412 Download File](#m412). Part of the [download
sequence](../transfers.md#download).

Struct `FileStrings` (dynamic):<a id="sFileStrings"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 1 | `u8` | `name_len` |  |
| 0x01 | 1 | `u8` | `kind_len` |  |
| 0x02 | 1 | `u8` | `comments_len` |  |
| 0x03 | 1 | `u8` | `fourth_len` | At most 0x41. |
| 0x04 | `name_len` | `str` | `name` | `probe-dl.bin`. <!-- [O] --> |
|  | `kind_len` | `str` | `kind` | See [Kinds](#kinds). `exttype/bin`. <!-- [S `FUN_08050984`; O] --> |
|  | `comments_len` | `str` | `comments` | As in [410 File/Folder Info](#m410). Empty on Linux. <!-- [S; O] --> |
|  | `fourth_len` | `str` | `fourth` | Always empty; see below. <!-- [S; O] --> |

The four strings follow in the order of their lengths. <!-- [S `FUN_08050984`] -->
When the server reads [415 Upload File](#m415), it keeps `comments` as the
file's comments. <!-- [S `FUN_08051750`, `FUN_08051dec`] -->

The Linux, Windows, and MacUnix servers 1.600 and later all leave `fourth`
empty, and so does the Linux client. <!-- [S `FUN_0809553c`,
server `FUN_0042cfb0`, server `FUN_0002301c`, client `FUN_0810eb34`] --> Its
meaning is not decidable from these builds: each one has only a stub that gives
no string.

The server takes the times and attributes from the item's info, which describes
the original of an alias. The name is the last name of the request's path. If
the reply would be longer than 0x800 bytes, the server refuses the request with
0x10001. <!-- [S `FUN_08050984`] --> The reply is 99 bytes for a plain Linux
file:

Struct `DownloadInfo` (dynamic):<a id="sDownloadInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `data_size` | 0x11170 = 70000 |
| 0x08 | 8 | `u64` | `rsrc_size` |  |
| 0x10 | 8 | `u8[8]` | `ignored_10` | Unused: 0. <!-- [S] --> |
| 0x18 | 8 | `u64` | `created` | As in [410 File/Folder Info](#m410). <!-- [S] --> |
| 0x20 | 8 | `u64` | `modified` | As in [410 File/Folder Info](#m410). <!-- [S] --> |
| 0x28 | 8 | `u8[8]` | `ignored_28` | Unused: 0. <!-- [S] --> |
| 0x30 | 4 | `u32` | `attributes` | As in [401 File List](#m401): 1 for a file. <!-- [S; O] --> |
| 0x34 | 20 | `u8[20]` | `ignored_34` | Unused: 0. <!-- [S] --> |
| 0x48 |  | [`FileStrings`](#sFileStrings) | `strings` | The name, kind, comments, and a fourth string. |

The server fills the reply from the same item details as [410 File/Folder
Info](#m410). <!-- [S `FUN_08050984`] --> The Linux client keeps the whole
reply. <!-- [S client `FUN_080771cc`] --> The resource fork size is always 0 from
the Linux server and the Windows server 1.600, because each one gives size 0
for a resource fork. <!-- [S `FUN_08094558`, server `FUN_0042c570`] -->

### <a id="m414"></a>414 Download File (D)
Initiator: Server. The data for [412 Download File](#m412), sent after [413
Download File (R)](#m413), once for each fork. Part of the [download
sequence](../transfers.md#download).

Struct `FileData` (dynamic):<a id="sFileData"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | rest | `u8[]` | `data` | The bytes of one fork, with no framing. |

One [414 Download File (D)](#m414) header covers the whole fork, even past the
limits on normal payloads. A 600000-byte file came as a single [414 Download
File (D)](#m414) of length 600000, byte for byte, and a resume from 300000 came
as one [414 Download File (D)](#m414) of 300992 bytes from 299008
(`captures/kdx-cli.pcapng` frames 133 and 190). <!-- [O] -->
`kdx_proto::msg::file::FileData` holds the payload of [414 Download File
(D)](#m414) and [417 Upload File (D)](#m417) unchanged. The server reads data in
chunks that start at 0x10000 and grow to 0x80000. With a speed limit, the chunks
are multiples of 0x1000.

### <a id="m415"></a>415 Upload File
Initiator: Client, on a transfer connection. Privilege: Upload (11). <!-- [S
`FUN_08051750`, `FUN_08051dec`; O] --> Part of the [upload
sequence](../transfers.md#upload).

Struct `UploadFile` (dynamic):<a id="sUploadFile"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `data_size` |  |
| 0x08 | 8 | `u64` | `rsrc_size` |  |
| 0x10 | 7 | `u8[7]` | `ignored_10` | Unused: 0. <!-- [S] --> |
| 0x17 | 1 | `u8` | `options` | Bit 0: plain (unencrypted) transfer, as in [412 Download File](#m412). <!-- [S] --> |
| 0x18 | 8 | `u64` | `created` | As in [413 Download File (R)](#m413). <!-- [S client `FUN_08077d9c`; O] --> |
| 0x20 | 8 | `u64` | `modified` | As in [413 Download File (R)](#m413). <!-- [S client `FUN_08077d9c`; O] --> |
| 0x28 | 8 | `u8[8]` | `ignored_28` | Unused: 0. <!-- [S] --> |
| 0x30 | 4 | `u32` | `attributes` | 1 for a file. <!-- [S client `FUN_08077d9c`; O] --> |
| 0x34 | 18 | `u8[18]` | `ignored_34` | Unused: 0. <!-- [S] --> |
| 0x46 | 2 | `u16` | `folder_len` |  |
| 0x48 |  | [`FileStrings`](#sFileStrings) | `strings` | The name must not be empty. |
|  | `folder_len` | [`FilePath`](../encodings.md#sFilePath) | `folder` | The destination folder. |
|  | rest | `u8[]` | `rest` | Any bytes after the folder path. |

The server checks the request in this order, and refuses it with [1
Status](status.md#m1) and the code given: <!-- [S `FUN_08051750`] -->

1. The user needs Upload (11): 0x10014.
2. No transfer may run on the connection: 0x10003.
3. The payload must hold the fixed part, the four strings, and the folder path:
   0x10002.
4. The name must not be empty: 0x10002.
5. The user needs Create/Upload Files access in the folder itself: 0x10014.
6. A plain transfer needs [Disable Encryption (65)](../privileges.md): 0x10014.
7. No item in the folder may have the name: 0x30073.

Before step 5, the server cleans up the name: <!-- [S `FUN_0804a36c`] -->

- The names `.` and `..` become `-`, and `/` and NUL become `-` in other names.
- A `.lnk` extension, in any case, goes.
- A name with no extension gets the extension of the kind. For a kind such as
  `exttype/bin`, that is the 3 bytes after the prefix. For a known kind, see
  [Kinds](#kinds). A `.` at the end of the name goes first. <!-- [S
  `FUN_0806a10c`, `FUN_0806afcc`] -->

It writes to the partial file `<name>.prt`, which it opens or creates. On Unix,
only the server's user may read and write a new one. <!-- [S `FUN_080931f4`] -->
If the partial file is shorter than `data_size`, the upload resumes at its size
rounded down to a multiple of 0x1000. Else it resumes at `data_size`, and the
client has nothing left to send. Resource forks never resume. <!-- [S
`FUN_08051750`] --> When the upload is complete, the server sets the comments
if there are any, and then renames the file into place. It does not keep the
kind or the fourth string. <!-- [S `FUN_08051dec`] --> On Linux, setting the
comments does nothing. <!-- [S `FUN_08094e6c`] -->

The Linux client fills the times and attributes from the local file, as
milliseconds since 1900. <!-- [S client `FUN_08077d9c`] --> The server reads
only the sizes, `options`, `folder_len`, and the strings and path. It does not
read the times or the attributes. <!-- [S `FUN_08051750`] -->

After [416 Upload File (R)](#m416), the server writes a [415 Upload
File](#m415) history record with the folder path and the name joined, and logs
`Upload` and the name in quotes. <!-- [S `FUN_08051750`] -->

The server replies with [416 Upload File (R)](#m416). The client then sends:

1. A [417 Upload File (D)](#m417) header. Its length must equal the number of
   data fork bytes that remain, or the server fails with 0x40074. The data
   follows.
2. A **[417 Upload File (D)](#m417)** header for the resource fork, then its
   data. This build expects length 0 here. <!-- [S] -->

When both forks are complete, the server renames the file into place, writes a
[189 Finished File Upload](administration.md#m189) history record with the
path, and sends [418 Upload File (C)](#m418). If the connection closes before
the end, the record is [187 Abort File Upload](administration.md#m187), and the
partial file stays for a later upload to resume. <!-- [S `FUN_08051dec`,
`FUN_0804a930`] -->

### <a id="m416"></a>416 Upload File (R)
Initiator: Server. Reply to [415 Upload File](#m415). Part of the [upload
sequence](../transfers.md#upload).

The reply is 24 bytes:

Struct `UploadReply` (24 bytes):<a id="sUploadReply"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `data_offset` | The size of the partial file `<name>.prt`. Both sides resume at this value rounded down to a multiple of 0x1000. <!-- [S server `FUN_08051750`, client `FUN_00424090`] --> |
| 0x08 | 8 | `u64` | `rsrc_offset` | Always all ones. Resource forks do not resume. |
| 0x10 | 8 | `u8[8]` | `ignored` | Unused: 0 from the server, and the client does not read it. <!-- [S `FUN_08051750`, client `FUN_08077d9c`] --> |

### <a id="m417"></a>417 Upload File (D)
Initiator: Client. The data for [415 Upload File](#m415), sent after [416 Upload
File (R)](#m416), once for each fork. Part of the [upload
sequence](../transfers.md#upload).

Struct `UploadFileData` (dynamic):<a id="sUploadFileData"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 |  | [`FileData`](#sFileData) | `data` | See [414 Download File (D)](#m414). |

300000 bytes sent under one [417 Upload File (D)](#m417) header arrived byte for
byte (`captures/kdx-cli.pcapng` frame 244). <!-- [O] -->
`kdx_proto::msg::file::FileData` holds the payload unchanged, as for [414
Download File (D)](#m414).

### <a id="m418"></a>418 Upload File (C)
Initiator: Server. It completes [415 Upload File](#m415). Part of the [upload
sequence](../transfers.md#upload).

No payload.

The server sends this empty message with its own txid when both forks are
complete. <!-- [O `captures/linux-files.pcapng` frame 51] --> In that capture,
100 bytes uploaded to `Uploads [UL]` arrived byte for byte. <!-- [O] -->

### <a id="m419"></a>419 Notify Speed Limit
Initiator: Server. <!-- [O] -->

Struct `NotifySpeedLimit` (4 bytes):<a id="sNotifySpeedLimit"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `bytes_per_second` |  |

The server sends it on the session, not on the transfer connection, when the
speed limit of the user's downloads changes; see [Speed
limits](../transfers.md#speed-limits). <!-- [S `FUN_08052440`] --> It came
when a download started under the total outgoing speed limit. It held `00 00
50 00`, the 20480 bytes per second set in the server settings, and came right
after the [413 Download File (R)](#m413)
(`captures/linux-server-settings.pcapng` frames 106 and 110). <!-- [O] -->
`kdx_proto::msg::transfer::NotifySpeedLimit` re-encodes it.

## 420 to 429: Launch, trash and volumes

### <a id="m420"></a>420 Launch File
Initiator: Client. Privilege: Launch Programs (82).
<!-- [S `FUN_0804fa90`, client `FUN_0807455c`;
O `captures/linux-catalog-volumes.pcapng` frames 31 to 32] -->

Struct `LaunchFile` (dynamic):<a id="sLaunchFile"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u8[8]` | `ignored` | Unused: 0 from the client, and the server skips it. <!-- [S `FUN_0804fa90`, server `FUN_00405d00`, client `FUN_080762ac`] --> |
| 0x08 |  | [`FilePath`](../encodings.md#sFilePath) | `path` | The payload is at least 9 bytes. |

If it succeeds, the reply is [1 Status](status.md#m1) 0x1a4, and the server runs
the file. Frames 31 and 32 of `captures/linux-catalog-volumes.pcapng` launch
`lab-files/hello.sh` this way. <!-- [O] -->

### <a id="m421"></a>421 Empty Trash
Initiator: Client. Privilege: Empty Trash (13). The dispatcher handles it
itself. If it succeeds, the reply is [1 Status](status.md#m1) 0x1a5. <!-- [S]
-->

No payload.

The request is empty. <!-- [O `captures/linux-files.pcapng` frame 260] -->

### <a id="m422"></a>422 Volume Info
Initiator: Server. Reply to [409 Get File/Folder Info](#m409) when the path is
a single name that is a volume, and the user can see all volumes. <!-- [S
`FUN_0804ef00`, client `FUN_080758dc`; O `captures/linux-catalog-volumes.pcapng`
frames 50 to 51] -->

The reply is not padded. It is 93 bytes at frame 51:

Struct `VolumeInfo` (dynamic):<a id="sVolumeInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `total` | All ones if unknown. |
| 0x08 | 8 | `u64` | `free` | The client shows the used size as total minus free. |
| 0x10 | 8 | `u64` | `modified` | Time. |
| 0x18 | 8 | `u64` | `created` | Time. |
| 0x20 | 4 | `u32` | `item_count` | 0xffffffff if unknown. |
| 0x24 | 2 | `u8[2]` | `ignored_24` | 0. <!-- [S] --> |
| 0x26 | 1 | `u8` | `disk_type` | 1 RAM, 2 Network, 3 Cartridge, 4 Hard Disk, 5 CD, 6 DVD, 7 Floppy. 0 for `/tmp`. <!-- [S; O] --> |
| 0x27 | 5 | `u8[5]` | `ignored_27` | 0. <!-- [S] --> |
| 0x2c | 4 | `u32` | `ignored_2c` | Always 0x88; see below. <!-- [S; O] --> |
| 0x30 | 4 | `u32` | `icon` | 0x3d <!-- [O] -->; see below. |
| 0x34 | 16 | `u8[16]` | `ignored_34` | Unused: 0. <!-- [S] --> |
| 0x44 | 4 | `u32` | `flags` | Bit 0: the name can be edited. Bit 1: the comments can be edited. |
| 0x48 | 4 | `u32` | `flags_mask` | The client ANDs it with 0x44. |
| 0x4c | 2 | `u8[2]` | `ignored_4c` | Unused: 0. <!-- [S] --> |
| 0x4e | 1 | `u8` | `name_len` |  |
| 0x4f | 1 | `u8` | `ignored_4f` | 0. The new name's length in [423 Set Volume Info](#m423). <!-- [S] --> |
| 0x50 | 1 | `u8` | `format_len` |  |
| 0x51 | 1 | `u8` | `comments_len` |  |
| 0x52 | 2 | `u8[2]` | `ignored_52` | Unused: 0. <!-- [S] --> |
| 0x54 | `name_len` | `str` | `name` | `/tmp` at frame 51. <!-- [O] --> |
|  | `format_len` | `str` | `format` | The file system name, such as `tmpfs` at frame 51. <!-- [O] --> |
|  | `comments_len` | `str` | `comments` |  |

The strings follow in the order that the table shows. <!-- [S `FUN_0804ef00`] -->

On Linux, the sizes and the item count are all ones, and the times are 0. <!--
[O] --> `kdx_proto::msg::file::VolumeInfo` re-encodes the reply byte for byte.
The client's labels are Free Size, Used Size, Total Size, Item Count, Disk Type,
Format, Created, Modified, and Comments. The client makes the name or comments
field read-only when its bit is clear. <!-- [S client `FUN_080a0410`] -->

The server sends 0 at 0x4f. The client counts 0x4f in its bound on the payload,
but reads the format right after the name. <!-- [S server `FUN_0804ef00`, client `FUN_080758dc`] -->

Server 1.620 for Linux writes `caps & 2 | 1` to both 0x44 and 0x48, where `caps`
is the constant 0x39. So the name can always be edited, and the comments never
can. <!-- [S `FUN_0804ef00`, `FUN_08096780`] --> Both words are `00000001` in
frame 51 of `captures/linux-catalog-volumes.pcapng`, which also ends with the
format, `tmpfs`. <!-- [O] -->

The Linux server takes the disk type and the icon from the volume's device in
the mount table. <!-- [S `FUN_08096e88`] -->

| Device | `disk_type` | `icon` |
|---|---|---|
| A name with `@`, for a network share | 2 | 0x3e |
| `/dev/hd*` | 4 | 0x3d |
| A CD-ROM | 5 | 0x3f |
| `/dev/fd*` | 7 | 0x41 |
| Any other | 0 | 0x3d |

The server keeps the disk type as a u32 at 0x24 whose second byte, 0x26, is the
disk type, so bytes 0x24, 0x25, and 0x27 are always 0. <!-- [S `FUN_08096e88`]
--> The client reads only byte 0x26 there, and does not read 0x28 to 0x2f or
0x34 to 0x43. <!-- [S client `FUN_080758dc`] --> The Linux server and the MacUnix
server 1.600 always write 0x88 at 0x2c. <!-- [S `FUN_08096e88`, server
`FUN_00036d68`] --> No client reads it, so its meaning is not decidable from
these builds. The MacUnix server gives the number of files and folders as
`item_count`. <!-- [S server `FUN_00036d68`, `FUN_00037aa4`] -->

### <a id="m423"></a>423 Set Volume Info
Initiator: Client. Privilege: See All Volumes (22).
<!-- [S `FUN_0804f8d0`, client `FUN_08074420`;
O `captures/linux-catalog-volumes.pcapng` frames 53 to 54] -->

The request has the layout of [422 Volume Info](#m422), but different strings.
At 0x54 come the volume's current name, the new name, the format (ignored), and
the comments. In the flags at 0x44, bit 0 renames the volume, and bit 1 sets the
comments. The client sets a bit only for a field that the user edited, and sends
nothing if the user edited neither. <!-- [S client `FUN_08074420`] -->

Struct `SetVolumeInfo` (dynamic):<a id="sSetVolumeInfo"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 68 | `u8[68]` | `ignored_00` | The server ignores it. |
| 0x44 | 4 | `u32` | `flags` | Bit 0 renames the volume. Bit 1 sets the comments. |
| 0x48 | 6 | `u8[6]` | `ignored_48` | The server ignores it. |
| 0x4e | 1 | `u8` | `name_len` |  |
| 0x4f | 1 | `u8` | `new_name_len` |  |
| 0x50 | 1 | `u8` | `format_len` |  |
| 0x51 | 1 | `u8` | `comments_len` |  |
| 0x52 | 2 | `u8[2]` | `ignored_52` | The server ignores it. |
| 0x54 | `name_len` | `str` | `name` | The volume's current name. |
|  | `new_name_len` | `str` | `new_name` |  |
|  | `format_len` | `str` | `format` | Ignored. |
|  | `comments_len` | `str` | `comments` |  |

The strings follow in the order that the table shows. <!-- [S `FUN_0804f8d0`] -->

If it succeeds, there is no reply, and the server writes history record
0x1a7. <!-- [S] -->

A request shorter than 0x54 bytes, or too short for its four strings, gets
0x1000a. A name that is not the path of an item on the host gets 0x30066.
Both errors come before the flags take effect. <!-- [S `FUN_0804f8d0`,
`FUN_08092ab4`] -->

In Server 1.620 for Linux, both setters are stubs. <!-- [S `FUN_08096530`,
`FUN_08094e6c`] --> Renaming throws 0x10005 (module 0x46, line 0x87f) before the
server writes the history record, and the client gets a [1 Status](status.md#m1)
error with it. In frame 53 of `captures/linux-catalog-volumes.pcapng`, [423 Set
Volume Info](#m423) has flags `00000001`, the name `/tmp`, and the new name
`/tmp-renamed`. Frame 54 is the error, at module 0x46, line 2175. <!-- [O] -->
Setting the comments does nothing. Frame 53 is 100 bytes, with no padding, and
every field except the flags and the string lengths is 0. <!-- [O] -->
`kdx_proto::msg::file::SetVolumeInfo` re-encodes it byte for byte (test
`linux_catalog_volumes`).

## 450 to 459: Catalog and search

### <a id="m450"></a>450 Generate Catalog
Initiator: Client. Privilege: Modify Server Settings (61).
<!-- [S `FUN_0805a728`, `FUN_0805a878`;
O `captures/linux-catalog-volumes.pcapng` frames 23 to 26] -->

The request is empty, or a u32 of flags. Bit 0 cancels a running catalog, and
only the user who started it can cancel it. The server reads only bit 0. <!--
[S `FUN_0805a728`] --> The Linux client sends an empty request to start a
catalog, and the flags 1 to cancel one. <!-- [S client `FUN_080619f0`] -->

Struct `GenerateCatalog` (4 bytes):<a id="sGenerateCatalog"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `flags` | Bit 0 cancels. The client can leave out the whole payload for 0. |

A second start while a catalog is running gets [1 Status](status.md#m1) 0x30075.
The server writes history record 0x1c2 and builds an index of all files. [450
Generate Catalog](#m450) itself gets no reply. The server sends progress in [451
Generate Catalog (S)](#m451) to the user who started it.

A cancel when no catalog is running, or from a user who did not start it, does
nothing and gets no reply. <!-- [S `FUN_0805a728`] -->

### <a id="m451"></a>451 Generate Catalog (S)
Initiator: Server. Progress for [450 Generate Catalog](#m450).

The server sends this to the user who started the catalog, at most every 2000
ms, and a final one when it is done:

Struct `CatalogStatus` (8 bytes):<a id="sCatalogStatus"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `flags` | 0x00000001: done. |
| 0x04 | 4 | `u32` | `items` | The number of items indexed so far. |

In `captures/linux-catalog-volumes.pcapng`, the empty [450 Generate
Catalog](#m450) at frame 23 gets `00000000 00000002` (frame 24), then `00000001
0000000b` (frame 26). <!-- [O] -->

### <a id="m452"></a>452 File Search
Initiator: Client. <!-- [S `FUN_0805abc0`; O `captures/linux-catalog-volumes.pcapng` frames 28 to 29] -->

A search is one request and one reply:

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 452 File Search
    S->>C: 453 File Search (R)
```

The request is at least 0x58 bytes. Byte 0x54 is the query length, which must be
at least 3; the client checks this too. The query starts at 0x58.

Struct `FileSearch` (dynamic):<a id="sFileSearch"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 84 | `u8[84]` | `ignored_00` | Unused: 0 from the client, and the server does not read it. <!-- [S] --> |
| 0x54 | 1 | `u8` | `query_len` |  |
| 0x55 | 3 | `u8[3]` | `ignored_55` | Unused: 0 from the client, and the server does not read it. <!-- [S] --> |
| 0x58 | `query_len` | `str` | `query` | At least 3 bytes. |

The Linux client clears the 0x58-byte header and sets only the query length.
Its search window has no other options. <!-- [S client `FUN_08061b10`] --> The
Windows server 1.600 also reads only the query length and the query.
<!-- [S server `FUN_00416000`] -->

The server checks no privilege. A request shorter than 0x58 bytes gets
0x10002. <!-- [S `FUN_0805abc0`] --> If there is no catalog, the reply is
[1 Status](status.md#m1) 0x640001, as in `captures/linux-files.pcapng`.
<!-- [O] -->
The server checks for the catalog before the query, so a query shorter than 3
bytes gets 0x10002 only when there is a catalog. <!-- [S `FUN_0805abc0`] --> With
a catalog, the server writes history record 0x1c4 and replies with
[453 File Search (R)](#m453).

### <a id="m453"></a>453 File Search (R)
Initiator: Server. Reply to [452 File Search](#m452).

The reply is a u32 count and at most 100 entries, each padded to a multiple of
4:

Struct `FileSearchReply` (dynamic):<a id="sFileSearchReply"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 4 | `u32` | `entries_count` |  |
| 0x04 | `entries_count` | [`FileSearchEntry`](#sFileSearchEntry)`[]` | `entries` |  |

Struct `FileSearchEntry` (dynamic):<a id="sFileSearchEntry"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 8 | `u64` | `size` |  |
| 0x08 | 8 | `u64` | `created` | As in [401 File List](#m401). <!-- [S] --> |
| 0x10 | 8 | `u64` | `modified` | As in [401 File List](#m401). <!-- [S] --> |
| 0x18 | 4 | `u32` | `path_len` | The client reads only the low 16 bits. <!-- [S client `FUN_080622d0`] --> |
| 0x1c | 4 | `u8[4]` | `ignored_1c` | Unused: 0. <!-- [S] --> |
| 0x20 | 4 | `u32` | `attributes` | As in [401 File List](#m401). |
| 0x24 | 10 | `u8[10]` | `ignored_24` | Unused: 0. <!-- [S] --> |
| 0x2e | 2 | `u16` | `item_count` | As in [401 File List](#m401). <!-- [S] --> |
| 0x30 | 4 | `u8[4]` | `ignored_30` | Unused: 0. <!-- [S] --> |
| 0x34 | 1 | `u8` | `kind_code` | As in [401 File List](#m401). 0x10 for `a.txt`. <!-- [S; O] --> |
| 0x35 | 1 | `u8` | `name_len` | Always 0. <!-- [S] --> |
| 0x36 | 1 | `u8` | `kind_len` | 0 when `kind_code` gives the kind. <!-- [S] --> |
| 0x37 | 1 | `u8` | `comments_len` | Always 0. <!-- [S] --> |
| 0x38 | `name_len` | `str` | `name` | Probably the name, as in [401 File List](#m401). <!-- [I] --> |
|  | `kind_len` | `str` | `kind` | See [Kinds](#kinds). |
|  | `comments_len` | `str` | `comments` | Probably the comments, as in [401 File List](#m401). <!-- [I] --> |
|  | `path_len` | [`FilePath`](../encodings.md#sFilePath) | `path` | The item's full file path, root first. |
|  | pad4 | `u8[]` | `padding` |  |

The server leaves out the items that the user cannot see through folder access.
If nothing matches, the reply is an empty [453 File Search (R)](#m453).

Frame 29 of `captures/linux-catalog-volumes.pcapng` has one match for `a.txt`:
size 6, attributes 1, kind code 0x10, no strings, and a path length of 0x16 for
the path `lab-files`, `a.txt`. <!-- [O] --> Apart from `path_len` and bytes 0x30
to 0x33, the entry has the layout of a [401 File List](#m401) entry. The server
never sends a name or comments, so the item's name is only in its path. The
client skips the name and comments, shows the kind, and uses the path.
<!-- [S `FUN_0805abc0`, client `FUN_080622d0`] --> `kdx_proto::msg::file` re-encodes [420 Launch
File](#m420) and [450 Generate Catalog](#m450) to 453 byte for byte (test
`linux_catalog_volumes`).
