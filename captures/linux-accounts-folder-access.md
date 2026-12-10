# Scenario: linux-accounts-folder-access

- Date: 2026-10-12T06:07Z to 06:08Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Client: Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`
- Tools: `kdx` and `kdx-probe`. `kdx` ran as `lab/kdx-lab run target/debug/kdx`
  with the arguments in the steps.
- Server state: the server from linux-catalog-volumes, with admin /
  `lab-only-pw!1`, plus account `peer` (class User, password `lab-peer-pw!1`).
  Class User starts with Flood Protection Average (`3c`). Folder access items
  `[Default]`, `DB`, `test`, and `UL`.
- Decode: `kdx-dissect captures/linux-accounts-folder-access.pcapng --password
  'lab-only-pw!1' --password 'lab-peer-pw!1'`

## Steps

The capture follows `.scratch/capture-gaps/issues/04-accounts-folder-access.md`
in one pass.

1. `kdx listen` logged in as `peer` (port 55730, user 1) and joined the
   public chat (frames 4–17). The client connected as admin `lab-linux`
   (port 55746, user 2, frames 22–33).
2. Account Classes → User: set Flood Protection to Very Strict and saved
   (505/506 at 37/38, 502/503 at 40/41, 504 at 43, Status at 46, 506 at 48).
3. Folder Access: created `lab-item` and saved (1106/1107 at 50/51, 1100 at
   53, Status at 56, 1107 at 58).
4. Opened `lab-item` (1103/1104 at 60/61), changed one tick, and saved (1105
   at 63, Status at 66, 1107 at 68).
5. Right-clicked `lab-item`, Delete: 1101 at 70, 1102 at 71.
6. `kdx-probe` logged in as `peer` with nick `peer-flood` (port 52182, user
   3, frames 76–86) and sent thirty 115 Get My Address, 300 ms apart, from
   frame 92. The server disconnected it at 178. The command:

   ```sh
   lab/kdx-lab run target/debug/kdx-probe --login peer --password 'lab-peer-pw!1' --nick peer-flood \
     --wait 300 \
     115 115 115 115 115 115 115 115 115 115 115 115 115 115 115 \
     115 115 115 115 115 115 115 115 115 115 115 115 115 115 115
   ```

7. `kdx who` as `peer` with nick `peer-retry` (port 40734, user 4, frames
   188–199) logged in at once and left. Quit the client.

## Observations

- 504 at 43 sets the flood protection byte at 0x25 to `14` (Very Strict),
  where the 503 at 41 had `3c` (Average); the privileges are unchanged. The
  Status is success 0x1f8 (46).
- 1100 at 53 is a record of zeros with the name `lab-item` (length 8 at
  0xad); the Status is success 0x44c (56). 1104 at 61 returns the same 192
  bytes.
- 1105 at 63 is 200 bytes: the record with byte 0x14 set to `80`, the
  current name length 8 at 0xb1, and the name twice. 0x14 is the rule for
  Guest (class 2; see `linux-folder-access-guest`), and `80` is bit 0, Can
  See Folder. The Status is success
  0x451 (66).
- 1101 at 70 is the name `lab-item`. The server replies with 1102 (71),
  payload the name, under its own txid (`f2cfecc3`, next after the login's
  `f2cfecc2`), not the request's. No Status follows, and the client does not
  ask for the list again.
- The flood count includes the login's 100: `peer-flood`'s 19th request
  (146, its 20th message) gets the WARNING 155 at 147 before its 116 reply;
  the 23rd (160, its 24th message) gets "Final warning" at 161. The 28th
  (177, 29th message) gets no reply; the server sends FIN at 178.
- Each 155 is 16 zero bytes and the text, with no length byte.
- The server log reads "Auto-banned for flooding!", then "Banned for
  flooding!", then "Disconnected" for user 3. The ban does not block
  127.0.0.1: `peer-retry` logs in 12 seconds later (188–199).

## Inventory

```
4  C->S  127.0.0.1:55730 -> 127.0.0.1:10700  hello
6  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  hello
8  C->S  127.0.0.1:55730 -> 127.0.0.1:10700  proof
9  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  proof
10  C->S  127.0.0.1:55730 -> 127.0.0.1:10700  100 Set Identity
11  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  101 User List
12  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  105 Server Info
13  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  107 Server Greeting
15  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  106 Server Icon
16  C->S  127.0.0.1:55730 -> 127.0.0.1:10700  202 Join Chat
17  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  203 Chat Window Info (reply)
22  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  hello
24  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  hello
26  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  proof
27  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  proof
28  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  100 Set Identity
29  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  101 User List
30  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  105 Server Info
31  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  107 Server Greeting
33  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  106 Server Icon
35  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  103 User Joined
37  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  505 Get Account Class List
38  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  506 Account Class List (reply)
40  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  502 Get Account Class
41  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  503 Account Class Info (reply)
43  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  504 Set Account Class
44  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  505 Get Account Class List
46  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  1 Status (reply)
48  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  506 Account Class List (reply)
50  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  1106 Get Folder Access List
51  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  1107 Folder Access List (reply)
53  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  1100 Create Folder Access
54  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  1106 Get Folder Access List
56  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  1 Status (reply)
58  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  1107 Folder Access List (reply)
60  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  1103 Get Folder Access
61  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  1104 Folder Access Info (reply)
63  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  1105 Set Folder Access
64  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  1106 Get Folder Access List
66  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  1 Status (reply)
68  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  1107 Folder Access List (reply)
70  C->S  127.0.0.1:55746 -> 127.0.0.1:10700  1101 Delete Folder Access
71  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  1102 Folder Access Deleted
76  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  hello
78  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  hello
80  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  proof
81  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  proof
82  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  100 Set Identity
83  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  101 User List
84  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  105 Server Info
85  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  107 Server Greeting
86  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  106 Server Icon
87  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  103 User Joined
90  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  103 User Joined
92  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
93  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
95  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
96  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
98  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
99  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
101  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
102  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
104  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
105  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
107  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
108  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
110  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
111  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
113  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
114  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
116  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
117  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
119  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
120  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
122  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
123  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
125  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
126  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
128  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
129  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
131  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
132  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
134  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
135  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
137  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
138  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
140  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
141  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
143  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
144  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
146  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
147  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  155 Rcv Broadcast Message
149  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
151  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
152  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
154  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
155  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
157  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
158  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
160  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
161  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  155 Rcv Broadcast Message
163  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
165  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
166  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
168  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
169  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
171  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
172  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
174  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
175  S->C  127.0.0.1:52182 -> 127.0.0.1:10700  116 Your Address (reply)
177  C->S  127.0.0.1:52182 -> 127.0.0.1:10700  115 Get My Address
179  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  104 User Departed
182  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  104 User Departed
188  C->S  127.0.0.1:40734 -> 127.0.0.1:10700  hello
190  S->C  127.0.0.1:40734 -> 127.0.0.1:10700  hello
192  C->S  127.0.0.1:40734 -> 127.0.0.1:10700  proof
193  S->C  127.0.0.1:40734 -> 127.0.0.1:10700  proof
194  C->S  127.0.0.1:40734 -> 127.0.0.1:10700  100 Set Identity
195  S->C  127.0.0.1:40734 -> 127.0.0.1:10700  101 User List
196  S->C  127.0.0.1:40734 -> 127.0.0.1:10700  105 Server Info
197  S->C  127.0.0.1:40734 -> 127.0.0.1:10700  107 Server Greeting
199  S->C  127.0.0.1:40734 -> 127.0.0.1:10700  106 Server Icon
200  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  103 User Joined
202  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  103 User Joined
205  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  104 User Departed
207  S->C  127.0.0.1:55746 -> 127.0.0.1:10700  104 User Departed
212  S->C  127.0.0.1:55730 -> 127.0.0.1:10700  104 User Departed
```
