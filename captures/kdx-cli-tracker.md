# Scenario: kdx-cli-tracker

- Date: 2026-10-12T20:02Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Tracker: Tracker 1.110 for Linux, sha256
  `80dbc5658717a0feb5e765600253240b0fb42eb973e1b847b0dff50a368004fa`, fresh, set
  up at its console with admin / `lab-tracker-pw!1`
- Client: none
- Tools: `kdx` and `kdx-probe`
- Server state: fresh, with admin / `lab-only-pw!1` and guest access on
- Decode: `kdx-dissect captures/kdx-cli-tracker.pcapng --password
  'lab-only-pw!1' --password 'lab-tracker-pw!1'`

## Steps

Each step is one run of `lab/kdx-lab run target/debug/kdx tracker` with the
step's command and the address `127.0.0.1` (port 10800 by default), as guest
unless the step gives a login.

1. `groups` (port 57336, 700/701 at 10/11): eight groups, each with 0
   servers.
2. `servers General` (57338): 702 at 24, empty 703 at 25. The command prints
   nothing.
3. `servers Nope` (57354): 702 at 38, 1 Status 0x1000c at 39.
4. `stats` (57362): 720 at 52, 1 Status 0x10014 at 53.
5. `stats --login admin` (57378): 720/721 at 66/67.
6. `kdx-probe --login admin 172:…` to the server (port 53770, 74–85) sent
   the 172 of `linux-tracker` frame 252: name `Lab Server`, a tracker entry
   for `127.0.0.1` with Login `trk-login` and Groups `Lab`. 173 at 85, and
   the server registered at once (UDP, 86). The command:

   <!-- nowrap -->
   ```sh
   lab/kdx-lab run target/debug/kdx-probe --login admin --password 'lab-only-pw!1' 172:254b445853535447000100000000007000000068000000d800000040000001180000000000000118000000170000000000000000000001300000000000000000000000000000000000000000000000000000000000000000000000000000000000000000010101010000000000000001000000000000000000000000000000000000000000000000000000000010000000000003000029cc0000000000000000000000000000000000000000000000000000000000000000000000000000000000000a0000000000000000004c616220536572766572000000000000000000000000000000000000000000000308090900000300000000006c6162636f6d6d656e74733132372e302e302e3174726b2d6c6f67696e4c61620000000057656c636f6d6520746f20746865206c61622e00
   ```

7. `groups` (53546, 100/101): General has 1 server. `servers General`
   (53556, 114/115): `Lab Server`. `stats --login admin` (53572, 128/129).
8. `groups --login admin` with a wrong password (53576): proof status 1 at
   141. `servers 127.0.0.1:10800 General` (53590, 154/155).

## Output

```
$ kdx tracker groups 127.0.0.1          # step 7
    0  Business
    0  Chat
    0  Education
    0  Games
    1  General
    0  Macintosh
    0  Trackers
    0  Windows
$ kdx tracker servers 127.0.0.1 General
127.0.0.1:10700           1 users  Lab Server
$ kdx tracker stats --login admin 127.0.0.1
started:      2026-10-12 20:02:16.921 UTC
hours:        0
connections:  8 accepted, 1 open
datagrams:    1
servers:      1
$ kdx tracker servers 127.0.0.1 Nope    # step 3
Error: server refused 702 Get Tracker Server List: error 0x1000c
$ kdx tracker stats 127.0.0.1           # step 4
Error: server refused 720 Get TrackerServ Statistics: error 0x10014
$ kdx tracker groups --login admin 127.0.0.1   # step 8, wrong password
Error: server proof

Caused by:
    peer rejected the handshake: Other(1)
```

## Observations

