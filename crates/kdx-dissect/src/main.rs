//! Decodes KDX connections in a pcap or pcapng capture.
//!
//! Prints each UDP registration sent to the tracker port. Then, for each TCP connection
//! to the client, server, tracker, or GConsole port, prints both handshakes, finds the
//! account key from the candidate passwords, then decrypts every session message in
//! capture order and prints the fields of its payload. A payload gets a hex dump only when
//! no codec reproduces it.
//!
//! A malformed capture gives an error or a stopped connection, never a panic.

#![warn(
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::string_slice,
    clippy::todo,
    clippy::unimplemented,
    clippy::unreachable,
    clippy::unwrap_used
)]

mod fields;
mod payload;

#[cfg(test)]
mod doc_tables;
#[cfg(test)]
mod no_panic;

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser;
use etherparse::{NetSlice, SlicedPacket, TransportSlice};
use kdx_proto::handshake::{compute_auth, Hello, Proof, SUB_PROTOCOL_GCONSOLE};
use kdx_proto::msg::dcc::Skpk;
use kdx_proto::msg::{FilePath, ServerInfo};
use kdx_proto::session::{Header, Scramble, SessionCipher};
use kdx_proto::{AccountKey, MessageType};
use pcap_file::pcap::PcapReader;
use pcap_file::pcapng::{Block, PcapNgReader};
use pcap_file::DataLink;

/// Longest payload prefix to hex dump; file data can run to megabytes.
const MAX_DUMP: usize = 0x400;
/// The block type that starts a pcapng file, its Section Header Block.
const PCAPNG_MAGIC: [u8; 4] = [0x0a, 0x0d, 0x0d, 0x0a];

#[derive(Parser)]
#[command(about = "Decode KDX traffic from a packet capture")]
struct Args {
    /// pcap or pcapng file.
    capture: PathBuf,
    #[command(flatten)]
    ports: Ports,
    /// Candidate account password; repeat for several. The empty password is always tried.
    #[arg(long = "password", short)]
    passwords: Vec<String>,
    /// Write each connection's reassembled streams to DIR as `<source port>.c2s.bin` and `.s2c.bin`.
    #[arg(long, value_name = "DIR")]
    export: Option<PathBuf>,
    /// Print only a fenced inventory: one line per hello, proof, message and
    /// registration, in frame order, as the capture notes carry it.
    #[arg(long)]
    inventory: bool,
}

/// The ports the capture's programs listen on.
#[derive(clap::Args)]
struct Ports {
    /// Client port, where a client connects to another client (DCC).
    #[arg(long, default_value_t = 10600)]
    client_port: u16,
    /// Server port, where a client connects to a server.
    #[arg(long, default_value_t = 10700)]
    server_port: u16,
    /// Tracker port, where a client connects to a tracker and a server sends registrations.
    #[arg(long, default_value_t = 10800)]
    tracker_port: u16,
    /// GConsole port, where a client connects to a GConsole peer.
    #[arg(long, default_value_t = 10900)]
    gconsole_port: u16,
}

impl Ports {
    /// Each TCP port with the name of the connections to it, in port order.
    const fn tcp(&self) -> [(u16, &'static str); 4] {
        [
            (self.client_port, "DCC connection"),
            (self.server_port, "server connection"),
            (self.tracker_port, "tracker connection"),
            (self.gconsole_port, "GConsole connection"),
        ]
    }

    /// The name of connections to `port`, or `None` if no program listens on it.
    fn kind(&self, port: u16) -> Option<&'static str> {
        self.tcp()
            .into_iter()
            .find(|&(p, _)| p == port)
            .map(|(_, kind)| kind)
    }

    /// Whether a program listens on TCP `port`.
    fn contains(&self, port: u16) -> bool {
        self.kind(port).is_some()
    }
}

impl std::fmt::Display for Ports {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [(a, _), (b, _), (c, _), (d, _)] = self.tcp();
        write!(f, "{a}, {b}, {c}, or {d}")
    }
}

/// One captured frame, numbered from 1 as in Wireshark.
struct Frame {
    number: usize,
    link: DataLink,
    data: Vec<u8>,
}

/// A TCP segment with payload.
struct Segment {
    frame: usize,
    seq: u32,
    payload: Vec<u8>,
}

