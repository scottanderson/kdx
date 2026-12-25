//! The two-message handshake that opens every connection and doubles as login.
//!
//! Each side sends a [`Hello`], then a [`Proof`]. The client speaks first.

use sha1::{Digest, Sha1};
use subtle::ConstantTimeEq;
use twofish::cipher::{BlockCipherEncrypt, KeyInit};
use twofish::Twofish;

use crate::account::AccountKey;
use crate::challenge::RESPONSE_LEN;
use crate::msg::DecodeError;
use crate::wire::{pad4, Reader, Writer};
use crate::xor::xor_stream;

/// The protocol of every hello.
pub const PROTOCOL_TXP: [u8; 4] = *b"%TXP";
/// The sub-protocol used between clients, servers, and trackers.
pub const SUB_PROTOCOL_KDX: [u8; 4] = *b"%KDX";
/// The sub-protocol a GConsole peer sends; the client then switches to
/// [`Story::GConsole`](crate::challenge::Story::GConsole) and
/// [`Scramble::GConsole`](crate::session::Scramble::GConsole).
pub const SUB_PROTOCOL_GCONSOLE: [u8; 4] = *b"%HGC";
/// The only hello version that current programs accept.
pub const VERSION: u8 = 1;
/// Sub-version that Client 1.600 sends.
pub const CLIENT_SUB_VERSION: u8 = 0x10;
/// Sub-version that Server 1.620 sends.
pub const SERVER_SUB_VERSION: u8 = 0x20;
/// Sub-version that Tracker 1.110 sends.
pub const TRACKER_SUB_VERSION: u8 = 0x30;
/// Sub-version that a GConsole peer must send.
pub const GCONSOLE_SUB_VERSION: u8 = 0x40;
/// Largest hello that a receiver accepts.
pub const MAX_HELLO_LEN: usize = 0x800;
/// Longest login name that a hello can carry.
pub const MAX_NAME_LEN: usize = 31;
/// Length of a hello nonce.
pub const NONCE_LEN: usize = 12;

/// Errors from decoding or checking handshake messages.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum HandshakeError {
    /// More bytes are needed before the message can be decoded.
    #[error("need {0} bytes")]
    Incomplete(usize),
    /// The protocol is not [`PROTOCOL_TXP`].
    #[error("unknown protocol \"{}\"", .0.escape_ascii())]
    UnknownProtocol([u8; 4]),
    /// The peer's hello version is older than [`VERSION`].
    #[error("peer protocol too old (version {0})")]
    TooOld(u8),
    /// The peer's hello version is newer than [`VERSION`].
    #[error("peer protocol too new (version {0})")]
    TooNew(u8),
    /// The hello is longer than [`MAX_HELLO_LEN`].
    #[error("hello too long ({0} bytes)")]
    TooLong(usize),
    /// The login name is longer than [`MAX_NAME_LEN`].
    #[error("login name too long ({0} bytes)")]
    NameTooLong(usize),
    /// The peer's proof reports an error.
    #[error("peer rejected the handshake: {0:?}")]
    Rejected(ProofStatus),
    /// The proof does not match the account key or the challenge.
    #[error("authentication failed")]
    AuthFailed,
}

/// The first message from each side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    /// Sub-protocol, normally [`SUB_PROTOCOL_KDX`].
    pub sub_protocol: [u8; 4],
    /// Hello version, normally [`VERSION`].
    pub version: u8,
    /// Sub-version, such as [`CLIENT_SUB_VERSION`] or [`SERVER_SUB_VERSION`].
    pub sub_version: u8,
    /// Offset into the challenge table that the peer must answer.
    pub challenge: u16,
    /// Per-connection value that the peer's proof is computed over.
    pub nonce: [u8; NONCE_LEN],
    /// Login name, empty for a guest login and from servers.
    pub name: Vec<u8>,
}

impl Hello {
    /// Length of the fixed part, including the XOR key.
    pub const HEADER_LEN: usize = 0x24;

    /// Returns the total length of the hello that starts `buf`, after checking its header.
    pub fn peek_len(buf: &[u8]) -> Result<usize, HandshakeError> {
        let header = Self::header(buf)?;
        let len = Self::total_len(&header);
        if len > MAX_HELLO_LEN {
            return Err(HandshakeError::TooLong(len));
        }
        Ok(len)
    }

    /// Decodes the hello at the start of `buf` and returns it with its length.
    pub fn decode_prefix(buf: &[u8]) -> Result<(Self, usize), HandshakeError> {
        let len = Self::peek_len(buf)?;
        let mut wire = buf
            .get(..len)
            .ok_or(HandshakeError::Incomplete(len))?
            .to_vec();
        unmask(&mut wire);
        let hello =
            Self::read(&mut Reader::new(&wire)).map_err(|_| HandshakeError::Incomplete(len))?;
        Ok((hello, len))
    }

    /// The earlier name of [`Self::decode_prefix`].
    #[deprecated(note = "use `decode_prefix`")]
    pub fn decode(buf: &[u8]) -> Result<(Self, usize), HandshakeError> {
        Self::decode_prefix(buf)
    }

