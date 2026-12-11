# The kdx-daemon program

Status: ready-for-agent
Type: task
Blocked by: 01, 12

Turn `kdx-daemon` into a program: a settings file, the ports (10700 and the
file transfer port), the challenge table, logging, and a clean shutdown.
Follow `kdx-tracker`'s program where it fits.

Done when `lab/kdx-lab` can run `kdx-daemon` in place of Server 1.620, and its
README tells an operator how to start it.
