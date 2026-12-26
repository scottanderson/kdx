//! Accounts and account classes.

use std::sync::RwLock;

use async_trait::async_trait;
use kdx_proto::msg::admin::{Account, AccountClass, AccountClassIndex};
use kdx_proto::msg::{Color, Privilege, Privileges};

use crate::error::StoreError;

/// Storage for accounts and account classes.
///
/// The server checks privileges and fills in times and editors; a provider
/// only stores the records. Logins compare as bytes. The server gives each
/// account that it creates a key, and nobody can log in to one without.
///
/// A read that fails returns its error, never an empty answer, so the server
/// refuses the request instead of acting on accounts that it did not read.
#[async_trait]
pub trait AccountProvider: Send + Sync {
    /// The account with `login`, or `None` if there is none.
    async fn account(&self, login: &[u8]) -> Result<Option<Account>, StoreError>;
    /// Every account, in byte order of their logins.
    async fn accounts(&self) -> Result<Vec<Account>, StoreError>;
    /// Adds an account; [`StoreError::Exists`] if its login is taken.
    async fn create(&self, account: Account) -> Result<(), StoreError>;
    /// Replaces the account `login`, and renames it if `account.login` differs.
    async fn update(&self, login: &[u8], account: Account) -> Result<(), StoreError>;
    /// Removes the account `login` and returns it.
    async fn delete(&self, login: &[u8]) -> Result<Account, StoreError>;
    /// Every class, in index order.
    async fn classes(&self) -> Result<Vec<AccountClass>, StoreError>;
    /// Replaces the class with `class.index`.
    async fn set_class(&self, class: AccountClass) -> Result<(), StoreError>;

    /// The class with `index`, or `None` if there is none.
    async fn class(&self, index: AccountClassIndex) -> Result<Option<AccountClass>, StoreError> {
        let classes = self.classes().await?;
        Ok(classes.into_iter().find(|c| c.index == index))
    }
}

/// The account with `login` and its class.
///
/// A class that can't be read is an error, not a missing class, which would
/// let the account set every privilege.
pub(crate) async fn account_with_class(
    accounts: &dyn AccountProvider,
    login: &[u8],
) -> Result<Option<(Account, Option<AccountClass>)>, StoreError> {
    let Some(account) = accounts.account(login).await? else {
        return Ok(None);
    };
    let class = accounts.class(account.class_index).await?;
    Ok(Some((account, class)))
}

/// The privileges that Override does not grant: a user keeps their own value of each.
const OVERRIDE_KEEPS: Privileges = Privileges::of(&[
    Privilege::ColorOverridesClass,
    Privilege::SeeAllVolumes,
    Privilege::HasCustomBaseFolder,
    Privilege::SeeAllBases,
    Privilege::IgnoreSpeedLimits,
    Privilege::JoinChatOnConnect,
    Privilege::DontShowGreeting,
]);

/// Bit 2, which has no name; Override clears it.
const BIT_2: Privileges = Privileges::decode((1u128 << 127 >> 2).to_be_bytes());

/// An account's privileges before Override.
///
/// The class gives the bits outside the account's mask, and the account
/// gives the bits inside it; with no class, the account gives them all.
pub fn merged_privileges(class: Option<&AccountClass>, account: &Account) -> Privileges {
    match class {
        Some(class) => {
            (class.privileges & !account.privilege_mask)
                | (account.privileges & account.privilege_mask)
        }
        None => account.privileges,
    }
}

/// A user's privileges: [`merged_privileges`], then Override, which grants
/// every bit except bit 2 and the ones a user keeps: Color Overrides Class,
/// See All Volumes, Has Custom Base Folder, See All Bases, Ignore Speed
/// Limits, Join Chat On Connect, and Don't Show Greeting.
pub fn effective_privileges(class: Option<&AccountClass>, account: &Account) -> Privileges {
    let bits = merged_privileges(class, account);
    if !bits.contains(Privilege::Override) {
        return bits;
    }
    let all = Privileges::decode([0xff; Privileges::LEN]);
    (all & !(OVERRIDE_KEEPS | BIT_2)) | (bits & OVERRIDE_KEEPS)
}

/// The color of an account's users: the class's, or the account's with Color Overrides Class.
///
/// A user with no class has no color.
pub fn account_color(class: Option<&AccountClass>, account: &Account) -> Color {
    match class {
        Some(class)
            if !effective_privileges(Some(class), account)
                .contains(Privilege::ColorOverridesClass) =>
        {
            class.color
        }
        Some(_) => account.color,
        None => Color::default(),
    }
}

