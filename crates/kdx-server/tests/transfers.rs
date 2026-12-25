#![cfg(unix)]

//! Downloads and uploads on transfer connections, against a server on loopback.

use std::io::Cursor;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use kdx_client::{Client, Connection, Login, ServerError};
use kdx_proto::msg::admin::{
    Account, AccountClassIndex, HistoryList, HistoryRecord, MonitoredConnection,
};
use kdx_proto::msg::status::Status;
use kdx_proto::msg::transfer::{
    DownloadFile, DownloadInfo, FileStrings, NotifySpeedLimit, UploadFile, UploadReply,
};
use kdx_proto::msg::user::UserId;
use kdx_proto::msg::{FilePath, Privilege, Privileges, UserRecord, UserTransfer};
use kdx_proto::session::MessageType;
use kdx_proto::{AccountKey, ErrorCode, Story};
use kdx_server::files::FileStore;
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

/// `len` bytes that differ from one 0x1000 block to the next.
fn data(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i % 251 + i / 0x1000) as u8).collect()
}

/// A server whose files are in `dir`, with these accounts in the User class:
/// `member` may download and upload, and `viewer` may only log in.
async fn start(dir: &Path, config: ServerConfig, speed_limit: u16) -> SocketAddr {
    let store = FileStore::open(dir.join("Bases"), dir.join("Trash")).unwrap();
    let providers = Providers {
        files: Some(store),
        ..Providers::kdx(ADMIN_PASSWORD)
    };
    for (login, own) in [
        (
            "member",
            &[Privilege::CanLogin, Privilege::Download, Privilege::Upload][..],
        ),
        ("viewer", &[Privilege::CanLogin][..]),
    ] {
        let account = Account {
            key: Some(AccountKey::from_password(b"pw")),
            privileges: Privileges::of(own),
            privilege_mask: Privileges::decode([0xff; Privileges::LEN]),
            class_index: AccountClassIndex(1),
            login: login.into(),
            name: login.into(),
            ..Account::default()
        };
        providers.accounts.create(account).await.unwrap();
    }
    let mut class = providers
        .accounts
        .class(AccountClassIndex(1))
        .await
        .unwrap()
        .unwrap();
    class.speed_limit = speed_limit;
    providers.accounts.set_class(class).await.unwrap();
    let table = kdx_test_tables::table(Story::Kdx);
    let server = Server::new(config, providers, table).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { server.run_on(listener).await });
    addr
}

async fn login(addr: SocketAddr, name: &str) -> Client {
    let password = if name == "admin" {
        ADMIN_PASSWORD
    } else {
        b"pw"
    };
    let login = Login {
        name: name.into(),
        password: password.to_vec(),
    };
    let me = UserRecord {
        nick: name.into(),
        ..UserRecord::default()
    };
    Client::login(addr, &login, &me, kdx_test_tables::table(Story::Kdx))
        .await
        .unwrap()
}

/// A transfer connection of `client`.
async fn attach(addr: SocketAddr, client: &Client) -> Connection {
    Connection::attach(
        addr,
        client.info.user_id,
        &client.info.session_key,
        &kdx_test_tables::table(Story::Kdx),
    )
    .await
    .unwrap()
}

fn code(err: &anyhow::Error) -> ErrorCode {
    err.downcast_ref::<ServerError>()
        .unwrap_or_else(|| panic!("not a 1 Status error: {err:#}"))
        .code
}

fn path(names: &[&str]) -> FilePath {
    FilePath::new(names)
}

/// Downloads the file at `names` from `offset`: the 413 Download File (R), the start, and the data from the start.
async fn download(
    client: &mut Client,
    names: &[&str],
    offset: u64,
) -> Result<(DownloadInfo, u64, Vec<u8>), ErrorCode> {
    let mut sink = Cursor::new(Vec::new());
    let (info, start) = timeout(
        Duration::from_secs(20),
        client.download(&path(names), offset, &mut sink),
    )
    .await
    .unwrap()
    .map_err(|e| code(&e))?;
    let start_at = usize::try_from(start).unwrap();
    let data = sink
        .into_inner()
        .get(start_at..)
        .unwrap_or_default()
        .to_vec();
    Ok((info, start, data))
}

