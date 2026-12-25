//! What happens on a server, for a GUI or a log to follow.

use std::net::SocketAddr;

use kdx_proto::msg::admin::HistoryRecord;
use kdx_proto::msg::user::UserId;

use crate::limits::Rejection;

/// Something that happened, sent to each [`SharedState::subscribe`](crate::SharedState::subscribe) receiver.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ServerEvent {
    /// A client passed the handshake.
    Connected {
        /// The new user's ID.
        user_id: UserId,
        /// The account's login.
        login: Vec<u8>,
        /// The client's address.
        address: SocketAddr,
    },
    /// The server closed a new connection before its handshake.
    Rejected {
        /// The client's address.
        address: SocketAddr,
        /// Why.
        reason: Rejection,
    },
    /// A client failed the handshake.
    LoginFailed {
        /// The login it gave.
        login: Vec<u8>,
        /// The client's address.
        address: SocketAddr,
    },
    /// A user sent their first 100 Set Identity, and the others got 103 User Joined.
    UserJoined {
        /// User ID.
        user_id: UserId,
        /// Nick.
        nick: Vec<u8>,
    },
    /// A user changed nick, icon, or info.
    UserChanged {
        /// User ID.
        user_id: UserId,
        /// Nick.
        nick: Vec<u8>,
    },
    /// A connection closed.
    Disconnected {
        /// User ID.
        user_id: UserId,
    },
    /// The server added a record to its history.
    Recorded {
        /// The record, as 183 Server History Added carries it.
        record: Box<HistoryRecord>,
    },
    /// A user sent 174 Shutdown Server; the server closes every connection 5 seconds later.
    ShuttingDown {
        /// The user who sent it.
        user_id: UserId,
        /// Its mode, the bits of [`ShutdownServer::EXIT`],
        /// [`ShutdownServer::RESTART_COMPUTER`], and
        /// [`ShutdownServer::SHUT_DOWN_COMPUTER`].
        ///
        /// [`ShutdownServer::EXIT`]: kdx_proto::msg::admin::ShutdownServer::EXIT
        /// [`ShutdownServer::RESTART_COMPUTER`]: kdx_proto::msg::admin::ShutdownServer::RESTART_COMPUTER
        /// [`ShutdownServer::SHUT_DOWN_COMPUTER`]: kdx_proto::msg::admin::ShutdownServer::SHUT_DOWN_COMPUTER
        mode: u8,
    },
}