/// Accounts and classes held in memory.
#[derive(Debug, Default)]
pub struct InMemoryAccountProvider {
    inner: RwLock<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    accounts: Vec<Account>,
    classes: Vec<AccountClass>,
}

impl InMemoryAccountProvider {
    /// A provider that holds `accounts` and `classes`.
    pub fn new(mut accounts: Vec<Account>, mut classes: Vec<AccountClass>) -> Self {
        accounts.sort_by(|a, b| a.login.cmp(&b.login));
        classes.sort_by_key(|c| c.index);
        Self {
            inner: RwLock::new(Inner { accounts, classes }),
        }
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, Inner> {
        self.inner.read().unwrap_or_else(|e| e.into_inner())
    }

    fn write(&self) -> std::sync::RwLockWriteGuard<'_, Inner> {
        self.inner.write().unwrap_or_else(|e| e.into_inner())
    }
}

#[async_trait]
impl AccountProvider for InMemoryAccountProvider {
    async fn account(&self, login: &[u8]) -> Result<Option<Account>, StoreError> {
        let inner = self.read();
        Ok(inner.accounts.iter().find(|a| a.login == login).cloned())
    }

    async fn accounts(&self) -> Result<Vec<Account>, StoreError> {
        Ok(self.read().accounts.clone())
    }

    async fn create(&self, account: Account) -> Result<(), StoreError> {
        let mut inner = self.write();
        match inner
            .accounts
            .binary_search_by(|a| a.login.as_slice().cmp(&account.login))
        {
            Ok(_) => Err(StoreError::Exists),
            Err(at) => {
                inner.accounts.insert(at, account);
                Ok(())
            }
        }
    }

    async fn update(&self, login: &[u8], account: Account) -> Result<(), StoreError> {
        let mut inner = self.write();
        if account.login != login && inner.accounts.iter().any(|a| a.login == account.login) {
            return Err(StoreError::Exists);
        }
        let slot = inner
            .accounts
            .iter_mut()
            .find(|a| a.login == login)
            .ok_or(StoreError::NotFound)?;
        *slot = account;
        inner.accounts.sort_by(|a, b| a.login.cmp(&b.login));
        Ok(())
    }

    async fn delete(&self, login: &[u8]) -> Result<Account, StoreError> {
        let mut inner = self.write();
        let at = inner
            .accounts
            .iter()
            .position(|a| a.login == login)
            .ok_or(StoreError::NotFound)?;
        Ok(inner.accounts.remove(at))
    }

    async fn classes(&self) -> Result<Vec<AccountClass>, StoreError> {
        Ok(self.read().classes.clone())
    }

    async fn set_class(&self, class: AccountClass) -> Result<(), StoreError> {
        let mut inner = self.write();
        let slot = inner
            .classes
            .iter_mut()
            .find(|c| c.index == class.index)
            .ok_or(StoreError::NotFound)?;
        *slot = class;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(privileges: Privileges) -> AccountClass {
        AccountClass {
            privileges,
            ..AccountClass::default()
        }
    }

    #[test]
    fn the_mask_picks_the_account_bits_over_the_class() {
        let account = Account {
            privileges: Privileges::of(&[Privilege::Download]),
            privilege_mask: Privileges::of(&[Privilege::Download, Privilege::Upload]),
            ..Account::default()
        };
        let class = class(Privileges::of(&[Privilege::Upload, Privilege::CanLogin]));
        assert_eq!(
            effective_privileges(Some(&class), &account),
            Privileges::of(&[Privilege::Download, Privilege::CanLogin])
        );
        assert_eq!(
            effective_privileges(None, &account),
            account.privileges,
            "with no class, the account gives every bit"
        );
    }

    #[test]
    fn override_grants_all_but_a_few_bits() {
        let account = Account {
            privileges: Privileges::of(&[Privilege::Override, Privilege::SeeAllBases]),
            privilege_mask: Privileges::decode([0xff; Privileges::LEN]),
            ..Account::default()
        };
        let bits = effective_privileges(Some(&class(Privileges::NONE)), &account);
        assert!(bits.contains(Privilege::CanLogin));
        assert!(bits.contains(Privilege::ShutdownServer));
        assert!(bits.contains(Privilege::SeeAllBases));
        for kept in OVERRIDE_KEEPS
            .iter()
            .filter(|&p| p != Privilege::SeeAllBases)
        {
            assert!(!bits.contains(kept), "{kept:?}");
        }
        assert_eq!(bits.encode()[0], 0xcf, "bits 2 and 3 are cleared");
    }
}
