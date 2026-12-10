# Upgrade, process exit, shutdown

Status: done
Scenario: `linux-shutdown`
Targets:
[175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175),
[804 Exit/Terminate Process](../../../docs/protocol/messages/processes.md#m804),
[174 Shutdown Server](../../../docs/protocol/messages/administration.md#m174)

Each step ends the server, so the agent restarts it between steps. Run this
session last.

1. Connect as admin. Commands → 127.0.0.1 → Upgrade Server Software...,
   click Upgrade
   ([175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175);
   the lab has no KDXUpgradeHelper, so expect an error).
2. Commands → 127.0.0.1 → Process Monitor. The sandbox shows only the
   server. Right-click it, Exit Process
   ([804 Exit/Terminate Process](../../../docs/protocol/messages/processes.md#m804)).
   The server exits.
3. Agent restarts the server; operator reconnects.
4. Commands → 127.0.0.1 → Shutdown Server..., message `lab shutdown`,
   choose to exit the program only, confirm
   ([174 Shutdown Server](../../../docs/protocol/messages/administration.md#m174);
   expect
   [151 Disconnect Message](../../../docs/protocol/messages/administration.md#m151)
   or a disconnect).

## Comments

2026-10-11: Read statically; see `docs/protocol/messages/administration.md` and
`docs/protocol/messages/processes.md`. Expected:
[175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175)
gets [1 Status](../../../docs/protocol/messages/status.md#m1) 0x1000c in the lab
(no KDXUpgradeHelper).
[804 Exit/Terminate Process](../../../docs/protocol/messages/processes.md#m804)
has no reply; flags bit 0 sends SIGKILL and bit 1 SIGTERM, so note which the
GUI's Exit Process sends.
[174 Shutdown Server](../../../docs/protocol/messages/administration.md#m174)
broadcasts
[151 Disconnect Message](../../../docs/protocol/messages/administration.md#m151)
to everyone and the server exits 5000 ms later; the capture should show which
mode byte the "exit the program only" choice sends.

2026-10-12: Captured as `captures/linux-shutdown.pcapng`.
[175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175)
has no body and gets 0x30067, not 0x1000c: the server opens `KDXServer.lexe`
under `Bases` before the helper. Exit Process sends
[804 Exit/Terminate Process](../../../docs/protocol/messages/processes.md#m804)
flags 2 (SIGTERM) in a u32, not a byte. "Exit the program only" sends
[174 Shutdown Server](../../../docs/protocol/messages/administration.md#m174)
mode 1 in byte 1; bits 1 and 2 reboot or halt the host. The doc's
[174 Shutdown Server](../../../docs/protocol/messages/administration.md#m174)
and
[804 Exit/Terminate Process](../../../docs/protocol/messages/processes.md#m804)
layouts were off by the byte order of the decompiled reads.
