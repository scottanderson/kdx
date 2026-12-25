//! One client connection: the handshake, then requests until it closes.

use std::net::SocketAddr;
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
use crate::error::StoreError;
use crate::event::ServerEvent;
use crate::handlers::{self, Ctx, Reply};
use crate::limits::{self, FloodStep, RequestFlood};
use crate::queue::{self, Outgoing};
use crate::state::{SharedState, User};
use crate::Acceptor;

/// The proof status Server 1.620 sends for a failed login.
const LOGIN_FAILED: Status = Status::Other(1);

/// Runs one connection to the end.
pub(crate) async fn serve<S>(state: Arc<SharedState>, stream: S, peer: SocketAddr)
where
    S: AsyncRead + AsyncWrite + Unpin + Send,
{
    let (user_id, rx, full) = match state.connect(peer) {
        Ok(connected) => connected,
        Err(reason) => {
            tracing::info!("{peer}: refused: {reason:?}");
            return;
        }
    };
    let ctx = Ctx::new(&state, user_id, peer);
    let flood = RequestFlood::new(state.seconds());
    let handshake_timeout = state.config().handshake_timeout;
    match timeout(handshake_timeout, login(&ctx, stream)).await {
        Err(_) => tracing::debug!("{peer}: handshake timed out"),
        Ok(None) => {}
        Ok(Some((framed, Login::Account))) => {
            tokio::select! {
                result = run(&ctx, framed, rx, flood) => {
                    if let Err(err) = result {
                        tracing::debug!("{peer}: user {user_id}: {err}");
                    }
                }
                () = full.wait() => tracing::info!("{peer}: user {user_id}: send queue full"),
            }
            ctx.flush_records();
            tracing::info!("{peer}: user {user_id} left");
        }
        Ok(Some((framed, Login::Transfer))) => {
            if let Err(err) = run_transfer(framed, rx).await {
                tracing::debug!("{peer}: transfer {user_id}: {err}");
            }
        }
    }
    state.remove(user_id);
}

type Session<S> = Framed<S, SessionCodec>;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// What a connection logged in as.
enum Login {
    /// An account: a user in the user list.
    Account,
    /// A transfer connection, attached to a user who is logged in.
    Transfer,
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
            tracing::warn!("{peer}: can't read the account: {err}");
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
        Target::Account(found) => {
            let (account, class) = *found;
            log_in(ctx, account, class).await;
            Some((framed, Login::Account))
        }
        Target::Transfer { parent, .. } => {
            if !state.attach(ctx.user_id, parent) {
                return None;
            }
            tracing::info!("{peer}: transfer {} for user {parent}", ctx.user_id);
            Some((framed, Login::Transfer))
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

/// Records the login on the account, and puts the user in the user list.
async fn log_in(ctx: &Ctx<'_>, account: Account, class: Option<AccountClass>) {
    let mut stamped = account.clone();
    stamped.last_login = crate::time::now();
    if let Err(err) = ctx
        .state
        .providers()
        .accounts
        .update(&account.login, stamped)
        .await
    {
        tracing::warn!("{}: can't record the login time: {err}", ctx.peer);
    }
    let Some(before) = ctx.state.user(ctx.user_id) else {
        return;
    };
    let privileges = effective_privileges(class.as_ref(), &account);
    let mut session_key = AccountKey([0; AccountKey::LEN]);
    getrandom::fill(&mut session_key.0).expect("system random source");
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
    let mut shutdown = ctx.state.shutdown_signal();
    let mut txids = random_txids();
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
                        Outgoing::Close => return Ok(()),
                    }
                }
                let (kind, payload) = match reply {
                    None | Some(Ok(Reply::None)) => {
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
                Some(Outgoing::Close) | None => return Ok(()),
            },
            _ = shutdown.changed() => {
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

/// Serves a transfer connection, which no request type uses yet, until it or its user closes.
async fn run_transfer<S>(mut framed: Session<S>, mut rx: queue::Receiver) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    loop {
        tokio::select! {
            frame = framed.next() => match frame {
                None | Some(Err(kdx_codec::Error::Truncated)) => return Ok(()),
                Some(Err(err)) => return Err(err.to_string().into()),
                Some(Ok(_)) => {}
            },
            out = rx.recv() => match out {
                Some(Outgoing::Message(..)) => {}
                Some(Outgoing::Close) | None => return Ok(()),
            },
        }
    }
}

/// The txids of a session's notifications, from a random start.
fn random_txids() -> Txids {
    let mut start = [0; 4];
    getrandom::fill(&mut start).expect("system random source");
    Txids::new(u32::from_be_bytes(start))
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
    use kdx_proto::Story;
    use tokio::net::TcpListener;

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
}
