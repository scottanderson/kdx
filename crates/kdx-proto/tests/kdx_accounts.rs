//! Checks against `captures/kdx-accounts.pcapng`: the `kdx` CLI managing accounts on Server 1.620.

use kdx_proto::msg::admin::{Account, AccountClassIndex, AccountListEntry};
use kdx_proto::msg::{EncodeError, Status};
use kdx_proto::session::{Header, MessageType};
use kdx_proto::{AccountKey, ErrorCode};

mod common;

macro_rules! connection {
    ($port:literal) => {
        connection!($port, common::PASSWORD)
    };
    ($port:literal, $password:expr) => {
        common::session_with_key(
            include_bytes!(concat!("fixtures/kdx-accounts-", $port, ".c2s.bin")),
            include_bytes!(concat!("fixtures/kdx-accounts-", $port, ".s2c.bin")),
            &AccountKey::from_password($password),
        )
    };
}

fn one(messages: &[(Header, Vec<u8>)], kind: MessageType) -> (Header, &[u8]) {
    let found: Vec<_> = messages.iter().filter(|(h, _)| h.kind == kind).collect();
    assert_eq!(found.len(), 1, "{kind}");
    (found[0].0, &found[0].1)
}

fn success(messages: &[(Header, Vec<u8>)]) -> u32 {
    match Status::decode(one(messages, MessageType::STATUS).1).unwrap() {
        Status::Success { value } => value,
        error => panic!("{error:?}"),
    }
}

#[test]
fn create() {
    let session = connection!("58284");
    let (_, wire) = one(&session, MessageType::CREATE_ACCOUNT);
    let account = Account::decode_create(wire).unwrap();
    assert_eq!(account.login, b"rs-test");
    assert_eq!(account.name, b"RS Test");
    assert_eq!(account.class_index, AccountClassIndex(1));
    assert_eq!(account.key, Some(AccountKey::from_password(b"rs-test-pw")));
    assert_eq!(account.encode_create().unwrap(), wire);
    // The success value is the request's type.
    assert_eq!(success(&session), 507);
}

#[test]
fn account_info() {
    let session = connection!("58290");
    let (_, wire) = one(&session, MessageType::ACCOUNT_INFO);
    let account = Account::decode_info(wire).unwrap();
    assert_eq!(account.login, b"rs-test");
    assert_eq!(account.editor, b"admin");
    assert!(account.has_password);
    assert_eq!(account.key, None);
    assert_eq!(account.ignored_21, [0; 31]);
    assert_eq!(account.created, account.modified);
    assert_eq!(account.last_login, 0);
    assert_eq!(account.encode_info().unwrap(), wire);

    let session = connection!("50184");
    let (_, wire) = one(&session, MessageType::ACCOUNT_INFO);
    let account = Account::decode_info(wire).unwrap();
    assert_eq!(account.login, b"rs-nopw");
    assert!(!account.has_password);
    // The server leaves the padding uninitialized; the codec keeps it.
    assert!(account.padding.iter().any(|&b| b != 0));
    assert_eq!(account.encode_info().unwrap(), wire);
}

#[test]
fn a_key_and_a_password_flag_stay_apart() {
    let key = AccountKey::from_password(b"pw");
    let mut account = Account {
        key: Some(key.clone()),
        has_password: true,
        ..Account::default()
    };
    let wire = account.encode_info().unwrap();
    assert_eq!(wire[0x20], 1);
    assert_eq!(wire[0x21..0x40], [0; 31], "510 leaves the key out");
    assert_eq!(Account::decode_info(&wire).unwrap().key, None);
    let wire = account.encode_set().unwrap();
    let sent = Account::decode_set(&wire).unwrap();
    assert_eq!((sent.key, sent.has_password), (Some(key), false));

    account.key = None;
    let wire = account.encode_set().unwrap();
    assert_eq!(wire[0x20..0x40], [0; 32], "511 keeps the key");
    assert_eq!(
        account.encode_create(),
        Err(EncodeError::Invalid("account key"))
    );
    // 507 has no such meaning for zeros: they are the key.
    let made = Account::decode_create(&wire).unwrap();
    assert_eq!(made.encode_create().unwrap(), wire);

    // Zeros would keep the current key without a word.
    account.key = Some(AccountKey::from_bytes([0; AccountKey::LEN]));
    assert!(matches!(
        account.encode_set(),
        Err(EncodeError::Invalid("account key"))
    ));
}

