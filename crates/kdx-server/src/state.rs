//! What every session shares: the user list, the chats, the news, the history, and the providers.

use std::net::SocketAddr;
use std::sync::{Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant, SystemTime};

use bytes::Bytes;
use kdx_proto::msg::admin::{AccountClassIndex, HistoryRecord};
use kdx_proto::msg::chat::{ChatId, ChatRecord};
use kdx_proto::msg::server_info::AddressRule;
use kdx_proto::msg::transfer::NotifySpeedLimit;
use kdx_proto::msg::user::{UserDeparted, UserId};
use kdx_proto::msg::{Color, EncodeError, FilePath, Privilege, Privileges, UserRecord};
use kdx_proto::{AccountKey, ChallengeTable, ErrorCode, MessageType};
use tokio::sync::{broadcast, watch};

use crate::closing::{self, Closer, Closing, GRACE};
use crate::config::{ConfigError, ServerConfig};
use crate::error::{Causes, StartError};
use crate::event::ServerEvent;
use crate::files::ActiveUploads;
use crate::history::History;
use crate::limits::{self, ConnectionFlood, Rejection};
use crate::news::Newsgroup;
use crate::providers::Providers;
use crate::queue::{self, Outgoing};

/// A connection in the user list, as the server sees it.
///
/// A connection joins the list when it connects, before its handshake, and
/// leaves it when it closes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct User {
    /// User ID.
    pub user_id: UserId,
    /// The record in the user list; `user_id` and `account_color` are the server's.
    pub record: UserRecord,
    /// Whether the connection passed the handshake.
    pub logged_in: bool,
    /// Whether the user sent 100 Set Identity, so the others got 103 User Joined.
    pub identified: bool,
    /// The account's login.
    pub login: Vec<u8>,
    /// The account's class index, or 0xff before the login.
    pub class_index: AccountClassIndex,
    /// The account's privileges.
    pub privileges: Privileges,
    /// The client's address.
    pub address: SocketAddr,
    /// When the connection opened.
    pub connected: SystemTime,
    /// When the user last sent a request that counts as activity.
    pub active: SystemTime,
    /// The key that transfer connections log in with.
    pub(crate) session_key: AccountKey,
    /// What the client said in 118 about its registration.
    pub registration: Registration,
    /// The flood protection of the account's class: how many requests start the warnings, or 0 for no limit.
    pub flood_limit: u8,
    /// The download speed limit of the account's class in KiB per second, or 0 for none.
    ///
    /// The server's total limit, [`ServerConfig::speed_limit`], is in bytes per second.
    pub speed_limit: u16,
}

/// What a client said in 118 about its registration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Registration {
    /// The client has not sent 118.
    #[default]
    Unknown,
    /// The client says it is registered.
    Registered,
    /// The client says it is not registered.
    Unregistered,
}

impl User {
    /// A connection that has not logged in yet: "unnamed", with a white background.
    pub(crate) fn new(user_id: UserId, address: SocketAddr) -> Self {
        let now = SystemTime::now();
        Self {
            user_id,
            record: UserRecord {
                user_id,
                background_color: Color {
                    r: 0xff,
                    g: 0xff,
                    b: 0xff,
                },
                nick: b"unnamed".to_vec(),
                ..UserRecord::default()
            },
            logged_in: false,
            identified: false,
            login: Vec::new(),
            class_index: AccountClassIndex(0xff),
            privileges: Privileges::NONE,
            address,
            connected: now,
            active: now,
            session_key: AccountKey::from_bytes([0; AccountKey::LEN]),
            registration: Registration::Unknown,
            flood_limit: limits::DEFAULT_FLOOD_LIMIT,
            speed_limit: 0,
        }
    }

    /// Whether the user has `privilege`.
    pub const fn can(&self, privilege: Privilege) -> bool {
        self.privileges.contains(privilege)
    }

    /// The nick in the user list.
    pub fn nick(&self) -> &[u8] {
        &self.record.nick
    }

    /// Whether the user's class is in `classes`, a bitmap with class 0 in the top bit.
    ///
    /// The class index wraps at 32.
    pub const fn in_classes(&self, classes: u32) -> bool {
        classes & (0x8000_0000 >> (self.class_index.0 & 0x1f)) != 0
    }

    /// Whether the user's class is in `classes`, or the user has Override.
    pub const fn allowed_by_classes(&self, classes: u32) -> bool {
        self.can(Privilege::Override) || self.in_classes(classes)
    }
}

#[derive(Debug)]
struct Entry {
    user: User,
    tx: queue::Sender,
    closer: Closer,
    /// The transfer connections attached to this user.
    transfers: Vec<Transfer>,
    /// Whether the user opened the connection monitor with 140 Open Connection Monitor.
    monitoring: bool,
    /// Whether the connection failed its handshake.
    login_failed: bool,
}

