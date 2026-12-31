//! Unit tests for FIPS 203 ML-KEM-512/768/1024 adapters.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::*;
use crate::crypto::network::types::{
    AlgorithmSpec, ML_KEM_1024_CT_LEN, ML_KEM_1024_PK_LEN, ML_KEM_1024_SK_LEN,
    ML_KEM_512_CT_LEN, ML_KEM_512_PK_LEN, ML_KEM_512_SK_LEN, ML_KEM_768_CT_LEN,
    ML_KEM_768_PK_LEN, ML_KEM_768_SK_LEN, ML_KEM_SS_LEN,
};
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

#[test]
fn legacy_ml_kem_768_encapsulate_decapsulate() {
    let (sk, pk) = MlKem768Secret::generate().unwrap();
    let (ss1, ct) = encapsulate(&pk).unwrap();
    let ss2 = sk.decapsulate(&ct).unwrap();
    assert_eq!(ss1, ss2);
    assert_eq!(sk.public_key().unwrap(), pk);

    let sk_wrapped = MlKem768Secret::from_bytes(*sk.as_bytes());
    assert_eq!(sk_wrapped.decapsulate(&ct).unwrap(), ss1);
}

#[test]
fn all_variants_roundtrip_and_public_key_extraction() {
    for (variant, exp_pk, exp_sk, exp_ct, exp_spec) in [
        #[cfg(feature = "pqc-ml-kem-512")]
        (
            MlKemVariant::MlKem512,
            ML_KEM_512_PK_LEN,
            ML_KEM_512_SK_LEN,
            ML_KEM_512_CT_LEN,
            AlgorithmSpec::ML_KEM_512,
        ),
        (
            MlKemVariant::MlKem768,
            ML_KEM_768_PK_LEN,
            ML_KEM_768_SK_LEN,
            ML_KEM_768_CT_LEN,
            AlgorithmSpec::ML_KEM_768,
        ),
        (
            MlKemVariant::MlKem1024,
            ML_KEM_1024_PK_LEN,
            ML_KEM_1024_SK_LEN,
            ML_KEM_1024_CT_LEN,
            AlgorithmSpec::ML_KEM_1024,
        ),
    ] {
        assert_eq!(variant.pk_len(), exp_pk);
        assert_eq!(variant.sk_len(), exp_sk);
        assert_eq!(variant.ct_len(), exp_ct);
        assert_eq!(variant.ss_len(), ML_KEM_SS_LEN);
        assert_eq!(variant.algorithm_spec(), exp_spec);

        let (sk, pk) = generate_keypair(variant).unwrap();
        assert_eq!(sk.variant(), variant);
        assert_eq!(pk.variant(), variant);
        assert_eq!(sk.as_bytes().len(), exp_sk);
        assert_eq!(pk.as_bytes().len(), exp_pk);
        assert_eq!(sk.public_key().unwrap(), pk);

        let (ss_enc, ct) = encapsulate_for(&pk).unwrap();
        assert_eq!(ct.variant(), variant);
        assert_eq!(ct.as_bytes().len(), exp_ct);
        let ss_dec = decapsulate_for(&sk, &ct).unwrap();
        assert_eq!(ss_enc, ss_dec);
        assert_eq!(ss_enc.to_bytes(), *ss_dec.as_bytes());
    }
}

#[test]
fn deterministic_keygen_and_encaps_are_reproducible() {
    let d = [0x11u8; 32];
    let z = [0x22u8; 32];
    let m = [0x33u8; 32];

    for variant in [
        #[cfg(feature = "pqc-ml-kem-512")]
        MlKemVariant::MlKem512,
        MlKemVariant::MlKem768,
        MlKemVariant::MlKem1024,
    ] {
        let (sk1, pk1) = keygen_from_seed(variant, &d, &z).unwrap();
        let (sk2, pk2) = keygen_from_seed(variant, &d, &z).unwrap();
        assert_eq!(pk1, pk2);
        assert!(bool::from(sk1.ct_eq(&sk2)));

        let (ss1, ct1) = encapsulate_deterministic(variant, &pk1, &m).unwrap();
        let (ss2, ct2) = encapsulate_deterministic_for(&pk2, &m).unwrap();
        assert_eq!(ct1, ct2);
        assert_eq!(ss1, ss2);
        assert_eq!(sk1.decapsulate(&ct1).unwrap(), ss1);
    }
}

