//! The limits on connections and requests, as Server 1.620 applies them.

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, Ipv4Addr};

use kdx_proto::msg::server_info::AddressRule;
use kdx_proto::msg::Privilege;

use crate::state::User;

/// The most connections an address may make in one window.
const FLOOD_CONNECTIONS: u32 = 30;

/// The length of a window of connections, in seconds.
const FLOOD_WINDOW: u64 = 300;

/// How long a flooding address stays blocked, in seconds.
const FLOOD_BLOCK: u64 = 3600;

/// The number of addresses the flood counter holds before it forgets the stale ones.
const FLOOD_MEMORY: usize = 0x1000;

/// The most connections an address may have open, counting transfer connections.
pub(crate) const MAX_CONNECTIONS_PER_ADDRESS: usize = 6;

/// The flood limit of a connection with no class yet.
pub(crate) const DEFAULT_FLOOD_LIMIT: u8 = 0x28;

/// How long a window of requests lasts, in seconds; one that is older starts again.
const REQUEST_WINDOW: u64 = 120;

/// The most `*` that a pattern of the ban list may hold and still match.
const MAX_STARS: usize = 0x20;

/// Why the server closed a new connection before its handshake.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Rejection {
    /// The address made too many connections in a short time, and is blocked for an hour.
    Flooding,
    /// The address already has 6 connections open.
    TooManyConnections,
    /// A deny rule of the settings matches the address.
    Banned,
}

/// Counts the connections from each address, and blocks those that make too many.
#[derive(Debug, Default)]
pub(crate) struct ConnectionFlood {
    /// For each address: the connections in its window, and when the window started.
    windows: HashMap<IpAddr, (u32, u64)>,
    /// For each blocked address: when the block started.
    blocked: HashMap<IpAddr, u64>,
}

impl ConnectionFlood {
    /// Counts a connection from `ip` at `now`, in seconds; false if the address is blocked.
    ///
    /// The connection after the 30th in a window of 300 seconds blocks the
    /// address for 3600 seconds. The first connection after a window ends
    /// starts a new window, at a count of 0.
    pub fn admit(&mut self, ip: IpAddr, now: u64) -> bool {
        if let Some(&since) = self.blocked.get(&ip) {
            if now.saturating_sub(since) < FLOOD_BLOCK {
                return false;
            }
            self.blocked.remove(&ip);
        }
        if self.windows.len() >= FLOOD_MEMORY {
            self.forget(now);
        }
        let Some((count, start)) = self.windows.get_mut(&ip) else {
            self.windows.insert(ip, (1, now));
            return true;
        };
        if now.saturating_sub(*start) > FLOOD_WINDOW {
            *count = 0;
            *start = now;
            return true;
        }
        *count += 1;
        if *count > FLOOD_CONNECTIONS {
            self.windows.remove(&ip);
            self.blocked.insert(ip, now);
            return false;
        }
        true
    }

    /// Drops the windows and blocks that have ended.
    fn forget(&mut self, now: u64) {
        self.windows
            .retain(|_, (_, start)| now.saturating_sub(*start) <= FLOOD_WINDOW);
        self.blocked
            .retain(|_, since| now.saturating_sub(*since) < FLOOD_BLOCK);
    }
}

/// What a request does to a connection's flood count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FloodStep {
    /// The request reached the limit: the user gets a warning.
    Warning,
    /// The request is 4 past the limit: the user gets a final warning.
    FinalWarning,
    /// The request is more than 8 past the limit: the server bans the address.
    Ban,
}

/// The requests that one connection sent in its current window.
#[derive(Debug)]
pub(crate) struct RequestFlood {
    count: u8,
    start: u64,
}

impl RequestFlood {
    /// A count of 0, in a window that starts at `now`, in seconds.
    pub const fn new(now: u64) -> Self {
        Self {
            count: 0,
            start: now,
        }
    }

    /// Counts a message at `now`, against `limit`, the flood protection of the user's class.
    ///
    /// A limit of 0 turns the count off. When the count reaches the limit
    /// 121 seconds or more after the window started, it starts again at 0.
    pub fn count(&mut self, limit: u8, now: u64) -> Option<FloodStep> {
        if limit == 0 {
            return None;
        }
        self.count = self.count.wrapping_add(1);
        if self.count < limit {
            return None;
        }
        if now.saturating_sub(self.start) > REQUEST_WINDOW {
            self.count = 0;
            self.start = now;
            return None;
        }
        let over = u32::from(self.count) - u32::from(limit);
        match over {
            0 => Some(FloodStep::Warning),
            4 => Some(FloodStep::FinalWarning),
            9.. => Some(FloodStep::Ban),
            _ => None,
        }
    }
}

/// Whether the rules ban `ip`, after dropping the rules that expired before `now`.
///
/// The first rule whose pattern matches decides: a deny rule bans and an
/// allow rule does not. 127.0.0.1 is never banned.
pub(crate) fn is_banned(rules: &mut Vec<AddressRule>, ip: IpAddr, now: u64) -> bool {
    rules.retain(|r| r.expires == 0 || r.expires >= now);
    if ip.to_canonical() == IpAddr::V4(Ipv4Addr::LOCALHOST) {
        return false;
    }
    let text = ip.to_canonical().to_string();
    rules
        .iter()
        .find(|r| matches(&r.address, text.as_bytes()))
        .is_some_and(|r| !r.allow())
}

