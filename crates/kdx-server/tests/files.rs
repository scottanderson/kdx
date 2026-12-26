#![cfg(unix)]

//! Files and folder access, against a server on loopback.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use kdx_client::{Client, Login, ServerError};
use kdx_proto::msg::admin::{
    Account, AccountClassIndex, FolderAccess, FolderAccessItem, FolderAccessName,
};
use kdx_proto::msg::file::{CreateFolder, FileInfo, MoveItems, SetFileInfo};
use kdx_proto::msg::{FilePath, Privilege, Privileges, UserRecord};
use kdx_proto::session::MessageType;
use kdx_proto::{AccountKey, ErrorCode, Story};
use kdx_server::error::{StartError, StoreError};
use kdx_server::files::FileStore;
use kdx_server::folder_access::FolderAccessProvider;
use kdx_server::{Providers, Server, ServerConfig};
use tokio::net::TcpListener;
use tokio::time::timeout;

const ADMIN_PASSWORD: &[u8] = b"lab-only-pw!1";

/// A folder of its own under the system's temporary folder, deleted on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("kdx-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }

    /// The `Default` base folder.
    fn base(&self) -> PathBuf {
        self.0.join("Bases/Default")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A server whose files are in `dir`, with a `member` account in the User class.
async fn start(dir: &Path) -> SocketAddr {
    let store = FileStore::open(dir.join("Bases"), dir.join("Trash")).unwrap();
    let providers = Providers {
        files: Some(store),
        ..Providers::kdx(ADMIN_PASSWORD)
    };
    let own = Privileges::of(&[
        Privilege::CanLogin,
        Privilege::Upload,
        Privilege::Rename,
        Privilege::Move,
        Privilege::Delete,
    ]);
    let member = Account {
        key: Some(AccountKey::from_password(b"pw")),
        privileges: own,
        privilege_mask: Privileges::decode([0xff; Privileges::LEN]),
        class_index: AccountClassIndex(1),
        login: b"member".to_vec(),
        name: b"member".to_vec(),
        ..Account::default()
    };
    providers.accounts.create(member).await.unwrap();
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

fn code(err: &anyhow::Error) -> ErrorCode {
    err.downcast_ref::<ServerError>()
        .expect("a 1 Status error")
        .code
}

fn path(names: &[&str]) -> FilePath {
    FilePath::new(names)
}

/// The names in the folder at `names`, or the error code.
async fn names(client: &mut Client, names: &[&str]) -> Result<Vec<String>, ErrorCode> {
    let list = client.file_list(&path(names)).await.map_err(|e| code(&e))?;
    Ok(list
        .iter()
        .map(|e| String::from_utf8_lossy(&e.name).into_owned())
        .collect())
}

async fn info(client: &mut Client, names: &[&str]) -> Result<FileInfo, ErrorCode> {
    let reply = client
        .request(
            MessageType::GET_FILE_FOLDER_INFO,
            &path(names).encode().unwrap(),
        )
        .await
        .map_err(|e| code(&e))?;
    Ok(FileInfo::decode(&reply).unwrap())
}

async fn create_folder(
    client: &mut Client,
    parent: &[&str],
    name: &str,
    access: &str,
    owner: &str,
) -> Result<(), ErrorCode> {
    let request = CreateFolder {
        path: path(parent),
        name: name.into(),
        access: access.into(),
        owner: owner.into(),
        ..CreateFolder::default()
    };
    client
        .request(MessageType::CREATE_FOLDER, &request.encode().unwrap())
        .await
        .map(drop)
        .map_err(|e| code(&e))
}

async fn move_items(
    client: &mut Client,
    from: &[&str],
    to: &[&str],
    name: &str,
) -> Result<(), ErrorCode> {
    let request = MoveItems {
        destination: path(to),
        source: path(from),
        names: vec![name.into()],
    };
    client
        .request(MessageType::MOVE_FILE_FOLDER, &request.encode().unwrap())
        .await
        .map(drop)
        .map_err(|e| code(&e))
}

#[tokio::test(flavor = "multi_thread")]
async fn no_path_leads_out_of_the_base_folder() {
    let dir = TempDir::new("files-escape");
    let addr = start(&dir.0).await;
    let outside = dir.0.join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("secret.txt"), b"secret").unwrap();
    std::os::unix::fs::symlink(&outside, dir.base().join("escape")).unwrap();
    std::os::unix::fs::symlink("../..", dir.base().join("Uploads [UL]/up")).unwrap();
    std::os::unix::fs::symlink("/", dir.base().join("root")).unwrap();

    for (who, password) in [(&b"admin"[..], ADMIN_PASSWORD), (b"member", b"pw")] {
        let mut client = login(addr, who, password).await;
        for bad in [
            &[".."][..],
            &["Uploads [UL]", ".."],
            &["escape"],
            &["Uploads [UL]", "up"],
            &["root"],
            &["/etc"],
            &["."],
        ] {
            assert_eq!(
                names(&mut client, bad).await,
                Err(ErrorCode::FOLDER_MISSING),
                "{bad:?}"
            );
        }
        let escape = info(&mut client, &["escape"]).await.unwrap();
        assert_eq!(escape.kind, b"alias/unattached");
        assert_eq!(escape.attributes, 0x24);
        assert_eq!(
            info(&mut client, &["escape", "secret.txt"]).await.err(),
            Some(ErrorCode::ITEM_MISSING)
        );
        let root = client.file_list(&path(&[])).await.unwrap();
        assert!(root
            .iter()
            .filter(|e| e.name != b"Admin Dropbox [DB]" && e.name != b"Uploads [UL]")
            .all(|e| e.attributes == 0x24));
        let moved = move_items(&mut client, &["Uploads [UL]"], &["escape"], "x").await;
        let expected = if who == b"admin" {
            ErrorCode::FOLDER_MISSING
        } else {
            ErrorCode::ACCESS_DENIED
        };
        assert_eq!(moved, Err(expected), "{who:?}");
    }
    assert!(outside.join("secret.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn folder_access_hides_folders_and_their_contents() {
    let dir = TempDir::new("files-access");
    let addr = start(&dir.0).await;
    std::fs::write(dir.base().join("Admin Dropbox [DB]/dropped.txt"), b"x").unwrap();
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    let mut member = login(addr, b"member", b"pw").await;

    assert_eq!(
        names(&mut boss, &["Admin Dropbox [DB]"]).await,
        Ok(vec!["dropped.txt".into()])
    );
    assert_eq!(
        names(&mut member, &["Admin Dropbox [DB]"]).await,
        Ok(vec![])
    );

    let hidden = FolderAccess {
        class_rules: std::array::from_fn(|i| if i == 0 { 0xfffe_0000 } else { 0 }),
        name: b"hid".to_vec(),
        ..FolderAccess::default()
    };
    boss.request(MessageType::CREATE_FOLDER_ACCESS, &hidden.encode().unwrap())
        .await
        .unwrap();
    create_folder(&mut boss, &[], "Secret", "hid", "")
        .await
        .unwrap();
    let root = boss.file_list(&path(&[])).await.unwrap();
    let secret = root.iter().find(|e| e.name == b"Secret [hid]").unwrap();
    assert_eq!(secret.attributes, 0x0100_0002);
    assert_eq!(secret.kind_code, 3);
    let seen = names(&mut member, &[]).await.unwrap();
    assert_eq!(seen, ["Admin Dropbox [DB]", "Uploads [UL]"]);
    assert_eq!(names(&mut member, &["Secret [hid]"]).await, Ok(vec![]));

    assert_eq!(
        create_folder(&mut member, &[], "mine", "", "").await,
        Err(ErrorCode::ACCESS_DENIED)
    );
    create_folder(&mut member, &["Uploads [UL]"], "mine", "", "")
        .await
        .unwrap();
    assert_eq!(
        create_folder(&mut member, &["Uploads [UL]"], "box", "DB", "").await,
        Err(ErrorCode::ACCESS_DENIED)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_drop_box_owner_sees_its_contents() {
    let dir = TempDir::new("files-owner");
    let addr = start(&dir.0).await;
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    create_folder(&mut boss, &["Uploads [UL]"], "box", "DB", "member")
        .await
        .unwrap();
    std::fs::write(dir.base().join("Uploads [UL]/box [DB,member]/a.txt"), b"x").unwrap();
    let mut member = login(addr, b"member", b"pw").await;
    let mut guest = login(addr, b"", b"").await;
    let inside = ["Uploads [UL]", "box [DB,member]"];
    assert_eq!(names(&mut member, &inside).await, Ok(vec!["a.txt".into()]));
    assert_eq!(names(&mut guest, &inside).await, Ok(vec![]));
}

#[tokio::test(flavor = "multi_thread")]
async fn new_folder_names_are_checked() {
    let dir = TempDir::new("files-names");
    let addr = start(&dir.0).await;
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    let uploads = ["Uploads [UL]"];
    assert_eq!(
        create_folder(&mut boss, &uploads, "x.LNK", "", "").await,
        Err(ErrorCode::BAD_NAME)
    );
    assert_eq!(
        create_folder(&mut boss, &uploads, "a [b]", "", "").await,
        Err(ErrorCode::BAD_NAME)
    );
    assert_eq!(
        create_folder(&mut boss, &uploads, "a/b", "", "").await,
        Err(ErrorCode::BAD_NAME)
    );
    let long = "n".repeat(0xfb);
    assert_eq!(
        create_folder(&mut boss, &uploads, &long, "DB", "").await,
        Err(ErrorCode::BAD_NAME)
    );
    create_folder(&mut boss, &uploads, "a []", "", "")
        .await
        .unwrap();
    create_folder(&mut boss, &uploads, "lab", "", "owner-ignored")
        .await
        .unwrap();
    assert_eq!(
        create_folder(&mut boss, &uploads, "lab", "", "").await,
        Err(ErrorCode::NAME_EXISTS)
    );
    create_folder(&mut boss, &["Uploads [UL]", "from-path"], "", "", "")
        .await
        .unwrap();
    let mut got = names(&mut boss, &uploads).await.unwrap();
    got.sort();
    assert_eq!(got, ["a []", "from-path", "lab"]);
}

async fn rename(client: &mut Client, names: &[&str], name: &str) -> Result<(), ErrorCode> {
    let request = SetFileInfo {
        flags: SetFileInfo::RENAME,
        path: path(names),
        name: name.into(),
        ..SetFileInfo::default()
    };
    client
        .send_checked(
            MessageType::SET_FILE_FOLDER_INFO,
            &request.encode().unwrap(),
        )
        .await
        .map_err(|e| code(&e))
}

#[tokio::test(flavor = "multi_thread")]
async fn renames_keep_the_folder_access_tag() {
    let dir = TempDir::new("files-rename");
    let addr = start(&dir.0).await;
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    create_folder(&mut boss, &["Uploads [UL]"], "box", "DB", "member")
        .await
        .unwrap();
    let mine = ["Uploads [UL]", "box [DB,member]"];
    create_folder(&mut boss, &mine, "inner", "DB", "member")
        .await
        .unwrap();
    std::fs::write(dir.base().join("Uploads [UL]/box [DB,member]/a.txt"), b"x").unwrap();
    let mut member = login(addr, b"member", b"pw").await;
    let inside = |name| [mine[0], mine[1], name];

    rename(&mut member, &inside("a.txt"), "b.txt")
        .await
        .unwrap();
    let denied = rename(&mut member, &inside("inner [DB,member]"), "inner").await;
    assert_eq!(denied, Err(ErrorCode::ACCESS_DENIED));
    let other = rename(&mut member, &inside("inner [DB,member]"), "inner [DB,boss]").await;
    assert_eq!(
        other,
        Err(ErrorCode::ACCESS_DENIED),
        "the owner is part of the tag"
    );
    rename(&mut member, &inside("inner [DB,member]"), "new [DB,member]")
        .await
        .unwrap();
    let mut got = names(&mut member, &mine).await.unwrap();
    got.sort();
    assert_eq!(got, ["b.txt", "new [DB,member]"]);

    assert_eq!(
        rename(&mut member, &mine, "x [DB,member]").await,
        Err(ErrorCode::ACCESS_DENIED),
        "Uploads [UL] does not allow Rename"
    );
    assert_eq!(
        rename(&mut member, &[], "x").await,
        Err(ErrorCode::ACCESS_DENIED)
    );
    rename(&mut boss, &mine, "box2").await.unwrap();
    assert_eq!(
        names(&mut boss, &["Uploads [UL]"]).await,
        Ok(vec!["box2".into()])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn aliases_moves_and_the_trash() {
    let dir = TempDir::new("files-alias");
    let addr = start(&dir.0).await;
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    let uploads = dir.base().join("Uploads [UL]");
    std::fs::write(uploads.join("a.txt"), b"abc").unwrap();
    let alias = MoveItems {
        destination: path(&["Uploads [UL]"]),
        source: path(&["Uploads [UL]"]),
        names: vec![b"a.txt".to_vec()],
    };
    boss.request(MessageType::CREATE_ALIAS, &alias.encode().unwrap())
        .await
        .unwrap();
    let again = boss
        .request(MessageType::CREATE_ALIAS, &alias.encode().unwrap())
        .await
        .unwrap_err();
    assert_eq!(
        code(&again),
        ErrorCode::NAME_EXISTS,
        "only one other name is tried"
    );
    let mut got = names(&mut boss, &["Uploads [UL]"]).await.unwrap();
    got.sort();
    assert_eq!(got, ["a alias.txt", "a.txt"]);
    let target = std::fs::read_link(uploads.join("a alias.txt")).unwrap();
    assert_eq!(target, uploads.join("a.txt"));
    let linked = info(&mut boss, &["Uploads [UL]", "a alias.txt"])
        .await
        .unwrap();
    assert_eq!((linked.attributes, linked.size), (4, 3));
    assert_eq!(linked.kind, b"text/plain");

    let mut member = login(addr, b"member", b"pw").await;
    let err = member
        .request(MessageType::CREATE_ALIAS, &alias.encode().unwrap())
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::ACCESS_DENIED);

    create_folder(&mut boss, &["Uploads [UL]"], "box", "DB", "member")
        .await
        .unwrap();
    let mine = ["Uploads [UL]", "box [DB,member]"];
    let sub = ["Uploads [UL]", "sub"];
    std::fs::create_dir(uploads.join("sub")).unwrap();
    std::fs::write(uploads.join("box [DB,member]/b.txt"), b"b").unwrap();
    move_items(&mut member, &mine, &sub, "b.txt").await.unwrap();
    assert!(uploads.join("sub/b.txt").exists());
    std::fs::write(uploads.join("box [DB,member]/b.txt"), b"new").unwrap();
    let exists = move_items(&mut member, &mine, &sub, "b.txt").await;
    assert_eq!(exists, Err(ErrorCode::NAME_EXISTS));
    let out = move_items(&mut member, &sub, &mine, "b.txt").await;
    assert_eq!(
        out,
        Err(ErrorCode::ACCESS_DENIED),
        "Uploads [UL] does not allow Move Out"
    );

    let trash = |name: &str| {
        let request = kdx_proto::msg::file::MoveToTrash {
            folder: path(&["Uploads [UL]"]),
            names: vec![name.into()],
        };
        request.encode().unwrap()
    };
    assert_eq!(
        code(
            &member
                .request(MessageType::MOVE_TO_TRASH, &trash("a.txt"))
                .await
                .unwrap_err()
        ),
        ErrorCode::ACCESS_DENIED
    );
    for _ in 0..2 {
        boss.request(MessageType::MOVE_TO_TRASH, &trash("a.txt"))
            .await
            .unwrap();
        std::fs::write(uploads.join("a.txt"), b"again").unwrap();
    }
    let mut trashed: Vec<_> = std::fs::read_dir(dir.0.join("Trash"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    trashed.sort();
    assert_eq!(trashed, ["a.txt", "a.txt2"]);
    boss.request(MessageType::EMPTY_TRASH, &[]).await.unwrap();
    assert_eq!(std::fs::read_dir(dir.0.join("Trash")).unwrap().count(), 0);
}

async fn create(client: &mut Client, item: FolderAccess) -> Result<Vec<u8>, ErrorCode> {
    client
        .request(MessageType::CREATE_FOLDER_ACCESS, &item.encode().unwrap())
        .await
        .map_err(|e| code(&e))
}

#[tokio::test(flavor = "multi_thread")]
async fn folder_access_items_can_be_made_changed_and_deleted() {
    let dir = TempDir::new("files-items");
    let addr = start(&dir.0).await;
    let mut boss = login(addr, b"admin", ADMIN_PASSWORD).await;
    let item = |name: &str, current: &str| FolderAccess {
        name: name.into(),
        current_name: current.into(),
        description: b"lab".to_vec(),
        ..FolderAccess::default()
    };
    assert_eq!(
        create(&mut boss, item("two words", "")).await.err(),
        Some(ErrorCode::INVALID_NAME)
    );
    create(&mut boss, item("lab-item", "")).await.unwrap();
    assert_eq!(
        create(&mut boss, item("LAB-ITEM", "")).await.err(),
        Some(ErrorCode::EXISTS)
    );
    let mut short = item("short", "").encode().unwrap();
    short.truncate(short.len() - 4);
    let err = boss
        .request(MessageType::CREATE_FOLDER_ACCESS, &short)
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::CORRUPT);

    // The server skips the string at 0xb0 to find the current name.
    let renamed = FolderAccess {
        ignored_b0: b"skipped".to_vec(),
        ..item("lab-item2", "lab-item")
    };
    boss.request(MessageType::SET_FOLDER_ACCESS, &renamed.encode().unwrap())
        .await
        .unwrap();
    let get = |name: &str| FolderAccessName(name.into()).encode();
    let err = boss
        .request(MessageType::GET_FOLDER_ACCESS, &get("lab-item"))
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);
    let stored = boss
        .request(MessageType::GET_FOLDER_ACCESS, &get("lab-item2"))
        .await
        .unwrap();
    assert_eq!(stored, renamed.encode().unwrap());

    let list = boss
        .request(MessageType::GET_FOLDER_ACCESS_LIST, &[])
        .await
        .unwrap();
    let names: Vec<Vec<u8>> = FolderAccessItem::decode_list(&list)
        .unwrap()
        .into_iter()
        .map(|i| i.name)
        .collect();
    assert_eq!(names, [&b"[Default]"[..], b"DB", b"lab-item2", b"UL"]);

    boss.send(MessageType::DELETE_FOLDER_ACCESS, &get("lab-item2"))
        .await
        .unwrap();
    let deleted = timeout(Duration::from_secs(5), async {
        loop {
            let (header, payload) = boss.next_event().await.unwrap();
            if header.kind == MessageType::FOLDER_ACCESS_DELETED {
                return payload;
            }
        }
    })
    .await
    .unwrap();
    assert_eq!(deleted, b"lab-item2");
    let err = boss
        .request(MessageType::DELETE_FOLDER_ACCESS, &get("lab-item2"))
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::NOT_FOUND);

    let mut member = login(addr, b"member", b"pw").await;
    let err = member
        .request(MessageType::GET_FOLDER_ACCESS_LIST, &[])
        .await
        .unwrap_err();
    assert_eq!(code(&err), ErrorCode::ACCESS_DENIED);
    member
        .send(MessageType::GET_FOLDER_ACCESS_LIST, &1u32.to_be_bytes())
        .await
        .unwrap();
    let after = member.file_list(&path(&[])).await;
    assert!(after.is_ok(), "the quiet request gets no reply: {after:?}");
    while let Ok(Ok((header, _))) = timeout(Duration::from_millis(50), member.next_event()).await {
        assert_ne!(header.kind, MessageType::STATUS);
        assert_ne!(header.kind, MessageType::FOLDER_ACCESS_LIST);
    }
}

#[test]
fn a_new_store_has_the_default_folders() {
    let dir = TempDir::new("files-new");
    FileStore::open(dir.0.join("Bases"), dir.0.join("Trash")).unwrap();
    let mut made: Vec<_> = std::fs::read_dir(dir.base())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    made.sort();
    assert_eq!(made, ["Admin Dropbox [DB]", "Uploads [UL]"]);
}

/// Folder access items that can't be read, and whether they were saved over.
#[derive(Default)]
struct NoItems {
    saved: AtomicBool,
}

#[kdx_server::async_trait]
impl FolderAccessProvider for NoItems {
    fn items(&self) -> Result<Vec<FolderAccess>, StoreError> {
        Err(StoreError::failed("disk gone"))
    }
    async fn save(&self, _: Vec<FolderAccess>) -> Result<(), StoreError> {
        self.saved.store(true, Ordering::Relaxed);
        Ok(())
    }
}

#[test]
fn a_server_does_not_start_without_its_folder_access() {
    let items = Arc::new(NoItems::default());
    let providers = Providers {
        folder_access: items.clone(),
        ..Providers::kdx(ADMIN_PASSWORD)
    };
    let table = kdx_test_tables::table(Story::Kdx);
    let err = Server::new(ServerConfig::default(), providers, table).unwrap_err();
    assert!(matches!(err, StartError::Store(StoreError::Failed(_))));
    assert!(!items.saved.load(Ordering::Relaxed));
}
