use std::fmt::Write as _;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use ring::signature::{Ed25519KeyPair, KeyPair};

use super::{ChecksumKey, ChecksumSigError, ChecksumTrust};

fn pair(seed: u8) -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).expect("test seed")
}

fn public_key(pair: &Ed25519KeyPair) -> ChecksumKey {
    let bytes: [u8; 32] = pair
        .public_key()
        .as_ref()
        .try_into()
        .expect("32-byte public key");
    ChecksumKey::from_bytes(bytes)
}

fn sign(pair: &Ed25519KeyPair, body: &[u8]) -> Vec<u8> {
    format!("{}\n", STANDARD.encode(pair.sign(body).as_ref())).into_bytes()
}

#[test]
fn valid_signature_is_accepted_and_tampered_checksum_or_wrong_key_is_rejected() {
    let good_pair = pair(7);
    let other_pair = pair(9);
    let key = public_key(&good_pair);
    let body = b"deadbeef  PR-Watch-v1.1.0.zip\n";
    let sig = sign(&good_pair, body);

    assert_eq!(key.verify(body, &sig), Ok(()));
    assert_eq!(
        key.verify(b"00000000  PR-Watch-v1.1.0.zip\n", &sig),
        Err(ChecksumSigError::Mismatch)
    );
    assert_eq!(
        public_key(&other_pair).verify(body, &sig),
        Err(ChecksumSigError::Mismatch)
    );
}

#[test]
fn bad_signature_encoding_or_length_is_rejected() {
    let good_pair = pair(11);
    let key = public_key(&good_pair);
    let body = b"deadbeef  PR-Watch-v1.1.0.zip\n";

    assert_eq!(
        key.verify(body, b"not!valid!base64"),
        Err(ChecksumSigError::BadEncoding)
    );
    assert_eq!(
        key.verify(body, STANDARD.encode([1u8; 32]).as_bytes()),
        Err(ChecksumSigError::WrongLength(32))
    );
}

#[test]
fn key_parses_from_base64_and_hex_and_misconfigured_fails_closed() {
    let good_pair = pair(13);
    let expected = public_key(&good_pair);
    let raw = good_pair.public_key().as_ref();
    let b64 = STANDARD.encode(raw);
    let hex = raw.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    });

    assert_eq!(ChecksumKey::parse(&b64), Ok(expected.clone()));
    assert_eq!(ChecksumKey::parse(&hex), Ok(expected.clone()));
    assert_eq!(ChecksumTrust::from_raw(None), ChecksumTrust::Disabled);
    assert_eq!(
        ChecksumTrust::from_raw(Some("   ")),
        ChecksumTrust::Disabled
    );
    assert_eq!(
        ChecksumTrust::from_raw(Some(&b64)),
        ChecksumTrust::Required(expected)
    );
    assert!(matches!(
        ChecksumTrust::from_raw(Some("bad-key")),
        ChecksumTrust::Misconfigured(_)
    ));
}

#[test]
fn embedded_release_public_key_parses_into_required_trust() {
    let expected = ChecksumKey::parse("YSLjKNyhzQP6WPK38UPmxEf6sgHtvKIa1me3YefXu9E=")
        .expect("embedded release public key parses");
    assert_eq!(ChecksumTrust::embedded(), ChecksumTrust::Required(expected));
    assert_eq!(ChecksumTrust::test_override(false), None);
}
