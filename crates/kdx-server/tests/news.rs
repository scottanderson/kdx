//! Newsgroups and news messages, against a server on loopback.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use kdx_client::{Client, Login, ServerError};
use kdx_proto::msg::admin::{Account, AccountClassIndex};
use kdx_proto::msg::news::{
    NewsMessage, NewsMessageChange, NewsMessages, NewsgroupId, NewsgroupInfo,
};
use kdx_proto::msg::{Privilege, Privileges, UserRecord};
use kdx_proto::session::MessageType;
use kdx_proto::{AccountKey, ErrorCode, Story};
use kdx_server::error::{StartError, StoreError};
use kdx_server::news::{InMemoryNewsProvider, NewsProvider, Newsgroup};
use kdx_server::{defaults, Providers, Server, ServerConfig};
use tokio::net::TcpListener;
use tokio::time::timeout;

const ADMIN_PASSWORD: &[u8] = b"lab-only-pw!1";
const GENERAL_NEWS: NewsgroupId = NewsgroupId(1);
const ADMINISTRATORS: u32 = 0x8000_0000;

async fn start(providers: Providers) -> SocketAddr {
    let table = kdx_test_tables::table(Story::Kdx);
    let server = Server::new(ServerConfig::default(), providers, table).unwrap();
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

/// The admin, and a user in the User class who may only read and post news.
async fn admin_and_member(addr: SocketAddr) -> (Client, Client) {
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    let own = Privileges::of(&[
        Privilege::CanLogin,
        Privilege::ViewNews,
        Privilege::PostNews,
    ]);
    let account = Account {
        key: Some(AccountKey::from_password(b"pw")),
        privileges: own,
        privilege_mask: Privileges::decode([0xff; Privileges::LEN]),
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

/// Whether an event of type `kind` is waiting, after a request that comes back after it.
async fn has_event(client: &mut Client, kind: MessageType) -> bool {
    client.newsgroups().await.unwrap();
    let mut found = false;
    while let Ok(Ok((header, _))) = timeout(Duration::from_millis(50), client.next_event()).await {
        found |= header.kind == kind;
    }
    found
}

fn group(name: &[u8], read: u32, post: u32, size_limit_kib: u16) -> NewsgroupInfo {
    NewsgroupInfo {
        read_classes: read,
        post_classes: post,
        size_limit_kib,
        name: name.to_vec(),
        ..NewsgroupInfo::default()
    }
}

async fn create(client: &mut Client, info: &NewsgroupInfo) -> Result<Vec<u8>, anyhow::Error> {
    client
        .request(MessageType::CREATE_NEWSGROUP, &info.encode().unwrap())
        .await
}

async fn get(client: &mut Client, group_id: NewsgroupId) -> Result<NewsgroupInfo, anyhow::Error> {
    let reply = client
        .request(MessageType::GET_NEWSGROUP, &group_id.encode())
        .await?;
    Ok(NewsgroupInfo::decode(&reply).unwrap())
}

#[tokio::test(flavor = "multi_thread")]
async fn groups_can_be_made_changed_and_deleted() {
    let addr = start(Providers::kdx(ADMIN_PASSWORD)).await;
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    let err = create(&mut boss, &group(b"", u32::MAX, u32::MAX, 50))
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::INVALID_VALUE);
    let long = [b'n'; 0x50];
    create(&mut boss, &group(&long, u32::MAX, u32::MAX, 1))
        .await
        .unwrap();
    let made = get(&mut boss, NewsgroupId(2)).await.unwrap();
    assert_eq!(made.name, &long[..0x3f]);
    assert_eq!(made.size_limit_kib, 4, "the archive size is at least 4 KiB");

    let changed = NewsgroupInfo {
        group_id: NewsgroupId(2),
        ..group(b"lab", ADMINISTRATORS, ADMINISTRATORS, 0x2000)
    };
    boss.request(MessageType::SET_NEWSGROUP, &changed.encode().unwrap())
        .await
        .unwrap();
    let stored = get(&mut boss, NewsgroupId(2)).await.unwrap();
    assert_eq!(stored.name, b"lab");
    assert_eq!(stored.read_classes, ADMINISTRATORS);
    assert_eq!(
        stored.size_limit_kib, 1024,
        "the archive size is at most 1 MiB"
    );
    let unknown = NewsgroupInfo {
        group_id: NewsgroupId(9),
        ..changed
    };
    let err = boss
        .request(MessageType::SET_NEWSGROUP, &unknown.encode().unwrap())
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);

    boss.request(MessageType::DELETE_NEWSGROUP, &NewsgroupId(2).encode())
        .await
        .unwrap();
    let err = get(&mut boss, NewsgroupId(2)).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
    let err = boss
        .request(MessageType::DELETE_NEWSGROUP, &NewsgroupId(2).encode())
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_group_never_gets_the_id_of_the_first_one() {
    let addr = start(Providers::kdx(ADMIN_PASSWORD)).await;
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    let general = GENERAL_NEWS.encode();
    boss.request(MessageType::DELETE_NEWSGROUP, &general)
        .await
        .unwrap();
    create(&mut boss, &group(b"new", u32::MAX, u32::MAX, 50))
        .await
        .unwrap();
    assert_eq!(boss.newsgroups().await.unwrap()[0].group_id, NewsgroupId(2));
}

#[tokio::test(flavor = "multi_thread")]
async fn classes_decide_who_reads_and_posts() {
    let addr = start(Providers::kdx(ADMIN_PASSWORD)).await;
    let (mut boss, mut member) = admin_and_member(addr).await;
    create(
        &mut boss,
        &group(b"admins", ADMINISTRATORS, ADMINISTRATORS, 50),
    )
    .await
    .unwrap();
    create(&mut boss, &group(b"drop box", ADMINISTRATORS, u32::MAX, 50))
        .await
        .unwrap();
    let names: Vec<Vec<u8>> = member
        .newsgroups()
        .await
        .unwrap()
        .into_iter()
        .map(|g| g.name)
        .collect();
    assert_eq!(names, [&b"General News"[..], b"drop box"]);

    let err = member.news(NewsgroupId(2)).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::ACCESS_DENIED);
    let err = member
        .post_news(NewsgroupId(2), b"s", b"b")
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::ACCESS_DENIED);
    let err = member
        .post_news(NewsgroupId(9), b"s", b"b")
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);

    let drop_box = member.news(NewsgroupId(3)).await.unwrap();
    assert_eq!(
        drop_box.permissions,
        NewsMessages::POST,
        "post but not read"
    );
    assert!(drop_box.messages.is_empty());
    member
        .post_news(NewsgroupId(3), b"for admins", b"hi")
        .await
        .unwrap();
    assert!(
        !has_event(&mut member, MessageType::NEWS_MESSAGE_POSTED).await,
        "613 goes only to readers"
    );
    let posted =
        NewsMessageChange::decode(&event(&mut boss, MessageType::NEWS_MESSAGE_POSTED).await)
            .unwrap();
    assert_eq!(
        (posted.group_id, posted.message_id, posted.message_count),
        (NewsgroupId(3), 2, 1),
        "a new group's first post gets ID 2"
    );

    let general = member.news(GENERAL_NEWS).await.unwrap();
    assert_eq!(general.permissions, NewsMessages::READ | NewsMessages::POST);
    assert!(
        general.messages[0].login.is_empty(),
        "no See Logins In News"
    );
    let message = boss.news_message(NewsgroupId(3), 2).await.unwrap();
    assert_eq!(message.login, b"member");
    assert_eq!(message.poster, b"member");
    let err = boss.news_message(NewsgroupId(3), 7).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread")]
