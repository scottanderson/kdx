# Differential tests against the original server

Status: ready-for-human
Type: task
Blocked by: 11, 13

Run the lab suite of issue 11 against both Server 1.620 and `kdx-daemon`, and
fail on any difference in the replies. Then repeat the captures that issues 01
to 08 name, with Client 1.620 beta 5 against `kdx-daemon`, and record each run
in `captures/<scenario>.md`. This needs someone at the GUI.

Done when the suite passes against both servers, and the GUI steps of each
area work against `kdx-daemon`.
