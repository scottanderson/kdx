# Scenario: linux-files

- Date: 2026-10-09T19:51Z to 20:03Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Client: Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`
- Server state: the server from linux-first-connect, with admin /
  `lab-only-pw!1` and guest access on
- Decode: `kdx-dissect captures/linux-files.pcapng --password 'lab-only-pw!1'`

## Steps

The operator followed a script; the steps below are what the capture shows.

1. Connected as admin (port 59246) and browsed the root and `Uploads [UL]`.
2. Created `Uploads [UL]/lab-folder`.
3. Uploaded `upload.txt` (6 bytes) into `lab-folder` on a transfer
   connection, renamed it to `upload2.txt`, made an alias, and moved files
   between folders.
4. Downloaded files, including `cli-big.bin` from the root.
5. Searched for "upload".
6. Opened folder access and created an item for `lab-folder`.
7. Moved `lab-folder` to the trash and emptied it.

## Observations

- 452 File Search failed with 1 Status error 0x640001.
- Transfer connections (ports 45422, 50904, 51076, 54196) send a hello whose
  name field is `00 00 00 00 01` instead of a login.
- While the client was running, `kdx-lab status` showed it listening on TCP
  port 10600. No connection to it appears in the capture.
- First captures of 402, 403, 405, 407, 411, 421, 452, 1100, and 1104.

## Inventory

```
4  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  hello
6  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  hello
8  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  proof
9  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  proof
10  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  100 Set Identity
11  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  101 User List
12  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  105 Server Info
14  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
15  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
17  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
18  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
20  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
21  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
23  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  1106 Get Folder Access List
24  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1107 Folder Access List (reply)
26  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  402 Create Folder
27  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
29  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1 Status (reply)
31  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
33  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
34  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
39  C->S  127.0.0.1:50904 -> 127.0.0.1:10700  hello
41  S->C  127.0.0.1:50904 -> 127.0.0.1:10700  hello
43  C->S  127.0.0.1:50904 -> 127.0.0.1:10700  proof
44  S->C  127.0.0.1:50904 -> 127.0.0.1:10700  proof
45  C->S  127.0.0.1:50904 -> 127.0.0.1:10700  415 Upload File
46  S->C  127.0.0.1:50904 -> 127.0.0.1:10700  416 Upload File (R) (reply)
47  C->S  127.0.0.1:50904 -> 127.0.0.1:10700  417 Upload File (D) data header, 6 bytes
49  C->S  127.0.0.1:50904 -> 127.0.0.1:10700  417 Upload File (D) data header, 0 bytes
51  S->C  127.0.0.1:50904 -> 127.0.0.1:10700  418 Upload File (C)
55  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
56  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
61  C->S  127.0.0.1:54196 -> 127.0.0.1:10700  hello
63  S->C  127.0.0.1:54196 -> 127.0.0.1:10700  hello
65  C->S  127.0.0.1:54196 -> 127.0.0.1:10700  proof
66  S->C  127.0.0.1:54196 -> 127.0.0.1:10700  proof
67  C->S  127.0.0.1:54196 -> 127.0.0.1:10700  412 Download File
68  S->C  127.0.0.1:54196 -> 127.0.0.1:10700  413 Download File (R) (reply)
69  S->C  127.0.0.1:54196 -> 127.0.0.1:10700  414 Download File (D) data header, 6 bytes
71  S->C  127.0.0.1:54196 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
76  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  407 Move File/Folder
77  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
78  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
80  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1 Status (reply)
82  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
84  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
86  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  409 Get File/Folder Info
87  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  410 File/Folder Info (reply)
89  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  411 Set File/Folder Info
91  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
93  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
95  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  403 Create Alias
96  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
98  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1 Status (reply)
100  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
105  C->S  127.0.0.1:51076 -> 127.0.0.1:10700  hello
107  S->C  127.0.0.1:51076 -> 127.0.0.1:10700  hello
109  C->S  127.0.0.1:51076 -> 127.0.0.1:10700  proof
110  S->C  127.0.0.1:51076 -> 127.0.0.1:10700  proof
111  C->S  127.0.0.1:51076 -> 127.0.0.1:10700  412 Download File
112  S->C  127.0.0.1:51076 -> 127.0.0.1:10700  413 Download File (R) (reply)
113  S->C  127.0.0.1:51076 -> 127.0.0.1:10700  414 Download File (D) data header, 6 bytes
116  S->C  127.0.0.1:51076 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
121  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
122  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
124  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
125  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
127  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  407 Move File/Folder
128  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
129  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
131  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1 Status (reply)
133  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
135  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
140  C->S  127.0.0.1:45422 -> 127.0.0.1:10700  hello
142  S->C  127.0.0.1:45422 -> 127.0.0.1:10700  hello
144  C->S  127.0.0.1:45422 -> 127.0.0.1:10700  proof
145  S->C  127.0.0.1:45422 -> 127.0.0.1:10700  proof
146  C->S  127.0.0.1:45422 -> 127.0.0.1:10700  412 Download File
147  S->C  127.0.0.1:45422 -> 127.0.0.1:10700  413 Download File (R) (reply)
148  S->C  127.0.0.1:45422 -> 127.0.0.1:10700  414 Download File (D) data header, 600000 bytes
171  S->C  127.0.0.1:45422 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
176  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  452 File Search
177  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1 Status (reply)
179  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  409 Get File/Folder Info
180  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  410 File/Folder Info (reply)
182  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  409 Get File/Folder Info
183  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  410 File/Folder Info (reply)
185  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  409 Get File/Folder Info
186  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  410 File/Folder Info (reply)
188  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
189  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
191  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
192  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
194  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  409 Get File/Folder Info
195  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  410 File/Folder Info (reply)
197  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
198  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
200  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  409 Get File/Folder Info
201  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  410 File/Folder Info (reply)
203  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  409 Get File/Folder Info
204  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  410 File/Folder Info (reply)
206  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  407 Move File/Folder
207  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
208  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
210  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1 Status (reply)
212  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
214  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
216  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  409 Get File/Folder Info
217  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  410 File/Folder Info (reply)
219  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  409 Get File/Folder Info
220  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  410 File/Folder Info (reply)
222  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  505 Get Account Class List
223  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  506 Account Class List (reply)
225  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  1103 Get Folder Access
226  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1104 Folder Access Info (reply)
228  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  1103 Get Folder Access
229  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1104 Folder Access Info (reply)
231  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  1100 Create Folder Access
232  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  1106 Get Folder Access List
234  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1 Status (reply)
236  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1107 Folder Access List (reply)
238  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
239  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
241  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  405 Move To Trash
242  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
244  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1 Status (reply)
246  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
248  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
249  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
251  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
252  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
254  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
255  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
257  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  400 Get File List
258  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  401 File List (reply)
260  C->S  127.0.0.1:59246 -> 127.0.0.1:10700  421 Empty Trash
261  S->C  127.0.0.1:59246 -> 127.0.0.1:10700  1 Status (reply)
```
