# Harden kdx-dissect

Status: done

Prove that the dissector never panics on any capture file or packet.

- Test each parser entry point: reading pcap and pcapng bytes, parsing a
  packet for each link type, TCP reassembly, the handshake and session
  dissection, registrations, and the printed fields and re-encoding of each
  message type.
- Use truncated and mutated copies of `captures/*.pcapng` and of the
  fixture streams, constant fills, and random bytes.
- Fix each fault that the tests find, so that a malformed capture gives an
  error.
- Turn on the lints of `kdx-proto` in `kdx-dissect`, with a clippy.toml
  that allows them in tests, or only in its parsing modules if the whole
  crate would need a large rewrite.

## Comments

2026-12-25: Done. The tests are in `crates/kdx-dissect/src/no_panic.rs`. One
of them checks that its inputs print the fields of every message type that has
a codec. The tests found one panic, on the frame of a byte in an empty stream,
which no caller could reach. The whole crate turns on the lints.
