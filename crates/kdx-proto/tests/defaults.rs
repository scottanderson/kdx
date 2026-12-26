//! Each encoder writes its default value, and its decoder reads the bytes back.
//!
//! A debug build checks every field offset that an encoder or decoder names.

use kdx_proto::msg::admin::*;
use kdx_proto::msg::chat::*;
use kdx_proto::msg::file::*;
use kdx_proto::msg::gconsole::*;
use kdx_proto::msg::news::*;
use kdx_proto::msg::server_info::*;
use kdx_proto::msg::tracker::*;
use kdx_proto::msg::transfer::*;
use kdx_proto::msg::user::*;
use kdx_proto::msg::user_info::*;
use kdx_proto::msg::{EncodeError, PrivateMessage};

/// The bytes an encoder returns, whatever its return type.
trait Bytes {
    fn bytes(self) -> Vec<u8>;
}

impl Bytes for Vec<u8> {
    fn bytes(self) -> Vec<u8> {
        self
    }
}

impl<const N: usize> Bytes for [u8; N] {
    fn bytes(self) -> Vec<u8> {
        self.to_vec()
    }
}

impl Bytes for Result<Vec<u8>, EncodeError> {
    fn bytes(self) -> Vec<u8> {
        self.unwrap()
    }
}

macro_rules! check {
    ($($ty:ident $(:: $encode:ident / $decode:ident)?),* $(,)?) => {
        $(check!(@one $ty $(:: $encode / $decode)?);)*
    };
    (@one $ty:ident) => {
        let wire = $ty::default().encode().bytes();
        $ty::decode(&wire).unwrap_or_else(|e| panic!("{}: {e}", stringify!($ty)));
    };
    (@one $ty:ident :: encode_list / $decode:ident) => {
        let wire = $ty::encode_list(&[$ty::default()]).bytes();
        let list = $ty::$decode(&wire).unwrap_or_else(|e| panic!("{}: {e}", stringify!($ty)));
        assert_eq!(list.len(), 1, "{}", stringify!($ty));
    };
    (@one $ty:ident :: $encode:ident / $decode:ident) => {
        let wire = $ty::default().$encode().bytes();
        $ty::$decode(&wire).unwrap_or_else(|e| panic!("{}: {e}", stringify!($ty)));
    };
}

#[test]
fn defaults_decode() {
    check!(
        ExtraServerInfo,
        YourAddress,
        MonitoredConnection::encode_list / decode_list,
        DisconnectUser,
        DisconnectMessage,
        SendBroadcast,
        RcvBroadcast,
        ShutdownServer,
        HistoryList,
        AccountClassIndex,
        AccountClass::encode_info / decode_info,
        AccountClass::encode_set / decode_set,
        AccountClass::encode_list / decode_list,
        Account::encode_info / decode_info,
        Account::encode_set / decode_set,
        AccountListEntry::encode_list / decode_list,
        ProcessList,
        ExitTerminateProcess,
        GetFolderAccessList,
        FolderAccessItem::encode_list / decode_list,
        FolderAccess,
        ChatId,
        JoinChat,
        ChatWindowInfo,
        ChatUserChange,
        ChatText,
        SetChatTopic,
        ChatTopicChanged,
        ChatInvite,
        ChatInvitation,
        ChatListEntry::encode_list / decode_list,
        DccAddress::encode_list / decode_list,
        ChatRecord,
        ChatDeleted,
        FileListEntry::encode_list / decode_list,
        FileInfo,
        CreateFolder,
        SetFileInfo,
        VolumeInfo,
        SetVolumeInfo,
        CatalogStatus,
        FileSearch,
        FileSearchEntry::encode_list / decode_list,
        OpenWindow,
        Draw,
        Key,
        Mouse,
        NewsgroupEntry::encode_list / decode_list,
        NewsgroupInfo,
        NewsMessage,
        NewsMessages,
        PostNewsMessage,
        NewsMessageChange,
        NewsgroupId,
        NewsMessageId,
        ServerInfo,
        ServerGreeting,
        ServerSettings,
        MainSettings,
        GroupListEntry::encode_list / decode_list,
        GetServerList,
        TrackerStats,
        TrackerSettings,
        GeneralSettings,
        SettingsGroup::encode_list / decode_list,
        AdminSettings,
        DownloadFile,
        DownloadInfo,
        UploadReply,
        NotifySpeedLimit,
        GetUserInfo,
        UserInfo,
        UserRecord,
        UserRecord::encode_list / decode_list,
        UserDeparted,
        MiniUserIcon,
        MiniUserIconChanged,
        RegistrationNotice,
    );
}

#[test]
fn values_that_need_text_decode() {
    let message = PrivateMessage {
        text: b"hi".to_vec(),
        ..PrivateMessage::default()
    };
    assert!(PrivateMessage::decode(&message.encode()).is_ok());
    let upload = UploadFile {
        strings: FileStrings {
            name: b"file".to_vec(),
            ..FileStrings::default()
        },
        ..UploadFile::default()
    };
    assert!(UploadFile::decode(&upload.encode().unwrap()).is_ok());
}

#[test]
fn settings_records_decode() {
    let wire = TrackerEntry::default().encode().unwrap();
    assert!(TrackerEntry::decode_prefix(&wire).is_ok());
    let wire = AddressRule::default().encode().unwrap();
    assert!(AddressRule::decode_prefix(&wire).is_ok());
}
