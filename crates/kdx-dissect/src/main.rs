//! Decodes KDX connections in a pcap or pcapng capture.
//!
//! Prints each UDP registration sent to the tracker port. Then, for each TCP connection
//! to the client, server, tracker, or GConsole port, prints both handshakes, finds the
//! account key from the candidate passwords, then decrypts every session message in
//! capture order and prints the fields of its payload. A payload gets a hex dump only when
//! no codec reproduces it.

mod fields;
mod payload;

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
use kdx_proto::registration::Registration;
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
    fn frame_at(&self, offset: usize) -> usize {
        let i = self.frames.partition_point(|&(start, _)| start <= offset);
        self.frames[i.saturating_sub(1)].1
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
    let mut connections: BTreeMap<(SocketAddr, SocketAddr), [Flow; 2]> = BTreeMap::new();
    let mut registrations = 0;
    let mut inventory: Vec<(usize, usize, String)> = Vec::new();
    for frame in &frames {
        let (src, dst, tcp) = match parse_transport(frame) {
            Some((src, dst, Transport::Udp(payload))) if dst.port() == ports.tracker_port => {
                registrations += 1;
                if args.inventory {
                    inventory.push((
                        frame.number,
                        0,
                        format!("{}  C->T  {src} -> {dst}  UDP registration", frame.number),
                    ));
                } else {
                    print!("{}", registration(frame.number, src, dst, &payload));
                }
                continue;
            }
            Some((src, dst, Transport::Tcp(tcp))) => (src, dst, tcp),
            _ => continue,
        };
        let (key, dir) = if ports.contains(dst.port()) {
            ((src, dst), Dir::ClientToServer)
        } else if ports.contains(src.port()) {
            ((dst, src), Dir::ServerToClient)
        } else {
            continue;
        };
        let flow = &mut connections.entry(key).or_default()[dir as usize];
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

    let mut keys = vec![("empty password".to_string(), AccountKey::EMPTY_PASSWORD)];
    for (i, password) in args.passwords.iter().enumerate() {
        keys.push((
            format!("--password #{}", i + 1),
            AccountKey::from_password(password.as_bytes()),
        ));
    }

    if registrations > 0 && !args.inventory {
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
        let kind = ports
            .kind(server.port())
            .expect("each connection is to a listening port");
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

    for (index, (title, streams, output, conn)) in pending.into_iter().enumerate() {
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
                    index + 1,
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
    Hello(String),
    Proof(String),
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
            What::Hello(_) => "hello".to_owned(),
            What::Proof(_) => "proof".to_owned(),
            What::Key(_) => return None,
            What::Message { kind, len, .. } if is_data(*kind) => {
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
        match &self.what {
            What::Hello(text) => writeln!(out, "  [{frame}] {dir} hello: {text}"),
            What::Proof(text) => writeln!(out, "  [{frame}] {dir} proof: {text}"),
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
        }
        .unwrap();
        out.push_str(&self.detail);
    }
}

/// Whether a header of this type opens a data stream, so its length is that of the data.
const fn is_data(kind: MessageType) -> bool {
    matches!(
        kind,
        MessageType::DOWNLOAD_FILE_DATA | MessageType::UPLOAD_FILE_DATA
    )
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
        let (hello, len) = match Hello::decode(&stream.data).with_context(|| format!("{dir} hello"))
        {
            Ok(decoded) => decoded,
            Err(err) => {
                items.push(stop(frame, dir, err));
                return Some(Vec::new());
            }
        };
        let text = format!(
            "sub-protocol {} version {} sub-version {:#04x} challenge {} nonce {} name {}",
            quoted(&hello.sub_protocol),
            hello.version,
            hello.sub_version,
            hello.challenge,
            hex::encode(hello.nonce),
            quoted(&hello.name)
        );
        items.push(item(frame, dir, What::Hello(text)));
        hellos.push((hello, len));
    }

    let mut proofs = Vec::new();
    for ((stream, dir), (_, hello_len)) in streams.iter().zip(dirs).zip(&hellos) {
        let frame = stream.frame_at(*hello_len);
        let proof = match Proof::decode(&stream.data[*hello_len..])
            .with_context(|| format!("{dir} proof"))
        {
            Ok(proof) => proof,
            Err(err) => {
                items.push(stop(frame, dir, err));
                return Some(Vec::new());
            }
        };
        let text = format!(
            "status {:?} auth {} response {}",
            proof.status,
            hex::encode(proof.auth),
            quoted(&proof.response)
        );
        items.push(item(frame, dir, What::Proof(text)));
        proofs.push(proof);
    }

    let server_nonce = &hellos[1].0.nonce;
    let (label, key) = keys
        .iter()
        .find(|(_, key)| proofs[0].auth == compute_auth(key, server_nonce))?;
    let server_ok = proofs[1].auth == compute_auth(key, &hellos[0].0.nonce);
    let text = format!(
        "{label} (server proof {})",
        if server_ok {
            "matches"
        } else {
            "DOES NOT match"
        }
    );
    let last = items.last().expect("the proofs are items");
    items.push(item(last.frame, last.dir, What::Key(text)));

    let scramble = if hellos[1].0.sub_protocol == SUB_PROTOCOL_GCONSOLE {
        Scramble::GConsole
    } else {
        Scramble::Kdx
    };
    let cipher = SessionCipher::new(key).with_scramble(scramble);
    let mut messages = Vec::new();
    for ((stream, dir), (_, hello_len)) in streams.iter().zip(dirs).zip(&hellos) {
        let mut at = hello_len + Proof::LEN;
        while at < stream.data.len() {
            let frame = stream.frame_at(at);
            let Some(block) = stream.data.get(at..at + Header::LEN) else {
                messages.push((
                    frame,
                    dir,
                    Err(format!("{} trailing bytes", stream.data.len() - at)),
                ));
                break;
            };
            let header = match cipher.open_data_header(block.try_into().unwrap()) {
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
            let payload = cipher.open_payload(&header, &stream.data[at + Header::LEN..]);
            match payload {
                Ok(payload) => messages.push((frame, dir, Ok((header, payload)))),
                Err(err) => {
                    messages.push((frame, dir, Err(format!("txid {:08x}: {err}", header.txid))));
                    break;
                }
            }
            at += Header::LEN + header.padded_len() as usize;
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
                            AccountKey(info.session_key),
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

/// Describes a registration datagram, or why the tracker would drop it.
fn registration(frame: usize, src: SocketAddr, dst: SocketAddr, datagram: &[u8]) -> String {
    let mut out = format!(
        "[{frame}] registration {src} -> {dst} len {}\n",
        datagram.len()
    );
    let r = match Registration::decode(datagram) {
        Ok(r) => r,
        Err(err) => {
            writeln!(out, "    ! {err}").unwrap();
            out.push_str(&hexdump(datagram, "    "));
            return out;
        }
    };
    write!(
        out,
        "    = checksum ok, flags {:#x} server id {} server port {} users {} login {} name {} description {}",
        r.flags,
        hex(&r.server_id),
        r.server_port,
        r.users,
        quoted(&r.login),
        quoted(&r.name),
        quoted(&r.description)
    )
    .unwrap();
    for (label, s) in [
        ("ignored_33", &r.ignored_33),
        ("ignored_37", &r.ignored_37),
        ("ignored_3e", &r.ignored_3e),
        ("ignored_3f", &r.ignored_3f),
    ] {
        if !s.is_empty() {
            write!(out, " {label} {}", quoted(s)).unwrap();
        }
    }
    let groups: Vec<String> = r
        .groups
        .iter()
        .filter(|g| !g.is_empty())
        .map(|g| quoted(g))
        .collect();
    write!(out, " groups [{}]", groups.join(", ")).unwrap();
    if r.padding.iter().any(|&b| b != 0) {
        write!(out, " padding {}", hex(&r.padding)).unwrap();
    }
    out.push('\n');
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
    writeln!(out, "{indent}{why}").unwrap();
    out.push_str(&hexdump(&payload[..payload.len().min(MAX_DUMP)], indent));
    if payload.len() > MAX_DUMP {
        writeln!(out, "{indent}… {} more bytes", payload.len() - MAX_DUMP).unwrap();
    }
}

fn read_frames(path: &PathBuf) -> Result<Vec<Frame>> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let mut frames = Vec::new();
    if bytes.starts_with(&PCAPNG_MAGIC) {
        let mut reader = PcapNgReader::new(&bytes[..])?;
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
                number: frames.len() + 1,
                link,
                data,
            });
        }
    } else {
        let mut reader = PcapReader::new(&bytes[..])?;
        let link = reader.header().datalink;
        while let Some(packet) = reader.next_packet() {
            frames.push(Frame {
                number: frames.len() + 1,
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
        let end = offset + segment.payload.len();
        if offset > stream.data.len() {
            break;
        }
        if end > stream.data.len() {
            stream.frames.push((stream.data.len(), segment.frame));
            stream
                .data
                .extend_from_slice(&segment.payload[stream.data.len() - offset..]);
        }
    }
    stream
}

fn path(path: &FilePath) -> String {
    let names: Vec<String> = path.0.iter().map(|n| quoted(n)).collect();
    format!("/{}", names.join("/"))
}

/// Formats milliseconds since 1900-01-01 as a UTC time.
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

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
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
        writeln!(
            out,
            "{indent}{:04x}  {:<47}  {ascii}",
            i * 16,
            hex.join(" ")
        )
        .unwrap();
    }
    out
}
