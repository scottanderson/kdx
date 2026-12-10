# Files: catalog, search, launch, delete, rename, volumes

Status: done
Scenario: `linux-catalog-volumes`
Targets: [420 Launch File](../../../docs/protocol/messages/files.md#m420),
[422 Volume Info](../../../docs/protocol/messages/files.md#m422),
[423 Set Volume Info](../../../docs/protocol/messages/files.md#m423),
[450 Generate Catalog](../../../docs/protocol/messages/files.md#m450),
[451 Generate Catalog (S)](../../../docs/protocol/messages/files.md#m451),
[453 File Search (R)](../../../docs/protocol/messages/files.md#m453), and
[143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)
transfer records

Setup (agent): server detached; `Bases/Default/lab-files/` with `a.txt`,
`b.txt`, and `lab-files/hello.sh`, which prints a line; `speed.bin` (2 MiB) in
the base. Check the starting state from the first
[506 Account Class List](../../../docs/protocol/messages/accounts.md#m506) and
[171 Server Settings Info](../../../docs/protocol/messages/administration.md#m171)
the client gets: See All Volumes clear for Administrator (byte 2 of its
privileges is `e8`), and no speed limit (`00 00` at 0xaa).

1. Connect as admin; Files button; open `lab-files`
   ([400 Get File List](../../../docs/protocol/messages/files.md#m400) and
   [401 File List](../../../docs/protocol/messages/files.md#m401)).
2. Commands → 127.0.0.1 → Generate File Catalog
   ([450 Generate Catalog](../../../docs/protocol/messages/files.md#m450), then
   two
   [451 Generate Catalog (S)](../../../docs/protocol/messages/files.md#m451)).
3. Commands → 127.0.0.1 → Search Files..., search `a.txt`
   ([452 File Search](../../../docs/protocol/messages/files.md#m452) and
   [453 File Search (R)](../../../docs/protocol/messages/files.md#m453)).
4. Right-click `lab-files/hello.sh`, Launch Program, confirm
   ([420 Launch File](../../../docs/protocol/messages/files.md#m420),
   [1 Status](../../../docs/protocol/messages/status.md#m1) 0x1a4).
5. Account Classes → Administrator: tick See All Volumes, Save
   ([504 Set Account Class](../../../docs/protocol/messages/accounts.md#m504)
   with `ea` in byte 2). Files button, go to the top level; the volumes are
   listed ([400 Get File List](../../../docs/protocol/messages/files.md#m400)
   and [401 File List](../../../docs/protocol/messages/files.md#m401)).
   Right-click `/tmp`, Get Info
   ([409 Get File/Folder Info](../../../docs/protocol/messages/files.md#m409),
   [422 Volume Info](../../../docs/protocol/messages/files.md#m422)).
6. In the Volume Info window, change the Name to `tmp-renamed` and Save
   ([423 Set Volume Info](../../../docs/protocol/messages/files.md#m423) with
   flag bit 0, then a [1 Status](../../../docs/protocol/messages/status.md#m1)
   error 0x10005). The rename is a stub on Linux, so nothing on disk changes.
   Comments stays read-only on this server. Close the window.
7. Account Classes → Administrator: untick See All Volumes, Save. The agent
   checks that the
   [504 Set Account Class](../../../docs/protocol/messages/accounts.md#m504) has
   `e8` in byte 2 before the next step.
8. Server Settings: tick Total Outgoing Speed Limit, 20 KB/s, Save
   ([172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
   and
   [173 Set Server Settings Done](../../../docs/protocol/messages/administration.md#m173)).
9. Commands → 127.0.0.1 → Connection Monitor
   ([140 Open Connection Monitor](../../../docs/protocol/messages/monitoring.md#m140),
   then
   [142 Get Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m142)
   and
   [143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)).
   Leave it open. The agent runs, inside the lab:

   <!-- nowrap -->
   ```sh
   lab/kdx-lab run target/debug/kdx get speed.bin --login admin --password 'lab-only-pw!1' --nick kdx-get -o /tmp/speed.bin
   ```

   It takes about 100 s; `kdx-dissect` shows the
   [143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)
   transfer records. After it ends, close the monitor with its close button and
   wait about 10 s
   ([141 Close Connection Monitor](../../../docs/protocol/messages/monitoring.md#m141)).
10. Server Settings: untick the speed limit, Save
    ([172 Set Server Settings](../../../docs/protocol/messages/administration.md#m172)
    with `00 00` at 0xaa).

## Comments

2026-10-11: Read statically; see `docs/protocol/messages/files.md` (Files and
[142 Get Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m142)).
[404 Delete File/Folder](../../../docs/protocol/messages/files.md#m404) and
[406 Rename File/Folder](../../../docs/protocol/messages/files.md#m406) have no
handler in Server 1.620 and no sender in Client 1.620 beta 5; the client renames
with [411 Set File/Folder Info](../../../docs/protocol/messages/files.md#m411)
and deletes with
[405 Move To Trash](../../../docs/protocol/messages/files.md#m405), both already
in `captures/linux-files.pcapng`. So they are dropped from the targets.
[422 Volume Info](../../../docs/protocol/messages/files.md#m422) is the reply to
[409 Get File/Folder Info](../../../docs/protocol/messages/files.md#m409) on a
volume, which needs See All Volumes (22). The capture should confirm the
[422 Volume Info](../../../docs/protocol/messages/files.md#m422) field offsets,
[423 Set Volume Info](../../../docs/protocol/messages/files.md#m423)'s lack of a
reply, the
[451 Generate Catalog (S)](../../../docs/protocol/messages/files.md#m451)
progress records, the
[453 File Search (R)](../../../docs/protocol/messages/files.md#m453) entry
layout, and the
[143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)
transfer record fields (0x20 bytes done, 0x28 total, 0x30 rate, 0x34 seconds
left, 0x38 and 0x3c unnamed).

2026-10-12: A dry run (not kept) got
[420 Launch File](../../../docs/protocol/messages/files.md#m420),
[450 Generate Catalog](../../../docs/protocol/messages/files.md#m450),
[451 Generate Catalog (S)](../../../docs/protocol/messages/files.md#m451),
[452 File Search](../../../docs/protocol/messages/files.md#m452),
[453 File Search (R)](../../../docs/protocol/messages/files.md#m453),
[422 Volume Info](../../../docs/protocol/messages/files.md#m422), and
[143 Connection Monitor Info](../../../docs/protocol/messages/monitoring.md#m143)
transfer records, but no
[423 Set Volume Info](../../../docs/protocol/messages/files.md#m423): the client
left the volume's Comments box read-only. Next: find what makes it editable,
then recapture in one clean pass.

2026-10-12: Comments can't be edited on Server 1.620 for Linux. The
[422 Volume Info](../../../docs/protocol/messages/files.md#m422) it sends marks
only the name editable (`FUN_0804ef00`, `FUN_08096780`), and the comments setter
is empty. So the steps now rename a volume instead, which still sends
[423 Set Volume Info](../../../docs/protocol/messages/files.md#m423). The dry
run lost the client's X connection after the volume step; if that happens again,
reconnect and carry on, and note it in the capture's steps.

2026-10-12: Done. `captures/linux-catalog-volumes.pcapng` holds all ten
steps from one pass, without the download's transfer connection.
[423 Set Volume Info](../../../docs/protocol/messages/files.md#m423) renaming
`/tmp` gets error 0x10005 (frames 53/54), and the monitor's
[141 Close Connection Monitor](../../../docs/protocol/messages/monitoring.md#m141)
follows the transfer (frame 172).

2026-10-12: The spec now cites the capture for
[420 Launch File](../../../docs/protocol/messages/files.md#m420),
[451 Generate Catalog (S)](../../../docs/protocol/messages/files.md#m451), and
[453 File Search (R)](../../../docs/protocol/messages/files.md#m453). The
[451 Generate Catalog (S)](../../../docs/protocol/messages/files.md#m451)
done flag is `00000001` on the wire; the spec had read `0x1000000` from the
x86 code as big-endian (`FUN_0805a878`).
