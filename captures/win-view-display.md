# Scenario: win-view-display

- Date: 2026-10-13T03:23Z to 03:27Z
- Server: Server 1.600 for Windows, sha256
  `bc121d47c7f5e408cd5cffbbfaa4bf087b52e59dafa7ba01b8552464dc33ba58`, under Wine
- Client: Client 1.620 beta 5 for Linux, sha256
  `e7189c55b67a89f35edfdf09570a1d55a096b198579b8633f3adfa50f9d13961`
- Tools: `kdx`, run as `lab/kdx-lab run target/debug/kdx` with the arguments in
  step 2
- Server state: fresh, set up in the first-run dialog with admin /
  `lab-only-pw!1` and guest access allowed
- Decode: `kdx-dissect captures/win-view-display.pcapng --password
  'lab-only-pw!1'`

## Steps

1. `lab/kdx-lab server win -d`; the first-run "creating a new Accounts
   database" dialog was filled in with xdotool and saved.
2. `kdx who --login admin` (lists `kdx-rs`), `kdx chats` as guest (Public
   Chat, Voice Chat), and `kdx who --login admin` with a wrong password
   (handshake rejected with `Other(1)`). The setup dialog stayed on screen;
   saving it again made the server show "There was an error while trying
   to listen on the port", but the first listener kept running. One more
   `kdx who --login admin` (port 48116) confirmed it.
3. The GUI client connected to 127.0.0.1 as admin (port 52144, user 5).
4. Commands → 127.0.0.1 → View/Control Display. The client opened a
   transfer connection (port 36564) and sent 900 (frame 105).
5. Moved the mouse over the view, clicked once (904 kind 1 and 2, frames
   308, 310), and typed `abc` (905, frames 312–322).
6. Closed the View/Control Display window (FIN at frame 420).

## Observations

- No 901 went on the wire; closing the window closed the transfer
  connection.
- 902 flags were 1: admin may control the display.
- Wine's screen is black, 3840×2160. The only 903 (frame 108) is the full
  first frame: 253 runs of 0x7fff black pixels and one of 0x10fd. The
  screen never changed, so no later 903 came, even after the click and
  keys.
- 904 sent button 1 for down and up, 0 for moves; the field at 0x08 was
  always 0.
- 905 key down carries the character at 0x04 (0x61) and a key code at
  0x06 (0x04 for `a`); key up is all zero but the kind.

## Inventory

