//! Administration: the connection monitor, disconnects, user info, settings, shutdown, and the history.
//!
//! The dispatcher checks each request's privilege before these handlers run.

use std::time::Duration;

use kdx_proto::msg::admin::{
    DisconnectMessage, DisconnectUser, HistoryList, MonitoredConnection, ShutdownServer,
};
use kdx_proto::msg::server_info::{AddressRule, ServerSettings};
use kdx_proto::msg::user_info::{GetUserInfo, UserInfo, UserTransfer};
use kdx_proto::msg::Privilege;
use kdx_proto::{ErrorCode, MessageType};

use super::{invalid, Ctx, Handled, Reply};
use crate::error::{Causes, Refusal};
use crate::event::ServerEvent;
use crate::state::{TransferView, User};
use crate::time;

/// What the server shows for the login, account and class of a connection that has not logged in.
const NOT_LOGGED_IN: &[u8] = b"(not logged in)";

/// What the server shows for an account or class it cannot find.
const UNKNOWN: &[u8] = b"?";

/// How long the server waits after 174 Shutdown Server before it closes every connection.
pub(crate) const SHUTDOWN_DELAY: Duration = Duration::from_secs(5);

/// 140 Open Connection Monitor.
pub(super) fn open_monitor(ctx: &Ctx<'_>) -> Reply {
    if ctx.state.set_monitoring(ctx.user_id, true) {
        ctx.record(MessageType::OPEN_CONNECTION_MONITOR, &[]);
    }
    Reply::None
}

/// 141 Close Connection Monitor.
pub(super) fn close_monitor(ctx: &Ctx<'_>) -> Reply {
    if ctx.state.set_monitoring(ctx.user_id, false) {
        ctx.record(MessageType::CLOSE_CONNECTION_MONITOR, &[]);
    }
    Reply::None
}

/// 142 Get Connection Monitor Info: one record for each connection in the user list,
/// each followed by one for each of its transfer connections.
pub(super) async fn monitor_info(ctx: &Ctx<'_>) -> Handled {
    if !ctx.state.is_monitoring(ctx.user_id) {
        return Err(Refusal(ErrorCode::PROTOCOL_BREACH));
    }
    let now = time::now();
    let accounts = &ctx.state.providers().accounts;
    let mut records = Vec::new();
    for (user, transfers) in ctx.state.users_with_transfers() {
        let (login, class_name) = if user.logged_in {
            let class = accounts.class(user.class_index).await?;
            let name = class.map_or_else(|| UNKNOWN.to_vec(), |c| c.name);
            (user.login.clone(), name)
        } else {
            (NOT_LOGGED_IN.to_vec(), NOT_LOGGED_IN.to_vec())
        };
        let connection = MonitoredConnection {
            user_id: user.user_id,
            login_time: time::kdx_time(user.connected),
            last_active: time::kdx_time(user.active),
            now,
            class_index: user.class_index,
            nick: short(&user.record.nick),
            login: short(&login),
            class_name: short(&class_name),
            address: short(user.address.to_string().as_bytes()),
            ..MonitoredConnection::default()
        };
        let transfers: Vec<_> = transfers
            .into_iter()
            .map(|transfer| MonitoredConnection {
                transfer_id: transfer.transfer_id,
                login_time: time::kdx_time(transfer.connected),
                last_active: 0,
                bytes_done: transfer.done,
                bytes_total: transfer.total,
                rate: transfer.rate,
                seconds_left: transfer.seconds_left,
                speed_limit: transfer.speed_limit,
                request_type: transfer.request.unwrap_or(MessageType(0)),
                address: short(transfer.address.to_string().as_bytes()),
                path: transfer.path,
                ..connection.clone()
            })
            .collect();
        records.push(connection);
        records.extend(transfers);
    }
    Ok(Reply::Message(
        MessageType::CONNECTION_MONITOR_INFO,
        MonitoredConnection::encode_list(&records)?,
    ))
}