    fn read(r: &mut Reader<'_>) -> Result<Self, DecodeError> {
        r.skip(8)?;
        let sub_protocol = r.array()?;
        let version = r.u8()?;
        let sub_version = r.u8()?;
        let pad = r.u8()?;
        let name_len = r.u8()?;
        let ext = r.at(0x10).skip(4)?.u16()?;
        let challenge = r.u16()?;
        let nonce = r.array()?;
        r.at(Self::HEADER_LEN)
            .skip(usize::from(pad).saturating_add(usize::from(ext)))?;
        Ok(Self {
            sub_protocol,
            version,
            sub_version,
            challenge,
            nonce,
            name: r.vec(usize::from(name_len))?,
        })
    }

    /// Encodes the hello with the given XOR key.
    pub fn encode(&self, key: u32) -> Result<Vec<u8>, HandshakeError> {
        if self.name.len() > MAX_NAME_LEN {
            return Err(HandshakeError::NameTooLong(self.name.len()));
        }
        let mut out = Writer::with_capacity(pad4(Self::HEADER_LEN.saturating_add(self.name.len())))
            .u32(key)
            .bytes(&PROTOCOL_TXP)
            .bytes(&self.sub_protocol)
            .u8(self.version)
            .u8(self.sub_version)
            .u8(0)
            .u8(self.name.len() as u8)
            .zeros(6)
            .u16(self.challenge)
            .bytes(&self.nonce)
            .at(Self::HEADER_LEN)
            .bytes(&self.name)
            .pad4()
            .finish();
        unmask(&mut out);
        Ok(out)
    }

    /// Decrypts and checks the first [`Self::HEADER_LEN`] bytes.
    fn header(buf: &[u8]) -> Result<[u8; Self::HEADER_LEN], HandshakeError> {
        let (header, _) = buf
            .split_first_chunk::<{ Self::HEADER_LEN }>()
            .ok_or(HandshakeError::Incomplete(Self::HEADER_LEN))?;
        let mut header = *header;
        unmask(&mut header);
        let [_, _, _, _, p0, p1, p2, p3, ..] = header;
        let protocol = [p0, p1, p2, p3];
        if protocol != PROTOCOL_TXP {
            return Err(HandshakeError::UnknownProtocol(protocol));
        }
        match header[0x0c] {
            0 => Err(HandshakeError::TooOld(0)),
            VERSION => Ok(header),
            version => Err(HandshakeError::TooNew(version)),
        }
    }

    fn total_len(header: &[u8; Self::HEADER_LEN]) -> usize {
        let name_len = usize::from(header[0x0f]);
        let pad = usize::from(header[0x0e]);
        let ext = usize::from(u16::from_be_bytes([header[0x14], header[0x15]]));
        pad4(
            name_len
                .saturating_add(pad)
                .saturating_add(ext)
                .saturating_add(Self::HEADER_LEN),
        )
    }
}

/// Result code at the end of a [`Proof`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ProofStatus {
    /// The sender accepted our hello.
    Ok,
    /// The sender does not speak our protocol or sub-protocol.
    UnknownProtocol,
    /// The sender considers us too old.
    TooOld,
    /// The sender considers us too new.
    TooNew,
    /// A value not seen in the binaries.
    Other(u8),
}

impl ProofStatus {
    /// Converts a wire byte.
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0x10 => Self::Ok,
            2 => Self::UnknownProtocol,
            3 => Self::TooOld,
            4 => Self::TooNew,
            other => Self::Other(other),
        }
    }

    /// The wire byte.
    pub const fn to_byte(self) -> u8 {
        match self {
            Self::Ok => 0x10,
            Self::UnknownProtocol => 2,
            Self::TooOld => 3,
            Self::TooNew => 4,
            Self::Other(byte) => byte,
        }
    }
}

/// The earlier name of [`ProofStatus`].
#[deprecated(note = "use `ProofStatus`")]
pub type Status = ProofStatus;

/// The second message from each side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    /// Proof of the account key over the receiver's nonce. Its first 4 bytes are the XOR key.
    pub auth: [u8; 20],
    /// The challenge table bytes at the offset that the receiver asked for.
    pub response: [u8; RESPONSE_LEN],
    /// Whether the sender accepted the receiver's hello.
    pub status: ProofStatus,
}

impl Proof {
    /// Wire length in bytes.
    pub const LEN: usize = 44;

    /// Builds an accepting proof for a peer with `peer_nonce`.
    pub fn new_ok(
        key: &AccountKey,
        peer_nonce: &[u8; NONCE_LEN],
        response: [u8; RESPONSE_LEN],
    ) -> Self {
        Self {
            auth: compute_auth(key, peer_nonce),
            response,
            status: ProofStatus::Ok,
        }
    }

    /// Builds the proof that rejects a peer's hello.
    pub fn new_error(peer_nonce: &[u8; NONCE_LEN], status: ProofStatus) -> Self {
        let [_, _, _, _, n0, n1, n2, n3, ..] = *peer_nonce;
        let word = u32::from_le_bytes([n0, n1, n2, n3]) ^ 0x201f_7790;
        Self {
            auth: Writer::new().u32(word).zeros(16).finish_array(),
            response: [0; RESPONSE_LEN],
            status,
        }
    }

