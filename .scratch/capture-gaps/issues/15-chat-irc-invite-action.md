# Chat: IRC gateway, invitation with a message, action text

Status: ready-for-human
Scenario: `linux-chat-irc-invite`
Targets:
[217 Create Chat](../../../docs/protocol/messages/chat.md#m217) and
[219 Chat Info](../../../docs/protocol/messages/chat.md#m219) with the IRC
strings (record 0x2c, 0x2d and the strings),
[203 Chat Window Info](../../../docs/protocol/messages/chat.md#m203) 0x1e, 0x1f
and the IRC strings,
[212 Chat Invitation](../../../docs/protocol/messages/chat.md#m212) 0x0e, 0x18,
0x1a and the message and topic strings,
[207 Send Chat Text](../../../docs/protocol/messages/chat.md#m207) and
[208 Receive Chat Text](../../../docs/protocol/messages/chat.md#m208) 0x08
Origin: message-formats 06

No capture has a chat made with Make IRC Gateway, an invitation with a message
or to a chat with a topic, or a `/me` line. Static analysis gives all of these
(`docs/protocol/encodings.md` and `docs/protocol/messages/chat.md`):
<!-- [S] -->

- the record holds the IRC server and channel lengths at 0x2c and 0x2d, and the
  strings after the description; the client adds `:6667` and `#`;
- [203 Chat Window Info](../../../docs/protocol/messages/chat.md#m203) copies
  them at 0x1e and 0x1f, after the topic setter;
- [212 Chat Invitation](../../../docs/protocol/messages/chat.md#m212) puts the
  request's invitee count at 0x0e, the message length at 0x18, and the topic
  length at 0x1a, then the message, the name, and the topic;
- `/me` sets bit 0 of the u16 at 0x08 of
  [207 Send Chat Text](../../../docs/protocol/messages/chat.md#m207).

Setup (agent): server detached; `kdx listen` as admin in Public Chat, as a peer
to invite (`cli-peer`). The client opens its own IRC connection when it joins
the gateway chat, so the IRC server need not exist; a refused connection to
`127.0.0.1:6667` is enough. <!-- [I] -->

1. Connect as admin.
2. Chat button. Right-click in the Chat List, new chat: Name `irc-room`, IRC
   Server `127.0.0.1`, Channel `lab`, Save
   ([217 Create Chat](../../../docs/protocol/messages/chat.md#m217); the
   server should store `127.0.0.1:6667` and `#lab`). <!-- [I] -->
3. Edit Chat on `irc-room`, then Cancel
   ([218 Get Chat](../../../docs/protocol/messages/chat.md#m218) and
   [219 Chat Info](../../../docs/protocol/messages/chat.md#m219) with the IRC
   strings).
4. Join `irc-room`
   ([202 Join Chat](../../../docs/protocol/messages/chat.md#m202) and
   [203 Chat Window Info](../../../docs/protocol/messages/chat.md#m203) with
   both IRC lengths set). Close the window.
5. In Public Chat, type `/me waves`
   ([207 Send Chat Text](../../../docs/protocol/messages/chat.md#m207) with
   0x08 = `00 01` and text `waves`; `cli-peer` gets
   [208 Receive Chat Text](../../../docs/protocol/messages/chat.md#m208)).
   <!-- [I] -->
6. Create a private chat
   ([200 Create Private Chat](../../../docs/protocol/messages/chat.md#m200)),
   set its topic to `lab topic`
   ([209 Set Chat Topic](../../../docs/protocol/messages/chat.md#m209)), then
   invite `cli-peer` and the client's own user together, with the message
   `come in`
   ([211 Chat Invite](../../../docs/protocol/messages/chat.md#m211) with two
   IDs; `cli-peer` gets
   [212 Chat Invitation](../../../docs/protocol/messages/chat.md#m212) with
   invitee count 2, member count 1, `come in`, and `lab topic`). <!-- [I] -->
7. Delete `irc-room`, then close the client.

## Comments
