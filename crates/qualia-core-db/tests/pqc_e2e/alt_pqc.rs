//! Opaque-box E2E tests for Feature-Gated Alternative-Assumption PQC (E2E-3):
//! - F7: `FN-DSA` (`pqc-fndsa` — Falcon-512 / Falcon-1024 compact signatures)
//! - F8: `HQC` (`pqc-hqc` — HQC-128 / HQC-192 / HQC-256 code-based backup KEM)
//! - F9: Crash-Safe Stateful HBS (`pqc-stateful-hbs` — monotonic pre-sign persistence,
//!   rollback detection, OTS leaf exhaustion)
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

#[allow(unused_imports)]
use super::{assert_redacted_debug, det_bytes, det_seed};
#[cfg(not(target_arch = "wasm32"))]
#[allow(unused_imports)]
use super::{ensure_external_vectors_available, load_acvp_pair};

// ============================================================================
// F7: Feature-Gated FN-DSA (Falcon-512 / Falcon-1024)
// ============================================================================
#[cfg(feature = "pqc-fndsa")]
pub mod fndsa_tests {
    use super::{assert_redacted_debug, det_bytes, det_seed};
    use qualia_core_db::crypto::network::errors::CryptoError;
    use qualia_core_db::crypto::network::fn_dsa::{
        algorithm_spec, FnDsaPublicKey, FnDsaSecretKey, FnDsaSignature, FnDsaVariant,
    };
    use qualia_core_db::crypto::network::types::{
        AlgorithmSpec, ML_DSA_65_SIG_LEN, ML_DSA_87_SIG_LEN,
    };
    use zeroize::Zeroize;

    // -- Tier 1: Happy Path (>= 5) -------------------------------------------

