# kdx-client

An async library, on tokio, for writing clients of the Haxial KDX protocol.

- `Connection` runs the handshake and sends raw session messages.
- `Client` logs in to a server and offers typed requests: users, chats, files,
  news, and accounts.
- `TrackerClient` does the same for a tracker.

Each one connects over TCP, or takes a connected stream through a function whose
name ends in `_over`: a proxy's tunnel, or an in-memory stream in a test. Any
stream works that has tokio's `AsyncRead` and `AsyncWrite`. A transfer needs a
connection of its own, so `Client::download_over` and `Client::upload_over` take
a second stream.

A request can run under a timeout. If it is dropped, the client stays usable and
drops the late reply. The API documentation says which calls are cancel-safe.

It works against KDX Server 1.620 and Tracker 1.110. The [kdx command-line
client](https://github.com/scottanderson/kdx/blob/main/docs/cli/kdx.md) is built
on it.

The handshake needs Haxial's challenge tables, which are not distributed with
this crate; see [challenge
tables](https://github.com/scottanderson/kdx/blob/main/docs/setup/challenge-tables.md).
[kdx-table](https://crates.io/crates/kdx-table) downloads and caches them.

See the [message
index](https://github.com/scottanderson/kdx/blob/main/docs/protocol/messages/README.md)
for the messages, and [docs.rs](https://docs.rs/kdx-client) for the API.

## License

Licensed under either of
[Apache License, Version 2.0](https://github.com/scottanderson/kdx/blob/main/LICENSE-APACHE)
or [MIT license](https://github.com/scottanderson/kdx/blob/main/LICENSE-MIT),
at your option.
