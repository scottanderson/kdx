//! Replays the steps of the chat captures, and checks that the server answers
//! as Server 1.620 did.
//!
//! The server picks its own chat IDs and keys, so the replay learns which of
//! its IDs stands for each one in the capture, and puts its own in the
//! requests that it sends.

#[path = "../../kdx-proto/tests/common/mod.rs"]
mod common;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::Duration;

use kdx_client::{Client, Connection, Login};
use kdx_proto::msg::chat::{
    ChatDeleted, ChatId, ChatInvitation, ChatListEntry, ChatRecord, ChatTopicChanged,
    ChatWindowInfo, DccAddress, JoinChat,
};
use kdx_proto::msg::UserRecord;
use kdx_proto::session::{Header, MessageType, SessionCipher};
use kdx_proto::{AccountKey, Story};
use kdx_server::{Providers, Server, ServerConfig};
use tokio::net::TcpListener;
use tokio::time::timeout;

type Message = (Header, Vec<u8>);

/// The types that carry a chat ID in their first four bytes.
const CHAT_ID_FIRST: [MessageType; 9] = [
    MessageType::DELETE_CHAT,
    MessageType::JOIN_CHAT,
    MessageType::LEAVE_CHAT,
    MessageType::SEND_CHAT_TEXT,
    MessageType::SET_CHAT_TOPIC,
    MessageType::CHAT_INVITE,
    MessageType::GET_CHAT,
    MessageType::SET_CHAT,
    MessageType::GET_CHAT_DCC_ADDRESSES,
];

/// The capture's chat IDs and keys, and the server's for each.
#[derive(Default)]
struct Ids(HashMap<u32, u32>);

impl Ids {
    fn learn(&mut self, theirs: u32, ours: u32) {
        let known = *self.0.entry(theirs).or_insert(ours);
        assert_eq!(known, ours, "{theirs:#x} stands for two IDs");
    }

    fn ours(&self, theirs: u32) -> u32 {
        self.0.get(&theirs).copied().unwrap_or(theirs)
    }

    /// `payload` with the server's chat ID, and for a join or a chat record its key.
    fn request(&self, kind: MessageType, payload: &[u8]) -> Vec<u8> {
        let mut out = payload.to_vec();
        let mut swap = |at: usize| {
            if let Some(field) = out.get_mut(at..at + 4) {
                let theirs = u32::from_be_bytes(field.try_into().unwrap());
                field.copy_from_slice(&self.ours(theirs).to_be_bytes());
            }
        };
        if CHAT_ID_FIRST.contains(&kind) {
            swap(0);
        }
        if [MessageType::JOIN_CHAT, MessageType::SET_CHAT].contains(&kind) {
            swap(4);
        }
        out
    }

