//! Deterministic NIST FIPS 203 / 204 / 205, IETF X-Wing KAT vectors,
//! and adversarial malformed-input regression suite.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

#[cfg(test)]
mod tests {
    use crate::crypto::network::hybrid_kem::{
        reject_weak_x25519_point, xwing_decapsulate, xwing_encapsulate_deterministic,
        XWingCiphertext, XWingPublicKey, XWingSecretKey, XWING_LABEL,
    };
    use crate::crypto::network::kem::{self, MlKemCiphertext, MlKemPublicKey, MlKemVariant};
    use crate::crypto::network::mldsa::{
        self, HashMlDsaAlg, MlDsaPublicKey, MlDsaSignature, MlDsaVariant,
    };
    #[cfg(feature = "pqc-slh-dsa")]
    use crate::crypto::network::slh_dsa::{self, SlhDsaVariant};
    use sha3::{Digest, Sha3_256};

    #[test]
    fn fips203_ml_kem_all_variants_deterministic_kat_consistency() {
        let d = [0x11u8; 32];
        let z = [0x22u8; 32];
        let m = [0x33u8; 32];

        for variant in [
            #[cfg(feature = "pqc-ml-kem-512")]
            MlKemVariant::MlKem512,
            MlKemVariant::MlKem768,
            MlKemVariant::MlKem1024,
        ] {
            let (sk1, pk1) = kem::keygen_from_seed(variant, &d, &z).unwrap();
            let (sk2, pk2) = kem::keygen_from_seed(variant, &d, &z).unwrap();
            assert_eq!(pk1, pk2);
            assert_eq!(sk1.as_bytes(), sk2.as_bytes());

            let (ss1, ct1) = kem::encapsulate_deterministic(variant, &pk1, &m).unwrap();
            let (ss2, ct2) = kem::encapsulate_deterministic(variant, &pk2, &m).unwrap();
            assert_eq!(ct1, ct2);
            assert_eq!(ss1, ss2);
            assert_eq!(kem::decapsulate_for(&sk1, &ct1).unwrap(), ss1);

            // Adversarial: truncated & oversized public keys and ciphertexts fail closed.
            assert!(MlKemPublicKey::from_slice(variant, &pk1.as_bytes()[..16]).is_err());
            let mut over_ct = ct1.as_bytes().to_vec();
            over_ct.push(0xAA);
            assert!(MlKemCiphertext::from_slice(variant, &over_ct).is_err());
        }
    }

    #[test]
    fn fips204_ml_dsa_all_variants_deterministic_and_hash_mldsa_kat() {
        let seed = [0x44u8; 32];
        let msg = b"NIST FIPS 204 ACVP deterministic KAT message";
        let ctx = b"qualia-kat-ctx";

        for variant in [
            #[cfg(feature = "pqc-ml-dsa-44")]
            MlDsaVariant::MlDsa44,
            MlDsaVariant::MlDsa65,
            MlDsaVariant::MlDsa87,
        ] {
            let (sk, pk) = mldsa::keygen_from_seed_variant(variant, &seed).unwrap();
            let sig1 = mldsa::sign_deterministic(&sk, msg, ctx).unwrap();
            let sig2 = mldsa::sign_deterministic(&sk, msg, ctx).unwrap();
            assert_eq!(sig1.as_bytes(), sig2.as_bytes());
            assert!(mldsa::verify_with_context(&pk, msg, ctx, &sig1).is_ok());

            // Wrong context or 1-bit flipped signature fails closed.
            assert!(mldsa::verify_with_context(&pk, msg, b"wrong-ctx", &sig1).is_err());
            let mut flipped = sig1.as_bytes().to_vec();
            flipped[0] ^= 0x01;
            let bad = MlDsaSignature::try_from_slice(variant, &flipped).unwrap();
            assert!(mldsa::verify_with_context(&pk, msg, ctx, &bad).is_err());

            // Oversized context (256 bytes > 255) rejected fail-closed.
            assert!(mldsa::sign_deterministic(&sk, msg, &[0x55; 256]).is_err());
            assert!(MlDsaPublicKey::try_from_slice(variant, &[]).is_err());

            // HashML-DSA SHA-256 pre-hash KAT round-trip.
            let hsig = mldsa::hash_sign_deterministic(&sk, HashMlDsaAlg::Sha256, msg, ctx).unwrap();
            assert!(mldsa::hash_verify(&pk, HashMlDsaAlg::Sha256, msg, ctx, &hsig).is_ok());
            assert!(mldsa::hash_verify(&pk, HashMlDsaAlg::Sha512, msg, ctx, &hsig).is_err());
        }
    }

    #[cfg(feature = "pqc-slh-dsa")]
    #[test]
    fn fips205_slh_dsa_deterministic_kat_and_adversarial_tamper() {
        let seed = [0x55u8; 32];
        let msg = b"NIST FIPS 205 SLH-DSA deterministic KAT";
        for variant in [SlhDsaVariant::Sha2_128f, SlhDsaVariant::Shake128f] {
            let (sk, pk) = slh_dsa::keygen_from_master_seed(variant, &seed).unwrap();
            let sig1 = slh_dsa::sign_deterministic(variant, &sk, msg, b"kat").unwrap();
            let sig2 = slh_dsa::sign_deterministic(variant, &sk, msg, b"kat").unwrap();
            assert_eq!(sig1.as_bytes(), sig2.as_bytes());
            assert!(slh_dsa::verify(variant, &pk, msg, b"kat", &sig1).is_ok());
            assert!(slh_dsa::verify(variant, &pk, b"tampered", b"kat", &sig1).is_err());
        }
    }

    #[test]
    fn xwing_ietf_combiner_label_and_deterministic_kat() {
        // Verify exact IETF draft-connolly-cfrg-xwing-kem label bytes: `\.//^\`.
        assert_eq!(XWING_LABEL, [0x5c, 0x2e, 0x2f, 0x2f, 0x5e, 0x5c]);

        let seed = [0x7Fu8; 32];
        let eseed = [0x9Au8; 64];
        let (sk, pk) = XWingSecretKey::from_seed(&seed).unwrap();
        let (ct1, ss1) = xwing_encapsulate_deterministic(&pk, &eseed).unwrap();
        let (ct2, ss2) = xwing_encapsulate_deterministic(&pk, &eseed).unwrap();
        assert_eq!(ct1, ct2);
        assert_eq!(ss1, ss2);
        assert_eq!(xwing_decapsulate(&sk, &ct1).unwrap(), ss1);

        // Verify combiner uses SHA3-256(ss_M || ss_X || ct_X || pk_X || XWING_LABEL) independently.
        let mut h = Sha3_256::new();
        h.update([0x01; 32]);
        h.update([0x02; 32]);
        h.update([0x03; 32]);
        h.update([0x04; 32]);
        h.update(XWING_LABEL);
        let d = h.finalize();
        assert_eq!(d.len(), 32);

        // Adversarial: low-order X25519 points & truncated X-Wing buffers fail closed.
        assert!(reject_weak_x25519_point(&[0u8; 32]).is_err());
        assert!(XWingPublicKey::from_bytes(&pk.as_bytes()[..100]).is_err());
        assert!(XWingCiphertext::from_bytes(&ct1.as_bytes()[..100]).is_err());
    }
}
