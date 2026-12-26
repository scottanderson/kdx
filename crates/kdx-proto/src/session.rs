//! Messages exchanged after the handshake.
//!
//! Every message is a 16-byte [`Header`] block followed by the payload, padded
//! to whole 16-byte blocks. Each block is encrypted on its own with Twofish-256
//! (ECB) under the account key. The header also goes through a keyless
//! scramble before encryption.

use std::num::NonZeroU32;

use twofish::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use twofish::Twofish;

use crate::account::AccountKey;

/// Cipher block length in bytes.
pub const BLOCK_LEN: usize = 16;
/// Largest payload that Server 1.620 accepts from a client.
pub const SERVER_MAX_PAYLOAD_LEN: u32 = 0x2_0000;
/// Largest payload that Client 1.600 accepts from a server.
pub const CLIENT_MAX_PAYLOAD_LEN: u32 = 0x10_0000;

/// Errors from sealing or opening a message.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum SessionError {
    /// The header's transaction ID is zero.
    #[error("zero transaction id")]
    ZeroTxid,
    /// The header's message type is zero.
    #[error("zero message type")]
    ZeroType,
    /// The reserved header byte is not zero.
    #[error("reserved header byte is not zero: {0:#04x}")]
    Reserved(u8),
    /// The payload is longer than the receiver accepts, or than a header can hold.
    #[error("payload too long ({0} bytes)")]
    TooLong(u64),
    /// Fewer bytes were given than the payload needs.
    #[error("need {0} payload bytes")]
    Incomplete(usize),
    /// The data to encrypt or decrypt is not whole blocks of [`BLOCK_LEN`] bytes.
    #[error("{0} bytes are not whole cipher blocks")]
    PartialBlock(usize),
}

pub use crate::message_type::MessageType;

/// The plaintext message header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    /// Nonzero transaction ID. A reply reuses its request's ID.
    pub txid: u32,
    /// Nonzero message type.
    pub kind: MessageType,
    /// Flag byte; see [`Self::FLAG_REPLY`].
    pub flags: u8,
    /// Payload length in bytes, before padding; at most [`Self::MAX_LEN`].
    pub len: u64,
}

impl Header {
    /// Wire length in bytes.
    pub const LEN: usize = BLOCK_LEN;
    /// Flag bit set on replies.
    pub const FLAG_REPLY: u8 = 0x01;
    /// Largest length a header holds: bytes 0x0a-0x0f, 48 bits.
    pub const MAX_LEN: u64 = (1 << 48) - 1;

    /// Whether this message is a reply.
    pub const fn is_reply(&self) -> bool {
        self.flags & Self::FLAG_REPLY != 0
    }

    /// The plaintext bytes, before scrambling.
    ///
    /// Fails with [`SessionError::TooLong`] if `len` exceeds [`Self::MAX_LEN`].
    pub fn to_bytes(&self) -> Result<[u8; Self::LEN], SessionError> {
        if self.len > Self::MAX_LEN {
            return Err(SessionError::TooLong(self.len));
        }
        let mut out = [0; Self::LEN];
        out[0..4].copy_from_slice(&self.txid.to_be_bytes());
        out[4..8].copy_from_slice(&self.kind.0.to_be_bytes());
        out[9] = self.flags;
        out[10..16].copy_from_slice(&self.len.to_be_bytes()[2..]);
        Ok(out)
    }

    /// Parses and checks plaintext bytes, after unscrambling.
    ///
    /// `max_len` is the receiver's payload limit, such as [`SERVER_MAX_PAYLOAD_LEN`].
    pub fn from_bytes(bytes: &[u8; Self::LEN], max_len: u32) -> Result<Self, SessionError> {
        let header = Self::from_bytes_unbounded(bytes)?;
        if header.len > u64::from(max_len) {
            return Err(SessionError::TooLong(header.len));
        }
        Ok(header)
    }