    /// The capture's answer and the server's, each as text with the capture's
    /// IDs replaced and the times cleared, after learning the IDs it shows.
    fn compare(&mut self, kind: MessageType, theirs: &[u8], ours: &[u8]) -> (String, String) {
        match kind {
            MessageType::CHAT_WINDOW_INFO | MessageType::CREATE_PRIVATE_CHAT_REPLY => {
                let [mut theirs, mut ours] =
                    [theirs, ours].map(|p| ChatWindowInfo::decode(p).unwrap());
                self.learn(theirs.chat_id.0, ours.chat_id.0);
                self.learn(theirs.key, ours.key);
                theirs.chat_id = ours.chat_id;
                theirs.key = ours.key;
                theirs.time = 0;
                ours.time = 0;
                (format!("{theirs:?}"), format!("{ours:?}"))
            }
            MessageType::CHAT_LIST => {
                let [mut theirs, mut ours] =
                    [theirs, ours].map(|p| ChatListEntry::decode_list(p).unwrap());
                for (t, o) in theirs.iter_mut().zip(&ours) {
                    self.learn(t.chat_id.0, o.chat_id.0);
                    self.learn(t.key, o.key);
                    t.chat_id = o.chat_id;
                    t.key = o.key;
                }
                for entry in theirs.iter_mut().chain(&mut ours) {
                    entry.padding.clear();
                }
                (format!("{theirs:?}"), format!("{ours:?}"))
            }
            MessageType::CHAT_INFO => {
                let mut theirs = ChatRecord::decode(theirs).unwrap();
                theirs.chat_id = ChatId(self.ours(theirs.chat_id.0));
                theirs.key = self.ours(theirs.key);
                (
                    format!("{theirs:?}"),
                    format!("{:?}", ChatRecord::decode(ours).unwrap()),
                )
            }
            MessageType::CHAT_TOPIC_CHANGED => {
                let [mut theirs, mut ours] =
                    [theirs, ours].map(|p| ChatTopicChanged::decode(p).unwrap());
                theirs.chat_id = ChatId(self.ours(theirs.chat_id.0));
                theirs.time = 0;
                ours.time = 0;
                (format!("{theirs:?}"), format!("{ours:?}"))
            }
            MessageType::CHAT_INVITATION => {
                let mut theirs = ChatInvitation::decode(theirs).unwrap();
                theirs.chat_id = ChatId(self.ours(theirs.chat_id.0));
                theirs.key = self.ours(theirs.key);
                (
                    format!("{theirs:?}"),
                    format!("{:?}", ChatInvitation::decode(ours).unwrap()),
                )
            }
            MessageType::CHAT_DELETED => {
                let mut theirs = ChatDeleted::decode(theirs).unwrap();
                theirs.chat_id = ChatId(self.ours(theirs.chat_id.0));
                (
                    format!("{theirs:?}"),
                    format!("{:?}", ChatDeleted::decode(ours).unwrap()),
                )
            }
            MessageType::CHAT_DCC_ADDRESSES => {
                let [theirs, ours] = [theirs, ours].map(|p| DccAddress::decode_list(p).unwrap());
                (format!("{theirs:?}"), format!("{ours:?}"))
            }
            _ => {
                let mut theirs = theirs.to_vec();
                if kind == MessageType::CHAT_USER_JOINED || kind == MessageType::RECEIVE_CHAT_TEXT {
                    theirs = self.request(MessageType::LEAVE_CHAT, &theirs);
                }
                (format!("{theirs:02x?}"), format!("{ours:02x?}"))
            }
        }
    }
}

/// One connection of a capture, replayed.
struct Peer {
    conn: Connection,
    /// The capture's requests that are still to send.
    requests: std::vec::IntoIter<Message>,
    /// The capture's messages from the server.
    answers: Vec<Message>,
    /// The notifications to compare, from the capture and from the server.
    notices: (Vec<Message>, Vec<Message>),
}

/// The types of the account area, whose replies `tests/replay.rs` checks.
fn is_account(kind: MessageType) -> bool {
    (502..=551).contains(&kind.0)
}

impl Peer {
    /// Logs in as admin, ready to send the requests of `kinds` from the capture.
    async fn connect(
        addr: SocketAddr,
        c2s: &[u8],
        s2c: &[u8],
        kinds: &[MessageType],
        notices: &[MessageType],
    ) -> Self {
        let cipher = SessionCipher::new(&AccountKey::from_password(common::PASSWORD));
        let requests: Vec<Message> = common::messages(c2s, &cipher)
            .into_iter()
            .filter(|(h, _)| kinds.contains(&h.kind))
            .collect();
        let answers = common::messages(s2c, &cipher);
        let expected = answers
            .iter()
            .filter(|(h, _)| !h.is_reply() && notices.contains(&h.kind))
            .cloned()
            .collect();
        let login = Login {
            name: b"admin".to_vec(),
            password: common::PASSWORD.to_vec(),
        };
        let conn = Connection::connect(addr, &login, &kdx_test_tables::table(Story::Kdx))
            .await
            .unwrap();
        Self {
            conn,
            requests: requests.into_iter(),
            answers,
            notices: (expected, Vec::new()),
        }
    }

