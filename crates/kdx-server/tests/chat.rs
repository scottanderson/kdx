//! Chats, private messages, and broadcasts, against a server on loopback.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use kdx_client::{Client, Login, ServerError};
use kdx_proto::msg::admin::{Account, AccountClassIndex};
use kdx_proto::msg::chat::{
    ChatId, ChatInvite, ChatRecord, ChatText, ChatUserChange, ChatWindowInfo,
};
use kdx_proto::msg::{Privilege, Privileges, UserRecord};
use kdx_proto::session::MessageType;
use kdx_proto::{AccountKey, ErrorCode, Story};
use kdx_server::chat::ChatProvider;
use kdx_server::error::{StartError, StoreError};
use kdx_server::{Providers, Server, ServerConfig};
use tokio::net::TcpListener;
use tokio::time::timeout;

const ADMIN_PASSWORD: &[u8] = b"lab-only-pw!1";
const ADMIN_LOUNGE: ChatId = ChatId(3);

async fn start() -> SocketAddr {
    let table = kdx_test_tables::table(Story::Kdx);
    let server = Server::new(
        ServerConfig::default(),
        Providers::kdx(ADMIN_PASSWORD),
        table,
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { server.run_on(listener).await });
    addr
}

async fn login(addr: SocketAddr, name: &[u8], password: &[u8]) -> Client {
    let login = Login {
        name: name.to_vec(),
        password: password.to_vec(),
    };
    let me = UserRecord {
        nick: name.to_vec(),
        ..UserRecord::default()
    };
    Client::login(addr, &login, &me, kdx_test_tables::table(Story::Kdx))
        .await
        .unwrap()
}

/// The admin, and a user in the User class with the chat privileges.
async fn admin_and_member(addr: SocketAddr) -> (Client, Client) {
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    let own = Privileges::of(&[
        Privilege::JoinChat,
        Privilege::SendChat,
        Privilege::SendMessages,
        Privilege::CreatePrivateChat,
        Privilege::SetChatTopic,
    ]);
    let account = Account {
        key: Some(AccountKey::from_password(b"pw")),
        privileges: own,
        privilege_mask: own,
        class_index: AccountClassIndex(1),
        login: b"member".to_vec(),
        name: b"member".to_vec(),
        ..Account::default()
    };
    boss.create_account(&account).await.unwrap();
    let member = login(addr, b"member", b"pw").await;
    (boss, member)
}

fn code(err: &anyhow::Error) -> ErrorCode {
    err.downcast_ref::<ServerError>()
        .expect("a 1 Status error")
        .code
}

