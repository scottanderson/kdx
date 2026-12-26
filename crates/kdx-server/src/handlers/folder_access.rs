//! Folder access items.
//!
//! The dispatcher checks each request's privilege before these handlers run,
//! except for 1106 Get Folder Access List.

use kdx_proto::msg::admin::{FolderAccess, FolderAccessItem, GetFolderAccessList};
use kdx_proto::msg::Privilege;
use kdx_proto::{ErrorCode, MessageType};

use super::{Ctx, Handled, Reply};
use crate::error::Refusal;
use crate::folder_access::{find, order, valid_name};

/// In 1106 Get Folder Access List, a user without View Folder Access gets no reply.
const QUIET: u32 = 1;

/// The offset in a record of the byte that a 1107 Folder Access List entry copies.
const LIST_BYTE: usize = 0xac - 0x90;

/// The record that 1100 Create Folder Access or 1105 Set Folder Access sends.
///
/// The payload must be the record's length, padded to a multiple of 4,
/// counting all 11 length bytes at 0xad.
fn sent_record(payload: &[u8]) -> Result<FolderAccess, Refusal> {
    let corrupt = Refusal(ErrorCode::CORRUPT);
    if payload.len() < FolderAccess::HEADER_LEN {
        return Err(corrupt);
    }
    let strings: usize = payload[0xad..FolderAccess::HEADER_LEN]
        .iter()
        .map(|&len| usize::from(len))
        .sum();
    let len = (FolderAccess::HEADER_LEN + strings + 3) & !3;
    if payload.len() != len {
        return Err(corrupt);
    }
    FolderAccess::decode(payload).map_err(|_| corrupt)
}

/// Puts `item` in list order.
fn insert(items: &mut Vec<FolderAccess>, item: FolderAccess) {
    let at = items.partition_point(|i| order(&i.name, &item.name).is_lt());
    items.insert(at, item);
}

/// Gives the provider the items after a change.
async fn save(ctx: &Ctx<'_>) -> Result<(), Refusal> {
    let _saving = ctx.state.saving.lock().await;
    let items = ctx.state.lock().folder_access.clone();
    ctx.state
        .providers()
        .folder_access
        .save(items)
        .await
        .map_err(|e| Refusal(e.code()))
}

/// 1100 Create Folder Access.
pub(super) async fn create(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let item = sent_record(payload)?;
    if !valid_name(&item.name) {
        return Err(Refusal(ErrorCode::INVALID_NAME));
    }
    let name = item.name.clone();
    {
        let mut inner = ctx.state.lock();
        if find(&inner.folder_access, &name).is_some() {
            return Err(Refusal(ErrorCode::EXISTS));
        }
        insert(&mut inner.folder_access, item);
    }
    save(ctx).await?;
    ctx.record(MessageType::CREATE_FOLDER_ACCESS, &name);
    Ok(Reply::Success(MessageType::CREATE_FOLDER_ACCESS.0))
}

/// 1101 Delete Folder Access: answered with 1102 Folder Access Deleted, not 1 Status.
pub(super) async fn delete(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let removed = {
        let mut inner = ctx.state.lock();
        find(&inner.folder_access, payload).map(|at| inner.folder_access.remove(at))
    };
    if payload.is_empty() || removed.is_none() {
        return Err(Refusal(ErrorCode::NOT_FOUND));
    }
    save(ctx).await?;
    ctx.notify(MessageType::FOLDER_ACCESS_DELETED, payload.to_vec());
    ctx.record(MessageType::DELETE_FOLDER_ACCESS, payload);
    Ok(Reply::None)
}

/// 1103 Get Folder Access: the record as it was sent.
pub(super) fn get(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let record = {
        let inner = ctx.state.lock();
        find(&inner.folder_access, payload).map(|at| inner.folder_access[at].encode())
    };
    let record = record
        .filter(|_| !payload.is_empty())
        .ok_or(Refusal(ErrorCode::NOT_FOUND))?
        .map_err(|_| Refusal(ErrorCode::CORRUPT))?;
    ctx.record(MessageType::GET_FOLDER_ACCESS, payload);
    Ok(Reply::Message(MessageType::FOLDER_ACCESS_INFO, record))
}

/// 1105 Set Folder Access: replaces the item that `current_name` names, which it may rename.
pub(super) async fn set(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let item = sent_record(payload)?;
    let current = item.current_name.clone();
    {
        let mut inner = ctx.state.lock();
        let items = &mut inner.folder_access;
        let at = find(items, &current).ok_or(Refusal(ErrorCode::NOT_FOUND))?;
        if item.name == current {
            items[at] = item;
        } else {
            if !valid_name(&item.name) {
                return Err(Refusal(ErrorCode::INVALID_NAME));
            }
            if find(items, &item.name).is_some_and(|other| other != at) {
                return Err(Refusal(ErrorCode::EXISTS));
            }
            items.remove(at);
            insert(items, item);
        }
    }
    save(ctx).await?;
    ctx.record(MessageType::SET_FOLDER_ACCESS, &current);
    Ok(Reply::Success(MessageType::SET_FOLDER_ACCESS.0))
}

/// 1106 Get Folder Access List.
pub(super) fn list(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = ctx.user().ok_or(Refusal(ErrorCode::ACCESS_DENIED))?;
    if !user.can(Privilege::ViewFolderAccess) {
        let sent = GetFolderAccessList::decode(payload).unwrap_or_default();
        if sent.flags.is_some_and(|f| f & QUIET != 0) {
            return Ok(Reply::None);
        }
        return Err(Refusal(ErrorCode::ACCESS_DENIED));
    }
    let list: Vec<FolderAccessItem> = ctx
        .state
        .lock()
        .folder_access
        .iter()
        .map(|item| FolderAccessItem {
            flags: item.flags,
            icon: item.icon,
            ignored_10: item.ignored_90[LIST_BYTE],
            name: item.name.clone(),
            owner: item.owner.clone(),
            description: item.description.clone(),
            ..FolderAccessItem::default()
        })
        .collect();
    let payload = FolderAccessItem::encode_list(&list).map_err(|_| Refusal(ErrorCode::LIMIT))?;
    ctx.record(MessageType::GET_FOLDER_ACCESS_LIST, &[]);
    Ok(Reply::Message(MessageType::FOLDER_ACCESS_LIST, payload))
}
