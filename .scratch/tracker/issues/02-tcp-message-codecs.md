# Tracker message codecs

Status: done
Blocked by: capture-gaps 05

Add payload codecs to `kdx-proto::msg` for
[701 Tracker Group List](../../../docs/protocol/messages/tracker.md#m701),
[702 Get Tracker Server List](../../../docs/protocol/messages/tracker.md#m702),
[703 Tracker Server List](../../../docs/protocol/messages/tracker.md#m703),
[711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711),
and
[721 TrackerServ Statistics](../../../docs/protocol/messages/tracker.md#m721),
and the empty requests
[700 Get Tracker Group List](../../../docs/protocol/messages/tracker.md#m700),
[710 Get TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m710),
[720 Get TrackerServ Statistics](../../../docs/protocol/messages/tracker.md#m720),
and
[713 Set TrackerServ Settings Done](../../../docs/protocol/messages/tracker.md#m713)
(`docs/protocol/messages/tracker.md`).

- [703 Tracker Server List](../../../docs/protocol/messages/tracker.md#m703)
  records carry an `addr_len`; accept only 6 (IPv4 and port) and keep
  `extra_len` bytes as opaque.
- [711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711)
  is the `%KDXTSTG` settings file. Decode the header and sections that
  `docs/protocol/tracker.md` names; keep the rest as raw bytes so it re-encodes
  exactly.
- Fixtures from the capture; prove each encoder by re-encoding.
- Mark the matching facts verified in `docs/protocol/tracker.md`.
