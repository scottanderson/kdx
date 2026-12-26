//! Accounts and account classes.
//!
//! The dispatcher checks each request's privilege before these handlers run.

use kdx_proto::msg::admin::{
    Account, AccountClass, AccountClassIndex, AccountListEntry, AccountLogin, ChangeOwnPassword,
};
use kdx_proto::msg::{Color, Privilege, Privileges, UserRecord};
use kdx_proto::{AccountKey, ErrorCode, MessageType};
use tokio::sync::MutexGuard;

use super::{check_privilege, invalid, Ctx, Handled, Reply};
use crate::account::{account_color, account_with_class, effective_privileges, merged_privileges};
use crate::error::{Causes, Refusal};
use crate::state::User;
use crate::{limits, text, time};

/// The longest login that 507 Create Account and 511 Set Account take.
const MAX_LOGIN: usize = 0x3f;

/// The longest class or account name the server keeps.
const MAX_NAME: usize = 0xff;

/// The longest editor login the server keeps.
const MAX_EDITOR: usize = 0x40;

/// The smallest 504 Set Account Class: the class record up to its strings.
const MIN_CLASS_LEN: usize = 0x38;

/// Offset of the editor login length in 504 Set Account Class.
const CLASS_EDITOR_LEN_AT: usize = 0x36;

/// Offset of the editor login length in 507 Create Account.
const ACCOUNT_EDITOR_LEN_AT: usize = 0x7d;

/// The request with its editor login length set to 0, for handlers that ignore the editor.
fn without_editor(payload: &[u8], len_at: usize) -> Vec<u8> {
    let mut payload = payload.to_vec();
    if let Some(len) = payload.get_mut(len_at) {
        *len = 0;
    }
    payload
}

/// Refuses privileges that the requester lacks and would give away.
///
/// Bits 3 and 36 do not count, and bit 23 does not count if the requester
/// has bit 24. A requester with Override may give anything.
fn check_grant(requester: &User, wanted: Privileges) -> Result<(), Refusal> {
    let held = requester.privileges;
    if held.contains(Privilege::Override) {
        return Ok(());
    }
    let mut ignored =
        Privileges::of(&[Privilege::ColorOverridesClass, Privilege::JoinChatOnConnect]);
    if held.contains(Privilege::SeeAllBases) {
        ignored |= Privileges::of(&[Privilege::HasCustomBaseFolder]);
    }
    if wanted & !ignored & !held == Privileges::NONE {
        Ok(())
    } else {
        Err(Refusal(ErrorCode::PRIVILEGE_NOT_HELD))
    }
}

/// Whether `account` sets `privilege` in both its mask and its values.
const fn sets(account: &Account, privilege: Privilege) -> bool {
    account.privilege_mask.contains(privilege) && account.privileges.contains(privilege)
}

/// Refuses a target with Protected Account, unless the requester has Override.
const fn check_protected(requester: &User, target: &Account) -> Result<(), Refusal> {
    if sets(target, Privilege::ProtectedAccount) && !requester.can(Privilege::Override) {
        Err(Refusal(ErrorCode::ACCESS_DENIED))
    } else {
        Ok(())
    }
}

/// Whether a login may name a new account.
///
/// It must have 1 to 0x3f bytes, no white space at either end, and no tab,
/// LF, CR, 0x1a, or no-break space.
fn valid_login(login: &[u8]) -> bool {
    let space = |b: &u8| matches!(b, b'\t' | b'\n' | 0x0b | b'\r' | b' ');
    !login.is_empty()
        && login.len() <= MAX_LOGIN
        && !login.first().is_some_and(space)
        && !login.last().is_some_and(space)
        && !String::from_utf8_lossy(login)
            .chars()
            .any(|c| matches!(c, '\t' | '\n' | '\r' | '\u{1a}' | '\u{a0}'))
}

