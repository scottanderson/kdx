# Harden kdx-server's handlers and kdx-daemon's files

Status: ready-for-agent

`kdx-server` decodes most payloads with `kdx-proto`, but some handlers also
read a payload at fixed offsets, to give the error that the original gives:
[402 Create Folder](../../../docs/protocol/messages/files.md#m402),
[411 Set File/Folder Info](../../../docs/protocol/messages/files.md#m411),
[423 Set Volume Info](../../../docs/protocol/messages/files.md#m423),
[1100 Create Folder Access](../../../docs/protocol/messages/folder-access.md#m1100),
and [1105 Set Folder Access](../../../docs/protocol/messages/folder-access.md#m1105).
Each one checks the length first, but no test covers any input. `kdx-daemon`
reads the records of its own files in `crates/kdx-daemon/src/store.rs`.

- Send each request type to a server in truncated, mutated, constant, and
  random payloads, from a user with every privilege, and check that the
  connection still answers.
- Give the file reader of `kdx-daemon` the same inputs.
- Fix each fault that the tests find.
- Turn on the lints of `kdx-proto` in the modules that read payloads.