/// One direction of a TCP connection.
#[derive(Default)]
struct Flow {
    isn: Option<u32>,
    segments: Vec<Segment>,
}

/// A reassembled byte stream and the frame that carried each byte range.
struct Stream {
    data: Vec<u8>,
    /// `(start offset, frame number)`, sorted by offset.
    frames: Vec<(usize, usize)>,
}

impl Stream {
    /// The frame that carried the byte at `offset`, or 0 for an empty stream.
    fn frame_at(&self, offset: usize) -> usize {
        let i = self.frames.partition_point(|&(start, _)| start <= offset);
        self.frames
            .get(i.saturating_sub(1))
            .map_or(0, |&(_, frame)| frame)
    }

    /// The first frame of the stream, if it carried any bytes.
    fn first_frame(&self) -> Option<usize> {
        self.frames.first().map(|&(_, frame)| frame)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Dir {
    ClientToServer,
    ServerToClient,
}

impl std::fmt::Display for Dir {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ClientToServer => "C->S",
            Self::ServerToClient => "S->C",
        })
    }
}

fn main() -> Result<()> {
    let args = Args::parse();
    let frames = read_frames(&args.capture)?;

    let ports = &args.ports;
    let mut registered = false;
    let mut inventory: Vec<(usize, usize, String)> = Vec::new();
    for frame in &frames {
        if let Some((src, dst, Transport::Udp(payload))) = parse_transport(frame) {
            if dst.port() != ports.tracker_port {
                continue;
            }
            registered = true;
            if args.inventory {
                inventory.push((
                    frame.number,
                    0,
                    format!("{}  C->T  {src} -> {dst}  UDP registration", frame.number),
                ));
            } else {
                print!("{}", registration(frame.number, src, dst, &payload));
            }
        }
    }
    let connections = connections(&frames, ports);

    let mut keys = vec![("empty password".to_string(), AccountKey::EMPTY_PASSWORD)];
    for (n, password) in (1_usize..).zip(&args.passwords) {
        keys.push((
            format!("--password #{n}"),
            AccountKey::from_password(password.as_bytes()),
        ));
    }

    if registered && !args.inventory {
        println!();
    }
    if connections.is_empty() && !args.inventory {
        println!("no TCP connections on port {ports}");
    }
    let mut pending = Vec::new();
    for ((client, server), [c2s, s2c]) in &connections {
        let streams = [reassemble(c2s), reassemble(s2c)];
        if let Some(dir) = &args.export {
            for (stream, suffix) in streams.iter().zip(["c2s", "s2c"]) {
                let path = dir.join(format!("{}.{suffix}.bin", client.port()));
                std::fs::write(&path, &stream.data)
                    .with_context(|| format!("writing {}", path.display()))?;
            }
        }
        // Each connection is to a listening port.
        let kind = ports.kind(server.port()).unwrap_or("connection");
        pending.push((
            format!("{kind} {client} -> {server}\n"),
            streams,
            None,
            format!("{client} -> {server}"),
        ));
    }

    // Transfer and DCC secondary connections use a key from another connection's
    // 105 Server Info or 117 SKPK, so retry until no new key turns up.
    loop {
        let mut found = Vec::new();
        for (_, streams, output, _) in pending.iter_mut().filter(|(_, _, o, _)| o.is_none()) {
            let mut items = Vec::new();
            if let Some(new_keys) = dissect(streams, &keys, &mut items) {
                found.extend(new_keys);
                *output = Some(items);
            }
        }
        if found.is_empty() {
            break;
        }
        keys.extend(found);
    }

    for (flow, (title, streams, output, conn)) in (1_usize..).zip(pending) {
        let items = output.unwrap_or_else(|| {
            let mut items = Vec::new();
            dissect(&streams, &keys, &mut items);
            let (frame, dir) = items
                .last()
                .map_or_else(|| (0, Dir::ClientToServer), |item| (item.frame, item.dir));
            items.push(Item {
                frame,
                dir,
                what: What::Stopped(
                    "no candidate key matches the client's proof; try --password".to_owned(),
                ),
                detail: String::new(),
            });
            items
        });
        if args.inventory {
            inventory.extend(items.iter().filter_map(|item| {
                let what = item.inventory()?;
                Some((
                    item.frame,
                    flow,
                    format!("{}  {}  {conn}  {what}", item.frame, item.dir),
                ))
            }));
        } else {
            let mut out = title;
            for item in &items {
                item.write_text(&mut out);
            }
            println!("{out}");
        }
    }
    if args.inventory {
        inventory.sort_by_key(|(frame, flow, _)| (*frame, *flow));
        println!("```");
        for (_, _, line) in inventory {
            println!("{line}");
        }
        println!("```");
    }
    Ok(())
}

