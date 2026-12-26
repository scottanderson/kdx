//! File paths, as used by the file messages.

use super::{DecodeError, EncodeError};
use crate::wire::{len_u8, Reader, Writer};

/// A path of names below the user's base folder; empty for the root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FilePath(pub Vec<Vec<u8>>);

impl FilePath {
    /// Most names a path may hold.
    pub const MAX_NAMES: usize = 0x400;

    /// A path from names given as text.
    pub fn new<I, S>(names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<[u8]>,
    {
        Self(names.into_iter().map(|n| n.as_ref().to_vec()).collect())
    }

    /// Decodes a path that fills `buf`.
    pub fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
        let (path, len) = Self::decode_prefix(buf)?;
        if len != buf.len() {
            return Err(DecodeError::Invalid("bytes after path"));
        }
        Ok(path)
    }

    /// Decodes a path at the start of `buf` and returns it with its length.
    pub fn decode_prefix(buf: &[u8]) -> Result<(Self, usize), DecodeError> {
        if buf.is_empty() {
            return Ok((Self::default(), 0));
        }
        let mut r = Reader::new(buf);
        let count = usize::from(r.u16()?);
        if count == 0 || count > Self::MAX_NAMES {
            return Err(DecodeError::Invalid("path name count"));
        }
        let mut names = Vec::with_capacity(count);
        for _ in 0..count {
            r.skip(2)?;
            let len = usize::from(r.u8()?);
            if len == 0 {
                return Err(DecodeError::Invalid("empty path name"));
            }
            names.push(r.vec(len)?);
        }
        Ok((Self(names), r.pos()))
    }

    /// Decodes a path that is followed by more fields, where the root is a count of 0.
    pub fn decode_delimited(buf: &[u8]) -> Result<(Self, usize), DecodeError> {
        if Reader::new(buf).u16()? == 0 {
            return Ok((Self::default(), 2));
        }
        Self::decode_prefix(buf)
    }

    /// Encodes a path that is followed by more fields: the root encodes as a count of 0.
    pub fn encode_delimited(&self) -> Result<Vec<u8>, EncodeError> {
        if self.0.is_empty() {
            return Ok(vec![0; 2]);
        }
        self.encode()
    }

    /// Encodes the path; the root encodes as nothing.
    pub fn encode(&self) -> Result<Vec<u8>, EncodeError> {
        if self.0.is_empty() {
            return Ok(Vec::new());
        }
        if self.0.len() > Self::MAX_NAMES {
            return Err(EncodeError::TooLong("path"));
        }
        let count = u16::try_from(self.0.len()).map_err(|_| EncodeError::TooLong("path"))?;
        let mut w = Writer::new();
        w.u16(count);
        for name in &self.0 {
            if name.is_empty() {
                return Err(EncodeError::Invalid("empty path name"));
            }
            w.u16(0).u8(len_u8(name, "path name")?).bytes(name);
        }
        Ok(w.finish())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lab_probe_path() {
        let wire = b"\x00\x01\x00\x00\x0cUploads [UL]";
        let path = FilePath::decode(wire).unwrap();
        assert_eq!(path, FilePath::new(["Uploads [UL]"]));
        assert_eq!(path.encode().unwrap(), wire);
    }

    #[test]
    fn root_and_errors() {
        assert_eq!(FilePath::decode(&[]).unwrap(), FilePath::default());
        assert_eq!(FilePath::default().encode().unwrap(), b"");
        assert!(FilePath::decode(&[0, 0]).is_err());
        assert!(FilePath::decode(&[0, 1, 0, 0, 0]).is_err());
        assert!(FilePath::decode(&[0, 1, 0, 0, 5, b'a']).is_err());
        let empty_name = FilePath::new(["a", ""]);
        let invalid = Err(EncodeError::Invalid("empty path name"));
        assert_eq!(empty_name.encode(), invalid);
        let two = FilePath::new(["a", "bc"]);
        assert_eq!(FilePath::decode(&two.encode().unwrap()).unwrap(), two);
    }

    #[test]
    fn delimited() {
        let root = FilePath::decode_delimited(&[0, 0, 0, 1]).unwrap();
        assert_eq!(root, (FilePath::default(), 2));
        assert_eq!(FilePath::default().encode_delimited().unwrap(), [0, 0]);
        let wire = b"\x00\x01\x00\x00\x01ab";
        let (path, len) = FilePath::decode_delimited(wire).unwrap();
        assert_eq!((path.clone(), len), (FilePath::new(["a"]), 6));
        assert_eq!(path.encode_delimited().unwrap(), wire[..6]);
        assert!(FilePath::decode_delimited(&[]).is_err());
    }
}
