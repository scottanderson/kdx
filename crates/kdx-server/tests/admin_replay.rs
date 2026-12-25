//! Replays the settings, history and shutdown steps of captures, and checks
//! that the server answers as Server 1.620 did.

#[path = "../../kdx-proto/tests/common/mod.rs"]
mod common;

use std::net::SocketAddr;
use std::time::Duration;

use kdx_client::{Connection, Login};
use kdx_proto::msg::admin::{HistoryList, HistoryRecord};
use kdx_proto::msg::Status;
use kdx_proto::session::{Header, MessageType, SessionCipher};
use kdx_proto::{AccountKey, Story};
use kdx_server::{Providers, Server, ServerConfig, ServerEvent};
use tokio::net::TcpListener;
use tokio::time::timeout;

type Message = (Header, Vec<u8>);

async fn start() -> (Server, SocketAddr) {
    let table = kdx_test_tables::table(Story::Kdx);
    let server = Server::new(
        ServerConfig::default(),
        Providers::kdx(common::PASSWORD),
        table,
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let running = server.clone();
    tokio::spawn(async move { running.run_on(listener).await });
    (server, addr)
}

async fn connect(addr: SocketAddr) -> Connection {
    let login = Login {
        name: b"admin".to_vec(),
        password: common::PASSWORD.to_vec(),
    };
    Connection::connect(addr, &login, &kdx_test_tables::table(Story::Kdx))
        .await
        .unwrap()
}

/// What a history record says, without its time and the client's port.
fn summary(record: &HistoryRecord) -> String {
    format!(
        "{} user {} class {} nick {:?} login {:?} detail {:?}",
        record.kind,
        record.user_id,
        record.class_index,
        record.nick.escape_ascii().to_string(),
        record.login.escape_ascii().to_string(),
        record.detail.escape_ascii().to_string(),
    )
}

/// The records of a capture's 183 Server History Added, less those of the types the server does not serve yet.
fn added(messages: &[Message]) -> Vec<String> {
    messages
        .iter()
        .filter(|(h, _)| h.kind == MessageType::SERVER_HISTORY_ADDED)
        .map(|(_, p)| HistoryRecord::decode_added(p).unwrap())
        .filter(|r| !(186..=189).contains(&r.kind.0) && !(400..500).contains(&r.kind.0))
        .map(|r| summary(&r))
        .collect()
}

/// Sends the requests of one capture connection that are in `types`, with
/// its first 100 Set Identity, and returns the server's answers to them and
/// everything else it sent.
async fn replay(
    conn: &mut Connection,
    c2s: &[u8],
    types: &[MessageType],
) -> (Vec<Message>, Vec<Message>) {
    let cipher = SessionCipher::new(&AccountKey::from_password(common::PASSWORD));
    let mut answers = Vec::new();
    let mut others = Vec::new();
    for (request, payload) in common::messages(c2s, &cipher) {
        if !types.contains(&request.kind) {
            continue;
        }
        let txid = conn.send(request.kind, &payload).await.unwrap();
        if request.kind == MessageType::SET_IDENTITY {
            continue;
        }
        let answer = timeout(Duration::from_secs(5), async {
            loop {
                let (header, got) = conn.recv().await.unwrap();
                if header.txid == txid && header.is_reply() {
                    return (header, got);
                }
                others.push((header, got));
            }
        })
        .await
        .unwrap_or_else(|_| panic!("no answer to {}", request.kind));
        answers.push(answer);
    }
    while let Ok(Ok(message)) = timeout(Duration::from_millis(200), conn.recv()).await {
        others.push(message);
    }
    (answers, others)
}

/// The capture's replies to the requests in `types`, in order.
fn expected(c2s: &[u8], s2c: &[u8], types: &[MessageType]) -> Vec<Message> {
    let session = common::session(c2s, s2c);
    session
        .iter()
        .filter(|(h, _)| {
            !h.is_reply() && types.contains(&h.kind) && h.kind != MessageType::SET_IDENTITY
        })
        .map(|(request, _)| {
            session
                .iter()
                .find(|(h, _)| h.is_reply() && h.txid == request.txid)
                .cloned()
                .unwrap()
        })
        .collect()
}

fn assert_same(got: &[Message], expected: &[Message]) {
    assert_eq!(got.len(), expected.len());
    for ((header, payload), (want_header, want)) in got.iter().zip(expected) {
        assert_eq!(header.kind, want_header.kind);
        assert_eq!(
            payload.escape_ascii().to_string(),
            want.escape_ascii().to_string(),
            "{}",
            header.kind
        );
    }
}

const SETTINGS: [MessageType; 4] = [
    MessageType::SET_IDENTITY,
    MessageType::SERVER_HISTORY_JOIN,
    MessageType::GET_SERVER_SETTINGS,
    MessageType::SET_SERVER_SETTINGS,
];

/// The admin reads and writes the settings three times over two connections,
/// in the history, and changes nick in between.
#[tokio::test(flavor = "multi_thread")]
async fn linux_server_settings() {
    let (server, addr) = start().await;
    let cipher = SessionCipher::new(&AccountKey::from_password(common::PASSWORD));
    let mut changes = server.state().subscribe();
    let guest = Login::default();
    // The capture's peer, so that the admin's user IDs match.
    let _peer = Connection::connect(addr, &guest, &kdx_test_tables::table(Story::Kdx))
        .await
        .unwrap();

    let c2s = include_bytes!("../../kdx-proto/tests/fixtures/linux-server-settings-45150.c2s.bin");
    let s2c = include_bytes!("../../kdx-proto/tests/fixtures/linux-server-settings-45150.s2c.bin");
    let mut conn = connect(addr).await;
    let (answers, others) = replay(&mut conn, c2s, &SETTINGS).await;
    let want = expected(c2s, s2c, &SETTINGS);
    let joined = HistoryList::decode(&answers[0].1).unwrap();
    let kinds: Vec<u32> = joined.records.iter().map(|r| r.kind.0).collect();
    assert_eq!(
        kinds,
        [190, 184, 180],
        "the join reply ends with its own record"
    );
    assert_same(&answers[1..], &want[1..]);
    assert_eq!(added(&others), added(&common::messages(s2c, &cipher)));
    drop(conn);

    let c2s = include_bytes!("../../kdx-proto/tests/fixtures/linux-server-settings-40560.c2s.bin");
    let s2c = include_bytes!("../../kdx-proto/tests/fixtures/linux-server-settings-40560.s2c.bin");
    let mut conn = connect(addr).await;
    let (answers, others) = replay(&mut conn, c2s, &SETTINGS).await;
    let want = expected(c2s, s2c, &SETTINGS);
    assert_same(&answers[1..], &want[1..]);
    let ours = added(&others);
    let theirs: Vec<String> = added(&common::messages(s2c, &cipher))
        .into_iter()
        .filter(|r| !r.starts_with("202 ")) // the replay does not join the chat
        .collect();
    assert_eq!(ours, theirs);

    let saved = timeout(Duration::from_secs(1), async {
        loop {
            if let Ok(ServerEvent::Recorded { record }) = changes.recv().await {
                if record.kind == MessageType::SET_SERVER_SETTINGS {
                    return;
                }
            }
        }
    })
    .await;
    assert!(saved.is_ok());
    let config = server.state().config();
    assert_eq!(config.name, b"Lab Server");
    assert!(config.greeting_enabled);
    assert_eq!(config.speed_limit, 0);
    assert_eq!(config.icon.len(), 524);
}

/// The admin shuts the server down with a message, and every user gets it.
#[tokio::test(flavor = "multi_thread")]
async fn linux_shutdown() {
    let (server, addr) = start().await;
    let mut events = server.state().subscribe();
    let c2s = include_bytes!("../../kdx-proto/tests/fixtures/linux-shutdown-38848.c2s.bin");
    let s2c = include_bytes!("../../kdx-proto/tests/fixtures/linux-shutdown-38848.s2c.bin");
    let session = common::session(c2s, s2c);
    let (_, notice) = session
        .iter()
        .find(|(h, _)| h.kind == MessageType::DISCONNECT_MESSAGE)
        .unwrap();

    let mut conn = connect(addr).await;
    let types = [MessageType::SET_IDENTITY];
    replay(&mut conn, c2s, &types).await;
    let (request, payload) = session
        .iter()
        .find(|(h, _)| h.kind == MessageType::SHUTDOWN_SERVER)
        .unwrap();
    conn.send(request.kind, payload).await.unwrap();
    let got = timeout(Duration::from_secs(5), async {
        loop {
            let (header, got) = conn.recv().await.unwrap();
            if header.kind == MessageType::DISCONNECT_MESSAGE {
                return got;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(
        got.escape_ascii().to_string(),
        notice.escape_ascii().to_string()
    );

    let mode = timeout(Duration::from_secs(1), async {
        loop {
            if let Ok(ServerEvent::ShuttingDown { mode, .. }) = events.recv().await {
                return mode;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(mode, payload[1]);
    assert!(
        timeout(
            Duration::from_secs(1),
            Connection::connect(addr, &Login::default(), &kdx_test_tables::table(Story::Kdx))
        )
        .await
        .map_or(true, |r| r.is_err()),
        "the server takes no new connection"
    );
    let closed = timeout(Duration::from_secs(7), async {
        while conn.recv().await.is_ok() {}
    })
    .await;
    assert!(
        closed.is_ok(),
        "the server closes the connection 5 seconds later"
    );
}

/// The server refuses 175 Upgrade Server Software as Server 1.620 did without a new program.
#[tokio::test(flavor = "multi_thread")]
async fn linux_upgrade_refused() {
    let (_server, addr) = start().await;
    let c2s = include_bytes!("../../kdx-proto/tests/fixtures/linux-shutdown-49124.c2s.bin");
    let s2c = include_bytes!("../../kdx-proto/tests/fixtures/linux-shutdown-49124.s2c.bin");
    let types = [
        MessageType::SET_IDENTITY,
        MessageType::UPGRADE_SERVER_SOFTWARE,
    ];
    let mut conn = connect(addr).await;
    let (answers, _) = replay(&mut conn, c2s, &types).await;
    let want = expected(c2s, s2c, &types);
    let code = |payload: &[u8]| match Status::decode(payload).unwrap() {
        Status::Error { code, .. } => code,
        other => panic!("{other:?}"),
    };
    assert_eq!(code(&answers[0].1), code(&want[0].1));
}