/// One line of a connection's dissection: what it is for `--inventory`, and the lines
/// that follow it in the full output.
struct Item {
    frame: usize,
    dir: Dir,
    what: What,
    /// The field, problem and dump lines under the item in the full output.
    detail: String,
}

enum What {
    Hello,
    Proof,
    /// The key that matched the proofs; it has no frame of its own.
    Key(String),
    Message {
        txid: u32,
        kind: MessageType,
        reply: bool,
        len: u64,
    },
    /// The rest of one direction could not be read.
    Broken(String),
    /// The connection could not be dissected further.
    Stopped(String),
}

impl Item {
    /// The `what` column of `--inventory`, or `None` for a line it leaves out.
    fn inventory(&self) -> Option<String> {
        Some(match &self.what {
            What::Hello => "hello".to_owned(),
            What::Proof => "proof".to_owned(),
            What::Key(_) => return None,
            What::Message { kind, len, .. } if kind.opens_data_stream() => {
                format!("{kind} data header, {len} bytes")
            }
            What::Message { kind, reply, .. } => {
                if *reply {
                    format!("{kind} (reply)")
                } else {
                    kind.to_string()
                }
            }
            What::Broken(why) | What::Stopped(why) => format!("stopped: {why}"),
        })
    }

    /// Appends the item's lines of the full output.
    fn write_text(&self, out: &mut String) {
        let Self { frame, dir, .. } = self;
        let _ = match &self.what {
            What::Hello => writeln!(out, "  [{frame}] {dir} hello"),
            What::Proof => writeln!(out, "  [{frame}] {dir} proof"),
            What::Key(text) => writeln!(out, "  key: {text}"),
            What::Message {
                txid,
                kind,
                reply,
                len,
            } => writeln!(
                out,
                "  [{frame}] {dir} txid {txid:08x} type {kind}{} len {len}",
                if *reply { " reply" } else { "" }
            ),
            What::Broken(why) => writeln!(out, "  [{frame}] {dir} {why}"),
            What::Stopped(why) => writeln!(out, "  stopped: {why}"),
        };
        out.push_str(&self.detail);
    }
}