#[derive(Debug)]
struct Transfer {
    user_id: UserId,
    tx: queue::Sender,
    closer: Closer,
    /// The transfer connection's address.
    address: SocketAddr,
    /// When the transfer connection opened.
    connected: SystemTime,
    /// The request that the running transfer serves.
    request: Option<MessageType>,
    /// The running transfer's file; the root when none runs.
    path: FilePath,
    /// The last transfer's progress, which stays after it ends.
    progress: Progress,
    /// The last speed limit of a download on the connection, in bytes per second; it stays after the download ends.
    speed_limit: u32,
}

impl Transfer {
    fn is_download(&self) -> bool {
        self.request == Some(MessageType::DOWNLOAD_FILE)
    }

    fn view(&self, seconds: u64) -> TransferView {
        let Progress {
            done,
            total,
            resumed,
            started,
        } = self.progress;
        let elapsed = seconds.saturating_sub(started);
        let rate = done
            .saturating_sub(resumed)
            .checked_div(elapsed)
            .map_or(0, |rate| rate as u32); // Server 1.620 keeps the low 32 bits.
        let left = total.wrapping_sub(done);
        TransferView {
            transfer_id: self.user_id.0,
            address: self.address,
            connected: self.connected,
            request: self.request,
            path: self.path.clone(),
            done,
            total,
            rate,
            seconds_left: left.checked_div(u64::from(rate)).map_or(0, |s| s as u32),
            speed_limit: self.speed_limit,
        }
    }
}

/// How far a transfer got, in bytes of both forks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Progress {
    /// Bytes moved, counting those before the resume point.
    pub done: u64,
    /// Bytes in all.
    pub total: u64,
    /// Bytes before the resume point.
    pub resumed: u64,
    /// When the transfer started, in [`SharedState::seconds`].
    pub started: u64,
}

/// A transfer connection as 143 Connection Monitor Info and 153 User Info show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TransferView {
    /// The transfer connection's user ID.
    pub transfer_id: u32,
    pub address: SocketAddr,
    pub connected: SystemTime,
    /// The request that the running transfer serves.
    pub request: Option<MessageType>,
    pub path: FilePath,
    pub done: u64,
    pub total: u64,
    /// Bytes per second since the start, not counting the bytes before the resume point.
    pub rate: u32,
    pub seconds_left: u32,
    pub speed_limit: u32,
}

/// A chat, from the chat list or private, with what lasts only while the server runs.
#[derive(Debug, Clone, Default)]
pub(crate) struct Room {
    /// The chat's record; flag bit 0 marks a private chat.
    pub record: ChatRecord,
    /// The members' user IDs, in the order they joined.
    pub members: Vec<UserId>,
    /// The topic.
    pub topic: Vec<u8>,
    /// The nick of the user who set the topic.
    pub topic_setter: Vec<u8>,
    /// When the topic was set, as a KDX time.
    pub time: u64,
}

impl Room {
    /// Whether only invited users can join the chat.
    pub const fn is_private(&self) -> bool {
        self.record.flags & ChatRecord::PRIVATE != 0
    }
}

#[derive(Debug, Default)]
pub(crate) struct Inner {
    next_user_id: u16,
    /// The user list, in the order the connections arrived.
    users: Vec<Entry>,
    /// The chats, in the order they were made.
    pub rooms: Vec<Room>,
    /// The number in the name of the last private chat, from 1 to 999.
    pub private_chat_number: u16,
    /// The newsgroups, in list order.
    pub newsgroups: Vec<Newsgroup>,
    /// The folder access items, in list order.
    pub folder_access: Vec<kdx_proto::msg::admin::FolderAccess>,
    /// The server history.
    pub history: History,
    /// The connections from each address, for the flood block.
    flood: ConnectionFlood,
    /// The mode of a pending 174 Shutdown Server, or 0.
    pub shutdown_mode: u8,
}

impl Inner {
    /// The connections from `ip`, with their transfer connections.
    fn connections_from(&self, ip: std::net::IpAddr) -> usize {
        self.users
            .iter()
            .filter(|e| e.user.address.ip() == ip)
            .map(|e| 1 + e.transfers.len())
            .sum()
    }

    fn entry(&self, user_id: UserId) -> Option<&Entry> {
        self.users.iter().find(|e| e.user.user_id == user_id)
    }

    fn entry_mut(&mut self, user_id: UserId) -> Option<&mut Entry> {
        self.users.iter_mut().find(|e| e.user.user_id == user_id)
    }

