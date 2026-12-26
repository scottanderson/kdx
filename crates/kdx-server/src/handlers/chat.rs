//! Chats: the chat list, private chats, members, text, topics, and invitations.
//!
//! The dispatcher checks each request's privilege before these handlers run.

use bytes::Bytes;
use kdx_proto::msg::chat::{
    ChatDeleted, ChatId, ChatInvitation, ChatInvite, ChatListEntry, ChatRecord, ChatText,
    ChatTopicChanged, ChatUserChange, ChatWindowInfo, DccAddress, JoinChat, SetChatTopic,
};
use kdx_proto::msg::user::UserId;
use kdx_proto::msg::Privilege;
use kdx_proto::{ErrorCode, MessageType};

use super::{invalid, Ctx, Handled, Reply};
use crate::error::Refusal;
use crate::random::random;
use crate::state::{Room, User};
use crate::time;

/// A user may make a private chat while a member of at most this many.
const MAX_PRIVATE_CHATS: usize = 10;

/// The longest 207 Send Chat Text the server forwards; it cuts longer ones.
const MAX_TEXT_PAYLOAD: usize = 0x1000;

/// The longest topic the server keeps.
const MAX_TOPIC: usize = 0x7f;

/// The longest topic setter's nick the server keeps.
const MAX_SETTER: usize = 0x3f;

/// The longest chat name and IRC channel the server keeps.
const MAX_NAME: usize = 0x3f;

/// The longest description and IRC server the server keeps.
const MAX_DESCRIPTION: usize = 0x7f;

/// The session's user; every handler here runs for a logged-in user.
fn requester(ctx: &Ctx<'_>) -> Result<User, Refusal> {
    ctx.user().ok_or(Refusal(ErrorCode::ACCESS_DENIED))
}

/// A random chat ID of at least 2 that no chat has, or the next free one after it.
fn new_chat_id(rooms: &[Room]) -> Result<ChatId, Refusal> {
    let mut id = ChatId(random_u32()?.max(2));
    while rooms.iter().any(|r| r.record.chat_id == id) {
        id = ChatId(id.0.wrapping_add(1).max(2));
    }
    Ok(id)
}

fn random_u32() -> Result<u32, Refusal> {
    match random() {
        Ok(bytes) => Ok(u32::from_be_bytes(bytes)),
        Err(err) => {
            tracing::warn!("no random bytes: {err}");
            Err(Refusal(ErrorCode::UNKNOWN))
        }
    }
}

/// `text` cut to `max` bytes.
fn cut(text: &[u8], max: usize) -> Vec<u8> {
    text[..text.len().min(max)].to_vec()
}

/// Whether an IRC server or channel holds white space or a no-break space.
fn has_space(text: &[u8]) -> bool {
    text.iter()
        .any(|b| matches!(b, b'\t' | b'\n' | 0x0b | b'\r' | b' '))
        || text.windows(2).any(|w| w == b"\xc2\xa0")
}

/// Gives the provider the chats of the chat list after a change.
async fn save(ctx: &Ctx<'_>) -> Result<(), Refusal> {
    let _saving = ctx.state.saving.lock().await;
    let chats = ctx.state.lock().listed_chats();
    ctx.state.providers().chats.save(chats).await?;
    Ok(())
}

/// 200 Create Private Chat.
pub(super) fn create_private(ctx: &Ctx<'_>) -> Handled {
    let policy = &ctx.state.providers().policy;
    let mut inner = ctx.state.lock();
    let joined = inner
        .rooms
        .iter()
        .filter(|r| r.is_private() && r.members.contains(&ctx.user_id))
        .count();
    if joined > MAX_PRIVATE_CHATS {
        return Err(Refusal(ErrorCode::LIMIT));
    }
    let chat_id = new_chat_id(&inner.rooms)?;
    let key = random_u32()?;
    inner.private_chat_number = match inner.private_chat_number {
        999.. => 1,
        n => n + 1,
    };
    let name = policy.private_chat_name(inner.private_chat_number);
    inner.rooms.push(Room {
        record: ChatRecord {
            chat_id,
            key,
            join_classes: u32::MAX,
            send_classes: u32::MAX,
            topic_classes: u32::MAX,
            flags: ChatRecord::PRIVATE,
            name: name.clone(),
            ..ChatRecord::default()
        },
        members: vec![ctx.user_id],
        ..Room::default()
    });
    let info = ChatWindowInfo {
        chat_id,
        key,
        members: vec![ctx.user_id],
        name: name.clone(),
        ..ChatWindowInfo::default()
    };
    inner.reply(
        ctx.user_id,
        MessageType::CREATE_PRIVATE_CHAT_REPLY,
        info.encode()?,
    );
    drop(inner);
    ctx.record(MessageType::CREATE_PRIVATE_CHAT, &name);
    Ok(Reply::Queued)
}