/// Adds the items of one connection to `items`, and returns the keys its 105 Server
/// Info and 117 SKPK messages carry. Returns `None` if no key matches its proof;
/// a connection that stops early ends with a [`What::Stopped`] item.
fn dissect(
    streams: &[Stream; 2],
    keys: &[(String, AccountKey)],
    items: &mut Vec<Item>,
) -> Option<Vec<(String, AccountKey)>> {
    let item = |frame, dir, what| Item {
        frame,
        dir,
        what,
        detail: String::new(),
    };
    let stop = |frame, dir, err: anyhow::Error| Item {
        frame,
        dir,
        what: What::Stopped(format!("{err:#}")),
        detail: String::new(),
    };
    let dirs = [Dir::ClientToServer, Dir::ServerToClient];
    let mut hellos = Vec::new();
    for (stream, dir) in streams.iter().zip(dirs) {
        // An empty stream has no frame; its stop goes with the other stream's first.
        let frame = stream
            .first_frame()
            .or_else(|| streams.iter().find_map(Stream::first_frame))
            .unwrap_or(0);
        let (hello, len) =
            match Hello::decode_prefix(&stream.data).with_context(|| format!("{dir} hello")) {
                Ok(decoded) => decoded,
                Err(err) => {
                    items.push(stop(frame, dir, err));
                    return Some(Vec::new());
                }
            };
        items.push(Item {
            detail: field_lines(&hello),
            ..item(frame, dir, What::Hello)
        });
        hellos.push((hello, len));
    }

    let mut proofs = Vec::new();
    for ((stream, dir), (_, hello_len)) in streams.iter().zip(dirs).zip(&hellos) {
        let frame = stream.frame_at(*hello_len);
        let rest = stream.data.get(*hello_len..).unwrap_or_default();
        let proof = match Proof::decode(rest).with_context(|| format!("{dir} proof")) {
            Ok(proof) => proof,
            Err(err) => {
                items.push(stop(frame, dir, err));
                return Some(Vec::new());
            }
        };
        items.push(Item {
            detail: field_lines(&proof),
            ..item(frame, dir, What::Proof)
        });
        proofs.push(proof);
    }

    let ([(client_hello, _), (server_hello, _)], [client_proof, server_proof]) =
        (hellos.as_slice(), proofs.as_slice())
    else {
        return Some(Vec::new());
    };
    let (label, key) = keys
        .iter()
        .find(|(_, key)| client_proof.auth == compute_auth(key, &server_hello.nonce))?;
    let server_ok = server_proof.auth == compute_auth(key, &client_hello.nonce);
    let text = format!(
        "{label} (server proof {})",
        if server_ok {
            "matches"
        } else {
            "DOES NOT match"
        }
    );
    // The key goes with the last proof.
    let (frame, dir) = items
        .last()
        .map_or((0, Dir::ClientToServer), |last| (last.frame, last.dir));
    items.push(item(frame, dir, What::Key(text)));

    let scramble = if server_hello.sub_protocol == SUB_PROTOCOL_GCONSOLE {
        Scramble::GConsole
    } else {
        Scramble::Kdx
    };
    let cipher = SessionCipher::new(key).with_scramble(scramble);
    let mut messages = Vec::new();
    for ((stream, dir), (_, hello_len)) in streams.iter().zip(dirs).zip(&hellos) {
        let mut at = hello_len.saturating_add(Proof::LEN);
        while let Some(rest) = stream.data.get(at..).filter(|rest| !rest.is_empty()) {
            let frame = stream.frame_at(at);
            let Some((block, body)) = rest.split_first_chunk::<{ Header::LEN }>() else {
                messages.push((frame, dir, Err(format!("{} trailing bytes", rest.len()))));
                break;
            };
            let header = match cipher.open_data_header(block) {
                Ok(header) => header,
                Err(err) => {
                    messages.push((
                        frame,
                        dir,
                        Err(format!("bad header at stream offset {at}: {err}")),
                    ));
                    break;
                }
            };
            let payload = cipher.open_payload(&header, body);
            match payload {
                Ok(payload) => messages.push((frame, dir, Ok((header, payload)))),
                Err(err) => {
                    messages.push((frame, dir, Err(format!("txid {:08x}: {err}", header.txid))));
                    break;
                }
            }
            let padded = usize::try_from(header.padded_len()).unwrap_or(usize::MAX);
            at = at.saturating_add(Header::LEN).saturating_add(padded);
        }
    }

    messages.sort_by_key(|(frame, dir, _)| (*frame, *dir));
    let mut new_keys = Vec::new();
    for (frame, dir, message) in messages {
        match message {
            Ok((header, payload)) => {
                let mut out = String::new();
                if header.kind == MessageType::SERVER_INFO {
                    if let Ok(info) = ServerInfo::decode(&payload) {
                        new_keys.push((
                            format!("session key of user {}", info.user_id),
                            info.session_key,
                        ));
                    }
                }
                // A DCC peer's 117 SKPK starts with the key for secondary connections to it.
                if header.kind == MessageType::SKPK {
                    if let Ok(skpk) = Skpk::decode(&payload) {
                        new_keys.push((
                            format!("SKPK key of connection {:08x}", skpk.connection_id),
                            skpk.key,
                        ));
                    }
                }
                let report = payload::describe(header.kind, &payload, "      ");
                write_report(&mut out, report, &payload, "      ");
                items.push(Item {
                    frame,
                    dir,
                    what: What::Message {
                        txid: header.txid,
                        kind: header.kind,
                        reply: header.is_reply(),
                        len: header.len,
                    },
                    detail: out,
                });
            }
            Err(err) => items.push(item(frame, dir, What::Broken(err))),
        }
    }
    Some(new_keys)
}

/// The fields of a handshake struct, one per line under its item.
fn field_lines(value: &impl fields::Fields) -> String {
    let mut out = fields::Out::new("      ");
    value.fields(&mut out);
    out.finish()
}

