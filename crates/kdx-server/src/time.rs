//! KDX times: milliseconds since 1900-01-01 00:00 UTC.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Seconds from 1900-01-01 to 1970-01-01.
const UNIX_OFFSET: u64 = 2_208_988_800;

/// `time` as a KDX time.
pub fn kdx_time(time: SystemTime) -> u64 {
    let since = time.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    (since.as_secs() + UNIX_OFFSET) * 1000 + u64::from(since.subsec_millis())
}

/// The current time as a KDX time.
pub fn now() -> u64 {
    kdx_time(SystemTime::now())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_a_capture() {
        // 0x3a36c4895ba is 2026-10-08 in encodings.md.
        let time = UNIX_EPOCH + Duration::from_millis(0x3a3_6c48_95ba - UNIX_OFFSET * 1000);
        assert_eq!(kdx_time(time), 0x3a3_6c48_95ba);
    }
}
