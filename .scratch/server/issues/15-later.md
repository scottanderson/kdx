# The rest of the server

Status: done
Type: grilling
Blocked by: 01

The features that issues 01 to 08 left out, and what we decided for each:

- The catalog and file search: serve them
  ([issue 21](21-catalog-search.md)).
- Plain transfers, with no encryption, which issue 06 refuses: serve them
  ([issue 22](22-plain-transfers.md)).
- The process list, read-only: needs triage
  ([issue 23](23-process-list.md)). The Linux server serves it. Stopping a
  process stays refused.
- Volumes and launching files, which issue 05 left out: later
  ([issue 24](24-volumes.md)).
- IRC: nothing to build ([issue 25](25-irc.md)).
- The license reminder: later ([issue 26](26-license-reminder.md)).
- Voice: later ([issue 27](27-voice.md)).
- View display: not served, since the Linux server can't capture its screen
  ([issue 28](28-view-display.md)).

Until then, the server refuses these types as a server without them would,
after the privilege and payload checks of Server 1.620 (issue 16):

- [423 Set Volume Info](../../../docs/protocol/messages/files.md#m423) gets
  0x30066, since the server has no volume of that name. The original renames
  nothing on Linux, but sets the comments with no reply.
- [450 Generate Catalog](../../../docs/protocol/messages/files.md#m450) gets
  0x10005 for a start. A cancel gets no reply, as in the original.
- [452 File Search](../../../docs/protocol/messages/files.md#m452) gets
  0x640001, as on an original server that has no catalog.
- [800 Open Process Monitor](../../../docs/protocol/messages/processes.md#m800)
  and [802 Get Process List](../../../docs/protocol/messages/processes.md#m802)
  get 0x10005. The original replies with
  [803 Process List](../../../docs/protocol/messages/processes.md#m803).
- [801 Close Process Monitor](../../../docs/protocol/messages/processes.md#m801)
  gets no reply, as in the original.

The server never stops a process of its host, so `docs/divergences.md` gives
the reply of
[804 Exit/Terminate Process](../../../docs/protocol/messages/processes.md#m804).
