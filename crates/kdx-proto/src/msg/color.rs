//! A 24-bit color.

use super::DecodeError;
use crate::wire::Reader;

/// A color sent as three bytes: red, green, then blue.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

impl Color {
    /// Encoded length.
    pub const LEN: usize = 3;

    /// Reads the next 3 bytes.
    pub(crate) fn read(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let [r, g, b] = r.array()?;
        Ok(Self { r, g, b })
    }

    /// Encodes the color.
    pub const fn encode(self) -> [u8; Self::LEN] {
        [self.r, self.g, self.b]
    }
}

impl std::fmt::Display for Color {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}
