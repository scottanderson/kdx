//! The decoders return a frame, nothing, or an error, and never panic, on any input.
//!
//! Each run also checks that decoding ends and that the read buffer stays bounded.

use std::path::Path;

use bytes::{Bytes, BytesMut};
use kdx_codec::{Frame, HandshakeCodec, SessionCodec};
use kdx_proto::session::{Header, MessageType, Scramble, CLIENT_MAX_PAYLOAD_LEN};
use kdx_proto::AccountKey;
use tokio_util::codec::{Decoder, Encoder};

/// The password of most fixture connections.
const PASSWORD: &[u8] = b"lab-only-pw!1";

/// Read sizes, so frames split at every kind of boundary.
const PIECES: [usize; 4] = [1, 13, 0x5b4, usize::MAX];

/// Most bytes a decoder may hold beyond its input: one payload and one data window,
/// with room for `BytesMut` to double its capacity.
const SLACK: usize = 2 * (CLIENT_MAX_PAYLOAD_LEN as usize + 0x10000);

/// A small deterministic generator, so a failure repeats.
struct XorShift(u64);

impl XorShift {
    const fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    const fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn bytes(&mut self, len: usize) -> Vec<u8> {
        (0..len).map(|_| self.next() as u8).collect()
    }
}

/// Feeds `input` to `codec` in reads of `piece` bytes, then ends the stream.
///
/// Returns `None` once the decoder fails.
fn drive<D: Decoder>(codec: &mut D, buf: &mut BytesMut, input: &[u8], piece: usize) -> Option<()> {
    let limit = input.len() + 2;
    let mut calls = 0;
    for chunk in input.chunks(piece.clamp(1, input.len().max(1))) {
        buf.extend_from_slice(chunk);
        loop {
            calls += 1;
            assert!(calls <= 2 * limit, "decoder does not end");
            let decoded = codec.decode(buf);
            assert!(
                buf.capacity() <= input.len() + SLACK,
                "buffer grew to {}",
                buf.capacity()
            );
            match decoded {
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => return None,
            }
        }
    }
    Some(())
}

/// Runs the handshake codec on `input`, then a client's and a server's session codec on
/// what follows.
fn decode_stream(input: &[u8], key: &AccountKey, piece: usize) {
    let mut handshake = HandshakeCodec::new();
    let mut buf = BytesMut::new();
    let mut fed = 0;
    // Feed the handshake codec only until it is done, so the session codec sees the rest.
    for chunk in input.chunks(piece.clamp(1, input.len().max(1))) {
        fed += chunk.len();
        buf.extend_from_slice(chunk);
        loop {
            match handshake.decode(&mut buf) {
                Ok(Some(_)) if handshake.is_done() => break,
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => return,
            }
        }
        if handshake.is_done() {
            break;
        }
    }
    if !handshake.is_done() {
        let _ = handshake.decode_eof(&mut buf);
        return;
    }
    for mut session in [SessionCodec::client(key), SessionCodec::server(key)] {
        let mut buf = buf.clone();
        if drive(&mut session, &mut buf, &input[fed..], piece).is_some() {
            let _ = session.decode_eof(&mut buf);
        }
    }
}

/// Runs only a client's and a server's session codec, of each scramble, on `input`.
fn decode_session(input: &[u8], key: &AccountKey, piece: usize) {
    for scramble in [Scramble::Kdx, Scramble::GConsole] {
        for codec in [SessionCodec::client(key), SessionCodec::server(key)] {
            let mut session = codec.with_scramble(scramble);
            let mut buf = BytesMut::new();
            if drive(&mut session, &mut buf, input, piece).is_some() {
                let _ = session.decode_eof(&mut buf);
            }
        }
    }
}

fn fixtures() -> Vec<Vec<u8>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../kdx-proto/tests/fixtures");
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "bin"))
        .collect();
    paths.sort();
    assert!(paths.len() >= 50, "only {} fixtures", paths.len());
    paths
        .iter()
        .map(|path| std::fs::read(path).unwrap())
        .collect()
}