#[test]
fn rename() {
    let session = connection!("47988");
    let (_, wire) = one(&session, MessageType::SET_ACCOUNT);
    let account = Account::decode_set(wire).unwrap();
    assert_eq!(account.editor, b"rs-test");
    assert_eq!(account.login, b"rs-test2");
    assert_eq!(account.key, None);
    assert_eq!(account.encode_set().unwrap(), wire);
    assert_eq!(success(&session), 511);
}

#[test]
fn change_own_password() {
    let session = connection!("58336", b"rs-test-pw");
    let (_, wire) = one(&session, MessageType::CHANGE_OWN_PASSWORD);
    assert_eq!(wire, AccountKey::from_password(b"rs-test-pw2").as_bytes());
    let (header, wire) = one(&session, MessageType::CHANGE_OWN_PASSWORD_DONE);
    assert!(header.is_reply());
    assert!(wire.is_empty());
}

#[test]
fn delete() {
    let session = connection!("50188");
    let (_, wire) = one(&session, MessageType::DELETE_ACCOUNT);
    assert_eq!(wire, b"rs-test2");
    // The deleter gets 515 as a notification, not a reply.
    let (header, wire) = one(&session, MessageType::ACCOUNT_DELETED);
    assert!(!header.is_reply());
    assert_eq!(wire, b"rs-test2");
    assert!(session.iter().all(|(h, _)| h.kind != MessageType::STATUS));

    let session = connection!("33090");
    assert!(matches!(
        Status::decode(one(&session, MessageType::STATUS).1).unwrap(),
        Status::Error {
            code: ErrorCode::NOT_FOUND,
            ..
        }
    ));
}

#[test]
fn account_list() {
    let session = connection!("58302");
    let (_, wire) = one(&session, MessageType::ACCOUNT_LIST);
    let list = AccountListEntry::decode_list(wire).unwrap();
    let logins: Vec<&[u8]> = list.iter().map(|a| a.login.as_slice()).collect();
    assert_eq!(logins, [&b"admin"[..], b"guest", b"rs-test"]);
    // admin sets Override and Protected Account itself; the others take their class's bits.
    let overrides: Vec<u32> = list.iter().map(|a| a.overrides).collect();
    assert_eq!(overrides, [1, 0, 0]);
    // Each color is the class's: Administrator, Guest, and User.
    let colors: Vec<[u8; 3]> = list.iter().map(|a| a.color.encode()).collect();
    assert_eq!(colors, [[0xff, 0, 0], [0, 0, 0], [0, 0, 0xff]]);
    assert_eq!(AccountListEntry::encode_list(&list).unwrap(), wire);

    // The first time is the modification time, not the creation time.
    let session = connection!("47992");
    let (_, wire) = one(&session, MessageType::ACCOUNT_INFO);
    let account = Account::decode_info(wire).unwrap();
    assert_eq!(account.login, b"rs-test2");
    assert!(account.modified > account.created);
    let session = connection!("46880");
    let (_, wire) = one(&session, MessageType::ACCOUNT_LIST);
    let list = AccountListEntry::decode_list(wire).unwrap();
    let entry = list.iter().find(|a| a.login == b"rs-test2").unwrap();
    assert!(entry.modified > account.modified);
    assert!(entry.last_login > entry.modified);
    assert_eq!(AccountListEntry::encode_list(&list).unwrap(), wire);
}
