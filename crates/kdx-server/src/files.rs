//! The files that users browse: base folders, the trash, aliases, and kinds.
//!
//! Each user sees one base folder, and no path leads out of it: path names
//! cannot be empty, `.`, or `..`, or hold `/`, and every folder on a path
//! must resolve, through any links, to a place inside the base folder. An
//! alias is a symbolic link to the absolute path of its original.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::SystemTime;

use kdx_proto::msg::file::FileListEntry;
use kdx_proto::msg::Privilege;
use kdx_proto::ErrorCode;

use crate::error::Refusal;
use crate::state::User;
use crate::time;

/// The base folder of a user with no other.
pub const DEFAULT_BASE: &str = "Default";

/// The folders in a new `Default` base folder.
const NEW_FOLDERS: [&str; 2] = ["Uploads [UL]", "Admin Dropbox [DB]"];

/// The longest name in a listing.
const MAX_NAME: usize = 0xff;

/// What the name of an upload's partial file adds to the name.
const PARTIAL_EXTENSION: &str = ".prt";

/// The most items with one name that the trash holds: the name, then the name with 2 to 30.
const MAX_TRASH_COPIES: u32 = 30;

/// The folders that hold the base folders and the trash.
///
/// A clone holds the same two paths, so it serves the same files.
#[derive(Debug, Clone)]
pub struct FileStore {
    bases: PathBuf,
    trash: PathBuf,
}

impl FileStore {
    /// Files in `bases`, which holds a base folder for each account that
    /// has one and `Default` for the rest, with deleted items in `trash`.
    ///
    /// If `bases` is missing, it is created with `Default`, which holds
    /// `Uploads [UL]` and `Admin Dropbox [DB]`. `trash` is created if it is
    /// missing.
    pub fn open(bases: impl Into<PathBuf>, trash: impl Into<PathBuf>) -> io::Result<Self> {
        let store = Self {
            bases: bases.into(),
            trash: trash.into(),
        };
        if !store.bases.exists() {
            let default = store.bases.join(DEFAULT_BASE);
            for folder in NEW_FOLDERS {
                create_private_dir_all(&default.join(folder))?;
            }
        }
        create_private_dir_all(&store.trash)?;
        Ok(store)
    }

    /// The folder that holds the base folders.
    pub fn bases(&self) -> &Path {
        &self.bases
    }

    /// The folder that holds the deleted items.
    pub fn trash(&self) -> &Path {
        &self.trash
    }

    /// The base folder of `user`, whose class is named `class_name`.
    ///
    /// See All Bases gives the folder of all bases. Has Custom Base Folder
    /// gives the folder named for the login, or else for the class, if it
    /// exists. Everyone else gets `Default`.
    pub(crate) fn base(&self, user: &User, class_name: &[u8]) -> Result<Base, Refusal> {
        let folder = if user.can(Privilege::SeeAllBases) {
            self.bases.clone()
        } else {
            [&user.login[..], class_name]
                .into_iter()
                .filter(|_| user.can(Privilege::HasCustomBaseFolder))
                .filter(|name| valid_name(name))
                .map(|name| self.bases.join(os_name(name)))
                .find(|folder| folder.is_dir())
                .unwrap_or_else(|| self.bases.join(DEFAULT_BASE))
        };
        let root = folder
            .canonicalize()
            .map_err(|_| Refusal(ErrorCode::FOLDER_MISSING))?;
        Ok(Base { root })
    }

    /// Moves `item` to the trash, as its name or its name with a number from 2 to 30.
    pub(crate) fn trash_item(&self, item: &Path) -> Result<(), Refusal> {
        let name = item.file_name().ok_or(Refusal(ErrorCode::ITEM_MISSING))?;
        create_private_dir_all(&self.trash).map_err(refusal)?;
        let _names = changing_names();
        let mut place = self.trash.join(name);
        let mut copy = 2;
        while place.symlink_metadata().is_ok() {
            if copy > MAX_TRASH_COPIES {
                return Err(Refusal(ErrorCode::NAME_EXISTS));
            }
            let mut numbered = name.to_os_string();
            numbered.push(copy.to_string());
            place = self.trash.join(numbered);
            copy += 1;
        }
        fs::rename(item, place).map_err(refusal)
    }

