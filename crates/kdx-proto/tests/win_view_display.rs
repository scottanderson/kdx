//! Checks against `captures/win-view-display.pcapng`: Client 1.620 for Linux as
//! `admin`, viewing the screen of Server 1.600 for Windows under Wine.

use kdx_proto::msg::view_display::{
    ViewDisplayKeyboard, ViewDisplayMouse, ViewDisplayParams, ViewDisplayUpdate,
};
use kdx_proto::msg::ServerInfo;
use kdx_proto::session::{Header, MessageType};

mod common;

/// The view display connection, opened with the key from its parent's 105 Server Info.
fn view() -> Vec<(Header, Vec<u8>)> {
    let parent = common::session(
        include_bytes!("fixtures/win-view-display-52144.c2s.bin"),
        include_bytes!("fixtures/win-view-display-52144.s2c.bin"),
    );
    let (_, wire) = parent
        .iter()
        .find(|(h, _)| h.kind == MessageType::SERVER_INFO)
        .unwrap();
    let info = ServerInfo::decode(wire).unwrap();
    common::session_with_key(
        include_bytes!("fixtures/win-view-display-36564.c2s.bin"),
        include_bytes!("fixtures/win-view-display-36564.s2c.bin"),
        &info.session_key,
    )
}

fn of_type(messages: &[(Header, Vec<u8>)], kind: MessageType) -> Vec<&[u8]> {
    messages
        .iter()
        .filter(|(h, _)| h.kind == kind)
        .map(|(_, p)| p.as_slice())
        .collect()
}

#[test]
fn params() {
    let session = view();
    // Frame 107: admin may control the display.
    let wire = of_type(&session, MessageType::VIEW_DISPLAY_PARAMS)[0];
    let params = ViewDisplayParams::decode(wire).unwrap();
    assert!(params.can_control());
    assert_eq!(params.ignored, [0; 12]);
    assert_eq!(params.encode(), wire);
}

#[test]
fn update() {
    let session = view();
    // Frame 108: one full frame of Wine's black 3840x2160 screen, all runs.
    let wire = of_type(&session, MessageType::VIEW_DISPLAY_UPDATE)[0];
    let update = ViewDisplayUpdate::decode(wire).unwrap();
    assert_eq!(
        (update.screen_width, update.screen_height),
        (0x0f00, 0x0870)
    );
    assert_eq!(
        (update.left, update.top, update.right, update.bottom),
        (0, 0, 0x0f00, 0x0870)
    );
    let words: Vec<u16> = update
        .pixels
        .chunks(2)
        .map(|w| u16::from_be_bytes([w[0], w[1]]))
        .collect();
    let runs: Vec<u32> = words
        .chunks(2)
        .map(|code| {
            assert_eq!(code[0], 0x8000);
            u32::from(code[1])
        })
        .collect();
    assert_eq!(runs.len(), 254);
    assert_eq!(runs.iter().sum::<u32>(), 3840 * 2160);
    assert_eq!(update.encode(), wire);
}

#[test]
fn mouse() {
    let session = view();
    let sent = of_type(&session, MessageType::VIEW_DISPLAY_MOUSE);
    let mice: Vec<ViewDisplayMouse> = sent
        .iter()
        .map(|wire| ViewDisplayMouse::decode(wire).unwrap())
        .collect();
    for (mouse, wire) in mice.iter().zip(&sent) {
        assert_eq!(mouse.encode(), *wire);
        assert_eq!((mouse.modifiers, mouse.wheel), (0, 0));
        let moved = mouse.kind == ViewDisplayMouse::KIND_MOVE;
        assert_eq!(
            mouse.button,
            if moved {
                0
            } else {
                ViewDisplayMouse::BUTTON_LEFT
            }
        );
    }
    // Frames 308 and 310: one click.
    let clicks: Vec<_> = mice
        .iter()
        .filter(|m| m.kind != ViewDisplayMouse::KIND_MOVE)
        .collect();
    assert_eq!(
        clicks
            .iter()
            .map(|m| (m.kind, m.x, m.y))
            .collect::<Vec<_>>(),
        [(1, 0x1e8, 0x1fc), (2, 0x1e8, 0x1fc)]
    );
}

#[test]
fn keyboard() {
    let session = view();
    // Frames 312 to 322: `abc`, each key down then up.
    let keys: Vec<(u8, u16, u16)> = of_type(&session, MessageType::VIEW_DISPLAY_KEYBOARD)
        .into_iter()
        .map(|wire| {
            let key = ViewDisplayKeyboard::decode(wire).unwrap();
            assert_eq!(key.encode(), wire);
            assert_eq!((key.modifiers, key.ignored), (0, [0; 3]));
            (key.kind, key.character, key.key_code)
        })
        .collect();
    assert_eq!(
        keys,
        [
            (1, 0x61, 4),
            (2, 0, 0),
            (1, 0x62, 5),
            (2, 0, 0),
            (1, 0x63, 6),
            (2, 0, 0)
        ]
    );
}

#[test]
fn control_and_windows_share_a_bit() {
    const CONTROL: u32 = ViewDisplayMouse::MODIFIER_CONTROL;
    const WINDOWS: u32 = ViewDisplayMouse::MODIFIER_WINDOWS;
    assert_eq!(CONTROL & WINDOWS, 0x20);
    let held = |modifiers| ViewDisplayMouse {
        modifiers,
        ..ViewDisplayMouse::default()
    };
    assert!(held(CONTROL | ViewDisplayMouse::MODIFIER_SHIFT).has_modifier(CONTROL));
    assert!(!held(WINDOWS).has_modifier(CONTROL));
    assert!(!held(CONTROL).has_modifier(WINDOWS));
}
