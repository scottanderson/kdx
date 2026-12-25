//! Account and class requests, against a server on loopback.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use kdx_client::{Client, Login, ServerError};
use kdx_proto::msg::admin::{Account, AccountClass, AccountClassIndex, AccountListEntry};
use kdx_proto::msg::{Color, Privilege, Privileges, UserRecord};
use kdx_proto::session::MessageType;
use kdx_proto::{AccountKey, ErrorCode, Story};
use kdx_server::account::{AccountProvider, InMemoryAccountProvider};
use kdx_server::error::StoreError;
use kdx_server::{defaults, Providers, Server, ServerConfig};
use tokio::net::TcpListener;
use tokio::time::timeout;

const ADMIN_PASSWORD: &[u8] = b"lab-only-pw!1";
const USER_CLASS: AccountClassIndex = AccountClassIndex(1);

async fn start() -> SocketAddr {
    start_with(Providers::kdx(ADMIN_PASSWORD)).await
}

async fn start_with(providers: Providers) -> SocketAddr {
    let table = kdx_test_tables::table(Story::Kdx);
    let server = Server::new(ServerConfig::default(), providers, table).unwrap();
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
        nick: b"chosen".to_vec(),
        ..UserRecord::default()
    };
    Client::login(addr, &login, &me, kdx_test_tables::table(Story::Kdx)).await
}

