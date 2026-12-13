# Decide where the server keeps its state

Status: needs-triage
Type: grilling
Blocked by: 10

The server keeps accounts, classes, news, folder access, settings, the ban
list, and the history. The libraries reach them only through the server's
providers, so this is a choice for the programs, not for the libraries.

Issue 10 brings the readers and writers of the original's files in as
`kdx-formats`. Only programs use it: `kdx-cli`, `kdx-daemon`, and a GUI.
`kdx-proto`, `kdx-codec`, `kdx-client`, and `kdx-server` never depend on it.

Choose one for `kdx-daemon`:

- The original's files, through `kdx-formats`. An operator can move a
  directory between Server 1.620 and `kdx-daemon` both ways. The files have
  fixed limits and formats that only some of the fields are understood in.
- A format of our own, with an import from the original's files through
  `kdx-formats`. Simpler to change, but a one-way move.

Write the decision under Open decisions in `docs/PLAN.md`, then implement the
providers for it in `kdx-daemon`.

## Comments

- 2026-12-10: `kdx-daemon` keeps a format of its own for now, behind the
  providers, so this decision stays open: providers built on `kdx-formats`
  can be added beside them in `kdx-daemon`.