#[test]
fn every_prefix_of_constant_bytes() {
    let key = AccountKey::from_password(PASSWORD);
    for fill in [0x00, 0x01, 0x80, 0xff] {
        let buf = vec![fill; 0x200];
        for len in 0..=buf.len() {
            decode_stream(&buf[..len], &key, usize::MAX);
            decode_session(&buf[..len], &key, usize::MAX);
        }
    }
}

#[test]
fn random_bytes() {
    let key = AccountKey::from_password(PASSWORD);
    let mut rng = XorShift(0x9e37_79b9_7f4a_7c15);
    for round in 0..500 {
        let len = rng.below(0x400);
        let input = rng.bytes(len);
        let piece = PIECES[round % PIECES.len()];
        decode_stream(&input, &key, piece);
        decode_session(&input, &key, piece);
    }
}

#[test]
fn truncated_and_mutated_fixtures() {
    let key = AccountKey::from_password(PASSWORD);
    let mut rng = XorShift(0x2545_f491_4f6c_dd1d);
    for stream in fixtures() {
        // Cut each stream at a few points and through the handshake.
        let cuts = (0..0x80).chain((0..8).map(|_| rng.below(stream.len() + 1)));
        for cut in cuts.filter(|&cut| cut <= stream.len()) {
            decode_stream(&stream[..cut], &key, 0x5b4);
        }
        for round in 0..8 {
            let mut input = stream.clone();
            if input.is_empty() {
                break;
            }
            for _ in 0..1 + rng.below(4) {
                let at = rng.below(input.len());
                input[at] ^= 1 << rng.below(8);
            }
            decode_stream(&input, &key, PIECES[round % PIECES.len()]);
        }
    }
}

/// Encodes frames with random headers, then decodes them whole, cut, and mutated.
#[test]
fn random_headers_and_data_streams() {
    let key = AccountKey::from_password(PASSWORD);
    let mut rng = XorShift(0xdead_beef_cafe_f00d);
    let kinds = [
        MessageType::DOWNLOAD_FILE_DATA,
        MessageType::UPLOAD_FILE_DATA,
        MessageType::STATUS,
        MessageType(0),
        MessageType(rng.next() as u32),
    ];
    for round in 0..300 {
        let mut encoder = SessionCodec::client(&key);
        let mut wire = BytesMut::new();
        for _ in 0..1 + rng.below(4) {
            let kind = kinds[rng.below(kinds.len())];
            let txid = if rng.below(8) == 0 {
                0
            } else {
                rng.next() as u32
            };
            let flags = rng.next() as u8;
            // The last arm is mostly too long for a header, which the encoder refuses.
            let len = match rng.below(5) {
                0 => 0,
                1 => rng.below(0x40) as u64,
                2 => rng.below(0x30000) as u64,
                3 => rng.next() & Header::MAX_LEN,
                _ => rng.next(),
            };
            let header = Header {
                txid,
                kind,
                flags,
                len,
            };
            if kind.opens_data_stream() {
                let _ = encoder.encode(Frame::DataHeader(header), &mut wire);
                let n = rng.below(0x200).min(len as usize);
                let data = rng.bytes(n);
                let _ = encoder.encode(Frame::Data(Bytes::from(data)), &mut wire);
                break;
            }
            let payload = rng.bytes((len as usize).min(0x300));
            let _ = encoder.encode(Frame::Message(header, Bytes::from(payload)), &mut wire);
        }
        let piece = PIECES[round % PIECES.len()];
        decode_session(&wire, &key, piece);
        let cut = rng.below(wire.len() + 1);
        decode_session(&wire[..cut], &key, piece);
        if !wire.is_empty() {
            let at = rng.below(wire.len());
            wire[at] ^= 1 << rng.below(8);
            decode_session(&wire, &key, piece);
        }
    }
}
