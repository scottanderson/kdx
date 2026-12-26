//! A connection to a tracker, for browsing its groups and servers.

use std::collections::VecDeque;

use anyhow::Result;
use kdx_proto::msg::tracker::{GetServerList, GroupListEntry, ServerListEntry, TrackerStats};
use kdx_proto::session::MessageType;
use kdx_proto::ChallengeTable;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::{TcpStream, ToSocketAddrs};

use crate::client::{next_event, wait_reply};
use crate::{open_tcp, Connection, Event, Login};

/// A logged-in tracker session, over TCP unless it was given another stream.
///
/// Its requests and events are as cancel-safe as those of a [`Client`](crate::Client).
#[derive(Debug)]
pub struct TrackerClient<S = TcpStream> {
    conn: Connection<S>,
    events: VecDeque<Event>,
}

impl TrackerClient {
    /// The default TCP and UDP port.
    pub const PORT: u16 = 10800;

    /// Connects over TCP and logs in; an empty login is a guest, which can't use [`Self::stats`].
    pub async fn login(
        addr: impl ToSocketAddrs,
        login: &Login,
        table: ChallengeTable,
    ) -> Result<Self> {
        Self::login_over(open_tcp(addr).await?, login, table).await
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> TrackerClient<S> {
    /// Logs in over `stream`, as [`Connection::connect_over`] does.
    pub async fn login_over(stream: S, login: &Login, table: ChallengeTable) -> Result<Self> {
        Ok(Self {
            conn: Connection::connect_over(stream, login, &table).await?,
            events: VecDeque::new(),
        })
    }

    /// Sends a request and waits for its reply, queueing other messages as events.
    pub async fn request(&mut self, kind: MessageType, payload: &[u8]) -> Result<Vec<u8>> {
        let txid = self.conn.send(kind, payload).await?;
        wait_reply(&mut self.conn, kind, txid, &mut self.events).await
    }

    /// The next message the tracker sent on its own, such as 107 Server Greeting.
    ///
    /// It treats late replies as [`Client::next_event`](crate::Client::next_event)
    /// does, and is cancel-safe.
    pub async fn next_event(&mut self) -> Result<Event> {
        next_event(&mut self.conn, &mut self.events).await
    }

    /// 700 Get Tracker Group List.
    pub async fn groups(&mut self) -> Result<Vec<GroupListEntry>> {
        let reply = self
            .request(MessageType::GET_TRACKER_GROUP_LIST, &[])
            .await?;
        Ok(GroupListEntry::decode_list(&reply)?)
    }

    /// 702 Get Tracker Server List.
    pub async fn servers(&mut self, group: &[u8]) -> Result<Vec<ServerListEntry>> {
        let request = GetServerList {
            group: group.to_vec(),
            ..GetServerList::default()
        };
        let reply = self
            .request(MessageType::GET_TRACKER_SERVER_LIST, &request.encode()?)
            .await?;
        Ok(ServerListEntry::decode_list(&reply)?)
    }

    /// 720 Get TrackerServ Statistics; needs the admin login.
    pub async fn stats(&mut self) -> Result<TrackerStats> {
        let reply = self
            .request(MessageType::GET_TRACKERSERV_STATISTICS, &[])
            .await?;
        Ok(TrackerStats::decode(&reply)?)
    }
}
