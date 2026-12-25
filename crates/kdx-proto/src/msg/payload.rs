//! The payload types that belong to exactly one message type.

use super::{admin, chat, dcc, file, gconsole, news, server_info, tracker, transfer, user};
use super::{status, user_info, view_display, DecodeError, EncodeError};
use crate::MessageType;

/// The payload of exactly one message type, with one decoder and one encoder.
///
/// It lets generic code send or read a message without naming its type and its
/// payload apart, so the two can't disagree:
///
/// ```
/// use kdx_proto::msg::chat::{ChatId, JoinChat};
/// use kdx_proto::msg::{EncodeError, Payload};
/// use kdx_proto::MessageType;
///
/// fn message<P: Payload>(payload: &P) -> Result<(MessageType, Vec<u8>), EncodeError> {
///     Ok((P::TYPE, payload.encode()?))
/// }
///
/// let request = JoinChat { chat_id: ChatId::PUBLIC, key: 0 };
/// let (kind, bytes) = message(&request)?;
/// assert_eq!(kind, MessageType::JOIN_CHAT);
/// assert_eq!(bytes, request.encode());
/// # Ok::<(), EncodeError>(())
/// ```
///
/// Each type also has `decode` and `encode` of its own, which need no import and
/// which a plain call picks even where this trait is in scope. Their `encode`
/// returns an array where the length is fixed, and a `Result` only where it can
/// fail. The trait's own methods give every type the same signature.
///
/// A payload that several message types share, such as
/// [`ChatText`](super::chat::ChatText), or that differs between them, such as
/// [`Account`](super::admin::Account), has no single type and does not implement
/// the trait. Neither do the entries of a list, which have `decode_list` and
/// `encode_list`.
pub trait Payload: Sized {
    /// The message type that carries this payload.
    const TYPE: MessageType;

    /// Decodes the payload.
    fn decode(buf: &[u8]) -> Result<Self, DecodeError>;

    /// Encodes the payload.
    fn encode(&self) -> Result<Vec<u8>, EncodeError>;
}

/// Implements [`Payload`] with the methods of each type, by whether its `encode` can fail.
macro_rules! payloads {
    (
        infallible { $($sure_type:ident => $sure:ty,)* }
        fallible { $($type:ident => $payload:ty,)* }
    ) => {
        $(
            impl Payload for $sure {
                const TYPE: MessageType = MessageType::$sure_type;

                fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
                    Self::decode(buf)
                }

                fn encode(&self) -> Result<Vec<u8>, EncodeError> {
                    Ok(self.encode().into())
                }
            }
        )*
        $(
            impl Payload for $payload {
                const TYPE: MessageType = MessageType::$type;

                fn decode(buf: &[u8]) -> Result<Self, DecodeError> {
                    Self::decode(buf)
                }

                fn encode(&self) -> Result<Vec<u8>, EncodeError> {
                    self.encode()
                }
            }
        )*

        /// Each payload's path and message type.
        #[cfg(test)]
        const PAYLOADS: &[(&str, MessageType)] = &[
            $((stringify!($sure), <$sure as Payload>::TYPE),)*
            $((stringify!($payload), <$payload as Payload>::TYPE),)*
        ];
    };
}

