# Capture gaps

Goal: every message type in the index `docs/protocol/messages/README.md` has
at least one capture, made with Client 1.620 beta 5 (Linux). No Wine, except
for View Display, which only a Windows server can serve (issue 06).

## What the captures hold now

The 24 captures in `captures/` decode fully (`kdx-dissect` with the lab
passwords; `crates/kdx-dissect/tests/captures.rs` checks them). These types
appear in at least one of them:

1, [100 to 118](../../docs/protocol/messages/session.md),
[140 to 143](../../docs/protocol/messages/monitoring.md),
[150 to 155](../../docs/protocol/messages/administration.md#m150),
[170 to 175](../../docs/protocol/messages/administration.md#m170),
[180 to 183](../../docs/protocol/messages/administration.md#m180),
[200 to 223](../../docs/protocol/messages/chat.md),
[300 Send Private Message](../../docs/protocol/messages/private-messages.md#m300),
[301 Incoming Private Message](../../docs/protocol/messages/private-messages.md#m301),
[400 to 403](../../docs/protocol/messages/files.md#m400),
[405 Move To Trash](../../docs/protocol/messages/files.md#m405),
[407 Move File/Folder](../../docs/protocol/messages/files.md#m407),
[409 to 423](../../docs/protocol/messages/files.md#m409),
[450 to 453](../../docs/protocol/messages/files.md#m450),
[502 to 513](../../docs/protocol/messages/accounts.md#m502),
[515 Account Deleted](../../docs/protocol/messages/accounts.md#m515),
[550 Change Own Password](../../docs/protocol/messages/accounts.md#m550),
[551 Change Own Password Done](../../docs/protocol/messages/accounts.md#m551),
[600 to 614](../../docs/protocol/messages/news.md),
[700 to 703](../../docs/protocol/messages/tracker.md#m700),
[710 to 713](../../docs/protocol/messages/tracker.md#m710),
[720 Get TrackerServ Statistics](../../docs/protocol/messages/tracker.md#m720),
[721 TrackerServ Statistics](../../docs/protocol/messages/tracker.md#m721),
[800 to 804](../../docs/protocol/messages/processes.md),
[900 Open View Display](../../docs/protocol/messages/view-display.md#m900),
[902 to 905](../../docs/protocol/messages/view-display.md#m902),
[1000 to 1002](../../docs/protocol/messages/voice.md#m1000),
[1100 to 1107](../../docs/protocol/messages/folder-access.md),
[4000 Open Window](../../docs/protocol/messages/gconsole.md#m4000),
[4001 Draw](../../docs/protocol/messages/gconsole.md#m4001),
[4200 Key](../../docs/protocol/messages/gconsole.md#m4200),
[4201 Mouse](../../docs/protocol/messages/gconsole.md#m4201).

[118 (unnamed)](../../docs/protocol/messages/session.md#m118) appears only in
`probe` (the kdx-probe tool), so no GUI client has been seen sending it.
[108 Ping](../../docs/protocol/messages/session.md#m108) from a GUI client
appears only once, in `linux-dcc-voice-failed` frame 169.
[117 SKPK](../../docs/protocol/messages/session.md#m117) appears only between
two clients (`linux-dcc-voice-failed`). Client 1.600 appears only in
`first-connect`; every other GUI capture uses Client 1.620 beta 5.

## Missing types

| Types | What | Issue |
|---|---|---|
| [102 User Changed](../../docs/protocol/messages/session.md#m102)<br>[106 Server Icon](../../docs/protocol/messages/session.md#m106)<br>[107 Server Greeting](../../docs/protocol/messages/session.md#m107) (GUI)<br>[110 Set Mini User Icon](../../docs/protocol/messages/session.md#m110)<br>[111 Mini User Icon Changed](../../docs/protocol/messages/session.md#m111)<br>[112 (unnamed)](../../docs/protocol/messages/session.md#m112) (GUI)<br>[113 Get Extra Server Info](../../docs/protocol/messages/session.md#m113) and [114 Extra Server Info](../../docs/protocol/messages/session.md#m114) (GUI)<br>[172 Set Server Settings](../../docs/protocol/messages/administration.md#m172)<br>[173 Set Server Settings Done](../../docs/protocol/messages/administration.md#m173)<br>[183 Server History Added](../../docs/protocol/messages/administration.md#m183)<br>[419 Notify Speed Limit](../../docs/protocol/messages/files.md#m419) | session, server settings, history | 01 (done) |
| [201 Delete Chat](../../docs/protocol/messages/chat.md#m201)<br>[213 Must Join Chat](../../docs/protocol/messages/chat.md#m213)<br>[217 Create Chat](../../docs/protocol/messages/chat.md#m217)<br>[220 Set Chat](../../docs/protocol/messages/chat.md#m220)<br>[221 Chat Deleted](../../docs/protocol/messages/chat.md#m221)<br>[222 Get Chat DCC Addresses](../../docs/protocol/messages/chat.md#m222)<br>[223 Chat DCC Addresses](../../docs/protocol/messages/chat.md#m223) | chat rooms | 02 (done) |
| [423 Set Volume Info](../../docs/protocol/messages/files.md#m423) | files | 03 (done) |
| [514 Account Changed](../../docs/protocol/messages/accounts.md#m514)<br>[1101 Delete Folder Access](../../docs/protocol/messages/folder-access.md#m1101)<br>[1102 Folder Access Deleted](../../docs/protocol/messages/folder-access.md#m1102)<br>[1105 Set Folder Access](../../docs/protocol/messages/folder-access.md#m1105) | accounts and folder access | 04 (done; [514 Account Changed](../../docs/protocol/messages/accounts.md#m514) is never sent) |
| [700 to 703](../../docs/protocol/messages/tracker.md#m700)<br>[710 to 713](../../docs/protocol/messages/tracker.md#m710)<br>[720 Get TrackerServ Statistics](../../docs/protocol/messages/tracker.md#m720)<br>[721 TrackerServ Statistics](../../docs/protocol/messages/tracker.md#m721)<br>tracker UDP registration | tracker | 05 (done) |
| [900 to 905](../../docs/protocol/messages/view-display.md) | View Display | 06 (done; [901 Close View Display](../../docs/protocol/messages/view-display.md#m901) is never sent) |
| [1003 Voice Data](../../docs/protocol/messages/voice.md#m1003) | voice data | 07 (ready-for-human) |
| [174 Shutdown Server](../../docs/protocol/messages/administration.md#m174)<br>[175 Upgrade Server Software](../../docs/protocol/messages/administration.md#m175)<br>[804 Exit/Terminate Process](../../docs/protocol/messages/processes.md#m804) | shutdown, upgrade, processes | 08 (done; [175 Upgrade Server Software](../../docs/protocol/messages/administration.md#m175) only fails) |
| [175 Upgrade Server Software](../../docs/protocol/messages/administration.md#m175) succeeding<br>its [151 Disconnect Message](../../docs/protocol/messages/administration.md#m151)<br>the relaunched server | server downgrade to 1.600 through [175 Upgrade Server Software](../../docs/protocol/messages/administration.md#m175) | 10 (done) |
| none new | multi-byte text in names, chat, messages, news, nicks | 09 (done) |
| [4000 Open Window](../../docs/protocol/messages/gconsole.md#m4000)<br>[4001 Draw](../../docs/protocol/messages/gconsole.md#m4001)<br>[4200 Key](../../docs/protocol/messages/gconsole.md#m4200)<br>[4201 Mouse](../../docs/protocol/messages/gconsole.md#m4201)<br>GConsole on TCP 10900 | GConsole, against a peer of our own | 11 (done) |
| [903 View Display Update](../../docs/protocol/messages/view-display.md#m903) codes<br>[904 View Display Mouse](../../docs/protocol/messages/view-display.md#m904)<br>[905 View Display Keyboard](../../docs/protocol/messages/view-display.md#m905)<br>[183 Server History Added](../../docs/protocol/messages/administration.md#m183) kinds 900 and 901 | View Display with a changing screen | 12 (needs-triage) |
| [172 Set Server Settings](../../docs/protocol/messages/administration.md#m172) one field at a time<br>the first allow/deny record | server settings sweep | 13 (ready-for-human) |
| [115 Get My Address](../../docs/protocol/messages/session.md#m115) and [116 Your Address](../../docs/protocol/messages/session.md#m116) on a tracker<br>[712 Set TrackerServ Settings](../../docs/protocol/messages/tracker.md#m712) with the admin section<br>a tracker's own UDP registration | tracker upstream, against `kdx-tracker` | 14 (ready-for-human) |
| none new: IRC strings in [203 Chat Window Info](../../docs/protocol/messages/chat.md#m203) and [217 Create Chat](../../docs/protocol/messages/chat.md#m217)<br>[212 Chat Invitation](../../docs/protocol/messages/chat.md#m212) with a message and topic<br>`/me` in [207 Send Chat Text](../../docs/protocol/messages/chat.md#m207) | chat fields | 15 (ready-for-human) |
| [105 Server Info](../../docs/protocol/messages/session.md#m105) with a File Transfer port<br>[108 Ping](../../docs/protocol/messages/session.md#m108) and [109 Pong](../../docs/protocol/messages/session.md#m109) from the GUI<br>[110 Set Mini User Icon](../../docs/protocol/messages/session.md#m110) and [111 Mini User Icon Changed](../../docs/protocol/messages/session.md#m111) with other icons | session extras | 16 (ready-for-human) |
| [150 Disconnect User](../../docs/protocol/messages/administration.md#m150) with a ban<br>[153 User Info](../../docs/protocol/messages/administration.md#m153) transfer records | ban, user info, history of monitoring | 17 (ready-for-human) |
| [411 Set File/Folder Info](../../docs/protocol/messages/files.md#m411) flags 0x86<br>[412 Download File](../../docs/protocol/messages/files.md#m412) and [415 Upload File](../../docs/protocol/messages/files.md#m415) options 1 | plain transfers, File Info edits | 18 (ready-for-human) |
| none new: the two times in [410 File/Folder Info](../../docs/protocol/messages/files.md#m410) | which time the info window shows as Created | 19 (ready-for-human) |
| [117 SKPK](../../docs/protocol/messages/session.md#m117)<br>[404 Delete File/Folder](../../docs/protocol/messages/files.md#m404)<br>[406 Rename File/Folder](../../docs/protocol/messages/files.md#m406)<br>[408 Copy File/Folder](../../docs/protocol/messages/files.md#m408) | no known sender | static analysis first (`re/message-types.md`) |

## How each session runs

The agent drives the lab; the operator clicks.

1. The agent runs `lab/kdx-lab status`, then `up <scenario>`, starts the
   server detached, and starts any `kdx` CLI peers the issue lists.
2. The agent starts the client (`lab/kdx-lab client linux`). If Haxial's
   license agreement appears, the operator decides.
3. The agent gives one step at a time from the issue. After each step it
   runs `kdx-dissect` on the growing capture and confirms the expected types
   before the next step, or adjusts the step.
4. The agent runs `down` only after the operator says the session is over,
   then fills in `captures/<scenario>.md` with the steps and frame numbers.

Lab convention: server at `127.0.0.1`, login `admin`, password
`lab-only-pw!1`. "Commands → 127.0.0.1 → X" means: click the Commands button
in the button bar, choose the connection, then X. The server submenu holds
News, Public Chat, Files, Search Files..., User List, Get Server Info, Show
Greeting, Show My Address, Accounts, Account Classes, Folder Access, Broadcast
Message..., Connection Monitor, Empty Trash, Generate File Catalog, Process
Monitor, Server History, Server Settings, Shutdown Server..., Upgrade Server
Software..., View/Control Display, and Disconnect.

Steps whose result is a guess are marked `[I]` in the issues; the capture
decides.

## Issues

- [Server settings, greeting, icon, identity, history](issues/01-server-settings.md)
- [Chat rooms](issues/02-chat-rooms.md)
- [Files: catalog, search, launch, delete, rename, volumes](issues/03-files.md)
- [Account changes and folder access edits](issues/04-accounts-folder-access.md)
- [Tracker](issues/05-tracker.md)
- [View Display](issues/06-view-display.md)
- [Client-to-client (DCC) and voice](issues/07-dcc-voice.md)
- [Upgrade, process exit, shutdown](issues/08-shutdown-upgrade-processes.md)
- [Multi-byte text in names, chat, messages, and news](issues/09-text-encoding.md)
- [Server upgrade](issues/10-server-upgrade.md)
- [GConsole](issues/11-gconsole.md)
- [View display with a changing screen](issues/12-view-display-content.md)
- [Server settings, one control at a time](issues/13-server-settings-sweep.md)
- [Tracker: upstream registration, 115 on a tracker, 712 with admin](issues/14-tracker-upstream.md)
- [Chat: IRC gateway, invitation with a message, action text](issues/15-chat-irc-invite-action.md)
- [Session: ping preference, mini icons, File Transfer port](issues/16-session-ping-icons-transfer-port.md)
- [Ban, user info on a second account, and history of monitoring](issues/17-ban-user-info-transfers.md)
- [Plain transfers and the File Info window](issues/18-plain-transfer-file-info.md)
- [The two times of a file](issues/19-file-times.md)
