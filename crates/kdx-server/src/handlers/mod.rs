//! The request handlers, one module for each area.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use kdx_proto::msg::user::UserId;
use kdx_proto::msg::{EncodeError, FilePath, Payload, Privilege, Status};
use kdx_proto::{ErrorCode, MessageType};

use crate::error::Refusal;
use crate::state::{SharedState, User};

mod accounts;
mod admin;
mod chat;
mod files;
mod folder_access;
mod messages;
mod news;
pub(crate) mod transfers;
mod unserved;
mod user;

/// A handler's answer.
#[derive(Debug)]
pub(crate) enum Reply {
    /// No reply.
    None,
    /// The handler queued the reply itself, with [`Inner::reply`](crate::state::Inner::reply).
    Queued,
    /// A reply of this type.
    Message(MessageType, Vec<u8>),
    /// 1 Status success with this value.
    Success(u32),
}

impl Reply {
    /// A reply with `payload`, of the type that carries it.
    fn of<P: Payload>(payload: &P) -> Result<Self, EncodeError> {
        Ok(Self::Message(P::TYPE, payload.encode()?))
    }
}

pub(crate) type Handled = Result<Reply, Refusal>;

/// One session's view of the server.
pub(crate) struct Ctx<'a> {
    pub state: &'a Arc<SharedState>,
    pub user_id: UserId,
    pub peer: SocketAddr,
    /// History records that wait for the reply to go out.
    records: Mutex<Vec<PendingRecord>>,
}

/// A history record that waits for the reply to go out.
struct PendingRecord {
    user: User,
    kind: MessageType,
    detail: Vec<u8>,
    path: FilePath,
}

impl<'a> Ctx<'a> {
    pub const fn new(state: &'a Arc<SharedState>, user_id: UserId, peer: SocketAddr) -> Self {
        Self {
            state,
            user_id,
            peer,
            records: Mutex::new(Vec::new()),
        }
    }

    /// Adds a history record about the session's user once the reply has gone out.
    pub fn record(&self, kind: MessageType, detail: &[u8]) {
        if let Some(user) = self.user() {
            self.record_as(user, kind, detail);
        }
    }

    /// Adds a history record about the session's user and the file path `path`, once the reply has gone out.
    pub fn record_at(&self, kind: MessageType, detail: &[u8], path: &FilePath) {
        if let Some(user) = self.user() {
            self.push_record(user, kind, detail, path.clone());
        }
    }

    /// Adds a history record about `user`, as the user was then, once the reply has gone out.
    pub fn record_as(&self, user: User, kind: MessageType, detail: &[u8]) {
        self.push_record(user, kind, detail, FilePath::default());
    }

    /// Adds a history record about `user` and the file path `path`, once the reply has gone out.
    pub fn push_record(&self, user: User, kind: MessageType, detail: &[u8], path: FilePath) {
        self.records
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(PendingRecord {
                user,
                kind,
                detail: detail.to_vec(),
                path,
            });
    }

    /// Adds the history records that waited for the reply.
    pub fn flush_records(&self) {
        let records = std::mem::take(&mut *self.records.lock().unwrap_or_else(|e| e.into_inner()));
        for record in records {
            let PendingRecord {
                user,
                kind,
                detail,
                path,
            } = record;
            self.state.record_about_at(&user, kind, &detail, path);
        }
    }

    /// The session's user.
    pub fn user(&self) -> Option<User> {
        self.state.user(self.user_id)
    }

    /// Sends a notification to the session's own user, before the reply.
    pub fn notify(&self, kind: MessageType, payload: impl Into<bytes::Bytes>) {
        self.state.send_to(self.user_id, kind, payload);
    }
}

