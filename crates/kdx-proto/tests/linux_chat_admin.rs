//! Checks against `captures/linux-chat-admin.pcapng`: Client 1.620 for Linux as `admin`.

use kdx_proto::msg::admin::{
    DisconnectMessage, DisconnectUser, HistoryList, ProcessList, RcvBroadcast, SendBroadcast,
};
use kdx_proto::msg::chat::{ChatId, ChatInvitation, ChatInvite, ChatUserChange, ChatWindowInfo};
use kdx_proto::msg::user::{UserDeparted, UserId};
use kdx_proto::msg::user_info::GetUserInfo;
use kdx_proto::msg::UserInfo;
use kdx_proto::session::{Header, MessageType};

mod common;

/// The private chat the client creates.
const PRIVATE_CHAT: ChatId = ChatId(0xb06d_05e6);
/// Its key.
const KEY: u32 = 0x4ca9_3520;
/// The GUI client's user ID.
const CLIENT: UserId = UserId(2);
/// The `cli-peer` listener's user ID.
const PEER: UserId = UserId(1);

/// The GUI client's connection.
fn client() -> Vec<(Header, Vec<u8>)> {
    common::session(
        include_bytes!("fixtures/linux-chat-admin-37484.c2s.bin"),
        include_bytes!("fixtures/linux-chat-admin-37484.s2c.bin"),
    )
}

/// The `cli-peer` listener in Public Chat.
fn peer() -> Vec<(Header, Vec<u8>)> {
    common::session(
        include_bytes!("fixtures/linux-chat-admin-37478.c2s.bin"),
        include_bytes!("fixtures/linux-chat-admin-37478.s2c.bin"),
    )
}

fn all(messages: &[(Header, Vec<u8>)], kind: MessageType) -> Vec<(Header, &[u8])> {
    messages
        .iter()
        .filter(|(h, _)| h.kind == kind)
        .map(|(h, p)| (*h, p.as_slice()))
        .collect()
}

fn one(messages: &[(Header, Vec<u8>)], kind: MessageType) -> (Header, &[u8]) {
    let found = all(messages, kind);
    assert_eq!(found.len(), 1, "{kind}");
    found[0]
}

#[test]
fn create_private_chat() {
    let session = client();
    // Frame 84 is empty.
    let (request, wire) = one(&session, MessageType::CREATE_PRIVATE_CHAT);
    assert!(wire.is_empty());

    // Frame 85 has the 203 layout, with the creator as the only member.
    let (reply, wire) = one(&session, MessageType::CREATE_PRIVATE_CHAT_REPLY);
    assert_eq!(reply.txid, request.txid);
    let chat = ChatWindowInfo::decode(wire).unwrap();
    assert_eq!(chat.time, 0);
    assert_eq!(chat.chat_id, PRIVATE_CHAT);
    assert_eq!(chat.key, KEY);
    assert_eq!(chat.flags, 0);
    assert_eq!(chat.members, [CLIENT]);
    assert_eq!(chat.name, b"Private 1");
    assert_eq!(chat.encode().unwrap(), wire);
}

#[test]
fn chat_invite() {
    let session = client();
    // Frames 87 and 118; user 4 had left before the second.
    let invites: Vec<_> = all(&session, MessageType::CHAT_INVITE)
        .into_iter()
        .map(|(_, wire)| {
            let invite = ChatInvite::decode(wire).unwrap();
            assert_eq!(invite.encode().unwrap(), wire);
            invite
        })
        .collect();
    assert_eq!(
        invites,
        [
            ChatInvite {
                chat_id: PRIVATE_CHAT,
                user_ids: vec![PEER],
                message: Vec::new(),
                ..ChatInvite::default()
            },
            ChatInvite {
                chat_id: PRIVATE_CHAT,
                user_ids: vec![PEER, UserId(4)],
                message: Vec::new(),
                ..ChatInvite::default()
            },
        ]
    );
}

#[test]
fn chat_invitation() {
    let session = peer();
    // Frames 88 and 120.
    let invitations: Vec<_> = all(&session, MessageType::CHAT_INVITATION)
        .into_iter()
        .map(|(_, wire)| {
            let invitation = ChatInvitation::decode(wire).unwrap();
            assert_eq!(invitation.encode().unwrap(), wire);
            invitation
        })
        .collect();
    let first = ChatInvitation {
        chat_id: PRIVATE_CHAT,
        key: KEY,
        user_id: CLIENT,
        invitee_count: 1,
        member_count: 1,
        message: Vec::new(),
        name: b"Private 1".to_vec(),
        ..ChatInvitation::default()
    };
    assert_eq!(
        invitations,
        [
            first.clone(),
            ChatInvitation {
                invitee_count: 2,
                ..first
            }
        ]
    );
}

#[test]
fn chat_invitation_strings() {
    // Synthetic: the server writes the message, the chat name, then the topic.
    let invitation = ChatInvitation {
        message: b"m".to_vec(),
        name: b"nn".to_vec(),
        topic: b"ttt".to_vec(),
        ..ChatInvitation::default()
    };
    let wire = invitation.encode().unwrap();
    assert_eq!(wire[0x18..0x1c], [1, 2, 3, 0]);
    assert_eq!(&wire[ChatInvitation::HEADER_LEN..], b"mnnttt");
    assert_eq!(ChatInvitation::decode(&wire).unwrap(), invitation);
}

