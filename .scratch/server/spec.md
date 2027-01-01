# Server

Goal: `kdx-daemon` serves Client 1.600 and Client 1.620 beta 5 as Server 1.620
does. The clients can't tell the two apart: the same replies, the same errors,
the same notifications in the same order. `docs/PLAN.md` calls this the second
direction of the differential test.

## Where it stands

- `kdx-proto` has codecs for almost every payload a server sends or reads, and
  the message docs give each handler's privilege and its replies.
- `kdx-server` has `Acceptor`, the server's side of the handshake, which the
  tracker and `kdx-probe` use, the core of issue 01 (the login, the user
  list, and the session messages), the accounts and classes of issue 02, and
  the chats, private messages, and broadcasts of issue 03, the news of
  issue 04, the files and folder access of issue 05, the transfers of
  issue 06, the administration of issue 07, and the limits of issue 08.
- `kdx-client`'s tests run against `kdx-server` for each of those areas, as
  issue 09 asks.
- `kdx-daemon` runs the server with its records in files of its own format.
- `kdx-tracker` is the model: one session task for each connection, shared
  state behind a lock, and replies checked against a capture of the original.
- Two pieces of work that this effort needs are written but not merged yet:
  - A suite that runs the client against Server 1.620 in the lab. Issue 11
    merges it, and issue 14 runs it against `kdx-daemon` too.
  - `kdx-formats`, which reads and writes the original server's files. Issue
    10 merges it, and issue 12 decides whether the server keeps its state in
    those files.

## What the docs lack

The message docs describe formats well and behavior less well. A server needs,
for each request it handles:

- the privilege it checks, and the error it sends when the check fails;
- every other error, with its code, and the order of the checks;
- the reply, and each notification to other users, with who gets it;
- what changes in the server's state, and what it saves.

Most handlers have an `Initiator:` and a `Privilege:` line and a function
address. The rest is a gap. Each area issue below starts by reading its
handlers and writing the missing behavior into `docs/protocol/`, tagged as
`AGENTS.md` says, before it writes the code.

## Order

1. The core (01).
2. The areas: accounts (02), chat (03), news (04), files (05), transfers
   (06), and administration (07). They can go in any order after 01, but 02
   comes first, because every other area checks privileges.
3. Limits (08) and the client's tests on the server (09).
4. The original's files in `kdx-formats` (10), the lab suite (11), and the
   storage decision (12), which needs 10. 01 doesn't need 12: it starts with
   accounts in memory.
5. The program (13), which keeps a format of its own until 12 decides, and the
   differential tests (14).
6. Tracker registration (`tracker` 06) once 13 is in.
7. The rest (15) last.

## How to work an issue

These steps are for the issues that serve messages, 01 to 08.

1. Set `Status: claimed`.
2. Read each handler in Server 1.620 (`re/README.md`), starting from the
   address the doc cites. Write the behavior into the message's section.
   Settle a question that the binary can't answer with a capture: write a
   capture-gaps issue, as `.scratch/message-formats/spec.md` says.
3. Write the handlers in `kdx-server`, from what the original's handlers do,
   in our own structure and names. Never translate the decompiled code
   statement by statement; see [Licensing](../../docs/PLAN.md#licensing).
4. Test each handler in process, with a `kdx-client` `Client` on a duplex
   stream, and check that the replies match the captures, byte for byte where
   the original's replies are fixed. Issue 14 runs the same steps against
   `kdx-daemon` in the lab.
5. Set `Status: done` and add a comment that summarizes the result.

## Design

The design follows the server of
[scottanderson/hotline](https://github.com/scottanderson/hotline). The
libraries do the work, and the programs only configure them:

- `kdx-server` runs a session on any `AsyncRead + AsyncWrite` stream, so tests
  need no sockets. A `Server` holds a `SharedState`: the users online, the chat
  rooms, and the providers.
- `Providers` holds one trait object for each thing a server can do in its own
  way: accounts, chats, news, bans, the connection flood limit, and a policy
  for the version, the limits, and the default texts. The in-memory providers
  and the KDX policy are the reference: they behave as Server 1.620 does, and
  start with the records of a new Server 1.620.
- `kdx-daemon` adds providers that keep the records on disk. Issue 12 picks
  the format.
- A GUI or another program uses the libraries, never the daemon. It follows
  the server's events, reads the users, and sends broadcasts, disconnects
  users, bans addresses, changes the configuration, and shuts the server down
  through `SharedState`.
- One module for each area.
- Unknown and unhandled types get the reply Server 1.620 sends for them.

## Issues

- [The server core and login](issues/01-core.md)
- [Accounts, classes, and privileges](issues/02-accounts.md)
- [Chat, private messages, and broadcasts](issues/03-chat.md)
- [News](issues/04-news.md)
- [Files and folder access](issues/05-files.md)
- [Transfers](issues/06-transfers.md)
- [Administration](issues/07-administration.md)
- [Flood ban and limits](issues/08-limits.md)
- [Test the client against the server](issues/09-client-tests.md)
- [Read and write the original's files in kdx-formats](issues/10-formats.md)
- [Run the client against Server 1.620 in the lab](issues/11-lab-suite.md)
- [Decide where the server keeps its state](issues/12-storage.md)
- [The kdx-daemon program](issues/13-daemon.md)
- [Differential tests against the original server](issues/14-differential.md)
- [The rest of the server](issues/15-later.md)
- [Refuse the types that the server does not serve](issues/16-unserved-types.md)
- [Take each section of 172 Set Server Settings on its own](issues/17-settings-sections.md)
- [Find what happens when a file gets shorter during a download](issues/18-shorter-download.md)
- [Make the hello nonce as the original does](issues/19-hello-nonce.md)
- [Keep the 4 bytes before the greeting text](issues/20-greeting-bytes.md)
- [Serve the catalog and file search](issues/21-catalog-search.md)
- [Serve plain transfers](issues/22-plain-transfers.md)
- [Serve the process list](issues/23-process-list.md)
- [Serve volumes and file launches](issues/24-volumes.md)
- [IRC](issues/25-irc.md)
- [Decide if the server sends the license reminder](issues/26-license-reminder.md)
- [Test voice chat through the server](issues/27-voice.md)
- [View display](issues/28-view-display.md)
- [Choose one design for the two settings types](issues/29-settings-types.md)
