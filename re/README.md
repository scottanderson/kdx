# Static analysis

Ghidra 12.1.4 runs headless in Docker, with no network, as your UID. It needs
Docker, the binaries from `vendor/fetch`, and an image built with the script
in the Ghidra 12.1.4 release from GitHub:

```sh
ghidra_12.1.4_PUBLIC/docker/build-docker-image.sh   # -> ghidra/ghidra:12.1.4_PUBLIC
```

`re/ghidra` wraps `docker run` and takes the usual `analyzeHeadless` arguments.
Paths inside the container are:
`/work/bin` (vendor/haxial, read-only), `/work/scripts` (re/scripts, read-only),
`/work/projects` and `/work/out` (both git-ignored).

Each program has its own Ghidra project, named `<Program><Version>-<Platform>`
after its directory in `vendor/haxial/`, such as `KDXServer1620-Lnx`,
`KDXClient1600-Win` or `KDXTrackerServ1110-Win`. The 0.9x builds come from
StuffIt archives of PowerPC Mac programs, so they are `-Mac`. Scripts write to
`re/out/<project>/`, so versions never share a directory. `KDXClient1110-Win`,
`KDXClientBETA4-Lnx` and `KDXClientBETA5-Lnx` are named after the folder inside
their archive, whose name has no version or puts it last. The program
inside each project keeps its original file name, such as `KDXServer.lexe`,
and is the `-process` argument.

<!-- nowrap -->
```sh
# import + auto-analyze (done once per binary; ~1 min)
re/ghidra /work/projects KDXServer1620-Lnx -import /work/bin/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe
re/ghidra /work/projects KDXClient1600-Win -import /work/bin/KDXClient1600-Win/extracted/KDXClient1600-Win/KDXClient.exe
re/ghidra /work/projects KDXServer1600-Win -import /work/bin/KDXServer1600-Win/extracted/KDXServer1600-Win/KDXServer.exe
re/ghidra /work/projects KDXServer0921-Mac -import "/work/bin/KDX0921.sit/extracted/*KDX0921/KDXServer Folder/KDXServer"
re/ghidra /work/projects KDXClient0921-Mac -import "/work/bin/KDX0921.sit/extracted/*KDX0921/KDXClient"
re/ghidra /work/projects KDXServer1000-Mac -import /work/bin/kdx-server-1000/extracted/KDXServer1000-Mac/KDXServer
# Server 0.949's data section ends on a multiple of 0x10, and Ghidra's PEF loader then
# puts its import block on that last byte and fails; import a copy one byte longer
mkdir -p vendor/haxial/KDXServer0949-Mac/ghidra-input
python3 -I -c 'import sys; d = bytearray(open(sys.argv[1], "rb").read()); d[0x4f] += 1; open(sys.argv[2], "wb").write(d)' \
  vendor/haxial/KDXServer0949-Mac/extracted/KDXServer0949-Mac/KDXServer vendor/haxial/KDXServer0949-Mac/ghidra-input/KDXServer
re/ghidra /work/projects KDXServer0949-Mac -import /work/bin/KDXServer0949-Mac/ghidra-input/KDXServer
re/ghidra /work/projects KDXClient1000-Mac -import /work/bin/kdx-client-1000/extracted/KDXClient1000-Mac/KDXClient
re/ghidra /work/projects KDXServer1600-MacUnix -import /work/bin/KDXServer1600-MacUnix/extracted/KDXServer1600-MacUnix/KDXServer.command
# RAT 1.080 is an archive inside KDX___Haxial_Bundle.sit; unpack it first
unar -q -D -o "vendor/haxial/KDX___Haxial_Bundle/nested/RAT1080-Mac" \
  "vendor/haxial/KDX___Haxial_Bundle/extracted/KDX & Haxial Bundle/Haxial Remote Access 108.sit"
for p in RATClient RATServer; do
  re/ghidra /work/projects "${p}1080-Mac" -import "/work/bin/KDX___Haxial_Bundle/nested/RAT1080-Mac/$p"
done
# older 1.x builds, as project/binary (see "Across versions" in framing.md)
for p in KDXClient1320-Win/KDXClient.exe KDXClient1400-Win/KDXClient.exe \
    KDXClient1500-Win/KDXClient.exe KDXClient1520-Win/KDXClient.exe \
    KDXServer1300-Win/KDXServer.exe KDXServer1500-Win/KDXServer.exe \
    KDXServer1520-Win/KDXServer.exe KDXServer1520-Lnx/KDXServer.lexe \
    KDXServer1600-Lnx/KDXServer.lexe KDXTrackerServ1110-Win/KDXTracker.exe; do
  d=${p%%/*}
  re/ghidra /work/projects "$d" -import "/work/bin/$d/extracted/$d/${p#*/}"
done
re/ghidra /work/projects KDXClient1110-Win -import /work/bin/KDXClient-Win/extracted/KDXClient1110-Win/KDXClient.exe
re/ghidra /work/projects KDXClientBETA4-Lnx -import /work/bin/KDXClient-Lnx-beta4/extracted/KDXClientBETA4-Lnx/KDXClient.lexe
re/ghidra /work/projects KDXClientBETA5-Lnx -import /work/bin/KDXClient-Lnx-beta5/extracted/KDXClientBETA5-Lnx/KDXClient.lexe
# run scripts against the analyzed program without re-analysis
re/ghidra /work/projects KDXServer1620-Lnx -process KDXServer.lexe -noanalysis -readOnly -scriptPath /work/scripts \
  -postScript decompile.py 0x08085a04 -postScript callers.py 0x08085328
```

