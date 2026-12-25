//! Finding a challenge table: a given file, the cache, or a download.
//!
//! The stories are Haxial's text, so they ship with no build of this project.
//! [`load`] reads one from a KDX program file, a saved story, or a zip archive
//! of a KDX program, and [`fetch`] downloads the smallest known archive that
//! holds it from the Internet Archive. [`save_to_cache`] keeps it for later
//! runs. Each function works on either [`Story`]: the KDX story of every
//! connection, or the GConsole story that only the clients hold.
//!
//! The functions that load, save, or download a table block on files or the
//! network. In async code, call them before the runtime starts or in tokio's
//! `spawn_blocking`.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

pub use kdx_proto::{ChallengeTable, Story};
use sha2::{Digest, Sha256};

/// Why a table can't be found, downloaded, or saved.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Neither `XDG_CACHE_HOME` nor `HOME` is set.
    #[error("no cache directory: set XDG_CACHE_HOME or HOME")]
    NoCacheDir,
    /// The table is the default one, which every program has.
    #[error("the default table is not cached")]
    DefaultTable,
    /// The file at `path` can't be used.
    #[error("can't use {}", path.display())]
    File {
        /// The file.
        path: PathBuf,
        /// What is wrong with it.
        source: Box<Self>,
    },
    /// Reading or writing failed.
    #[error(transparent)]
    Io(#[from] io::Error),
    /// The archive did not download.
    #[error("can't download the archive")]
    Download(#[source] Box<dyn std::error::Error + Send + Sync>),
    /// The downloaded archive is not the expected one.
    #[error("the downloaded archive's SHA-256 is {found}, expected {expected}")]
    Checksum {
        /// The archive's SHA-256.
        found: String,
        /// The one from [`fetch_sha256`].
        expected: &'static str,
    },
    /// The archive holds no program with this story.
    #[error("no file in the archive holds the {0}")]
    NotInArchive(Story),
    /// The file is not one that can hold this story.
    #[error("not a KDX program, a saved {0}, or a zip archive")]
    NotATable(Story),
    /// The zip archive is damaged.
    #[error("{0}")]
    Zip(&'static str),
}

type Result<T> = std::result::Result<T, Error>;

impl Error {
    fn at(path: &Path) -> impl FnOnce(Self) -> Self + '_ {
        |err| Self::File {
            path: path.to_owned(),
            source: Box::new(err),
        }
    }
}

/// The smallest archive known to hold the story.
pub const fn fetch_url(story: Story) -> &'static str {
    match story {
        // Tracker 1.110 for Windows, 248 KB.
        Story::Kdx => "https://web.archive.org/web/20051014065628id_/http://www.haxial.com:80/download/KDXTrackerServ1110-Win.zip",
        // Client 1.600 for Windows, 793 KB; no server or tracker holds this story.
        Story::GConsole => "https://web.archive.org/web/20051014063319id_/http://www.haxial.com:80/download/KDXClient1600-Win.zip",
    }
}

/// SHA-256 of the archive at [`fetch_url`], from `vendor/MANIFEST.md`.
pub const fn fetch_sha256(story: Story) -> &'static str {
    match story {
        Story::Kdx => "8f50ef0cd4f82fc5b071340932c498a9df3556ed6cff6f23ecd6c36c43683583",
        Story::GConsole => "cc6ec09bad1969e354ed5778ad594a0f8639ae8e3aa05e169916cc4b8d4f038b",
    }
}

/// The file name earlier versions cached the story under, in the directory above.
const fn legacy_cache_file(story: Story) -> &'static str {
    match story {
        Story::Kdx => "challenge-table.bin",
        Story::GConsole => "gconsole-table.bin",
    }
}

/// Largest archive or inflated file this module reads.
const MAX_FILE_LEN: u64 = 32 << 20;

/// Where the story is cached: `$XDG_CACHE_HOME/kdx/table` or `~/.cache/kdx/table`,
/// named for its sub-protocol with the `%` dropped, such as `kdx.bin`.
pub fn cache_path(story: Story) -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_CACHE_HOME")
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    let sub_protocol = story.sub_protocol();
    let name = String::from_utf8_lossy(&sub_protocol[1..]).to_ascii_lowercase();
    Some(dir.join("kdx").join("table").join(format!("{name}.bin")))
}

/// The cached story, if there is a valid one.
pub fn cached(story: Story) -> Option<ChallengeTable> {
    let path = cache_path(story)?;
    migrate(story, &path);
    let bytes = std::fs::read(path).ok()?;
    ChallengeTable::from_bytes(story, &bytes).ok()
}

