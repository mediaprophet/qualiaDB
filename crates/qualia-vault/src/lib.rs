// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` post-quantum keyring, zero-copy ABI, RLN nullifiers, and hybrid voucher crate.

#![no_std]
#![forbid(unsafe_code)]

pub mod abi;
pub mod cbor;
pub mod kdf;
pub mod rln;
pub mod voucher;

pub use abi::{
    compute_70_20_10_split_u128, q_hash, HybridChannelVoucher, LeU128, NQuin, PartitionEpochLease,
    ScopedVelocityEnvelope, SettlementRailMode, BASIS_POINTS_ONE_HUNDRED_PCT,
    DOMAIN_MASK_BROKERED_RFQ, DOMAIN_MASK_CARRIAGE, DOMAIN_MASK_CPC_CPM_MEDIA,
    DOMAIN_MASK_FISCAL_ESCROW, DOMAIN_MASK_MUTUAL_CREDIT, DOMAIN_MASK_SOFTWARE_METERING,
    LEASE_FLAG_ISLAND_ACTIVE, LEASE_FLAG_RECONCILED_WAN, M31_PRIME, ML_DSA_65_PK_LEN,
    ML_DSA_65_SIG_LEN, ML_DSA_65_SK_LEN, ML_KEM_768_CT_LEN, ML_KEM_768_DK_LEN, ML_KEM_768_EK_LEN,
    ML_KEM_768_SS_LEN, NQUIN_STRIDE_BYTES, SLG_ARENA_MAX_BYTES,
};
pub use cbor::{
    cmp_tstr_cbor_keys, CanonicalCborReader, CanonicalCborWriter, CborError, CBOR_LD_TAG,
};
pub use kdf::{
    encode_mlkem768_ek, entity_commitment_from_vk_bytes, VaultBranch, VaultMasterSeed,
};
pub use rln::{
    derive_slot_slope, digest_to_m31_x, evaluate_rln_share, is_same_slot_double_spend, m31_add,
    m31_inv, m31_mul, m31_reduce, m31_sub, recover_slash_key, RlnShare,
};
pub use voucher::{
    check_voucher_progression, decode_mldsa65_vk, encode_mldsa65_vk, extract_rln_share,
    sign_hybrid_voucher, verify_hybrid_voucher, voucher_rln_message_digest, VoucherError,
    VOUCHER_MLDSA_CTX,
};

/// Constant-time 32-byte equality comparison hardened with `core::hint::black_box`.
#[inline]
pub fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff: u8 = 0;
    let mut i = 0;
    while i < 32 {
        diff |= core::hint::black_box(a[i] ^ b[i]);
        i += 1;
    }
    core::hint::black_box(diff) == 0
}

#[cfg(test)]
mod tests {
    use core::cmp::Ordering;
    use ml_kem::kem::Decapsulate;

    use super::*;

    #[test]
    fn ct_eq_32_checks_all_bytes() {
        let a = [0xA5u8; 32];
        assert!(ct_eq_32(&a, &a));
        for idx in [0usize, 15, 31] {
            let mut b = a;
            b[idx] ^= 0x01;
            assert!(!ct_eq_32(&a, &b));
        }
    }

