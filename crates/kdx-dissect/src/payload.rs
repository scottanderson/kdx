//! Decodes each payload with its `kdx-proto` type, prints its fields, and checks that it
//! encodes back to the same bytes.

use kdx_proto::msg::admin::{
    Account, AccountClass, AccountClassIndex, AccountListEntry, AccountLogin, ChangeOwnPassword,
    DisconnectMessage, DisconnectUser, ExitTerminateProcess, ExtraServerInfo, FolderAccess,
    FolderAccessItem, FolderAccessName, GetFolderAccessList, HistoryList, HistoryRecord,
    MonitoredConnection, ProcessList, RcvBroadcast, SendBroadcast, ShutdownServer, YourAddress,
};
use kdx_proto::msg::chat::{
    ChatDeleted, ChatId, ChatInvitation, ChatInvite, ChatListEntry, ChatRecord, ChatText,
    ChatTopicChanged, ChatUserChange, ChatWindowInfo, DccAddress, JoinChat, SetChatTopic,
};
use kdx_proto::msg::dcc::{Skpk, StartVoiceReply, VoiceFormat};
use kdx_proto::msg::file::{
    CatalogStatus, CreateFolder, FileData, FileInfo, FileListEntry, FileSearch, FileSearchEntry,
    GenerateCatalog, LaunchFile, MoveItems, MoveToTrash, SetFileInfo, SetVolumeInfo, VolumeInfo,
};
use kdx_proto::msg::gconsole::{Draw, Key, Mouse, OpenWindow};
use kdx_proto::msg::news::{
    NewsMessage, NewsMessageChange, NewsMessageId, NewsMessages, NewsgroupEntry, NewsgroupId,
    NewsgroupInfo, PostNewsMessage,
};
use kdx_proto::msg::server_info::{ServerGreeting, ServerIcon, ServerSettings};
use kdx_proto::msg::tracker::{
    GetServerList, GroupListEntry, ServerListEntry, TrackerSettings, TrackerStats,
};
use kdx_proto::msg::transfer::{
    DownloadFile, DownloadInfo, NotifySpeedLimit, UploadFile, UploadReply,
};
use kdx_proto::msg::user::{MiniUserIcon, MiniUserIconChanged, RegistrationNotice, UserDeparted};
use kdx_proto::msg::user_info::GetUserInfo;
use kdx_proto::msg::view_display::{
    ViewDisplayKeyboard, ViewDisplayMouse, ViewDisplayParams, ViewDisplayUpdate,
};
use kdx_proto::msg::{
    DecodeError, EncodeError, FilePath, PrivateMessage, ServerInfo, Status, UserInfo, UserRecord,
};
use kdx_proto::registration::Registration;
use kdx_proto::MessageType;

use crate::fields::{AccountClassInfo, AccountClassListEntry, AccountInfo, Fields, Out};

/// How a payload fared when decoded and encoded again.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The encoder gave back the payload byte for byte.
    Same,
    /// No `kdx-proto` type decodes this message type.
    NoCodec,
    /// The decoder failed, for this reason.
    Undecodable(String),
    /// The encoder gave back the payload, which has this many more bytes after it.
    Trailing(usize),
    /// The bytes that came back differ, which is a codec bug.
    Mismatch(String),
}

/// A decoded payload's fields, and how it re-encoded.
pub struct Report {
    /// One line for each field, or nothing if the payload did not decode.
    pub fields: String,
    pub outcome: Outcome,
}

/// Encoder results of any shape, as bytes.
trait Bytes {
    fn bytes(self) -> Result<Vec<u8>, EncodeError>;
}

impl Bytes for Vec<u8> {
    fn bytes(self) -> Result<Vec<u8>, EncodeError> {
        Ok(self)
    }
}

impl<const N: usize> Bytes for [u8; N] {
    fn bytes(self) -> Result<Vec<u8>, EncodeError> {
        Ok(self.to_vec())
    }
}

impl<T: Bytes> Bytes for Result<T, EncodeError> {
    fn bytes(self) -> Result<Vec<u8>, EncodeError> {
        self?.bytes()
    }
}

