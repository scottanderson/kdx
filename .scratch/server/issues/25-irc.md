# IRC

Status: wontfix
Type: task

A chat can be an IRC gateway. Server 1.620 has no IRC code. It only stores the
IRC server and channel of the chat, and sends them in
[203 Chat Window Info](../../../docs/protocol/messages/chat.md#m203). Each
client that joins the chat connects to the IRC server on its own; see
[encodings.md](../../../docs/protocol/encodings.md).

Our server already stores and sends both strings, so it needs nothing more. We
do not plan an IRC connection in `kdx-client`.