    /// `wanted` made fit for the user list, and unique among the users other than `user_id`.
    ///
    /// The nick is cut to 0x3f bytes and filtered, and becomes "unnamed" if
    /// nothing is left. If another user has it, a number from 2 to 99 goes
    /// after its first 0x3d bytes, counted before the filter.
    fn unique_nick(&self, user_id: UserId, wanted: &[u8]) -> Vec<u8> {
        let wanted = &wanted[..wanted.len().min(0x3f)];
        let mut nick = crate::text::filter(wanted, 0xff);
        if nick.is_empty() {
            nick = b"unnamed".to_vec();
        }
        let base = wanted.len().min(0x3d).min(nick.len());
        let taken = |nick: &[u8]| {
            self.users
                .iter()
                .any(|e| e.user.user_id != user_id && e.user.record.nick == nick)
        };
        for n in 2..=99 {
            if !taken(&nick) {
                break;
            }
            nick.truncate(base);
            nick.extend_from_slice(n.to_string().as_bytes());
        }
        nick
    }

    /// Queues `out` for one user; one who has not logged in loses it.
    fn queue(&self, user_id: UserId, out: Outgoing) {
        if let Some(entry) = self.entry(user_id).filter(|e| e.user.logged_in) {
            entry.tx.send(out);
        }
    }

    /// Queues a notification for one user, before the state can change again.
    pub fn notify(&self, user_id: UserId, kind: MessageType, payload: impl Into<Bytes>) {
        self.queue(user_id, Outgoing::Message(kind, payload.into()));
    }

    /// Queues the reply to the request that `user_id` runs, before the state can change again.
    pub fn reply(&self, user_id: UserId, kind: MessageType, payload: impl Into<Bytes>) {
        self.queue(user_id, Outgoing::Reply(kind, payload.into()));
    }

    /// The chat with `chat_id`.
    pub fn room(&self, chat_id: ChatId) -> Option<&Room> {
        self.rooms.iter().find(|r| r.record.chat_id == chat_id)
    }

    /// The chat with `chat_id`, to change.
    pub fn room_mut(&mut self, chat_id: ChatId) -> Option<&mut Room> {
        self.rooms.iter_mut().find(|r| r.record.chat_id == chat_id)
    }

    /// The records of the chats in the chat list, for the chat provider.
    pub fn listed_chats(&self) -> Vec<ChatRecord> {
        self.rooms
            .iter()
            .filter(|r| !r.is_private())
            .map(|r| r.record.clone())
            .collect()
    }

    /// Takes `user_id` out of every chat, and deletes the private chats that this leaves empty.
    fn leave_all(&mut self, user_id: UserId) {
        self.rooms.retain_mut(|room| {
            let before = room.members.len();
            room.members.retain(|&m| m != user_id);
            let left = room.members.len() < before;
            !(left && room.is_private() && room.members.is_empty())
        });
    }

    fn in_use(&self, user_id: UserId) -> bool {
        self.users
            .iter()
            .any(|e| e.user.user_id == user_id || e.transfers.iter().any(|t| t.user_id == user_id))
    }
}

/// The state that all sessions of a server share.
///
/// An application reaches it through [`Server::state`](crate::Server::state)
/// to list users, follow events, change the settings, and shut the server
/// down.
pub struct SharedState {
    config: RwLock<ServerConfig>,
    providers: Providers,
    /// Held from reading an account to writing it, so one change does not undo another.
    pub(crate) changing_accounts: tokio::sync::Mutex<()>,
    pub(crate) uploads: ActiveUploads,
    pub(crate) table: ChallengeTable,
    inner: Mutex<Inner>,
    events: broadcast::Sender<ServerEvent>,
    started: SystemTime,
    clock: Instant,
    closing: watch::Sender<bool>,
    shutdown: watch::Sender<bool>,
    /// Held from a snapshot of records to the end of its save, so the providers get the snapshots in order.
    pub(crate) saving: tokio::sync::Mutex<()>,
}

impl std::fmt::Debug for SharedState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedState")
            .field("config", &self.config())
            .field("started", &self.started)
            .finish_non_exhaustive()
    }
}

impl SharedState {
    pub(crate) fn new(
        config: ServerConfig,
        providers: Providers,
        table: ChallengeTable,
    ) -> Result<Self, StartError> {
        let config = providers.settings.load(config)?;
        config.check()?;
        let started = SystemTime::now();
        let newsgroups = providers.news.groups()?;
        let mut folder_access = providers.folder_access.items()?;
        folder_access.sort_by(|a, b| crate::folder_access::order(&a.name, &b.name));
        let rooms = providers
            .chats
            .chats()?
            .into_iter()
            .map(|record| Room {
                time: if record.chat_id == ChatId::PUBLIC {
                    crate::time::kdx_time(started)
                } else {
                    0
                },
                record,
                ..Room::default()
            })
            .collect();
        let state = Self {
            config: RwLock::new(config),
            providers,
            changing_accounts: tokio::sync::Mutex::new(()),
            uploads: ActiveUploads::default(),
            table,
            inner: Mutex::new(Inner {
                rooms,
                newsgroups,
                folder_access,
                ..Inner::default()
            }),
            events: broadcast::channel(256).0,
            started,
            clock: Instant::now(),
            closing: watch::channel(false).0,
            shutdown: watch::channel(false).0,
            saving: tokio::sync::Mutex::new(()),
        };
        let server = User {
            record: UserRecord::default(),
            class_index: AccountClassIndex(0),
            ..User::new(UserId(0), SocketAddr::from(([0, 0, 0, 0], 0)))
        };
        state.record_about(&server, MessageType::HISTORY_SERVER_STARTED, &[]);
        Ok(state)
    }

