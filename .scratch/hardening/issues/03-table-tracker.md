# Harden the parsers in kdx-table and kdx-tracker

Status: ready-for-agent

`kdx-table` reads zip archives to find the challenge table, and
`kdx-tracker` reads the upstream tracker and group sections of
[712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)
itself. Prove that these parsers never panic on any input.

- Test the zip reader and the settings sections with truncated, mutated,
  constant, and random bytes.
- Fix each fault that the tests find.
- Turn on the lints of `kdx-proto` in the parsing modules.
