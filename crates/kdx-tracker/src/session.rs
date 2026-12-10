//! One browsing connection: the handshake, then requests until it closes or idles out.

use std::net::SocketAddr;
use std::time::Duration;

use anyhow::{anyhow, bail, Result};
use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use kdx_codec::{Frame, SessionCodec};
use kdx_proto::handshake::{
    Hello, Status, CLIENT_SUB_VERSION, SUB_PROTOCOL_KDX, TRACKER_SUB_VERSION,
};
use kdx_proto::session::{Header, MessageType};
use kdx_proto::AccountKey;
use kdx_server::Acceptor;
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::{status, Reply, Tracker, MAX_PAYLOAD_LEN};

/// How long a connection may go without a request.
pub const IDLE_LIMIT: Duration = Duration::from_secs(1200);
/// The proof status Tracker 1.110 sends for a failed login.
const LOGIN_FAILED: Status = Status::Other(1);

/// Runs one connection to the end.
pub(crate) async fn serve(tracker: &Tracker, stream: TcpStream, peer: SocketAddr) -> Result<()> {
    stream.set_nodelay(true)?;
    let acceptor = Acceptor {
        sub_protocol: SUB_PROTOCOL_KDX,
        sub_version: TRACKER_SUB_VERSION,
        table: &tracker.table,
        reject: Some(LOGIN_FAILED),
    };
    let mut admin = false;
    let key_for = |client: &Hello| {
        if let Some(status) = refuse(client) {
            return Err(status);
        }
        if client.name.is_empty() {
            return Ok(Some(AccountKey::EMPTY_PASSWORD));
        }
        let settings = tracker.state().settings.clone();
        admin = settings.is_admin_login(&client.name);
        Ok(admin.then_some(settings.admin_key))
    };
    let accepted = timeout(IDLE_LIMIT, acceptor.accept(stream, key_for))
        .await
        .map_err(|_| anyhow!("idle during the handshake"))??;
    let who = if admin { "admin" } else { "guest" };
    eprintln!("{peer}: logged in as {who}");

    let key = accepted.key;
    let mut framed = accepted
        .framed
        .map_codec(|_| SessionCodec::new(&key, MAX_PAYLOAD_LEN));
    let greeting = tracker.state().settings.greeting_text().map(<[u8]>::to_vec);
    if let Some(greeting) = greeting {
        let header = Header {
            txid: random_u32().max(1),
            kind: MessageType::SERVER_GREETING,
            flags: 0,
            len: 0,
        };
        framed.send(Frame::Message(header, greeting.into())).await?;
    }

    loop {
        let frame = match timeout(IDLE_LIMIT, framed.next()).await {
            Err(_) => bail!("idle"),
            Ok(None) => return Ok(()),
            Ok(Some(frame)) => frame?,
        };
        let Frame::Message(header, payload) = frame else {
            bail!("transfer data on a tracker connection");
        };
        if header.is_reply() {
            continue;
        }
        let (kind, payload) = match tracker.handle(header.kind, &payload, admin, peer) {
            Reply::None => continue,
            Reply::Message(kind, payload) => (kind, payload),
            Reply::Error(code) => (MessageType::STATUS, status(code, header.kind)),
        };
        let reply = Header {
            txid: header.txid,
            kind,
            flags: Header::FLAG_REPLY,
            len: 0,
        };
        framed
            .send(Frame::Message(reply, Bytes::from(payload)))
            .await?;
    }
}

/// The proof status that refuses a client's hello, as `FUN_0804bb4c` decides.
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

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("system random source");
    bytes
}

fn random_u32() -> u32 {
    u32::from_be_bytes(random())
}
