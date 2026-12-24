# Make the hello nonce as the original does

Status: ready-for-agent
Type: task

Server 1.620 and Client 1.620 beta 5 make the 12-byte nonce of their hello
from the time and random bytes. They write the time as a u64 and put random
bytes over bytes 0x00 and 0x01, the low 2 bits of byte 0x06, and bytes 0x07
to 0x0b (`FUN_08085328`, client `FUN_080ea08c`). So two connections made at
about the same time share bytes 2 to 6. They also guard against a connection
to itself (`FUN_080872f4`, `FUN_08085a04`):

- The server changes the last 4 bytes of its nonce if the whole nonce is the
  same as the client's, before it sends its hello.
- The client rejects the connection with 0x40074 if the server's nonce is the
  same as its own.

`docs/protocol/handshake.md` gives the details.

Our server and client make each nonce of 12 random bytes
(`crates/kdx-server/src/accept.rs`, `crates/kdx-client/src/lib.rs`). Our
server does not change its nonce, but fails the login if the two nonces are
the same. Our client does not compare them.

No receiver reads the nonce as a time, so only a peer that looks at the bytes
can see the difference. This is low priority.

To do:

- Add a function to `kdx-proto` that makes a nonce from a time and 12 random
  bytes, with no I/O, and use it in `kdx-server` and `kdx-client`.
- Make the server change the last 4 bytes of its nonce when it is the same as
  the client's, and accept the login.
- Make the client reject a server nonce that is the same as its own, with
  0x40074.

Done when:

- A `kdx-proto` test makes a nonce from a fixed time and fixed random bytes,
  and gets bytes 2 to 6 from the time, as the rules above say.
- A `kdx-server` test sees the time of the connection in bytes 2 to 5 of the
  server's nonce.
- A `kdx-client` test against a peer that echoes the client's nonce gets
  0x40074.
