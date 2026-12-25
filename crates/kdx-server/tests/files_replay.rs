//! Replays the file and folder access requests of `captures/linux-files.pcapng`,
//! and checks that the server answers each one as Server 1.620 did.

#[path = "../../kdx-proto/tests/common/mod.rs"]
mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use kdx_client::{Connection, Login};
use kdx_proto::msg::admin::{FolderAccess, FolderAccessItem};
use kdx_proto::msg::file::{FileInfo, FileListEntry};
use kdx_proto::session::{Header, MessageType, SessionCipher};
use kdx_proto::{AccountKey, Story};
use kdx_server::files::FileStore;
use kdx_server::folder_access::InMemoryFolderAccessProvider;
use kdx_server::{defaults, Providers, Server, ServerConfig};
use tokio::net::TcpListener;
use tokio::time::timeout;

/// The file and folder access types, whose answers the replay compares.
const REPLAYED: [std::ops::RangeInclusive<u32>; 2] = [400..=423, 1100..=1107];

/// The request after which the capture's other connection uploads `upload.txt`.
const AFTER_UPLOAD: u32 = 0x0692_0cd6;

type Message = (Header, Vec<u8>);

/// A folder of its own under the system's temporary folder, deleted on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("kdx-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Clears what differs between the lab and this test: times, the sizes of
/// folders and of aliases whose original is missing, and padding.
fn normalize(kind: MessageType, payload: &[u8]) -> String {
    let unstable_size = |attributes: u32| attributes & 0x22 != 0;
    let fields = match kind {
        MessageType::FILE_LIST => {
            let mut list = FileListEntry::decode_list(payload).unwrap();
            for entry in &mut list {
                entry.created = 0;
                entry.modified = 0;
                entry.padding.clear();
                if unstable_size(entry.attributes) {
                    entry.size = 0;
                }
            }
            list.sort_by(|a, b| a.name.cmp(&b.name));
            format!("{list:?}")
        }
        MessageType::FILE_FOLDER_INFO => {
            let mut info = FileInfo::decode(payload).unwrap();
            info.created = 0;
            info.modified = 0;
            if unstable_size(info.attributes) {
                info.size = 0;
            }
            format!("{info:?}")
        }
        MessageType::FOLDER_ACCESS_LIST => {
            let mut list = FolderAccessItem::decode_list(payload).unwrap();
            list.iter_mut().for_each(|i| i.padding.clear());
            format!("{list:?}")
        }
        MessageType::FOLDER_ACCESS_INFO => {
            let mut item = FolderAccess::decode(payload).unwrap();
            item.padding.clear();
            format!("{item:?}")
        }
        _ => format!("{payload:02x?}"),
    };
    format!("{kind} {fields}")
}

/// The folder access items, with the descriptions that Server 1.620 sent.
fn folder_access(answers: &[Message]) -> Vec<FolderAccess> {
    let (_, list) = answers
        .iter()
        .find(|(h, _)| h.kind == MessageType::FOLDER_ACCESS_LIST)
        .unwrap();
    let sent = FolderAccessItem::decode_list(list).unwrap();
    let mut items = defaults::folder_access();
    for item in &mut items {
        let original = sent.iter().find(|i| i.name == item.name).unwrap();
        item.description.clone_from(&original.description);
    }
    items
}

/// The files that the capture starts with: `cli-big.bin` in the base folder.
fn files(dir: &Path) -> FileStore {
    let store = FileStore::open(dir.join("Bases"), dir.join("Trash")).unwrap();
    let big = std::fs::File::create(dir.join("Bases/Default/cli-big.bin")).unwrap();
    big.set_len(600_000).unwrap();
    store
}

#[tokio::test(flavor = "multi_thread")]
async fn linux_files() {
    let cipher = SessionCipher::new(&AccountKey::from_password(common::PASSWORD));
    let requests = common::messages(
        include_bytes!("../../kdx-proto/tests/fixtures/linux-files-59246.c2s.bin"),
        &cipher,
    );
    let answers = common::messages(
        include_bytes!("../../kdx-proto/tests/fixtures/linux-files-59246.s2c.bin"),
        &cipher,
    );
    let dir = TempDir::new("files-replay");
    let providers = Providers {
        folder_access: Arc::new(InMemoryFolderAccessProvider::new(folder_access(&answers))),
        files: Some(Arc::new(files(&dir.0))),
        ..Providers::kdx(common::PASSWORD)
    };

    let table = kdx_test_tables::table(Story::Kdx);
    let server = Server::new(ServerConfig::default(), providers, table.clone()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { server.run_on(listener).await });
    let login = Login {
        name: b"admin".to_vec(),
        password: common::PASSWORD.to_vec(),
    };
    let mut conn = Connection::connect(addr, &login, &table).await.unwrap();

    let mut compared = 0;
    for (request, payload) in &requests {
        let replayed = REPLAYED.iter().any(|r| r.contains(&request.kind.0));
        if request.kind != MessageType::SET_IDENTITY && !replayed {
            continue;
        }
        if request.txid == AFTER_UPLOAD {
            let upload = dir
                .0
                .join("Bases/Default/Uploads [UL]/lab-folder/upload.txt");
            std::fs::write(upload, b"upload").unwrap();
        }
        let txid = conn.send(request.kind, payload).await.unwrap();
        let expected = answers
            .iter()
            .find(|(h, _)| h.txid == request.txid && h.is_reply());
        let Some((expected_header, expected)) = expected.filter(|_| replayed) else {
            continue;
        };
        let (header, got) = timeout(Duration::from_secs(5), async {
            loop {
                let (header, got) = conn.recv().await.unwrap();
                if header.txid == txid && header.is_reply() {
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
    assert_eq!(compared, 46);
    let trash = std::fs::read_dir(dir.0.join("Trash")).unwrap();
    assert_eq!(trash.count(), 0, "421 Empty Trash empties the trash");
}
