# Scenario: linux-tracker

- Date: 2026-10-12T07:14Z to 07:36Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Tracker: Tracker 1.110 for Linux, sha256
  `80dbc5658717a0feb5e765600253240b0fb42eb973e1b847b0dff50a368004fa`, fresh, set
  up at its console with admin / `lab-tracker-pw!1`
- Client: Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`, with
  `LANG=C.UTF-8`
- Server state: the server from linux-text-encoding, with admin /
  `lab-only-pw!1`, name `Lab Server`, and greeting `Welcome to the lab.`
- Decode: `kdx-dissect captures/linux-tracker.pcapng --password 'lab-only-pw!1'
  --password 'lab-tracker-pw!1'`

## Steps

The capture follows `.scratch/capture-gaps/issues/05-tracker.md`, plus a
group edit at the end (step 9).

1. Connected to the server as admin (port 42252, user 1; frames 4–14).
   Server Settings → Trackers → Add Tracker: Name `lab`, Comments
   `labcomments`, Address `127.0.0.1`, Login `trk-login`, Groups
   `Lab, Lab2` (one text field; the comma was typed). Saved the entry and
   the settings: 170/171 at 17/18, 172/173 at 20/21. The server sent the
   first registration at 23 (UDP to 10800).
2. A guest connection to the server (port 55444, user 2, 42–53) was opened
   too; it stays idle until step 8.
3. Connected to the tracker as guest (port 60698, 27–32). 700/701 at 33/34
   lists eight groups. Opened General (702/703 at 36/37: `Lab Server`), then
   Chat (57/58: empty).
4. Commands → the tracker → Get TrackerServ Settings as guest: 710 at 60,
   1 Status 0x10014 at 61 ("Access Denied. (ID 1/20)").
5. Connected to the tracker as admin (port 41900, 69–74; 700/701 at 75/76).
   Get TrackerServ Settings: 710/711 at 79/80. Set the name to `Lab
   Tracker`, the description to `Description`, the greeting to `Tracker
   greeting` with Enable Greeting, and the admin password to
   `lab-tracker-pw!2`; Save: 712/713 at 82/83. Statistics: 720/721 at 85/86.
   The second registration came at 78, 400.05 s after the first.
6. Reconnected as admin with `lab-tracker-pw!2`: refused (port 48232, proof
   status 1 at 104). Reconnected with `lab-tracker-pw!1` (port 46846): 107
   `Tracker greeting` at 117 right after login, 700/701 at 119/120, then the
   client fetched every group (702/703 at 122–144; only General at 134/135
   has the server). Third registration at 146.
7. Connected as guest (port 43808; 107 at 159, 700/701 at 160/161).
   Statistics: 720 at 163, 1 Status 0x10014 at 164.
8. Connected as admin (port 37720, 172–218), opened the settings (711 at
   184) and browsed General and Education, but closed the window without
   saving. The guest server connection asked for the server settings: 170
   at 186, 1 Status 0x10014 at 187.
9. Connected to the server as admin again (port 57100, user 3; 195–209).
   Connected to the tracker as admin (port 34704; 107 at 232, 711 at 237),
   added the group `Lab` / `lab group`, Saved: 712/713 at 240/241. 701 at
   247 lists nine groups; 702 `Lab` at 249 is empty (250). Fourth
   registration at 239 (groups unchanged). Changed the server's tracker entry
   to Groups `Lab` and saved the settings (172/173 at 252/253);
   registration at 255. 702 `Lab` at 256 now lists `Lab Server` (257).

## Observations

- Each registration is 92 bytes and decrypts with the LCG. The checksum
  passes when the field holds the bytes `ca d3 1e cc` while the CRC runs,
  not `cc 1e d3 ca`; the result is stored big-endian (`40 17 b3 a7` at 23).
- The registration at 23 carries port 0x29cc, users 1, len1 9 (`trk-login`),
  name `Lab Server`, and group 0 `Lab, Lab2`. Comments, Address, and the
  password do not appear. 78 has users 2 (the guest of step 2); 146 and 239
  are byte for byte the same as 23. 255 has group 0 `Lab`.
- Registrations at 81.39, 481.44, 881.53, and 1281.63 s: every 400 s.
  The save at 252 sent 255 at once.
- `Lab, Lab2` matches no tracker group, so the record went into General. The
  General record in 701 at 34 counts 1 server.
- 703 at 37: first seen `00 00 03 a3 80 f5 a1 44`, which is 07:15:33.828 UTC
  in milliseconds since 1900, the arrival time of 23. Flags 0, users 1,
  address `7f 00 00 01 29 cc`, name `Lab Server`, no description.
- The tracker's 1 Status is 8 bytes: the code, then the request type
  (`00 01 00 14 00 00 02 c6` at 61 for 710; `… 00 00 02 d0` at 164 for
  720). The server's 24-byte Status at 187 starts the same way (`… 00 00 00
  aa` for 170).
- 711 at 80 is 660 bytes and sets every present byte (0x6c–0x71: `01 01 01
  00 01 01`). The four limits at 0x78 are 0. Upstream trackers and the
  greeting are empty sections. The groups are records of 0x1c bytes plus
  the strings, padded to 4. The Trackers group's flag at +0x0c is 0. The
  admin section has flags 0 at +0x07 and login `admin`.
- 712 at 82 sets the present bytes `01 01 01 00 01 00`: admin (0x71) is 0,
  so the tracker ignored the new password key in the admin section (flags
  `01` at +0x07, key at +0x08). The groups section has offset and size 0,
  and the tracker kept its groups. Flags at 0x98 are `00 00 00 02` (Enable
  Greeting).
- 712 at 240 carries the nine groups in full, with `Lab` between General
  and Macintosh, and an admin section with flags 0 (no password typed).
- 721 at 86: start time 07:13:51.362, connection counter 2, UDP counter 2,
  hours 0, open connections 1, servers 1. The client's window shows the same.

## Inventory

```
4  C->S  127.0.0.1:42252 -> 127.0.0.1:10700  hello
6  S->C  127.0.0.1:42252 -> 127.0.0.1:10700  hello
8  C->S  127.0.0.1:42252 -> 127.0.0.1:10700  proof
9  S->C  127.0.0.1:42252 -> 127.0.0.1:10700  proof
10  C->S  127.0.0.1:42252 -> 127.0.0.1:10700  100 Set Identity
11  S->C  127.0.0.1:42252 -> 127.0.0.1:10700  101 User List
12  S->C  127.0.0.1:42252 -> 127.0.0.1:10700  105 Server Info
13  S->C  127.0.0.1:42252 -> 127.0.0.1:10700  107 Server Greeting
14  S->C  127.0.0.1:42252 -> 127.0.0.1:10700  106 Server Icon
17  C->S  127.0.0.1:42252 -> 127.0.0.1:10700  170 Get Server Settings
18  S->C  127.0.0.1:42252 -> 127.0.0.1:10700  171 Server Settings Info (reply)
20  C->S  127.0.0.1:42252 -> 127.0.0.1:10700  172 Set Server Settings
21  S->C  127.0.0.1:42252 -> 127.0.0.1:10700  173 Set Server Settings Done (reply)
23  C->T  127.0.0.1:47738 -> 127.0.0.1:10800  UDP registration
27  C->S  127.0.0.1:60698 -> 127.0.0.1:10800  hello
29  S->C  127.0.0.1:60698 -> 127.0.0.1:10800  hello
31  C->S  127.0.0.1:60698 -> 127.0.0.1:10800  proof
32  S->C  127.0.0.1:60698 -> 127.0.0.1:10800  proof
33  C->S  127.0.0.1:60698 -> 127.0.0.1:10800  700 Get Tracker Group List
34  S->C  127.0.0.1:60698 -> 127.0.0.1:10800  701 Tracker Group List (reply)
36  C->S  127.0.0.1:60698 -> 127.0.0.1:10800  702 Get Tracker Server List
37  S->C  127.0.0.1:60698 -> 127.0.0.1:10800  703 Tracker Server List (reply)
42  C->S  127.0.0.1:55444 -> 127.0.0.1:10700  hello
44  S->C  127.0.0.1:55444 -> 127.0.0.1:10700  hello
46  C->S  127.0.0.1:55444 -> 127.0.0.1:10700  proof
47  S->C  127.0.0.1:55444 -> 127.0.0.1:10700  proof
48  C->S  127.0.0.1:55444 -> 127.0.0.1:10700  100 Set Identity
49  S->C  127.0.0.1:55444 -> 127.0.0.1:10700  101 User List
50  S->C  127.0.0.1:55444 -> 127.0.0.1:10700  105 Server Info
52  S->C  127.0.0.1:55444 -> 127.0.0.1:10700  107 Server Greeting
53  S->C  127.0.0.1:55444 -> 127.0.0.1:10700  106 Server Icon
54  S->C  127.0.0.1:42252 -> 127.0.0.1:10700  103 User Joined
57  C->S  127.0.0.1:60698 -> 127.0.0.1:10800  702 Get Tracker Server List
58  S->C  127.0.0.1:60698 -> 127.0.0.1:10800  703 Tracker Server List (reply)
60  C->S  127.0.0.1:60698 -> 127.0.0.1:10800  710 Get TrackerServ Settings
61  S->C  127.0.0.1:60698 -> 127.0.0.1:10800  1 Status (reply)
69  C->S  127.0.0.1:41900 -> 127.0.0.1:10800  hello
71  S->C  127.0.0.1:41900 -> 127.0.0.1:10800  hello
73  C->S  127.0.0.1:41900 -> 127.0.0.1:10800  proof
74  S->C  127.0.0.1:41900 -> 127.0.0.1:10800  proof
75  C->S  127.0.0.1:41900 -> 127.0.0.1:10800  700 Get Tracker Group List
76  S->C  127.0.0.1:41900 -> 127.0.0.1:10800  701 Tracker Group List (reply)
78  C->T  127.0.0.1:47738 -> 127.0.0.1:10800  UDP registration
79  C->S  127.0.0.1:41900 -> 127.0.0.1:10800  710 Get TrackerServ Settings
80  S->C  127.0.0.1:41900 -> 127.0.0.1:10800  711 TrackerServ Settings Info (reply)
82  C->S  127.0.0.1:41900 -> 127.0.0.1:10800  712 Set TrackerServ Settings
83  S->C  127.0.0.1:41900 -> 127.0.0.1:10800  713 Set TrackerServ Settings Done (reply)
85  C->S  127.0.0.1:41900 -> 127.0.0.1:10800  720 Get TrackerServ Statistics
86  S->C  127.0.0.1:41900 -> 127.0.0.1:10800  721 TrackerServ Statistics (reply)
94  S->C  127.0.0.1:55444 -> 127.0.0.1:10700  104 User Departed
99  C->S  127.0.0.1:48232 -> 127.0.0.1:10800  hello
101  S->C  127.0.0.1:48232 -> 127.0.0.1:10800  hello
103  C->S  127.0.0.1:48232 -> 127.0.0.1:10800  proof
104  S->C  127.0.0.1:48232 -> 127.0.0.1:10800  proof
104  S->C  127.0.0.1:48232 -> 127.0.0.1:10800  stopped: no candidate key matches the client's proof; try --password
111  C->S  127.0.0.1:46846 -> 127.0.0.1:10800  hello
113  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  hello
115  C->S  127.0.0.1:46846 -> 127.0.0.1:10800  proof
116  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  proof
117  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  107 Server Greeting
119  C->S  127.0.0.1:46846 -> 127.0.0.1:10800  700 Get Tracker Group List
120  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  701 Tracker Group List (reply)
122  C->S  127.0.0.1:46846 -> 127.0.0.1:10800  702 Get Tracker Server List
123  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  703 Tracker Server List (reply)
125  C->S  127.0.0.1:46846 -> 127.0.0.1:10800  702 Get Tracker Server List
126  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  703 Tracker Server List (reply)
128  C->S  127.0.0.1:46846 -> 127.0.0.1:10800  702 Get Tracker Server List
129  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  703 Tracker Server List (reply)
131  C->S  127.0.0.1:46846 -> 127.0.0.1:10800  702 Get Tracker Server List
132  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  703 Tracker Server List (reply)
134  C->S  127.0.0.1:46846 -> 127.0.0.1:10800  702 Get Tracker Server List
135  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  703 Tracker Server List (reply)
137  C->S  127.0.0.1:46846 -> 127.0.0.1:10800  702 Get Tracker Server List
138  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  703 Tracker Server List (reply)
140  C->S  127.0.0.1:46846 -> 127.0.0.1:10800  702 Get Tracker Server List
141  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  703 Tracker Server List (reply)
143  C->S  127.0.0.1:46846 -> 127.0.0.1:10800  702 Get Tracker Server List
144  S->C  127.0.0.1:46846 -> 127.0.0.1:10800  703 Tracker Server List (reply)
146  C->T  127.0.0.1:47738 -> 127.0.0.1:10800  UDP registration
153  C->S  127.0.0.1:43808 -> 127.0.0.1:10800  hello
155  S->C  127.0.0.1:43808 -> 127.0.0.1:10800  hello
157  C->S  127.0.0.1:43808 -> 127.0.0.1:10800  proof
158  S->C  127.0.0.1:43808 -> 127.0.0.1:10800  proof
159  S->C  127.0.0.1:43808 -> 127.0.0.1:10800  107 Server Greeting
160  C->S  127.0.0.1:43808 -> 127.0.0.1:10800  700 Get Tracker Group List
161  S->C  127.0.0.1:43808 -> 127.0.0.1:10800  701 Tracker Group List (reply)
163  C->S  127.0.0.1:43808 -> 127.0.0.1:10800  720 Get TrackerServ Statistics
164  S->C  127.0.0.1:43808 -> 127.0.0.1:10800  1 Status (reply)
172  C->S  127.0.0.1:37720 -> 127.0.0.1:10800  hello
174  S->C  127.0.0.1:37720 -> 127.0.0.1:10800  hello
176  C->S  127.0.0.1:37720 -> 127.0.0.1:10800  proof
177  S->C  127.0.0.1:37720 -> 127.0.0.1:10800  proof
178  S->C  127.0.0.1:37720 -> 127.0.0.1:10800  107 Server Greeting
180  C->S  127.0.0.1:37720 -> 127.0.0.1:10800  700 Get Tracker Group List
181  S->C  127.0.0.1:37720 -> 127.0.0.1:10800  701 Tracker Group List (reply)
183  C->S  127.0.0.1:37720 -> 127.0.0.1:10800  710 Get TrackerServ Settings
184  S->C  127.0.0.1:37720 -> 127.0.0.1:10800  711 TrackerServ Settings Info (reply)
186  C->S  127.0.0.1:55444 -> 127.0.0.1:10700  170 Get Server Settings
187  S->C  127.0.0.1:55444 -> 127.0.0.1:10700  1 Status (reply)
195  C->S  127.0.0.1:57100 -> 127.0.0.1:10700  hello
197  S->C  127.0.0.1:57100 -> 127.0.0.1:10700  hello
199  C->S  127.0.0.1:57100 -> 127.0.0.1:10700  proof
200  S->C  127.0.0.1:57100 -> 127.0.0.1:10700  proof
201  C->S  127.0.0.1:57100 -> 127.0.0.1:10700  100 Set Identity
202  S->C  127.0.0.1:57100 -> 127.0.0.1:10700  101 User List
203  S->C  127.0.0.1:57100 -> 127.0.0.1:10700  105 Server Info
204  S->C  127.0.0.1:57100 -> 127.0.0.1:10700  107 Server Greeting
206  S->C  127.0.0.1:57100 -> 127.0.0.1:10700  106 Server Icon
208  C->S  127.0.0.1:57100 -> 127.0.0.1:10700  170 Get Server Settings
209  S->C  127.0.0.1:57100 -> 127.0.0.1:10700  171 Server Settings Info (reply)
211  C->S  127.0.0.1:37720 -> 127.0.0.1:10800  702 Get Tracker Server List
212  S->C  127.0.0.1:37720 -> 127.0.0.1:10800  703 Tracker Server List (reply)
214  C->S  127.0.0.1:37720 -> 127.0.0.1:10800  702 Get Tracker Server List
215  S->C  127.0.0.1:37720 -> 127.0.0.1:10800  703 Tracker Server List (reply)
217  C->S  127.0.0.1:37720 -> 127.0.0.1:10800  700 Get Tracker Group List
218  S->C  127.0.0.1:37720 -> 127.0.0.1:10800  701 Tracker Group List (reply)
226  C->S  127.0.0.1:34704 -> 127.0.0.1:10800  hello
228  S->C  127.0.0.1:34704 -> 127.0.0.1:10800  hello
230  C->S  127.0.0.1:34704 -> 127.0.0.1:10800  proof
231  S->C  127.0.0.1:34704 -> 127.0.0.1:10800  proof
232  S->C  127.0.0.1:34704 -> 127.0.0.1:10800  107 Server Greeting
233  C->S  127.0.0.1:34704 -> 127.0.0.1:10800  700 Get Tracker Group List
234  S->C  127.0.0.1:34704 -> 127.0.0.1:10800  701 Tracker Group List (reply)
236  C->S  127.0.0.1:34704 -> 127.0.0.1:10800  710 Get TrackerServ Settings
237  S->C  127.0.0.1:34704 -> 127.0.0.1:10800  711 TrackerServ Settings Info (reply)
239  C->T  127.0.0.1:47738 -> 127.0.0.1:10800  UDP registration
240  C->S  127.0.0.1:34704 -> 127.0.0.1:10800  712 Set TrackerServ Settings
241  S->C  127.0.0.1:34704 -> 127.0.0.1:10800  713 Set TrackerServ Settings Done (reply)
243  C->S  127.0.0.1:34704 -> 127.0.0.1:10800  702 Get Tracker Server List
244  S->C  127.0.0.1:34704 -> 127.0.0.1:10800  703 Tracker Server List (reply)
246  C->S  127.0.0.1:34704 -> 127.0.0.1:10800  700 Get Tracker Group List
247  S->C  127.0.0.1:34704 -> 127.0.0.1:10800  701 Tracker Group List (reply)
249  C->S  127.0.0.1:34704 -> 127.0.0.1:10800  702 Get Tracker Server List
250  S->C  127.0.0.1:34704 -> 127.0.0.1:10800  703 Tracker Server List (reply)
252  C->S  127.0.0.1:57100 -> 127.0.0.1:10700  172 Set Server Settings
253  S->C  127.0.0.1:57100 -> 127.0.0.1:10700  173 Set Server Settings Done (reply)
255  C->T  127.0.0.1:47738 -> 127.0.0.1:10800  UDP registration
256  C->S  127.0.0.1:34704 -> 127.0.0.1:10800  702 Get Tracker Server List
257  S->C  127.0.0.1:34704 -> 127.0.0.1:10800  703 Tracker Server List (reply)
```
