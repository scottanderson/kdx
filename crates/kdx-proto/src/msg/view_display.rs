//! View display messages: the server's screen, shown to a viewer on a transfer
//! connection, and the viewer's mouse and keys (`docs/protocol/messages/view-display.md`).

use super::DecodeError;
use crate::wire::{Reader, Writer};

/// 902 View Display Params: what the viewer may do, the reply to 900 Open View Display.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewDisplayParams {
    /// [`Self::CONTROL`] or 0.
    pub flags: u32,
    /// Bytes 0x04 to 0x0f, which the servers write as 0 and the clients don't read.
    pub ignored: [u8; 12],
}

impl ViewDisplayParams {
    /// Wire length in bytes, which is also the shortest payload the clients accept.
    pub const LEN: usize = 0x10;
    /// In `flags`, bit 0: the viewer may control the display.
    pub const CONTROL: u32 = 1;

    /// Whether the viewer may send mouse and keyboard events.
    pub const fn can_control(&self) -> bool {
        self.flags & Self::CONTROL != 0
    }

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            flags: r.u32()?,
            ignored: r.array()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        Writer::with_capacity(Self::LEN)
            .u32(self.flags)
            .bytes(&self.ignored)
            .finish_array()
    }
}

/// 903 View Display Update: the screen size, the changed rectangle, and the pixel stream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewDisplayUpdate {
    /// Screen width in pixels.
    pub screen_width: u16,
    /// Screen height in pixels.
    pub screen_height: u16,
    /// Left of the changed rectangle.
    pub left: u16,
    /// Top of the changed rectangle.
    pub top: u16,
    /// Right of the changed rectangle, exclusive.
    pub right: u16,
    /// Bottom of the changed rectangle, exclusive; 0xffff in the first frame after a size change.
    pub bottom: u16,
    /// The coded pixels of the whole screen, as u16 words.
    pub pixels: Vec<u8>,
}

impl ViewDisplayUpdate {
    /// Length of the fields before the pixels.
    pub const HEADER_LEN: usize = 0x0c;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::HEADER_LEN)?;
        Ok(Self {
            screen_width: r.u16()?,
            screen_height: r.u16()?,
            left: r.u16()?,
            top: r.u16()?,
            right: r.u16()?,
            bottom: r.u16()?,
            pixels: r.rest().to_vec(),
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Vec<u8> {
        Writer::with_capacity(Self::HEADER_LEN.saturating_add(self.pixels.len()))
            .u16(self.screen_width)
            .u16(self.screen_height)
            .u16(self.left)
            .u16(self.top)
            .u16(self.right)
            .u16(self.bottom)
            .bytes(&self.pixels)
            .finish()
    }
}

/// 904 View Display Mouse: a click, a move, or a wheel turn in the view.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewDisplayMouse {
    /// The `MODIFIER_` bits; test one with [`Self::has_modifier`], since two of them share a bit.
    pub modifiers: u32,
    /// X in screen pixels.
    pub x: u16,
    /// Y in screen pixels.
    pub y: u16,
    /// Wheel movement for [`Self::KIND_WHEEL`]: 120 a step, negative down.
    pub wheel: i16,
    /// One of the `BUTTON_` values; 0 for moves.
    pub button: u8,
    /// One of the `KIND_` values.
    pub kind: u8,
}

impl ViewDisplayMouse {
    /// Wire length in bytes.
    pub const LEN: usize = 0x0c;
    /// The left button.
    pub const BUTTON_LEFT: u8 = 1;
    /// The right button.
    pub const BUTTON_RIGHT: u8 = 2;
    /// The middle button.
    pub const BUTTON_MIDDLE: u8 = 3;
    /// The wheel turned up, from Client 1.620 beta 5.
    pub const BUTTON_WHEEL_UP: u8 = 4;
    /// The wheel turned down, from Client 1.620 beta 5.
    pub const BUTTON_WHEEL_DOWN: u8 = 5;
    /// A button went down.
    pub const KIND_DOWN: u8 = 1;
    /// A button went up.
    pub const KIND_UP: u8 = 2;
    /// The mouse moved.
    pub const KIND_MOVE: u8 = 3;
    /// The wheel turned.
    pub const KIND_WHEEL: u8 = 4;
    /// In `modifiers`: Control; it sets two bits.
    pub const MODIFIER_CONTROL: u32 = 0x21;
    /// In `modifiers`: Alt.
    pub const MODIFIER_ALT: u32 = 0x02;
    /// In `modifiers`: Caps Lock.
    pub const MODIFIER_CAPS_LOCK: u32 = 0x04;
    /// In `modifiers`: Shift.
    pub const MODIFIER_SHIFT: u32 = 0x08;
    /// In `modifiers`: the Windows or Super key; it sets two bits.
    ///
    /// Server 1.600 for Windows makes any click a right click with 0x10.
    pub const MODIFIER_WINDOWS: u32 = 0x30;
    /// In `modifiers`: a button press that is the second click of a double click (Client 1.620 beta 5).
    pub const MODIFIER_DOUBLE_CLICK: u32 = 0x1_0000;
    /// In `modifiers`: a button press that is the third click (Client 1.620 beta 5).
    pub const MODIFIER_TRIPLE_CLICK: u32 = 0x2_0000;

