# View display

Status: wontfix
Type: task

The server does not serve these:

- [900 Open View Display](../../../docs/protocol/messages/view-display.md#m900)
- [901 Close View Display](../../../docs/protocol/messages/view-display.md#m901)
- [902 View Display Params](../../../docs/protocol/messages/view-display.md#m902)
- [903 View Display Update](../../../docs/protocol/messages/view-display.md#m903)
- [904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904)
- [905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)

Our server follows Server 1.620 for Linux, which can't capture its screen: its
grab always fails with 0x10004 (`FUN_0805c0f0`, `FUN_080996d8`), and its input
functions do nothing. Only the Windows server shows its screen.
