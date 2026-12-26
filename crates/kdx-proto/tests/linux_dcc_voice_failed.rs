//! Checks against `captures/linux-dcc-voice-failed.pcapng`: two copies of
//! Client 1.620 for Linux, B connecting to A's DCC listener.

use kdx_proto::msg::chat::DccAddress;
use kdx_proto::msg::dcc::{Skpk, StartVoiceReply, VoiceFormat};
use kdx_proto::msg::user::UserId;
use kdx_proto::session::{MessageType, SessionCipher};
use kdx_proto::AccountKey;

mod common;

const PRIMARY_C2S: &[u8] = include_bytes!("fixtures/linux-dcc-voice-failed-45702.c2s.bin");
const PRIMARY_S2C: &[u8] = include_bytes!("fixtures/linux-dcc-voice-failed-45702.s2c.bin");
const SERVER_S2C: &[u8] = include_bytes!("fixtures/linux-dcc-voice-failed-43114.s2c.bin");
// B's second primary connection to A, and B's two voice connections to A.
const PRIMARY2_S2C: &[u8] = include_bytes!("fixtures/linux-dcc-voice-failed-39968.s2c.bin");
const REFUSED_C2S: &[u8] = include_bytes!("fixtures/linux-dcc-voice-failed-50606.c2s.bin");
const REFUSED_S2C: &[u8] = include_bytes!("fixtures/linux-dcc-voice-failed-50606.s2c.bin");
const VOICE_C2S: &[u8] = include_bytes!("fixtures/linux-dcc-voice-failed-39972.c2s.bin");
const VOICE_S2C: &[u8] = include_bytes!("fixtures/linux-dcc-voice-failed-39972.s2c.bin");

/// The 117 SKPK payload on one stream of the primary connection, which logs in with no password.
fn skpk_wire(stream: &[u8]) -> Vec<u8> {
    let cipher = SessionCipher::new(&AccountKey::EMPTY_PASSWORD);
    common::messages(stream, &cipher)
        .into_iter()
        .find(|(header, _)| header.kind == MessageType::SKPK)
        .map(|(_, payload)| payload)
        .unwrap()
}

#[test]
fn skpk() {
    // Frame 22 from B, frame 25 from A.
    for (stream, connection_id) in [(PRIMARY_C2S, 4), (PRIMARY_S2C, 2)] {
        let wire = skpk_wire(stream);
        let skpk = Skpk::decode(&wire).unwrap();
        assert_eq!(skpk.dcc_port, 10600);
        assert_eq!(skpk.connection_id, connection_id);
        assert_eq!(skpk.client_version, 1620);
        assert_eq!(skpk.encode()[..], wire);
    }
}

#[test]
fn chat_dcc_addresses() {
    // Frames 109 and 155: the server lists A's listener for B. Padding is 0x22.
    let cipher = SessionCipher::new(&AccountKey::EMPTY_PASSWORD);
    let replies: Vec<_> = common::messages(SERVER_S2C, &cipher)
        .into_iter()
        .filter(|(header, _)| header.kind == MessageType::CHAT_DCC_ADDRESSES)
        .collect();
    assert_eq!(replies.len(), 2);
    for (_, wire) in replies {
        let list = DccAddress::decode_list(&wire).unwrap();
        assert_eq!(
            list,
            [DccAddress {
                user_id: UserId(1),
                address: b"127.0.0.1:10600".to_vec(),
                padding: vec![0x22],
                ..Default::default()
            }]
        );
        assert_eq!(DccAddress::encode_list(&list).unwrap(), wire);
    }
}

/// Both streams of a voice connection, keyed with the key from A's 117 SKPK on `primary_s2c`.
fn voice_messages(primary_s2c: &[u8], c2s: &[u8], s2c: &[u8]) -> Vec<(MessageType, Vec<u8>)> {
    let key = Skpk::decode(&skpk_wire(primary_s2c)).unwrap().key;
    let cipher = SessionCipher::new(&key);
    let mut all = common::messages(c2s, &cipher);
    all.extend(common::messages(s2c, &cipher));
    all.into_iter().map(|(h, p)| (h.kind, p)).collect()
}

#[test]
fn start_voice_refused() {
    // Frame 40: A's Voice Controls window is closed.
    let all = voice_messages(PRIMARY_S2C, REFUSED_C2S, REFUSED_S2C);
    let (_, wire) = all
        .iter()
        .find(|(kind, _)| *kind == MessageType::START_VOICE_REPLY)
        .unwrap();
    let reply = StartVoiceReply::decode(wire).unwrap();
    assert_eq!(reply.result, StartVoiceReply::CONTROLS_CLOSED);
    assert!(!reply.accepted());
    assert_eq!(reply.encode().as_slice(), wire);
}

#[test]
fn start_voice_and_format() {
    // Frame 135 accepts the call; frames 136 and 138 carry each side's format.
    let all = voice_messages(PRIMARY2_S2C, VOICE_C2S, VOICE_S2C);
    let (_, wire) = all
        .iter()
        .find(|(kind, _)| *kind == MessageType::START_VOICE_REPLY)
        .unwrap();
    let reply = StartVoiceReply::decode(wire).unwrap();
    assert!(reply.accepted());
    assert_eq!(reply.encode().as_slice(), wire);

    let formats: Vec<_> = all
        .iter()
        .filter(|(kind, _)| *kind == MessageType::SET_VOICE_FORMAT)
        .map(|(_, wire)| wire)
        .collect();
    assert_eq!(formats.len(), 2);
    for wire in formats {
        let format = VoiceFormat::decode(wire).unwrap();
        assert_eq!(
            format,
            VoiceFormat {
                sample_rate: 11025,
                codec: VoiceFormat::ADPCM,
                buffer_ms: 500,
                channels: 1,
                bits_per_sample: 16,
                ..Default::default()
            }
        );
        assert_eq!(format.encode().as_slice(), wire);
    }
}
