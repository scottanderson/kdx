# Hardening

Goal: no crate that reads bytes from the network or from a file panics, loops
forever, or allocates without bound on malformed input. Each such input gives
an error.

## Where it stands

`kdx-proto` proves that its decoders never panic in
`crates/kdx-proto/tests/no_panic.rs`. Its `crates/kdx-proto/src/lib.rs` turns
on the clippy lints for panicking constructs, and its
`crates/kdx-proto/clippy.toml` allows them in tests. `kdx-codec`,
`kdx-dissect`, `kdx-table`, and the settings reader of `kdx-tracker` do the
same. The parsers in `kdx-server` and `kdx-daemon` are left.

## Scope

- `kdx-codec`: the handshake and session framing, including transfer data.
- `kdx-dissect`: pcap and pcapng reading, packet parsing, TCP reassembly,
  and the dissector, which prints each field and encodes each payload again.
- `kdx-table`, `kdx-tracker`, `kdx-server`, and `kdx-daemon`: only the parts
  that parse bytes themselves, not the `kdx-proto` decoders that they call.

`kdx-client` and `kdx-cli` parse no bytes themselves.

## Approach

- Write deterministic tests, so a failure repeats: every prefix of real
  input, constant fills, xorshift random bytes, and mutations of the capture
  fixtures in `crates/kdx-proto/tests/fixtures/` and of `captures/*.pcapng`.
- Fix each panic, infinite loop, and unbounded allocation that the tests
  find, so that the input gives an error.
- Turn on the lints of `kdx-proto` where this is reasonable, with a
  clippy.toml that allows them in tests. Where a crate would need a large
  rewrite, put the lints on its parsing modules only.

## Issues

- [Harden kdx-codec](issues/01-codec.md)
- [Harden kdx-dissect](issues/02-dissect.md)
- [Harden the parsers in kdx-table and kdx-tracker](issues/03-table-tracker.md)
- [Harden kdx-server's handlers and kdx-daemon's files](issues/04-server.md)
