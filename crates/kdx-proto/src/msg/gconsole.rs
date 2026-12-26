//! GConsole messages: a peer draws in a window of the client, which reports
//! the keys and clicks in it (`docs/protocol/messages/gconsole.md`).

use super::{DecodeError, EncodeError};
use crate::wire::{pad4, widen, Reader, Writer};

/// A color: a transparency byte (0 opaque, 0xff invisible), then red, green, and blue.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GConsoleColor(pub u32);

impl GConsoleColor {
    /// Red, green, and blue.
    pub const fn rgb(self) -> [u8; 3] {
        let [_, r, g, b] = self.0.to_be_bytes();
        [r, g, b]
    }

    /// The transparency byte.
    pub const fn transparency(self) -> u8 {
        self.0.to_be_bytes()[0]
    }
}

impl std::fmt::Display for GConsoleColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [r, g, b] = self.rgb();
        write!(f, "#{r:02x}{g:02x}{b:02x}")?;
        match self.transparency() {
            0 => Ok(()),
            t => write!(f, "/{t:02x}"),
        }
    }
}

/// The earlier name of [`GConsoleColor`].
#[deprecated(note = "use `GConsoleColor`")]
pub type Color = GConsoleColor;

/// The constructor of [`GConsoleColor`] under its earlier name, which a type alias does not carry.
#[deprecated(note = "use `GConsoleColor`")]
#[allow(non_snake_case)]
pub const fn Color(color: u32) -> GConsoleColor {
    GConsoleColor(color)
}

/// A point in an object.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Point {
    /// X.
    pub x: i16,
    /// Y.
    pub y: i16,
}

/// A rectangle: left, top, right, and bottom, right and bottom exclusive.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rect {
    /// Left.
    pub left: i16,
    /// Top.
    pub top: i16,
    /// Right.
    pub right: i16,
    /// Bottom.
    pub bottom: i16,
}

fn read_point(r: &mut Reader<'_>) -> Result<Point, DecodeError> {
    Ok(Point {
        x: r.i16()?,
        y: r.i16()?,
    })
}

fn read_rect(r: &mut Reader<'_>) -> Result<Rect, DecodeError> {
    Ok(Rect {
        left: r.i16()?,
        top: r.i16()?,
        right: r.i16()?,
        bottom: r.i16()?,
    })
}

fn read_color(r: &mut Reader<'_>) -> Result<GConsoleColor, DecodeError> {
    r.u32().map(GConsoleColor)
}

fn put_point(w: &mut Writer, p: Point) -> &mut Writer {
    w.i16(p.x).i16(p.y)
}

fn put_rect(w: &mut Writer, r: Rect) -> &mut Writer {
    w.i16(r.left).i16(r.top).i16(r.right).i16(r.bottom)
}

/// 4000 Open Window: the size and color of the client's window.
/// Provisional name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OpenWindow {
    /// Width, 0x40..=0x1000.
    pub width: u16,
    /// Height, 0x10..=0x1000.
    pub height: u16,
    /// The window's color.
    pub color: GConsoleColor,
    /// Bytes 0x08..0x18, which the client doesn't read.
    pub rest: [u8; 0x10],
}

impl OpenWindow {
    /// Shortest payload the client accepts.
    pub const LEN: usize = 0x18;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            width: r.u16()?,
            height: r.u16()?,
            color: GConsoleColor(r.u32()?),
            rest: r.array()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut w = Writer::with_capacity(Self::LEN);
        w.u16(self.width)
            .u16(self.height)
            .u32(self.color.0)
            .bytes(&self.rest)
            .finish_array()
    }
}

