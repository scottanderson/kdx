# Session: 104–118

Status: ready-for-agent
Type: research
Targets: [104 User Departed](../../../docs/protocol/messages/session.md#m104),
[105 Server Info](../../../docs/protocol/messages/session.md#m105),
[107 Server Greeting](../../../docs/protocol/messages/session.md#m107),
[108 Ping](../../../docs/protocol/messages/session.md#m108) and
[109 Pong](../../../docs/protocol/messages/session.md#m109),
[110 Set Mini User Icon](../../../docs/protocol/messages/session.md#m110) and
[111 Mini User Icon Changed](../../../docs/protocol/messages/session.md#m111),
[112 (unnamed)](../../../docs/protocol/messages/session.md#m112),
[113 Get Extra Server Info](../../../docs/protocol/messages/session.md#m113) and
[114 Extra Server Info](../../../docs/protocol/messages/session.md#m114),
[118 (unnamed)](../../../docs/protocol/messages/session.md#m118)

Docs: `docs/protocol/messages/session.md`.
[100 to 103](../../../docs/protocol/messages/session.md#m100) and the icon are
in issue 02, [117 SKPK](../../../docs/protocol/messages/session.md#m117) in
issue 14.

## Gaps

- [ ] `docs/protocol/handshake.md`'s sub-version row cites the server's version
  callback by its bare address, `0x080526e0`. Define a function there in
  Ghidra and cite it as `FUN_080526e0`. Still open: this needs Ghidra.
- [x] [104 User Departed](../../../docs/protocol/messages/session.md#m104): byte
  0x04 is 7 in every capture; 0x05..0x07 are 0.
  `UserDeparted::value_4` holds it.
- [x] [105 Server Info](../../../docs/protocol/messages/session.md#m105) 0x00,
  32 bytes: the table says "probably a session ID
  for transfer connections", <!-- [I] --> while Transfer connections says it is
  the account key for an attached login. Reconcile them. Done: it is the key
  that a transfer connection logs in with, the first 16 bytes of the account
  key and then 16 random bytes for each login (test `session_key`).
- [ ] [105 Server Info](../../../docs/protocol/messages/session.md#m105) 0x20:
  the table calls it the File Transfer port, <!-- [S] --> but `ServerInfo::server_value` says
  "unknown meaning". Rename the field, and confirm with a capture whose server
  has a File Transfer port set (Linux). Every
  [105 Server Info](../../../docs/protocol/messages/session.md#m105) in the 22
  captures has 0 there, so none covers it. The field is now
  `file_transfer_port`; the capture is handed off as capture-gaps 16.
- [x] [105 Server Info](../../../docs/protocol/messages/session.md#m105)
      0x2c..0x45 are missing from the table.
- [x] [105 Server Info](../../../docs/protocol/messages/session.md#m105) 0x46,
      u16 2: name it from the client's version check. Done: `compat_level`;
      Server 1.520 sends 0.
- [x] [105 Server Info](../../../docs/protocol/messages/session.md#m105) third
  string (≤ 0x7f): what fills it, and does the client show it?
- [x] [107 Server Greeting](../../../docs/protocol/messages/session.md#m107)
  0x00, u32 0. Done: copied from the greeting section of the settings; the
  client skips it.
- [x] [108 Ping](../../../docs/protocol/messages/session.md#m108) /
  [109 Pong](../../../docs/protocol/messages/session.md#m109): only `kdx-probe`
  has sent them. Does Client 1.620 beta 5 send
  [108 Ping](../../../docs/protocol/messages/session.md#m108), and when? Static
  first; a capture only if it does. No GUI capture has one, though the GUI
  session on port 42252 of `linux-tracker` stays open 725 s (frames 1–93).
  Done: every 300 s when a preference is on; `linux-dcc-voice-failed` frame 169
  has one. Capture-gaps 16 checks the preference.
- [x] [110 Set Mini User Icon](../../../docs/protocol/messages/session.md#m110):
  the status byte has values 0 and 1 <!-- [O] -->
  (`linux-server-settings` frames 210, 215, `/away` and `/back`); any
  others the client sends? 0x01..0x03 are 0. Done: a mini icon index, 0 to
  0x13, from `/away`, `/afk`, `/back`, and `/xicon`; the field is now `index`.
  Capture-gaps 16 checks the other values.
- [x] [112 (unnamed)](../../../docs/protocol/messages/session.md#m112): a
  provisional name. No Linux build names it; check the name tables of the
  Windows client 1.600 and Windows server 1.600, and settle on a name or keep it
  provisional with the evidence. Done: both Windows tables give "Unknown!", so
  it stays provisional; the Show Greeting menu item sends it.
- [x] [113 Get Extra Server Info](../../../docs/protocol/messages/session.md#m113)
  and [114 Extra Server Info](../../../docs/protocol/messages/session.md#m114):
  0x00, 0x10 bytes; the "OS values" at 0x24 and 0x28
  (`ExtraServerInfo::os_value_24`, `os_value_28`); 0x2d..0x2f. Read how the
  Linux server fills them (`FUN_080619d8`).
- [x] [118 (unnamed)](../../../docs/protocol/messages/session.md#m118): "reports
  whether the client is registered", <!-- [I] --> and the name is provisional. The server's
  use is read; <!-- [S] --> settle the name from the client's sender (`FUN_0804c01c`,
  `FUN_08107e04`) or keep it provisional. Done: no name table of the Linux or
  Windows builds names it, so it stays provisional.

## Comments

2026-12-24: every gap but the first is settled from the decompiles and the
captures, or handed off as
[capture-gaps 16](../../capture-gaps/issues/16-session-ping-icons-transfer-port.md),
which confirms the File Transfer port, the ping preference, and the other mini
icons. The first gap needs Ghidra to define a function at 0x080526e0; when that
is done, set `Status: done`.
