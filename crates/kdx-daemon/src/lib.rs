//! The storage of the `kdx-daemon` server, for the daemon and for other
//! applications that run the same server, such as a GUI.
//!
//! [`open`] returns [`Providers`] that keep the server's records in a data
//! folder and write each change to disk, and the settings kept there.
//!
//! Only one process at a time may use a data folder. Each process keeps the
//! records in memory and writes a whole file after each change, so two
//! processes would lose each other's changes.

use std::path::Path;
use std::sync::Arc;

use kdx_proto::AccountKey;
use kdx_server::files::FileStore;
use kdx_server::{defaults, time, KdxPolicy, Providers, ServerConfig};

mod error;
mod store;

pub use error::Error;
pub use store::{FileAccounts, FileChats, FileFolderAccess, FileNews, FileSettings};

/// Opens the records in `dir`, and makes the folder and new records if there are none.
///
/// New records start as a new KDX Server 1.620 does, with the settings in
/// `config`. They need `admin_password` for the `admin` account; it is an
/// error to leave it out when there are no accounts yet, and it is not used
/// when there are.
///
/// It returns the settings kept in `dir` over `config`, so the fields that the
/// record of 171 Server Settings Info does not hold, such as the handshake
/// timeout, come from `config`. On the first run they are all `config`.
pub fn open(
    dir: &Path,
    admin_password: Option<&[u8]>,
    config: ServerConfig,
) -> Result<(Providers, ServerConfig), Error> {
    std::fs::create_dir_all(dir).map_err(Error::io(dir))?;
    let now = time::now();
    let accounts = match FileAccounts::load(&dir.join(store::ACCOUNTS))? {
        Some(accounts) => accounts,
        None => {
            let password = admin_password.ok_or(Error::AdminPasswordNeeded)?;
            let admin = defaults::admin(&AccountKey::from_password(password), now);
            FileAccounts::create(
                &dir.join(store::ACCOUNTS),
                vec![admin, defaults::guest(now)],
                defaults::classes(now),
            )?
        }
    };
    let chats = FileChats::open(&dir.join(store::CHATS), defaults::chats)?;
    let news = FileNews::open(&dir.join(store::NEWS), || defaults::newsgroups(now))?;
    let folder_access =
        FileFolderAccess::open(&dir.join(store::FOLDER_ACCESS), defaults::folder_access)?;
    let (settings, config) = FileSettings::open(&dir.join(store::SETTINGS), config)?;
    let files =
        FileStore::open(dir.join(store::FILES), dir.join(store::TRASH)).map_err(Error::io(dir))?;
    let providers = Providers {
        accounts: Arc::new(accounts),
        chats: Arc::new(chats),
        news: Arc::new(news),
        folder_access: Arc::new(folder_access),
        files: Some(Arc::new(files)),
        settings: Arc::new(settings),
        policy: Arc::new(KdxPolicy),
    };
    Ok((providers, config))
}
