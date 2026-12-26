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
messages, news, accounts, and the file list, with an error for each area. It
uses loopback TCP, since `Client` connects to an address, and the default
challenge table, so it needs no secret. The scripted server in
`crates/kdx-client/src/tests.rs` stays for what the server can't do yet, the
file transfers and the tracker, and for the order of events and replies.
