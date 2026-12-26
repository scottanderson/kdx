//! Providers that keep their records in files.
//!
//! Each file starts with `KDXD` and a u32 format version, then holds
//! records, each a tag byte, a u32 length, and the bytes. Most records are
//! the wire encoding of a `kdx-proto` struct. A change writes the whole file
//! again, to a temporary file that then replaces the old one. Only the owner
//! may read the files, since the accounts file holds password keys.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use kdx_proto::msg::admin::{Account, AccountClass, FolderAccess};
use kdx_proto::msg::chat::ChatRecord;
use kdx_proto::msg::news::{NewsMessage, NewsgroupId};
use kdx_proto::msg::server_info::ServerSettings;
use kdx_proto::msg::{DecodeError, EncodeError};
use kdx_server::account::{AccountProvider, InMemoryAccountProvider};
use kdx_server::chat::ChatProvider;
use kdx_server::error::StoreError;
use kdx_server::folder_access::FolderAccessProvider;
use kdx_server::news::{NewsProvider, Newsgroup};
use kdx_server::settings::SettingsProvider;
use kdx_server::ServerConfig;
use tokio::sync::{Mutex as AsyncMutex, OwnedMutexGuard};

use crate::Error;

/// The accounts file in the data folder.
pub(crate) const ACCOUNTS: &str = "accounts.kdxd";
/// The chats file.
pub(crate) const CHATS: &str = "chats.kdxd";
/// The news file.
pub(crate) const NEWS: &str = "news.kdxd";
/// The folder access file.
pub(crate) const FOLDER_ACCESS: &str = "folder-access.kdxd";
/// The settings file, which also holds the bans.
pub(crate) const SETTINGS: &str = "settings.kdxd";
/// The folder of base folders.
pub(crate) const FILES: &str = "files";
/// The trash folder.
pub(crate) const TRASH: &str = "trash";

/// A record: its tag and its bytes.
type Record = (u8, Vec<u8>);

const MAGIC: &[u8; 4] = b"KDXD";
pub(crate) const VERSION: u32 = 1;

/// Reads the records of `path`, or `None` if it does not exist.
fn read_records(path: &Path) -> Result<Option<Vec<Record>>, Error> {
    let data = match std::fs::read(path) {
        Ok(data) => data,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(Error::io(path)(err)),
    };
    let truncated = || Error::Truncated(path.to_path_buf());
    let Some(rest) = data.strip_prefix(MAGIC.as_slice()) else {
        return Err(Error::NotKdxdFile(path.to_path_buf()));
    };
    let (version, mut rest) = take_u32(rest).ok_or_else(truncated)?;
    if version != VERSION {
        return Err(Error::Version {
            path: path.to_path_buf(),
            found: version,
        });
    }
    let mut records = Vec::new();
    while let Some((&tag, after)) = rest.split_first() {
        let (len, after) = take_u32(after).ok_or_else(truncated)?;
        let len = usize::try_from(len).map_err(|_| truncated())?;
        if after.len() < len {
            return Err(truncated());
        }
        records.push((tag, after[..len].to_vec()));
        rest = &after[len..];
    }
    Ok(Some(records))
}

/// Writes `records` to `path` through a temporary file, which is on disk before it replaces `path`.
///
/// A temporary file left by an earlier run is removed first, so the new one
/// is made with owner-only access.
fn write_records(path: &Path, records: &[Record]) -> std::io::Result<()> {
    let mut data = MAGIC.to_vec();
    data.extend_from_slice(&VERSION.to_be_bytes());
    for (tag, bytes) in records {
        data.push(*tag);
        let len = u32::try_from(bytes.len()).map_err(std::io::Error::other)?;
        data.extend_from_slice(&len.to_be_bytes());
        data.extend_from_slice(bytes);
    }
    let temp = temp_path(path);
    match std::fs::remove_file(&temp) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => return Err(err),
        _ => {}
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    owner_only(&mut options);
    let mut file = options.open(&temp)?;
    file.write_all(&data)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&temp, path)?;
    // The new file is in place even if this fails, so that is no reason to fail.
    let _ = sync_folder_of(path);
    Ok(())
}

/// Puts the names in the folder of `path` on disk, so that a rename there survives a power loss.
#[cfg(unix)]
fn sync_folder_of(path: &Path) -> std::io::Result<()> {
    path.parent()
        .map_or(Ok(()), |dir| std::fs::File::open(dir)?.sync_all())
}

