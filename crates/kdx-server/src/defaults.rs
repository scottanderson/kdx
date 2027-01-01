//! The records that a new KDX Server 1.620 starts with.

use kdx_proto::msg::admin::{Account, AccountClass, AccountClassIndex, FolderAccess};
use kdx_proto::msg::chat::{ChatId, ChatRecord};
use kdx_proto::msg::news::{NewsMessage, NewsgroupId};
use kdx_proto::msg::{Color, Privilege, Privileges};
use kdx_proto::AccountKey;

use crate::news::Newsgroup;

/// The 12 classes: Administrator, User, Guest, and Custom Class 1 to 9, made at `time`.
pub fn classes(time: u64) -> Vec<AccountClass> {
    const ADMIN: [u8; 11] = [
        0x28, 0x31, 0xe8, 0x5b, 0xf4, 0xd0, 0x3c, 0x0d, 0xc3, 0xe0, 0x80,
    ];
    const USER: [u8; 10] = [0x28, 0x30, 0x00, 0x03, 0xf0, 0xc0, 0x04, 0x08, 0x03, 0x20];
    const GUEST: [u8; 9] = [0x28, 0x30, 0x00, 0x03, 0x80, 0x00, 0x00, 0x08, 0x02];
    let class = |index: u8, name: String, bits: &[u8], flood: u8, color: Color| AccountClass {
        privileges: privileges(bits),
        modified: time,
        flood_protection: flood,
        index: AccountClassIndex(index),
        color,
        name: name.into_bytes(),
        ..AccountClass::default()
    };
    let red = Color {
        r: 0xff,
        g: 0,
        b: 0,
    };
    let blue = Color {
        r: 0,
        g: 0,
        b: 0xff,
    };
    let mut classes = vec![
        class(0, "Administrator".into(), &ADMIN, 0x50, red),
        class(1, "User".into(), &USER, 0x3c, blue),
        class(2, "Guest".into(), &GUEST, 0x28, Color::default()),
    ];
    for n in 1..=9 {
        classes.push(class(
            2 + n,
            format!("Custom Class {n}"),
            &GUEST,
            0x28,
            Color::default(),
        ));
    }
    classes
}

/// The `admin` account, in the Administrator class, with Override and Protected Account.
pub fn admin(key: &AccountKey, time: u64) -> Account {
    let own = Privileges::of(&[Privilege::Override, Privilege::ProtectedAccount]);
    Account {
        privileges: own,
        privilege_mask: own,
        key: Some(key.clone()),
        created: time,
        modified: time,
        class_index: AccountClassIndex(0),
        login: b"admin".to_vec(),
        name: b"Administrator".to_vec(),
        ..Account::default()
    }
}

/// The `guest` account, in the Guest class, with no password.
pub fn guest(time: u64) -> Account {
    Account {
        key: Some(AccountKey::EMPTY_PASSWORD),
        created: time,
        modified: time,
        class_index: AccountClassIndex(2),
        login: b"guest".to_vec(),
        name: b"Guest".to_vec(),
        ..Account::default()
    }
}

/// Public Chat (1), Voice Chat (2), and Admin Lounge (3), which only the Administrator class may use.
pub fn chats() -> Vec<ChatRecord> {
    let chat = |chat_id: u32, name: &str, description: &str, classes: u32, flags: u16| ChatRecord {
        chat_id: ChatId(chat_id),
        join_classes: classes,
        send_classes: classes,
        topic_classes: classes,
        flags,
        name: name.as_bytes().to_vec(),
        description: description.as_bytes().to_vec(),
        ..ChatRecord::default()
    };
    vec![
        chat(1, "Public Chat", "For all users", u32::MAX, 0),
        chat(
            2,
            "Voice Chat",
            "Voice Chat with anyone who joins this chat",
            u32::MAX,
            2,
        ),
        chat(
            3,
            "Admin Lounge",
            "For the administrators only!",
            0x8000_0000,
            0,
        ),
    ]
}

/// The body of the first news message; lines end in LF.
const WELCOME: &[u8] =
    b"Welcome to this KDX server.\n\nThis is the first message of General News. \
An administrator can delete it, and can make other newsgroups.";

/// General News (1), which every class may read and post to, with one message from `KDX`.
///
/// Its archive size is 50 KiB, and `time` is the time of the group and of the message.
pub fn newsgroups(time: u64) -> Vec<Newsgroup> {
    let welcome = NewsMessage {
        time,
        group_id: NewsgroupId(1),
        message_id: 1,
        poster: b"KDX".to_vec(),
        login: b"KDX".to_vec(),
        subject: b"Welcome".to_vec(),
        body: WELCOME.to_vec(),
        ..NewsMessage::default()
    };
    vec![Newsgroup {
        group_id: NewsgroupId(1),
        time,
        read_classes: u32::MAX,
        post_classes: u32::MAX,
        ignored_20: [1, 0, 0, 0],
        name: b"General News".to_vec(),
        messages: vec![welcome],
        ..Newsgroup::default()
    }]
}

fn privileges(bits: &[u8]) -> Privileges {
    let mut bytes = [0; Privileges::LEN];
    bytes[..bits.len()].copy_from_slice(bits);
    Privileges::decode(bytes)
}

/// The folder access items: `DB` for drop boxes, `UL` for uploads, and `[Default]`.
///
/// Class 0, Administrator, may do anything in each. Elsewhere the other
/// classes may see and read files. In a drop box they may put items in but
/// not see them, and its owner may do anything. In an upload folder they may
/// also add items, but not delete, rename, or move them out.
pub fn folder_access() -> Vec<FolderAccess> {
    const ALL: u32 = 0xfffe_0000;
    let item = |name: &[u8], flags, icon, rule, owner_rule, description: &[u8]| {
        let mut class_rules = [rule; 32];
        class_rules[0] = ALL;
        FolderAccess {
            flags,
            icon,
            class_rules,
            owner_rule,
            name: name.to_vec(),
            description: description.to_vec(),
            ..FolderAccess::default()
        }
    };
    vec![
        item(
            crate::folder_access::DEFAULT_ITEM,
            FolderAccess::BUILT_IN,
            0,
            0xe0a0_0000,
            0,
            b"The rules for every folder that no folder above it overrides.",
        ),
        item(
            b"DB",
            FolderAccess::OWNER_IN_NAME,
            0x2c,
            0x9d40_0000,
            ALL,
            b"A drop box: others can put items in, and only the owner can see them.",
        ),
        item(
            b"UL",
            0,
            0x2b,
            0xfde0_0000,
            0,
            b"A shared folder for uploads.",
        ),
    ]
}