    /// Decodes a proof.
    pub fn decode(buf: &[u8]) -> Result<Self, HandshakeError> {
        let (wire, _) = buf
            .split_first_chunk::<{ Self::LEN }>()
            .ok_or(HandshakeError::Incomplete(Self::LEN))?;
        let mut wire = *wire;
        unmask(&mut wire);
        let mut r = Reader::new(&wire);
        let short = |_| HandshakeError::Incomplete(Self::LEN);
        Ok(Self {
            auth: r.array().map_err(short)?,
            response: r.array().map_err(short)?,
            status: ProofStatus::from_byte(r.u8().map_err(short)?),
        })
    }

    /// Encodes the proof.
    pub fn encode(&self) -> [u8; Self::LEN] {
        let mut wire = Writer::with_capacity(Self::LEN)
            .bytes(&self.auth)
            .bytes(&self.response)
            .u8(self.status.to_byte())
            .zeros_to(Self::LEN)
            .finish_array();
        unmask(&mut wire);
        wire
    }

    /// Checks a peer's proof against our nonce and the challenge response we expect.
    ///
    /// A wrong proof takes the same time wherever it differs.
    pub fn verify(
        &self,
        key: &AccountKey,
        own_nonce: &[u8; NONCE_LEN],
        expected_response: &[u8; RESPONSE_LEN],
    ) -> Result<(), HandshakeError> {
        if self.status != ProofStatus::Ok {
            return Err(HandshakeError::Rejected(self.status));
        }
        let auth = self.auth.ct_eq(&compute_auth(key, own_nonce));
        let response = self.response.ct_eq(expected_response);
        if !bool::from(auth & response) {
            return Err(HandshakeError::AuthFailed);
        }
        Ok(())
    }
}

/// Computes a proof's `auth` field for a peer with `peer_nonce`.
pub fn compute_auth(key: &AccountKey, peer_nonce: &[u8; NONCE_LEN]) -> [u8; 20] {
    let (s, n) = (key.as_bytes(), peer_nonce);
    let mut sha = Sha1::new();
    for part in [
        &s[0..4],
        &n[0..4],
        &s[4..12],
        &n[4..8],
        &s[12..20],
        &n[8..12],
        &s[20..32],
    ] {
        sha.update(part);
    }
    let mut auth: [u8; 20] = sha.finalize().into();
    if let Some(block) = auth.first_chunk_mut::<16>() {
        Twofish::new(key.as_bytes().into()).encrypt_block(block.into());
    }
    auth
}

/// Applies the XOR stream keyed by the first word to the bytes after it.
fn unmask(wire: &mut [u8]) {
    if let Some((key, body)) = wire.split_first_chunk_mut::<4>() {
        xor_stream(u32::from_be_bytes(*key), body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello() -> Hello {
        Hello {
            sub_protocol: SUB_PROTOCOL_KDX,
            version: VERSION,
            sub_version: CLIENT_SUB_VERSION,
            challenge: 123,
            nonce: *b"0123456789ab",
            name: b"admin".to_vec(),
        }
    }

    #[test]
    fn hello_round_trip() {
        let wire = hello().encode(0xdead_beef).unwrap();
        assert_eq!(wire.len(), 44);
        assert_eq!(Hello::decode_prefix(&wire), Ok((hello(), 44)));
        assert_eq!(
            Hello::decode_prefix(&wire[..40]),
            Err(HandshakeError::Incomplete(44))
        );
    }

    #[test]
    fn hello_rejects_bad_version() {
        let mut bad = hello();
        bad.version = 2;
        let wire = bad.encode(7).unwrap();
        assert_eq!(Hello::decode_prefix(&wire), Err(HandshakeError::TooNew(2)));
    }

    #[test]
    fn proof_round_trip_and_verify() {
        let key = AccountKey::from_password(b"pw");
        let nonce = *b"0123456789ab";
        let proof = Proof::new_ok(&key, &nonce, [7; 20]);
        let decoded = Proof::decode(&proof.encode()).unwrap();
        assert_eq!(decoded, proof);
        assert_eq!(decoded.verify(&key, &nonce, &[7; 20]), Ok(()));
        assert_eq!(
            decoded.verify(&key, &nonce, &[8; 20]),
            Err(HandshakeError::AuthFailed)
        );
        let other = AccountKey::from_password(b"other");
        assert_eq!(
            decoded.verify(&other, &nonce, &[7; 20]),
            Err(HandshakeError::AuthFailed)
        );
    }

    #[test]
    fn error_proof_round_trip() {
        let proof = Proof::new_error(b"0123456789ab", ProofStatus::TooOld);
        let decoded = Proof::decode(&proof.encode()).unwrap();
        assert_eq!(decoded, proof);
        assert_eq!(
            decoded.verify(&AccountKey::EMPTY_PASSWORD, b"0123456789ab", &[0; 20]),
            Err(HandshakeError::Rejected(ProofStatus::TooOld))
        );
    }
}
