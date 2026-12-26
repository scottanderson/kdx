//! The request handlers, one module for each area.

use std::net::SocketAddr;
use std::sync::Arc;

use kdx_proto::msg::Status;
use kdx_proto::MessageType;

use crate::error::Refusal;
use crate::state::{SharedState, User};

mod user;

/// A handler's answer.
#[derive(Debug)]
pub(crate) enum Reply {
    /// No reply.
    None,
    /// A reply of this type.
    Message(MessageType, Vec<u8>),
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

/// Handles one request; `None` for a type the server does not know, which gets no reply.
pub(crate) async fn dispatch(ctx: &Ctx<'_>, kind: MessageType, payload: &[u8]) -> Option<Handled> {
    use MessageType as T;
    let handled = match kind {
        T::SET_IDENTITY => user::set_identity(ctx, payload),
        T::PING => Ok(Reply::Message(T::PONG, Vec::new())),
        T::SET_MINI_USER_ICON => user::set_mini_user_icon(ctx, payload),
        T::REQUEST_GREETING => user::resend_greeting(ctx),
        T::GET_EXTRA_SERVER_INFO => user::extra_server_info(ctx),
        T::GET_MY_ADDRESS => user::my_address(ctx),
        T::UNNAMED_118 => user::registration(ctx, payload),
        _ => {
            tracing::debug!("{}: ignored {kind}", ctx.peer);
            return None;
        }
    };
    Some(handled)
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
