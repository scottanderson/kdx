# Serve the process list

Status: needs-triage
Type: task
Blocked by: 07

Server 1.620 for Linux serves these, all for View Processes (80) except the
close, which needs no privilege:

- [800 Open Process Monitor](../../../docs/protocol/messages/processes.md#m800)
- [801 Close Process Monitor](../../../docs/protocol/messages/processes.md#m801)
- [802 Get Process List](../../../docs/protocol/messages/processes.md#m802)
- [803 Process List](../../../docs/protocol/messages/processes.md#m803)

The list is read-only. Our server never stops a process of its host, so
[804 Exit/Terminate Process](../../../docs/protocol/messages/processes.md#m804)
stays refused, as `docs/divergences.md` says.

The original runs `/bin/ps auxwww` and reads its columns by name
(`FUN_08090524`), and takes the memory from `/proc/meminfo`
(`FUN_0808f8cc`). On Linux it sends the list once and never tells an open
monitor of a change (`FUN_08090c2c`).

To decide:

- Do we want the list at all? It shows the command line of each process on the
  host to a remote user, with any password in it.
- If so, does `kdx-server` read the processes, or does the program give them
  through a provider?

Done when the decision is here and, if the list stays, a `kdx-server` test
opens the monitor, opens it again (0x10003), gets the list, and closes it.