    #[test]
    fn tier1_fndsa_512_keygen_sign_verify() {
        let msg = det_bytes(7001, 192);

        let (sk_rand, pk_rand) = FnDsaSecretKey::generate(FnDsaVariant::FnDsa512).unwrap();
        assert_eq!(sk_rand.variant(), FnDsaVariant::FnDsa512);
        assert_eq!(pk_rand.variant(), FnDsaVariant::FnDsa512);
        assert_eq!(sk_rand.public_key().as_bytes(), pk_rand.as_bytes());
        let sig_rand = sk_rand.sign(&msg).unwrap();
        assert_eq!(sig_rand.variant(), FnDsaVariant::FnDsa512);
        assert!(pk_rand.verify(&msg, &sig_rand).is_ok());

        let (sk_det, pk_det) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa512, &det_seed(7002)).unwrap();
        let sig_det = sk_det.sign_deterministic(&msg).unwrap();
        assert!(pk_det.verify(&msg, &sig_det).is_ok());
    }

    #[test]
    fn tier1_fndsa_1024_keygen_sign_verify() {
        let msg = det_bytes(7003, 320);

        let (sk_rand, pk_rand) = FnDsaSecretKey::generate(FnDsaVariant::FnDsa1024).unwrap();
        assert_eq!(sk_rand.variant(), FnDsaVariant::FnDsa1024);
        assert_eq!(pk_rand.variant(), FnDsaVariant::FnDsa1024);
        assert_eq!(sk_rand.public_key().as_bytes(), pk_rand.as_bytes());
        let sig_rand = sk_rand.sign(&msg).unwrap();
        assert_eq!(sig_rand.variant(), FnDsaVariant::FnDsa1024);
        assert!(pk_rand.verify(&msg, &sig_rand).is_ok());

        let (sk_det, pk_det) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa1024, &det_seed(7004)).unwrap();
        let sig_det = sk_det.sign_deterministic(&msg).unwrap();
        assert!(pk_det.verify(&msg, &sig_det).is_ok());
    }

    #[test]
    fn tier1_fndsa_deterministic_repeat_consistency_and_compact_size_bounds() {
        let msg = det_bytes(7005, 512);

        let (sk_512, pk_512) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa512, &det_seed(7006)).unwrap();
        let sig_512_a = sk_512.sign_deterministic(&msg).unwrap();
        let sig_512_b = sk_512.sign_deterministic(&msg).unwrap();
        assert_eq!(sig_512_a.as_bytes(), sig_512_b.as_bytes());
        // Falcon-512 compact signature bound (compressed/padded <= 752 B, strictly < ML-DSA-65).
        assert!(!sig_512_a.as_bytes().is_empty());
        assert!(sig_512_a.as_bytes().len() <= 752);
        assert!(sig_512_a.as_bytes().len() < ML_DSA_65_SIG_LEN);
        for _ in 0..8 {
            assert!(pk_512.verify(&msg, &sig_512_a).is_ok());
        }

        let (sk_1024, pk_1024) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa1024, &det_seed(7007)).unwrap();
        let sig_1024_a = sk_1024.sign_deterministic(&msg).unwrap();
        let sig_1024_b = sk_1024.sign_deterministic(&msg).unwrap();
        assert_eq!(sig_1024_a.as_bytes(), sig_1024_b.as_bytes());
        // Falcon-1024 compact signature bound (compressed/padded <= 1462 B, strictly < ML-DSA-87).
        assert!(!sig_1024_a.as_bytes().is_empty());
        assert!(sig_1024_a.as_bytes().len() <= 1462);
        assert!(sig_1024_a.as_bytes().len() < ML_DSA_87_SIG_LEN);
        for _ in 0..8 {
            assert!(pk_1024.verify(&msg, &sig_1024_a).is_ok());
        }
    }

    #[test]
    fn tier1_fndsa_algorithm_spec_registration() {
        let (_, pk_512) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa512, &det_seed(7008)).unwrap();
        let (_, pk_1024) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa1024, &det_seed(7009)).unwrap();

        let spec_512 = algorithm_spec(FnDsaVariant::FnDsa512);
        let spec_1024 = algorithm_spec(FnDsaVariant::FnDsa1024);
        assert_eq!(spec_512, AlgorithmSpec::FN_DSA_512);
        assert_eq!(spec_1024, AlgorithmSpec::FN_DSA_1024);
        assert_ne!(spec_512.algorithm, spec_1024.algorithm);
        assert_ne!(spec_512.algorithm, AlgorithmSpec::ML_DSA_65.algorithm);
        assert_ne!(spec_1024.algorithm, AlgorithmSpec::ML_DSA_87.algorithm);
        assert!(spec_512.check(pk_512.as_bytes().len()).is_ok());
        assert!(spec_1024.check(pk_1024.as_bytes().len()).is_ok());
    }

    #[test]
    fn tier1_fndsa_zeroize_on_drop_and_redacted_debug() {
        assert!(core::mem::needs_drop::<FnDsaSecretKey>());

        let (mut sk_512, _) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa512, &det_seed(7010)).unwrap();
        let sk_snapshot = sk_512.as_bytes().to_vec();
        let dbg_str = format!("{sk_512:?}");
        assert_redacted_debug(&dbg_str, &sk_snapshot);

        sk_512.zeroize();
        assert!(sk_512.as_bytes().iter().all(|&b| b == 0));

        let (mut sk_1024, _) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa1024, &det_seed(7011)).unwrap();
        let sk1024_snapshot = sk_1024.as_bytes().to_vec();
        let dbg1024_str = format!("{sk_1024:?}");
        assert_redacted_debug(&dbg1024_str, &sk1024_snapshot);

        sk_1024.zeroize();
        assert!(sk_1024.as_bytes().iter().all(|&b| b == 0));
    }

    #[test]
    fn tier1_fndsa_wire_serialization_roundtrip() {
        for (idx, variant) in [
            (7012u64, FnDsaVariant::FnDsa512),
            (7013u64, FnDsaVariant::FnDsa1024),
        ] {
            let msg = det_bytes(idx + 100, 96);
            let (sk, pk) = FnDsaSecretKey::from_seed(variant, &det_seed(idx)).unwrap();
            let sig = sk.sign_deterministic(&msg).unwrap();

            let pk_rt = FnDsaPublicKey::from_bytes(variant, pk.as_bytes()).unwrap();
            let sig_rt = FnDsaSignature::from_bytes(variant, sig.as_bytes()).unwrap();
            assert_eq!(pk_rt.as_bytes(), pk.as_bytes());
            assert_eq!(sig_rt.as_bytes(), sig.as_bytes());
            assert!(pk_rt.verify(&msg, &sig_rt).is_ok());
        }
    }

    // -- Tier 2: Boundary & Negative Cases (>= 5) ----------------------------

    #[test]
    fn tier2_fndsa_tampered_and_noncanonical_signature_rejected() {
        let msg = det_bytes(7101, 128);
        for (idx, variant) in [
            (7102u64, FnDsaVariant::FnDsa512),
            (7103u64, FnDsaVariant::FnDsa1024),
        ] {
            let (sk, pk) = FnDsaSecretKey::from_seed(variant, &det_seed(idx)).unwrap();
            let sig = sk.sign_deterministic(&msg).unwrap();
            let raw = sig.as_bytes();

            for pos in [0, raw.len() / 2, raw.len() - 1] {
                let mut flipped = raw.to_vec();
                flipped[pos] ^= 0x01;
                if let Ok(bad_sig) = FnDsaSignature::from_bytes(variant, &flipped) {
                    assert!(pk.verify(&msg, &bad_sig).is_err());
                }
            }

            let zero_sig = vec![0u8; raw.len()];
            if let Ok(parsed) = FnDsaSignature::from_bytes(variant, &zero_sig) {
                assert!(pk.verify(&msg, &parsed).is_err());
            }

            let ff_sig = vec![0xFFu8; raw.len()];
            if let Ok(parsed) = FnDsaSignature::from_bytes(variant, &ff_sig) {
                assert!(pk.verify(&msg, &parsed).is_err());
            }
        }
    }

    #[test]
    fn tier2_fndsa_cross_variant_mismatch_rejected() {
        let msg = det_bytes(7104, 64);
        let (sk_512, pk_512) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa512, &det_seed(7105)).unwrap();
        let (sk_1024, pk_1024) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa1024, &det_seed(7106)).unwrap();

        let sig_512 = sk_512.sign_deterministic(&msg).unwrap();
        let sig_1024 = sk_1024.sign_deterministic(&msg).unwrap();

        assert!(pk_1024.verify(&msg, &sig_512).is_err());
        assert!(pk_512.verify(&msg, &sig_1024).is_err());

        assert!(FnDsaPublicKey::from_bytes(FnDsaVariant::FnDsa1024, pk_512.as_bytes()).is_err());
        assert!(FnDsaPublicKey::from_bytes(FnDsaVariant::FnDsa512, pk_1024.as_bytes()).is_err());
        assert!(FnDsaSignature::from_bytes(FnDsaVariant::FnDsa1024, sig_512.as_bytes()).is_err());
        assert!(FnDsaSignature::from_bytes(FnDsaVariant::FnDsa512, sig_1024.as_bytes()).is_err());
    }

    #[test]
    fn tier2_fndsa_wrong_public_key_and_modified_message_rejected() {
        let msg = det_bytes(7107, 160);
        for (idx, variant) in [
            (7108u64, FnDsaVariant::FnDsa512),
            (7109u64, FnDsaVariant::FnDsa1024),
        ] {
            let (sk_a, _pk_a) = FnDsaSecretKey::from_seed(variant, &det_seed(idx)).unwrap();
            let (_sk_b, pk_b) =
                FnDsaSecretKey::from_seed(variant, &det_seed(idx + 50)).unwrap();

            let sig = sk_a.sign_deterministic(&msg).unwrap();
            assert!(pk_b.verify(&msg, &sig).is_err());

            let pk_a = sk_a.public_key();
            let mut bad_msg = msg.clone();
            bad_msg[0] ^= 0x80;
            assert!(pk_a.verify(&bad_msg, &sig).is_err());
        }
    }

    #[test]
    fn tier2_fndsa_truncated_and_trailing_garbage_rejected() {
        let msg = det_bytes(7110, 80);
        for (idx, variant) in [
            (7111u64, FnDsaVariant::FnDsa512),
            (7112u64, FnDsaVariant::FnDsa1024),
        ] {
            let (sk, pk) = FnDsaSecretKey::from_seed(variant, &det_seed(idx)).unwrap();
            let sig = sk.sign_deterministic(&msg).unwrap();

            assert!(FnDsaPublicKey::from_bytes(variant, &[]).is_err());
            let pk_bytes = pk.as_bytes();
            assert!(FnDsaPublicKey::from_bytes(variant, &pk_bytes[..pk_bytes.len() - 1]).is_err());
            let mut pk_extra = pk_bytes.to_vec();
            pk_extra.push(0xAA);
            assert!(FnDsaPublicKey::from_bytes(variant, &pk_extra).is_err());

            assert!(FnDsaSignature::from_bytes(variant, &[]).is_err());
            let sig_bytes = sig.as_bytes();
            assert!(
                FnDsaSignature::from_bytes(variant, &sig_bytes[..sig_bytes.len() - 1]).is_err()
            );
            let mut sig_extra = sig_bytes.to_vec();
            sig_extra.push(0xAA);
            assert!(FnDsaSignature::from_bytes(variant, &sig_extra).is_err());
        }
    }

    #[test]
    fn tier2_fndsa_empty_and_large_message_boundaries() {
        let large_msg = det_bytes(7113, 64 * 1024);
        for (idx, variant) in [
            (7114u64, FnDsaVariant::FnDsa512),
            (7115u64, FnDsaVariant::FnDsa1024),
        ] {
            let (sk, pk) = FnDsaSecretKey::from_seed(variant, &det_seed(idx)).unwrap();

            let empty_sig = sk.sign_deterministic(b"").unwrap();
            assert!(pk.verify(b"", &empty_sig).is_ok());
            assert!(pk.verify(b"\x00", &empty_sig).is_err());

            let large_sig = sk.sign_deterministic(&large_msg).unwrap();
            assert!(pk.verify(&large_msg, &large_sig).is_ok());

            let mut altered_large = large_msg.clone();
            let last = altered_large.len() - 1;
            altered_large[last] ^= 0x01;
            assert!(pk.verify(&altered_large, &large_sig).is_err());
        }
    }

    #[test]
    fn tier2_fndsa_algorithm_spec_rejects_mismatched_lengths() {
        let (_, pk_512) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa512, &det_seed(7116)).unwrap();
        let (_, pk_1024) =
            FnDsaSecretKey::from_seed(FnDsaVariant::FnDsa1024, &det_seed(7117)).unwrap();

        assert_eq!(
            AlgorithmSpec::FN_DSA_512.check(pk_1024.as_bytes().len()),
            Err(CryptoError::Range)
        );
        assert_eq!(
            AlgorithmSpec::FN_DSA_1024.check(pk_512.as_bytes().len()),
            Err(CryptoError::Range)
        );
        assert_eq!(AlgorithmSpec::FN_DSA_512.check(0), Err(CryptoError::Range));
    }
}

