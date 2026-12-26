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

### 2026-12-24: triage

Done, in server 13 (`kdx-daemon`):

- `kdx-daemon` already keeps its state in a format of its own. Each file in the
  data folder starts with `KDXD` and a format version, and holds the records,
  most of them as `kdx-proto` wire encodings: accounts and classes, chats,
  news, folder access items, and the settings with the ban list (the `store`
  module of `kdx-daemon`). A save goes to a temporary file, then a rename, and
  only the owner can read the files.
- The comment above keeps this decision open: providers built on `kdx-formats`
  can go beside these ones.

Left:

- The history and the news archive are not on disk. The server keeps the
  history in memory, and gives the archived news messages to the provider,
  which drops them.
- `kdx-formats` (issue 10) is not merged, so the first option can't start yet.
- `docs/PLAN.md` has no entry for the decision under Open decisions.

Open questions for the human:

- Do you keep the format of our own, with a one-way import from a Server
  1.620 data folder? The providers of server 13 make this the cheaper choice.
- Do you need a move back to Server 1.620 (an export), or only the import?
- Does the format of our own need to stay stable before version 1.0? Its
  README says that it can change.
- Must the history and the news archive be in the same files as the rest, or
  in the original's formats, so that an operator can read them with other
  tools?

Suggested split, if you keep the format of our own:

1. Record the decision in `docs/PLAN.md` (human, small).
2. Keep the history and the news archive in the data folder (agent).
3. Import a Server 1.620 data folder through `kdx-formats` (agent, blocked by
   10).

Recommend ready-for-human: this is a grilling issue, and the choice is the
user's. After the choice, items 2 and 3 can be ready-for-agent.
