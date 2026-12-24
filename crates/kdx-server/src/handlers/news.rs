//! Newsgroups and their messages.
//!
//! The dispatcher checks each request's privilege before these handlers run.

use kdx_proto::msg::news::{
    NewsMessage, NewsMessageChange, NewsMessageId, NewsMessages, NewsgroupEntry, NewsgroupId,
    NewsgroupInfo, PostNewsMessage, NEWS_DELETE, NEWS_POST, NEWS_READ,
};
use kdx_proto::msg::Privilege;
use kdx_proto::MessageType;

use super::{invalid, Ctx, Handled, Reply};
use crate::error::{code, Refusal};
use crate::news::Newsgroup;
use crate::state::User;
use crate::time;

/// The longest newsgroup name the server keeps.
const MAX_NAME: usize = 0x3f;

/// The longest newsgroup description the server keeps.
const MAX_DESCRIPTION: usize = 0x7f;

/// The longest subject the server keeps.
const MAX_SUBJECT: usize = 0x80;

/// The longest body the server keeps.
const MAX_BODY: usize = 0x4000;

/// The longest login the server stores with a message.
const MAX_LOGIN: usize = 0x40;

/// The smallest and largest archive sizes in KiB.
const SIZE_LIMITS_KIB: (u16, u16) = (4, 1024);

/// The login whose users may not delete their own messages.
const GUEST: &[u8] = b"guest";

/// The session's user; every handler here runs for a logged-in user.
fn requester(ctx: &Ctx<'_>) -> Result<User, Refusal> {
    ctx.user().ok_or(Refusal(code::ACCESS_DENIED))
}

/// `text` cut to `max` bytes.
fn cut(text: &[u8], max: usize) -> Vec<u8> {
    text[..text.len().min(max)].to_vec()
}

fn count_u16(len: usize) -> u16 {
    u16::try_from(len).unwrap_or(u16::MAX)
}

