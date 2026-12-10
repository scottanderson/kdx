# News

Status: ready-for-agent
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
