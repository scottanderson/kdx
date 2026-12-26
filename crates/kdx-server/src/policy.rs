//! Behavior that a server may change, with KDX Server 1.620's choices as defaults.

use kdx_proto::msg::admin::ExtraServerInfo;

/// Choices that are not storage.
///
/// Every method has KDX Server 1.620's behavior as its default, so
/// [`KdxPolicy`] overrides nothing.
pub trait ServerPolicy: Send + Sync {
    /// The version in 105 Server Info: 0x0654, which is 1620.
    fn version(&self) -> u16 {
        1620
    }

    /// The text of 107 Server Greeting when the server has no greeting.
    fn no_greeting(&self) -> &[u8] {
        b"(No greeting.)"
    }

    /// The text of 107 Server Greeting when the greeting is turned off.
    fn greeting_disabled(&self) -> &[u8] {
        b"(Greeting disabled.)"
    }

    /// The 155 Rcv Broadcast Message a user gets when the flood count reaches the class's limit.
    fn flood_warning(&self) -> &[u8] {
        b"WARNING:  The server has detected that you are flooding it.  If you continue to flood the server, you will be banned."
    }

    /// The 155 Rcv Broadcast Message a user gets 4 requests past the limit.
    fn flood_final_warning(&self) -> &[u8] {
        b"Final warning:  If you continue to flood the server, you will be banned."
    }

    /// The comments of the rule that bans a user who goes on flooding.
    fn flood_ban_comments(&self) -> &[u8] {
        b"Auto-banned this bastard for flooding."
    }

    /// The name of a private chat, from the server's count of them, which runs from 1 to 999.
    fn private_chat_name(&self, number: u16) -> Vec<u8> {
        format!("Private {number}").into_bytes()
    }

    /// The fields of 114 Extra Server Info that name the system.
    ///
    /// By default the kind is [`ExtraServerInfo::OS_UNIX`], the version
    /// 1000, and the name the system's name, release, and version, as
    /// `uname` gives them.
    fn os(&self) -> OsInfo {
        OsInfo {
            kind: ExtraServerInfo::OS_UNIX,
            version: 1000,
            name: uname(),
        }
    }
}

/// The system that 114 Extra Server Info names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsInfo {
    /// The family of system, such as [`ExtraServerInfo::OS_UNIX`].
    pub kind: u32,
    /// The system's version.
    pub version: u32,
    /// The system's name; the server sends at most 0x7f bytes.
    pub name: Vec<u8>,
}

/// KDX Server 1.620's behavior.
#[derive(Debug, Default, Clone, Copy)]
pub struct KdxPolicy;

impl ServerPolicy for KdxPolicy {}

/// The system's name, release, and version, joined by spaces, or the OS name where they are unknown.
fn uname() -> Vec<u8> {
    let read = |name: &str| std::fs::read_to_string(format!("/proc/sys/kernel/{name}"));
    match (read("ostype"), read("osrelease"), read("version")) {
        (Ok(name), Ok(release), Ok(version)) => {
            format!("{} {} {}", name.trim(), release.trim(), version.trim()).into_bytes()
        }
        _ => std::env::consts::OS.as_bytes().to_vec(),
    }
}
