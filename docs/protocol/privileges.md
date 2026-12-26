# Access privileges

For hex and field notation, see [Conventions](README.md#conventions).

This page lists the privilege bits of account classes and accounts.

A set of privileges is a 128-bit big-endian number. Bit n has the mask
`1 << 127 >> n`, so bit 0 is the high bit of the first byte, and bit n is in
byte n/8 with the mask `0x80 >> (n % 8)`. The server stores a user's privileges
at user +0x44 to +0x53. It tests one privilege as a single byte, and combines
sets with AND, OR, and NOT over all 16 bytes. <!-- [S `FUN_080551b0`] --> Bits
83 to 127 have no known use.

Struct `Privileges` (16 bytes):<a id="sPrivileges"></a>

| Off | Size | Type | Field | Notes |
|---|---|---|---|---|
| 0x00 | 16 | `u128` | `bits` | A bit set. The table below names the bits. |

The table gives the bits that server handlers test, found by a scan of all
handlers for tests of user +0x44 to +0x4e. <!-- [S] --> The server tests the
privileges of [105 Server Info](messages/session.md#m105), [107 Server
Greeting](messages/session.md#m107), and [213 Must Join
Chat](messages/chat.md#m213) in the step after login. <!-- [S `FUN_0804b114`]
-->

| Bit | Privilege | Tested in |
|---:|---|---|
| 0 | Override | [150 Disconnect User](messages/administration.md#m150) (target with bit 42)<br>[202 Join Chat](messages/chat.md#m202)<br>[207 Send Chat Text](messages/chat.md#m207)<br>[209 Set Chat Topic](messages/chat.md#m209)<br>[400 Get File List](messages/files.md#m400)<br>[508 Delete Account](messages/accounts.md#m508)<br>[511 Set Account](messages/accounts.md#m511)<br>[607 Get News Messages](messages/news.md#m607)<br>[609 Get News Message](messages/news.md#m609)<br>[611 Post News Message](messages/news.md#m611)<br>[612 Delete News Message](messages/news.md#m612) |
| 3 | Color Overrides Class | the account lookup at login <!-- [S `FUN_08054900`] --> |
| 4 | Can Login | set in all lab classes |
| 10 | Download | [412 Download File](messages/files.md#m412) |
| 11 | Upload | [402 Create Folder](messages/files.md#m402)<br>[415 Upload File](messages/files.md#m415) |
| 13 | Empty Trash | [421 Empty Trash](messages/files.md#m421) |
| 15 | Create Aliases | [403 Create Alias](messages/files.md#m403) |
| 16 | Move | [407 Move File/Folder](messages/files.md#m407) |
| 17 | Rename | [409 Get File/Folder Info](messages/files.md#m409)<br>[411 Set File/Folder Info](messages/files.md#m411) |
| 18 | Delete | [405 Move To Trash](messages/files.md#m405) |
| 20 | Set File/Folder Attributes | [409 Get File/Folder Info](messages/files.md#m409)<br>[411 Set File/Folder Info](messages/files.md#m411) |
| 22 | See All Volumes | [400 Get File List](messages/files.md#m400)<br>[423 Set Volume Info](messages/files.md#m423) |
| 23 | Has Custom Base Folder | |
| 24 | See All Bases | |
| 25 | Allow Simultaneous Downloads | [412 Download File](messages/files.md#m412) (large files) |
| 26 | Ignore Speed Limits | [412 Download File](messages/files.md#m412) <!-- [S `FUN_08052440`] --> |
| 27 | View Folder Access | [505 Get Account Class List](messages/accounts.md#m505)<br>[1103 Get Folder Access](messages/folder-access.md#m1103)<br>[1106 Get Folder Access List](messages/folder-access.md#m1106) |
| 28 | Modify Folder Access | [402 Create Folder](messages/files.md#m402)<br>[403 Create Alias](messages/files.md#m403)<br>[411 Set File/Folder Info](messages/files.md#m411)<br>[1100 Create Folder Access](messages/folder-access.md#m1100)<br>[1101 Delete Folder Access](messages/folder-access.md#m1101)<br>[1105 Set Folder Access](messages/folder-access.md#m1105) |
| 30 | Join Chat | [202 Join Chat](messages/chat.md#m202)<br>[213 Must Join Chat](messages/chat.md#m213)<br>[214 Get Chat List](messages/chat.md#m214) |
| 31 | Send Chat | [207 Send Chat Text](messages/chat.md#m207) |
| 32 | Send Messages | [300 Send Private Message](messages/private-messages.md#m300) |
| 33 | Broadcast | [154 Send Broadcast Message](messages/administration.md#m154) |
| 34 | Create Private Chat | [200 Create Private Chat](messages/chat.md#m200) |
| 35 | Set Chat Topic | [209 Set Chat Topic](messages/chat.md#m209) |
| 36 | Join Chat On Connect | [213 Must Join Chat](messages/chat.md#m213) |
| 37 | Create/Modify Chats | [201 Delete Chat](messages/chat.md#m201)<br>[217 Create Chat](messages/chat.md#m217)<br>[218 Get Chat](messages/chat.md#m218)<br>[220 Set Chat](messages/chat.md#m220)<br>[505 Get Account Class List](messages/accounts.md#m505) |
| 40 | Get User Info | [140 Open Connection Monitor](messages/monitoring.md#m140)<br>[142 Get Connection Monitor Info](messages/monitoring.md#m142)<br>[152 Get User Info](messages/administration.md#m152) |
| 41 | Disconnect Users | [150 Disconnect User](messages/administration.md#m150) |
| 42 | Cannot Be Disconnected | [150 Disconnect User](messages/administration.md#m150) (target) |
| 43 | Ban Users | [150 Disconnect User](messages/administration.md#m150) |
| 50 | View Accounts | [502 Get Account Class](messages/accounts.md#m502)<br>[505 Get Account Class List](messages/accounts.md#m505)<br>[509 Get Account](messages/accounts.md#m509)<br>[512 Get Account List](messages/accounts.md#m512) |
| 51 | Create Accounts | [507 Create Account](messages/accounts.md#m507) |
| 52 | Modify Accounts | [504 Set Account Class](messages/accounts.md#m504)<br>[508 Delete Account](messages/accounts.md#m508)<br>[511 Set Account](messages/accounts.md#m511) |
| 53 | Change Own Password | [550 Change Own Password](messages/accounts.md#m550) |
| 54 | Protected Account | [508 Delete Account](messages/accounts.md#m508)<br>[511 Set Account](messages/accounts.md#m511) (target) |
| 60 | Use Any Name | [100 Set Identity](messages/session.md#m100) |
| 61 | Modify Server Settings | [113 Get Extra Server Info](messages/session.md#m113)<br>[170 Get Server Settings](messages/administration.md#m170)<br>[172 Set Server Settings](messages/administration.md#m172)<br>[450 Generate Catalog](messages/files.md#m450)<br>[105 Server Info](messages/session.md#m105) |
| 62 | Don't Show Greeting | [107 Server Greeting](messages/session.md#m107) |
| 63 | View Server History | [180 Server History Join](messages/administration.md#m180) |
| 64 | Shutdown Server | [174 Shutdown Server](messages/administration.md#m174)<br>[175 Upgrade Server Software](messages/administration.md#m175) |
| 65 | Disable Encryption | [412 Download File](messages/files.md#m412)<br>[415 Upload File](messages/files.md#m415) (plain mode) |
| 66 | View Display | [900 Open View Display](messages/view-display.md#m900) |
| 67 | Control Display | [902 View Display Params](messages/view-display.md#m902)<br>[904 View Display Mouse](messages/view-display.md#m904)<br>[905 View Display Keyboard](messages/view-display.md#m905) |
| 70 | View News | [605 Get Newsgroup List](messages/news.md#m605)<br>[607 Get News Messages](messages/news.md#m607)<br>[609 Get News Message](messages/news.md#m609) |
| 71 | Post News | [607 Get News Messages](messages/news.md#m607)<br>[611 Post News Message](messages/news.md#m611) |
| 72 | Delete News Messages | [607 Get News Messages](messages/news.md#m607)<br>[612 Delete News Message](messages/news.md#m612) |
| 73 | Create/Modify Newsgroups | [505 Get Account Class List](messages/accounts.md#m505)<br>[600 Create Newsgroup](messages/news.md#m600)<br>[601 Delete Newsgroup](messages/news.md#m601)<br>[602 Get Newsgroup](messages/news.md#m602)<br>[604 Set Newsgroup](messages/news.md#m604) |
| 74 | See Logins In News | [609 Get News Message](messages/news.md#m609) |
| 80 | View Processes | [800 Open Process Monitor](messages/processes.md#m800)<br>[802 Get Process List](messages/processes.md#m802) |
| 81 | Terminate Processes | [804 Exit/Terminate Process](messages/processes.md#m804) |
| 82 | Launch Programs | [175 Upgrade Server Software](messages/administration.md#m175)<br>[420 Launch File](messages/files.md#m420) |

Override (bit 0) overrides the class lists of chats, and the limits on news
and accounts. It is not in the client's list.

All classes have bits 2 and 4 set (0x44&0x20 and 0x44&0x08). Bit 4 is Can Login,
and bit 2 has no name in the client's table. <!-- [S] --> Bit 2 is unused in
Server 1.620: no handler tests it, and when Override sets the other bits at
login, it clears bit 2. <!-- [S `FUN_08054900`] --> The default classes set it.
<!-- [S `FUN_08054394`] -->

These bits below 83 have no label in the client's table: 1, 2, 5 to 9, 12, 14,
19, 21, 29, 38, 39, 44 to 49, 55 to 59, 68, 69, and 75 to 79. No handler of
Server 1.620 tests any of them. <!-- [S] scan of byte tests of user +0x44 to
+0x53 --> The client's account editor has no box for them, and sends their
values back as it got them. <!-- [S client `FUN_0805b518`, `FUN_0805b6ac`] -->
So they are unused in the Linux builds. Override (0) is the only bit that the
server tests and the client does not label.

If the administrator answers no to guest access in the server's first-run
setup, the server clears Can Login on the `guest` account and sets it in that
account's mask. <!-- [S `FUN_08054394`] --> The client never adds the 0x17-byte info trailer that sets
user flag bit 1 (see [User record](encodings.md#user-record)), so the program
that sends it is not Client 1.620 beta 5. <!-- [S client `FUN_0804d654`] -->

## At login

<!-- [S `FUN_08054900`] -->

At login, the server works out the user's privileges from the account and its
class:

1. If the class exists and its record is at least 0x38 bytes, the user gets the
   class's bits outside the account's mask, and the account's bits inside it:
   `(class & ~mask) | (account & mask)`. The class also gives the flood
   protection value. With no class, the user gets the account's own bits, and
   the flood protection value is 0x28.
2. If the result has Override (bit 0), the user gets every bit, except that bit
   2 is cleared. Seven bits keep the value from step 1: Color Overrides Class
   (3), See All Volumes (22), Has Custom Base Folder (23), See All Bases (24),
   Ignore Speed Limits (26), Join Chat On Connect (36), and Don't Show Greeting
   (62).
3. The account must have Can Login (bit 4) in the result, or the login fails.

The account color in the user list is the class's color, or the account's own
color if the result has Color Overrides Class. With no class, it is 0.

## The client's editor

The client's account editor lists 50 privileges in this order, from the
resources of KDXClient.exe: <!-- [S] -->

1. Download, Upload, Create Aliases, Move, Rename, Delete, Empty Trash, Set
   Attributes, Has Custom Base Folder, See All Bases, See All Volumes, Allow
   Simultaneous Downloads, Ignore Speed Limits
2. View Folder Access, Modify Folder Access
3. Create/Modify Chats, Join Chat, Send Chat, Create Private Chat, Set Chat
   Topic, Join Chat On Connect
4. Send Messages, Broadcast, Get User Info, Disconnect Users, Cannot Be
   Disconnected, Ban Users
5. View Accounts, Create Accounts, Modify Accounts, Change Own Password,
   Protected Account
6. View News, Post News, Delete News Messages, Create/Modify Newsgroups, See
   Logins In News
7. View Processes, Terminate Processes, Launch Programs, View Display, Control
   Display
8. Can Login, Color Overrides Class, Use Any Name, Modify Server Settings, Don't
   Show Greeting, View Server History, Shutdown Server, Disable Encryption

The client's account editor has a table that pairs each label with its bit
number. <!-- [S] at 0x0812c760, file offset 0xe4760 --> The names in the table
above come from it. The other bits have no label.
