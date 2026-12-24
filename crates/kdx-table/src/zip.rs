//! A reader for the files of a zip archive, enough to find a story in one.
//!
//! A malformed archive gives an error, never a panic.

use std::io::Read;

use crate::{Error, Result};

const TRUNCATED: Error = Error::Zip("truncated zip");

/// Inflates each stored or deflated file in a zip archive, using its central directory.
///
/// The files together yield at most `max_len` bytes, however many entries share data; the
/// file that goes past it gives an error.
pub fn entries(zip: &[u8], max_len: u64) -> Result<impl Iterator<Item = Result<Vec<u8>>> + '_> {
    let bytes_at = |at: usize, offset: usize| {
        at.checked_add(offset)
            .and_then(|at| zip.get(at..))
            .ok_or(TRUNCATED)
    };
    let u16_at = |at: usize, offset: usize| {
        let (b, _) = bytes_at(at, offset)?.split_first_chunk().ok_or(TRUNCATED)?;
        Ok::<_, Error>(usize::from(u16::from_le_bytes(*b)))
    };
    let u32_at = |at: usize, offset: usize| {
        let (b, _) = bytes_at(at, offset)?.split_first_chunk().ok_or(TRUNCATED)?;
        // A 32-bit offset past the end of the address space is past the end of the archive too.
        usize::try_from(u32::from_le_bytes(*b)).map_err(|_| TRUNCATED)
    };
    let eocd = zip
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .ok_or(Error::Zip("no zip central directory"))?;
    let count = u16_at(eocd, 10)?;
    let mut at = u32_at(eocd, 16)?;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        if !bytes_at(at, 0)?.starts_with(b"PK\x01\x02") {
            return Err(Error::Zip("bad zip central directory entry"));
        }
        let method = u16_at(at, 10)?;
        let packed = u32_at(at, 20)?;
        let local = u32_at(at, 42)?;
        for len in [46, u16_at(at, 28)?, u16_at(at, 30)?, u16_at(at, 32)?] {
            at = at.saturating_add(len);
        }
        if !bytes_at(local, 0)?.starts_with(b"PK\x03\x04") {
            return Err(Error::Zip("bad zip local header"));
        }
        let header = 30_usize
            .saturating_add(u16_at(local, 26)?)
            .saturating_add(u16_at(local, 28)?);
        let data = bytes_at(local, header)?.get(..packed).ok_or(TRUNCATED)?;
        entries.push((method, data));
    }
    let mut left = max_len;
    Ok(entries.into_iter().filter_map(move |(method, data)| {
        let mut out = Vec::new();
        // One byte more than is left shows that a file goes past the limit.
        let limit = left.saturating_add(1);
        let read = match method {
            0 => data.take(limit).read_to_end(&mut out),
            8 => flate2::read::DeflateDecoder::new(data)
                .take(limit)
                .read_to_end(&mut out),
            _ => return None,
        };
        let Some(rest) = left.checked_sub(out.len() as u64) else {
            return Some(Err(Error::Zip(
                "the files in the zip archive are too large",
            )));
        };
        left = rest;
        Some(read.map(|_| out).map_err(Error::from))
    }))
}

#[cfg(test)]
#[allow(clippy::arithmetic_side_effects)]
mod tests {
    use std::io::Write;

    use super::*;

    /// A small deterministic generator, so a failure repeats.
    struct XorShift(u64);

    impl XorShift {
        const fn next(&mut self) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0
        }