// ============================================================================
// F8: Feature-Gated HQC Backup KEM (HQC-128 / HQC-192 / HQC-256)
// ============================================================================
#[cfg(feature = "pqc-hqc")]
pub mod hqc_tests {
    use super::{assert_redacted_debug, det_seed};
    use qualia_core_db::crypto::network::errors::CryptoError;
    use qualia_core_db::crypto::network::hqc_kem::{
        algorithm_spec, HqcCiphertext, HqcPublicKey, HqcSecretKey, HqcSharedSecret, HqcVariant,
    };
    use qualia_core_db::crypto::network::types::AlgorithmSpec;
    use zeroize::Zeroize;

    // -- Tier 1: Happy Path (>= 5) -------------------------------------------

    #[test]
    fn tier1_hqc_128_keygen_encaps_decaps_roundtrip() {
        let (sk, pk) = HqcSecretKey::generate(HqcVariant::Hqc128).unwrap();
        assert_eq!(sk.variant(), HqcVariant::Hqc128);
        assert_eq!(pk.variant(), HqcVariant::Hqc128);
        let (ct, ss_enc) = pk.encapsulate().unwrap();
        assert_eq!(ct.variant(), HqcVariant::Hqc128);
        let ss_dec = sk.decapsulate(&ct).unwrap();
        assert_eq!(ss_enc.as_bytes(), ss_dec.as_bytes());
        assert!(ss_enc.as_bytes().len() >= 32);
        assert!(ss_enc.as_bytes().iter().any(|&b| b != 0));
    }

    #[test]
    fn tier1_hqc_192_keygen_encaps_decaps_roundtrip() {
        let (sk, pk) = HqcSecretKey::generate(HqcVariant::Hqc192).unwrap();
        assert_eq!(sk.variant(), HqcVariant::Hqc192);
        assert_eq!(pk.variant(), HqcVariant::Hqc192);
        let (ct, ss_enc) = pk.encapsulate().unwrap();
        assert_eq!(ct.variant(), HqcVariant::Hqc192);
        let ss_dec = sk.decapsulate(&ct).unwrap();
        assert_eq!(ss_enc.as_bytes(), ss_dec.as_bytes());
        assert!(ss_enc.as_bytes().len() >= 32);
        assert!(ss_enc.as_bytes().iter().any(|&b| b != 0));
    }

    #[test]
    fn tier1_hqc_256_keygen_encaps_decaps_roundtrip() {
        let (sk, pk) = HqcSecretKey::generate(HqcVariant::Hqc256).unwrap();
        assert_eq!(sk.variant(), HqcVariant::Hqc256);
        assert_eq!(pk.variant(), HqcVariant::Hqc256);
        let (ct, ss_enc) = pk.encapsulate().unwrap();
        assert_eq!(ct.variant(), HqcVariant::Hqc256);
        let ss_dec = sk.decapsulate(&ct).unwrap();
        assert_eq!(ss_enc.as_bytes(), ss_dec.as_bytes());
        assert!(ss_enc.as_bytes().len() >= 32);
        assert!(ss_enc.as_bytes().iter().any(|&b| b != 0));
    }

    #[test]
    fn tier1_hqc_independent_keypairs_produce_distinct_ct_and_ss() {
        for (idx, variant) in [
            (8001u64, HqcVariant::Hqc128),
            (8002u64, HqcVariant::Hqc192),
            (8003u64, HqcVariant::Hqc256),
        ] {
            let (sk_a, pk_a) = HqcSecretKey::from_seed(variant, &det_seed(idx)).unwrap();
            let (sk_b, pk_b) = HqcSecretKey::from_seed(variant, &det_seed(idx + 100)).unwrap();
            assert_ne!(pk_a.as_bytes(), pk_b.as_bytes());

            let (ct_a1, ss_a1) = pk_a.encapsulate().unwrap();
            let (ct_a2, ss_a2) = pk_a.encapsulate().unwrap();
            let (ct_b, ss_b) = pk_b.encapsulate().unwrap();

            assert_ne!(ct_a1.as_bytes(), ct_a2.as_bytes());
            assert_ne!(ss_a1.as_bytes(), ss_a2.as_bytes());
            assert_ne!(ct_a1.as_bytes(), ct_b.as_bytes());
            assert_ne!(ss_a1.as_bytes(), ss_b.as_bytes());

            assert_eq!(sk_a.decapsulate(&ct_a1).unwrap().as_bytes(), ss_a1.as_bytes());
            assert_eq!(sk_a.decapsulate(&ct_a2).unwrap().as_bytes(), ss_a2.as_bytes());
            assert_eq!(sk_b.decapsulate(&ct_b).unwrap().as_bytes(), ss_b.as_bytes());
        }
    }

