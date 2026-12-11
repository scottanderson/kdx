# News

Status: done
Type: task
Blocked by: 01, 02

Serve newsgroups and their messages, with the limits on each:

- [600 Create Newsgroup](../../../docs/protocol/messages/news.md#m600)
- [601 Delete Newsgroup](../../../docs/protocol/messages/news.md#m601)
- [602 Get Newsgroup](../../../docs/protocol/messages/news.md#m602)
- [603 Newsgroup Info](../../../docs/protocol/messages/news.md#m603)
- [604 Set Newsgroup](../../../docs/protocol/messages/news.md#m604)
- [605 Get Newsgroup List](../../../docs/protocol/messages/news.md#m605)
- [606 Newsgroup List](../../../docs/protocol/messages/news.md#m606)
- [607 Get News Messages](../../../docs/protocol/messages/news.md#m607)
- [608 News Messages](../../../docs/protocol/messages/news.md#m608)
- [609 Get News Message](../../../docs/protocol/messages/news.md#m609)
- [610 News Message](../../../docs/protocol/messages/news.md#m610)
- [611 Post News Message](../../../docs/protocol/messages/news.md#m611)
- [612 Delete News Message](../../../docs/protocol/messages/news.md#m612)
- [613 News Message Posted](../../../docs/protocol/messages/news.md#m613)
- [614 News Message Deleted](../../../docs/protocol/messages/news.md#m614)

Done when tests that replay the news steps of `captures/linux-accounts-news.md`
get the same replies as the capture.

## Comments

Done. The docs gained what the handlers of Server 1.620 do that they lacked:

- The order of each request's checks and the error each failure sends.
- The group a new server starts with, how a new group gets its ID, and what
  [600 Create Newsgroup](../../../docs/protocol/messages/news.md#m600) and
  [604 Set Newsgroup](../../../docs/protocol/messages/news.md#m604) keep.
- Who sees each group in
  [606 Newsgroup List](../../../docs/protocol/messages/news.md#m606), and the
  permissions of
  [608 News Messages](../../../docs/protocol/messages/news.md#m608).
- The login in a message goes only to users with See Logins In News.
- Which messages the archive takes, and when.

The server keeps its newsgroups in memory, and gives all of them to a
`NewsProvider` after each change. The provider also gets the messages that the
archive takes; the file that Server 1.620 writes for them is left to the
provider. The first message of General News has the server's own text, since
the original's text is Haxial's.

`crates/kdx-server/tests/replay.rs` replays the news requests of both
connections of `captures/linux-accounts-news.md`, from the newsgroups that the
capture shows, and gets the same replies, apart from times, padding, and the
text of the first message. `crates/kdx-server/tests/news.rs` checks the errors,
the classes, the deletes, and the archive.