payloads! {
    infallible {
        STATUS => status::Status,
        USER_DEPARTED => user::UserDeparted,
        SERVER_ICON => server_info::ServerIcon,
        SERVER_GREETING => server_info::ServerGreeting,
        SET_MINI_USER_ICON => user::MiniUserIcon,
        MINI_USER_ICON_CHANGED => user::MiniUserIconChanged,
        SKPK => dcc::Skpk,
        REGISTRATION_NOTICE => user::RegistrationNotice,
        GET_USER_INFO => user_info::GetUserInfo,
        RCV_BROADCAST_MESSAGE => admin::RcvBroadcast,
        JOIN_CHAT => chat::JoinChat,
        CHAT_DELETED => chat::ChatDeleted,
        UPLOAD_FILE_REPLY => transfer::UploadReply,
        NOTIFY_SPEED_LIMIT => transfer::NotifySpeedLimit,
        GENERATE_CATALOG => file::GenerateCatalog,
        GENERATE_CATALOG_STATUS => file::CatalogStatus,
        GET_ACCOUNT_CLASS => admin::AccountClassIndex,
        CHANGE_OWN_PASSWORD => admin::ChangeOwnPassword,
        TRACKERSERV_STATISTICS => tracker::TrackerStats,
        EXIT_TERMINATE_PROCESS => admin::ExitTerminateProcess,
        VIEW_DISPLAY_PARAMS => view_display::ViewDisplayParams,
        VIEW_DISPLAY_UPDATE => view_display::ViewDisplayUpdate,
        VIEW_DISPLAY_MOUSE => view_display::ViewDisplayMouse,
        VIEW_DISPLAY_KEYBOARD => view_display::ViewDisplayKeyboard,
        START_VOICE_REPLY => dcc::StartVoiceReply,
        SET_VOICE_FORMAT => dcc::VoiceFormat,
        GET_FOLDER_ACCESS_LIST => admin::GetFolderAccessList,
        GCONSOLE_OPEN_WINDOW => gconsole::OpenWindow,
        GCONSOLE_KEY => gconsole::Key,
        GCONSOLE_MOUSE => gconsole::Mouse,
    }
    fallible {
        SERVER_INFO => server_info::ServerInfo,
        EXTRA_SERVER_INFO => admin::ExtraServerInfo,
        YOUR_ADDRESS => admin::YourAddress,
        DISCONNECT_USER => admin::DisconnectUser,
        DISCONNECT_MESSAGE => admin::DisconnectMessage,
        USER_INFO => user_info::UserInfo,
        SEND_BROADCAST_MESSAGE => admin::SendBroadcast,
        SHUTDOWN_SERVER => admin::ShutdownServer,
        SERVER_HISTORY_JOIN_REPLY => admin::HistoryList,
        SET_CHAT_TOPIC => chat::SetChatTopic,
        CHAT_TOPIC_CHANGED => chat::ChatTopicChanged,
        CHAT_INVITE => chat::ChatInvite,
        CHAT_INVITATION => chat::ChatInvitation,
        CREATE_FOLDER => file::CreateFolder,
        MOVE_TO_TRASH => file::MoveToTrash,
        FILE_FOLDER_INFO => file::FileInfo,
        SET_FILE_FOLDER_INFO => file::SetFileInfo,
        DOWNLOAD_FILE => transfer::DownloadFile,
        DOWNLOAD_FILE_REPLY => transfer::DownloadInfo,
        UPLOAD_FILE => transfer::UploadFile,
        LAUNCH_FILE => file::LaunchFile,
        VOLUME_INFO => file::VolumeInfo,
        SET_VOLUME_INFO => file::SetVolumeInfo,
        FILE_SEARCH => file::FileSearch,
        NEWS_MESSAGES => news::NewsMessages,
        NEWS_MESSAGE => news::NewsMessage,
        POST_NEWS_MESSAGE => news::PostNewsMessage,
        GET_TRACKER_SERVER_LIST => tracker::GetServerList,
        PROCESS_LIST => admin::ProcessList,
        GCONSOLE_DRAW => gconsole::Draw,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use super::*;

    /// The message types whose sections in `docs/protocol/messages/` hold each struct's table.
    fn documented() -> BTreeMap<String, Vec<u32>> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/protocol/messages");
        let mut structs = BTreeMap::<String, Vec<u32>>::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let page = std::fs::read_to_string(entry.unwrap().path()).unwrap();
            let mut kind: Option<u32> = None;
            for line in page.lines() {
                if line.starts_with('#') {
                    let anchor = line.split_once("<a id=\"m");
                    let number = anchor.and_then(|(_, rest)| rest.split_once('"'));
                    kind = number.and_then(|(number, _)| number.parse().ok()).or(kind);
                } else if let Some(rest) = line.strip_prefix("Struct `") {
                    let (name, _) = rest.split_once('`').unwrap();
                    structs.entry(name.to_owned()).or_default().extend(kind);
                }
            }
        }
        structs
    }

    #[test]
    fn each_type_is_the_documented_one() {
        let documented = documented();
        for &(path, kind) in PAYLOADS {
            let name = match path.rsplit("::").next().unwrap() {
                // Its own table is with 608 News Messages, which lists it.
                "NewsMessage" => "NewsMessageReply",
                name => name,
            };
            assert_eq!(documented.get(name), Some(&vec![kind.0]), "{name}");
        }
    }

    #[test]
    fn each_type_has_one_payload() {
        let kinds: BTreeMap<u32, &str> = PAYLOADS.iter().map(|&(path, k)| (k.0, path)).collect();
        assert_eq!(kinds.len(), PAYLOADS.len());
    }
}
