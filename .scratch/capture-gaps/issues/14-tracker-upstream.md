# Tracker: upstream registration, 115 on a tracker, 712 with admin

Status: ready-for-human
Scenario: `linux-tracker-upstream`
Targets: the UDP registration that a tracker sends (flags bit 0, 0x0c, 0x18,
0x24),
[115 Get My Address](../../../docs/protocol/messages/session.md#m115) and
[116 Your Address](../../../docs/protocol/messages/session.md#m116) on a
tracker,
[712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
with the admin section present (byte 0x71 = 1)
Origin: message-formats 13

Every registration on record comes from Server 1.620. Tracker 1.110 sends the
same datagram to its own upstream trackers, with flags bit 0, its own server
ID, its port, and the number of servers it lists in `users`. <!-- [S tracker
`FUN_0804df70`] --> `kdx-lab` runs one Haxial tracker, so this session points
Tracker 1.110 at `kdx-tracker`, our own tracker, on another port. Only the
Haxial tracker's datagram is evidence; `kdx-tracker` only receives it.

Every [115 Get My Address](../../../docs/protocol/messages/session.md#m115) on
record goes to a server. The tracker answers it inline with
`a.b.c.d:port`. <!-- [S `FUN_0804b378`, `FUN_0804bd9c`] -->

Client 1.620 beta 5 never sets the admin present byte in
[712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
(`linux-tracker` frames 82, 240), so no capture shows the tracker taking a new
admin login and password. <!-- [S client `FUN_0806b68c`] -->

Setup (agent):

1. `lab/kdx-lab status`, then `up linux-tracker-upstream`. Start Tracker 1.110
   detached, with admin / `lab-tracker-pw!1` (fresh, or the state of
   `linux-tracker` after `kdx-lab reset tracker`).
2. Build from the repository: `cargo build -p kdx-tracker -p kdx-cli`.
3. Start `kdx-tracker` in the lab on port 10801, as in the command below.
   Whether `kdx-lab run` can keep it running beside the client is not known.
   <!-- [I] -->

   <!-- nowrap -->
   ```sh
   lab/kdx-lab run target/debug/kdx-tracker --settings <scratch dir>/kdx-tracker.stg --tracker-port 10801 \
     --admin-login admin --admin-password 'lab-tracker-pw!1'
   ```

4. Start the server detached, so that the Haxial tracker lists one server.

Steps:

1. `lab/kdx-lab run target/debug/kdx-probe --addr 127.0.0.1:10800 --no-login
   115` as guest. Expected:
   [116 Your Address](../../../docs/protocol/messages/session.md#m116) with
   `127.0.0.1:<port>` as a Pascal string. <!-- [I] --> If `kdx-probe` can't
   log in to a tracker, use a new `kdx tracker` subcommand from the same pull
   request instead.
2. Client 1.620 beta 5: connect to the tracker (`127.0.0.1`, Type Tracker) as
   admin. Settings: tick Register with Trackers, keep the name, and in the
   Trackers panel add an entry: Name `up`, Address `127.0.0.1:10801`, Login
   `trk-login`, Groups `Lab`. Save
   ([712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
   and
   [713 Set TrackerServ Settings Done](../../../docs/protocol/messages/tracker.md#m713)).
   Expected: at once, a datagram from UDP 10800 to 10801 with flags 1, the
   tracker's port 10800 at 0x18, the tracker's name and description, the Login
   `trk-login`, and group 0 `Lab`, and `users` equal to the number of servers
   the tracker lists. <!-- [I] -->
3. Wait for the next datagram, about 400 s later. <!-- [I] --> Then
   `kdx tracker servers 127.0.0.1:10801 General` should list the Haxial
   tracker. Our output is not evidence.
4. Last, because it replaces the settings of step 2: send the payload of
   `linux-tracker` frame 82 with byte 0x71 set to 1, as
   `kdx-probe --addr 127.0.0.1:10800 --login admin --password
   'lab-tracker-pw!1' 712:<hex>`. That blob holds the login `admin` and the
   key of `lab-tracker-pw!2`. Expected:
   [713 Set TrackerServ Settings Done](../../../docs/protocol/messages/tracker.md#m713).
   Then `kdx tracker stats --login admin --password 'lab-tracker-pw!2'
   127.0.0.1` should get
   [721 TrackerServ Statistics](../../../docs/protocol/messages/tracker.md#m721),
   and with `lab-tracker-pw!1` should fail the proof. <!-- [I] --> Give the
   full hex in the capture note.

What the capture settles, in `docs/protocol/udp.md` and
`docs/protocol/messages/tracker.md`:

- the tracker's registration: flags, server ID, port, users, Login, groups,
  and whether its padding is cleared (it builds the strings in a buffer that it
  does not clear); <!-- [S tracker `FUN_0804df70`] -->
- [116 Your Address](../../../docs/protocol/messages/session.md#m116) from a
  tracker;
- that the admin section changes the tracker's admin password when its present
  byte is 1. <!-- [S `FUN_0804d63c`] -->
