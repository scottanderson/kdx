# Monitoring and administration: 140–155, 174, 175, 180–191

Status: done
Type: research
Targets: [140 to 143](../../../docs/protocol/messages/monitoring.md),
[150 to 155](../../../docs/protocol/messages/administration.md#m150),
[174 Shutdown Server](../../../docs/protocol/messages/administration.md#m174),
[175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175),
[180 to 183](../../../docs/protocol/messages/administration.md#m180) and the
history record

Docs: `docs/protocol/messages/monitoring.md` and
`docs/protocol/messages/administration.md`. The settings
blob ([170 to 173](../../../docs/protocol/messages/administration.md#m170)) is
issue 05.

## Gaps

- [x] [140 Open Connection Monitor](../../../docs/protocol/messages/monitoring.md#m140)
      and
      [141 Close Connection Monitor](../../../docs/protocol/messages/monitoring.md#m141):
      confirm the payload is empty or ignored.
- [x] [143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)
  record 0x38: "a per-transfer value", <!-- [S] --> 0x5000 (the speed limit) in every record.
  <!-- [O] --> Name it (`MonitoredConnection::value_38`).
- [x] [143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)
      0x3c state: name the values (0x90 queued, 0x19c for a download).
- [x] [143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)
      0x40 (u16 0), 0x43..0x5f, and 0x64..0x65 are not in the table.
- [x] [150 Disconnect User](../../../docs/protocol/messages/administration.md#m150):
  0x04..0x07, 0x0c..0x10, 0x12..0x13, and 0x15..0x17 are not in the table. A
  Linux capture that bans a user would show the ban path. The only
  [150 Disconnect User](../../../docs/protocol/messages/administration.md#m150)
  (`linux-chat-admin` frame 159) has ban 0.
- [x] [151 Disconnect Message](../../../docs/protocol/messages/administration.md#m151):
  0x04, 8 bytes of 0; 0x0e and 0x10, two u16s
  (`DisconnectMessage::value_0e`, `value_10`); the flags besides 2 and 4.
- [x] [153 User Info](../../../docs/protocol/messages/administration.md#m153):
  0x04 u32; the two times at 0x10 and 0x18; 0x20, 0x1b
  bytes; 0x3c, 0x3e, 0x42, 0x43.
- [x] [153 User Info](../../../docs/protocol/messages/administration.md#m153)
0x3f and 0x41 are both "name": "the class or the account name". <!-- [I] --> A Linux capture
of Get User Info on a user whose account name differs from its class name
settles it. Both
[153 User Info](../../../docs/protocol/messages/administration.md#m153) messages
on record (`linux-chat-admin` frame 124, `probe` frame 230) are for `admin`,
whose account name and class are both `Administrator` (`kdx-accounts` frame
  672), so neither does.
- [x] [154 Send Broadcast Message](../../../docs/protocol/messages/administration.md#m154):
  u16 at 0x00 and the u16 "copied through"
  at 0x02 (`SendBroadcast::value_0`, `value_2`); what the client puts
  there.
- [x] [155 Rcv Broadcast Message](../../../docs/protocol/messages/administration.md#m155):
  0x04..0x0d zeros and the copied u16 at
  0x0e (`RcvBroadcast::value_0e`).
- [x] [174 Shutdown Server](../../../docs/protocol/messages/administration.md#m174):
  0x00 and 0x02..0x03 are 0; mode bits beyond 1,
  2, and 4.
- [x] [180 Server History Join](../../../docs/protocol/messages/administration.md#m180)
      and
      [182 Server History Leave](../../../docs/protocol/messages/administration.md#m182):
      the request payload, if any.
- [x] [181 Server History Join (R)](../../../docs/protocol/messages/administration.md#m181):
      the u32 0 before the count.
- [x] History record: 0x10, 0x32 bytes of 0 in every capture; 0x44, 0x45,
  0x4a, 0x4b. Find a record kind that writes them.
- [x] History record kinds: list every kind the server writes
  ([184 to 191](../../../docs/protocol/messages/administration.md#m184), the
  logged request types, and the numbers such as 0xae, 0xaf, 0x1a7, 0x1c2,
  0x1c4, 0x324, 0x44d) and what its detail and path hold.
- [x] Audit (01):
  [143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)
  had non-zero bytes in the last 1 to 2 bytes of the payload: 0x93 is 02
  (`linux-catalog-volumes` 78, 81), 0x12a..0x12b is `20 43` (`linux-chat-admin`
  143, 146, 149), 0x8e..0x8f is `6e 88` (`probe` 239). Fixed:
  `MonitoredConnection::padding` keeps them.
- [x] Are those bytes uninitialized padding?
  `docs/protocol/messages/monitoring.md` says so
  from the captures; <!-- [O] --> confirm in the builder.

## Comments

2026-12-24: Read statically in the Linux Server 1.620 and Client 1.620 builds;
the docs give the evidence for each point.

- [140 Open Connection Monitor](../../../docs/protocol/messages/monitoring.md#m140),
  [141 Close Connection Monitor](../../../docs/protocol/messages/monitoring.md#m141),
  [180 Server History Join](../../../docs/protocol/messages/administration.md#m180),
  and
  [182 Server History Leave](../../../docs/protocol/messages/administration.md#m182):
  the client sends no payload and the server reads none.
  [182 Server History Leave](../../../docs/protocol/messages/administration.md#m182)
  checks no privilege.
- [143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143):
  0x10 is `last_active`, 0x18 `now`, 0x38 `speed_limit`, and 0x3c
  `request_type` (the request type, 0, or `DRAINING` 0x90). 0x40 and 0x43 to
  0x5f are 0. The lengths at 0x64 and 0x65 count two strings after the path,
  which are always empty. The trailing bytes are uninitialized padding.
- [150 Disconnect User](../../../docs/protocol/messages/administration.md#m150):
  the client writes 0 in the ignored bytes; the ban path is in the doc.
- [151 Disconnect Message](../../../docs/protocol/messages/administration.md#m151):
  0x00 and the name are the sender's; 0x0e to 0x11 are 0 (`ignored_0e`); the
  server sets only flags 2 and 4.
- [153 User Info](../../../docs/protocol/messages/administration.md#m153):
  0x3f is the account name and 0x41 the class name. 0x3c is
  `transfer_count`, 0x3e the info text, and 0x42 and 0x43 are lengths of
  empty strings. Transfer records follow the padding; `UserInfo::padding`
  keeps them.
- [154 Send Broadcast Message](../../../docs/protocol/messages/administration.md#m154)
  and
  [155 Rcv Broadcast Message](../../../docs/protocol/messages/administration.md#m155):
  the client writes 0; the server copies 0x02 as `relayed`.
- [174 Shutdown Server](../../../docs/protocol/messages/administration.md#m174):
  bits 3 to 7 of the mode have no effect.
- History record: 0x10 is `error_code` (always 0), 0x45 `class_index`, and
  0x4a and 0x4b lengths of empty strings. The doc lists every kind.

The static reading needs a capture to be verified:
[capture-gaps 17](../../capture-gaps/issues/17-ban-user-info-transfers.md).
