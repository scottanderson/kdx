//! Private messages and broadcasts.
//!
//! The dispatcher checks each request's privilege before these handlers run.

use kdx_proto::msg::admin::{RcvBroadcast, SendBroadcast};
use kdx_proto::msg::PrivateMessage;
use kdx_proto::{ErrorCode, MessageType};

use super::{invalid, Ctx, Handled, Reply};
use crate::error::Refusal;

/// The longest 300 Send Private Message the server forwards; it cuts longer ones.
const MAX_MESSAGE_PAYLOAD: usize = 0x4000;

/// 300 Send Private Message.
pub(super) fn send_private(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let mut message = PrivateMessage::decode(payload).map_err(invalid)?;
    let user = ctx.state.user(message.user_id);
    if !user.ok_or(Refusal(ErrorCode::NOT_FOUND))?.logged_in {
        return Err(Refusal(ErrorCode::PROTOCOL_BREACH));
    }
    let target = message.user_id;
    message.user_id = ctx.user_id;
    let mut forwarded = message.encode();
    forwarded.truncate(MAX_MESSAGE_PAYLOAD);
    ctx.state
        .send_each(&[target], MessageType::INCOMING_PRIVATE_MESSAGE, &forwarded);
    Ok(Reply::None)
}

/// 154 Send Broadcast Message.
pub(super) fn broadcast(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    if payload.len() <= SendBroadcast::HEADER_LEN {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    let mut sent = SendBroadcast::decode(payload).map_err(invalid)?;
    sent.text.truncate(SendBroadcast::MAX_TEXT_LEN);
    let notice = RcvBroadcast {
        user_id: ctx.user_id,
        relayed: sent.relayed,
        text: sent.text,
        ..RcvBroadcast::default()
    };
    ctx.state
        .send_all(MessageType::RCV_BROADCAST_MESSAGE, &notice.encode(), None);
    ctx.record(MessageType::SEND_BROADCAST_MESSAGE, &[]);
    Ok(Reply::None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{self, TestClient};

    #[tokio::test]
    async fn a_private_message_to_a_user_who_has_not_logged_in_is_refused() {
        let server = testing::server();
        let admin = TestClient::login(&server, b"admin").await;
        let state = server.state();
        let peer = state.user(admin.user_id).unwrap().address;
        let (user_id, mut rx, ..) = state.connect(peer).unwrap();
        let ctx = Ctx::new(state, admin.user_id, peer);
        let message = PrivateMessage {
            user_id,
            text: b"hi".to_vec(),
            ..PrivateMessage::default()
        };
        let refused = send_private(&ctx, &message.encode()).unwrap_err();
        assert_eq!(refused.0, ErrorCode::PROTOCOL_BREACH);
        assert!(rx.try_recv().is_err());
    }
}