    #[test]
    fn leu128_and_70_20_10_split_vectors() {
        let (p1, c1, o1) = compute_70_20_10_split_u128(LeU128::from_u64(106)).unwrap();
        assert_eq!((p1.to_u128(), c1.to_u128(), o1.to_u128()), (74, 21, 11));

        let (p2, c2, o2) = compute_70_20_10_split_u128(LeU128::from_u64(3_391_835)).unwrap();
        assert_eq!(
            (p2.to_u128(), c2.to_u128(), o2.to_u128()),
            (2_374_285, 678_367, 339_183)
        );

        for g in 0u64..=100 {
            let gross = LeU128::from_u64(g);
            let (p, c, o) = compute_70_20_10_split_u128(gross).unwrap();
            assert_eq!(p.checked_add(c).unwrap().checked_add(o), Some(gross));
        }

        let max = LeU128::from_u128(u128::MAX);
        assert_eq!(max.checked_add(LeU128::from_u64(1)), None);
        assert_eq!(LeU128::ZERO.checked_sub(LeU128::from_u64(1)), None);
        assert_eq!(
            LeU128::ZERO.saturating_sub(LeU128::from_u64(9)),
            LeU128::ZERO
        );
        assert!(LeU128::from_u64(10).gt(LeU128::from_u64(9)));
        assert!(LeU128::from_u64(10).ge(LeU128::from_u64(10)));

        for disc in 0u8..=4 {
            let mode = SettlementRailMode::from_u8(disc).unwrap();
            assert_eq!(mode.as_u8(), disc);
        }
        assert_eq!(SettlementRailMode::from_u8(5), None);
        assert_eq!(q_hash("qualia:test"), q_hash("qualia:test"));
        assert_ne!(q_hash("qualia:test"), q_hash("qualia:other"));

        let env = ScopedVelocityEnvelope {
            envelope_id: [1u8; 32],
            entity_class_commitment: [2u8; 32],
            allowed_domain_mask: DOMAIN_MASK_CARRIAGE | DOMAIN_MASK_CPC_CPM_MEDIA,
            max_units_per_24h: LeU128::from_u64(25_000),
            expiry_epoch: 100,
            authority_tree_proof_root: [3u8; 32],
        };
        assert!(env.is_domain_allowed(DOMAIN_MASK_CARRIAGE));
        assert!(!env.is_domain_allowed(0));
        assert!(!env.is_domain_allowed(DOMAIN_MASK_MUTUAL_CREDIT));
        assert!(env.is_active_at(100));
        assert!(!env.is_active_at(101));

        let lease = PartitionEpochLease {
            lease_id: [4u8; 32],
            envelope_id: [1u8; 32],
            lease_expiry_epoch: 50,
            lease_flags: LEASE_FLAG_ISLAND_ACTIVE,
            coarse_bioregion_cb_usri: 7,
        };
        assert!(lease.is_island_active());
        assert!(!lease.is_reconciled_wan());
        assert!(lease.is_active_at(50));
        assert!(!lease.is_active_at(51));
    }

    #[test]
    fn kdf_branch_unlinkability_and_entity_commitment_uses_vk() {
        let master = VaultMasterSeed::from_bytes([0x3Cu8; 32]);
        let branches = [
            VaultBranch::CarriageAndMedia,
            VaultBranch::MutualCredit,
            VaultBranch::CommercialContracts,
            VaultBranch::EsgsAndCommons,
            VaultBranch::StatutoryFiscalEscrow,
        ];
        let mut raw_outputs = [[0u8; 32]; 5];
        let mut mldsa_pks = [[0u8; ML_DSA_65_PK_LEN]; 5];
        let mut mlkem_eks = [[0u8; ML_KEM_768_EK_LEN]; 5];
        let mut schnorr_pks = [[0u8; 32]; 5];
        let mut slash_keys = [0u32; 5];

        for (i, &branch) in branches.iter().enumerate() {
            assert_eq!(VaultBranch::from_u8(branch.as_u8()), Some(branch));
            raw_outputs[i] = master.derive_bytes::<32>(branch, 7, b"session-alpha");
            let (_sk, vk) = master.derive_mldsa65_keypair(branch, 7, b"session-alpha");
            mldsa_pks[i] = encode_mldsa65_vk(&vk);
            let (_dk, ek) = master.derive_mlkem768_keypair(branch, 7, b"session-alpha");
            mlkem_eks[i] = encode_mlkem768_ek(&ek);
            let s_sk = master.derive_schnorr_key(branch, 7, b"session-alpha");
            schnorr_pks[i].copy_from_slice(s_sk.verifying_key().to_bytes().as_slice());
            slash_keys[i] = master.derive_rln_slash_key(branch, 7, b"session-alpha");
            assert!(slash_keys[i] > 0 && slash_keys[i] < M31_PRIME);
        }
        assert_eq!(VaultBranch::from_u8(5), None);

        for i in 0..5 {
            for j in (i + 1)..5 {
                assert_ne!(raw_outputs[i], raw_outputs[j]);
                assert_ne!(mldsa_pks[i], mldsa_pks[j]);
                assert_ne!(mlkem_eks[i], mlkem_eks[j]);
                assert_ne!(schnorr_pks[i], schnorr_pks[j]);
                assert_ne!(slash_keys[i], slash_keys[j]);
            }
        }

        let salt = [0x91u8; 32];
        let c1 = master.entity_commitment(VaultBranch::MutualCredit, 7, b"session-alpha", &salt);
        let c2 = master.entity_commitment(VaultBranch::MutualCredit, 7, b"session-alpha", &salt);
        let c_from_vk = entity_commitment_from_vk_bytes(&mldsa_pks[1], &salt);
        assert!(ct_eq_32(&c1, &c2));
        assert!(ct_eq_32(&c1, &c_from_vk));

        let other_salt = [0x92u8; 32];
        assert_ne!(
            c1,
            master.entity_commitment(VaultBranch::MutualCredit, 7, b"session-alpha", &other_salt)
        );
    }

