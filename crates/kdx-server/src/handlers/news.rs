//! Newsgroups and their messages.
//!
//! The dispatcher checks each request's privilege before these handlers run.

use kdx_proto::msg::news::{
    NewsMessage, NewsMessageChange, NewsMessageId, NewsMessages, NewsgroupEntry, NewsgroupId,
    NewsgroupInfo, PostNewsMessage,
};
use kdx_proto::msg::Privilege;
use kdx_proto::{ErrorCode, MessageType};

use super::{invalid, Ctx, Handled, Reply};
use crate::error::{Causes, Refusal};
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

/// Where the search for an unused group ID starts: after the one group of a new server.
const FIRST_NEW_GROUP: NewsgroupId = NewsgroupId(2);

/// The login whose users may not delete their own messages.
const GUEST: &[u8] = b"guest";

/// The session's user; every handler here runs for a logged-in user.
fn requester(ctx: &Ctx<'_>) -> Result<User, Refusal> {
    ctx.user().ok_or(Refusal(ErrorCode::ACCESS_DENIED))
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
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    Ok(sent)
}

/// Copies what the server keeps of a sent record into `group`.
fn apply(group: &mut Newsgroup, sent: &NewsgroupInfo) {
    group.read_classes = sent.read_classes;
    group.post_classes = sent.post_classes;
    group.ignored_20 = sent.ignored_20;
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
fn find(groups: &[Newsgroup], group_id: NewsgroupId) -> Option<usize> {
    groups.iter().position(|g| g.group_id == group_id)
}

/// 600 Create Newsgroup.
pub(super) async fn create(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let sent = sent_group(payload)?;
    {
        let mut inner = ctx.state.lock();
        let mut group_id = FIRST_NEW_GROUP;
        while inner.newsgroups.iter().any(|g| g.group_id == group_id) {
            group_id.0 += 1;
        }
        let mut group = Newsgroup {
            group_id,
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
    let group_id = NewsgroupId::decode(payload).map_err(invalid)?;
    let group = {
        let mut inner = ctx.state.lock();
        let at = find(&inner.newsgroups, group_id).ok_or(Refusal(ErrorCode::NOT_FOUND))?;
        inner.newsgroups.remove(at)
    };
    save(ctx).await?;
    ctx.record(MessageType::DELETE_NEWSGROUP, &group.name);
    Ok(Reply::Success(MessageType::DELETE_NEWSGROUP.0))
}

/// 602 Get Newsgroup.
pub(super) fn get(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let group_id = NewsgroupId::decode(payload).map_err(invalid)?;
    let inner = ctx.state.lock();
    let at = find(&inner.newsgroups, group_id).ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    let group = &inner.newsgroups[at];
    let info = NewsgroupInfo {
        group_id: group.group_id,
        time: group.time,
        read_classes: group.read_classes,
        post_classes: group.post_classes,
        ignored_20: group.ignored_20,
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
        let at = find(&inner.newsgroups, sent.group_id).ok_or(Refusal(ErrorCode::NOT_FOUND))?;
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
    let group_id = NewsgroupId::decode(payload).map_err(invalid)?;
    let inner = ctx.state.lock();
    let at = find(&inner.newsgroups, group_id).ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    let group = &inner.newsgroups[at];
    let reply = if user.allowed_by_classes(group.read_classes) {
        let permissions = if user.can(Privilege::Override) {
            NewsMessages::READ | NewsMessages::POST | NewsMessages::DELETE
        } else {
            let mut permissions = NewsMessages::READ;
            if user.can(Privilege::PostNews) && user.in_classes(group.post_classes) {
                permissions |= NewsMessages::POST;
            }
            if user.can(Privilege::DeleteNewsMessages) {
                permissions |= NewsMessages::DELETE;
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
            permissions: NewsMessages::POST,
            ..NewsMessages::default()
        };
        return Ok(Reply::Message(MessageType::NEWS_MESSAGES, header.encode()?));
    } else {
        return Err(Refusal(ErrorCode::ACCESS_DENIED));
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
    let at = find(&inner.newsgroups, id.group_id).ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    let group = &inner.newsgroups[at];
    if !user.allowed_by_classes(group.read_classes) {
        return Err(Refusal(ErrorCode::ACCESS_DENIED));
    }
    let message = group
        .messages
        .iter()
        .rev()
        .find(|m| m.message_id == id.message_id)
        .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    Ok(Reply::Message(
        MessageType::NEWS_MESSAGE,
        as_seen(&user, message).encode()?,
    ))
}

/// The bytes that `message` takes in a group's archive.
fn stored_len(message: &NewsMessage) -> usize {
    message.encode().map_or(0, |m| m.len())
}

/// How many of the oldest messages of `group` go to the archive.
///
/// Once its messages reach one and a half times its archive size, that is as
/// many as it takes to reach the archive size.
fn archive_count(group: &Newsgroup) -> usize {
    let limit = usize::from(group.size_limit_kib) * 1024;
    let total: usize = group.messages.iter().map(stored_len).sum();
    if total < limit + limit / 2 {
        return 0;
    }
    let mut count = 0;
    let mut size = 0;
    while count < group.messages.len() && size < limit {
        size += stored_len(&group.messages[count]);
        count += 1;
    }
    count
}

/// Gives the oldest messages of a full group to the provider, and then removes them.
///
/// They stay in the group until the provider has them, so none is lost if
/// the provider fails or the session ends. The lock keeps another post from
/// archiving them again.
async fn archive(ctx: &Ctx<'_>, group_id: NewsgroupId) {
    let _saving = ctx.state.saving.lock().await;
    let (rest, oldest) = {
        let inner = ctx.state.lock();
        let Some(at) = find(&inner.newsgroups, group_id) else {
            return;
        };
        let count = archive_count(&inner.newsgroups[at]);
        if count == 0 {
            return;
        }
        let mut rest = inner.newsgroups[at].clone();
        let oldest: Vec<_> = rest.messages.drain(..count).collect();
        (rest, oldest)
    };
    let news = &ctx.state.providers().news;
    if let Err(err) = news.archive(&rest, oldest.clone()).await {
        tracing::warn!("{}: can't archive old news: {}", ctx.peer, Causes(&err));
        return;
    }
    let mut inner = ctx.state.lock();
    if let Some(at) = find(&inner.newsgroups, group_id) {
        // A new group may have the ID by now, so the message IDs alone don't say enough.
        let messages = &mut inner.newsgroups[at].messages;
        messages.retain(|m| !oldest.contains(m));
    }
}

/// 611 Post News Message.
pub(super) async fn post(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    let sent = PostNewsMessage::decode(payload).map_err(invalid)?;
    let now = time::now();
    let (change, name, read_classes) = {
        let mut inner = ctx.state.lock();
        let at = find(&inner.newsgroups, sent.group_id).ok_or(Refusal(ErrorCode::NOT_FOUND))?;
        let group = &mut inner.newsgroups[at];
        if !user.allowed_by_classes(group.post_classes) {
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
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
        (change, group.name.clone(), group.read_classes)
    };
    ctx.state
        .send_where(MessageType::NEWS_MESSAGE_POSTED, &change.encode(), |u| {
            u.allowed_by_classes(read_classes)
        });
    archive(ctx, sent.group_id).await;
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
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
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
                    return Err(Refusal(ErrorCode::ACCESS_DENIED));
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

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tokio::sync::Notify;

    use super::super::dispatch;
    use super::*;
    use crate::error::StoreError;
    use crate::news::{InMemoryNewsProvider, NewsProvider};
    use crate::testing::{self, TestClient};
    use crate::{Providers, Server};

    const GROUP: NewsgroupId = NewsgroupId(1);

    /// News whose archive waits until the test lets it go on.
    #[derive(Default)]
    struct SlowArchive {
        inner: InMemoryNewsProvider,
        started: Notify,
        go: Notify,
        taken: Mutex<Vec<u32>>,
    }

    #[async_trait::async_trait]
    impl NewsProvider for SlowArchive {
        fn groups(&self) -> Result<Vec<Newsgroup>, StoreError> {
            self.inner.groups()
        }
        async fn save(&self, groups: Vec<Newsgroup>) -> Result<(), StoreError> {
            self.inner.save(groups).await
        }
        async fn archive(
            &self,
            _: &Newsgroup,
            messages: Vec<NewsMessage>,
        ) -> Result<(), StoreError> {
            self.started.notify_one();
            self.go.notified().await;
            let ids = messages.iter().map(|m| m.message_id);
            self.taken.lock().unwrap().extend(ids);
            Ok(())
        }
    }

    /// A group with messages 1 to 5 of 1 KiB each, so that one more fills it.
    fn nearly_full() -> Newsgroup {
        let message = |message_id| NewsMessage {
            group_id: GROUP,
            message_id,
            body: vec![b'x'; 0x400],
            ..NewsMessage::default()
        };
        Newsgroup {
            group_id: GROUP,
            size_limit_kib: 4,
            messages: (1..=5).map(message).collect(),
            last_message_id: 5,
            ..Newsgroup::default()
        }
    }

    async fn start() -> (Server, Arc<SlowArchive>, TestClient) {
        let news = Arc::new(SlowArchive {
            inner: InMemoryNewsProvider::new(vec![nearly_full()]),
            ..SlowArchive::default()
        });
        let server = testing::server_with(Providers {
            news: news.clone(),
            ..Providers::kdx(b"")
        });
        let admin = TestClient::login(&server, b"admin").await;
        (server, news, admin)
    }

    /// Posts a message with a body of `len` bytes.
    async fn post(server: &Server, admin: &TestClient, len: usize) {
        let state = server.state();
        let ctx = Ctx::new(state, admin.user_id, "192.0.2.1:5".parse().unwrap());
        let message = PostNewsMessage {
            group_id: GROUP,
            body: vec![b'x'; len],
            ..PostNewsMessage::default()
        };
        let payload = message.encode().unwrap();
        let posted = dispatch(&ctx, MessageType::POST_NEWS_MESSAGE, &payload).await;
        assert!(matches!(posted, Some(Ok(Reply::None))));
    }

    fn ids(server: &Server) -> Vec<u32> {
        let inner = server.state().lock();
        let messages = &inner.newsgroups[0].messages;
        messages.iter().map(|m| m.message_id).collect()
    }

    #[tokio::test]
    async fn a_session_that_ends_during_the_archive_loses_no_message() {
        let (server, news, admin) = start().await;
        tokio::select! {
            () = post(&server, &admin, 0x400) => panic!("the archive waits"),
            () = news.started.notified() => {}
        }
        assert_eq!(ids(&server), [1, 2, 3, 4, 5, 6]);
        news.go.notify_one();
        post(&server, &admin, 1).await;
        assert_eq!(ids(&server), [5, 6, 7]);
        assert_eq!(*news.taken.lock().unwrap(), [1, 2, 3, 4]);
        assert_eq!(news.groups().unwrap()[0].messages.len(), 3);
    }

    #[tokio::test]
    async fn a_post_during_the_archive_does_not_archive_the_messages_again() {
        let (server, news, admin) = start().await;
        tokio::join!(
            post(&server, &admin, 0x400),
            post(&server, &admin, 1),
            async {
                news.started.notified().await;
                assert_eq!(ids(&server), [1, 2, 3, 4, 5, 6, 7]);
                news.go.notify_one();
            }
        );
        assert_eq!(ids(&server), [5, 6, 7]);
        assert_eq!(*news.taken.lock().unwrap(), [1, 2, 3, 4]);
    }

    #[tokio::test]
    async fn a_group_made_again_during_the_archive_keeps_its_messages() {
        let (server, news, admin) = start().await;
        tokio::join!(post(&server, &admin, 0x400), async {
            news.started.notified().await;
            let mut again = nearly_full();
            for message in &mut again.messages {
                message.time = 1;
            }
            server.state().lock().newsgroups = vec![again];
            news.go.notify_one();
        });
        assert_eq!(ids(&server), [1, 2, 3, 4, 5]);
    }
}
