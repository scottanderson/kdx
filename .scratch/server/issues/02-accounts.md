# Accounts, classes, and privileges

Status: ready-for-agent
Type: task
Blocked by: 01

Serve these:

- [502 Get Account Class](../../../docs/protocol/messages/accounts.md#m502)
- [503 Account Class Info](../../../docs/protocol/messages/accounts.md#m503)
- [504 Set Account Class](../../../docs/protocol/messages/accounts.md#m504)
- [505 Get Account Class List](../../../docs/protocol/messages/accounts.md#m505)
- [506 Account Class List](../../../docs/protocol/messages/accounts.md#m506)
- [507 Create Account](../../../docs/protocol/messages/accounts.md#m507)
- [508 Delete Account](../../../docs/protocol/messages/accounts.md#m508)
- [509 Get Account](../../../docs/protocol/messages/accounts.md#m509)
- [510 Account Info](../../../docs/protocol/messages/accounts.md#m510)
- [511 Set Account](../../../docs/protocol/messages/accounts.md#m511)
- [512 Get Account List](../../../docs/protocol/messages/accounts.md#m512)
- [513 Account List](../../../docs/protocol/messages/accounts.md#m513)
- [514 Account Changed](../../../docs/protocol/messages/accounts.md#m514)
- [515 Account Deleted](../../../docs/protocol/messages/accounts.md#m515)
- [550 Change Own Password](../../../docs/protocol/messages/accounts.md#m550)
- [551 Change Own Password Done](../../../docs/protocol/messages/accounts.md#m551)

Check privileges in one place for every handler, from the `Privilege:` line of
each message and `docs/protocol/privileges.md`. Settle the order of the checks
and the error each failure sends.

Done when tests that replay the account steps of
`captures/linux-accounts-news.md` and `captures/linux-accounts-folder-access.md`
get the same replies as the captures.
