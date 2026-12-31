//! Unit tests for FIPS 204 ML-DSA-44/65/87, HashML-DSA, and preserved legacy adapters.

use fips204::ml_dsa_65;
use fips204::traits::SerDes;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

use super::hash_mldsa::shake256_64;
use super::*;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::network::types::{
    AlgorithmSpec, ML_DSA_44_PK_LEN, ML_DSA_44_SIG_LEN, ML_DSA_44_SK_LEN, ML_DSA_65_PK_LEN,
    ML_DSA_65_SIG_LEN, ML_DSA_65_SK_LEN, ML_DSA_87_PK_LEN, ML_DSA_87_SIG_LEN, ML_DSA_87_SK_LEN,
};

#[test]
fn legacy_mldsa65_network_context_is_length_delimited() {
    let (sk, pk) = generate_keypair().unwrap();
    let mut sig = [0u8; ML_DSA_65_SIG_LEN];
    sign(&sk, b"record", b"qlink", &mut sig).unwrap();
    assert!(verify(&pk, b"record", b"qlink", &sig).is_ok());
    assert_eq!(
        verify(&pk, b"record", b"qsession", &sig),
        Err(CryptoError::Unauthorized)
    );
}

#[test]
fn legacy_mldsa87_keygen_sign_verify_and_tamper_rejection() {
    let (sk, pk) = mldsa87::keygen_from_seed(&[0x42; 32]);
    assert_eq!(mldsa87::public_from_secret(&sk).unwrap(), pk);
    let mut sig = [0u8; ML_DSA_87_SIG_LEN];
    mldsa87::sign_deterministic(&sk, b"qecp-cnsa2-payload", b"qap-v1", &mut sig).unwrap();
    assert!(mldsa87::verify(&pk, b"qecp-cnsa2-payload", b"qap-v1", &sig).is_ok());
    assert_eq!(
        mldsa87::verify(&pk, b"qecp-cnsa2-payload", b"wrong-ctx", &sig),
        Err(CryptoError::Unauthorized)
    );
    sig[17] ^= 0x01;
    assert_eq!(
        mldsa87::verify(&pk, b"qecp-cnsa2-payload", b"qap-v1", &sig),
        Err(CryptoError::Unauthorized)
    );
}

#[test]
fn variant_sizes_and_algorithm_specs_match() {
    assert_eq!(MlDsaVariant::MlDsa44.pk_len(), ML_DSA_44_PK_LEN);
    assert_eq!(MlDsaVariant::MlDsa44.sk_len(), ML_DSA_44_SK_LEN);
    assert_eq!(MlDsaVariant::MlDsa44.sig_len(), ML_DSA_44_SIG_LEN);
    assert_eq!(MlDsaVariant::MlDsa44.algorithm_spec(), AlgorithmSpec::ML_DSA_44);

    assert_eq!(MlDsaVariant::MlDsa65.pk_len(), ML_DSA_65_PK_LEN);
    assert_eq!(MlDsaVariant::MlDsa65.sk_len(), ML_DSA_65_SK_LEN);
    assert_eq!(MlDsaVariant::MlDsa65.sig_len(), ML_DSA_65_SIG_LEN);
    assert_eq!(MlDsaVariant::MlDsa65.algorithm_spec(), AlgorithmSpec::ML_DSA_65);

    assert_eq!(MlDsaVariant::MlDsa87.pk_len(), ML_DSA_87_PK_LEN);
    assert_eq!(MlDsaVariant::MlDsa87.sk_len(), ML_DSA_87_SK_LEN);
    assert_eq!(MlDsaVariant::MlDsa87.sig_len(), ML_DSA_87_SIG_LEN);
    assert_eq!(MlDsaVariant::MlDsa87.algorithm_spec(), AlgorithmSpec::ML_DSA_87);
}