async fn users_delete_only_their_own_last_message() {
    let addr = start(Providers::kdx(ADMIN_PASSWORD)).await;
    let (mut boss, mut member) = admin_and_member(addr).await;
    member
        .post_news(GENERAL_NEWS, b"first", b"one")
        .await
        .unwrap();
    member
        .post_news(GENERAL_NEWS, b"second", b"two")
        .await
        .unwrap();
    let ids: Vec<u32> = member
        .news(GENERAL_NEWS)
        .await
        .unwrap()
        .messages
        .iter()
        .map(|m| m.message_id)
        .collect();
    assert_eq!(ids, [1, 2, 3]);

    let err = member.delete_news(GENERAL_NEWS, 2).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::ACCESS_DENIED, "not the last message");
    let err = member.delete_news(GENERAL_NEWS, 1).await.unwrap_err();
    assert_eq!(
        code(&err),
        ErrorCode::ACCESS_DENIED,
        "not the member's message"
    );
    member
        .delete_news(GENERAL_NEWS, 9)
        .await
        .expect("no answer");
    member
        .delete_news(NewsgroupId(9), 1)
        .await
        .expect("no answer");
    member.delete_news(GENERAL_NEWS, 3).await.unwrap();
    let deleted =
        NewsMessageChange::decode(&event(&mut boss, MessageType::NEWS_MESSAGE_DELETED).await)
            .unwrap();
    assert_eq!((deleted.message_id, deleted.message_count), (3, 2));
    boss.delete_news(GENERAL_NEWS, 1).await.unwrap();

    member
        .post_news(GENERAL_NEWS, b"third", b"three")
        .await
        .unwrap();
    let last = member.news(GENERAL_NEWS).await.unwrap().messages;
    assert_eq!(last.last().unwrap().message_id, 4, "IDs are not reused");
}

