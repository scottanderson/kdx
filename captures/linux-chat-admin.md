# Scenario: linux-chat-admin

- Date: 2026-10-09T19:42Z to 19:49Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Client: Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`
- Tools: `kdx`, run as `lab/kdx-lab run target/debug/kdx` with the arguments in
  the steps
- Server state: the server from linux-first-connect, with admin /
  `lab-only-pw!1` and guest access on
- Decode: `kdx-dissect captures/linux-chat-admin.pcapng --password
  'lab-only-pw!1'`

## Steps

The operator followed a script; the steps below are what the capture shows.
`cli-peer` and `cli-peer2` are the `kdx` CLI logged in as admin.

1. `cli-peer` ran `kdx listen` in Public Chat (port 37478); the GUI connected
   as admin, nick `kdx-lab-linux` (port 37484).
2. The GUI sent `cli-peer` a private message, driven by xdotool; `cli-peer2`
   sent one back with `kdx msg` (port 47748), and the GUI replied.
3. The GUI joined Public Chat, said "hello chat", and set the topic to
   "lab topic".
4. The GUI created a private chat and invited `cli-peer`.
5. The GUI got its own info (user 2), sent a broadcast, opened Server
   History and the connection and process monitors, and disconnected itself
   (150 for user 2 at frame 159).

## Observations

- Every message decoded with the existing codecs; first captures of 140–142,
  150/151, 154/155, 180–182, 200/216, 211/212, and 800/801/803.
- Server Settings (170) was not opened.
- `cli-peer` received the topic change, the chat invitation, the broadcast,
  and 104 User Departed for the GUI (frame 164).

## Inventory

```
4  C->S  127.0.0.1:37478 -> 127.0.0.1:10700  hello
6  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  hello
8  C->S  127.0.0.1:37478 -> 127.0.0.1:10700  proof
9  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  proof
10  C->S  127.0.0.1:37478 -> 127.0.0.1:10700  100 Set Identity
11  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  101 User List
12  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  105 Server Info
14  C->S  127.0.0.1:37478 -> 127.0.0.1:10700  202 Join Chat
15  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  203 Chat Window Info (reply)
20  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  hello
22  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  hello
24  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  proof
25  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  proof
26  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  100 Set Identity
27  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  101 User List
28  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  105 Server Info
30  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  103 User Joined
32  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  300 Send Private Message
33  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  301 Incoming Private Message
39  C->S  127.0.0.1:47748 -> 127.0.0.1:10700  hello
41  S->C  127.0.0.1:47748 -> 127.0.0.1:10700  hello
43  C->S  127.0.0.1:47748 -> 127.0.0.1:10700  proof
44  S->C  127.0.0.1:47748 -> 127.0.0.1:10700  proof
45  C->S  127.0.0.1:47748 -> 127.0.0.1:10700  100 Set Identity
46  S->C  127.0.0.1:47748 -> 127.0.0.1:10700  101 User List
47  S->C  127.0.0.1:47748 -> 127.0.0.1:10700  105 Server Info
48  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  103 User Joined
50  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  103 User Joined
52  C->S  127.0.0.1:47748 -> 127.0.0.1:10700  300 Send Private Message
53  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  301 Incoming Private Message
57  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  104 User Departed
59  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  104 User Departed
61  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  300 Send Private Message
63  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  301 Incoming Private Message
65  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  202 Join Chat
67  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  203 Chat Window Info (reply)
68  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  205 Chat User Joined
71  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  207 Send Chat Text
72  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  208 Receive Chat Text
74  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  208 Receive Chat Text
76  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  209 Set Chat Topic
77  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  210 Chat Topic Changed
79  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  210 Chat Topic Changed
81  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  214 Get Chat List
82  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  215 Chat List (reply)
84  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  200 Create Private Chat
85  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  216 Create Private Chat (R) (reply)
87  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  211 Chat Invite
88  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  212 Chat Invitation
94  C->S  127.0.0.1:58224 -> 127.0.0.1:10700  hello
96  S->C  127.0.0.1:58224 -> 127.0.0.1:10700  hello
98  C->S  127.0.0.1:58224 -> 127.0.0.1:10700  proof
99  S->C  127.0.0.1:58224 -> 127.0.0.1:10700  proof
100  C->S  127.0.0.1:58224 -> 127.0.0.1:10700  100 Set Identity
101  S->C  127.0.0.1:58224 -> 127.0.0.1:10700  101 User List
102  S->C  127.0.0.1:58224 -> 127.0.0.1:10700  105 Server Info
103  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  103 User Joined
105  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  103 User Joined
108  C->S  127.0.0.1:58224 -> 127.0.0.1:10700  300 Send Private Message
109  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  301 Incoming Private Message
114  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  104 User Departed
116  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  104 User Departed
118  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  211 Chat Invite
120  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  212 Chat Invitation
122  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  152 Get User Info
124  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  153 User Info (reply)
126  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  152 Get User Info
127  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  153 User Info (reply)
129  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  154 Send Broadcast Message
130  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  155 Rcv Broadcast Message
132  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  155 Rcv Broadcast Message
134  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  180 Server History Join
135  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  181 Server History Join (R) (reply)
137  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  182 Server History Leave
139  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  140 Open Connection Monitor
141  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  142 Get Connection Monitor Info
143  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  143 Connection Monitor Info (reply)
145  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  142 Get Connection Monitor Info
146  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  143 Connection Monitor Info (reply)
148  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  142 Get Connection Monitor Info
149  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  143 Connection Monitor Info (reply)
151  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  141 Close Connection Monitor
153  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  800 Open Process Monitor
155  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  803 Process List (reply)
157  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  801 Close Process Monitor
159  C->S  127.0.0.1:37484 -> 127.0.0.1:10700  150 Disconnect User
161  S->C  127.0.0.1:37484 -> 127.0.0.1:10700  151 Disconnect Message
164  S->C  127.0.0.1:37478 -> 127.0.0.1:10700  104 User Departed
```
