//! Error codes and what they mean.

/// An error code of 1 Status.
///
/// The high 16 bits give the class, such as 3 for the file system. `Debug` and
/// `Display` both show the number and the meaning, as `0x1000c item does not exist`.
/// A program may send a code with no name here.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ErrorCode(pub u32);

macro_rules! error_codes {
    ($($name:ident = $num:literal, $title:literal;)*) => {
        impl ErrorCode {
            $(
                #[doc = concat!("`", stringify!($num), "`: ", $title)]
                pub const $name: Self = Self($num);
            )*

            /// What the code means, in this project's words.
            pub const fn title(self) -> Option<&'static str> {
                match self.0 {
                    $($num => Some($title),)*
                    _ => None,
                }
            }
        }
    };
}

error_codes! {
    UNKNOWN = 0x10001, "unknown error";
    INVALID_VALUE = 0x10002, "invalid value";
    PROTOCOL_BREACH = 0x10003, "protocol breach";
    UNIMPLEMENTED = 0x10004, "unimplemented";
    UNSUPPORTED = 0x10005, "unsupported";
    TIMED_OUT = 0x10006, "timed out";
    ABORTED = 0x10007, "aborted";
    INCOMPATIBLE_VERSION = 0x10008, "data version incompatible";
    INCOMPATIBLE_FORMAT = 0x10009, "data format incompatible";
    CORRUPT = 0x1000a, "corrupt data";
    OUT_OF_RANGE = 0x1000b, "out of range";
    NOT_FOUND = 0x1000c, "item does not exist";
    EXISTS = 0x1000d, "item already exists";
    LIMIT = 0x1000e, "limit cannot be exceeded";
    LOCKED = 0x1000f, "locked";
    DATA_FILE_MISSING = 0x10010, "data file missing";
    RESOURCE_MISSING = 0x10011, "resource missing";
    PROCESS_MISSING = 0x10012, "process does not exist";
    QUEUE_FULL = 0x10013, "IPC queue full";
    ACCESS_DENIED = 0x10014, "access denied";
    HARDWARE_ERROR = 0x10015, "hardware error";
    BUSY = 0x10016, "hardware busy";
    UNKNOWN_VIEW_CLASS = 0x10017, "unknown view class";
    VIEW_MISSING = 0x10018, "view does not exist";
    INVALID_OBJECT = 0x10019, "invalid object";
    BUFFER_TOO_SMALL = 0x1001a, "buffer too small";
    OS_ERROR = 0x1001b, "unknown OS error";
    NOT_INITIALIZED = 0x1001c, "not initialized";
    REENTRY = 0x1001d, "re-entry not allowed";
    INVALID_NAME = 0x1001e, "invalid name";
    MEMORY_ERROR = 0x20064, "unknown memory error";
    NO_MEMORY = 0x20065, "out of memory";
    BAD_MEMORY_BLOCK = 0x20066, "invalid memory block";
    FILE_SYSTEM_ERROR = 0x30064, "unknown file system error";
    BAD_FILE_REFERENCE = 0x30065, "bad file system reference";
    ITEM_MISSING = 0x30066, "file, folder, or item missing";
    FILE_MISSING = 0x30067, "file missing";
    FOLDER_MISSING = 0x30068, "folder missing";
    ALIAS_MISSING = 0x30069, "alias missing";
    NOT_A_FILE = 0x3006a, "expected a file";
    NOT_A_FOLDER = 0x3006b, "expected a folder";
    NOT_AN_ALIAS = 0x3006c, "expected an alias";
    ALIAS_TARGET_MISSING = 0x3006d, "alias target missing";
    READ_ONLY = 0x3006e, "read-only volume";
    VOLUME_CLOSED = 0x3006f, "volume closed";
    NO_SPACE = 0x30070, "no space";
    VOLUME_LIMIT = 0x30071, "volume limit";
    WRONG_PASSPHRASE = 0x30072, "wrong passphrase";
    NAME_EXISTS = 0x30073, "name already exists";
    END_OF_FILE = 0x30074, "end of file";
    FILE_OPEN = 0x30075, "file is open";
    BAD_NAME = 0x30076, "invalid file name";
    FILE_ACCESS_DENIED = 0x30077, "access denied by the file system";
    CROSS_VOLUME = 0x30078, "cross-volume operation";
    TOO_DEEP = 0x30079, "folder too deep or alias loop";
    VOLUME_MISSING = 0x3007a, "volume missing";
    NETWORK_ERROR = 0x40064, "unknown network error";
    BAD_NETWORK_REFERENCE = 0x40065, "bad network reference";
    BAD_NETWORK_STATE = 0x40066, "wrong network state";
    BAD_ADDRESS = 0x40067, "bad network address";
    NO_NETWORK_RESOURCES = 0x40068, "out of network resources";
    ADDRESS_IN_USE = 0x40069, "address or port in use";
    CONNECTION_CLOSED = 0x4006a, "connection closed by the peer";
    CONNECTION_REFUSED = 0x4006b, "connection refused by the peer";
    CONNECTION_TIMED_OUT = 0x4006c, "the connection took too long";
    CONNECTION_ABORTED = 0x4006d, "connection aborted";
    DISCONNECTED = 0x4006e, "disconnected by this end";
    NO_ROUTE = 0x4006f, "no route to the peer";
    BAD_LOGIN = 0x40070, "incorrect login or password";
    UNKNOWN_PROTOCOL = 0x40071, "unknown network protocol";
    PEER_TOO_OLD = 0x40072, "the peer's protocol is too old";
    PEER_TOO_NEW = 0x40073, "the peer's protocol is more recent";
    BAD_DATA = 0x40074, "data that the protocol does not allow";
    PROTOCOL_LIMIT = 0x40075, "limit of the network protocol exceeded";
    SEND_TOO_SLOW = 0x40076, "can't send fast enough";
    BANNED = 0x40077, "banned for flooding";
    SOUND_ERROR = 0x50064, "unknown sound error";
    NO_SOUND_OUTPUT = 0x50065, "can't open the sound output";
    NO_SOUND_INPUT = 0x50066, "can't open the sound input";
    NO_CATALOG = 0x640001, "no file catalog on the server yet";
    NO_PING_REPLY = 0x640002, "the server did not answer a KDX ping";
    DOWNLOAD_RUNNING = 0x640003, "downloads must be queued";
    FLOODING = 0x640004, "flooding";
    PRIVILEGE_NOT_HELD = 0x640005, "more access than the requester has";
    VIEW_DISPLAY_FAILED = 0x640006, "View Display failed";
    VOICE_NOT_SHOWN = 0x640007, "Voice Controls not shown";
}

impl std::fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.title() {
            Some(title) => write!(f, "{:#x} {title}", self.0),
            None => write!(f, "{:#x}", self.0),
        }
    }
}

impl std::fmt::Debug for ErrorCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn every_documented_code_has_a_title() {
        let page =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/protocol/messages/status.md");
        let page = std::fs::read_to_string(page).unwrap();
        let (_, tables) = page.split_once("\n## Error codes\n").unwrap();
        let codes: Vec<ErrorCode> = tables
            .lines()
            .filter_map(|line| line.strip_prefix("| 0x")?.split_once(" |"))
            .map(|(code, _)| ErrorCode(u32::from_str_radix(code, 16).unwrap()))
            .collect();
        assert_eq!(codes.len(), 79 + 7);
        for code in codes {
            assert!(code.title().is_some(), "{code}");
        }
    }

    #[test]
    fn shows_the_number_and_the_meaning() {
        assert_eq!(ErrorCode(0x1000c), ErrorCode::NOT_FOUND);
        let not_found = ErrorCode::NOT_FOUND.to_string();
        assert_eq!(not_found, "0x1000c item does not exist");
        assert_eq!(format!("{:?}", ErrorCode(0x640099)), "0x640099");
    }
}