/// 201 Delete Chat.
pub(super) async fn delete(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let chat_id = ChatId::decode(payload).map_err(invalid)?;
    let room = {
        let mut inner = ctx.state.lock();
        let at = inner
            .rooms
            .iter()
            .position(|r| r.record.chat_id == chat_id)
            .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
        if chat_id == ChatId::PUBLIC {
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
        }
        inner.rooms.remove(at)
    };
    let notice = ChatDeleted {
        chat_id,
        user_id: ctx.user_id,
    };
    ctx.state
        .send_each(&room.members, MessageType::CHAT_DELETED, &notice.encode());
    save(ctx).await?;
    ctx.record(MessageType::DELETE_CHAT, &room.record.name);
    Ok(Reply::Success(MessageType::DELETE_CHAT.0))
}

/// 202 Join Chat.
pub(super) fn join(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    let request = JoinChat::decode(payload).map_err(invalid)?;
    let mut inner = ctx.state.lock();
    let room = inner
        .room_mut(request.chat_id)
        .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    let admitted = request.key == room.record.key && user.in_classes(room.record.join_classes);
    if !user.can(Privilege::Override) && !admitted {
        return Err(Refusal(ErrorCode::ACCESS_DENIED));
    }
    if room.members.contains(&ctx.user_id) {
        return Err(Refusal(ErrorCode::EXISTS));
    }
    let others = room.members.clone();
    room.members.push(ctx.user_id);
    let room = room.clone();
    let notice = ChatUserChange {
        chat_id: request.chat_id,
        user_id: ctx.user_id,
        kind: ChatUserChange::JOINED,
        ..ChatUserChange::default()
    };
    let notice = Bytes::copy_from_slice(&notice.encode());
    for other in others {
        inner.notify(other, MessageType::CHAT_USER_JOINED, notice.clone());
    }
    let name = room.record.name.clone();
    let info = ChatWindowInfo {
        time: room.time,
        chat_id: room.record.chat_id,
        key: room.record.key,
        flags: room.record.flags,
        members: room.members,
        name: room.record.name,
        topic: room.topic,
        topic_setter: room.topic_setter,
        irc_server: room.record.irc_server,
        irc_channel: room.record.irc_channel,
        ..ChatWindowInfo::default()
    };
    inner.reply(ctx.user_id, MessageType::CHAT_WINDOW_INFO, info.encode()?);
    drop(inner);
    ctx.record(MessageType::JOIN_CHAT, &name);
    Ok(Reply::Queued)
}

/// 204 Leave Chat; a request the server cannot act on gets no answer.
pub(super) fn leave(ctx: &Ctx<'_>, payload: &[u8]) -> Reply {
    let Ok(chat_id) = ChatId::decode(payload) else {
        return Reply::None;
    };
    let (name, others) = {
        let mut inner = ctx.state.lock();
        let Some(room) = inner.room_mut(chat_id) else {
            return Reply::None;
        };
        let Some(at) = room.members.iter().position(|&m| m == ctx.user_id) else {
            return Reply::None;
        };
        room.members.remove(at);
        let (name, others) = (room.record.name.clone(), room.members.clone());
        if others.is_empty() && room.is_private() {
            inner.rooms.retain(|r| r.record.chat_id != chat_id);
        }
        (name, others)
    };
    let notice = ChatUserChange {
        chat_id,
        user_id: ctx.user_id,
        kind: ChatUserChange::DEPARTED,
        ..ChatUserChange::default()
    };
    ctx.state
        .send_each(&others, MessageType::CHAT_USER_DEPARTED, &notice.encode());
    ctx.record(MessageType::LEAVE_CHAT, &name);
    Reply::None
}

/// 207 Send Chat Text.
///
/// Text for an unknown chat, or from a user outside the chat, goes nowhere.
pub(super) fn send_text(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    if payload.len() <= ChatText::HEADER_LEN {
        return Ok(Reply::None);
    }
    let mut text = ChatText::decode(&payload[..payload.len().min(MAX_TEXT_PAYLOAD)])?;
    let members = {
        let inner = ctx.state.lock();
        let Some(room) = inner.room(text.chat_id) else {
            return Ok(Reply::None);
        };
        if !user.allowed_by_classes(room.record.send_classes) {
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
        }
        if !room.members.contains(&ctx.user_id) {
            return Ok(Reply::None);
        }
        room.members.clone()
    };
    text.user_id = ctx.user_id;
    ctx.state
        .send_each(&members, MessageType::RECEIVE_CHAT_TEXT, &text.encode()?);
    Ok(Reply::None)
}

