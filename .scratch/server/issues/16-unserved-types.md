# Refuse the types that the server does not serve

Status: done
Type: task
Blocked by: 01

The session handler ignored every type that it did not handle, with no reply.
Server 1.620 also ignores a type that it does not know, but it serves the
volume, catalog, search, and process types. A client that sends one of those to
kdx-server waited for a reply that never came.

Give each of these types the reply of a server that does not have the feature,
after the privilege and payload checks of Server 1.620:

- [423 Set Volume Info](../../../docs/protocol/messages/files.md#m423)
- [450 Generate Catalog](../../../docs/protocol/messages/files.md#m450)
- [452 File Search](../../../docs/protocol/messages/files.md#m452)
- [800 Open Process Monitor](../../../docs/protocol/messages/processes.md#m800)
- [801 Close Process Monitor](../../../docs/protocol/messages/processes.md#m801)
- [802 Get Process List](../../../docs/protocol/messages/processes.md#m802)
- [804 Exit/Terminate Process](../../../docs/protocol/messages/processes.md#m804)

Keep the other types unanswered, as the original does. Log the reply of
[804 Exit/Terminate Process](../../../docs/protocol/messages/processes.md#m804)
in `docs/divergences.md`, since the server will never stop a process of its
host. [Issue 15](15-later.md) says which of the other features to serve, and
lists their replies until then.

Done when a test against a server on loopback shows each reply, and shows that
an unknown type gets none.

## Comments

### 2026-12-24: done

`crates/kdx-server/src/handlers/unserved.rs` refuses the types, and
`crates/kdx-server/tests/unserved.rs` tests them. The protocol docs now give
the original's checks for each type, and `docs/protocol/README.md` cites the
dispatcher, `FUN_0804fdac`, for unknown types.