    /// Like [`Self::from_bytes`], but allows any length, as transfer data headers need.
    pub const fn from_bytes_unbounded(bytes: &[u8; Self::LEN]) -> Result<Self, SessionError> {
        let [t0, t1, t2, t3, k0, k1, k2, k3, reserved, flags, l0, l1, l2, l3, l4, l5] = *bytes;
        let header = Self {
            txid: u32::from_be_bytes([t0, t1, t2, t3]),
            kind: MessageType(u32::from_be_bytes([k0, k1, k2, k3])),
            flags,
            len: u64::from_be_bytes([0, 0, l0, l1, l2, l3, l4, l5]),
        };
        if header.txid == 0 {
            Err(SessionError::ZeroTxid)
        } else if header.kind.0 == 0 {
            Err(SessionError::ZeroType)
        } else if reserved != 0 {
            Err(SessionError::Reserved(reserved))
        } else {
            Ok(header)
        }
    }

    /// Length of the encrypted payload that follows this header.
    pub const fn padded_len(&self) -> u64 {
        self.len
            .div_ceil(BLOCK_LEN as u64)
            .saturating_mul(BLOCK_LEN as u64)
    }
}

/// A received header, sorted by its reply flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Incoming {
    /// A message without the reply flag.
    Request(Request),
    /// A reply to a request that this end sent.
    Reply(Reply),
}

/// The header of a message without the reply flag: a request, or a notification from a server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request(Header);

/// The header of a reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reply(Header);

impl Header {
    /// Sorts this header into a request or a reply.
    pub const fn classify(self) -> Incoming {
        if self.is_reply() {
            Incoming::Reply(Reply(self))
        } else {
            Incoming::Request(Request(self))
        }
    }
}

impl Request {
    /// The transaction ID, which a reply reuses.
    pub const fn txid(&self) -> u32 {
        self.0.txid
    }

    /// The message type.
    pub const fn kind(&self) -> MessageType {
        self.0.kind
    }

    /// The header as received.
    pub const fn header(&self) -> Header {
        self.0
    }

    /// The header of a reply of type `kind` to this request: the same ID, with the reply flag.
    pub const fn reply(&self, kind: MessageType) -> Header {
        Header {
            txid: self.0.txid,
            kind,
            flags: Header::FLAG_REPLY,
            len: 0,
        }
    }
}

impl Reply {
    /// The transaction ID of the request that this answers.
    pub const fn txid(&self) -> u32 {
        self.0.txid
    }

    /// The message type.
    pub const fn kind(&self) -> MessageType {
        self.0.kind
    }

    /// The header as received.
    pub const fn header(&self) -> Header {
        self.0
    }
}

/// The transaction IDs that one end gives its requests and notifications: one after another, never 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Txids(NonZeroU32);

impl Txids {
    /// Counts from `start`, or from 1 if `start` is 0.
    pub const fn new(start: u32) -> Self {
        match NonZeroU32::new(start) {
            Some(start) => Self(start),
            None => Self(NonZeroU32::MIN),
        }
    }

    /// The next ID; after `u32::MAX` comes 1.
    pub const fn next_txid(&mut self) -> u32 {
        let txid = self.0.get();
        self.0 = match self.0.checked_add(1) {
            Some(next) => next,
            None => NonZeroU32::MIN,
        };
        txid
    }

    /// The header of the next request or notification, of type `kind`.
    pub const fn next(&mut self, kind: MessageType) -> Header {
        Header {
            txid: self.next_txid(),
            kind,
            flags: 0,
            len: 0,
        }
    }
}

impl Default for Txids {
    fn default() -> Self {
        Self::new(1)
    }
}

/// The bytes the original programs pad a payload with: an LCG step of the txid, repeated.
pub const fn padding_fill(txid: u32) -> [u8; 4] {
    txid.wrapping_mul(0x41c6_4e6d)
        .wrapping_add(0x3039)
        .to_le_bytes()
}

