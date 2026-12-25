//! The server history: a record of what each user did, for 180 Server History Join.

use std::collections::VecDeque;

use kdx_proto::msg::admin::HistoryRecord;
use kdx_proto::msg::user::UserId;

/// The most bytes of records the server keeps.
const MAX_BYTES: usize = 0x3_2000;

/// The fewest bytes of old records the server drops when it is full.
const DROP_BYTES: usize = 0x8000;

/// The records the server keeps, and the users who get new ones.
#[derive(Debug, Default)]
pub(crate) struct History {
    records: VecDeque<(HistoryRecord, usize)>,
    bytes: usize,
    /// The users who sent 180 Server History Join, in the order they joined.
    pub members: Vec<UserId>,
}

impl History {
    /// Keeps `record`, after dropping the oldest records if it does not fit.
    ///
    /// When it is full, the server drops records from the oldest until it
    /// has dropped at least [`DROP_BYTES`].
    pub fn push(&mut self, record: HistoryRecord) {
        let size = record.encode_added().map_or(0, |bytes| bytes.len());
        if self.bytes + size > MAX_BYTES {
            let mut dropped = 0;
            while dropped < DROP_BYTES {
                let Some((_, old)) = self.records.pop_front() else {
                    break;
                };
                dropped += old;
            }
            self.bytes -= dropped;
        }
        self.bytes += size;
        self.records.push_back((record, size));
    }

    /// The records, oldest first.
    pub fn records(&self) -> Vec<HistoryRecord> {
        self.records.iter().map(|(r, _)| r.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use kdx_proto::msg::admin::AccountClassIndex;
    use kdx_proto::msg::FilePath;
    use kdx_proto::{ErrorCode, MessageType};

    use super::*;

    fn record(detail_len: usize) -> HistoryRecord {
        HistoryRecord {
            time: 0,
            kind: MessageType::HISTORY_LOGIN,
            user_id: UserId(1),
            error_code: ErrorCode(0),
            ignored_14: [0; 0x2e],
            ignored_44: 0,
            class_index: AccountClassIndex(0),
            address: Vec::new(),
            nick: Vec::new(),
            login: Vec::new(),
            detail: vec![b'x'; detail_len],
            ignored_4a: Vec::new(),
            ignored_4b: Vec::new(),
            path: FilePath::default(),
            padding: Vec::new(),
        }
    }

    #[test]
    fn a_full_history_drops_its_oldest_records() {
        let mut history = History::default();
        // 0x4c bytes, 2 for the empty path, and 0xb2 of detail: 0x100 bytes each.
        for _ in 0..0x320 {
            history.push(record(0xb2));
        }
        assert_eq!(history.records().len(), 0x320);
        history.push(record(0xb2));
        assert_eq!(history.records().len(), 0x320 - 0x80 + 1);
    }
}
