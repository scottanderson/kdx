//! The data folder keeps every change across a restart.

use std::time::Duration;

use kdx_proto::msg::admin::{Account, AccountClass, AccountClassIndex};
use kdx_proto::msg::news::NewsMessage;
use kdx_proto::msg::server_info::AddressRule;
use kdx_proto::AccountKey;
use kdx_server::error::{StartError, StoreError};
use kdx_server::{Server, ServerConfig};

#[tokio::test]
async fn changes_survive_a_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let new = ServerConfig {
        name: b"Lab".to_vec(),
        ..ServerConfig::default()
    };
    assert!(
        matches!(
            kdx_daemon::open(dir.path(), None),
            Err(kdx_daemon::Error::AdminPasswordNeeded)
        ),
        "the first run needs a password"
    );

    let providers = kdx_daemon::open(dir.path(), Some(b"pw")).unwrap();
    assert_eq!(providers.settings.load(new.clone()).unwrap(), new);
    assert!(dir.path().join("files/Default/Uploads [UL]").is_dir());
    let alice = Account {
        key: Some(AccountKey::EMPTY_PASSWORD),
        class_index: AccountClassIndex(1),
        login: b"alice".to_vec(),
        name: b"Alice".to_vec(),
        ..Account::default()
    };
    providers.accounts.create(alice).await.unwrap();
    let mut groups = providers.news.groups().unwrap();
    groups[0].messages.push(NewsMessage {
        message_id: 7,
        subject: b"Hi".to_vec(),
        ..NewsMessage::default()
    });
    groups[0].last_message_id = 7;
    providers.news.save(groups.clone()).await.unwrap();
    let mut chats = providers.chats.chats().unwrap();
    chats.remove(1);
    providers.chats.save(chats.clone()).await.unwrap();
    let mut items = providers.folder_access.items().unwrap();
    items.pop();
    providers.folder_access.save(items.clone()).await.unwrap();
    let changed = ServerConfig {
        greeting: b"Welcome".to_vec(),
        greeting_enabled: true,
        speed_limit: 0x5000,
        address_rules: vec![AddressRule {
            expires: 4_000_000_000_000,
            address: b"192.0.2.1".to_vec(),
            comments: b"flood".to_vec(),
            ..AddressRule::default()
        }],
        ..new.clone()
    };
    providers.settings.save(&changed).await.unwrap();
    drop(providers);

    let providers = kdx_daemon::open(dir.path(), None).unwrap();
    let config = providers.settings.load(new).unwrap();
    let logins: Vec<Vec<u8>> = providers
        .accounts
        .accounts()
        .await
        .unwrap()
        .into_iter()
        .map(|a| a.login)
        .collect();
    assert_eq!(
        logins,
        [b"admin".to_vec(), b"alice".to_vec(), b"guest".to_vec()]
    );
    assert_eq!(providers.news.groups().unwrap(), groups);
    assert_eq!(providers.chats.chats().unwrap(), chats);
    assert_eq!(providers.folder_access.items().unwrap(), items);
    assert_eq!(config.greeting, changed.greeting);
    assert_eq!(config.speed_limit, changed.speed_limit);
    assert_eq!(config.address_rules.len(), 1);
    assert_eq!(config.address_rules[0].address, b"192.0.2.1");
    assert_eq!(config.address_rules[0].expires, 4_000_000_000_000);
}

#[cfg(unix)]
#[tokio::test]
async fn only_the_owner_may_read_the_records() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let providers = kdx_daemon::open(dir.path(), Some(b"pw")).unwrap();
    providers
        .settings
        .save(&ServerConfig::default())
        .await
        .unwrap();
    for name in [
        "accounts.kdxd",
        "chats.kdxd",
        "news.kdxd",
        "folder-access.kdxd",
        "settings.kdxd",
    ] {
        let mode = std::fs::metadata(dir.path().join(name))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "{name}");
    }
}

