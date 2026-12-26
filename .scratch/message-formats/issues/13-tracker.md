# Tracker: registration, 115/116, 700–721

Status: done
Type: research
Targets: the UDP registration,
[701 Tracker Group List](../../../docs/protocol/messages/tracker.md#m701),
[702 Get Tracker Server List](../../../docs/protocol/messages/tracker.md#m702),
[703 Tracker Server List](../../../docs/protocol/messages/tracker.md#m703),
[711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711)
and
[712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712),
[721 TrackerServ Statistics](../../../docs/protocol/messages/tracker.md#m721),
[115 Get My Address](../../../docs/protocol/messages/session.md#m115) and
[116 Your Address](../../../docs/protocol/messages/session.md#m116) and
[107 Server Greeting](../../../docs/protocol/messages/session.md#m107)
on a tracker

Docs: `docs/protocol/tracker.md`. Captures: `linux-tracker`, `kdx-tracker`,
`kdx-tracker-gui`, `kdx-cli-tracker`. Use Tracker 1.110 for Linux
(`kdxtracker`); the Windows tracker only if the Linux one can't settle a
gap.

## Gaps

UDP registration (server `FUN_08060e4c`, tracker `FUN_0804c048`,
`FUN_0804b604`):

- [x] 0x1c (8 bytes of 0), 0x26 (13 bytes of 0), 0x3e (2 bytes of 0).
- [x] len0 at 0x33 and len4 at 0x37 are always 0, and their strings are
  never sent. Find a writer or reader for each.
- [x] The server ID at 0x0c: Tracker 1.110 ignores it. Check whether
  anything else reads it.
- [x] A tracker's own registration to its upstream trackers (flags bit 0,
  `FUN_0804df70`) has not been captured. It needs two Linux trackers in
  the lab, or Tracker 1.110 registering with `kdx-tracker`; `kdx-lab`
  runs one tracker today. Hand it off as a capture-gaps issue. Every
  registration on record comes from a server.

TCP:

- [x] [115 Get My Address](../../../docs/protocol/messages/session.md#m115) and
  [116 Your Address](../../../docs/protocol/messages/session.md#m116) on a
  tracker: handled inline <!-- [S] --> but never captured; every
  [115 Get My Address](../../../docs/protocol/messages/session.md#m115) on
  record goes to a server on port 10700. A Linux capture with
  `kdx-probe` or the CLI is enough.
- [x] [701 Tracker Group List](../../../docs/protocol/messages/tracker.md#m701)
  group record: 0x02, 4 bytes "not set by the tracker"
  (`GroupListEntry::value_02`).
- [x] [702 Get Tracker Server List](../../../docs/protocol/messages/tracker.md#m702):
      0x00 (2 bytes of 0) and 0x03.
- [x] [703 Tracker Server List](../../../docs/protocol/messages/tracker.md#m703)
  server record: 0x08 (6 bytes of 0), 0x12 (6 bytes of 0), and the
  extra string (`extra_len`, always 0). Find what fills it.
- [x] [711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711)
  and
  [712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
  general section: the four u16 limits at 0x78..0x7f ("file only"), and the
  bytes not named between 0x80 and 0xc3.
- [x] [711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711)
      and
      [712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
      section 3 and sections 6–11: always absent. Find a reader.
- [x] [711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711)
  and
  [712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
  upstream tracker entry: the 12 raw bytes at +0x08 and the "unused" string.
- [x] [711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711)
  and
  [712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
  group: the two u16 at +0x10 and +0x12 "which nothing sets"
  (`SettingsGroup::value_10`, `value_12`).
- [x] [711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711)
  and
  [712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
  admin section: the bytes other than the flags at +0x07, the
  key, the login length, and the login.
- [x] [712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
  with the admin section present (byte 0x71 = 1): Client 1.620 beta
  5 never sets it (`linux-tracker` frames 82, 240). Test it with
  `kdx-probe` against Tracker 1.110, so the admin login and password change
  is confirmed.
- [x] [721 TrackerServ Statistics](../../../docs/protocol/messages/tracker.md#m721):
      0x18 (8 bytes of 0) and 0x2c (12 bytes of 0).
- [x] The units of the sweep values 850 and 600 and the 1200 idle limit,
  "probably seconds". <!-- [I] --> Read the clock they compare against.

## Comments

Done. The findings are in `docs/protocol/udp.md`,
`docs/protocol/tracker.md`, and `docs/protocol/messages/tracker.md`, and
`kdx-proto` names the bytes:

- Registration: Server 1.620 and Tracker 1.110 both clear the 64-byte header and
  set only the named fields, so 0x1c, 0x26, and the strings of the lengths at
  0x33, 0x37, 0x3e, and 0x3f are unused and empty. `Registration` now keeps
  those strings as `ignored_33`, `ignored_37`, `ignored_3e`, and `ignored_3f`,
  and keeps 0x1c and 0x26 as `ignored_1c` and `ignored_26`. No tracker, Linux or
  Windows, reads the server ID.
- [701 Tracker Group List](../../../docs/protocol/messages/tracker.md#m701),
  [702 Get Tracker Server List](../../../docs/protocol/messages/tracker.md#m702),
  [703 Tracker Server List](../../../docs/protocol/messages/tracker.md#m703),
  and
  [721 TrackerServ Statistics](../../../docs/protocol/messages/tracker.md#m721):
  the bytes are 0 from the writer, and the reader skips them. The padding of
  [703 Tracker Server List](../../../docs/protocol/messages/tracker.md#m703)
  is not cleared.
- [711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711)
  and
  [712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712):
  sections 3 and 6 to 11, the general bytes other than the named fields, the
  upstream entry's bytes at 0x00 and 0x08 and its `ignored_19` string, the group
  bytes (0x0c is not the group flag; 0x10 and 0x12 are 0; 0x1a and 0x1b are the
  lengths of two strings, `ignored_1a` and `ignored_1b`), and the admin
  bytes other than bit 0, the key, and the login are unused. The four limits are
  only loaded and saved, in Linux and Windows 1.110, and Mac 0.902 has no such
  format, so their meaning is not decidable.
- The sweep values and the idle limit are seconds, from `time()`.

Handed off to the capture
[14 Tracker: upstream registration, 115 on a tracker, 712 with admin](../../capture-gaps/issues/14-tracker-upstream.md):
a tracker's own registration,
[115 Get My Address](../../../docs/protocol/messages/session.md#m115) and
[116 Your Address](../../../docs/protocol/messages/session.md#m116) on a
tracker, and
[712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
with the admin present byte set.
