# Client to server

For hex and field notation, see [Conventions](README.md#conventions).

This is the main connection, between a client and a KDX server on TCP port
10700. It carries all the messages in the [index](messages/README.md) except the
       tracker and GConsole messages. File transfers use more connections of the
       same kind.

## Connecting

1. The client connects to TCP port 10700 and sends its hello, with sub-protocol
   `%KDX` and sub-version 0x10. The server answers with sub-version 0x20 and a
   nonce. Then both sides prove that they know the account key and the challenge
   table; see [handshake.md](handshake.md). <!-- [O
   `captures/linux-first-connect.pcapng` frames 8, 10] -->
2. The login name selects the account. An empty name is the `guest` account. A
   name of `0x00` and a 4-byte user ID attaches a transfer connection to a user
   who has sent [100 Set Identity](messages/session.md#m100); see
   [transfers.md](transfers.md). <!-- [S `FUN_0805270c`] --> The login checks
   are in [handshake.md](handshake.md#login-names).
3. Messages follow. Each is a 16-byte header and a payload, encrypted with the
   account key; see [framing.md](framing.md). <!-- [S; O] -->
4. The client sends [100 Set Identity](messages/session.md#m100), and the server
   answers with the user list and the server info.
   [sequences.md](sequences.md#login) gives the full exchange. <!-- [O
   `captures/linux-first-connect.pcapng` frames 23, 24] -->

The server puts each connection in its user list as soon as it accepts it,
before the handshake: <!-- [S `FUN_08052ad0`] -->

- The connection gets the next user ID from a 16-bit counter that starts at 1,
  wraps to 1 after 0xffff, and skips the IDs that connections in the list
  already have.
- Its nick is "unnamed", made unique as [Nicks](messages/session.md#nicks)
  says, and its background color is `ff ff ff`.
- [101 User List](messages/session.md#m101) shows it from then on. Until the
  handshake ends, messages to it are lost. <!-- [S `FUN_0804ad64`] -->
- When it closes, all users get [104 User Departed](messages/session.md#m104),
  even if it never logged in. <!-- [S `FUN_0804a930`] -->

A transfer connection leaves the list when it attaches to its user; see
[transfers.md](transfers.md#connecting). <!-- [S `FUN_0805270c`] -->

## Requests and replies

Request N gets reply N+1, or [1 Status](messages/status.md#m1) if it fails. A
reply has the txid of its request, and a notification has the server's own txid.
[The protocol overview](README.md#requests-replies-and-notifications) gives the
rules and the header. [encodings.md](encodings.md) gives the encodings that many
messages share.

## Messages

[messages/README.md](messages/README.md) lists all messages on this connection
by area, with the page that describes each one.

## Reference

- [Error codes](messages/status.md#error-codes) in [1
  Status](messages/status.md#m1)
- [privileges.md](privileges.md): the privilege bits of classes and accounts
- [sequences.md](sequences.md): login, flood ban, posting news, and logout
