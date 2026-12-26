//! The flood limits, the connections from each address, and the ban list, against a server on loopback.

#[path = "../../kdx-proto/tests/common/mod.rs"]
mod common;

use std::net::SocketAddr;
use std::time::Duration;

use kdx_client::{Client, Connection, Login};
use kdx_proto::msg::admin::{Account, AccountClass, AccountClassIndex};
use kdx_proto::msg::server_info::AddressRule;
use kdx_proto::msg::{Privilege, Privileges, UserRecord};
use kdx_proto::session::{Header, MessageType, SessionCipher};
use kdx_proto::{AccountKey, Story};
use kdx_server::{Providers, Rejection, Server, ServerConfig, ServerEvent};
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::sync::broadcast::Receiver;
use tokio::time::timeout;

const ADMIN_PASSWORD: &[u8] = b"lab-only-pw!1";
const PEER_PASSWORD: &[u8] = b"lab-peer-pw!1";

async fn start(config: ServerConfig, providers: Providers) -> (Server, SocketAddr) {
    let table = kdx_test_tables::table(Story::Kdx);
    let server = Server::new(config, providers, table).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let running = server.clone();
    tokio::spawn(async move { running.run_on(listener).await });
    (server, addr)
}

async fn guest(addr: SocketAddr) -> Client {
    let me = UserRecord {
        nick: b"guest".to_vec(),
        ..UserRecord::default()
    };
    Client::login(
        addr,
        &Login::default(),
        &me,
        kdx_test_tables::table(Story::Kdx),
    )
    .await
    .unwrap()
}

/// The next event that `pick` takes.
async fn next<T>(events: &mut Receiver<ServerEvent>, pick: impl Fn(ServerEvent) -> Option<T>) -> T {
    timeout(Duration::from_secs(5), async {
        loop {
            if let Some(found) = pick(events.recv().await.unwrap()) {
                return found;
            }
        }
    })
    .await
    .expect("no such event")
}

async fn rejected(events: &mut Receiver<ServerEvent>) -> Rejection {
    next(events, |e| match e {
        ServerEvent::Rejected { reason, .. } => Some(reason),
        _ => None,
    })
    .await
}

async fn disconnected(events: &mut Receiver<ServerEvent>) {
    next(events, |e| {
        matches!(e, ServerEvent::Disconnected { .. }).then_some(())
    })
    .await;
}

