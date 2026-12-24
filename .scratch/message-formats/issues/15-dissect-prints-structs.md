# kdx-dissect prints each payload as its struct

Status: done
Type: task
Blocked by: 01, 02, 03, 04, 05, 06, 07, 08, 09, 10, 11, 12, 13, 14

Today `kdx-dissect` prints a one-line summary for some types, which drops
fields and reorders them, then always hexdumps the payload up to 0x400
bytes (`crates/kdx-dissect/src/main.rs`, `summary` and the loop that calls
it).

Print every field of the decoded struct instead, one per line, in wire
order, under the names the docs give:

```
  [32] S->C txid 2fd80c58 105 Server Info len 86
      session key          e277f120…
      file transfer port   0
      user id              1
      version              1600
      …
```

- Byte strings quoted, keys and blobs as hex, lists as indented records.
- Hexdump only when the payload doesn't fit: no codec for the type, a
  decode error, or a re-encode that doesn't give the payload back (the test
  from issue 01). Then print the fields that did decode, and the dump.
- Keep the problem lines (`!`, `stopped:`, `DOES NOT match`) as they are,
  so `crates/kdx-dissect/tests/captures.rs` still works.
- The same for tracker messages and UDP registrations.

Done when every captured payload prints without a hexdump, or with one that
an issue here explains.

## Comments

2026-12-24: Done. `kdx-dissect` prints each field of a decoded payload or
UDP registration on its own line, in wire order, under the names in
`docs/protocol/`. The `fields!` macro in `crates/kdx-dissect/src/fields.rs`
lists each struct's fields, and one table in
`crates/kdx-dissect/src/payload.rs` prints them and re-encodes the payload.
A payload gets a hex dump only after a `!` or `~` line that gives the
reason, so `--audit` is gone. The hello and the proof print one field
for each line too. A test in `crates/kdx-dissect/src/doc_tables.rs` checks
each `fields!` list against its struct table in `docs/protocol/`. Over
every capture with the passwords in
`crates/kdx-dissect/tests/captures.rs`, only one dump is left: the
[400 Get File List](../../../docs/protocol/messages/files.md#m400) with a bad
path in `probe`, which that capture sends on purpose. Some limits:

- Length fields and constants that `kdx-proto` does not store are not
  printed.
- A blob of more than 64 bytes, such as an icon or file data, shows only
  its size and its first 32 bytes.
