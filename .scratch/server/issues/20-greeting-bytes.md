# Keep the 4 bytes before the greeting text

Status: ready-for-agent
Type: task

The greeting section of the settings blob has the layout of
[107 Server Greeting](../../../docs/protocol/messages/session.md#m107): 4
bytes, and then the text. Server 1.620 keeps the section as the last
[172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
sent it, and sends it back as it is, 4 bytes and all, in
[107 Server Greeting](../../../docs/protocol/messages/session.md#m107) and
[171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171).
Its two built-in texts, `(No greeting.)` and `(Greeting disabled.)`,
have 0 there (`FUN_0804b738`).

Our server keeps only the text, in `ServerConfig::greeting`
(`crates/kdx-server/src/config.rs`), and sends 0 in the 4 bytes. Client 1.620
beta 5 always sends 0 there, so only another client can see the difference.

To do:

- Keep the 4 bytes with the greeting text in `ServerConfig`, and keep them
  through the `SettingsProvider` and the settings that `kdx-daemon` writes.
- Send them in
  [107 Server Greeting](../../../docs/protocol/messages/session.md#m107) and
  [171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171).
  Keep 0 in the two built-in texts.

Done when a `kdx-server` test sends a
[172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
with a greeting whose first 4 bytes are not 0, and then gets the same 4 bytes
back in both of these:

- [107 Server Greeting](../../../docs/protocol/messages/session.md#m107), in
  reply to [112 (unnamed)](../../../docs/protocol/messages/session.md#m112).
- [171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171),
  in reply to
  [170 Get Server Settings](../../../docs/protocol/messages/administration.md#m170).
