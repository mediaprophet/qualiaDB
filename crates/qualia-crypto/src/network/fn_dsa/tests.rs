//! Unit tests for feature-gated FN-DSA (Falcon-512 / Falcon-1024).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use zeroize::Zeroize;

#[test]
fn fndsa_512_and_1024_round_trip() {
    for variant in [FnDsaVariant::FnDsa512, FnDsaVariant::FnDsa1024] {
        let (mut sk, pk) = FnDsaSecretKey::from_seed(variant, &[0x42; 32]).unwrap();
        let sig1 = sk.sign_deterministic(b"compact-edge-msg").unwrap();
        let sig2 = sk.sign_deterministic(b"compact-edge-msg").unwrap();
        assert_eq!(sig1, sig2);
        assert!(pk.verify(b"compact-edge-msg", &sig1).is_ok());
        assert!(pk.verify(b"tampered", &sig1).is_err());

        let sig_r = sk.sign(b"randomized-msg").unwrap();
        assert!(pk.verify(b"randomized-msg", &sig_r).is_ok());

        sk.zeroize();
        assert!(sk.as_bytes().iter().all(|&b| b == 0));
    }
}
