# The server core and login

Status: ready-for-agent
Type: task

Add a `Server` to `kdx-server`, with what every connection needs:

- Accept with `Acceptor`, look up the account, and switch to the session
  codec.
- A user registry with user IDs.
- Dispatch with the request and reply rules of `docs/protocol/README.md`,
  and [1 Status](../../../docs/protocol/messages/status.md#m1) for errors.
- Attached transfer connections (`docs/protocol/transfers.md`): the 5-byte login
  and the key from
  [105 Server Info](../../../docs/protocol/messages/session.md#m105).
- Accounts in memory, through the providers.

The login sequence is in `docs/protocol/sequences.md`. It starts when the user
sends [100 Set Identity](../../../docs/protocol/messages/session.md#m100). The
server then sends the user these, in order:

- [101 User List](../../../docs/protocol/messages/session.md#m101)
- [105 Server Info](../../../docs/protocol/messages/session.md#m105)
- [107 Server Greeting](../../../docs/protocol/messages/session.md#m107)
- [106 Server Icon](../../../docs/protocol/messages/session.md#m106)
- [213 Must Join Chat](../../../docs/protocol/messages/chat.md#m213)

It sends each other user
[103 User Joined](../../../docs/protocol/messages/session.md#m103).

Serve these as well:

- [102 User Changed](../../../docs/protocol/messages/session.md#m102), to every
  user when one changes
- [104 User Departed](../../../docs/protocol/messages/session.md#m104), to every
  user when one leaves
- [108 Ping](../../../docs/protocol/messages/session.md#m108)
- [109 Pong](../../../docs/protocol/messages/session.md#m109)
- [110 Set Mini User Icon](../../../docs/protocol/messages/session.md#m110)
- [111 Mini User Icon Changed](../../../docs/protocol/messages/session.md#m111)
- [112 (unnamed)](../../../docs/protocol/messages/session.md#m112)
- [113 Get Extra Server Info](../../../docs/protocol/messages/session.md#m113)
- [114 Extra Server Info](../../../docs/protocol/messages/session.md#m114)
- [115 Get My Address](../../../docs/protocol/messages/session.md#m115)
- [116 Your Address](../../../docs/protocol/messages/session.md#m116)
- [118 (unnamed)](../../../docs/protocol/messages/session.md#m118)

Done when `kdx-client` logs in to it as guest and as admin, in a test, and gets
the login sequence above.
