# Session: ping preference, mini icons, File Transfer port

Status: ready-for-human
Scenario: `linux-session-extras`
Targets: [105 Server Info](../../../docs/protocol/messages/session.md#m105)
0x20 (`file_transfer_port`) not 0,
[108 Ping](../../../docs/protocol/messages/session.md#m108) and
[109 Pong](../../../docs/protocol/messages/session.md#m109) from the GUI,
[110 Set Mini User Icon](../../../docs/protocol/messages/session.md#m110) and
[111 Mini User Icon Changed](../../../docs/protocol/messages/session.md#m111)
0x00 with values other than 0 and 1
Origin: message-formats 03

Every [105 Server Info](../../../docs/protocol/messages/session.md#m105) on
record has 0 at 0x20, because no lab server has a File Transfer Port set. With
one set, the server sends it there, and the client opens its transfer
connections to that port. <!-- [S `FUN_0804b114`, client `FUN_08052cc0`] -->

Client 1.620 beta 5 sends
[108 Ping](../../../docs/protocol/messages/session.md#m108) every 300 s only
when a preference is on. <!-- [S client `FUN_0804e554`, client `FUN_0804e490`] -->
The preference is probably Regularly Ping Servers. <!-- [I] --> Client A of
`linux-dcc-voice-failed` sent one (frame 169), but its note does not say that
the preference was on, and no capture shows it off and then on.

The status byte of
[110 Set Mini User Icon](../../../docs/protocol/messages/session.md#m110) is a
mini icon index from 0 to 0x13. `/afk` sets 0x12, and `/xicon <word>` sets the
index of the word. <!-- [S client `FUN_08080a88`] --> The captures have only 1
(`/away`) and 0 (`/back`).

Setup (agent): `lab/kdx-lab status`, then `up linux-session-extras`. Start the
server detached with the existing `lab/run/server/` (admin / `lab-only-pw!1`).
Start a `kdx listen` peer as admin in Public Chat, to watch for
[111 Mini User Icon Changed](../../../docs/protocol/messages/session.md#m111).

1. Connect: Connect button, Type "Server", Address `127.0.0.1`, Login `admin`,
   Password `lab-only-pw!1`, Connect.
2. Settings button: find Regularly Ping Servers (the panel is not known), and
   make sure it is off. Note its state in the capture note. <!-- [I] -->
3. Commands → 127.0.0.1 → Server Settings. Set File Transfer Port to 10701,
   and click Save. <!-- [I] whether the server listens on it without a
   restart, and whether the lab lets the client reach it -->
4. Commands → 127.0.0.1 → Disconnect, then connect again as in step 1. Expect
   [105 Server Info](../../../docs/protocol/messages/session.md#m105) with
   `00 00 29 cd` at 0x20.
5. Files button, and download a small file. Expect the transfer connection to
   go to port 10701, not 10700. <!-- [I] -->
6. Chat button, join Public Chat, and type each of these, with Enter after
   each: `/afk`, `/back`, `/xicon cool`, `/xicon wink`, `/xicon`,
   `/xicon nosuchword`, `/back`. Expect
   [110 Set Mini User Icon](../../../docs/protocol/messages/session.md#m110)
   with 0x12, 0, 0xa, 0xf, 0, nothing, and nothing, and a
   [111 Mini User Icon Changed](../../../docs/protocol/messages/session.md#m111)
   for each to the peer. <!-- [I] -->
7. Leave the session idle for 6 minutes, with the preference off. Expect no
   [108 Ping](../../../docs/protocol/messages/session.md#m108).
8. Settings button: turn Regularly Ping Servers on, and save. Leave the session
   idle for 11 minutes. Expect a
   [108 Ping](../../../docs/protocol/messages/session.md#m108) about 300 s
   after the change and about every 300 s after that, each answered by
   [109 Pong](../../../docs/protocol/messages/session.md#m109). <!-- [I] -->
9. Commands → 127.0.0.1 → Server Settings, set File Transfer Port back to
   empty, and click Save. Turn Regularly Ping Servers back to its state from
   step 2.