/// One record of 4001 Draw.
///
/// Every record but [`Create`](Self::Create) names the object it draws in.
/// Fields named by offset are passed on by the client with no known effect.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum DrawRecord {
    /// Kind 2: creates an object at `rect` in the window.
    Create {
        /// Where the object sits in the window; also its size.
        rect: Rect,
        /// Bytes 0x08..0x0c.
        value_08: u32,
        /// Object ID.
        id: u16,
        /// Flags; the object shows only with bit 8 set.
        flags: u16,
        /// Bytes 0x10..0x12.
        value_10: u16,
        /// Object type; the client knows only 1, an image.
        object_type: u8,
        /// Byte 0x13.
        value_13: u8,
    },
    /// Kind 3: deletes an object.
    Delete {
        /// Object ID.
        id: u16,
    },
    /// Kind 4: moves an object's top left corner to `to`.
    Move {
        /// Object ID.
        id: u16,
        /// The new position in the window.
        to: Point,
    },
    /// Kind 100: fills a rectangle.
    Fill {
        /// Object ID.
        id: u16,
        /// Bytes 0x02..0x04.
        value_02: u16,
        /// Rectangle.
        rect: Rect,
        /// Color.
        color: GConsoleColor,
    },
    /// Kind 101: fills a rectangle with a gradient from `from` on the left to `to` on the right.
    Gradient {
        /// Object ID.
        id: u16,
        /// Bytes 0x02..0x04; 1 in the only capture.
        value_02: u16,
        /// Rectangle.
        rect: Rect,
        /// Color at the left.
        from: GConsoleColor,
        /// Color at the right.
        to: GConsoleColor,
    },
    /// Kind 102: draws a rectangle's outline.
    Frame {
        /// Object ID.
        id: u16,
        /// Line width; 0 draws nothing.
        width: u16,
        /// Rectangle.
        rect: Rect,
        /// Color.
        color: GConsoleColor,
    },
    /// Kind 103: sets one pixel.
    Pixel {
        /// Object ID.
        id: u16,
        /// Bytes 0x02..0x04.
        value_02: u16,
        /// The pixel.
        at: Point,
        /// Color.
        color: GConsoleColor,
    },
    /// Kind 104: draws a line.
    Line {
        /// Object ID.
        id: u16,
        /// Byte 0x02.
        value_02: u8,
        /// Line width.
        width: u8,
        /// Start.
        from: Point,
        /// End.
        to: Point,
        /// Color.
        color: GConsoleColor,
    },
    /// Kinds 105 and 106: draws text.
    Text {
        /// 105 or 106; no difference shows.
        kind: u16,
        /// Object ID.
        id: u16,
        /// Bytes 0x02..0x04.
        value_02: u16,
        /// Where the text goes.
        rect: Rect,
        /// Bytes 0x0c..0x14.
        value_0c: [u8; 8],
        /// The text, to the end of the record.
        text: Vec<u8>,
    },
    /// Kind 107: fills a polygon.
    Polygon {
        /// Object ID.
        id: u16,
        /// Bytes 0x02..0x04.
        value_02: u16,
        /// Color.
        color: GConsoleColor,
        /// Point at 0x08; (0, 0) in the only capture.
        origin: Point,
        /// Corners; at least three.
        points: Vec<Point>,
    },
    /// Kind 108: flood-fills the area around a point.
    FloodFill {
        /// Object ID.
        id: u16,
        /// Bytes 0x02..0x04.
        value_02: u16,
        /// Where the fill starts.
        at: Point,
        /// Color.
        color: GConsoleColor,
    },
    /// Kind 109: copies part of an object within itself.
    Copy {
        /// Object ID.
        id: u16,
        /// Bytes 0x02..0x04.
        value_02: u16,
        /// Destination top left.
        to: Point,
        /// Source top left.
        from: Point,
        /// Width.
        width: u16,
        /// Height.
        height: u16,
    },
    /// A kind the client ignores, or a record whose length its kind doesn't have.
    Other {
        /// Kind.
        kind: u16,
        /// Body.
        body: Vec<u8>,
    },
}

