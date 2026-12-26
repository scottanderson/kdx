# Harden the parsers in kdx-table and kdx-tracker

Status: done

`kdx-table` reads zip archives to find the challenge table, and
`kdx-tracker` reads the upstream tracker and group sections of
[712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
itself. Prove that these parsers never panic on any input.

- Test the zip reader and the settings sections with truncated, mutated,
  constant, and random bytes.
- Fix each fault that the tests find.
- Turn on the lints of `kdx-proto` in the parsing modules.

## Comments

2026-12-25: Done. The zip reader moved to `crates/kdx-table/src/zip.rs`, and
the whole crate turns on the lints. The tests found no panic on 64-bit
targets, but central directory entries that share one compressed file could
each inflate 32 MiB, so a small archive could make the reader inflate
terabytes. The files of one archive now inflate to at most 32 MiB in total,
and the file that goes past it gives an error.
`crates/kdx-tracker/src/settings.rs` turns on the lints too; its tests found
no fault.