#[test]
fn cross_variant_mismatch_fails_closed() {
    let (sk768, pk768) = keygen_from_seed(MlKemVariant::MlKem768, &[3u8; 32], &[4u8; 32]).unwrap();
    let (sk1024, pk1024) =
        keygen_from_seed(MlKemVariant::MlKem1024, &[5u8; 32], &[6u8; 32]).unwrap();

    let (_ss768, ct768) = encapsulate_for(&pk768).unwrap();
    let (_ss1024, ct1024) = encapsulate_for(&pk1024).unwrap();

    assert_eq!(decapsulate_for(&sk768, &ct1024), Err(CryptoError::Malformed));
    assert_eq!(decapsulate_for(&sk1024, &ct768), Err(CryptoError::Malformed));
    assert_eq!(
        encapsulate_deterministic(MlKemVariant::MlKem512, &pk768, &[9u8; 32]),
        Err(CryptoError::Malformed)
    );

    #[cfg(feature = "pqc-ml-kem-512")]
    {
        let (sk512, pk512) =
            keygen_from_seed(MlKemVariant::MlKem512, &[1u8; 32], &[2u8; 32]).unwrap();
        let (_ss512, ct512) = encapsulate_for(&pk512).unwrap();
        assert_eq!(decapsulate_for(&sk512, &ct768), Err(CryptoError::Malformed));
        assert_eq!(decapsulate_for(&sk512, &ct1024), Err(CryptoError::Malformed));
        assert_eq!(decapsulate_for(&sk768, &ct512), Err(CryptoError::Malformed));
        assert_eq!(decapsulate_for(&sk1024, &ct512), Err(CryptoError::Malformed));
    }
}

#[test]
fn invalid_modulus_and_corrupted_dk_hash_fail_closed() {
    for variant in [
        #[cfg(feature = "pqc-ml-kem-512")]
        MlKemVariant::MlKem512,
        MlKemVariant::MlKem768,
        MlKemVariant::MlKem1024,
    ] {
        let (sk, pk) = keygen_from_seed(variant, &[0x41u8; 32], &[0x42u8; 32]).unwrap();
        let pk_len = variant.pk_len();
        let sk_len = variant.sk_len();
        let ct_len = variant.ct_len();

        // Truncated / oversized slices
        assert_eq!(
            MlKemPublicKey::from_slice(variant, &pk.as_bytes()[..pk_len - 1]),
            Err(CryptoError::Truncated)
        );
        let mut pk_over = pk.as_bytes().to_vec();
        pk_over.push(0);
        assert_eq!(
            MlKemPublicKey::from_slice(variant, &pk_over),
            Err(CryptoError::Malformed)
        );

        assert_eq!(
            MlKemCiphertext::from_slice(variant, &vec![0u8; ct_len - 1]),
            Err(CryptoError::Truncated)
        );
        assert_eq!(
            MlKemCiphertext::from_slice(variant, &vec![0u8; ct_len + 1]),
            Err(CryptoError::Malformed)
        );

        assert_eq!(
            MlKemSecretKey::try_from_slice(variant, &sk.as_bytes()[..sk_len - 1]),
            Err(CryptoError::Truncated)
        );
        let mut sk_over = sk.as_bytes().to_vec();
        sk_over.push(0);
        assert_eq!(
            MlKemSecretKey::try_from_slice(variant, &sk_over),
            Err(CryptoError::Malformed)
        );

        // Non-canonical 12-bit coefficient >= q (all 0xFF)
        let bad_ek = vec![0xFFu8; pk_len];
        assert_eq!(
            MlKemPublicKey::from_slice(variant, &bad_ek),
            Err(CryptoError::Malformed)
        );

        // Corrupted H(ek) digest inside dk (last 64..32 bytes)
        let mut bad_dk = sk.as_bytes().to_vec();
        bad_dk[sk_len - 40] ^= 0x80;
        assert_eq!(
            MlKemSecretKey::try_from_slice(variant, &bad_dk),
            Err(CryptoError::Malformed)
        );
    }

    // Legacy from_bytes allows raw wrap, but public_key() and decapsulate() fail closed on bad H(ek)
    let (sk, _) = MlKem768Secret::from_seed(&[0x51u8; 32], &[0x52u8; 32]);
    let mut raw = *sk.as_bytes();
    raw[ML_KEM_768_SK_LEN - 40] ^= 0x01;
    let bad_sk = MlKem768Secret::from_bytes(raw);
    assert_eq!(bad_sk.public_key(), Err(CryptoError::CryptoFailure));
    assert_eq!(
        bad_sk.decapsulate(&[0u8; ML_KEM_768_CT_LEN]),
        Err(CryptoError::CryptoFailure)
    );
}

