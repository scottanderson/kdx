# Chat, private messages, and broadcasts

Status: ready-for-agent
Type: task
Blocked by: 01, 02

Serve public and private chats, keys, invitations, and topics, and send each
notification to the users the original sends it to. The chat messages:

- [200 Create Private Chat](../../../docs/protocol/messages/chat.md#m200)
- [201 Delete Chat](../../../docs/protocol/messages/chat.md#m201)
- [202 Join Chat](../../../docs/protocol/messages/chat.md#m202)
- [203 Chat Window Info](../../../docs/protocol/messages/chat.md#m203)
- [204 Leave Chat](../../../docs/protocol/messages/chat.md#m204)
- [205 Chat User Joined](../../../docs/protocol/messages/chat.md#m205)
- [206 Chat User Departed](../../../docs/protocol/messages/chat.md#m206)
- [207 Send Chat Text](../../../docs/protocol/messages/chat.md#m207), cut to
  0x1000 bytes as `FUN_08058d74` does
- [208 Receive Chat Text](../../../docs/protocol/messages/chat.md#m208)
- [209 Set Chat Topic](../../../docs/protocol/messages/chat.md#m209)
- [210 Chat Topic Changed](../../../docs/protocol/messages/chat.md#m210)
- [211 Chat Invite](../../../docs/protocol/messages/chat.md#m211)
- [212 Chat Invitation](../../../docs/protocol/messages/chat.md#m212)
- [213 Must Join Chat](../../../docs/protocol/messages/chat.md#m213)
- [214 Get Chat List](../../../docs/protocol/messages/chat.md#m214)
- [215 Chat List](../../../docs/protocol/messages/chat.md#m215)
- [216 Create Private Chat (R)](../../../docs/protocol/messages/chat.md#m216)
- [217 Create Chat](../../../docs/protocol/messages/chat.md#m217)
- [218 Get Chat](../../../docs/protocol/messages/chat.md#m218)
- [219 Chat Info](../../../docs/protocol/messages/chat.md#m219)
- [220 Set Chat](../../../docs/protocol/messages/chat.md#m220)
- [221 Chat Deleted](../../../docs/protocol/messages/chat.md#m221)
- [222 Get Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m222)
- [223 Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m223)

Private messages and broadcasts:

- [300 Send Private Message](../../../docs/protocol/messages/private-messages.md#m300)
- [301 Incoming Private Message](../../../docs/protocol/messages/private-messages.md#m301)
- [154 Send Broadcast Message](../../../docs/protocol/messages/administration.md#m154)
- [155 Rcv Broadcast Message](../../../docs/protocol/messages/administration.md#m155)

Done when tests that replay the steps of `captures/linux-chat-admin.md` and
`captures/linux-chat-rooms.md` get the same replies as the captures.
