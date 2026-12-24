# Transfer connections

This page describes how a download or an upload runs on its own connection. For
hex and field notation, see [Conventions](README.md#conventions). That
connection carries [412 Download File](messages/files.md#m412) through [418
Upload File (C)](messages/files.md#m418), and [900 Open View
Display](messages/view-display.md#m900). The server sends [419 Notify Speed
Limit](messages/files.md#m419) on the main connection.

## Connecting

Files move on a second connection to the same port. This connection attaches to
a user who is already logged in. <!-- [S `FUN_0805270c`, `FUN_080528c8`,
`FUN_08052194`; O] seen with kdx-probe --attach --> If [105 Server
Info](messages/session.md#m105) names a file transfer port, the client connects
to that port instead. <!-- [S client `FUN_08052cc0`] -->

1. The client connects and does the normal handshake with a special login:
   - The login name is 5 bytes: `00`, then the u32 user ID from [105 Server
     Info](messages/session.md#m105) offset 0x24.
   - The account key is `session_key`, the 32 bytes at [105 Server
     Info](messages/session.md#m105) offset 0x00, not a password hash. Its
     first half is the first half of the parent's account key, and its second
     half is random for each login.
     <!-- [S `FUN_0805270c`, `FUN_08054900`; O `captures/probe.pcapng` frames 257, 337, 372] -->
2. The server accepts the login only if that user has sent [100 Set
   Identity](messages/session.md#m100), connects from the same IP address, and
   is not itself an attached connection. <!-- [S `FUN_0805270c`] --> The attached
   connection gets its own user ID, but it has the privileges and base folder of
   its parent. The server log calls it a transfer, and logs `Transfer
   Disconnect` when it closes. <!-- [O] -->
3. On this connection, the server handles only these messages, and ignores all
   others, including [108 Ping](messages/session.md#m108): <!-- [S; O] -->
   - [400 Get File List](messages/files.md#m400)
   - [402 Create Folder](messages/files.md#m402)
   - [412 Download File](messages/files.md#m412)
   - [415 Upload File](messages/files.md#m415)
   - [900 Open View Display](messages/view-display.md#m900), [904 View Display
     Mouse](messages/view-display.md#m904), and [905 View Display
     Keyboard](messages/view-display.md#m905), for view display
4. A connection runs one transfer at a time. If a second [412 Download
   File](messages/files.md#m412) or [415 Upload File](messages/files.md#m415)
   arrives during a transfer, the server replies [1
   Status](messages/status.md#m1) 0x10003. When the transfer ends, the
   connection accepts requests again. <!-- [S] -->
5. Each request on the connection, except [108
   Ping](messages/session.md#m108), counts as activity of the parent for its
   idle time. <!-- [S `FUN_08052194`] --> The history records of the
   connection's requests name the parent, with the parent's address
   (`captures/linux-server-settings.pcapng` frame 108). <!-- [O] -->

## Download

The client sends [412 Download File](messages/files.md#m412). The server replies
[413 Download File (R)](messages/files.md#m413), then sends one [414 Download
File (D)](messages/files.md#m414) for each fork. Then it writes a [188 Finished
File Download](messages/administration.md#m188) history record.

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 412 Download File
    S->>C: 413 Download File (R)
    S-->>C: 414 Download File (D), data fork
    S-->>C: 414 Download File (D), resource fork
    Note over S: 188 history record
```

## Upload

The client sends [415 Upload File](messages/files.md#m415). The server replies
[416 Upload File (R)](messages/files.md#m416), and the client sends one [417
Upload File (D)](messages/files.md#m417) for each fork. Then the server writes a
[189 Finished File Upload](messages/administration.md#m189) history record and
sends [418 Upload File (C)](messages/files.md#m418).

```mermaid
%%{init: {"sequence": {"mirrorActors": false}}}%%
sequenceDiagram
    participant C as Client
    participant S as Server
    C->>S: 415 Upload File
    S->>C: 416 Upload File (R)
    C-->>S: 417 Upload File (D), data fork
    C-->>S: 417 Upload File (D), resource fork
    Note over S: 189 history record
    S-->>C: 418 Upload File (C)
```

## Speed limits
<!-- [S `FUN_08052440`, `FUN_08050984`, `FUN_080512b4`] -->

Each running download has a speed limit in bytes per second, or none. The server
works out the limit of a user's downloads like this:

1. A user with Ignore Speed Limits (26) has no limit.
2. Else the user's own limit is the class's `speed_limit` in KiB per second;
   see [503 Account Class Info](messages/accounts.md#m503).
3. If the total outgoing speed limit of the server settings is not 0, the server
   divides it by the number of downloads that run on the server, and rounds the
   share down to a multiple of 0x400, with a minimum of 0x400. The user gets the
   share if it is below the user's own limit, or if the user has no limit of
   their own.

The server works out the limit for the user when a download starts. If the limit
of one of the user's downloads changes, it sends [419 Notify Speed
Limit](messages/files.md#m419) with the new limit on the user's main
connection. A download starts with no limit, so a user with no limit gets no
[419 Notify Speed Limit](messages/files.md#m419).

The server works out the limits of all users again after a download starts or
ends while the total limit is not 0, and after a [504 Set Account
Class](messages/accounts.md#m504),
[511 Set Account](messages/accounts.md#m511), or
[172 Set Server Settings](messages/administration.md#m172). It does so at the
next tick of a timer of 4000 ms, which runs only while a limited download runs.
<!-- [S `FUN_08052554`, `FUN_080553c8`, `FUN_08055ff4`, `FUN_08060268`] -->

A limited download gets a budget of 4 seconds at its limit, rounded up to a
multiple of 0x1000 bytes, every 4000 ms. It sends data only within its budget,
in chunks that are multiples of 0x1000 bytes.

## Encryption

The data stream is encrypted, unless the client asks for plain mode. To ask, it
sets bit 0 of request offset 0x17. Plain mode needs [Disable Encryption
(65)](privileges.md). <!-- [S `FUN_08050984`, `FUN_08051750`] -->

Encrypted data has the same framing as a message: a header whose length gives
the byte count, then that many bytes in 16-byte Twofish blocks. Thus a client
can read the data with its normal receive path. <!-- [O] --> Nobody has tested
plain mode yet. The Linux client asks for it when an option of the connection is
set, which is probably the bookmark's Encrypt File Transfers check box, cleared.
<!-- [I] -->
