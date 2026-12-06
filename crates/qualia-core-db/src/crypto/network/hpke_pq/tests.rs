//! Unit tests for RFC 9180 PQ-HPKE (Base, Auth, streaming sequences, negative tampering).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;

#[test]
fn base_mode_pairwise_matrix_and_empty_plaintext() {
    for kem in [HpkeKem::XWing, HpkeKem::MlKem768, HpkeKem::MlKem1024] {
        let (sk, pk) = kem.derive_keypair_from_seed(&[0x42; 32]).unwrap();
        for kdf in [HpkeKdf::HkdfSha256, HpkeKdf::HkdfSha384] {
            for aead in [HpkeAead::Aes256Gcm, HpkeAead::ChaCha20Poly1305] {
                let (enc, ct) = seal(kem, kdf, aead, &pk, b"info", b"aad", b"payload").unwrap();
                let pt = open(kem, kdf, aead, &sk, &enc, b"info", b"aad", &ct).unwrap();
                assert_eq!(pt, b"payload");

                let (enc0, ct0) = seal(kem, kdf, aead, &pk, b"", b"", b"").unwrap();
                assert_eq!(ct0.len(), 16);
                assert!(open(kem, kdf, aead, &sk, &enc0, b"", b"", &ct0)
                    .unwrap()
                    .is_empty());
            }
        }
    }
}

#[test]
fn auth_mode_cross_mode_and_wrong_sender_rejected() {
    let (sk_r, pk_r) = HpkeKem::XWing.derive_keypair_from_seed(&[0x11; 32]).unwrap();
    let (sk_s, pk_s) = HpkeKem::XWing.derive_keypair_from_seed(&[0x22; 32]).unwrap();
    let (_sk_x, pk_x) = HpkeKem::XWing.derive_keypair_from_seed(&[0x33; 32]).unwrap();

    let (enc, ct) = seal_auth(
        HpkeKem::XWing,
        HpkeKdf::HkdfSha384,
        HpkeAead::Aes256Gcm,
        &pk_r,
        &sk_s,
        b"i",
        b"a",
        b"msg",
    )
    .unwrap();
    assert_eq!(
        open_auth(
            HpkeKem::XWing,
            HpkeKdf::HkdfSha384,
            HpkeAead::Aes256Gcm,
            &sk_r,
            &pk_s,
            &enc,
            b"i",
            b"a",
            &ct,
        )
        .unwrap(),
        b"msg"
    );
    assert!(open(
        HpkeKem::XWing,
        HpkeKdf::HkdfSha384,
        HpkeAead::Aes256Gcm,
        &sk_r,
        &enc,
        b"i",
        b"a",
        &ct,
    )
    .is_err());
    assert!(open_auth(
        HpkeKem::XWing,
        HpkeKdf::HkdfSha384,
        HpkeAead::Aes256Gcm,
        &sk_r,
        &pk_x,
        &enc,
        b"i",
        b"a",
        &ct,
    )
    .is_err());
}

#[test]
fn streaming_sequence_and_retry_after_failed_open() {
    let (sk, pk) = HpkeKem::MlKem1024
        .derive_keypair_from_seed(&[0x55; 32])
        .unwrap();
    let (enc, mut cs) = setup_sender(
        HpkeKem::MlKem1024,
        HpkeKdf::HkdfSha384,
        HpkeAead::Aes256Gcm,
        &pk,
        b"stream",
    )
    .unwrap();
    let mut cr = setup_receiver(
        HpkeKem::MlKem1024,
        HpkeKdf::HkdfSha384,
        HpkeAead::Aes256Gcm,
        &sk,
        &enc,
        b"stream",
    )
    .unwrap();

    let c0 = cs.seal(b"a0", b"m0").unwrap();
    let c1 = cs.seal(b"a1", b"m1").unwrap();
    // Out-of-order c1 fails and leaves seq at 0
    assert!(cr.open(b"a1", &c1).is_err());
    assert_eq!(cr.open(b"a0", &c0).unwrap(), b"m0");
    // Replay c0 fails at seq 1
    assert!(cr.open(b"a0", &c0).is_err());
    assert_eq!(cr.open(b"a1", &c1).unwrap(), b"m1");
}
