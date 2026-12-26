//! Every parser returns a value or an error, and never panics, on any input.

#![allow(clippy::arithmetic_side_effects)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::*;

/// Every lab password the captures' notes give, as `tests/captures.rs` lists them.
const PASSWORDS: [&str; 7] = [
    "lab-only-pw!1",
    "lab-peer-pw!1",
    "lab-tracker-pw!1",
    "lab-tracker-pw!2",
    "rs-test-pw",
    "rs-test-pw2",
    "rs-test-pw3",
];

const PORTS: Ports = Ports {
    client_port: 10600,
    server_port: 10700,
    tracker_port: 10800,
    gconsole_port: 10900,
};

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

    /// Flips one to four random bits of `buf`.
    fn mutate(&mut self, buf: &mut [u8]) {
        if buf.is_empty() {
            return;
        }
        for _ in 0..1 + self.below(4) {
            let at = self.below(buf.len());
            buf[at] ^= 1 << self.below(8);
        }
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn keys() -> Vec<(String, AccountKey)> {
    let mut keys = vec![("empty password".to_owned(), AccountKey::EMPTY_PASSWORD)];
    keys.extend(
        PASSWORDS
            .iter()
            .map(|p| ((*p).to_owned(), AccountKey::from_password(p.as_bytes()))),
    );
    keys
}

/// The files in `dir` with `extension`, sorted.
fn files(dir: &Path, extension: &str) -> Vec<PathBuf> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == extension))
        .collect();
    paths.sort();
    paths
}

/// The capture files small enough to cut and mutate many times.
fn small_captures() -> Vec<Vec<u8>> {
    let captures: Vec<_> = files(&root().join("captures"), "pcapng")
        .iter()
        .map(|path| std::fs::read(path).unwrap())
        .filter(|bytes| bytes.len() <= 0x2_0000)
        .collect();
    assert!(captures.len() >= 10, "only {} captures", captures.len());
    captures
}

/// Every fixture stream, as `(c2s, s2c)`.
fn fixture_pairs() -> Vec<[Vec<u8>; 2]> {
    let dir = root().join("crates/kdx-proto/tests/fixtures");
    let pairs: Vec<_> = files(&dir, "bin")
        .iter()
        .filter_map(|path| {
            let c2s = path.to_str()?.strip_suffix(".c2s.bin")?;
            let s2c = std::fs::read(format!("{c2s}.s2c.bin")).ok()?;
            Some([std::fs::read(path).unwrap(), s2c])
        })
        .collect();
    assert!(pairs.len() >= 25, "only {} fixtures", pairs.len());
    pairs
}

fn stream(data: Vec<u8>) -> Stream {
    let frames = if data.is_empty() {
        Vec::new()
    } else {
        vec![(0, 1)]
    };
    Stream { data, frames }
}

/// Dissects a capture file as `main` does, discarding the output.
fn dissect_capture(bytes: &[u8], keys: &[(String, AccountKey)]) {
    let Ok(frames) = parse_frames(bytes) else {
        return;
    };
    let any = "0.0.0.0:0".parse().unwrap();
    for frame in &frames {
        if let Some((_, _, Transport::Udp(payload))) = parse_transport(frame) {
            registration(frame.number, any, any, &payload);
        }
    }
    for flows in connections(&frames, &PORTS).values() {
        let streams = [reassemble(&flows[0]), reassemble(&flows[1])];
        dissect(&streams, keys, &mut Vec::new());
    }
}

/// Prints a payload as `kind`, and returns whether it decoded to some fields.
fn describe(kind: MessageType, payload: &[u8]) -> bool {
    let report = payload::describe(kind, payload, "");
    let printed = !report.fields.is_empty();
    write_report(&mut String::new(), report, payload, "");
    printed
}

/// Every message type with a codec.
fn known_kinds() -> BTreeSet<MessageType> {
    let kinds: BTreeSet<_> = (0..0x2000)
        .map(MessageType)
        .filter(|&kind| payload::describe(kind, &[], "").outcome != payload::Outcome::NoCodec)
        .collect();
    assert!(kinds.len() >= 100, "only {} types", kinds.len());
    kinds
}

