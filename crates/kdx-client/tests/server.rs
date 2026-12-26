//! The client against `kdx-server` on loopback, one test for each area the server handles.

use std::net::SocketAddr;
use std::time::Duration;

use kdx_client::{Client, Login, ServerError};
use kdx_proto::msg::admin::{Account, AccountClassIndex};
use kdx_proto::msg::chat::{ChatId, ChatText};
use kdx_proto::msg::news::NewsgroupId;
use kdx_proto::msg::{PrivateMessage, Privilege, Privileges, UserRecord};
use kdx_proto::session::MessageType;
use kdx_proto::{AccountKey, ChallengeTable, ErrorCode};
use kdx_server::{Providers, Server, ServerConfig};
use tokio::net::TcpListener;
use tokio::time::timeout;

const ADMIN_PASSWORD: &[u8] = b"admin-pw";
#[cfg(unix)]
#[cfg(unix)]
const GENERAL_NEWS: NewsgroupId = NewsgroupId(1);

async fn start() -> SocketAddr {
    start_with(Providers::kdx(ADMIN_PASSWORD)).await
}

async fn start_with(providers: Providers) -> SocketAddr {
    let server = Server::new(
        ServerConfig::default(),
        providers,
        ChallengeTable::default(),
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { server.run_on(listener).await });
    addr
}

async fn login(addr: SocketAddr, name: &[u8], password: &[u8]) -> anyhow::Result<Client> {
    let login = Login {
        name: name.to_vec(),
        password: password.to_vec(),
    };
    let me = UserRecord {
        nick: if name.is_empty() { b"guest" } else { name }.to_vec(),
        ..UserRecord::default()
    };
    Client::login(addr, &login, &me, ChallengeTable::default()).await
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

#[tokio::test]
async fn login_gives_the_user_list_and_server_info() {
    let addr = start().await;
    let mut admin = login(addr, b"admin", ADMIN_PASSWORD).await.unwrap();
    let me = admin.info.user_id;
    assert!(admin
        .users
        .iter()
        .any(|u| u.user_id == me && u.nick == b"admin"));
    let guest = login(addr, b"", b"").await.unwrap();
    assert!(guest.users.iter().any(|u| u.user_id == me));
    let info = admin.user_info(guest.info.user_id).await.unwrap();
    assert_eq!(info.nick, b"guest");
    assert_eq!(info.login, b"guest");
    assert!(login(addr, b"admin", b"wrong").await.is_err());
}

#[tokio::test]
async fn chat_and_private_messages() {
    let addr = start().await;
    let mut admin = login(addr, b"admin", ADMIN_PASSWORD).await.unwrap();
    let mut guest = login(addr, b"", b"").await.unwrap();
    assert!(admin
        .chat_list()
        .await
        .unwrap()
        .iter()
        .any(|c| c.chat_id == ChatId::PUBLIC));
    let window = admin.join_chat(ChatId::PUBLIC, 0).await.unwrap();
    assert_eq!(window.chat_id, ChatId::PUBLIC);
    guest.join_chat(ChatId::PUBLIC, 0).await.unwrap();

    guest.send_chat(ChatId::PUBLIC, b"hello").await.unwrap();
    let text = ChatText::decode(&event(&mut admin, MessageType::RECEIVE_CHAT_TEXT).await).unwrap();
    assert_eq!(text.user_id, guest.info.user_id);
    assert_eq!(text.text, b"hello");

    admin
        .send_private_message(guest.info.user_id, b"psst")
        .await
        .unwrap();
    let message = event(&mut guest, MessageType::INCOMING_PRIVATE_MESSAGE).await;
    let message = PrivateMessage::decode(&message).unwrap();
    assert_eq!(message.user_id, admin.info.user_id);
    assert_eq!(message.text, b"psst");

    admin.leave_chat(ChatId::PUBLIC).await.unwrap();
    let err = admin.join_chat(ChatId(0x7777), 0).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
}

#[tokio::test]
async fn news() {
    let addr = start().await;
    let mut admin = login(addr, b"admin", ADMIN_PASSWORD).await.unwrap();
    assert!(admin
        .newsgroups()
        .await
        .unwrap()
        .iter()
        .any(|g| g.group_id == GENERAL_NEWS));
    admin
        .post_news(GENERAL_NEWS, b"Subject", b"Body")
        .await
        .unwrap();
    let posted = admin.news(GENERAL_NEWS).await.unwrap();
    let message = posted
        .messages
        .iter()
        .find(|m| m.subject == b"Subject")
        .expect("the new message");
    let read = admin
        .news_message(GENERAL_NEWS, message.message_id)
        .await
        .unwrap();
    assert_eq!(read.body, b"Body");
    assert_eq!(read.login, b"admin");
    admin
        .delete_news(GENERAL_NEWS, message.message_id)
        .await
        .unwrap();
    let err = admin
        .news_message(GENERAL_NEWS, message.message_id)
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
    admin
        .delete_news(GENERAL_NEWS, message.message_id)
        .await
        .expect("a message that is gone is no error");
}

#[tokio::test]
async fn accounts() {
    let addr = start().await;
    let mut admin = login(addr, b"admin", ADMIN_PASSWORD).await.unwrap();
    assert!(!admin.account_classes().await.unwrap().is_empty());
    let own = Privileges::of(&[Privilege::CanLogin, Privilege::ChangeOwnPassword]);
    let account = Account {
        key: Some(AccountKey::from_password(b"pw")),
        privileges: own,
        privilege_mask: own,
        class_index: AccountClassIndex(1),
        login: b"member".to_vec(),
        name: b"Member".to_vec(),
        ..Account::default()
    };
    admin.create_account(&account).await.unwrap();
    let logins: Vec<Vec<u8>> = admin
        .accounts()
        .await
        .unwrap()
        .into_iter()
        .map(|a| a.login)
        .collect();
    assert!(logins.contains(&b"member".to_vec()));
    let mut changed = admin.account(b"member").await.unwrap();
    assert_eq!(changed.name, b"Member");
    changed.name = b"Renamed".to_vec();
    changed.editor = b"member".to_vec();
    assert!(changed.has_password);
    assert_eq!(changed.key, None, "so 511 keeps the password");
    admin.set_account(&changed).await.unwrap();
    assert_eq!(admin.account(b"member").await.unwrap().name, b"Renamed");

    let mut member = login(addr, b"member", b"pw").await.unwrap();
    let err = member.account_classes().await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::ACCESS_DENIED);
    member.change_password(b"new-pw").await.unwrap();
    drop(member);
    assert!(login(addr, b"member", b"pw").await.is_err());
    login(addr, b"member", b"new-pw").await.unwrap();

    admin.delete_account(b"member").await.unwrap();
    let err = admin.delete_account(b"member").await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
    let err = admin.account(b"member").await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
}