    /// Deletes everything in the trash.
    pub(crate) fn empty_trash(&self) -> Result<(), Refusal> {
        match fs::remove_dir_all(&self.trash) {
            Ok(()) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(refusal(err)),
        }
        create_private_dir_all(&self.trash).map_err(refusal)
    }
}

/// One user's base folder, resolved through any links.
#[derive(Debug, Clone)]
pub(crate) struct Base {
    root: PathBuf,
}

impl Base {
    /// The folder at `path`, which must be inside the base folder.
    pub fn folder(&self, path: &[Vec<u8>]) -> Result<PathBuf, Refusal> {
        let missing = Refusal(ErrorCode::FOLDER_MISSING);
        if !path.iter().all(|n| valid_name(n)) {
            return Err(missing);
        }
        let joined = path
            .iter()
            .fold(self.root.clone(), |p, n| p.join(os_name(n)));
        let folder = joined.canonicalize().map_err(|_| missing)?;
        if !folder.starts_with(&self.root) {
            return Err(missing);
        }
        if !folder.is_dir() {
            return Err(Refusal(ErrorCode::NOT_A_FOLDER));
        }
        Ok(folder)
    }

    /// The item named `name` in `folder`, which must exist; an alias stays an alias.
    pub fn item(&self, folder: &Path, name: &[u8]) -> Result<PathBuf, Refusal> {
        let item = self
            .new_item(folder, name)
            .map_err(|_| Refusal(ErrorCode::ITEM_MISSING))?;
        item.symlink_metadata()
            .map_err(|_| Refusal(ErrorCode::ITEM_MISSING))?;
        Ok(item)
    }

    /// The place for a new item named `name` in `folder`.
    pub fn new_item(&self, folder: &Path, name: &[u8]) -> Result<PathBuf, Refusal> {
        if !valid_name(name) {
            return Err(Refusal(ErrorCode::BAD_NAME));
        }
        Ok(folder.join(os_name(name)))
    }

    /// The item at `path`, or the base folder itself for the root.
    pub fn path_item(&self, path: &[Vec<u8>]) -> Result<PathBuf, Refusal> {
        match path.split_last() {
            None => Ok(self.root.clone()),
            Some((name, parent)) => {
                let folder = self
                    .folder(parent)
                    .map_err(|_| Refusal(ErrorCode::ITEM_MISSING))?;
                self.item(&folder, name)
            }
        }
    }

    /// The items in `folder`, sorted by name.
    pub fn list(&self, folder: &Path) -> Result<Vec<Entry>, Refusal> {
        fs::read_dir(folder)
            .and_then(|items| self.entries(items))
            .map_err(refusal)
    }

