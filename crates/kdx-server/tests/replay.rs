//! Replays the account and news requests of captures, and checks that the
//! server answers each one as Server 1.620 did.

#[path = "../../kdx-proto/tests/common/mod.rs"]
mod common;

use std::sync::Arc;
use std::time::Duration;

use kdx_client::{Connection, Login};
use kdx_proto::msg::admin::{Account, AccountClass, AccountClassIndex, AccountListEntry};
use kdx_proto::msg::news::{NewsMessage, NewsMessages, NewsgroupEntry, NewsgroupId, NewsgroupInfo};
use kdx_proto::session::{Header, MessageType, SessionCipher};
use kdx_proto::{AccountKey, Story};
use kdx_server::news::InMemoryNewsProvider;
use kdx_server::{defaults, Providers, Server, ServerConfig};
use tokio::net::TcpListener;
use tokio::time::timeout;

/// The account and news types, whose answers the replay compares.
const REPLAYED: [std::ops::RangeInclusive<u32>; 2] = [502..=551, 600..=614];

type Message = (Header, Vec<u8>);

/// A news message with its time and padding cleared, and the body of General
/// News's first message, whose text is the server's own.
fn normalize_message(message: &mut NewsMessage) {
    message.time = 0;
    message.padding.clear();
    if (message.group_id, message.message_id) == (NewsgroupId(1), 1) {
        message.body.clear();
    }
}

/// A reply with the fields that differ from run to run cleared: times,
/// padding that Server 1.620 leaves uninitialized, and the welcome text.
fn normalize(kind: MessageType, payload: &[u8]) -> String {
    let len = payload.len();
    let fields = match kind {
        MessageType::ACCOUNT_CLASS_INFO => {
            let mut class = AccountClass::decode_info(payload).unwrap();
            class.modified = 0;
            class.padding.clear();
            format!("{class:?}")
        }
        MessageType::ACCOUNT_CLASS_LIST => {
            let mut list = AccountClass::decode_list(payload).unwrap();
            for class in &mut list {
                class.modified = 0;
            }
            format!("{list:?}")
        }
        MessageType::ACCOUNT_INFO => {
            let mut account = Account::decode_info(payload).unwrap();
            account.created = 0;
            account.modified = 0;
            account.last_login = 0;
            account.padding.clear();
            format!("{account:?}")
        }
        MessageType::ACCOUNT_LIST => {
            let mut list = AccountListEntry::decode_list(payload).unwrap();
            for account in &mut list {
                account.modified = 0;
                account.last_login = 0;
            }
            format!("{list:?}")
        }
        MessageType::NEWSGROUP_LIST => {
            let mut list = NewsgroupEntry::decode_list(payload).unwrap();
            for group in &mut list {
                group.time = 0;
            }
            format!("{list:?}")
        }
        MessageType::NEWSGROUP_INFO => {
            let mut group = NewsgroupInfo::decode(payload).unwrap();
            group.time = 0;
            format!("{group:?}")
        }
        MessageType::NEWS_MESSAGES => {
            let mut news = NewsMessages::decode(payload).unwrap();
            news.messages.iter_mut().for_each(normalize_message);
            return format!("{kind} {news:?}");
        }
        MessageType::NEWS_MESSAGE => {
            let (mut message, _) = NewsMessage::decode(payload).unwrap();
            normalize_message(&mut message);
            return format!("{kind} {message:?}");
        }
        _ => format!("{payload:02x?}"),
    };
    format!("{kind} {len} bytes {fields}")
}

/// The capture's answer to `request`: its reply, or the 515 Account Deleted that follows a 508.
fn answer<'a>(s2c: &'a [Message], request: &Header) -> Option<&'a Message> {
    s2c.iter()
        .find(|(h, _)| h.txid == request.txid && h.is_reply())
        .or_else(|| {
            (request.kind == MessageType::DELETE_ACCOUNT)
                .then(|| {
                    s2c.iter()
                        .find(|(h, _)| h.kind == MessageType::ACCOUNT_DELETED)
                })
                .flatten()
        })
}

