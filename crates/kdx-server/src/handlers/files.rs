//! Listings, folders, aliases, moves, renames, and the trash.
//!
//! The dispatcher checks each request's privilege before these handlers run.
//! Each handler then checks folder access on the folders it touches.

use std::path::PathBuf;

use kdx_proto::msg::admin::{FolderAccess, FolderRight};
use kdx_proto::msg::file::{
    self, CreateFolder, FileInfo, FileListEntry, MoveItems, MoveToTrash, SetFileInfo, ATTR_HAS_ITEM,
};
use kdx_proto::msg::{FilePath, Privilege};
use kdx_proto::{ErrorCode, MessageType};

use super::{invalid, Ctx, Handled, Reply};
use crate::error::Refusal;
use crate::files::{self, Base, Entry, FileStore};
use crate::folder_access;
use crate::state::User;

/// What 410 File/Folder Info says the server's file system supports.
const CAPABILITIES: u32 = 0x39;

/// The rights in 410 File/Folder Info of a user with Set File/Folder Attributes.
const SET_ATTRIBUTE_RIGHTS: u32 = 0xbe;

/// The rights in 410 File/Folder Info of a user with Rename.
const RENAME_RIGHTS: u32 = 1;

/// The flags of 411 Set File/Folder Info that set attributes.
const SET_ATTRIBUTES: u32 = 0x86;

/// The extension of a name that a new folder may not have.
const RESERVED_EXTENSION: &[u8] = b"lnk";

/// The icons whose folders get a kind code of their own in a 401 File List entry.
const ICON_KIND_CODES: [(u32, u8); 2] = [(0x2c, 4), (0x2b, 5)];

/// The session's user; every handler here runs for a logged-in user.
pub(super) fn requester(ctx: &Ctx<'_>) -> Result<User, Refusal> {
    ctx.user().ok_or(Refusal(ErrorCode::ACCESS_DENIED))
}

/// The file store, or a refusal for a server without files.
pub(super) fn store(ctx: &Ctx<'_>) -> Result<FileStore, Refusal> {
    ctx.state
        .providers()
        .files
        .clone()
        .ok_or(Refusal(ErrorCode::FOLDER_MISSING))
}

/// The base folder of `user`.
pub(super) async fn base(ctx: &Ctx<'_>, store: &FileStore, user: &User) -> Result<Base, Refusal> {
    let class = ctx
        .state
        .providers()
        .accounts
        .class(user.class_index)
        .await?
        .map(|c| c.name)
        .unwrap_or_default();
    store.base(user, &class)
}

/// Runs file system work off the async threads.
pub(super) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Refusal> + Send + 'static,
) -> Result<T, Refusal> {
    tokio::task::spawn_blocking(work)
        .await
        .unwrap_or(Err(Refusal(ErrorCode::OS_ERROR)))
}

/// The folder access items.
fn items(ctx: &Ctx<'_>) -> Vec<FolderAccess> {
    ctx.state.lock().folder_access.clone()
}

/// Refuses unless `user` may do `access` in the folder at `path`.
pub(super) fn check(
    ctx: &Ctx<'_>,
    user: &User,
    path: &[Vec<u8>],
    access: FolderRight,
) -> Result<(), Refusal> {
    if folder_access::allows(&items(ctx), user, path, access) {
        Ok(())
    } else {
        Err(Refusal(ErrorCode::ACCESS_DENIED))
    }
}

/// The folder that holds the item at `path`.
pub(super) fn parent(path: &[Vec<u8>]) -> &[Vec<u8>] {
    path.split_last().map_or(&[], |(_, parent)| parent)
}

