# View display: 900–905

Status: done
Type: research
Targets:
[901 Close View Display](../../../docs/protocol/messages/view-display.md#m901),
[902 View Display Params](../../../docs/protocol/messages/view-display.md#m902),
[903 View Display Update](../../../docs/protocol/messages/view-display.md#m903),
[904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904),
[905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)

Docs: `docs/protocol/messages/view-display.md`. Capture: `win-view-display`
(Server 1.600 for Windows under Wine, Client 1.620 beta 5). Server 1.620 for
Linux can't capture its screen, so this area may use the Windows server for
captures.

## Gaps

- [x] [901 Close View Display](../../../docs/protocol/messages/view-display.md#m901):
  the Linux client sends none; it closes the
  connection. <!-- [O] --> Check the Windows client 1.600 for a sender.
  Settled: no client sends it and no server handles it; the servers write it
  only as a history record kind when a view display connection ends.
  <!-- [S] -->
- [x] [902 View Display Params](../../../docs/protocol/messages/view-display.md#m902):
  0x04..0x0f, 0 in the capture. Settled: unused, written as 0 by both servers
  and never read by either client. <!-- [S] -->
- [x] [903 View Display Update](../../../docs/protocol/messages/view-display.md#m903):
  only one full frame of a black screen has been seen, so only
  runs. The two-color codes, single pixels, partial rectangles, the
  unchanged-pixel marker 0x6c59, and later frames need a screen that
  changes. That needs a way to show a window on the Wine server's screen
  (a second Wine program in its prefix, through `kdx-lab`), then a `win-`
  capture. Every code already has an `[S]` meaning from both ends; the capture
  that would confirm them is
  `.scratch/capture-gaps/issues/12-view-display-content.md`.
- [x] [904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904):
  Client 1.620 beta 5's modifier bits; a capture
  of buttons 2 and 3 and of kind 4 (wheel). Buttons 1-3 and the kinds are
  <!-- [S] --> from Server 1.600 for Windows, which ignores the wheel.
  Settled from the client: the modifier bits (`FUN_08116398`), the button swap,
  the wheel as buttons 4 and 5 with 120 or -120, and double and triple click
  bits (`FUN_08116c10`). <!-- [S] --> The captures are in capture-gaps 12.
- [x] [905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905):
  Client 1.620 beta 5's modifier bits; a
  capture of kind 3 (repeat). The key codes are: <!-- [S] --> Client 1.620 beta
  5 sends USB HID usages (`FUN_0811667c`), Client 1.600 Haxial's own codes.
  Settled: the Linux client's bits are those of Client 1.600. It never sends
  kind 3; Client 1.600 for Windows sends it for a key down message with a
  repeat count of 2 or more (`FUN_00461850`). <!-- [S] --> The capture of
  kind 3 and of the key-up key code, 0 in the capture but the usage in the
  code, is in capture-gaps 12.
- [x] [904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904)
  and
  [905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)
  inject events through the Windows server's handlers: read how
  it maps the modifiers, buttons, and key codes, to name them from both
  ends (`mouse_event` in `FUN_00420270`, `keybd_event` in `FUN_00420380`).
- [x] The 0x40076 drop of a slow viewer: fine as; <!-- [S] --> no capture
      needed.

One `win-` capture can cover
[903 View Display Update](../../../docs/protocol/messages/view-display.md#m903),
[904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904),
and
[905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)
together: shift-click, right-click, the wheel, holding a key, and a window
moving on the server's screen.

- [x] Audit (01): no codec for
  [902 View Display Params](../../../docs/protocol/messages/view-display.md#m902),
  [903 View Display Update](../../../docs/protocol/messages/view-display.md#m903),
  [904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904),
  and
  [905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)
  (`win-view-display` 107, 108, 110, 312). Added
  `kdx_proto::msg::view_display`.

## Comments

2026-10-13: Read statically in the Windows server; see
`docs/protocol/messages/view-display.md`,
[904 View Display Mouse](../../../docs/protocol/messages/view-display.md#m904)
and
[905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905).
The
[903 View Display Update](../../../docs/protocol/messages/view-display.md#m903)
encoder is read too, but its two-color and bitmap codes still need a screen that
changes (`.scratch/capture-gaps/issues/12-view-display-content.md`).

2026-12-24: Done. `kdx_proto::msg::view_display` decodes and re-encodes
[902 View Display Params](../../../docs/protocol/messages/view-display.md#m902)
to
[905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905)
byte for byte (`crates/kdx-proto/tests/win_view_display.rs`, new fixtures from
`win-view-display`), and `--audit` finds no `no codec` for them now. Settled
statically:
[901 Close View Display](../../../docs/protocol/messages/view-display.md#m901)
is never sent and is a history record kind; the unused bytes of
[902 View Display Params](../../../docs/protocol/messages/view-display.md#m902)
and
[905 View Display Keyboard](../../../docs/protocol/messages/view-display.md#m905);
Client 1.620 beta 5's modifier bits, buttons, wheel, and click
bits; which client sends kind 3. What only a capture can confirm went into
`.scratch/capture-gaps/issues/12-view-display-content.md`.