#[test]
fn pure_roundtrip_all_variants_hedged_deterministic_and_seeded() {
    let msg = b"fips204-unified-pure-payload";
    let ctx = b"qualia:mldsa:v1";
    let xi = [0x37u8; 32];
    let rnd = [0x99u8; 32];

    for variant in [
        #[cfg(feature = "pqc-ml-dsa-44")]
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (sk_os, pk_os) = keygen(variant).expect("os keygen");
        assert_eq!(sk_os.public_key(), pk_os);
        let sig_hedged = sign_with_context(&sk_os, msg, ctx).expect("hedged sign");
        verify_with_context(&pk_os, msg, ctx, &sig_hedged).expect("hedged verify");

        let (sk1, pk1) = keygen_from_seed_variant(variant, &xi).expect("seed keygen");
        let (sk2, pk2) = keygen_from_seed_variant(variant, &xi).expect("seed keygen");
        assert!(bool::from(sk1.ct_eq(&sk2)));
        assert_eq!(sk1, sk2);
        assert_eq!(pk1, pk2);
        assert_eq!(sk1.public_key(), pk1);

        let sig_det1 = sign_deterministic(&sk1, msg, ctx).expect("det sign 1");
        let sig_det2 = sign_deterministic(&sk1, msg, ctx).expect("det sign 2");
        assert_eq!(sig_det1, sig_det2);
        verify_with_context(&pk1, msg, ctx, &sig_det1).expect("det verify");

        let sig_seed1 = sign_with_seed(&sk1, msg, ctx, &rnd).expect("seed sign 1");
        let sig_seed2 = sign_with_seed(&sk1, msg, ctx, &rnd).expect("seed sign 2");
        assert_eq!(sig_seed1, sig_seed2);
        assert_ne!(sig_seed1, sig_det1);
        verify_with_context(&pk1, msg, ctx, &sig_seed1).expect("seed verify");

        // Serialization roundtrip
        let sk_rt = MlDsaSecretKey::try_from_slice(variant, sk1.as_bytes()).unwrap();
        let pk_rt = MlDsaPublicKey::try_from_slice(variant, pk1.as_bytes()).unwrap();
        let sig_rt = MlDsaSignature::try_from_slice(variant, sig_det1.as_bytes()).unwrap();
        assert_eq!(sk_rt, sk1);
        assert_eq!(pk_rt, pk1);
        assert_eq!(sig_rt, sig_det1);

        // Wrong message or context fails closed
        assert_eq!(
            verify_with_context(&pk1, b"tampered", ctx, &sig_det1),
            Err(CryptoError::Unauthorized)
        );
        assert_eq!(
            verify_with_context(&pk1, msg, b"wrong-ctx", &sig_det1),
            Err(CryptoError::Unauthorized)
        );
    }
}

