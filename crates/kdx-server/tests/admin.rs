//! Disconnects, bans, user info, the connection monitor, the history, and shutdown, against a server on loopback.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use kdx_client::{Client, Connection, Login, ServerError};
use kdx_proto::msg::admin::{
    Account, AccountClassIndex, DisconnectMessage, DisconnectUser, HistoryList, HistoryRecord,
    MonitoredConnection, ShutdownServer,
};
use kdx_proto::msg::news::{NewsgroupId, NewsgroupInfo};
use kdx_proto::msg::server_info::ServerSettings;
use kdx_proto::msg::user::UserId;
use kdx_proto::msg::{Privilege, Privileges, UserRecord};
use kdx_proto::session::MessageType;
use kdx_proto::{AccountKey, ErrorCode, Story};
use kdx_server::error::{StartError, StoreError};
use kdx_server::settings::{InMemorySettingsProvider, SettingsProvider};
use kdx_server::{ConfigError, Providers, Server, ServerConfig};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio::time::timeout;

const ADMIN_PASSWORD: &[u8] = b"lab-only-pw!1";

async fn start(providers: Providers) -> SocketAddr {
    let table = kdx_test_tables::table(Story::Kdx);
    let server = Server::new(ServerConfig::default(), providers, table).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { server.run_on(listener).await });
    addr
}

async fn login(addr: SocketAddr, name: &[u8], password: &[u8], nick: &[u8]) -> Client {
    let login = Login {
        name: name.to_vec(),
        password: password.to_vec(),
    };
    let me = UserRecord {
        nick: nick.to_vec(),
        info: b"about me".to_vec(),
        ..UserRecord::default()
    };
    Client::login(addr, &login, &me, kdx_test_tables::table(Story::Kdx))
        .await
        .unwrap()
}

async fn admin(addr: SocketAddr) -> Client {
    login(addr, b"admin", ADMIN_PASSWORD, b"Boss").await
}