impl DrawRecord {
    /// The record's kind.
    pub const fn kind(&self) -> u16 {
        match self {
            Self::Create { .. } => 2,
            Self::Delete { .. } => 3,
            Self::Move { .. } => 4,
            Self::Fill { .. } => 100,
            Self::Gradient { .. } => 101,
            Self::Frame { .. } => 102,
            Self::Pixel { .. } => 103,
            Self::Line { .. } => 104,
            Self::Polygon { .. } => 107,
            Self::FloodFill { .. } => 108,
            Self::Copy { .. } => 109,
            Self::Text { kind, .. } | Self::Other { kind, .. } => *kind,
        }
    }

    /// Parses a record of a known kind and length.
    fn parse(kind: u16, b: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(b);
        let len = b.len();
        Ok(match kind {
            2 if len == 0x14 => Self::Create {
                rect: read_rect(&mut r)?,
                value_08: r.u32()?,
                id: r.u16()?,
                flags: r.u16()?,
                value_10: r.u16()?,
                object_type: r.u8()?,
                value_13: r.u8()?,
            },
            3 if len == 2 => Self::Delete { id: r.u16()? },
            4 if len == 6 => Self::Move {
                id: r.u16()?,
                to: read_point(&mut r)?,
            },
            100 if len == 0x10 => Self::Fill {
                id: r.u16()?,
                value_02: r.u16()?,
                rect: read_rect(&mut r)?,
                color: read_color(&mut r)?,
            },
            101 if len == 0x14 => Self::Gradient {
                id: r.u16()?,
                value_02: r.u16()?,
                rect: read_rect(&mut r)?,
                from: read_color(&mut r)?,
                to: read_color(&mut r)?,
            },
            102 if len == 0x10 => Self::Frame {
                id: r.u16()?,
                width: r.u16()?,
                rect: read_rect(&mut r)?,
                color: read_color(&mut r)?,
            },
            103 if len == 0x0c => Self::Pixel {
                id: r.u16()?,
                value_02: r.u16()?,
                at: read_point(&mut r)?,
                color: read_color(&mut r)?,
            },
            104 if len == 0x10 => Self::Line {
                id: r.u16()?,
                value_02: r.u8()?,
                width: r.u8()?,
                from: read_point(&mut r)?,
                to: read_point(&mut r)?,
                color: read_color(&mut r)?,
            },
            105 | 106 if len >= 0x15 => Self::Text {
                kind,
                id: r.u16()?,
                value_02: r.u16()?,
                rect: read_rect(&mut r)?,
                value_0c: r.array()?,
                text: r.rest().to_vec(),
            },
            107 if len >= 0x18 && len.saturating_sub(0x0c).is_multiple_of(4) => Self::Polygon {
                id: r.u16()?,
                value_02: r.u16()?,
                color: read_color(&mut r)?,
                origin: read_point(&mut r)?,
                points: (0..len.saturating_sub(0x0c) / 4)
                    .map(|_| read_point(&mut r))
                    .collect::<Result<_, _>>()?,
            },
            108 if len == 0x0c => Self::FloodFill {
                id: r.u16()?,
                value_02: r.u16()?,
                at: read_point(&mut r)?,
                color: read_color(&mut r)?,
            },
            109 if len == 0x10 => Self::Copy {
                id: r.u16()?,
                value_02: r.u16()?,
                to: read_point(&mut r)?,
                from: read_point(&mut r)?,
                width: r.u16()?,
                height: r.u16()?,
            },
            _ => return Err(DecodeError::Invalid("draw record")),
        })
    }

    /// Decodes a body of `kind`, keeping it whole when its length isn't the kind's.
    fn decode(kind: u16, b: &[u8]) -> Self {
        Self::parse(kind, b).unwrap_or_else(|_| Self::Other {
            kind,
            body: b.to_vec(),
        })
    }

