# Check the string order of every message that has several strings

Status: done
Type: task
Targets: every struct with two or more `str` rows

The wire order of the strings can differ from the order of their length
bytes. [203 Chat Window Info](../../../docs/protocol/messages/chat.md#m203),
[402 Create Folder](../../../docs/protocol/messages/files.md#m402),
[610 News Message](../../../docs/protocol/messages/news.md#m610),
[611 Post News Message](../../../docs/protocol/messages/news.md#m611), and
[803 Process List](../../../docs/protocol/messages/processes.md#m803) do it, and
[803 Process List](../../../docs/protocol/messages/processes.md#m803) has a
third string that a capture had hidden. A table that lists the strings
in the length order would be wrong for a non-empty case that no capture shows.

The scan on 2026-10-16 compared each table's string rows with its length rows.
That finds only the mismatches the tables already show. It does not read the
code. For every struct that has two or more `str` rows, compare the string
order with the decompiled server writer or reader, and the client's.

## Gaps

- [x] List the structs with two or more `str` rows, and for each the function
  that reads or writes the strings.
- [x] For each, record that the order matches the code, or fix the table, the
  `kdx-proto` codec, and the note on the page.
- [x] Check that no length byte goes unread, as 0x3b did in
  [803 Process List](../../../docs/protocol/messages/processes.md#m803). A
  length row that the docs call ignored may hold a string length.
- [x] Record in each struct the evidence tag for the order. Captures with
  empty strings do not count.

Done when every multi-string struct has its order checked against the code.

## Comments

2026-12-24: Every struct with two or more `str` rows now has an `[S]` tag for
its string order, next to its table. Most tables were right. The code showed
seven structs whose tables called a length byte ignored, or put a string in the
wrong place:

- `FileListEntry` 0x37 and `FileInfo` 0x3f are the lengths of a third string
  after the kind: the comments, which the MacUnix server 1.600 fills from the
  Finder comment in `FileInfo`. Server 1.620 sends it empty.
- `SetFileInfo` 0x32 and 0x33 are the kind and comments lengths. The client
  writes them after the name.
- `FileSearchEntry` has the name length at 0x35, the kind length at 0x36, and
  the comments length at 0x37, with the strings before the path. The old table
  called 0x36 the name length; the capture's 0 there was an empty kind.
- `FolderAccess` 0xb0 is the length of a fourth string (`ignored_b0`) before the
  current name, and 0xb2 to 0xb7 are the lengths of six strings (`ignored_b2`)
  after it. Nothing reads them, but the server counts them in the payload
  length.
- `ChatInvitation` 0x1a is the topic length, with the topic after the name, as
  the server-chat work has it.
- `UserInfo` 0x3e is the length of the user's info text, after the nick, and
  0x42 and 0x43 are the lengths of two strings at the end, which no server
  writes.

The `kdx-proto` codecs now read those strings, and
`crates/kdx-proto/tests/round_trip.rs` checks a non-empty case of each. The
names are the ones that the per-area issues use for the same bytes: `kind_code`
and `kind` and `comments` in the file structs and `FileStrings`, and
`ignored_b2` in `FolderAccess`. Two length bytes are counted only in a client's
bound on the payload, so no later byte moves with them, and they stay ignored
bytes: `ChatWindowInfo` 0x23 and `VolumeInfo` 0x4f. The pages say so. [Issue
13](13-tracker.md) reads two more unused strings, those of `SettingsGroup` 0x1a
and 0x1b. No code shows their order.

The single-string structs were checked for a hidden length byte too. Only
`DccAddress` 0x0f is one: the client adds it to the address length to step to
the next entry of
[223 Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m223), so
[issue 06](06-chat-private-messages.md) reads it as a string. No Linux reader
counts the byte after the length in `DisconnectUser` (0x15), `SetChatTopic`
(0x0b), `ExtraServerInfo` (0x2d), or `FileSearch` (0x55).
