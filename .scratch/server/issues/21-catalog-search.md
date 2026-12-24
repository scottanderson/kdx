# Serve the catalog and file search

Status: ready-for-agent
Type: task
Blocked by: 05

Serve these as Server 1.620 does:

- [450 Generate Catalog](../../../docs/protocol/messages/files.md#m450)
- [451 Generate Catalog (S)](../../../docs/protocol/messages/files.md#m451)
- [452 File Search](../../../docs/protocol/messages/files.md#m452)
- [453 File Search (R)](../../../docs/protocol/messages/files.md#m453)

What the Linux binary shows, beyond what the docs say:

- A catalog runs in the background while the server goes on serving. When it
  is done, the server writes it to `Catalog.dat` in its data folder, and only
  then replaces the catalog that searches use (`FUN_0805a878`). The server
  reads that file when it starts (`FUN_0805a678`), so a search works after a
  restart.
- The catalog holds every base folder. A search looks only in the base folder
  of the user who asks, or in all of them with See All Bases (24)
  (`FUN_0805aaec`).
- The query is split at spaces. An item matches if its name holds every word,
  in any case (`FUN_08068548`).
- A reply has at most 100 entries. The server stops at that many matches,
  and then takes out the items that folder access hides (`FUN_0805abc0`).

To do:

- Build the catalog from `FileStore` in a task of its own. Decide how a
  provider keeps it, so that `kdx-daemon` can keep it on disk and an in-memory
  server need not.
- Keep the rule of `docs/divergences.md` for symbolic links: a link must not
  bring items from outside the base folder into the catalog.
- Put the facts above in the docs, with their evidence.

Done when `kdx-server` tests start a catalog, see its progress and its end,
cancel one, get 0x30075 for a second start, and search with one word, with two
words, with no match, and with an item that folder access hides.