    /// Encodes the body, without the record header.
    fn encode_body(&self) -> Vec<u8> {
        let mut w = Writer::new();
        match self {
            Self::Create {
                rect,
                value_08,
                id,
                flags,
                value_10,
                object_type,
                value_13,
            } => {
                put_rect(&mut w, *rect)
                    .u32(*value_08)
                    .u16(*id)
                    .u16(*flags)
                    .u16(*value_10)
                    .u8(*object_type)
                    .u8(*value_13);
            }
            Self::Delete { id } => {
                w.u16(*id);
            }
            Self::Move { id, to } => {
                put_point(w.u16(*id), *to);
            }
            Self::Fill {
                id,
                value_02,
                rect,
                color,
            }
            | Self::Frame {
                id,
                width: value_02,
                rect,
                color,
            } => {
                put_rect(w.u16(*id).u16(*value_02), *rect).u32(color.0);
            }
            Self::Gradient {
                id,
                value_02,
                rect,
                from,
                to,
            } => {
                put_rect(w.u16(*id).u16(*value_02), *rect)
                    .u32(from.0)
                    .u32(to.0);
            }
            Self::Pixel {
                id,
                value_02,
                at,
                color,
            }
            | Self::FloodFill {
                id,
                value_02,
                at,
                color,
            } => {
                put_point(w.u16(*id).u16(*value_02), *at).u32(color.0);
            }
            Self::Line {
                id,
                value_02,
                width,
                from,
                to,
                color,
            } => {
                put_point(put_point(w.u16(*id).u8(*value_02).u8(*width), *from), *to).u32(color.0);
            }
            Self::Text {
                id,
                value_02,
                rect,
                value_0c,
                text,
                ..
            } => {
                put_rect(w.u16(*id).u16(*value_02), *rect)
                    .bytes(value_0c)
                    .bytes(text);
            }
            Self::Polygon {
                id,
                value_02,
                color,
                origin,
                points,
            } => {
                put_point(w.u16(*id).u16(*value_02).u32(color.0), *origin);
                for p in points {
                    put_point(&mut w, *p);
                }
            }
            Self::Copy {
                id,
                value_02,
                to,
                from,
                width,
                height,
            } => {
                put_point(put_point(w.u16(*id).u16(*value_02), *to), *from)
                    .u16(*width)
                    .u16(*height);
            }
            Self::Other { body, .. } => {
                w.bytes(body);
            }
        }
        w.finish()
    }
}

/// 4001 Draw. Provisional name.
///
/// Draw records, each a u32 of kind (top 10 bits) and body length,
/// then the body, padded to 4 bytes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draw {
    /// The records.
    pub records: Vec<DrawRecord>,
    /// Each record's padding, as received; a missing entry encodes as zeros.
    pub padding: Vec<Vec<u8>>,
}

impl Draw {
    /// Longest record body the header can describe.
    pub const MAX_BODY_LEN: usize = 0x3f_ffff;

    /// Decodes the payload. Like the client, it stops at a record that runs past the end.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        let mut records = Vec::new();
        let mut padding = Vec::new();
        while r.remaining() >= 4 {
            let word = r.u32()?;
            let len = widen(word & 0x3f_ffff);
            let body = r
                .bytes(len)
                .map_err(|_| DecodeError::Invalid("draw record length"))?;
            let pad = pad4(r.pos()).saturating_sub(r.pos());
            let pad = r
                .bytes(pad)
                .map_err(|_| DecodeError::Invalid("draw record length"))?;
            records.push(DrawRecord::decode((word >> 22) as u16, body));
            padding.push(pad.to_vec());
        }
        if r.remaining() != 0 {
            return Err(DecodeError::Invalid("draw record length"));
        }
        Ok(Self { records, padding })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        let mut w = Writer::new();
        for (i, record) in self.records.iter().enumerate() {
            let body = record.encode_body();
            let len = u32::try_from(body.len())
                .ok()
                .filter(|&len| len <= 0x3f_ffff && record.kind() < 0x400)
                .ok_or(EncodeError::TooLong("draw record"))?;
            w.u32(u32::from(record.kind()) << 22 | len)
                .bytes(&body)
                .bytes(self.padding.get(i).map_or(&[][..], Vec::as_slice))
                .pad4();
        }
        Ok(w.finish())
    }
}

