# Scenario: probe

- Date: 2026-10-08T08:35Z to 09:02Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Client: none
- Tools: `kdx-probe`. The attached runs used `--attach` a minute before it was
  committed.
- Server state: the server from first-connect, with admin / `lab-only-pw!1`
- Decode: `kdx-dissect captures/probe.pcapng --password 'lab-only-pw!1'`

## Steps

Each step was one `kdx-probe` run that logged in as admin, sent the listed
requests, and disconnected. There were 18 connections in all.

1. Read-only requests, a few per connection: 108, 112, 113, 115, 118, 140–142,
   152, 170, 214, 400, 409, 502, 505, 509, 512, 602, 605, 607, 609, 802,
   1106. Some were sent malformed on purpose (for example 152 for a missing
   user and 400 with a bad path) to get error replies.
2. Chat: 202 Join Chat, 207 Send Chat Text, 209 Set Chat Topic, 218 Get Chat,
   and 204 Leave Chat.
3. Transfers: five logins paired with an attached connection
   (`kdx-probe --attach`, login name `00` + user ID). These downloaded the
   70000-byte `probe-dl.bin` (whole, then resumed from 5000) and uploaded the
   100-byte `probe-ul.bin` with 412 Download File and 415 Upload File. Both
   files were removed from the server afterwards.

## Commands

These commands send the requests in the capture. The requests are synthetic;
only the server's replies are evidence.

<!-- nowrap -->
```sh
# The first eight runs, one per connection, ports 59490 to 50984.

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  605

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  108 113 115 214 505 512

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  202:0000000100000000 207:00000001000000000000000048656c6c6f \
  209:0000000100000000000005000000000048656c6c6f 218:00000001 152:00000001 \
  204:00000001

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  152:00000003 400 400:0000 602:00000001 609:0000000100000001 170

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  400:000100000c55706c6f616473205b554c5d \
  409:000100000c55706c6f616473205b554c5d 605 607:00000001

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  112 118:00000001

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  152:00000001 152:00000002 152:00000004 502:00 502:02 509:61646d696e 512 1106 \
  802 142

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  152:00000008 152:00000009 140 142 141

# The five attached runs, ports 33068/33082 to 48784/48796. Each logs in,
# then sends on an attached connection. --wait 1500 matches the 1.5 s
# between their requests.

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  --attach --wait 1500 \
  400 \
  412:000000000000000000000000000000000000000000000000000100000c70726f62652d646c2e62696e \
  108

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  --attach --wait 1500 \
  412:000000000000000000000000000000000000000000000000000100000c70726f62652d646c2e62696e

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  --attach --wait 1500 \
  412:000000000001117000000000000000000000000000000000000100000c70726f62652d646c2e62696e \
  108

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  --attach --wait 1500 \
  412:000000000000138800000000000000000000000000000000000100000c70726f62652d646c2e62696e \
  108

lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' \
  --table vendor/haxial/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe \
  --attach --wait 1500 \
  415:0000000000000064000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000110c00000070726f62652d756c2e62696e000100000c55706c6f616473205b554c5d \
  417:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f60616263 \
  417 400:000100000c55706c6f616473205b554c5d
```

## Observations

- `kdx-dissect` decodes the admin connections. It can't decode the attached
  ones, which use the 105 Server Info session key as the account key.
- The 803 Process List reply (frame 208) lists the lab's `bwrap` command
  line, `./KDXServer.lexe`, and `/bin/ps auxwww`, run as the host user.
- The facts drawn from this capture are tagged `[O]` in the pages under
  `docs/protocol/`.

## Inventory

