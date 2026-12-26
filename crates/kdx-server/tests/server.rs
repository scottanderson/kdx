//! Runs the server on loopback and talks to it with `kdx-client`.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use kdx_client::{Client, Connection, Login};
use kdx_proto::msg::admin::{
    Account, AccountClass, AccountClassIndex, ExtraServerInfo, YourAddress,
};
use kdx_proto::msg::server_info::ServerGreeting;
use kdx_proto::msg::user::{MiniUserIcon, UserDeparted, UserId};
use kdx_proto::msg::{Privilege, ServerInfo, UserRecord};
use kdx_proto::session::{Header, MessageType};
use kdx_proto::{AccountKey, Story};
use kdx_server::account::{AccountProvider, InMemoryAccountProvider};
use kdx_server::error::{StartError, StoreError};
use kdx_server::{ConfigError, Providers, Server, ServerConfig, ServerEvent};
use tokio::net::TcpListener;
use tokio::time::timeout;

const ADMIN_PASSWORD: &[u8] = b"lab-only-pw!1";

async fn start() -> (Server, SocketAddr) {
    start_with(ServerConfig::default(), Providers::kdx(ADMIN_PASSWORD)).await
}

async fn start_with(config: ServerConfig, providers: Providers) -> (Server, SocketAddr) {
    let table = kdx_test_tables::table(Story::Kdx);
    let server = Server::new(config, providers, table).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let running = server.clone();
    tokio::spawn(async move { running.run_on(listener).await });
    (server, addr)
}

fn me(nick: &[u8]) -> UserRecord {
    UserRecord {
        nick: nick.to_vec(),
        ..UserRecord::default()
    }
}

async fn login(
    addr: SocketAddr,
    name: &[u8],
    password: &[u8],
    me: &UserRecord,
) -> anyhow::Result<Client> {
    let login = Login {
        name: name.to_vec(),
        password: password.to_vec(),
    };
    Client::login(addr, &login, me, kdx_test_tables::table(Story::Kdx)).await
}

async fn admin(addr: SocketAddr) -> Client {
    login(addr, b"admin", ADMIN_PASSWORD, &me(b"Boss"))
        .await
        .unwrap()
}

async fn guest(addr: SocketAddr, nick: &[u8]) -> Client {
    login(addr, b"", b"", &me(nick)).await.unwrap()
}