#[test]
fn shake256_64_matches_nist_fips202_vectors() {
    assert_eq!(
        shake256_64(b""),
        [
            0x46, 0xb9, 0xdd, 0x2b, 0x0b, 0xa8, 0x8d, 0x13, 0x23, 0x3b, 0x3f, 0xeb, 0x74, 0x3e,
            0xeb, 0x24, 0x3f, 0xcd, 0x52, 0xea, 0x62, 0xb8, 0x1b, 0x82, 0xb5, 0x0c, 0x27, 0x64,
            0x6e, 0xd5, 0x76, 0x2f, 0xd7, 0x5d, 0xc4, 0xdd, 0xd8, 0xc0, 0xf2, 0x00, 0xcb, 0x05,
            0x01, 0x9d, 0x67, 0xb5, 0x92, 0xf6, 0xfc, 0x82, 0x1c, 0x49, 0x47, 0x9a, 0xb4, 0x86,
            0x40, 0x29, 0x2e, 0xac, 0xb3, 0xb7, 0xc4, 0xbe,
        ]
    );
    assert_eq!(
        shake256_64(b"abc"),
        [
            0x48, 0x33, 0x66, 0x60, 0x13, 0x60, 0xa8, 0x77, 0x1c, 0x68, 0x63, 0x08, 0x0c, 0xc4,
            0x11, 0x4d, 0x8d, 0xb4, 0x45, 0x30, 0xf8, 0xf1, 0xe1, 0xee, 0x4f, 0x94, 0xea, 0x37,
            0xe7, 0x8b, 0x57, 0x39, 0xd5, 0xa1, 0x5b, 0xef, 0x18, 0x6a, 0x53, 0x86, 0xc7, 0x57,
            0x44, 0xc0, 0x52, 0x7e, 0x1f, 0xaa, 0x9f, 0x87, 0x26, 0xe4, 0x62, 0xa1, 0x2a, 0x4f,
            0xeb, 0x06, 0xbd, 0x88, 0x01, 0xe7, 0x51, 0xe4,
        ]
    );
    let mut multi = [0u8; 200];
    for (i, b) in multi.iter_mut().enumerate() {
        *b = i as u8;
    }
    assert_eq!(
        shake256_64(&multi),
        [
            0x4e, 0xe1, 0xca, 0x03, 0x27, 0x2b, 0x05, 0xd3, 0xbf, 0xb1, 0xe1, 0xc7, 0x9a, 0x96,
            0x7f, 0x82, 0x3b, 0x9f, 0xc5, 0xe4, 0xbb, 0x39, 0x87, 0xb1, 0xba, 0x9e, 0x9c, 0xb5,
            0xaf, 0xb0, 0x7a, 0x5e, 0xe3, 0xa0, 0x7f, 0xbd, 0x45, 0x7a, 0x94, 0x36, 0x49, 0x64,
            0xa8, 0x41, 0xe7, 0xf4, 0x66, 0xe5, 0xa0, 0x22, 0xe2, 0x1a, 0xb7, 0xf6, 0x73, 0xc1,
            0x8b, 0xa9, 0x8c, 0xdb, 0x1d, 0x5a, 0xec, 0xfa,
        ]
    );
}

#[test]
fn hash_mldsa_all_variants_and_cross_alg_mismatch_rejected() {
    let msg = b"hash-mldsa-prehash-message";
    let ctx = b"hash-ctx";
    let algs = [
        HashMlDsaAlg::Sha256,
        HashMlDsaAlg::Sha512,
        HashMlDsaAlg::Shake128,
        HashMlDsaAlg::Shake256,
    ];

    for variant in [
        #[cfg(feature = "pqc-ml-dsa-44")]
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (sk, pk) = keygen_from_seed_variant(variant, &[0x5Au8; 32]).unwrap();
        for &alg in &algs {
            let sig_det = hash_sign_deterministic(&sk, alg, msg, ctx).expect("hash det sign");
            hash_verify(&pk, alg, msg, ctx, &sig_det).expect("hash det verify");

            let sig_hedged = hash_sign(&sk, alg, msg, ctx).expect("hash hedged sign");
            hash_verify(&pk, alg, msg, ctx, &sig_hedged).expect("hash hedged verify");

            let sig_seed = hash_sign_with_seed(&sk, alg, msg, ctx, &[0x77u8; 32]).expect("seed");
            hash_verify(&pk, alg, msg, ctx, &sig_seed).expect("seed verify");

            for &other in &algs {
                if other != alg {
                    assert_eq!(
                        hash_verify(&pk, other, msg, ctx, &sig_det),
                        Err(CryptoError::Unauthorized)
                    );
                }
            }
            assert_eq!(
                verify_with_context(&pk, msg, ctx, &sig_det),
                Err(CryptoError::Unauthorized)
            );
        }
    }
}

