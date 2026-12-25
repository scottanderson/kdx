# Take each section of 172 Set Server Settings on its own

Status: ready-for-agent
Type: task

Server 1.620 reads each section of a
[172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
blob on its own, at the offset and length that the section table gives. It
takes each section that fits in the blob, is marked as present, and is long
enough for its fields. It skips the others, so one bad section does not stop
the rest from changing (`FUN_08060268`).

Our server decodes the blob as a whole with `ServerSettings::decode`, in
`crates/kdx-server/src/handlers/admin.rs`. If one section is bad, the decode
fails and no setting changes.

To do:

- Let `kdx-proto` decode each section of a settings blob on its own, from the
  header and the section table. A bad section must not stop the others.
  `ServerSettings` must still encode the captures again byte for byte.
- Make the handler apply each section that decodes. A section that does not
  decode is one that the server does not take, so it follows the rules of
  [172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
  for those sections.

Done when:

- A `kdx-proto` test decodes a blob with one section that is too short, or
  that goes past the end of the blob, and still gets the other sections.
- A `kdx-server` test sends a
  [172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
  with a bad tracker section and a new server name, and then sees the new name
  in the reply to
  [170 Get Server Settings](../../../docs/protocol/messages/administration.md#m170).
