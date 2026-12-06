//! Unit tests for PQ hash-based selective disclosure (`SD-CBOR-LD` & `SD-NQuin`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use std::collections::BTreeMap;

#[test]
fn sd_cbor_ld_and_nquin_round_trip() {
    let mut claims = BTreeMap::new();
    claims.insert("age".to_string(), "30".to_string());
    claims.insert("secret".to_string(), "top-secret-val".to_string());

    let issuer = SdCborLdIssuer::from_seed(PqSdAlg::MlDsa87, &[0x42; 32]).unwrap();
    let pk = issuer.public_key();
    let cred = issuer.issue("did:qualia:i", "urn:id:1", &claims).unwrap();
    assert!(cred.verify_issuer_root(&pk).is_ok());

    let pres = cred.disclose(&["age"], b"n1").unwrap();
    let wire = pres.to_cbor_ld_bytes().unwrap();
    assert!(!wire.windows(b"top-secret-val".len()).any(|w| w == b"top-secret-val"));
    assert!(pres.verify(&pk, b"n1").is_ok());
    assert!(pres.verify(&pk, b"n2").is_err());

    let h = SdNQuin::new(5, [0x11; 32], 0b11, 1000);
    let q = h.to_nquin(0x42);
    assert!(q.verify_ecc_parity());
    assert_eq!(SdNQuin::from_bytes(&h.to_bytes()).unwrap(), h);
    assert!(SdNQuin::from_bytes(&[0u8; 48]).is_err());
}