#[test]
fn hash_mldsa_sha256_matches_fips204_internal_m_prime_format() {
    let (sk, pk) = keygen_from_seed_variant(MlDsaVariant::MlDsa65, &[0x21u8; 32]).unwrap();
    let msg = b"m-prime-equivalence-check";
    let ctx = b"oid-bind";
    let rnd = [0x12u8; 32];

    let sig_ph = hash_sign_with_seed(&sk, HashMlDsaAlg::Sha256, msg, ctx, &rnd).unwrap();

    let mut m_prime = Vec::with_capacity(2 + ctx.len() + 11 + 32);
    m_prime.push(0x01);
    m_prime.push(ctx.len() as u8);
    m_prime.extend_from_slice(ctx);
    m_prime.extend_from_slice(HashMlDsaAlg::Sha256.oid());
    let mut hasher = Sha256::new();
    hasher.update(msg);
    let digest = hasher.finalize();
    m_prime.extend_from_slice(&digest);

    let sk_arr: [u8; ML_DSA_65_SK_LEN] = sk.as_bytes().try_into().unwrap();
    let parsed_sk = ml_dsa_65::PrivateKey::try_from_bytes(sk_arr).unwrap();
    #[allow(deprecated)]
    let sig_internal = ml_dsa_65::_internal_sign(&parsed_sk, &m_prime, &[], rnd).unwrap();
    assert_eq!(sig_ph.as_bytes(), &sig_internal);

    let pk_arr: [u8; ML_DSA_65_PK_LEN] = pk.as_bytes().try_into().unwrap();
    let parsed_pk = ml_dsa_65::PublicKey::try_from_bytes(pk_arr).unwrap();
    #[allow(deprecated)]
    let ok = ml_dsa_65::_internal_verify(&parsed_pk, &m_prime, &sig_internal, &[]);
    assert!(ok);
}

#[test]
fn context_255_succeeds_and_256_fails_closed() {
    let ok_ctx = [0xABu8; 255];
    let bad_ctx = [0xABu8; 256];
    let msg = b"ctx-boundary";

    for variant in [
        #[cfg(feature = "pqc-ml-dsa-44")]
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let (sk, pk) = keygen_from_seed_variant(variant, &[0x88u8; 32]).unwrap();

        let sig = sign_deterministic(&sk, msg, &ok_ctx).unwrap();
        verify_with_context(&pk, msg, &ok_ctx, &sig).unwrap();
        assert_eq!(sign_with_context(&sk, msg, &bad_ctx), Err(CryptoError::Malformed));
        assert_eq!(sign_deterministic(&sk, msg, &bad_ctx), Err(CryptoError::Malformed));
        assert_eq!(sign_with_seed(&sk, msg, &bad_ctx, &[0u8; 32]), Err(CryptoError::Malformed));
        assert_eq!(verify_with_context(&pk, msg, &bad_ctx, &sig), Err(CryptoError::Malformed));

        for alg in [
            HashMlDsaAlg::Sha256,
            HashMlDsaAlg::Sha512,
            HashMlDsaAlg::Shake128,
            HashMlDsaAlg::Shake256,
        ] {
            let hsig = hash_sign_deterministic(&sk, alg, msg, &ok_ctx).unwrap();
            hash_verify(&pk, alg, msg, &ok_ctx, &hsig).unwrap();
            assert_eq!(hash_sign(&sk, alg, msg, &bad_ctx), Err(CryptoError::Malformed));
            assert_eq!(
                hash_sign_deterministic(&sk, alg, msg, &bad_ctx),
                Err(CryptoError::Malformed)
            );
            assert_eq!(
                hash_sign_with_seed(&sk, alg, msg, &bad_ctx, &[0u8; 32]),
                Err(CryptoError::Malformed)
            );
            assert_eq!(
                hash_verify(&pk, alg, msg, &bad_ctx, &hsig),
                Err(CryptoError::Malformed)
            );
        }
    }
}

