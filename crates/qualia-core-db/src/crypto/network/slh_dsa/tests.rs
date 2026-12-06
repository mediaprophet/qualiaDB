use subtle::ConstantTimeEq;
use zeroize::Zeroize;

use super::*;
use crate::crypto::network::errors::CryptoError;

fn det_32(tag: u8) -> [u8; 32] {
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = tag.wrapping_mul(31).wrapping_add(i as u8);
    }
    out
}

#[test]
fn all_12_variants_roundtrip_and_key_serialization_fail_closed() {
    let s1 = det_32(1);
    let s2 = det_32(2);
    let s3 = det_32(3);
    let msg = b"fips205-all-12-roundtrip";
    let ctx = b"qualia-slh-unit";

    for variant in SlhDsaVariant::ALL {
        let n = variant.n();
        let (sk, pk) = keygen_with_seeds(variant, &s1[..n], &s2[..n], &s3[..n]).unwrap();
        assert_eq!(pk.as_bytes().len(), variant.pk_len());
        assert_eq!(sk.as_bytes().len(), variant.sk_len());
        assert_eq!(sk.public_key(), pk);
        assert_eq!(
            variant.algorithm_spec().check(pk.as_bytes().len()),
            Ok(())
        );
        assert_eq!(
            SlhDsaVariant::from_acvp_name(variant.name()),
            Some(variant)
        );

        let sk_rt = SlhDsaSecretKey::try_from_slice(variant, sk.as_bytes()).unwrap();
        let pk_rt = SlhDsaPublicKey::try_from_slice(variant, pk.as_bytes()).unwrap();
        assert!(bool::from(sk.ct_eq(&sk_rt)));
        assert_eq!(pk, pk_rt);

        // Corrupt pk_root embedded in last n bytes -> try_from_slice fails closed.
        let mut bad_sk = sk.as_bytes().to_vec();
        let last = bad_sk.len() - 1;
        bad_sk[last] ^= 0x01;
        assert_eq!(
            SlhDsaSecretKey::try_from_slice(variant, &bad_sk).err(),
            Some(CryptoError::CryptoFailure)
        );

        let sig = sign_deterministic(variant, &sk, msg, ctx).unwrap();
        assert_eq!(sig.as_bytes().len(), variant.sig_len());
        assert_eq!(verify(variant, &pk, msg, ctx, &sig), Ok(()));
        assert_eq!(
            verify(variant, &pk, b"tampered", ctx, &sig),
            Err(CryptoError::Unauthorized)
        );
        assert_eq!(
            verify(variant, &pk, msg, b"wrong-ctx", &sig),
            Err(CryptoError::Unauthorized)
        );

        let mut flipped = sig.as_bytes().to_vec();
        flipped[0] ^= 0x80;
        let bad_sig = SlhDsaSignature::try_from_slice(variant, &flipped).unwrap();
        assert_eq!(
            verify(variant, &pk, msg, ctx, &bad_sig),
            Err(CryptoError::Unauthorized)
        );
    }
}

#[test]
fn hash_slh_dsa_all_prehashes_and_confusion_rejected() {
    let variant = SlhDsaVariant::Sha2_128f;
    let s1 = det_32(10);
    let s2 = det_32(11);
    let s3 = det_32(12);
    let (sk, pk) = keygen_with_seeds(variant, &s1[..16], &s2[..16], &s3[..16]).unwrap();
    let msg = b"hash-slh-dsa-prehash-payload";
    let ctx = b"qualia:hash-slh:v1";

    for alg in [
        HashSlhDsaAlg::Sha256,
        HashSlhDsaAlg::Sha512,
        HashSlhDsaAlg::Shake128,
        HashSlhDsaAlg::Shake256,
    ] {
        let sig = sign_prehash_deterministic(variant, alg, &sk, msg, ctx).unwrap();
        assert_eq!(verify_prehash(variant, alg, &pk, msg, ctx, &sig), Ok(()));
        assert_eq!(
            verify(variant, &pk, msg, ctx, &sig),
            Err(CryptoError::Unauthorized)
        );
    }

    let sig_256 =
        sign_prehash_deterministic(variant, HashSlhDsaAlg::Sha256, &sk, msg, ctx).unwrap();
    assert_eq!(
        verify_prehash(variant, HashSlhDsaAlg::Sha512, &pk, msg, ctx, &sig_256),
        Err(CryptoError::Unauthorized)
    );
}