/// The requester's login, as the server stores it in a record's editor field.
fn editor(requester: &User) -> Vec<u8> {
    requester.login[..requester.login.len().min(MAX_EDITOR)].to_vec()
}

/// Waits for the account changes before this one, and gives the lock and the session's user.
///
/// One of those changes may have taken the user's privilege, so this checks it again.
async fn begin<'a>(
    ctx: &Ctx<'a>,
    kind: MessageType,
) -> Result<(MutexGuard<'a, ()>, User), Refusal> {
    let changing = ctx.state.changing_accounts.lock().await;
    check_privilege(ctx, kind)?;
    let user = ctx.user().ok_or(Refusal(ErrorCode::ACCESS_DENIED))?;
    Ok((changing, user))
}

/// Gives a logged-in user their account's current class, privileges, limits, color, and name.
///
/// If the color changes, and the others know the user, they all get 102 User Changed.
async fn refresh(ctx: &Ctx<'_>, user_id: u32) {
    let Some(user) = ctx.state.user(user_id) else {
        return;
    };
    if !user.logged_in {
        return;
    }
    let (account, class) =
        match account_with_class(&*ctx.state.providers().accounts, &user.login).await {
            Ok(Some(found)) => found,
            Ok(None) => return,
            Err(err) => {
                tracing::warn!(
                    "user {user_id} keeps their old privileges: {}",
                    Causes(&err)
                );
                return;
            }
        };
    let privileges = effective_privileges(class.as_ref(), &account);
    let mut recolored = false;
    ctx.state.update_user(user_id, |u| {
        u.class_index = account.class_index;
        u.privileges = privileges;
        u.flood_limit = class
            .as_ref()
            .map_or(limits::DEFAULT_FLOOD_LIMIT, |c| c.flood_protection);
        u.speed_limit = class.as_ref().map_or(0, |c| c.speed_limit);
        if class.is_some() {
            let color = account_color(class.as_ref(), &account);
            recolored = u.record.account_color != color;
            u.record.account_color = color;
        }
    });
    ctx.state.apply_speed_limits(Some(user_id));
    if !privileges.contains(Privilege::UseAnyName) && !account.name.is_empty() {
        ctx.state.set_nick(user_id, &account.name);
    }
    if !(recolored && user.identified) {
        return;
    }
    let Some(user) = ctx.state.user(user_id) else {
        return;
    };
    let record = UserRecord {
        icon: Vec::new(),
        ..user.record
    };
    if let Ok(encoded) = UserRecord::encode_list(&[record]) {
        ctx.state
            .send_all(MessageType::USER_CHANGED, &encoded, None);
    }
}

/// 502 Get Account Class.
pub(super) async fn get_class(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let AccountClassIndex(index) = AccountClassIndex::decode(payload).map_err(invalid)?;
    let class = ctx
        .state
        .providers()
        .accounts
        .class(index)
        .await?
        .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    ctx.record(MessageType::GET_ACCOUNT_CLASS, &class.name);
    Ok(Reply::Message(
        MessageType::ACCOUNT_CLASS_INFO,
        class.encode_info()?,
    ))
}

