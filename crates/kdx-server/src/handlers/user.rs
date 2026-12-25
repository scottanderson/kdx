//! Session messages: identity, server info, the greeting, and addresses.

use kdx_proto::msg::admin::{ExtraServerInfo, YourAddress};
use kdx_proto::msg::server_info::{ServerGreeting, ServerInfo};
use kdx_proto::msg::user::{MiniUserIcon, MiniUserIconChanged, RegistrationNotice};
use kdx_proto::msg::{Privilege, UserRecord};
use kdx_proto::MessageType;

use super::{Ctx, Handled, Reply};
use crate::event::ServerEvent;
use crate::state::{Registration, User};
use crate::text;
use crate::time;

/// The longest info text the server keeps.
const MAX_INFO: usize = 0x7f;

/// The flag bit that a client sets in its own record.
const CLIENT_FLAGS: u8 = 0x04;

/// The flag bit that marks a record whose info ended with the hidden marker.
const MARKER_FLAG: u8 = 0x02;

/// The length of the hidden marker at the end of the info text.
const MARKER_LEN: usize = 0x17;

/// 100 Set Identity.
///
/// A payload that does not decode, or whose icon is too long, is ignored.
pub(super) fn set_identity(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let Ok((sent, _)) = UserRecord::decode(payload) else {
        return Ok(Reply::None);
    };
    if sent.icon.len() > UserRecord::MAX_ICON_LEN {
        return Ok(Reply::None);
    }
    let Some(before) = ctx.user() else {
        return Ok(Reply::None);
    };
    let renamed = !sent.nick.is_empty() && before.can(Privilege::UseAnyName);
    if renamed {
        ctx.state.set_nick(ctx.user_id, &sent.nick);
    }
    let (info, marked) = strip_marker(text::filter(&sent.info, MAX_INFO));
    let has_icon = !sent.icon.is_empty();
    let Some(user) = ctx.state.update_user(ctx.user_id, |u| {
        let r = &mut u.record;
        r.text_color = sent.text_color;
        r.background_color = sent.background_color;
        r.flags = (r.flags & !(CLIENT_FLAGS | MARKER_FLAG))
            | (sent.flags & CLIENT_FLAGS)
            | if marked { MARKER_FLAG } else { 0 };
        r.status = sent.status;
        r.client_port = sent.client_port;
        if has_icon {
            r.icon = sent.icon;
        }
        r.info = info;
        u.identified = true;
    }) else {
        return Ok(Reply::None);
    };

    if !before.identified {
        send_login_messages(ctx, &user)?;
    }
    let mut record = user.record.clone();
    if !has_icon {
        record.icon.clear();
    }
    let encoded = UserRecord::encode_list(&[record.clone()])?;
    if before.identified {
        let detail = if renamed { user.nick() } else { &[] };
        ctx.record_as(before.clone(), MessageType::SET_IDENTITY, detail);
        ctx.state
            .send_all(MessageType::USER_CHANGED, &encoded, None);
        ctx.state.emit(ServerEvent::UserChanged {
            user_id: ctx.user_id,
            nick: record.nick,
        });
    } else {
        ctx.state
            .send_all(MessageType::USER_JOINED, &encoded, Some(ctx.user_id));
        ctx.record(MessageType::HISTORY_LOGIN, &[]);
        ctx.state.emit(ServerEvent::UserJoined {
            user_id: ctx.user_id,
            nick: record.nick,
        });
    }
    Ok(Reply::None)
}

/// Info text without the hidden marker at its end, and whether it had one.
///
/// The marker is the last [`MARKER_LEN`] bytes: they end with 0xac, and
/// their FNV-1 hash from the seed 0x496c is 0x9652a79d.
fn strip_marker(mut info: Vec<u8>) -> (Vec<u8>, bool) {
    let Some(start) = info.len().checked_sub(MARKER_LEN) else {
        return (info, false);
    };
    let tail = &info[start..];
    let hash = tail.iter().fold(0x496c_u32, |hash, &byte| {
        hash.wrapping_mul(0x0100_0193) ^ u32::from(byte)
    });
    let marked = tail.last() == Some(&0xac) && hash == 0x9652_a79d;
    if marked {
        info.truncate(start);
    }
    (info, marked)
}

