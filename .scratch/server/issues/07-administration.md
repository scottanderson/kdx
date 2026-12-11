# Administration

Status: ready-for-agent
Type: task
Blocked by: 01, 02

Serve the connection monitor:

- [140 Open Connection Monitor](../../../docs/protocol/messages/monitoring.md#m140)
- [141 Close Connection Monitor](../../../docs/protocol/messages/monitoring.md#m141)
- [142 Get Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m142)
- [143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)

Disconnects and user info:

- [150 Disconnect User](../../../docs/protocol/messages/administration.md#m150)
- [151 Disconnect Message](../../../docs/protocol/messages/administration.md#m151)
- [152 Get User Info](../../../docs/protocol/messages/administration.md#m152)
- [153 User Info](../../../docs/protocol/messages/administration.md#m153)

The settings blob and shutdown:

- [170 Get Server Settings](../../../docs/protocol/messages/administration.md#m170)
- [171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171)
- [172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
- [173 Set Server Settings Done](../../../docs/protocol/messages/administration.md#m173)
- [174 Shutdown Server](../../../docs/protocol/messages/administration.md#m174)
- [175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175)

[175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175)
needs a decision: the server can refuse it, or run an upgrade of its own.

The history, with its record kinds:

- [180 Server History Join](../../../docs/protocol/messages/administration.md#m180)
- [181 Server History Join (R)](../../../docs/protocol/messages/administration.md#m181)
- [182 Server History Leave](../../../docs/protocol/messages/administration.md#m182)
- [183 Server History Added](../../../docs/protocol/messages/administration.md#m183)
- [184 Login](../../../docs/protocol/messages/administration.md#m184)
- [185 Disconnected](../../../docs/protocol/messages/administration.md#m185)
- [186 Abort File Download](../../../docs/protocol/messages/administration.md#m186)
- [187 Abort File Upload](../../../docs/protocol/messages/administration.md#m187)
- [188 Finished File Download](../../../docs/protocol/messages/administration.md#m188)
- [189 Finished File Upload](../../../docs/protocol/messages/administration.md#m189)
- [190 Server Started](../../../docs/protocol/messages/administration.md#m190)
- [191 Login Failed](../../../docs/protocol/messages/administration.md#m191)

Done when tests that replay the steps of `captures/linux-server-settings.md` and
`captures/linux-shutdown.md` get the same replies as the captures.