    /// The current settings.
    pub fn config(&self) -> ServerConfig {
        self.config
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Replaces the settings; new logins and running downloads see them at once.
    ///
    /// Refuses settings whose name, description, or address is longer than
    /// its limit, so that every login still gets 105 Server Info.
    pub fn set_config(&self, config: ServerConfig) -> Result<(), ConfigError> {
        config.check()?;
        *self.config.write().unwrap_or_else(|e| e.into_inner()) = config;
        self.apply_speed_limits(None);
        Ok(())
    }

    /// Changes the settings in place, and returns them as changed.
    pub(crate) fn update_config(&self, change: impl FnOnce(&mut ServerConfig)) -> ServerConfig {
        let mut config = self.config.write().unwrap_or_else(|e| e.into_inner());
        change(&mut config);
        config.clone()
    }

    /// The providers.
    pub const fn providers(&self) -> &Providers {
        &self.providers
    }

    /// When the server started.
    pub const fn started(&self) -> SystemTime {
        self.started
    }

    /// A receiver for the events from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<ServerEvent> {
        self.events.subscribe()
    }

    /// The user list, in the order the connections arrived.
    pub fn users(&self) -> Vec<User> {
        self.lock().users.iter().map(|e| e.user.clone()).collect()
    }

    /// One user.
    pub fn user(&self, user_id: UserId) -> Option<User> {
        self.lock().entry(user_id).map(|e| e.user.clone())
    }

    /// Closes every connection and makes [`Server::run`](crate::Server::run) return.
    ///
    /// Clients get 5 seconds to read what is queued for them.
    pub fn shutdown(&self) {
        // A connection that the list lacks here sees the shutdown when it joins the list.
        self.closing.send_replace(true);
        self.shutdown.send_replace(true);
        let ids: Vec<UserId> = self.lock().users.iter().map(|e| e.user.user_id).collect();
        for id in ids {
            self.close(id);
        }
    }

    /// Stops taking new connections; the server goes on serving the users it has.
    pub fn stop_listening(&self) {
        self.closing.send_replace(true);
    }

    /// Whether [`Self::shutdown`] ran.
    pub fn is_shutting_down(&self) -> bool {
        *self.shutdown.borrow()
    }

    pub(crate) fn shutdown_signal(&self) -> watch::Receiver<bool> {
        self.shutdown.subscribe()
    }

    pub(crate) fn closing_signal(&self) -> watch::Receiver<bool> {
        self.closing.subscribe()
    }

    pub(crate) fn emit(&self, event: ServerEvent) {
        let _ = self.events.send(event);
    }

    pub(crate) fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Adds a new connection to the user list, and returns its ID, queue, and deadline.
    ///
    /// IDs count up from 1 as 16-bit numbers, and skip the ones in use.
    ///
    /// The server refuses the connection if its address is flooding, already
    /// has 6 connections, or is banned, in that order.
    pub(crate) fn connect(
        &self,
        address: SocketAddr,
    ) -> Result<(UserId, queue::Receiver, queue::Full, Closing), Rejection> {
        let mut inner = self.lock();
        let ip = address.ip();
        let refused = if !inner.flood.admit(ip, self.seconds()) {
            Some(Rejection::Flooding)
        } else if inner.connections_from(ip) >= limits::MAX_CONNECTIONS_PER_ADDRESS {
            Some(Rejection::TooManyConnections)
        } else if limits::is_banned(
            &mut self
                .config
                .write()
                .unwrap_or_else(|e| e.into_inner())
                .address_rules,
            ip,
            crate::time::now(),
        ) {
            Some(Rejection::Banned)
        } else {
            None
        };
        if let Some(reason) = refused {
            drop(inner);
            self.emit(ServerEvent::Rejected { address, reason });
            return Err(reason);
        }
        let (tx, rx, full) = queue::channel();
        let (closer, closing) = closing::channel();
        let user_id = loop {
            inner.next_user_id = inner.next_user_id.wrapping_add(1).max(1);
            let id = UserId(u32::from(inner.next_user_id));
            if !inner.in_use(id) {
                break id;
            }
        };
        let mut user = User::new(user_id, address);
        user.record.nick = inner.unique_nick(user_id, b"unnamed");
        if self.is_shutting_down() {
            closer.close_within(GRACE);
        }
        inner.users.push(Entry {
            user,
            tx,
            closer,
            transfers: Vec::new(),
            monitoring: false,
            login_failed: false,
        });
        Ok((user_id, rx, full, closing))
    }