#[test]
fn a_file_of_another_program_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    kdx_daemon::open(dir.path(), Some(b"pw")).unwrap();
    let path = dir.path().join("chats.kdxd");
    std::fs::write(&path, b"not records").unwrap();
    match kdx_daemon::open(dir.path(), None) {
        Err(kdx_daemon::Error::NotKdxdFile(found)) => assert_eq!(found, path),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn a_failed_write_leaves_the_accounts_as_they_were() {
    let dir = tempfile::tempdir().unwrap();
    let providers = kdx_daemon::open(dir.path(), Some(b"pw")).unwrap();
    let accounts = providers.accounts.accounts().await.unwrap();
    let classes = providers.accounts.classes().await.unwrap();
    let blocker = dir.path().join("accounts.kdxd.new");
    std::fs::create_dir(&blocker).unwrap();

    let alice = Account {
        key: Some(AccountKey::EMPTY_PASSWORD),
        login: b"alice".to_vec(),
        ..Account::default()
    };
    assert!(providers.accounts.create(alice.clone()).await.is_err());
    let renamed = Account {
        name: b"Visitor".to_vec(),
        ..accounts[1].clone()
    };
    assert!(providers.accounts.update(b"guest", renamed).await.is_err());
    assert!(providers.accounts.delete(b"guest").await.is_err());
    let class = AccountClass {
        name: b"Renamed".to_vec(),
        ..classes[0].clone()
    };
    assert!(providers.accounts.set_class(class).await.is_err());
    assert_eq!(providers.accounts.accounts().await.unwrap(), accounts);
    assert_eq!(providers.accounts.classes().await.unwrap(), classes);

    std::fs::remove_dir(&blocker).unwrap();
    providers.accounts.create(alice).await.unwrap();
    drop(providers);
    let providers = kdx_daemon::open(dir.path(), None).unwrap();
    assert!(providers
        .accounts
        .account(b"alice")
        .await
        .unwrap()
        .is_some());
}

#[tokio::test]
async fn settings_outside_the_record_come_from_the_caller() {
    let dir = tempfile::tempdir().unwrap();
    let providers = kdx_daemon::open(dir.path(), Some(b"pw")).unwrap();
    let first = ServerConfig {
        name: b"Lab".to_vec(),
        ..ServerConfig::default()
    };
    providers.settings.save(&first).await.unwrap();
    let later = ServerConfig {
        handshake_timeout: Duration::from_secs(5),
        ..ServerConfig::default()
    };
    let config = providers.settings.load(later).unwrap();
    assert_eq!(config.name, b"Lab");
    assert_eq!(config.handshake_timeout, Duration::from_secs(5));
}

#[test]
fn a_server_does_not_start_with_settings_it_cannot_read() {
    let dir = tempfile::tempdir().unwrap();
    let providers = kdx_daemon::open(dir.path(), Some(b"pw")).unwrap();
    let path = dir.path().join("settings.kdxd");
    std::fs::write(&path, b"not records").unwrap();
    let table = kdx_proto::ChallengeTable::default();
    let err = Server::new(ServerConfig::default(), providers, table).unwrap_err();
    let StartError::Store(StoreError::Failed(cause)) = err else {
        panic!("{err:?}");
    };
    assert!(matches!(
        cause.downcast_ref(),
        Some(kdx_daemon::Error::NotKdxdFile(found)) if *found == path
    ));
    assert_eq!(std::fs::read(&path).unwrap(), b"not records");
}

#[test]
fn a_file_that_lost_its_records_is_refused() {
    let header = b"KDXD\0\0\0\x01";
    let dir = tempfile::tempdir().unwrap();
    let providers = kdx_daemon::open(dir.path(), Some(b"pw")).unwrap();
    let path = dir.path().join("settings.kdxd");
    std::fs::write(&path, header).unwrap();
    let Err(StoreError::Failed(cause)) = providers.settings.load(ServerConfig::default()) else {
        panic!("the settings load");
    };
    assert!(matches!(
        cause.downcast_ref(),
        Some(kdx_daemon::Error::Truncated(found)) if *found == path
    ));

    let path = dir.path().join("accounts.kdxd");
    std::fs::write(&path, header).unwrap();
    match kdx_daemon::open(dir.path(), Some(b"pw")) {
        Err(kdx_daemon::Error::Truncated(found)) => assert_eq!(found, path),
        other => panic!("{other:?}"),
    }
    assert_eq!(std::fs::read(&path).unwrap(), header);
}