#[test]
fn redacted_debug_constant_time_eq_and_zeroize() {
    let (mut sk, pk) = keygen_from_seed(MlKemVariant::MlKem768, &[0x61u8; 32], &[0x62u8; 32]).unwrap();
    let (mut ss1, ct1) = encapsulate_deterministic(MlKemVariant::MlKem768, &pk, &[0x63u8; 32]).unwrap();
    let ss2 = sk.decapsulate(&ct1).unwrap();

    assert!(bool::from(ss1.ct_eq(&ss2)));
    assert_eq!(ss1, ss2);

    let (ss3, _) = encapsulate_deterministic(MlKemVariant::MlKem768, &pk, &[0x64u8; 32]).unwrap();
    assert!(!bool::from(ss1.ct_eq(&ss3)));
    assert_ne!(ss1, ss3);

    let sk_hex_prefix = hex::encode(&sk.as_bytes()[..16]);
    let ss_hex_prefix = hex::encode(&ss1.as_bytes()[..16]);
    let sk_dbg = format!("{sk:?}");
    let ss_dbg = format!("{ss1:?}");
    assert!(sk_dbg.contains("REDACTED"));
    assert!(ss_dbg.contains("REDACTED"));
    assert!(!sk_dbg.contains(&sk_hex_prefix));
    assert!(!ss_dbg.contains(&ss_hex_prefix));

    let sk512 = MlKem512Secret::from_bytes([0xAAu8; ML_KEM_512_SK_LEN]);
    let sk768 = MlKem768Secret::from_bytes([0xBBu8; ML_KEM_768_SK_LEN]);
    let sk1024 = MlKem1024Secret::from_bytes([0xCCu8; ML_KEM_1024_SK_LEN]);
    assert!(!format!("{sk512:?}").contains("aaaa"));
    assert!(!format!("{sk768:?}").contains("bbbb"));
    assert!(!format!("{sk1024:?}").contains("cccc"));

    sk.zeroize();
    ss1.zeroize();
    assert!(sk.as_bytes().iter().all(|&b| b == 0));
    assert_eq!(ss1.as_bytes(), &[0u8; ML_KEM_SS_LEN]);
}

#[cfg(not(feature = "pqc-ml-kem-512"))]
#[test]
fn ml_kem_512_fails_closed_when_feature_disabled() {
    assert_eq!(MlKemVariant::MlKem512.pk_len(), ML_KEM_512_PK_LEN);
    assert_eq!(MlKemVariant::MlKem512.sk_len(), ML_KEM_512_SK_LEN);
    assert_eq!(MlKemVariant::MlKem512.ct_len(), ML_KEM_512_CT_LEN);
    assert_eq!(MlKemVariant::MlKem512.algorithm_spec(), AlgorithmSpec::ML_KEM_512);
    assert_eq!(
        generate_keypair(MlKemVariant::MlKem512),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        keygen_from_seed(MlKemVariant::MlKem512, &[1u8; 32], &[2u8; 32]),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(MlKem512Secret::generate(), Err(CryptoError::Unsupported));
    assert_eq!(
        MlKem512Secret::try_from_slice(&[0u8; ML_KEM_512_SK_LEN]),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        MlKemSecretKey::try_from_slice(MlKemVariant::MlKem512, &[0u8; ML_KEM_512_SK_LEN]),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        MlKemPublicKey::from_slice(MlKemVariant::MlKem512, &[0u8; ML_KEM_512_PK_LEN]),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        MlKemCiphertext::from_slice(MlKemVariant::MlKem512, &[0u8; ML_KEM_512_CT_LEN]),
        Err(CryptoError::Unsupported)
    );
    let pk512 = MlKemPublicKey::MlKem512([0u8; ML_KEM_512_PK_LEN]);
    let ct512 = MlKemCiphertext::MlKem512([0u8; ML_KEM_512_CT_LEN]);
    let sk512 = MlKem512Secret::from_bytes([0u8; ML_KEM_512_SK_LEN]);
    assert_eq!(sk512.public_key(), Err(CryptoError::Unsupported));
    assert_eq!(
        sk512.decapsulate(&[0u8; ML_KEM_512_CT_LEN]),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(encapsulate_for(&pk512), Err(CryptoError::Unsupported));
    assert_eq!(
        encapsulate_deterministic_for(&pk512, &[3u8; 32]),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        decapsulate_for(&MlKemSecretKey::MlKem512(sk512), &ct512),
        Err(CryptoError::Unsupported)
    );
}