- The tracker sends no 107: a fresh tracker has no greeting.
- An unknown group gives 0x1000c in the tracker's 8-byte Status (`00 01 00
  0c 00 00 02 be` at 39).
- `Lab` matches no group on a fresh tracker, so the record went into
  General, as `Lab, Lab2` did in `linux-tracker`.
- The registration at 86 is 88 bytes, 4 fewer than `linux-tracker` frame 23
  for the shorter group string. It went out with the 173, while `kdx-probe`
  was still logged in, so the listing shows 1 user.
- The connection counter counts the stats connection itself: 5 at step 5
  (steps 1–5), 8 at step 7 (plus its three). The UDP counter is 1, the
  registration at 86.

## Inventory

```
4  C->S  127.0.0.1:57336 -> 127.0.0.1:10800  hello
6  S->C  127.0.0.1:57336 -> 127.0.0.1:10800  hello
8  C->S  127.0.0.1:57336 -> 127.0.0.1:10800  proof
9  S->C  127.0.0.1:57336 -> 127.0.0.1:10800  proof
10  C->S  127.0.0.1:57336 -> 127.0.0.1:10800  700 Get Tracker Group List
11  S->C  127.0.0.1:57336 -> 127.0.0.1:10800  701 Tracker Group List (reply)
18  C->S  127.0.0.1:57338 -> 127.0.0.1:10800  hello
20  S->C  127.0.0.1:57338 -> 127.0.0.1:10800  hello
22  C->S  127.0.0.1:57338 -> 127.0.0.1:10800  proof
23  S->C  127.0.0.1:57338 -> 127.0.0.1:10800  proof
24  C->S  127.0.0.1:57338 -> 127.0.0.1:10800  702 Get Tracker Server List
25  S->C  127.0.0.1:57338 -> 127.0.0.1:10800  703 Tracker Server List (reply)
32  C->S  127.0.0.1:57354 -> 127.0.0.1:10800  hello
34  S->C  127.0.0.1:57354 -> 127.0.0.1:10800  hello
36  C->S  127.0.0.1:57354 -> 127.0.0.1:10800  proof
37  S->C  127.0.0.1:57354 -> 127.0.0.1:10800  proof
38  C->S  127.0.0.1:57354 -> 127.0.0.1:10800  702 Get Tracker Server List
39  S->C  127.0.0.1:57354 -> 127.0.0.1:10800  1 Status (reply)
46  C->S  127.0.0.1:57362 -> 127.0.0.1:10800  hello
48  S->C  127.0.0.1:57362 -> 127.0.0.1:10800  hello
50  C->S  127.0.0.1:57362 -> 127.0.0.1:10800  proof
51  S->C  127.0.0.1:57362 -> 127.0.0.1:10800  proof
52  C->S  127.0.0.1:57362 -> 127.0.0.1:10800  720 Get TrackerServ Statistics
53  S->C  127.0.0.1:57362 -> 127.0.0.1:10800  1 Status (reply)
60  C->S  127.0.0.1:57378 -> 127.0.0.1:10800  hello
62  S->C  127.0.0.1:57378 -> 127.0.0.1:10800  hello
64  C->S  127.0.0.1:57378 -> 127.0.0.1:10800  proof
65  S->C  127.0.0.1:57378 -> 127.0.0.1:10800  proof
66  C->S  127.0.0.1:57378 -> 127.0.0.1:10800  720 Get TrackerServ Statistics
67  S->C  127.0.0.1:57378 -> 127.0.0.1:10800  721 TrackerServ Statistics (reply)
74  C->S  127.0.0.1:53770 -> 127.0.0.1:10700  hello
76  S->C  127.0.0.1:53770 -> 127.0.0.1:10700  hello
78  C->S  127.0.0.1:53770 -> 127.0.0.1:10700  proof
79  S->C  127.0.0.1:53770 -> 127.0.0.1:10700  proof
80  C->S  127.0.0.1:53770 -> 127.0.0.1:10700  100 Set Identity
81  S->C  127.0.0.1:53770 -> 127.0.0.1:10700  101 User List
82  S->C  127.0.0.1:53770 -> 127.0.0.1:10700  105 Server Info
84  C->S  127.0.0.1:53770 -> 127.0.0.1:10700  172 Set Server Settings
85  S->C  127.0.0.1:53770 -> 127.0.0.1:10700  173 Set Server Settings Done (reply)
86  C->T  127.0.0.1:35571 -> 127.0.0.1:10800  UDP registration
94  C->S  127.0.0.1:53546 -> 127.0.0.1:10800  hello
96  S->C  127.0.0.1:53546 -> 127.0.0.1:10800  hello
98  C->S  127.0.0.1:53546 -> 127.0.0.1:10800  proof
99  S->C  127.0.0.1:53546 -> 127.0.0.1:10800  proof
100  C->S  127.0.0.1:53546 -> 127.0.0.1:10800  700 Get Tracker Group List
101  S->C  127.0.0.1:53546 -> 127.0.0.1:10800  701 Tracker Group List (reply)
108  C->S  127.0.0.1:53556 -> 127.0.0.1:10800  hello
110  S->C  127.0.0.1:53556 -> 127.0.0.1:10800  hello
112  C->S  127.0.0.1:53556 -> 127.0.0.1:10800  proof
113  S->C  127.0.0.1:53556 -> 127.0.0.1:10800  proof
114  C->S  127.0.0.1:53556 -> 127.0.0.1:10800  702 Get Tracker Server List
115  S->C  127.0.0.1:53556 -> 127.0.0.1:10800  703 Tracker Server List (reply)
122  C->S  127.0.0.1:53572 -> 127.0.0.1:10800  hello
124  S->C  127.0.0.1:53572 -> 127.0.0.1:10800  hello
126  C->S  127.0.0.1:53572 -> 127.0.0.1:10800  proof
127  S->C  127.0.0.1:53572 -> 127.0.0.1:10800  proof
128  C->S  127.0.0.1:53572 -> 127.0.0.1:10800  720 Get TrackerServ Statistics
129  S->C  127.0.0.1:53572 -> 127.0.0.1:10800  721 TrackerServ Statistics (reply)
136  C->S  127.0.0.1:53576 -> 127.0.0.1:10800  hello
138  S->C  127.0.0.1:53576 -> 127.0.0.1:10800  hello
140  C->S  127.0.0.1:53576 -> 127.0.0.1:10800  proof
141  S->C  127.0.0.1:53576 -> 127.0.0.1:10800  proof
141  S->C  127.0.0.1:53576 -> 127.0.0.1:10800  stopped: no candidate key matches the client's proof; try --password
148  C->S  127.0.0.1:53590 -> 127.0.0.1:10800  hello
150  S->C  127.0.0.1:53590 -> 127.0.0.1:10800  hello
152  C->S  127.0.0.1:53590 -> 127.0.0.1:10800  proof
153  S->C  127.0.0.1:53590 -> 127.0.0.1:10800  proof
154  C->S  127.0.0.1:53590 -> 127.0.0.1:10800  702 Get Tracker Server List
155  S->C  127.0.0.1:53590 -> 127.0.0.1:10800  703 Tracker Server List (reply)
```