    #[test]
    #[should_panic]
    fn kdf_rejects_domain_longer_than_255() {
        let master = VaultMasterSeed::from_bytes([0x11u8; 32]);
        let long_domain = [b'x'; 256];
        let _ = master.derive_bytes::<32>(VaultBranch::CarriageAndMedia, 0, &long_domain);
    }

    #[test]
    fn ml_kem_768_roundtrip_and_branch_isolation() {
        let master = VaultMasterSeed::from_bytes([0x5Au8; 32]);
        let (dk, ek) = master.derive_mlkem768_keypair(VaultBranch::CommercialContracts, 1, b"rfq");
        let (other_dk, _) = master.derive_mlkem768_keypair(VaultBranch::MutualCredit, 1, b"rfq");

        let ek_bytes = encode_mlkem768_ek(&ek);
        assert_eq!(ek_bytes.len(), ML_KEM_768_EK_LEN);

        let ent = [0x22u8; 32];
        let (ct, ss_tx) = ek.encapsulate_deterministic(&ent.into());
        let ss_rx = dk.decapsulate(&ct);
        let ss_wrong = other_dk.decapsulate(&ct);

        let mut tx = [0u8; ML_KEM_768_SS_LEN];
        let mut rx = [0u8; ML_KEM_768_SS_LEN];
        let mut wrong = [0u8; ML_KEM_768_SS_LEN];
        tx.copy_from_slice(ss_tx.as_slice());
        rx.copy_from_slice(ss_rx.as_slice());
        wrong.copy_from_slice(ss_wrong.as_slice());

        assert!(ct_eq_32(&tx, &rx));
        assert!(!ct_eq_32(&tx, &wrong));
    }

    #[test]
    fn hybrid_voucher_roundtrip_rejections_and_progression() {
        let master = VaultMasterSeed::from_bytes([0x77u8; 32]);
        let s_sk = master.derive_schnorr_key(VaultBranch::CarriageAndMedia, 42, b"chan");
        let s_vk = *s_sk.verifying_key();
        let (m_sk, m_vk) = master.derive_mldsa65_keypair(VaultBranch::CarriageAndMedia, 42, b"chan");
        let encoded_vk = encode_mldsa65_vk(&m_vk);
        let decoded_vk = decode_mldsa65_vk(&encoded_vk).unwrap();
        let slash_key = master.derive_rln_slash_key(VaultBranch::CarriageAndMedia, 42, b"chan");

        let v1 = sign_hybrid_voucher(
            [0x10u8; 32],
            [0x20u8; 32],
            LeU128::from_u64(100),
            1,
            9,
            slash_key,
            [0x30u8; 32],
            &s_sk,
            &m_sk,
        )
        .unwrap();
        verify_hybrid_voucher(&v1, &s_vk, &decoded_vk).unwrap();

        let mut bad_pad = v1;
        bad_pad._trailing_padding[2] = 1;
        assert_eq!(
            verify_hybrid_voucher(&bad_pad, &s_vk, &m_vk),
            Err(VoucherError::NonZeroPadding)
        );

        let mut bad_rln = v1;
        bad_rln.rln_slot_and_nullifier_y =
            HybridChannelVoucher::pack_rln_slot_and_y(9, M31_PRIME);
        assert_eq!(
            verify_hybrid_voucher(&bad_rln, &s_vk, &m_vk),
            Err(VoucherError::InvalidRlnFieldElement)
        );

        let mut bad_schnorr = v1;
        bad_schnorr.schnorr_sig_64[0] ^= 0x80;
        assert_eq!(
            verify_hybrid_voucher(&bad_schnorr, &s_vk, &m_vk),
            Err(VoucherError::InvalidSchnorrSignature)
        );

        let mut bad_mldsa = v1;
        bad_mldsa.ml_dsa_65_sig[0] ^= 0x01;
        assert_eq!(
            verify_hybrid_voucher(&bad_mldsa, &s_vk, &m_vk),
            Err(VoucherError::InvalidMlDsaSignature)
        );

        let mut bad_amount = v1;
        bad_amount.cumulative_units = LeU128::from_u64(101);
        assert!(verify_hybrid_voucher(&bad_amount, &s_vk, &m_vk).is_err());

        let v2 = sign_hybrid_voucher(
            [0x10u8; 32],
            [0x20u8; 32],
            LeU128::from_u64(250),
            2,
            9,
            slash_key,
            [0x31u8; 32],
            &s_sk,
            &m_sk,
        )
        .unwrap();
        check_voucher_progression(&v1, &v2).unwrap();
        assert_eq!(
            check_voucher_progression(&v2, &v1),
            Err(VoucherError::NonMonotonicNonce { prev: 2, next: 1 })
        );

        let s1 = extract_rln_share(&v1);
        let s2 = extract_rln_share(&v2);
        assert!(is_same_slot_double_spend(&s1, &s2));
        assert_eq!(recover_slash_key(&s1, &s2), Some(slash_key));

        let v_next_slot = sign_hybrid_voucher(
            [0x10u8; 32],
            [0x20u8; 32],
            LeU128::from_u64(300),
            3,
            10,
            slash_key,
            [0x32u8; 32],
            &s_sk,
            &m_sk,
        )
        .unwrap();
        let s3 = extract_rln_share(&v_next_slot);
        assert!(!is_same_slot_double_spend(&s1, &s3));
        assert_eq!(recover_slash_key(&s1, &s3), None);
    }

