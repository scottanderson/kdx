//! The checks of 412 Download File and 415 Upload File, before their data moves.
//!
//! The transfer connection that receives the request streams the data.

use std::fs;
use std::path::PathBuf;

use kdx_proto::msg::admin::FolderRight;
use kdx_proto::msg::transfer::{DownloadFile, DownloadInfo, FileStrings, UploadFile, UploadReply};
use kdx_proto::msg::user::UserId;
use kdx_proto::msg::{FilePath, Privilege};
use kdx_proto::{ErrorCode, MessageType};

use super::files::{base, blocking, check, parent, requester, store};
use super::{invalid, Ctx};
use crate::error::Refusal;
use crate::files::{self, ActivePartial};
use crate::state::{Progress, User};

/// The bit of a request's options that asks for a plain transfer.
const PLAIN: u8 = 1;

/// Resume offsets are rounded down to a multiple of this.
const RESUME_BLOCK: u64 = 0x1000;

/// Files above this size must be the user's only download, unless the user has Allow Simultaneous Downloads.
const SIMULTANEOUS_LIMIT: u64 = 0x4_0000;

/// The longest 413 Download File (R).
const MAX_INFO_LEN: usize = 0x800;

/// A download that 412 Download File starts.
pub(crate) struct Download {
    /// The file, to read from `offset`.
    pub file: fs::File,
    /// The path that the request gave.
    pub path: FilePath,
    /// The payload of 413 Download File (R).
    pub info: Vec<u8>,
    /// Where the data starts.
    pub offset: u64,
    /// The number of data fork bytes from `offset` on.
    pub len: u64,
}

/// An upload that 415 Upload File starts.
pub(crate) struct Upload {
    /// The partial file, to write from `offset`.
    pub file: fs::File,
    /// Keeps other uploads off the partial file.
    pub partial: ActivePartial,
    /// Where the file goes when it is complete.
    pub place: PathBuf,
    /// The folder and the name.
    pub path: FilePath,
    /// The payload of 416 Upload File (R).
    pub reply: UploadReply,
    /// The number of data fork bytes the client sends.
    pub len: u64,
    /// The progress at the start.
    pub progress: Progress,
}

/// Refuses a plain transfer, which needs Disable Encryption and which this server does not support.
const fn check_plain(user: &User, options: u8) -> Result<(), Refusal> {
    if options & PLAIN == 0 {
        Ok(())
    } else if user.can(Privilege::DisableEncryption) {
        Err(Refusal(ErrorCode::UNSUPPORTED))
    } else {
        Err(Refusal(ErrorCode::ACCESS_DENIED))
    }
}

/// Where a transfer of a fork of `size` bytes starts, for a request to start at `requested`.
const fn resume_at(requested: u64, size: u64) -> u64 {
    if requested < size {
        requested - requested % RESUME_BLOCK
    } else {
        size
    }
}

