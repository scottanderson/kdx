# Accounts, classes, and privileges

Status: done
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

## Comments

Done. The docs gained what the handlers of Server 1.620 do that they lacked:

- Each account request checks its privilege first, then its other errors in
  a fixed order, which each message's section now lists.
- [504 Set Account Class](../../../docs/protocol/messages/accounts.md#m504)
  stores a new record with the time set to now, and runs the privilege check
  on the class's privileges alone.
- [513 Account List](../../../docs/protocol/messages/accounts.md#m513) holds
  a word that says whether the account turns privileges on or off, and the
  account's color. The accounts come in byte order of their logins.
- The rules for a valid login, and the
  [filter](../../../docs/protocol/encodings.md#filtered-text) for class and
  account names.
- [550 Change Own Password](../../../docs/protocol/messages/accounts.md#m550)
  leaves the modification time alone.
- The
  [account change](../../../docs/protocol/messages/accounts.md#account-changes)
  that users of a changed class or account get at once.

The dispatcher checks the privileges of every handler in one place, from one
table. `crates/kdx-server/tests/replay.rs` replays the account requests of
both captures and gets the same replies, apart from times and the padding that
Server 1.620 leaves uninitialized. `crates/kdx-server/tests/accounts.rs`
checks the errors, the privilege check, and the account changes.