/// A server whose files are in a new folder under the system's temporary folder.
#[cfg(unix)]
async fn start_with_files(name: &str) -> (SocketAddr, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("kdx-client-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = kdx_server::files::FileStore::open(dir.join("Bases"), dir.join("Trash")).unwrap();
    let providers = Providers {
        files: Some(store),
        ..Providers::kdx(ADMIN_PASSWORD)
    };
    (start_with(providers).await, dir)
}

#[cfg(unix)]
#[tokio::test]
async fn files() {
    let (addr, dir) = start_with_files("files").await;
    std::fs::write(dir.join("Bases/Default/hello.txt"), b"hello").unwrap();
    let mut admin = login(addr, b"admin", ADMIN_PASSWORD).await.unwrap();
    let list = admin
        .file_list(&kdx_proto::msg::FilePath::default())
        .await
        .unwrap();
    let hello = list.iter().find(|e| e.name == b"hello.txt").unwrap();
    assert_eq!(hello.size, 5);
    assert!(list.iter().any(|e| e.name == b"Uploads [UL]"));
    let err = admin
        .file_list(&kdx_proto::msg::FilePath::new(["nowhere"]))
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::FOLDER_MISSING);
    let _ = std::fs::remove_dir_all(dir);
}

#[cfg(unix)]
#[tokio::test]
async fn transfers() {
    let (addr, dir) = start_with_files("transfers").await;
    let mut admin = login(addr, b"admin", ADMIN_PASSWORD).await.unwrap();
    let data: Vec<u8> = (0..0x1800u32).map(|i| i as u8).collect();
    let folder = kdx_proto::msg::FilePath::default();
    let mut source = std::io::Cursor::new(data.clone());
    let start = admin
        .upload(&folder, b"up.bin", data.len() as u64, &mut source)
        .await
        .unwrap();
    assert_eq!(start, 0);
    assert_eq!(
        std::fs::read(dir.join("Bases/Default/up.bin")).unwrap(),
        data
    );

    let mut sink = std::io::Cursor::new(Vec::new());
    let path = kdx_proto::msg::FilePath::new(["up.bin"]);
    let (info, start) = admin.download(&path, 0, &mut sink).await.unwrap();
    assert_eq!((info.data_size, start), (data.len() as u64, 0));
    assert_eq!(sink.into_inner(), data);
    let missing = kdx_proto::msg::FilePath::new(["gone.bin"]);
    let mut sink = std::io::Cursor::new(Vec::new());
    let err = admin.download(&missing, 0, &mut sink).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::FILE_MISSING);
    let _ = std::fs::remove_dir_all(dir);
}
