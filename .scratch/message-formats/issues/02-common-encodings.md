# Common encodings: Status, user record, icon bitmap, handshake, session

Status: done
Type: research
Targets: [1 Status](../../../docs/protocol/messages/status.md#m1), the user
record ([100 to 103](../../../docs/protocol/messages/session.md#m100)), the icon
bitmap ([100 to 103](../../../docs/protocol/messages/session.md#m100),
[106 Server Icon](../../../docs/protocol/messages/session.md#m106)), the hello
and proof, the session framing

Docs: `docs/protocol/messages/status.md`, `docs/protocol/encodings.md` (user
record), `docs/protocol/handshake.md`, `docs/protocol/framing.md`.

## Gaps

[1 Status](../../../docs/protocol/messages/status.md#m1):

- [x] Error form 0x14, a u32 0: confirm the writer (`FUN_08086640`) and
  whether any build reads it.

User record (`FUN_0804af04`, `FUN_0804b304`; client `FUN_0804d654`):

- [x] 0x05, 5 bytes listed as 0.
- [x] 0x0e, 6 bytes: "two 3-byte RGB colors" from the client. Which
  colors, and does anything draw them?
- [x] 0x14, u8 set by the server, 0xff for admin. Compare with the class
  color in
  [503 Account Class Info](../../../docs/protocol/messages/accounts.md#m503)
  offset 0x31 and
  [513 Account List](../../../docs/protocol/messages/accounts.md#m513) offset
  0x21 (issue 08).
- [x] 0x15, u16 set by the server.
- [x] 0x17 flags: bit 2 from the client, bit 1 the hidden marker; name the
  others or show they are unused.
- [x] 0x1b, listed as 0.
- [x] The 0x17-byte info trailer behind flag bit 1 is "probably a
  client-identification trailer". <!-- [I] --> The Linux client never sends it;
  check the Windows client 1.600 (`kdxclient`) for the sender. Its only
  capture, `first-connect` frame 22, has flags 0 and no trailer.

Icon bitmap (also
[106 Server Icon](../../../docs/protocol/messages/session.md#m106) and the
settings icon section):

- [x] The format is "2 bits per pixel" with a header such as `01 20 20 04
  00 01 00 00 00 ff cc 00` (`linux-server-settings` frame 83). Name each
  header field from the client's icon decoder. `docs/PLAN.md` area 2 lists the
  icon format as not yet done.

Handshake (`docs/protocol/handshake.md`):

- [x] Hello 0x10, 4 reserved bytes: the reader, or proof that none reads
  them.
- [x] The nonce "looks time-based": <!-- [O] --> read how each side makes it.
- [x] "Login names": the `00`+ID login is "probably used for file-transfer
  connections". <!-- [I] --> Transfer connections and view display confirm it
  (`docs/protocol/transfers.md`; `win-view-display` frame 99).
  Update the doc.

Session (`docs/protocol/framing.md`):

- [x] The header-only send path (`FUN_080868b4`, `FUN_08086a9c`) is
  "probably used for large or streamed payloads". <!-- [I] -->
  [414 Download File (D)](../../../docs/protocol/messages/files.md#m414) and
  [417 Upload File (D)](../../../docs/protocol/messages/files.md#m417) send
  a whole fork under one header; <!-- [O `kdx-cli` frames 133, 190, 244] -->
  confirm they use it.
- [x] The server pads the data after a
  [414 Download File (D)](../../../docs/protocol/messages/files.md#m414) header
  with "a repeated 32-bit value that is not this fill". Find where it comes
  from.
- [x] Audit (01):
  [102 User Changed](../../../docs/protocol/messages/session.md#m102) and
  [103 User Joined](../../../docs/protocol/messages/session.md#m103) records
  come with zero bytes after the record (`linux-server-settings` 199, 201: 3
  bytes; `linux-dcc-voice-failed` 78: 2; `kdx-cli` 392: 2; `linux-text-encoding`
  328: 1). Fixed: `UserRecord::padding` keeps them, and the header gaps are
  stored too.
- [x] Is the padding after a
  [102 User Changed](../../../docs/protocol/messages/session.md#m102) or
  [103 User Joined](../../../docs/protocol/messages/session.md#m103) record
  always zero, or uninitialized like other records' padding?

## Comments

2026-12-24: every gap is settled from the Linux decompiles and the existing
captures, with no new capture.

- [1 Status](../../../docs/protocol/messages/status.md#m1) 0x14: the error
  writer puts 0 there, and the server, client, and tracker decoders skip it.
  `Status::Error::value_14` is now `ignored`.
- User record: 0x05 and 0x1b are 0 from both sides and read by neither. 0x0e and
  0x11 are the text and background colors, and 0x14 is the 3-byte account
  color from offset 0x31 of
  [503 Account Class Info](../../../docs/protocol/messages/accounts.md#m503) or
  the account's own color. The doc's old 0x14 u8 and 0x15 u16 are that color.
  Flags: bit 1 makes Client 1.620 cycle the row's colors on a timer, bit 2 is
  the gradient, and no side sets or reads the others.
- The hidden marker: no client build has the hash constants, and a scan of
  every file under `vendor/haxial/` finds no 0x17 bytes that give the hash. Its
  bytes are not decidable from the builds, because many strings give the same
  hash.
- Icons: the user icon (kind, palette, 32×32 pixels) and the icon bitmap of
  [106 Server Icon](../../../docs/protocol/messages/session.md#m106) (format,
  width, height, depth, palette, padding, pixels) now have struct tables in
  `docs/protocol/encodings.md`.
- Handshake: no reader looks at hello 0x10. The nonce is the time with random
  bytes over part of it. Transfer connections log in with `00`+ID for files and
  view display.
- Session:
  [414 Download File (D)](../../../docs/protocol/messages/files.md#m414) and
  [417 Upload File (D)](../../../docs/protocol/messages/files.md#m417) use the
  header-only path. Its fill comes from the connection's txid counter, one
  less than the next new txid; `transfer_padding` in
  `crates/kdx-codec/tests/fixtures.rs` now checks this against both sides.
- The padding after a record of
  [101 to 103](../../../docs/protocol/messages/session.md#m101) is always zero:
  the encoder clears the last word first.