fn count_u32(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

/// The record that 600 Create Newsgroup or 604 Set Newsgroup sends.
fn sent_group(payload: &[u8]) -> Result<NewsgroupInfo, Refusal> {
    let sent = NewsgroupInfo::decode(payload).map_err(invalid)?;
    if sent.name.is_empty() {
        return Err(Refusal(code::INVALID_VALUE));
    }
    Ok(sent)
}

/// Copies what the server keeps of a sent record into `group`.
fn apply(group: &mut Newsgroup, sent: &NewsgroupInfo) {
    group.read_classes = sent.read_classes;
    group.post_classes = sent.post_classes;
    group.classes_20 = sent.ignored_20;
    group.size_limit_kib = sent
        .size_limit_kib
        .clamp(SIZE_LIMITS_KIB.0, SIZE_LIMITS_KIB.1);
    group.name = cut(&sent.name, MAX_NAME);
    group.description = cut(&sent.description, MAX_DESCRIPTION);
}

/// Gives the provider the newsgroups after a change.
async fn save(ctx: &Ctx<'_>) -> Result<(), Refusal> {
    let _saving = ctx.state.saving.lock().await;
    let groups = ctx.state.lock().newsgroups.clone();
    ctx.state.providers().news.save(groups).await?;
    Ok(())
}

/// The position of the group with `group_id`.
fn find(groups: &[Newsgroup], group_id: u32) -> Option<usize> {
    groups.iter().position(|g| g.group_id == group_id)
}

/// 600 Create Newsgroup.
pub(super) async fn create(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let sent = sent_group(payload)?;
    {
        let mut inner = ctx.state.lock();
        let mut group_id = 1;
        while inner.newsgroups.iter().any(|g| g.group_id == group_id) {
            group_id += 1;
        }
        let mut group = Newsgroup {
            group_id,
            last_message_id: 1,
            ..Newsgroup::default()
        };
        apply(&mut group, &sent);
        inner.newsgroups.push(group);
    }
    save(ctx).await?;
    ctx.record(MessageType::CREATE_NEWSGROUP, &cut(&sent.name, MAX_NAME));
    Ok(Reply::Success(MessageType::CREATE_NEWSGROUP.0))
}

/// 601 Delete Newsgroup.
pub(super) async fn delete(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let NewsgroupId(group_id) = NewsgroupId::decode(payload).map_err(invalid)?;
    let group = {
        let mut inner = ctx.state.lock();
        let at = find(&inner.newsgroups, group_id).ok_or(Refusal(code::NOT_FOUND))?;
        inner.newsgroups.remove(at)
    };
    save(ctx).await?;
    ctx.record(MessageType::DELETE_NEWSGROUP, &group.name);
    Ok(Reply::Success(MessageType::DELETE_NEWSGROUP.0))
}

/// 602 Get Newsgroup.
pub(super) fn get(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let NewsgroupId(group_id) = NewsgroupId::decode(payload).map_err(invalid)?;
    let inner = ctx.state.lock();
    let at = find(&inner.newsgroups, group_id).ok_or(Refusal(code::NOT_FOUND))?;
    let group = &inner.newsgroups[at];
    let info = NewsgroupInfo {
        group_id: group.group_id,
        time: group.time,
        read_classes: group.read_classes,
        post_classes: group.post_classes,
        ignored_20: group.classes_20,
        message_count: count_u16(group.messages.len()),
        size_limit_kib: group.size_limit_kib,
        name: group.name.clone(),
        description: group.description.clone(),
        ..NewsgroupInfo::default()
    };
    let name = group.name.clone();
    drop(inner);
    ctx.record(MessageType::GET_NEWSGROUP, &name);
    Ok(Reply::Message(MessageType::NEWSGROUP_INFO, info.encode()?))
}

/// 604 Set Newsgroup.
pub(super) async fn set(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let sent = sent_group(payload)?;
    {
        let mut inner = ctx.state.lock();
        let at = find(&inner.newsgroups, sent.group_id).ok_or(Refusal(code::NOT_FOUND))?;
        apply(&mut inner.newsgroups[at], &sent);
    }
    save(ctx).await?;
    ctx.record(MessageType::SET_NEWSGROUP, &cut(&sent.name, MAX_NAME));
    Ok(Reply::Success(MessageType::SET_NEWSGROUP.0))
}

/// 605 Get Newsgroup List.
///
/// A user sees each group that the user's class may read or post to, and a
/// user with Create/Modify Newsgroups sees every group.
pub(super) fn list(ctx: &Ctx<'_>) -> Handled {
    let user = requester(ctx)?;
    let sees_all = user.can(Privilege::CreateModifyNewsgroups);
    let entries: Vec<NewsgroupEntry> = ctx
        .state
        .lock()
        .newsgroups
        .iter()
        .filter(|g| sees_all || user.in_classes(g.read_classes) || user.in_classes(g.post_classes))
        .map(|g| NewsgroupEntry {
            time: g.time,
            group_id: g.group_id,
            message_count: count_u16(g.messages.len()),
            name: g.name.clone(),
            description: g.description.clone(),
            ..NewsgroupEntry::default()
        })
        .collect();
    ctx.record(MessageType::GET_NEWSGROUP_LIST, &[]);
    Ok(Reply::Message(
        MessageType::NEWSGROUP_LIST,
        NewsgroupEntry::encode_list(&entries)?,
    ))
}

/// `message` as `user` sees it: without the login unless the user has See Logins In News.
fn as_seen(user: &User, message: &NewsMessage) -> NewsMessage {
    let mut seen = message.clone();
    if !user.can(Privilege::SeeLoginsInNews) {
        seen.login.clear();
    }
    seen.padding.clear();
    seen
}

/// 607 Get News Messages.
///
/// A user whose class may post but not read gets the header alone, with the
/// post permission and no messages, and no history record.
pub(super) fn messages(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    let NewsgroupId(group_id) = NewsgroupId::decode(payload).map_err(invalid)?;
    let inner = ctx.state.lock();
    let at = find(&inner.newsgroups, group_id).ok_or(Refusal(code::NOT_FOUND))?;
    let group = &inner.newsgroups[at];
    let reply = if user.allowed_by_classes(group.read_classes) {
        let permissions = if user.can(Privilege::Override) {
            NEWS_READ | NEWS_POST | NEWS_DELETE
        } else {
            let mut permissions = NEWS_READ;
            if user.can(Privilege::PostNews) && user.in_classes(group.post_classes) {
                permissions |= NEWS_POST;
            }
            if user.can(Privilege::DeleteNewsMessages) {
                permissions |= NEWS_DELETE;
            }
            permissions
        };
        NewsMessages {
            group_id,
            permissions,
            messages: group.messages.iter().map(|m| as_seen(&user, m)).collect(),
            ..NewsMessages::default()
        }
    } else if user.in_classes(group.post_classes) {
        let header = NewsMessages {
            group_id,
            permissions: NEWS_POST,
            ..NewsMessages::default()
        };
        return Ok(Reply::Message(MessageType::NEWS_MESSAGES, header.encode()?));
    } else {
        return Err(Refusal(code::ACCESS_DENIED));
    };
    let name = group.name.clone();
    drop(inner);
    ctx.record(MessageType::GET_NEWS_MESSAGES, &name);
    Ok(Reply::Message(MessageType::NEWS_MESSAGES, reply.encode()?))
}

/// 609 Get News Message.
pub(super) fn message(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    let id = NewsMessageId::decode(payload).map_err(invalid)?;
    let inner = ctx.state.lock();
    let at = find(&inner.newsgroups, id.group_id).ok_or(Refusal(code::NOT_FOUND))?;
    let group = &inner.newsgroups[at];
    if !user.allowed_by_classes(group.read_classes) {
        return Err(Refusal(code::ACCESS_DENIED));
    }
    let message = group
        .messages
        .iter()
        .rev()
        .find(|m| m.message_id == id.message_id)
        .ok_or(Refusal(code::NOT_FOUND))?;
    Ok(Reply::Message(
        MessageType::NEWS_MESSAGE,
        as_seen(&user, message).encode()?,
    ))
}

/// The bytes that `message` takes in a group's archive.
fn stored_len(message: &NewsMessage) -> usize {
    message.encode().map_or(0, |m| m.len())
}

/// Takes the oldest messages out of `group` once its messages reach one and a
/// half times its archive size: as many as it takes to reach the archive size.
fn take_archive(group: &mut Newsgroup) -> Vec<NewsMessage> {
    let limit = usize::from(group.size_limit_kib) * 1024;
    let total: usize = group.messages.iter().map(stored_len).sum();
    if total < limit + limit / 2 {
        return Vec::new();
    }
    let mut taken = 0;
    let mut size = 0;
    while taken < group.messages.len() && size < limit {
        size += stored_len(&group.messages[taken]);
        taken += 1;
    }
    group.messages.drain(..taken).collect()
}

/// 611 Post News Message.
pub(super) async fn post(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    let sent = PostNewsMessage::decode(payload).map_err(invalid)?;
    let now = time::now();
    let (change, name, read_classes, archived) = {
        let mut inner = ctx.state.lock();
        let at = find(&inner.newsgroups, sent.group_id).ok_or(Refusal(code::NOT_FOUND))?;
        let group = &mut inner.newsgroups[at];
        if !user.allowed_by_classes(group.post_classes) {
            return Err(Refusal(code::ACCESS_DENIED));
        }
        group.time = now;
        group.last_message_id = group.last_message_id.wrapping_add(1).max(1);
        group.messages.push(NewsMessage {
            time: now,
            group_id: group.group_id,
            message_id: group.last_message_id,
            poster: user.nick().to_vec(),
            login: cut(&user.login, MAX_LOGIN),
            subject: cut(&sent.subject, MAX_SUBJECT),
            body: cut(&sent.body, MAX_BODY),
            ..NewsMessage::default()
        });
        let change = NewsMessageChange {
            group_id: group.group_id,
            message_id: group.last_message_id,
            message_count: count_u32(group.messages.len()),
        };
        let archived = take_archive(group);
        let archived = (!archived.is_empty()).then(|| (group.clone(), archived));
        (change, group.name.clone(), group.read_classes, archived)
    };
    ctx.state
        .send_where(MessageType::NEWS_MESSAGE_POSTED, &change.encode(), |u| {
            u.allowed_by_classes(read_classes)
        });
    if let Some((group, messages)) = archived {
        ctx.state.providers().news.archive(&group, messages).await?;
    }
    save(ctx).await?;
    ctx.record(MessageType::POST_NEWS_MESSAGE, &name);
    Ok(Reply::None)
}

/// 612 Delete News Message.
///
/// A request for an unknown group or message changes nothing and gets no answer.
pub(super) async fn delete_message(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    let id = NewsMessageId::decode(payload).map_err(invalid)?;
    let (name, change) = {
        let mut inner = ctx.state.lock();
        let Some(at) = find(&inner.newsgroups, id.group_id) else {
            return Ok(Reply::None);
        };
        let group = &mut inner.newsgroups[at];
        if !user.allowed_by_classes(group.read_classes) {
            return Err(Refusal(code::ACCESS_DENIED));
        }
        let name = group.name.clone();
        let found = group
            .messages
            .iter()
            .position(|m| m.message_id == id.message_id);
        let change = match found {
            Some(at) => {
                let own_last = at + 1 == group.messages.len()
                    && !user.login.eq_ignore_ascii_case(GUEST)
                    && group.messages[at].login == user.login;
                if !user.can(Privilege::DeleteNewsMessages) && !own_last {
                    return Err(Refusal(code::ACCESS_DENIED));
                }
                group.messages.remove(at);
                Some(NewsMessageChange {
                    group_id: id.group_id,
                    message_id: id.message_id,
                    message_count: count_u32(group.messages.len()),
                })
            }
            None => None,
        };
        (name, change)
    };
    if let Some(change) = change {
        ctx.state
            .send_all(MessageType::NEWS_MESSAGE_DELETED, &change.encode(), None);
    }
    save(ctx).await?;
    ctx.record(MessageType::DELETE_NEWS_MESSAGE, &name);
    Ok(Reply::None)
}
