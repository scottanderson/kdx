# Scenario: linux-text-encoding

- Date: 2026-10-12T06:25Z to 06:38Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Client: Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`, with
  `LANG=C.UTF-8`
- Tools: `kdx` and `kdx-probe`. `kdx` ran as `lab/kdx-lab run target/debug/kdx`
  with the arguments in the steps.
- Server state: the server from linux-accounts-folder-access, with admin /
  `lab-only-pw!1` and peer / `lab-peer-pw!1`. `Bases/Default/lab-utf8/` holds
  `caf\xc3\xa9.txt` (UTF-8 é), `caf\x8e.txt` and `it\xd5s.txt` (Mac Roman é and
  ’), `\xe6\x97\xa5\xe6\x9c\xac.txt` (日本), and `emoji-\xf0\x9f\x98\x80.txt` (😀).
  The client's folder holds `na\xc3\xafve-\xc3\xbc.txt` (naïve-ü).
- Decode: `kdx-dissect captures/linux-text-encoding.pcapng --password
  'lab-only-pw!1' --password 'lab-peer-pw!1'`

Test text: `café ’ — 日本 😀`, 25 bytes in UTF-8.

## Steps

1. `kdx listen` as peer, nick `peer` (port 37678, user 1), joined Public
   Chat (202 at 16).
2. The client connected as admin, nick `lab-linux` (port 40504, user 2).
3. Files → `lab-utf8` (401 at 41). Downloaded the two `café` files: the
   UTF-8 one (412 at 52, port 46818) and the Mac Roman one (412 at 71, port
   39198).
4. Uploaded `naïve-ü.txt` into `lab-utf8` (415 at 90, port 57826).
5. New Folder in `lab-utf8` named `dossier-é-日本` (402 at 103, Status at
   106, 401 at 108).
6. Public chat: sent the test text (207 at 118; 208 at 119 to peer, 121 to
   the client).
7. `kdx say` as peer, nick `peer-utf8`, sent `utf8: ` + the test text (user
   6, port 41902; 207 at 148, 208 at 151). `kdx-probe` as peer, nick
   `peer-mac`, sent `mac: caf\x8e \xd5 \xd1` (user 7, port 41904; 207 at
   192, 208 at 195). `kdx say` ran once more by mistake (user 8, port 54588;
   208 at 234).
8. Private message to peer with the test text (300 at 249, 301 at 250).
   Replies: `kdx msg` as `peer-utf8` (user 9, 301 at 274) and `kdx-probe` 300
   as `peer-mac` (user 10, 301 at 302). The two `kdx-probe` commands:

   <!-- nowrap -->
   ```sh
   lab/kdx-lab run target/debug/kdx-probe --login peer --password 'lab-peer-pw!1' --nick peer-mac 202:0000000100000000 207:0000000100000000000000006d61633a206361668e20d520d1
   lab/kdx-lab run target/debug/kdx-probe --login peer --password 'lab-peer-pw!1' --nick peer-mac 300:000000020000000000000000000000006d61633a206361668e20d520d1
   ```

9. News: posted the test text as subject and body (611 at 319, 613 at 322,
   610 at 325).
10. Settings → Identity: nick `Zoë-日本` (100 at 327, 102 at 330). Quit.

## Observations

- Every text field is bytes from end to end. The client sends what it
  types as UTF-8 (207 at 118, 300 at 249, 611 at 319, 100 at 327, 402 at
  103, 415 at 90), and the server stores and relays the bytes unchanged
  (208, 301, 610, 102, and the names on disk). Lengths count bytes: the
  test text has length 0x19 in 611.
- The 401 at 41 sends names as the bytes on disk, in directory order. Both
  `café` files are listed and each 412 names its own file; the client
  saves the downloads under the same bytes (`caf\xc3\xa9.txt`,
  `caf\x8e.txt`).
- The client shows text as UTF-8. `é ’ —` in UTF-8 show right, in the file
  list, chat, and PMs. Invalid UTF-8 shows as boxes: `mac: caf\x8e \xd5
  \xd1` shows as `mac: caf⊠ ⊠⊠` (195, 302), because the 0xd5 lead byte
  uses up the space after it. 日本 and 😀 show as boxes too, one per
  character, likely missing glyphs in the client's font.
- The server log writes names raw: `Download "caf\x8e.txt"`, `Upload
  "naïve-ü.txt"`, `Set Name: <Zoë-日本>`.

## Inventory

```
4  C->S  127.0.0.1:37678 -> 127.0.0.1:10700  hello
6  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  hello
8  C->S  127.0.0.1:37678 -> 127.0.0.1:10700  proof
9  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  proof
10  C->S  127.0.0.1:37678 -> 127.0.0.1:10700  100 Set Identity
11  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  101 User List
12  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  105 Server Info
13  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  107 Server Greeting
14  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  106 Server Icon
16  C->S  127.0.0.1:37678 -> 127.0.0.1:10700  202 Join Chat
17  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  203 Chat Window Info (reply)
22  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  hello
24  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  hello
26  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  proof
27  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  proof
28  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  100 Set Identity
29  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  101 User List
30  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  105 Server Info
31  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  107 Server Greeting
33  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  106 Server Icon
35  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  103 User Joined
37  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  400 Get File List
38  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  401 File List (reply)
40  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  400 Get File List
41  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  401 File List (reply)
46  C->S  127.0.0.1:46818 -> 127.0.0.1:10700  hello
48  S->C  127.0.0.1:46818 -> 127.0.0.1:10700  hello
50  C->S  127.0.0.1:46818 -> 127.0.0.1:10700  proof
51  S->C  127.0.0.1:46818 -> 127.0.0.1:10700  proof
52  C->S  127.0.0.1:46818 -> 127.0.0.1:10700  412 Download File
53  S->C  127.0.0.1:46818 -> 127.0.0.1:10700  413 Download File (R) (reply)
54  S->C  127.0.0.1:46818 -> 127.0.0.1:10700  414 Download File (D) data header, 10 bytes
57  S->C  127.0.0.1:46818 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
65  C->S  127.0.0.1:39198 -> 127.0.0.1:10700  hello
67  S->C  127.0.0.1:39198 -> 127.0.0.1:10700  hello
69  C->S  127.0.0.1:39198 -> 127.0.0.1:10700  proof
70  S->C  127.0.0.1:39198 -> 127.0.0.1:10700  proof
71  C->S  127.0.0.1:39198 -> 127.0.0.1:10700  412 Download File
72  S->C  127.0.0.1:39198 -> 127.0.0.1:10700  413 Download File (R) (reply)
73  S->C  127.0.0.1:39198 -> 127.0.0.1:10700  414 Download File (D) data header, 9 bytes
76  S->C  127.0.0.1:39198 -> 127.0.0.1:10700  414 Download File (D) data header, 0 bytes
84  C->S  127.0.0.1:57826 -> 127.0.0.1:10700  hello
86  S->C  127.0.0.1:57826 -> 127.0.0.1:10700  hello
88  C->S  127.0.0.1:57826 -> 127.0.0.1:10700  proof
89  S->C  127.0.0.1:57826 -> 127.0.0.1:10700  proof
90  C->S  127.0.0.1:57826 -> 127.0.0.1:10700  415 Upload File
91  S->C  127.0.0.1:57826 -> 127.0.0.1:10700  416 Upload File (R) (reply)
92  C->S  127.0.0.1:57826 -> 127.0.0.1:10700  417 Upload File (D) data header, 10 bytes
94  C->S  127.0.0.1:57826 -> 127.0.0.1:10700  417 Upload File (D) data header, 0 bytes
96  S->C  127.0.0.1:57826 -> 127.0.0.1:10700  418 Upload File (C)
100  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  1106 Get Folder Access List
101  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  1107 Folder Access List (reply)
103  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  402 Create Folder
104  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  400 Get File List
106  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  1 Status (reply)
108  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  401 File List (reply)
110  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  214 Get Chat List
111  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  215 Chat List (reply)
113  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  202 Join Chat
114  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  203 Chat Window Info (reply)
116  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  205 Chat User Joined
118  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  207 Send Chat Text
119  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  208 Receive Chat Text
121  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  208 Receive Chat Text
126  C->S  127.0.0.1:41902 -> 127.0.0.1:10700  hello
128  S->C  127.0.0.1:41902 -> 127.0.0.1:10700  hello
130  C->S  127.0.0.1:41902 -> 127.0.0.1:10700  proof
131  S->C  127.0.0.1:41902 -> 127.0.0.1:10700  proof
132  C->S  127.0.0.1:41902 -> 127.0.0.1:10700  100 Set Identity
133  S->C  127.0.0.1:41902 -> 127.0.0.1:10700  101 User List
134  S->C  127.0.0.1:41902 -> 127.0.0.1:10700  105 Server Info
135  S->C  127.0.0.1:41902 -> 127.0.0.1:10700  107 Server Greeting
137  S->C  127.0.0.1:41902 -> 127.0.0.1:10700  106 Server Icon
138  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  103 User Joined
140  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  103 User Joined
142  C->S  127.0.0.1:41902 -> 127.0.0.1:10700  202 Join Chat
143  S->C  127.0.0.1:41902 -> 127.0.0.1:10700  203 Chat Window Info (reply)
144  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  205 Chat User Joined
146  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  205 Chat User Joined
148  C->S  127.0.0.1:41902 -> 127.0.0.1:10700  207 Send Chat Text
149  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  208 Receive Chat Text
151  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  208 Receive Chat Text
153  S->C  127.0.0.1:41902 -> 127.0.0.1:10700  208 Receive Chat Text
154  C->S  127.0.0.1:41902 -> 127.0.0.1:10700  204 Leave Chat
156  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  206 Chat User Departed
158  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  206 Chat User Departed
162  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  104 User Departed
164  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  104 User Departed
169  C->S  127.0.0.1:41904 -> 127.0.0.1:10700  hello
171  S->C  127.0.0.1:41904 -> 127.0.0.1:10700  hello
173  C->S  127.0.0.1:41904 -> 127.0.0.1:10700  proof
174  S->C  127.0.0.1:41904 -> 127.0.0.1:10700  proof
175  C->S  127.0.0.1:41904 -> 127.0.0.1:10700  100 Set Identity
176  S->C  127.0.0.1:41904 -> 127.0.0.1:10700  101 User List
177  S->C  127.0.0.1:41904 -> 127.0.0.1:10700  105 Server Info
178  S->C  127.0.0.1:41904 -> 127.0.0.1:10700  107 Server Greeting
179  S->C  127.0.0.1:41904 -> 127.0.0.1:10700  106 Server Icon
180  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  103 User Joined
183  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  103 User Joined
185  C->S  127.0.0.1:41904 -> 127.0.0.1:10700  202 Join Chat
186  S->C  127.0.0.1:41904 -> 127.0.0.1:10700  203 Chat Window Info (reply)
187  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  205 Chat User Joined
189  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  205 Chat User Joined
192  C->S  127.0.0.1:41904 -> 127.0.0.1:10700  207 Send Chat Text
193  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  208 Receive Chat Text
195  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  208 Receive Chat Text
197  S->C  127.0.0.1:41904 -> 127.0.0.1:10700  208 Receive Chat Text
202  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  104 User Departed
204  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  104 User Departed
209  C->S  127.0.0.1:54588 -> 127.0.0.1:10700  hello
211  S->C  127.0.0.1:54588 -> 127.0.0.1:10700  hello
213  C->S  127.0.0.1:54588 -> 127.0.0.1:10700  proof
214  S->C  127.0.0.1:54588 -> 127.0.0.1:10700  proof
215  C->S  127.0.0.1:54588 -> 127.0.0.1:10700  100 Set Identity
216  S->C  127.0.0.1:54588 -> 127.0.0.1:10700  101 User List
217  S->C  127.0.0.1:54588 -> 127.0.0.1:10700  105 Server Info
218  S->C  127.0.0.1:54588 -> 127.0.0.1:10700  107 Server Greeting
220  S->C  127.0.0.1:54588 -> 127.0.0.1:10700  106 Server Icon
221  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  103 User Joined
223  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  103 User Joined
225  C->S  127.0.0.1:54588 -> 127.0.0.1:10700  202 Join Chat
226  S->C  127.0.0.1:54588 -> 127.0.0.1:10700  203 Chat Window Info (reply)
227  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  205 Chat User Joined
229  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  205 Chat User Joined
231  C->S  127.0.0.1:54588 -> 127.0.0.1:10700  207 Send Chat Text
232  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  208 Receive Chat Text
234  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  208 Receive Chat Text
236  S->C  127.0.0.1:54588 -> 127.0.0.1:10700  208 Receive Chat Text
237  C->S  127.0.0.1:54588 -> 127.0.0.1:10700  204 Leave Chat
239  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  206 Chat User Departed
241  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  206 Chat User Departed
245  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  104 User Departed
247  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  104 User Departed
249  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  300 Send Private Message
250  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  301 Incoming Private Message
256  C->S  127.0.0.1:58608 -> 127.0.0.1:10700  hello
258  S->C  127.0.0.1:58608 -> 127.0.0.1:10700  hello
260  C->S  127.0.0.1:58608 -> 127.0.0.1:10700  proof
261  S->C  127.0.0.1:58608 -> 127.0.0.1:10700  proof
262  C->S  127.0.0.1:58608 -> 127.0.0.1:10700  100 Set Identity
263  S->C  127.0.0.1:58608 -> 127.0.0.1:10700  101 User List
264  S->C  127.0.0.1:58608 -> 127.0.0.1:10700  105 Server Info
265  S->C  127.0.0.1:58608 -> 127.0.0.1:10700  107 Server Greeting
266  S->C  127.0.0.1:58608 -> 127.0.0.1:10700  106 Server Icon
267  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  103 User Joined
270  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  103 User Joined
272  C->S  127.0.0.1:58608 -> 127.0.0.1:10700  300 Send Private Message
274  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  301 Incoming Private Message
278  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  104 User Departed
280  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  104 User Departed
285  C->S  127.0.0.1:58622 -> 127.0.0.1:10700  hello
287  S->C  127.0.0.1:58622 -> 127.0.0.1:10700  hello
289  C->S  127.0.0.1:58622 -> 127.0.0.1:10700  proof
290  S->C  127.0.0.1:58622 -> 127.0.0.1:10700  proof
291  C->S  127.0.0.1:58622 -> 127.0.0.1:10700  100 Set Identity
292  S->C  127.0.0.1:58622 -> 127.0.0.1:10700  101 User List
293  S->C  127.0.0.1:58622 -> 127.0.0.1:10700  105 Server Info
294  S->C  127.0.0.1:58622 -> 127.0.0.1:10700  107 Server Greeting
295  S->C  127.0.0.1:58622 -> 127.0.0.1:10700  106 Server Icon
296  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  103 User Joined
299  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  103 User Joined
301  C->S  127.0.0.1:58622 -> 127.0.0.1:10700  300 Send Private Message
302  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  301 Incoming Private Message
308  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  104 User Departed
310  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  104 User Departed
312  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  605 Get Newsgroup List
314  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  606 Newsgroup List (reply)
316  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  607 Get News Messages
317  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  608 News Messages (reply)
319  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  611 Post News Message
320  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  613 News Message Posted
322  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  613 News Message Posted
324  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  609 Get News Message
325  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  610 News Message (reply)
327  C->S  127.0.0.1:40504 -> 127.0.0.1:10700  100 Set Identity
328  S->C  127.0.0.1:37678 -> 127.0.0.1:10700  102 User Changed
330  S->C  127.0.0.1:40504 -> 127.0.0.1:10700  102 User Changed
```