#[test]
fn context_255_ok_and_256_fails_closed() {
    let variant = SlhDsaVariant::Shake128f;
    let (sk, pk) = keygen(variant).unwrap();
    let ok_ctx = [0x5Au8; 255];
    let bad_ctx = [0x5Au8; 256];

    let sig = sign_deterministic(variant, &sk, b"msg", &ok_ctx).unwrap();
    assert_eq!(verify(variant, &pk, b"msg", &ok_ctx, &sig), Ok(()));

    assert_eq!(
        sign(variant, &sk, b"msg", &bad_ctx).err(),
        Some(CryptoError::Range)
    );
    assert_eq!(
        sign_deterministic(variant, &sk, b"msg", &bad_ctx).err(),
        Some(CryptoError::Range)
    );
    assert_eq!(
        verify(variant, &pk, b"msg", &bad_ctx, &sig),
        Err(CryptoError::Range)
    );
    assert_eq!(
        sign_prehash(variant, HashSlhDsaAlg::Sha256, &sk, b"msg", &bad_ctx).err(),
        Some(CryptoError::Range)
    );
    assert_eq!(
        verify_prehash(
            variant,
            HashSlhDsaAlg::Sha256,
            &pk,
            b"msg",
            &bad_ctx,
            &sig
        ),
        Err(CryptoError::Range)
    );
}

#[test]
fn kat_seeds_addrnd_and_raw_internal_determinism() {
    let variant = SlhDsaVariant::Shake128f;
    let s1 = det_32(20);
    let s2 = det_32(21);
    let s3 = det_32(22);
    let addrnd_a = det_32(23);
    let addrnd_b = det_32(24);

    let (sk, pk) = keygen_with_seeds(variant, &s1[..16], &s2[..16], &s3[..16]).unwrap();
    let sig_a1 = sign_with_addrnd(&sk, b"kat-msg", b"ctx", &addrnd_a[..16]).unwrap();
    let sig_a2 = sign_with_addrnd(&sk, b"kat-msg", b"ctx", &addrnd_a[..16]).unwrap();
    let sig_b = sign_with_addrnd(&sk, b"kat-msg", b"ctx", &addrnd_b[..16]).unwrap();
    assert_eq!(sig_a1.as_bytes(), sig_a2.as_bytes());
    assert_ne!(sig_a1.as_bytes(), sig_b.as_bytes());
    assert_eq!(verify(variant, &pk, b"kat-msg", b"ctx", &sig_a1), Ok(()));

    assert_eq!(
        sign_with_addrnd(&sk, b"kat-msg", b"ctx", &addrnd_a[..15]).err(),
        Some(CryptoError::Range)
    );
    assert_eq!(
        keygen_with_seeds(variant, &s1[..15], &s2[..16], &s3[..16]).err(),
        Some(CryptoError::Range)
    );

    let raw_sig = raw_sign_for_kat(&sk, b"internal-kat", Some(&addrnd_a[..16])).unwrap();
    assert_eq!(
        raw_verify_for_kat(&pk, b"internal-kat", raw_sig.as_bytes()),
        Ok(())
    );
    assert_eq!(
        raw_verify_for_kat(&pk, b"wrong-kat", raw_sig.as_bytes()),
        Err(CryptoError::Unauthorized)
    );
}

#[test]
fn sign_into_and_verify_slice_reject_bad_buffer_lengths() {
    let variant = SlhDsaVariant::Sha2_128f;
    let (sk, pk) = keygen(variant).unwrap();
    let mut small = vec![0u8; variant.sig_len() - 1];
    assert_eq!(
        sign_into(&sk, b"buf", b"", false, &mut small),
        Err(CryptoError::Capacity)
    );

    let mut exact = vec![0u8; variant.sig_len()];
    assert_eq!(
        sign_into(&sk, b"buf", b"", false, &mut exact),
        Ok(variant.sig_len())
    );
    assert_eq!(verify_slice(&pk, b"buf", b"", &exact), Ok(()));
    assert_eq!(
        verify_slice(&pk, b"buf", b"", &exact[..exact.len() - 1]),
        Err(CryptoError::Truncated)
    );
    let mut over = exact;
    over.push(0xAA);
    assert_eq!(
        verify_slice(&pk, b"buf", b"", &over),
        Err(CryptoError::Malformed)
    );
}