/// Uploads `data` as `name` into the folder at `folder`, and gives where the server resumed.
async fn upload(
    client: &mut Client,
    folder: &[&str],
    name: &str,
    data: &[u8],
) -> Result<u64, ErrorCode> {
    let mut source = Cursor::new(data.to_vec());
    timeout(
        Duration::from_secs(20),
        client.upload(
            &path(folder),
            name.as_bytes(),
            data.len() as u64,
            &mut source,
        ),
    )
    .await
    .unwrap()
    .map_err(|e| code(&e))
}

/// The status code of the reply to `txid`, skipping other messages.
async fn status(conn: &mut Connection, txid: u32) -> ErrorCode {
    loop {
        let (header, payload) = timeout(Duration::from_secs(10), conn.recv())
            .await
            .unwrap()
            .unwrap();
        if header.txid == txid && header.is_reply() {
            assert_eq!(header.kind, MessageType::STATUS);
            return match Status::decode(&payload).unwrap() {
                Status::Error { code, .. } => code,
                other => panic!("not an error: {other:?}"),
            };
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn downloads_resume_at_a_multiple_of_0x1000() {
    let dir = TempDir::new("downloads");
    let addr = start(&dir.0, ServerConfig::default(), 0).await;
    let file = data(600_000);
    std::fs::write(dir.base().join("big.bin"), &file).unwrap();
    let mut admin = login(addr, "admin").await;

    let (info, start, got) = download(&mut admin, &["big.bin"], 0).await.unwrap();
    assert_eq!((info.data_size, info.rsrc_size, start), (600_000, 0, 0));
    assert_eq!(info.attributes, 1, "the attributes of a file");
    assert_eq!(
        info.strings,
        FileStrings {
            name: b"big.bin".to_vec(),
            kind: b"exttype/bin".to_vec(),
            ..FileStrings::default()
        }
    );
    assert!(got == file);

    let (_, start, got) = download(&mut admin, &["big.bin"], 300_000).await.unwrap();
    assert_eq!(start, 299_008);
    assert!(got == file[299_008..]);

    let (_, start, got) = download(&mut admin, &["big.bin"], 700_000).await.unwrap();
    assert_eq!((start, got.len()), (600_000, 0));

    assert_eq!(
        download(&mut admin, &["gone.bin"], 0).await.unwrap_err(),
        ErrorCode::FILE_MISSING
    );
    assert_eq!(
        download(&mut admin, &["gone", "x"], 0).await.unwrap_err(),
        ErrorCode::FILE_MISSING
    );
    assert_eq!(
        download(&mut admin, &["Uploads [UL]"], 0)
            .await
            .unwrap_err(),
        ErrorCode::NOT_A_FILE
    );

    std::os::unix::fs::symlink(dir.base().join("big.bin"), dir.base().join("alias")).unwrap();
    let (info, _, got) = download(&mut admin, &["alias"], 0).await.unwrap();
    assert_eq!(info.strings.name, b"alias");
    assert!(got == file);
    std::os::unix::fs::symlink("/etc/hostname", dir.base().join("escape")).unwrap();
    assert_eq!(
        download(&mut admin, &["escape"], 0).await.unwrap_err(),
        ErrorCode::FILE_MISSING
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn uploads_resume_and_land_under_their_name() {
    let dir = TempDir::new("uploads");
    let addr = start(&dir.0, ServerConfig::default(), 0).await;
    let uploads = dir.base().join("Uploads [UL]");
    let file = data(100_000);
    let mut admin = login(addr, "admin").await;

    assert_eq!(
        upload(&mut admin, &["Uploads [UL]"], "up.bin", &file).await,
        Ok(0)
    );
    assert!(std::fs::read(uploads.join("up.bin")).unwrap() == file);
    assert!(!uploads.join("up.bin.prt").exists());
    assert_eq!(
        upload(&mut admin, &["Uploads [UL]"], "up.bin", &file).await,
        Err(ErrorCode::NAME_EXISTS)
    );

    let mut partial = file[..5000].to_vec();
    partial.extend_from_slice(b"bytes past the last whole block");
    std::fs::write(uploads.join("res.bin.prt"), partial).unwrap();
    assert_eq!(
        upload(&mut admin, &["Uploads [UL]"], "res.bin", &file).await,
        Ok(0x1000)
    );
    assert!(std::fs::read(uploads.join("res.bin")).unwrap() == file);
    assert!(!uploads.join("res.bin.prt").exists());

    assert_eq!(upload(&mut admin, &[], "a/b.txt", b"x").await, Ok(0));
    assert_eq!(std::fs::read(dir.base().join("a-b.txt")).unwrap(), b"x");
    assert_eq!(upload(&mut admin, &[], "empty", &[]).await, Ok(0));
    assert_eq!(
        std::fs::metadata(dir.base().join("empty")).unwrap().len(),
        0
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn transfers_need_privileges_and_folder_access() {
    let dir = TempDir::new("transfer-access");
    let addr = start(&dir.0, ServerConfig::default(), 0).await;
    std::fs::write(dir.base().join("open.txt"), b"open").unwrap();
    std::fs::write(dir.base().join("Admin Dropbox [DB]/secret.txt"), b"secret").unwrap();

    let mut viewer = login(addr, "viewer").await;
    assert_eq!(
        download(&mut viewer, &["open.txt"], 0).await.unwrap_err(),
        ErrorCode::ACCESS_DENIED
    );
    assert_eq!(
        upload(&mut viewer, &["Uploads [UL]"], "v.txt", b"v").await,
        Err(ErrorCode::ACCESS_DENIED)
    );

    let mut member = login(addr, "member").await;
    let (_, _, got) = download(&mut member, &["open.txt"], 0).await.unwrap();
    assert_eq!(got, b"open");
    assert_eq!(
        download(&mut member, &["Admin Dropbox [DB]", "secret.txt"], 0)
            .await
            .unwrap_err(),
        ErrorCode::ACCESS_DENIED
    );
    assert_eq!(
        upload(&mut member, &[], "m.txt", b"m").await,
        Err(ErrorCode::ACCESS_DENIED)
    );
    assert_eq!(
        upload(&mut member, &["Uploads [UL]"], "m.txt", b"m").await,
        Ok(0)
    );
    assert_eq!(
        upload(&mut member, &["Admin Dropbox [DB]"], "m.txt", b"m").await,
        Ok(0)
    );
    assert_eq!(
        std::fs::read(dir.base().join("Admin Dropbox [DB]/m.txt")).unwrap(),
        b"m"
    );

    let plain = DownloadFile {
        options: DownloadFile::PLAIN,
        path: path(&["open.txt"]),
        ..DownloadFile::default()
    };
    let mut conn = attach(addr, &member).await;
    let txid = conn
        .send(MessageType::DOWNLOAD_FILE, &plain.encode().unwrap())
        .await
        .unwrap();
    assert_eq!(status(&mut conn, txid).await, ErrorCode::ACCESS_DENIED);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_history_records_each_transfer() {
    let dir = TempDir::new("transfer-history");
    let addr = start(&dir.0, ServerConfig::default(), 0).await;
    std::fs::write(dir.base().join("a.txt"), b"a").unwrap();
    let mut admin = login(addr, "admin").await;
    admin
        .request(MessageType::SERVER_HISTORY_JOIN, &[])
        .await
        .unwrap();
    download(&mut admin, &["a.txt"], 0).await.unwrap();
    // The client has the whole file before the server records the end.
    let recorded = async {
        loop {
            let (header, payload) = admin.next_event().await.unwrap();
            if header.kind == MessageType::SERVER_HISTORY_ADDED
                && HistoryRecord::decode_added(&payload).unwrap().kind.0 == 188
            {
                return;
            }
        }
    };
    timeout(Duration::from_secs(5), recorded).await.unwrap();
    admin
        .send(MessageType::SERVER_HISTORY_LEAVE, &[])
        .await
        .unwrap();
    upload(&mut admin, &["Uploads [UL]"], "b.txt", b"b")
        .await
        .unwrap();

    let reply = admin
        .request(MessageType::SERVER_HISTORY_JOIN, &[])
        .await
        .unwrap();
    let records: Vec<_> = HistoryList::decode(&reply)
        .unwrap()
        .records
        .into_iter()
        .filter(|r| r.path != FilePath::default())
        .map(|r| (r.kind.0, r.user_id, r.path))
        .collect();
    let me = admin.info.user_id;
    assert_eq!(
        records,
        [
            (412, me, path(&["a.txt"])),
            (188, me, path(&["a.txt"])),
            (415, me, path(&["Uploads [UL]", "b.txt"])),
            (189, me, path(&["Uploads [UL]", "b.txt"])),
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connection_runs_one_transfer_at_a_time() {
    let dir = TempDir::new("transfer-busy");
    let addr = start(&dir.0, ServerConfig::default(), 0).await;
    let big = std::fs::File::create(dir.base().join("big.bin")).unwrap();
    big.set_len(0x40_0000).unwrap();
    let admin = login(addr, "admin").await;

    let request = DownloadFile {
        path: path(&["big.bin"]),
        ..DownloadFile::default()
    }
    .encode()
    .unwrap();
    let mut conn = attach(addr, &admin).await;
    let first = conn
        .send(MessageType::DOWNLOAD_FILE, &request)
        .await
        .unwrap();
    let second = conn
        .send(MessageType::DOWNLOAD_FILE, &request)
        .await
        .unwrap();
    let (header, _) = conn.recv().await.unwrap();
    assert_eq!(
        (header.kind, header.txid),
        (MessageType::DOWNLOAD_FILE_REPLY, first)
    );
    let data = conn.recv_data(&mut tokio::io::sink()).await.unwrap();
    assert_eq!((data.txid, data.len), (first, 0x40_0000));
    let rsrc = conn.recv_data(&mut tokio::io::sink()).await.unwrap();
    assert!(!rsrc.is_reply() && rsrc.len == 0);
    assert_eq!(status(&mut conn, second).await, ErrorCode::PROTOCOL_BREACH);

    let upload = UploadFile {
        data_size: 3,
        strings: FileStrings {
            name: b"u.txt".to_vec(),
            ..FileStrings::default()
        },
        folder: path(&["Uploads [UL]"]),
        ..UploadFile::default()
    };
    let txid = conn
        .send(MessageType::UPLOAD_FILE, &upload.encode().unwrap())
        .await
        .unwrap();
    let (header, payload) = conn.recv().await.unwrap();
    assert_eq!(
        (header.kind, header.txid),
        (MessageType::UPLOAD_FILE_REPLY, txid)
    );
    assert_eq!(UploadReply::decode(&payload).unwrap().rsrc_offset, u64::MAX);
    let during = conn
        .send(MessageType::DOWNLOAD_FILE, &request)
        .await
        .unwrap();
    assert_eq!(status(&mut conn, during).await, ErrorCode::PROTOCOL_BREACH);
    let list = conn
        .send(MessageType::GET_FILE_LIST, &path(&[]).encode().unwrap())
        .await
        .unwrap();
    let (header, _) = conn.recv().await.unwrap();
    assert_eq!((header.kind, header.txid), (MessageType::FILE_LIST, list));
    conn.send_data(MessageType::UPLOAD_FILE_DATA, 3, &mut &b"abc"[..])
        .await
        .unwrap();
    conn.send_data(MessageType::UPLOAD_FILE_DATA, 0, &mut tokio::io::empty())
        .await
        .unwrap();
    let (header, payload) = conn.recv().await.unwrap();
    assert_eq!(header.kind, MessageType::UPLOAD_FILE_COMPLETE);
    assert!(!header.is_reply() && payload.is_empty());
    assert_eq!(
        std::fs::read(dir.base().join("Uploads [UL]/u.txt")).unwrap(),
        b"abc"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_fork_of_the_wrong_length_ends_the_upload() {
    let dir = TempDir::new("transfer-bad-fork");
    let addr = start(&dir.0, ServerConfig::default(), 0).await;
    let admin = login(addr, "admin").await;
    let upload = UploadFile {
        data_size: 10,
        strings: FileStrings {
            name: b"short.txt".to_vec(),
            ..FileStrings::default()
        },
        ..UploadFile::default()
    };
    let mut conn = attach(addr, &admin).await;
    let txid = conn
        .send(MessageType::UPLOAD_FILE, &upload.encode().unwrap())
        .await
        .unwrap();
    let (header, _) = conn.recv().await.unwrap();
    assert_eq!(header.kind, MessageType::UPLOAD_FILE_REPLY);
    conn.send_data(MessageType::UPLOAD_FILE_DATA, 3, &mut &b"abc"[..])
        .await
        .unwrap();
    assert_eq!(status(&mut conn, txid).await, ErrorCode::BAD_DATA);
    assert!(timeout(Duration::from_secs(5), conn.recv())
        .await
        .unwrap()
        .is_err());
    assert!(!dir.base().join("short.txt").exists());
    assert!(dir.base().join("short.txt.prt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn large_downloads_are_refused_while_the_user_downloads() {
    let dir = TempDir::new("transfer-alone");
    let addr = start(&dir.0, ServerConfig::default(), 1).await;
    let big = std::fs::File::create(dir.base().join("big.bin")).unwrap();
    big.set_len(0x4_0001).unwrap();
    std::fs::write(dir.base().join("small.bin"), data(0x4_0000)).unwrap();
    let member = login(addr, "member").await;

    // At 1 KiB per second, the first download stays running.
    let mut first = attach(addr, &member).await;
    let request = |name: &str| {
        DownloadFile {
            path: path(&[name]),
            ..DownloadFile::default()
        }
        .encode()
        .unwrap()
    };
    first
        .send(MessageType::DOWNLOAD_FILE, &request("small.bin"))
        .await
        .unwrap();
    let (header, _) = first.recv().await.unwrap();
    assert_eq!(header.kind, MessageType::DOWNLOAD_FILE_REPLY);

    let mut second = attach(addr, &member).await;
    let txid = second
        .send(MessageType::DOWNLOAD_FILE, &request("big.bin"))
        .await
        .unwrap();
    assert_eq!(status(&mut second, txid).await, ErrorCode::DOWNLOAD_RUNNING);
    second
        .send(MessageType::DOWNLOAD_FILE, &request("small.bin"))
        .await
        .unwrap();
    let (header, _) = second.recv().await.unwrap();
    assert_eq!(header.kind, MessageType::DOWNLOAD_FILE_REPLY);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_class_speed_limit_slows_downloads_and_comes_in_419() {
    let dir = TempDir::new("transfer-speed");
    let addr = start(&dir.0, ServerConfig::default(), 1).await;
    let file = data(0x1000 + 100);
    std::fs::write(dir.base().join("slow.bin"), &file).unwrap();
    let mut member = login(addr, "member").await;

    let began = Instant::now();
    let (_, _, got) = download(&mut member, &["slow.bin"], 0).await.unwrap();
    assert!(got == file);
    assert!(
        began.elapsed() >= Duration::from_millis(3500),
        "{:?}",
        began.elapsed()
    );
    let (header, payload) = timeout(Duration::from_secs(5), member.next_event())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(header.kind, MessageType::NOTIFY_SPEED_LIMIT);
    assert_eq!(
        NotifySpeedLimit::decode(&payload).unwrap().bytes_per_second,
        0x400
    );

    let mut admin = login(addr, "admin").await;
    let began = Instant::now();
    download(&mut admin, &["slow.bin"], 0).await.unwrap();
    assert!(began.elapsed() < Duration::from_secs(3));
}

#[tokio::test(flavor = "multi_thread")]
async fn downloads_share_the_total_speed_limit() {
    let dir = TempDir::new("transfer-total");
    let config = ServerConfig {
        speed_limit: 0x5000,
        ..ServerConfig::default()
    };
    let addr = start(&dir.0, config, 0).await;
    std::fs::write(dir.base().join("a.bin"), data(100)).unwrap();
    let mut member = login(addr, "member").await;
    download(&mut member, &["a.bin"], 0).await.unwrap();
    let (header, payload) = timeout(Duration::from_secs(5), member.next_event())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(header.kind, MessageType::NOTIFY_SPEED_LIMIT);
    assert_eq!(payload, 0x5000u32.to_be_bytes());
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_during_a_slow_download_get_answers_after_it() {
    let dir = TempDir::new("transfer-waiting");
    let addr = start(&dir.0, ServerConfig::default(), 1).await;
    std::fs::write(dir.base().join("slow.bin"), data(0x1000 + 100)).unwrap();
    let member = login(addr, "member").await;

    let mut conn = attach(addr, &member).await;
    let request = DownloadFile {
        path: path(&["slow.bin"]),
        ..DownloadFile::default()
    };
    let txid = conn
        .send(MessageType::DOWNLOAD_FILE, &request.encode().unwrap())
        .await
        .unwrap();
    let (header, _) = conn.recv().await.unwrap();
    assert_eq!(
        (header.kind, header.txid),
        (MessageType::DOWNLOAD_FILE_REPLY, txid)
    );
    let list = path(&[]).encode().unwrap();
    let mut lists = Vec::new();
    for _ in 0..0x30 {
        lists.push(conn.send(MessageType::GET_FILE_LIST, &list).await.unwrap());
    }
    let mut sink = Cursor::new(Vec::new());
    let data = timeout(Duration::from_secs(20), conn.recv_data(&mut sink))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((data.txid, data.len), (txid, 0x1000 + 100));
    conn.recv_data(&mut tokio::io::sink()).await.unwrap();
    for list in lists {
        let (header, _) = timeout(Duration::from_secs(5), conn.recv())
            .await
            .unwrap()
            .unwrap();
        assert_eq!((header.kind, header.txid), (MessageType::FILE_LIST, list));
    }
}

/// The 143 Connection Monitor Info record of the transfer connection of `user_id`, once `ready` holds for it.
async fn monitored(
    admin: &mut Client,
    user_id: UserId,
    ready: impl Fn(&MonitoredConnection) -> bool,
) -> MonitoredConnection {
    let began = Instant::now();
    loop {
        let payload = admin
            .request(MessageType::GET_CONNECTION_MONITOR_INFO, &[])
            .await
            .unwrap();
        let list = MonitoredConnection::decode_list(&payload).unwrap();
        let at = list
            .iter()
            .position(|c| c.user_id == user_id && c.transfer_id == 0)
            .unwrap();
        let transfers: Vec<_> = list[at + 1..]
            .iter()
            .take_while(|c| c.transfer_id != 0)
            .collect();
        assert!(transfers.len() <= 1, "{list:?}");
        assert!(list
            .iter()
            .all(|c| c.transfer_id == 0 || c.user_id == user_id));
        // The transfer connection joins its parent just after its handshake.
        let record = transfers.first().map(|&r| r.clone());
        if let Some(record) = record.filter(&ready) {
            assert_eq!(record.user_id, user_id);
            assert_eq!(record.last_active, 0);
            assert_eq!(record.nick, list[at].nick);
            assert_eq!(record.login, list[at].login);
            assert_eq!(record.class_name, list[at].class_name);
            assert_eq!(record.class_index, list[at].class_index);
            assert_ne!(record.address, list[at].address);
            assert!(record.address.starts_with(b"127.0.0.1:"));
            return record;
        }
        assert!(began.elapsed() < Duration::from_secs(10), "{list:?}");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

/// The transfer records of 153 User Info about `user_id`.
async fn user_transfers(admin: &mut Client, user_id: UserId) -> Vec<UserTransfer> {
    let info = admin.user_info(user_id).await.unwrap();
    assert_eq!(info.encode().unwrap().len() % 4, 0);
    info.transfers
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_download_at_the_same_limit_gets_no_419() {
    let dir = TempDir::new("transfer-limit-kept");
    let addr = start(&dir.0, ServerConfig::default(), 1).await;
    let len = 0x100;
    std::fs::write(dir.base().join("small.bin"), data(len)).unwrap();
    let mut admin = login(addr, "admin").await;
    admin
        .send_checked(MessageType::OPEN_CONNECTION_MONITOR, &[])
        .await
        .unwrap();
    let mut member = login(addr, "member").await;
    let id = member.info.user_id;
    let mut conn = attach(addr, &member).await;
    let request = DownloadFile {
        path: path(&["small.bin"]),
        ..DownloadFile::default()
    }
    .encode()
    .unwrap();

    for round in 0..2 {
        conn.send(MessageType::DOWNLOAD_FILE, &request)
            .await
            .unwrap();
        let (header, _) = conn.recv().await.unwrap();
        assert_eq!(header.kind, MessageType::DOWNLOAD_FILE_REPLY);
        conn.recv_data(&mut tokio::io::sink()).await.unwrap();
        conn.recv_data(&mut tokio::io::sink()).await.unwrap();
        let notice = timeout(Duration::from_millis(500), member.next_event()).await;
        if round == 0 {
            let (header, payload) = notice.unwrap().unwrap();
            assert_eq!(header.kind, MessageType::NOTIFY_SPEED_LIMIT);
            assert_eq!(payload, 0x400u32.to_be_bytes());
        } else {
            assert!(notice.is_err(), "the limit did not change, so no 419");
        }
        let ended = monitored(&mut admin, id, |r| r.request_type == MessageType(0)).await;
        assert_eq!(ended.speed_limit, 0x400, "round {round}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_download_shows_in_143_and_153() {
    let dir = TempDir::new("transfer-monitor-download");
    let addr = start(&dir.0, ServerConfig::default(), 1).await;
    let len = 0x1000 + 100;
    std::fs::write(dir.base().join("slow.bin"), data(len)).unwrap();
    let mut admin = login(addr, "admin").await;
    admin
        .send_checked(MessageType::OPEN_CONNECTION_MONITOR, &[])
        .await
        .unwrap();
    let mut member = login(addr, "member").await;
    let id = member.info.user_id;

    let mut conn = attach(addr, &member).await;
    let idle = monitored(&mut admin, id, |_| true).await;
    assert_eq!(
        (idle.request_type, idle.bytes_total, idle.path.0.len()),
        (MessageType(0), 0, 0)
    );
    assert_eq!(user_transfers(&mut admin, id).await.len(), 1);

    let request = DownloadFile {
        path: path(&["slow.bin"]),
        ..DownloadFile::default()
    };
    let txid = conn
        .send(MessageType::DOWNLOAD_FILE, &request.encode().unwrap())
        .await
        .unwrap();
    let (header, _) = conn.recv().await.unwrap();
    assert_eq!(header.kind, MessageType::DOWNLOAD_FILE_REPLY);
    let (header, _) = timeout(Duration::from_secs(5), member.next_event())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(header.kind, MessageType::NOTIFY_SPEED_LIMIT);

    let running = monitored(&mut admin, id, |r| r.request_type != MessageType(0)).await;
    assert_eq!(running.transfer_id, idle.transfer_id);
    assert_eq!(running.login_time, idle.login_time);
    assert_eq!(running.request_type, MessageType::DOWNLOAD_FILE);
    assert_eq!(running.path, path(&["slow.bin"]));
    assert_eq!(running.bytes_total, len as u64);
    assert!(running.bytes_done < len as u64);
    assert_eq!(running.speed_limit, 0x400);
    let transfers = user_transfers(&mut admin, id).await;
    assert_eq!(transfers.len(), 1);
    assert_eq!(transfers[0].flags, 0);
    assert_eq!(transfers[0].path, path(&["slow.bin"]));
    assert_eq!(transfers[0].bytes_total, len as u64);

    let data = timeout(
        Duration::from_secs(20),
        conn.recv_data(&mut tokio::io::sink()),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(data.txid, txid);
    conn.recv_data(&mut tokio::io::sink()).await.unwrap();

    // The counts and the speed limit stay after the download ends.
    let ended = monitored(&mut admin, id, |r| r.request_type == MessageType(0)).await;
    assert_eq!(
        (ended.bytes_done, ended.bytes_total),
        (len as u64, len as u64)
    );
    assert!(ended.path.0.is_empty());
    assert_eq!(ended.speed_limit, 0x400);
    assert!(ended.rate > 0 && ended.rate <= len as u32 / 3, "{ended:?}");
    assert_eq!(ended.seconds_left, 0);
    let transfers = user_transfers(&mut admin, id).await;
    assert_eq!(transfers.len(), 1);
    assert_eq!(
        (
            transfers[0].flags,
            transfers[0].bytes_done,
            transfers[0].rate
        ),
        (0, len as u64, ended.rate)
    );
    assert!(transfers[0].path.0.is_empty());

    drop(conn);
    let began = Instant::now();
    while !user_transfers(&mut admin, id).await.is_empty() {
        assert!(began.elapsed() < Duration::from_secs(10));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_upload_shows_in_143_and_153() {
    let dir = TempDir::new("transfer-monitor-upload");
    let addr = start(&dir.0, ServerConfig::default(), 0).await;
    let uploads = dir.base().join("Uploads [UL]");
    let file = data(0x2000);
    std::fs::write(uploads.join("res.bin.prt"), &file[..5000]).unwrap();
    let mut admin = login(addr, "admin").await;
    admin
        .send_checked(MessageType::OPEN_CONNECTION_MONITOR, &[])
        .await
        .unwrap();
    let member = login(addr, "member").await;
    let id = member.info.user_id;

    let mut conn = attach(addr, &member).await;
    let upload = UploadFile {
        data_size: file.len() as u64,
        strings: FileStrings {
            name: b"res.bin".to_vec(),
            ..FileStrings::default()
        },
        folder: path(&["Uploads [UL]"]),
        ..UploadFile::default()
    };
    conn.send(MessageType::UPLOAD_FILE, &upload.encode().unwrap())
        .await
        .unwrap();
    let (header, _) = conn.recv().await.unwrap();
    assert_eq!(header.kind, MessageType::UPLOAD_FILE_REPLY);

    let running = monitored(&mut admin, id, |r| r.request_type != MessageType(0)).await;
    assert_eq!(running.request_type, MessageType::UPLOAD_FILE);
    assert_eq!(running.path, path(&["Uploads [UL]", "res.bin"]));
    assert_eq!((running.bytes_done, running.bytes_total), (0x1000, 0x2000));
    assert_eq!(running.speed_limit, 0);
    let transfers = user_transfers(&mut admin, id).await;
    assert_eq!(transfers.len(), 1);
    assert_eq!(transfers[0].flags, UserTransfer::UPLOAD);
    assert_eq!(transfers[0].path, path(&["Uploads [UL]", "res.bin"]));
    assert_eq!(
        (transfers[0].bytes_done, transfers[0].bytes_total),
        (0x1000, 0x2000)
    );

    conn.send_data(MessageType::UPLOAD_FILE_DATA, 0x1000, &mut &file[0x1000..])
        .await
        .unwrap();
    conn.send_data(MessageType::UPLOAD_FILE_DATA, 0, &mut tokio::io::empty())
        .await
        .unwrap();
    let (header, _) = conn.recv().await.unwrap();
    assert_eq!(header.kind, MessageType::UPLOAD_FILE_COMPLETE);
    assert!(std::fs::read(uploads.join("res.bin")).unwrap() == file);

    let ended = monitored(&mut admin, id, |r| r.request_type == MessageType(0)).await;
    assert_eq!((ended.bytes_done, ended.bytes_total), (0x2000, 0x2000));
    assert!(ended.path.0.is_empty());
    let transfers = user_transfers(&mut admin, id).await;
    assert_eq!(transfers.len(), 1);
    assert_eq!((transfers[0].flags, transfers[0].bytes_done), (0, 0x2000));
}
