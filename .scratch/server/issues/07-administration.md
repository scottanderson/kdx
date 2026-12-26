# Administration

Status: done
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
needed a decision: the server can refuse it, or run an upgrade of its own. It
refuses it with 0x30067, as Server 1.620 does when the new program is missing.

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

The server keeps its settings in a `ServerConfig`, takes a blob of
[172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
with the cuts and fallbacks of Server 1.620, and gives the result to a
`SettingsProvider`, as it does after a ban. The history keeps its records in
memory; the file that Server 1.620 writes for the kinds in `history_kinds` is
left to the application. After
[174 Shutdown Server](../../../docs/protocol/messages/administration.md#m174),
the server stops taking connections, tells the application the mode through
`ServerEvent::ShuttingDown`, and closes every connection 5 seconds later.

`crates/kdx-server/tests/admin_replay.rs` replays the settings and history
requests of both connections of `captures/linux-server-settings.md`, and the
shutdown and upgrade of `captures/linux-shutdown.md`. The replies to
[170 Get Server Settings](../../../docs/protocol/messages/administration.md#m170)
and
[172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
match byte for byte, the history records match apart from times, ports, and the
kinds of file transfers, and so do the notice of the shutdown and the error of
the upgrade. `crates/kdx-server/tests/admin.rs` checks the disconnects and
bans, the user info, the connection monitor, the history, and the errors of
shutdown.

## Comments

A [172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
blob that `ServerSettings` can't decode as a whole changes no setting, even if
only one section is bad. Server 1.620 reads each section on its own, at its
table offset and length, and takes the ones it can (`FUN_08060268`).
[Issue 17](17-settings-sections.md) is to do the same.

Server 1.620 keeps the 4 bytes before the greeting text as the last
[172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
sent them, and sends them back in
[107 Server Greeting](../../../docs/protocol/messages/session.md#m107) and
[171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171)
(`FUN_0804b738`). Our server keeps only the text and sends 0 there.
[Issue 20](20-greeting-bytes.md) is to keep them.
