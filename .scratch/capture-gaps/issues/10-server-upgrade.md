# Server upgrade

Status: done
Scenario: `linux-upgrade`
Targets:
[175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175),
the
[151 Disconnect Message](../../../docs/protocol/messages/administration.md#m151)
it broadcasts, and the relaunched server's
[105 Server Info](../../../docs/protocol/messages/session.md#m105)

Use Upgrade Server Software to downgrade the lab server from 1.620 to 1.600,
so the version in
[105 Server Info](../../../docs/protocol/messages/session.md#m105) proves that
KDXUpgradeHelper swapped the binary. `kdx-lab server` already
installs the helper and keeps the sandbox up for it (`lab/README.md`, Server
upgrade).

Setup (agent):

1. Find the 1.600 Linux server under `https://haxial.com/download/old/` in the
   Wayback Machine, fetch it, and add it to `vendor/MANIFEST.md` with its
   checksum. `vendor/fetch` builds URLs under `https://haxial.com/download/`
   only.
2. Back up `lab/run/server/`; 1.600 may rewrite 1.620's files.
3. Put the 1.600 binary at `lab/run/server/Bases/KDXServer.lexe`.
4. `kdx-lab up linux-upgrade`, `server -d`, `client linux`.

Steps (operator):

1. Connect as admin.
2. Commands → 127.0.0.1 → Upgrade Server Software…, tick Restart KDX only,
   Upgrade
   ([175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175);
   expect
   [151 Disconnect Message](../../../docs/protocol/messages/administration.md#m151)
   "Upgrading server software, be back in 5 seconds!").
3. Wait 5 seconds, reconnect, Get Server Info (expect version 1600).

Don't tick Restart Computer, and don't send
[174 Shutdown Server](../../../docs/protocol/messages/administration.md#m174)
with the restart or shut-down choices: they run `/sbin/shutdown`
(`FUN_080916e4`).

## Comments

2026-10-12: Tabled until the Internet Archive is back; its CDX API returned
[504 Set Account Class](../../../docs/protocol/messages/accounts.md#m504) and
[503 Account Class Info](../../../docs/protocol/messages/accounts.md#m503).
Shows whether a ticked Restart KDX adds bytes to the
[175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175)
body, which the server doesn't read (`captures/linux-shutdown.md`).

2026-10-12: The archive is back. `vendor/fetch old/KDXServer1600-Lnx.zip`
fetches the 1.600 server (Wayback 20060515145257, the only capture besides
an identical one from 2007). Its KDXUpgradeHelper.lexe is byte-identical to
1.620's.

2026-10-13: Captured as `captures/linux-upgrade.pcapng`. Server 1.620
downgraded to 1.600:
[175 Upgrade Server Software](../../../docs/protocol/messages/administration.md#m175)
(still an empty body with Restart KDX ticked),
[151 Disconnect Message](../../../docs/protocol/messages/administration.md#m151)
"Upgrading server software, be back in 5 seconds!" with no Status, and the
relaunched server's
[105 Server Info](../../../docs/protocol/messages/session.md#m105) reports 1600.
The helper moved `Bases/KDXServer.lexe` over the server's program; 1.600 ran on
1.620's state unchanged. The lab state was restored from the backup.
