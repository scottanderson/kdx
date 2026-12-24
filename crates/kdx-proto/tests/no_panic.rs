//! Every decoder returns a value or an error, and never panics, on any input.

use kdx_proto::handshake::{Hello, Proof};
use kdx_proto::msg::admin::*;
use kdx_proto::msg::chat::*;
use kdx_proto::msg::dcc::*;
use kdx_proto::msg::file::*;
use kdx_proto::msg::gconsole::*;
use kdx_proto::msg::news::*;
use kdx_proto::msg::server_info::*;
use kdx_proto::msg::tracker::*;
use kdx_proto::msg::transfer::*;
use kdx_proto::msg::user::*;
use kdx_proto::msg::user_info::*;
use kdx_proto::msg::view_display::*;
use kdx_proto::msg::{FilePath, PrivateMessage, Status};
use kdx_proto::registration::Registration;

/// Runs each decoder on `buf`, discarding the results.
fn decode_all(buf: &[u8]) {
    macro_rules! run {
        ($($decode:expr),* $(,)?) => {
            $(let _ = $decode(buf);)*
        };
    }
    run!(
        ExtraServerInfo::decode,
        YourAddress::decode,
        MonitoredConnection::decode_list,
        DisconnectUser::decode,
        DisconnectMessage::decode,
        SendBroadcast::decode,
        RcvBroadcast::decode,
        ShutdownServer::decode,
        HistoryRecord::decode_added,
        HistoryList::decode,
        AccountLogin::decode,
        AccountClassIndex::decode,
        ChangeOwnPassword::decode,
        AccountClass::decode_info,
        AccountClass::decode_set,
        AccountClass::decode_list,
        Account::decode_create,
        Account::decode_info,
        Account::decode_set,
        AccountListEntry::decode_list,
        ProcessList::decode,
        ExitTerminateProcess::decode,
        FolderAccessName::decode,
        GetFolderAccessList::decode,
        FolderAccessItem::decode_list,
        FolderAccess::decode,
        ChatId::decode,
        JoinChat::decode,
        ChatWindowInfo::decode,
        ChatUserChange::decode,
        ChatText::decode,
        SetChatTopic::decode,
        ChatTopicChanged::decode,
        ChatInvite::decode,
        ChatInvitation::decode,
        ChatListEntry::decode_list,
        DccAddress::decode_list,
        ChatRecord::decode,
        ChatRecord::decode_prefix,
        ChatDeleted::decode,
        Skpk::decode,
        StartVoiceReply::decode,
        VoiceFormat::decode,
        FileData::decode,
        FileListEntry::decode_list,
        FileInfo::decode,
        CreateFolder::decode,
        MoveItems::decode,
        MoveToTrash::decode,
        SetFileInfo::decode,
        VolumeInfo::decode,
        SetVolumeInfo::decode,
        LaunchFile::decode,
        GenerateCatalog::decode,
        CatalogStatus::decode,
        FileSearch::decode,
        FileSearchEntry::decode_list,
        OpenWindow::decode,
        Draw::decode,
        Key::decode,
        Mouse::decode,
        NewsgroupEntry::decode_list,
        NewsgroupInfo::decode,
        NewsMessage::decode,
        NewsMessage::decode_prefix,
        NewsMessages::decode,
        PostNewsMessage::decode,
        NewsMessageChange::decode,
        NewsgroupId::decode,
        NewsMessageId::decode,
        FilePath::decode,
        FilePath::decode_prefix,
        FilePath::decode_delimited,
        PrivateMessage::decode,
        ServerInfo::decode,
        ServerIcon::decode,
        ServerGreeting::decode,
        ServerSettings::decode,
        MainSettings::decode,
        TrackerEntry::decode_prefix,
        AddressRule::decode_prefix,
        Status::decode,
        GroupListEntry::decode_list,
        GetServerList::decode,
        ServerListEntry::decode_list,
        TrackerStats::decode,
        TrackerSettings::decode,
        GeneralSettings::decode,
        SettingsGroup::decode_list,
        AdminSettings::decode,
        DownloadFile::decode,
        DownloadInfo::decode,
        UploadFile::decode,
        UploadReply::decode,
        NotifySpeedLimit::decode,
        GetUserInfo::decode,
        UserInfo::decode,
        UserRecord::decode,
        UserRecord::decode_prefix,
        UserRecord::decode_list,
        UserDeparted::decode,
        MiniUserIcon::decode,
        MiniUserIconChanged::decode,
        RegistrationNotice::decode,
        ViewDisplayParams::decode,
        ViewDisplayUpdate::decode,
        ViewDisplayMouse::decode,
        ViewDisplayKeyboard::decode,
        Hello::decode_prefix,
        Proof::decode,
        Registration::decode,
    );
}

/// A small deterministic generator, so a failure repeats.
struct XorShift(u64);

impl XorShift {
    const fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next() as u8).collect()
    }
}

#[test]
fn every_prefix_of_constant_bytes() {
    for fill in [0x00, 0x01, 0x04, 0x7f, 0xff] {
        let buf = vec![fill; 0x400];
        for len in 0..=buf.len() {
            decode_all(&buf[..len]);
        }
    }
}

#[test]
fn random_bytes() {
    let mut rng = XorShift(0x9e37_79b9_7f4a_7c15);
    for round in 0..2000 {
        let len = (rng.next() % 0x300) as usize;
        let mut buf = rng.bytes(len);
        // Small counts and lengths reach past the headers more often.
        if round % 2 == 0 {
            for b in buf.iter_mut().step_by(3) {
                *b &= 0x0f;
            }
        }
        decode_all(&buf);
    }
}