/// The next event of type `kind`, skipping others.
async fn event(client: &mut Client, kind: MessageType) -> Vec<u8> {
    timeout(Duration::from_secs(5), async {
        loop {
            let (header, payload) = client.next_event().await.unwrap();
            if header.kind == kind {
                return payload;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no {kind}"))
}

fn record(name: &[u8], irc_server: &[u8]) -> ChatRecord {
    ChatRecord {
        key: 0x1234,
        join_classes: u32::MAX,
        send_classes: u32::MAX,
        topic_classes: u32::MAX,
        name: name.to_vec(),
        irc_server: irc_server.to_vec(),
        ..ChatRecord::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn joins_follow_the_key_the_class_and_override() {
    let addr = start().await;
    let (mut boss, mut member) = admin_and_member(addr).await;
    let err = member.join_chat(ADMIN_LOUNGE, 0).await.unwrap_err();
    assert_eq!(
        code(&err),
        ErrorCode::ACCESS_DENIED,
        "the class may not join"
    );
    let err = member.join_chat(ChatId::PUBLIC, 1).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::ACCESS_DENIED, "the key is wrong");
    let err = member.join_chat(ChatId(0x7777), 0).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
    let err = member
        .request(MessageType::JOIN_CHAT, &[0; 7])
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::INVALID_VALUE);
    member.join_chat(ChatId::PUBLIC, 0).await.unwrap();
    let err = member.join_chat(ChatId::PUBLIC, 0).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::EXISTS);

    let lounge = boss.join_chat(ADMIN_LOUNGE, 0x5555).await.unwrap();
    assert_eq!(lounge.chat_id, ADMIN_LOUNGE, "Override passes any key");
    let names: Vec<Vec<u8>> = member
        .chat_list()
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.name)
        .collect();
    assert_eq!(names, [&b"Public Chat"[..], b"Voice Chat"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn private_chats_go_when_empty_and_leaving_is_silent() {
    let addr = start().await;
    let (mut boss, mut member) = admin_and_member(addr).await;
    let reply = member
        .request(MessageType::CREATE_PRIVATE_CHAT, &[])
        .await
        .unwrap();
    let private = ChatWindowInfo::decode(&reply).unwrap();
    assert_eq!(private.name, b"Private 1");
    assert_eq!(private.flags, 0, "216 leaves the flags out");
    assert!(private.chat_id >= ChatId(2));
    let record = ChatRecord::decode(
        &boss
            .request(MessageType::GET_CHAT, &private.chat_id.encode())
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(record.flags, ChatRecord::PRIVATE, "the record is private");
    boss.join_chat(private.chat_id, private.key).await.unwrap();

    // Leaving a chat one is not in, or an unknown one, gets no answer.
    member.leave_chat(ADMIN_LOUNGE).await.unwrap();
    member.leave_chat(ChatId(0x7777)).await.unwrap();
    member.send(MessageType::LEAVE_CHAT, &[0; 3]).await.unwrap();
    member
        .chat_list()
        .await
        .expect("no reply to the leaves comes first");
    member.leave_chat(private.chat_id).await.unwrap();
    let departed = event(&mut boss, MessageType::CHAT_USER_DEPARTED).await;
    let change = ChatUserChange::decode(&departed).unwrap();
    assert_eq!(change.user_id, member.info.user_id);
    assert_eq!(change.kind, ChatUserChange::DEPARTED);

    boss.leave_chat(private.chat_id).await.unwrap();
    let err = boss
        .request(MessageType::GET_CHAT, &private.chat_id.encode())
        .await
        .unwrap_err();
    assert_eq!(
        code(&err),
        ErrorCode::NOT_FOUND,
        "an empty private chat goes"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_user_in_more_than_ten_private_chats_cannot_make_one() {
    let addr = start().await;
    let (_boss, mut member) = admin_and_member(addr).await;
    for _ in 0..11 {
        member
            .request(MessageType::CREATE_PRIVATE_CHAT, &[])
            .await
            .unwrap();
    }
    let err = member
        .request(MessageType::CREATE_PRIVATE_CHAT, &[])
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::LIMIT);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disconnect_leaves_without_a_notice() {
    let addr = start().await;
    let (mut boss, mut member) = admin_and_member(addr).await;
    boss.join_chat(ChatId::PUBLIC, 0).await.unwrap();
    member.join_chat(ChatId::PUBLIC, 0).await.unwrap();
    let member_id = member.info.user_id;
    drop(member);
    let departed = timeout(Duration::from_secs(5), async {
        loop {
            let (header, payload) = boss.next_event().await.unwrap();
            if header.kind == MessageType::USER_DEPARTED {
                return Vec::new();
            }
            if header.kind == MessageType::CHAT_USER_DEPARTED {
                return payload;
            }
        }
    })
    .await
    .unwrap();
    assert!(departed.is_empty(), "no 206 for user {member_id}");
    let public = &boss.chat_list().await.unwrap()[0];
    assert_eq!(public.member_count, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn chats_can_be_made_changed_and_deleted() {
    let addr = start().await;
    let (mut boss, _member) = admin_and_member(addr).await;
    let err = boss
        .request(
            MessageType::CREATE_CHAT,
            &record(b"lab", b"irc host").encode().unwrap(),
        )
        .await
        .unwrap_err();
    assert_eq!(
        code(&err),
        ErrorCode::INVALID_VALUE,
        "an IRC server with a space"
    );
    let err = boss
        .request(
            MessageType::CREATE_CHAT,
            &record(b"", b"").encode().unwrap(),
        )
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::INVALID_VALUE, "an empty name");
    let long = [b'n'; 0x50];
    boss.request(
        MessageType::CREATE_CHAT,
        &record(&long, b"irc.example").encode().unwrap(),
    )
    .await
    .unwrap();
    let made = boss.chat_list().await.unwrap().pop().unwrap();
    assert_eq!(made.name, &long[..0x3f]);
    assert_eq!(made.key, 0x1234);

    let changed = ChatRecord {
        chat_id: made.chat_id,
        ..record(b"lab", b"bad host")
    };
    boss.request(MessageType::SET_CHAT, &changed.encode().unwrap())
        .await
        .unwrap();
    let stored = ChatRecord::decode(
        &boss
            .request(MessageType::GET_CHAT, &made.chat_id.encode())
            .await
            .unwrap(),
    )
    .unwrap();
    assert_eq!(stored.name, b"lab");
    assert!(stored.irc_server.is_empty(), "220 clears a bad IRC server");

    let private = ChatWindowInfo::decode(
        &boss
            .request(MessageType::CREATE_PRIVATE_CHAT, &[])
            .await
            .unwrap(),
    )
    .unwrap();
    let to_private = ChatRecord {
        chat_id: private.chat_id,
        ..record(b"lab", b"")
    };
    let err = boss
        .request(MessageType::SET_CHAT, &to_private.encode().unwrap())
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::PROTOCOL_BREACH);

    let err = boss
        .request(MessageType::DELETE_CHAT, &ChatId::PUBLIC.encode())
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::ACCESS_DENIED);
    boss.request(MessageType::DELETE_CHAT, &made.chat_id.encode())
        .await
        .unwrap();
    let err = boss
        .request(MessageType::DELETE_CHAT, &made.chat_id.encode())
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread")]
async fn private_messages_need_a_known_user() {
    let addr = start().await;
    let (mut boss, mut member) = admin_and_member(addr).await;
    let mut message = vec![0; 0x10];
    message[..4].copy_from_slice(&0x7777u32.to_be_bytes());
    message.push(b'x');
    let err = member
        .request(MessageType::SEND_PRIVATE_MESSAGE, &message)
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
    let err = member
        .request(MessageType::SEND_PRIVATE_MESSAGE, &message[..0x10])
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::INVALID_VALUE);

    let mut long = vec![0; 0x5000];
    long[..4].copy_from_slice(&boss.info.user_id.0.to_be_bytes());
    member
        .send(MessageType::SEND_PRIVATE_MESSAGE, &long)
        .await
        .unwrap();
    let got = event(&mut boss, MessageType::INCOMING_PRIVATE_MESSAGE).await;
    assert_eq!(got.len(), 0x4000, "the payload is cut");
    assert_eq!(got[..4], member.info.user_id.0.to_be_bytes());
}

#[tokio::test(flavor = "multi_thread")]
async fn only_members_talk_and_invite() {
    let addr = start().await;
    let (mut boss, mut member) = admin_and_member(addr).await;
    boss.join_chat(ChatId::PUBLIC, 0).await.unwrap();
    member.send_chat(ChatId::PUBLIC, b"outside").await.unwrap();
    let mut invite = ChatInvite {
        chat_id: ChatId::PUBLIC,
        user_ids: vec![boss.info.user_id],
        ..ChatInvite::default()
    };
    let err = member
        .request(MessageType::CHAT_INVITE, &invite.encode().unwrap())
        .await
        .unwrap_err();
    assert_eq!(
        code(&err),
        ErrorCode::ACCESS_DENIED,
        "the inviter is not a member"
    );
    invite.chat_id = ChatId(0x7777);
    let err = member
        .request(MessageType::CHAT_INVITE, &invite.encode().unwrap())
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
    let err = member
        .request(MessageType::CHAT_INVITE, &[0; 0x0f])
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::INVALID_VALUE);

    member.join_chat(ChatId::PUBLIC, 0).await.unwrap();
    member.send_chat(ChatId::PUBLIC, b"inside").await.unwrap();
    let text = ChatText::decode(&event(&mut boss, MessageType::RECEIVE_CHAT_TEXT).await).unwrap();
    assert_eq!(
        text.text, b"inside",
        "text from outside the chat goes nowhere"
    );
    assert_eq!(text.user_id, member.info.user_id);
    let echo = ChatText::decode(&event(&mut member, MessageType::RECEIVE_CHAT_TEXT).await).unwrap();
    assert_eq!(echo.text, b"inside", "the sender gets its own text");
}

/// Chats that can't be read, and whether they were saved over.
#[derive(Default)]
struct NoChats {
    saved: AtomicBool,
}

#[kdx_server::async_trait]
impl ChatProvider for NoChats {
    fn chats(&self) -> Result<Vec<ChatRecord>, StoreError> {
        Err(StoreError::failed("disk gone"))
    }
    async fn save(&self, _: Vec<ChatRecord>) -> Result<(), StoreError> {
        self.saved.store(true, Ordering::Relaxed);
        Ok(())
    }
}

#[test]
fn a_server_does_not_start_without_its_chats() {
    let chats = Arc::new(NoChats::default());
    let providers = Providers {
        chats: chats.clone(),
        ..Providers::kdx(ADMIN_PASSWORD)
    };
    let table = kdx_test_tables::table(Story::Kdx);
    let err = Server::new(ServerConfig::default(), providers, table).unwrap_err();
    assert!(matches!(err, StartError::Store(StoreError::Failed(_))));
    assert!(!chats.saved.load(Ordering::Relaxed));
}