#[test]
fn secret_key_zeroize_redacted_debug_and_constant_time_eq() {
    assert!(core::mem::needs_drop::<MlDsaSecretKey>());
    let (mut sk_a, _) = keygen_from_seed_variant(MlDsaVariant::MlDsa65, &[0x11u8; 32]).unwrap();
    let (sk_b, _) = keygen_from_seed_variant(MlDsaVariant::MlDsa65, &[0x11u8; 32]).unwrap();
    let (sk_c, _) = keygen_from_seed_variant(MlDsaVariant::MlDsa65, &[0x22u8; 32]).unwrap();

    assert!(bool::from(sk_a.ct_eq(&sk_b)));
    assert!(!bool::from(sk_a.ct_eq(&sk_c)));

    let dbg = format!("{:?}", sk_a);
    assert!(dbg.contains("[REDACTED]"));
    let first_16_hex: String = sk_a.as_bytes()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert!(!dbg.contains(&first_16_hex));

    sk_a.zeroize();
    assert!(sk_a.as_bytes().iter().all(|&b| b == 0));
}

#[test]
fn malformed_lengths_and_cross_variant_rejected() {
    let (_sk65, pk65) = keygen_from_seed_variant(MlDsaVariant::MlDsa65, &[0x02u8; 32]).unwrap();
    let (sk87, pk87) = keygen_from_seed_variant(MlDsaVariant::MlDsa87, &[0x03u8; 32]).unwrap();
    let sig87 = sign_deterministic(&sk87, b"x", b"c").unwrap();
    assert_eq!(
        verify_with_context(&pk65, b"x", b"c", &sig87),
        Err(CryptoError::Malformed)
    );
    assert_eq!(
        hash_verify(&pk65, HashMlDsaAlg::Sha256, b"x", b"c", &sig87),
        Err(CryptoError::Malformed)
    );
    assert!(MlDsaSecretKey::try_from_slice(MlDsaVariant::MlDsa65, &[]).is_err());
    assert!(MlDsaPublicKey::try_from_slice(MlDsaVariant::MlDsa87, &pk87.as_bytes()[..10]).is_err());
    assert!(MlDsaSignature::try_from_slice(MlDsaVariant::MlDsa87, &sig87.as_bytes()[..10]).is_err());

    #[cfg(feature = "pqc-ml-dsa-44")]
    {
        let (sk44, pk44) = keygen_from_seed_variant(MlDsaVariant::MlDsa44, &[0x01u8; 32]).unwrap();
        let sig44 = sign_deterministic(&sk44, b"x", b"c").unwrap();
        assert_eq!(
            verify_with_context(&pk65, b"x", b"c", &sig44),
            Err(CryptoError::Malformed)
        );
        assert_eq!(
            hash_verify(&pk65, HashMlDsaAlg::Sha256, b"x", b"c", &sig44),
            Err(CryptoError::Malformed)
        );
        assert!(MlDsaSecretKey::try_from_slice(MlDsaVariant::MlDsa44, &[]).is_err());
        assert!(MlDsaPublicKey::try_from_slice(MlDsaVariant::MlDsa44, &pk44.as_bytes()[..10]).is_err());
        assert!(MlDsaSignature::try_from_slice(MlDsaVariant::MlDsa44, &sig44.as_bytes()[..10]).is_err());
    }
}

fn set_eta2_nibble(sk: &mut [u8], byte_offset: usize, nibble_idx: u32, val: u8) {
    let mut word = u32::from(sk[byte_offset])
        | (u32::from(sk[byte_offset + 1]) << 8)
        | (u32::from(sk[byte_offset + 2]) << 16);
    let shift = nibble_idx * 3;
    word &= !(0x07 << shift);
    word |= u32::from(val & 0x07) << shift;
    sk[byte_offset] = (word & 0xff) as u8;
    sk[byte_offset + 1] = ((word >> 8) & 0xff) as u8;
    sk[byte_offset + 2] = ((word >> 16) & 0xff) as u8;
}