/// Rounds a payload length up to whole cipher blocks.
#[deprecated(note = "use `Header::padded_len`, or `next_multiple_of(BLOCK_LEN)`")]
pub const fn padded_len(len: usize) -> usize {
    len.div_ceil(BLOCK_LEN).saturating_mul(BLOCK_LEN)
}

/// Applies the `%KDX` header scramble that runs before encryption.
#[deprecated(note = "use `Scramble::Kdx.apply`")]
pub fn scramble(header: &mut [u8; Header::LEN]) {
    Scramble::Kdx.apply(header);
}

/// Reverses the `%KDX` header scramble after decryption.
#[deprecated(note = "use `Scramble::Kdx.reverse`")]
pub fn unscramble(header: &mut [u8; Header::LEN]) {
    Scramble::Kdx.reverse(header);
}

/// The keyless header scramble, which depends on the sub-protocol.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scramble {
    /// The scramble of `%KDX` connections.
    #[default]
    Kdx,
    /// The scramble of GConsole connections, whose peer says `%HGC`.
    GConsole,
}

impl Scramble {
    /// Rotations of words 1, 2, 0, and 3 before the XOR, positive to the left.
    const fn rotations(self) -> [i32; 4] {
        match self {
            Self::Kdx => [13, -6, 7, -3],
            Self::GConsole => [15, -4, 7, -5],
        }
    }

    /// The XOR masks of output words 0 to 3.
    const fn masks(self) -> [u32; 4] {
        match self {
            Self::Kdx => [0x6e7d_fd34, 0xe152_da04, 0xa95a_759b, 0x0699_2e25],
            Self::GConsole => [0x5f54_7a17, 0x69c8_3e35, 0x1b20_e200, 0x8022_e8d1],
        }
    }

    /// Scrambles a header before encryption.
    pub fn apply(self, header: &mut [u8; Header::LEN]) {
        let [h0, h1, h2, h3] = words(header);
        let [r0, r1, r2, r3] = self.rotations();
        let [m0, m1, m2, m3] = self.masks();
        set_words(
            header,
            [
                rotate(h1, r0) ^ m0,
                rotate(h2, r1) ^ m1,
                rotate(h0, r2) ^ m2,
                rotate(h3, r3) ^ m3,
            ],
        );
    }

    /// Reverses [`apply`](Self::apply) after decryption.
    pub fn reverse(self, header: &mut [u8; Header::LEN]) {
        let [w0, w1, w2, w3] = words(header);
        let [r0, r1, r2, r3] = self.rotations();
        let [m0, m1, m2, m3] = self.masks();
        set_words(
            header,
            [
                unrotate(w2 ^ m2, r2),
                unrotate(w0 ^ m0, r0),
                unrotate(w1 ^ m1, r1),
                unrotate(w3 ^ m3, r3),
            ],
        );
    }
}

/// Rotates left by `by` bits, or right if `by` is negative.
const fn rotate(word: u32, by: i32) -> u32 {
    word.rotate_left(by.rem_euclid(32) as u32)
}

/// Reverses [`rotate`].
const fn unrotate(word: u32, by: i32) -> u32 {
    word.rotate_right(by.rem_euclid(32) as u32)
}

fn words(block: &[u8; BLOCK_LEN]) -> [u32; 4] {
    let mut words = [0; 4];
    for (word, chunk) in words.iter_mut().zip(block.as_chunks().0) {
        *word = u32::from_be_bytes(*chunk);
    }
    words
}

fn set_words(block: &mut [u8; BLOCK_LEN], words: [u32; 4]) {
    for (chunk, word) in block.as_chunks_mut().0.iter_mut().zip(words) {
        *chunk = word.to_be_bytes();
    }
}

