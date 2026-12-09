# Scenario: linux-accounts-news

- Date: 2026-10-09T20:04Z to 20:08Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Client: Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`
- Server state: the server from linux-first-connect, with admin /
  `lab-only-pw!1` and guest access on
- Decode: `kdx-dissect captures/linux-accounts-news.pcapng --password
  'lab-only-pw!1'`

## Steps

The operator followed a script; the steps below are what the capture shows.

1. Connected as admin (port 51382) and opened the account classes.
2. Edited the Guest class twice with 504 Set Account Class: bit 11 (Upload)
   went off (`28300003…` to `28200003…`) and back on.
3. Created the account `gui-test` ("GUI Test", class User), changed it, and
   deleted it.
4. Created the newsgroup "test newsgroup" with a 420 KiB limit, changed it
   to "Lab Group" with a 50 KiB limit, and deleted it.
5. Connected as guest with no login (port 36078) and read General News.

## Observations

- 504 Set Account Class replies with 1 Status success 0x1f8. This is the
  first capture of 504, and of 600, 601, and 604.
- Guest's 608 News Messages permissions are 0x4, as with the CLI.
- Every message decoded with the existing codecs.

## Inventory

```
4  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  hello
6  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  hello
8  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  proof
9  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  proof
10  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  100 Set Identity
11  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  101 User List
12  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  105 Server Info
14  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  505 Get Account Class List
15  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  506 Account Class List (reply)
17  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  502 Get Account Class
18  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  503 Account Class Info (reply)
20  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  504 Set Account Class
21  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  505 Get Account Class List
23  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  1 Status (reply)
25  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  506 Account Class List (reply)
27  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  502 Get Account Class
28  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  503 Account Class Info (reply)
30  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  504 Set Account Class
31  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  505 Get Account Class List
33  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  1 Status (reply)
35  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  506 Account Class List (reply)
37  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  512 Get Account List
38  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  513 Account List (reply)
40  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  507 Create Account
41  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  1 Status (reply)
43  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  512 Get Account List
44  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  513 Account List (reply)
46  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  509 Get Account
47  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  510 Account Info (reply)
49  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  511 Set Account
50  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  1 Status (reply)
52  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  508 Delete Account
53  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  515 Account Deleted
55  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  605 Get Newsgroup List
56  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  606 Newsgroup List (reply)
58  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  600 Create Newsgroup
59  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  605 Get Newsgroup List
61  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  1 Status (reply)
63  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  606 Newsgroup List (reply)
65  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  607 Get News Messages
66  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  608 News Messages (reply)
68  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  602 Get Newsgroup
69  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  603 Newsgroup Info (reply)
71  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  604 Set Newsgroup
72  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  605 Get Newsgroup List
74  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  1 Status (reply)
76  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  606 Newsgroup List (reply)
78  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  607 Get News Messages
79  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  608 News Messages (reply)
81  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  601 Delete Newsgroup
82  C->S  127.0.0.1:51382 -> 127.0.0.1:10700  605 Get Newsgroup List
84  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  1 Status (reply)
86  S->C  127.0.0.1:51382 -> 127.0.0.1:10700  606 Newsgroup List (reply)
94  C->S  127.0.0.1:36078 -> 127.0.0.1:10700  hello
96  S->C  127.0.0.1:36078 -> 127.0.0.1:10700  hello
98  C->S  127.0.0.1:36078 -> 127.0.0.1:10700  proof
99  S->C  127.0.0.1:36078 -> 127.0.0.1:10700  proof
100  C->S  127.0.0.1:36078 -> 127.0.0.1:10700  100 Set Identity
101  S->C  127.0.0.1:36078 -> 127.0.0.1:10700  101 User List
102  S->C  127.0.0.1:36078 -> 127.0.0.1:10700  105 Server Info
104  C->S  127.0.0.1:36078 -> 127.0.0.1:10700  605 Get Newsgroup List
105  S->C  127.0.0.1:36078 -> 127.0.0.1:10700  606 Newsgroup List (reply)
107  C->S  127.0.0.1:36078 -> 127.0.0.1:10700  607 Get News Messages
108  S->C  127.0.0.1:36078 -> 127.0.0.1:10700  608 News Messages (reply)
```