    /// The entries of `items`, sorted by name, without those that are gone by now.
    fn entries(
        &self,
        items: impl IntoIterator<Item = io::Result<fs::DirEntry>>,
    ) -> io::Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for item in items {
            let item = item?;
            let mut name = name_bytes(&item.file_name());
            name.truncate(MAX_NAME);
            match self.entry(&item.path(), name) {
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                entry => entries.push(entry?),
            }
        }
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(entries)
    }

    /// What 410 File/Folder Info says about `item`.
    pub fn info(&self, item: &Path) -> Result<Entry, Refusal> {
        let name = item.file_name().map(name_bytes).unwrap_or_default();
        let mut entry = self.entry(item, name).map_err(refusal)?;
        if entry.attributes & (FileListEntry::FOLDER | FileListEntry::ALIAS_FOLDER) != 0 {
            let count = fs::read_dir(self.followed(item))
                .map(|items| items.count())
                .unwrap_or(0);
            entry.item_count = u16::try_from(count).unwrap_or(u16::MAX);
        }
        Ok(entry)
    }

    /// Opens the file `item` to read, or the original of an alias to a file inside the base folder.
    pub fn open_file(&self, item: &Path) -> Result<(fs::File, u64), Refusal> {
        let missing = Refusal(ErrorCode::FILE_MISSING);
        let target = item.canonicalize().map_err(|_| missing)?;
        if !target.starts_with(&self.root) {
            return Err(missing);
        }
        // Before it opens: to open a FIFO waits for a writer.
        if !target.metadata().map_err(refusal)?.is_file() {
            return Err(Refusal(ErrorCode::NOT_A_FILE));
        }
        let file = fs::File::open(&target).map_err(refusal)?;
        let size = file.metadata().map_err(refusal)?.len();
        Ok((file, size))
    }

    /// Opens or creates the partial file `<name>.prt` of an upload to `place`, and gives its size.
    ///
    /// Fails if another upload in `uploads` writes it, or if `place` is taken.
    pub fn open_partial(
        &self,
        place: &Path,
        uploads: &ActiveUploads,
    ) -> Result<(fs::File, ActivePartial, u64), Refusal> {
        let mut name = place
            .file_name()
            .ok_or(Refusal(ErrorCode::BAD_NAME))?
            .to_owned();
        name.push(PARTIAL_EXTENSION);
        if name_bytes(&name).len() > MAX_NAME {
            return Err(Refusal(ErrorCode::BAD_NAME));
        }
        let partial = place.with_file_name(name);
        // An upload that just ended has its file in place by now.
        let active = uploads.claim(&partial)?;
        if place.symlink_metadata().is_ok() {
            return Err(Refusal(ErrorCode::NAME_EXISTS));
        }
        if partial.symlink_metadata().is_ok_and(|m| !m.is_file()) {
            return Err(Refusal(ErrorCode::NAME_EXISTS));
        }
        let mut options = fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        private_file(&mut options);
        let file = options.open(&partial).map_err(refusal)?;
        let size = file.metadata().map_err(refusal)?.len();
        Ok((file, active, size))
    }

    /// What the server says about `item`, which it calls `name`.
    ///
    /// An alias reports its original, unless the original is missing or
    /// outside the base folder.
    fn entry(&self, item: &Path, name: Vec<u8>) -> io::Result<Entry> {
        let own = item.symlink_metadata()?;
        let (attributes, meta) = if own.file_type().is_symlink() {
            match self.original(item) {
                Some(meta) if meta.is_dir() => {
                    (FileListEntry::ALIAS | FileListEntry::ALIAS_FOLDER, meta)
                }
                Some(meta) => (FileListEntry::ALIAS, meta),
                None => (FileListEntry::ALIAS | FileListEntry::UNATTACHED, own),
            }
        } else if own.is_dir() {
            (FileListEntry::FOLDER, own)
        } else if is_device(&own) {
            (FileListEntry::DEVICE, own)
        } else {
            (FileListEntry::FILE, own)
        };
        let (created, modified) = times(&meta);
        let kind = kind(&name, attributes);
        Ok(Entry {
            name,
            size: meta.len(),
            created,
            modified,
            attributes,
            kind,
            item_count: 0,
        })
    }

    /// The metadata of the original of the alias `item`, if it is inside the base folder.
    fn original(&self, item: &Path) -> Option<fs::Metadata> {
        let target = item.canonicalize().ok()?;
        target
            .starts_with(&self.root)
            .then(|| target.metadata().ok())?
    }

    /// `item`, or its original if it is an alias to a place inside the base folder.
    fn followed(&self, item: &Path) -> PathBuf {
        item.canonicalize()
            .ok()
            .filter(|t| t.starts_with(&self.root))
            .unwrap_or_else(|| item.to_path_buf())
    }
}

/// The partial files that uploads write now.
#[derive(Debug, Clone, Default)]
pub(crate) struct ActiveUploads(Arc<Mutex<HashSet<PathBuf>>>);