/// 400 Get File List: an empty list if the user may not see the folder's contents.
pub(super) async fn list(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    let path = FilePath::decode(payload).map_err(invalid)?;
    ctx.record_at(MessageType::GET_FILE_LIST, &[], &path);
    let Some(store) = ctx.state.providers().files.clone() else {
        return Ok(Reply::Message(MessageType::FILE_LIST, Vec::new()));
    };
    if !folder_access::allows(&items(ctx), &user, &path.0, FolderRight::SeeContent) {
        return Ok(Reply::Message(MessageType::FILE_LIST, Vec::new()));
    }
    let base = base(ctx, &store, &user).await?;
    let names = path.0.clone();
    let entries = blocking(move || {
        let folder = base.folder(&names)?;
        Ok(base.list(&folder).unwrap_or_default())
    })
    .await?;
    let items = items(ctx);
    let list: Vec<FileListEntry> = entries
        .into_iter()
        .filter_map(|entry| list_entry(&items, &user, entry))
        .collect();
    let payload = FileListEntry::encode_list(&list).map_err(|_| Refusal(ErrorCode::LIMIT))?;
    Ok(Reply::Message(MessageType::FILE_LIST, payload))
}

/// The 401 File List entry for `entry`, or `None` if `user` may not see it.
fn list_entry(items: &[FolderAccess], user: &User, entry: Entry) -> Option<FileListEntry> {
    let mut attributes = entry.attributes;
    let mut icon = 0;
    let folder = entry.is_folder();
    if folder {
        if let Some((item, owner)) = folder_access::item_of(items, &entry.name) {
            if !folder_access::shows(item, user, &owner) {
                return None;
            }
            icon = item.icon;
            attributes |= ATTR_HAS_ITEM;
        }
    }
    let mut kind_code = file::code_for_kind(&entry.kind).unwrap_or(0);
    let mut kind = entry.kind;
    if kind_code != 0 {
        if let Some(&(_, code)) = ICON_KIND_CODES.iter().find(|(i, _)| *i == icon) {
            kind_code = code;
        }
        kind.clear();
    }
    Some(FileListEntry {
        size: entry.size,
        created: entry.created,
        modified: entry.modified,
        attributes,
        item_count: if folder { 0xffff } else { 0 },
        access_item: u16::try_from(icon).unwrap_or(0),
        kind_code,
        name: entry.name,
        kind,
        ..FileListEntry::default()
    })
}

/// 409 Get File/Folder Info.
pub(super) async fn info(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    let path = FilePath::decode(payload).map_err(invalid)?;
    let store = store(ctx)?;
    check(ctx, &user, parent(&path.0), FolderRight::Read)?;
    let base = base(ctx, &store, &user).await?;
    let names = path.0.clone();
    let entry = blocking(move || {
        let item = base.path_item(&names)?;
        base.info(&item)
    })
    .await?;
    let mut rights = 0;
    if user.can(Privilege::SetAttributes) {
        rights |= SET_ATTRIBUTE_RIGHTS;
    }
    if user.can(Privilege::Rename) {
        rights |= RENAME_RIGHTS;
    }
    let reply = FileInfo {
        capabilities: CAPABILITIES,
        rights,
        size: entry.size,
        created: entry.created,
        modified: entry.modified,
        ignored_20: [0; 8],
        attributes: entry.attributes,
        ignored_2c: [0; 0x0a],
        item_count: entry.item_count,
        ignored_38: [0; 5],
        comments: Vec::new(),
        name: entry.name,
        kind: entry.kind,
        rest: Vec::new(),
    };
    ctx.record_at(MessageType::GET_FILE_FOLDER_INFO, &[], &path);
    let payload = reply.encode().map_err(|_| Refusal(ErrorCode::LIMIT))?;
    Ok(Reply::Message(MessageType::FILE_FOLDER_INFO, payload))
}

