# Register a Rust server with trackers

Status: needs-triage
Blocked by: 01, server 13

When `kdx-daemon` runs (server 13), send the registration datagram to each
configured tracker on the interval capture-gaps 05 finds, with a server ID
generated once and kept in the settings. Done when Tracker 1.110 lists the
Rust server.

## Comments

### 2026-12-24: triage

Done:

- Tracker 01 is done: `kdx_proto::Registration` encodes the datagram, with its
  cipher and checksum, and re-encodes the captured datagrams byte for byte.
- Capture-gaps 05 is done and gives the interval. Server 1.620 registers when
  it starts and when its settings are saved, then every 400 seconds while
  Register with Trackers is on (`docs/protocol/udp.md`).
- The settings of `kdx-server` (server 07) already hold the Register with
  Trackers flag and the tracker entries, with the cuts of
  [172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172),
  and `kdx-daemon` (server 13) keeps them on disk.

Left:

- The settings of `kdx-server` have no server ID. Server 1.620 makes three
  random words on its first run and keeps them in its settings. Tracker 1.110
  ignores the ID, so its value is not important, but it must stay the same
  between runs.
- A task in `kdx-daemon`, or in `kdx-server` so that a GUI gets it too, that
  sends one datagram to each tracker entry on start, after each save of the
  settings, and every 400 seconds. It takes the user count from the server's
  state and the login from the entry, and sends no password.
- A test against `kdx-tracker` in process, then the capture that the done
  condition asks for.

Open questions for the human:

- Does the task go in `kdx-server`, next to the settings, or only in
  `kdx-daemon`?
- Server 1.620 adds `:10800` to an entry that gives no port
  (`docs/protocol/tracker.md`), and looks the host name up again for each
  datagram (`FUN_08098610`). Does the sender copy both?
- Server 1.620 does not clear the padding of the datagram. Zero padding is
  probably enough, since the checks of `docs/protocol/udp.md` do not read it.
  Do you agree?

Recommend: ready-for-agent after the questions above have answers. The format,
the interval, and the fields are known and tested, and an agent can check the
result against `kdx-tracker` in a test. Only the lab check against Tracker 1.110
needs the lab.
