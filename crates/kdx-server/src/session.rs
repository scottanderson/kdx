//! One client connection: the handshake, then requests until it closes.

use std::net::SocketAddr;
use std::pin::pin;
use std::sync::Arc;
use std::time::SystemTime;

use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use kdx_codec::{Frame, SessionCodec};
use kdx_proto::handshake::{
    Hello, Status, CLIENT_SUB_VERSION, SERVER_SUB_VERSION, SUB_PROTOCOL_KDX,
};
use kdx_proto::msg::admin::{Account, AccountClass, RcvBroadcast};
use kdx_proto::msg::server_info::AddressRule;
use kdx_proto::msg::{Privilege, UserRecord};
use kdx_proto::session::{Header, Incoming, Txids};
use kdx_proto::{AccountKey, MessageType};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::time::timeout;
use tokio_util::codec::Framed;

use crate::account::{account_color, account_with_class, effective_privileges};
use crate::closing::Closing;
use crate::error::{Causes, StoreError};
use crate::event::ServerEvent;
use crate::handlers::{self, Ctx, Reply};
use crate::limits::{self, FloodStep, RequestFlood};
use crate::queue::{self, Outgoing};
use crate::random::random;
use crate::state::{SharedState, User};
use crate::{transfer, Acceptor};

/// The proof status Server 1.620 sends for a failed login.
const LOGIN_FAILED: Status = Status::Other(1);

/// Takes a connection off the user list when dropped, so a session cut short leaves no user.
struct Listed {
    state: Arc<SharedState>,
    user_id: u32,
}

impl Drop for Listed {
    fn drop(&mut self) {
        self.state.remove(self.user_id);
    }
}

/// A connection in the user list that has not started its handshake.
pub(crate) struct Admitted {
    listed: Listed,
    peer: SocketAddr,
    rx: queue::Receiver,
    full: queue::Full,
    closing: Closing,
}

/// Adds a new connection to the user list, or returns `None` if the server refuses it.
pub(crate) fn admit(state: &Arc<SharedState>, peer: SocketAddr) -> Option<Admitted> {
    let peer = SocketAddr::new(peer.ip().to_canonical(), peer.port());
    match state.connect(peer) {
        Ok((user_id, rx, full, closing)) => Some(Admitted {
            listed: Listed {
                state: state.clone(),
                user_id,
            },
            peer,
            rx,
            full,
            closing,
        }),
        Err(reason) => {
            tracing::info!("{peer}: refused: {reason:?}");
            None
        }
    }
}

/// Runs one connection to the end.
pub(crate) async fn serve<S>(stream: S, admitted: Admitted)
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    let Admitted {
        listed,
        peer,
        rx,
        full,
        mut closing,
    } = admitted;
    let user_id = listed.user_id;
    let ctx = Ctx::new(&listed.state, user_id, peer);
    tokio::select! {
        () = connection(&ctx, stream, rx) => {}
        () = full.wait() => tracing::info!("{peer}: user {user_id}: send queue full"),
        () = closing.wait() => tracing::info!("{peer}: user {user_id} did not read in time"),
    }
    ctx.flush_records();
}

/// Logs a connection in and serves it until it closes.
async fn connection<S>(ctx: &Ctx<'_>, stream: S, rx: queue::Receiver)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let Ctx { user_id, peer, .. } = *ctx;
    let flood = RequestFlood::new(ctx.state.seconds());
    let handshake_timeout = ctx.state.config().handshake_timeout;
    match timeout(handshake_timeout, login(ctx, stream)).await {
        Err(_) => tracing::debug!("{peer}: handshake timed out"),
        Ok(None) => {}
        Ok(Some((framed, Login::Account))) => {
            if let Err(err) = run(ctx, framed, rx, flood).await {
                tracing::debug!("{peer}: user {user_id}: {err}");
            }
            tracing::info!("{peer}: user {user_id} left");
        }
        Ok(Some((framed, Login::Transfer { parent }))) => {
            if let Err(err) = transfer::run(ctx.state, user_id, parent, peer, framed, rx).await {
                tracing::debug!("{peer}: transfer {user_id}: {err}");
            }
            tracing::info!("{peer}: transfer {user_id} left");
        }
    }
}

pub(crate) type Session<S> = Framed<S, SessionCodec>;
pub(crate) type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// What a connection logged in as.
enum Login {
    /// An account: a user in the user list.
    Account,
    /// A transfer connection, attached to the user `parent`, who is logged in.
    Transfer { parent: u32 },
}

/// What the login name asks for.
enum Target {
    Account(Box<(Account, Option<AccountClass>)>),
    Transfer { parent: u32, key: AccountKey },
}

