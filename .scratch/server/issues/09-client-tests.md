# Test the client against the server

Status: done
Type: task
Blocked by: 01

Run `kdx-client`'s tests against `kdx-server` in process, on duplex streams.
Each area issue adds its tests here as it lands. A scripted mock server can
stay for faults the real server never makes, such as a cut connection or a
malformed reply.

Done when the client's tests use the server for every area the server
handles.

`crates/kdx-client/tests/server.rs` runs each typed request of `Client` that
the server handles against `kdx-server`: the login, user info, chats, private
messages, news, accounts, the file list, and the transfers, with an error for
each area. It uses loopback TCP, as most clients do, and the default challenge
table, so it needs no secret. The scripted server in
`crates/kdx-client/src/tests.rs` stays for the tracker, which the server does
not serve, for the order of events and replies, and for sessions and transfers
over duplex streams.
