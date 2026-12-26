# Server settings blob: 170–173

Status: done
Type: research
Targets:
[171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171)
and
[172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)

Docs: `docs/protocol/messages/administration.md`,
[170 Get Server Settings](../../../docs/protocol/messages/administration.md#m170).
Captures: `linux-server-settings`, `linux-catalog-volumes`, `linux-tracker`,
`probe`.

The blob is the server's settings file (`%KDXSSTG`). Only a few fields of
the main section are named, and most sections are unexplained.
`ServerSettings` keeps the unnamed bytes as sent.

The tracker's settings blob (`%KDXTSTG`, `docs/protocol/tracker.md`
[711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711))
has the same shape and is fully read: a section table of 11 entries, then one
"present" byte per section at 0x6c. The server's 12 bytes at 0x64 may be the
same kind of table. <!-- [I] -->

## Gaps

- [x] 0x0c, the section table: "11 entries of u32 offset, u32 length".
  <!-- [I] --> Confirm from the parser.
- [x] Name every section. Entry 0 is the main section, 3 the greeting, 5
  the icon; entries 1, 2, 4, 6, and 8–10 are empty in every capture; entry
  7 points at the end of the blob with length 0 in a
  [171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171)
  and is 0 in a
  [172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172).
- [x] 0x64, 12 bytes: `01 01 01 01 00 01 00 02 00 00 00 00` in a
  [171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171),
  and 0 at 0x69 and 0x6b in some
  [172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
  messages.
- [x] The main section from 0x70 to its end. Named so far: 0x93 bit 1
  (greeting enabled), 0xa8 (total outgoing speed limit), 0xc2 (a length),
  and the server name at 0xcc. <!-- [I] --> Map the server's in-memory settings
  (port at +0x258, File Transfer port at +0x260, Register with Trackers at
  +0x27c, …) to blob offsets through the parser and writer, and match each
  to a control in the client's Server Settings window.
- [x] The tracker entries (Name, Comments, Address, Login, password key, an
  unused string, six groups; `docs/protocol/tracker.md`): which section holds
  them, and their layout. Already captured: `linux-tracker` frame 20 adds the
  entry `lab` / `comments` / `127.0.0.1` / `trk-login` / `Lab, Lab2`, and
  frame 252 changes its groups to `Lab`.
- [x] Anything else the window edits (ports, limits, bans, base folders).
- [x] [173 Set Server Settings Done](../../../docs/protocol/messages/administration.md#m173):
      confirm the empty payload.

Once the parser is read, a Linux capture that changes one setting at a time
in the Server Settings window confirms the map. Write it as a capture-gaps
issue. These changes are already captured, so the sweep can skip them:

| Setting | Capture and frames |
|---|---|
| server name `Lab Server` | `linux-server-settings` 40 |
| greeting text, and Enable on the Greeting panel | `linux-server-settings` 40, 56 |
| server icon | `linux-server-settings` 40 (the 764-byte [172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)) |
| Total Outgoing Speed Limit on and off | `linux-server-settings` 40, 225; `linux-catalog-volumes` 69, 174 |
| a tracker entry added, then its groups changed | `linux-tracker` 20, 252 |

## Comments

- 2026-12-24: Done from the parser `FUN_08060268`, the builder
  `FUN_0805f754`, the tracker record parser `FUN_08061c10`, the handlers
  `FUN_0805f598` and `FUN_0805f638`, and Client 1.620 beta 5's reader
  `FUN_0808bf08` and builder `FUN_0808c878`. The table at 0x0c is 11 entries
  of offset and length. The 11 bytes at 0x64 are one format byte for each
  section (1, or 2 for section 7); 0x6f is the tracker count. Section 7 is the
  saved chat rooms, only in `KDXServer.stg`; sections 4, 6, and 8 to 10 have no
  reader or writer. The main section's ports are `u32` at 0x10 (File
  Transfer), 0x14 (alternate), and 0x24; 0x00 holds the window bounds and 0x2c
  the tracker server ID, both only in the file. A tracker record holds the
  password key at 0x18 and six groups at 0x1a; an allow/deny rule's 0x10 is a
  flags word with bit 0 allow. Renamed in `kdx-proto`: `section_versions`,
  `window_bounds`, `server_id`, `password_key`, `groups` (6 strings),
  `AddressRule::flags`, and the `ignored_*` fields; the ports became `u32`.
  [173 Set Server Settings Done](../../../docs/protocol/messages/administration.md#m173)
  is empty, and the server sends it even when it rejects the blob.
- 2026-12-24: A capture that ties each field to its control and holds the
  first allow/deny record on the wire is
  [capture-gaps 13](../../capture-gaps/issues/13-server-settings-sweep.md).
