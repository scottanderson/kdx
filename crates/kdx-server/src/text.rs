//! The cleaning that the server gives text from clients.

/// `text` without CR, LF, and tab, cut to `max` bytes, without a partial UTF-8 sequence at its end.
pub(crate) fn filter(text: &[u8], max: usize) -> Vec<u8> {
    let mut out: Vec<u8> = text
        .iter()
        .copied()
        .filter(|b| !b"\r\n\t".contains(b))
        .take(max)
        .collect();
    out.truncate(complete_len(&out));
    out
}

/// `text` cut to `max` bytes if it is longer, without a partial UTF-8 sequence at its end.
pub(crate) fn cut(text: &[u8], max: usize) -> &[u8] {
    if text.len() <= max {
        return text;
    }
    let cut = &text[..max];
    &cut[..complete_len(cut)]
}

/// The length of `text` without a UTF-8 sequence that its end cuts off.
///
/// Only the last four bytes count: a trailing lead byte goes, and so do
/// trailing continuation bytes, with their lead byte, unless the lead byte
/// starts a sequence of exactly that length.
fn complete_len(text: &[u8]) -> usize {
    let len = text.len();
    let Some(&last) = text.last() else {
        return 0;
    };
    if last < 0x80 {
        return len;
    }
    if last & 0x40 != 0 {
        return len - 1;
    }
    for back in 2..=4 {
        let Some(at) = len.checked_sub(back) else {
            return 0;
        };
        let byte = text[at];
        if byte < 0x80 {
            return at + 1;
        }
        if byte & 0x40 != 0 {
            let complete = match back {
                2 => byte & 0xe0 == 0xc0,
                3 => byte & 0xf0 == 0xe0,
                _ => byte & 0xf8 == 0xf0,
            };
            return if complete { len } else { at };
        }
    }
    len - 4
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_line_breaks_and_tabs_then_cuts() {
        assert_eq!(filter(b"a\r\nb\tcdef", 4), b"abcd");
    }

    #[test]
    fn keeps_whole_sequences() {
        for text in ["ab", "caf\u{e9}", "\u{20ac}", "\u{1f600}"] {
            assert_eq!(filter(text.as_bytes(), 0xff), text.as_bytes());
        }
    }

    #[test]
    fn drops_a_cut_sequence() {
        assert_eq!(filter(b"ab\xc3", 0xff), b"ab");
        assert_eq!(filter(b"ab\xe2\x82", 0xff), b"ab");
        assert_eq!(filter(b"ab\xf0\x9f\x98", 0xff), b"ab");
        assert_eq!(filter("caf\u{e9}".as_bytes(), 4), b"caf");
    }

    #[test]
    fn drops_stray_continuation_bytes() {
        assert_eq!(filter(b"ab\x80", 0xff), b"ab");
        assert_eq!(filter(b"\x80\x80", 0xff), b"");
        assert_eq!(filter(b"a\x80\x80\x80\x80", 0xff), b"a");
    }
}