/// The privileges that allow a request of type `kind`: any one of them, or none if empty.
const fn allowed_by(kind: MessageType) -> &'static [Privilege] {
    use MessageType as T;
    use Privilege as P;
    match kind {
        T::GET_ACCOUNT_CLASS | T::GET_ACCOUNT | T::GET_ACCOUNT_LIST => &[P::ViewAccounts],
        T::SET_ACCOUNT_CLASS | T::DELETE_ACCOUNT | T::SET_ACCOUNT => &[P::ModifyAccounts],
        T::GET_ACCOUNT_CLASS_LIST => &[
            P::ViewFolderAccess,
            P::CreateModifyChats,
            P::ViewAccounts,
            P::CreateModifyNewsgroups,
        ],
        T::CREATE_ACCOUNT => &[P::CreateAccounts],
        T::CHANGE_OWN_PASSWORD => &[P::ChangeOwnPassword],
        T::CREATE_PRIVATE_CHAT => &[P::CreatePrivateChat],
        T::DELETE_CHAT | T::CREATE_CHAT | T::GET_CHAT | T::SET_CHAT => &[P::CreateModifyChats],
        T::JOIN_CHAT | T::GET_CHAT_LIST => &[P::JoinChat],
        T::SEND_CHAT_TEXT => &[P::SendChat],
        T::SET_CHAT_TOPIC => &[P::SetChatTopic],
        T::SEND_PRIVATE_MESSAGE => &[P::SendMessages],
        T::SEND_BROADCAST_MESSAGE => &[P::Broadcast],
        T::OPEN_CONNECTION_MONITOR | T::GET_CONNECTION_MONITOR_INFO | T::GET_USER_INFO => {
            &[P::GetUserInfo]
        }
        T::DISCONNECT_USER => &[P::DisconnectUsers],
        T::GET_SERVER_SETTINGS | T::SET_SERVER_SETTINGS => &[P::ModifyServerSettings],
        T::SHUTDOWN_SERVER => &[P::ShutdownServer],
        T::SERVER_HISTORY_JOIN => &[P::ViewServerHistory],
        T::CREATE_NEWSGROUP | T::DELETE_NEWSGROUP | T::GET_NEWSGROUP | T::SET_NEWSGROUP => {
            &[P::CreateModifyNewsgroups]
        }
        T::GET_NEWSGROUP_LIST | T::GET_NEWS_MESSAGES | T::GET_NEWS_MESSAGE => &[P::ViewNews],
        T::POST_NEWS_MESSAGE => &[P::PostNews],
        T::CREATE_FOLDER => &[P::Upload],
        T::CREATE_ALIAS => &[P::CreateAliases],
        T::MOVE_TO_TRASH => &[P::Delete],
        T::MOVE_FILE_FOLDER => &[P::Move],
        T::EMPTY_TRASH => &[P::EmptyTrash],
        T::CREATE_FOLDER_ACCESS | T::DELETE_FOLDER_ACCESS | T::SET_FOLDER_ACCESS => {
            &[P::ModifyFolderAccess]
        }
        T::GET_FOLDER_ACCESS => &[P::ViewFolderAccess],
        T::SET_VOLUME_INFO => &[P::SeeAllVolumes],
        T::GENERATE_CATALOG => &[P::ModifyServerSettings],
        T::OPEN_PROCESS_MONITOR | T::GET_PROCESS_LIST => &[P::ViewProcesses],
        T::EXIT_TERMINATE_PROCESS => &[P::TerminateProcesses],
        _ => &[],
    }
}

/// The privileges that a request of type `kind` needs besides [`allowed_by`]: all of them.
const fn also_needs(kind: MessageType) -> &'static [Privilege] {
    match kind {
        MessageType::UPGRADE_SERVER_SOFTWARE => {
            &[Privilege::ShutdownServer, Privilege::LaunchPrograms]
        }
        _ => &[],
    }
}

/// Refuses a request that the user has no privilege for.
fn check_privilege(ctx: &Ctx<'_>, kind: MessageType) -> Result<(), Refusal> {
    let (allowed, needed) = (allowed_by(kind), also_needs(kind));
    if allowed.is_empty() && needed.is_empty() {
        return Ok(());
    }
    match ctx.user() {
        Some(user)
            if (allowed.is_empty() || allowed.iter().any(|&p| user.can(p)))
                && needed.iter().all(|&p| user.can(p)) =>
        {
            Ok(())
        }
        _ => Err(Refusal(ErrorCode::ACCESS_DENIED)),
    }
}

