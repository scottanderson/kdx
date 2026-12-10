# Browse a tracker from the CLI

Status: done
Blocked by: 02

Add `kdx tracker groups <addr>`
([700 Get Tracker Group List](../../../docs/protocol/messages/tracker.md#m700)
and [701 Tracker Group List](../../../docs/protocol/messages/tracker.md#m701))
and `kdx tracker servers <addr> <group>`
([702 Get Tracker Server List](../../../docs/protocol/messages/tracker.md#m702)
and [703 Tracker Server List](../../../docs/protocol/messages/tracker.md#m703))
to `kdx-cli`, logging in as guest by default and defaulting to port 10800.
Optionally `kdx tracker stats`
([720 Get TrackerServ Statistics](../../../docs/protocol/messages/tracker.md#m720)
and
[721 TrackerServ Statistics](../../../docs/protocol/messages/tracker.md#m721))
with an admin login. Try it against Tracker 1.110 in the lab and record the run
in `captures/kdx-cli.md` or a new capture.
