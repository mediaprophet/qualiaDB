//! Unit tests for feature-gated HQC-128 / HQC-192 / HQC-256 code-based KEM.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use zeroize::Zeroize;

#[test]
fn hqc_all_variants_round_trip() {
    for variant in [HqcVariant::Hqc128, HqcVariant::Hqc192, HqcVariant::Hqc256] {
        let (mut sk, pk) = HqcSecretKey::from_seed(variant, &[0x42; 32]).unwrap();
        let (ct, mut ss_enc) = pk.encapsulate().unwrap();
        let ss_dec = sk.decapsulate(&ct).unwrap();
        assert_eq!(ss_enc, ss_dec);
        sk.zeroize();
        ss_enc.zeroize();
        assert!(sk.as_bytes().iter().all(|&b| b == 0));
        assert_eq!(ss_enc.as_bytes(), &[0u8; 32]);
    }
}