/// Moves a story from its legacy cache path to `path`, or removes it if `path` holds a valid one.
fn migrate(story: Story, path: &Path) {
    let Some(legacy) = path.parent().and_then(Path::parent) else {
        return;
    };
    let legacy = legacy.join(legacy_cache_file(story));
    let Ok(old) = std::fs::read(&legacy) else {
        return;
    };
    let valid = |bytes: &[u8]| ChallengeTable::from_bytes(story, bytes).is_ok();
    if std::fs::read(path).is_ok_and(|new| valid(&new)) {
        let _ = std::fs::remove_file(&legacy);
    } else if valid(&old) && std::fs::create_dir_all(path.parent().expect("has a parent")).is_ok() {
        let _ = std::fs::rename(&legacy, path);
    }
}

/// Saves a story to the cache and returns its path.
pub fn save_to_cache(table: &ChallengeTable) -> Result<PathBuf> {
    let story = table.story().ok_or(Error::DefaultTable)?;
    let path = cache_path(story).ok_or(Error::NoCacheDir)?;
    write(&path, table.as_bytes()).map_err(|err| Error::at(&path)(err.into()))?;
    migrate(story, &path);
    Ok(path)
}

/// Writes a file, and the directory for it.
fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, bytes)
}

/// Reads the story from a saved story, a KDX program file, or a zip archive of one.
pub fn load(story: Story, path: &Path) -> Result<ChallengeTable> {
    read(path)
        .map_err(Error::from)
        .and_then(|bytes| from_file_bytes(story, &bytes))
        .map_err(Error::at(path))
}

fn read(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAX_FILE_LEN)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Downloads the archive at [`fetch_url`], checks it, and extracts the story.
pub fn fetch(story: Story) -> Result<ChallengeTable> {
    let bytes = download(fetch_url(story)).map_err(|err| Error::Download(Box::new(err)))?;
    check(story, &bytes)?;
    from_file_bytes(story, &bytes)
}

/// Checks that `archive` has the SHA-256 from [`fetch_sha256`].
fn check(story: Story, archive: &[u8]) -> Result<()> {
    let digest = Sha256::digest(archive);
    let found: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    let expected = fetch_sha256(story);
    if found == expected {
        Ok(())
    } else {
        Err(Error::Checksum { found, expected })
    }
}

fn download(url: &str) -> std::result::Result<Vec<u8>, ureq::Error> {
    ureq::get(url)
        .call()?
        .body_mut()
        .with_config()
        .limit(MAX_FILE_LEN)
        .read_to_vec()
}

fn from_file_bytes(story: Story, bytes: &[u8]) -> Result<ChallengeTable> {
    if let Ok(table) = ChallengeTable::from_bytes(story, bytes) {
        return Ok(table);
    }
    if let Ok(table) = ChallengeTable::extract(story, bytes) {
        return Ok(table);
    }
    if bytes.starts_with(b"PK\x03\x04") {
        for entry in zip_entries(bytes)? {
            if let Ok(table) = ChallengeTable::extract(story, &entry?) {
                return Ok(table);
            }
        }
        return Err(Error::NotInArchive(story));
    }
    Err(Error::NotATable(story))
}

/// Inflates each stored or deflated file in a zip archive, using its central directory.
fn zip_entries(zip: &[u8]) -> Result<impl Iterator<Item = io::Result<Vec<u8>>> + '_> {
    let slice = |at: usize, len: usize| {
        zip.get(at..)
            .and_then(|rest| rest.get(..len))
            .ok_or(Error::Zip("truncated zip"))
    };
    let u16_at = |at| slice(at, 2).map(|b| usize::from(u16::from_le_bytes([b[0], b[1]])));
    let u32_at = |at| slice(at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let eocd = zip
        .windows(4)
        .rposition(|w| w == b"PK\x05\x06")
        .ok_or(Error::Zip("no zip central directory"))?;
    let count = u16_at(eocd + 10)?;
    let mut at = u32_at(eocd + 16)?;
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        if slice(at, 4)? != b"PK\x01\x02" {
            return Err(Error::Zip("bad zip central directory entry"));
        }
        let method = u16_at(at + 10)?;
        let packed = u32_at(at + 20)?;
        let local = u32_at(at + 42)?;
        at += 46 + u16_at(at + 28)? + u16_at(at + 30)? + u16_at(at + 32)?;
        if slice(local, 4)? != b"PK\x03\x04" {
            return Err(Error::Zip("bad zip local header"));
        }
        let start = local + 30 + u16_at(local + 26)? + u16_at(local + 28)?;
        entries.push((method, slice(start, packed)?));
    }
    Ok(entries
        .into_iter()
        .filter_map(|(method, data)| match method {
            0 => Some(Ok(data.to_vec())),
            8 => {
                let mut out = Vec::new();
                let inflated = flate2::read::DeflateDecoder::new(data)
                    .take(MAX_FILE_LEN)
                    .read_to_end(&mut out);
                Some(inflated.map(|_| out))
            }
            _ => None,
        }))
}

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