/// Splits `data` into cipher blocks, or fails if the last one is partial.
const fn whole_blocks(data: &mut [u8]) -> Result<&mut [[u8; BLOCK_LEN]], SessionError> {
    let len = data.len();
    match data.as_chunks_mut() {
        (blocks, []) => Ok(blocks),
        _ => Err(SessionError::PartialBlock(len)),
    }
}

/// Encrypts and decrypts session messages for one connection.
#[derive(Clone)]
pub struct SessionCipher {
    twofish: Twofish,
    scramble: Scramble,
}

impl SessionCipher {
    /// Creates the cipher for a `%KDX` session authenticated with `key`.
    pub fn new(key: &AccountKey) -> Self {
        Self {
            twofish: Twofish::new(key.as_bytes().into()),
            scramble: Scramble::Kdx,
        }
    }

    /// Uses `scramble` for headers instead of the `%KDX` one.
    #[must_use]
    pub fn with_scramble(self, scramble: Scramble) -> Self {
        Self { scramble, ..self }
    }

    /// Encrypts a whole message. The header's `len` is set from `payload`.
    ///
    /// Fails with [`SessionError::TooLong`] if `payload` exceeds [`Header::MAX_LEN`].
    pub fn seal(&self, header: Header, payload: &[u8]) -> Result<Vec<u8>, SessionError> {
        let header = Header {
            len: payload.len() as u64,
            ..header
        };
        let padded = payload.len().next_multiple_of(BLOCK_LEN);
        let fill = padding_fill(header.txid);
        let mut out = Vec::with_capacity(Header::LEN.saturating_add(padded));
        out.extend_from_slice(&self.seal_header(header)?);
        out.extend_from_slice(payload);
        out.extend(
            fill.iter()
                .cycle()
                .skip(payload.len() & 3)
                .take(padded.saturating_sub(payload.len())),
        );
        if let Some((_, body)) = out.split_at_mut_checked(Header::LEN) {
            self.encrypt_blocks(body)?;
        }
        Ok(out)
    }

    /// Encrypts a header as given, for a transfer data stream whose bytes follow separately.
    ///
    /// Fails as [`Header::to_bytes`] does.
    pub fn seal_header(&self, header: Header) -> Result<[u8; Header::LEN], SessionError> {
        let mut block = header.to_bytes()?;
        self.scramble.apply(&mut block);
        self.twofish.encrypt_block((&mut block).into());
        Ok(block)
    }

    /// Decrypts and checks a header block against the receiver's payload limit.
    pub fn open_header(
        &self,
        block: &[u8; Header::LEN],
        max_len: u32,
    ) -> Result<Header, SessionError> {
        Header::from_bytes(&self.decrypt_header(block), max_len)
    }

    /// Decrypts a transfer data header, whose length may exceed any payload limit.
    pub fn open_data_header(&self, block: &[u8; Header::LEN]) -> Result<Header, SessionError> {
        Header::from_bytes_unbounded(&self.decrypt_header(block))
    }

    fn decrypt_header(&self, block: &[u8; Header::LEN]) -> [u8; Header::LEN] {
        let mut plain = *block;
        self.twofish.decrypt_block((&mut plain).into());
        self.scramble.reverse(&mut plain);
        plain
    }

    /// Encrypts whole blocks in place.
    ///
    /// Fails with [`SessionError::PartialBlock`], and leaves `data` as it was, if
    /// its length is not a multiple of [`BLOCK_LEN`].
    pub fn encrypt_blocks(&self, data: &mut [u8]) -> Result<(), SessionError> {
        let blocks = whole_blocks(data)?;
        for block in blocks {
            self.twofish.encrypt_block(block.into());
        }
        Ok(())
    }

    /// Decrypts whole blocks in place.
    ///
    /// Fails with [`SessionError::PartialBlock`], and leaves `data` as it was, if
    /// its length is not a multiple of [`BLOCK_LEN`].
    pub fn decrypt_blocks(&self, data: &mut [u8]) -> Result<(), SessionError> {
        let blocks = whole_blocks(data)?;
        for block in blocks {
            self.twofish.decrypt_block(block.into());
        }
        Ok(())
    }

