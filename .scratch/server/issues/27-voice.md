# Test voice chat through the server

Status: needs-triage
Type: task
Blocked by: 03

This is for later. The voice messages go directly from one client to another,
never through the server:

- [1000 Start Voice](../../../docs/protocol/messages/voice.md#m1000)
- [1001 Start Voice (R)](../../../docs/protocol/messages/voice.md#m1001)
- [1002 Set Voice Format](../../../docs/protocol/messages/voice.md#m1002)
- [1003 Voice Data](../../../docs/protocol/messages/voice.md#m1003)

The server's part is the voice flag of a chat, and the addresses in
[223 Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m223), which
it serves already. So what is left is to see two clients talk through a chat of
our server, and the voice code of `kdx-client`, if we want it.

Done when two Haxial clients start a voice call in a chat of `kdx-daemon`, or
when the decision here says that voice is out of scope.