/// 209 Set Chat Topic.
///
/// A malformed request, an unknown chat, or a user outside the chat changes nothing.
pub(super) fn set_topic(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let user = requester(ctx)?;
    let Ok(request) = SetChatTopic::decode(payload) else {
        return Ok(Reply::None);
    };
    let now = time::now();
    let (members, name, notice) = {
        let mut inner = ctx.state.lock();
        let Some(room) = inner.room_mut(request.chat_id) else {
            return Ok(Reply::None);
        };
        if !user.allowed_by_classes(room.record.topic_classes) {
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
        }
        if !room.members.contains(&ctx.user_id) {
            return Ok(Reply::None);
        }
        room.topic = cut(&request.topic, MAX_TOPIC);
        room.topic_setter = cut(user.nick(), MAX_SETTER);
        room.time = now;
        let notice = ChatTopicChanged {
            time: now,
            chat_id: request.chat_id,
            user_id: ctx.user_id,
            topic: room.topic.clone(),
            nick: room.topic_setter.clone(),
            ..ChatTopicChanged::default()
        };
        (room.members.clone(), room.record.name.clone(), notice)
    };
    ctx.state
        .send_each(&members, MessageType::CHAT_TOPIC_CHANGED, &notice.encode()?);
    ctx.record(MessageType::SET_CHAT_TOPIC, &name);
    Ok(Reply::None)
}

/// 211 Chat Invite.
pub(super) fn invite(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let request = ChatInvite::decode(payload).map_err(invalid)?;
    let (room, invitees) = {
        let inner = ctx.state.lock();
        let room = inner
            .room(request.chat_id)
            .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
        if !room.members.contains(&ctx.user_id) {
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
        }
        let invitees: Vec<UserId> = request
            .user_ids
            .iter()
            .take(ChatInvite::MAX_INVITEES)
            .copied()
            .filter(|id| !room.members.contains(id))
            .collect();
        (room.clone(), invitees)
    };
    ctx.record(MessageType::CHAT_INVITE, &room.record.name);
    let invitation = ChatInvitation {
        chat_id: room.record.chat_id,
        key: room.record.key,
        user_id: ctx.user_id,
        invitee_count: u16::try_from(request.user_ids.len()).unwrap_or(u16::MAX),
        member_count: u16::try_from(room.members.len()).unwrap_or(u16::MAX),
        message: request.message,
        name: room.record.name,
        topic: room.topic,
        ..ChatInvitation::default()
    };
    ctx.state.send_each(
        &invitees,
        MessageType::CHAT_INVITATION,
        &invitation.encode()?,
    );
    Ok(Reply::None)
}

/// 214 Get Chat List.
///
/// A user with Create/Modify Chats sees every chat, private ones too; the
/// others see the chats of the list that their class may join.
pub(super) fn list(ctx: &Ctx<'_>) -> Handled {
    let user = requester(ctx)?;
    let sees_all = user.can(Privilege::CreateModifyChats);
    let entries: Vec<ChatListEntry> = ctx
        .state
        .lock()
        .rooms
        .iter()
        .filter(|r| sees_all || (!r.is_private() && user.in_classes(r.record.join_classes)))
        .map(|r| ChatListEntry {
            chat_id: r.record.chat_id,
            key: r.record.key,
            flags: r.record.flags,
            member_count: u16::try_from(r.members.len()).unwrap_or(u16::MAX),
            name: r.record.name.clone(),
            description: r.record.description.clone(),
            ..ChatListEntry::default()
        })
        .collect();
    ctx.record(MessageType::GET_CHAT_LIST, &[]);
    Ok(Reply::Message(
        MessageType::CHAT_LIST,
        ChatListEntry::encode_list(&entries)?,
    ))
}

