use super::super::*;
use crate::crypto::network::slh_dsa::{ArchivalRootProfile, ArchivalSealHeader};

#[test]
fn keygen_and_sign_verify_roundtrips_for_mldsa44_and_slh_dsa() {
    let mut kg = KeyGenerator::new();
    kg.initialize().unwrap();
    let mut se = SignatureEngine::new();
    se.initialize().unwrap();

    for alg in [
        KeyAlgorithm::MlDsa44,
        KeyAlgorithm::SlhDsaSha2_128f,
        KeyAlgorithm::SlhDsaShake128f,
    ] {
        let sk = kg
            .generate_key(
                format!("{alg:?}_sk"),
                KeyType::Private,
                alg,
                SecurityLevel::High,
            )
            .unwrap();
        let pk = kg.derive_public_key(&sk, format!("{alg:?}_pk")).unwrap();
        let sig = se.sign_data(&sk, b"cryptographic-library-m1-payload").unwrap();

        assert!(se
            .verify_signature(&pk, &sig, b"cryptographic-library-m1-payload")
            .unwrap());
        assert!(!se
            .verify_signature(&pk, &sig, b"tampered-payload")
            .unwrap());
    }
}

#[test]
fn ml_kem_variants_generate_derive_pk_and_reject_signing() {
    let mut kg = KeyGenerator::new();
    kg.initialize().unwrap();
    let mut se = SignatureEngine::new();
    se.initialize().unwrap();

    for alg in [
        KeyAlgorithm::MlKem512,
        KeyAlgorithm::MlKem768,
        KeyAlgorithm::MlKem1024,
    ] {
        assert!(alg.is_key_agreement());
        let dk = kg
            .generate_key(
                format!("{alg:?}_dk"),
                KeyType::Private,
                alg,
                SecurityLevel::High,
            )
            .unwrap();
        let ek = kg.derive_public_key(&dk, format!("{alg:?}_ek")).unwrap();
        assert!(!ek.key_data.is_empty());

        let sign_err = se.sign_data(&dk, b"cannot-sign");
        assert!(matches!(
            sign_err,
            Err(CryptographicError::UnsupportedAlgorithm(_))
        ));

        let fake_sig = Signature {
            signature_id: "fake".to_string(),
            key_id: dk.key_id.clone(),
            algorithm: alg,
            data: b"cannot-verify".to_vec(),
            signature: vec![0u8; 64],
            timestamp: 0,
        };
        assert!(matches!(
            se.verify_signature(&ek, &fake_sig, b"cannot-verify"),
            Err(CryptographicError::UnsupportedAlgorithm(_))
        ));
    }
}

#[test]
fn zeroized_key_container_redacts_debug_and_preserves_view() {
    let mut kg = KeyGenerator::new();
    kg.initialize().unwrap();
    let sk = kg
        .generate_key(
            "mldsa44_custody".to_string(),
            KeyType::Private,
            KeyAlgorithm::MlDsa44,
            SecurityLevel::High,
        )
        .unwrap();
    let first_16_hex: String = sk.key_data[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();

    let container = ZeroizedKeyContainer::new(sk);
    let dbg = format!("{container:?}");
    assert!(dbg.contains("[REDACTED]"));
    assert!(!dbg.contains(&first_16_hex));
    assert_eq!(container.key_algorithm(), KeyAlgorithm::MlDsa44);
    assert_eq!(container.to_key().key_data, container.as_bytes());
}

#[test]
fn archival_root_sign_verify_and_wrong_profile_tamper_rejection() {
    let mut kg = KeyGenerator::new();
    kg.initialize().unwrap();
    let mut se = SignatureEngine::new();
    se.initialize().unwrap();

    // Use -f-free or -s archival profile? Wait: QAR_FAST_VERIFICATION_128S is Sha2_128s,
    // or custom SlhDsaShake128f / Sha2_128s for fast debug execution.
    let profile = ArchivalRootProfile::QAR_FAST_VERIFICATION_128S;
    let sk = kg
        .generate_key(
            "archival_128s_sk".to_string(),
            KeyType::Private,
            KeyAlgorithm::SlhDsaSha2_128s,
            SecurityLevel::High,
        )
        .unwrap();
    let pk = kg
        .derive_public_key(&sk, "archival_128s_pk".to_string())
        .unwrap();

    let header = ArchivalSealHeader::new(profile, 42, [0xA5u8; 32]);
    let sig = se.sign_archival_root(&sk, &header).unwrap();
    assert!(se.verify_archival_root(&pk, &header, &sig).unwrap());

    // Tampered root digest or epoch must fail verification
    let tampered_digest = ArchivalSealHeader::new(profile, 42, [0x5Au8; 32]);
    assert!(!se
        .verify_archival_root(&pk, &tampered_digest, &sig)
        .unwrap());

    let tampered_epoch = ArchivalSealHeader::new(profile, 43, [0xA5u8; 32]);
    assert!(!se
        .verify_archival_root(&pk, &tampered_epoch, &sig)
        .unwrap());

    // Wrong profile / algorithm mismatch must fail closed with InvalidKey
    let wrong_profile_header =
        ArchivalSealHeader::new(ArchivalRootProfile::QAR_COLD_STORAGE_256S, 42, [0xA5u8; 32]);
    assert!(matches!(
        se.sign_archival_root(&sk, &wrong_profile_header),
        Err(CryptographicError::InvalidKey(_))
    ));
    assert!(matches!(
        se.verify_archival_root(&pk, &wrong_profile_header, &sig),
        Err(CryptographicError::InvalidKey(_))
    ));
}
