# The server core and login

Status: done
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

## Comments

Done. The docs gained what the handlers of Server 1.620 do that they lacked:

- [100 Set Identity](../../../docs/protocol/messages/session.md#m100): the
  malformed payloads it ignores, the fields it takes, the greeting condition,
  and how nicks are made unique.
- The user list holds every connection from the moment the server accepts it
  (`docs/protocol/server.md`), and
  [104 User Departed](../../../docs/protocol/messages/session.md#m104) goes out
  when any of them closes.
- The login checks (`docs/protocol/handshake.md`) and the privileges at login,
  with the Override expansion (`docs/protocol/privileges.md`).
- A transfer connection needs a user who has sent
  [100 Set Identity](../../../docs/protocol/messages/session.md#m100).

`kdx-server` has a `Server` with the core. The tests in
`crates/kdx-server/tests/server.rs` log in as guest and as admin with
`kdx-client`, and check the login sequence in order. They run on loopback TCP,
not a duplex stream, because `kdx-client` connects only by address.

Left for the issues of their areas: the history records (07), the per-address
limit, the ban list, and flood protection (08), and the license reminder that
[118 (unnamed)](../../../docs/protocol/messages/session.md#m118) feeds (15).

Our server and client make each hello nonce of 12 random bytes. Server 1.620
and Client 1.620 put the time in bytes 2 to 6 and random bytes in the rest
(`docs/protocol/handshake.md`). [Issue 19](19-hello-nonce.md) is to do the
same.
