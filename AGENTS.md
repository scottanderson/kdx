# kdx

Rust libraries for the Haxial KDX protocol, with a client, a tracker, and later
a server built on them, compatible with the original KDX Server 1.620, Client
1.600, and Tracker 1.110.

- `README.md`: the repository layout
- `docs/PLAN.md`: phases, licensing, and open work
- `docs/protocol/*.md`: the protocol spec
- `docs/divergences.md`: where our programs differ from the originals
- `lab/README.md`: how to run the original programs and capture traffic
- `re/README.md`: the Ghidra tooling and a table of server address landmarks
- `vendor/MANIFEST.md`: where each Haxial archive comes from, with checksums

Put details in those files. Keep this file to rules.

## Legal boundaries

- Never commit Haxial material. `vendor/haxial/`, `re/out/` (decompiled
  code), `re/projects/`, and `vendor/refs/*.html` are git-ignored. Keep it
  that way.
- Never commit the challenge tables' stories: the 1739-byte KDX story and
  GConsole's 3193-byte one. Code reads them at run time through
  `ChallengeTable::extract` or `from_bytes`. Tests get them from
  `kdx-test-tables`, which reads `KDX_CHALLENGE_TABLE` or
  `HGC_CHALLENGE_TABLE` (base64), `vendor/haxial/`, or the `kdx table fetch`
  cache, and fails without all three. CI sets both variables from repository
  secrets of the same names, then writes the tables into the Actions cache.
  Pull requests from forks get no secrets, so their runs read the tables from
  that cache.
- Don't accept Haxial's license agreement for the user. The user clicks
  "I Agree" in the client.
