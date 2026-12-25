//! The types that the server does not serve, against a server on loopback.

use std::net::SocketAddr;
use std::sync::Arc;

use kdx_client::{Client, Login, ServerError};
use kdx_proto::msg::admin::{Account, AccountClassIndex, ExitTerminateProcess};
use kdx_proto::msg::file::{FileSearch, GenerateCatalog, SetVolumeInfo};
use kdx_proto::msg::{Privilege, Privileges, UserRecord};
use kdx_proto::session::MessageType;
use kdx_proto::{AccountKey, ErrorCode, Story};
use kdx_server::account::InMemoryAccountProvider;
use kdx_server::{defaults, time, Providers, Server, ServerConfig};
use tokio::net::TcpListener;

/// A server with an `owner` account that holds the privileges of the unserved types.
async fn start() -> SocketAddr {
    let now = time::now();
    let owner = Account {
        key: Some(AccountKey::from_password(b"pw")),
        privileges: Privileges::of(&[
            Privilege::CanLogin,
            Privilege::SeeAllVolumes,
            Privilege::ModifyServerSettings,
            Privilege::ViewProcesses,
            Privilege::TerminateProcesses,
        ]),
        privilege_mask: Privileges::decode([0xff; Privileges::LEN]),
        class_index: AccountClassIndex(2),
        login: b"owner".to_vec(),
        name: b"owner".to_vec(),
        ..Account::default()
    };
    let providers = Providers {
        accounts: Arc::new(InMemoryAccountProvider::new(
            vec![owner, defaults::guest(now)],
            defaults::classes(now),
        )),
        ..Providers::kdx(b"admin-pw")
    };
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
        nick: b"tester".to_vec(),
        ..UserRecord::default()
    };
    Client::login(addr, &login, &me, kdx_test_tables::table(Story::Kdx))
        .await
        .unwrap()
}

/// The 1 Status error code that `kind` gets.
async fn refusal(client: &mut Client, kind: MessageType, payload: &[u8]) -> ErrorCode {
    let err = client.request(kind, payload).await.unwrap_err();
    err.downcast_ref::<ServerError>()
        .unwrap_or_else(|| panic!("{kind}: {err}"))
        .code
}

fn rename_volume() -> Vec<u8> {
    SetVolumeInfo {
        flags: SetVolumeInfo::RENAME,
        name: b"/tmp".to_vec(),
        new_name: b"/tmp-renamed".to_vec(),
        ..SetVolumeInfo::default()
    }
    .encode()
    .unwrap()
}

fn search(query: &[u8]) -> Vec<u8> {
    FileSearch {
        query: query.to_vec(),
        ..FileSearch::default()
    }
    .encode()
    .unwrap()
}

fn terminate(flags: u32) -> Vec<u8> {
    ExitTerminateProcess {
        flags,
        pid: 1,
        value_08: 0,
    }
    .encode()
    .to_vec()
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_type_gets_no_reply() {
    let addr = start().await;
    let mut owner = login(addr, b"owner", b"pw").await;
    for kind in [999, 1102, 9999] {
        owner.send_checked(MessageType(kind), &[]).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_unserved_types_get_the_errors_of_a_server_without_them() {
    let addr = start().await;
    let mut owner = login(addr, b"owner", b"pw").await;
    let o = &mut owner;

    assert_eq!(
        refusal(o, MessageType::SET_VOLUME_INFO, &rename_volume()).await,
        ErrorCode::ITEM_MISSING
    );
    assert_eq!(
        refusal(o, MessageType::SET_VOLUME_INFO, &[0; 0x53]).await,
        ErrorCode::CORRUPT
    );
    let mut truncated = rename_volume();
    truncated.pop();
    assert_eq!(
        refusal(o, MessageType::SET_VOLUME_INFO, &truncated).await,
        ErrorCode::CORRUPT
    );

    assert_eq!(
        refusal(o, MessageType::GENERATE_CATALOG, &[]).await,
        ErrorCode::UNSUPPORTED
    );
    let cancel = GenerateCatalog {
        flags: GenerateCatalog::CANCEL,
    };
    o.send_checked(MessageType::GENERATE_CATALOG, &cancel.encode())
        .await
        .unwrap();

    assert_eq!(
        refusal(o, MessageType::FILE_SEARCH, &search(b"a.txt")).await,
        ErrorCode::NO_CATALOG
    );
    assert_eq!(
        refusal(o, MessageType::FILE_SEARCH, &[0; 0x57]).await,
        ErrorCode::INVALID_VALUE
    );

    assert_eq!(
        refusal(o, MessageType::OPEN_PROCESS_MONITOR, &[]).await,
        ErrorCode::UNSUPPORTED
    );
    o.send_checked(MessageType::CLOSE_PROCESS_MONITOR, &[])
        .await
        .unwrap();
    assert_eq!(
        refusal(o, MessageType::GET_PROCESS_LIST, &[]).await,
        ErrorCode::UNSUPPORTED
    );
    let kill = terminate(ExitTerminateProcess::KILL);
    assert_eq!(
        refusal(o, MessageType::EXIT_TERMINATE_PROCESS, &kill).await,
        ErrorCode::UNSUPPORTED
    );
    let neither = terminate(0);
    assert_eq!(
        refusal(o, MessageType::EXIT_TERMINATE_PROCESS, &neither).await,
        ErrorCode::INVALID_VALUE
    );
    assert_eq!(
        refusal(o, MessageType::EXIT_TERMINATE_PROCESS, &kill[..11]).await,
        ErrorCode::INVALID_VALUE
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_unserved_types_check_privileges_first() {
    let addr = start().await;
    let mut guest = login(addr, b"", b"").await;
    let g = &mut guest;

    assert_eq!(
        refusal(g, MessageType::SET_VOLUME_INFO, &[]).await,
        ErrorCode::ACCESS_DENIED
    );
    assert_eq!(
        refusal(g, MessageType::GENERATE_CATALOG, &[]).await,
        ErrorCode::ACCESS_DENIED
    );
    assert_eq!(
        refusal(g, MessageType::OPEN_PROCESS_MONITOR, &[]).await,
        ErrorCode::ACCESS_DENIED
    );
    assert_eq!(
        refusal(g, MessageType::GET_PROCESS_LIST, &[]).await,
        ErrorCode::ACCESS_DENIED
    );
    assert_eq!(
        refusal(g, MessageType::EXIT_TERMINATE_PROCESS, &[]).await,
        ErrorCode::ACCESS_DENIED
    );
    assert_eq!(
        refusal(g, MessageType::FILE_SEARCH, &search(b"a.txt")).await,
        ErrorCode::NO_CATALOG
    );
    g.send_checked(MessageType::CLOSE_PROCESS_MONITOR, &[])
        .await
        .unwrap();
}
