# View display with a changing screen

Status: needs-triage
Scenario: `win-view-display-content`
Targets:
[903 View Display Update](../../../docs/protocol/messages/view-display.md#m903)
two-color and bitmap codes, a later
[903 View Display Update](../../../docs/protocol/messages/view-display.md#m903),
[904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904)
and
[905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)
reaching the server's screen, the
[904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904)
buttons, wheel, modifiers, and click bits of Client 1.620 beta 5, kind 3 of
[905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)
from Client 1.600 for Windows, the key-up key code, and the history records for
opening and closing the view in
[183 Server History Added](../../../docs/protocol/messages/administration.md#m183).
Origin: message-formats 12

`captures/win-view-display.pcapng` (issue 06) only exercised
[903 View Display Update](../../../docs/protocol/messages/view-display.md#m903)
run codes: Wine gave Server 1.600 a black screen that never changed. The rest of
View display in `docs/protocol/messages/view-display.md` is: <!-- [S] -->

- the two-color codes (inline mask, 4-12 pixels) and the bitmap code (13 or
  more pixels);
- a later
  [903 View Display Update](../../../docs/protocol/messages/view-display.md#m903)
  that marks unchanged pixels 0x6c59 and gives the changed rectangle;
- a
  [903 View Display Update](../../../docs/protocol/messages/view-display.md#m903)
  after a screen-size change, whose bottom is 0xffff;
- how the server plays back
  [904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904)
  (`mouse_event`) and
  [905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)
  (`keybd_event`).

Client 1.620 beta 5 sends USB HID usages as
[905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)
key codes, but Server 1.600 for Windows expects Haxial key codes (`A` 0x41), so
it probably turns the Linux client's `a` (4) into virtual key 0. <!-- [I] --> Client 1.600
for Windows sends the codes the server expects. <!-- [S] -->

Wine's screen is black because the server grabs the desktop window with
`BitBlt`. <!-- [S `FUN_0041ffd0`] --> A Wine virtual desktop (`wine explorer
/desktop=kdx,1024x768`) with a program such as Notepad open on it may give
the grab real pixels; <!-- [I] --> `kdx-lab server win` would need an option for
it.

Steps:

1. Start the server in a virtual desktop with Notepad open.
2. Client 1.620 beta 5: connect as admin, View/Control Display
   ([900 Open View Display](../../../docs/protocol/messages/view-display.md#m900),
   [902 View Display Params](../../../docs/protocol/messages/view-display.md#m902),
   the first
   [903 View Display Update](../../../docs/protocol/messages/view-display.md#m903)
   with two-color and bitmap codes).
3. Click in Notepad's text area
   ([904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904);
   the cursor should move), type `abc`
   ([905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905);
   check whether Notepad shows it), wait for the next
   [903 View Display Update](../../../docs/protocol/messages/view-display.md#m903).
4. Resize the virtual desktop if Wine allows it (a
   [903 View Display Update](../../../docs/protocol/messages/view-display.md#m903)
   with bottom 0xffff).
5. Repeat 2-3 with Client 1.600 for Windows under Wine, to compare its
   [905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)
   key codes and whether its keys arrive.

Added by message-formats 12, which read these statically
(`docs/protocol/messages/view-display.md`). Before step 2, log in a second
admin with `kdx` and join the history
([180 Server History Join](../../../docs/protocol/messages/administration.md#m180)),
so that it gets each new record. Then, with Client 1.620 beta 5 in the view:

6. Right-click, middle-click, and turn the wheel one step up and one step down
   ([904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904):
   buttons 2 and 3; kind 4 with button 4 and wheel 0x0078, then button 5 and
   wheel 0xff88, probably twice for each step).
7. Double-click, then triple-click (kind 1 with modifier bit 0x10000 on the
   second press, 0x20000 on the third). Shift-click and Control-click
   (modifiers 8 and 0x21). With the Windows key held, click: the server should
   play it as a right click.
8. Press and release `a` on the keyboard by hand, not with a typing tool, and
   hold Shift while pressing `b`
   ([905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)).
   The code says the key up carries the usage (4), but `win-view-display`
   frames 314, 318, and 322 have 0; this shows which is right. The `b` should
   have modifier 8. Hold `c` for two seconds: Client 1.620 beta 5 should send
   only kinds 1 and 2, never 3.
9. Close the view. The second admin should get a
   [183 Server History Added](../../../docs/protocol/messages/administration.md#m183)
   of kind 900 (0x384) when the view opened in step 2, and one of kind 901
   (0x385) now.
10. In step 5, hold a key with Client 1.600 for Windows. Its repeats are kind 3
    only if Windows gives a repeat count of 2 or more, so they are probably
    kind 1.

The results of steps 6 to 10 are guesses from the code. <!-- [I] -->

## Comments

### 2026-12-24: triage

Done: issue 06 and `captures/win-view-display.pcapng` cover the run codes, the
first
[903 View Display Update](../../../docs/protocol/messages/view-display.md#m903),
and the formats of all the view display messages. Everything that this issue
lists is from the binary only.

Left: all ten steps. `lab/kdx-lab server win` runs `KDXServer.exe` alone under
`wine`, with no virtual desktop and no second program, so step 1 needs a change
to `lab/kdx-lab` first.

Open questions for the human:

- How much does this capture matter? The Rust server does not serve the view
  display (server 28), and gives
  [900 Open View Display](../../../docs/protocol/messages/view-display.md#m900)
  no reply. So the capture only checks the client's decoder and the Windows
  server.
- Can the server and Notepad share one Wine virtual desktop in the sandbox?
  `wine_app` starts one program in its own sandbox, so the second program
  must probably start in the same sandbox, with the same prefix and the same
  wineserver.
- If the grab is still black in a virtual desktop, does the issue stop there,
  or is a Windows host in scope?
- Who drives the clients? `AGENTS.md` lets an agent drive the GUI with
  `xdotool`, but the click, the typing, and the resize must reach the server's
  desktop, and a person can see at once whether they do.

Suggested split:

1. Add a virtual desktop option to `kdx-lab server win`, with a second program
   on the same desktop (task, ready-for-agent: a small change to
   `lab/kdx-lab` and `lab/README.md`, which an agent can test with
   `kdx-lab status` and a screenshot).
2. The capture itself, all its steps, with its note
   in `captures/` under the scenario's name, blocked by 1.

Recommend ready-for-human for the capture (2), since it needs the lab, a
check by eye that the screen has real pixels, and possibly a fallback.