    /// Sends the next `count` requests, and compares each reply with the capture's.
    async fn send(&mut self, count: usize, ids: &mut Ids, notices: &[MessageType]) {
        for _ in 0..count {
            let (request, payload) = self.requests.next().expect("a request left");
            let txid = self
                .conn
                .send(request.kind, &ids.request(request.kind, &payload))
                .await
                .unwrap();
            let expected = self
                .answers
                .iter()
                .find(|(h, _)| h.is_reply() && h.txid == request.txid)
                .cloned();
            let Some((theirs, expected)) = expected else {
                continue;
            };
            let (header, got) = self.reply(txid, notices).await;
            assert_eq!(header.kind, theirs.kind, "the answer to {}", request.kind);
            if !is_account(request.kind) {
                let (theirs, ours) = ids.compare(header.kind, &expected, &got);
                assert_eq!(ours, theirs, "the answer to {}", request.kind);
            }
        }
    }

    /// The reply to `txid`, keeping the notifications of `notices` on the way.
    async fn reply(&mut self, txid: u32, notices: &[MessageType]) -> Message {
        timeout(Duration::from_secs(5), async {
            loop {
                let (header, payload) = self.conn.recv().await.unwrap();
                if header.is_reply() {
                    assert_eq!(header.txid, txid, "a reply to a request that gets none");
                    return (header, payload);
                }
                if notices.contains(&header.kind) {
                    self.notices.1.push((header, payload));
                }
            }
        })
        .await
        .expect("a reply")
    }

    /// Reads what is left, and compares the notifications with the capture's.
    async fn finish(mut self, ids: &mut Ids, notices: &[MessageType]) {
        assert!(self.requests.next().is_none(), "requests left to send");
        while let Ok(next) = timeout(Duration::from_millis(300), self.conn.recv()).await {
            let (header, payload) = next.unwrap();
            assert!(!header.is_reply(), "a reply to a request that gets none");
            if notices.contains(&header.kind) {
                self.notices.1.push((header, payload));
            }
        }
        let (theirs, ours) = self.notices;
        let kinds = |m: &[Message]| m.iter().map(|(h, _)| h.kind).collect::<Vec<_>>();
        assert_eq!(kinds(&ours), kinds(&theirs));
        for ((header, theirs), (_, ours)) in theirs.iter().zip(&ours) {
            let (theirs, ours) = ids.compare(header.kind, theirs, ours);
            assert_eq!(ours, theirs, "{}", header.kind);
        }
    }
}

async fn start() -> SocketAddr {
    let table = kdx_test_tables::table(Story::Kdx);
    let server = Server::new(
        ServerConfig::default(),
        Providers::kdx(common::PASSWORD),
        table,
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { server.run_on(listener).await });
    addr
}

/// The types that the steps send and that this server handles; the
/// administration requests of the captures wait for their own issue.
const REPLAYED: [MessageType; 20] = [
    MessageType::SET_IDENTITY,
    MessageType::SEND_PRIVATE_MESSAGE,
    MessageType::SEND_BROADCAST_MESSAGE,
    MessageType::CREATE_PRIVATE_CHAT,
    MessageType::DELETE_CHAT,
    MessageType::JOIN_CHAT,
    MessageType::LEAVE_CHAT,
    MessageType::SEND_CHAT_TEXT,
    MessageType::SET_CHAT_TOPIC,
    MessageType::CHAT_INVITE,
    MessageType::GET_CHAT_LIST,
    MessageType::CREATE_CHAT,
    MessageType::GET_CHAT,
    MessageType::SET_CHAT,
    MessageType::GET_CHAT_DCC_ADDRESSES,
    MessageType::GET_ACCOUNT_CLASS,
    MessageType::SET_ACCOUNT_CLASS,
    MessageType::GET_ACCOUNT_CLASS_LIST,
    MessageType::GET_ACCOUNT,
    MessageType::GET_ACCOUNT_LIST,
];

/// The notifications that the steps compare: those of chats, private messages, and broadcasts.
const NOTICES: [MessageType; 7] = [
    MessageType::CHAT_USER_JOINED,
    MessageType::CHAT_USER_DEPARTED,
    MessageType::RECEIVE_CHAT_TEXT,
    MessageType::CHAT_TOPIC_CHANGED,
    MessageType::CHAT_INVITATION,
    MessageType::CHAT_DELETED,
    MessageType::RCV_BROADCAST_MESSAGE,
];