#[test]
fn s1_s2_out_of_range_nibbles_rejected_and_exact_boundaries_accepted() {
    // ML-DSA-44 (eta=2: s1=[128..512], s2=[512..896]) and ML-DSA-87 (eta=2: s1=[128..800], s2=[800..1568])
    for (variant, s2_start, s2_end) in [
        #[cfg(feature = "pqc-ml-dsa-44")]
        (MlDsaVariant::MlDsa44, 512usize, 896usize),
        (MlDsaVariant::MlDsa87, 800usize, 1568usize),
    ] {
        let (sk, _) = keygen_from_seed_variant(variant, &[0x44u8; 32]).unwrap();
        let base = sk.as_bytes().to_vec();

        // Adversarial sk[128] = 0xFF (contains 3-bit value 7 > 4) must fail closed
        let mut ff_sk = base.clone();
        ff_sk[128] = 0xff;
        assert_eq!(
            MlDsaSecretKey::try_from_slice(variant, &ff_sk),
            Err(CryptoError::Malformed)
        );

        // Every out-of-range 3-bit value (5, 6, 7) across s1 start, s1 end, s2 start, s2 end
        for off in [128, s2_start - 3, s2_start, s2_end - 3] {
            for nib_idx in [0u32, 7u32] {
                for bad_val in [5u8, 6u8, 7u8] {
                    let mut bad = base.clone();
                    set_eta2_nibble(&mut bad, off, nib_idx, bad_val);
                    assert_eq!(
                        MlDsaSecretKey::try_from_slice(variant, &bad),
                        Err(CryptoError::Malformed),
                        "{variant:?} off={off} nib_idx={nib_idx} bad_val={bad_val}"
                    );
                }
                // Exact boundary valid 3-bit values: 0 (+2) and 4 (-2)
                for ok_val in [0u8, 4u8] {
                    let mut ok_bytes = base.clone();
                    set_eta2_nibble(&mut ok_bytes, off, nib_idx, ok_val);
                    assert!(
                        MlDsaSecretKey::try_from_slice(variant, &ok_bytes).is_ok(),
                        "{variant:?} off={off} nib_idx={nib_idx} ok_val={ok_val}"
                    );
                }
            }
        }
    }

    // ML-DSA-65 (eta=4: s1=[128..768], s2=[768..1536])
    let (sk65, _) = keygen_from_seed_variant(MlDsaVariant::MlDsa65, &[0x65u8; 32]).unwrap();
    let base65 = sk65.as_bytes().to_vec();
    for off in [128usize, 767, 768, 1535] {
        for bad_nib in 9u8..=15u8 {
            // Low nibble > 8 (including Wycheproof tc=56/57 pattern lo=9)
            let mut bad_lo = base65.clone();
            bad_lo[off] = (0x8 << 4) | bad_nib;
            assert_eq!(
                MlDsaSecretKey::try_from_slice(MlDsaVariant::MlDsa65, &bad_lo),
                Err(CryptoError::Malformed)
            );
            // High nibble > 8
            let mut bad_hi = base65.clone();
            bad_hi[off] = (bad_nib << 4) | 0x08;
            assert_eq!(
                MlDsaSecretKey::try_from_slice(MlDsaVariant::MlDsa65, &bad_hi),
                Err(CryptoError::Malformed)
            );
        }
        // Exact boundary valid 4-bit nibbles: 0 (+4) and 8 (-4)
        for ok_byte in [0x00u8, 0x88u8, 0x08u8, 0x80u8] {
            let mut ok_bytes = base65.clone();
            ok_bytes[off] = ok_byte;
            assert!(MlDsaSecretKey::try_from_slice(MlDsaVariant::MlDsa65, &ok_bytes).is_ok());
        }
    }
}

