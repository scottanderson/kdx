//! Private messages and broadcasts.
//!
//! The dispatcher checks each request's privilege before these handlers run.

use kdx_proto::msg::admin::{RcvBroadcast, SendBroadcast};
use kdx_proto::msg::PrivateMessage;
use kdx_proto::MessageType;

use super::{invalid, Ctx, Handled, Reply};
use crate::error::{code, Refusal};

/// The longest 300 Send Private Message the server forwards; it cuts longer ones.
const MAX_MESSAGE_PAYLOAD: usize = 0x4000;

/// 300 Send Private Message.
pub(super) fn send_private(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let mut message = PrivateMessage::decode(payload).map_err(invalid)?;
    if ctx.state.user(message.user_id).is_none() {
        return Err(Refusal(code::NOT_FOUND));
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
        return Err(Refusal(code::INVALID_VALUE));
    }
    let mut sent = SendBroadcast::decode(payload).map_err(invalid)?;
    sent.text.truncate(SendBroadcast::MAX_TEXT_LEN);
    let notice = RcvBroadcast {
        user_id: ctx.user_id,
        value_0e: sent.value_2,
        text: sent.text,
        ..RcvBroadcast::default()
    };
    ctx.state
        .send_all(MessageType::RCV_BROADCAST_MESSAGE, &notice.encode(), None);
    ctx.record(MessageType::SEND_BROADCAST_MESSAGE, &[]);
    Ok(Reply::None)
}