/// Runs the handshake, and logs the connection in.
async fn login<S>(ctx: &Ctx<'_>, stream: S) -> Option<(Session<S>, Login)>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let (state, peer) = (ctx.state, ctx.peer);
    let acceptor = Acceptor {
        sub_protocol: SUB_PROTOCOL_KDX,
        sub_version: SERVER_SUB_VERSION,
        table: &state.table,
        reject: Some(LOGIN_FAILED),
    };
    let pending = match acceptor.begin(stream).await {
        Ok(pending) => pending,
        Err(err) => {
            tracing::debug!("{peer}: {err}");
            return None;
        }
    };
    let client = pending.client().clone();
    let name = if client.name.is_empty() {
        b"guest".to_vec()
    } else {
        client.name.clone()
    };
    let target = match refuse(&client) {
        Some(status) => Err(status),
        None => Ok(target(ctx, &name).await.unwrap_or_else(|err| {
            tracing::warn!("{peer}: can't read the account: {}", Causes(&err));
            None
        })),
    };
    let key = match &target {
        Ok(Some(Target::Account(found))) => Ok(Some(AccountKey(found.0.key))),
        Ok(Some(Target::Transfer { key, .. })) => Ok(Some(key.clone())),
        Ok(None) => Ok(None),
        Err(status) => Err(*status),
    };
    let accepted = match pending.finish(key).await {
        Ok(accepted) => accepted,
        Err(err) => {
            tracing::info!("{peer}: {err}");
            state.mark_login_failed(ctx.user_id);
            state.emit(ServerEvent::LoginFailed {
                login: name,
                address: peer,
            });
            return None;
        }
    };
    let key = accepted.key;
    let framed = accepted.framed.map_codec(|_| SessionCodec::server(&key));
    match target.ok().flatten()? {
        Target::Account(_) => log_in(ctx, &name, &key)
            .await
            .then_some((framed, Login::Account)),
        Target::Transfer { parent, .. } => {
            if !state.attach(ctx.user_id, parent) {
                return None;
            }
            tracing::info!("{peer}: transfer {} for user {parent}", ctx.user_id);
            Some((framed, Login::Transfer { parent }))
        }
    }
}

/// The proof status that refuses a client's hello.
fn refuse(client: &Hello) -> Option<Status> {
    if client.sub_protocol != SUB_PROTOCOL_KDX {
        Some(Status::UnknownProtocol)
    } else if client.sub_version < CLIENT_SUB_VERSION {
        Some(Status::TooOld)
    } else if client.sub_version > CLIENT_SUB_VERSION {
        Some(Status::TooNew)
    } else {
        None
    }
}

/// What a login name logs in to, or `None` if it may not log in.
///
/// A name of 0 and a user ID attaches a transfer connection to that user,
/// who must have sent 100 Set Identity, from the same IP address. Any other
/// name is an account, which must have Can Login.
async fn target(ctx: &Ctx<'_>, name: &[u8]) -> std::result::Result<Option<Target>, StoreError> {
    if let [0, id @ ..] = name {
        let user_id = <[u8; 4]>::try_from(id).map_or(0, u32::from_be_bytes);
        let Some(parent) = ctx.state.user(user_id) else {
            return Ok(None);
        };
        let same_host = parent.address.ip() == ctx.peer.ip();
        return Ok(
            (parent.identified && same_host).then_some(Target::Transfer {
                parent: user_id,
                key: parent.session_key,
            }),
        );
    }
    let found = account_with_class(&*ctx.state.providers().accounts, name).await?;
    Ok(found
        .filter(|(account, class)| {
            effective_privileges(class.as_ref(), account).contains(Privilege::CanLogin)
        })
        .map(|found| Target::Account(Box::new(found))))
}

