# Client-to-client (DCC) and voice

Status: ready-for-human
Scenario: `linux-dcc-voice`
Targets: [1000 to 1003](../../../docs/protocol/messages/voice.md), and what the
clients send each other on TCP 10600

Two copies of Client 1.620 beta 5 (Linux) run at once: one listens on TCP 10600,
and the other connects to it. `kdx-lab client linux2` runs the second copy with
its own state dir. The sandboxes have no sound devices, so voice data
([1003 Voice Data](../../../docs/protocol/messages/voice.md#m1003)) may
never flow. Everything is TCP with the normal `%KDX` handshake; kdx-dissect
decodes it with the empty password.

1. Agent starts `client linux`; operator leaves it idle.
2. In the second client: Connect button, Type "Client", Address
   `127.0.0.1:10600`, Connect.
3. Commands → the client connection → look at the commands it offers and
   try each (private message, files, Voice Chat).
4. Voice Controls (button bar or Commands menu), Start Microphone
   ([1000 to 1002](../../../docs/protocol/messages/voice.md#m1000)).
   <!-- [I] -->
5. Both clients log in to the server, create a chat with Voice Chat ticked,
   and join it. Open Voice Controls in both before joining, then once more
   with it closed in one of them
   ([1001 Start Voice (R)](../../../docs/protocol/messages/voice.md#m1001) with
   0x00640007 and the "does not have his/her Voice Controls window open"
   message).

## Comments

2026-10-11: Read statically; see `docs/protocol/dcc.md`. Voice is TCP from
client to client, not UDP, after
[222 Get Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m222) and
[223 Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m223) give each
member's DCC address. A voice connection is a secondary login (`00` + the
connection ID from the peer's
[117 SKPK](../../../docs/protocol/messages/session.md#m117)). The capture should
confirm [117 SKPK](../../../docs/protocol/messages/session.md#m117),
[1000 to 1003](../../../docs/protocol/messages/voice.md), and which side
opens the primary connection for a private DCC chat.

2026-10-13: Captured as `captures/linux-dcc-voice-failed.pcapng` with
`kdx-lab client linux2` as the second client. It confirms the logins,
[117 SKPK](../../../docs/protocol/messages/session.md#m117),
[300 Send Private Message](../../../docs/protocol/messages/private-messages.md#m300),
[1000 to 1002](../../../docs/protocol/messages/voice.md#m1000),
[223 Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m223) with an
entry, and that the member who joins a voice chat calls the others, so the
second client needs no DCC port of its own. No
[1003 Voice Data](../../../docs/protocol/messages/voice.md#m1003): in the
sandbox each client answered
[1002 Set Voice Format](../../../docs/protocol/messages/voice.md#m1002) with
0x10004 (unimplemented). The voice stream could not be started in the sandbox,
so a human will need to capture
[1003 Voice Data](../../../docs/protocol/messages/voice.md#m1003)
manually, as the capture `linux-dcc-voice`.

2026-10-13: Everything that needs a microphone failed in the lab, Start
Microphone included, so
[1003 Voice Data](../../../docs/protocol/messages/voice.md#m1003) needs a
capture by a human outside the lab. Files over a DCC connection were not tried.