    /// Decrypts the payload that follows `header`. `data` must hold at least `header.padded_len()` bytes.
    pub fn open_payload(&self, header: &Header, data: &[u8]) -> Result<Vec<u8>, SessionError> {
        let padded = usize::try_from(header.padded_len()).unwrap_or(usize::MAX);
        let mut out = data
            .get(..padded)
            .ok_or(SessionError::Incomplete(padded))?
            .to_vec();
        self.decrypt_blocks(&mut out)?;
        out.truncate(header.len as usize);
        Ok(out)
    }
}

impl std::fmt::Debug for SessionCipher {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionCipher(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scramble_round_trip() {
        let original: [u8; 16] = std::array::from_fn(|i| i as u8 * 17);
        for kind in [Scramble::Kdx, Scramble::GConsole] {
            let mut block = original;
            kind.apply(&mut block);
            assert_ne!(block, original);
            kind.reverse(&mut block);
            assert_eq!(block, original);
        }
    }

    #[test]
    fn gconsole_scramble_matches_the_client() {
        // FUN_0809aefc's receiving branch, written out.
        let mut block: [u8; 16] = std::array::from_fn(|i| i as u8 * 17);
        let [w0, w1, w2, w3] = words(&block);
        Scramble::GConsole.reverse(&mut block);
        assert_eq!(
            words(&block),
            [
                (w2 ^ 0x1b20_e200).rotate_right(7),
                (w0 ^ 0x5f54_7a17).rotate_right(15),
                (w1 ^ 0x69c8_3e35).rotate_left(4),
                (w3 ^ 0x8022_e8d1).rotate_left(5),
            ]
        );
    }

    #[test]
    fn seal_and_open() {
        let cipher = SessionCipher::new(&AccountKey::from_password(b"pw"));
        let header = Header {
            txid: 5,
            kind: MessageType::SEND_PRIVATE_MESSAGE,
            flags: 0,
            len: 0,
        };
        let wire = cipher.seal(header, b"hello there, seventeen+").unwrap();
        assert_eq!(wire.len(), 16 + 32);
        let opened = cipher
            .open_header(wire[..16].try_into().unwrap(), SERVER_MAX_PAYLOAD_LEN)
            .unwrap();
        assert_eq!(opened, Header { len: 23, ..header });
        assert_eq!(
            cipher.open_payload(&opened, &wire[16..]).unwrap(),
            b"hello there, seventeen+"
        );
    }

    #[test]
    fn classify_sorts_by_the_reply_flag() {
        let request = Header {
            txid: 7,
            kind: MessageType::PING,
            flags: 0,
            len: 0,
        };
        let Incoming::Request(received) = request.classify() else {
            panic!("not a request");
        };
        assert_eq!((received.txid(), received.kind()), (7, MessageType::PING));
        let reply = received.reply(MessageType::PONG);
        assert_eq!((reply.txid, reply.flags), (7, Header::FLAG_REPLY));
        let Incoming::Reply(answer) = reply.classify() else {
            panic!("not a reply");
        };
        assert_eq!((answer.txid(), answer.kind()), (7, MessageType::PONG));
    }

    #[test]
    fn txids_count_up_and_skip_0() {
        let mut txids = Txids::new(0);
        assert_eq!([txids.next_txid(), txids.next_txid()], [1, 2]);
        let mut txids = Txids::new(u32::MAX);
        let header = txids.next(MessageType::PING);
        assert_eq!((header.txid, header.flags), (u32::MAX, 0));
        assert_eq!(txids.next_txid(), 1);
    }

    #[test]
    fn header_checks() {
        let mut bytes = Header {
            txid: 1,
            kind: MessageType(1),
            flags: 1,
            len: 0,
        }
        .to_bytes()
        .unwrap();
        assert!(Header::from_bytes(&bytes, SERVER_MAX_PAYLOAD_LEN)
            .unwrap()
            .is_reply());
        bytes[8] = 1;
        assert_eq!(
            Header::from_bytes(&bytes, SERVER_MAX_PAYLOAD_LEN),
            Err(SessionError::Reserved(1))
        );
    }

    #[test]
    fn high_length_bits() {
        let mut bytes = Header {
            txid: 1,
            kind: MessageType::DOWNLOAD_FILE_DATA,
            flags: 1,
            len: 0,
        }
        .to_bytes()
        .unwrap();
        bytes[11] = 1;
        bytes[12..16].copy_from_slice(&0x2345_6789_u32.to_be_bytes());
        let header = Header::from_bytes_unbounded(&bytes).unwrap();
        assert_eq!(header.len, 0x1_2345_6789);
        assert_eq!(header.to_bytes(), Ok(bytes));
        assert_eq!(
            Header::from_bytes(&bytes, CLIENT_MAX_PAYLOAD_LEN),
            Err(SessionError::TooLong(0x1_2345_6789))
        );
        let max = Header {
            len: Header::MAX_LEN,
            ..header
        };
        assert_eq!(
            Header::from_bytes_unbounded(&max.to_bytes().unwrap()),
            Ok(max)
        );
    }

    #[test]
    fn a_length_over_48_bits_is_an_error() {
        let header = Header {
            txid: 1,
            kind: MessageType::UPLOAD_FILE_DATA,
            flags: 0,
            len: Header::MAX_LEN + 1,
        };
        assert_eq!(
            header.to_bytes(),
            Err(SessionError::TooLong(Header::MAX_LEN + 1))
        );
        let cipher = SessionCipher::new(&AccountKey::EMPTY_PASSWORD);
        assert_eq!(
            cipher.seal_header(header),
            Err(SessionError::TooLong(Header::MAX_LEN + 1))
        );
    }

    #[test]
    fn partial_blocks_are_an_error_and_stay_as_they_were() {
        let cipher = SessionCipher::new(&AccountKey::EMPTY_PASSWORD);
        let mut data = [7; BLOCK_LEN + 1];
        let partial = Err(SessionError::PartialBlock(BLOCK_LEN + 1));
        assert_eq!(cipher.encrypt_blocks(&mut data), partial);
        assert_eq!(cipher.decrypt_blocks(&mut data), partial);
        assert_eq!(data, [7; BLOCK_LEN + 1]);
        cipher.encrypt_blocks(&mut data[..BLOCK_LEN]).unwrap();
        cipher.decrypt_blocks(&mut data[..BLOCK_LEN]).unwrap();
        assert_eq!(data, [7; BLOCK_LEN + 1]);
    }

    #[test]
    fn length_limits() {
        let header = |len| {
            Header {
                txid: 1,
                kind: MessageType(1),
                flags: 1,
                len,
            }
            .to_bytes()
            .unwrap()
        };
        let reply = header(u64::from(SERVER_MAX_PAYLOAD_LEN) + 1);
        assert_eq!(
            Header::from_bytes(&reply, SERVER_MAX_PAYLOAD_LEN),
            Err(SessionError::TooLong(u64::from(SERVER_MAX_PAYLOAD_LEN) + 1))
        );
        assert!(Header::from_bytes(&reply, CLIENT_MAX_PAYLOAD_LEN).is_ok());
        let client_max = u64::from(CLIENT_MAX_PAYLOAD_LEN);
        assert!(Header::from_bytes(&header(client_max), CLIENT_MAX_PAYLOAD_LEN).is_ok());
        assert_eq!(
            Header::from_bytes(&header(client_max + 1), CLIENT_MAX_PAYLOAD_LEN),
            Err(SessionError::TooLong(client_max + 1))
        );
    }
}
