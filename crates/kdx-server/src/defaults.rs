//! The records that a new KDX Server 1.620 starts with.

use kdx_proto::msg::admin::{Account, AccountClass};
use kdx_proto::msg::{Color, Privilege, Privileges};
use kdx_proto::AccountKey;

/// The 12 classes: Administrator, User, Guest, and Custom Class 1 to 9, made at `time`.
pub fn classes(time: u64) -> Vec<AccountClass> {
    const ADMIN: [u8; 11] = [
        0x28, 0x31, 0xe8, 0x5b, 0xf4, 0xd0, 0x3c, 0x0d, 0xc3, 0xe0, 0x80,
    ];
    const USER: [u8; 10] = [0x28, 0x30, 0x00, 0x03, 0xf0, 0xc0, 0x04, 0x08, 0x03, 0x20];
    const GUEST: [u8; 9] = [0x28, 0x30, 0x00, 0x03, 0x80, 0x00, 0x00, 0x08, 0x02];
    let class = |index: u8, name: String, bits: &[u8], flood: u8, color: Color| AccountClass {
        privileges: privileges(bits),
        time,
        flood_protection: flood,
        index,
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
        key: key.0,
        created: time,
        modified: time,
        class_index: 0,
        login: b"admin".to_vec(),
        name: b"Administrator".to_vec(),
        ..Account::default()
    }
}

/// The `guest` account, in the Guest class, with no password.
pub fn guest(time: u64) -> Account {
    Account {
        key: AccountKey::EMPTY_PASSWORD.0,
        created: time,
        modified: time,
        class_index: 2,
        login: b"guest".to_vec(),
        name: b"Guest".to_vec(),
        ..Account::default()
    }
}

fn privileges(bits: &[u8]) -> Privileges {
    let mut bytes = [0; Privileges::LEN];
    bytes[..bits.len()].copy_from_slice(bits);
    Privileges::decode(bytes)
}
