# Transfers

Status: done
Type: task
Blocked by: 05

Serve these on attached connections, as `docs/protocol/transfers.md` says:
one transfer at a time, resume, both forks, encryption, and the speed limit.

- [412 Download File](../../../docs/protocol/messages/files.md#m412)
- [413 Download File (R)](../../../docs/protocol/messages/files.md#m413)
- [414 Download File (D)](../../../docs/protocol/messages/files.md#m414)
- [415 Upload File](../../../docs/protocol/messages/files.md#m415)
- [416 Upload File (R)](../../../docs/protocol/messages/files.md#m416)
- [417 Upload File (D)](../../../docs/protocol/messages/files.md#m417)
- [418 Upload File (C)](../../../docs/protocol/messages/files.md#m418)
- [419 Notify Speed Limit](../../../docs/protocol/messages/files.md#m419)

Done when `kdx-client` downloads and uploads a file through it in a test,
with resume and both forks.

## Comments

Done. A transfer connection serves
[400 Get File List](../../../docs/protocol/messages/files.md#m400),
[402 Create Folder](../../../docs/protocol/messages/files.md#m402), and one
download or upload at a time, for its parent user. Test `transfers` runs
`kdx-client` against it: downloads and uploads with resume, both forks, the
refusal of a second transfer, the access checks, the history records, and the
speed limits. The docs gained:

- The checks and errors of
  [412 Download File](../../../docs/protocol/messages/files.md#m412) and
  [415 Upload File](../../../docs/protocol/messages/files.md#m415), in order.
- How an upload's name is cleaned up, and the extension of each kind.
- The history records of a transfer, including those of one cut short.
- How the server works out speed limits and sends
  [419 Notify Speed Limit](../../../docs/protocol/messages/files.md#m419).

Where our server differs:

- It refuses a plain transfer with 0x10005 when the user has privilege bit 65,
  because the codec has no plain data stream. [Issue 22](22-plain-transfers.md)
  is to serve plain transfers.
- A request that comes during a download gets its answer after the download.
- If the client breaks the protocol during a transfer, such as with a fork of
  the wrong length, the server sends the error and closes the connection.
- Each limited download starts with a full budget of its own.
- `kdx-client` now resumes an upload at the partial file's size rounded down
  to 0x1000, as the server does.

A file that gets shorter during a download makes Server 1.620 fail with
0x30074 (`FUN_080512b4`). Our server ends the connection with no error, since
the codec can't send a message while the data stream is open.
[Issue 18](18-shorter-download.md) is to find what the original does next.

The server also reports each transfer connection in
[143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)
and [153 User Info](../../../docs/protocol/messages/administration.md#m153),
with the counts, rate, speed limit, request type, and path of Server 1.620.
The counts and the speed limit stay after a transfer ends, so a second
download at the same limit gets no new
[419 Notify Speed Limit](../../../docs/protocol/messages/files.md#m419), as
test `a_second_download_at_the_same_limit_gets_no_419` checks. Tests
`a_download_shows_in_143_and_153` and `an_upload_shows_in_143_and_153` check
the records during and after a transfer. `docs/divergences.md` says why they
never show a send queue.