/// Prints the fields of `decoded` at `indent`, then encodes it and compares with `wire`.
fn check<T: Fields>(
    wire: &[u8],
    indent: &str,
    decoded: Result<T, DecodeError>,
    encode: impl FnOnce(&T) -> Result<Vec<u8>, EncodeError>,
) -> Report {
    let value = match decoded {
        Ok(value) => value,
        Err(err) => {
            return Report {
                fields: String::new(),
                outcome: Outcome::Undecodable(err.to_string()),
            }
        }
    };
    let mut out = Out::new(indent);
    value.fields(&mut out);
    let outcome = match encode(&value) {
        Err(err) => Outcome::Mismatch(format!("encode failed: {err}")),
        Ok(again) if again == wire => Outcome::Same,
        Ok(again) => match wire.strip_prefix(again.as_slice()) {
            Some(rest) => Outcome::Trailing(rest.len()),
            None => Outcome::Mismatch(difference(wire, &again)),
        },
    };
    Report {
        fields: out.finish(),
        outcome,
    }
}

/// Where `out` first departs from `wire`, with a note when the lengths differ.
fn difference(wire: &[u8], out: &[u8]) -> String {
    let at = wire.iter().zip(out).take_while(|(a, b)| a == b).count();
    let show = |b: &[u8]| hex::encode(&b[at.min(b.len())..(at + 8).min(b.len())]);
    let mut how = format!("first at {at:#x}: {} became {}", show(wire), show(out));
    if wire.len() != out.len() {
        how += &format!(" ({} bytes in, {} out)", wire.len(), out.len());
    }
    how
}

/// Decodes a UDP registration datagram and prints its fields at `indent`.
pub fn registration(datagram: &[u8], indent: &str) -> Report {
    check(
        datagram,
        indent,
        Registration::decode(datagram),
        Registration::encode,
    )
}