impl ActiveUploads {
    /// Marks the partial file at `path` as in use, unless it is already.
    fn claim(&self, path: &Path) -> Result<ActivePartial, Refusal> {
        if !self.lock().insert(path.to_path_buf()) {
            return Err(Refusal(ErrorCode::NAME_EXISTS));
        }
        Ok(ActivePartial {
            uploads: self.clone(),
            path: path.to_path_buf(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, HashSet<PathBuf>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// A partial file that no other upload may open until this is dropped.
#[derive(Debug)]
pub(crate) struct ActivePartial {
    uploads: ActiveUploads,
    path: PathBuf,
}

impl ActivePartial {
    /// Renames the complete file to `place`, unless an item is there.
    pub fn finish(self, place: &Path) -> Result<(), Refusal> {
        rename_to(&self.path, place)
    }
}

impl Drop for ActivePartial {
    fn drop(&mut self) {
        self.uploads.lock().remove(&self.path);
    }
}

/// An item in a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub name: Vec<u8>,
    pub size: u64,
    /// The last change to the contents, as a KDX time.
    pub created: u64,
    /// The last change to the item's status, as a KDX time.
    pub modified: u64,
    pub attributes: u32,
    pub kind: Vec<u8>,
    /// For a folder in 410 File/Folder Info, the number of items in it.
    pub item_count: u16,
}

impl Entry {
    /// Whether the entry is a folder, or an alias to one.
    pub const fn is_folder(&self) -> bool {
        self.attributes & (FileListEntry::FOLDER | FileListEntry::ALIAS_FOLDER) != 0
    }
}

/// Holds off every other change of names, from the check that a name is free to its use.
///
/// It cannot hold off other programs.
fn changing_names() -> MutexGuard<'static, ()> {
    static CHANGING_NAMES: Mutex<()> = Mutex::new(());
    CHANGING_NAMES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Creates the folder `folder`, which only the server's user may open.
pub(crate) fn create_folder(folder: &Path) -> Result<(), Refusal> {
    let mut builder = fs::DirBuilder::new();
    private(&mut builder);
    let _names = changing_names();
    builder.create(folder).map_err(refusal)
}

/// Moves `item` into `folder`, unless an item there has its name.
pub(crate) fn move_item(item: &Path, folder: &Path) -> Result<(), Refusal> {
    let name = item.file_name().ok_or(Refusal(ErrorCode::ITEM_MISSING))?;
    rename_to(item, &folder.join(name))
}

/// Renames `item` to `place`, unless an item is there.
pub(crate) fn rename_to(item: &Path, place: &Path) -> Result<(), Refusal> {
    let _names = changing_names();
    if place.symlink_metadata().is_ok() {
        return Err(Refusal(ErrorCode::NAME_EXISTS));
    }
    fs::rename(item, place).map_err(refusal)
}

/// Makes an alias at `place` to `original`.
pub(crate) fn make_alias(original: &Path, place: &Path) -> Result<(), Refusal> {
    let _names = changing_names();
    symlink(original, place).map_err(refusal)
}

/// The name of an alias whose original's name is taken: ` alias` goes before the extension.
pub(crate) fn alias_name(name: &[u8]) -> Vec<u8> {
    const ALIAS: &[u8] = b" alias";
    let Some(ext) = extension(name) else {
        return crate::text::cut(&[name, ALIAS].concat(), MAX_NAME).to_vec();
    };
    let stem = &name[..name.len() - ext.len() - 1];
    let mut out = crate::text::cut(&[stem, ALIAS].concat(), MAX_NAME - ext.len() - 1).to_vec();
    out.push(b'.');
    out.extend_from_slice(ext);
    out
}

/// The text after the last `.` within the last 9 bytes of `name`, if there is some.
pub(crate) fn extension(name: &[u8]) -> Option<&[u8]> {
    let start = name.len().saturating_sub(9);
    let dot = name[start..].iter().rposition(|&b| b == b'.')? + start;
    Some(&name[dot + 1..]).filter(|ext| !ext.is_empty())
}

/// The kind of an item named `name` with `attributes`, from what it is or its extension.
pub(crate) fn kind(name: &[u8], attributes: u32) -> Vec<u8> {
    if attributes & FileListEntry::UNATTACHED != 0 {
        return b"alias/unattached".to_vec();
    }
    if attributes & FileListEntry::ALIAS_FOLDER != 0 {
        return b"alias/folder".to_vec();
    }
    if attributes & FileListEntry::FOLDER != 0 {
        return b"folder".to_vec();
    }
    let Some(ext) = short_extension(name) else {
        return b"data".to_vec();
    };
    match KINDS.iter().find(|k| k.0 == &ext) {
        Some(&(_, kind)) => kind.to_vec(),
        None => [&b"exttype/"[..], &ext].concat(),
    }
}

/// The name that an upload sent as `name` with kind `kind` gets.
///
/// `/` and NUL become `-`, and so do the names `.` and `..`. A `.lnk`
/// extension goes, and a name with no extension gets the one of its kind.
pub(crate) fn upload_name(name: &[u8], kind: &[u8]) -> Vec<u8> {
    let mut name = name[..name.len().min(MAX_NAME)].to_vec();
    if name == b"." || name == b".." {
        name = b"-".to_vec();
    }
    for byte in &mut name {
        if *byte == b'/' || *byte == 0 {
            *byte = b'-';
        }
    }
    if extension(&name).is_some_and(|ext| ext.eq_ignore_ascii_case(b"lnk")) {
        name.truncate(name.len() - 4);
    }
    if extension(&name).is_some() {
        return name;
    }
    let Some(ext) = kind_extension(kind) else {
        return name;
    };
    if name.last() == Some(&b'.') {
        name.pop();
    }
    name.truncate(MAX_NAME - 1 - ext.len());
    name.push(b'.');
    name.extend_from_slice(ext);
    name
}

/// The extension that fits `kind`, if the server knows one.
fn kind_extension(kind: &[u8]) -> Option<&[u8]> {
    if kind.len() > 10 && kind.starts_with(b"exttype/") {
        return Some(&kind[8..11]);
    }
    KIND_EXTENSIONS.iter().find(|k| k.0 == kind).map(|k| k.1)
}

/// The 1 to 3 bytes after a `.` among the last 4 bytes of `name`, in lower case and padded with spaces.
fn short_extension(name: &[u8]) -> Option<[u8; 3]> {
    let back = |n: usize| {
        name.len()
            .checked_sub(n)
            .map_or(b' ', |i| name[i].to_ascii_lowercase())
    };
    let [last, second, third, fourth] = [1, 2, 3, 4].map(back);
    if second == b'.' {
        Some([last, b' ', b' '])
    } else if third == b'.' {
        Some([second, last, b' '])
    } else if fourth == b'.' {
        Some([third, second, last])
    } else {
        None
    }
}

/// The kinds of the extensions that the server knows.
const KINDS: &[(&[u8; 3], &[u8])] = &[
    (b"aif", b"audio/aiff"),
    (b"avi", b"video/avi"),
    (b"bmp", b"image/bmp"),
    (b"c  ", b"text/source"),
    (b"cpp", b"text/source"),
    (b"dat", b"data"),
    (b"dll", b"executable/library"),
    (b"doc", b"app/msword"),
    (b"exe", b"executable/program"),
    (b"fnt", b"font/standard"),
    (b"gif", b"image/gif"),
    (b"gz ", b"archive/gzip"),
    (b"h  ", b"text/source"),
    (b"hap", b"system/appearance"),
    (b"hpp", b"text/source"),
    (b"htm", b"text/html"),
    (b"jpg", b"image/jpeg"),
    (b"lnk", b"alias"),
    (b"m4a", b"audio/mpeg4"),
    (b"mov", b"video/quicktime"),
    (b"mp3", b"audio/mpeg"),
    (b"mp4", b"video/mpeg4"),
    (b"mpg", b"video/mpeg"),
    (b"pdf", b"app/pdf"),
    (b"png", b"image/png"),
    (b"ppt", b"app/mspowerpoint"),
    (b"prt", b"data/truncated"),
    (b"psd", b"image/photoshop"),
    (b"rar", b"archive/rar"),
    (b"sit", b"archive/stuffit"),
    (b"tar", b"archive/tar"),
    (b"tif", b"image/tiff"),
    (b"ttf", b"font/ttf"),
    (b"txt", b"text/plain"),
    (b"wav", b"audio/wav"),
    (b"xls", b"app/msexcel"),
    (b"zip", b"archive/zip"),
];

/// The extension of each kind that the server knows.
const KIND_EXTENSIONS: &[(&[u8], &[u8])] = &[
    (b"alias", b"lnk"),
    (b"alias/folder", b"lnk"),
    (b"alias/unattached", b"lnk"),
    (b"app/appleworks", b"cwk"),
    (b"app/msexcel", b"xls"),
    (b"app/mspowerpoint", b"ppt"),
    (b"app/msword", b"doc"),
    (b"app/pdf", b"pdf"),
    (b"archive/diskimage", b"dat"),
    (b"archive/gzip", b"gz"),
    (b"archive/rar", b"rar"),
    (b"archive/standard", b"dat"),
    (b"archive/stuffit", b"sit"),
    (b"archive/tar", b"tar"),
    (b"archive/zip", b"zip"),
    (b"audio/aiff", b"aif"),
    (b"audio/midi", b"mid"),
    (b"audio/mpeg", b"mp3"),
    (b"audio/mpeg4", b"m4a"),
    (b"audio/standard", b"snd"),
    (b"audio/wav", b"wav"),
    (b"data", b"dat"),
    (b"data/truncated", b"prt"),
    (b"device", b"dat"),
    (b"executable/library", b"dat"),
    (b"executable/plugin", b"dat"),
    (b"executable/program", b"dat"),
    (b"executable/settings", b"stg"),
    (b"folder", b"dat"),
    (b"folder/dropbox", b"dat"),
    (b"folder/uploads", b"dat"),
    (b"font/standard", b"fnt"),
    (b"font/ttf", b"ttf"),
    (b"image/bmp", b"bmp"),
    (b"image/gif", b"gif"),
    (b"image/icon", b"ikn"),
    (b"image/jpeg", b"jpg"),
    (b"image/macpict", b"pct"),
    (b"image/photoshop", b"psd"),
    (b"image/png", b"png"),
    (b"image/standard", b"dat"),
    (b"image/tiff", b"tif"),
    (b"system/appearance", b"hap"),
    (b"text/html", b"htm"),
    (b"text/plain", b"txt"),
    (b"text/source", b"txt"),
    (b"text/standard", b"dat"),
    (b"url", b"url"),
    (b"video/avi", b"avi"),
    (b"video/mpeg", b"mpg"),
    (b"video/mpeg4", b"mp4"),
    (b"video/quicktime", b"mov"),
    (b"video/standard", b"dat"),
    (b"volume", b"dat"),
];

/// Whether `name` can name an item: 1 to 0xff bytes, not `.` or `..`, with no `/` or NUL.
pub(crate) fn valid_name(name: &[u8]) -> bool {
    (1..=MAX_NAME).contains(&name.len())
        && name != b"."
        && name != b".."
        && !name.iter().any(|&b| b == b'/' || b == 0)
}

/// The 1 Status error for a failed file system call.
pub(crate) fn refusal(err: io::Error) -> Refusal {
    use io::ErrorKind as K;
    Refusal(match err.kind() {
        K::PermissionDenied => ErrorCode::ACCESS_DENIED,
        K::NotFound => ErrorCode::ITEM_MISSING,
        K::AlreadyExists => ErrorCode::NAME_EXISTS,
        K::NotADirectory => ErrorCode::NOT_A_FOLDER,
        K::IsADirectory => ErrorCode::NOT_A_FILE,
        K::InvalidInput => ErrorCode::INVALID_VALUE,
        K::ArgumentListTooLong => ErrorCode::LIMIT,
        K::ReadOnlyFilesystem => ErrorCode::READ_ONLY,
        K::InvalidFilename => ErrorCode::BAD_NAME,
        K::ResourceBusy => ErrorCode::BUSY,
        K::OutOfMemory => ErrorCode::NO_MEMORY,
        _ => ErrorCode::OS_ERROR,
    })
}

/// The contents' and the status's last changes, as KDX times in whole seconds.
fn times(meta: &fs::Metadata) -> (u64, u64) {
    let (contents, status) = change_seconds(meta);
    (whole_seconds(contents), whole_seconds(status))
}

/// `seconds` since 1970 as a KDX time.
fn whole_seconds(seconds: u64) -> u64 {
    time::kdx_time(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
}

#[cfg(unix)]
fn change_seconds(meta: &fs::Metadata) -> (u64, u64) {
    use std::os::unix::fs::MetadataExt;
    let seconds = |s: i64| u64::try_from(s).unwrap_or(0);
    (seconds(meta.mtime()), seconds(meta.ctime()))
}

#[cfg(not(unix))]
fn change_seconds(meta: &fs::Metadata) -> (u64, u64) {
    let seconds = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    (seconds, seconds)
}

#[cfg(unix)]
fn is_device(meta: &fs::Metadata) -> bool {
    use std::os::unix::fs::FileTypeExt;
    let kind = meta.file_type();
    kind.is_block_device() || kind.is_char_device()
}

#[cfg(not(unix))]
const fn is_device(_: &fs::Metadata) -> bool {
    false
}

#[cfg(unix)]
fn os_name(name: &[u8]) -> &std::ffi::OsStr {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::OsStr::from_bytes(name)
}

#[cfg(not(unix))]
fn os_name(name: &[u8]) -> std::ffi::OsString {
    String::from_utf8_lossy(name).into_owned().into()
}

#[cfg(unix)]
fn name_bytes(name: &std::ffi::OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    name.as_bytes().to_vec()
}

#[cfg(not(unix))]
fn name_bytes(name: &std::ffi::OsStr) -> Vec<u8> {
    name.to_string_lossy().into_owned().into_bytes()
}

#[cfg(unix)]
fn symlink(original: &Path, place: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(original, place)
}

#[cfg(windows)]
fn symlink(original: &Path, place: &Path) -> io::Result<()> {
    if original.is_dir() {
        std::os::windows::fs::symlink_dir(original, place)
    } else {
        std::os::windows::fs::symlink_file(original, place)
    }
}

#[cfg(unix)]
fn private(builder: &mut fs::DirBuilder) {
    use std::os::unix::fs::DirBuilderExt;
    builder.mode(0o700);
}

#[cfg(not(unix))]
const fn private(_: &mut fs::DirBuilder) {}

/// Gives a new file to the server's user alone.
#[cfg(unix)]
fn private_file(options: &mut fs::OpenOptions) {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o600);
}

#[cfg(not(unix))]
const fn private_file(_: &mut fs::OpenOptions) {}

fn create_private_dir_all(folder: &Path) -> io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    private(&mut builder);
    builder.create(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn a_listing_leaves_out_an_item_that_is_gone() {
        let root = TempDir::new("files-gone");
        for name in ["a", "b"] {
            fs::write(root.0.join(name), name).unwrap();
        }
        let base = Base {
            root: root.0.clone(),
        };
        let items: Vec<_> = fs::read_dir(&root.0).unwrap().collect();
        fs::remove_file(root.0.join("a")).unwrap();
        let entries = base.entries(items).unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, b"b");
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_is_not_regular_is_refused_before_it_opens() {
        let root = TempDir::new("files-socket");
        let path = root.0.join("socket");
        let _socket = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let base = Base {
            root: root.0.clone(),
        };
        // To open a socket fails with another error.
        let refused = base.open_file(&path).unwrap_err();
        assert_eq!(refused.0, ErrorCode::NOT_A_FILE);
    }

    #[cfg(unix)]
    #[test]
    fn only_the_servers_user_may_open_an_upload() {
        use std::os::unix::fs::PermissionsExt;
        let root = TempDir::new("files-mode");
        let base = Base {
            root: root.0.clone(),
        };
        let place = root.0.join("up");
        let (file, ..) = base
            .open_partial(&place, &ActiveUploads::default())
            .unwrap();
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn of_two_renames_to_one_name_only_one_succeeds() {
        let dir = TempDir::new("files-renames");
        let place = dir.0.join("place");
        let both = std::sync::Barrier::new(2);
        for _ in 0..200 {
            let rename = |name| {
                let item = dir.0.join(name);
                fs::write(&item, name).unwrap();
                both.wait();
                rename_to(&item, &place)
            };
            let (a, b) = std::thread::scope(|s| {
                let a = s.spawn(|| rename("a"));
                (rename("b"), a.join().unwrap())
            });
            assert_ne!(a.is_ok(), b.is_ok());
            fs::remove_file(&place).unwrap();
        }
    }

    #[test]
    fn upload_names_are_cleaned_up_and_get_the_extension_of_their_kind() {
        assert_eq!(upload_name(b"a/b\0c.txt", b""), b"a-b-c.txt");
        assert_eq!(upload_name(b"..", b""), b"-");
        assert_eq!(upload_name(b".", b"text/plain"), b"-.txt");
        assert_eq!(upload_name(b"x.LNK", b""), b"x");
        assert_eq!(upload_name(b"x.lnk", b"data"), b"x.dat");
        assert_eq!(upload_name(b"readme", b"text/plain"), b"readme.txt");
        assert_eq!(upload_name(b"readme.", b"exttype/html"), b"readme.htm");
        assert_eq!(upload_name(b"readme", b"exttype/"), b"readme");
        assert_eq!(upload_name(b"readme.md", b"text/plain"), b"readme.md");
        assert_eq!(upload_name(b"song", b"unknown/kind"), b"song");
        let long = [b'n'; 0xff];
        let named = upload_name(&long, b"data");
        assert_eq!((named.len(), &named[0xfb..]), (0xff, &b".dat"[..]));
    }

    #[test]
    fn kinds_come_from_up_to_3_bytes_of_extension() {
        assert_eq!(kind(b"upload.txt", FileListEntry::FILE), b"text/plain");
        assert_eq!(kind(b"UPLOAD.TXT", FileListEntry::FILE), b"text/plain");
        assert_eq!(kind(b"cli-big.bin", FileListEntry::FILE), b"exttype/bin");
        assert_eq!(kind(b"a.xy", FileListEntry::FILE), b"exttype/xy ");
        assert_eq!(kind(b"x.ab.", FileListEntry::FILE), b"exttype/ab.");
        assert_eq!(kind(b"page.html", FileListEntry::FILE), b"data");
        assert_eq!(kind(b"README", FileListEntry::FILE), b"data");
        assert_eq!(kind(b"x.c", FileListEntry::FILE), b"text/source");
        assert_eq!(kind(b"a.txt", FileListEntry::ALIAS), b"text/plain");
        assert_eq!(
            kind(b"a.txt", FileListEntry::ALIAS | FileListEntry::UNATTACHED),
            b"alias/unattached"
        );
        assert_eq!(
            kind(b"x", FileListEntry::ALIAS | FileListEntry::ALIAS_FOLDER),
            b"alias/folder"
        );
        assert_eq!(kind(b"Uploads [UL]", FileListEntry::FOLDER), b"folder");
    }

    #[test]
    fn an_alias_name_puts_alias_before_the_extension() {
        assert_eq!(alias_name(b"upload2.txt"), b"upload2 alias.txt");
        assert_eq!(alias_name(b"folder"), b"folder alias");
        assert_eq!(alias_name(b"a.tar.gz"), b"a.tar alias.gz");
        assert_eq!(alias_name(b"x.verylongext"), b"x.verylongext alias");
        let long = [vec![b'n'; 0xf8], b".txt".to_vec()].concat();
        let alias = alias_name(&long);
        assert_eq!(alias.len(), 0xff);
        assert!(alias.ends_with(b"nnn al.txt"));
    }

    #[test]
    fn names_cannot_climb_or_hold_a_slash() {
        assert!(valid_name(b"a"));
        assert!(valid_name(b"..."));
        for bad in [&b""[..], b".", b"..", b"a/b", b"/", b"a\0"] {
            assert!(!valid_name(bad), "{bad:?}");
        }
        assert!(!valid_name(&[b'a'; 0x100]));
    }
}
