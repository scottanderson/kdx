# kdx-proto

The wire format of the Haxial KDX protocol: the connection handshake, session
encryption, message framing, and typed codecs for the message payloads. It does
no I/O and has no async runtime, so it fits under any transport.

Its main modules are `msg`, a type for each message payload; `session`, the
header, the cipher, and the transaction IDs; `message_type`, with
`MessageType`, a `u32` newtype with named constants; and `handshake`, the hello
and proof. `ErrorCode` names the error codes that a server replies with, in the
same way as `MessageType`.

`Header::classify` sorts a received header into a `Request` or a `Reply`.
`Request::reply` makes the header of a reply, with the request's ID and the
reply flag, and `Reply` has no such method. `Header` itself is public, so code
can also build one by hand. `Txids` gives the IDs of the requests and
notifications that one end sends, and never gives 0.

Codecs decode a payload and encode it again byte for byte, keeping the bytes
they do not understand. `Decoded` also keeps bytes that follow a message.
A payload that belongs to only one message type implements `msg::Payload`, whose
`TYPE` names it, so generic code can take the type and the payload together.

```rust
use kdx_proto::msg::chat::ChatId;

let payload = ChatId::PUBLIC.encode();
assert_eq!(ChatId::decode(&payload).unwrap(), ChatId(1));
```

Build a message with `..Default::default()` for the fields you don't set. It
fills in the bytes that nobody reads, and your code still builds when a message
type gets a new field.

```rust
use kdx_proto::msg::chat::{ChatId, ChatText};

let line = ChatText {
    chat_id: ChatId::PUBLIC,
    text: b"hello".to_vec(),
    ..Default::default()
};
assert_eq!(ChatText::decode(&line.encode().unwrap()).unwrap(), line);
```

The handshake needs Haxial's challenge tables, which are not distributed with
this crate; see [challenge
tables](https://github.com/scottanderson/kdx/blob/main/docs/setup/challenge-tables.md).

Tests check every layout against capture fixtures; see
[the fixtures](https://github.com/scottanderson/kdx/blob/main/crates/kdx-proto/tests/fixtures/README.md).
For the layout of each message, see the [message
index](https://github.com/scottanderson/kdx/blob/main/docs/protocol/messages/README.md).
Types and functions are documented on [docs.rs](https://docs.rs/kdx-proto).

## License

Licensed under either of
[Apache License, Version 2.0](https://github.com/scottanderson/kdx/blob/main/LICENSE-APACHE)
or [MIT license](https://github.com/scottanderson/kdx/blob/main/LICENSE-MIT),
at your option.