/// Puts the user of account `name` in the user list, and records the login on the account.
///
/// It reads the account again, since a change during the handshake must
/// count. Returns false if the account can't log in any more, or if its key
/// is not `key`, which the client proved.
async fn log_in(ctx: &Ctx<'_>, name: &[u8], key: &AccountKey) -> bool {
    let _changing = ctx.state.changing_accounts.lock().await;
    let (account, class) = match target(ctx, name).await {
        Ok(Some(Target::Account(found))) if found.0.key == key.0 => *found,
        Ok(_) => {
            tracing::info!("{}: the account changed during the login", ctx.peer);
            return false;
        }
        Err(err) => {
            tracing::warn!("{}: can't read the account: {}", ctx.peer, Causes(&err));
            return false;
        }
    };
    let mut session_key = AccountKey(account.key);
    match random::<{ AccountKey::LEN / 2 }>() {
        Ok(half) => session_key.0[AccountKey::LEN / 2..].copy_from_slice(&half),
        Err(err) => {
            tracing::warn!("{}: can't make a session key: {err}", ctx.peer);
            return false;
        }
    }
    let mut stamped = account.clone();
    stamped.last_login = crate::time::now();
    if let Err(err) = ctx
        .state
        .providers()
        .accounts
        .update(&account.login, stamped)
        .await
    {
        tracing::warn!(
            "{}: can't record the login time: {}",
            ctx.peer,
            Causes(&err)
        );
    }
    let Some(before) = ctx.state.user(ctx.user_id) else {
        return false;
    };
    let privileges = effective_privileges(class.as_ref(), &account);
    let record = UserRecord {
        account_color: account_color(class.as_ref(), &account),
        ..before.record
    };
    let login = account.login;
    ctx.state.log_in(User {
        record,
        login: login.clone(),
        class_index: account.class_index,
        privileges,
        session_key,
        flood_limit: class
            .as_ref()
            .map_or(limits::DEFAULT_FLOOD_LIMIT, |c| c.flood_protection),
        speed_limit: class.as_ref().map_or(0, |c| c.speed_limit),
        ..before
    });
    if !privileges.contains(Privilege::UseAnyName) && !account.name.is_empty() {
        ctx.state.set_nick(ctx.user_id, &account.name);
    }
    tracing::info!(
        "{}: user {} logged in as \"{}\"",
        ctx.peer,
        ctx.user_id,
        login.escape_ascii()
    );
    ctx.state.emit(ServerEvent::Connected {
        user_id: ctx.user_id,
        login,
        address: ctx.peer,
    });
    true
}

/// Whether a request of this type counts as activity for the idle time.
fn is_activity(kind: MessageType) -> bool {
    ![
        MessageType::PING,
        MessageType::GET_CONNECTION_MONITOR_INFO,
        MessageType::GET_NEWS_MESSAGE,
    ]
    .contains(&kind)
}

async fn run<S>(
    ctx: &Ctx<'_>,
    mut framed: Session<S>,
    mut rx: queue::Receiver,
    mut flood: RequestFlood,
) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    // A shutdown that ran before this session logged in counts too.
    let mut shutdown = ctx.state.shutdown_signal();
    let mut shutdown = pin!(async move {
        let _ = shutdown.wait_for(|&down| down).await;
    });
    let mut txids = random_txids()?;
    loop {
        tokio::select! {
            frame = framed.next() => {
                let Some(frame) = frame else { return Ok(()) };
                let (header, payload) = match frame {
                    Ok(Frame::Message(header, payload)) => (header, payload),
                    Ok(_) => return Err("transfer data on a session".into()),
                    Err(kdx_codec::Error::Truncated) => return Ok(()),
                    Err(err) => return Err(err.to_string().into()),
                };
                let limit = ctx.user().map_or(limits::DEFAULT_FLOOD_LIMIT, |u| u.flood_limit);
                let warning = match flood.count(limit, ctx.state.seconds()) {
                    None => None,
                    Some(FloodStep::Warning) => Some(ctx.state.providers().policy.flood_warning()),
                    Some(FloodStep::FinalWarning) => Some(ctx.state.providers().policy.flood_final_warning()),
                    Some(FloodStep::Ban) => {
                        ban_flooder(ctx).await;
                        return Ok(());
                    }
                };
                if let Some(text) = warning {
                    let notice = RcvBroadcast {
                        text: text[..text.len().min(0xff)].to_vec(),
                        ..RcvBroadcast::default()
                    };
                    send(&mut framed, txids.next(MessageType::RCV_BROADCAST_MESSAGE), notice.encode().into()).await?;
                }
                let Incoming::Request(request) = header.classify() else {
                    continue;
                };
                if is_activity(request.kind()) {
                    ctx.state.update_user(ctx.user_id, |u| u.active = SystemTime::now());
                }
                let reply = handlers::dispatch(ctx, request.kind(), &payload).await;
                while let Ok(out) = rx.try_recv() {
                    match out {
                        Outgoing::Message(kind, payload) => send(&mut framed, txids.next(kind), payload).await?,
                        Outgoing::Reply(kind, payload) => send(&mut framed, request.reply(kind), payload).await?,
                        Outgoing::Close => return Ok(()),
                    }
                }
                let (kind, payload) = match reply {
                    None | Some(Ok(Reply::None | Reply::Queued)) => {
                        ctx.flush_records();
                        continue;
                    }
                    Some(Ok(Reply::Message(kind, payload))) => (kind, payload),
                    Some(Ok(Reply::Success(value))) => (MessageType::STATUS, handlers::success(value)),
                    Some(Err(refusal)) => (MessageType::STATUS, handlers::error(refusal.0, request.kind())),
                };
                send(&mut framed, request.reply(kind), payload.into()).await?;
                ctx.flush_records();
            }
            out = rx.recv() => match out {
                Some(Outgoing::Message(kind, payload)) => send(&mut framed, txids.next(kind), payload).await?,
                // A request takes the reply it queued before it ends.
                Some(Outgoing::Reply(..)) => {}
                Some(Outgoing::Close) | None => return Ok(()),
            },
            () = &mut shutdown => {
                while let Ok(Outgoing::Message(kind, payload)) = rx.try_recv() {
                    send(&mut framed, txids.next(kind), payload).await?;
                }
                return Ok(());
            }
        }
    }
}

