# Harden kdx-codec

Status: done

Prove that `HandshakeCodec` and `SessionCodec` never panic, never loop
forever, and keep their read buffers bounded on any input.

- Add `crates/kdx-codec/tests/no_panic.rs`. Feed both decoders truncated
  capture streams, mutated capture streams, constant fills, and random
  bytes, in small and large reads, and call `decode_eof` at the end.
- Fix each fault that the tests find.
- Turn on the lints of `kdx-proto` in `kdx-codec`, with a clippy.toml
  that allows them in tests.
