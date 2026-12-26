//! The acceptor against a client written with `kdx-codec`, over an in-memory stream.

use futures_util::{SinkExt, StreamExt};
use kdx_codec::{Handshake, HandshakeCodec};
use kdx_proto::handshake::{
    Hello, Proof, ProofStatus, CLIENT_SUB_VERSION, GCONSOLE_SUB_VERSION, SERVER_SUB_VERSION,
    SUB_PROTOCOL_GCONSOLE, SUB_PROTOCOL_KDX, VERSION,
};
use kdx_proto::{AccountKey, ChallengeTable};
use kdx_server::{AcceptError, Acceptor};
use tokio::io::DuplexStream;
use tokio_util::codec::Framed;

const NONCE: [u8; 12] = [1; 12];

const fn acceptor(table: &ChallengeTable, reject: Option<ProofStatus>) -> Acceptor<'_> {
    let acceptor = Acceptor::new(table);
    match reject {
        Some(status) => acceptor.with_reject(status),
        None => acceptor,
    }
}

/// Sends the client's hello as `name` and returns the server's.
async fn hello(client: &mut Framed<DuplexStream, HandshakeCodec>, name: &[u8]) -> Hello {
    let hello = Hello {
        sub_protocol: SUB_PROTOCOL_KDX,
        version: VERSION,
        sub_version: CLIENT_SUB_VERSION,
        challenge: 5,
        nonce: NONCE,
        name: name.to_vec(),
    };
    client
        .send(Handshake::Hello { hello, key: 0 })
        .await
        .unwrap();
    match client.next().await.unwrap().unwrap() {
        Handshake::Hello { hello, .. } => hello,
        Handshake::Proof(_) => unreachable!("the codec reads a hello first"),
    }
}

/// Sends the client's proof under `key` and returns the server's, or `None` if it closes.
async fn proof(
    client: &mut Framed<DuplexStream, HandshakeCodec>,
    table: &ChallengeTable,
    server: &Hello,
    key: &AccountKey,
) -> Option<Proof> {
    let response = table.response(server.challenge).unwrap();
    let ours = Proof::new_ok(key, &server.nonce, response);
    client.send(Handshake::Proof(ours)).await.unwrap();
    // The codec reports a close before the proof as truncated.
    match client.next().await? {
        Ok(Handshake::Proof(proof)) => Some(proof),
        Ok(other) => panic!("expected a proof, got {other:?}"),
        Err(_) => None,
    }
}

#[tokio::test]
async fn accepts_the_right_key() {
    let table = ChallengeTable::default();
    let key = AccountKey::from_password(b"pw");
    let (ours, theirs) = tokio::io::duplex(1024);
    let server = tokio::spawn({
        let (table, key) = (table.clone(), key.clone());
        async move {
            let accepted = acceptor(&table, None)
                .accept(theirs, |client| {
                    assert_eq!(client.name, b"admin");
                    Ok(Some(key))
                })
                .await
                .unwrap();
            (accepted.client.name, accepted.key)
        }
    });
    let mut client = Framed::new(ours, HandshakeCodec::new());
    let server_hello = hello(&mut client, b"admin").await;
    assert_eq!(server_hello.sub_version, SERVER_SUB_VERSION);
    let reply = proof(&mut client, &table, &server_hello, &key)
        .await
        .unwrap();
    let expected = table.response(5).unwrap();
    reply.verify(&key, &NONCE, &expected).unwrap();
    let (name, accepted_key) = server.await.unwrap();
    assert_eq!(name, b"admin");
    assert_eq!(accepted_key, key);
}

