# Scenario: kdx-news

- Date: 2026-10-08T23:41Z to 23:46Z
- Server: Server 1.620 for Linux, sha256
  `ad6fba4bdd01dc237abde2b76054e3bbbb43c6d0c79a28d4e0de3b23e546f943`
- Client: none
- Tools: `kdx`. Steps 1 to 8 ran an earlier build, as step 9 says.
- Server state: the server from first-connect, with admin / `lab-only-pw!1`,
  guest access on, and only the default "Welcome" message in group 1
- Decode: `kdx-dissect captures/kdx-news.pcapng --password 'lab-only-pw!1'`

## Steps

Each step is one run of `lab/kdx-lab run target/debug/kdx --login admin
--password 'lab-only-pw!1'` with the step's command, as nick `kdx-rs`. A guest
step runs `lab/kdx-lab run target/debug/kdx --nick guest-rs` instead. A `listen`
run sat in Public Chat during steps 1–2 (nick `listener`) and 9–12 (nick
`listener3`).

1. `post 1 'Hello from kdx-rs'` with the body on standard input. This build
   waited for a reply that never came and was killed; the post was stored.
2. `news`, `news 1`, then a second listener (`listener2`) for steps 3–8.
3. `post 1 'Second post' 'One line, given as an argument.'` (hung the same
   way, killed by a timeout).
4. `news 1 2`.
5. `post 9 'No such group' x`: 1 Status 0x1000c.
6. Guest: `post 1 'Guest post' 'from guest'`: 1 Status 0x10014.
7. Guest: `news 1`, then `delete-news 1 2`: 1 Status 0x10014.
8. `delete-news 1 3`, `delete-news 1 2`, `delete-news 1 2` again (all with the
   old build, so each hung after the request), `news`.
9. With the rebuilt CLI, which follows each post or delete with 115 Get My
   Address: `post 1 'Third post'` from standard input.
10. `news 1`.
11. `delete-news 1 4`.
12. `delete-news 1 4` again, `news`.

The group ended as it started, with only message 1; the server's next
message ID is now 5.

## Observations

- 611 Post News Message and 612 Delete News Message have no reply on
  success, and deleting a missing message has no reply at all.
- 613 News Message Posted reached the poster and the listener; 614 News
  Message Deleted reached everyone, as notifications.
- 608 News Messages permissions were 7 for admin and 4 for guest.

## Inventory