/// The decrypted messages of the fixture streams that a lab password or a session key opens.
fn fixture_payloads() -> Vec<(MessageType, Vec<u8>)> {
    let mut keys: Vec<_> = keys().into_iter().map(|(_, key)| key).collect();
    let pairs = fixture_pairs();
    // A transfer connection uses the session key that a 105 Server Info carries.
    for data in pairs.iter().flatten() {
        let messages = keys.iter().flat_map(|key| messages(data, key));
        let infos = messages.filter(|(kind, _)| *kind == MessageType::SERVER_INFO);
        let session_keys: Vec<_> = infos
            .map(|(_, payload)| ServerInfo::decode(&payload).unwrap().session_key)
            .collect();
        keys.extend(session_keys);
    }
    let payloads: Vec<_> = pairs
        .iter()
        .flatten()
        .flat_map(|data| keys.iter().flat_map(|key| messages(data, key)))
        .collect();
    assert!(payloads.len() >= 500, "only {} payloads", payloads.len());
    payloads
}

/// The messages of `data` up to the first that `key` does not open.
fn messages(data: &[u8], key: &AccountKey) -> Vec<(MessageType, Vec<u8>)> {
    let mut messages = Vec::new();
    let Ok((hello, hello_len)) = Hello::decode_prefix(data) else {
        return messages;
    };
    let scramble = if hello.sub_protocol == SUB_PROTOCOL_GCONSOLE {
        Scramble::GConsole
    } else {
        Scramble::Kdx
    };
    let cipher = SessionCipher::new(key).with_scramble(scramble);
    let mut at = hello_len + Proof::LEN;
    while let Some(block) = data.get(at..).and_then(|rest| rest.first_chunk()) {
        let Ok(header) = cipher.open_data_header(block) else {
            break;
        };
        let Ok(payload) = cipher.open_payload(&header, &data[at + Header::LEN..]) else {
            break;
        };
        at += Header::LEN + header.padded_len() as usize;
        messages.push((header.kind, payload));
    }
    messages
}

#[test]
fn random_and_constant_captures() {
    let keys = keys();
    for fill in [0x00, 0x0a, 0xd4, 0xff] {
        for len in 0..0x100 {
            dissect_capture(&vec![fill; len], &keys);
        }
    }
    let mut rng = XorShift(0x9e37_79b9_7f4a_7c15);
    for _ in 0..2000 {
        let len = rng.below(0x200);
        let mut bytes = rng.bytes(len);
        // Start some with each magic number, so the readers get past it.
        let magic: &[u8] = match rng.below(3) {
            0 => &PCAPNG_MAGIC,
            1 => &[0xd4, 0xc3, 0xb2, 0xa1],
            _ => &[],
        };
        bytes.splice(0..0, magic.iter().copied());
        dissect_capture(&bytes, &keys);
    }
}

#[test]
fn cut_and_mutated_captures() {
    let keys = keys();
    let mut rng = XorShift(0x2545_f491_4f6c_dd1d);
    for capture in small_captures() {
        for len in (0..0x100).chain((0..32).map(|_| rng.below(capture.len()))) {
            dissect_capture(&capture[..len], &keys);
        }
        for _ in 0..32 {
            let mut bytes = capture.clone();
            rng.mutate(&mut bytes);
            dissect_capture(&bytes, &keys);
        }
    }
}

/// The same captures as pcap files, cut and mutated.
#[test]
fn cut_and_mutated_pcap_files() {
    let keys = keys();
    let mut rng = XorShift(0x3c6e_f372_fe94_f82b);
    for capture in small_captures().iter().take(4) {
        let frames = parse_frames(capture).unwrap();
        let header = pcap_file::pcap::PcapHeader {
            datalink: frames[0].link,
            ..Default::default()
        };
        let mut writer = pcap_file::pcap::PcapWriter::with_header(Vec::new(), header).unwrap();
        for frame in &frames {
            let packet = pcap_file::pcap::PcapPacket::new(
                std::time::Duration::ZERO,
                frame.data.len() as u32,
                &frame.data,
            );
            writer.write_packet(&packet).unwrap();
        }
        let pcap = writer.into_writer();
        assert_eq!(parse_frames(&pcap).unwrap().len(), frames.len());
        for len in (0..0x80).chain((0..16).map(|_| rng.below(pcap.len()))) {
            dissect_capture(&pcap[..len], &keys);
        }
        for _ in 0..16 {
            let mut bytes = pcap.clone();
            rng.mutate(&mut bytes);
            dissect_capture(&bytes, &keys);
        }
    }
}

