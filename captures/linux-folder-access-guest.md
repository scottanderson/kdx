# Scenario: linux-folder-access-guest

- Date: 2026-10-12T06:19Z to 06:21Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Client: Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`
- Server state: the server from linux-accounts-folder-access, with admin /
  `lab-only-pw!1` and folder access items `[Default]`, `DB`, `test`, and `UL`
- Decode: `kdx-dissect captures/linux-folder-access-guest.pcapng --password
  'lab-only-pw!1'`

## Steps

This checks which class rule a column of the Folder Access editor sets.

1. Connected as admin (port 54824, user 1).
2. Folder Access: created `lab-guest` and saved (1106/1107 at 17/19, 1100 at
   21, Status at 24, 1107 at 25).
3. Opened `lab-guest` (1103/1104 at 27/28), ticked Can See Folder for Guest
   only, and saved (1105 at 30, Status at 33).
4. Opened it again (1103/1104 at 37/38), unticked Guest, ticked Can See
   Folder for User only, and saved (1105 at 40, Status at 43).
5. Right-clicked `lab-guest`, Delete: 1101 at 47, 1102 at 48. Quit the
   client.

## Observations

- The Guest tick sets byte 0x14 to `80` (30); the User tick sets byte 0x10
  to `80` and clears 0x14 (40). With User as class 1 and Guest as class 2
  (506 at 18), the rule for a class is at 0x0c + 4 × class index.
- The 1104 at 38 returns the 1105 from step 3 byte for byte, with the
  current name length at 0xb1 and the name twice (204 bytes). The 1104 at
  28, after 1100, has no current name (196 bytes).

## Inventory

```
4  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  hello
6  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  hello
8  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  proof
9  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  proof
10  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  100 Set Identity
11  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  101 User List
12  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  105 Server Info
13  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  107 Server Greeting
14  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  106 Server Icon
16  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  505 Get Account Class List
17  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  1106 Get Folder Access List
18  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  506 Account Class List (reply)
19  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  1107 Folder Access List (reply)
21  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  1100 Create Folder Access
22  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  1106 Get Folder Access List
24  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  1 Status (reply)
25  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  1107 Folder Access List (reply)
27  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  1103 Get Folder Access
28  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  1104 Folder Access Info (reply)
30  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  1105 Set Folder Access
31  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  1106 Get Folder Access List
33  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  1 Status (reply)
35  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  1107 Folder Access List (reply)
37  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  1103 Get Folder Access
38  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  1104 Folder Access Info (reply)
40  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  1105 Set Folder Access
41  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  1106 Get Folder Access List
43  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  1 Status (reply)
45  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  1107 Folder Access List (reply)
47  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  1101 Delete Folder Access
48  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  1102 Folder Access Deleted
50  C->S  127.0.0.1:54824 -> 127.0.0.1:10700  1106 Get Folder Access List
51  S->C  127.0.0.1:54824 -> 127.0.0.1:10700  1107 Folder Access List (reply)
```