/// 4200 Key: a key pressed or released in the window. Provisional name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Key {
    /// The client's clock in milliseconds.
    pub time: u32,
    /// Modifiers held before the event: 8 Shift, 2 Alt.
    pub modifiers: u32,
    /// The character typed; 0 on a release.
    pub character: u32,
    /// The USB HID usage of the key, such as 4 for A; 0 on most releases.
    pub usage: u16,
    /// 1 pressed, 2 released, 3 for the client's event 7, never seen.
    pub kind: u8,
    /// Byte 0x0f, 0.
    pub value_0f: u8,
}

impl Key {
    /// Wire length in bytes.
    pub const LEN: usize = 0x10;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            time: r.u32()?,
            modifiers: r.u32()?,
            character: r.u32()?,
            usage: r.u16()?,
            kind: r.u8()?,
            value_0f: r.u8()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        Writer::with_capacity(Self::LEN)
            .u32(self.time)
            .u32(self.modifiers)
            .u32(self.character)
            .u16(self.usage)
            .u8(self.kind)
            .u8(self.value_0f)
            .finish_array()
    }
}

/// 4201 Mouse: a button pressed or released, or the wheel turned, in the window.
/// Provisional name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mouse {
    /// The client's clock in milliseconds.
    pub time: u32,
    /// Bytes 0x04..0x08; 0x00040000 when the right button goes down, else 0.
    pub value_04: u32,
    /// X in the window.
    pub x: u16,
    /// Y in the window.
    pub y: u16,
    /// 1 left, 2 right, 3 middle, 4 wheel up, 5 wheel down.
    pub button: u8,
    /// 5 pressed, 6 released, 10 wheel.
    pub kind: u8,
    /// Wheel movement, 120 a step, negative down.
    pub wheel: i16,
}

impl Mouse {
    /// Wire length in bytes.
    pub const LEN: usize = 0x10;

    /// Decodes the payload.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let mut r = Reader::new(buf);
        r.need(Self::LEN)?;
        Ok(Self {
            time: r.u32()?,
            value_04: r.u32()?,
            x: r.u16()?,
            y: r.u16()?,
            button: r.u8()?,
            kind: r.u8()?,
            wheel: r.i16()?,
        })
    }

    /// Encodes the payload.
    pub fn encode(&self) -> [u8; Self::LEN] {
        Writer::with_capacity(Self::LEN)
            .u32(self.time)
            .u32(self.value_04)
            .u16(self.x)
            .u16(self.y)
            .u8(self.button)
            .u8(self.kind)
            .i16(self.wheel)
            .finish_array()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draw_round_trip_pads_records() {
        let draw = Draw {
            records: vec![
                DrawRecord::Delete { id: 3 },
                DrawRecord::Text {
                    kind: 105,
                    id: 1,
                    value_02: 0,
                    rect: Rect::default(),
                    value_0c: [0; 8],
                    text: b"abc".to_vec(),
                },
            ],
            padding: Vec::new(),
        };
        let wire = draw.encode().unwrap();
        assert_eq!(wire[..8], [0x00, 0xc0, 0x00, 0x02, 0x00, 0x03, 0x00, 0x00]);
        assert_eq!(wire.len(), 8 + 4 + 0x18);
        let decoded = Draw::decode(&wire).unwrap();
        assert_eq!(decoded.records, draw.records);
        assert_eq!(decoded.padding, [vec![0, 0], vec![0]]);
        assert_eq!(decoded.encode().unwrap(), wire);
    }

    #[test]
    fn draw_rejects_a_record_past_the_end() {
        assert_eq!(
            Draw::decode(&[0x00, 0xc0, 0x00, 0x08, 0, 3]),
            Err(DecodeError::Invalid("draw record length"))
        );
    }

    #[test]
    fn color_display() {
        assert_eq!(GConsoleColor(0x0033_6699).to_string(), "#336699");
        assert_eq!(GConsoleColor(0xff00_0000).to_string(), "#000000/ff");
    }
}