#[test]
fn every_link_type() {
    let mut rng = XorShift(0xdead_beef_cafe_f00d);
    let links = [
        DataLink::ETHERNET,
        DataLink::LINUX_SLL,
        DataLink::RAW,
        DataLink::IPV4,
        DataLink::IPV6,
        DataLink::NULL,
        DataLink::LOOP,
    ];
    for round in 0..4000 {
        let len = rng.below(0x80);
        let data = rng.bytes(len);
        let frame = Frame {
            number: 1,
            link: links[round % links.len()],
            data,
        };
        let _ = parse_transport(&frame);
    }
}

#[test]
fn random_segments() {
    let mut rng = XorShift(0x1234_5678_9abc_def0);
    for _ in 0..2000 {
        let base = rng.next() as u32;
        let segments = (0..rng.below(8))
            .map(|frame| {
                let len = rng.below(0x40);
                Segment {
                    frame,
                    seq: base.wrapping_add(rng.below(0x80) as u32).wrapping_sub(0x10),
                    payload: rng.bytes(len),
                }
            })
            .collect();
        let isn = (rng.below(2) == 0).then(|| base.wrapping_sub(1));
        let flow = Flow { isn, segments };
        let s = reassemble(&flow);
        for at in 0..=s.data.len() {
            s.frame_at(at);
        }
    }
}

#[test]
fn cut_and_mutated_fixture_streams() {
    let keys = keys();
    let mut rng = XorShift(0x0bad_c0de_dead_10cc);
    let mut messages = 0;
    for pair in fixture_pairs() {
        let mut items = Vec::new();
        dissect(&pair.clone().map(stream), &keys, &mut items);
        messages += items
            .iter()
            .filter(|item| matches!(item.what, What::Message { .. }))
            .count();
        for side in 0..2 {
            let cuts = (0..0x60).chain((0..8).map(|_| rng.below(pair[side].len() + 1)));
            for cut in cuts.filter(|&cut| cut <= pair[side].len()) {
                let mut streams = pair.clone();
                streams[side].truncate(cut);
                dissect(&streams.map(stream), &keys, &mut Vec::new());
            }
            for _ in 0..8 {
                let mut streams = pair.clone();
                rng.mutate(&mut streams[side]);
                dissect(&streams.map(stream), &keys, &mut Vec::new());
            }
        }
    }
    assert!(messages >= 500, "only {messages} messages");
}

/// Constant, random, cut, and mutated payloads; together they print the fields of every type.
#[test]
fn payloads_of_every_type() {
    let kinds = known_kinds();
    let mut printed = BTreeSet::new();
    let mut describe_all = |payload: &[u8]| {
        printed.extend(kinds.iter().filter(|&&kind| describe(kind, payload)));
    };
    for fill in [0x00, 0x01, 0x7f, 0xff] {
        for len in 0..0x80 {
            describe_all(&vec![fill; len]);
        }
    }
    let mut rng = XorShift(0x5851_f42d_4c95_7f2d);
    for round in 0..300 {
        let len = rng.below(0x200);
        let mut payload = rng.bytes(len);
        // Small counts and lengths reach past the headers more often.
        if round % 2 == 0 {
            for b in payload.iter_mut().step_by(3) {
                *b &= 0x0f;
            }
        }
        describe_all(&payload);
    }

    for (kind, payload) in fixture_payloads() {
        let payload = &payload[..payload.len().min(0x4000)];
        if describe(kind, payload) {
            printed.insert(kind);
        }
        let cuts = (0..payload.len().min(0x40)).chain((0..4).map(|_| rng.below(payload.len() + 1)));
        for cut in cuts {
            describe(kind, &payload[..cut]);
        }
        for _ in 0..4 {
            let mut bytes = payload.to_vec();
            rng.mutate(&mut bytes);
            describe(kind, &bytes);
        }
    }
    let missing: Vec<_> = kinds.difference(&printed).collect();
    assert!(missing.is_empty(), "no fields printed for {missing:?}");
}

#[test]
fn far_times() {
    for ms in [0, 1, u64::MAX / 2, u64::MAX - 1, u64::MAX] {
        time_1900(ms);
    }
}