/// Keeps what the server archives.
#[derive(Default)]
struct Archive {
    inner: InMemoryNewsProvider,
    taken: Mutex<Vec<NewsMessage>>,
    broken: AtomicBool,
}

#[async_trait]
impl NewsProvider for Archive {
    fn groups(&self) -> Result<Vec<Newsgroup>, StoreError> {
        let groups = defaults::newsgroups(0)
            .into_iter()
            .map(|g| Newsgroup {
                size_limit_kib: 4,
                messages: Vec::new(),
                last_message_id: 0,
                ..g
            })
            .collect();
        Ok(groups)
    }

    async fn save(&self, groups: Vec<Newsgroup>) -> Result<(), StoreError> {
        self.inner.save(groups).await
    }

    async fn archive(&self, _: &Newsgroup, messages: Vec<NewsMessage>) -> Result<(), StoreError> {
        if self.broken.load(Ordering::Relaxed) {
            return Err(StoreError::failed("disk full"));
        }
        self.taken.lock().unwrap().extend(messages);
        Ok(())
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_group_archives_its_oldest_messages() {
    let archive = Arc::new(Archive::default());
    let providers = Providers {
        news: archive.clone(),
        ..Providers::kdx(ADMIN_PASSWORD)
    };
    let addr = start(providers).await;
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    // Each message takes 0x20 bytes, 5 for "admin" twice, 1 for the subject, and 0x3f5 for the body: 0x420.
    for _ in 0..5 {
        boss.post_news(GENERAL_NEWS, b"s", &[b'x'; 0x3f5])
            .await
            .unwrap();
    }
    assert!(
        archive.taken.lock().unwrap().is_empty(),
        "5 * 0x420 is under 6 KiB"
    );
    boss.post_news(GENERAL_NEWS, b"s", &[b'x'; 0x3f5])
        .await
        .unwrap();
    let taken: Vec<u32> = archive
        .taken
        .lock()
        .unwrap()
        .iter()
        .map(|m| m.message_id)
        .collect();
    assert_eq!(taken, [1, 2, 3, 4], "the oldest messages up to 4 KiB");
    let left = boss.news(GENERAL_NEWS).await.unwrap().messages;
    assert_eq!(
        left.iter().map(|m| m.message_id).collect::<Vec<_>>(),
        [5, 6]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_archive_keeps_the_messages() {
    let archive = Arc::new(Archive::default());
    archive.broken.store(true, Ordering::Relaxed);
    let providers = Providers {
        news: archive.clone(),
        ..Providers::kdx(ADMIN_PASSWORD)
    };
    let addr = start(providers).await;
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    for _ in 0..6 {
        boss.post_news(GENERAL_NEWS, b"s", &[b'x'; 0x3f5])
            .await
            .unwrap();
    }
    let left = boss.news(GENERAL_NEWS).await.unwrap().messages;
    let ids: Vec<u32> = left.iter().map(|m| m.message_id).collect();
    assert_eq!(ids, [1, 2, 3, 4, 5, 6]);
    let saved = archive.inner.groups().unwrap();
    assert_eq!(saved[0].messages.len(), 6, "the post is saved too");

    archive.broken.store(false, Ordering::Relaxed);
    boss.post_news(GENERAL_NEWS, b"s", b"x").await.unwrap();
    assert_eq!(
        archive.taken.lock().unwrap().len(),
        4,
        "the next post archives them"
    );
}

/// News that can't be read, and whether it was saved over.
#[derive(Default)]
struct NoNews {
    saved: AtomicBool,
}

#[async_trait]
impl NewsProvider for NoNews {
    fn groups(&self) -> Result<Vec<Newsgroup>, StoreError> {
        Err(StoreError::failed("disk gone"))
    }
    async fn save(&self, _: Vec<Newsgroup>) -> Result<(), StoreError> {
        self.saved.store(true, Ordering::Relaxed);
        Ok(())
    }
}

#[test]
fn a_server_does_not_start_without_its_news() {
    let news = Arc::new(NoNews::default());
    let providers = Providers {
        news: news.clone(),
        ..Providers::kdx(ADMIN_PASSWORD)
    };
    let table = kdx_test_tables::table(Story::Kdx);
    let err = Server::new(ServerConfig::default(), providers, table).unwrap_err();
    assert!(matches!(err, StartError::Store(StoreError::Failed(_))));
    assert!(!news.saved.load(Ordering::Relaxed));
}