/// Handles one request; `None` for a type the server does not know, which gets no reply.
pub(crate) async fn dispatch(ctx: &Ctx<'_>, kind: MessageType, payload: &[u8]) -> Option<Handled> {
    use MessageType as T;
    if let Err(refusal) = check_privilege(ctx, kind) {
        return Some(Err(refusal));
    }
    let handled = match kind {
        T::SET_IDENTITY => user::set_identity(ctx, payload),
        T::PING => Ok(Reply::Message(T::PONG, Vec::new())),
        T::SET_MINI_USER_ICON => user::set_mini_user_icon(ctx, payload),
        T::REQUEST_GREETING => user::resend_greeting(ctx),
        T::GET_EXTRA_SERVER_INFO => user::extra_server_info(ctx),
        T::GET_MY_ADDRESS => user::my_address(ctx),
        T::OPEN_CONNECTION_MONITOR => Ok(admin::open_monitor(ctx)),
        T::CLOSE_CONNECTION_MONITOR => Ok(admin::close_monitor(ctx)),
        T::GET_CONNECTION_MONITOR_INFO => admin::monitor_info(ctx).await,
        T::DISCONNECT_USER => admin::disconnect(ctx, payload).await,
        T::GET_USER_INFO => admin::user_info(ctx, payload).await,
        T::GET_SERVER_SETTINGS => admin::get_settings(ctx),
        T::SET_SERVER_SETTINGS => admin::set_settings(ctx, payload).await,
        T::SHUTDOWN_SERVER => admin::shutdown(ctx, payload),
        T::UPGRADE_SERVER_SOFTWARE => admin::upgrade(),
        T::SERVER_HISTORY_JOIN => admin::join_history(ctx),
        T::SERVER_HISTORY_LEAVE => Ok(admin::leave_history(ctx)),
        T::REGISTRATION_NOTICE => user::registration(ctx, payload),
        T::GET_ACCOUNT_CLASS => accounts::get_class(ctx, payload).await,
        T::SET_ACCOUNT_CLASS => accounts::set_class(ctx, payload).await,
        T::GET_ACCOUNT_CLASS_LIST => accounts::class_list(ctx).await,
        T::CREATE_ACCOUNT => accounts::create(ctx, payload).await,
        T::DELETE_ACCOUNT => accounts::delete(ctx, payload).await,
        T::GET_ACCOUNT => accounts::get(ctx, payload).await,
        T::SET_ACCOUNT => accounts::set(ctx, payload).await,
        T::GET_ACCOUNT_LIST => accounts::list(ctx).await,
        T::CHANGE_OWN_PASSWORD => accounts::change_own_password(ctx, payload).await,
        T::CREATE_PRIVATE_CHAT => chat::create_private(ctx),
        T::DELETE_CHAT => chat::delete(ctx, payload).await,
        T::JOIN_CHAT => chat::join(ctx, payload),
        T::LEAVE_CHAT => Ok(chat::leave(ctx, payload)),
        T::SEND_CHAT_TEXT => chat::send_text(ctx, payload),
        T::SET_CHAT_TOPIC => chat::set_topic(ctx, payload),
        T::CHAT_INVITE => chat::invite(ctx, payload),
        T::GET_CHAT_LIST => chat::list(ctx),
        T::CREATE_CHAT => chat::create(ctx, payload).await,
        T::GET_CHAT => chat::get(ctx, payload),
        T::SET_CHAT => chat::set(ctx, payload).await,
        T::GET_CHAT_DCC_ADDRESSES => chat::dcc_addresses(ctx, payload),
        T::SEND_PRIVATE_MESSAGE => messages::send_private(ctx, payload),
        T::SEND_BROADCAST_MESSAGE => messages::broadcast(ctx, payload),
        T::CREATE_NEWSGROUP => news::create(ctx, payload).await,
        T::DELETE_NEWSGROUP => news::delete(ctx, payload).await,
        T::GET_NEWSGROUP => news::get(ctx, payload),
        T::SET_NEWSGROUP => news::set(ctx, payload).await,
        T::GET_NEWSGROUP_LIST => news::list(ctx),
        T::GET_NEWS_MESSAGES => news::messages(ctx, payload),
        T::GET_NEWS_MESSAGE => news::message(ctx, payload),
        T::POST_NEWS_MESSAGE => news::post(ctx, payload).await,
        T::DELETE_NEWS_MESSAGE => news::delete_message(ctx, payload).await,
        T::GET_FILE_LIST => files::list(ctx, payload).await,
        T::CREATE_FOLDER => files::create_folder(ctx, payload).await,
        T::CREATE_ALIAS => files::create_alias(ctx, payload).await,
        T::MOVE_TO_TRASH => files::move_to_trash(ctx, payload).await,
        T::MOVE_FILE_FOLDER => files::move_items(ctx, payload).await,
        T::GET_FILE_FOLDER_INFO => files::info(ctx, payload).await,
        T::SET_FILE_FOLDER_INFO => files::set_info(ctx, payload).await,
        T::LAUNCH_FILE => Err(Refusal(ErrorCode::ACCESS_DENIED)),
        T::EMPTY_TRASH => files::empty_trash(ctx).await,
        T::SET_VOLUME_INFO => unserved::set_volume_info(payload),
        T::GENERATE_CATALOG => unserved::generate_catalog(payload),
        T::FILE_SEARCH => unserved::file_search(payload),
        T::CREATE_FOLDER_ACCESS => folder_access::create(ctx, payload).await,
        T::DELETE_FOLDER_ACCESS => folder_access::delete(ctx, payload).await,
        T::GET_FOLDER_ACCESS => folder_access::get(ctx, payload),
        T::SET_FOLDER_ACCESS => folder_access::set(ctx, payload).await,
        T::GET_FOLDER_ACCESS_LIST => folder_access::list(ctx, payload),
        T::OPEN_PROCESS_MONITOR | T::GET_PROCESS_LIST => unserved::process_list(),
        T::CLOSE_PROCESS_MONITOR => Ok(Reply::None),
        T::EXIT_TERMINATE_PROCESS => unserved::terminate_process(payload),
        _ => {
            tracing::debug!("{}: ignored {kind}", ctx.peer);
            return None;
        }
    };
    Some(handled)
}

/// Refuses a malformed request with 0x10002, as most handlers do.
pub(crate) fn invalid<E>(_: E) -> Refusal {
    Refusal(ErrorCode::INVALID_VALUE)
}

/// The payload of 1 Status success with `value`.
pub(crate) fn success(value: u32) -> Vec<u8> {
    Status::Success { value }.encode()
}

/// The payload of 1 Status error for a request of type `request`.
pub(crate) fn error(code: ErrorCode, request: MessageType) -> Vec<u8> {
    Status::Error {
        code,
        request,
        module: 0,
        line: 0,
        extra: 0,
        ignored: 0,
    }
    .encode()
}