    /// Whether every bit of the `MODIFIER_` value `flag` is set.
    pub const fn has_modifier(&self, flag: u32) -> bool {
        self.modifiers & flag == flag
    }

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            modifiers: r.u32()?,
            x: r.u16()?,
            y: r.u16()?,
            wheel: r.i16()?,
            button: r.u8()?,
            kind: r.u8()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        Writer::with_capacity(Self::LEN)
            .u32(self.modifiers)
            .u16(self.x)
            .u16(self.y)
            .i16(self.wheel)
            .u8(self.button)
            .u8(self.kind)
            .finish_array()
    }
}

/// 905 View Display Keyboard: a key pressed, released, or repeated in the view.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ViewDisplayKeyboard {
    /// The `MODIFIER_` bits; test one with [`Self::has_modifier`], since two of them share a bit.
    pub modifiers: u32,
    /// The character typed, such as 0x61 for `a`; 0 on a release.
    pub character: u16,
    /// The key: a USB HID usage from Client 1.620 beta 5, a Haxial key code from Client 1.600.
    pub key_code: u16,
    /// Bytes 0x08 to 0x0a, which the clients write as 0 and the servers don't read.
    pub ignored: [u8; 3],
    /// One of the `KIND_` values.
    pub kind: u8,
}

impl ViewDisplayKeyboard {
    /// Wire length in bytes.
    pub const LEN: usize = 0x0c;
    /// A key went down.
    pub const KIND_DOWN: u8 = 1;
    /// A key went up.
    pub const KIND_UP: u8 = 2;
    /// A key repeated.
    pub const KIND_REPEAT: u8 = 3;
    /// In `modifiers`: as in [`ViewDisplayMouse::MODIFIER_CONTROL`].
    pub const MODIFIER_CONTROL: u32 = ViewDisplayMouse::MODIFIER_CONTROL;
    /// In `modifiers`: as in [`ViewDisplayMouse::MODIFIER_ALT`].
    pub const MODIFIER_ALT: u32 = ViewDisplayMouse::MODIFIER_ALT;
    /// In `modifiers`: as in [`ViewDisplayMouse::MODIFIER_CAPS_LOCK`].
    pub const MODIFIER_CAPS_LOCK: u32 = ViewDisplayMouse::MODIFIER_CAPS_LOCK;
    /// In `modifiers`: as in [`ViewDisplayMouse::MODIFIER_SHIFT`].
    pub const MODIFIER_SHIFT: u32 = ViewDisplayMouse::MODIFIER_SHIFT;
    /// In `modifiers`: as in [`ViewDisplayMouse::MODIFIER_WINDOWS`].
    pub const MODIFIER_WINDOWS: u32 = ViewDisplayMouse::MODIFIER_WINDOWS;

    /// Whether every bit of the `MODIFIER_` value `flag` is set.
    pub const fn has_modifier(&self, flag: u32) -> bool {
        self.modifiers & flag == flag
    }

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            modifiers: r.u32()?,
            character: r.u16()?,
            key_code: r.u16()?,
            ignored: r.array()?,
            kind: r.u8()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        Writer::with_capacity(Self::LEN)
            .u32(self.modifiers)
            .u16(self.character)
            .u16(self.key_code)
            .bytes(&self.ignored)
            .u8(self.kind)
            .finish_array()
    }
}
