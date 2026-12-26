# The rest of the server

Status: needs-triage
Type: grilling
Blocked by: 01

Decide which of these the first release needs:

- The catalog and file search:
  - [450 Generate Catalog](../../../docs/protocol/messages/files.md#m450)
  - [451 Generate Catalog (S)](../../../docs/protocol/messages/files.md#m451)
  - [452 File Search](../../../docs/protocol/messages/files.md#m452)
  - [453 File Search (R)](../../../docs/protocol/messages/files.md#m453)
- Volumes, and launching files, which issue 05 left out:
  - [420 Launch File](../../../docs/protocol/messages/files.md#m420)
  - [422 Volume Info](../../../docs/protocol/messages/files.md#m422)
  - [423 Set Volume Info](../../../docs/protocol/messages/files.md#m423)
- Plain transfers, with no encryption, which issue 06 refuses.
- Processes:
  - [800 Open Process Monitor](../../../docs/protocol/messages/processes.md#m800)
  - [801 Close Process Monitor](../../../docs/protocol/messages/processes.md#m801)
  - [802 Get Process List](../../../docs/protocol/messages/processes.md#m802)
  - [803 Process List](../../../docs/protocol/messages/processes.md#m803)
  - [804 Exit/Terminate Process](../../../docs/protocol/messages/processes.md#m804)
- View display, which only a Windows server serves:
  - [900 Open View Display](../../../docs/protocol/messages/view-display.md#m900)
  - [901 Close View Display](../../../docs/protocol/messages/view-display.md#m901)
  - [902 View Display Params](../../../docs/protocol/messages/view-display.md#m902)
  - [903 View Display Update](../../../docs/protocol/messages/view-display.md#m903)
  - [904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904)
  - [905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)
- The IRC bridge.
- The license reminder: the
  [155 Rcv Broadcast Message](../../../docs/protocol/messages/administration.md#m155)
  that users get when
  [118 (unnamed)](../../../docs/protocol/messages/session.md#m118) says the
  client is not registered.
- Voice, and the DCC addresses it needs:
  - [1000 Start Voice](../../../docs/protocol/messages/voice.md#m1000)
  - [1001 Start Voice (R)](../../../docs/protocol/messages/voice.md#m1001)
  - [1002 Set Voice Format](../../../docs/protocol/messages/voice.md#m1002)
  - [1003 Voice Data](../../../docs/protocol/messages/voice.md#m1003)

Record each decision here, and split the ones that stay into issues of their
own.
