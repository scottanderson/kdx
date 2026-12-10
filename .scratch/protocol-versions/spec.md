# Protocol versions

Goal: know how each Haxial build with `%KDX` differs on the wire, so the
Rust client, server, and tracker can say which versions they talk to. The
handshake's 0.9x section in `docs/protocol/handshake.md` and "Across
versions" in `docs/protocol/framing.md` hold what is known. The x86 1.x
builds agree on the header; the issues here are the gaps that survey left.

Builds come from `vendor/MANIFEST.md`. The Ghidra projects are named in
`re/README.md`.

## Issues

- [Identify the client's 0x1000000 receive cap](issues/01-client-large-cap.md)
- [Confirm the Mac builds' header code](issues/02-mac-header-code.md)
- [Identify Server 0.921's session cipher](issues/03-0921-session-cipher.md)
- [Find a build from between 0.921 and 1.110](issues/04-0-9x-to-1x-builds.md)