/// Whether the server closes `stream` without sending anything.
async fn closed_at_once(mut stream: TcpStream) -> bool {
    let mut byte = [0];
    matches!(
        timeout(Duration::from_secs(5), stream.read(&mut byte)).await,
        Ok(Ok(0) | Err(_))
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn the_31st_connection_in_5_minutes_is_closed() {
    let (server, addr) = start(ServerConfig::default(), Providers::kdx(ADMIN_PASSWORD)).await;
    let mut events = server.state().subscribe();
    for _ in 0..30 {
        drop(TcpStream::connect(addr).await.unwrap());
        disconnected(&mut events).await;
    }
    let stream = TcpStream::connect(addr).await.unwrap();
    assert_eq!(rejected(&mut events).await, Rejection::Flooding);
    assert!(closed_at_once(stream).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_address_has_at_most_6_connections() {
    let (server, addr) = start(ServerConfig::default(), Providers::kdx(ADMIN_PASSWORD)).await;
    let mut events = server.state().subscribe();
    let mut clients = Vec::new();
    for _ in 0..6 {
        clients.push(guest(addr).await);
    }
    let stream = TcpStream::connect(addr).await.unwrap();
    assert_eq!(rejected(&mut events).await, Rejection::TooManyConnections);
    assert!(closed_at_once(stream).await);
    drop(clients.pop());
    disconnected(&mut events).await;
    clients.push(guest(addr).await);
}

/// A connection from `ip`, a loopback address other than 127.0.0.1.
async fn connect_from(ip: [u8; 4], addr: SocketAddr) -> TcpStream {
    let socket = TcpSocket::new_v4().unwrap();
    socket.bind(SocketAddr::from((ip, 0))).unwrap();
    socket.connect(addr).await.unwrap()
}

fn rule(address: &[u8], flags: u16) -> AddressRule {
    AddressRule {
        flags,
        address: address.to_vec(),
        ..AddressRule::default()
    }
}

#[cfg(target_os = "linux")]
#[tokio::test(flavor = "multi_thread")]
async fn the_ban_list_closes_denied_addresses_but_never_127_0_0_1() {
    let config = ServerConfig {
        address_rules: vec![rule(b"127.0.0.3", 1), rule(b"127.0.0.*", 0)],
        ..ServerConfig::default()
    };
    let (server, addr) = start(config, Providers::kdx(ADMIN_PASSWORD)).await;
    let mut events = server.state().subscribe();

    let denied = connect_from([127, 0, 0, 2], addr).await;
    assert_eq!(rejected(&mut events).await, Rejection::Banned);
    assert!(closed_at_once(denied).await);

    let allowed = connect_from([127, 0, 0, 3], addr).await;
    let address = next(&mut events, |e| match e {
        ServerEvent::Rejected { address, .. } => Some(Err(address)),
        ServerEvent::Disconnected { .. } => Some(Ok(())),
        _ => None,
    });
    drop(allowed);
    assert_eq!(address.await, Ok(()), "the allow rule comes first");

    guest(addr).await;
}

/// A user in a Very Strict class sends 115 Get My Address as fast as it can,
/// as `kdx-probe` did in `captures/linux-accounts-folder-access.md`.
#[tokio::test(flavor = "multi_thread")]
async fn linux_request_flood() {
    let providers = Providers::kdx(ADMIN_PASSWORD);
    let mut class = providers
        .accounts
        .class(AccountClassIndex(1))
        .await
        .unwrap()
        .unwrap();
    class.flood_protection = 0x14;
    providers.accounts.set_class(class).await.unwrap();
    let account = Account {
        key: Some(AccountKey::from_password(PEER_PASSWORD)),
        privileges: Privileges::of(&[Privilege::CanLogin]),
        privilege_mask: Privileges::NONE,
        class_index: AccountClassIndex(1),
        login: b"peer".to_vec(),
        name: b"peer".to_vec(),
        ..Account::default()
    };
    providers.accounts.create(account).await.unwrap();
    let (server, addr) = start(ServerConfig::default(), providers).await;

    let c2s =
        include_bytes!("../../kdx-proto/tests/fixtures/linux-accounts-folder-access-52182.c2s.bin");
    let s2c =
        include_bytes!("../../kdx-proto/tests/fixtures/linux-accounts-folder-access-52182.s2c.bin");
    let cipher = SessionCipher::new(&AccountKey::from_password(PEER_PASSWORD));
    let login = Login {
        name: b"peer".to_vec(),
        password: PEER_PASSWORD.to_vec(),
    };
    let mut conn = Connection::connect(addr, &login, &kdx_test_tables::table(Story::Kdx))
        .await
        .unwrap();
    for (request, payload) in common::messages(c2s, &cipher) {
        if conn.send(request.kind, &payload).await.is_err() {
            break;
        }
    }
    let mut got = Vec::new();
    while let Ok(Ok(message)) = timeout(Duration::from_secs(5), conn.recv()).await {
        got.push(message);
    }

    let flood = |messages: &[(Header, Vec<u8>)]| -> Vec<String> {
        messages
            .iter()
            .filter(|(h, _)| {
                [
                    MessageType::YOUR_ADDRESS,
                    MessageType::RCV_BROADCAST_MESSAGE,
                ]
                .contains(&h.kind)
            })
            .map(|(h, p)| match h.kind {
                MessageType::YOUR_ADDRESS => "116".to_string(),
                _ => p.escape_ascii().to_string(),
            })
            .collect()
    };
    let want = flood(&common::messages(s2c, &cipher));
    assert_eq!(want.iter().filter(|m| *m == "116").count(), 27);
    assert_eq!(flood(&got), want);

    let config = server.state().config();
    let [ban] = &config.address_rules[..] else {
        panic!("{:?}", config.address_rules);
    };
    assert!(!ban.allow());
    assert_eq!(ban.address, b"127.0.0.1");
    assert_eq!(ban.name, b"peer-flood");
    assert_eq!(ban.comments, b"Auto-banned this bastard for flooding.");
    let left = ban.expires.saturating_sub(kdx_server::time::now());
    assert!((7_195_000..=7_200_000).contains(&left), "{left}");
    guest(addr).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_class_or_account_change_sets_the_flood_limit() {
    let (server, addr) = start(ServerConfig::default(), Providers::kdx(ADMIN_PASSWORD)).await;
    let login = Login {
        name: b"admin".to_vec(),
        password: ADMIN_PASSWORD.to_vec(),
    };
    let mut boss = Client::login(
        addr,
        &login,
        &UserRecord::default(),
        kdx_test_tables::table(Story::Kdx),
    )
    .await
    .unwrap();
    let account = Account {
        key: Some(AccountKey::from_password(PEER_PASSWORD)),
        privileges: Privileges::of(&[Privilege::CanLogin]),
        privilege_mask: Privileges::NONE,
        class_index: AccountClassIndex(1),
        login: b"peer".to_vec(),
        name: b"peer".to_vec(),
        ..Account::default()
    };
    boss.create_account(&account).await.unwrap();
    let login = Login {
        name: b"peer".to_vec(),
        password: PEER_PASSWORD.to_vec(),
    };
    let peer = Client::login(
        addr,
        &login,
        &UserRecord::default(),
        kdx_test_tables::table(Story::Kdx),
    )
    .await
    .unwrap();
    let limit = || server.state().user(peer.info.user_id).unwrap().flood_limit;

    let reply = boss
        .request(MessageType::GET_ACCOUNT_CLASS, &[1])
        .await
        .unwrap();
    let mut class = AccountClass::decode_info(&reply).unwrap();
    class.flood_protection = 0x14;
    boss.request(MessageType::SET_ACCOUNT_CLASS, &class.encode_set().unwrap())
        .await
        .unwrap();
    assert_eq!(limit(), 0x14, "504 gives the class's new limit");

    let moved = Account {
        class_index: AccountClassIndex(0),
        editor: b"peer".to_vec(),
        key: None,
        ..account
    };
    boss.set_account(&moved).await.unwrap();
    assert_eq!(limit(), 0x50, "511 gives Administrator's limit");
}
