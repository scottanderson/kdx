# The kdx-daemon program

Status: done
Type: task
Blocked by: 01, 12

Turn `kdx-daemon` into a program: a settings file, the ports (10700 and the
file transfer port), the challenge table, logging, and a clean shutdown.
Follow `kdx-tracker`'s program where it fits.

Done when `lab/kdx-lab` can run `kdx-daemon` in place of Server 1.620, and its
README tells an operator how to start it.

## Comments

- 2026-12-10: `kdx-daemon` runs the server with file-backed providers, logs the
  events, and shuts down on Ctrl-C. The settings file is not done.
- 2026-12-11: The settings, with the bans, and the folder access items are kept
  in the data folder too, and users browse the files in it. The daemon also
  listens on the file transfer port of the settings. Still to do: run it in
  `lab/kdx-lab` in place of Server 1.620.
- 2027-01-01: Client 1.620 beta 5 ran against it in `lab/kdx-lab`
  (`captures/kdx-daemon-gui.md`).