/// Decodes payload `p` of type `kind` and prints its fields at `indent`.
pub fn describe(kind: MessageType, p: &[u8], indent: &str) -> Report {
    macro_rules! one {
        ($t:ty) => {
            check(p, indent, <$t>::decode(p), |v| v.encode().bytes())
        };
    }
    macro_rules! list {
        ($t:ty) => {
            check(p, indent, <$t>::decode_list(p), |v| {
                <$t>::encode_list(v).bytes()
            })
        };
    }
    type M = MessageType;
    match kind {
        M::STATUS => one!(Status),
        M::SET_IDENTITY | M::USER_CHANGED | M::USER_JOINED => check(
            p,
            indent,
            UserRecord::decode(p).map(|(record, _)| record),
            UserRecord::encode,
        ),
        M::USER_LIST => list!(UserRecord),
        M::USER_DEPARTED => one!(UserDeparted),
        M::SERVER_INFO => one!(ServerInfo),
        M::SERVER_ICON => one!(ServerIcon),
        M::SERVER_GREETING => one!(ServerGreeting),
        M::SET_MINI_USER_ICON => one!(MiniUserIcon),
        M::MINI_USER_ICON_CHANGED => one!(MiniUserIconChanged),
        M::REGISTRATION_NOTICE => one!(RegistrationNotice),
        M::SKPK => one!(Skpk),
        M::START_VOICE_REPLY => one!(StartVoiceReply),
        M::SET_VOICE_FORMAT => one!(VoiceFormat),
        M::SEND_PRIVATE_MESSAGE | M::INCOMING_PRIVATE_MESSAGE => one!(PrivateMessage),
        M::GET_FILE_LIST | M::GET_FILE_FOLDER_INFO => one!(FilePath),
        M::GET_ACCOUNT_CLASS => one!(AccountClassIndex),
        M::GET_ACCOUNT | M::DELETE_ACCOUNT | M::ACCOUNT_DELETED => one!(AccountLogin),
        M::CHANGE_OWN_PASSWORD => one!(ChangeOwnPassword),
        M::DOWNLOAD_FILE_DATA | M::UPLOAD_FILE_DATA => one!(FileData),
        M::DISCONNECT_USER => one!(DisconnectUser),
        M::DISCONNECT_MESSAGE => one!(DisconnectMessage),
        M::GET_USER_INFO => one!(GetUserInfo),
        M::USER_INFO => one!(UserInfo),
        M::DELETE_CHAT | M::LEAVE_CHAT | M::GET_CHAT | M::GET_CHAT_DCC_ADDRESSES => one!(ChatId),
        M::SEND_BROADCAST_MESSAGE => one!(SendBroadcast),
        M::RCV_BROADCAST_MESSAGE => one!(RcvBroadcast),
        M::SHUTDOWN_SERVER => one!(ShutdownServer),
        M::JOIN_CHAT => one!(JoinChat),
        M::CHAT_WINDOW_INFO | M::CREATE_PRIVATE_CHAT_REPLY => one!(ChatWindowInfo),
        M::CHAT_USER_JOINED | M::CHAT_USER_DEPARTED => one!(ChatUserChange),
        M::SEND_CHAT_TEXT | M::RECEIVE_CHAT_TEXT => one!(ChatText),
        M::SET_CHAT_TOPIC => one!(SetChatTopic),
        M::CHAT_TOPIC_CHANGED => one!(ChatTopicChanged),
        M::CHAT_INVITE => one!(ChatInvite),
        M::CHAT_INVITATION => one!(ChatInvitation),
        M::CHAT_LIST => list!(ChatListEntry),
        M::CHAT_DCC_ADDRESSES => list!(DccAddress),
        M::CREATE_CHAT | M::CHAT_INFO | M::SET_CHAT => one!(ChatRecord),
        M::CHAT_DELETED => one!(ChatDeleted),
        M::FILE_LIST => list!(FileListEntry),
        M::FILE_FOLDER_INFO => one!(FileInfo),
        M::CREATE_FOLDER => one!(CreateFolder),
        M::CREATE_ALIAS | M::MOVE_FILE_FOLDER => one!(MoveItems),
        M::MOVE_TO_TRASH => one!(MoveToTrash),
        M::SET_FILE_FOLDER_INFO => one!(SetFileInfo),
        M::VOLUME_INFO => one!(VolumeInfo),
        M::SET_VOLUME_INFO => one!(SetVolumeInfo),
        M::DOWNLOAD_FILE => one!(DownloadFile),
        M::DOWNLOAD_FILE_REPLY => one!(DownloadInfo),
        M::UPLOAD_FILE => one!(UploadFile),
        M::UPLOAD_FILE_REPLY => one!(UploadReply),
        M::LAUNCH_FILE => one!(LaunchFile),
        M::GENERATE_CATALOG => one!(GenerateCatalog),
        M::GENERATE_CATALOG_STATUS => one!(CatalogStatus),
        M::FILE_SEARCH => one!(FileSearch),
        M::FILE_SEARCH_REPLY => list!(FileSearchEntry),
        M::NOTIFY_SPEED_LIMIT => one!(NotifySpeedLimit),
        M::DELETE_NEWSGROUP | M::GET_NEWSGROUP | M::GET_NEWS_MESSAGES => one!(NewsgroupId),
        M::GET_NEWS_MESSAGE | M::DELETE_NEWS_MESSAGE => one!(NewsMessageId),
        M::NEWSGROUP_LIST => list!(NewsgroupEntry),
        M::NEWS_MESSAGE => check(
            p,
            indent,
            NewsMessage::decode(p).map(|(message, _)| message),
            NewsMessage::encode,
        ),
        M::POST_NEWS_MESSAGE => one!(PostNewsMessage),
        M::NEWS_MESSAGE_POSTED | M::NEWS_MESSAGE_DELETED => one!(NewsMessageChange),
        M::NEWS_MESSAGES => one!(NewsMessages),
        M::CREATE_NEWSGROUP | M::NEWSGROUP_INFO | M::SET_NEWSGROUP => one!(NewsgroupInfo),
        M::EXTRA_SERVER_INFO => one!(ExtraServerInfo),
        M::SERVER_SETTINGS_INFO | M::SET_SERVER_SETTINGS => one!(ServerSettings),
        M::YOUR_ADDRESS => one!(YourAddress),
        M::CONNECTION_MONITOR_INFO => list!(MonitoredConnection),
        M::SERVER_HISTORY_JOIN_REPLY => one!(HistoryList),
        M::SERVER_HISTORY_ADDED => check(
            p,
            indent,
            HistoryRecord::decode_added(p),
            HistoryRecord::encode_added,
        ),
        M::ACCOUNT_CLASS_INFO => check(
            p,
            indent,
            AccountClass::decode_info(p).map(AccountClassInfo),
            |v| v.encode_info(),
        ),
        M::SET_ACCOUNT_CLASS => check(
            p,
            indent,
            AccountClass::decode_set(p).map(AccountClassInfo),
            |v| v.encode_set(),
        ),
        M::ACCOUNT_CLASS_LIST => check(
            p,
            indent,
            AccountClass::decode_list(p)
                .map(|list| list.into_iter().map(AccountClassListEntry).collect()),
            |v: &Vec<AccountClassListEntry>| {
                let list: Vec<AccountClass> = v.iter().map(|e| e.0.clone()).collect();
                AccountClass::encode_list(&list)
            },
        ),
        M::CREATE_ACCOUNT => check(p, indent, Account::decode_create(p), Account::encode_create),
        M::ACCOUNT_INFO => check(p, indent, Account::decode_info(p).map(AccountInfo), |v| {
            v.encode_info()
        }),
        M::SET_ACCOUNT => check(p, indent, Account::decode_set(p), Account::encode_set),
        M::ACCOUNT_LIST => list!(AccountListEntry),
        M::PROCESS_LIST => one!(ProcessList),
        M::EXIT_TERMINATE_PROCESS => one!(ExitTerminateProcess),
        M::DELETE_FOLDER_ACCESS | M::FOLDER_ACCESS_DELETED | M::GET_FOLDER_ACCESS => {
            one!(FolderAccessName)
        }
        M::GET_FOLDER_ACCESS_LIST => one!(GetFolderAccessList),
        M::FOLDER_ACCESS_LIST => list!(FolderAccessItem),
        M::CREATE_FOLDER_ACCESS | M::FOLDER_ACCESS_INFO | M::SET_FOLDER_ACCESS => {
            one!(FolderAccess)
        }
        M::TRACKER_GROUP_LIST => list!(GroupListEntry),
        M::GET_TRACKER_SERVER_LIST => one!(GetServerList),
        M::TRACKER_SERVER_LIST => list!(ServerListEntry),
        M::TRACKERSERV_SETTINGS_INFO | M::SET_TRACKERSERV_SETTINGS => one!(TrackerSettings),
        M::TRACKERSERV_STATISTICS => one!(TrackerStats),
        M::VIEW_DISPLAY_PARAMS => one!(ViewDisplayParams),
        M::VIEW_DISPLAY_UPDATE => one!(ViewDisplayUpdate),
        M::VIEW_DISPLAY_MOUSE => one!(ViewDisplayMouse),
        M::VIEW_DISPLAY_KEYBOARD => one!(ViewDisplayKeyboard),
        M::GCONSOLE_OPEN_WINDOW => one!(OpenWindow),
        M::GCONSOLE_DRAW => one!(Draw),
        M::GCONSOLE_KEY => one!(Key),
        M::GCONSOLE_MOUSE => one!(Mouse),
        _ => Report {
            fields: String::new(),
            outcome: Outcome::NoCodec,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_after_the_message_are_trailing() {
        let report = describe(MessageType::GET_NEWSGROUP, &[0, 0, 0, 2, 0xee], "");
        assert_eq!(report.outcome, Outcome::Trailing(1));
        assert_eq!(report.fields, "group_id             2\n");
        let report = describe(MessageType::GET_NEWSGROUP, &[0, 0, 0, 2], "");
        assert_eq!(report.outcome, Outcome::Same);
        let report = describe(MessageType::DELETE_NEWS_MESSAGE, &[0, 0, 0, 1, 0, 0, 0], "");
        assert!(matches!(report.outcome, Outcome::Undecodable(_)));
        assert!(report.fields.is_empty());
    }
}