        const fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }

        fn bytes(&mut self, len: usize) -> Vec<u8> {
            (0..len).map(|_| self.next() as u8).collect()
        }
    }

    fn u16le(out: &mut Vec<u8>, n: usize) {
        out.extend_from_slice(&(n as u16).to_le_bytes());
    }

    fn u32le(out: &mut Vec<u8>, n: usize) {
        out.extend_from_slice(&(n as u32).to_le_bytes());
    }

    /// A zip archive of `files`, each stored (method 0) or deflated (method 8).
    fn archive(files: &[(&str, u16, &[u8])]) -> Vec<u8> {
        let mut zip = Vec::new();
        let mut directory = Vec::new();
        for &(name, method, data) in files {
            let packed = if method == 8 {
                let mut encoder =
                    flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                encoder.write_all(data).unwrap();
                encoder.finish().unwrap()
            } else {
                data.to_vec()
            };
            let local = zip.len();
            zip.extend_from_slice(b"PK\x03\x04");
            zip.extend_from_slice(&[0; 4]);
            u16le(&mut zip, method.into());
            zip.extend_from_slice(&[0; 8]);
            u32le(&mut zip, packed.len());
            u32le(&mut zip, data.len());
            u16le(&mut zip, name.len());
            u16le(&mut zip, 0);
            zip.extend_from_slice(name.as_bytes());
            zip.extend_from_slice(&packed);

            directory.extend_from_slice(b"PK\x01\x02");
            directory.extend_from_slice(&[0; 6]);
            u16le(&mut directory, method.into());
            directory.extend_from_slice(&[0; 8]);
            u32le(&mut directory, packed.len());
            u32le(&mut directory, data.len());
            u16le(&mut directory, name.len());
            directory.extend_from_slice(&[0; 12]);
            u32le(&mut directory, local);
            directory.extend_from_slice(name.as_bytes());
        }
        let start = zip.len();
        zip.extend_from_slice(&directory);
        zip.extend_from_slice(b"PK\x05\x06");
        zip.extend_from_slice(&[0; 4]);
        u16le(&mut zip, files.len());
        u16le(&mut zip, files.len());
        u32le(&mut zip, directory.len());
        u32le(&mut zip, start);
        u16le(&mut zip, 0);
        zip
    }

    /// Reads every file of `zip`, which may fail but must not panic.
    fn read_all(zip: &[u8]) -> Option<Vec<Vec<u8>>> {
        entries(zip, 1 << 20).ok()?.collect::<Result<_>>().ok()
    }

    fn sample() -> Vec<u8> {
        let text = b"stored text ".repeat(20);
        archive(&[
            ("a.txt", 0, &text),
            ("b.bin", 8, &[0x5a; 0x400]),
            ("c.bin", 99, b"unknown method"),
        ])
    }

    #[test]
    fn reads_stored_and_deflated_files() {
        let files = read_all(&sample()).unwrap();
        assert_eq!(files, [b"stored text ".repeat(20), vec![0x5a; 0x400]]);
    }

    #[test]
    fn never_panics_on_a_cut_or_mutated_archive() {
        let zip = sample();
        for len in 0..=zip.len() {
            let _ = read_all(&zip[..len]);
        }
        let mut rng = XorShift(0x9e37_79b9_7f4a_7c15);
        for _ in 0..5000 {
            let mut input = zip.clone();
            for _ in 0..1 + rng.below(4) {
                let at = rng.below(input.len());
                input[at] ^= 1 << rng.below(8);
            }
            let _ = read_all(&input);
        }
    }

    #[test]
    fn never_panics_on_constant_or_random_bytes() {
        let mut rng = XorShift(0x2545_f491_4f6c_dd1d);
        for fill in [0x00, 0x01, 0x80, 0xff] {
            let mut input = vec![fill; 0x100];
            input.extend_from_slice(b"PK\x05\x06");
            input.extend_from_slice(&[fill; 0x20]);
            for len in 0..=input.len() {
                let _ = read_all(&input[..len]);
            }
        }
        for _ in 0..2000 {
            let len = rng.below(0x200);
            let mut input = rng.bytes(len);
            // Most random inputs need a directory marker to get past the first check.
            let at = rng.below(len + 1);
            input.splice(at..at, *b"PK\x05\x06");
            let _ = read_all(&input);
        }
    }

    /// Entries that all point at the same data yield `max_len` bytes in total, then an error.
    #[test]
    fn bounds_the_total_of_overlapping_entries() {
        let zip = archive(&[("big", 8, &vec![0; 0x10_0000])]);
        let one = zip.len() - 22 - 46 - 3;
        let (files, directory) = zip.split_at(one);
        let entry = &directory[..46 + 3];
        let count = 0xffff;
        let mut bomb = files.to_vec();
        for _ in 0..count {
            bomb.extend_from_slice(entry);
        }
        bomb.extend_from_slice(b"PK\x05\x06");
        bomb.extend_from_slice(&[0; 4]);
        u16le(&mut bomb, count);
        u16le(&mut bomb, count);
        u32le(&mut bomb, entry.len() * count);
        u32le(&mut bomb, one);
        u16le(&mut bomb, 0);
        let mut files = entries(&bomb, 0x40_0000).unwrap();
        for _ in 0..4 {
            assert_eq!(files.next().unwrap().unwrap().len(), 0x10_0000);
        }
        let past = files.next().unwrap();
        assert!(matches!(past, Err(Error::Zip(_))), "{past:?}");
    }
}
