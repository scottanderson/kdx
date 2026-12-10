# Scenario: linux-first-connect

- Date: 2026-10-09T19:30Z to 19:36Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Client: Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`, on its
  first run in the lab
- Server state: the server from the earlier captures, with admin /
  `lab-only-pw!1`, guest access on, `cli-big.bin` in the root folder, and only
  the Welcome message in General News
- Decode: `kdx-dissect captures/linux-first-connect.pcapng --password
  'lab-only-pw!1'`

## Steps

The operator explored freely; the steps are reconstructed from the capture
and confirmed by the operator.

1. Launched the client and accepted Haxial's license agreement. The client
   looked up `kdxserver.haxial.com` (frames 1–4, no DNS in the lab), printed
   `Invalid network address. (ID 4/103 @ N986)`, and was closed by the
   operator.
2. Relaunched the client and connected to 127.0.0.1 as admin with a wrong
   password (port 35552, frames 5–16).
3. Connected again as admin, nick `kdx-lab-linux` (port 48736), and opened a
   second connection in the same window as admin, nick `kdx-lab-linux2`
   (port 50104).
4. Both joined Public Chat; the first said "hi", the second "a".
5. Both listed the root folder, `Uploads [UL]`, and `Admin Dropbox [DB]`.
6. The second posted "test", read it, and deleted it; then posted "a", read
   it, posted the reply "Re: a", and read that.
7. The first listed newsgroups and messages, then opened the account class
   list (505) and the newsgroup's info (602).
8. Closed the client. No private messages were sent.

## Observations

- The hello carries sub-version 0x10 (frames 8, 20), as Client 1.600's does; the
  server answers 0x20.
- A wrong password gets a server proof with status 1 and the connection is
  closed (frames 13–14).
- kdx-dissect decoded every message with the codecs written for 1.600 and
  the CLI. Nothing new appeared.
- General News now holds messages 1, 6 ("a"), and 7 ("Re: a").

## Inventory

```
8  C->S  127.0.0.1:35552 -> 127.0.0.1:10700  hello
10  S->C  127.0.0.1:35552 -> 127.0.0.1:10700  hello
12  C->S  127.0.0.1:35552 -> 127.0.0.1:10700  proof
13  S->C  127.0.0.1:35552 -> 127.0.0.1:10700  proof
13  S->C  127.0.0.1:35552 -> 127.0.0.1:10700  stopped: no candidate key matches the client's proof; try --password
20  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  hello
22  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  hello
24  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  proof
25  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  proof
26  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  100 Set Identity
27  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  101 User List
28  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  105 Server Info
33  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  hello
35  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  hello
37  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  proof
38  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  proof
39  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  100 Set Identity
40  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  101 User List
41  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  105 Server Info
43  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  103 User Joined
45  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  214 Get Chat List
46  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  215 Chat List (reply)
48  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  214 Get Chat List
49  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  215 Chat List (reply)
51  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  202 Join Chat
52  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  203 Chat Window Info (reply)
54  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  207 Send Chat Text
55  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  208 Receive Chat Text
57  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  202 Join Chat
58  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  203 Chat Window Info (reply)
60  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  205 Chat User Joined
62  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  207 Send Chat Text
63  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  208 Receive Chat Text
65  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  208 Receive Chat Text
67  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  400 Get File List
68  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  401 File List (reply)
70  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  400 Get File List
71  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  401 File List (reply)
73  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  400 Get File List
74  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  401 File List (reply)
76  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  400 Get File List
77  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  401 File List (reply)
79  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  400 Get File List
80  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  401 File List (reply)
82  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  400 Get File List
83  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  401 File List (reply)
85  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  400 Get File List
86  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  401 File List (reply)
88  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  605 Get Newsgroup List
89  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  606 Newsgroup List (reply)
91  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  607 Get News Messages
92  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  608 News Messages (reply)
94  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  611 Post News Message
95  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  613 News Message Posted
97  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  613 News Message Posted
99  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  609 Get News Message
100  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  610 News Message (reply)
102  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  612 Delete News Message
103  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  614 News Message Deleted
105  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  614 News Message Deleted
107  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  611 Post News Message
108  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  613 News Message Posted
110  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  613 News Message Posted
112  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  609 Get News Message
113  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  610 News Message (reply)
115  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  611 Post News Message
116  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  613 News Message Posted
118  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  613 News Message Posted
120  C->S  127.0.0.1:50104 -> 127.0.0.1:10700  609 Get News Message
121  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  610 News Message (reply)
123  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  605 Get Newsgroup List
124  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  606 Newsgroup List (reply)
126  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  607 Get News Messages
127  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  608 News Messages (reply)
129  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  505 Get Account Class List
130  C->S  127.0.0.1:48736 -> 127.0.0.1:10700  602 Get Newsgroup
132  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  506 Account Class List (reply)
134  S->C  127.0.0.1:48736 -> 127.0.0.1:10700  603 Newsgroup Info (reply)
140  S->C  127.0.0.1:50104 -> 127.0.0.1:10700  104 User Departed
```