/// Logs in to a server on `providers` as one capture connection did, sends
/// its account and news requests, and compares the answers.
async fn replay(c2s: &[u8], s2c: &[u8], login: &[u8], password: &[u8], providers: Providers) {
    let cipher = SessionCipher::new(&AccountKey::from_password(password));
    let requests = common::messages(c2s, &cipher);
    let answers = common::messages(s2c, &cipher);

    let table = kdx_test_tables::table(Story::Kdx);
    let server = Server::new(ServerConfig::default(), providers, table.clone()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { server.run_on(listener).await });
    let login = Login {
        name: login.to_vec(),
        password: password.to_vec(),
    };
    let mut conn = Connection::connect(addr, &login, &table).await.unwrap();

    let mut compared = 0;
    for (request, payload) in &requests {
        let replayed = REPLAYED.iter().any(|r| r.contains(&request.kind.0));
        if request.kind != MessageType::SET_IDENTITY && !replayed {
            continue;
        }
        let txid = conn.send(request.kind, payload).await.unwrap();
        if !replayed {
            continue;
        }
        let (expected_header, expected) = answer(&answers, request).expect("the capture answers");
        let (header, got) = timeout(Duration::from_secs(5), async {
            loop {
                let (header, got) = conn.recv().await.unwrap();
                let deleted = request.kind == MessageType::DELETE_ACCOUNT
                    && header.kind == MessageType::ACCOUNT_DELETED;
                if (header.txid == txid && header.is_reply()) || deleted {
                    return (header, got);
                }
            }
        })
        .await
        .unwrap_or_else(|_| panic!("no answer to {}", request.kind));
        assert_eq!(
            normalize(header.kind, &got),
            normalize(expected_header.kind, expected),
            "the answer to {} at txid {:08x}",
            request.kind,
            request.txid
        );
        compared += 1;
    }
    assert!(compared > 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn linux_accounts_news() {
    replay(
        include_bytes!("../../kdx-proto/tests/fixtures/linux-accounts-news-51382.c2s.bin"),
        include_bytes!("../../kdx-proto/tests/fixtures/linux-accounts-news-51382.s2c.bin"),
        b"admin",
        common::PASSWORD,
        after_first_connect(),
    )
    .await;
}

/// A server as linux-first-connect left it: General News holds the messages
/// that the guest reads in linux-accounts-news.
fn after_first_connect() -> Providers {
    let cipher = SessionCipher::new(&AccountKey::from_password(b""));
    let s2c = include_bytes!("../../kdx-proto/tests/fixtures/linux-accounts-news-36078.s2c.bin");
    let (_, read) = common::messages(s2c, &cipher)
        .into_iter()
        .find(|(h, _)| h.kind == MessageType::NEWS_MESSAGES)
        .unwrap();
    let messages = NewsMessages::decode(&read).unwrap().messages;
    let mut groups = defaults::newsgroups(0);
    groups[0].last_message_id = messages.iter().map(|m| m.message_id).max().unwrap();
    groups[0].messages = messages;
    Providers {
        news: Arc::new(InMemoryNewsProvider::new(groups)),
        ..Providers::kdx(common::PASSWORD)
    }
}

/// The guest reads General News.
#[tokio::test(flavor = "multi_thread")]
async fn linux_accounts_news_guest() {
    replay(
        include_bytes!("../../kdx-proto/tests/fixtures/linux-accounts-news-36078.c2s.bin"),
        include_bytes!("../../kdx-proto/tests/fixtures/linux-accounts-news-36078.s2c.bin"),
        b"",
        b"",
        after_first_connect(),
    )
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn linux_accounts_folder_access() {
    let providers = Providers::kdx(common::PASSWORD);
    let mut user = providers
        .accounts
        .class(AccountClassIndex(1))
        .await
        .unwrap()
        .unwrap();
    user.editor = b"admin".to_vec();
    providers.accounts.set_class(user).await.unwrap();
    let peer = Account {
        key: Some(AccountKey::from_password(b"lab-peer-pw!1")),
        class_index: AccountClassIndex(1),
        login: b"peer".to_vec(),
        ..defaults::guest(0)
    };
    providers.accounts.create(peer).await.unwrap();
    replay(
        include_bytes!("../../kdx-proto/tests/fixtures/linux-accounts-folder-access-55746.c2s.bin"),
        include_bytes!("../../kdx-proto/tests/fixtures/linux-accounts-folder-access-55746.s2c.bin"),
        b"admin",
        common::PASSWORD,
        providers,
    )
    .await;
}