```
4  C->S  127.0.0.1:51510 -> 127.0.0.1:10700  hello
6  S->C  127.0.0.1:51510 -> 127.0.0.1:10700  hello
8  C->S  127.0.0.1:51510 -> 127.0.0.1:10700  proof
9  S->C  127.0.0.1:51510 -> 127.0.0.1:10700  proof
10  C->S  127.0.0.1:51510 -> 127.0.0.1:10700  100 Set Identity
11  S->C  127.0.0.1:51510 -> 127.0.0.1:10700  101 User List
12  S->C  127.0.0.1:51510 -> 127.0.0.1:10700  105 Server Info
14  C->S  127.0.0.1:51510 -> 127.0.0.1:10700  202 Join Chat
15  S->C  127.0.0.1:51510 -> 127.0.0.1:10700  203 Chat Window Info (reply)
20  C->S  127.0.0.1:57242 -> 127.0.0.1:10700  hello
22  S->C  127.0.0.1:57242 -> 127.0.0.1:10700  hello
24  C->S  127.0.0.1:57242 -> 127.0.0.1:10700  proof
25  S->C  127.0.0.1:57242 -> 127.0.0.1:10700  proof
26  C->S  127.0.0.1:57242 -> 127.0.0.1:10700  100 Set Identity
27  S->C  127.0.0.1:57242 -> 127.0.0.1:10700  101 User List
28  S->C  127.0.0.1:57242 -> 127.0.0.1:10700  105 Server Info
29  S->C  127.0.0.1:51510 -> 127.0.0.1:10700  103 User Joined
32  C->S  127.0.0.1:57242 -> 127.0.0.1:10700  611 Post News Message
33  S->C  127.0.0.1:51510 -> 127.0.0.1:10700  613 News Message Posted
35  S->C  127.0.0.1:57242 -> 127.0.0.1:10700  613 News Message Posted
40  S->C  127.0.0.1:57242 -> 127.0.0.1:10700  104 User Departed
48  C->S  127.0.0.1:42656 -> 127.0.0.1:10700  hello
50  S->C  127.0.0.1:42656 -> 127.0.0.1:10700  hello
52  C->S  127.0.0.1:42656 -> 127.0.0.1:10700  proof
53  S->C  127.0.0.1:42656 -> 127.0.0.1:10700  proof
54  C->S  127.0.0.1:42656 -> 127.0.0.1:10700  100 Set Identity
55  S->C  127.0.0.1:42656 -> 127.0.0.1:10700  101 User List
56  S->C  127.0.0.1:42656 -> 127.0.0.1:10700  105 Server Info
58  C->S  127.0.0.1:42656 -> 127.0.0.1:10700  605 Get Newsgroup List
59  S->C  127.0.0.1:42656 -> 127.0.0.1:10700  606 Newsgroup List (reply)
66  C->S  127.0.0.1:42666 -> 127.0.0.1:10700  hello
68  S->C  127.0.0.1:42666 -> 127.0.0.1:10700  hello
70  C->S  127.0.0.1:42666 -> 127.0.0.1:10700  proof
71  S->C  127.0.0.1:42666 -> 127.0.0.1:10700  proof
72  C->S  127.0.0.1:42666 -> 127.0.0.1:10700  100 Set Identity
73  S->C  127.0.0.1:42666 -> 127.0.0.1:10700  101 User List
74  S->C  127.0.0.1:42666 -> 127.0.0.1:10700  105 Server Info
76  C->S  127.0.0.1:42666 -> 127.0.0.1:10700  607 Get News Messages
77  S->C  127.0.0.1:42666 -> 127.0.0.1:10700  608 News Messages (reply)
84  C->S  127.0.0.1:53518 -> 127.0.0.1:10700  hello
86  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  hello
88  C->S  127.0.0.1:53518 -> 127.0.0.1:10700  proof
89  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  proof
90  C->S  127.0.0.1:53518 -> 127.0.0.1:10700  100 Set Identity
91  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  101 User List
92  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  105 Server Info
94  C->S  127.0.0.1:53518 -> 127.0.0.1:10700  202 Join Chat
95  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  203 Chat Window Info (reply)
100  C->S  127.0.0.1:53520 -> 127.0.0.1:10700  hello
102  S->C  127.0.0.1:53520 -> 127.0.0.1:10700  hello
104  C->S  127.0.0.1:53520 -> 127.0.0.1:10700  proof
105  S->C  127.0.0.1:53520 -> 127.0.0.1:10700  proof
106  C->S  127.0.0.1:53520 -> 127.0.0.1:10700  100 Set Identity
107  S->C  127.0.0.1:53520 -> 127.0.0.1:10700  101 User List
108  S->C  127.0.0.1:53520 -> 127.0.0.1:10700  105 Server Info
109  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  103 User Joined
112  C->S  127.0.0.1:53520 -> 127.0.0.1:10700  611 Post News Message
113  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  613 News Message Posted
115  S->C  127.0.0.1:53520 -> 127.0.0.1:10700  613 News Message Posted
120  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  104 User Departed
125  C->S  127.0.0.1:40426 -> 127.0.0.1:10700  hello
127  S->C  127.0.0.1:40426 -> 127.0.0.1:10700  hello
129  C->S  127.0.0.1:40426 -> 127.0.0.1:10700  proof
130  S->C  127.0.0.1:40426 -> 127.0.0.1:10700  proof
131  C->S  127.0.0.1:40426 -> 127.0.0.1:10700  100 Set Identity
132  S->C  127.0.0.1:40426 -> 127.0.0.1:10700  101 User List
133  S->C  127.0.0.1:40426 -> 127.0.0.1:10700  105 Server Info
134  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  103 User Joined
137  C->S  127.0.0.1:40426 -> 127.0.0.1:10700  609 Get News Message
138  S->C  127.0.0.1:40426 -> 127.0.0.1:10700  610 News Message (reply)
142  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  104 User Departed
147  C->S  127.0.0.1:40428 -> 127.0.0.1:10700  hello
149  S->C  127.0.0.1:40428 -> 127.0.0.1:10700  hello
151  C->S  127.0.0.1:40428 -> 127.0.0.1:10700  proof
152  S->C  127.0.0.1:40428 -> 127.0.0.1:10700  proof
153  C->S  127.0.0.1:40428 -> 127.0.0.1:10700  100 Set Identity
154  S->C  127.0.0.1:40428 -> 127.0.0.1:10700  101 User List
155  S->C  127.0.0.1:40428 -> 127.0.0.1:10700  105 Server Info
156  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  103 User Joined
159  C->S  127.0.0.1:40428 -> 127.0.0.1:10700  611 Post News Message
160  S->C  127.0.0.1:40428 -> 127.0.0.1:10700  1 Status (reply)
164  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  104 User Departed
169  C->S  127.0.0.1:40434 -> 127.0.0.1:10700  hello
171  S->C  127.0.0.1:40434 -> 127.0.0.1:10700  hello
173  C->S  127.0.0.1:40434 -> 127.0.0.1:10700  proof
174  S->C  127.0.0.1:40434 -> 127.0.0.1:10700  proof
175  C->S  127.0.0.1:40434 -> 127.0.0.1:10700  100 Set Identity
176  S->C  127.0.0.1:40434 -> 127.0.0.1:10700  101 User List
177  S->C  127.0.0.1:40434 -> 127.0.0.1:10700  105 Server Info
178  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  103 User Joined
181  C->S  127.0.0.1:40434 -> 127.0.0.1:10700  611 Post News Message
182  S->C  127.0.0.1:40434 -> 127.0.0.1:10700  1 Status (reply)
186  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  104 User Departed
191  C->S  127.0.0.1:40446 -> 127.0.0.1:10700  hello
193  S->C  127.0.0.1:40446 -> 127.0.0.1:10700  hello
195  C->S  127.0.0.1:40446 -> 127.0.0.1:10700  proof
196  S->C  127.0.0.1:40446 -> 127.0.0.1:10700  proof
197  C->S  127.0.0.1:40446 -> 127.0.0.1:10700  100 Set Identity
198  S->C  127.0.0.1:40446 -> 127.0.0.1:10700  101 User List
199  S->C  127.0.0.1:40446 -> 127.0.0.1:10700  105 Server Info
200  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  103 User Joined
203  C->S  127.0.0.1:40446 -> 127.0.0.1:10700  607 Get News Messages
204  S->C  127.0.0.1:40446 -> 127.0.0.1:10700  608 News Messages (reply)
208  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  104 User Departed
213  C->S  127.0.0.1:40462 -> 127.0.0.1:10700  hello
215  S->C  127.0.0.1:40462 -> 127.0.0.1:10700  hello
217  C->S  127.0.0.1:40462 -> 127.0.0.1:10700  proof
218  S->C  127.0.0.1:40462 -> 127.0.0.1:10700  proof
219  C->S  127.0.0.1:40462 -> 127.0.0.1:10700  100 Set Identity
220  S->C  127.0.0.1:40462 -> 127.0.0.1:10700  101 User List
221  S->C  127.0.0.1:40462 -> 127.0.0.1:10700  105 Server Info
222  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  103 User Joined
225  C->S  127.0.0.1:40462 -> 127.0.0.1:10700  612 Delete News Message
226  S->C  127.0.0.1:40462 -> 127.0.0.1:10700  1 Status (reply)
230  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  104 User Departed
235  C->S  127.0.0.1:40478 -> 127.0.0.1:10700  hello
237  S->C  127.0.0.1:40478 -> 127.0.0.1:10700  hello
239  C->S  127.0.0.1:40478 -> 127.0.0.1:10700  proof
240  S->C  127.0.0.1:40478 -> 127.0.0.1:10700  proof
241  C->S  127.0.0.1:40478 -> 127.0.0.1:10700  100 Set Identity
242  S->C  127.0.0.1:40478 -> 127.0.0.1:10700  101 User List
243  S->C  127.0.0.1:40478 -> 127.0.0.1:10700  105 Server Info
244  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  103 User Joined
247  C->S  127.0.0.1:40478 -> 127.0.0.1:10700  612 Delete News Message
248  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  614 News Message Deleted
250  S->C  127.0.0.1:40478 -> 127.0.0.1:10700  614 News Message Deleted
255  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  104 User Departed
260  C->S  127.0.0.1:54546 -> 127.0.0.1:10700  hello
262  S->C  127.0.0.1:54546 -> 127.0.0.1:10700  hello
264  C->S  127.0.0.1:54546 -> 127.0.0.1:10700  proof
265  S->C  127.0.0.1:54546 -> 127.0.0.1:10700  proof
266  C->S  127.0.0.1:54546 -> 127.0.0.1:10700  100 Set Identity
267  S->C  127.0.0.1:54546 -> 127.0.0.1:10700  101 User List
268  S->C  127.0.0.1:54546 -> 127.0.0.1:10700  105 Server Info
269  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  103 User Joined
272  C->S  127.0.0.1:54546 -> 127.0.0.1:10700  612 Delete News Message
273  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  614 News Message Deleted
275  S->C  127.0.0.1:54546 -> 127.0.0.1:10700  614 News Message Deleted
280  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  104 User Departed
285  C->S  127.0.0.1:58182 -> 127.0.0.1:10700  hello
287  S->C  127.0.0.1:58182 -> 127.0.0.1:10700  hello
289  C->S  127.0.0.1:58182 -> 127.0.0.1:10700  proof
290  S->C  127.0.0.1:58182 -> 127.0.0.1:10700  proof
291  C->S  127.0.0.1:58182 -> 127.0.0.1:10700  100 Set Identity
292  S->C  127.0.0.1:58182 -> 127.0.0.1:10700  101 User List
293  S->C  127.0.0.1:58182 -> 127.0.0.1:10700  105 Server Info
294  S->C  127.0.0.1:53518 -> 127.0.0.1:10700  103 User Joined
297  C->S  127.0.0.1:58182 -> 127.0.0.1:10700  612 Delete News Message
302  S->C  127.0.0.1:58182 -> 127.0.0.1:10700  104 User Departed
310  C->S  127.0.0.1:39766 -> 127.0.0.1:10700  hello
312  S->C  127.0.0.1:39766 -> 127.0.0.1:10700  hello
314  C->S  127.0.0.1:39766 -> 127.0.0.1:10700  proof
315  S->C  127.0.0.1:39766 -> 127.0.0.1:10700  proof
316  C->S  127.0.0.1:39766 -> 127.0.0.1:10700  100 Set Identity
317  S->C  127.0.0.1:39766 -> 127.0.0.1:10700  101 User List
318  S->C  127.0.0.1:39766 -> 127.0.0.1:10700  105 Server Info
320  C->S  127.0.0.1:39766 -> 127.0.0.1:10700  605 Get Newsgroup List
321  S->C  127.0.0.1:39766 -> 127.0.0.1:10700  606 Newsgroup List (reply)
328  C->S  127.0.0.1:53188 -> 127.0.0.1:10700  hello
330  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  hello
332  C->S  127.0.0.1:53188 -> 127.0.0.1:10700  proof
333  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  proof
334  C->S  127.0.0.1:53188 -> 127.0.0.1:10700  100 Set Identity
335  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  101 User List
336  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  105 Server Info
338  C->S  127.0.0.1:53188 -> 127.0.0.1:10700  202 Join Chat
339  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  203 Chat Window Info (reply)
344  C->S  127.0.0.1:53204 -> 127.0.0.1:10700  hello
346  S->C  127.0.0.1:53204 -> 127.0.0.1:10700  hello
348  C->S  127.0.0.1:53204 -> 127.0.0.1:10700  proof
349  S->C  127.0.0.1:53204 -> 127.0.0.1:10700  proof
350  C->S  127.0.0.1:53204 -> 127.0.0.1:10700  100 Set Identity
351  S->C  127.0.0.1:53204 -> 127.0.0.1:10700  101 User List
352  S->C  127.0.0.1:53204 -> 127.0.0.1:10700  105 Server Info
353  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  103 User Joined
356  C->S  127.0.0.1:53204 -> 127.0.0.1:10700  611 Post News Message
357  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  613 News Message Posted
359  S->C  127.0.0.1:53204 -> 127.0.0.1:10700  613 News Message Posted
360  C->S  127.0.0.1:53204 -> 127.0.0.1:10700  115 Get My Address
361  S->C  127.0.0.1:53204 -> 127.0.0.1:10700  116 Your Address (reply)
366  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  104 User Departed
371  C->S  127.0.0.1:53216 -> 127.0.0.1:10700  hello
373  S->C  127.0.0.1:53216 -> 127.0.0.1:10700  hello
375  C->S  127.0.0.1:53216 -> 127.0.0.1:10700  proof
376  S->C  127.0.0.1:53216 -> 127.0.0.1:10700  proof
377  C->S  127.0.0.1:53216 -> 127.0.0.1:10700  100 Set Identity
378  S->C  127.0.0.1:53216 -> 127.0.0.1:10700  101 User List
379  S->C  127.0.0.1:53216 -> 127.0.0.1:10700  105 Server Info
380  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  103 User Joined
383  C->S  127.0.0.1:53216 -> 127.0.0.1:10700  607 Get News Messages
384  S->C  127.0.0.1:53216 -> 127.0.0.1:10700  608 News Messages (reply)
388  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  104 User Departed
393  C->S  127.0.0.1:53224 -> 127.0.0.1:10700  hello
395  S->C  127.0.0.1:53224 -> 127.0.0.1:10700  hello
397  C->S  127.0.0.1:53224 -> 127.0.0.1:10700  proof
398  S->C  127.0.0.1:53224 -> 127.0.0.1:10700  proof
399  C->S  127.0.0.1:53224 -> 127.0.0.1:10700  100 Set Identity
400  S->C  127.0.0.1:53224 -> 127.0.0.1:10700  101 User List
401  S->C  127.0.0.1:53224 -> 127.0.0.1:10700  105 Server Info
402  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  103 User Joined
406  C->S  127.0.0.1:53224 -> 127.0.0.1:10700  612 Delete News Message
407  C->S  127.0.0.1:53224 -> 127.0.0.1:10700  115 Get My Address
409  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  614 News Message Deleted
411  S->C  127.0.0.1:53224 -> 127.0.0.1:10700  614 News Message Deleted
412  S->C  127.0.0.1:53224 -> 127.0.0.1:10700  116 Your Address (reply)
417  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  104 User Departed
422  C->S  127.0.0.1:53234 -> 127.0.0.1:10700  hello
424  S->C  127.0.0.1:53234 -> 127.0.0.1:10700  hello
426  C->S  127.0.0.1:53234 -> 127.0.0.1:10700  proof
427  S->C  127.0.0.1:53234 -> 127.0.0.1:10700  proof
428  C->S  127.0.0.1:53234 -> 127.0.0.1:10700  100 Set Identity
429  S->C  127.0.0.1:53234 -> 127.0.0.1:10700  101 User List
430  S->C  127.0.0.1:53234 -> 127.0.0.1:10700  105 Server Info
431  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  103 User Joined
435  C->S  127.0.0.1:53234 -> 127.0.0.1:10700  612 Delete News Message
436  C->S  127.0.0.1:53234 -> 127.0.0.1:10700  115 Get My Address
438  S->C  127.0.0.1:53234 -> 127.0.0.1:10700  116 Your Address (reply)
442  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  104 User Departed
447  C->S  127.0.0.1:53238 -> 127.0.0.1:10700  hello
449  S->C  127.0.0.1:53238 -> 127.0.0.1:10700  hello
451  C->S  127.0.0.1:53238 -> 127.0.0.1:10700  proof
452  S->C  127.0.0.1:53238 -> 127.0.0.1:10700  proof
453  C->S  127.0.0.1:53238 -> 127.0.0.1:10700  100 Set Identity
454  S->C  127.0.0.1:53238 -> 127.0.0.1:10700  101 User List
455  S->C  127.0.0.1:53238 -> 127.0.0.1:10700  105 Server Info
456  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  103 User Joined
459  C->S  127.0.0.1:53238 -> 127.0.0.1:10700  605 Get Newsgroup List
460  S->C  127.0.0.1:53238 -> 127.0.0.1:10700  606 Newsgroup List (reply)
464  S->C  127.0.0.1:53188 -> 127.0.0.1:10700  104 User Departed
```