#[tokio::test]
async fn the_hello_has_the_sub_protocol_and_sub_version_set() {
    let table = ChallengeTable::default();
    let (ours, theirs) = tokio::io::duplex(1024);
    tokio::spawn(async move {
        Acceptor::new(&table)
            .with_sub_protocol(SUB_PROTOCOL_GCONSOLE)
            .with_sub_version(GCONSOLE_SUB_VERSION)
            .accept(theirs, |_| Ok(None))
            .await
    });
    let mut client = Framed::new(ours, HandshakeCodec::new());
    let server_hello = hello(&mut client, b"admin").await;
    assert_eq!(server_hello.sub_protocol, SUB_PROTOCOL_GCONSOLE);
    assert_eq!(server_hello.sub_version, GCONSOLE_SUB_VERSION);
}

#[tokio::test]
async fn rejects_a_wrong_key_with_the_status() {
    let table = ChallengeTable::default();
    let (ours, theirs) = tokio::io::duplex(1024);
    let server = tokio::spawn({
        let table = table.clone();
        async move {
            let right = AccountKey::from_password(b"pw");
            acceptor(&table, Some(ProofStatus::Other(1)))
                .accept(theirs, |_| Ok(Some(right)))
                .await
        }
    });
    let mut client = Framed::new(ours, HandshakeCodec::new());
    let server_hello = hello(&mut client, b"admin").await;
    let wrong = AccountKey::from_password(b"wrong");
    let reply = proof(&mut client, &table, &server_hello, &wrong)
        .await
        .unwrap();
    assert_eq!(reply.status, ProofStatus::Other(1));
    let err = server.await.unwrap().unwrap_err();
    assert!(matches!(err, AcceptError::LoginFailed { .. }), "{err}");
}

#[tokio::test]
async fn closes_on_an_unknown_login_without_a_reject_status() {
    let table = ChallengeTable::default();
    let (ours, theirs) = tokio::io::duplex(1024);
    let server = tokio::spawn({
        let table = table.clone();
        async move {
            let result = acceptor(&table, None).accept(theirs, |_| Ok(None)).await;
            // Dropping the stream closes the connection.
            result.map(|_| ())
        }
    });
    let mut client = Framed::new(ours, HandshakeCodec::new());
    let server_hello = hello(&mut client, b"nobody").await;
    let key = AccountKey::from_password(b"pw");
    assert!(proof(&mut client, &table, &server_hello, &key)
        .await
        .is_none());
    let err = server.await.unwrap().unwrap_err();
    assert_eq!(err.to_string(), "login \"nobody\" failed");
}

#[tokio::test]
async fn refuses_a_hello_before_the_proof() {
    let table = ChallengeTable::default();
    let (ours, theirs) = tokio::io::duplex(1024);
    let server = tokio::spawn({
        let table = table.clone();
        async move {
            acceptor(&table, None)
                .accept(theirs, |_| Err(ProofStatus::TooOld))
                .await
                .map(|_| ())
        }
    });
    let mut client = Framed::new(ours, HandshakeCodec::new());
    hello(&mut client, b"admin").await;
    let Some(Ok(Handshake::Proof(reply))) = client.next().await else {
        panic!("no refusal");
    };
    assert_eq!(reply.status, ProofStatus::TooOld);
    let err = server.await.unwrap().unwrap_err();
    assert!(
        matches!(
            err,
            AcceptError::Refused {
                status: ProofStatus::TooOld,
                ..
            }
        ),
        "{err}"
    );
}

#[tokio::test]
async fn reports_a_close_after_the_hello_as_closed() {
    let table = ChallengeTable::default();
    let (ours, theirs) = tokio::io::duplex(1024);
    let server = tokio::spawn({
        let table = table.clone();
        async move {
            let key = AccountKey::from_password(b"pw");
            acceptor(&table, None)
                .accept(theirs, |_| Ok(Some(key)))
                .await
                .map(|_| ())
        }
    });
    let mut client = Framed::new(ours, HandshakeCodec::new());
    hello(&mut client, b"admin").await;
    drop(client);
    let err = server.await.unwrap().unwrap_err();
    assert!(matches!(err, AcceptError::Closed), "{err}");
}
