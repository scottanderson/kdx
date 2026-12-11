//! Folder access items: the rules that a folder's ` [tag]` suffix picks.

use std::cmp::Ordering;
use std::sync::RwLock;

use async_trait::async_trait;
use kdx_proto::msg::admin::FolderAccess;
use kdx_proto::msg::Privilege;

use crate::error::StoreError;
use crate::state::User;

/// The item that applies where no folder on the path names one.
pub const DEFAULT_ITEM: &[u8] = b"[Default]";

/// The longest item name.
const MAX_NAME: usize = 0x3f;

/// The rule index of a user whose login is the item's owner.
const OWNER: usize = 0x20;

/// A permission bit of a folder access rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub(crate) enum Access {
    /// See Folder Content: list the folder.
    SeeContent = 1,
    /// Read/Download Files.
    Read = 2,
    /// Create/Upload Files.
    CreateFiles = 3,
    /// Create/Upload Folders.
    CreateFolders = 4,
    /// Move In.
    MoveIn = 5,
    /// Move Out.
    MoveOut = 6,
    /// Alias In.
    AliasIn = 7,
    /// Alias Out.
    AliasOut = 8,
    /// Delete Items.
    Delete = 11,
    /// Rename.
    Rename = 12,
    /// Set Item Attributes.
    SetAttributes = 13,
}

/// Keeps the folder access items from one run of the server to the next.
///
/// The server holds its items in memory while it runs. It reads them from
/// the provider when it starts, and gives the provider all of them after
/// each change.
#[async_trait]
pub trait FolderAccessProvider: Send + Sync {
    /// The items the server starts with.
    fn items(&self) -> Vec<FolderAccess>;

    /// Keeps `items`, which replace the items kept before.
    async fn save(&self, items: Vec<FolderAccess>) -> Result<(), StoreError>;
}

/// Folder access items held in memory.
#[derive(Debug, Default)]
pub struct InMemoryFolderAccessProvider {
    items: RwLock<Vec<FolderAccess>>,
}

impl InMemoryFolderAccessProvider {
    /// A provider that holds `items`.
    pub const fn new(items: Vec<FolderAccess>) -> Self {
        Self {
            items: RwLock::new(items),
        }
    }
}

#[async_trait]
impl FolderAccessProvider for InMemoryFolderAccessProvider {
    fn items(&self) -> Vec<FolderAccess> {
        self.items.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    async fn save(&self, items: Vec<FolderAccess>) -> Result<(), StoreError> {
        *self.items.write().unwrap_or_else(|e| e.into_inner()) = items;
        Ok(())
    }
}

/// Item names in list order: ASCII letters in either case compare equal, then the bytes decide.
pub(crate) fn order(a: &[u8], b: &[u8]) -> Ordering {
    let fold = |s: &[u8]| s.to_ascii_lowercase();
    fold(a).cmp(&fold(b)).then_with(|| a.cmp(b))
}

/// Whether `a` and `b` name the same item.
const fn same(a: &[u8], b: &[u8]) -> bool {
    a.eq_ignore_ascii_case(b)
}

/// Whether a client may give an item this name: 1 to 0x3f bytes of letters, digits, `-`, or bytes from 0x80.
pub(crate) fn valid_name(name: &[u8]) -> bool {
    (1..=MAX_NAME).contains(&name.len())
        && name
            .iter()
            .all(|&b| b >= 0x80 || b.is_ascii_alphanumeric() || b == b'-')
}

/// The text in the brackets at the end of a folder name, such as `tag,owner` in `name [tag,owner]`.
///
/// The name must be longer than 3 bytes, end in `]`, and have its last `[`
/// after the first byte.
pub(crate) fn bracket(name: &[u8]) -> Option<&[u8]> {
    if name.len() <= 3 || name.last() != Some(&b']') {
        return None;
    }
    let inner = &name[..name.len() - 1];
    let open = inner.iter().rposition(|&b| b == b'[')?;
    (open > 0).then(|| &inner[open + 1..])
}

/// The tag and the owner in a folder name's ` [tag]` or ` [tag,owner]` suffix.
pub(crate) fn tag(name: &[u8]) -> Option<(&[u8], &[u8])> {
    let text = bracket(name)?;
    Some(match text.iter().position(|&b| b == b',') {
        Some(comma) => (&text[..comma], &text[comma + 1..]),
        None => (text, &[]),
    })
}

/// Whether two folder names end in the same bracket text, or neither has any.
pub(crate) fn same_bracket(a: &[u8], b: &[u8]) -> bool {
    bracket(a).unwrap_or_default() == bracket(b).unwrap_or_default()
}

/// The position of the item named `name` in `items`.
pub(crate) fn find(items: &[FolderAccess], name: &[u8]) -> Option<usize> {
    items.iter().position(|i| same(&i.name, name))
}

/// The item that a folder named `folder` names in its own name, with the item's owner.
pub(crate) fn item_of<'a>(
    items: &'a [FolderAccess],
    folder: &[u8],
) -> Option<(&'a FolderAccess, Vec<u8>)> {
    let (tag, owner) = tag(folder)?;
    if tag.is_empty() {
        return None;
    }
    let item = &items[find(items, tag)?];
    let owner = if item.flags & FolderAccess::OWNER_IN_NAME != 0 {
        owner.to_vec()
    } else {
        item.owner.clone()
    };
    Some((item, owner))
}

