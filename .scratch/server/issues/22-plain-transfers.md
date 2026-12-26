# Serve plain transfers

Status: ready-for-agent
Type: task
Blocked by: 06

A client can ask for a transfer whose data is not encrypted, with bit 0 of byte
0x17 of
[412 Download File](../../../docs/protocol/messages/files.md#m412) or
[415 Upload File](../../../docs/protocol/messages/files.md#m415).
Our server refuses it with 0x10005 after the check of privilege bit 65
(Disable Encryption), because the codec has no plain data stream.

What the Linux binary shows (`FUN_08050984`, `FUN_080512b4`, `FUN_08051750`,
`FUN_08051dec`):

- A user without the privilege gets 0x10014.
- Only the bytes of the two forks are plain. The requests, the replies, and the
  header before each fork stay encrypted.
- After each fork, the sender adds zeros up to a multiple of 16 bytes, so the
  next header starts where it would in an encrypted stream (`FUN_08086b8c`).
- The header of a fork gives the fork's length without the padding, as in an
  encrypted transfer.

No capture shows a plain transfer yet (capture-gaps 18), so these facts stay
`[S]`.

To do:

- Let `kdx-codec` send and receive a plain data stream between encrypted
  headers.
- Serve downloads and uploads that ask for it, with resume, both forks, and the
  speed limit.
- Let `kdx-client` ask for a plain transfer.
- Put the framing in
  [transfers.md](../../../docs/protocol/transfers.md#encryption).

Done when `kdx-client` downloads and uploads a file with both forks in plain
mode in a `kdx-server` test, with fork lengths that are and are not a multiple
of 16, and a user without the privilege still gets 0x10014.
