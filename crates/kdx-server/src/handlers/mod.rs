//! The request handlers, one module for each area.

use std::net::SocketAddr;
use std::sync::Arc;

use kdx_proto::msg::{Privilege, Status};
use kdx_proto::MessageType;

use crate::error::{code, Refusal};
use crate::state::{SharedState, User};

mod accounts;
mod user;

/// A handler's answer.
#[derive(Debug)]
pub(crate) enum Reply {
    /// No reply.
    None,
    /// A reply of this type.
    Message(MessageType, Vec<u8>),
    /// 1 Status success with this value.
    Success(u32),
}

pub(crate) type Handled = Result<Reply, Refusal>;

/// One session's view of the server.
pub(crate) struct Ctx<'a> {
    pub state: &'a Arc<SharedState>,
    pub user_id: u32,
    pub peer: SocketAddr,
}

impl Ctx<'_> {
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
        _ => &[],
    }
}

/// Refuses a request that the user has no privilege for, before its handler runs.
fn check_privilege(ctx: &Ctx<'_>, kind: MessageType) -> Result<(), Refusal> {
    let allowed = allowed_by(kind);
    if allowed.is_empty() {
        return Ok(());
    }
    match ctx.user() {
        Some(user) if allowed.iter().any(|&p| user.can(p)) => Ok(()),
        _ => Err(Refusal(code::ACCESS_DENIED)),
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
        T::UNNAMED_118 => user::registration(ctx, payload),
        T::GET_ACCOUNT_CLASS => accounts::get_class(ctx, payload).await,
        T::SET_ACCOUNT_CLASS => accounts::set_class(ctx, payload).await,
        T::GET_ACCOUNT_CLASS_LIST => accounts::class_list(ctx).await,
        T::CREATE_ACCOUNT => accounts::create(ctx, payload).await,
        T::DELETE_ACCOUNT => accounts::delete(ctx, payload).await,
        T::GET_ACCOUNT => accounts::get(ctx, payload).await,
        T::SET_ACCOUNT => accounts::set(ctx, payload).await,
        T::GET_ACCOUNT_LIST => accounts::list(ctx).await,
        T::CHANGE_OWN_PASSWORD => accounts::change_own_password(ctx, payload).await,
        _ => {
            tracing::debug!("{}: ignored {kind}", ctx.peer);
            return None;
        }
    };
    Some(handled)
}

/// The payload of 1 Status success with `value`.
pub(crate) fn success(value: u32) -> Vec<u8> {
    Status::Success { value }.encode()
}

/// The payload of 1 Status error for a request of type `request`.
pub(crate) fn error(code: u32, request: MessageType) -> Vec<u8> {
    Status::Error {
        code,
        request,
        module: 0,
        line: 0,
        extra: 0,
        value_14: 0,
    }
    .encode()
}
