# News: 600–614

Status: done
Type: research
Targets: [603 Newsgroup Info](../../../docs/protocol/messages/news.md#m603)
([600 Create Newsgroup](../../../docs/protocol/messages/news.md#m600) and
[604 Set Newsgroup](../../../docs/protocol/messages/news.md#m604)),
[606 Newsgroup List](../../../docs/protocol/messages/news.md#m606),
[608 News Messages](../../../docs/protocol/messages/news.md#m608),
[610 News Message](../../../docs/protocol/messages/news.md#m610),
[611 Post News Message](../../../docs/protocol/messages/news.md#m611)

Docs: `docs/protocol/messages/news.md`. Captures: `linux-accounts-news`,
`linux-first-connect`, `kdx-news`, `linux-text-encoding`.

## Gaps

- [x] [606 Newsgroup List](../../../docs/protocol/messages/news.md#m606) entry:
  0x0c (4 bytes) and 0x12 (4 bytes).
- [x] [606 Newsgroup List](../../../docs/protocol/messages/news.md#m606) 0x10,
  "message count, 1", <!-- [I] --> and 0x17, "probably the description length": <!-- [I] --> existing
  captures settle both, so update the doc. 0x10 is 3 for General News in
  `linux-accounts-news` frames 56 and 105, whose
  [608 News Messages](../../../docs/protocol/messages/news.md#m608) at frame 108
  lists three messages with IDs 1, 6, and 7: a count, not the highest ID. It
  moves between 1 and 2 as `kdx-news` posts and deletes (frames 59, 321, 460).
  0x17 is 4 for `desc` (`linux-accounts-news` frame 63) and 0x12 for
  `edited description` (frame 76).
- [x] [603 Newsgroup Info](../../../docs/protocol/messages/news.md#m603): 0x04
  (0xc bytes of 0); 0x20, "a third class
  bitmap", `01 00 00 00` from the server and 0 from the client
  (`NewsgroupInfo::unknown_20`); 0x24 (0xc bytes); 0x34 (8 bytes); 0x3e
  (2 bytes). The struct still calls the archive size "probably the size
  limit"; the doc reads it. <!-- [S] -->
- [x] [608 News Messages](../../../docs/protocol/messages/news.md#m608): the u32
  at 0x08.
- [x] [610 News Message](../../../docs/protocol/messages/news.md#m610) record:
  0x10 (8 bytes of 0), 0x1a (2 bytes), 0x1f.
- [x] [611 Post News Message](../../../docs/protocol/messages/news.md#m611):
  0x04 (8 bytes) and 0x0f are ignored by the
  server. <!-- [S] --> Read what the client writes there.
- [x] Audit (01):
  [608 News Messages](../../../docs/protocol/messages/news.md#m608) and
  [610 News Message](../../../docs/protocol/messages/news.md#m610) had non-zero
  bytes after strings
  ([608 News Messages](../../../docs/protocol/messages/news.md#m608): `kdx-news`
  204 at 0x866, 384 at 0x8b3; `linux-first-connect` 127 at 0x8a1.
  [610 News Message](../../../docs/protocol/messages/news.md#m610):
  `linux-first-connect` 100 at 0x4a,
  [113 Get Extra Server Info](../../../docs/protocol/messages/session.md#m113)
  at 0x35, 121 at 0x3a). Fixed: `NewsMessage::padding` keeps them.
- [x] Are those bytes uninitialized padding?
- [x] Audit (01): `PostNewsMessage::encode` padded
  [611 Post News Message](../../../docs/protocol/messages/news.md#m611) to 4,
  but the client sends it unpadded (`linux-first-connect` 94, 107, 115;
  `linux-text-encoding` 319). Fixed: the encoder no longer pads, and
  `PostNewsMessage::rest` keeps any bytes after the body.
- [x] Audit (01): no codec for
  [601 Delete Newsgroup](../../../docs/protocol/messages/news.md#m601),
  [602 Get Newsgroup](../../../docs/protocol/messages/news.md#m602),
  [607 Get News Messages](../../../docs/protocol/messages/news.md#m607),
  [609 Get News Message](../../../docs/protocol/messages/news.md#m609), and
  [612 Delete News Message](../../../docs/protocol/messages/news.md#m612), a
  group ID and sometimes a message ID (`linux-accounts-news` 81, 68, 107;
  `linux-first-connect` 99, 102). Fixed: `NewsgroupId`
  ([601 Delete Newsgroup](../../../docs/protocol/messages/news.md#m601),
  [602 Get Newsgroup](../../../docs/protocol/messages/news.md#m602),
  [607 Get News Messages](../../../docs/protocol/messages/news.md#m607)) and
  `NewsMessageId`
  ([609 Get News Message](../../../docs/protocol/messages/news.md#m609),
  [612 Delete News Message](../../../docs/protocol/messages/news.md#m612))
  re-encode every captured request. Like `ChatId`, they read their `LEN`
  bytes; bytes after that are the open gap in issue 01, and the audit
  reports them as a mismatch.

## Comments

2026-12-24: Every gap is settled from Server 1.620 and Client 1.620 beta 5 for
Linux, with the existing captures. No capture was needed.

- [606 Newsgroup List](../../../docs/protocol/messages/news.md#m606): 0x10 is
  the message count and 0x17 the description length (`FUN_0805d038` and the
  frames above). 0x0c, 0x12, and the padding are unused and always 0: the
  server's buffer is cleared, and the client (`FUN_08089bb4`) does not read
  them.
- [603 Newsgroup Info](../../../docs/protocol/messages/news.md#m603): 0x04,
  0x24, 0x34, and 0x3e are unused and 0 from both ends (`FUN_0805cc24`, client
  `FUN_08089034`). 0x20 is unused too: the server stores it, saves it, and
  sends it back, but no server or client code reads it, so it is not a bitmap
  in use. General News gets the host-order integer 1 (`FUN_080535b4`), and the
  client, Client 1.600 for Windows too, sends 0. The archive size and the
  message count now have names in the doc and the struct comments.
- [608 News Messages](../../../docs/protocol/messages/news.md#m608) 0x08: the
  server writes 0 (`FUN_0805f09c`), and the client does not read it.
- [610 News Message](../../../docs/protocol/messages/news.md#m610) 0x10,
  0x1a, and 0x1f: the server clears the first 0x20 bytes of each stored record
  (`FUN_0805d758`), and the client reads none of them.
- [611 Post News Message](../../../docs/protocol/messages/news.md#m611) 0x04
  and 0x0f: the client clears the header first (`FUN_0808889c`), so they are 0.
- The padding after a news record is uninitialized memory: the old contents
  of the group's `realloc`-grown message buffer, sent as is to a user with See
  Logins In News (74). For other users, the copy in
  [608 News Messages](../../../docs/protocol/messages/news.md#m608) is
  uninitialized too, but the one in
  [610 News Message](../../../docs/protocol/messages/news.md#m610) is 0.

No byte got a new name, so no `kdx-proto` field changed name; only the doc
comments changed.