/// Describes a registration datagram, or why the tracker would drop it.
fn registration(frame: usize, src: SocketAddr, dst: SocketAddr, datagram: &[u8]) -> String {
    let mut out = format!(
        "[{frame}] registration {src} -> {dst} len {}\n",
        datagram.len()
    );
    let report = payload::registration(datagram, "    ");
    write_report(&mut out, report, datagram, "    ");
    out
}

/// Appends a payload's fields, then the reason and a hex dump if they don't tell all of it.
fn write_report(out: &mut String, report: payload::Report, payload: &[u8], indent: &str) {
    use payload::Outcome;
    out.push_str(&report.fields);
    let why = match report.outcome {
        Outcome::Same => return,
        Outcome::NoCodec if payload.is_empty() => return,
        Outcome::NoCodec => "~ no codec".to_owned(),
        Outcome::Undecodable(err) => format!("! {err}"),
        Outcome::Trailing(n) => format!("~ trailing: {n} bytes after the message"),
        Outcome::Mismatch(how) => format!("~ mismatch: {how}"),
    };
    let _ = writeln!(out, "{indent}{why}");
    out.push_str(&hexdump(payload.get(..MAX_DUMP).unwrap_or(payload), indent));
    if let Some(more) = payload.len().checked_sub(MAX_DUMP).filter(|&n| n > 0) {
        let _ = writeln!(out, "{indent}… {more} more bytes");
    }
}

fn read_frames(path: &PathBuf) -> Result<Vec<Frame>> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    parse_frames(&bytes)
}

/// Reads the frames of a pcap or pcapng file.
fn parse_frames(bytes: &[u8]) -> Result<Vec<Frame>> {
    let mut frames = Vec::new();
    if bytes.starts_with(&PCAPNG_MAGIC) {
        let mut reader = PcapNgReader::new(bytes)?;
        let mut links = Vec::new();
        while let Some(block) = reader.next_block() {
            let (interface, data) = match block? {
                Block::InterfaceDescription(idb) => {
                    links.push(idb.linktype);
                    continue;
                }
                Block::EnhancedPacket(epb) => (epb.interface_id as usize, epb.data.into_owned()),
                Block::SimplePacket(spb) => (0, spb.data.into_owned()),
                Block::Packet(pb) => (usize::from(pb.interface_id), pb.data.into_owned()),
                _ => continue,
            };
            let link = *links
                .get(interface)
                .context("packet before its interface description")?;
            frames.push(Frame {
                number: frames.len().saturating_add(1),
                link,
                data,
            });
        }
    } else {
        let mut reader = PcapReader::new(bytes)?;
        let link = reader.header().datalink;
        while let Some(packet) = reader.next_packet() {
            frames.push(Frame {
                number: frames.len().saturating_add(1),
                link,
                data: packet?.data.into_owned(),
            });
        }
    }
    Ok(frames)
}

struct Tcp {
    seq: u32,
    syn: bool,
    payload: Vec<u8>,
}

enum Transport {
    Tcp(Tcp),
    Udp(Vec<u8>),
}

fn parse_transport(frame: &Frame) -> Option<(SocketAddr, SocketAddr, Transport)> {
    let data = &frame.data;
    let packet = match frame.link {
        DataLink::ETHERNET => SlicedPacket::from_ethernet(data),
        DataLink::LINUX_SLL => SlicedPacket::from_linux_sll(data),
        DataLink::RAW | DataLink::IPV4 | DataLink::IPV6 => SlicedPacket::from_ip(data),
        DataLink::NULL | DataLink::LOOP => SlicedPacket::from_ip(data.get(4..)?),
        _ => return None,
    }
    .ok()?;
    let (src, dst): (IpAddr, IpAddr) = match packet.net? {
        NetSlice::Ipv4(ip) => (
            ip.header().source_addr().into(),
            ip.header().destination_addr().into(),
        ),
        NetSlice::Ipv6(ip) => (
            ip.header().source_addr().into(),
            ip.header().destination_addr().into(),
        ),
        _ => return None,
    };
    match packet.transport? {
        TransportSlice::Tcp(tcp) => Some((
            SocketAddr::new(src, tcp.source_port()),
            SocketAddr::new(dst, tcp.destination_port()),
            Transport::Tcp(Tcp {
                seq: tcp.sequence_number(),
                syn: tcp.syn(),
                payload: tcp.payload().to_vec(),
            }),
        )),
        TransportSlice::Udp(udp) => Some((
            SocketAddr::new(src, udp.source_port()),
            SocketAddr::new(dst, udp.destination_port()),
            Transport::Udp(udp.payload().to_vec()),
        )),
        _ => None,
    }
}