    #[test]
    fn rln_m31_field_arithmetic_and_recovery() {
        assert_eq!(m31_inv(0), None);
        for x in [1u32, 7, 123_456_789, M31_PRIME - 1] {
            let inv = m31_inv(x).unwrap();
            assert_eq!(m31_mul(x, inv), 1);
            assert_eq!(m31_sub(m31_add(x, 999), 999), x);
        }
        let secret = 0x1234_5678u32;
        let a = evaluate_rln_share(secret, 5, &[0xAAu8; 32]);
        let b = evaluate_rln_share(secret, 5, &[0xBBu8; 32]);
        assert!(!is_same_slot_double_spend(&a, &a));
        assert_eq!(recover_slash_key(&a, &a), None);
        assert!(is_same_slot_double_spend(&a, &b));
        assert_eq!(recover_slash_key(&a, &b), Some(secret));
    }

    #[test]
    fn canonical_cbor_sorting_roundtrip_and_rejections() {
        assert_eq!(cmp_tstr_cbor_keys("z", "aa"), Ordering::Less);
        assert_eq!(cmp_tstr_cbor_keys("aa", "ab"), Ordering::Less);
        assert_eq!(cmp_tstr_cbor_keys("ab", "ab"), Ordering::Equal);

        let mut buf = [0u8; 128];
        let mut w = CanonicalCborWriter::new(&mut buf);
        w.write_cbor_ld_tag().unwrap();
        w.write_map_len(4).unwrap();
        let mut prev_w = None;
        w.write_sorted_tstr_key(&mut prev_w, "a").unwrap();
        w.write_uint(u64::MAX).unwrap();
        w.write_sorted_tstr_key(&mut prev_w, "z").unwrap();
        w.write_int(i64::MIN).unwrap();
        w.write_sorted_tstr_key(&mut prev_w, "aa").unwrap();
        w.write_bstr(&[1, 2, 3]).unwrap();
        w.write_sorted_tstr_key(&mut prev_w, "ab").unwrap();
        w.write_bool(true).unwrap();
        assert_eq!(
            w.write_sorted_tstr_key(&mut prev_w, "aa"),
            Err(CborError::UnsortedOrDuplicateKey)
        );
        let written = w.finish();

        let mut r = CanonicalCborReader::new(written);
        r.expect_cbor_ld_tag().unwrap();
        assert_eq!(r.read_map_len().unwrap(), 4);
        let mut prev_r = None;
        assert_eq!(r.read_sorted_tstr_key(&mut prev_r).unwrap(), "a");
        assert_eq!(r.read_uint().unwrap(), u64::MAX);
        assert_eq!(r.read_sorted_tstr_key(&mut prev_r).unwrap(), "z");
        assert_eq!(r.read_int().unwrap(), i64::MIN);
        assert_eq!(r.read_sorted_tstr_key(&mut prev_r).unwrap(), "aa");
        assert_eq!(r.read_bstr().unwrap(), &[1, 2, 3]);
        assert_eq!(r.read_sorted_tstr_key(&mut prev_r).unwrap(), "ab");
        assert!(r.read_bool().unwrap());
        r.finish().unwrap();

        assert_eq!(
            CanonicalCborReader::new(&[0x18, 0x05]).read_uint(),
            Err(CborError::NonCanonicalInteger)
        );
        assert_eq!(
            CanonicalCborReader::new(&[0x19, 0x00, 0xFF]).read_uint(),
            Err(CborError::NonCanonicalInteger)
        );
        assert_eq!(
            CanonicalCborReader::new(&[0x5F]).read_bstr(),
            Err(CborError::IndefiniteLengthForbidden)
        );
    }
}