```
4  C->S  127.0.0.1:59490 -> 127.0.0.1:10700  hello
6  S->C  127.0.0.1:59490 -> 127.0.0.1:10700  hello
8  C->S  127.0.0.1:59490 -> 127.0.0.1:10700  proof
9  S->C  127.0.0.1:59490 -> 127.0.0.1:10700  proof
10  C->S  127.0.0.1:59490 -> 127.0.0.1:10700  100 Set Identity
11  S->C  127.0.0.1:59490 -> 127.0.0.1:10700  101 User List
12  S->C  127.0.0.1:59490 -> 127.0.0.1:10700  105 Server Info
14  C->S  127.0.0.1:59490 -> 127.0.0.1:10700  605 Get Newsgroup List
15  S->C  127.0.0.1:59490 -> 127.0.0.1:10700  606 Newsgroup List (reply)
23  C->S  127.0.0.1:50770 -> 127.0.0.1:10700  hello
25  S->C  127.0.0.1:50770 -> 127.0.0.1:10700  hello
27  C->S  127.0.0.1:50770 -> 127.0.0.1:10700  proof
28  S->C  127.0.0.1:50770 -> 127.0.0.1:10700  proof
29  C->S  127.0.0.1:50770 -> 127.0.0.1:10700  100 Set Identity
30  S->C  127.0.0.1:50770 -> 127.0.0.1:10700  101 User List
31  S->C  127.0.0.1:50770 -> 127.0.0.1:10700  105 Server Info
33  C->S  127.0.0.1:50770 -> 127.0.0.1:10700  108 Ping
34  S->C  127.0.0.1:50770 -> 127.0.0.1:10700  109 Pong (reply)
36  C->S  127.0.0.1:50770 -> 127.0.0.1:10700  113 Get Extra Server Info
37  S->C  127.0.0.1:50770 -> 127.0.0.1:10700  114 Extra Server Info (reply)
39  C->S  127.0.0.1:50770 -> 127.0.0.1:10700  115 Get My Address
40  S->C  127.0.0.1:50770 -> 127.0.0.1:10700  116 Your Address (reply)
42  C->S  127.0.0.1:50770 -> 127.0.0.1:10700  214 Get Chat List
43  S->C  127.0.0.1:50770 -> 127.0.0.1:10700  215 Chat List (reply)
45  C->S  127.0.0.1:50770 -> 127.0.0.1:10700  505 Get Account Class List
46  S->C  127.0.0.1:50770 -> 127.0.0.1:10700  506 Account Class List (reply)
48  C->S  127.0.0.1:50770 -> 127.0.0.1:10700  512 Get Account List
49  S->C  127.0.0.1:50770 -> 127.0.0.1:10700  513 Account List (reply)
57  C->S  127.0.0.1:35844 -> 127.0.0.1:10700  hello
59  S->C  127.0.0.1:35844 -> 127.0.0.1:10700  hello
61  C->S  127.0.0.1:35844 -> 127.0.0.1:10700  proof
62  S->C  127.0.0.1:35844 -> 127.0.0.1:10700  proof
63  C->S  127.0.0.1:35844 -> 127.0.0.1:10700  100 Set Identity
64  S->C  127.0.0.1:35844 -> 127.0.0.1:10700  101 User List
65  S->C  127.0.0.1:35844 -> 127.0.0.1:10700  105 Server Info
67  C->S  127.0.0.1:35844 -> 127.0.0.1:10700  202 Join Chat
68  S->C  127.0.0.1:35844 -> 127.0.0.1:10700  203 Chat Window Info (reply)
70  C->S  127.0.0.1:35844 -> 127.0.0.1:10700  207 Send Chat Text
71  S->C  127.0.0.1:35844 -> 127.0.0.1:10700  208 Receive Chat Text
73  C->S  127.0.0.1:35844 -> 127.0.0.1:10700  209 Set Chat Topic
74  S->C  127.0.0.1:35844 -> 127.0.0.1:10700  210 Chat Topic Changed
76  C->S  127.0.0.1:35844 -> 127.0.0.1:10700  218 Get Chat
77  S->C  127.0.0.1:35844 -> 127.0.0.1:10700  219 Chat Info (reply)
79  C->S  127.0.0.1:35844 -> 127.0.0.1:10700  152 Get User Info
80  S->C  127.0.0.1:35844 -> 127.0.0.1:10700  1 Status (reply)
82  C->S  127.0.0.1:35844 -> 127.0.0.1:10700  204 Leave Chat
90  C->S  127.0.0.1:32980 -> 127.0.0.1:10700  hello
92  S->C  127.0.0.1:32980 -> 127.0.0.1:10700  hello
94  C->S  127.0.0.1:32980 -> 127.0.0.1:10700  proof
95  S->C  127.0.0.1:32980 -> 127.0.0.1:10700  proof
96  C->S  127.0.0.1:32980 -> 127.0.0.1:10700  100 Set Identity
97  S->C  127.0.0.1:32980 -> 127.0.0.1:10700  101 User List
98  S->C  127.0.0.1:32980 -> 127.0.0.1:10700  105 Server Info
100  C->S  127.0.0.1:32980 -> 127.0.0.1:10700  152 Get User Info
101  S->C  127.0.0.1:32980 -> 127.0.0.1:10700  1 Status (reply)
103  C->S  127.0.0.1:32980 -> 127.0.0.1:10700  400 Get File List
104  S->C  127.0.0.1:32980 -> 127.0.0.1:10700  401 File List (reply)
106  C->S  127.0.0.1:32980 -> 127.0.0.1:10700  400 Get File List
107  S->C  127.0.0.1:32980 -> 127.0.0.1:10700  1 Status (reply)
109  C->S  127.0.0.1:32980 -> 127.0.0.1:10700  602 Get Newsgroup
110  S->C  127.0.0.1:32980 -> 127.0.0.1:10700  603 Newsgroup Info (reply)
112  C->S  127.0.0.1:32980 -> 127.0.0.1:10700  609 Get News Message
113  S->C  127.0.0.1:32980 -> 127.0.0.1:10700  610 News Message (reply)
115  C->S  127.0.0.1:32980 -> 127.0.0.1:10700  170 Get Server Settings
116  S->C  127.0.0.1:32980 -> 127.0.0.1:10700  171 Server Settings Info (reply)
124  C->S  127.0.0.1:54328 -> 127.0.0.1:10700  hello
126  S->C  127.0.0.1:54328 -> 127.0.0.1:10700  hello
128  C->S  127.0.0.1:54328 -> 127.0.0.1:10700  proof
129  S->C  127.0.0.1:54328 -> 127.0.0.1:10700  proof
130  C->S  127.0.0.1:54328 -> 127.0.0.1:10700  100 Set Identity
131  S->C  127.0.0.1:54328 -> 127.0.0.1:10700  101 User List
132  S->C  127.0.0.1:54328 -> 127.0.0.1:10700  105 Server Info
134  C->S  127.0.0.1:54328 -> 127.0.0.1:10700  400 Get File List
135  S->C  127.0.0.1:54328 -> 127.0.0.1:10700  401 File List (reply)
137  C->S  127.0.0.1:54328 -> 127.0.0.1:10700  409 Get File/Folder Info
138  S->C  127.0.0.1:54328 -> 127.0.0.1:10700  410 File/Folder Info (reply)
140  C->S  127.0.0.1:54328 -> 127.0.0.1:10700  605 Get Newsgroup List
141  S->C  127.0.0.1:54328 -> 127.0.0.1:10700  606 Newsgroup List (reply)
143  C->S  127.0.0.1:54328 -> 127.0.0.1:10700  607 Get News Messages
144  S->C  127.0.0.1:54328 -> 127.0.0.1:10700  608 News Messages (reply)
152  C->S  127.0.0.1:45802 -> 127.0.0.1:10700  hello
154  S->C  127.0.0.1:45802 -> 127.0.0.1:10700  hello
156  C->S  127.0.0.1:45802 -> 127.0.0.1:10700  proof
157  S->C  127.0.0.1:45802 -> 127.0.0.1:10700  proof
158  C->S  127.0.0.1:45802 -> 127.0.0.1:10700  100 Set Identity
159  S->C  127.0.0.1:45802 -> 127.0.0.1:10700  101 User List
160  S->C  127.0.0.1:45802 -> 127.0.0.1:10700  105 Server Info
162  C->S  127.0.0.1:45802 -> 127.0.0.1:10700  112
163  S->C  127.0.0.1:45802 -> 127.0.0.1:10700  107 Server Greeting
165  C->S  127.0.0.1:45802 -> 127.0.0.1:10700  118
173  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  hello
175  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  hello
177  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  proof
178  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  proof
179  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  100 Set Identity
180  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  101 User List
181  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  105 Server Info
183  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  152 Get User Info
184  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  1 Status (reply)
186  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  152 Get User Info
187  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  1 Status (reply)
189  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  152 Get User Info
190  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  1 Status (reply)
192  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  502 Get Account Class
193  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  503 Account Class Info (reply)
195  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  502 Get Account Class
196  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  503 Account Class Info (reply)
198  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  509 Get Account
199  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  510 Account Info (reply)
201  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  512 Get Account List
202  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  513 Account List (reply)
204  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  1106 Get Folder Access List
205  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  1107 Folder Access List (reply)
207  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  802 Get Process List
208  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  803 Process List (reply)
210  C->S  127.0.0.1:59006 -> 127.0.0.1:10700  142 Get Connection Monitor Info
211  S->C  127.0.0.1:59006 -> 127.0.0.1:10700  1 Status (reply)
219  C->S  127.0.0.1:50984 -> 127.0.0.1:10700  hello
221  S->C  127.0.0.1:50984 -> 127.0.0.1:10700  hello
223  C->S  127.0.0.1:50984 -> 127.0.0.1:10700  proof
224  S->C  127.0.0.1:50984 -> 127.0.0.1:10700  proof
225  C->S  127.0.0.1:50984 -> 127.0.0.1:10700  100 Set Identity
226  S->C  127.0.0.1:50984 -> 127.0.0.1:10700  101 User List
227  S->C  127.0.0.1:50984 -> 127.0.0.1:10700  105 Server Info
229  C->S  127.0.0.1:50984 -> 127.0.0.1:10700  152 Get User Info
230  S->C  127.0.0.1:50984 -> 127.0.0.1:10700  153 User Info (reply)
232  C->S  127.0.0.1:50984 -> 127.0.0.1:10700  152 Get User Info
233  S->C  127.0.0.1:50984 -> 127.0.0.1:10700  1 Status (reply)
235  C->S  127.0.0.1:50984 -> 127.0.0.1:10700  140 Open Connection Monitor
237  C->S  127.0.0.1:50984 -> 127.0.0.1:10700  142 Get Connection Monitor Info
239  S->C  127.0.0.1:50984 -> 127.0.0.1:10700  143 Connection Monitor Info (reply)
241  C->S  127.0.0.1:50984 -> 127.0.0.1:10700  141 Close Connection Monitor
249  C->S  127.0.0.1:33068 -> 127.0.0.1:10700  hello
251  S->C  127.0.0.1:33068 -> 127.0.0.1:10700  hello
253  C->S  127.0.0.1:33068 -> 127.0.0.1:10700  proof
254  S->C  127.0.0.1:33068 -> 127.0.0.1:10700  proof
255  C->S  127.0.0.1:33068 -> 127.0.0.1:10700  100 Set Identity
256  S->C  127.0.0.1:33068 -> 127.0.0.1:10700  101 User List
257  S->C  127.0.0.1:33068 -> 127.0.0.1:10700  105 Server Info
262  C->S  127.0.0.1:33082 -> 127.0.0.1:10700  hello
264  S->C  127.0.0.1:33082 -> 127.0.0.1:10700  hello
266  C->S  127.0.0.1:33082 -> 127.0.0.1:10700  proof
267  S->C  127.0.0.1:33082 -> 127.0.0.1:10700  proof
268  C->S  127.0.0.1:33082 -> 127.0.0.1:10700  400 Get File List
269  S->C  127.0.0.1:33082 -> 127.0.0.1:10700  401 File List (reply)
271  C->S  127.0.0.1:33082 -> 127.0.0.1:10700  412 Download File
272  S->C  127.0.0.1:33082 -> 127.0.0.1:10700  413 Download File (R) (reply)
274  S->C  127.0.0.1:33082 -> 127.0.0.1:10700  414 Download File (D) data header, 70000 bytes
281  S->C  127.0.0.1:33082 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
284  C->S  127.0.0.1:33082 -> 127.0.0.1:10700  108 Ping
295  C->S  127.0.0.1:33090 -> 127.0.0.1:10700  hello
297  S->C  127.0.0.1:33090 -> 127.0.0.1:10700  hello
299  C->S  127.0.0.1:33090 -> 127.0.0.1:10700  proof
300  S->C  127.0.0.1:33090 -> 127.0.0.1:10700  proof
301  C->S  127.0.0.1:33090 -> 127.0.0.1:10700  100 Set Identity
302  S->C  127.0.0.1:33090 -> 127.0.0.1:10700  101 User List
303  S->C  127.0.0.1:33090 -> 127.0.0.1:10700  105 Server Info
308  C->S  127.0.0.1:33102 -> 127.0.0.1:10700  hello
310  S->C  127.0.0.1:33102 -> 127.0.0.1:10700  hello
312  C->S  127.0.0.1:33102 -> 127.0.0.1:10700  proof
313  S->C  127.0.0.1:33102 -> 127.0.0.1:10700  proof
314  C->S  127.0.0.1:33102 -> 127.0.0.1:10700  412 Download File
315  S->C  127.0.0.1:33102 -> 127.0.0.1:10700  413 Download File (R) (reply)
316  S->C  127.0.0.1:33102 -> 127.0.0.1:10700  414 Download File (D) data header, 70000 bytes
320  S->C  127.0.0.1:33102 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
329  C->S  127.0.0.1:56346 -> 127.0.0.1:10700  hello
331  S->C  127.0.0.1:56346 -> 127.0.0.1:10700  hello
333  C->S  127.0.0.1:56346 -> 127.0.0.1:10700  proof
334  S->C  127.0.0.1:56346 -> 127.0.0.1:10700  proof
335  C->S  127.0.0.1:56346 -> 127.0.0.1:10700  100 Set Identity
336  S->C  127.0.0.1:56346 -> 127.0.0.1:10700  101 User List
337  S->C  127.0.0.1:56346 -> 127.0.0.1:10700  105 Server Info
342  C->S  127.0.0.1:56352 -> 127.0.0.1:10700  hello
344  S->C  127.0.0.1:56352 -> 127.0.0.1:10700  hello
346  C->S  127.0.0.1:56352 -> 127.0.0.1:10700  proof
347  S->C  127.0.0.1:56352 -> 127.0.0.1:10700  proof
348  C->S  127.0.0.1:56352 -> 127.0.0.1:10700  412 Download File
349  S->C  127.0.0.1:56352 -> 127.0.0.1:10700  413 Download File (R) (reply)
350  S->C  127.0.0.1:56352 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
351  S->C  127.0.0.1:56352 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
353  C->S  127.0.0.1:56352 -> 127.0.0.1:10700  108 Ping
364  C->S  127.0.0.1:53514 -> 127.0.0.1:10700  hello
366  S->C  127.0.0.1:53514 -> 127.0.0.1:10700  hello
368  C->S  127.0.0.1:53514 -> 127.0.0.1:10700  proof
369  S->C  127.0.0.1:53514 -> 127.0.0.1:10700  proof
370  C->S  127.0.0.1:53514 -> 127.0.0.1:10700  100 Set Identity
371  S->C  127.0.0.1:53514 -> 127.0.0.1:10700  101 User List
372  S->C  127.0.0.1:53514 -> 127.0.0.1:10700  105 Server Info
377  C->S  127.0.0.1:53518 -> 127.0.0.1:10700  hello
379  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  hello
381  C->S  127.0.0.1:53518 -> 127.0.0.1:10700  proof
382  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  proof
383  C->S  127.0.0.1:53518 -> 127.0.0.1:10700  412 Download File
384  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  413 Download File (R) (reply)
385  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  414 Download File (D) data header, 65904 bytes
389  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
391  C->S  127.0.0.1:53518 -> 127.0.0.1:10700  108 Ping
402  C->S  127.0.0.1:48784 -> 127.0.0.1:10700  hello
404  S->C  127.0.0.1:48784 -> 127.0.0.1:10700  hello
406  C->S  127.0.0.1:48784 -> 127.0.0.1:10700  proof
407  S->C  127.0.0.1:48784 -> 127.0.0.1:10700  proof
408  C->S  127.0.0.1:48784 -> 127.0.0.1:10700  100 Set Identity
409  S->C  127.0.0.1:48784 -> 127.0.0.1:10700  101 User List
410  S->C  127.0.0.1:48784 -> 127.0.0.1:10700  105 Server Info
415  C->S  127.0.0.1:48796 -> 127.0.0.1:10700  hello
417  S->C  127.0.0.1:48796 -> 127.0.0.1:10700  hello
419  C->S  127.0.0.1:48796 -> 127.0.0.1:10700  proof
420  S->C  127.0.0.1:48796 -> 127.0.0.1:10700  proof
421  C->S  127.0.0.1:48796 -> 127.0.0.1:10700  415 Upload File
422  S->C  127.0.0.1:48796 -> 127.0.0.1:10700  416 Upload File (R) (reply)
424  C->S  127.0.0.1:48796 -> 127.0.0.1:10700  417 Upload File (D) data header, 100 bytes
426  C->S  127.0.0.1:48796 -> 127.0.0.1:10700  417 Upload File (D) data header, 0 bytes
428  S->C  127.0.0.1:48796 -> 127.0.0.1:10700  418 Upload File (C)
430  C->S  127.0.0.1:48796 -> 127.0.0.1:10700  400 Get File List
431  S->C  127.0.0.1:48796 -> 127.0.0.1:10700  401 File List (reply)
```