#[cfg(test)]
mod tests {
    use super::*;

    const VENDOR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vendor/haxial");

    #[test]
    fn loads_programs_and_archives() {
        // The story is not in the repository; skip unless the lab binaries are present.
        let zip = Path::new(VENDOR).join("KDXTrackerServ1110-Win/KDXTrackerServ1110-Win.zip");
        let Ok(bytes) = std::fs::read(&zip) else {
            eprintln!("skipping: {} not found", zip.display());
            return;
        };
        check(Story::Kdx, &bytes).unwrap();
        let table = load(Story::Kdx, &zip).unwrap();
        let program =
            Path::new(VENDOR).join("KDXServer1620-Lnx/extracted/KDXServer1620-Lnx/KDXServer.lexe");
        assert_eq!(load(Story::Kdx, &program).unwrap(), table);
        assert!(load(Story::GConsole, &program).is_err());
    }

    #[test]
    fn loads_the_gconsole_story_from_clients() {
        // The story is not in the repository; skip unless the lab binaries are present.
        let zip = Path::new(VENDOR).join("KDXClient1600-Win/KDXClient1600-Win.zip");
        let Ok(bytes) = std::fs::read(&zip) else {
            eprintln!("skipping: {} not found", zip.display());
            return;
        };
        check(Story::GConsole, &bytes).unwrap();
        let table = load(Story::GConsole, &zip).unwrap();
        let program = Path::new(VENDOR)
            .join("KDXClient-Lnx-beta5/extracted/KDXClientBETA5-Lnx/KDXClient.lexe");
        assert_eq!(load(Story::GConsole, &program).unwrap(), table);
    }

    #[test]
    fn names_cache_files_for_the_sub_protocol() {
        let names =
            Story::ALL.map(|story| cache_path(story).map(|p| p.file_name().unwrap().to_owned()));
        assert_eq!(names, [Some("kdx.bin".into()), Some("hgc.bin".into())]);
    }

    #[test]
    fn refuses_an_archive_with_another_checksum() {
        for story in Story::ALL {
            let changed = check(story, b"PK\x03\x04 but changed");
            assert!(
                matches!(&changed, Err(Error::Checksum { expected, .. }) if *expected == fetch_sha256(story)),
                "{changed:?}"
            );
        }
    }

    #[test]
    fn rejects_other_files() {
        let other = from_file_bytes(Story::Kdx, b"not kdx");
        assert!(
            matches!(other, Err(Error::NotATable(Story::Kdx))),
            "{other:?}"
        );
        let truncated = from_file_bytes(Story::GConsole, b"PK\x03\x04 but truncated");
        assert!(matches!(truncated, Err(Error::Zip(_))), "{truncated:?}");
    }

    #[test]
    fn names_the_file_it_cannot_load() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("no such file");
        let err = load(Story::Kdx, &path).unwrap_err();
        assert_eq!(err.to_string(), format!("can't use {}", path.display()));
        let Error::File { source, .. } = err else {
            panic!("{err:?}");
        };
        assert!(matches!(*source, Error::Io(_)), "{source:?}");
    }

    #[test]
    fn the_default_table_is_not_cached() {
        let err = save_to_cache(&ChallengeTable::default()).unwrap_err();
        assert!(matches!(err, Error::DefaultTable), "{err:?}");
    }

    #[test]
    fn a_damaged_archive_gives_an_error() {
        // One stored file, "x", in a small archive.
        let mut zip = Vec::new();
        zip.extend(b"PK\x03\x04");
        zip.extend([0; 26]);
        zip.extend(b"x");
        let directory = zip.len() as u32;
        zip.extend(b"PK\x01\x02");
        zip.extend([0; 16]);
        zip.extend(1u32.to_le_bytes());
        zip.extend([0; 22]);
        zip.extend(b"PK\x05\x06");
        zip.extend([0; 6]);
        zip.extend(1u16.to_le_bytes());
        zip.extend([0; 4]);
        zip.extend(directory.to_le_bytes());
        let files: Vec<_> = zip_entries(&zip).unwrap().map(io::Result::unwrap).collect();
        assert_eq!(files, [b"x"]);
        let none = from_file_bytes(Story::Kdx, &zip);
        assert!(matches!(none, Err(Error::NotInArchive(_))), "{none:?}");

        for len in 0..zip.len() {
            assert!(from_file_bytes(Story::Kdx, &zip[..len]).is_err());
        }
        for at in 0..zip.len() {
            let mut damaged = zip.clone();
            damaged[at] = 0xff;
            assert!(from_file_bytes(Story::Kdx, &damaged).is_err());
        }
    }
}