async fn admin(addr: SocketAddr) -> Client {
    login(addr, b"admin", ADMIN_PASSWORD).await.unwrap()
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

/// An account in the User class with `password`, which sets `own` itself.
fn member(login: &[u8], password: &[u8], own: &[Privilege]) -> Account {
    Account {
        key: Some(AccountKey::from_password(password)),
        privileges: Privileges::of(own),
        privilege_mask: Privileges::of(own),
        class_index: USER_CLASS,
        login: login.to_vec(),
        name: login.to_ascii_uppercase(),
        ..Account::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn accounts_can_be_made_changed_and_deleted() {
    let addr = start().await;
    let mut boss = admin(addr).await;
    let account = Account {
        privilege_mask: Privileges::of(&[Privilege::UseAnyName]),
        name: b"Ali\tce".to_vec(),
        ..member(b"alice", b"pw", &[])
    };
    boss.create_account(&account).await.unwrap();
    let err = boss.create_account(&account).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::EXISTS);

    let stored = boss.account(b"alice").await.unwrap();
    assert!(stored.has_password);
    assert_eq!(stored.key, None, "510 never holds the key");
    assert_eq!(stored.ignored_21, [0; 31]);
    assert_eq!(stored.editor, b"admin");
    assert_eq!(stored.name, b"Alice", "the name is filtered");
    assert_eq!(stored.created, stored.modified);
    assert_eq!(stored.last_login, 0);

    let mut alice = login(addr, b"alice", b"pw").await.unwrap();
    let me = alice
        .users
        .iter()
        .find(|u| u.user_id == alice.info.user_id)
        .unwrap();
    assert_eq!(me.nick, b"Alice", "the mask takes Use Any Name away");
    let err = alice.accounts().await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::ACCESS_DENIED);
    alice.change_password(b"new").await.unwrap();
    assert!(login(addr, b"alice", b"pw").await.is_err());
    login(addr, b"alice", b"new").await.unwrap();

    let renamed = Account {
        login: b"alicia".to_vec(),
        editor: b"alice".to_vec(),
        key: None,
        ..account.clone()
    };
    tokio::time::sleep(Duration::from_millis(5)).await;
    boss.set_account(&renamed).await.unwrap();
    let list = boss.accounts().await.unwrap();
    let logins: Vec<&[u8]> = list.iter().map(|a| &a.login[..]).collect();
    assert_eq!(logins, [&b"admin"[..], b"alicia", b"guest"], "byte order");
    let saved = boss.account(b"alicia").await.unwrap();
    assert!(saved.modified > saved.created);
    assert_eq!(
        list[1].modified, saved.modified,
        "513 lists the modification time"
    );
    login(addr, b"alicia", b"new")
        .await
        .expect("a zero key keeps the password");

    let err = boss.delete_account(b"admin").await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::ACCESS_DENIED, "admin has Override");
    boss.delete_account(b"alicia").await.unwrap();
    let deleted = event(&mut boss, MessageType::ACCOUNT_DELETED).await;
    assert_eq!(deleted, b"alicia");
    let err = boss.delete_account(b"alicia").await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread")]
async fn bad_requests_get_their_errors() {
    let addr = start().await;
    let mut boss = admin(addr).await;
    for bad in [&b""[..], b" lead", b"trail ", b"tab\there"] {
        let err = boss
            .create_account(&member(bad, b"pw", &[]))
            .await
            .unwrap_err();
        assert_eq!(
            code(&err),
            ErrorCode::INVALID_VALUE,
            "{}",
            bad.escape_ascii()
        );
    }
    let no_class = Account {
        class_index: AccountClassIndex(99),
        ..member(b"lost", b"pw", &[])
    };
    let err = boss.create_account(&no_class).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::INVALID_VALUE);
    let err = boss.account(b"nobody").await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
    let unknown = Account {
        editor: b"nobody".to_vec(),
        ..member(b"nobody", b"pw", &[])
    };
    let err = boss.set_account(&unknown).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
    let taken = Account {
        editor: b"guest".to_vec(),
        ..member(b"admin", b"", &[])
    };
    let err = boss.set_account(&taken).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::EXISTS);
    let err = boss
        .request(MessageType::GET_ACCOUNT_CLASS, &[])
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::INVALID_VALUE);
    let err = boss
        .request(MessageType::GET_ACCOUNT_CLASS, &[99])
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_requester_cannot_give_privileges_it_lacks() {
    let addr = start().await;
    let mut boss = admin(addr).await;
    let keeper = member(
        b"keeper",
        b"pw",
        &[Privilege::CreateAccounts, Privilege::ModifyAccounts],
    );
    boss.create_account(&keeper).await.unwrap();
    let mut keeper = login(addr, b"keeper", b"pw").await.unwrap();

    let greedy = member(b"greedy", b"pw", &[Privilege::Override]);
    let err = keeper.create_account(&greedy).await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::PRIVILEGE_NOT_HELD);
    let colored = member(
        b"colored",
        b"pw",
        &[Privilege::ColorOverridesClass, Privilege::JoinChatOnConnect],
    );
    keeper
        .create_account(&colored)
        .await
        .expect("bits 3 and 36 do not count");

    let classes = boss.account_classes().await.unwrap();
    let mut user = boss_class(&mut boss, USER_CLASS).await;
    user.privileges |= Privileges::of(&[Privilege::ShutdownServer]);
    let err = keeper
        .request(MessageType::SET_ACCOUNT_CLASS, &user.encode_set().unwrap())
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::PRIVILEGE_NOT_HELD);
    assert_eq!(boss.account_classes().await.unwrap(), classes);

    let err = keeper.delete_account(b"admin").await.unwrap_err();
    assert_eq!(code(&err), ErrorCode::ACCESS_DENIED);
}

