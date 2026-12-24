# Folder access: 1100–1107

Status: done
Type: research
Targets:
[1106 Get Folder Access List](../../../docs/protocol/messages/folder-access.md#m1106)
and
[1107 Folder Access List](../../../docs/protocol/messages/folder-access.md#m1107),
the folder access record
([1100 Create Folder Access](../../../docs/protocol/messages/folder-access.md#m1100),
[1104 Folder Access Info](../../../docs/protocol/messages/folder-access.md#m1104),
[1105 Set Folder Access](../../../docs/protocol/messages/folder-access.md#m1105))

Docs: `docs/protocol/messages/folder-access.md`. Captures: `linux-files`,
`linux-accounts-folder-access`, `linux-folder-access-guest`.

## Gaps

- [x] [1106 Get Folder Access List](../../../docs/protocol/messages/folder-access.md#m1106)
  request: the optional u32, of which only the top byte's bit 0 is
  read. <!-- [S] --> Confirm no other bit matters.
  Fixed: only bit 0 of the u32 (its low byte, not its top byte) is read.
- [x] [1107 Folder Access List](../../../docs/protocol/messages/folder-access.md#m1107)
  entry: 0x00 is named flags in the doc <!-- [S] --> but `FolderAccessItem::unknown_00` in
  code, and 0x04 is the icon in the doc but `item_id` in code; rename them.
  Fixed: `flags` and `icon`.
- [x] [1107 Folder Access List](../../../docs/protocol/messages/folder-access.md#m1107)
  entry: 0x08 (8 bytes, "not written by the server"); 0x10 (`unknown_10`); the
  second string (`second`).
  Fixed: 0x08 is 0 and unread; 0x10 copies record byte 0xac and is unread; the
  second string is the owner (`owner`).
- [x] Record 0x00, a u32 (`FolderAccess::unknown_00`).
  Fixed: unread, and 0 from both clients and the built-in items.
- [x] Record 0x0c: the first class rule, 0xfffe0000 in both lab items, is
  "probably Administrator's"; <!-- [I] --> 0x8c is "probably the owner's rule"
  <!-- [I] --> (`FolderAccess::rule`). Confirm both from the access check
  `FUN_08057e5c`.
  Fixed: rules are by class index from 0x0c, and 0x8c is `owner_rule`. The old
  code read `rule` at 0x0c and the class rules one slot late.
- [x] The low u16 of each rule, and permission bit 15.
  Fixed: no reader, and no client menu item sets them.
- [x] Record 0x90 (0x1d bytes of 0), 0xb0 (`unknown_b0`, perhaps the
  second string's length), <!-- [I] --> 0xb2 (6 bytes).
  Fixed: 0x90 is unread (
  [1107 Folder Access List](../../../docs/protocol/messages/folder-access.md#m1107)
  copies 0xac). 0xb0 and 0xb2 to 0xb7 are string lengths (`ignored_b0`,
  `ignored_b2`) that the server counts and nothing reads.
- [x] Audit (01):
  [1100 Create Folder Access](../../../docs/protocol/messages/folder-access.md#m1100)
  and
  [1104 Folder Access Info](../../../docs/protocol/messages/folder-access.md#m1104)
  lost byte 0xc1, 01 (`linux-folder-access-guest` 21, 28). Fixed:
  `FolderAccess::padding` keeps the bytes after the strings.
- [x] Is that byte uninitialized padding, as the client sends it?
  Fixed: yes; the client clears only the first 0xb8 bytes of its buffer.
- [x] Audit (01): no codec for
  [1101 Delete Folder Access](../../../docs/protocol/messages/folder-access.md#m1101),
  [1102 Folder Access Deleted](../../../docs/protocol/messages/folder-access.md#m1102),
  [1103 Get Folder Access](../../../docs/protocol/messages/folder-access.md#m1103)
  (a name), or
  [1106 Get Folder Access List](../../../docs/protocol/messages/folder-access.md#m1106)
  with its optional u32 (`linux-accounts-folder-access` 70, 71, 60;
  `linux-files` 23). Fixed: `FolderAccessName` and `GetFolderAccessList`, which
  keeps the bytes after the u32, or a payload under 4 bytes, in `rest`.

## Comments

2026-12-24: All gaps are settled from Server 1.620 and Client 1.620 beta 5,
with Client 1.600 for Windows for the record builder. No capture is needed.
The access check (`FUN_08057e5c`) indexes the rules from 0x0c by class, and uses
slot 0x20 (0x8c) for the owner; the docs now describe it under "The access
check", with the names that the server branch uses (`owner_rule`, `owner`).
The 11 bytes at 0xad are all string lengths, so `FolderAccess` now keeps the
six strings of 0xb2 to 0xb7 (`ignored_b2`), as it keeps the string of 0xb0
(`ignored_b0`), and finds `current_name` between them, as the server does. The
[1106 Get Folder Access List](../../../docs/protocol/messages/folder-access.md#m1106)
doc said "top byte"; the server reads the low byte of the big-endian u32,
and Client 1.620 sends 1.