    /// Seconds since the server started, for the flood limits.
    pub(crate) fn seconds(&self) -> u64 {
        self.clock.elapsed().as_secs()
    }

    /// Adds `rule` to the end of the address rules, and keeps the settings.
    pub(crate) async fn add_rule(&self, rule: AddressRule) {
        let _saving = self.saving.lock().await;
        let config = self.update_config(|c| c.address_rules.push(rule));
        if let Err(err) = self.providers.settings.save(&config).await {
            tracing::warn!("can't keep the new address rule: {}", Causes(&err));
        }
    }

    /// Marks a connection as logged in, with the account's details in `user`.
    pub(crate) fn log_in(&self, user: User) {
        if let Some(entry) = self.lock().entry_mut(user.user_id) {
            entry.user = User {
                logged_in: true,
                ..user
            };
        }
    }

    /// Moves connection `user_id` out of the user list, to be a transfer connection of `parent`.
    ///
    /// Returns false if either has gone.
    pub(crate) fn attach(&self, user_id: UserId, parent: UserId) -> bool {
        let mut inner = self.lock();
        let Some(at) = inner.users.iter().position(|e| e.user.user_id == user_id) else {
            return false;
        };
        if inner.entry(parent).is_none() {
            return false;
        }
        let entry = inner.users.remove(at);
        let parent = inner.entry_mut(parent).expect("checked above");
        parent.transfers.push(Transfer {
            user_id,
            tx: entry.tx,
            closer: entry.closer,
            address: entry.user.address,
            connected: entry.user.connected,
            request: None,
            path: FilePath::default(),
            progress: Progress::default(),
            speed_limit: 0,
        });
        true
    }

    /// Marks a download of `path` as running on transfer connection `user_id` of `parent`.
    ///
    /// With `alone`, it fails if another transfer connection of `parent` is downloading.
    pub(crate) fn start_download(
        &self,
        parent: UserId,
        user_id: UserId,
        alone: bool,
        path: &FilePath,
        progress: Progress,
    ) -> bool {
        let seconds = self.seconds();
        let mut inner = self.lock();
        let Some(entry) = inner.entry_mut(parent) else {
            return false;
        };
        if alone && entry.transfers.iter().any(Transfer::is_download) {
            return false;
        }
        let Some(transfer) = entry.transfers.iter_mut().find(|t| t.user_id == user_id) else {
            return false;
        };
        transfer.request = Some(MessageType::DOWNLOAD_FILE);
        transfer.path = path.clone();
        transfer.progress = Progress {
            started: seconds,
            ..progress
        };
        true
    }

    /// Marks an upload of `path` as running on transfer connection `user_id`.
    pub(crate) fn start_upload(&self, user_id: UserId, path: &FilePath, progress: Progress) {
        let seconds = self.seconds();
        self.update_transfer(user_id, |transfer| {
            transfer.request = Some(MessageType::UPLOAD_FILE);
            transfer.path = path.clone();
            transfer.progress = Progress {
                started: seconds,
                ..progress
            };
        });
    }

    /// Counts `len` more bytes moved by the transfer on transfer connection `user_id`.
    pub(crate) fn add_progress(&self, user_id: UserId, len: u64) {
        self.update_transfer(user_id, |transfer| {
            transfer.progress.done = transfer.progress.done.saturating_add(len);
        });
    }

    /// Marks the transfer on transfer connection `user_id` as ended; its progress stays.
    pub(crate) fn end_transfer(&self, user_id: UserId) {
        self.update_transfer(user_id, |transfer| {
            transfer.request = None;
            transfer.path = FilePath::default();
        });
    }

    fn update_transfer(&self, user_id: UserId, change: impl FnOnce(&mut Transfer)) {
        let mut inner = self.lock();
        let found = inner
            .users
            .iter_mut()
            .flat_map(|e| &mut e.transfers)
            .find(|t| t.user_id == user_id);
        if let Some(transfer) = found {
            change(transfer);
        }
    }

    /// The transfer connections of `parent`, in the order they attached.
    pub(crate) fn transfers(&self, parent: UserId) -> Vec<TransferView> {
        let seconds = self.seconds();
        self.lock().entry(parent).map_or_else(Vec::new, |entry| {
            entry.transfers.iter().map(|t| t.view(seconds)).collect()
        })
    }