/// Windows can't open a folder as a file to sync it.
#[cfg(not(unix))]
const fn sync_folder_of(_: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn owner_only(options: &mut std::fs::OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o600);
}

#[cfg(not(unix))]
const fn owner_only(_: &mut std::fs::OpenOptions) {}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".new");
    path.with_file_name(name)
}

fn take_u32(buf: &[u8]) -> Option<(u32, &[u8])> {
    let (head, rest) = buf.split_first_chunk::<4>()?;
    Some((u32::from_be_bytes(*head), rest))
}

/// Writes `records` to `path` on a thread that may block, and then runs `then` there.
///
/// The thread keeps `writing` until it ends, even if the caller stops waiting.
async fn save(
    path: &Path,
    writing: OwnedMutexGuard<()>,
    records: Result<Vec<Record>, EncodeError>,
    then: impl FnOnce() + Send + 'static,
) -> Result<(), StoreError> {
    let records = records.map_err(StoreError::failed)?;
    let owned = path.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let _writing = writing;
        write_records(&owned, &records)?;
        then();
        Ok(())
    })
    .await
    .unwrap_or_else(|err| Err(std::io::Error::other(err)))
    .map_err(|err| StoreError::failed(Error::io(path)(err)))
}

/// Accounts and classes in a file: tag `C` for a class as in 503 Account
/// Class Info, and `A` for an account with its key.
///
/// Unlike the other providers, it has no `open` that makes the file: new
/// accounts need a password for the `admin` account, so the caller gets
/// `None` from [`load`](Self::load) and then calls [`create`](Self::create).
#[derive(Debug)]
pub struct FileAccounts {
    path: PathBuf,
    /// The accounts and classes as last written, replaced as a whole after each write.
    memory: Arc<Mutex<Arc<InMemoryAccountProvider>>>,
    /// Held from copying the accounts to writing them, so one change does not lose another.
    writing: Arc<AsyncMutex<()>>,
}

impl FileAccounts {
    /// Loads `path`, or `None` if it does not exist.
    pub fn load(path: &Path) -> Result<Option<Self>, Error> {
        let Some(records) = read_records(path)? else {
            return Ok(None);
        };
        let (mut accounts, mut classes) = (Vec::new(), Vec::new());
        for (tag, bytes) in records {
            match tag {
                b'A' => accounts.push(Account::decode_create(&bytes).map_err(Error::decode(path))?),
                b'C' => {
                    classes.push(AccountClass::decode_info(&bytes).map_err(Error::decode(path))?)
                }
                _ => {
                    return Err(Error::BadRecord {
                        path: path.to_path_buf(),
                        tag,
                    })
                }
            }
        }
        if accounts.is_empty() && classes.is_empty() {
            return Err(Error::Truncated(path.to_path_buf()));
        }
        Ok(Some(Self::new(path, accounts, classes)))
    }

    /// Makes `path` with `accounts` and `classes`, and replaces any file there.
    pub fn create(
        path: &Path,
        accounts: Vec<Account>,
        classes: Vec<AccountClass>,
    ) -> Result<Self, Error> {
        let records = account_records(&accounts, &classes).map_err(Error::encode(path))?;
        write_records(path, &records).map_err(Error::io(path))?;
        Ok(Self::new(path, accounts, classes))
    }

    fn new(path: &Path, accounts: Vec<Account>, classes: Vec<AccountClass>) -> Self {
        Self {
            path: path.to_path_buf(),
            memory: Arc::new(Mutex::new(Arc::new(InMemoryAccountProvider::new(
                accounts, classes,
            )))),
            writing: Arc::default(),
        }
    }

