# Scenario: linux-server-settings

- Date: 2026-10-10T01:20Z to 01:38Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Client: Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`
- Tools: `kdx`, run as a peer with `lab/kdx-lab run target/debug/kdx -l admin
  --nick cli-peer listen` (port 52888) in Public Chat
- Server state: the server from linux-first-connect, with admin /
  `lab-only-pw!1`, plus a 2 MB random file `Bases/Default/speed.bin` in the file
  root
- Decode: `kdx-dissect captures/linux-server-settings.pcapng --password
  'lab-only-pw!1'`

## Steps

The agent drove the lab and gave one step at a time; the operator clicked.

1. The peer logged in (frames 4–15).
2. The client connected as admin (port 45150, frames 20–28) and joined the
   server history (32/33).
3. Commands → 127.0.0.1 → Server Settings: the client read the settings
   (170/171 at 35/36). The operator set the server name "Lab Server", the
   greeting "Welcome to the lab.", a server icon pasted from Settings →
   Identity, and a Total Outgoing Speed Limit of 20 KB/s, then saved (172 of
   764 bytes / 173 at 40/41).
4. Commands → 127.0.0.1 → Show Greeting: 112 → 107 "(Greeting disabled.)"
   (45/46), then 113/114 (48/49).
5. Server Settings again: ticked the enable option on the Greeting panel and
   saved (171 at 52, 172 of 240 bytes / 173 at 56/57).
6. Show Greeting: 112 → 107 "Welcome to the lab." (61/62).
7. Disconnected (the peer saw 104 at 67) and reconnected (port 40560): 105
   "Lab Server" at 80, 107 at 82, 106 Server Icon at 83, history at 88/89.
8. Downloaded `speed.bin` on a transfer connection (port 36370): 412/413/414
   at 105–107, and 419 on the session at 110. The transfer ended with an
   empty 414 at 189.
9. Settings → Identity: changed the nick to "lab-linux" (100 at 196). The
   server sent 102 to the peer (199) and to the client (201).
10. Joined Public Chat (202/203) and typed `/away` (110/111 at 210–213), then
    `/back` (110/111 at 215–218).
11. Server Settings: unticked Total Outgoing Speed Limit and saved (171 at
    221, 172 of 240 bytes / 173 at 225/226).

## Observations

- 107 Server Greeting is a u32 0 followed by the text, with no length or
  terminator: `00 00 00 00` + "Welcome to the lab." (frame 62).
- With the greeting disabled, the server still answers 112 with 107 and the
  text "(Greeting disabled.)" (frame 46).
- At login the server sends 107 and 106 Server Icon (524 bytes) after 105
  (frames 82, 83).
- 419 Notify Speed Limit is 4 bytes: `00 00 50 00`, 0x5000 = 20480 bytes per
  second, the limit set in step 3 (frame 110). It arrives on the session, not
  on the transfer connection.
- The speed limit sits at offset 0xaa of the settings block: `50 00` in the
  171 at frame 221, `00 00` in the 172 at frame 225.
- The second and third 172 (240 bytes) leave out the icon; the first (764
  bytes) carries it.
- 110 Set Mini User Icon is 4 bytes: `01 00 00 00` for /away, `00 00 00 00`
  for /back. 111 Mini User Icon Changed is the user ID followed by those 4
  bytes, sent to everyone including the sender (frames 211, 213).
- 102 User Changed (40 bytes) goes to every user, including the one who
  changed.
- Each settings save and each connection adds a 183 Server History Added.
- First captures of 102, 106, 110, 111, 172, 173, 183, and 419, and the first
  GUI captures of 107, 112, 113, and 114.

## Inventory

```
4  C->S  127.0.0.1:52888 -> 127.0.0.1:10700  hello
6  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  hello
8  C->S  127.0.0.1:52888 -> 127.0.0.1:10700  proof
9  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  proof
10  C->S  127.0.0.1:52888 -> 127.0.0.1:10700  100 Set Identity
11  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  101 User List
12  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  105 Server Info
14  C->S  127.0.0.1:52888 -> 127.0.0.1:10700  202 Join Chat
15  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  203 Chat Window Info (reply)
20  C->S  127.0.0.1:45150 -> 127.0.0.1:10700  hello
22  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  hello
24  C->S  127.0.0.1:45150 -> 127.0.0.1:10700  proof
25  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  proof
26  C->S  127.0.0.1:45150 -> 127.0.0.1:10700  100 Set Identity
27  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  101 User List
28  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  105 Server Info
29  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  103 User Joined
32  C->S  127.0.0.1:45150 -> 127.0.0.1:10700  180 Server History Join
33  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  181 Server History Join (R) (reply)
35  C->S  127.0.0.1:45150 -> 127.0.0.1:10700  170 Get Server Settings
36  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  171 Server Settings Info (reply)
38  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  183 Server History Added
40  C->S  127.0.0.1:45150 -> 127.0.0.1:10700  172 Set Server Settings
41  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  173 Set Server Settings Done (reply)
43  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  183 Server History Added
45  C->S  127.0.0.1:45150 -> 127.0.0.1:10700  112
46  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  107 Server Greeting
48  C->S  127.0.0.1:45150 -> 127.0.0.1:10700  113 Get Extra Server Info
49  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  114 Extra Server Info (reply)
51  C->S  127.0.0.1:45150 -> 127.0.0.1:10700  170 Get Server Settings
52  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  171 Server Settings Info (reply)
54  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  183 Server History Added
56  C->S  127.0.0.1:45150 -> 127.0.0.1:10700  172 Set Server Settings
57  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  173 Set Server Settings Done (reply)
59  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  183 Server History Added
61  C->S  127.0.0.1:45150 -> 127.0.0.1:10700  112
62  S->C  127.0.0.1:45150 -> 127.0.0.1:10700  107 Server Greeting
67  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  104 User Departed
72  C->S  127.0.0.1:40560 -> 127.0.0.1:10700  hello
74  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  hello
76  C->S  127.0.0.1:40560 -> 127.0.0.1:10700  proof
77  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  proof
78  C->S  127.0.0.1:40560 -> 127.0.0.1:10700  100 Set Identity
79  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  101 User List
80  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  105 Server Info
82  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  107 Server Greeting
83  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  106 Server Icon
84  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  103 User Joined
88  C->S  127.0.0.1:40560 -> 127.0.0.1:10700  180 Server History Join
89  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  181 Server History Join (R) (reply)
91  C->S  127.0.0.1:40560 -> 127.0.0.1:10700  400 Get File List
92  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  401 File List (reply)
94  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  183 Server History Added
99  C->S  127.0.0.1:36370 -> 127.0.0.1:10700  hello
101  S->C  127.0.0.1:36370 -> 127.0.0.1:10700  hello
103  C->S  127.0.0.1:36370 -> 127.0.0.1:10700  proof
104  S->C  127.0.0.1:36370 -> 127.0.0.1:10700  proof
105  C->S  127.0.0.1:36370 -> 127.0.0.1:10700  412 Download File
106  S->C  127.0.0.1:36370 -> 127.0.0.1:10700  413 Download File (R) (reply)
107  S->C  127.0.0.1:36370 -> 127.0.0.1:10700  414 Download File (D) data header, 2097152 bytes
108  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  183 Server History Added
110  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  419 Notify Speed Limit
189  S->C  127.0.0.1:36370 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
190  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  183 Server History Added
196  C->S  127.0.0.1:40560 -> 127.0.0.1:10700  100 Set Identity
197  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  183 Server History Added
199  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  102 User Changed
201  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  102 User Changed
203  C->S  127.0.0.1:40560 -> 127.0.0.1:10700  202 Join Chat
204  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  203 Chat Window Info (reply)
206  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  205 Chat User Joined
208  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  183 Server History Added
210  C->S  127.0.0.1:40560 -> 127.0.0.1:10700  110 Set Mini User Icon
211  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  111 Mini User Icon Changed
213  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  111 Mini User Icon Changed
215  C->S  127.0.0.1:40560 -> 127.0.0.1:10700  110 Set Mini User Icon
216  S->C  127.0.0.1:52888 -> 127.0.0.1:10700  111 Mini User Icon Changed
218  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  111 Mini User Icon Changed
220  C->S  127.0.0.1:40560 -> 127.0.0.1:10700  170 Get Server Settings
221  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  171 Server Settings Info (reply)
223  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  183 Server History Added
225  C->S  127.0.0.1:40560 -> 127.0.0.1:10700  172 Set Server Settings
226  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  173 Set Server Settings Done (reply)
228  S->C  127.0.0.1:40560 -> 127.0.0.1:10700  183 Server History Added
```
