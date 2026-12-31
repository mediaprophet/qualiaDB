//! Unit tests for `mldsa87`, legacy `mldsa` (ML-DSA-65), zeroized/malformed key rejection,
//! and `cryptographic_library::KeyGenerator` (`MLDSA87`) compatibility.

use zeroize::Zeroize;

use qualia_crypto::network::errors::CryptoError;
use qualia_crypto::network::mldsa::{generate_keypair, mldsa87, sign};
use qualia_crypto::network::types::{
    ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN, ML_DSA_65_SK_LEN, ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN,
    ML_DSA_87_SK_LEN,
};
use crate::specialized_libs::cryptographic_library::{
    KeyAlgorithm, KeyGenerator, KeyType, SecurityLevel, SignatureEngine,
};

#[test]
fn mldsa87_generate_derive_sign_deterministic_and_verify_roundtrip() {
    let (mut sk, pk) = mldsa87::generate_keypair().expect("mldsa87::generate_keypair");
    assert_eq!(mldsa87::public_from_secret(&sk).unwrap(), pk);

    let msg = b"mldsa87-compat-message";
    let ctx = b"qap.v1";

    let mut sig_hedged = [0u8; ML_DSA_87_SIG_LEN];
    mldsa87::sign(&sk, msg, ctx, &mut sig_hedged).expect("mldsa87::sign");
    mldsa87::verify(&pk, msg, ctx, &sig_hedged).expect("mldsa87::verify hedged");

    let mut sig_det_a = [0u8; ML_DSA_87_SIG_LEN];
    let mut sig_det_b = [0u8; ML_DSA_87_SIG_LEN];
    mldsa87::sign_deterministic(&sk, msg, ctx, &mut sig_det_a).expect("det a");
    mldsa87::sign_deterministic(&sk, msg, ctx, &mut sig_det_b).expect("det b");
    assert_eq!(sig_det_a, sig_det_b);
    mldsa87::verify(&pk, msg, ctx, &sig_det_a).expect("mldsa87::verify det");

    assert_eq!(
        mldsa87::verify(&pk, b"tampered", ctx, &sig_det_a),
        Err(CryptoError::Unauthorized)
    );
    assert_eq!(
        mldsa87::verify(&pk, msg, b"wrong-ctx", &sig_det_a),
        Err(CryptoError::Unauthorized)
    );

    let mut bad_pk = pk;
    bad_pk[0] ^= 0xff;
    let mut bad_sig = sig_det_a;
    bad_sig[0] ^= 0xff;
    assert!(mldsa87::verify(&bad_pk, msg, ctx, &bad_sig).is_err());

    sk.zeroize();
}

#[test]
fn mldsa87_and_legacy_mldsa65_reject_zeroized_and_out_of_bounds_secret_keys() {
    let zero_sk87 = [0u8; ML_DSA_87_SK_LEN];
    let mut sig87 = [0u8; ML_DSA_87_SIG_LEN];
    assert_eq!(
        mldsa87::public_from_secret(&zero_sk87),
        Err(CryptoError::Malformed)
    );
    assert_eq!(
        mldsa87::sign(&zero_sk87, b"m", b"c", &mut sig87),
        Err(CryptoError::Malformed)
    );
    assert_eq!(
        mldsa87::sign_deterministic(&zero_sk87, b"m", b"c", &mut sig87),
        Err(CryptoError::Malformed)
    );

    let (mut sk87, _pk87) = mldsa87::keygen_from_seed(&[0x77; 32]);
    // Corrupt packed eta=2 polynomial byte in s1 with 3-bit value > 4
    sk87[128] = 0xff;
    assert_eq!(
        mldsa87::public_from_secret(&sk87),
        Err(CryptoError::Malformed)
    );
    assert_eq!(
        mldsa87::sign(&sk87, b"m", b"c", &mut sig87),
        Err(CryptoError::Malformed)
    );
    assert_eq!(
        mldsa87::sign_deterministic(&sk87, b"m", b"c", &mut sig87),
        Err(CryptoError::Malformed)
    );
    sk87.zeroize();

    let zero_sk65 = [0u8; ML_DSA_65_SK_LEN];
    let mut sig65 = [0u8; ML_DSA_65_SIG_LEN];
    assert_eq!(
        sign(&zero_sk65, b"m", b"c", &mut sig65),
        Err(CryptoError::Malformed)
    );

    let (mut sk65, pk65) = generate_keypair().expect("legacy mldsa65::generate_keypair");
    assert_eq!(pk65.len(), ML_DSA_65_PK_LEN);
    // Corrupt packed eta=4 nibble in s1 (> 8)
    sk65[128] = 0x99;
    assert_eq!(
        sign(&sk65, b"m", b"c", &mut sig65),
        Err(CryptoError::Malformed)
    );
    sk65.zeroize();
}

#[test]
fn key_generator_mldsa87_compatibility() {
    let mut kg = KeyGenerator::new();
    kg.initialize().expect("KeyGenerator::initialize");

    let priv_key = kg
        .generate_key(
            "mldsa87_test_sk".to_string(),
            KeyType::Private,
            KeyAlgorithm::MLDSA87,
            SecurityLevel::TopSecret,
        )
        .expect("KeyGenerator::generate_key(MLDSA87)");
    assert_eq!(priv_key.key_data.len(), ML_DSA_87_SK_LEN);

    let pub_key = kg
        .derive_public_key(&priv_key, "mldsa87_test_pk".to_string())
        .expect("derive_public_key(MLDSA87)");
    assert_eq!(pub_key.key_data.len(), ML_DSA_87_PK_LEN);

    let mut sig_engine = SignatureEngine::new();
    sig_engine.initialize().expect("SignatureEngine::initialize");
    let sig = sig_engine
        .sign_data(&priv_key, b"cryptolib-mldsa87-compat")
        .expect("sign_data(MLDSA87)");
    assert!(sig_engine
        .verify_signature(&pub_key, &sig, b"cryptolib-mldsa87-compat")
        .expect("verify_signature(MLDSA87)"));
}