/// What a user gets after their first 100 Set Identity, before the others get 103 User Joined.
fn send_login_messages(ctx: &Ctx<'_>, user: &User) -> Handled {
    let users = UserRecord::encode_list(&ctx.state.user_records())?;
    ctx.notify(MessageType::USER_LIST, users);
    ctx.notify(MessageType::SERVER_INFO, server_info(ctx, user).encode()?);
    let config = ctx.state.config();
    if !config.greeting.is_empty()
        && config.greeting_enabled
        && !user.can(Privilege::DontShowGreeting)
    {
        let greeting = ServerGreeting {
            text: config.greeting,
            ..ServerGreeting::default()
        };
        ctx.notify(MessageType::SERVER_GREETING, greeting.encode());
    }
    if !config.icon.is_empty() {
        ctx.notify(MessageType::SERVER_ICON, config.icon);
    }
    if user.can(Privilege::JoinChat) && user.can(Privilege::JoinChatOnConnect) {
        ctx.notify(MessageType::MUST_JOIN_CHAT, Vec::new());
    }
    Ok(Reply::None)
}

fn server_info(ctx: &Ctx<'_>, user: &User) -> ServerInfo {
    let config = ctx.state.config();
    ServerInfo {
        session_key: user.session_key.0,
        file_transfer_port: u32::from(config.file_transfer_port),
        user_id: user.user_id,
        version: ctx.state.providers().policy.version(),
        can_modify_settings: u16::from(user.can(Privilege::ModifyServerSettings)),
        name: config.name,
        description: config.description,
        address: config.address,
        ..ServerInfo::default()
    }
}

/// 110 Set Mini User Icon.
///
/// A payload under 4 bytes is ignored, and so is a value that does not change.
pub(super) fn set_mini_user_icon(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let Ok(icon) = MiniUserIcon::decode(payload) else {
        return Ok(Reply::None);
    };
    let mut changed = false;
    ctx.state.update_user(ctx.user_id, |u| {
        changed = u.record.status != icon.status;
        u.record.status = icon.status;
    });
    if changed {
        let notice = MiniUserIconChanged {
            user_id: ctx.user_id,
            icon: MiniUserIcon {
                status: icon.status,
                ..MiniUserIcon::default()
            },
        };
        ctx.state
            .send_all(MessageType::MINI_USER_ICON_CHANGED, &notice.encode(), None);
    }
    Ok(Reply::None)
}

/// 112, which asks for 107 Server Greeting again.
pub(super) fn resend_greeting(ctx: &Ctx<'_>) -> Handled {
    let config = ctx.state.config();
    let policy = &ctx.state.providers().policy;
    let text = if config.greeting.is_empty() {
        policy.no_greeting().to_vec()
    } else if !config.greeting_enabled {
        policy.greeting_disabled().to_vec()
    } else {
        config.greeting
    };
    let greeting = ServerGreeting {
        text,
        ..ServerGreeting::default()
    };
    ctx.notify(MessageType::SERVER_GREETING, greeting.encode());
    Ok(Reply::None)
}

/// 113 Get Extra Server Info.
pub(super) fn extra_server_info(ctx: &Ctx<'_>) -> Handled {
    let mut os = ctx.state.providers().policy.os();
    os.name.truncate(0x7f);
    let started = ctx.state.started();
    let uptime = started.elapsed().unwrap_or_default().as_secs();
    let info = ExtraServerInfo {
        start_time: time::kdx_time(started),
        now: time::now(),
        uptime: u32::try_from(uptime).unwrap_or(u32::MAX),
        os_kind: os.kind,
        os_version: os.version,
        os: os.name,
        ..ExtraServerInfo::default()
    };
    Ok(Reply::Message(
        MessageType::EXTRA_SERVER_INFO,
        info.encode()?,
    ))
}

/// 115 Get My Address.
pub(super) fn my_address(ctx: &Ctx<'_>) -> Handled {
    let text = format!("{}:{}", ctx.peer.ip(), ctx.peer.port());
    let address = YourAddress(text.into_bytes());
    Ok(Reply::Message(MessageType::YOUR_ADDRESS, address.encode()?))
}

/// 118, the client's registration; a payload under 4 bytes is ignored.
pub(super) fn registration(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    if let Ok(notice) = RegistrationNotice::decode(payload) {
        ctx.state.update_user(ctx.user_id, |u| {
            u.registration = if notice.value == 0 {
                Registration::Unregistered
            } else {
                Registration::Registered
            };
        });
    }
    Ok(Reply::None)
}
