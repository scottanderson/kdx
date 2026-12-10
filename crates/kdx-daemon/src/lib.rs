//! The storage of the `kdx-daemon` server, for the daemon and for other
//! applications that run the same server, such as a GUI.
//!
//! [`open`] returns [`Providers`] that keep the server's records in a data
//! folder and write each change to disk, and the settings kept there.

use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use kdx_proto::AccountKey;
use kdx_server::files::FileStore;
use kdx_server::{defaults, time, KdxPolicy, Providers, ServerConfig};

pub mod store;

use store::{FileAccounts, FileChats, FileFolderAccess, FileNews, FileSettings};

/// The folder of base folders in the data folder.
pub const FILES: &str = "files";
/// The trash folder in the data folder.
pub const TRASH: &str = "trash";

/// Opens the records in `dir`, and makes the folder and new records if there are none.
///
/// New records start as a new KDX Server 1.620 does, with the settings in
/// `config`. They need `admin_password` for the `admin` account; it is an
/// error to leave it out when there are no accounts yet. It returns the
/// settings kept in `dir`, which are `config` on the first run.
pub fn open(
    dir: &Path,
    admin_password: Option<&[u8]>,
    config: ServerConfig,
) -> Result<(Providers, ServerConfig)> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let now = time::now();
    let accounts = match FileAccounts::load(&dir.join(store::ACCOUNTS))? {
        Some(accounts) => accounts,
        None => {
            let password = admin_password
                .context("there are no accounts yet; give a password for the admin account")?;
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
    let files = FileStore::open(dir.join(FILES), dir.join(TRASH))
        .with_context(|| format!("making the files folder in {}", dir.display()))?;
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