```
24  C->S  127.0.0.1:34132 -> 127.0.0.1:10700  hello
26  S->C  127.0.0.1:34132 -> 127.0.0.1:10700  hello
28  C->S  127.0.0.1:34132 -> 127.0.0.1:10700  proof
29  S->C  127.0.0.1:34132 -> 127.0.0.1:10700  proof
30  C->S  127.0.0.1:34132 -> 127.0.0.1:10700  100 Set Identity
31  S->C  127.0.0.1:34132 -> 127.0.0.1:10700  101 User List
32  S->C  127.0.0.1:34132 -> 127.0.0.1:10700  105 Server Info
40  C->S  127.0.0.1:34142 -> 127.0.0.1:10700  hello
42  S->C  127.0.0.1:34142 -> 127.0.0.1:10700  hello
44  C->S  127.0.0.1:34142 -> 127.0.0.1:10700  proof
45  S->C  127.0.0.1:34142 -> 127.0.0.1:10700  proof
46  C->S  127.0.0.1:34142 -> 127.0.0.1:10700  100 Set Identity
47  S->C  127.0.0.1:34142 -> 127.0.0.1:10700  101 User List
48  S->C  127.0.0.1:34142 -> 127.0.0.1:10700  105 Server Info
50  C->S  127.0.0.1:34142 -> 127.0.0.1:10700  214 Get Chat List
51  S->C  127.0.0.1:34142 -> 127.0.0.1:10700  215 Chat List (reply)
58  C->S  127.0.0.1:34156 -> 127.0.0.1:10700  hello
60  S->C  127.0.0.1:34156 -> 127.0.0.1:10700  hello
62  C->S  127.0.0.1:34156 -> 127.0.0.1:10700  proof
63  S->C  127.0.0.1:34156 -> 127.0.0.1:10700  proof
63  S->C  127.0.0.1:34156 -> 127.0.0.1:10700  stopped: no candidate key matches the client's proof; try --password
70  C->S  127.0.0.1:48116 -> 127.0.0.1:10700  hello
72  S->C  127.0.0.1:48116 -> 127.0.0.1:10700  hello
74  C->S  127.0.0.1:48116 -> 127.0.0.1:10700  proof
75  S->C  127.0.0.1:48116 -> 127.0.0.1:10700  proof
76  C->S  127.0.0.1:48116 -> 127.0.0.1:10700  100 Set Identity
77  S->C  127.0.0.1:48116 -> 127.0.0.1:10700  101 User List
78  S->C  127.0.0.1:48116 -> 127.0.0.1:10700  105 Server Info
86  C->S  127.0.0.1:52144 -> 127.0.0.1:10700  hello
88  S->C  127.0.0.1:52144 -> 127.0.0.1:10700  hello
90  C->S  127.0.0.1:52144 -> 127.0.0.1:10700  proof
91  S->C  127.0.0.1:52144 -> 127.0.0.1:10700  proof
92  C->S  127.0.0.1:52144 -> 127.0.0.1:10700  100 Set Identity
93  S->C  127.0.0.1:52144 -> 127.0.0.1:10700  101 User List
94  S->C  127.0.0.1:52144 -> 127.0.0.1:10700  105 Server Info
99  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  hello
101  S->C  127.0.0.1:36564 -> 127.0.0.1:10700  hello
103  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  proof
104  S->C  127.0.0.1:36564 -> 127.0.0.1:10700  proof
105  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  900 Open View Display
107  S->C  127.0.0.1:36564 -> 127.0.0.1:10700  902 View Display Params
108  S->C  127.0.0.1:36564 -> 127.0.0.1:10700  903 View Display Update
110  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
112  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
114  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
116  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
118  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
120  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
122  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
124  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
126  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
128  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
130  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
132  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
134  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
136  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
137  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
139  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
140  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
142  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
143  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
145  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
146  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
148  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
149  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
151  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
152  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
154  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
155  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
157  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
158  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
160  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
161  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
163  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
164  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
166  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
167  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
169  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
170  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
172  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
173  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
175  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
176  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
178  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
179  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
181  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
182  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
184  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
185  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
187  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
188  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
190  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
191  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
193  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
194  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
196  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
197  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
199  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
200  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
202  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
203  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
205  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
206  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
208  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
209  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
211  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
212  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
214  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
215  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
217  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
218  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
220  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
221  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
223  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
225  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
227  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
229  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
231  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
233  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
235  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
237  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
239  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
241  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
243  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
245  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
247  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
249  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
251  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
253  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
255  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
257  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
259  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
260  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
262  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
263  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
265  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
266  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
268  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
269  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
271  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
272  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
274  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
276  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
278  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
280  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
282  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
284  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
286  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
288  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
290  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
292  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
294  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
296  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
298  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
300  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
302  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
304  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
306  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
307  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
308  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
310  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
312  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  905 View Display Keyboard
314  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  905 View Display Keyboard
316  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  905 View Display Keyboard
318  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  905 View Display Keyboard
320  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  905 View Display Keyboard
322  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  905 View Display Keyboard
324  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
326  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
328  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
330  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
332  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
334  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
336  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
338  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
340  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
342  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
344  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
346  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
348  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
350  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
352  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
354  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
356  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
358  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
359  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
361  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
362  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
364  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
365  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
367  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
368  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
370  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
371  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
373  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
374  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
376  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
377  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
379  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
380  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
382  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
383  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
385  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
386  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
388  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
389  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
391  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
392  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
394  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
395  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
397  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
398  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
400  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
401  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
403  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
404  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
406  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
407  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
409  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
410  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
412  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
413  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
415  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
416  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
418  C->S  127.0.0.1:36564 -> 127.0.0.1:10700  904 View Display Mouse
```
