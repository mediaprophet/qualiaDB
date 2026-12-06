//! Unit tests for IETF X-Wing, CNSA 2.0 hybrid KEM, low-order X25519 rejection,
//! and zero-heap `QecpKemRef` packing.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use crate::crypto::network::types::{ML_KEM_1024_PK_LEN, ML_KEM_768_PK_LEN};
use zeroize::Zeroize;

#[test]
fn xwing_round_trip_and_deterministic_seed() {
    let seed = [0x42u8; 32];
    let (sk1, pk1) = XWingSecretKey::from_seed(&seed).unwrap();
    let (sk2, pk2) = XWingSecretKey::from_seed(&seed).unwrap();
    assert_eq!(pk1, pk2);
    assert_eq!(sk1.public_key(), pk1);

    let eseed = [0x5Au8; 64];
    let (ct, ss_enc) = xwing_encapsulate_deterministic(&pk1, &eseed).unwrap();
    let ss_dec = xwing_decapsulate(&sk2, &ct).unwrap();
    assert_eq!(ss_enc, ss_dec);
    assert_ne!(ss_enc.as_bytes(), &[0u8; 32]);
}

#[test]
fn cnsa2_round_trip_and_domain_separation_from_xwing() {
    let seed = [0x33u8; 32];
    let (c_sk, c_pk) = Cnsa2HybridKem::from_seed(&seed).unwrap();
    let (_x_sk, x_pk) = XWingSecretKey::from_seed(&seed).unwrap();
    assert_ne!(&c_pk.as_bytes()[..XWING_PK_LEN], x_pk.as_bytes());

    let (ct, ss_enc) = cnsa2_encapsulate(&c_pk).unwrap();
    let ss_dec = cnsa2_decapsulate(&c_sk, &ct).unwrap();
    assert_eq!(ss_enc, ss_dec);
    assert_ne!(ss_enc.as_bytes(), &[0u8; 32]);
}

#[test]
fn rejects_low_order_x25519_and_all_zero_secrets() {
    let low_order = [
        [0x00u8; 32],
        {
            let mut p = [0u8; 32];
            p[0] = 1;
            p
        },
        [
            0xe0, 0xeb, 0x7a, 0x7c, 0x3b, 0x41, 0xb8, 0xae, 0x16, 0x56, 0xe3, 0xfa, 0xf1, 0x9f,
            0xc4, 0x6a, 0xda, 0x09, 0x8d, 0xeb, 0x9c, 0x32, 0xb1, 0xfd, 0x86, 0x62, 0x05, 0x16,
            0x5f, 0x49, 0xb8, 0x80,
        ],
    ];
    let (_x_sk, x_pk) = XWingSecretKey::from_seed(&[0x11; 32]).unwrap();
    let (_c_sk, c_pk) = Cnsa2HybridKem::from_seed(&[0x22; 32]).unwrap();
    for pt in &low_order {
        assert!(reject_weak_x25519_point(pt).is_err());

        let mut bad_x = *x_pk.as_bytes();
        bad_x[ML_KEM_768_PK_LEN..].copy_from_slice(pt);
        assert!(XWingPublicKey::from_bytes(&bad_x).is_err());

        let mut bad_c = *c_pk.as_bytes();
        bad_c[ML_KEM_1024_PK_LEN..].copy_from_slice(pt);
        assert!(Cnsa2PublicKey::from_bytes(&bad_c).is_err());
    }
    assert!(XWingSharedSecret::from_nonzero_bytes(&[0u8; 32]).is_err());
    assert!(Cnsa2SharedSecret::from_nonzero_bytes(&[0u8; 32]).is_err());
}

#[test]
fn qecp_kem_ref_nquin_and_wire_round_trip() {
    let (_sk, pk) = XWingSecretKey::from_seed(&[0x77; 32]).unwrap();
    let (ct, ss) = xwing_encapsulate(&pk).unwrap();
    let kref = QecpKemRef::from_xwing_exchange(42, &pk, &ct, &ss, 1_765_000_000);
    let q = kref.to_nquin(0x42_0001);
    assert!(q.verify_ecc_parity());
    assert_ne!(q.object & (1u64 << 63), 0);

    let wire = kref.to_wire_bytes();
    let decoded = QecpKemRef::from_wire_bytes(&wire).unwrap();
    assert_eq!(decoded, kref);
    assert!(QecpKemRef::from_wire_bytes(&[0u8; 48]).is_err());
}

#[test]
fn secret_zeroize_and_redacted_debug() {
    let seed = [0xABu8; 32];
    let (mut sk, pk) = XWingSecretKey::from_seed(&seed).unwrap();
    let (_ct, mut ss) = xwing_encapsulate(&pk).unwrap();
    assert_eq!(format!("{sk:?}"), "XWingSecretKey([REDACTED])");
    assert_eq!(format!("{ss:?}"), "XWingSharedSecret([REDACTED])");
    sk.zeroize();
    ss.zeroize();
    assert_eq!(sk.seed_bytes(), &[0u8; 32]);
    assert_eq!(ss.as_bytes(), &[0u8; 32]);
}