    #[test]
    fn tier1_hqc_algorithm_spec_and_secret_zeroize_redacted_debug() {
        assert!(core::mem::needs_drop::<HqcSecretKey>());
        assert!(core::mem::needs_drop::<HqcSharedSecret>());

        for (idx, variant, expected_spec) in [
            (8010u64, HqcVariant::Hqc128, AlgorithmSpec::HQC_128),
            (8011u64, HqcVariant::Hqc192, AlgorithmSpec::HQC_192),
            (8012u64, HqcVariant::Hqc256, AlgorithmSpec::HQC_256),
        ] {
            let (mut sk, pk) = HqcSecretKey::from_seed(variant, &det_seed(idx)).unwrap();
            let spec = algorithm_spec(variant);
            assert_eq!(spec, expected_spec);
            assert!(spec.check(pk.as_bytes().len()).is_ok());

            let (_ct, mut ss) = pk.encapsulate().unwrap();
            let sk_snap = sk.as_bytes().to_vec();
            let ss_snap = ss.as_bytes().to_vec();

            assert_redacted_debug(&format!("{sk:?}"), &sk_snap);
            assert_redacted_debug(&format!("{ss:?}"), &ss_snap);

            sk.zeroize();
            ss.zeroize();
            assert!(sk.as_bytes().iter().all(|&b| b == 0));
            assert!(ss.as_bytes().iter().all(|&b| b == 0));
        }

        assert_ne!(
            AlgorithmSpec::HQC_128.algorithm,
            AlgorithmSpec::HQC_192.algorithm
        );
        assert_ne!(
            AlgorithmSpec::HQC_192.algorithm,
            AlgorithmSpec::HQC_256.algorithm
        );
        assert_ne!(
            AlgorithmSpec::HQC_256.algorithm,
            AlgorithmSpec::ML_KEM_1024.algorithm
        );
    }

    #[test]
    fn tier1_hqc_wire_roundtrip_pk_sk_ct() {
        for (idx, variant) in [
            (8020u64, HqcVariant::Hqc128),
            (8021u64, HqcVariant::Hqc192),
            (8022u64, HqcVariant::Hqc256),
        ] {
            let (sk, pk) = HqcSecretKey::from_seed(variant, &det_seed(idx)).unwrap();
            let pk_rt = HqcPublicKey::from_bytes(variant, pk.as_bytes()).unwrap();
            let sk_rt = HqcSecretKey::from_bytes(variant, sk.as_bytes()).unwrap();

            let (ct, ss_enc) = pk_rt.encapsulate().unwrap();
            let ct_rt = HqcCiphertext::from_bytes(variant, ct.as_bytes()).unwrap();
            let ss_dec = sk_rt.decapsulate(&ct_rt).unwrap();
            assert_eq!(ss_enc.as_bytes(), ss_dec.as_bytes());
        }
    }

    // -- Tier 2: Boundary & Negative Cases (>= 5) ----------------------------

