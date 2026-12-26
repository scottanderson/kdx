# Server settings, one control at a time

Status: ready-for-human
Scenario: `linux-server-settings-sweep`
Targets:
[172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
main section 0x10, 0x14, 0x18, 0x1c, 0x23 bit 0, 0x24, the description and
address strings; tracker record 0x18 (password key); allow/deny record 0x00,
0x10, and its strings
Origin: message-formats 05

The parsers and builders of Server 1.620 and Client 1.620 beta 5 give every
byte of the blob a name (`docs/protocol/messages/administration.md`). <!-- [S] -->
This capture ties each field to its control in the Server Settings window, and
gives the first allow/deny record on the wire. Each step changes one control
and saves, so each
[172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
differs from the one before it in one field. The control names are guesses.
<!-- [I] -->

Setup (agent): server detached, as in `linux-server-settings`.

1. Connect: Connect button, Type "Server", Address `127.0.0.1`, Login
   `admin`, Password `lab-only-pw!1`, Connect.
2. Commands → 127.0.0.1 → Server Settings
   ([170 Get Server Settings](../../../docs/protocol/messages/administration.md#m170)
   and
   [171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171)).
   Keep the window open, and click Save after each of the steps 3 to 10
   (each gives a
   [172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
   and a
   [173 Set Server Settings Done](../../../docs/protocol/messages/administration.md#m173)).
3. Set the server description to `lab description` (main 0x53 and the second
   string).
4. Set the server address to `127.0.0.1` (main 0x55 and the third string). The
   client adds `:` and the port only when the port is not 10700, so it should
   send the address as typed. <!-- [S client `FUN_0808c878`] -->
5. Set the File Transfer port to 10701 (main 0x10, `00 00 29 cd`).
6. Set the alternate port to 10702 (main 0x14, `00 00 29 ce`).
7. Clear the File Transfer and alternate ports again (0x10 and 0x14 back
   to 0).
8. On Server History, clear every Record check box except Login (main 0x18,
   `00 00 00 01`), and set Start new file when size exceeds to 2048 KB (main
   0x1c, `00 20 00 00`).
9. Add a tracker: Name `lab`, Address `127.0.0.1`, Login `trk-login`, Password
   `lab-tracker-pw!1`, Groups `Lab` on one line and `Lab2` on the next. Tick
   Register with Trackers. Expect tracker record lengths 0x18 = 0 (the client
   does not send the key), 0x1a = 3 and 0x1b = 4, and main 0x23 bit 0 set.
   <!-- [I] -->
10. Add an allow/deny rule: Address `10.0.0.1`, Name `ban-test`, Comments
    `lab rule`, Deny, no expiry (section 2: `expires` 0, `flags` 0). Then add a
    second rule `10.0.0.2` set to Allow with an expiry date (`flags` bit 0 set,
    `expires` not 0).
11. Close and open Server Settings again
    ([170 Get Server Settings](../../../docs/protocol/messages/administration.md#m170);
    the
    [171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171)
    should hold both rules, with 0 at 0x12 to 0x17 of each record). Then delete
    the rules and the tracker, untick Register with Trackers, and Save.
12. Disconnect.

## Comments
