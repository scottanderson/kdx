# kdx-server

A library for writing Haxial KDX servers. So far it holds `Acceptor`, the
server's side of the handshake, which runs on any async stream. The tracker
and the GConsole listener of `kdx-probe` use it.

The server side of the protocol is described in the [client to server
page](https://github.com/scottanderson/kdx/blob/main/docs/protocol/server.md),
and the work is planned in the
[plan](https://github.com/scottanderson/kdx/blob/main/docs/PLAN.md).

## License

Licensed under either of
[Apache License, Version 2.0](https://github.com/scottanderson/kdx/blob/main/LICENSE-APACHE)
or [MIT license](https://github.com/scottanderson/kdx/blob/main/LICENSE-MIT),
at your option.
