# Server settings, greeting, icon, identity, history

Status: done
Scenario: `linux-server-settings`
Targets: [102 User Changed](../../../docs/protocol/messages/session.md#m102),
[106 Server Icon](../../../docs/protocol/messages/session.md#m106),
[107 Server Greeting](../../../docs/protocol/messages/session.md#m107),
[110 Set Mini User Icon](../../../docs/protocol/messages/session.md#m110),
[111 Mini User Icon Changed](../../../docs/protocol/messages/session.md#m111),
[112 (unnamed)](../../../docs/protocol/messages/session.md#m112),
[113 Get Extra Server Info](../../../docs/protocol/messages/session.md#m113),
[114 Extra Server Info](../../../docs/protocol/messages/session.md#m114),
[172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172),
[173 Set Server Settings Done](../../../docs/protocol/messages/administration.md#m173),
[183 Server History Added](../../../docs/protocol/messages/administration.md#m183),
[419 Notify Speed Limit](../../../docs/protocol/messages/files.md#m419)

Setup (agent): server detached; `kdx listen` as admin in Public Chat as the
peer that watches for
[102 User Changed](../../../docs/protocol/messages/session.md#m102) and
[111 Mini User Icon Changed](../../../docs/protocol/messages/session.md#m111); a
2 MB file `speed.bin` in `Bases/Default/`.

1. Connect: Connect button, Type "Server", Address `127.0.0.1`, Login
   `admin`, Password `lab-only-pw!1`, Connect.
2. Commands → 127.0.0.1 → Server History. Leave the window open for the
   whole session; every later step should push a
   [183 Server History Added](../../../docs/protocol/messages/administration.md#m183).
3. Commands → 127.0.0.1 → Server Settings
   ([170 Get Server Settings](../../../docs/protocol/messages/administration.md#m170)
   and
   [171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171)).
   On General Settings: set Server Name to `Lab Server`; copy your own icon from
   Settings → Identity and paste it into the Server Icon box; tick Total
   Outgoing Speed Limit and enter 20 KB/sec. On Greeting: type
   `Welcome to the lab.` and tick the enable option. Click Save
   ([172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
   and
   [173 Set Server Settings Done](../../../docs/protocol/messages/administration.md#m173)).
4. Commands → 127.0.0.1 → Show Greeting (expect
   [112 (unnamed)](../../../docs/protocol/messages/session.md#m112) then
   [107 Server Greeting](../../../docs/protocol/messages/session.md#m107)).
5. Commands → 127.0.0.1 → Get Server Info
   ([113 Get Extra Server Info](../../../docs/protocol/messages/session.md#m113)
   and
   [114 Extra Server Info](../../../docs/protocol/messages/session.md#m114)).
6. Commands → 127.0.0.1 → Disconnect, then connect again as in step 1
   (expect [105 Server Info](../../../docs/protocol/messages/session.md#m105),
   [106 Server Icon](../../../docs/protocol/messages/session.md#m106) and
   [107 Server Greeting](../../../docs/protocol/messages/session.md#m107) after
   login).
7. Files button, right-click `speed.bin`, Download (expect
   [419 Notify Speed Limit](../../../docs/protocol/messages/files.md#m419)).
   <!-- [I] -->
8. Settings button, Identity panel: change the name to `lab-linux`, click
   Save ([100 Set Identity](../../../docs/protocol/messages/session.md#m100);
   the peer gets
   [102 User Changed](../../../docs/protocol/messages/session.md#m102)).
9. Chat button, join Public Chat, type `/away`, Enter, then `/back`, Enter
   (expect
   [110 Set Mini User Icon](../../../docs/protocol/messages/session.md#m110) and
   [111 Mini User Icon Changed](../../../docs/protocol/messages/session.md#m111)).
   <!-- [I] -->
10. Undo step 3's speed limit: Server Settings, untick Total Outgoing Speed
    Limit, Save.

## Comments

2026-10-10: Captured in `captures/linux-server-settings.pcapng`; the steps
and frames are in `captures/linux-server-settings.md`. Every target appeared.
The greeting stayed "(Greeting disabled.)" until the enable option on the
Greeting panel was ticked.