Scripts (PyGhidra / Python 3):
- `overview.py` exports functions, network imports, constant sites, and
  strings (including Haxial's length-prefixed strings) with the functions that
  reference them. It then decompiles every "anchor" function to
  `re/out/<project>/`.
- `decompile.py <addr|name>...` decompiles functions to
  `re/out/<project>/decomp/`.
- `find_scalars.py <hex>...` lists instructions that use the given constants.
- `callers.py <addr>...` lists call sites.
- `fnptr_stores.py <offset>` finds code that stores a function pointer at
  `[reg + offset]`, which is how callbacks and hooks get installed.
- `disasm.py <addr> [count]` prints instructions with their references, for
  code the decompiler mangles (regparm calls, tail jumps).
- `xrefs.py <text>...` finds a byte string and what references it, two levels
  deep.
- `jumptable.py <table> <count>` prints each jump table entry with the string
  its target loads, such as the message name tables.
- `import_callers.py <name>...` lists the call sites of imported functions,
  such as `send` or `connect`.
- `decompile_all.py` decompiles every function into one file,
  `re/out/<project>/all.c`, with a `//// <address> <name>` line before each,
  for grepping. Both decompile scripts share `decomp_util.py`, which retries a
  function that fails on an indirect call with guessed `cdecl` prototypes and
  marks the result with a `NOTE` comment.
- `dump_bytes.py <addr> <count>` prints the program's bytes at an address,
  such as a lookup table.
- `call_args.py <addr>...` prints each decompiled call to a function with
  its arguments, such as the receive caps passed to a cap setter.

`re/scan_consts.py` runs without Ghidra. It reports which header scramble
constants (`%KDX` and `%HGC`) each binary has, for x86 and PowerPC builds
alike: `python3 -I re/scan_consts.py vendor/haxial/*/extracted/*/KDX*`.

`re/name_table.py` also runs without Ghidra, on the `all.c` of a PowerPC Mac
build. Those builds name each message type with a tree of `if` tests, and the
script evaluates the tree for each type and reads the names from the binary.
For Server 1.000:

```sh
python3 -I re/name_table.py re/out/KDXServer1000-Mac/all.c 1000ff90 \
  vendor/haxial/kdx-server-1000/extracted/KDXServer1000-Mac/KDXServer \
  "Server History Added" 183
```

The 0.9x builds return a TOC slot instead of an offset; for them, pass
`--toc` and the first name of the block, `"Set Identity"`. The landmarks below
give each build's name function.

`callers.py` takes a function's address. To find the code that reads a
table, give the table's address to `find_scalars.py`. Each run logs a
`java.net.UnknownHostException` because the container has no network;
ignore it.

`re/out/` holds decompiled Haxial code, so it stays local and is never
committed. Write findings into `docs/protocol/` instead, citing function
addresses.

## Without Docker

Cloud sessions may have no Docker daemon. If GitHub release downloads work,
the official release is simplest: it ships a glibc decompiler, so only
PyGhidra needs installing.

<!-- nowrap -->
```sh
curl -fsSLO https://github.com/NationalSecurityAgency/ghidra/releases/download/Ghidra_12.1.4_build/ghidra_12.1.4_PUBLIC_20260921.zip
unzip -q ghidra_12.1.4_PUBLIC_20260921.zip && mv ghidra_12.1.4_PUBLIC /opt/ghidra
python3 -m venv /opt/pyghidra-venv
/opt/pyghidra-venv/bin/pip install --no-index -f /opt/ghidra/Ghidra/Features/PyGhidra/pypkg/dist pyghidra
```

If GitHub downloads are blocked, Alpine's package works instead: Ghidra 12.1.2
in edge/testing, a near match for 12.1.4. Its native decompiler links against
musl, so rebuild it from the source the package ships. This needs a JDK 21,
Python 3, `make`, and `g++`.

```sh
# unpack the package (an .apk is a gzipped tar)
curl -fsSO https://dl-cdn.alpinelinux.org/alpine/edge/testing/x86_64/ghidra-12.1.2-r1.apk
mkdir pkg && tar -xzf ghidra-12.1.2-r1.apk -C pkg && mv pkg/usr/share/ghidra /opt/ghidra
# rebuild the decompiler for glibc; the x86 .sla files ship compiled, so skip sleigh
cp -r /opt/ghidra/Ghidra/Features/Decompiler/src/decompile/cpp /tmp/decomp
make -C /tmp/decomp -j4 ghidra_opt   # one goal per make run, or it builds every tool
cp /tmp/decomp/ghidra_opt /opt/ghidra/Ghidra/Features/Decompiler/os/linux_x86_64/decompile
# PyGhidra from the bundled wheels
python3 -m venv /opt/pyghidra-venv
/opt/pyghidra-venv/bin/pip install --no-index -f /opt/ghidra/Ghidra/Features/PyGhidra/pypkg/dist pyghidra
```

Then use `re/ghidra-native` wherever the examples above say `re/ghidra`. It
takes the same arguments, links the same `/work` paths, and runs Ghidra
under `unshare -n` so it has no network. `GHIDRA_HOME` and
`PYGHIDRA_PYTHON` override the `/opt` paths above.

<!-- nowrap -->
```sh
re/ghidra-native /work/projects KDXServer1620-Lnx -import /work/bin/KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe
```

Projects made by 12.1.4 may not open in 12.1.2, so import the binaries again.
The addresses are the same.

Message types the protocol reference does not cover yet are listed in
[message-types.md](message-types.md).

## Server 1.620 landmarks

| Address | What |
|---|---|
| `0x08085328` | create connection object (magic `0x2aa24aec`, sub-protocol, sub-version, hello nonce from time and random bytes) |
| `0x0808529c` | set challenge table (default "All your base…") |
| `0x08085500` | set login name + 32-byte account key (also runs the Twofish key schedule) |
| `0x08085a04` | handshake state machine |
| `0x080872f4` / `0x0808751c` | send HELLO / send PROOF |
| `0x080876e8` | validate HELLO header and return its length |
| `0x0808584c` | verify the peer's PROOF against a candidate key |
| `0x0805270c` | server login callback (guest, session-attach, account lookup via `0x08054900`) |
| `0x08052ad0` | server accept: creates the connection with `%KDX`, sub-version 0x20, story table |
| `0x080863b4` / `0x080868b4` / `0x08086a9c` | session: send message / send header only / send encrypted chunk |
| `0x08086108` / `0x080879c4` | session: receive and validate header / ECB-decrypt buffered data |
| `0x080856cc` | set the connection's receive cap |
| `0x0804a510` | header scramble hook, installed by `0x08052ad0` |
| `0x08066024` | Twofish decrypt block |
| `0x080669cc` | account_key(password): SHA-1 + FNV-1 |
| `0x0807bbfc` / `0x0807bc64` | SHA-1 (one-shot / init) |
| `0x0806565c` / `0x08062840` | Twofish encrypt block / key schedule |
| `0x0806fcbc` | FNV-1 variant (seeded) |
| `0x0807aac0` | RNG |
| `0x0804a454` / `0x0804a4b4` | LCG XOR (`0xa5a16c4a`/`0x41d28485`/`0x322b`) for tracker registration datagrams |
| `0x08060e4c` | send a registration datagram to each tracker in the settings |
| `0x0806fa28` | CRC-32 (poly 0x04c11db7, MSB first, caller's initial value) |
| `0x08060268` | parse the settings file: `%KDX`, `SSTG`, version 1 |
| `0x0805f754` / `0x08061c10` | build the settings blob (the file's sections only when writing the file) / parse one tracker record |
| `0x0805f598` / `0x0805f638` | [170 Get Server Settings](../docs/protocol/messages/administration.md#m170) / [172 Set Server Settings](../docs/protocol/messages/administration.md#m172) |
| `0x080535b4` | settings defaults: port 10700, user count 0x2ba9 (kept XOR'd), random 12-byte server ID |
| `0x080526e0` | handshake version callback: `%KDX` with sub-version 0x10 only |
| `0x08066fd8` / `0x08066c14` | raise error (code, module, line) / format "ID x/y @ TRNnnn" |
| `0x080528c8` | session read loop: drops replies, updates idle time, calls the dispatcher |
| `0x0804fdac` | message dispatcher (type → handler); catch at `0x0805090c` sends Status (1) |
| `0x08086640` / `0x080865c0` | send Status (1): error form / success form |
| `0x08086760` | decode Status (1) |
| `0x08049d14` | message type → name (jump table at `0x080abc6c`) |
| `0x08066d04` | error code → text (codes at `0x080b1dc0`, text at `0x080b1f00`) |
| `0x0804ad64` | broadcast a message to all users |
| `0x0805c87c` | send a message to the users whose class is in a class bitmap ([613 News Message Posted](../docs/protocol/messages/news.md#m613)) |
| `0x0804af04` / `0x0804b304` | encode a user record / handle [100 Set Identity](../docs/protocol/messages/session.md#m100) (hidden marker check) |
| `0x0804b114` | post-login: sends [105 Server Info](../docs/protocol/messages/session.md#m105), [107 Server Greeting](../docs/protocol/messages/session.md#m107), [106 Server Icon](../docs/protocol/messages/session.md#m106), [213 Must Join Chat](../docs/protocol/messages/chat.md#m213) |
| `0x0804b6d4` / `0x0804b738` | [110 Set Mini User Icon](../docs/protocol/messages/session.md#m110) handler / send [107 Server Greeting](../docs/protocol/messages/session.md#m107) |
| `0x08061d80` | write a server history record and push [183 Server History Added](../docs/protocol/messages/administration.md#m183) |
| `0x0804a930` | close a connection and write its [history record](../docs/protocol/messages/administration.md#m184) by the connection's kind: 0xba, 0xbb, or 0x385 |
| `0x080969f8` / `0x08069880` / `0x08096b4c` | file path: decode / validate / join to a host path |
| `0x0804ef00` / `0x0804f8d0` | [422 Volume Info](../docs/protocol/messages/files.md#m422) builder (editable bits `caps & 2 \| 1`) / [423 Set Volume Info](../docs/protocol/messages/files.md#m423) handler |
| `0x08096780` / `0x08096530` / `0x08094e6c` | Linux volume stubs: capabilities (0x39) / rename (throws 0x10005) / set comments (empty) |
| `0x08052194` / `0x0805234c` | transfer connection: dispatcher / read loop that switches to streaming. The dispatcher handles:<br>[400 Get File List](../docs/protocol/messages/files.md#m400)<br>[402 Create Folder](../docs/protocol/messages/files.md#m402)<br>[412 Download File](../docs/protocol/messages/files.md#m412)<br>[415 Upload File](../docs/protocol/messages/files.md#m415)<br>[900 Open View Display](../docs/protocol/messages/view-display.md#m900)<br>[904 View Display Mouse](../docs/protocol/messages/view-display.md#m904)<br>[905 View Display Keyboard](../docs/protocol/messages/view-display.md#m905) |
| `0x08050984` / `0x080512b4` | [412 Download File](../docs/protocol/messages/files.md#m412): request / data stream |
| `0x08051750` / `0x08051dec` | [415 Upload File](../docs/protocol/messages/files.md#m415): request / data stream |
| `0x0804a930` | close a connection: history record [185 Disconnected](../docs/protocol/messages/administration.md#m185), or [186 to 187](../docs/protocol/messages/administration.md#m186) for a transfer cut short |
| `0x0804a36c` / `0x0806a10c` / `0x0806b130` | clean up an upload's name / extension of a kind / kind table lookup (54 kinds at `0x080b2580`) |
| `0x0809553c` | an item's comment: always empty on Linux |
| `0x08094558` / `0x080945e0` | file: 64-bit fork size (`stat64`) / read a chunk at a 64-bit offset (`lseek64`) |
| `0x08095830` / `0x08095104` | Linux item details: entries for [401 File List](../docs/protocol/messages/files.md#m401) / one item for [410 File/Folder Info](../docs/protocol/messages/files.md#m410) |
| `0x08096e88` | Linux volume details: disk type and icon from the mount table |
| `0x080551b0` | account privilege check for [507 Create Account](../docs/protocol/messages/accounts.md#m507) and [511 Set Account](../docs/protocol/messages/accounts.md#m511): effective bits vs the requester's (0x640005) |
| `0x08054900` | account lookup at login: effective privileges, flood limit, speed limit, and color from the class or account |
| `0x08052440` | per-user download speed limit from class +0x26, sent as [419 Notify Speed Limit](../docs/protocol/messages/files.md#m419) |
| `0x080553c8` | [504 Set Account Class](../docs/protocol/messages/accounts.md#m504): stores privileges, flood limit, speed limit, color, and strings |
| `0x0805572c` | [506 Account Class List](../docs/protocol/messages/accounts.md#m506) encoder: name only, zeros elsewhere |
| `0x08066a90` | is the key the empty password's key |
| `0x080566bc` | [513 Account List](../docs/protocol/messages/accounts.md#m513) encoder: modification time, overrides, and color for each account |
| `0x0808e010` / `0x0808e590` | record store: insert / resize a record in place; neither writes the new bytes, so the padding keeps old bytes |
| `0x0805c0f0` / `0x0805c344` / `0x0805c498` | [900 Open View Display](../docs/protocol/messages/view-display.md#m900), answered with [902 View Display Params](../docs/protocol/messages/view-display.md#m902) and [903 View Display Update](../docs/protocol/messages/view-display.md#m903)<br>/ [904 View Display Mouse](../docs/protocol/messages/view-display.md#m904)<br>/ [905 View Display Keyboard](../docs/protocol/messages/view-display.md#m905) |
| `0x0805bb54` / `0x0805ba44` / `0x0805c5bc` | view display: grab and diff the screen, send [903 View Display Update](../docs/protocol/messages/view-display.md#m903) / run encoder / two-color encoder |
| `0x0804fc40` | per-request flood counter: warnings, then a 2-hour ban |
| `0x0804b7c8` | timer: license reminder ([155 Rcv Broadcast Message](../docs/protocol/messages/administration.md#m155)) to users whose [118 (unnamed)](../docs/protocol/messages/session.md#m118) value was 0 |
| `0x0804b9b0` | [142 Get Connection Monitor Info](../docs/protocol/messages/monitoring.md#m142): connection and transfer records |
| `0x0804c42c` | [150 Disconnect User](../docs/protocol/messages/administration.md#m150): ban rule, [151 Disconnect Message](../docs/protocol/messages/administration.md#m151) |
| `0x0804c8a8` | [152 Get User Info](../docs/protocol/messages/administration.md#m152), answered with [153 User Info](../docs/protocol/messages/administration.md#m153) |
| `0x0804d1a8` | [154 Send Broadcast Message](../docs/protocol/messages/administration.md#m154) |
| `0x08062674` / `0x080627f8` | [180 Server History Join](../docs/protocol/messages/administration.md#m180) / [182 Server History Leave](../docs/protocol/messages/administration.md#m182) |
| `0x08061598` / `0x0806172c` | [174 Shutdown Server](../docs/protocol/messages/administration.md#m174) / [175 Upgrade Server Software](../docs/protocol/messages/administration.md#m175) |
| `0x0806155c` | timer: shut down after [174 Shutdown Server](../docs/protocol/messages/administration.md#m174) and [175 Upgrade Server Software](../docs/protocol/messages/administration.md#m175); mode bit 2 halts, bit 1 reboots the host |
| `0x080916e4` | run `/sbin/shutdown -h` or `-r now` |
| `0x08092db8` | open a file by folder and name; 0x30067 when missing |
| `0x0805b8f4` | [804 Exit/Terminate Process](../docs/protocol/messages/processes.md#m804) |
| `0x08090eb0` | current time: u64 ms since 1900 |
| `0x0805e324` | read the news file when the server starts |
| `0x0805e790` | write all the newsgroups and their messages to the news file |
| `0x0805ed88` | move old news into `News Archives` past 1.5 × the archive size |
| `0x0805c8f8` / `0x0805ce60` / `0x0805cc24` | [600 Create Newsgroup](../docs/protocol/messages/news.md#m600) / [604 Set Newsgroup](../docs/protocol/messages/news.md#m604) / [602 Get Newsgroup](../docs/protocol/messages/news.md#m602) handlers |
| `0x0805d038` / `0x0805d2e8` | [605 Get Newsgroup List](../docs/protocol/messages/news.md#m605) / [607 Get News Messages](../docs/protocol/messages/news.md#m607) handlers |
| `0x0805d54c` / `0x0805d758` | [609 Get News Message](../docs/protocol/messages/news.md#m609) / [611 Post News Message](../docs/protocol/messages/news.md#m611) handlers |
| `0x0805f09c` / `0x0805f230` | copy news records into [608 News Messages](../docs/protocol/messages/news.md#m608) / [610 News Message](../docs/protocol/messages/news.md#m610), without the login unless privilege 74 |
| `0x0805e324` / `0x0805e790` | load / save the news file (`%KDX` `NUUZ`, version 2) |
| `0x0805a110` | [222 Get Chat DCC Addresses](../docs/protocol/messages/chat.md#m222) |
| `0x08058710` / `0x08058d74` / `0x08058eac` | [202 Join Chat](../docs/protocol/messages/chat.md#m202) / [207 Send Chat Text](../docs/protocol/messages/chat.md#m207) / [209 Set Chat Topic](../docs/protocol/messages/chat.md#m209); each checks one class bitmap of the chat |
| `0x080591ac` / `0x080594dc` | [211 Chat Invite](../docs/protocol/messages/chat.md#m211) / [214 Get Chat List](../docs/protocol/messages/chat.md#m214) |
| `0x0808f788` / `0x0808f6cc` | allocate zeroed memory / allocate without zeroing |
| `0x0804a310` | "Unknown!" stub of the name table at `0x080abc6c` |
| `0x0804d454` | a user's base folder from privileges 22, 24, and 23, the login, and the class |
| `0x0804d938` / `0x0804e0f8` / `0x0804e4ec` | [400 Get File List](../docs/protocol/messages/files.md#m400) / [402 Create Folder](../docs/protocol/messages/files.md#m402) / [403 Create Alias](../docs/protocol/messages/files.md#m403) |
| `0x0804e980` / `0x0804ebd8` / `0x0804f684` | [405 Move To Trash](../docs/protocol/messages/files.md#m405) / [407 Move File/Folder](../docs/protocol/messages/files.md#m407) / [411 Set File/Folder Info](../docs/protocol/messages/files.md#m411) |
| `0x0806a1bc` / `0x08069b58` | kind of a name and attributes / kind → code for [401 File List](../docs/protocol/messages/files.md#m401) |
| `0x0806b060` / `0x0806b2b4` / `0x08081f60` | alias name (`stem alias.ext`) / extension within the last 9 bytes / UTF-8-safe cut |
| `0x08094084` / `0x08091820` | check a name in a path / errno → error code |
| `0x08057e5c` / `0x08057cfc` / `0x08057bb8` | folder access check / governing item of a path / tag and owner of a name |
| `0x08057f2c` | same bracket text in two names, for [411 Set File/Folder Info](../docs/protocol/messages/files.md#m411) |
| `0x080572f0` / `0x08057460` / `0x08057534` | [1100 Create Folder Access](../docs/protocol/messages/folder-access.md#m1100) / [1101 Delete Folder Access](../docs/protocol/messages/folder-access.md#m1101) / [1103 Get Folder Access](../docs/protocol/messages/folder-access.md#m1103) |
| `0x08057634` / `0x080578d8` | [1105 Set Folder Access](../docs/protocol/messages/folder-access.md#m1105) / [1106 Get Folder Access List](../docs/protocol/messages/folder-access.md#m1106) |
| `0x0805707c` | make the built-in folder access items `DB`, `UL`, and `[Default]` |

Other binaries, by Ghidra project. The 0.9x Mac builds are PowerPC PEF;
their TOC slots are `lwz rN,off(r2)` from the data section's start. Ghidra
12.1.4's PEF loader fails on NetFone 1.400's relocations.

| Project | Address | What |
|---|---|---|
| `KDXClientBETA5-Lnx` | `0x08126aac` | message name jump table, indexed by type − 8 |
| `KDXClientBETA5-Lnx` | `0x0804d7b4` | message dispatcher (type → handler) |
| `KDXClientBETA5-Lnx` | `0x08084020` / `0x08080734` | [213 Must Join Chat](../docs/protocol/messages/chat.md#m213) handler / open a chat window and send [202 Join Chat](../docs/protocol/messages/chat.md#m202) |
| `KDXClientBETA5-Lnx` | `0x08082b90` / `0x08084344` | [203 Chat Window Info](../docs/protocol/messages/chat.md#m203) handler / [216 Create Private Chat (R)](../docs/protocol/messages/chat.md#m216) handler |
| `KDXClientBETA5-Lnx` | `0x0808118c` / `0x08083408` | send [207 Send Chat Text](../docs/protocol/messages/chat.md#m207) / [208 Receive Chat Text](../docs/protocol/messages/chat.md#m208) handler |
| `KDXClientBETA5-Lnx` | `0x080823a0` / `0x080846b0` | chat editor: send [217 Create Chat](../docs/protocol/messages/chat.md#m217) or [220 Set Chat](../docs/protocol/messages/chat.md#m220) / [219 Chat Info](../docs/protocol/messages/chat.md#m219) handler |
| `KDXClientBETA5-Lnx` | `0x08141c6c` | chat editor window resource: the Interview Mode check box (`intv`) |
| `KDXClientBETA5-Lnx` | `0x0804bac0` | connect; default port by type (10700, 10600, 10800, 10900) |
| `KDXClientBETA5-Lnx` | `0x0812c760` | account editor privilege table: {label, bit} pairs |
| `KDXClientBETA5-Lnx` | `0x0805c398` / `0x0805b518` | [503 Account Class Info](../docs/protocol/messages/accounts.md#m503) handler / send [504 Set Account Class](../docs/protocol/messages/accounts.md#m504) |
| `KDXClientBETA5-Lnx` | `0x0805c6ec` / `0x0805b6ac` | [510 Account Info](../docs/protocol/messages/accounts.md#m510) handler / send [507 Create Account](../docs/protocol/messages/accounts.md#m507) or [511 Set Account](../docs/protocol/messages/accounts.md#m511) |
| `KDXClientBETA5-Lnx` | `0x0805bfa4` / `0x08059424` | [506 Account Class List](../docs/protocol/messages/accounts.md#m506) handler / draw a [513 Account List](../docs/protocol/messages/accounts.md#m513) row (`+`, `-`, or `±` from the overrides) |
| `KDXClientBETA5-Lnx` | `0x0804c01c` | send [118 (unnamed)](../docs/protocol/messages/session.md#m118) (license report) on a timer |
| `KDXClientBETA5-Lnx` | `0x0804e490` / `0x0804e554` | [108 Ping](../docs/protocol/messages/session.md#m108) timer tick (300 s) / start or stop the timer by the preference |
| `KDXClientBETA5-Lnx` | `0x08080a88` / `0x0812efe0` | chat commands (`/away`, `/afk`, `/back`, `/xicon`) / the 20 FNV-1 hashes (seed 0) of the `/xicon` words |
| `KDXClientBETA5-Lnx` | `0x0804e6b8` / `0x08128ed4` | menu command dispatcher / its jump table, by command ID |
| `KDXClientBETA5-Lnx` | `0x0804d654` | build the [100 Set Identity](../docs/protocol/messages/session.md#m100) user record |
| `KDXClientBETA5-Lnx` | `0x08052e60` / `0x08052fd4` | [151 Disconnect Message](../docs/protocol/messages/administration.md#m151) / [153 User Info](../docs/protocol/messages/administration.md#m153) handler |
| `KDXClientBETA5-Lnx` | `0x0806cbb4` / `0x0806bf18` | [181 Server History Join (R)](../docs/protocol/messages/administration.md#m181) handler / read a history record |
| `KDXClientBETA5-Lnx` | `0x0806cda0` | read a connection monitor record |
| `KDXClientBETA5-Lnx` | `0x080542b4` | draw a user list row: account color strip, background (gradient with flag bit 2), text color |
| `KDXClientBETA5-Lnx` | `0x080561c0` / `0x08056a54` | [102 User Changed](../docs/protocol/messages/session.md#m102) handler (color timer for flag bit 1) / add a user from a record |
| `KDXClientBETA5-Lnx` | `0x0804c444` / `0x080672ec` | user icon: decode / encode (kind 1 or 3) |
| `KDXClientBETA5-Lnx` | `0x0808bbb8` / `0x0808e90c` | icon bitmap of [106 Server Icon](../docs/protocol/messages/session.md#m106): decode / encode |
| `KDXClientBETA5-Lnx` | `0x080eb4c4` | decode Status (1) |
| `KDXClientBETA5-Lnx` | `0x0808fae4` / `0x0808f77c` / `0x0808efcc` | DCC listener / accept / login callback |
| `KDXClientBETA5-Lnx` | `0x0805e6d4` | send [1100 Create Folder Access](../docs/protocol/messages/folder-access.md#m1100) or [1105 Set Folder Access](../docs/protocol/messages/folder-access.md#m1105) |
| `KDXClientBETA5-Lnx` | `0x0805ec20` / `0x0805efc8` | [1104 Folder Access Info](../docs/protocol/messages/folder-access.md#m1104) handler / [1107 Folder Access List](../docs/protocol/messages/folder-access.md#m1107) handler |
| `KDXClientBETA5-Lnx` | `0x0805d030` | folder access editor: toggle permission bits of one rule |
| `KDXClientBETA5-Lnx` | `0x0808f3e0` / `0x0808eefc` / `0x0808ff64` | DCC primary connection loop / send [117 SKPK](../docs/protocol/messages/session.md#m117) / handle [117 SKPK](../docs/protocol/messages/session.md#m117) |
| `KDXClientBETA5-Lnx` | `0x08092240` / `0x08094074` / `0x08094218` | voice: open secondary connection / handle [1000 Start Voice](../docs/protocol/messages/voice.md#m1000) / handle [1001 Start Voice (R)](../docs/protocol/messages/voice.md#m1001) |
| `KDXClientBETA5-Lnx` | `0x08093ae0` / `0x08093670` / `0x0809455c` | voice: send [1002 Set Voice Format](../docs/protocol/messages/voice.md#m1002) / send [1003 Voice Data](../docs/protocol/messages/voice.md#m1003) / receive [1003 Voice Data](../docs/protocol/messages/voice.md#m1003) (IMA ADPCM) |
| `KDXClientBETA5-Lnx` | `0x0808f1ac` / `0x080946a8` / `0x080943a0` | voice connection loop / record and encode audio / handle [1002 Set Voice Format](../docs/protocol/messages/voice.md#m1002) |
| `KDXClientBETA5-Lnx` | `0x0807d9b0` / `0x0807dcf0` / `0x0804c550` | send [300 Send Private Message](../docs/protocol/messages/private-messages.md#m300) to a user's connection, server or DCC (typed / queued) / error text for class 0x64 codes |
| `KDXClientBETA5-Lnx` | `0x0806f9d8` / `0x0806f36c` | view display: connection loop / [903 View Display Update](../docs/protocol/messages/view-display.md#m903) pixel decoder |
| `KDXClientBETA5-Lnx` | `0x0806f864` | [903 View Display Update](../docs/protocol/messages/view-display.md#m903) handler: resize the frame buffer, decode, redraw the rectangle |
| `KDXClientBETA5-Lnx` | `0x0811667c` | X key event: keysym to USB HID usage through the tables at `0x081681e0` (Latin-1) and `0x081680e0` (0xff00 keysyms) |
| `KDXClientBETA5-Lnx` | `0x08074a6c` / `0x080b06f0` | [401 File List](../docs/protocol/messages/files.md#m401) handler / kind text and icon from a kind code |
| `KDXClientBETA5-Lnx` | `0x08075268` / `0x08074254` | [410 File/Folder Info](../docs/protocol/messages/files.md#m410) handler (info window) / send [411 Set File/Folder Info](../docs/protocol/messages/files.md#m411) with a flag per edited field |
| `KDXClientBETA5-Lnx` | `0x080771cc` / `0x08077d9c` | send [412 Download File](../docs/protocol/messages/files.md#m412) and read its reply / send [415 Upload File](../docs/protocol/messages/files.md#m415) and read its reply |
| `KDXClientBETA5-Lnx` | `0x08116398` / `0x08116c10` | X modifier state to modifier bits / X button event: swap buttons 2 and 3, wheel, double and triple click bits |
| `KDXClientBETA5-Lnx` | `0x080758dc` / `0x08074420` | [422 Volume Info](../docs/protocol/messages/files.md#m422) handler / send [423 Set Volume Info](../docs/protocol/messages/files.md#m423) with a bit per edited field |
| `KDXClientBETA5-Lnx` | `0x080a0410` | make a text field read-only when its bit is clear |
| `KDXClientBETA5-Lnx` | `0x0806fc68` / `0x0806f1f4` | send [904 View Display Mouse](../docs/protocol/messages/view-display.md#m904) mouse / [905 View Display Keyboard](../docs/protocol/messages/view-display.md#m905) keyboard |
| `KDXClientBETA5-Lnx` | `0x0806b1b0` / `0x0806b68c` | tracker settings: read [711 TrackerServ Settings Info](../docs/protocol/messages/tracker.md#m711) / build [712 Set TrackerServ Settings](../docs/protocol/messages/tracker.md#m712) |
| `KDXClientBETA5-Lnx` | `0x0808bf08` / `0x0808c878` | server settings: read [171 Server Settings Info](../docs/protocol/messages/administration.md#m171) / build [172 Set Server Settings](../docs/protocol/messages/administration.md#m172) |
| `KDXClientBETA5-Lnx` | `0x08095c84` | GConsole connection ([4000 Open Window](../docs/protocol/messages/gconsole.md#m4000), [4001 Draw](../docs/protocol/messages/gconsole.md#m4001)) |
| `KDXClientBETA5-Lnx` | `0x0804b824` / `0x0804b938` | Connect dialog: check the peer's hello (`%HGC` switches table and scramble) / pick the connection kind by its version |
| `KDXClientBETA5-Lnx` | `0x0809aefc` | GConsole header scramble |
| `KDXClientBETA5-Lnx` | `0x080ea08c` / `0x080ea000` | create connection object (KDX story) / set challenge table at +0xa4, length at +0xa0 |
| `KDXClientBETA5-Lnx` | `0x080ec058` / `0x080ec280` / `0x080ea768` | challenge table: pick our challenge / answer the peer's / check the peer's response |
| `KDXClientBETA5-Lnx` | `0x08094be8` / `0x08095ac4` | GConsole: handle [4000 Open Window](../docs/protocol/messages/gconsole.md#m4000) / [4001 Draw](../docs/protocol/messages/gconsole.md#m4001) draw records |
| `KDXClientBETA5-Lnx` | `0x0809607c` / `0x08096188` | GConsole: send [4200 Key](../docs/protocol/messages/gconsole.md#m4200) / [4201 Mouse](../docs/protocol/messages/gconsole.md#m4201) |
| `KDXClientBETA5-Lnx` | `0x08069578` | tracker connection: sends [700 Get Tracker Group List](../docs/protocol/messages/tracker.md#m700)<br>dispatches:<br>[1 Status](../docs/protocol/messages/status.md#m1)<br>[107 Server Greeting](../docs/protocol/messages/session.md#m107)<br>[116 Your Address](../docs/protocol/messages/session.md#m116)<br>[701 Tracker Group List](../docs/protocol/messages/tracker.md#m701)<br>[703 Tracker Server List](../docs/protocol/messages/tracker.md#m703)<br>[711 TrackerServ Settings Info](../docs/protocol/messages/tracker.md#m711)<br>[713 Set TrackerServ Settings Done](../docs/protocol/messages/tracker.md#m713)<br>[721 TrackerServ Statistics](../docs/protocol/messages/tracker.md#m721) |
| `KDXClientBETA5-Lnx` | `0x08068bcc` / `0x08068da0` / `0x08069ac4` | [701 Tracker Group List](../docs/protocol/messages/tracker.md#m701) handler / [703 Tracker Server List](../docs/protocol/messages/tracker.md#m703) handler / send [702 Get Tracker Server List](../docs/protocol/messages/tracker.md#m702) |
| `KDXClientBETA5-Lnx` | `0x08089034` / `0x0808889c` | send [600 Create Newsgroup](../docs/protocol/messages/news.md#m600) or [604 Set Newsgroup](../docs/protocol/messages/news.md#m604) / send [611 Post News Message](../docs/protocol/messages/news.md#m611) |
| `KDXClientBETA5-Lnx` | `0x080898d0` / `0x08089bb4` | [603 Newsgroup Info](../docs/protocol/messages/news.md#m603) / [606 Newsgroup List](../docs/protocol/messages/news.md#m606) handlers |
| `KDXClientBETA5-Lnx` | `0x08089f4c` / `0x0808a300` | [608 News Messages](../docs/protocol/messages/news.md#m608) / [610 News Message](../docs/protocol/messages/news.md#m610) handlers |
| `KDXClientBETA5-Lnx` | `0x080692d0` | [721 TrackerServ Statistics](../docs/protocol/messages/tracker.md#m721) handler |
| `KDXClientBETA5-Lnx` | `0x0806a930` / `0x0806a990` | tracker settings group record: read / write |
| `KDXClientBETA5-Lnx` | `0x0808ac18` / `0x0808ae34` | tracker entry (upstream tracker): read / write |
| `KDXClient1600-Win` | `0x0046d0b0` / `0x0046d430` | create connection object / set its payload limit |
| `KDXClient1600-Win` | `0x00401000` | message type → name (jump table at `0x004c2c18`) |
| `KDXClient1600-Win` | `0x0046e860` / `0x0046ed70` | session: receive and validate header (0x40075 if over the limit) / send header only |
| `KDXClient1600-Win` | `0x00402310` | connect to a server; sets the payload limit to 0x100000 |
| `KDXClient1600-Win` | `0x004347c0` | send [600 Create Newsgroup](../docs/protocol/messages/news.md#m600) or [604 Set Newsgroup](../docs/protocol/messages/news.md#m604) |
| `KDXClient1600-Win` | `0x0041b970` / `0x00448830` | send [905 View Display Keyboard](../docs/protocol/messages/view-display.md#m905) keyboard / GConsole [4200 Key](../docs/protocol/messages/gconsole.md#m4200) |
| `KDXClient1600-Win` | `0x0041c430` / `0x00461850` | send [904 View Display Mouse](../docs/protocol/messages/view-display.md#m904) / key message to event (a repeat is event 7) |
| `KDXClient1600-Win` | `0x00463870` / `0x00463970` | modifier bits from the key state / key code to character; both index the key code table at `0x004ff1e8` |
| `KDXServer1600-Win` | `0x004170a0` | message type → name (jump table at `0x00471a18`) |
| `KDXServer1600-Win` | `0x00418dc0` / `0x00418fc0` / `0x00419110` | [900 Open View Display](../docs/protocol/messages/view-display.md#m900) / [904 View Display Mouse](../docs/protocol/messages/view-display.md#m904) mouse / [905 View Display Keyboard](../docs/protocol/messages/view-display.md#m905) keyboard |
| `KDXServer1600-Win` | `0x00401310` | close a connection and write its [history record](../docs/protocol/messages/administration.md#m184) by the connection's kind: 0xba, 0xbb, or 0x385 |
| `KDXServer1600-Win` | `0x00418850` / `0x00418740` / `0x00418470` | view display: grab and diff the screen, send [903 View Display Update](../docs/protocol/messages/view-display.md#m903) / run encoder / two-color encoder |
| `KDXServer1600-Win` | `0x004157b0` / `0x0042ff90` | handler for [113 Get Extra Server Info](../docs/protocol/messages/session.md#m113) / OS kind, version, and name from `GetVersionExA` |
| `KDXServer1600-Win` | `0x00418d60` | view display timer: grab again every 1500 ms |
| `KDXServer1600-Win` | `0x0041ffd0` | grab the primary screen: `BitBlt` from the desktop window into a 24-bit DIB |
| `KDXServer1600-Win` | `0x00420270` / `0x00420380` | inject a mouse event (`mouse_event`) / a key (`keybd_event`, through the key code table at `0x0047fe98`) |
| `KDXTrackerServ1110-Lnx` | `0x0804b378` | TCP message dispatcher:<br>[115 Get My Address](../docs/protocol/messages/session.md#m115)<br>[700 Get Tracker Group List](../docs/protocol/messages/tracker.md#m700)<br>[702 Get Tracker Server List](../docs/protocol/messages/tracker.md#m702)<br>[710 Get TrackerServ Settings](../docs/protocol/messages/tracker.md#m710)<br>[712 Set TrackerServ Settings](../docs/protocol/messages/tracker.md#m712)<br>[720 Get TrackerServ Statistics](../docs/protocol/messages/tracker.md#m720) |
| `KDXTrackerServ1110-Lnx` | `0x0804bd9c` | TCP accept: connection with `%KDX`, sub-version 0x30, story table; 5 per IP |
| `KDXTrackerServ1110-Lnx` | `0x0804bb78` / `0x0804bb4c` | login callback (guest or admin) / version callback |
| `KDXTrackerServ1110-Lnx` | `0x0804bbf8` | session read loop: sends [107 Server Greeting](../docs/protocol/messages/session.md#m107), calls the dispatcher, drops idle connections |
| `KDXTrackerServ1110-Lnx` | `0x0804c048` | UDP receive: decrypt and validate a registration |
| `KDXTrackerServ1110-Lnx` | `0x0804b960` / `0x0804b604` | register or refresh a server / build a server record |
| `KDXTrackerServ1110-Lnx` | `0x0804a370` / `0x0804a3d0` | LCG XOR copy / in place |
| `KDXTrackerServ1110-Lnx` | `0x08067ee4` | CRC-32 (same as server `0x0806fa28`) |
| `KDXTrackerServ1110-Lnx` | `0x0804abf4` / `0x0804adcc` | [700 Get Tracker Group List](../docs/protocol/messages/tracker.md#m700) handler (also expires servers) / [702 Get Tracker Server List](../docs/protocol/messages/tracker.md#m702) handler |
| `KDXTrackerServ1110-Lnx` | `0x0804cb90` / `0x0804cc10` / `0x0804cd88` | [710 Get TrackerServ Settings](../docs/protocol/messages/tracker.md#m710) handler / [712 Set TrackerServ Settings](../docs/protocol/messages/tracker.md#m712) handler / serialize settings (`%KDXTSTG`) |
| `KDXTrackerServ1110-Lnx` | `0x0804b180` | [720 Get TrackerServ Statistics](../docs/protocol/messages/tracker.md#m720) handler |
| `KDXTrackerServ1110-Lnx` | `0x0804aa30` / `0x0804ab2c` | add a group (sets the tracker-only flag) / drop all groups and server records |
| `KDXTrackerServ1110-Lnx` | `0x0804e81c` | parse an upstream tracker entry |
| `KDXTrackerServ1110-Lnx` | `0x0804ca60` | rebind TCP and UDP on a new port |
| `KDXTrackerServ1110-Lnx` | `0x0804d63c` | parse a `%KDXTSTG` settings blob ([712 Set TrackerServ Settings](../docs/protocol/messages/tracker.md#m712) and the settings file) |
| `KDXTrackerServ1110-Lnx` | `0x0804df70` | register with upstream trackers (flags bit 0) |
| `KDXTrackerServ1110-Lnx` | `0x0804e350` | upstream registration timer: register, then again in 400000 ms |
| `KDXTrackerServ1110-Lnx` | `0x0804c7a8` | init: default port, new server ID on the first run, default groups |
| `KDXTrackerServ1110-Lnx` | `0x0804bae0` | drop server records not seen for over 850 s |
| `KDXTrackerServ1110-Lnx` | `0x0804c540` | start: opens TCP and UDP on the port (default 10800) |
| `KDXTrackerServ1110-Win` | `0x00402960` / `0x00402330` / `0x00402040` | UDP receive / register or refresh a server / build a server record |
| `KDXTrackerServ1110-Win` | `0x00404360` / `0x00403840` | parse / serialize a `%KDXTSTG` settings blob |
| `KDXClient1110-Win` | `0x00460320` / `0x00460850` / `0x0045ef70` | session: receive and validate header / send header only / set receive cap |
| `KDXClient1320-Win` | `0x00464cf0` / `0x00465220` / `0x00463870` | session: receive and validate header / send header only / set receive cap |
| `KDXClient1400-Win` | `0x004677f0` / `0x00467d00` / `0x004663c0` | session: receive and validate header / send header only / set receive cap |
| `KDXClient1500-Win` | `0x0046d530` / `0x0046da40` / `0x0046c100` | session: receive and validate header / send header only / set receive cap |
| `KDXClient1520-Win` | `0x0046d7f0` / `0x0046dd00` / `0x0046c3c0` | session: receive and validate header / send header only / set receive cap |
| `KDXClientBETA4-Lnx` | `0x080e94a4` / `0x080e9c50` / `0x080e8a68` | session: receive and validate header / send header only / set receive cap |
| `KDXClientBETA5-Lnx` | `0x080eae6c` / `0x080eb618` / `0x080ea430` | session: receive and validate header / send header only / set receive cap |
| `KDXServer1300-Win` | `0x0042cf20` / `0x0042d450` / `0x0042ba90` | session: receive and validate header / send header only / set receive cap |
| `KDXServer1500-Win` | `0x004300e0` / `0x004305f0` / `0x0042ec90` | session: receive and validate header / send header only / set receive cap |
| `KDXServer1520-Win` | `0x00430240` / `0x00430750` / `0x0042edf0` | session: receive and validate header / send header only / set receive cap |
| `KDXServer1520-Lnx` | `0x0808ac04` / `0x0808b108` / `0x0808a248` | session: receive and validate header / send header only / set receive cap |
| `KDXServer1600-Win` | `0x004317a0` / `0x00431cb0` / `0x00430350` | session: receive and validate header / send header only / set receive cap |
| `KDXServer1600-Lnx` | `0x0808b71c` / `0x0808bc20` / `0x0808ad60` | session: receive and validate header / send header only / set receive cap |
| `KDXTrackerServ1110-Lnx` | `0x080885dc` / `0x08088ae0` / `0x08087c20` | session: receive and validate header / send header only / set receive cap |
| `KDXTrackerServ1110-Win` | `0x00414d00` / `0x00413990` | session: receive and validate header / set receive cap (no header-only send) |
| `KDXServer0921-Mac` | `0x10035790` / `0x10035b20` / `0x10035d10` | session: receive and validate header / send header only / receive header only |
| `KDXServer0921-Mac` | `0x10034560` | create connection object (sub-protocol, sub-version) |
| `KDXServer0921-Mac` | `0x10035480` | 0.9x handshake state machine |
| `KDXServer0921-Mac` | `0x10034fc0` / `0x100350b0` | send 0.9x HELLO / validate its header and return its length |
| `KDXServer0921-Mac` | `0x10035300` / `0x100351d0` | check the peer's 67-byte string, then send our HELLO / send the SHA-1 PROOF |
| `KDXServer0921-Mac` | `0x100353a0` | send the one-byte login reply (0x10 OK, 1 failed) |
| `KDXServer0921-Mac` | `0x1000a820` | SHA-1 (one-shot) |
| `KDXClient0921-Mac` | `0x10057db0` / `0x10057ea0` | send 0.9x HELLO / validate its header |
| `KDXClient0921-Mac` | `0x1001b410` | connect to a tracker (`%KDt`) |
| `KDXTrackerServ0902-Mac` | `0x10021c10` / `0x10021d00` | send 0.9x HELLO / validate its header |
| `KDXServer0921-Mac` | `0x100107b0` | account_key(password), the same as 1.x |
| `KDXServer0921-Mac` | `0x1000c1f0` | Twofish key schedule (q0 and q1 interleaved at `0x10048334`) |
| `KDXClient0921-Mac` | `0x10025450` | account_key(password) |
| `RATClient1080-Mac` | `0x10052b40` / `0x10052d30` / `0x10052c70` | create connection object (`%RAT`, 1) / set receive cap / set login name and key |
| `RATClient1080-Mac` | `0x100539e0` | 0.9x handshake state machine |
| `RATClient1080-Mac` | `0x10053500` / `0x10053610` / `0x10053860` | send 0.9x HELLO / validate its header / check the server's HELLO |
| `RATClient1080-Mac` | `0x10053730` | send the PROOF: SHA-1 of the key and the server's nonce |
| `RATClient1080-Mac` | `0x10013f10` / `0x10009a10` | account_key(password) / FNV-1 (seeded) |
| `RATClient1080-Mac` | `0x1000c940` / `0x1000c9b0` | SHA-1 (one-shot / init) |
| `RATClient1080-Mac` | `0x1000f950` | Twofish key schedule |
| `RATClient1080-Mac` | `0x10053d10` / `0x10053f70` | session: receive and validate header / send message |
| `RATClient1080-Mac` | `0x10004670` / `0x10006450` | connect to a server (cap 0xc0000) / open the second connection (cap 0x1000000) |
| `RATServer1080-Mac` | `0x1004e280` | 0.9x handshake state machine; state 5 checks the client's PROOF |
| `RATServer1080-Mac` | `0x1004e1a0` / `0x10056d00` | send the one-byte login reply (0x10 OK, 1 failed) / login callback: returns the account key |
| `RATServer1080-Mac` | `0x10008d60` / `0x1000bb20` | SHA-1 (one-shot) / Twofish key schedule |
| `RATServer1080-Mac` | `0x1004e5b0` / `0x1004e810` | session: receive and validate header / send message |
| `RATServer1080-Mac` | `0x10001380` / `0x10000640` | message dispatcher (type → handler) / log a request by name |
| `RATServer1080-Mac` | `0x100008a0` / `0x10001130` / `0x10000d10` | Get Process List / Get Volume List / Get Launch List (RAT types 100, 300, 200) |
| `RATServer1080-Mac` | `0x10002c50` / `0x10002d40` / `0x10002e50` | View Display Start / Mouse / Keyboard (RAT types 400, 403, 404) |
| `RATServer1080-Mac` | `0x10002850` / `0x10002720` / `0x100024f0` | view display: grab and diff the screen, send RAT type 402 / run encoder / two-color encoder |
| `RATServer1080-Mac` | `0x10001600` | send OS Info (RAT type 52) |
| `RATClient1080-Mac` | `0x10002d50` | message type → name |
| `KDXClient0921-Mac` | `0x100013f0` | message type → name (TOC slots, 79 names) |
| `KDXServer0921-Mac` | `0x10007e90` / `0x10007d50` | build the UDP tracker registration / its LCG XOR (the same as 1.x) |
| `KDXServer0949-Mac` | `0x1000d280` | message type → name (113 names) |
| `KDXServer0949-Mac` | `0x100581c0` | 0.9x handshake state machine |
| `KDXServer0949-Mac` | `0x10057ce0` / `0x10058040` | send 0.9x HELLO / check the peer's 67-byte string, then send our HELLO |
| `KDXServer0949-Mac` | `0x100580e0` | send the one-byte login reply (0x10 OK, 1 failed) |
| `KDXServer1000-Mac` | `0x1000ff90` | message type → name (134 names) |
| `KDXServer1000-Mac` | `0x1005ebe0` / `0x1005ee10` | create connection object (`%KDX`, sub-version 1, challenge table) / set receive cap |
| `KDXServer1000-Mac` | `0x1005fcb0` | check the 1.x HELLO: version 1, and a sub-version equal to its own |
| `KDXClient1000-Mac` | `0x10034ba0` | message type → name (the same 134 names) |
| `KDXClient1000-Mac` | `0x100987d0` | create connection object (`%KDX`, sub-version 1) |
| `KDXServer1000-Mac` | `0x10060270` / `0x100606c0` / `0x10010a40` | session: receive and validate header / send header only / header scramble (not a Ghidra function) |
| `KDXServer1000-Mac` | `0x10010fe0` / `0x10054270` | handler for [804 Exit/Terminate Process](../docs/protocol/messages/processes.md#m804) / quit or restart a process by its serial number |
| `KDXServer1000-Mac` | `0x10010bf0` / `0x10010cb0` / `0x10010d00` / `0x10053f20` | handlers for [800 Open Process Monitor](../docs/protocol/messages/processes.md#m800), [801 Close Process Monitor](../docs/protocol/messages/processes.md#m801), and [802 Get Process List](../docs/protocol/messages/processes.md#m802) / list processes |
| `KDXServer1000-Mac` | `0x1000eb60` / `0x10055b70` | handler for [113 Get Extra Server Info](../docs/protocol/messages/session.md#m113) / OS kind, version, and name from Gestalt |
| `KDXServer1000-Mac` | `0x100554d0` / `0x10018ac0` | MacRoman to pre-1.2 wire text / wire text to UTF-16 |
| `KDXServer1600-MacUnix` | `0x0003c334` / `0x0003c7b8` / `0x00003e70` | session: receive and validate header / send header only / header scramble (not a Ghidra function) |
| `KDXServer1600-MacUnix` | `0x00019470` | OS kind, version, and name from `uname` |
