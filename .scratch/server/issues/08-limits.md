# Flood ban and limits

Status: done
Type: task
Blocked by: 01

Add the connection limit of `docs/protocol/sequences.md`: 30 connections from
one address in 300 seconds blocks it for 3600 seconds. Add the server's own
ban list, and the other limits the handlers check, such as the number of
users and the number of connections for each account.

Done when a test shows the 31st connection closed, and the limits each have a
test.

The server applies the three limits that Server 1.620 checks when it accepts a
connection, in its order: the flood block, 6 open connections for each address,
and the ban list of the settings, with its patterns. It also counts the
requests on each connection against the flood protection of the user's class,
warns twice with
[155 Rcv Broadcast Message](../../../docs/protocol/messages/administration.md#m155),
and then bans the address for 2 hours. Server 1.620's accept and login code
checks no limit on the number of users or on the connections of each account,
so the server has none. Each refused connection is a `ServerEvent::Rejected`
with its reason.

`crates/kdx-server/tests/limits.rs` shows the 31st connection closed, the
seventh connection from one address closed, and the ban list closing a denied
address while an allow rule before it and 127.0.0.1 get in. It also replays
the request flood of `captures/linux-accounts-folder-access.md` and gets the
same warnings at the same requests, and the same close. Unit tests in
`crates/kdx-server/src/limits.rs` check the windows and the patterns.