    /// Each user in the list with its transfer connections.
    pub(crate) fn users_with_transfers(&self) -> Vec<(User, Vec<TransferView>)> {
        let seconds = self.seconds();
        self.lock()
            .users
            .iter()
            .map(|e| {
                let transfers = e.transfers.iter().map(|t| t.view(seconds)).collect();
                (e.user.clone(), transfers)
            })
            .collect()
    }

    /// The speed limit of the download on transfer connection `user_id`, or 0 for none.
    pub(crate) fn download_limit(&self, user_id: UserId) -> u32 {
        self.lock()
            .users
            .iter()
            .flat_map(|e| &e.transfers)
            .find(|t| t.user_id == user_id && t.is_download())
            .map_or(0, |t| t.speed_limit)
    }

    /// Sets the speed limit of the running downloads of `parent`, or of every user,
    /// and sends 419 Notify Speed Limit to each user whose limit changed.
    pub(crate) fn apply_speed_limits(&self, parent: Option<UserId>) {
        let mut inner = self.lock();
        // Read under the lock, so that a call with an older total cannot come last.
        let total = self.config().speed_limit;
        let running = inner
            .users
            .iter()
            .flat_map(|e| &e.transfers)
            .filter(|t| t.is_download())
            .count();
        let mut changed = Vec::new();
        for entry in &mut inner.users {
            if parent.is_some_and(|p| p != entry.user.user_id) {
                continue;
            }
            let limit = limits::download_limit(&entry.user, total, running);
            let mut differs = false;
            for download in entry.transfers.iter_mut().filter(|t| t.is_download()) {
                differs |= download.speed_limit != limit;
                download.speed_limit = limit;
            }
            if differs {
                changed.push((entry.user.user_id, limit));
            }
        }
        for (user_id, limit) in changed {
            let notice = NotifySpeedLimit {
                bytes_per_second: limit,
            };
            inner.notify(
                user_id,
                MessageType::NOTIFY_SPEED_LIMIT,
                notice.encode().to_vec(),
            );
        }
    }

    /// Removes a connection when it closes.
    ///
    /// A connection in the user list leaves its chats without 206 Chat User
    /// Departed and leaves the history. The history records 185 Disconnected,
    /// or 191 Login Failed after a failed handshake. The connection takes its
    /// transfer connections with it, and the others get 104 User Departed.
    /// When the last connection closes during a shutdown, the server stops at once.
    /// A connection in its handshake counts, and an attached transfer connection does not.
    pub(crate) fn remove(&self, user_id: UserId) {
        let mut inner = self.lock();
        if let Some(at) = inner.users.iter().position(|e| e.user.user_id == user_id) {
            let entry = inner.users.remove(at);
            inner.leave_all(user_id);
            inner.history.members.retain(|&m| m != user_id);
            let last_out = inner.shutdown_mode != 0 && inner.users.is_empty();
            drop(inner);
            let kind = if entry.login_failed {
                MessageType::HISTORY_LOGIN_FAILED
            } else {
                MessageType::HISTORY_DISCONNECTED
            };
            let address = entry.user.address.to_string().into_bytes();
            self.record_about(&entry.user, kind, &address);
            for transfer in entry.transfers {
                transfer.tx.send(Outgoing::Close);
                transfer.closer.close_within(GRACE);
            }
            let departed = UserDeparted {
                user_id,
                kind: 7,
                ..UserDeparted::default()
            };
            self.send_all(MessageType::USER_DEPARTED, &departed.encode(), None);
            self.emit(ServerEvent::Disconnected { user_id });
            if last_out {
                self.shutdown();
            }
            return;
        }
        for entry in &mut inner.users {
            entry.transfers.retain(|t| t.user_id != user_id);
        }
    }

    /// Marks a connection whose handshake failed, for the history.
    pub(crate) fn mark_login_failed(&self, user_id: UserId) {
        if let Some(entry) = self.lock().entry_mut(user_id) {
            entry.login_failed = true;
        }
    }

    /// Opens or closes a user's connection monitor; returns whether that changed it.
    pub(crate) fn set_monitoring(&self, user_id: UserId, open: bool) -> bool {
        let mut inner = self.lock();
        match inner.entry_mut(user_id) {
            Some(entry) if entry.monitoring != open => {
                entry.monitoring = open;
                true
            }
            _ => false,
        }
    }

    /// Whether a user has the connection monitor open.
    pub(crate) fn is_monitoring(&self, user_id: UserId) -> bool {
        self.lock().entry(user_id).is_some_and(|e| e.monitoring)
    }

    /// Adds a history record about `user_id`, with `detail`; see [`Self::record_about`].
    pub(crate) fn record(&self, user_id: UserId, kind: MessageType, detail: &[u8]) {
        if let Some(user) = self.user(user_id) {
            self.record_about(&user, kind, detail);
        }
    }