    #[test]
    fn tier2_hqc_bit_flipped_ciphertext_rejected_or_mismatch() {
        for (idx, variant) in [
            (8101u64, HqcVariant::Hqc128),
            (8102u64, HqcVariant::Hqc192),
            (8103u64, HqcVariant::Hqc256),
        ] {
            let (sk, pk) = HqcSecretKey::from_seed(variant, &det_seed(idx)).unwrap();
            let (ct, ss_enc) = pk.encapsulate().unwrap();
            let raw = ct.as_bytes();

            for pos in [0, raw.len() / 2, raw.len() - 1] {
                let mut tampered = raw.to_vec();
                tampered[pos] ^= 0x01;
                if let Ok(bad_ct) = HqcCiphertext::from_bytes(variant, &tampered) {
                    if let Ok(ss_bad) = sk.decapsulate(&bad_ct) {
                        assert_ne!(
                            ss_bad.as_bytes(),
                            ss_enc.as_bytes(),
                            "bit-flipped HQC ciphertext must not match original shared secret"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn tier2_hqc_cross_variant_mismatch_rejected() {
        let (sk_128, pk_128) = HqcSecretKey::from_seed(HqcVariant::Hqc128, &det_seed(8110)).unwrap();
        let (sk_192, pk_192) = HqcSecretKey::from_seed(HqcVariant::Hqc192, &det_seed(8111)).unwrap();
        let (sk_256, pk_256) = HqcSecretKey::from_seed(HqcVariant::Hqc256, &det_seed(8112)).unwrap();

        let (ct_128, _) = pk_128.encapsulate().unwrap();
        let (ct_192, _) = pk_192.encapsulate().unwrap();
        let (ct_256, _) = pk_256.encapsulate().unwrap();

        assert!(sk_192.decapsulate(&ct_128).is_err());
        assert!(sk_256.decapsulate(&ct_128).is_err());
        assert!(sk_128.decapsulate(&ct_192).is_err());
        assert!(sk_128.decapsulate(&ct_256).is_err());

        assert!(HqcPublicKey::from_bytes(HqcVariant::Hqc192, pk_128.as_bytes()).is_err());
        assert!(HqcPublicKey::from_bytes(HqcVariant::Hqc256, pk_192.as_bytes()).is_err());
        assert!(HqcCiphertext::from_bytes(HqcVariant::Hqc256, ct_128.as_bytes()).is_err());
        assert!(HqcCiphertext::from_bytes(HqcVariant::Hqc128, ct_256.as_bytes()).is_err());
    }

    #[test]
    fn tier2_hqc_truncated_and_oversized_pk_ct_rejected() {
        for (idx, variant) in [
            (8120u64, HqcVariant::Hqc128),
            (8121u64, HqcVariant::Hqc192),
            (8122u64, HqcVariant::Hqc256),
        ] {
            let (sk, pk) = HqcSecretKey::from_seed(variant, &det_seed(idx)).unwrap();
            let (ct, _) = pk.encapsulate().unwrap();

            let pk_bytes = pk.as_bytes();
            assert!(HqcPublicKey::from_bytes(variant, &[]).is_err());
            assert!(HqcPublicKey::from_bytes(variant, &pk_bytes[..pk_bytes.len() - 1]).is_err());
            let mut pk_extra = pk_bytes.to_vec();
            pk_extra.push(0xAA);
            assert!(HqcPublicKey::from_bytes(variant, &pk_extra).is_err());

            let ct_bytes = ct.as_bytes();
            assert!(HqcCiphertext::from_bytes(variant, &[]).is_err());
            assert!(HqcCiphertext::from_bytes(variant, &ct_bytes[..ct_bytes.len() - 1]).is_err());
            let mut ct_extra = ct_bytes.to_vec();
            ct_extra.push(0xBB);
            assert!(HqcCiphertext::from_bytes(variant, &ct_extra).is_err());

            let sk_bytes = sk.as_bytes();
            assert!(HqcSecretKey::from_bytes(variant, &[]).is_err());
            assert!(HqcSecretKey::from_bytes(variant, &sk_bytes[..sk_bytes.len() - 1]).is_err());
        }
    }

    #[test]
    fn tier2_hqc_wrong_secret_key_decapsulation_mismatch() {
        for (idx, variant) in [
            (8130u64, HqcVariant::Hqc128),
            (8131u64, HqcVariant::Hqc192),
            (8132u64, HqcVariant::Hqc256),
        ] {
            let (_sk_a, pk_a) = HqcSecretKey::from_seed(variant, &det_seed(idx)).unwrap();
            let (sk_b, _pk_b) = HqcSecretKey::from_seed(variant, &det_seed(idx + 50)).unwrap();

            let (ct, ss_enc) = pk_a.encapsulate().unwrap();
            if let Ok(ss_wrong) = sk_b.decapsulate(&ct) {
                assert_ne!(
                    ss_wrong.as_bytes(),
                    ss_enc.as_bytes(),
                    "wrong HQC secret key must not derive original shared secret"
                );
            }
        }
    }

    #[test]
    fn tier2_hqc_zeroed_pk_and_ct_rejected_fail_closed() {
        for (idx, variant) in [
            (8140u64, HqcVariant::Hqc128),
            (8141u64, HqcVariant::Hqc192),
            (8142u64, HqcVariant::Hqc256),
        ] {
            let (sk, pk) = HqcSecretKey::from_seed(variant, &det_seed(idx)).unwrap();
            let (ct, ss_enc) = pk.encapsulate().unwrap();

            let zero_pk = vec![0u8; pk.as_bytes().len()];
            assert!(
                HqcPublicKey::from_bytes(variant, &zero_pk)
                    .and_then(|bad_pk| bad_pk.encapsulate())
                    .is_err(),
                "all-zero HQC public key must be rejected fail-closed"
            );

            let zero_ct = vec![0u8; ct.as_bytes().len()];
            if let Ok(bad_ct) = HqcCiphertext::from_bytes(variant, &zero_ct) {
                if let Ok(ss_zero_ct) = sk.decapsulate(&bad_ct) {
                    assert_ne!(ss_zero_ct.as_bytes(), ss_enc.as_bytes());
                    assert!(ss_zero_ct.as_bytes().iter().any(|&b| b != 0));
                }
            }
        }
    }

    #[test]
    fn tier2_hqc_algorithm_spec_rejects_mismatched_lengths() {
        let (_, pk_128) = HqcSecretKey::from_seed(HqcVariant::Hqc128, &det_seed(8150)).unwrap();
        let (_, pk_256) = HqcSecretKey::from_seed(HqcVariant::Hqc256, &det_seed(8151)).unwrap();

        assert_eq!(
            AlgorithmSpec::HQC_128.check(pk_256.as_bytes().len()),
            Err(CryptoError::Range)
        );
        assert_eq!(
            AlgorithmSpec::HQC_256.check(pk_128.as_bytes().len()),
            Err(CryptoError::Range)
        );
        assert_eq!(AlgorithmSpec::HQC_192.check(0), Err(CryptoError::Range));
    }
}

// ============================================================================
// F9: Feature-Gated Crash-Safe Stateful HBS (Monotonic Leaf Persistence)
// ============================================================================
#[cfg(feature = "pqc-stateful-hbs")]
pub mod stateful_hbs_tests {
    use super::{assert_redacted_debug, det_bytes, det_seed};
    #[cfg(not(target_arch = "wasm32"))]
    use super::{ensure_external_vectors_available, load_acvp_pair};
    #[cfg(not(target_arch = "wasm32"))]
    use crate::hex_decode;
    use qualia_core_db::crypto::network::errors::CryptoError;
    #[cfg(not(target_arch = "wasm32"))]
    use qualia_core_db::crypto::network::stateful_hbs::FileMonotonicLeafStore;
    use qualia_core_db::crypto::network::stateful_hbs::{
        algorithm_spec, MonotonicLeafStore, StatefulHbsPublicKey, StatefulHbsSignature,
        StatefulHbsSigner, StatefulHbsVariant,
    };
    use qualia_core_db::crypto::network::types::AlgorithmSpec;
    use zeroize::Zeroize;

    /// WASM-compatible in-memory `MonotonicLeafStore` test implementation.
    #[derive(Clone, Debug)]
    struct TestMemLeafStore {
        next_index: u64,
        commits: u64,
    }

    impl TestMemLeafStore {
        fn new(initial: u64) -> Self {
            Self {
                next_index: initial,
                commits: 0,
            }
        }
    }

    impl MonotonicLeafStore for TestMemLeafStore {
        fn current_index(&self) -> Result<u64, CryptoError> {
            Ok(self.next_index)
        }

        fn reserve_next_index(
            &mut self,
            expected_min_index: u64,
            max_leaves: u64,
        ) -> Result<u64, CryptoError> {
            if self.next_index < expected_min_index {
                return Err(CryptoError::StaleGeneration);
            }
            if self.next_index >= max_leaves {
                return Err(CryptoError::BudgetExhausted);
            }
            let reserved = self.next_index;
            self.next_index = reserved + 1;
            self.commits += 1;
            Ok(reserved)
        }
    }

    /// Wrapper around an arbitrary `MonotonicLeafStore` that simulates a crash
    /// immediately AFTER durable pre-sign index persistence and BEFORE signature emission.
    #[cfg(not(target_arch = "wasm32"))]
    struct CrashAfterPersistStore<S: MonotonicLeafStore> {
        inner: S,
        crash_after_persist: bool,
    }

    #[cfg(not(target_arch = "wasm32"))]
    impl<S: MonotonicLeafStore> MonotonicLeafStore for CrashAfterPersistStore<S> {
        fn current_index(&self) -> Result<u64, CryptoError> {
            self.inner.current_index()
        }

        fn reserve_next_index(
            &mut self,
            expected_min_index: u64,
            max_leaves: u64,
        ) -> Result<u64, CryptoError> {
            let reserved = self
                .inner
                .reserve_next_index(expected_min_index, max_leaves)?;
            if self.crash_after_persist {
                panic!("simulated crash after pre-sign persist and before signature emission");
            }
            Ok(reserved)
        }
    }

    // -- Tier 1: Happy Path (>= 5) -------------------------------------------

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn tier1_hbs_file_store_keygen_sign_verify_sequence_0_1_2() {
        let dir = tempfile::TempDir::new().unwrap();
        let store = FileMonotonicLeafStore::open_or_init(dir.path()).unwrap();
        let (mut signer, pk) = StatefulHbsSigner::from_seed(
            StatefulHbsVariant::LmsSha256H5,
            &det_seed(9001),
            store,
        )
        .unwrap();

        assert_eq!(signer.next_leaf_index().unwrap(), 0);
        for expected_leaf in 0u64..3 {
            let msg = det_bytes(9010 + expected_leaf, 96);
            let sig = signer.sign(&msg).unwrap();
            assert_eq!(sig.leaf_index(), expected_leaf);
            assert_eq!(signer.next_leaf_index().unwrap(), expected_leaf + 1);
            assert!(pk.verify(&msg, &sig).is_ok());
        }

        let reopened = FileMonotonicLeafStore::open_or_init(dir.path()).unwrap();
        assert_eq!(reopened.current_index().unwrap(), 3);
    }

    #[test]
    fn tier1_hbs_multiple_signatures_verify_against_static_root_pk() {
        let store = TestMemLeafStore::new(0);
        let (mut signer, root_pk) = StatefulHbsSigner::from_seed(
            StatefulHbsVariant::LmsSha256H5,
            &det_seed(9002),
            store,
        )
        .unwrap();
        let root_pk_bytes = root_pk.as_bytes().to_vec();

        let mut sigs = Vec::new();
        for i in 0u64..6 {
            let msg = det_bytes(9020 + i, 64 + i as usize);
            let sig = signer.sign(&msg).unwrap();
            assert_eq!(sig.leaf_index(), i);
            sigs.push((msg, sig));
        }

        assert_eq!(signer.public_key().as_bytes(), root_pk_bytes.as_slice());
        for (i, (msg, sig)) in sigs.iter().enumerate() {
            assert_eq!(sig.leaf_index(), i as u64);
            assert!(root_pk.verify(msg, sig).is_ok());
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn tier1_hbs_reload_file_store_resumes_without_leaf_reuse() {
        let dir = tempfile::TempDir::new().unwrap();
        let seed = det_seed(9003);

        let store_a = FileMonotonicLeafStore::open_or_init(dir.path()).unwrap();
        let (mut signer_a, pk_a) =
            StatefulHbsSigner::from_seed(StatefulHbsVariant::LmsSha256H5, &seed, store_a).unwrap();

        let msg0 = det_bytes(9030, 64);
        let sig0 = signer_a.sign(&msg0).unwrap();
        let msg1 = det_bytes(9031, 64);
        let sig1 = signer_a.sign(&msg1).unwrap();
        assert_eq!(sig0.leaf_index(), 0);
        assert_eq!(sig1.leaf_index(), 1);
        drop(signer_a);

        let store_b = FileMonotonicLeafStore::open_or_init(dir.path()).unwrap();
        assert_eq!(store_b.current_index().unwrap(), 2);
        let (mut signer_b, pk_b) = StatefulHbsSigner::load_with_store(
            StatefulHbsVariant::LmsSha256H5,
            &seed,
            2,
            store_b,
        )
        .unwrap();
        assert_eq!(pk_b.as_bytes(), pk_a.as_bytes());
        assert_eq!(signer_b.next_leaf_index().unwrap(), 2);

        let msg2 = det_bytes(9032, 64);
        let sig2 = signer_b.sign(&msg2).unwrap();
        assert_eq!(sig2.leaf_index(), 2);
        assert!(pk_a.verify(&msg0, &sig0).is_ok());
        assert!(pk_a.verify(&msg1, &sig1).is_ok());
        assert!(pk_a.verify(&msg2, &sig2).is_ok());
    }

    #[test]
    fn tier1_hbs_in_memory_wasm_compatible_leaf_store_lifecycle() {
        let seed = det_seed(9004);
        let store = TestMemLeafStore::new(0);
        let (mut signer, pk) =
            StatefulHbsSigner::from_seed(StatefulHbsVariant::LmsSha256H5, &seed, store).unwrap();

        let msg0 = det_bytes(9040, 48);
        let sig0 = signer.sign(&msg0).unwrap();
        let msg1 = det_bytes(9041, 48);
        let sig1 = signer.sign(&msg1).unwrap();
        let msg2 = det_bytes(9042, 48);
        let sig2 = signer.sign(&msg2).unwrap();
        assert_eq!(
            (sig0.leaf_index(), sig1.leaf_index(), sig2.leaf_index()),
            (0, 1, 2)
        );

        let persisted_store = signer.into_store();
        assert_eq!(persisted_store.commits, 3);
        assert_eq!(persisted_store.current_index().unwrap(), 3);

        let (mut resumed, pk_resumed) = StatefulHbsSigner::load_with_store(
            StatefulHbsVariant::LmsSha256H5,
            &seed,
            3,
            persisted_store,
        )
        .unwrap();
        assert_eq!(pk_resumed.as_bytes(), pk.as_bytes());

        let msg3 = det_bytes(9043, 48);
        let sig3 = resumed.sign(&msg3).unwrap();
        assert_eq!(sig3.leaf_index(), 3);
        assert!(pk.verify(&msg0, &sig0).is_ok());
        assert!(pk.verify(&msg1, &sig1).is_ok());
        assert!(pk.verify(&msg2, &sig2).is_ok());
        assert!(pk.verify(&msg3, &sig3).is_ok());
    }

    #[test]
    fn tier1_hbs_algorithm_spec_zeroize_and_redacted_debug() {
        assert!(core::mem::needs_drop::<StatefulHbsSigner<TestMemLeafStore>>());

        let seed = det_seed(9005);
        let store = TestMemLeafStore::new(0);
        let (mut signer, pk) =
            StatefulHbsSigner::from_seed(StatefulHbsVariant::LmsSha256H5, &seed, store).unwrap();

        let spec = algorithm_spec(StatefulHbsVariant::LmsSha256H5);
        assert_eq!(spec, AlgorithmSpec::STATEFUL_HBS);
        assert!(spec.check(pk.as_bytes().len()).is_ok());

        let dbg_str = format!("{signer:?}");
        assert_redacted_debug(&dbg_str, &seed);
        signer.zeroize();
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn tier1_hbs_acvp_lms_sigver_spot_check_if_mode_supported() {
        if !ensure_external_vectors_available() {
            return;
        }
        let (prompt, expected) = load_acvp_pair("LMS-sigVer-1.0");
        let p_groups = prompt["testGroups"].as_array().unwrap();
        let e_groups = expected["testGroups"].as_array().unwrap();

        let mut checked_any = 0usize;
        for p_grp in p_groups {
            let tg_id = p_grp["tgId"].as_i64().unwrap();
            let e_grp = e_groups
                .iter()
                .find(|g| g["tgId"].as_i64() == Some(tg_id))
                .unwrap();

            let pk_bytes = hex_decode(p_grp["publicKey"].as_str().unwrap());
            let parsed_pk = match StatefulHbsPublicKey::from_bytes(&pk_bytes) {
                Ok(pk) => pk,
                Err(CryptoError::Unsupported) => continue,
                Err(other) => {
                    panic!("Unexpected error parsing ACVP LMS publicKey (tgId={tg_id}): {other:?}")
                }
            };

            let p_tests = p_grp["tests"].as_array().unwrap();
            let e_tests = e_grp["tests"].as_array().unwrap();
            for p_tc in p_tests {
                let tc_id = p_tc["tcId"].as_i64().unwrap();
                let e_tc = e_tests
                    .iter()
                    .find(|t| t["tcId"].as_i64() == Some(tc_id))
                    .unwrap();
                let should_pass = e_tc["testPassed"].as_bool().unwrap();
                let msg = hex_decode(p_tc["message"].as_str().unwrap());
                let sig_bytes = hex_decode(p_tc["signature"].as_str().unwrap());

                let ver_ok = StatefulHbsSignature::from_bytes(&sig_bytes)
                    .and_then(|sig| parsed_pk.verify(&msg, &sig))
                    .is_ok();
                assert_eq!(
                    ver_ok, should_pass,
                    "ACVP LMS-sigVer-1.0 mismatch at tgId={tg_id}, tcId={tc_id}"
                );
                checked_any += 1;
            }
        }
        // If LMS_SHA256_M24_* mode matched, ensure we exercised real assertions.
        if checked_any > 0 {
            assert!(checked_any >= 4);
        }
    }

    #[test]
    fn tier1_hbs_public_key_and_signature_wire_roundtrip() {
        let store = TestMemLeafStore::new(0);
        let (mut signer, pk) = StatefulHbsSigner::from_seed(
            StatefulHbsVariant::LmsSha256H5,
            &det_seed(9006),
            store,
        )
        .unwrap();
        let msg = det_bytes(9060, 128);
        let sig = signer.sign(&msg).unwrap();

        let pk_rt = StatefulHbsPublicKey::from_bytes(pk.as_bytes()).unwrap();
        let sig_rt = StatefulHbsSignature::from_bytes(sig.as_bytes()).unwrap();
        assert_eq!(pk_rt.as_bytes(), pk.as_bytes());
        assert_eq!(sig_rt.as_bytes(), sig.as_bytes());
        assert_eq!(sig_rt.leaf_index(), 0);
        assert!(pk_rt.verify(&msg, &sig_rt).is_ok());
    }

    // -- Tier 2: Boundary & Negative Cases (>= 5) ----------------------------

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn tier2_hbs_atomic_presign_persistence_crash_never_reuses_aborted_leaf() {
        let dir = tempfile::TempDir::new().unwrap();
        let seed = det_seed(9101);

        let initial_store = FileMonotonicLeafStore::open_or_init(dir.path()).unwrap();
        let (mut signer, pk) =
            StatefulHbsSigner::from_seed(StatefulHbsVariant::LmsSha256H5, &seed, initial_store)
                .unwrap();
        let sig0 = signer.sign(b"leaf-0-ok").unwrap();
        assert_eq!(sig0.leaf_index(), 0);
        drop(signer);

        // Reload with a crash injector that panics AFTER durable pre-sign persist
        // of leaf 1 -> next_index = 2, and BEFORE signature emission.
        let inner = FileMonotonicLeafStore::open_or_init(dir.path()).unwrap();
        assert_eq!(inner.current_index().unwrap(), 1);
        let crash_store = CrashAfterPersistStore {
            inner,
            crash_after_persist: true,
        };
        let (mut crashing_signer, _) = StatefulHbsSigner::load_with_store(
            StatefulHbsVariant::LmsSha256H5,
            &seed,
            1,
            crash_store,
        )
        .unwrap();

        let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = crashing_signer.sign(b"aborted-mid-sign");
        }));
        assert!(crashed.is_err());
        drop(crashing_signer);

        // Restart from disk: index MUST already be 2; leaf 1 must NEVER be reused.
        let recovered_store = FileMonotonicLeafStore::open_or_init(dir.path()).unwrap();
        assert_eq!(recovered_store.current_index().unwrap(), 2);
        let (mut recovered_signer, _) = StatefulHbsSigner::load_with_store(
            StatefulHbsVariant::LmsSha256H5,
            &seed,
            2,
            recovered_store,
        )
        .unwrap();
        let sig_after = recovered_signer.sign(b"post-crash-msg").unwrap();
        assert_eq!(sig_after.leaf_index(), 2);
        assert!(pk.verify(b"leaf-0-ok", &sig0).is_ok());
        assert!(pk.verify(b"post-crash-msg", &sig_after).is_ok());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn tier2_hbs_rollback_detection_rejects_stale_store_snapshot() {
        let dir_live = tempfile::TempDir::new().unwrap();
        let dir_stale = tempfile::TempDir::new().unwrap();
        let seed = det_seed(9102);

        // Advance stale snapshot to index 1.
        {
            let stale = FileMonotonicLeafStore::open_or_init(dir_stale.path()).unwrap();
            let (mut s, _) =
                StatefulHbsSigner::from_seed(StatefulHbsVariant::LmsSha256H5, &seed, stale)
                    .unwrap();
            assert_eq!(s.sign(b"msg-0").unwrap().leaf_index(), 0);
        }

        // Advance live state to index 3.
        {
            let live = FileMonotonicLeafStore::open_or_init(dir_live.path()).unwrap();
            let (mut s, _) =
                StatefulHbsSigner::from_seed(StatefulHbsVariant::LmsSha256H5, &seed, live).unwrap();
            for i in 0..3 {
                assert_eq!(s.sign(format!("live-{i}").as_bytes()).unwrap().leaf_index(), i);
            }
        }

        // Loading stale snapshot (stored=1) when caller expects >= 3 MUST fail closed.
        let stale_reopen = FileMonotonicLeafStore::open_or_init(dir_stale.path()).unwrap();
        assert_eq!(stale_reopen.current_index().unwrap(), 1);
        assert!(StatefulHbsSigner::load_with_store(
            StatefulHbsVariant::LmsSha256H5,
            &seed,
            3,
            stale_reopen,
        )
        .is_err());

        // Also verify in-memory rollback during sign() if a store was mutated backward.
        let mut rollback_store = TestMemLeafStore::new(3);
        let (mut signer, _) = StatefulHbsSigner::load_with_store(
            StatefulHbsVariant::LmsSha256H5,
            &seed,
            3,
            rollback_store.clone(),
        )
        .unwrap();
        assert_eq!(signer.sign(b"ok-at-3").unwrap().leaf_index(), 3);
        // Construct a rolled-back store at index 1 against expected_min_index=4:
        rollback_store.next_index = 1;
        assert!(StatefulHbsSigner::load_with_store(
            StatefulHbsVariant::LmsSha256H5,
            &seed,
            4,
            rollback_store,
        )
        .is_err());
    }

    #[test]
    fn tier2_hbs_ots_leaf_exhaustion_fails_closed() {
        let variant = StatefulHbsVariant::LmsSha256H5;
        let max_leaves = variant.max_leaves();
        assert!(max_leaves > 1);

        // Start one step before exhaustion if supported, or exhaust from 0 for H5 (32 leaves).
        let store = TestMemLeafStore::new(0);
        let (mut signer, pk) =
            StatefulHbsSigner::from_seed(variant, &det_seed(9103), store).unwrap();

        for leaf in 0..max_leaves {
            let msg = det_bytes(9200 + leaf, 32);
            let sig = signer.sign(&msg).unwrap();
            assert_eq!(sig.leaf_index(), leaf);
            if leaf == 0 || leaf == max_leaves - 1 {
                assert!(pk.verify(&msg, &sig).is_ok());
            }
        }

        assert_eq!(signer.remaining_leaves().unwrap(), 0);
        assert_eq!(signer.next_leaf_index().unwrap(), max_leaves);

        // Attempting (max_leaves)th signature MUST fail closed and leave key unusable.
        assert!(signer.sign(b"exhausted-1").is_err());
        assert!(signer.sign(b"exhausted-2").is_err());
        assert_eq!(signer.next_leaf_index().unwrap(), max_leaves);
    }

    #[test]
    fn tier2_hbs_tampered_sig_tampered_leaf_index_and_modified_message_rejected() {
        let store = TestMemLeafStore::new(0);
        let (mut signer, pk) = StatefulHbsSigner::from_seed(
            StatefulHbsVariant::LmsSha256H5,
            &det_seed(9104),
            store,
        )
        .unwrap();
        let msg = det_bytes(9140, 128);
        let sig = signer.sign(&msg).unwrap();
        let raw = sig.as_bytes();

        // 1. Tamper signature body / auth path.
        let mut bad_body = raw.to_vec();
        let mid = bad_body.len() / 2;
        bad_body[mid] ^= 0x01;
        if let Ok(parsed) = StatefulHbsSignature::from_bytes(&bad_body) {
            assert!(pk.verify(&msg, &parsed).is_err());
        }

        // 2. Tamper leaf index prefix inside signature (bytes 0..4 big-endian in LMS/XMSS).
        let mut bad_leaf_idx = raw.to_vec();
        bad_leaf_idx[3] ^= 0x01;
        if let Ok(parsed) = StatefulHbsSignature::from_bytes(&bad_leaf_idx) {
            assert!(pk.verify(&msg, &parsed).is_err());
        }

        // 3. Modify message by 1 bit.
        let mut bad_msg = msg.clone();
        bad_msg[0] ^= 0x01;
        assert!(pk.verify(&bad_msg, &sig).is_err());
    }

    #[test]
    fn tier2_hbs_truncated_corrupted_sig_and_wrong_root_pk_rejected() {
        let (mut signer_a, pk_a) = StatefulHbsSigner::from_seed(
            StatefulHbsVariant::LmsSha256H5,
            &det_seed(9105),
            TestMemLeafStore::new(0),
        )
        .unwrap();
        let (_signer_b, pk_b) = StatefulHbsSigner::from_seed(
            StatefulHbsVariant::LmsSha256H5,
            &det_seed(9106),
            TestMemLeafStore::new(0),
        )
        .unwrap();

        let msg = det_bytes(9150, 96);
        let sig = signer_a.sign(&msg).unwrap();
        let raw = sig.as_bytes();

        // Wrong root public key fails verification.
        assert!(pk_b.verify(&msg, &sig).is_err());

        // Empty, truncated, and trailing-garbage signatures fail closed.
        assert!(StatefulHbsSignature::from_bytes(&[]).is_err());
        assert!(StatefulHbsSignature::from_bytes(&raw[..raw.len() - 1]).is_err());
        let mut extra = raw.to_vec();
        extra.push(0xAA);
        assert!(StatefulHbsSignature::from_bytes(&extra).is_err());

        let zero_sig = vec![0u8; raw.len()];
        if let Ok(parsed_zero) = StatefulHbsSignature::from_bytes(&zero_sig) {
            assert!(pk_a.verify(&msg, &parsed_zero).is_err());
        }
    }

    #[test]
    fn tier2_hbs_truncated_and_corrupted_root_pk_rejected() {
        let (_, pk) = StatefulHbsSigner::from_seed(
            StatefulHbsVariant::LmsSha256H5,
            &det_seed(9107),
            TestMemLeafStore::new(0),
        )
        .unwrap();
        let pk_bytes = pk.as_bytes();

        assert!(StatefulHbsPublicKey::from_bytes(&[]).is_err());
        assert!(StatefulHbsPublicKey::from_bytes(&pk_bytes[..pk_bytes.len() - 1]).is_err());

        let mut pk_extra = pk_bytes.to_vec();
        pk_extra.push(0xCC);
        assert!(StatefulHbsPublicKey::from_bytes(&pk_extra).is_err());

        let zero_pk = vec![0u8; pk_bytes.len()];
        assert!(StatefulHbsPublicKey::from_bytes(&zero_pk).is_err());
    }
}