/// Makes an account in the User class with only `own` privileges, and logs it in.
async fn member(boss: &mut Client, addr: SocketAddr, name: &[u8], own: &[Privilege]) -> Client {
    let mut privileges = vec![Privilege::CanLogin];
    privileges.extend_from_slice(own);
    let account = Account {
        key: Some(AccountKey::from_password(b"pw")),
        privileges: Privileges::of(&privileges),
        privilege_mask: Privileges::decode([0xff; Privileges::LEN]),
        class_index: AccountClassIndex(1),
        login: name.to_vec(),
        name: name.to_vec(),
        ..Account::default()
    };
    boss.create_account(&account).await.unwrap();
    login(addr, name, b"pw", name).await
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

/// The history records that come soon.
async fn records(client: &mut Client) -> Vec<HistoryRecord> {
    let mut records = Vec::new();
    while let Ok(Ok((header, payload))) =
        timeout(Duration::from_millis(300), client.next_event()).await
    {
        if header.kind == MessageType::SERVER_HISTORY_ADDED {
            records.push(HistoryRecord::decode_added(&payload).unwrap());
        }
    }
    records
}

/// Whether the server closes the client's connection soon.
async fn closed(client: &mut Client) -> bool {
    timeout(Duration::from_secs(5), async {
        while client.next_event().await.is_ok() {}
    })
    .await
    .is_ok()
}

fn disconnect(user_id: UserId, ban_seconds: u32, options: u8, message: &[u8]) -> Vec<u8> {
    DisconnectUser {
        user_id,
        ban_seconds,
        options,
        message: message.to_vec(),
        ..DisconnectUser::default()
    }
    .encode()
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_ban_tells_the_user_and_denies_the_address() {
    let saved = Arc::new(InMemorySettingsProvider::default());
    let addr = start(Providers {
        settings: saved.clone(),
        ..Providers::kdx(ADMIN_PASSWORD)
    })
    .await;
    let mut boss = admin(addr).await;
    let mut victim = login(addr, b"", b"", b"victim").await;
    let victim_id = victim.info.user_id;

    boss.request(
        MessageType::DISCONNECT_USER,
        &disconnect(victim_id, 60, 0, b"bye"),
    )
    .await
    .unwrap();
    let notice =
        DisconnectMessage::decode(&event(&mut victim, MessageType::DISCONNECT_MESSAGE).await)
            .unwrap();
    assert_eq!(notice.user_id, boss.info.user_id);
    assert_eq!(notice.flags, DisconnectMessage::BANNED);
    assert_eq!(notice.message, b"bye");
    assert_eq!(notice.name, b"Boss");
    assert!(closed(&mut victim).await);

    let blob = boss
        .request(MessageType::GET_SERVER_SETTINGS, &[])
        .await
        .unwrap();
    let settings = ServerSettings::decode(&blob).unwrap();
    let [rule] = &settings.allow_deny[..] else {
        panic!("{:?}", settings.allow_deny);
    };
    assert!(!rule.allow());
    assert_eq!(rule.address, b"127.0.0.1");
    assert_eq!(rule.name, b"victim");
    assert_eq!(rule.comments, b"\nBanned by Boss (admin).");
    let left = rule.expires.saturating_sub(kdx_server::time::now());
    assert!((55_000..=60_000).contains(&left), "{left}");
    assert_eq!(saved.saved().unwrap().address_rules, settings.allow_deny);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_disconnect_needs_the_right_privileges() {
    let addr = start(Providers::kdx(ADMIN_PASSWORD)).await;
    let mut boss = admin(addr).await;
    let mut kicker = member(&mut boss, addr, b"kicker", &[Privilege::DisconnectUsers]).await;
    let keeper = member(
        &mut boss,
        addr,
        b"keeper",
        &[Privilege::CannotBeDisconnected],
    )
    .await;
    let mut quiet = login(addr, b"", b"", b"quiet").await;

    let unknown = kicker
        .request(
            MessageType::DISCONNECT_USER,
            &disconnect(UserId(0xffff), 0, 0, b""),
        )
        .await
        .unwrap_err();
    assert_eq!(code(&unknown), ErrorCode::NOT_FOUND);
    let protected = kicker
        .request(
            MessageType::DISCONNECT_USER,
            &disconnect(keeper.info.user_id, 0, 0, b""),
        )
        .await
        .unwrap_err();
    assert_eq!(code(&protected), ErrorCode::ACCESS_DENIED);
    let ban = kicker
        .request(
            MessageType::DISCONNECT_USER,
            &disconnect(quiet.info.user_id, 1, 0, b""),
        )
        .await
        .unwrap_err();
    assert_eq!(code(&ban), ErrorCode::ACCESS_DENIED);
    let short = kicker
        .request(MessageType::DISCONNECT_USER, &[0; 0x17])
        .await
        .unwrap_err();
    assert_eq!(code(&short), ErrorCode::INVALID_VALUE);

    kicker
        .request(
            MessageType::DISCONNECT_USER,
            &disconnect(quiet.info.user_id, 0, DisconnectUser::SILENT, b"unseen"),
        )
        .await
        .unwrap();
    let seen = timeout(Duration::from_secs(5), async {
        let mut seen = Vec::new();
        while let Ok((header, _)) = quiet.next_event().await {
            seen.push(header.kind);
        }
        seen
    })
    .await
    .unwrap();
    assert!(!seen.contains(&MessageType::DISCONNECT_MESSAGE), "{seen:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn user_info_names_the_account_and_its_class() {
    let addr = start(Providers::kdx(ADMIN_PASSWORD)).await;
    let mut boss = admin(addr).await;
    let guest = login(addr, b"", b"", b"visitor").await;
    let info = boss.user_info(guest.info.user_id).await.unwrap();
    assert_eq!(info.user_id, guest.info.user_id);
    assert_eq!(info.nick, b"visitor");
    assert_eq!(info.info, b"about me");
    assert_eq!(info.account_name, b"Guest");
    assert_eq!(info.login, b"guest");
    assert_eq!(info.class_name, b"Guest");
    assert!(info.transfers.is_empty());
    assert!(info.address.starts_with(b"127.0.0.1:"));
    assert!(info.login_time <= info.now);

    let missing = boss
        .request(MessageType::GET_USER_INFO, &0xffff_u32.to_be_bytes())
        .await
        .unwrap_err();
    assert_eq!(code(&missing), ErrorCode::NOT_FOUND);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_connection_monitor_lists_every_connection_while_open() {
    let addr = start(Providers::kdx(ADMIN_PASSWORD)).await;
    let mut boss = admin(addr).await;
    let _guest = login(addr, b"", b"", b"visitor").await;

    let closed = boss
        .request(MessageType::GET_CONNECTION_MONITOR_INFO, &[])
        .await
        .unwrap_err();
    assert_eq!(code(&closed), ErrorCode::PROTOCOL_BREACH);
    boss.send_checked(MessageType::OPEN_CONNECTION_MONITOR, &[])
        .await
        .unwrap();
    let payload = boss
        .request(MessageType::GET_CONNECTION_MONITOR_INFO, &[])
        .await
        .unwrap();
    let list = MonitoredConnection::decode_list(&payload).unwrap();
    let rows: Vec<String> = list
        .iter()
        .map(|c| {
            let text = |s: &[u8]| String::from_utf8_lossy(s).into_owned();
            format!(
                "{} {} {} {}",
                text(&c.nick),
                text(&c.login),
                text(&c.class_name),
                c.class_index
            )
        })
        .collect();
    assert_eq!(
        rows,
        ["Boss admin Administrator 0", "visitor guest Guest 2"]
    );
    boss.send_checked(MessageType::CLOSE_CONNECTION_MONITOR, &[])
        .await
        .unwrap();
    let closed = boss
        .request(MessageType::GET_CONNECTION_MONITOR_INFO, &[])
        .await
        .unwrap_err();
    assert_eq!(code(&closed), ErrorCode::PROTOCOL_BREACH);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_history_records_logins_departures_and_requests() {
    let addr = start(Providers::kdx(ADMIN_PASSWORD)).await;
    let mut boss = admin(addr).await;
    let joined = boss
        .request(MessageType::SERVER_HISTORY_JOIN, &[])
        .await
        .unwrap();
    let list = HistoryList::decode(&joined).unwrap();
    let kinds: Vec<u32> = list.records.iter().map(|r| r.kind.0).collect();
    assert_eq!(kinds, [190, 184, 180]);
    let again = boss
        .request(MessageType::SERVER_HISTORY_JOIN, &[])
        .await
        .unwrap_err();
    assert_eq!(code(&again), ErrorCode::EXISTS);

    let mut guest = login(addr, b"", b"", b"visitor").await;
    let address = format!(
        "127.0.0.1:{}",
        guest_port(&mut boss, guest.info.user_id).await
    );
    guest
        .request(MessageType::GET_CHAT_LIST, &[])
        .await
        .unwrap();
    drop(guest);
    let mut got = Vec::new();
    while got.last().map(|r: &HistoryRecord| r.kind.0) != Some(185) {
        let added = event(&mut boss, MessageType::SERVER_HISTORY_ADDED).await;
        got.push(HistoryRecord::decode_added(&added).unwrap());
    }
    let bad = Login {
        name: b"admin".to_vec(),
        password: b"wrong".to_vec(),
    };
    assert!(
        Connection::connect(addr, &bad, &kdx_test_tables::table(Story::Kdx))
            .await
            .is_err()
    );
    got.extend(records(&mut boss).await);
    got.retain(|r| r.kind != MessageType::GET_USER_INFO);
    let failed = got.pop().unwrap();
    let got: Vec<(u32, Vec<u8>, Vec<u8>)> = got
        .into_iter()
        .map(|r| (r.kind.0, r.nick, r.detail))
        .collect();
    assert_eq!(
        got,
        [
            (184, b"visitor".to_vec(), Vec::new()),
            (214, b"visitor".to_vec(), Vec::new()),
            (185, b"visitor".to_vec(), address.into_bytes()),
        ]
    );
    assert_eq!(failed.kind.0, 191);
    assert_eq!(failed.nick, b"unnamed");
    assert_eq!(
        failed.class_index,
        AccountClassIndex(0xff),
        "no class before the login"
    );
    assert!(failed.detail.starts_with(b"127.0.0.1:"));

    boss.send(MessageType::SERVER_HISTORY_LEAVE, &[])
        .await
        .unwrap();
    let _late = login(addr, b"", b"", b"late").await;
    assert!(records(&mut boss).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn reading_news_is_recorded_only_with_messages() {
    let addr = start(Providers::kdx(ADMIN_PASSWORD)).await;
    let mut boss = admin(addr).await;
    let drop_box = NewsgroupInfo {
        read_classes: 0x8000_0000,
        post_classes: u32::MAX,
        size_limit_kib: 50,
        name: b"drop box".to_vec(),
        ..NewsgroupInfo::default()
    };
    boss.request(MessageType::CREATE_NEWSGROUP, &drop_box.encode().unwrap())
        .await
        .unwrap();
    let mut reader = member(&mut boss, addr, b"reader", &[Privilege::ViewNews]).await;
    boss.request(MessageType::SERVER_HISTORY_JOIN, &[])
        .await
        .unwrap();
    for group_id in [2, 1] {
        reader
            .request(
                MessageType::GET_NEWS_MESSAGES,
                &NewsgroupId(group_id).encode(),
            )
            .await
            .unwrap();
    }
    let got: Vec<(u32, Vec<u8>)> = records(&mut boss)
        .await
        .into_iter()
        .map(|r| (r.kind.0, r.detail))
        .collect();
    assert_eq!(
        got,
        [(607, b"General News".to_vec())],
        "the post-only header writes no record"
    );
}

/// A server on a free port, with the task that ends when the server stops.
async fn running() -> (SocketAddr, JoinHandle<std::io::Result<()>>) {
    let table = kdx_test_tables::table(Story::Kdx);
    let providers = Providers::kdx(ADMIN_PASSWORD);
    let server = Server::new(ServerConfig::default(), providers, table).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let running = tokio::spawn(async move { server.run_on(listener).await });
    (addr, running)
}

/// Sends 174 Shutdown Server and waits for the notice that it runs.
async fn shut_down(boss: &mut Client) {
    let request = ShutdownServer {
        mode: 1,
        ..ShutdownServer::default()
    };
    boss.send(MessageType::SHUTDOWN_SERVER, &request.encode().unwrap())
        .await
        .unwrap();
    event(boss, MessageType::DISCONNECT_MESSAGE).await;
}

/// Waits for the server to stop, for less than the 5 seconds of a shutdown.
async fn stopped(running: JoinHandle<std::io::Result<()>>) {
    timeout(Duration::from_secs(3), running)
        .await
        .expect("the server stops before its 5 seconds end")
        .unwrap()
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_ends_when_the_last_user_leaves() {
    let (addr, running) = running().await;
    let mut boss = admin(addr).await;
    let guest = login(addr, b"", b"", b"visitor").await;
    shut_down(&mut boss).await;
    drop(guest);
    drop(boss);
    stopped(running).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_waits_for_a_connection_in_its_handshake() {
    let (addr, mut running) = running().await;
    let silent = TcpStream::connect(addr).await.unwrap();
    let mut boss = admin(addr).await;
    shut_down(&mut boss).await;
    drop(boss);
    timeout(Duration::from_millis(500), &mut running)
        .await
        .expect_err("the server waits for the connection in its handshake");
    drop(silent);
    stopped(running).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_does_not_wait_for_an_attached_transfer() {
    let (addr, running) = running().await;
    let mut boss = admin(addr).await;
    let table = kdx_test_tables::table(Story::Kdx);
    let transfer = Connection::attach(addr, boss.info.user_id, &boss.info.session_key, &table)
        .await
        .unwrap();
    shut_down(&mut boss).await;
    drop(boss);
    stopped(running).await;
    drop(transfer);
}

/// The client port of a user, from 152 Get User Info.
async fn guest_port(boss: &mut Client, user_id: UserId) -> String {
    let info = boss.user_info(user_id).await.unwrap();
    let address = String::from_utf8(info.address).unwrap();
    address.rsplit(':').next().unwrap().to_string()
}

#[tokio::test(flavor = "multi_thread")]
async fn shutdown_needs_a_mode_and_the_privilege() {
    let addr = start(Providers::kdx(ADMIN_PASSWORD)).await;
    let mut boss = admin(addr).await;
    let mut guest = login(addr, b"", b"", b"visitor").await;
    let request = |mode| {
        ShutdownServer {
            mode,
            message: b"bye".to_vec(),
            ..ShutdownServer::default()
        }
        .encode()
        .unwrap()
    };
    let denied = guest
        .request(MessageType::SHUTDOWN_SERVER, &request(1))
        .await
        .unwrap_err();
    assert_eq!(code(&denied), ErrorCode::ACCESS_DENIED);
    let no_mode = boss
        .request(MessageType::SHUTDOWN_SERVER, &request(8))
        .await
        .unwrap_err();
    assert_eq!(code(&no_mode), ErrorCode::INVALID_VALUE);
    let upgrade = boss
        .request(MessageType::UPGRADE_SERVER_SOFTWARE, &[])
        .await
        .unwrap_err();
    assert_eq!(code(&upgrade), ErrorCode::FILE_MISSING);
}

#[tokio::test]
async fn a_server_starts_with_the_kept_settings() {
    let settings = Arc::new(InMemorySettingsProvider::default());
    let new = || {
        let config = ServerConfig {
            name: b"given".to_vec(),
            ..ServerConfig::default()
        };
        let providers = Providers {
            settings: settings.clone(),
            ..Providers::kdx(ADMIN_PASSWORD)
        };
        Server::new(config, providers, kdx_test_tables::table(Story::Kdx))
    };
    let named = |name: &[u8]| ServerConfig {
        name: name.to_vec(),
        ..ServerConfig::default()
    };
    assert_eq!(new().unwrap().state().config().name, b"given");
    settings.save(&named(b"kept")).await.unwrap();
    assert_eq!(new().unwrap().state().config().name, b"kept");
    settings.save(&named(&[b'x'; 0x40])).await.unwrap();
    assert!(matches!(
        new().unwrap_err(),
        StartError::Config(ConfigError::TooLong { field: "name", .. })
    ));
}

/// Settings that can't be read, and whether they were saved over.
#[derive(Default)]
struct NoSettings {
    saved: AtomicBool,
}

#[kdx_server::async_trait]
impl SettingsProvider for NoSettings {
    fn load(&self, _: ServerConfig) -> Result<ServerConfig, StoreError> {
        Err(StoreError::failed("disk gone"))
    }
    async fn save(&self, _: &ServerConfig) -> Result<(), StoreError> {
        self.saved.store(true, Ordering::Relaxed);
        Ok(())
    }
}

#[test]
fn a_server_does_not_start_without_its_settings() {
    let settings = Arc::new(NoSettings::default());
    let providers = Providers {
        settings: settings.clone(),
        ..Providers::kdx(ADMIN_PASSWORD)
    };
    let table = kdx_test_tables::table(Story::Kdx);
    let err = Server::new(ServerConfig::default(), providers, table).unwrap_err();
    assert!(matches!(err, StartError::Store(StoreError::Failed(_))));
    assert!(!settings.saved.load(Ordering::Relaxed));
}
