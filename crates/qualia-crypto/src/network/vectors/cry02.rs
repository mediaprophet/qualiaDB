//! CRY-02.12 frozen transcript / HKDF / Finished oracle vectors and live handshake tests.
//!
//! Independent reproduction: production `Transcript` / `hkdf_sha384` / `hybrid_shared_secret`
//! / `finished_mac` are compared to independent oracles calling `sha2`/`hkdf` directly
//! and to frozen hex constants.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use hkdf::Hkdf;
use sha2::{Digest, Sha384};

use crate::network::types::AEAD_KEY_LEN;
use qualia_qdnf_types::types::StrongDigest;

/// Test-only ML-KEM shared-secret stand-in.
pub const TEST_KEM_SS: [u8; 32] = [0x11; 32];
/// Test-only X25519 shared-secret stand-in.
pub const TEST_X25519_SS: [u8; 32] = [0x22; 32];

const TRANSCRIPT_DOMAIN: &[u8] = b"QPR-TRANSCRIPT-PQ-1";
const HKDF_SALT: &[u8] = b"qpr-pq-1";
const HYBRID_INFO_I2R: &[u8] = b"qpr-pq-1/qlink/i2r";
const FINISHED_ROLE: &[u8] = b"qsession";

const TEST_ITEMS: [(&[u8], &[u8]); 2] = [(b"suite", b"qpr-pq-1"), (b"role", b"initiator")];

const FROZEN_TRANSCRIPT_SHA384: &str =
    "ee2f945dd01bbc31ae228d7c290e6e0af0565c340e9ce9aee937134108e830b1735ea4b105926b219c1ffbec2b448af5";
const FROZEN_HYBRID_I2R: &str = "e4c3fcd4ce69a212c883d7114078ce410751cf110fb37d61ee618df833e1bea5";
const FROZEN_UNKEYED_FINISHED_MAC: &str =
    "e54cbc5e7a76090d363870c177dcae3585212d137ad915883472ab3707387f88ef2aaec684bd799d9ad65ad074d707d8";
const FROZEN_HMAC_FINISHED_I2R: &str =
    "5cde4e858f2da421619aa6b32ff7f2501cbd3eb67b690fbd69ca82c7d87da8711a77626b7f0abc02d78a71bc36cb58d9";
const TEST_FINISHED_SECRET: [u8; AEAD_KEY_LEN] = [0x42; AEAD_KEY_LEN];

/// Independent transcript digest oracle (must not call `Transcript`).
pub fn oracle_transcript_digest(items: &[(&[u8], &[u8])]) -> StrongDigest {
    let mut hasher = Sha384::new();
    hasher.update(TRANSCRIPT_DOMAIN);
    for &(label, value) in items {
        let label_len = u16::try_from(label.len()).expect("test label fits u16");
        let value_len = u32::try_from(value.len()).expect("test value fits u32");
        hasher.update(label_len.to_be_bytes());
        hasher.update(label);
        hasher.update(value_len.to_be_bytes());
        hasher.update(value);
    }
    digest_from_sha384(hasher)
}

fn oracle_hkdf_sha384(salt: Option<&[u8]>, ikm: &[u8], info: &[u8], okm: &mut [u8]) {
    let hk = Hkdf::<Sha384>::new(salt, ikm);
    hk.expand(info, okm)
        .expect("test-only HKDF expand within SHA-384 limit");
}

fn oracle_hybrid_shared_secret(
    ml_kem_ss: &[u8; 32],
    x25519_ss: &[u8; 32],
    info: &[u8],
    out: &mut [u8],
) {
    let mut ikm = [0u8; 64];
    ikm[..32].copy_from_slice(ml_kem_ss);
    ikm[32..].copy_from_slice(x25519_ss);
    oracle_hkdf_sha384(Some(HKDF_SALT), &ikm, info, out);
}

fn oracle_finished_mac(transcript_digest: &StrongDigest, role: &[u8]) -> StrongDigest {
    let mut buf = [0u8; 64];
    buf[..48].copy_from_slice(&transcript_digest.0);
    let role_len = role.len().min(16);
    buf[48..48 + role_len].copy_from_slice(&role[..role_len]);
    let mut hasher = Sha384::new();
    hasher.update(buf);
    digest_from_sha384(hasher)
}

fn digest_from_sha384(hasher: Sha384) -> StrongDigest {
    let out = hasher.finalize();
    let mut d = StrongDigest::ZERO;
    d.0.copy_from_slice(&out);
    d
}

fn decode_hex<const N: usize>(hex: &str) -> [u8; N] {
    let raw = hex::decode(hex).expect("valid hex");
    raw.try_into().expect("exact length")
}

