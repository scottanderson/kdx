# Serve volumes and file launches

Status: needs-triage
Type: task
Blocked by: 05

These are for later:

- [420 Launch File](../../../docs/protocol/messages/files.md#m420)
- [422 Volume Info](../../../docs/protocol/messages/files.md#m422)
- [423 Set Volume Info](../../../docs/protocol/messages/files.md#m423)

In Server 1.620, a user with See All Volumes (22) sees the volumes of the host
instead of a base folder. On Linux, a rename of a volume fails with 0x10005,
and a change of its comments does nothing (`FUN_08096530`, `FUN_08094e6c`).

To decide:

- Do we want a remote user to see the whole file system of the host? Our
  server keeps each user inside their base folder.
- [420 Launch File](../../../docs/protocol/messages/files.md#m420) runs a
  file on the host. If it stays refused, as
  [804 Exit/Terminate Process](../../../docs/protocol/messages/processes.md#m804)
  does, log it in `docs/divergences.md`.

Done when the decisions are here, and the server does what they say, with
tests.
