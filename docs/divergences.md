# Divergences

This log lists each place where our programs behave differently from the
originals on purpose. The protocol docs describe the originals. A
behavior that is missing because the work is not done yet goes in the issue
tracker, not here.

## Server

### Send queue cap

Server 1.620 queues data for a connection with no limit on its size. Adding
to the queue fails only when memory runs out.
<!-- [S `FUN_08098104`] -->
The server can read the size of the queue.
<!-- [S `FUN_080984e0`] -->
Only View Display acts on it: it drops a viewer whose queue holds more than
0x800000 bytes.
<!-- [S `FUN_0805bb54`] -->
So a client that stops reading makes the original's memory grow until the
connection closes.
<!-- [I] -->

kdx-server caps the notifications queued for each connection at 0x800000
bytes of payload, the View Display limit. A notification that would go over
the cap ends the connection at once, without waiting for what is queued.
Replies to the client's own requests are not queued, so they do not count.

### News archive

When a newsgroup grows past its archive size, Server 1.620 writes the oldest
messages to a file under News Archives. kdx-server gives them to the
`NewsProvider`, and the default provider drops them.

### File list order

Server 1.620 sends the items of a folder in the order the file system gives
them. kdx-server sorts them by name, so every platform gives the same order.

### Symbolic links

Server 1.620 for Linux follows a symbolic link to its target, wherever the
target is. <!-- [S `FUN_08095e98`] --> kdx-server keeps each user inside their
base folder: it refuses a path that a link takes out of the base folder, and
it shows a link whose target is outside the base folder as an unattached alias.