async fn boss_class(boss: &mut Client, index: AccountClassIndex) -> AccountClass {
    let reply = boss
        .request(MessageType::GET_ACCOUNT_CLASS, &index.encode())
        .await
        .unwrap();
    AccountClass::decode_info(&reply).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_class_change_reaches_its_users_at_once() {
    let addr = start().await;
    let mut boss = admin(addr).await;
    boss.create_account(&member(b"peer", b"pw", &[]))
        .await
        .unwrap();
    let mut peer = login(addr, b"peer", b"pw").await.unwrap();
    let peer_id = peer.info.user_id;
    assert!(peer.accounts().await.is_err());

    let mut user = boss_class(&mut boss, USER_CLASS).await;
    assert_eq!(user.editor, b"");
    user.privileges |= Privileges::of(&[Privilege::ViewAccounts]);
    user.color = Color {
        r: 0,
        g: 0x80,
        b: 0,
    };
    user.name = b"Members\r\n".to_vec();
    boss.request(MessageType::SET_ACCOUNT_CLASS, &user.encode_set().unwrap())
        .await
        .unwrap();

    let changed = event(&mut boss, MessageType::USER_CHANGED).await;
    let record = UserRecord::decode_list(&changed).unwrap().remove(0);
    assert_eq!(record.user_id, peer_id);
    assert_eq!(record.account_color, user.color);
    peer.accounts()
        .await
        .expect("the new privilege applies at once");

    let stored = boss_class(&mut boss, USER_CLASS).await;
    assert_eq!(stored.name, b"Members");
    assert_eq!(stored.editor, b"admin");
    assert!(stored.modified > 0);

    let listed = boss.accounts().await.unwrap();
    let entry = listed.iter().find(|a| a.login == b"peer").unwrap();
    assert_eq!(entry.color, user.color);
    assert_eq!(entry.overrides, 0);
    let admin = listed.iter().find(|a| a.login == b"admin").unwrap();
    assert_eq!(admin.overrides, AccountListEntry::TURNS_ON);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_renamed_account_keeps_its_users() {
    let addr = start().await;
    let mut boss = admin(addr).await;
    boss.create_account(&member(b"peer", b"pw", &[]))
        .await
        .unwrap();
    let mut peer = login(addr, b"peer", b"pw").await.unwrap();
    let renamed = Account {
        login: b"pal".to_vec(),
        editor: b"peer".to_vec(),
        key: None,
        ..member(b"peer", b"", &[Privilege::ChangeOwnPassword])
    };
    boss.set_account(&renamed).await.unwrap();
    peer.change_password(b"next")
        .await
        .expect("the user follows the new login");
    login(addr, b"pal", b"next").await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn create_and_set_class_ignore_the_editor_length() {
    let addr = start().await;
    let mut boss = admin(addr).await;
    let mut account = member(b"short", b"pw", &[]).encode_create().unwrap();
    account[0x7d] = 0xff;
    boss.request(MessageType::CREATE_ACCOUNT, &account)
        .await
        .expect("507 does not count the editor login");
    assert_eq!(boss.account(b"short").await.unwrap().editor, b"admin");

    let mut class = boss_class(&mut boss, USER_CLASS)
        .await
        .encode_set()
        .unwrap();
    class[0x36] = 0xff;
    boss.request(MessageType::SET_ACCOUNT_CLASS, &class)
        .await
        .expect("504 does not count the editor login");
    assert_eq!(boss_class(&mut boss, USER_CLASS).await.editor, b"admin");
}

/// Accounts whose reads fail while `broken` is set.
struct Breakable {
    inner: InMemoryAccountProvider,
    broken: AtomicBool,
}

impl Breakable {
    fn check(&self) -> Result<(), StoreError> {
        match self.broken.load(Ordering::Relaxed) {
            true => Err(StoreError::failed("disk gone")),
            false => Ok(()),
        }
    }
}

#[kdx_server::async_trait]
impl AccountProvider for Breakable {
    async fn account(&self, login: &[u8]) -> Result<Option<Account>, StoreError> {
        self.check()?;
        self.inner.account(login).await
    }
    async fn accounts(&self) -> Result<Vec<Account>, StoreError> {
        self.check()?;
        self.inner.accounts().await
    }
    async fn create(&self, account: Account) -> Result<(), StoreError> {
        self.inner.create(account).await
    }
    async fn update(&self, login: &[u8], account: Account) -> Result<(), StoreError> {
        self.inner.update(login, account).await
    }
    async fn delete(&self, login: &[u8]) -> Result<Account, StoreError> {
        self.inner.delete(login).await
    }
    async fn classes(&self) -> Result<Vec<AccountClass>, StoreError> {
        self.check()?;
        self.inner.classes().await
    }
    async fn set_class(&self, class: AccountClass) -> Result<(), StoreError> {
        self.inner.set_class(class).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_read_refuses_the_request_and_changes_nothing() {
    let accounts = Arc::new(Breakable {
        inner: InMemoryAccountProvider::new(
            vec![defaults::admin(
                &AccountKey::from_password(ADMIN_PASSWORD),
                0,
            )],
            defaults::classes(0),
        ),
        broken: AtomicBool::new(false),
    });
    let addr = start_with(Providers {
        accounts: accounts.clone(),
        ..Providers::kdx(ADMIN_PASSWORD)
    })
    .await;
    let mut boss = admin(addr).await;
    boss.create_account(&member(b"alice", b"pw", &[]))
        .await
        .unwrap();
    let class = boss_class(&mut boss, USER_CLASS).await;
    let before = (
        accounts.inner.accounts().await.unwrap(),
        accounts.inner.classes().await.unwrap(),
    );

    accounts.broken.store(true, Ordering::Relaxed);
    let bob = member(b"bob", b"pw", &[]);
    let errors = [
        boss.create_account(&bob).await.unwrap_err(),
        boss.set_account(&Account {
            editor: b"alice".to_vec(),
            ..bob.clone()
        })
        .await
        .unwrap_err(),
        boss.account(b"alice").await.unwrap_err(),
        boss.accounts().await.unwrap_err(),
        boss.request(MessageType::GET_ACCOUNT_CLASS, &USER_CLASS.encode())
            .await
            .unwrap_err(),
        boss.account_classes().await.unwrap_err(),
        boss.request(MessageType::SET_ACCOUNT_CLASS, &class.encode_set().unwrap())
            .await
            .unwrap_err(),
        boss.request(MessageType::DELETE_ACCOUNT, b"alice")
            .await
            .unwrap_err(),
        boss.change_password(b"new").await.unwrap_err(),
    ];
    for (i, err) in errors.iter().enumerate() {
        assert_eq!(code(err), ErrorCode::UNKNOWN, "request {i}");
    }
    let after = (
        accounts.inner.accounts().await.unwrap(),
        accounts.inner.classes().await.unwrap(),
    );
    assert_eq!(before, after);
}

/// Accounts that take a while to read one.
struct SlowReads(InMemoryAccountProvider);

#[kdx_server::async_trait]
impl AccountProvider for SlowReads {
    async fn account(&self, login: &[u8]) -> Result<Option<Account>, StoreError> {
        let found = self.0.account(login).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        found
    }
    async fn accounts(&self) -> Result<Vec<Account>, StoreError> {
        self.0.accounts().await
    }
    async fn create(&self, account: Account) -> Result<(), StoreError> {
        self.0.create(account).await
    }
    async fn update(&self, login: &[u8], account: Account) -> Result<(), StoreError> {
        self.0.update(login, account).await
    }
    async fn delete(&self, login: &[u8]) -> Result<Account, StoreError> {
        self.0.delete(login).await
    }
    async fn classes(&self) -> Result<Vec<AccountClass>, StoreError> {
        self.0.classes().await
    }
    async fn set_class(&self, class: AccountClass) -> Result<(), StoreError> {
        self.0.set_class(class).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_changes_to_one_account_at_once_both_stay() {
    let alice = member(b"alice", b"pw", &[]);
    let accounts = Arc::new(SlowReads(InMemoryAccountProvider::new(
        vec![
            defaults::admin(&AccountKey::from_password(ADMIN_PASSWORD), 0),
            alice.clone(),
        ],
        defaults::classes(0),
    )));
    let addr = start_with(Providers {
        accounts: accounts.clone(),
        ..Providers::kdx(ADMIN_PASSWORD)
    })
    .await;
    let mut boss = admin(addr).await;
    let mut user = login(addr, b"alice", b"pw").await.unwrap();
    let renamed = Account {
        key: None,
        name: b"Alice B".to_vec(),
        editor: b"alice".to_vec(),
        ..alice
    };
    let (set, password) = tokio::join!(boss.set_account(&renamed), user.change_password(b"new"));
    set.unwrap();
    password.unwrap();
    let kept = accounts.0.account(b"alice").await.unwrap().unwrap();
    assert_eq!(kept.name, b"Alice B");
    assert_eq!(kept.key, Some(AccountKey::from_password(b"new")));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_account_with_no_key_can_not_log_in() {
    let bob = Account {
        key: None,
        ..member(b"bob", b"", &[])
    };
    let accounts = vec![member(b"alice", b"", &[]), bob];
    let accounts = InMemoryAccountProvider::new(accounts, defaults::classes(0));
    let addr = start_with(Providers {
        accounts: Arc::new(accounts),
        ..Providers::kdx(ADMIN_PASSWORD)
    })
    .await;
    login(addr, b"alice", b"").await.unwrap();
    assert!(login(addr, b"bob", b"").await.is_err());
}