#[test]
fn zeroized_and_all_zero_secret_keys_fail_closed_without_panic() {
    for variant in [
        #[cfg(feature = "pqc-ml-dsa-44")]
        MlDsaVariant::MlDsa44,
        MlDsaVariant::MlDsa65,
        MlDsaVariant::MlDsa87,
    ] {
        let zero_bytes = vec![0u8; variant.sk_len()];
        assert_eq!(
            MlDsaSecretKey::try_from_slice(variant, &zero_bytes),
            Err(CryptoError::Malformed)
        );

        let (mut sk, pk) = keygen_from_seed_variant(variant, &[0x33u8; 32]).unwrap();
        assert_eq!(sk.try_public_key(), Ok(pk));
        sk.zeroize();
        assert_eq!(sk.try_public_key(), Err(CryptoError::Malformed));
        assert_eq!(
            sign_with_context(&sk, b"msg", b"ctx"),
            Err(CryptoError::Malformed)
        );
        assert_eq!(
            sign_deterministic(&sk, b"msg", b"ctx"),
            Err(CryptoError::Malformed)
        );
        assert_eq!(
            sign_with_seed(&sk, b"msg", b"ctx", &[0x55u8; 32]),
            Err(CryptoError::Malformed)
        );

        for alg in [
            HashMlDsaAlg::Sha256,
            HashMlDsaAlg::Sha512,
            HashMlDsaAlg::Shake128,
            HashMlDsaAlg::Shake256,
        ] {
            assert_eq!(
                hash_sign(&sk, alg, b"msg", b"ctx"),
                Err(CryptoError::Malformed)
            );
            assert_eq!(
                hash_sign_deterministic(&sk, alg, b"msg", b"ctx"),
                Err(CryptoError::Malformed)
            );
            assert_eq!(
                hash_sign_with_seed(&sk, alg, b"msg", b"ctx", &[0x55u8; 32]),
                Err(CryptoError::Malformed)
            );
        }
    }
}

#[cfg(not(feature = "pqc-ml-dsa-44"))]
#[test]
fn ml_dsa_44_fails_closed_when_feature_disabled() {
    assert_eq!(keygen(MlDsaVariant::MlDsa44), Err(CryptoError::Unsupported));
    assert_eq!(
        keygen_from_seed_variant(MlDsaVariant::MlDsa44, &[0x11u8; 32]),
        Err(CryptoError::Unsupported)
    );
    let mut sk_raw = [0u8; ML_DSA_44_SK_LEN];
    sk_raw[..128].fill(0x11);
    assert_eq!(
        MlDsaSecretKey::try_from_slice(MlDsaVariant::MlDsa44, &sk_raw),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        MlDsaPublicKey::try_from_slice(MlDsaVariant::MlDsa44, &[0u8; ML_DSA_44_PK_LEN]),
        Err(CryptoError::Unsupported)
    );
    let sk = MlDsaSecretKey::from_raw_array(MlDsaVariant::MlDsa44, &sk_raw);
    let pk = MlDsaPublicKey::from_raw_array(MlDsaVariant::MlDsa44, &[0u8; ML_DSA_44_PK_LEN]);
    let sig = MlDsaSignature::from_raw_array(MlDsaVariant::MlDsa44, &[0u8; ML_DSA_44_SIG_LEN]);
    assert_eq!(sk.try_public_key(), Err(CryptoError::Unsupported));
    assert_eq!(
        sign_with_context(&sk, b"msg", b"ctx"),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        sign_deterministic(&sk, b"msg", b"ctx"),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        verify_with_context(&pk, b"msg", b"ctx", &sig),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        hash_sign(&sk, HashMlDsaAlg::Sha256, b"msg", b"ctx"),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        hash_sign_deterministic(&sk, HashMlDsaAlg::Shake256, b"msg", b"ctx"),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        hash_verify(&pk, HashMlDsaAlg::Sha256, b"msg", b"ctx", &sig),
        Err(CryptoError::Unsupported)
    );
    assert_eq!(
        hash_verify(&pk, HashMlDsaAlg::Shake256, b"msg", b"ctx", &sig),
        Err(CryptoError::Unsupported)
    );
}