/// 150 Disconnect User.
///
/// A ban adds a deny rule for the target's IP address to the settings. The
/// target gets 151 Disconnect Message, unless the request is silent or the
/// target has not logged in: then the connection closes at once.
pub(super) async fn disconnect(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let request = DisconnectUser::decode(payload).map_err(invalid)?;
    let requester = ctx.user().ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    let target = ctx
        .state
        .user(request.user_id)
        .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    if target.can(Privilege::CannotBeDisconnected)
        && !requester.can(Privilege::Override)
        && target.login != requester.login
    {
        return Err(Refusal(ErrorCode::ACCESS_DENIED));
    }
    let ban_seconds = request.ban_seconds.min(DisconnectUser::MAX_BAN_SECONDS);
    if ban_seconds != 0 {
        if !requester.can(Privilege::BanUsers) {
            return Err(Refusal(ErrorCode::ACCESS_DENIED));
        }
        ban(ctx, &requester, &target, ban_seconds).await;
    }
    let notify = request.options & DisconnectUser::SILENT == 0 && target.logged_in;
    if notify {
        let notice = DisconnectMessage {
            user_id: requester.user_id,
            flags: if ban_seconds != 0 {
                DisconnectMessage::BANNED
            } else {
                0
            },
            message: request.message,
            name: requester.record.nick.clone(),
            ..DisconnectMessage::default()
        };
        ctx.state.send_to(
            target.user_id,
            MessageType::DISCONNECT_MESSAGE,
            notice.encode()?,
        );
    }
    if notify {
        ctx.record(MessageType::DISCONNECT_USER, &target.record.nick);
        ctx.state.close(target.user_id);
    } else {
        // Before the target's 185 Disconnected.
        ctx.state.record(
            ctx.user_id,
            MessageType::DISCONNECT_USER,
            &target.record.nick,
        );
        ctx.state.drop_connection(target.user_id);
    }
    if target.user_id == ctx.user_id {
        Ok(Reply::None)
    } else {
        Ok(Reply::Success(MessageType::DISCONNECT_USER.0))
    }
}

/// Adds the deny rule of a ban to the settings, and keeps them.
async fn ban(ctx: &Ctx<'_>, requester: &User, target: &User, seconds: u32) {
    let mut address = target.address.ip().to_string().into_bytes();
    address.truncate(0x7f);
    let mut comments = b"\nBanned by ".to_vec();
    comments.extend_from_slice(&requester.record.nick);
    comments.extend_from_slice(b" (");
    comments.extend_from_slice(&requester.login);
    comments.extend_from_slice(b").");
    comments.truncate(0xff);
    let rule = AddressRule {
        expires: time::now() + u64::from(seconds) * 1000,
        address,
        name: target.record.nick.clone(),
        comments,
        ..AddressRule::default()
    };
    ctx.state.add_rule(rule).await;
}

/// 152 Get User Info.
pub(super) async fn user_info(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let request = GetUserInfo::decode(payload).map_err(invalid)?;
    let user = ctx
        .state
        .user(request.user_id)
        .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    let (account_name, login, class_name) = if user.logged_in {
        let accounts = &ctx.state.providers().accounts;
        match accounts.account(&user.login).await? {
            Some(account) => {
                let class = accounts.class(account.class_index).await?;
                let class_name = class.map_or_else(|| UNKNOWN.to_vec(), |c| c.name);
                (account.name, user.login.clone(), class_name)
            }
            None => (UNKNOWN.to_vec(), user.login.clone(), UNKNOWN.to_vec()),
        }
    } else {
        let n = NOT_LOGGED_IN.to_vec();
        (n.clone(), n.clone(), n)
    };
    let info = UserInfo {
        user_id: user.user_id,
        login_time: time::kdx_time(user.connected),
        last_active: time::kdx_time(user.active),
        now: time::now(),
        address: short(user.address.to_string().as_bytes()),
        nick: short(&user.record.nick),
        info: short(&user.record.info),
        account_name: short(&account_name),
        login: short(&login),
        class_name: short(&class_name),
        transfers: ctx
            .state
            .transfers(user.user_id)
            .into_iter()
            .filter_map(user_transfer)
            .collect(),
        ..UserInfo::default()
    };
    let payload = info.encode()?;
    ctx.record(MessageType::GET_USER_INFO, &user.record.nick);
    Ok(Reply::Message(MessageType::USER_INFO, payload))
}

/// A transfer as 153 User Info shows it, if it is a download, an upload, or none.
fn user_transfer(transfer: TransferView) -> Option<UserTransfer> {
    let flags = match transfer.request {
        None | Some(MessageType::DOWNLOAD_FILE) => 0,
        Some(MessageType::UPLOAD_FILE) => UserTransfer::UPLOAD,
        Some(_) => return None,
    };
    Some(UserTransfer {
        bytes_done: transfer.done,
        bytes_total: transfer.total,
        rate: transfer.rate,
        seconds_left: transfer.seconds_left,
        flags,
        path: transfer.path,
        ..UserTransfer::default()
    })
}

