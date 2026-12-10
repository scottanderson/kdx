# Scenario: linux-dcc-voice-failed

- Date: 2026-10-13T09:16Z to 09:28Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Client: two copies of Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`: A (`client
  linux`, DCC listener on TCP 10600) and B (`client linux2`, its own state in
  `lab/run/client-linux2/`)
- Server state: the existing `lab/run/server/`, with admin / `lab-only-pw!1`,
  guest access on, and a "Voice Chat" chat
- Decode: `kdx-dissect captures/linux-dcc-voice-failed.pcapng --password
  'lab-only-pw!1'`

The capture follows `.scratch/capture-gaps/issues/07-dcc-voice.md`. The operator
drove both clients; the steps below are read back from the traffic. The
sandboxes have no sound devices, and in them each client answered the other's
1002 with "Operation is unimplemented. (ID 1/4 @ S101)", so no 1003 Voice Data
flows. The voice call failed; a capture in which voice works should be named
`linux-dcc-voice`.

## Steps

1. Frames 1-11: in B, Connect, Type "Client", `127.0.0.1:10600`, login `admin`
   with `lab-only-pw!1`.
2. Frames 13-28, 44-45: the same with an empty login. B sends a private message
   "dcc message body" (frame 28).
3. Frames 30-42: in B, Voice Chat on the DCC connection, while A's Voice
   Controls window is closed.
4. Frames 47-80: A logs in to the server as `admin` and joins "Voice Chat".
5. B restarts with its DCC port set to 10601. That wasn't needed: B calls A, so
   B's own listener is never used.
6. Frames 82-141: B logs in to the server as guest and joins "Voice Chat" with
   Voice Controls open in both; B calls A.
7. Frames 144-158: B leaves and joins again, then leaves.

## Observations

- Frames 1-11: A rejects a DCC login with a name: its proof (frame 9) has status
  1, and its auth is 4 bytes followed by zeros.
- Frames 13-28: the empty login opens a primary connection. Each side sends 117
  SKPK then 100 Set Identity. The SKPKs carry DCC port 10600 (0x2968) and
  version 0x0654; A's connection ID is 2, B's is 4. Each client numbers its own
  connections.
- Frames 30-42: B logs in as `00 00000002` with A's SKPK key K, and A's proof
  matches with K. B sends 1000; A answers 1001 with 0x00640007, and B closes.
- Frames 71-72: A, alone in the chat, gets an empty 223.
- Frames 108-109, 153-155: B gets a 223 with one entry, A's `127.0.0.1:10600`.
- Frames 110-123: B opens a new primary to A right after the 223. B's SKPK
  (frame 122) carries port 10601 (0x2969).
- Frames 125-141: B logs in as `00 00000004` with A's key K, sends 1000; A
  answers 1001 with 0 and both send 1002: 11025 Hz (0x2b11), `ADPC`, buffer 500
  ms (0x01f4), 1 channel, 16 bits. Each answers the other's 1002 with status
  0x10004 (unimplemented).
- Frames 148-155: the second join makes no new DCC connection; the first ones
  are still open.

## Inventory

```
4  C->S  127.0.0.1:44420 -> 127.0.0.1:10600  hello
6  S->C  127.0.0.1:44420 -> 127.0.0.1:10600  hello
8  C->S  127.0.0.1:44420 -> 127.0.0.1:10600  proof
9  S->C  127.0.0.1:44420 -> 127.0.0.1:10600  proof
16  C->S  127.0.0.1:45702 -> 127.0.0.1:10600  hello
18  S->C  127.0.0.1:45702 -> 127.0.0.1:10600  hello
20  C->S  127.0.0.1:45702 -> 127.0.0.1:10600  proof
21  S->C  127.0.0.1:45702 -> 127.0.0.1:10600  proof
22  S->C  127.0.0.1:45702 -> 127.0.0.1:10600  117 SKPK
23  S->C  127.0.0.1:45702 -> 127.0.0.1:10600  100 Set Identity
25  C->S  127.0.0.1:45702 -> 127.0.0.1:10600  117 SKPK
26  C->S  127.0.0.1:45702 -> 127.0.0.1:10600  100 Set Identity
28  C->S  127.0.0.1:45702 -> 127.0.0.1:10600  300 Send Private Message
33  C->S  127.0.0.1:50606 -> 127.0.0.1:10600  hello
35  S->C  127.0.0.1:50606 -> 127.0.0.1:10600  hello
37  C->S  127.0.0.1:50606 -> 127.0.0.1:10600  proof
38  S->C  127.0.0.1:50606 -> 127.0.0.1:10600  proof
39  C->S  127.0.0.1:50606 -> 127.0.0.1:10600  1000 Start Voice
40  S->C  127.0.0.1:50606 -> 127.0.0.1:10600  1001 Start Voice (R) (reply)
50  C->S  127.0.0.1:46590 -> 127.0.0.1:10700  hello
52  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  hello
54  C->S  127.0.0.1:46590 -> 127.0.0.1:10700  proof
55  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  proof
56  C->S  127.0.0.1:46590 -> 127.0.0.1:10700  100 Set Identity
57  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  101 User List
58  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  105 Server Info
59  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  107 Server Greeting
61  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  106 Server Icon
63  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  103 User Joined
65  C->S  127.0.0.1:46590 -> 127.0.0.1:10700  214 Get Chat List
66  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  215 Chat List (reply)
68  C->S  127.0.0.1:46590 -> 127.0.0.1:10700  202 Join Chat
69  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  203 Chat Window Info (reply)
71  C->S  127.0.0.1:46590 -> 127.0.0.1:10700  222 Get Chat DCC Addresses
72  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  223 Chat DCC Addresses (reply)
74  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  205 Chat User Joined
76  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  208 Receive Chat Text
78  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  102 User Changed
80  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  104 User Departed
85  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  hello
87  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  hello
89  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  proof
90  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  proof
91  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  100 Set Identity
92  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  101 User List
93  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  105 Server Info
95  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  107 Server Greeting
96  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  106 Server Icon
97  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  103 User Joined
100  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  214 Get Chat List
101  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  215 Chat List (reply)
103  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  202 Join Chat
104  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  203 Chat Window Info (reply)
106  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  205 Chat User Joined
108  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  222 Get Chat DCC Addresses
109  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  223 Chat DCC Addresses (reply)
113  C->S  127.0.0.1:39968 -> 127.0.0.1:10600  hello
115  S->C  127.0.0.1:39968 -> 127.0.0.1:10600  hello
117  C->S  127.0.0.1:39968 -> 127.0.0.1:10600  proof
118  S->C  127.0.0.1:39968 -> 127.0.0.1:10600  proof
119  S->C  127.0.0.1:39968 -> 127.0.0.1:10600  117 SKPK
120  S->C  127.0.0.1:39968 -> 127.0.0.1:10600  100 Set Identity
122  C->S  127.0.0.1:39968 -> 127.0.0.1:10600  117 SKPK
123  C->S  127.0.0.1:39968 -> 127.0.0.1:10600  100 Set Identity
128  C->S  127.0.0.1:39972 -> 127.0.0.1:10600  hello
130  S->C  127.0.0.1:39972 -> 127.0.0.1:10600  hello
132  C->S  127.0.0.1:39972 -> 127.0.0.1:10600  proof
133  S->C  127.0.0.1:39972 -> 127.0.0.1:10600  proof
134  C->S  127.0.0.1:39972 -> 127.0.0.1:10600  1000 Start Voice
135  S->C  127.0.0.1:39972 -> 127.0.0.1:10600  1001 Start Voice (R) (reply)
136  S->C  127.0.0.1:39972 -> 127.0.0.1:10600  1002 Set Voice Format
138  C->S  127.0.0.1:39972 -> 127.0.0.1:10600  1002 Set Voice Format
139  C->S  127.0.0.1:39972 -> 127.0.0.1:10600  1 Status (reply)
141  S->C  127.0.0.1:39972 -> 127.0.0.1:10600  1 Status (reply)
144  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  204 Leave Chat
145  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  206 Chat User Departed
148  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  202 Join Chat
150  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  203 Chat Window Info (reply)
152  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  205 Chat User Joined
153  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  222 Get Chat DCC Addresses
155  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  223 Chat DCC Addresses (reply)
157  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  204 Leave Chat
158  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  206 Chat User Departed
161  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  505 Get Account Class List
163  C->S  127.0.0.1:43114 -> 127.0.0.1:10700  218 Get Chat
165  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  1 Status (reply)
167  S->C  127.0.0.1:43114 -> 127.0.0.1:10700  1 Status (reply)
169  C->S  127.0.0.1:46590 -> 127.0.0.1:10700  108 Ping
170  S->C  127.0.0.1:46590 -> 127.0.0.1:10700  109 Pong (reply)
```
