# Contributing

[AGENTS.md](AGENTS.md) has the full rules. They apply to people as much as to
coding agents. This file covers the ones a newcomer needs first.

## Setup

1. Install Rust 1.96 or newer, then run `cargo test --workspace`.
2. For lab captures, run `vendor/fetch` and follow `lab/README.md`.
3. For static analysis, follow `re/README.md`.

## Legal rules

- Never commit Haxial material: the archives in `vendor/haxial/`, decompiled
  code from `re/out/`, Ghidra projects, or the challenge tables (1739 bytes for
  KDX, 3193 for GConsole). `.gitignore` covers the first three. Code reads the
  tables at run time.
- Run the Haxial binaries only through `lab/kdx-lab`, never on the host.
- Copy Haxial's behavior, never Haxial's code. Write code from the facts of
  what the original does, in your own way, never as a translation of decompiled
  code. See [Licensing](docs/PLAN.md#licensing).

## Captures

Captures are the ground truth for the protocol docs, so only Haxial programs and
this repository's own tools may be on the wire. Never learn anything from a
third-party client. What our tools send is synthetic: only the Haxial program's
replies are evidence, and the tool's code must be merged or be part of the same
pull request. See [captures/README.md](captures/README.md).

## Checks

Run these before each commit. `ci/check` runs the same checks as CI.

```sh
cargo fmt --all
ci/check
cargo run -p kdx-dissect -- captures/first-connect.pcapng --password 'lab-only-pw!1'
```

## Protocol docs

Facts go in `docs/protocol/`. Tag each claim with its evidence:

- `[O]` observed in a capture; cite the file and frame number.
- `[S]` read in a binary; cite the function address, as in `FUN_08085a04`.
- `[I]` inferred.

Put each tag in an HTML comment after its claim, as in
`<!-- [S FUN_08085a04] -->`. Readers of the rendered page do not see it, so
say "probably" in the text when a claim is a guess.

Write in ASD-STE100 style where it reads naturally. Write the simplest
version that keeps the nuance.

Name a message by its type and title, as in [412 Download
File](docs/protocol/messages/files.md#m412). Write multi-byte fields as
big-endian.

## Code

- `kdx-proto` does no I/O and has no async.
- Test wire code against the capture fixtures in
  `crates/kdx-proto/tests/fixtures/` (see
  [its README](crates/kdx-proto/tests/fixtures/README.md)). Prove an encoder by
  re-encoding a decoded capture byte for byte.

## Commits

Make small commits that each build and pass the checks. Write the subject as
a short imperative sentence, and put the reasons in the body. Put a doc
update in the same commit as the work it describes.

Pull requests are squash merged, and the description becomes the commit body.
Write it as prose that gives the reasons, and don't hard wrap it. Use Markdown
that still reads well as plain text, such as backticks around code, paths, and
values, and a list for separate points. Avoid tables and HTML. If the pull
request needs another one merged first, link it, as in `Depends on #90`, but
don't describe the rest of the stack.

## Backlog

Open work is tracked as markdown in the [issue tracker](.scratch/README.md); see
`docs/agents/issue-tracker.md`. `docs/PLAN.md` lists the protocol
areas still to document.