    fn current(&self) -> Arc<InMemoryAccountProvider> {
        Arc::clone(&self.memory.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// Waits for earlier changes, then copies the accounts and classes for the next one.
    async fn next(&self) -> Result<(OwnedMutexGuard<()>, InMemoryAccountProvider), StoreError> {
        let writing = Arc::clone(&self.writing).lock_owned().await;
        let current = self.current();
        let next =
            InMemoryAccountProvider::new(current.accounts().await?, current.classes().await?);
        Ok((writing, next))
    }

    /// Writes `next`, and then puts it in memory.
    async fn save(
        &self,
        writing: OwnedMutexGuard<()>,
        next: InMemoryAccountProvider,
    ) -> Result<(), StoreError> {
        let records = account_records(&next.accounts().await?, &next.classes().await?);
        let memory = Arc::clone(&self.memory);
        save(&self.path, writing, records, move || {
            *memory.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(next);
        })
        .await
    }
}

fn account_records(
    accounts: &[Account],
    classes: &[AccountClass],
) -> Result<Vec<Record>, EncodeError> {
    let mut records = Vec::new();
    for class in classes {
        records.push((b'C', class.encode_info()?));
    }
    for account in accounts {
        records.push((b'A', account.encode_create()?));
    }
    Ok(records)
}

#[async_trait]
impl AccountProvider for FileAccounts {
    async fn account(&self, login: &[u8]) -> Result<Option<Account>, StoreError> {
        self.current().account(login).await
    }

    async fn accounts(&self) -> Result<Vec<Account>, StoreError> {
        self.current().accounts().await
    }

    async fn create(&self, account: Account) -> Result<(), StoreError> {
        let (writing, next) = self.next().await?;
        next.create(account).await?;
        self.save(writing, next).await
    }

    async fn update(&self, login: &[u8], account: Account) -> Result<(), StoreError> {
        let (writing, next) = self.next().await?;
        next.update(login, account).await?;
        self.save(writing, next).await
    }

    async fn delete(&self, login: &[u8]) -> Result<Account, StoreError> {
        let (writing, next) = self.next().await?;
        let account = next.delete(login).await?;
        self.save(writing, next).await?;
        Ok(account)
    }

    async fn classes(&self) -> Result<Vec<AccountClass>, StoreError> {
        self.current().classes().await
    }

    async fn set_class(&self, class: AccountClass) -> Result<(), StoreError> {
        let (writing, next) = self.next().await?;
        next.set_class(class).await?;
        self.save(writing, next).await
    }
}

/// A list of records kept in memory and written to a file after each change.
#[derive(Debug)]
struct Kept<T> {
    path: PathBuf,
    list: Arc<Mutex<Vec<T>>>,
    /// Held while writing, so the file gets the lists in the order of their saves.
    writing: Arc<AsyncMutex<()>>,
}

impl<T: Clone + Send + 'static> Kept<T> {
    /// Loads `path` with `decode`, or makes it with the list from `new`.
    fn open(
        path: &Path,
        decode: impl Fn(&Path, Vec<Record>) -> Result<Vec<T>, Error>,
        encode: impl Fn(&[T]) -> Result<Vec<Record>, EncodeError>,
        new: impl FnOnce() -> Vec<T>,
    ) -> Result<Self, Error> {
        let list = match read_records(path)? {
            Some(records) => decode(path, records)?,
            None => {
                let list = new();
                let records = encode(&list).map_err(Error::encode(path))?;
                write_records(path, &records).map_err(Error::io(path))?;
                list
            }
        };
        Ok(Self {
            path: path.to_path_buf(),
            list: Arc::new(Mutex::new(list)),
            writing: Arc::default(),
        })
    }

    fn list(&self) -> Vec<T> {
        self.list.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    async fn save(
        &self,
        list: Vec<T>,
        records: Result<Vec<Record>, EncodeError>,
    ) -> Result<(), StoreError> {
        let writing = Arc::clone(&self.writing).lock_owned().await;
        let kept = Arc::clone(&self.list);
        save(&self.path, writing, records, move || {
            *kept.lock().unwrap_or_else(|e| e.into_inner()) = list;
        })
        .await
    }
}

/// Records of one tag, each decoded with `decode`.
fn each<T>(
    path: &Path,
    records: Vec<Record>,
    tag: u8,
    decode: impl Fn(&[u8]) -> Result<T, DecodeError>,
) -> Result<Vec<T>, Error> {
    records
        .into_iter()
        .map(|(t, bytes)| {
            if t != tag {
                return Err(Error::BadRecord {
                    path: path.to_path_buf(),
                    tag: t,
                });
            }
            decode(&bytes).map_err(Error::decode(path))
        })
        .collect()
}

/// Chats in a file: tag `C` for a chat record as in 219 Chat Info.
#[derive(Debug)]
pub struct FileChats(Kept<ChatRecord>);

impl FileChats {
    /// Loads `path`, or makes it with the chats from `new`.
    pub fn open(path: &Path, new: impl FnOnce() -> Vec<ChatRecord>) -> Result<Self, Error> {
        let decode = |path: &Path, records| each(path, records, b'C', ChatRecord::decode);
        Kept::open(path, decode, chat_records, new).map(Self)
    }
}

fn chat_records(chats: &[ChatRecord]) -> Result<Vec<Record>, EncodeError> {
    chats.iter().map(|c| Ok((b'C', c.encode()?))).collect()
}

#[async_trait]
impl ChatProvider for FileChats {
    fn chats(&self) -> Result<Vec<ChatRecord>, StoreError> {
        Ok(self.0.list())
    }

    async fn save(&self, chats: Vec<ChatRecord>) -> Result<(), StoreError> {
        let records = chat_records(&chats);
        self.0.save(chats, records).await
    }
}

/// Folder access items in a file: tag `F` for an item as in 1104 Folder Access Info.
#[derive(Debug)]
pub struct FileFolderAccess(Kept<FolderAccess>);

impl FileFolderAccess {
    /// Loads `path`, or makes it with the items from `new`.
    pub fn open(path: &Path, new: impl FnOnce() -> Vec<FolderAccess>) -> Result<Self, Error> {
        let decode = |path: &Path, records| each(path, records, b'F', decode_folder_access);
        Kept::open(path, decode, folder_access_records, new).map(Self)
    }
}

fn decode_folder_access(bytes: &[u8]) -> Result<FolderAccess, DecodeError> {
    let mut item = FolderAccess::decode(bytes)?;
    item.padding.clear();
    Ok(item)
}

fn folder_access_records(items: &[FolderAccess]) -> Result<Vec<Record>, EncodeError> {
    items.iter().map(|i| Ok((b'F', i.encode()?))).collect()
}

#[async_trait]
impl FolderAccessProvider for FileFolderAccess {
    fn items(&self) -> Result<Vec<FolderAccess>, StoreError> {
        Ok(self.0.list())
    }

    async fn save(&self, items: Vec<FolderAccess>) -> Result<(), StoreError> {
        let records = folder_access_records(&items);
        self.0.save(items, records).await
    }
}

/// News in a file: for each group, tag `G` for the group, then `M` for each
/// message as in 610 News Message.
///
/// A group record holds the group ID (u32), the time of the last post (u64),
/// the read and post classes (u32 each), bytes 0x20 to 0x23 of its record,
/// the archive size in KiB (u16), the last message ID (u32), and then the
/// name and the description, each after a u8 length.
#[derive(Debug)]
pub struct FileNews(Kept<Newsgroup>);

impl FileNews {
    /// Loads `path`, or makes it with the groups from `new`.
    pub fn open(path: &Path, new: impl FnOnce() -> Vec<Newsgroup>) -> Result<Self, Error> {
        Kept::open(path, decode_news, news_records, new).map(Self)
    }
}

fn decode_news(path: &Path, records: Vec<Record>) -> Result<Vec<Newsgroup>, Error> {
    let mut groups: Vec<Newsgroup> = Vec::new();
    for (tag, bytes) in records {
        match (tag, groups.last_mut()) {
            (b'G', _) => groups.push(decode_group(&bytes).map_err(Error::decode(path))?),
            (b'M', Some(group)) => {
                let (mut message, _) = NewsMessage::decode(&bytes).map_err(Error::decode(path))?;
                message.padding.clear();
                group.messages.push(message);
            }
            _ => {
                return Err(Error::BadRecord {
                    path: path.to_path_buf(),
                    tag,
                })
            }
        }
    }
    Ok(groups)
}

fn news_records(groups: &[Newsgroup]) -> Result<Vec<Record>, EncodeError> {
    let mut records = Vec::new();
    for group in groups {
        records.push((b'G', encode_group(group)?));
        for message in &group.messages {
            records.push((b'M', message.encode()?));
        }
    }
    Ok(records)
}

fn encode_group(group: &Newsgroup) -> Result<Vec<u8>, EncodeError> {
    let mut out = group.group_id.encode().to_vec();
    out.extend_from_slice(&group.time.to_be_bytes());
    out.extend_from_slice(&group.read_classes.to_be_bytes());
    out.extend_from_slice(&group.post_classes.to_be_bytes());
    out.extend_from_slice(&group.ignored_20);
    out.extend_from_slice(&group.size_limit_kib.to_be_bytes());
    out.extend_from_slice(&group.last_message_id.to_be_bytes());
    for (field, text) in [
        ("newsgroup name", &group.name),
        ("newsgroup description", &group.description),
    ] {
        let len = u8::try_from(text.len()).map_err(|_| EncodeError::TooLong(field))?;
        out.push(len);
        out.extend_from_slice(text);
    }
    Ok(out)
}

fn decode_group(bytes: &[u8]) -> Result<Newsgroup, DecodeError> {
    let mut rest = bytes;
    let mut take = |n: usize| -> Result<&[u8], DecodeError> {
        let (head, tail) = rest.split_at_checked(n).ok_or(DecodeError::TooShort {
            need: n,
            have: rest.len(),
        })?;
        rest = tail;
        Ok(head)
    };
    let u32_of = |b: &[u8]| u32::from_be_bytes(b.try_into().expect("4 bytes"));
    let group_id = NewsgroupId(u32_of(take(4)?));
    let time = u64::from_be_bytes(take(8)?.try_into().expect("8 bytes"));
    let read_classes = u32_of(take(4)?);
    let post_classes = u32_of(take(4)?);
    let ignored_20 = take(4)?.try_into().expect("4 bytes");
    let size_limit_kib = u16::from_be_bytes(take(2)?.try_into().expect("2 bytes"));
    let last_message_id = u32_of(take(4)?);
    let len = usize::from(take(1)?[0]);
    let name = take(len)?.to_vec();
    let len = usize::from(take(1)?[0]);
    let description = take(len)?.to_vec();
    Ok(Newsgroup {
        group_id,
        time,
        read_classes,
        post_classes,
        ignored_20,
        size_limit_kib,
        name,
        description,
        messages: Vec::new(),
        last_message_id,
    })
}

#[async_trait]
impl NewsProvider for FileNews {
    fn groups(&self) -> Result<Vec<Newsgroup>, StoreError> {
        Ok(self.0.list())
    }

    async fn save(&self, groups: Vec<Newsgroup>) -> Result<(), StoreError> {
        let records = news_records(&groups);
        self.0.save(groups, records).await
    }
}

/// The settings in a file: tag `S` for the blob of 171 Server Settings Info.
///
/// The blob holds the bans, as rules of its address list. What it does not
/// hold, such as the handshake timeout, stays as the application set it.
#[derive(Debug)]
pub struct FileSettings {
    path: PathBuf,
    /// Held while writing, so two saves do not share the temporary file.
    writing: Arc<AsyncMutex<()>>,
}

impl FileSettings {
    /// Keeps the settings in `path`, which is made when they are first saved.
    ///
    /// It does not read the file; [`load`](SettingsProvider::load) does.
    pub fn new(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            writing: Arc::default(),
        }
    }
}

fn settings_records(config: &ServerConfig) -> Result<Vec<Record>, EncodeError> {
    Ok(vec![(b'S', config.to_settings().encode()?)])
}

#[async_trait]
impl SettingsProvider for FileSettings {
    fn load(&self, mut config: ServerConfig) -> Result<ServerConfig, StoreError> {
        let Some(records) = read_records(&self.path).map_err(StoreError::failed)? else {
            return Ok(config);
        };
        let blobs =
            each(&self.path, records, b'S', ServerSettings::decode).map_err(StoreError::failed)?;
        if blobs.is_empty() {
            return Err(StoreError::failed(Error::Truncated(self.path.clone())));
        }
        for blob in &blobs {
            config.apply(blob);
        }
        Ok(config)
    }

    async fn save(&self, config: &ServerConfig) -> Result<(), StoreError> {
        let records = settings_records(config);
        let writing = Arc::clone(&self.writing).lock_owned().await;
        save(&self.path, writing, records, || {}).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_stale_temporary_file_does_not_widen_access() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CHATS);
        let temp = temp_path(&path);
        std::fs::write(&temp, b"stale and longer than the records").unwrap();
        std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_records(&path, &[(b'C', b"chat".to_vec())]).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        let records = read_records(&path).unwrap().unwrap();
        assert_eq!(records, [(b'C', b"chat".to_vec())]);
        assert!(!temp.exists());
    }
}