/// 504 Set Account Class.
pub(super) async fn set_class(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let (_changing, user) = begin(ctx, MessageType::SET_ACCOUNT_CLASS).await?;
    if payload.len() < MIN_CLASS_LEN {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    let sent =
        AccountClass::decode_set(&without_editor(payload, CLASS_EDITOR_LEN_AT)).map_err(invalid)?;
    check_grant(&user, sent.privileges)?;
    let accounts = &ctx.state.providers().accounts;
    accounts
        .class(sent.index)
        .await?
        .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    let index = sent.index;
    let class = AccountClass {
        privileges: sent.privileges,
        modified: time::now(),
        flood_protection: sent.flood_protection,
        speed_limit: sent.speed_limit,
        index,
        color: sent.color,
        name: text::filter(&sent.name, MAX_NAME),
        comments: sent.comments,
        editor: editor(&user),
        ..AccountClass::default()
    };
    let name = class.name.clone();
    accounts.set_class(class).await?;
    ctx.record(MessageType::SET_ACCOUNT_CLASS, &name);
    for member in ctx.state.users() {
        if member.class_index == index {
            refresh(ctx, member.user_id).await;
        }
    }
    Ok(Reply::Success(MessageType::SET_ACCOUNT_CLASS.0))
}

/// 505 Get Account Class List.
pub(super) async fn class_list(ctx: &Ctx<'_>) -> Handled {
    let classes: Vec<AccountClass> = ctx
        .state
        .providers()
        .accounts
        .classes()
        .await?
        .into_iter()
        .map(|c| AccountClass {
            privileges: c.privileges,
            modified: c.modified,
            index: c.index,
            color: c.color,
            name: c.name,
            ..AccountClass::default()
        })
        .collect();
    ctx.record(MessageType::GET_ACCOUNT_CLASS_LIST, &[]);
    Ok(Reply::Message(
        MessageType::ACCOUNT_CLASS_LIST,
        AccountClass::encode_list(&classes)?,
    ))
}

/// An account from a client as the server stores it, with the times still to set.
fn stored(sent: Account, requester: &User) -> Account {
    Account {
        privileges: sent.privileges,
        privilege_mask: sent.privilege_mask,
        key: sent.key,
        class_index: sent.class_index,
        color: sent.color,
        name: text::filter(&sent.name, MAX_NAME),
        login: sent.login,
        comments: sent.comments,
        editor: editor(requester),
        ..Account::default()
    }
}

/// 507 Create Account.
pub(super) async fn create(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let (_changing, user) = begin(ctx, MessageType::CREATE_ACCOUNT).await?;
    let sent = Account::decode(&without_editor(payload, ACCOUNT_EDITOR_LEN_AT)).map_err(invalid)?;
    let accounts = &ctx.state.providers().accounts;
    let class = accounts.class(sent.class_index).await?;
    check_grant(&user, merged_privileges(class.as_ref(), &sent))?;
    if !valid_login(&sent.login) {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    if accounts.account(&sent.login).await?.is_some() {
        return Err(Refusal(ErrorCode::EXISTS));
    }
    if class.is_none() {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    let now = time::now();
    let account = Account {
        created: now,
        modified: now,
        ..stored(sent, &user)
    };
    let login = account.login.clone();
    accounts.create(account).await?;
    ctx.record(MessageType::CREATE_ACCOUNT, &login);
    Ok(Reply::Success(MessageType::CREATE_ACCOUNT.0))
}

/// 508 Delete Account.
pub(super) async fn delete(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let (_changing, user) = begin(ctx, MessageType::DELETE_ACCOUNT).await?;
    let AccountLogin(login) = AccountLogin::decode(payload).map_err(invalid)?;
    let accounts = &ctx.state.providers().accounts;
    let target = match login.is_empty() {
        true => None,
        false => accounts.account(&login).await?,
    }
    .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    if sets(&target, Privilege::Override) {
        return Err(Refusal(ErrorCode::ACCESS_DENIED));
    }
    check_protected(&user, &target)?;
    accounts.delete(&login).await?;
    ctx.record(MessageType::DELETE_ACCOUNT, &login);
    ctx.notify(MessageType::ACCOUNT_DELETED, AccountLogin(login).encode());
    Ok(Reply::None)
}

/// 509 Get Account.
///
/// The reply never holds the key: byte 0 of it says whether the account has a password.
pub(super) async fn get(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let AccountLogin(login) = AccountLogin::decode(payload).map_err(invalid)?;
    let mut account = match login.is_empty() {
        true => None,
        false => ctx.state.providers().accounts.account(&login).await?,
    }
    .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    let has_password = account.key != AccountKey::EMPTY_PASSWORD.0;
    account.key = [0; AccountKey::LEN];
    account.key[0] = u8::from(has_password);
    account.padding.clear();
    ctx.record(MessageType::GET_ACCOUNT, &login);
    Ok(Reply::Message(MessageType::ACCOUNT_INFO, account.encode()?))
}

/// 511 Set Account.
///
/// The editor field names the account to change, and the login field its new login.
pub(super) async fn set(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let (_changing, user) = begin(ctx, MessageType::SET_ACCOUNT).await?;
    let sent = Account::decode(payload).map_err(invalid)?;
    let accounts = &ctx.state.providers().accounts;
    let class = accounts.class(sent.class_index).await?;
    check_grant(&user, merged_privileges(class.as_ref(), &sent))?;
    let current = sent.editor.clone();
    let old = match current.is_empty() {
        true => None,
        false => accounts.account(&current).await?,
    }
    .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    check_protected(&user, &old)?;
    if class.is_none() {
        return Err(Refusal(ErrorCode::INVALID_VALUE));
    }
    if sent.login != current {
        if !valid_login(&sent.login) {
            return Err(Refusal(ErrorCode::INVALID_VALUE));
        }
        if accounts.account(&sent.login).await?.is_some() {
            return Err(Refusal(ErrorCode::EXISTS));
        }
    }
    let key = if sent.key == [0; AccountKey::LEN] {
        old.key
    } else {
        sent.key
    };
    let login = sent.login.clone();
    let account = Account {
        key,
        created: old.created,
        modified: time::now(),
        last_login: old.last_login,
        ..stored(sent, &user)
    };
    accounts.update(&current, account).await?;
    ctx.record(MessageType::SET_ACCOUNT, &current);
    for member in ctx.state.users() {
        if member.logged_in && member.login == current {
            ctx.state
                .update_user(member.user_id, |u| u.login.clone_from(&login));
            refresh(ctx, member.user_id).await;
        }
    }
    Ok(Reply::Success(MessageType::SET_ACCOUNT.0))
}

/// The color that 513 Account List shows for an account.
///
/// It is the account's own color if the account sets Color Overrides Class
/// in both its mask and its values, and otherwise its class's color.
fn listed_color(account: &Account, class: Option<&AccountClass>) -> Color {
    if sets(account, Privilege::ColorOverridesClass) {
        account.color
    } else {
        class.map(|c| c.color).unwrap_or_default()
    }
}

/// 512 Get Account List.
pub(super) async fn list(ctx: &Ctx<'_>) -> Handled {
    let accounts = &ctx.state.providers().accounts;
    let classes = accounts.classes().await?;
    let entries: Vec<AccountListEntry> = accounts
        .accounts()
        .await?
        .into_iter()
        .map(|a| {
            let mut overrides = 0;
            if a.privileges & a.privilege_mask != Privileges::NONE {
                overrides |= AccountListEntry::TURNS_ON;
            }
            if a.privilege_mask & !a.privileges != Privileges::NONE {
                overrides |= AccountListEntry::TURNS_OFF;
            }
            let class = classes.iter().find(|c| c.index == a.class_index);
            AccountListEntry {
                modified: a.modified,
                last_login: a.last_login,
                overrides,
                class_index: a.class_index,
                color: listed_color(&a, class),
                login: a.login,
                name: a.name,
                ..AccountListEntry::default()
            }
        })
        .collect();
    ctx.record(MessageType::GET_ACCOUNT_LIST, &[]);
    Ok(Reply::Message(
        MessageType::ACCOUNT_LIST,
        AccountListEntry::encode_list(&entries)?,
    ))
}

/// 550 Change Own Password.
pub(super) async fn change_own_password(ctx: &Ctx<'_>, payload: &[u8]) -> Handled {
    let (_changing, user) = begin(ctx, MessageType::CHANGE_OWN_PASSWORD).await?;
    let ChangeOwnPassword(key) = ChangeOwnPassword::decode(payload).map_err(invalid)?;
    let accounts = &ctx.state.providers().accounts;
    let mut account = accounts
        .account(&user.login)
        .await?
        .ok_or(Refusal(ErrorCode::NOT_FOUND))?;
    account.key = key.0;
    accounts.update(&user.login, account).await?;
    ctx.record(MessageType::CHANGE_OWN_PASSWORD, &[]);
    Ok(Reply::Message(
        MessageType::CHANGE_OWN_PASSWORD_DONE,
        Vec::new(),
    ))
}

#[cfg(test)]
mod tests {
    use kdx_proto::msg::FilePath;

    use super::super::dispatch;
    use super::*;
    use crate::state::Progress;
    use crate::testing::{self, TestClient};

    #[tokio::test]
    async fn a_request_that_waits_is_refused_if_the_privilege_goes_meanwhile() {
        let server = testing::server();
        let client = TestClient::login(&server, b"admin").await;
        let state = server.state();
        let user = state.user(client.user_id).unwrap();
        let ctx = Ctx::new(state, user.user_id, user.address);
        let changing = state.changing_accounts.lock().await;
        let login = AccountLogin(b"guest".to_vec()).encode();
        let mut deleting = Box::pin(dispatch(&ctx, MessageType::DELETE_ACCOUNT, &login));
        assert!(futures_util::poll!(&mut deleting).is_pending());
        state.update_user(user.user_id, |u| u.privileges = Privileges::NONE);
        drop(changing);
        let refused = deleting.await.unwrap().unwrap_err();
        assert_eq!(refused.0, ErrorCode::ACCESS_DENIED);
        let accounts = &state.providers().accounts;
        assert!(accounts.account(b"guest").await.unwrap().is_some());
    }

    #[tokio::test]
    async fn a_running_download_gets_the_speed_limit_of_a_changed_class_or_account() {
        let server = testing::server();
        let admin = TestClient::login(&server, b"admin").await;
        let guest = TestClient::login(&server, b"guest").await;
        let state = server.state();
        let accounts = &state.providers().accounts;
        let user = state.user(guest.user_id).unwrap();
        let (own, ..) = state.connect(user.address).unwrap();
        assert!(state.attach(own, guest.user_id));
        assert!(state.start_download(
            guest.user_id,
            own,
            false,
            &FilePath::default(),
            Progress::default()
        ));
        let ctx = Ctx::new(state, admin.user_id, user.address);

        let mut class = accounts.class(user.class_index).await.unwrap().unwrap();
        class.speed_limit = 8;
        let changed = class.encode_set().unwrap();
        let reply = dispatch(&ctx, MessageType::SET_ACCOUNT_CLASS, &changed).await;
        assert!(matches!(reply, Some(Ok(Reply::Success(_)))));
        assert_eq!(state.download_limit(own), 8 << 10);

        let mut account = accounts.account(b"guest").await.unwrap().unwrap();
        account.editor = b"guest".to_vec();
        account.privileges.insert(Privilege::IgnoreSpeedLimits);
        account.privilege_mask.insert(Privilege::IgnoreSpeedLimits);
        let changed = account.encode().unwrap();
        let reply = dispatch(&ctx, MessageType::SET_ACCOUNT, &changed).await;
        assert!(matches!(reply, Some(Ok(Reply::Success(_)))));
        assert_eq!(state.download_limit(own), 0);
    }

    #[test]
    fn a_login_has_no_outer_space_or_breaks() {
        assert!(valid_login(b"peer"));
        assert!(valid_login(b"two words"));
        assert!(valid_login(&[b'x'; 0x3f]));
        for bad in [
            &b""[..],
            &[b'x'; 0x40],
            b" peer",
            b"peer\x0b",
            b"a\tb",
            b"a\rb",
            b"a\x1ab",
            b"a\xc2\xa0b",
        ] {
            assert!(!valid_login(bad), "{}", bad.escape_ascii());
        }
    }
}
