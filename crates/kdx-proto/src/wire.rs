//! Checked readers and writers for payload codecs.
//!
//! A [`Reader`] reads fields in order and fails with
//! [`DecodeError::TooShort`] where the buffer ends, so a decoder never panics
//! on a short payload. A [`Writer`] appends fields in order. Both have an `at`
//! step that names the offset of the next field, as in the docs' struct
//! tables; a debug build checks it.

use crate::msg::{DecodeError, EncodeError};

/// A cursor over a payload.
#[derive(Debug, Clone)]
pub(crate) struct Reader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    /// Starts at the front of `buf`.
    pub(crate) const fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    /// Notes that the next field is at offset `at`.
    #[track_caller]
    pub(crate) fn at(&mut self, at: usize) -> &mut Self {
        debug_assert_eq!(self.pos, at, "the reader is not at the offset");
        self
    }

    /// The offset of the next field.
    pub(crate) const fn pos(&self) -> usize {
        self.pos
    }

    /// The length of the whole buffer.
    pub(crate) const fn len(&self) -> usize {
        self.buf.len()
    }

    /// The number of bytes not read yet.
    pub(crate) const fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    /// Fails unless the whole buffer holds at least `len` bytes.
    pub(crate) const fn need(&self, len: usize) -> Result<(), DecodeError> {
        if self.buf.len() < len {
            Err(DecodeError::TooShort {
                need: len,
                have: self.buf.len(),
            })
        } else {
            Ok(())
        }
    }

    /// Moves to offset `at`, which may be before or after the current one.
    pub(crate) fn seek(&mut self, at: usize) -> Result<&mut Self, DecodeError> {
        self.need(at)?;
        self.pos = at;
        Ok(self)
    }

    /// Skips `len` bytes.
    pub(crate) fn skip(&mut self, len: usize) -> Result<&mut Self, DecodeError> {
        self.bytes(len)?;
        Ok(self)
    }

    /// Reads the next `len` bytes.
    pub(crate) fn bytes(&mut self, len: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.pos.saturating_add(len);
        let bytes = self.buf.get(self.pos..end).ok_or(DecodeError::TooShort {
            need: end,
            have: self.buf.len(),
        })?;
        self.pos = end;
        Ok(bytes)
    }

    /// Reads the next `len` bytes as an owned string of bytes.
    pub(crate) fn vec(&mut self, len: usize) -> Result<Vec<u8>, DecodeError> {
        self.bytes(len).map(<[u8]>::to_vec)
    }

    /// Reads exactly `N` bytes.
    pub(crate) fn array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
        let bytes = self.bytes(N)?;
        let mut array = [0; N];
        array.copy_from_slice(bytes);
        Ok(array)
    }

    /// Reads one byte.
    pub(crate) fn u8(&mut self) -> Result<u8, DecodeError> {
        self.array().map(u8::from_be_bytes)
    }

    /// Reads a big-endian `u16`.
    pub(crate) fn u16(&mut self) -> Result<u16, DecodeError> {
        self.array().map(u16::from_be_bytes)
    }

    /// Reads a big-endian `i16`.
    pub(crate) fn i16(&mut self) -> Result<i16, DecodeError> {
        self.array().map(i16::from_be_bytes)
    }

    /// Reads a big-endian `u32`.
    pub(crate) fn u32(&mut self) -> Result<u32, DecodeError> {
        self.array().map(u32::from_be_bytes)
    }

    /// Reads a big-endian `u64`.
    pub(crate) fn u64(&mut self) -> Result<u64, DecodeError> {
        self.array().map(u64::from_be_bytes)
    }

    /// Reads a `u32` count or length as a `usize`.
    pub(crate) fn len32(&mut self) -> Result<usize, DecodeError> {
        self.u32().map(widen)
    }

    /// The bytes not read yet, without moving.
    pub(crate) fn peek_rest(&self) -> &'a [u8] {
        self.buf.get(self.pos..).unwrap_or_default()
    }

    /// Reads every byte not read yet.
    pub(crate) fn rest(&mut self) -> &'a [u8] {
        let rest = self.peek_rest();
        self.pos = self.buf.len().max(self.pos);
        rest
    }

    /// Reads up to `len` bytes, fewer if the buffer ends first.
    pub(crate) fn up_to(&mut self, len: usize) -> &'a [u8] {
        let len = len.min(self.remaining());
        self.bytes(len).unwrap_or_default()
    }

    /// Reads a `u32` count, then that many entries. Each entry reads from a
    /// reader of its own, starts at offset 0, and is padded to a multiple of 4.
    pub(crate) fn counted<T>(
        &mut self,
        entry: impl FnMut(&mut Reader<'a>) -> Result<T, DecodeError>,
    ) -> Result<Vec<T>, DecodeError> {
        let count = self.len32()?;
        self.entries(Some(count), entry)
    }

    /// Reads entries as [`counted`](Self::counted) does, until the buffer ends.
    pub(crate) fn uncounted<T>(
        &mut self,
        entry: impl FnMut(&mut Reader<'a>) -> Result<T, DecodeError>,
    ) -> Result<Vec<T>, DecodeError> {
        self.entries(None, entry)
    }

    /// Reads `count` entries as [`counted`](Self::counted) does, for a count that comes before them.
    pub(crate) fn counted_by<T>(
        &mut self,
        count: usize,
        entry: impl FnMut(&mut Reader<'a>) -> Result<T, DecodeError>,
    ) -> Result<Vec<T>, DecodeError> {
        self.entries(Some(count), entry)
    }

    fn entries<T>(
        &mut self,
        count: Option<usize>,
        mut entry: impl FnMut(&mut Reader<'a>) -> Result<T, DecodeError>,
    ) -> Result<Vec<T>, DecodeError> {
        let mut list = Vec::with_capacity(count.unwrap_or(0).min(self.remaining()));
        while count.map_or(self.remaining() > 0, |count| list.len() < count) {
            let mut r = Reader::new(self.peek_rest());
            list.push(entry(&mut r)?);
            if r.pos() == 0 {
                return Err(DecodeError::Invalid("an empty list entry"));
            }
            let len = pad4(r.pos()).min(r.len());
            self.pos = self.pos.saturating_add(len);
        }
        Ok(list)
    }

    /// Reads the padding from the current offset to the next multiple of 4,
    /// or to the end of the buffer if that comes first.
    pub(crate) fn padding(&mut self) -> Vec<u8> {
        let len = pad4(self.pos).saturating_sub(self.pos);
        self.up_to(len).to_vec()
    }
}

/// A growing payload.
#[derive(Debug, Clone, Default)]
pub(crate) struct Writer {
    out: Vec<u8>,
}

impl Writer {
    /// An empty payload.
    pub(crate) const fn new() -> Self {
        Self { out: Vec::new() }
    }

    /// An empty payload with room for `len` bytes.
    pub(crate) fn with_capacity(len: usize) -> Self {
        Self {
            out: Vec::with_capacity(len),
        }
    }

    /// Notes that the next field is at offset `at`.
    #[track_caller]
    pub(crate) fn at(&mut self, at: usize) -> &mut Self {
        debug_assert_eq!(self.out.len(), at, "the writer is not at the offset");
        self
    }

    /// The number of bytes written.
    pub(crate) const fn len(&self) -> usize {
        self.out.len()
    }

    /// Appends one byte.
    pub(crate) fn u8(&mut self, value: u8) -> &mut Self {
        self.out.push(value);
        self
    }

    /// Appends a big-endian `u16`.
    pub(crate) fn u16(&mut self, value: u16) -> &mut Self {
        self.bytes(&value.to_be_bytes())
    }

    /// Appends a big-endian `i16`.
    pub(crate) fn i16(&mut self, value: i16) -> &mut Self {
        self.bytes(&value.to_be_bytes())
    }

    /// Appends a big-endian `u32`.
    pub(crate) fn u32(&mut self, value: u32) -> &mut Self {
        self.bytes(&value.to_be_bytes())
    }

    /// Appends a big-endian `u64`.
    pub(crate) fn u64(&mut self, value: u64) -> &mut Self {
        self.bytes(&value.to_be_bytes())
    }

    /// Appends bytes.
    pub(crate) fn bytes(&mut self, bytes: &[u8]) -> &mut Self {
        self.out.extend_from_slice(bytes);
        self
    }

    /// Appends `len` zero bytes.
    pub(crate) fn zeros(&mut self, len: usize) -> &mut Self {
        self.out.resize(self.out.len().saturating_add(len), 0);
        self
    }

    /// Appends zero bytes up to offset `at`, if the payload is shorter.
    pub(crate) fn zeros_to(&mut self, at: usize) -> &mut Self {
        self.out.resize(self.out.len().max(at), 0);
        self
    }

    /// Appends zero bytes up to the next multiple of 4.
    pub(crate) fn pad4(&mut self) -> &mut Self {
        let at = pad4(self.out.len());
        self.zeros_to(at)
    }

    /// Appends a `u32` count, then each entry, padded to a multiple of 4.
    /// Each entry writes to a writer of its own, which starts at offset 0.
    pub(crate) fn counted<T>(
        &mut self,
        list: &[T],
        what: &'static str,
        entry: impl FnMut(&mut Writer, &T) -> Result<(), EncodeError>,
    ) -> Result<&mut Self, EncodeError> {
        self.u32(len_u32(list.len(), what)?);
        self.uncounted(list, entry)
    }

    /// Appends each entry as [`counted`](Self::counted) does, with no count.
    pub(crate) fn uncounted<T>(
        &mut self,
        list: &[T],
        mut entry: impl FnMut(&mut Writer, &T) -> Result<(), EncodeError>,
    ) -> Result<&mut Self, EncodeError> {
        for item in list {
            let mut w = Writer::new();
            entry(&mut w, item)?;
            self.bytes(&w.out).pad4();
        }
        Ok(self)
    }

    /// Overwrites the bytes at offset `at`, which were written before.
    pub(crate) fn put(&mut self, at: usize, bytes: &[u8]) -> &mut Self {
        let end = at.saturating_add(bytes.len());
        if let Some(place) = self.out.get_mut(at..end) {
            place.copy_from_slice(bytes);
        } else {
            debug_assert!(false, "a put past the end of the payload");
        }
        self
    }

    /// The payload.
    pub(crate) fn finish(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.out)
    }

    /// The payload of a fixed-size struct, `N` bytes long.
    pub(crate) fn finish_array<const N: usize>(&mut self) -> [u8; N] {
        debug_assert_eq!(self.out.len(), N, "the payload is not the struct's length");
        let mut array = [0; N];
        for (to, from) in array.iter_mut().zip(&self.out) {
            *to = *from;
        }
        self.out.clear();
        array
    }
}

/// Widens a wire `u32` to a `usize`, which holds it on every target this crate builds for.
pub(crate) const fn widen(value: u32) -> usize {
    value as usize
}

/// Narrows a length or offset to a wire `u32`, saturating past `u32::MAX`.
pub(crate) fn clamp_u32(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Rounds `len` up to a multiple of 4, the padding most list entries use.
pub(crate) const fn pad4(len: usize) -> usize {
    match len.checked_next_multiple_of(4) {
        Some(padded) => padded,
        None => len,
    }
}

/// The length of `s` as a `u8` length field.
pub(crate) fn len_u8(s: &[u8], what: &'static str) -> Result<u8, EncodeError> {
    u8::try_from(s.len()).map_err(|_| EncodeError::TooLong(what))
}

/// The length of `s` as a `u16` length field.
pub(crate) fn len_u16(s: &[u8], what: &'static str) -> Result<u16, EncodeError> {
    u16::try_from(s.len()).map_err(|_| EncodeError::TooLong(what))
}

/// The length of `s` as a `u32` length field.
pub(crate) fn len_u32(len: usize, what: &'static str) -> Result<u32, EncodeError> {
    u32::try_from(len).map_err(|_| EncodeError::TooLong(what))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_what_a_writer_wrote() {
        let buf = Writer::new()
            .u8(1)
            .u16(0x1234)
            .at(3)
            .u32(0x9abc_def0)
            .u64(7)
            .bytes(b"xy")
            .finish();
        let mut r = Reader::new(&buf);
        assert_eq!(r.u8(), Ok(1));
        assert_eq!(r.u16(), Ok(0x1234));
        assert_eq!(r.at(3).u32(), Ok(0x9abc_def0));
        assert_eq!(r.u64(), Ok(7));
        assert_eq!(r.array(), Ok(*b"xy"));
        assert!(r.rest().is_empty());
    }

    #[test]
    fn a_read_past_the_end_is_an_error() {
        let mut r = Reader::new(&[0, 1, 2]);
        assert_eq!(r.u32(), Err(DecodeError::TooShort { need: 4, have: 3 }));
        assert_eq!(r.pos(), 0);
        assert!(r.bytes(usize::MAX).is_err());
        assert_eq!(r.up_to(9), &[0, 1, 2]);
    }

    #[test]
    fn padding_stops_at_the_end() {
        let mut r = Reader::new(&[1, 2, 3, 4, 5, 6]);
        r.skip(1).unwrap();
        assert_eq!(r.padding(), vec![2, 3, 4]);
        r.skip(1).unwrap();
        assert_eq!(r.padding(), vec![6]);
        assert_eq!(pad4(5), 8);
        assert_eq!(pad4(usize::MAX), usize::MAX);
    }

    #[test]
    fn a_list_entry_must_read_something() {
        let mut r = Reader::new(&[0, 0, 0, 9, 1]);
        assert!(r.counted(|_| Ok(())).is_err());
        let mut r = Reader::new(&[1]);
        assert!(r.uncounted(|_| Ok(())).is_err());
    }

    #[test]
    fn a_writer_pads_and_puts() {
        let out = Writer::new().u8(9).pad4().zeros(2).put(1, &[7]).finish();
        assert_eq!(out, vec![9, 7, 0, 0, 0, 0]);
    }
}