/// 412 Download File on transfer connection `own`; `busy` if a transfer runs on it.
///
/// On success, the download counts as running.
pub(crate) async fn download(
    ctx: &Ctx<'_>,
    own: UserId,
    payload: &[u8],
    busy: bool,
) -> Result<Download, Refusal> {
    let user = requester(ctx)?;
    if !user.can(Privilege::Download) {
        return Err(Refusal(ErrorCode::ACCESS_DENIED));
    }
    if payload.len() < DownloadFile::HEADER_LEN + 2 {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    if busy {
        return Err(Refusal(ErrorCode::PROTOCOL_BREACH));
    }
    let request = DownloadFile::decode(payload).map_err(invalid)?;
    check(ctx, &user, parent(&request.path.0), FolderRight::Read)?;
    check_plain(&user, request.options)?;
    let store = store(ctx)?;
    let base = base(ctx, &store, &user).await?;
    let names = request.path.0.clone();
    let (file, size, entry) = blocking(move || {
        let item = base.path_item(&names).map_err(|refusal| match refusal.0 {
            ErrorCode::ITEM_MISSING | ErrorCode::FOLDER_MISSING => Refusal(ErrorCode::FILE_MISSING),
            _ => refusal,
        })?;
        let (file, size) = base.open_file(&item)?;
        Ok((file, size, base.info(&item)?))
    })
    .await?;
    let offset = resume_at(request.data_offset, size);
    let alone = size > SIMULTANEOUS_LIMIT && !user.can(Privilege::AllowSimultaneousDownloads);
    let progress = Progress {
        done: offset,
        total: size,
        resumed: offset,
        started: 0,
    };
    if !ctx
        .state
        .start_download(ctx.user_id, own, alone, &request.path, progress)
    {
        return Err(Refusal(ErrorCode::DOWNLOAD_RUNNING));
    }
    let info = DownloadInfo {
        data_size: size,
        created: entry.created,
        modified: entry.modified,
        attributes: entry.attributes,
        strings: FileStrings {
            name: request.path.0.last().cloned().unwrap_or_default(),
            kind: entry.kind,
            ..FileStrings::default()
        },
        ..DownloadInfo::default()
    }
    .encode()
    .ok()
    .filter(|info| info.len() <= MAX_INFO_LEN);
    let Some(info) = info else {
        ctx.state.end_transfer(own);
        return Err(Refusal(ErrorCode::UNKNOWN));
    };
    ctx.record_at(MessageType::DOWNLOAD_FILE, &[], &request.path);
    Ok(Download {
        file,
        path: request.path,
        info,
        offset,
        len: size - offset,
    })
}

/// 415 Upload File; `busy` if a transfer runs on the connection.
pub(crate) async fn upload(ctx: &Ctx<'_>, payload: &[u8], busy: bool) -> Result<Upload, Refusal> {
    let user = requester(ctx)?;
    if !user.can(Privilege::Upload) {
        return Err(Refusal(ErrorCode::ACCESS_DENIED));
    }
    if busy {
        return Err(Refusal(ErrorCode::PROTOCOL_BREACH));
    }
    let request = UploadFile::decode(payload).map_err(invalid)?;
    let name = files::upload_name(&request.strings.name, &request.strings.kind);
    check(ctx, &user, &request.folder.0, FolderRight::CreateFiles)?;
    check_plain(&user, request.options)?;
    let store = store(ctx)?;
    let base = base(ctx, &store, &user).await?;
    let uploads = ctx.state.uploads.clone();
    let (names, sent, data_size) = (request.folder.0.clone(), name.clone(), request.data_size);
    let (file, partial, place, size, offset) = blocking(move || {
        let folder = base.folder(&names)?;
        let place = base.new_item(&folder, &sent)?;
        let (file, partial, size) = base.open_partial(&place, &uploads)?;
        let offset = resume_at(size, data_size);
        file.set_len(offset).map_err(files::refusal)?;
        Ok((file, partial, place, size, offset))
    })
    .await?;
    let mut path = request.folder;
    path.0.push(name);
    ctx.record_at(MessageType::UPLOAD_FILE, &[], &path);
    Ok(Upload {
        file,
        partial,
        place,
        path,
        reply: UploadReply {
            data_offset: size,
            rsrc_offset: u64::MAX,
            ignored: [0; 8],
        },
        len: request.data_size - offset,
        // The resource fork counts as moved from the start.
        progress: Progress {
            done: offset.wrapping_add(request.rsrc_size),
            total: request.data_size.wrapping_add(request.rsrc_size),
            resumed: offset.wrapping_add(request.rsrc_size),
            started: 0,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfers_resume_at_a_multiple_of_0x1000() {
        assert_eq!(resume_at(0, 70000), 0);
        assert_eq!(resume_at(5000, 70000), 0x1000);
        assert_eq!(resume_at(300_000, 600_000), 299_008);
        assert_eq!(resume_at(70000, 70000), 70000);
        assert_eq!(resume_at(80000, 70000), 70000);
    }
}