fn production_transcript() -> crate::network::transcript::Transcript {
    let mut t = crate::network::transcript::Transcript::new();
    t.append(TEST_ITEMS[0].0, TEST_ITEMS[0].1).unwrap();
    t.append(TEST_ITEMS[1].0, TEST_ITEMS[1].1).unwrap();
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::network::errors::CryptoError;
    use crate::network::kdf::{hkdf_sha384, hybrid_shared_secret};
    use crate::network::transcript::{Transcript, MAX_TRANSCRIPT};
    use crate::network::x25519::X25519Secret;
    use crate::network::finished::finished_mac;

    fn independent_finished(
        secret: &[u8; 32],
        transcript_digest: &StrongDigest,
        initiator_to_responder: bool,
    ) -> StrongDigest {
        use hmac::{Hmac, KeyInit, Mac};
        let role: &[u8] = if initiator_to_responder {
            b"qpr-pq-1/finished/i2r"
        } else {
            b"qpr-pq-1/finished/r2i"
        };
        let mut data = [0u8; 80];
        data[..48].copy_from_slice(&transcript_digest.0);
        let n = role.len().min(32);
        data[48..48 + n].copy_from_slice(&role[..n]);
        let mut mac = Hmac::<Sha384>::new_from_slice(secret).expect("HMAC key length");
        mac.update(&data[..48 + n]);
        let tag = mac.finalize().into_bytes();
        let mut out = StrongDigest::ZERO;
        out.0.copy_from_slice(&tag);
        out
    }

    #[test]
    fn transcript_matches_oracle_and_frozen_hex() {
        let production = production_transcript().digest();
        let oracle = oracle_transcript_digest(&TEST_ITEMS);
        let frozen = StrongDigest(decode_hex::<48>(FROZEN_TRANSCRIPT_SHA384));
        assert_eq!(production, oracle);
        assert_eq!(production, frozen);
    }

    #[test]
    fn hybrid_shared_secret_matches_oracle_and_is_not_xor() {
        let mut production = [0u8; 32];
        hybrid_shared_secret(
            &TEST_KEM_SS,
            &TEST_X25519_SS,
            HYBRID_INFO_I2R,
            &mut production,
        )
        .unwrap();

        let mut via_hkdf = [0u8; 32];
        let mut ikm = [0u8; 64];
        ikm[..32].copy_from_slice(&TEST_KEM_SS);
        ikm[32..].copy_from_slice(&TEST_X25519_SS);
        hkdf_sha384(Some(HKDF_SALT), &ikm, HYBRID_INFO_I2R, &mut via_hkdf).unwrap();

        let mut oracle = [0u8; 32];
        oracle_hybrid_shared_secret(&TEST_KEM_SS, &TEST_X25519_SS, HYBRID_INFO_I2R, &mut oracle);

        let frozen = decode_hex::<32>(FROZEN_HYBRID_I2R);
        assert_eq!(production, via_hkdf);
        assert_eq!(production, oracle);
        assert_eq!(production, frozen);
        assert_ne!(production, [0x33; 32]);
    }

    #[test]
    fn finished_mac_is_stable() {
        let digest = production_transcript().digest();
        let production = finished_mac(&TEST_FINISHED_SECRET, &digest, true).unwrap();
        let oracle = independent_finished(&TEST_FINISHED_SECRET, &digest, true);
        let frozen = StrongDigest(decode_hex::<48>(FROZEN_HMAC_FINISHED_I2R));
        assert_eq!(production, oracle);
        assert_eq!(production, frozen);

        let unkeyed = oracle_finished_mac(&digest, FINISHED_ROLE);
        let historical = StrongDigest(decode_hex::<48>(FROZEN_UNKEYED_FINISHED_MAC));
        assert_eq!(unkeyed, historical);
        assert_ne!(production, unkeyed);
    }

    #[test]
    pub fn all_zero_x25519_rejected() {
        let secret = X25519Secret::from_bytes([0x42; 32]);
        assert_eq!(
            secret.diffie_hellman(&[0u8; 32]),
            Err(CryptoError::CryptoFailure)
        );
    }

    #[test]
    pub fn truncated_transcript_item_is_not_hashed_as_success() {
        let mut t = Transcript::new();
        t.append(TEST_ITEMS[0].0, TEST_ITEMS[0].1).unwrap();
        t.append(TEST_ITEMS[1].0, TEST_ITEMS[1].1).unwrap();
        let success = t.digest();
        let success_len = t.as_bytes().len();

        let overflow = [0u8; MAX_TRANSCRIPT];
        assert_eq!(t.append(b"overflow", &overflow), Err(CryptoError::Capacity));
        assert_eq!(t.as_bytes().len(), success_len);
        assert_eq!(t.digest(), success);
        assert_ne!(oracle_transcript_digest(&[TEST_ITEMS[0]]), success);
    }
}