/// `text` cut to the 0xff bytes that a string of 143 Connection Monitor Info or 153 User Info can hold.
fn short(text: &[u8]) -> Vec<u8> {
    text[..text.len().min(0xff)].to_vec()
}

/// 170 Get Server Settings, after the expired bans are dropped.
pub(super) fn get_settings(ctx: &Ctx<'_>) -> Handled {
    let now = time::now();
    let config = ctx.state.update_config(|c| {
        c.address_rules
            .retain(|r| r.expires == 0 || r.expires >= now);
    });
    let blob = config.to_settings().encode()?;
    ctx.record(MessageType::GET_SERVER_SETTINGS, &[]);
    Ok(Reply::Message(MessageType::SERVER_SETTINGS_INFO, blob))
}

/// 172 Set Server Settings.
///
/// A blob that does not decode, or whose version is not 1, changes nothing,
/// but the server still keeps its settings and replies.
pub(super) async fn set_settings(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let settings = ServerSettings::decode(payload)
        .ok()
        .filter(|s| s.version == 1);
    let saving = ctx.state.saving.lock().await;
    let config = ctx.state.update_config(|c| {
        if let Some(settings) = &settings {
            c.apply(settings);
        }
    });
    if let Err(err) = ctx.state.providers().settings.save(&config).await {
        tracing::warn!("{}: can't keep the settings: {}", ctx.peer, Causes(&err));
    }
    drop(saving);
    ctx.state.apply_speed_limits(None);
    ctx.record(MessageType::SET_SERVER_SETTINGS, &[]);
    Ok(Reply::Message(
        MessageType::SET_SERVER_SETTINGS_DONE,
        Vec::new(),
    ))
}