    /// Adds a history record about `user`, and sends it to the users who joined the history.
    ///
    /// The detail is cut to 0xff bytes. User 0 is the server, with no address.
    pub(crate) fn record_about(&self, user: &User, kind: MessageType, detail: &[u8]) {
        self.record_about_at(user, kind, detail, kdx_proto::msg::FilePath::default());
    }

    /// Adds a history record about `user` and the file path `path`; see [`Self::record_about`].
    pub(crate) fn record_about_at(
        &self,
        user: &User,
        kind: MessageType,
        detail: &[u8],
        path: kdx_proto::msg::FilePath,
    ) {
        let record = HistoryRecord {
            time: crate::time::now(),
            kind,
            user_id: user.user_id,
            error_code: ErrorCode(0),
            ignored_14: [0; 0x2e],
            ignored_44: 0,
            class_index: user.class_index,
            address: if user.user_id == UserId(0) {
                Vec::new()
            } else {
                user.address.to_string().into_bytes()
            },
            nick: user.record.nick.clone(),
            login: user.login.clone(),
            detail: detail[..detail.len().min(0xff)].to_vec(),
            ignored_4a: Vec::new(),
            ignored_4b: Vec::new(),
            path,
            padding: Vec::new(),
        };
        let mut inner = self.lock();
        inner.history.push(record.clone());
        if let Ok(payload) = record.encode_added() {
            let payload = Bytes::from(payload);
            for &member in &inner.history.members {
                if let Some(entry) = inner.entry(member) {
                    entry.tx.send(Outgoing::Message(
                        MessageType::SERVER_HISTORY_ADDED,
                        payload.clone(),
                    ));
                }
            }
        }
        drop(inner);
        self.emit(ServerEvent::Recorded {
            record: Box::new(record),
        });
    }

    /// Gives a user the nick `wanted`, made unique; see [`Inner::unique_nick`].
    pub(crate) fn set_nick(&self, user_id: UserId, wanted: &[u8]) {
        let mut inner = self.lock();
        let nick = inner.unique_nick(user_id, wanted);
        if let Some(entry) = inner.entry_mut(user_id) {
            entry.user.record.nick = nick;
        }
    }

    pub(crate) fn update_user(
        &self,
        user_id: UserId,
        change: impl FnOnce(&mut User),
    ) -> Option<User> {
        let mut inner = self.lock();
        let entry = inner.entry_mut(user_id)?;
        change(&mut entry.user);
        Some(entry.user.clone())
    }

    /// Sends a notification to one user; one who has not logged in loses it.
    pub(crate) fn send_to(&self, user_id: UserId, kind: MessageType, payload: impl Into<Bytes>) {
        self.lock().notify(user_id, kind, payload);
    }

    /// Sends a notification to each user in `user_ids`; one who has not logged in loses it.
    pub(crate) fn send_each(&self, user_ids: &[UserId], kind: MessageType, payload: &[u8]) {
        let payload = Bytes::copy_from_slice(payload);
        let inner = self.lock();
        for &user_id in user_ids {
            inner.notify(user_id, kind, payload.clone());
        }
    }

    /// Sends a notification to every user who has logged in, except `except`.
    pub(crate) fn send_all(&self, kind: MessageType, payload: &[u8], except: Option<UserId>) {
        self.send_where(kind, payload, |u| Some(u.user_id) != except);
    }

    /// Sends a notification to every user who has logged in and for whom `filter` holds.
    pub(crate) fn send_where(
        &self,
        kind: MessageType,
        payload: &[u8],
        filter: impl Fn(&User) -> bool,
    ) {
        let payload = Bytes::copy_from_slice(payload);
        let inner = self.lock();
        for entry in &inner.users {
            if entry.user.logged_in && filter(&entry.user) {
                entry.tx.send(Outgoing::Message(kind, payload.clone()));
            }
        }
    }

    /// Closes a connection after what is queued, or after [`GRACE`] if its client doesn't read.
    pub(crate) fn close(&self, user_id: UserId) {
        if let Some(entry) = self.lock().entry(user_id) {
            entry.tx.send(Outgoing::Close);
            entry.closer.close_within(GRACE);
        }
    }

    /// Closes a connection at once, and loses what is queued.
    pub(crate) fn drop_connection(&self, user_id: UserId) {
        if let Some(entry) = self.lock().entry(user_id) {
            entry.closer.close_within(Duration::ZERO);
        }
    }