/// `captures/linux-chat-admin.md`: `cli-peer` listens in Public Chat, and the
/// client sends it private messages, chats, sets the topic, makes a private
/// chat, invites it, and broadcasts.
///
/// The private messages that the other `kdx` peers sent to the client are not
/// in the fixtures, so the client's notifications leave out 301.
#[tokio::test(flavor = "multi_thread")]
async fn linux_chat_admin() {
    let addr = start().await;
    let mut ids = Ids::default();
    let peer_notices = [&NOTICES[..], &[MessageType::INCOMING_PRIVATE_MESSAGE]].concat();
    let mut peer = Peer::connect(
        addr,
        include_bytes!("../../kdx-proto/tests/fixtures/linux-chat-admin-37478.c2s.bin"),
        include_bytes!("../../kdx-proto/tests/fixtures/linux-chat-admin-37478.s2c.bin"),
        &REPLAYED,
        &peer_notices,
    )
    .await;
    peer.send(2, &mut ids, &peer_notices).await;
    let mut client = Peer::connect(
        addr,
        include_bytes!("../../kdx-proto/tests/fixtures/linux-chat-admin-37484.c2s.bin"),
        include_bytes!("../../kdx-proto/tests/fixtures/linux-chat-admin-37484.s2c.bin"),
        &REPLAYED,
        &NOTICES,
    )
    .await;
    let steps = client.requests.len();
    client.send(steps, &mut ids, &NOTICES).await;
    client.finish(&mut ids, &NOTICES).await;
    peer.finish(&mut ids, &peer_notices).await;
}

/// `captures/linux-chat-rooms.md`: the client makes, changes, joins, and
/// deletes chats, and `cli-member` joins `lab-chat` before the client
/// deletes it.
///
/// `cli-peer` in Public Chat and the client's second connection are not in
/// the fixtures; a stand-in takes the place of `cli-peer`, so the user IDs
/// match.
#[tokio::test(flavor = "multi_thread")]
async fn linux_chat_rooms() {
    let addr = start().await;
    let mut ids = Ids::default();
    let login = Login {
        name: b"admin".to_vec(),
        password: common::PASSWORD.to_vec(),
    };
    let me = UserRecord {
        nick: b"cli-peer".to_vec(),
        ..UserRecord::default()
    };
    let mut stand_in = Client::login(addr, &login, &me, kdx_test_tables::table(Story::Kdx))
        .await
        .unwrap();
    let public = JoinChat {
        chat_id: ChatId::PUBLIC,
        key: 0,
    };
    stand_in
        .request(MessageType::JOIN_CHAT, &public.encode())
        .await
        .unwrap();

    let mut client = Peer::connect(
        addr,
        include_bytes!("../../kdx-proto/tests/fixtures/linux-chat-rooms-43718.c2s.bin"),
        include_bytes!("../../kdx-proto/tests/fixtures/linux-chat-rooms-43718.s2c.bin"),
        &REPLAYED,
        &NOTICES,
    )
    .await;
    // Frames 28 to 90: up to the chat list after `lab-chat` is made.
    client.send(18, &mut ids, &NOTICES).await;
    let mut member = Peer::connect(
        addr,
        include_bytes!("../../kdx-proto/tests/fixtures/linux-chat-rooms-55916.c2s.bin"),
        include_bytes!("../../kdx-proto/tests/fixtures/linux-chat-rooms-55916.s2c.bin"),
        &REPLAYED,
        &NOTICES,
    )
    .await;
    // Frames 101 to 112: `cli-member` joins `lab-chat`.
    member.send(2, &mut ids, &NOTICES).await;
    let steps = client.requests.len();
    client.send(steps, &mut ids, &NOTICES).await;
    client.finish(&mut ids, &NOTICES).await;
    member.finish(&mut ids, &NOTICES).await;
}