/// Whether `text` matches the pattern of a ban rule.
///
/// `*` matches any run of bytes, `?` any one byte, and `[...]` one byte of
/// a set that may hold ranges such as `0-9`. `\` makes the next byte
/// literal. A pattern with more than 32 `*` matches nothing.
pub(crate) fn matches(pattern: &[u8], text: &[u8]) -> bool {
    pattern.iter().filter(|&&b| b == b'*').count() <= MAX_STARS
        && glob(pattern, text, 0, 0, &mut HashSet::new())
}

/// Whether `text[t..]` matches `pattern[p..]`; `failed` holds the pairs known not to match.
fn glob(
    pattern: &[u8],
    text: &[u8],
    mut p: usize,
    mut t: usize,
    failed: &mut HashSet<(usize, usize)>,
) -> bool {
    let start = (p, t);
    if failed.contains(&start) {
        return false;
    }
    while p < pattern.len() {
        if pattern[p] == b'*' {
            // The rest must match a part of the text that is not empty.
            let found = p + 1 == pattern.len()
                || (t..text.len()).any(|from| glob(pattern, text, p + 1, from, failed));
            if !found {
                failed.insert(start);
            }
            return found;
        }
        let next = match (pattern[p], text.get(t)) {
            (_, None) => None,
            (b'?', Some(_)) => Some(p + 1),
            (b'[', Some(&byte)) => in_set(&pattern[p + 1..], byte).map(|len| p + 1 + len),
            (b'\\', Some(&byte)) => (pattern.get(p + 1) == Some(&byte)).then_some(p + 2),
            (literal, Some(&byte)) => (literal == byte).then_some(p + 1),
        };
        let Some(next) = next else {
            failed.insert(start);
            return false;
        };
        p = next;
        t += 1;
    }
    let matched = t == text.len();
    if !matched {
        failed.insert(start);
    }
    matched
}

/// Whether `byte` is in the set that starts `set`, after its `[`: the length up to and with its `]` if so.
fn in_set(set: &[u8], byte: u8) -> Option<usize> {
    let mut i = 0;
    loop {
        let &first = set.get(i)?;
        if first == b']' {
            return None;
        }
        let (hit, len) = if set.get(i + 1) == Some(&b'-') {
            let &last = set.get(i + 2)?;
            ((first.min(last)..=first.max(last)).contains(&byte), 3)
        } else {
            (first == byte, 1)
        };
        if hit {
            // The set ends at the first `]` after the byte that matched.
            let close = set[i + 1..].iter().position(|&b| b == b']');
            return Some(close.map_or(set.len() + 1, |at| i + 1 + at + 1));
        }
        i += len;
    }
}

/// The smallest share of the total outgoing speed limit that a download gets, in bytes per second.
const MIN_SHARE: u32 = 0x400;

/// How often a limited download gets new budget.
pub(crate) const BUDGET_PERIOD: std::time::Duration = std::time::Duration::from_millis(4000);

/// The speed limit in bytes per second of the downloads of `user`, or 0 for none.
///
/// `total` is the total outgoing speed limit, and `running` the number of
/// downloads that run on the server. A user with Ignore Speed Limits has
/// none. Else the server shares the total limit out equally, and a user gets
/// the share, or the class's limit if that is lower.
pub(crate) fn download_limit(user: &User, total: u32, running: usize) -> u32 {
    if user.can(Privilege::IgnoreSpeedLimits) {
        return 0;
    }
    let own = u32::from(user.speed_limit) << 10;
    if total == 0 {
        return own;
    }
    let running = u32::try_from(running.max(1)).unwrap_or(u32::MAX);
    let share = ((total / running) & !(MIN_SHARE - 1)).max(MIN_SHARE);
    if own == 0 || share < own {
        share
    } else {
        own
    }
}

/// The bytes that a download with `limit` may send in each [`BUDGET_PERIOD`].
pub(crate) const fn download_budget(limit: u32) -> u64 {
    (limit as u64 * BUDGET_PERIOD.as_secs()).next_multiple_of(0x1000)
}

#[cfg(test)]
mod tests {
    use kdx_proto::msg::user::UserId;

    use super::*;

    #[test]
    fn downloads_share_the_total_speed_limit() {
        let mut user = User::new(UserId(1), "127.0.0.1:1".parse().unwrap());
        assert_eq!(download_limit(&user, 0, 1), 0);
        user.speed_limit = 8;
        assert_eq!(download_limit(&user, 0, 1), 0x2000);
        assert_eq!(download_limit(&user, 0x5000, 1), 0x2000);
        assert_eq!(download_limit(&user, 0x5000, 4), 0x1400);
        assert_eq!(download_limit(&user, 0x5000, 100), 0x400);
        user.speed_limit = 0;
        assert_eq!(download_limit(&user, 0x5000, 0), 0x5000);
        assert_eq!(download_limit(&user, 0x5000, 3), 0x1800);
        user.privileges = Privilege::IgnoreSpeedLimits.into();
        assert_eq!(download_limit(&user, 0x5000, 3), 0);
    }