/// Bans the address of a user who went on flooding, for 2 hours.
async fn ban_flooder(ctx: &Ctx<'_>) {
    let Some(user) = ctx.user() else {
        return;
    };
    tracing::info!("{}: user {} banned for flooding", ctx.peer, ctx.user_id);
    let mut address = ctx.peer.ip().to_string().into_bytes();
    address.truncate(0x7f);
    let rule = AddressRule {
        expires: crate::time::now() + FLOOD_BAN_MS,
        address,
        name: user.record.nick,
        comments: ctx.state.providers().policy.flood_ban_comments().to_vec(),
        ..AddressRule::default()
    };
    ctx.state.add_rule(rule).await;
}

/// How long a flood ban lasts: 2 hours, in milliseconds.
const FLOOD_BAN_MS: u64 = 7_200_000;

/// The txids of a session's notifications, from a random start.
pub(crate) fn random_txids() -> std::io::Result<Txids> {
    Ok(Txids::new(u32::from_be_bytes(random()?)))
}

async fn send<S>(framed: &mut Session<S>, header: Header, payload: Bytes) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    framed
        .send(Frame::Message(header, payload))
        .await
        .map_err(|err| err.to_string().into())
}

#[cfg(test)]
mod tests {
    use kdx_client::{Client, Connection, Login};
    use kdx_proto::{MessageType, Story};
    use tokio::net::TcpListener;

    use tokio::time::Instant;

    use crate::closing::GRACE;
    use crate::testing::{self, TestClient};
    use crate::{Providers, Server, ServerConfig};

    #[tokio::test(flavor = "multi_thread")]
    async fn a_transfer_needs_a_user_who_sent_their_identity() {
        let table = kdx_test_tables::table(Story::Kdx);
        let server =
            Server::new(ServerConfig::default(), Providers::kdx(b""), table.clone()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let running = server.clone();
        tokio::spawn(async move { running.run_on(listener).await });
        let guest = Login {
            name: b"guest".to_vec(),
            password: Vec::new(),
        };
        let _quiet = Connection::connect(addr, &guest, &table).await.unwrap();
        let visitor = Client::login(addr, &guest, &Default::default(), table.clone())
            .await
            .unwrap();
        let quiet_id = visitor
            .users
            .iter()
            .map(|u| u.user_id)
            .find(|&id| id != visitor.info.user_id)
            .expect("the quiet connection is in the user list");
        let key = server.state().user(quiet_id).unwrap().session_key;
        assert!(Connection::attach(addr, quiet_id, key.0, &table)
            .await
            .is_err());
    }

    /// Queues more for a client than the stream holds.
    fn fill(server: &Server, client: &TestClient) {
        for n in 0..100_u8 {
            server.state().send_to(
                client.user_id,
                MessageType::RCV_BROADCAST_MESSAGE,
                vec![n; 0x100],
            );
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_client_that_does_not_read_is_closed_after_the_grace() {
        let server = testing::server();
        let client = TestClient::login(&server, b"guest").await;
        fill(&server, &client);
        let start = Instant::now();
        server.state().close(client.user_id);
        client.serving.await.unwrap();
        assert_eq!(start.elapsed(), GRACE);
        assert!(server.state().users().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn a_client_that_does_not_read_does_not_outlive_the_shutdown() {
        let server = testing::server();
        let client = TestClient::login(&server, b"guest").await;
        fill(&server, &client);
        server.state().shutdown();
        client.serving.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn a_client_that_reads_gets_all_that_was_queued_before_the_close() {
        for shutdown in [false, true] {
            let server = testing::server();
            let mut client = TestClient::login(&server, b"guest").await;
            fill(&server, &client);
            if shutdown {
                server.state().shutdown();
            } else {
                server.state().close(client.user_id);
            }
            for n in 0..100 {
                tokio::time::sleep(GRACE / 200).await;
                let (_, payload) = client.recv().await.expect("the message");
                assert_eq!(payload[0], n);
            }
            assert_eq!(client.recv().await, None);
        }
    }
}