/// 174 Shutdown Server.
///
/// Every user gets 151 Disconnect Message, the server stops taking new
/// connections, and it closes every connection 5 seconds later, or as soon
/// as the last one closes. The application decides what the mode asks of the
/// computer.
pub(super) fn shutdown(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let request = ShutdownServer::decode(payload).map_err(invalid)?;
    if request.mode & 7 == 0 {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    let requester = ctx.user().ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    let mut message = request.message;
    message.truncate(ShutdownServer::MAX_MESSAGE_LEN);
    let notice = DisconnectMessage {
        user_id: requester.user_id,
        flags: DisconnectMessage::SHUTDOWN,
        message,
        name: requester.record.nick.clone(),
        ..DisconnectMessage::default()
    };
    ctx.state
        .send_all(MessageType::DISCONNECT_MESSAGE, &notice.encode()?, None);
    ctx.state.lock().shutdown_mode = request.mode;
    ctx.state.stop_listening();
    ctx.state.emit(ServerEvent::ShuttingDown {
        user_id: requester.user_id,
        mode: request.mode,
    });
    let state = ctx.state.clone();
    tokio::spawn(async move {
        tokio::time::sleep(SHUTDOWN_DELAY).await;
        state.shutdown();
    });
    ctx.record(MessageType::SHUTDOWN_SERVER, &[]);
    Ok(Reply::None)
}

/// 175 Upgrade Server Software, which this server refuses as Server 1.620 does without a new program.
pub(super) const fn upgrade() -> Handled {
    Err(Refusal(ErrorCode::FILE_MISSING))
}

/// 180 Server History Join.
pub(super) fn join_history(ctx: &Ctx<'_>) -> Handled {
    if ctx.state.lock().history.members.contains(&ctx.user_id) {
        return Err(Refusal(ErrorCode::EXISTS));
    }
    ctx.state
        .record(ctx.user_id, MessageType::SERVER_HISTORY_JOIN, &[]);
    let mut inner = ctx.state.lock();
    inner.history.members.push(ctx.user_id);
    let list = HistoryList {
        records: inner.history.records(),
        ..HistoryList::default()
    };
    inner.reply(
        ctx.user_id,
        MessageType::SERVER_HISTORY_JOIN_REPLY,
        list.encode()?,
    );
    Ok(Reply::Queued)
}

/// 182 Server History Leave.
pub(super) fn leave_history(ctx: &Ctx<'_>) -> Reply {
    let mut inner = ctx.state.lock();
    let before = inner.history.members.len();
    inner.history.members.retain(|&m| m != ctx.user_id);
    let left = inner.history.members.len() != before;
    drop(inner);
    if left {
        ctx.state
            .record(ctx.user_id, MessageType::SERVER_HISTORY_LEAVE, &[]);
    }
    Reply::None
}

#[cfg(test)]
mod tests {
    use kdx_proto::msg::FilePath;
    use tokio::time::Instant;

    use super::*;
    use crate::closing::GRACE;
    use crate::limits::Rejection;
    use crate::queue::Outgoing;
    use crate::state::Progress;
    use crate::testing::{self, TestClient};
    use crate::ServerConfig;

    #[test]
    fn the_history_reaches_a_new_member_before_a_later_record() {
        let server = testing::server();
        let state = server.state();
        let address = "192.0.2.1:5".parse().unwrap();
        let (user_id, mut rx, ..) = state.connect(address).unwrap();
        state.log_in(state.user(user_id).unwrap());
        join_history(&Ctx::new(state, user_id, address)).unwrap();
        state.record(user_id, MessageType::GET_USER_INFO, &[]);
        let mut kinds = Vec::new();
        while let Ok(Outgoing::Message(kind, _) | Outgoing::Reply(kind, _)) = rx.try_recv() {
            kinds.push(kind);
        }
        assert_eq!(
            kinds,
            [
                MessageType::SERVER_HISTORY_JOIN_REPLY,
                MessageType::SERVER_HISTORY_ADDED
            ]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_ban_holds_for_an_address_from_a_dual_stack_listener() {
        const MAPPED: &str = "[::ffff:192.0.2.9]:5";
        let server = testing::server();
        let mut events = server.state().subscribe();
        let mut admin = TestClient::login(&server, b"admin").await;
        let target = TestClient::login_from(MAPPED, &server, b"guest").await;
        let request = DisconnectUser {
            user_id: target.user_id,
            ban_seconds: 60,
            ..DisconnectUser::default()
        };
        admin
            .request(MessageType::DISCONNECT_USER, &request.encode().unwrap())
            .await;
        target.serving.await.unwrap();
        let (_ours, theirs) = tokio::io::duplex(1);
        server.serve(theirs, MAPPED.parse().unwrap()).await;
        let mut last = None;
        while let Ok(event) = events.try_recv() {
            last = Some(event);
        }
        assert!(matches!(
            last,
            Some(ServerEvent::Rejected {
                reason: Rejection::Banned,
                ..
            })
        ));
    }

    #[tokio::test]
    async fn a_running_download_gets_the_new_total_speed_limit() {
        let server = testing::server();
        let admin = TestClient::login(&server, b"admin").await;
        let state = server.state();
        let address = state.user(admin.user_id).unwrap().address;
        state.update_user(admin.user_id, |u| {
            u.privileges.remove(Privilege::IgnoreSpeedLimits);
        });
        let (own, ..) = state.connect(address).unwrap();
        assert!(state.attach(own, admin.user_id));
        assert!(state.start_download(
            admin.user_id,
            own,
            false,
            &FilePath::default(),
            Progress::default()
        ));
        let ctx = Ctx::new(state, admin.user_id, address);
        for total in [0x5000, 0] {
            let config = ServerConfig {
                speed_limit: total,
                ..ServerConfig::default()
            };
            let settings = config.to_settings().encode().unwrap();
            set_settings(&ctx, &settings).await.unwrap();
            assert_eq!(state.download_limit(own), total);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_silent_disconnect_does_not_wait_for_a_client_that_does_not_read() {
        for (options, delay) in [(DisconnectUser::SILENT, Duration::ZERO), (0, GRACE)] {
            let server = testing::server();
            let mut admin = TestClient::login(&server, b"admin").await;
            let target = TestClient::login(&server, b"guest").await;
            for _ in 0..100 {
                server.state().send_to(
                    target.user_id,
                    MessageType::RCV_BROADCAST_MESSAGE,
                    vec![0; 0x100],
                );
            }
            let request = DisconnectUser {
                user_id: target.user_id,
                options,
                ..DisconnectUser::default()
            };
            let start = Instant::now();
            admin
                .send(MessageType::DISCONNECT_USER, &request.encode().unwrap())
                .await;
            target.serving.await.unwrap();
            assert_eq!(start.elapsed(), delay);
        }
    }
}