/// The record that 217 Create Chat or 220 Set Chat sends, as the server keeps it.
///
/// The server keeps the key, the class bitmaps, the flags, and the strings,
/// each cut to its longest.
fn sent_record(payload: &[u8]) -> Result<ChatRecord, Refusal> {
    let sent = ChatRecord::decode(payload).map_err(invalid)?;
    if sent.name.is_empty() {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    Ok(ChatRecord {
        chat_id: sent.chat_id,
        key: sent.key,
        join_classes: sent.join_classes,
        send_classes: sent.send_classes,
        topic_classes: sent.topic_classes,
        flags: sent.flags,
        name: cut(&sent.name, MAX_NAME),
        description: cut(&sent.description, MAX_DESCRIPTION),
        irc_server: cut(&sent.irc_server, MAX_DESCRIPTION),
        irc_channel: cut(&sent.irc_channel, MAX_NAME),
        ..ChatRecord::default()
    })
}

/// 217 Create Chat.
pub(super) async fn create(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let mut record = sent_record(payload)?;
    if has_space(&record.irc_server) || has_space(&record.irc_channel) {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    let name = record.name.clone();
    {
        let mut inner = ctx.state.lock();
        record.chat_id = new_chat_id(&inner.rooms)?;
        inner.rooms.push(Room {
            record,
            ..Room::default()
        });
    }
    save(ctx).await?;
    ctx.record(MessageType::CREATE_CHAT, &name);
    Ok(Reply::Success(MessageType::CREATE_CHAT.0))
}

/// 218 Get Chat.
pub(super) fn get(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let chat_id = ChatId::decode(payload).map_err(invalid)?;
    let record = ctx
        .state
        .lock()
        .room(chat_id)
        .map(|r| r.record.clone())
        .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    ctx.record(MessageType::GET_CHAT, &record.name);
    Ok(Reply::Message(MessageType::CHAT_INFO, record.encode()?))
}

/// 220 Set Chat.
///
/// An IRC server or channel with white space becomes empty.
pub(super) async fn set(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let mut record = sent_record(payload)?;
    for irc in [&mut record.irc_server, &mut record.irc_channel] {
        if has_space(irc) {
            irc.clear();
        }
    }
    let name = record.name.clone();
    {
        let mut inner = ctx.state.lock();
        let room = inner
            .room_mut(record.chat_id)
            .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
        if room.is_private() {
            return Err(Refusal(ErrorCode::PROTOCOL_BREACH));
        }
        room.record = record;
    }
    save(ctx).await?;
    ctx.record(MessageType::SET_CHAT, &name);
    Ok(Reply::Success(MessageType::SET_CHAT.0))
}

/// 222 Get Chat DCC Addresses.
pub(super) fn dcc_addresses(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let chat_id = ChatId::decode(payload).map_err(invalid)?;
    let members = {
        let inner = ctx.state.lock();
        let room = inner.room(chat_id).ok_or(Refusal(ErrorCode::NOT_FOUND))?;
        if room.record.flags & ChatRecord::VOICE == 0 || !room.members.contains(&ctx.user_id) {
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
        }
        room.members.clone()
    };
    let addresses: Vec<DccAddress> = members
        .into_iter()
        .filter(|&m| m != ctx.user_id)
        .filter_map(|m| ctx.state.user(m))
        .filter(|u| u.record.client_port != 0)
        .map(|u| DccAddress {
            user_id: u.user_id,
            address: format!("{}:{}", u.address.ip().to_canonical(), u.record.client_port)
                .into_bytes(),
            ..DccAddress::default()
        })
        .collect();
    Ok(Reply::Message(
        MessageType::CHAT_DCC_ADDRESSES,
        DccAddress::encode_list(&addresses)?,
    ))
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use kdx_proto::msg::user::UserDeparted;

    use super::*;
    use crate::queue::Outgoing;
    use crate::testing;

    #[test]
    fn a_member_list_has_no_user_whose_departure_came_first() {
        let server = testing::server();
        let state = server.state();
        // Each user comes from their own address, so that no limit refuses them.
        let address = |n: u16| {
            let [high, low] = n.to_be_bytes();
            SocketAddr::from(([10, 0, high, low], 5))
        };
        let log_in = |n| {
            let (user_id, rx, ..) = state.connect(address(n)).unwrap();
            let mut user = state.user(user_id).unwrap();
            user.privileges.insert(Privilege::Override);
            state.log_in(user);
            (user_id, rx)
        };
        let join = JoinChat {
            chat_id: ChatId::PUBLIC,
            ..JoinChat::default()
        };
        let as_user = |user_id| Ctx::new(state, user_id, address(0));
        let (reader, mut rx) = log_in(0);
        std::thread::scope(|s| {
            let leaving = s.spawn(|| {
                for n in 1..=500 {
                    let (user_id, _rx) = log_in(n);
                    super::join(&as_user(user_id), &join.encode()).unwrap();
                    state.remove(user_id);
                }
            });
            while !leaving.is_finished() {
                super::join(&as_user(reader), &join.encode()).unwrap();
                leave(&as_user(reader), &ChatId::PUBLIC.encode());
            }
        });
        let mut departed = Vec::new();
        while let Ok(out) = rx.try_recv() {
            match out {
                Outgoing::Message(MessageType::USER_DEPARTED, payload) => {
                    departed.push(UserDeparted::decode(&payload).unwrap().user_id);
                }
                Outgoing::Reply(_, payload) => {
                    let room = ChatWindowInfo::decode(&payload).unwrap();
                    assert!(room.members.iter().all(|m| !departed.contains(m)));
                }
                _ => {}
            }
        }
        assert_eq!(departed.len(), 500);
    }
}
