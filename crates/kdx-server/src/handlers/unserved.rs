//! The types that Server 1.620 serves and this server refuses: volumes, the catalog, the search, and processes.
//!
//! Each handler checks the payload as the original does, so a malformed request gets the original's error,
//! and then refuses. The dispatcher checks each request's privilege before these handlers run.

use kdx_proto::msg::admin::ExitTerminateProcess;
use kdx_proto::msg::file::{FileSearch, GenerateCatalog, SetVolumeInfo};

use super::{Handled, Reply};
use crate::error::{code, Refusal};

/// The error of 452 File Search when the server has no catalog.
const NO_CATALOG: u32 = 0x64_0001;

/// 423 Set Volume Info: the server has no volumes, so the name is never found.
pub(super) fn set_volume_info(payload: &[u8]) -> Handled {
    if payload.len() < SetVolumeInfo::HEADER_LEN {
        return Err(Refusal(code::CORRUPT));
    }
    let strings: usize = payload[0x4e..0x52]
        .iter()
        .map(|&len| usize::from(len))
        .sum();
    if payload.len() < SetVolumeInfo::HEADER_LEN + strings {
        return Err(Refusal(code::CORRUPT));
    }
    Err(Refusal(code::ITEM_MISSING))
}

/// 450 Generate Catalog: a cancel has no catalog to stop, and a start is refused.
pub(super) fn generate_catalog(payload: &[u8]) -> Handled {
    let flags = payload
        .first_chunk::<4>()
        .map_or(0, |b| u32::from_be_bytes(*b));
    if flags & GenerateCatalog::CANCEL != 0 {
        return Ok(Reply::None);
    }
    Err(Refusal(code::UNSUPPORTED))
}

/// 452 File Search: the server never has a catalog.
pub(super) const fn file_search(payload: &[u8]) -> Handled {
    if payload.len() < FileSearch::HEADER_LEN {
        return Err(Refusal(code::INVALID_VALUE));
    }
    Err(Refusal(NO_CATALOG))
}

/// 800 Open Process Monitor and 802 Get Process List.
pub(super) const fn process_list() -> Handled {
    Err(Refusal(code::UNSUPPORTED))
}

/// 804 Exit/Terminate Process.
pub(super) fn terminate_process(payload: &[u8]) -> Handled {
    let flags = payload
        .first_chunk::<{ ExitTerminateProcess::LEN }>()
        .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or(Refusal(code::INVALID_VALUE))?;
    if flags & (ExitTerminateProcess::KILL | ExitTerminateProcess::EXIT) == 0 {
        return Err(Refusal(code::INVALID_VALUE));
    }
    Err(Refusal(code::UNSUPPORTED))
}