/// The next event, or `None` if none comes soon.
async fn try_event(client: &mut Client) -> Option<(Header, Vec<u8>)> {
    timeout(Duration::from_millis(300), client.next_event())
        .await
        .ok()
        .map(|event| event.unwrap())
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

/// The headers a raw connection gets after it sends 100 Set Identity, until none come soon.
async fn login_sequence(addr: SocketAddr) -> Vec<Header> {
    let login = Login {
        name: b"guest".to_vec(),
        password: Vec::new(),
    };
    let table = kdx_test_tables::table(Story::Kdx);
    let mut conn = Connection::connect(addr, &login, &table).await.unwrap();
    conn.send(MessageType::SET_IDENTITY, &me(b"raw").encode().unwrap())
        .await
        .unwrap();
    let mut headers = Vec::new();
    while let Ok(received) = timeout(Duration::from_millis(300), conn.recv()).await {
        headers.push(received.unwrap().0);
    }
    headers
}

fn kinds(headers: &[Header]) -> Vec<MessageType> {
    headers.iter().map(|h| h.kind).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn admin_gets_the_user_list_and_server_info() {
    let (_server, addr) = start().await;
    let mut boss = admin(addr).await;
    assert_eq!(boss.info.version, 1620);
    assert_eq!(boss.info.compat_level, 2);
    assert_eq!(boss.info.can_modify_settings, 1);
    assert_eq!(boss.info.name, b"New Server");
    assert_eq!(boss.users.len(), 1);
    assert_eq!(boss.users[0].user_id, boss.info.user_id);
    assert_eq!(boss.users[0].nick, b"Boss");
    assert_eq!(boss.users[0].account_color.encode(), [0xff, 0, 0]);
    assert!(
        try_event(&mut boss).await.is_none(),
        "no greeting or icon is set"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_login_sequence_comes_in_order() {
    let providers = Providers::kdx(ADMIN_PASSWORD);
    let mut class = providers
        .accounts
        .class(AccountClassIndex(2))
        .await
        .unwrap()
        .unwrap();
    class.privileges.insert(Privilege::JoinChat);
    class.privileges.insert(Privilege::JoinChatOnConnect);
    providers.accounts.set_class(class).await.unwrap();
    let config = ServerConfig {
        greeting: b"hi".to_vec(),
        greeting_enabled: true,
        icon: vec![1, 2, 3, 4],
        ..ServerConfig::default()
    };
    let (_server, addr) = start_with(config, providers).await;
    let headers = login_sequence(addr).await;
    for pair in headers.windows(2) {
        assert_eq!(pair[1].txid, pair[0].txid.wrapping_add(1), "txids count up");
    }
    assert!(headers.iter().all(|h| !h.is_reply()));
    assert_eq!(
        kinds(&headers),
        [
            MessageType::USER_LIST,
            MessageType::SERVER_INFO,
            MessageType::SERVER_GREETING,
            MessageType::SERVER_ICON,
            MessageType::MUST_JOIN_CHAT,
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disabled_greeting_is_not_sent_at_login() {
    let config = ServerConfig {
        greeting: b"hi".to_vec(),
        greeting_enabled: false,
        ..ServerConfig::default()
    };
    let (_server, addr) = start_with(config, Providers::kdx(ADMIN_PASSWORD)).await;
    assert_eq!(
        kinds(&login_sequence(addr).await),
        [MessageType::USER_LIST, MessageType::SERVER_INFO]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_guest_logs_in_and_others_see_it() {
    let (_server, addr) = start().await;
    let mut boss = admin(addr).await;
    let visitor = guest(addr, b"visitor").await;
    assert_eq!(visitor.info.can_modify_settings, 0);
    let me = visitor
        .users
        .iter()
        .find(|u| u.user_id == visitor.info.user_id)
        .unwrap();
    assert_eq!(me.nick, b"visitor", "Guest has Use Any Name");
    let (joined, _) =
        UserRecord::decode(&event(&mut boss, MessageType::USER_JOINED).await).unwrap();
    assert_eq!(joined.user_id, visitor.info.user_id);
    assert_eq!(joined.nick, b"visitor");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_taken_nick_gets_a_number() {
    let (_server, addr) = start().await;
    let _first = guest(addr, b"visitor").await;
    let second = guest(addr, b"visitor").await;
    let me = second
        .users
        .iter()
        .find(|u| u.user_id == second.info.user_id)
        .unwrap();
    assert_eq!(me.nick, b"visitor2");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wrong_password_fails() {
    let (server, addr) = start().await;
    let mut events = server.state().subscribe();
    for (name, password) in [(&b"admin"[..], &b"wrong"[..]), (b"nobody", b"")] {
        assert!(login(addr, name, password, &me(b"x")).await.is_err());
        let failed = timeout(Duration::from_secs(5), async {
            loop {
                if let ServerEvent::LoginFailed { login, .. } = events.recv().await.unwrap() {
                    return login;
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(failed, name);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_later_identity_goes_to_everyone() {
    let (_server, addr) = start().await;
    let mut boss = admin(addr).await;
    let mut visitor = guest(addr, b"visitor").await;
    event(&mut boss, MessageType::USER_JOINED).await;
    let changed = UserRecord {
        info: b"back soon".to_vec(),
        flags: 0x07,
        ..me(b"newname")
    };
    visitor
        .send(MessageType::SET_IDENTITY, &changed.encode().unwrap())
        .await
        .unwrap();
    for client in [&mut boss, &mut visitor] {
        let (record, _) =
            UserRecord::decode(&event(client, MessageType::USER_CHANGED).await).unwrap();
        assert_eq!(record.nick, b"newname");
        assert_eq!(record.info, b"back soon");
        assert_eq!(record.flags, UserRecord::FADE, "the client sets only bit 2");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_hidden_marker_is_removed_from_the_info() {
    const MARKER: [u8; 0x17] = [
        0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x6b, 0x6c, 0x6d, 0x63, 0x69,
        0x57, 0x58, 0x3c, 0x30, 0x67, 0xe2, 0x82, 0xac,
    ];
    let (_server, addr) = start().await;
    let mut info = b"hello".to_vec();
    info.extend_from_slice(&MARKER);
    let record = UserRecord {
        info,
        flags: 0x07,
        ..me(b"marked")
    };
    let client = login(addr, b"", b"", &record).await.unwrap();
    let me = &client.users[0];
    assert_eq!(me.info, b"hello");
    assert_eq!(me.flags, UserRecord::FADE | UserRecord::MARKER);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_closed_connection_departs() {
    let (_server, addr) = start().await;
    let mut boss = admin(addr).await;
    let visitor = guest(addr, b"visitor").await;
    let id = visitor.info.user_id;
    drop(visitor);
    let departed =
        UserDeparted::decode(&event(&mut boss, MessageType::USER_DEPARTED).await).unwrap();
    assert_eq!(departed.user_id, id);
    assert_eq!(departed.kind, UserDeparted::KIND_NOTICE);
}

#[tokio::test(flavor = "multi_thread")]
async fn ping_gets_pong() {
    let (_server, addr) = start().await;
    let mut boss = admin(addr).await;
    let pong = boss.request(MessageType::PING, &[]).await.unwrap();
    assert!(pong.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mini_user_icon_change_goes_to_everyone() {
    let (_server, addr) = start().await;
    let mut boss = admin(addr).await;
    let mut visitor = guest(addr, b"visitor").await;
    let id = visitor.info.user_id;
    let away = MiniUserIcon {
        index: 1,
        ..MiniUserIcon::default()
    };
    visitor
        .send(MessageType::SET_MINI_USER_ICON, &away.encode())
        .await
        .unwrap();
    let mut expected = id.0.to_be_bytes().to_vec();
    expected.extend_from_slice(&[1, 0, 0, 0]);
    for client in [&mut boss, &mut visitor] {
        let changed = event(client, MessageType::MINI_USER_ICON_CHANGED).await;
        assert_eq!(changed, expected, "as in linux-server-settings frame 213");
    }
    visitor
        .send(MessageType::SET_MINI_USER_ICON, &away.encode())
        .await
        .unwrap();
    assert!(
        try_event(&mut visitor).await.is_none(),
        "the same value is not sent again"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn message_112_sends_the_greeting_or_why_there_is_none() {
    let (server, addr) = start().await;
    let mut boss = admin(addr).await;
    let greeting = async |boss: &mut Client| {
        boss.send(MessageType::REQUEST_GREETING, &[]).await.unwrap();
        ServerGreeting::decode(&event(boss, MessageType::SERVER_GREETING).await)
            .unwrap()
            .text
    };
    assert_eq!(greeting(&mut boss).await, b"(No greeting.)");
    server
        .state()
        .set_config(ServerConfig {
            greeting: b"hi".to_vec(),
            greeting_enabled: false,
            ..ServerConfig::default()
        })
        .unwrap();
    assert_eq!(greeting(&mut boss).await, b"(Greeting disabled.)");
    server
        .state()
        .set_config(ServerConfig {
            greeting: b"hi".to_vec(),
            greeting_enabled: true,
            ..ServerConfig::default()
        })
        .unwrap();
    assert_eq!(greeting(&mut boss).await, b"hi");
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_that_105_cannot_carry_are_refused() {
    let (server, addr) = start().await;
    let long_name = ServerConfig {
        name: vec![b'n'; 0x40],
        ..ServerConfig::default()
    };
    let too_long = ConfigError::TooLong {
        field: "name",
        max: 0x3f,
    };
    assert_eq!(
        server.state().set_config(long_name.clone()),
        Err(too_long.clone())
    );
    assert_eq!(server.state().config(), ServerConfig::default());
    let table = kdx_test_tables::table(Story::Kdx);
    assert_eq!(
        Server::new(long_name, Providers::kdx(b""), table).err(),
        Some(StartError::Config(too_long))
    );
    let longest = ServerConfig {
        name: vec![b'n'; 0x3f],
        description: vec![b'd'; 0xff],
        address: vec![b'a'; 0x7f],
        ..ServerConfig::default()
    };
    server.state().set_config(longest.clone()).unwrap();
    let boss = admin(addr).await;
    assert_eq!(boss.info.name, longest.name);
    assert_eq!(boss.info.address, longest.address);
}

#[tokio::test(flavor = "multi_thread")]
async fn extra_server_info_and_my_address() {
    let (_server, addr) = start().await;
    let mut boss = admin(addr).await;
    let extra = boss
        .request(MessageType::GET_EXTRA_SERVER_INFO, &[])
        .await
        .unwrap();
    let extra = ExtraServerInfo::decode(&extra).unwrap();
    assert_eq!(extra.os_kind, 0x1000);
    assert_eq!(extra.os_version, 1000);
    assert!(!extra.os.is_empty());
    let address = boss
        .request(MessageType::GET_MY_ADDRESS, &[])
        .await
        .unwrap();
    let address = YourAddress::decode(&address).unwrap();
    assert!(
        address.0.starts_with(b"127.0.0.1:"),
        "{:?}",
        address.0.escape_ascii().to_string()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transfer_connection_attaches_with_the_session_key() {
    let (server, addr) = start().await;
    let boss = admin(addr).await;
    let table = kdx_test_tables::table(Story::Kdx);
    let ServerInfo {
        user_id,
        session_key,
        ..
    } = boss.info.clone();
    let transfer = Connection::attach(addr, user_id, &session_key, &table)
        .await
        .unwrap();
    assert_eq!(
        server.state().users().len(),
        1,
        "a transfer is not in the user list"
    );
    let wrong = AccountKey::from_bytes([0; AccountKey::LEN]);
    assert!(Connection::attach(addr, user_id, &wrong, &table)
        .await
        .is_err());
    assert!(
        Connection::attach(addr, UserId(user_id.0 + 100), &session_key, &table)
            .await
            .is_err()
    );
    drop(boss);
    drop(transfer);
}

/// Accounts whose classes can't be read, and whether an account was written.
#[derive(Default)]
struct NoClasses {
    inner: InMemoryAccountProvider,
    written: AtomicBool,
}

#[kdx_server::async_trait]
impl AccountProvider for NoClasses {
    async fn account(&self, login: &[u8]) -> Result<Option<Account>, StoreError> {
        self.inner.account(login).await
    }
    async fn accounts(&self) -> Result<Vec<Account>, StoreError> {
        self.inner.accounts().await
    }
    async fn create(&self, account: Account) -> Result<(), StoreError> {
        self.inner.create(account).await
    }
    async fn update(&self, _: &[u8], _: Account) -> Result<(), StoreError> {
        self.written.store(true, Ordering::Relaxed);
        Ok(())
    }
    async fn delete(&self, login: &[u8]) -> Result<Account, StoreError> {
        self.inner.delete(login).await
    }
    async fn classes(&self) -> Result<Vec<AccountClass>, StoreError> {
        Err(StoreError::failed("disk gone"))
    }
    async fn set_class(&self, class: AccountClass) -> Result<(), StoreError> {
        self.inner.set_class(class).await
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_account_read_refuses_the_login() {
    let accounts = Arc::new(NoClasses::default());
    let key = AccountKey::from_password(ADMIN_PASSWORD);
    accounts
        .create(kdx_server::defaults::admin(&key, 0))
        .await
        .unwrap();
    let providers = Providers {
        accounts: accounts.clone(),
        ..Providers::kdx(ADMIN_PASSWORD)
    };
    let (_server, addr) = start_with(ServerConfig::default(), providers).await;
    assert!(
        login(addr, b"admin", ADMIN_PASSWORD, &me(b"Boss"))
            .await
            .is_err(),
        "an account without its class would keep every bit of its own"
    );
    assert!(!accounts.written.load(Ordering::Relaxed));
}

/// Accounts that change right after the first read of the guest account.
struct ChangedAfterRead {
    inner: InMemoryAccountProvider,
    change: std::sync::Mutex<Option<Account>>,
}

#[kdx_server::async_trait]
impl AccountProvider for ChangedAfterRead {
    async fn account(&self, login: &[u8]) -> Result<Option<Account>, StoreError> {
        let found = self.inner.account(login).await;
        let change = self.change.lock().unwrap().take();
        if let Some(account) = change {
            self.inner.update(login, account).await?;
        }
        found
    }
    async fn accounts(&self) -> Result<Vec<Account>, StoreError> {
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
        self.inner.classes().await
    }
    async fn set_class(&self, class: AccountClass) -> Result<(), StoreError> {
        self.inner.set_class(class).await
    }
}

/// Logs in as guest while `change` alters the account during the handshake.
///
/// Returns the login, the server, and the account as changed and as kept.
async fn change_during_login(
    change: impl FnOnce(&mut Account),
) -> (anyhow::Result<Client>, Server, Account, Account) {
    let kdx = Providers::kdx(ADMIN_PASSWORD).accounts;
    let mut changed = kdx.account(b"guest").await.unwrap().unwrap();
    change(&mut changed);
    let accounts = Arc::new(ChangedAfterRead {
        inner: InMemoryAccountProvider::new(
            kdx.accounts().await.unwrap(),
            kdx.classes().await.unwrap(),
        ),
        change: std::sync::Mutex::new(Some(changed.clone())),
    });
    let providers = Providers {
        accounts: accounts.clone(),
        ..Providers::kdx(ADMIN_PASSWORD)
    };
    let (server, addr) = start_with(ServerConfig::default(), providers).await;
    let guest = login(addr, b"", b"", &me(b"visitor")).await;
    let kept = accounts.account(b"guest").await.unwrap().unwrap();
    (guest, server, changed, kept)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_keeps_an_account_change_made_during_the_handshake() {
    let (guest, server, changed, kept) = change_during_login(|guest| {
        guest.privileges.insert(Privilege::Broadcast);
        guest.privilege_mask.insert(Privilege::Broadcast);
    })
    .await;
    let guest = guest.unwrap();
    let user = server.state().user(guest.info.user_id).unwrap();
    assert!(user.can(Privilege::Broadcast), "the session has the change");
    assert!(kept.last_login > 0);
    assert_eq!(
        Account {
            last_login: changed.last_login,
            ..kept
        },
        changed
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_password_change_during_the_handshake_refuses_the_login() {
    let (guest, _, changed, kept) =
        change_during_login(|guest| guest.key = Some(AccountKey::from_password(b"new"))).await;
    assert!(guest.is_err());
    assert_eq!(kept, changed);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_login_after_the_shutdown_closes() {
    let table = kdx_test_tables::table(Story::Kdx);
    let providers = Providers::kdx(ADMIN_PASSWORD);
    let server = Server::new(ServerConfig::default(), providers, table.clone()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    server.state().shutdown();
    let serving = tokio::spawn(async move {
        let (stream, peer) = listener.accept().await.unwrap();
        server.serve(stream, peer).await;
    });
    let guest = Login {
        name: b"guest".to_vec(),
        password: Vec::new(),
    };
    let _conn = Connection::connect(addr, &guest, &table).await;
    timeout(Duration::from_secs(5), serving)
        .await
        .expect("the session ends")
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_session_leaves_the_user_list() {
    let (_client, stream) = tokio::io::duplex(1024);
    let table = kdx_test_tables::table(Story::Kdx);
    let providers = Providers::kdx(ADMIN_PASSWORD);
    let server = Server::new(ServerConfig::default(), providers, table).unwrap();
    let peer = "127.0.0.1:1".parse().unwrap();
    let mut serving = Box::pin(server.serve(stream, peer));
    let running = timeout(Duration::from_millis(10), &mut serving).await;
    assert!(running.is_err());
    assert_eq!(server.state().users().len(), 1);
    drop(serving);
    assert!(server.state().users().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_mapped_address_counts_as_its_ipv4_address() {
    let (_client, stream) = tokio::io::duplex(1024);
    let table = kdx_test_tables::table(Story::Kdx);
    let providers = Providers::kdx(ADMIN_PASSWORD);
    let server = Server::new(ServerConfig::default(), providers, table).unwrap();
    let peer = "[::ffff:192.0.2.1]:5".parse().unwrap();
    let mut serving = Box::pin(server.serve(stream, peer));
    assert!(futures_util::poll!(&mut serving).is_pending());
    let users = server.state().users();
    assert_eq!(users[0].address, "192.0.2.1:5".parse().unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_session_key_keeps_half_of_the_account_key() {
    let (_server, addr) = start().await;
    let first = admin(addr).await.info.session_key;
    let second = admin(addr).await.info.session_key;
    let half = AccountKey::LEN / 2;
    let account = AccountKey::from_password(ADMIN_PASSWORD);
    assert_eq!(first.as_bytes()[..half], account.as_bytes()[..half]);
    assert_eq!(second.as_bytes()[..half], account.as_bytes()[..half]);
    assert_ne!(first.as_bytes()[half..], second.as_bytes()[half..]);
}
