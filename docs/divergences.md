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
Replies to the client's own requests do not count.

### Closing a connection whose client does not read

When Server 1.620 closes a connection that still has data to send, it waits
until the client has read it all, with no time limit.
<!-- [S `FUN_0804c42c`, `FUN_08097cd8`] -->
Thus a client that does not read stays in the user list.
<!-- [I] -->

kdx-server waits for 5 seconds, and then closes the connection and drops what
is left. This holds for a client that the server disconnects, and for a
shutdown. A transfer ends at once with its user, as in the original.
<!-- [S `FUN_0804a930`] -->

### Transfer progress

Server 1.620 counts a download's bytes as moved when it adds them to the
connection's send queue. While data waits there, the records of
[143 Connection Monitor Info](protocol/messages/monitoring.md#m143) and
[153 User Info](protocol/messages/administration.md#m153) take it off
`bytes_done`, and after the request ends they show it as `request_type` 0x90
and `flags` 4.
<!-- [S `FUN_0804b9b0`, `FUN_0804c8a8`] -->
kdx-server has no send queue of its own for file data: it counts each chunk
when the socket takes it. So its records never take bytes off `bytes_done`,
and never show 0x90 or `flags` 4.

Server 1.620 copies the path of
[412 Download File](protocol/messages/files.md#m412) into these records as the
client sent it.
<!-- [S `FUN_08050984`] -->
kdx-server encodes the path again, so the `ignored` field before each name is
always 0.

### News archive

When a newsgroup grows past its archive size, Server 1.620 writes the oldest
messages to a file under News Archives. kdx-server gives them to the
`NewsProvider`, and the default provider drops them.

### Record files that can't be read

Server 1.620 reads its accounts and news files when it starts. If one of them
is too short or has the wrong header, the server goes on without what
the file held, and the next change writes over the file.
<!-- [S `FUN_08053de8`, `FUN_0805e324`, `FUN_0805e790`] -->
kdx-server does not start if a provider can't read its records, and
kdx-daemon treats such a file as one it can't read, so nothing is lost.

### File list order

Server 1.620 sends the items of a folder in the order the file system gives
them. kdx-server sorts them by name, so every platform gives the same order.

### Symbolic links

Server 1.620 for Linux follows a symbolic link to its target, wherever the
target is. <!-- [S `FUN_08095e98`] --> kdx-server keeps each user inside their
base folder: it refuses a path that a link takes out of the base folder, and
it shows a link whose target is outside the base folder as an unattached alias.

### Speed limit budgets

Server 1.620 refills the budgets of all limited downloads at once, on one
timer that runs every 4000 ms while any of them runs. A download that starts
while the timer runs gets no budget until the next tick.
<!-- [S `FUN_08050984`, `FUN_08052554`] -->
kdx-server gives each limited download its own timer, which starts with the
download and its first budget. The rate stays the same, but a short download
does not wait for a tick that another download set.

Server 1.620 also works out new limits on that timer, so a change of a class,
an account, or the settings does not reach the running downloads while none of
them has a limit. <!-- [S `FUN_08052554`] --> kdx-server works out the limits
at once.

### Two uploads of one file

Server 1.620 lets two uploads of the same name into a folder write to one
partial file at the same time. <!-- [S `FUN_08051750`] --> The file can then
hold a mix of the two. <!-- [I] --> kdx-server refuses the second [415 Upload
File](protocol/messages/files.md#m415) with 0x30073, name already exists, until
the first upload ends. After an upload that did not finish, the next one resumes
it.

### Protocol errors in a transfer

When a client breaks the protocol on a transfer connection, for example with
an upload fork of the wrong length, Server 1.620 fails the request with
0x40074. <!-- [S `FUN_08051dec`] --> It probably goes on reading the
connection, as it does after an error in any other request. <!-- [I] -->
kdx-server sends the same error and then closes the connection, because after
such a fault it can't tell where the client's next message starts.

### Ports

Server 1.620 listens on its server port, and also on the alternate port and the
file transfer port if the settings give them. A change of a port in the
settings takes effect at once. <!-- [S `FUN_080531f0`, `FUN_0805f34c`] -->
kdx-daemon keeps the alternate port in the settings, but nothing listens on it.
It opens the other two ports when it starts, so a new port takes effect at the
next start.

### Processes

Server 1.620 stops a process of its host when a client asks with
[804 Exit/Terminate Process](protocol/messages/processes.md#m804).
<!-- [S `FUN_0805b8f4`, `FUN_08090c6c`] -->
kdx-server never stops a process of its host, since that would let a remote
user act on the host. It checks the privilege and the payload as Server 1.620
does, so a malformed request gets the same error. A request that passes the
checks gets 0x10005, the error the original gives on Linux for bit 2. The
original stops the process for bit 0 or bit 1.
