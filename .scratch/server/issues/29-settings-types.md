# Choose one design for the two settings types

Status: needs-triage
Type: grilling

`kdx-proto` has two types for a settings blob. The server's is
[`ServerSettings`](../../../docs/protocol/messages/administration.md#sServerSettings),
for these messages and the server's settings file:

- [171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171)
- [172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)

The tracker's is
[`TrackerSettings`](../../../docs/protocol/messages/tracker.md#sTrackerSettings),
for these messages and the tracker's settings file:

- [711 TrackerServ Settings Info](../../../docs/protocol/messages/tracker.md#m711)
- [712 Set TrackerServ Settings](../../../docs/protocol/messages/tracker.md#m712)

The two blobs have the same shape: the protocol, a sub-protocol, a version, a
table of section offsets and lengths, one byte for each section that says if a
reader takes it, and then the sections. The types were written at different
times, and a caller must learn each one on its own:

| | `ServerSettings` | `TrackerSettings` |
| --- | --- | --- |
| Sections | typed fields: `main`, `trackers`, `greeting` | raw bytes in `sections`, with `general()`, `groups()`, `greeting()`, and `admin()` to read them |
| A section that does not decode | `decode` fails | only that section's accessor fails |
| A section past the end of the blob | `decode` fails | `decode` fails |
| The byte for each section | `section_versions`; the caller checks it | `present`; the accessors check it |
| Setting a section | set the field, and the byte apart | `set_section(index, bytes)`, which also sets the byte |
| Section order and gaps | kept in a public `SettingsLayout` | not kept; `encode` uses the programs' order |
| `encode` | can fail | can't fail |

Both name the sections with bare `usize` constants. `SettingsLayout`,
`placeholders`, `other`, and `trailing` of `ServerSettings` are public. Only
tests and `kdx-dissect` use them, except the tracker count in `SettingsLayout`,
which `kdx-server` reads. The tracker's section 1 has no accessor, so
`kdx-tracker` parses its entries on its own, although they have the layout of
the server's
[`TrackerEntry`](../../../docs/protocol/messages/administration.md#sTrackerEntry).

To decide:

- Do both types hold typed sections, or raw sections with typed accessors? Raw
  sections let a reader take each section on its own, as both originals do
  (`FUN_08060268` in the server, `FUN_0804d63c` in the tracker), which
  [Take each section of 172 Set Server Settings on its
  own](17-settings-sections.md) needs. Typed sections are easier to build.
- Is there one container type for the header, the table, and the bytes, that
  both settings types use? The table has 11 entries in the server's blob and 12
  in the tracker's, and the header is 0x70 or 0x78 bytes.
- Does an enum for each blob replace the `usize` section indexes? Today a wrong
  index gives no section, and setting one does nothing.
- How much of `SettingsLayout` stays public? A decoded blob must still encode
  to the same bytes.

The change breaks the API of `kdx-proto`, so it is best made before a release
that others build on. Do it before or with [Take each section of 172 Set Server
Settings on its own](17-settings-sections.md), which changes the same code.

Done when the decision is here, both types follow it, and these still hold:

- The captured blobs of all four messages encode back byte for byte.
- `kdx-server`, `kdx-daemon`, and `kdx-tracker` read the settings files that
  they wrote before the change.
- `kdx-dissect` prints the same fields.