/// Sorts the TCP segments of `frames` into connections to a listening port, keyed by
/// `(client, server)`, with the client's flow first.
fn connections(frames: &[Frame], ports: &Ports) -> BTreeMap<(SocketAddr, SocketAddr), [Flow; 2]> {
    let mut connections: BTreeMap<_, [Flow; 2]> = BTreeMap::new();
    for frame in frames {
        let Some((src, dst, Transport::Tcp(tcp))) = parse_transport(frame) else {
            continue;
        };
        let (key, dir) = if ports.contains(dst.port()) {
            ((src, dst), Dir::ClientToServer)
        } else if ports.contains(src.port()) {
            ((dst, src), Dir::ServerToClient)
        } else {
            continue;
        };
        let [c2s, s2c] = connections.entry(key).or_default();
        let flow = match dir {
            Dir::ClientToServer => c2s,
            Dir::ServerToClient => s2c,
        };
        if tcp.syn {
            flow.isn = Some(tcp.seq);
        }
        if !tcp.payload.is_empty() {
            flow.segments.push(Segment {
                frame: frame.number,
                seq: tcp.seq,
                payload: tcp.payload,
            });
        }
    }
    connections
}

/// Orders segments by sequence number, drops retransmitted bytes, and stops at the first gap.
fn reassemble(flow: &Flow) -> Stream {
    let mut stream = Stream {
        data: Vec::new(),
        frames: Vec::new(),
    };
    let Some(first) = flow.segments.first() else {
        return stream;
    };
    let base = flow.isn.map_or(first.seq, |isn| isn.wrapping_add(1));
    let mut segments: Vec<(usize, &Segment)> = flow
        .segments
        .iter()
        .map(|s| (s.seq.wrapping_sub(base) as usize, s))
        .filter(|&(offset, _)| offset < 1 << 31)
        .collect();
    segments.sort_by_key(|&(offset, s)| (offset, s.frame));
    for (offset, segment) in segments {
        let Some(seen) = stream.data.len().checked_sub(offset) else {
            break;
        };
        if let Some(new) = segment.payload.get(seen..).filter(|new| !new.is_empty()) {
            stream.frames.push((stream.data.len(), segment.frame));
            stream.data.extend_from_slice(new);
        }
    }
    stream
}

fn path(path: &FilePath) -> String {
    let names: Vec<String> = path.0.iter().map(|n| quoted(n)).collect();
    format!("/{}", names.join("/"))
}

/// Formats milliseconds since 1900-01-01 as a UTC time.
// Dividing by a day first keeps every step far from overflow.
#[allow(clippy::arithmetic_side_effects)]
fn time_1900(ms: u64) -> String {
    let (days, ms) = (ms / 86_400_000, ms % 86_400_000);
    // Civil date from days since 0000-03-01 (Howard Hinnant's algorithm).
    let days = days + 693_901;
    let (era, doe) = (days / 146_097, days % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = era * 400 + yoe + u64::from(month <= 2);
    format!(
        "{year}-{month:02}-{day:02} {:02}:{:02}:{:02}.{:03} UTC",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

fn quoted(bytes: &[u8]) -> String {
    format!("\"{}\"", bytes.escape_ascii())
}

fn hexdump(data: &[u8], indent: &str) -> String {
    let mut out = String::new();
    for (i, chunk) in data.chunks(16).enumerate() {
        let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
        let ascii: String = chunk
            .iter()
            .map(|&b| {
                if b.is_ascii_graphic() || b == b' ' {
                    b as char
                } else {
                    '.'
                }
            })
            .collect();
        let _ = writeln!(
            out,
            "{indent}{:04x}  {:<47}  {ascii}",
            i.saturating_mul(16),
            hex.join(" ")
        );
    }
    out
}
