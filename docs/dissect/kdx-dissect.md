# kdx-dissect, a capture decoder

`kdx-dissect` is described in its
[crate README](../../crates/kdx-dissect/README.md). It decodes each payload
with its [kdx-proto](../../crates/kdx-proto/README.md) type and prints the
fields, as [the output](#the-output) shows.

```sh
cargo run -p kdx-dissect -- captures/first-connect.pcapng --password 'lab-only-pw!1'
```

## What it handles

- Server connections, and the transfer connections that attach to them, using
  the session keys from the capture's
  [105 Server Info](../protocol/messages/session.md#m105) messages.
- Tracker sessions and the UDP registrations sent to a tracker.
- Client to client (DCC) connections and GConsole.

A session is encrypted under the account key, so the dissector needs the
password: give each candidate with `--password` (repeatable) and it picks the
one whose proof matches. The empty password is always tried.

## Options

| Option | Meaning |
|---|---|
| `--password`, `-p` | A candidate account password |
| `--export DIR` | Write each connection's reassembled streams to DIR, named by source port, for use as test fixtures |
| `--inventory` | Print only a fenced list of every hello, proof, message and registration, one line per frame; see below |
| `--client-port`, `--server-port`, `--tracker-port`, `--gconsole-port` | Where each kind of service listens, if not on the default |

## The inventory

`--inventory` prints one line for each frame, as `frame  direction  client ->
server  what`. The direction of a UDP registration is `C->T`, server to
tracker, and its addresses are the sender's and the tracker's. A data header
reads `414 Download File (D) data header, 6 bytes`, with the size of the data
after it. A connection that cannot be read further ends with a `stopped:` line,
such as `stopped: no candidate key matches the client's proof; try --password`.

Each [capture note](../../captures/README.md#notes) ends with its inventory.

## The output

Under each message, the dissector prints every field of its payload, one for
each line, in wire order, with the field names of the
[protocol reference](../protocol/README.md). The hello and the proof print
their fields in the same way, with the names in
[handshake.md](../protocol/handshake.md). Byte strings are in quotes.
Numbers are in decimal, and flags in hex. Keys, runs of unnamed bytes, and
other blobs are in hex. A blob of more than 64 bytes shows only its size and
its first 32 bytes; `--export` writes all of them. A time shows as a UTC date.
A list shows each record as `[0]`, `[1]`, and so on, with its fields indented
under it. Length fields are not printed, because the strings and lists show
them. A UDP registration prints in the same way.

The output shows account keys and session keys in full. An account key is as
good as its password to log in with, and a session key opens the transfers of
its session. So treat the output of a capture from a real server as a secret,
as you would the capture itself.

```
  [28] S->C txid aa103ade type 105 Server Info len 86
      session_key          e277f120f051b8a0dc07d14bba39f3aebf3f9157df2151f64c85cd70b34f05c5
      file_transfer_port   0
      user_id              2
      version              1620
      can_modify_settings  1
      ignored_2c           0000000000000000000000000000000000000000000000000000
      compat_level         2
      ignored_4b           0
      name                 "New Server"
      description          ""
      address              ""
```

To find the fields, the dissector decodes the payload, encodes it again, and
compares. The payload gets a hex dump, up to 0x400 bytes, only when the fields
do not tell all of it. A line before the dump gives the reason:

- `! <error>`: the payload does not decode.
- `~ no codec`: `kdx-proto` has no type for the message.
- `~ trailing: N bytes after the message`: the payload has bytes after the
  fields.
- `~ mismatch: <where>`: the bytes that come back are different, which is a
  codec bug.

`crates/kdx-dissect/tests/captures.rs` dissects every capture. It lists the
expected `!` lines in `EXPECTED` and the types with no codec in `NO_CODEC`,
and fails on any `trailing` or `mismatch`.

The captures themselves, and how they are made, are in
[lab/README.md](../../lab/README.md). The message layouts are in [the protocol
reference](../protocol/README.md).
