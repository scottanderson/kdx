# Chat and private messages: 200–223, 300, 301, and the chat record

Status: done
Type: research
Targets: [203 Chat Window Info](../../../docs/protocol/messages/chat.md#m203)
and [216 Create Private Chat (R)](../../../docs/protocol/messages/chat.md#m216),
[205 Chat User Joined](../../../docs/protocol/messages/chat.md#m205) and
[206 Chat User Departed](../../../docs/protocol/messages/chat.md#m206),
[207 Send Chat Text](../../../docs/protocol/messages/chat.md#m207) and
[208 Receive Chat Text](../../../docs/protocol/messages/chat.md#m208),
[209 Set Chat Topic](../../../docs/protocol/messages/chat.md#m209) and
[210 Chat Topic Changed](../../../docs/protocol/messages/chat.md#m210),
[211 Chat Invite](../../../docs/protocol/messages/chat.md#m211) and
[212 Chat Invitation](../../../docs/protocol/messages/chat.md#m212),
[215 Chat List](../../../docs/protocol/messages/chat.md#m215), the chat record
([217 to 220](../../../docs/protocol/messages/chat.md#m217)),
[223 Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m223),
[300 Send Private Message](../../../docs/protocol/messages/private-messages.md#m300)
and
[301 Incoming Private Message](../../../docs/protocol/messages/private-messages.md#m301)

Docs: `docs/protocol/encodings.md` (chat record),
`docs/protocol/messages/chat.md`, and
`docs/protocol/messages/private-messages.md`.

## Gaps

Chat record (`FUN_08059944`, `FUN_08059be8`, `FUN_08059e24`):

- [x] 0x04: the record table says key, then 0x08 for 0xc bytes; the
  [217 Create Chat](../../../docs/protocol/messages/chat.md#m217)
  table says 0x04 for 0x10 bytes of 0. Reconcile them.
- [x] 0x20, 8 bytes.
- [x] 0x2c..0x2f: the record table has the IRC server and channel lengths at
  0x2c and 0x2d; the
  [217 Create Chat](../../../docs/protocol/messages/chat.md#m217) table has a
  u32 0 there. Reconcile, and find 0x2e..0x2f.
- [x] The three class masks at 0x14, 0x18, 0x1c are "probably" join, send,
  and topic classes; <!-- [I] --> confirm from the handlers
  ([202 Join Chat](../../../docs/protocol/messages/chat.md#m202),
  [207 Send Chat Text](../../../docs/protocol/messages/chat.md#m207),
  [209 Set Chat Topic](../../../docs/protocol/messages/chat.md#m209)) and
  `ChatRecord`.
- [x] A Linux capture of a chat made with Make IRC Gateway, to see the IRC
  strings on the wire (in the record and in
  [203 Chat Window Info](../../../docs/protocol/messages/chat.md#m203)). No
  capture has one. Read statically, and the capture is handed off as
  [capture-gaps 15](../../capture-gaps/issues/15-chat-irc-invite-action.md).

[203 Chat Window Info](../../../docs/protocol/messages/chat.md#m203) /
[216 Create Private Chat (R)](../../../docs/protocol/messages/chat.md#m216):

- [x] 0x10..0x13, 0x18..0x1d, and 0x23 are not in the tables.
- [x] The IRC length bytes at 0x1e and 0x1f are read from the client only.

Other messages:

- [x] [205 Chat User Joined](../../../docs/protocol/messages/chat.md#m205) and
  [206 Chat User Departed](../../../docs/protocol/messages/chat.md#m206): the
  third word;
  [206 Chat User Departed](../../../docs/protocol/messages/chat.md#m206) has
  byte 0x08 set to 1,
  [205 Chat User Joined](../../../docs/protocol/messages/chat.md#m205) to 0,
  meaning unknown (`ChatUserChange::unknown_08`).
- [x] [207 Send Chat Text](../../../docs/protocol/messages/chat.md#m207) and
      [208 Receive Chat Text](../../../docs/protocol/messages/chat.md#m208)
      0x08, a u32.
- [x] [209 Set Chat Topic](../../../docs/protocol/messages/chat.md#m209):
  0x04..0x09 and 0x0b.
- [x] [210 Chat Topic Changed](../../../docs/protocol/messages/chat.md#m210):
  0x10, 8 bytes of 0, and 0x1a..0x1b.
- [x] [211 Chat Invite](../../../docs/protocol/messages/chat.md#m211):
  0x04..0x07 and 0x0a..0x0e.
- [x] [212 Chat Invitation](../../../docs/protocol/messages/chat.md#m212): the
  u32 at 0x0c, "the request's invitee count
  or a running count" <!-- [I] --> (`ChatInvitation::unknown_0c`); the u16 at
  0x10, 1 although the chat's flags were 0 (`unknown_10`); 0x12..0x17; 0x18,
  "probably the message length"; <!-- [I] --> 0x1a..0x1b. A Linux capture of an
  invitation with a message settles 0x18; the two on record have none.
  They don't separate the 0x0c readings either: it is 1, then 2
  (`linux-chat-admin` frames 88, 120), for
  [211 Chat Invite](../../../docs/protocol/messages/chat.md#m211) messages that
  invite one user, then two (frames 87, 118). Inviting two users first would.
- [x] [215 Chat List](../../../docs/protocol/messages/chat.md#m215) entry:
  0x08..0x0d.
- [x] [223 Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m223):
  entry bytes 0x04..0x0d and 0x0f are listed as
  0, <!-- [S] --> and are 0 in the one entry on record (`linux-dcc-voice-failed`
  frames 109, 155). The padding byte there is 0x22; whether it is
  uninitialized is not settled.
- [x] [300 Send Private Message](../../../docs/protocol/messages/private-messages.md#m300)
  and
  [301 Incoming Private Message](../../../docs/protocol/messages/private-messages.md#m301):
  0x04, 0xc bytes. What the client puts there, and whether the
  server reads them.
- [x] Audit (01):
  [223 Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m223) has no
  codec (`linux-dcc-voice-failed` 109, 155). Fixed: `DccAddress`.
- [x] Audit (01):
  [209 Set Chat Topic](../../../docs/protocol/messages/chat.md#m209) from
  `probe` 73 has 4 bytes, `ello`, after the topic. Fixed: `SetChatTopic::rest`
  keeps them.
- [x] Check whether `kdx-probe` sent the short length on purpose; the doc
  already says the server reads the topic from 0x0c.
- [x] The IRC gateway, an invitation with a message, and a `/me` line on the
  wire: handed off as
  [capture-gaps 15](../../capture-gaps/issues/15-chat-irc-invite-action.md).

## Comments

Done from the Server 1.620 and Client 1.620 beta 5 decompiles and the existing
captures. Every byte of the chat record and of
[200 to 223](../../../docs/protocol/messages/chat.md),
[300 Send Private Message](../../../docs/protocol/messages/private-messages.md#m300), and
[301 Incoming Private Message](../../../docs/protocol/messages/private-messages.md#m301)
now has a name and an `[S]` or `[O]` meaning, or is unused with what the
writer puts there.

- Chat record: the key is 0 from the client's editor, and 0x08..0x13,
  0x20..0x27, and 0x2e..0x2f are never read or written. The class bitmaps are
  join, send, and topic, from the checks in the handlers of
  [202 Join Chat](../../../docs/protocol/messages/chat.md#m202),
  [207 Send Chat Text](../../../docs/protocol/messages/chat.md#m207), and
  [209 Set Chat Topic](../../../docs/protocol/messages/chat.md#m209).
  Bit 2 of the flags is Interview Mode, from the editor's window resource.
  The two contradictions in the spec's table were already gone from the table
  of
  [217 Create Chat](../../../docs/protocol/messages/chat.md#m217);
  they are struck.
- [203 Chat Window Info](../../../docs/protocol/messages/chat.md#m203) and
  [216 Create Private Chat (R)](../../../docs/protocol/messages/chat.md#m216):
  the server writes the IRC lengths at 0x1e and 0x1f, and 0 at 0x23, which the
  client counts as a length but never reads.
- [205 Chat User Joined](../../../docs/protocol/messages/chat.md#m205) and
  [206 Chat User Departed](../../../docs/protocol/messages/chat.md#m206):
  the server writes 0 or 1 as a little-endian u32, so 0x08 is
  `ChatUserChange::kind` and 0x09..0x0b are always 0.
- [207 Send Chat Text](../../../docs/protocol/messages/chat.md#m207) and
  [208 Receive Chat Text](../../../docs/protocol/messages/chat.md#m208):
  0x08 is a u16 of flags; bit 0 is a `/me` action (`ChatText::flags`). The
  server cuts the payload to 0x1000 bytes, so `ChatText::MAX_TEXT_LEN` is now
  0xff4.
- [212 Chat Invitation](../../../docs/protocol/messages/chat.md#m212):
  0x0e is the request's invitee count, 0x10 the member count, 0x1a the topic
  length, and the topic follows the name. The field names are the ones that
  [server 03](../../server/issues/03-chat.md) uses: `invitee_count`,
  `member_count`, `topic`.
- [223 Chat DCC Addresses](../../../docs/protocol/messages/chat.md#m223):
  the padding is uninitialized memory from the server. The client adds 0x0f to
  the address length to find the next entry, so `DccAddress` reads it as the
  length of a string, `ignored_0f`, that no server writes.
- [300 Send Private Message](../../../docs/protocol/messages/private-messages.md#m300) and
  [301 Incoming Private Message](../../../docs/protocol/messages/private-messages.md#m301):
  0x04..0x0f are 0 from the client, and no reader looks at them.
- `kdx-probe` frame 73 was a wrong guess at the layout, not a test.

A capture to confirm the IRC strings, an invitation with a message and topic,
and the action flag is
[capture-gaps 15](../../capture-gaps/issues/15-chat-irc-invite-action.md).
