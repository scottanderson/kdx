# A Rust tracker

Status: done
Blocked by: 01, 02

Implement `kdx-tracker` (now a placeholder): accept registrations on UDP
10800 with the same checks, limits, and expiry as Tracker 1.110, and serve
[115 Get My Address](../../../docs/protocol/messages/session.md#m115),
[700 Get Tracker Group List](../../../docs/protocol/messages/tracker.md#m700),
[702 Get Tracker Server List](../../../docs/protocol/messages/tracker.md#m702),
[710 Get TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m710),
[712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712),
and
[720 Get TrackerServ Statistics](../../../docs/protocol/messages/tracker.md#m720)
on TCP 10800 with guest and admin logins. Done when Client 1.620 beta 5 lists a
lab server through it, and Server 1.620 registers with it. Settings storage
format is open: copying `KDXTrackerServ.stg` is not needed.

## Comments

2026-10-12: `kdx-tracker` is in. Server 1.620 registers with it in the lab
(`captures/kdx-tracker.md`), and its replies match Tracker 1.110's for every
request in `captures/linux-tracker.pcapng`. Left: Client 1.620 beta 5
listing a server through it, which needs someone at the GUI. Settings are
kept as the
[711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711)
blob with the secrets, not XOR'd.

2026-10-13: Done. Client 1.620 beta 5 listed `Lab Server` through
`kdx-tracker`, as guest and as admin (`captures/kdx-tracker-gui.md`).