#[test]
fn chat_user_joined() {
    let session = peer();
    // Frame 68: the client joins Public Chat.
    let (_, wire) = one(&session, MessageType::CHAT_USER_JOINED);
    let joined = ChatUserChange::decode(wire).unwrap();
    assert_eq!(
        joined,
        ChatUserChange {
            chat_id: ChatId::PUBLIC,
            user_id: CLIENT,
            kind: 0,
            ..ChatUserChange::default()
        }
    );
    assert_eq!(joined.encode(), wire);
}

#[test]
fn user_departed() {
    // Frames 59 and 116: cli-peer2 left twice, as users 3 and 4.
    let session = client();
    let departed: Vec<_> = all(&session, MessageType::USER_DEPARTED)
        .into_iter()
        .map(|(_, wire)| {
            let departed = UserDeparted::decode(wire).unwrap();
            assert_eq!(departed.encode(), wire);
            departed
        })
        .collect();
    assert_eq!(
        departed,
        [3, 4].map(|user_id| UserDeparted {
            user_id: UserId(user_id),
            kind: UserDeparted::KIND_NOTICE,
            ..UserDeparted::default()
        })
    );
}

#[test]
fn get_user_info() {
    // Frames 122/124 and 126/127.
    let session = client();
    let requests = all(&session, MessageType::GET_USER_INFO);
    assert_eq!(requests.len(), 2);
    for (header, wire) in requests {
        let request = GetUserInfo::decode(wire).unwrap();
        assert_eq!(request, GetUserInfo { user_id: CLIENT });
        assert_eq!(request.encode(), wire);
        let (_, reply) = all(&session, MessageType::USER_INFO)
            .into_iter()
            .find(|(h, _)| h.txid == header.txid)
            .unwrap();
        let info = UserInfo::decode(reply).unwrap();
        assert_eq!(info.user_id, CLIENT);
        assert_eq!(info.nick, b"kdx-lab-linux");
        assert_eq!(info.encode().unwrap(), reply);
    }
}

#[test]
fn broadcast() {
    let session = client();
    // Frame 129.
    let (_, wire) = one(&session, MessageType::SEND_BROADCAST_MESSAGE);
    let sent = SendBroadcast::decode(wire).unwrap();
    assert_eq!(
        sent,
        SendBroadcast {
            ignored_00: [0; 2],
            relayed: 0,
            text: b"test broadcast".to_vec()
        }
    );
    assert_eq!(sent.encode().unwrap(), wire);

    // Frame 132: back to the sender, too.
    let (_, wire) = one(&session, MessageType::RCV_BROADCAST_MESSAGE);
    let received = RcvBroadcast::decode(wire).unwrap();
    assert_eq!(
        received,
        RcvBroadcast {
            user_id: CLIENT,
            relayed: sent.relayed,
            text: sent.text,
            ..RcvBroadcast::default()
        }
    );
    assert_eq!(received.encode(), wire);
}

#[test]
fn disconnect_user() {
    let session = client();
    // Frame 159: the GUI disconnects itself, with no ban.
    let (_, wire) = one(&session, MessageType::DISCONNECT_USER);
    let request = DisconnectUser::decode(wire).unwrap();
    assert_eq!(
        request,
        DisconnectUser {
            user_id: CLIENT,
            ban_seconds: 0,
            options: 0,
            message: b"test".to_vec(),
            ..DisconnectUser::default()
        }
    );
    assert_eq!(request.encode().unwrap(), wire);

    // Frame 161.
    let (_, wire) = one(&session, MessageType::DISCONNECT_MESSAGE);
    let notice = DisconnectMessage::decode(wire).unwrap();
    assert_eq!(
        notice,
        DisconnectMessage {
            user_id: CLIENT,
            flags: 0,
            message: b"test".to_vec(),
            name: b"kdx-lab-linux".to_vec(),
            ..DisconnectMessage::default()
        }
    );
    assert_eq!(notice.encode().unwrap(), wire);
}

#[test]
fn server_history() {
    // Frame 135: 0x12 records.
    let session = client();
    let (_, wire) = one(&session, MessageType::SERVER_HISTORY_JOIN_REPLY);
    let list = HistoryList::decode(wire).unwrap();
    let records = &list.records;
    assert_eq!(records.len(), 0x12);
    assert_eq!(records[0].kind, MessageType::HISTORY_SERVER_STARTED);
    assert_eq!(list.encode().unwrap(), wire);
}

#[test]
fn process_monitor() {
    let session = client();
    // Frames 153, 155, and 157: 800 and 801 are empty, and 803 answers 800.
    let (open, wire) = one(&session, MessageType::OPEN_PROCESS_MONITOR);
    assert!(wire.is_empty());
    let (reply, wire) = one(&session, MessageType::PROCESS_LIST);
    assert_eq!(reply.txid, open.txid);
    let list = ProcessList::decode(wire).unwrap();
    assert!(list.memory_used < list.memory_total);
    let cpu: Vec<u8> = list.processes.iter().map(|p| p.cpu_percent).collect();
    assert_eq!(cpu, [0, 0, 0x32]);
    assert!(list
        .processes
        .iter()
        .all(|p| p.pid_high == 0 && p.memory_size == 0));
    assert_eq!(list.encode().unwrap(), wire);
    let (_, wire) = one(&session, MessageType::CLOSE_PROCESS_MONITOR);
    assert!(wire.is_empty());
}