- Copy Haxial's behavior, never Haxial's code.
  [docs/PLAN.md](docs/PLAN.md#licensing) gives the details. Decompiled code is
  a source of facts about what the original does. Write our code from those
  facts, in our own structure and names, never as a translation of the
  decompiled code. Don't put decompiled code in the docs or comments either.

## Lab safety

- Run Haxial binaries only through `lab/kdx-lab`, never directly on the host.
- Run `lab/kdx-lab status` before any other lab command. `down` and `reset`
  end the user's running session and capture, so never chain them after
  other commands.
- Agents may drive the GUI clients with `xdotool`, except for the license
  agreement. Record each capture's steps in `captures/<scenario>.md`.
- Put only Haxial programs and this repository's own tools on the wire. Never
  learn anything from a third-party client.
- Treat what our tools send as synthetic: only the Haxial program's replies are
  evidence. Build them from the repository as it stands, with only code that
  is merged or in the same pull request, and give each command in full in the
  capture's note.
- Prefer existing passwords from
  [captures/README.md](captures/README.md#passwords).
- Run Python that reads downloaded or extracted files with `python3 -I`.

## Docs

- Write all text in the repo in ASD-STE100 style, but let it flow
  naturally; flow wins when the two conflict. Write the simplest version that
  keeps the nuance.
- Tag each claim with its evidence: `[O]` observed in a capture, `[S]` read
  in a binary, `[I]` inferred.
- Put each tag in an HTML comment right after its claim, as in
  `<!-- [S FUN_08085a04] -->`, so the rendered text reads like a spec. Put a
  heading's tag on its own line below it. Keep hedges such as "probably" in
  the prose, since the reader cannot see an `[I]`.
- Cite static findings by function address (`FUN_08085a04`), and cite
  captures by file and frame number.
- Write numbers in the protocol as hex where the binary uses hex. Write all
  multi-byte fields as big-endian unless the doc says otherwise.
- Put each verified fact in `docs/protocol/`, never in `re/out/`. Add new
  landmarks to the table in `re/README.md`.
- Mark a fact as verified only after a test or a capture confirms it.
- When our programs differ from the originals on purpose, log the difference
  in `docs/divergences.md`.
- Wrap Markdown prose at 80 columns. An evidence tag or other HTML comment
  doesn't count toward the 80, so a short claim can keep its tag on the same
  line. When a sentence lists several links, start each link on its own line
  and don't break inside it. Join two links with "to" or "and" at a line
  break, since a break after `-` or `/` shows as a space.
- Keep every line within 120 columns, except headings and table rows. Put
  `<!-- nowrap -->` on the line before a code block whose lines can't wrap,
  such as long hex arguments.
- Keep each table cell within 120 characters as rendered, and put the details
  in the text after the table. A list in a cell can put each item on its own
  line with `<br>`. `ci/check-docs.py` checks the widths.
- Use relative links in Markdown, except in `crates/*/README.md`, which
  use absolute GitHub URLs so the links work on crates.io and GitHub.
- Draw a Mermaid diagram only for an exchange of messages, as a
  `sequenceDiagram` with `mirrorActors` off. The text beside it must say
  everything the diagram shows. Name actors Client, Server, Tracker; label
  arrows with the message, as in `412 Download File`. Use a solid arrow for a
  request or its reply and a dashed arrow for a notification or file data.
  Keep labels short enough to read at phone width, and add no styling.
  In `docs/protocol/messages/`, put a message's diagram right after its
  `Initiator:` paragraph, before the struct table.
- Describe each message payload with struct tables in the one shape set out
  under Structs in the
  [protocol conventions](docs/protocol/README.md#conventions).
  `ci/check-docs.py` enforces it.
- Give each message its own heading in `docs/protocol/messages/` with an
  anchor such as `<a id="m100"></a>`, in ascending type order on its page, and
  list it in `docs/protocol/messages/README.md`. `ci/check-docs.py` checks the
  anchors and the links.
- Write a message by number and name, and link it to its heading, such as [412
  Download File](docs/protocol/messages/files.md#m412), every time it appears
  outside code and a capture note. Never write a bare number such as `the 412`.
  Link a range of messages on one page to the page, or to its first message if
  the range covers only part of it, as in
  [400 to 453](docs/protocol/messages/files.md). Split a range that spans pages
  into one range for each page. `ci/check-docs.py` finds bare numbers. It
  skips frame numbers, counts, and values, but write "frame" before a frame
  number so it is clear.

## Code

- `kdx-proto` has no I/O and no async.
- A fixed-size wire struct has a `pub const LEN`.
- Types that hold key material (`AccountKey`, `SessionCipher`) have a
  redacted `Debug`.
- Test wire code against capture fixtures in
  `crates/kdx-proto/tests/fixtures/`. Prove encoders by re-encoding a
  decoded capture byte for byte.
- `crates/kdx-dissect/tests/captures.rs` dissects every capture. Add a new
  capture's passwords and expected problems there.
- Name a provisional message type with a doc comment that says
  "Provisional name" until a handler or log string confirms it.

## Comments

- Write one line when possible. Put the reasons in the commit message.
- Write rustdoc like other Rust crates.
- Change a comment only with the code it describes.

## Checks

```sh
cargo fmt --all
ci/check                                 # the same checks as CI
cargo run -p kdx-dissect -- captures/first-connect.pcapng --password 'lab-only-pw!1'
cargo run -p kdx-dissect -- captures/linux-tracker.pcapng \
  --password 'lab-only-pw!1' --password 'lab-tracker-pw!1'
```

Static analysis runs headless; one call takes about 30 seconds:

```sh
re/ghidra /work/projects KDXServer1620-Lnx -process KDXServer.lexe -noanalysis -readOnly \
  -scriptPath /work/scripts -postScript decompile.py 0x0804fdac
```

Without Docker, use `re/ghidra-native` with the same arguments. Get Ghidra
for it from Alpine's package as `re/README.md` describes; that source is
approved.

## Git

- Make small commits that each build and pass the tests.
- Write the subject as a short imperative sentence with no area prefix.
  Put the reasons in the body.
- Stage files by name. Keep the changes the user already staged.
- Put the doc update in the same commit as the work it describes.
- Make the person directing the work the commit author and committer, not
  the agent. If git's configured identity is the agent's, ask for theirs.
- End each commit message with a `Co-Authored-By:` line naming the AI model
  that wrote it, such as
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Pull requests are squash merged, and the PR description becomes the commit
  body. Write it as a commit body: prose that gives the reasons, with no
  headings and no `Co-Authored-By:` line. GitHub copies that trailer from the
  branch's commits, so each of those commits must carry its own. Use Markdown
  that still reads well as plain text, such as backticks around code, paths, and
  values, and a list for separate points. Avoid tables and HTML. Don't hard wrap
  the description; GitHub wraps it when it builds the commit. Set the title and
  description after opening or updating the PR, so any footer the tooling adds
  is removed. Leave out attribution footers.
- If a pull request needs another one merged first, link it in the
  description, as in `Depends on #90`. Don't describe the rest of a stack,
  and don't link pull requests in forks.

## Agent skills

### Issue tracker

Issues live as local markdown under `.scratch/<feature>/`. See
[docs/agents/issue-tracker.md](docs/agents/issue-tracker.md). Refer to work
by its issue there, never by a GitHub pull request or issue number.

### Triage labels

The five default roles, each label equal to its name. See
[docs/agents/triage-labels.md](docs/agents/triage-labels.md).