/// The item that governs `path`: the deepest folder on it that names an item, or `[Default]`.
fn governing<'a>(
    items: &'a [FolderAccess],
    path: &[Vec<u8>],
) -> Option<(&'a FolderAccess, Vec<u8>)> {
    path.iter()
        .rev()
        .find_map(|name| item_of(items, name))
        .or_else(|| find(items, DEFAULT_ITEM).map(|i| (&items[i], Vec::new())))
}

/// The rule of `item` for `user`, given the item's owner.
fn rule(item: &FolderAccess, user: &User, owner: &[u8]) -> u32 {
    if !owner.is_empty() && owner == user.login.as_slice() {
        return item.owner_rule;
    }
    let index = usize::from(user.class_index & 0x1f);
    debug_assert!(index < OWNER);
    item.class_rules[index]
}

/// Whether `rule` allows Can See Folder and `access`.
const fn grants(rule: u32, access: u8) -> bool {
    let bits = rule >> 16;
    bits & 0x8000 != 0 && bits & (0x8000 >> access) != 0
}

/// Whether `user` may do `access` in the folder at `path`.
///
/// Override passes every check. Without an item for the path, not even
/// `[Default]`, nothing is allowed.
pub(crate) fn allows(
    items: &[FolderAccess],
    user: &User,
    path: &[Vec<u8>],
    access: Access,
) -> bool {
    if user.can(Privilege::Override) {
        return true;
    }
    governing(items, path)
        .is_some_and(|(item, owner)| grants(rule(item, user, &owner), access as u8))
}

/// Whether `user` may see the folder that names `item` in a listing.
pub(crate) fn shows(item: &FolderAccess, user: &User, owner: &[u8]) -> bool {
    user.can(Privilege::Override) || rule(item, user, owner) & 0x8000_0000 != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tag_is_the_text_in_the_last_brackets() {
        assert_eq!(tag(b"Uploads [UL]"), Some((&b"UL"[..], &b""[..])));
        assert_eq!(tag(b"Box [DB,peer]"), Some((&b"DB"[..], &b"peer"[..])));
        assert_eq!(tag(b"a [x] [DB]"), Some((&b"DB"[..], &b""[..])));
        assert_eq!(tag(b"[DB]"), None);
        assert_eq!(tag(b"x[]"), None);
        assert_eq!(tag(b"Uploads"), None);
        assert_eq!(tag(b"a]"), None);
    }

    #[test]
    fn a_rename_keeps_the_whole_bracket() {
        assert!(same_bracket(b"a [DB,peer]", b"b [DB,peer]"));
        assert!(same_bracket(b"a", b"b"));
        assert!(same_bracket(b"a []", b"b"));
        assert!(!same_bracket(b"a [DB,peer]", b"a [DB]"));
        assert!(!same_bracket(b"a [db]", b"a [DB]"));
    }

    #[test]
    fn names_are_letters_digits_and_dashes() {
        assert!(valid_name(b"lab-item2"));
        assert!(valid_name("Ünï".as_bytes()));
        assert!(!valid_name(b""));
        assert!(!valid_name(b"[Default]"));
        assert!(!valid_name(b"two words"));
        assert!(!valid_name(&[b'a'; 0x40]));
    }

    #[test]
    fn the_list_order_ignores_case() {
        let mut names = [&b"UL"[..], b"test", b"DB", b"[Default]"];
        names.sort_by(|a, b| order(a, b));
        assert_eq!(names, [&b"[Default]"[..], b"DB", b"test", b"UL"]);
    }

    #[test]
    fn a_rule_needs_can_see_folder_too() {
        assert!(grants(0xe0a0_0000, Access::SeeContent as u8));
        assert!(grants(0xe0a0_0000, Access::Read as u8));
        assert!(!grants(0xe0a0_0000, Access::Delete as u8));
        assert!(!grants(0x6000_0000, Access::SeeContent as u8));
        assert!(grants(0xfffe_0000, Access::SetAttributes as u8));
    }
}
