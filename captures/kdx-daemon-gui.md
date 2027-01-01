# Scenario: kdx-daemon-gui

- Date: 2027-01-01T21:42Z to 21:44Z
- Server: `kdx-daemon`, run with `lab/kdx-lab run`
- Client: Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`, driven
  with `xdotool` on a private display
- Tools: `kdx-daemon`, `kdx`
- Server state: fresh, with admin / `lab-only-pw!1`; step 8 adds
  `lab-peer` / `lab-peer-pw!1`
- Decode: `kdx-dissect captures/kdx-daemon-gui.pcapng --password
  'lab-only-pw!1' --password 'lab-peer-pw!1'`

## Steps

1. Made `kdx-gui-up.bin` from 100000 random bytes, then started the server and
   a second user, and uploaded the file (frames 1 to 56):

   <!-- nowrap -->
   ```sh
   export KDX_ADMIN_PASSWORD='lab-only-pw!1' KDX_PASSWORD='lab-only-pw!1'
   lab/kdx-lab run target/debug/kdx-daemon --data lab/run/kdx-daemon --name 'Lab Server' \
     --description 'kdx-daemon in the lab' --greeting 'Welcome to the lab.'
   lab/kdx-lab run target/debug/kdx listen --login admin --nick cli-peer
   lab/kdx-lab run target/debug/kdx put --login admin lab/run/kdx-gui-up.bin 'Uploads [UL]'
   ```

2. Started the client with
   `KDX_LAB_X_SOCKET=/tmp/kdxwork/x11/X99 lab/kdx-lab client linux`, and logged
   in to `127.0.0.1` as admin (port 42546, frames 66 to 75).
3. Opened the file browser, the news, and the chat list, and joined Public
   Chat (80 to 90).
4. Read the news, posted "From the GUI" with two lines, and chatted (94 to
   108).
5. Chatted and posted from the CLI (113 to 187):

   ```sh
   lab/kdx-lab run target/debug/kdx say --login admin 'hello from kdx'
   lab/kdx-lab run target/debug/kdx post --login admin 1 'From kdx' \
     $'First line.\nSecond line.'
   ```

6. In the client, opened Uploads, downloaded `kdx-gui-up.bin` (195 to 207),
   uploaded `upload.txt` (215 to 227), and made "New Folder" (237).
7. Sent a private message to `cli-peer` (244), set the topic (248), and added
   " Renamed" to the server's name in Server Settings (254 to 258).
8. Created the account `lab-peer` (260 to 269), and logged in with it (274 to
   294):

   <!-- nowrap -->
   ```sh
   KDX_PASSWORD='lab-peer-pw!1' lab/kdx-lab run target/debug/kdx who --login lab-peer
   ```

9. Opened and closed the Connection Monitor and the Server History (296 to
   307), disconnected `cli-peer` (309), and deleted `upload.txt` (320).
10. Stopped `kdx-daemon` with SIGINT, and started it again on the same data:

    ```sh
    lab/kdx-lab run target/debug/kdx-daemon --data lab/run/kdx-daemon
    ```

11. Logged in from the client as `lab-peer` (port 37566, 333 to 343), and
    opened the file browser and the news (345 to 352).

## Observations

- The client works against `kdx-daemon` in every step above. Its windows
  showed the users, the chat, the topic, the files, and the history.
- The download and the upload each gave a file equal to the original.
- The client separates the lines of a news post with LF (97). It also shows
  LF as a line end in posts from `kdx` (178) and from the server.
- The account, the news, and the greeting were still there after the restart.
- In another run without a capture, the client got "Operation is unsupported"
  for the Process Monitor and for Generate Catalog, which `kdx-daemon` does not
  serve yet.

## Inventory

```
4  C->S  127.0.0.1:49318 -> 127.0.0.1:10700  hello
6  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  hello
8  C->S  127.0.0.1:49318 -> 127.0.0.1:10700  proof
9  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  proof
10  C->S  127.0.0.1:49318 -> 127.0.0.1:10700  100 Set Identity
11  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  101 User List
12  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  105 Server Info
14  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  107 Server Greeting
15  C->S  127.0.0.1:49318 -> 127.0.0.1:10700  202 Join Chat
16  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  203 Chat Window Info (reply)
21  C->S  127.0.0.1:49324 -> 127.0.0.1:10700  hello
23  S->C  127.0.0.1:49324 -> 127.0.0.1:10700  hello
25  C->S  127.0.0.1:49324 -> 127.0.0.1:10700  proof
26  S->C  127.0.0.1:49324 -> 127.0.0.1:10700  proof
27  C->S  127.0.0.1:49324 -> 127.0.0.1:10700  100 Set Identity
28  S->C  127.0.0.1:49324 -> 127.0.0.1:10700  101 User List
29  S->C  127.0.0.1:49324 -> 127.0.0.1:10700  105 Server Info
31  S->C  127.0.0.1:49324 -> 127.0.0.1:10700  107 Server Greeting
32  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  103 User Joined
37  C->S  127.0.0.1:49332 -> 127.0.0.1:10700  hello
39  S->C  127.0.0.1:49332 -> 127.0.0.1:10700  hello
41  C->S  127.0.0.1:49332 -> 127.0.0.1:10700  proof
42  S->C  127.0.0.1:49332 -> 127.0.0.1:10700  proof
43  C->S  127.0.0.1:49332 -> 127.0.0.1:10700  415 Upload File
44  S->C  127.0.0.1:49332 -> 127.0.0.1:10700  416 Upload File (R) (reply)
45  C->S  127.0.0.1:49332 -> 127.0.0.1:10700  417 Upload File (D) data header, 100000 bytes
52  C->S  127.0.0.1:49332 -> 127.0.0.1:10700  417 Upload File (D) data header, 0 bytes
56  S->C  127.0.0.1:49332 -> 127.0.0.1:10700  418 Upload File (C)
61  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  104 User Departed
66  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  hello
68  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  hello
70  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  proof
71  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  proof
72  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  100 Set Identity
73  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  101 User List
74  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  105 Server Info
75  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  107 Server Greeting
77  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  103 User Joined
80  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  400 Get File List
81  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  401 File List (reply)
83  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  605 Get Newsgroup List
84  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  606 Newsgroup List (reply)
86  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  214 Get Chat List
87  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  215 Chat List (reply)
89  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  202 Join Chat
90  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  203 Chat Window Info (reply)
92  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  205 Chat User Joined
94  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  607 Get News Messages
95  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  608 News Messages (reply)
97  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  611 Post News Message
98  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  613 News Message Posted
100  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  613 News Message Posted
102  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  609 Get News Message
103  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  610 News Message (reply)
105  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  207 Send Chat Text
106  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  208 Receive Chat Text
108  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  208 Receive Chat Text
113  C->S  127.0.0.1:34994 -> 127.0.0.1:10700  hello
115  S->C  127.0.0.1:34994 -> 127.0.0.1:10700  hello
117  C->S  127.0.0.1:34994 -> 127.0.0.1:10700  proof
118  S->C  127.0.0.1:34994 -> 127.0.0.1:10700  proof
119  C->S  127.0.0.1:34994 -> 127.0.0.1:10700  100 Set Identity
120  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  103 User Joined
122  S->C  127.0.0.1:34994 -> 127.0.0.1:10700  101 User List
123  S->C  127.0.0.1:34994 -> 127.0.0.1:10700  105 Server Info
124  S->C  127.0.0.1:34994 -> 127.0.0.1:10700  107 Server Greeting
125  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  103 User Joined
128  C->S  127.0.0.1:34994 -> 127.0.0.1:10700  202 Join Chat
129  S->C  127.0.0.1:34994 -> 127.0.0.1:10700  203 Chat Window Info (reply)
130  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  205 Chat User Joined
132  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  205 Chat User Joined
134  C->S  127.0.0.1:34994 -> 127.0.0.1:10700  207 Send Chat Text
135  S->C  127.0.0.1:34994 -> 127.0.0.1:10700  208 Receive Chat Text
136  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  208 Receive Chat Text
138  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  208 Receive Chat Text
140  C->S  127.0.0.1:34994 -> 127.0.0.1:10700  204 Leave Chat
142  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  206 Chat User Departed
143  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  206 Chat User Departed
148  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  104 User Departed
150  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  104 User Departed
155  C->S  127.0.0.1:35004 -> 127.0.0.1:10700  hello
157  S->C  127.0.0.1:35004 -> 127.0.0.1:10700  hello
159  C->S  127.0.0.1:35004 -> 127.0.0.1:10700  proof
160  S->C  127.0.0.1:35004 -> 127.0.0.1:10700  proof
161  C->S  127.0.0.1:35004 -> 127.0.0.1:10700  100 Set Identity
162  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  103 User Joined
164  S->C  127.0.0.1:35004 -> 127.0.0.1:10700  101 User List
165  S->C  127.0.0.1:35004 -> 127.0.0.1:10700  105 Server Info
166  S->C  127.0.0.1:35004 -> 127.0.0.1:10700  107 Server Greeting
167  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  103 User Joined
170  C->S  127.0.0.1:35004 -> 127.0.0.1:10700  611 Post News Message
171  C->S  127.0.0.1:35004 -> 127.0.0.1:10700  115 Get My Address
173  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  613 News Message Posted
174  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  613 News Message Posted
177  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  609 Get News Message
178  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  610 News Message (reply)
179  S->C  127.0.0.1:35004 -> 127.0.0.1:10700  613 News Message Posted
180  S->C  127.0.0.1:35004 -> 127.0.0.1:10700  116 Your Address (reply)
185  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  104 User Departed
187  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  104 User Departed
189  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  400 Get File List
190  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  401 File List (reply)
195  C->S  127.0.0.1:35014 -> 127.0.0.1:10700  hello
197  S->C  127.0.0.1:35014 -> 127.0.0.1:10700  hello
199  C->S  127.0.0.1:35014 -> 127.0.0.1:10700  proof
200  S->C  127.0.0.1:35014 -> 127.0.0.1:10700  proof
201  C->S  127.0.0.1:35014 -> 127.0.0.1:10700  412 Download File
202  S->C  127.0.0.1:35014 -> 127.0.0.1:10700  413 Download File (R) (reply)
203  S->C  127.0.0.1:35014 -> 127.0.0.1:10700  414 Download File (D) data header, 100000 bytes
207  S->C  127.0.0.1:35014 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
215  C->S  127.0.0.1:44716 -> 127.0.0.1:10700  hello
217  S->C  127.0.0.1:44716 -> 127.0.0.1:10700  hello
219  C->S  127.0.0.1:44716 -> 127.0.0.1:10700  proof
220  S->C  127.0.0.1:44716 -> 127.0.0.1:10700  proof
221  C->S  127.0.0.1:44716 -> 127.0.0.1:10700  415 Upload File
222  S->C  127.0.0.1:44716 -> 127.0.0.1:10700  416 Upload File (R) (reply)
223  C->S  127.0.0.1:44716 -> 127.0.0.1:10700  417 Upload File (D) data header, 6 bytes
225  C->S  127.0.0.1:44716 -> 127.0.0.1:10700  417 Upload File (D) data header, 0 bytes
227  S->C  127.0.0.1:44716 -> 127.0.0.1:10700  418 Upload File (C)
231  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  400 Get File List
232  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  401 File List (reply)
234  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  1106 Get Folder Access List
235  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  1107 Folder Access List (reply)
237  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  402 Create Folder
238  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  400 Get File List
240  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  1 Status (reply)
242  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  401 File List (reply)
244  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  300 Send Private Message
245  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  301 Incoming Private Message
248  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  209 Set Chat Topic
250  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  210 Chat Topic Changed
252  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  210 Chat Topic Changed
254  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  170 Get Server Settings
255  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  171 Server Settings Info (reply)
257  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  172 Set Server Settings
258  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  173 Set Server Settings Done (reply)
260  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  505 Get Account Class List
261  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  512 Get Account List
263  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  506 Account Class List (reply)
265  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  513 Account List (reply)
267  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  507 Create Account
269  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  1 Status (reply)
274  C->S  127.0.0.1:38026 -> 127.0.0.1:10700  hello
276  S->C  127.0.0.1:38026 -> 127.0.0.1:10700  hello
278  C->S  127.0.0.1:38026 -> 127.0.0.1:10700  proof
279  S->C  127.0.0.1:38026 -> 127.0.0.1:10700  proof
280  C->S  127.0.0.1:38026 -> 127.0.0.1:10700  100 Set Identity
281  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  103 User Joined
283  S->C  127.0.0.1:38026 -> 127.0.0.1:10700  101 User List
284  S->C  127.0.0.1:38026 -> 127.0.0.1:10700  105 Server Info
285  S->C  127.0.0.1:38026 -> 127.0.0.1:10700  107 Server Greeting
286  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  103 User Joined
292  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  104 User Departed
294  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  104 User Departed
296  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  140 Open Connection Monitor
298  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  142 Get Connection Monitor Info
300  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  143 Connection Monitor Info (reply)
302  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  180 Server History Join
303  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  181 Server History Join (R) (reply)
305  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  182 Server History Leave
307  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  141 Close Connection Monitor
309  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  150 Disconnect User
311  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  1 Status (reply)
313  S->C  127.0.0.1:49318 -> 127.0.0.1:10700  151 Disconnect Message
318  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  104 User Departed
320  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  405 Move To Trash
321  C->S  127.0.0.1:42546 -> 127.0.0.1:10700  400 Get File List
323  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  1 Status (reply)
325  S->C  127.0.0.1:42546 -> 127.0.0.1:10700  401 File List (reply)
333  C->S  127.0.0.1:37566 -> 127.0.0.1:10700  hello
335  S->C  127.0.0.1:37566 -> 127.0.0.1:10700  hello
337  C->S  127.0.0.1:37566 -> 127.0.0.1:10700  proof
338  S->C  127.0.0.1:37566 -> 127.0.0.1:10700  proof
339  C->S  127.0.0.1:37566 -> 127.0.0.1:10700  100 Set Identity
340  S->C  127.0.0.1:37566 -> 127.0.0.1:10700  101 User List
341  S->C  127.0.0.1:37566 -> 127.0.0.1:10700  105 Server Info
343  S->C  127.0.0.1:37566 -> 127.0.0.1:10700  107 Server Greeting
345  C->S  127.0.0.1:37566 -> 127.0.0.1:10700  400 Get File List
346  S->C  127.0.0.1:37566 -> 127.0.0.1:10700  401 File List (reply)
348  C->S  127.0.0.1:37566 -> 127.0.0.1:10700  605 Get Newsgroup List
349  S->C  127.0.0.1:37566 -> 127.0.0.1:10700  606 Newsgroup List (reply)
351  C->S  127.0.0.1:37566 -> 127.0.0.1:10700  607 Get News Messages
352  S->C  127.0.0.1:37566 -> 127.0.0.1:10700  608 News Messages (reply)
```
