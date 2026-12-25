# Find what happens when a file gets shorter during a download

Status: needs-triage
Type: task

When Server 1.620 can't read the next block of a file during a download, it
fails with 0x30074 (`FUN_080512b4`). This happens when the file gets shorter
after the download starts. Where that error goes is not known, because the
decompile does not show the catch handlers. `FUN_08052554` calls
`FUN_080512b4` in a try block with its handler at 0x0805264b. `FUN_0805234c`
calls it with no handler of its own, so there the error probably goes up to
the code that runs the connection. Thus we don't know if the server closes the
transfer connection, sends
[1 Status](../../../docs/protocol/messages/status.md#m1) with 0x30074, or
tells the parent connection.

Our server stops the download and closes the transfer connection with no error
(`crates/kdx-server/src/transfer.rs`). It can't send a message there, because
the codec refuses a message while the data stream is open.

To do:

- Find what Server 1.620 does after the error. Read the handlers at 0x0805264b
  and in the callers of `FUN_0805234c` with a disassembler, or capture a
  download from Server 1.620 whose file gets shorter. A capture needs the
  operator, so hand it off as `.scratch/message-formats/spec.md` says.
- Decide if our server must do the same. If the original sends an error that
  the client sees, let the codec end the data stream early, and send it.
  Else log the difference in `docs/divergences.md`.
- Put what the original does in
  [412 Download File](../../../docs/protocol/messages/files.md#m412).

Done when a `kdx-server` test makes a file shorter during a slow download and
checks what `kdx-client` gets, and the docs give what Server 1.620 does, with
its evidence.