/// 402 Create Folder.
pub(super) async fn create_folder(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    if payload.len() < CreateFolder::HEADER_LEN {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    let lens = [0x13, 0x16, 0x17].map(|at| usize::from(payload[at]));
    let path_len = usize::from(u16::from_be_bytes([payload[0x14], payload[0x15]]));
    if CreateFolder::HEADER_LEN + lens.iter().sum::<usize>() + path_len > payload.len() {
        return Err(Refusal(ErrorCode::CORRUPT));
    }
    let sent = CreateFolder::decode(payload).map_err(|_| Refusal(ErrorCode::CORRUPT))?;
    let mut path = sent.path;
    let mut name = sent.name;
    if name.is_empty() {
        name = path.0.pop().ok_or(Refusal(ErrorCode::BAD_NAME))?;
    }
    check(ctx, &user, &path.0, FolderRight::CreateFolders)?;
    let reserved =
        files::extension(&name).is_some_and(|e| e.eq_ignore_ascii_case(RESERVED_EXTENSION));
    let tagged = folder_access::bracket(&name).is_some_and(|text| !text.is_empty());
    if reserved || tagged {
        return Err(Refusal(ErrorCode::BAD_NAME));
    }
    if !sent.access.is_empty() {
        if !user.can(Privilege::ModifyFolderAccess) {
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
        }
        name.extend_from_slice(b" [");
        name.extend_from_slice(&sent.access);
        if !sent.owner.is_empty() {
            name.push(b',');
            name.extend_from_slice(&sent.owner);
        }
        name.push(b']');
        if name.len() > 0xff {
            return Err(Refusal(ErrorCode::BAD_NAME));
        }
    }
    let store = store(ctx)?;
    let base = base(ctx, &store, &user).await?;
    let (names, new) = (path.0.clone(), name.clone());
    blocking(move || {
        let folder = base.folder(&names)?;
        files::create_folder(&base.new_item(&folder, &new)?)
    })
    .await?;
    ctx.record_at(MessageType::CREATE_FOLDER, &name, &path);
    Ok(Reply::Success(MessageType::CREATE_FOLDER.0))
}

/// The items of a 403 Create Alias or 407 Move File/Folder, after the access checks.
async fn sent_items(
    ctx: &Ctx<'_>,
    payload: &[u8],
    into: FolderRight,
    out_of: FolderRight,
) -> Result<(User, MoveItems), Refusal> {
    let user = requester(ctx)?;
    if payload.len() < 6 {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    let sent = MoveItems::decode(payload).map_err(|_| Refusal(ErrorCode::CORRUPT))?;
    check(ctx, &user, &sent.destination.0, into)?;
    check(ctx, &user, &sent.source.0, out_of)?;
    Ok((user, sent))
}

/// 403 Create Alias: a link in the destination to each item, named ` alias` if its name is taken.
pub(super) async fn create_alias(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let (user, sent) =
        sent_items(ctx, payload, FolderRight::AliasIn, FolderRight::AliasOut).await?;
    if !user.can(Privilege::ModifyFolderAccess) {
        let items = items(ctx);
        if sent
            .names
            .iter()
            .any(|name| folder_access::item_of(&items, name).is_some())
        {
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
        }
    }
    let store = store(ctx)?;
    let base = base(ctx, &store, &user).await?;
    blocking(move || {
        let destination = base.folder(&sent.destination.0)?;
        let source = base.folder(&sent.source.0)?;
        for name in &sent.names {
            let original = base.item(&source, name)?;
            let place = base.new_item(&destination, name)?;
            match files::make_alias(&original, &place) {
                Err(Refusal(ErrorCode::NAME_EXISTS)) => {
                    let place = base.new_item(&destination, &files::alias_name(name))?;
                    files::make_alias(&original, &place)?;
                }
                done => done?,
            }
        }
        Ok(())
    })
    .await?;
    ctx.record(MessageType::CREATE_ALIAS, &[]);
    Ok(Reply::Success(MessageType::CREATE_ALIAS.0))
}

/// 405 Move To Trash.
pub(super) async fn move_to_trash(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    if payload.len() < 4 {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    let sent = MoveToTrash::decode(payload).map_err(|_| Refusal(ErrorCode::CORRUPT))?;
    check(ctx, &user, &sent.folder.0, FolderRight::Delete)?;
    let store = store(ctx)?;
    let base = base(ctx, &store, &user).await?;
    let folder = sent.folder.0.clone();
    let names = sent.names.clone();
    let (trashed, failed) = blocking(move || {
        let folder = base.folder(&folder)?;
        let mut trashed = Vec::new();
        for name in names {
            let result = base
                .item(&folder, &name)
                .and_then(|item| store.trash_item(&item));
            if let Err(refusal) = result {
                return Ok((trashed, Some(refusal)));
            }
            trashed.push(name);
        }
        Ok((trashed, None))
    })
    .await?;
    for name in &trashed {
        ctx.record(MessageType::MOVE_TO_TRASH, name);
    }
    match failed {
        Some(refusal) => Err(refusal),
        None => Ok(Reply::Success(MessageType::MOVE_TO_TRASH.0)),
    }
}

/// 407 Move File/Folder: unless an item in the destination has its name.
pub(super) async fn move_items(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let (user, sent) = sent_items(ctx, payload, FolderRight::MoveIn, FolderRight::MoveOut).await?;
    let store = store(ctx)?;
    let base = base(ctx, &store, &user).await?;
    blocking(move || {
        let destination = base.folder(&sent.destination.0)?;
        let source = base.folder(&sent.source.0)?;
        for name in &sent.names {
            files::move_item(&base.item(&source, name)?, &destination)?;
        }
        Ok(())
    })
    .await?;
    ctx.record(MessageType::MOVE_FILE_FOLDER, &[]);
    Ok(Reply::Success(MessageType::MOVE_FILE_FOLDER.0))
}

/// 411 Set File/Folder Info: a rename; there is no reply when it succeeds.
pub(super) async fn set_info(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    if payload.len() < SetFileInfo::HEADER_LEN {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    let path_len = usize::from(u16::from_be_bytes([payload[0x2e], payload[0x2f]]));
    let lens: usize = [0x31, 0x32, 0x33]
        .map(|at| usize::from(payload[at]))
        .iter()
        .sum();
    if SetFileInfo::HEADER_LEN + path_len + lens > payload.len() {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    let sent = SetFileInfo::decode(payload).map_err(invalid)?;
    let store = store(ctx)?;
    let base = base(ctx, &store, &user).await?;
    let names = sent.path.0.clone();
    let item = blocking(move || base.path_item(&names).map(|item| (base, item))).await?;
    let (base, item) = item;
    let folder = parent(&sent.path.0);
    if sent.flags & SetFileInfo::RENAME != 0 {
        let allowed = user.can(Privilege::Rename)
            && folder_access::allows(&items(ctx), &user, folder, FolderRight::Rename);
        let Some(old) = sent.path.0.last().filter(|_| allowed) else {
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
        };
        if !user.can(Privilege::ModifyFolderAccess) && !folder_access::same_bracket(old, &sent.name)
        {
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
        }
        let new = sent.name.clone();
        blocking(move || {
            let folder: PathBuf = item
                .parent()
                .map(PathBuf::from)
                .ok_or(Refusal(ErrorCode::ITEM_MISSING))?;
            files::rename_to(&item, &base.new_item(&folder, &new)?)
        })
        .await?;
    }
    if sent.flags & SET_ATTRIBUTES != 0
        && !(user.can(Privilege::SetAttributes)
            && folder_access::allows(&items(ctx), &user, folder, FolderRight::SetAttributes))
    {
        return Err(Refusal(ErrorCode::ACCESS_DENIED));
    }
    ctx.record_at(MessageType::SET_FILE_FOLDER_INFO, &[], &sent.path);
    Ok(Reply::None)
}

/// 421 Empty Trash.
pub(super) async fn empty_trash(ctx: &Ctx<'_>) -> Handled {
    let store = store(ctx)?;
    blocking(move || store.empty_trash()).await?;
    tracing::info!("{}: emptied the trash", ctx.peer);
    ctx.record(MessageType::EMPTY_TRASH, &[]);
    Ok(Reply::Success(MessageType::EMPTY_TRASH.0))
}