#[test]
fn archival_root_profiles_seal_verify_and_fail_closed() {
    for profile in [
        ArchivalRootProfile::QAR_COLD_STORAGE_256S,
        ArchivalRootProfile::Q42_EVIDENTIARY_SEAL_256S,
        ArchivalRootProfile::QAR_FAST_VERIFICATION_128S,
    ] {
        let (sk, pk) = profile.keygen_from_seed(&det_32(42)).unwrap();
        let header = ArchivalSealHeader::new(profile, 7, det_32(99));
        let sig = seal_archival_root(&sk, &header).unwrap();
        assert_eq!(verify_archival_root(&pk, &header, &sig), Ok(()));

        // Tamper digest -> fail closed.
        let mut bad_digest = header;
        bad_digest.root_digest[0] ^= 0x01;
        assert_eq!(
            verify_archival_root(&pk, &bad_digest, &sig),
            Err(CryptoError::Unauthorized)
        );

        // Tamper epoch -> fail closed.
        let mut bad_epoch = header;
        bad_epoch.epoch += 1;
        assert_eq!(
            verify_archival_root(&pk, &bad_epoch, &sig),
            Err(CryptoError::Unauthorized)
        );

        // Wrong container magic -> fail closed with Malformed.
        let mut bad_magic = header;
        bad_magic.magic = *b"BAD\0";
        assert_eq!(
            verify_archival_root(&pk, &bad_magic, &sig),
            Err(CryptoError::Malformed)
        );
    }

    // Cross-profile confusion between QAR and Q42 (both Sha2_256s) must fail closed.
    let (sk, pk) = ArchivalRootProfile::QAR_COLD_STORAGE_256S
        .keygen_from_seed(&det_32(55))
        .unwrap();
    let qar_hdr = ArchivalSealHeader::new(ArchivalRootProfile::QAR_COLD_STORAGE_256S, 1, det_32(7));
    let q42_hdr = ArchivalSealHeader::new(ArchivalRootProfile::Q42_EVIDENTIARY_SEAL_256S, 1, det_32(7));
    let qar_sig = seal_archival_root(&sk, &qar_hdr).unwrap();
    assert_eq!(
        verify_archival_root(&pk, &q42_hdr, &qar_sig),
        Err(CryptoError::Unauthorized)
    );
}

#[test]
fn secret_key_zeroize_redacted_debug_and_ct_eq() {
    let s1 = det_32(71);
    let s2 = det_32(72);
    let s3 = det_32(73);
    let (mut sk1, _) = keygen_with_seeds(SlhDsaVariant::Sha2_128s, &s1[..16], &s2[..16], &s3[..16]).unwrap();
    let (sk2, _) = keygen_with_seeds(SlhDsaVariant::Sha2_128s, &s1[..16], &s2[..16], &s3[..16]).unwrap();
    let (sk3, _) = keygen_with_seeds(SlhDsaVariant::Sha2_128s, &s2[..16], &s2[..16], &s3[..16]).unwrap();

    assert!(bool::from(sk1.ct_eq(&sk2)));
    assert!(!bool::from(sk1.ct_eq(&sk3)));

    let dbg = format!("{sk1:?}");
    assert!(dbg.contains("[REDACTED]"));
    assert!(!dbg.contains(&hex::encode(sk1.as_bytes())));

    sk1.zeroize();
    assert!(sk1.as_bytes().iter().all(|&b| b == 0));
}

#[test]
fn zeroized_secret_key_fails_closed() {
    let s1 = det_32(81);
    let s2 = det_32(82);
    let s3 = det_32(83);
    let addrnd = det_32(84);

    for variant in [SlhDsaVariant::Sha2_128f, SlhDsaVariant::Shake128f] {
        let n = variant.n();
        let (mut sk, _) =
            keygen_with_seeds(variant, &s1[..n], &s2[..n], &s3[..n]).unwrap();
        sk.zeroize();

        assert_eq!(
            sign(variant, &sk, b"msg", b"ctx"),
            Err(CryptoError::Malformed)
        );
        assert_eq!(
            sign_deterministic(variant, &sk, b"msg", b"ctx"),
            Err(CryptoError::Malformed)
        );
        assert_eq!(
            sign_with_addrnd(&sk, b"msg", b"ctx", &addrnd[..n]),
            Err(CryptoError::Malformed)
        );
        assert_eq!(
            raw_sign_for_kat(&sk, b"msg", Some(&addrnd[..n])),
            Err(CryptoError::Malformed)
        );

        for alg in [
            HashSlhDsaAlg::Sha256,
            HashSlhDsaAlg::Sha512,
            HashSlhDsaAlg::Shake128,
            HashSlhDsaAlg::Shake256,
        ] {
            assert_eq!(
                sign_prehash(variant, alg, &sk, b"msg", b"ctx"),
                Err(CryptoError::Malformed)
            );
            assert_eq!(
                sign_prehash_deterministic(variant, alg, &sk, b"msg", b"ctx"),
                Err(CryptoError::Malformed)
            );
            assert_eq!(
                hash_sign_with_addrnd(&sk, b"msg", b"ctx", alg, &addrnd[..n]),
                Err(CryptoError::Malformed)
            );
        }

        // `SlhDsaSecretKey::try_from_slice` in `keys.rs` recomputes `pk_root` and rejects
        // all-zero bytes fail-closed (`CryptoFailure` from `fips205` `try_from_bytes`).
        assert!(SlhDsaSecretKey::try_from_slice(variant, sk.as_bytes()).is_err());
    }
}