    /// Sends 101 User List to one user.
    ///
    /// It is queued before the list can change again, so a later change reaches the user after it.
    pub(crate) fn send_user_list(&self, user_id: UserId) -> Result<(), EncodeError> {
        let inner = self.lock();
        let records: Vec<UserRecord> = inner.users.iter().map(|e| e.user.record.clone()).collect();
        let list = UserRecord::encode_list(&records)?;
        inner.notify(user_id, MessageType::USER_LIST, list);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_nicks(nicks: &[&[u8]]) -> Inner {
        let address = SocketAddr::from(([127, 0, 0, 1], 1));
        let mut inner = Inner::default();
        for (n, nick) in nicks.iter().enumerate() {
            let mut user = User::new(UserId(n as u32 + 1), address);
            user.record.nick = nick.to_vec();
            inner.users.push(Entry {
                user,
                tx: queue::channel().0,
                closer: closing::channel().0,
                transfers: Vec::new(),
                monitoring: false,
                login_failed: false,
            });
        }
        inner
    }

    #[test]
    fn a_message_before_the_login_is_lost() {
        let table = ChallengeTable::default();
        let state = SharedState::new(ServerConfig::default(), Providers::kdx(b""), table).unwrap();
        let (user_id, mut rx, ..) = state
            .connect(SocketAddr::from(([127, 0, 0, 1], 1)))
            .unwrap();
        state.send_to(user_id, MessageType::PING, Vec::new());
        state.send_each(&[user_id], MessageType::PING, &[]);
        assert!(rx.try_recv().is_err());
        state.log_in(state.user(user_id).unwrap());
        state.send_to(user_id, MessageType::PING, Vec::new());
        assert!(matches!(
            rx.try_recv(),
            Ok(Outgoing::Message(MessageType::PING, _))
        ));
    }

    #[test]
    fn a_user_list_has_no_user_whose_departure_came_first() {
        let table = ChallengeTable::default();
        let state = SharedState::new(ServerConfig::default(), Providers::kdx(b""), table).unwrap();
        // Each connection comes from its own address, so that no limit refuses it.
        let connect = |n: u16| {
            let [high, low] = n.to_be_bytes();
            let address = SocketAddr::from(([10, 0, high, low], 1));
            state.connect(address).unwrap()
        };
        let (reader, mut rx, ..) = connect(0);
        state.log_in(state.user(reader).unwrap());
        let mut departed = Vec::new();
        let mut read = || {
            while let Ok(Outgoing::Message(kind, payload)) = rx.try_recv() {
                if kind == MessageType::USER_DEPARTED {
                    departed.push(UserDeparted::decode(&payload).unwrap().user_id);
                } else {
                    let users = UserRecord::decode_list(&payload).unwrap();
                    assert!(users.iter().all(|u| !departed.contains(&u.user_id)));
                }
            }
        };
        std::thread::scope(|s| {
            let leaving = s.spawn(|| {
                for n in 1..=500 {
                    let (user_id, ..) = connect(n);
                    state.remove(user_id);
                }
            });
            while !leaving.is_finished() {
                state.send_user_list(reader).unwrap();
                read();
            }
        });
        read();
        assert_eq!(departed.len(), 500);
    }

    #[test]
    fn a_departure_deletes_only_the_private_chats_it_empties() {
        let private = |chat_id, members: &[u32]| Room {
            record: ChatRecord {
                chat_id: ChatId(chat_id),
                flags: ChatRecord::PRIVATE,
                ..ChatRecord::default()
            },
            members: members.iter().copied().map(UserId).collect(),
            ..Room::default()
        };
        let mut inner = Inner {
            rooms: vec![private(2, &[1]), private(3, &[1, 5]), private(4, &[])],
            ..Inner::default()
        };
        inner.leave_all(UserId(1));
        let left: Vec<_> = inner.rooms.iter().map(|r| r.record.chat_id).collect();
        assert_eq!(left, [ChatId(3), ChatId(4)]);
    }

    #[test]
    fn a_nick_is_cleaned_and_made_unique() {
        let inner = with_nicks(&[b"bob", b"bob2", b"unnamed"]);
        assert_eq!(inner.unique_nick(UserId(9), b"b\to\r\nb"), b"bob3");
        assert_eq!(
            inner.unique_nick(UserId(1), b"bob"),
            b"bob",
            "a user does not clash with itself"
        );
        assert_eq!(inner.unique_nick(UserId(9), b"\r\n"), b"un2");
        assert_eq!(inner.unique_nick(UserId(9), b"caf\xc3"), b"caf");
        assert_eq!(inner.unique_nick(UserId(9), &[b'x'; 0x50]), [b'x'; 0x3f]);
    }

    #[test]
    fn the_number_replaces_the_end_of_a_long_nick() {
        let long = [b'x'; 0x3f];
        let inner = with_nicks(&[&long]);
        let mut expected = vec![b'x'; 0x3d];
        expected.push(b'2');
        assert_eq!(inner.unique_nick(UserId(9), &long), expected);
    }
}