    #[test]
    fn a_budget_is_4_seconds_rounded_up_to_0x1000() {
        assert_eq!(download_budget(0x400), 0x1000);
        assert_eq!(download_budget(1000), 0x1000);
        assert_eq!(download_budget(0x5000), 0x14000);
        assert_eq!(download_budget(0x5001), 0x15000);
    }

    #[test]
    fn the_31st_connection_in_a_window_blocks_the_address_for_an_hour() {
        let ip = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
        let mut flood = ConnectionFlood::default();
        for n in 1..=30 {
            assert!(flood.admit(ip, n), "connection {n}");
        }
        assert!(!flood.admit(ip, 31));
        assert!(!flood.admit(ip, 31 + FLOOD_BLOCK - 1));
        assert!(flood.admit(ip, 31 + FLOOD_BLOCK));
        assert!(flood.admit(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)), 31));
    }

    #[test]
    fn a_new_window_starts_at_zero() {
        let ip = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let mut flood = ConnectionFlood::default();
        assert!(flood.admit(ip, 0));
        assert!(flood.admit(ip, FLOOD_WINDOW + 1));
        for n in 1..=30 {
            assert!(flood.admit(ip, FLOOD_WINDOW + 1), "connection {n}");
        }
        assert!(!flood.admit(ip, FLOOD_WINDOW + 1));
    }

    #[test]
    fn requests_past_the_limit_warn_then_ban() {
        let mut flood = RequestFlood::new(0);
        let steps: Vec<Option<FloodStep>> = (0..30).map(|_| flood.count(20, 10)).collect();
        assert_eq!(steps[18], None);
        assert_eq!(steps[19], Some(FloodStep::Warning));
        assert_eq!(steps[23], Some(FloodStep::FinalWarning));
        assert_eq!(steps[27], None);
        assert_eq!(steps[28], Some(FloodStep::Ban));
        assert_eq!(
            steps.iter().flatten().count(),
            4,
            "warning, final warning, and a ban each time after"
        );
    }

    #[test]
    fn a_slow_client_starts_a_new_request_window() {
        let mut flood = RequestFlood::new(0);
        for _ in 0..19 {
            assert_eq!(flood.count(20, 0), None);
        }
        assert_eq!(flood.count(20, REQUEST_WINDOW + 1), None);
        assert_eq!(flood.count(20, REQUEST_WINDOW + 1), None);
        assert_eq!(flood.count(0, REQUEST_WINDOW + 1), None);
    }

    #[test]
    fn patterns_match_as_the_original_matches_them() {
        assert!(matches(b"10.0.0.1", b"10.0.0.1"));
        assert!(!matches(b"10.0.0.1", b"10.0.0.12"));
        assert!(matches(b"10.0.*", b"10.0.3.4"));
        assert!(matches(b"*.4", b"10.0.3.4"));
        assert!(matches(b"10.?.3.4", b"10.0.3.4"));
        assert!(matches(b"10.[0-2].3.4", b"10.1.3.4"));
        assert!(matches(b"10.[2-0].3.4", b"10.1.3.4"));
        assert!(!matches(b"10.[2-0].3.4", b"10.5.3.4"));
        assert!(matches(b"10.[05].3.4", b"10.5.3.4"));
        assert!(!matches(b"10.[].3.4", b"10.5.3.4"));
        assert!(matches(b"10\\.0.3.4", b"10.0.3.4"));
        assert!(!matches(b"10\\?0.3.4", b"10.0.3.4"));
        assert!(matches(b"10.0.3.4*", b"10.0.3.4"));
        assert!(
            !matches(b"10.0.3.4**", b"10.0.3.4"),
            "a star after the end needs more text"
        );
        assert!(!matches(&[b'*'; 33], b"10.0.3.4"));
        assert!(matches(&[b'*'; 32], b"10.0.3.4"));
        let slow = [&b"*1"[..]; 32].concat();
        assert!(!matches(&slow, b"1111111111111111111111111111111111111112"));
    }

    #[test]
    fn the_first_rule_that_matches_decides() {
        let rule = |address: &[u8], flags, expires| AddressRule {
            expires,
            flags,
            address: address.to_vec(),
            ..AddressRule::default()
        };
        let ip = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
        let mut rules = vec![rule(b"10.0.0.1", 1, 0), rule(b"10.*", 0, 0)];
        assert!(!is_banned(&mut rules, ip, 5));
        assert!(is_banned(
            &mut rules,
            IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2)),
            5
        ));
        let mut rules = vec![rule(b"*", 0, 0)];
        assert!(!is_banned(&mut rules, IpAddr::V4(Ipv4Addr::LOCALHOST), 5));
        let mut rules = vec![rule(b"10.*", 0, 4), rule(b"10.*", 3, 0)];
        assert!(
            !is_banned(&mut rules, ip, 5),
            "the deny rule expired, and bit 0 allows"
        );
        assert_eq!(rules.len(), 1);
    }
}
