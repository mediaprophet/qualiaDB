// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` post-quantum keyring, zero-copy ABI, RLN nullifiers, and hybrid voucher crate.

#![no_std]
#![forbid(unsafe_code)]

pub mod abi;
pub mod cbor;
pub mod kdf;
pub mod rln;
pub mod rln_zk;
pub mod rln_zk_circuit;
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
    cmp_tstr_cbor_keys, sort_tstr_keys_canonical, CanonicalCborReader, CanonicalCborWriter,
    CborError, CBOR_LD_TAG, CBOR_LD_TAG_COMPRESSED, CBOR_LD_TAG_UNCOMPRESSED,
};
pub use k256::schnorr::{
    Signature as SchnorrSignature, SigningKey as SchnorrSigningKey,
    VerifyingKey as SchnorrVerifyingKey,
};
pub use kdf::{
    encode_mlkem768_ek, entity_commitment_from_vk_bytes, KdfError, VaultBranch, VaultMasterSeed,
};
pub use rln::{
    derive_slot_slope, derive_voucher_rln_slot, digest_to_m31_x, evaluate_rln_share,
    evaluate_rln_share_blinded, evaluate_rln_share_with_commitment, is_same_slot_double_spend,
    m31_add, m31_inv, m31_mul, m31_reduce, m31_sub, recover_slash_key, rln_poly_commitment,
    try_derive_voucher_rln_slot, RlnShare,
};
pub use rln_zk::{
    compute_rln_c0_anchor, compute_rln_c1_commitment, compute_rln_session_c0_anchor,
    create_rln_zk_proof, create_rln_zk_proof_for_session, create_rln_zk_proof_for_session_into,
    verify_rln_zk_proof, verify_rln_zk_proof_for_session, RlnZkLinearProof, RlnZkRound,
    RLN_ZK_PROOF_LEN, RLN_ZK_ROUNDS, RLN_ZK_ROUND_LEN,
};
pub use rln_zk_circuit::{
    MDS_4X4, POSEIDON_FULL_ROUNDS, POSEIDON_PARTIAL_ROUNDS, POSEIDON_PERM_MULTS,
    POSEIDON_TOTAL_ROUNDS, RLN_ZK_MULTS, RLN_ZK_OUT_LEN, RLN_ZK_WITNESS_LEN,
};
pub use voucher::{
    check_voucher_progression, check_voucher_progression_with_envelope, decode_mldsa65_vk,
    encode_mldsa65_vk, extract_rln_share, sign_channel_voucher,
    sign_channel_voucher_with_commitment, sign_hybrid_voucher, verify_hybrid_voucher,
    verify_hybrid_voucher_with_rln_zk_proof, verify_hybrid_voucher_with_rln_zk_proof_for_session,
    voucher_rln_message_digest, VoucherError, VOUCHER_MLDSA_CTX,
};

/// Signs raw message bytes with a BIP-340 `secp256k1` Schnorr signing key and auxiliary randomness.
pub fn sign_schnorr_raw(
    sk: &SchnorrSigningKey,
    msg: &[u8],
    aux_rand: &[u8; 32],
) -> Option<[u8; 64]> {
    let sig = sk.sign_raw(msg, aux_rand).ok()?;
    let mut out = [0u8; 64];
    out.copy_from_slice(sig.to_bytes().as_slice());
    Some(out)
}

/// Verifies a BIP-340 `secp256k1` x-only Schnorr signature over raw message bytes.
pub fn verify_schnorr_xonly_raw(vk_bytes: &[u8; 32], msg: &[u8], sig_bytes: &[u8; 64]) -> bool {
    let vk = match SchnorrVerifyingKey::from_bytes(vk_bytes) {
        Ok(v) => v,
        Err(_) => return false,
    };
    let sig = match SchnorrSignature::try_from(sig_bytes.as_slice()) {
        Ok(s) => s,
        Err(_) => return false,
    };
    vk.verify_raw(msg, &sig).is_ok()
}

/// Constant-time 16-byte equality comparison backed by `ctutils::CtEq`.
#[inline]
pub fn ct_eq_16(a: &[u8; 16], b: &[u8; 16]) -> bool {
    ctutils::CtEq::ct_eq(a, b).to_bool()
}

/// Constant-time 32-byte equality comparison backed by `ctutils::CtEq`.
#[inline]
pub fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    ctutils::CtEq::ct_eq(a, b).to_bool()
}

/// Constant-time 64-byte equality comparison backed by `ctutils::CtEq`.
#[inline]
pub fn ct_eq_64(a: &[u8; 64], b: &[u8; 64]) -> bool {
    ctutils::CtEq::ct_eq(a, b).to_bool()
}

/// Constant-time byte-slice equality comparison backed by `ctutils::CtEq`.
#[inline]
pub fn ct_eq_slice(a: &[u8], b: &[u8]) -> bool {
    ctutils::CtEq::ct_eq(a, b).to_bool()
}

#[cfg(test)]
mod tests {
    extern crate alloc;
    use alloc::boxed::Box;
    use core::cmp::Ordering;
    use ml_kem::kem::Decapsulate;

    use super::*;

    #[test]
    fn ct_eq_helpers_check_all_bytes() {
        let a16 = [0x11u8; 16]; let mut b16 = a16; b16[15] ^= 1;
        assert!(ct_eq_16(&a16, &a16) && !ct_eq_16(&a16, &b16));
        let a32 = [0xA5u8; 32]; assert!(ct_eq_32(&a32, &a32));
        for idx in [0usize, 15, 31] { let mut b = a32; b[idx] ^= 0x01; assert!(!ct_eq_32(&a32, &b)); }
        let a64 = [0x5Au8; 64]; let mut b64 = a64; b64[63] ^= 2;
        assert!(ct_eq_64(&a64, &a64) && !ct_eq_64(&a64, &b64));
        assert!(ct_eq_slice(&a32, &a32) && !ct_eq_slice(&a16, &a32) && !ct_eq_slice(&a32, &a32[..31]));
    }

    #[test]
    fn leu128_and_70_20_10_split_vectors() {
        let (p1, c1, o1) = compute_70_20_10_split_u128(LeU128::from_u64(106)).unwrap();
        assert_eq!((p1.to_u128(), c1.to_u128(), o1.to_u128()), (74, 21, 11));
        let (p2, c2, o2) = compute_70_20_10_split_u128(LeU128::from_u64(3_391_835)).unwrap();
        assert_eq!((p2.to_u128(), c2.to_u128(), o2.to_u128()), (2_374_285, 678_367, 339_183));
        for g in 0u64..=100 { let gross = LeU128::from_u64(g); let (p, c, o) = compute_70_20_10_split_u128(gross).unwrap(); assert_eq!(p.checked_add(c).unwrap().checked_add(o), Some(gross)); }
        assert_eq!(LeU128::from_u128(u128::MAX).checked_add(LeU128::from_u64(1)), None);
        assert_eq!(LeU128::ZERO.checked_sub(LeU128::from_u64(1)), None);
        assert_eq!(LeU128::ZERO.saturating_sub(LeU128::from_u64(9)), LeU128::ZERO);
        for disc in 0u8..=4 { assert_eq!(SettlementRailMode::from_u8(disc).unwrap().as_u8(), disc); }
        assert_eq!(SettlementRailMode::from_u8(5), None);
        assert_ne!(q_hash("qualia:test"), q_hash("qualia:other"));
    }

    #[test]
    fn kdf_branch_unlinkability_hybrid_commitment_and_domain_err() {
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
            raw_outputs[i] = master.derive_bytes::<32>(branch, 7, b"session-alpha").unwrap();
            let (_sk, vk) = master.try_derive_mldsa65_keypair(branch, 7, b"session-alpha").unwrap();
            mldsa_pks[i] = encode_mldsa65_vk(&vk);
            let (_dk, ek) = master.try_derive_mlkem768_keypair(branch, 7, b"session-alpha").unwrap();
            mlkem_eks[i] = encode_mlkem768_ek(&ek);
            let s_sk = master.try_derive_schnorr_key(branch, 7, b"session-alpha").unwrap();
            schnorr_pks[i].copy_from_slice(s_sk.verifying_key().to_bytes().as_slice());
            slash_keys[i] = master.derive_rln_slash_key(branch, 7, b"session-alpha").unwrap();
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
        let c_vk = entity_commitment_from_vk_bytes(&mldsa_pks[1], &schnorr_pks[1], &salt);
        let mut flipped_schnorr = schnorr_pks[1];
        flipped_schnorr[0] ^= 0x01;
        assert!(ct_eq_32(&c1, &c_vk));
        assert!(!ct_eq_32(&c1, &entity_commitment_from_vk_bytes(&mldsa_pks[1], &flipped_schnorr, &salt)));

        let long_domain = [b'x'; 256];
        assert_eq!(
            master.derive_bytes::<32>(VaultBranch::CarriageAndMedia, 0, &long_domain),
            Err(KdfError::DomainTooLong { len: 256 })
        );
        assert_eq!(
            master.derive_rln_slash_key(VaultBranch::CarriageAndMedia, 0, &long_domain),
            Err(KdfError::DomainTooLong { len: 256 })
        );
    }

    #[test]
    fn ml_kem_768_roundtrip_and_branch_isolation() {
        let master = VaultMasterSeed::from_bytes([0x5Au8; 32]);
        let (dk, ek) = master.derive_mlkem768_keypair(VaultBranch::CommercialContracts, 1, b"rfq");
        let (other_dk, _) = master.derive_mlkem768_keypair(VaultBranch::MutualCredit, 1, b"rfq");
        let (ct, ss_tx) = ek.encapsulate_deterministic(&[0x22u8; 32].into());
        let ss_rx = dk.decapsulate(&ct);
        let ss_wrong = other_dk.decapsulate(&ct);
        assert!(ct_eq_slice(ss_tx.as_slice(), ss_rx.as_slice()));
        assert!(!ct_eq_slice(ss_tx.as_slice(), ss_wrong.as_slice()));
    }

    #[test]
    fn hybrid_voucher_sequential_safe_fork_slashes_and_poly_commitment() {
        let master = VaultMasterSeed::from_bytes([0x77u8; 32]);
        let s_sk = master.derive_schnorr_key(VaultBranch::CarriageAndMedia, 42, b"chan");
        let s_vk = *s_sk.verifying_key();
        let (m_sk, m_vk) = master.derive_mldsa65_keypair(VaultBranch::CarriageAndMedia, 42, b"chan");
        let decoded_vk = decode_mldsa65_vk(&encode_mldsa65_vk(&m_vk)).unwrap();
        let slash_key = master.derive_rln_slash_key(VaultBranch::CarriageAndMedia, 42, b"chan").unwrap();
        let env = ScopedVelocityEnvelope {
            envelope_id: [0x20u8; 32],
            entity_class_commitment: [0x21u8; 32],
            allowed_domain_mask: DOMAIN_MASK_CARRIAGE,
            max_units_per_24h: LeU128::from_u64(500),
            expiry_epoch: 1_000,
            authority_tree_proof_root: [0x22u8; 32],
        };
        let salt = [0xC3u8; 32];

        assert_eq!(
            sign_channel_voucher([0x10; 32], env.envelope_id, LeU128::from_u64(1), 1, 0, [0x30; 32], &s_sk, &m_sk),
            Err(VoucherError::InvalidRlnSlashKey)
        );
        assert_eq!(
            sign_channel_voucher([0x10; 32], env.envelope_id, LeU128::from_u64(1), 1, M31_PRIME, [0x30; 32], &s_sk, &m_sk),
            Err(VoucherError::InvalidRlnSlashKey)
        );

        let entity_salt = [0x00u8; 32];
        let (v1, _c1) = sign_channel_voucher_with_commitment(
            [0x10; 32], env.envelope_id, LeU128::from_u64(100), 1, slash_key, &salt, [0x30; 32], &s_sk, &m_sk,
        ).unwrap();
        let c0_anchor = compute_rln_c0_anchor(slash_key, &entity_salt).unwrap();
        let share1 = extract_rln_share(&v1);
        let mut zk1 = Box::new(RlnZkLinearProof::EMPTY);
        create_rln_zk_proof_for_session_into(slash_key, &share1, &entity_salt, &[0u8; 32], &salt, &mut zk1).unwrap();
        verify_hybrid_voucher_with_rln_zk_proof(&v1, &s_vk, &decoded_vk, &zk1, &c0_anchor).unwrap();
        let other_key = if slash_key + 1 < M31_PRIME { slash_key + 1 } else { 1 };
        let wrong_anchor = compute_rln_c0_anchor(other_key, &entity_salt).unwrap();
        assert_eq!(verify_hybrid_voucher_with_rln_zk_proof(&v1, &s_vk, &m_vk, &zk1, &wrong_anchor), Err(VoucherError::InvalidRlnCommitment));
        let mut tampered_c1 = Box::new(RlnZkLinearProof::EMPTY);
        tampered_c1.c0 = zk1.c0;
        tampered_c1.c1 = zk1.c1;
        tampered_c1.challenge_digest = zk1.challenge_digest;
        tampered_c1.rounds.copy_from_slice(&zk1.rounds);
        tampered_c1.c1[1] ^= 0x01;
        assert_eq!(verify_hybrid_voucher_with_rln_zk_proof(&v1, &s_vk, &m_vk, &tampered_c1, &c0_anchor), Err(VoucherError::InvalidRlnCommitment));
        assert_eq!(sign_channel_voucher([0x10; 32], env.envelope_id, LeU128::from_u64(100), u32::MAX as u64 + 1, slash_key, [0x30; 32], &s_sk, &m_sk), Err(VoucherError::InvalidRlnSlot));
        let mut wrapped_v = v1;
        wrapped_v.sequence_nonce = u32::MAX as u64 + 1;
        assert_eq!(verify_hybrid_voucher(&wrapped_v, &s_vk, &m_vk), Err(VoucherError::InvalidRlnSlot));
        assert_eq!(check_voucher_progression(&v1, &wrapped_v), Err(VoucherError::InvalidRlnSlot));

        let mut bad_pad = v1;
        bad_pad._trailing_padding[2] = 1;
        assert_eq!(verify_hybrid_voucher(&bad_pad, &s_vk, &m_vk), Err(VoucherError::NonZeroPadding));

        let mut bad_slot = v1;
        bad_slot.rln_slot_and_nullifier_y = HybridChannelVoucher::pack_rln_slot_and_y(v1.rln_slot().wrapping_add(1), v1.rln_y_m31());
        assert_eq!(verify_hybrid_voucher(&bad_slot, &s_vk, &m_vk), Err(VoucherError::InvalidRlnSlot));

        let mut bad_rln = v1;
        bad_rln.rln_slot_and_nullifier_y = HybridChannelVoucher::pack_rln_slot_and_y(v1.rln_slot(), M31_PRIME);
        assert_eq!(verify_hybrid_voucher(&bad_rln, &s_vk, &m_vk), Err(VoucherError::InvalidRlnFieldElement));

        let mut bad_s = v1;
        bad_s.schnorr_sig_64[0] ^= 0x80;
        assert_eq!(verify_hybrid_voucher(&bad_s, &s_vk, &m_vk), Err(VoucherError::InvalidSchnorrSignature));

        let mut bad_m = v1;
        bad_m.ml_dsa_65_sig[0] ^= 0x01;
        assert_eq!(verify_hybrid_voucher(&bad_m, &s_vk, &m_vk), Err(VoucherError::InvalidMlDsaSignature));

        // Honest sequential updates (nonce 1 -> 2 -> 3) occupy distinct slots and NEVER self-slash.
        let v2 = sign_hybrid_voucher([0x10; 32], env.envelope_id, LeU128::from_u64(250), 2, 9, slash_key, [0x31; 32], &s_sk, &m_sk).unwrap();
        let v3 = sign_hybrid_voucher([0x10; 32], env.envelope_id, LeU128::from_u64(400), 3, 9, slash_key, [0x32; 32], &s_sk, &m_sk).unwrap();
        check_voucher_progression_with_envelope(&v1, &v2, &env).unwrap();
        check_voucher_progression_with_envelope(&v2, &v3, &env).unwrap();
        assert!(!is_same_slot_double_spend(&extract_rln_share(&v1), &extract_rln_share(&v2)));
        assert_eq!(recover_slash_key(&extract_rln_share(&v1), &extract_rln_share(&v2)), None);
        assert!(!is_same_slot_double_spend(&extract_rln_share(&v2), &extract_rln_share(&v3)));

        // Forked double-spend (same channel_id, same nonce 2, distinct payload) MUST slash and recover slash_key!
        let v2_fork = sign_hybrid_voucher([0x10; 32], env.envelope_id, LeU128::from_u64(299), 2, 999, slash_key, [0x31; 32], &s_sk, &m_sk).unwrap();
        assert_eq!(check_voucher_progression(&v2, &v2_fork), Err(VoucherError::SameSlotDoubleSpend));
        assert_eq!(recover_slash_key(&extract_rln_share(&v2), &extract_rln_share(&v2_fork)), Some(slash_key));

        let v_policy = sign_channel_voucher([0x10; 32], [0x99; 32], LeU128::from_u64(450), 4, slash_key, [0x33; 32], &s_sk, &m_sk).unwrap();
        assert_eq!(check_voucher_progression(&v3, &v_policy), Err(VoucherError::PolicyMismatch));

        let v_over = sign_channel_voucher([0x10; 32], env.envelope_id, LeU128::from_u64(501), 4, slash_key, [0x33; 32], &s_sk, &m_sk).unwrap();
        assert_eq!(
            check_voucher_progression_with_envelope(&v3, &v_over, &env),
            Err(VoucherError::EnvelopeLimitExceeded { max_units: LeU128::from_u64(500), cumulative: LeU128::from_u64(501) })
        );
        assert_eq!(check_voucher_progression(&v2, &v1), Err(VoucherError::NonMonotonicNonce { prev: 2, next: 1 }));
    }

    #[test]
    fn rln_m31_field_zk_proof_bijective_slots_and_nonzero_sampling() {
        assert_eq!(m31_inv(0), None);
        for x in [1u32, 7, 123_456_789, M31_PRIME - 1] {
            assert_eq!(m31_mul(x, m31_inv(x).unwrap()), 1);
            assert_eq!(m31_sub(m31_add(x, 999), 999), x);
        }
        let ch = [0xABu8; 32];
        let s0 = try_derive_voucher_rln_slot(&ch, 0).unwrap();
        assert_eq!(try_derive_voucher_rln_slot(&ch, 1).unwrap(), s0.wrapping_add(1));
        assert_eq!(try_derive_voucher_rln_slot(&ch, u32::MAX as u64 + 1), None);
        assert_eq!(derive_voucher_rln_slot(&ch, u32::MAX as u64 + 1), s0);
        assert_ne!(try_derive_voucher_rln_slot(&[0xACu8; 32], 0).unwrap(), s0);
        for i in 0u32..64 {
            let mut d = [0u8; 32]; d[..4].copy_from_slice(&i.to_le_bytes());
            let (x, a1) = (digest_to_m31_x(&d), derive_slot_slope(i, i.wrapping_mul(17)));
            assert!(x > 0 && x < M31_PRIME && a1 > 0 && a1 < M31_PRIME);
        }
        let (secret, entity_salt, tick_salt) = (0x1234_5678u32, [0x77u8; 32], [0x44u8; 32]);
        let (sess_a, sess_b) = ([0xA1u8; 32], [0xB2u8; 32]);
        assert_eq!(compute_rln_c0_anchor(0, &entity_salt), None);
        assert_eq!(compute_rln_c0_anchor(M31_PRIME, &entity_salt), None);
        let c0_a = compute_rln_session_c0_anchor(secret, &entity_salt, &sess_a).unwrap();
        let c0_b = compute_rln_session_c0_anchor(secret, &entity_salt, &sess_b).unwrap();
        assert_ne!(c0_a, c0_b);
        let s_a = evaluate_rln_share_blinded(secret, &entity_salt, 5, &[0xAA; 32]).unwrap();
        let s_b = evaluate_rln_share_blinded(secret, &entity_salt, 5, &[0xBB; 32]).unwrap();
        assert_eq!(recover_slash_key(&s_a, &s_b), Some(secret));
        assert_eq!(evaluate_rln_share_blinded(0, &entity_salt, 5, &[0xAA; 32]), None);
        let mut zk = Box::new(RlnZkLinearProof::EMPTY);
        create_rln_zk_proof_for_session_into(secret, &s_a, &entity_salt, &sess_a, &tick_salt, &mut zk).unwrap();
        let mut tmp = Box::new(RlnZkLinearProof::EMPTY);
        assert_eq!(create_rln_zk_proof_for_session_into(0, &s_a, &entity_salt, &sess_a, &tick_salt, &mut tmp), None);
        assert_eq!(create_rln_zk_proof_for_session_into(M31_PRIME, &s_a, &entity_salt, &sess_a, &tick_salt, &mut tmp), None);
        let wrong_slope = RlnShare { epoch_slot: 5, x: s_a.x, y: m31_add(secret, m31_mul(derive_slot_slope(secret, 5), s_a.x)) };
        assert_eq!(create_rln_zk_proof_for_session_into(secret, &wrong_slope, &entity_salt, &sess_a, &tick_salt, &mut tmp), None);
        assert_eq!(zk.c1, compute_rln_c1_commitment(secret, &entity_salt, 5).unwrap());
        assert!(verify_rln_zk_proof_for_session(&zk, &s_a, &c0_a, &sess_a));
        assert!(!verify_rln_zk_proof_for_session(&zk, &s_a, &c0_b, &sess_b));
        assert!(!verify_rln_zk_proof_for_session(&zk, &s_a, &c0_a, &sess_b));
        assert_eq!(core::mem::size_of::<RlnZkLinearProof>(), RLN_ZK_PROOF_LEN);
        let mut forged = s_a; forged.y = m31_add(forged.y, 1);
        assert!(!verify_rln_zk_proof_for_session(&zk, &forged, &c0_a, &sess_a));
        let mut t = Box::new(RlnZkLinearProof::EMPTY);
        t.c0 = zk.c0; t.c1 = zk.c1; t.challenge_digest = zk.challenge_digest;
        t.rounds.copy_from_slice(&zk.rounds);
        t.c1[0] ^= 1;
        assert!(!verify_rln_zk_proof_for_session(&t, &s_a, &c0_a, &sess_a));
        t.c1 = zk.c1; t.c0[0] ^= 1;
        assert!(!verify_rln_zk_proof_for_session(&t, &s_a, &c0_a, &sess_a));
        t.c0 = zk.c0; t.rounds[0].seed_a[0] ^= 1;
        assert!(!verify_rln_zk_proof_for_session(&t, &s_a, &c0_a, &sess_a));
        t.rounds[0].seed_a = zk.rounds[0].seed_a; t.rounds[0].view_b_mults[0] = M31_PRIME;
        assert!(!verify_rln_zk_proof_for_session(&t, &s_a, &c0_a, &sess_a));
        t.rounds[0].view_b_mults[0] = zk.rounds[0].view_b_mults[0]; t.rounds[0].p2_input[0] ^= 1;
        assert!(!verify_rln_zk_proof_for_session(&t, &s_a, &c0_a, &sess_a));
        assert!(!verify_rln_zk_proof_for_session(&zk, &RlnShare { x: 0, ..s_a }, &c0_a, &sess_a));
        assert_eq!(evaluate_rln_share_with_commitment(0, 5, &[0xAA; 32], &tick_salt), None);
    }

    #[test]
    fn canonical_cbor_ld_0500_0501_map_counts_and_key_sort() {
        let mut keys = ["ab", "z", "aa", "a"];
        sort_tstr_keys_canonical(&mut keys);
        assert_eq!(keys, ["a", "z", "aa", "ab"]);
        assert_eq!(cmp_tstr_cbor_keys("z", "aa"), Ordering::Less);
        assert_eq!(CBOR_LD_TAG, CBOR_LD_TAG_COMPRESSED);
        assert_eq!((CBOR_LD_TAG_UNCOMPRESSED, CBOR_LD_TAG_COMPRESSED), (0x0500, 0x0501));

        let mut buf = [0u8; 128];
        let mut w = CanonicalCborWriter::new(&mut buf);
        assert_eq!(w.write_head(8, 1), Err(CborError::InvalidMajorType(8)));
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
        assert_eq!(w.write_sorted_tstr_key(&mut prev_w, "aa"), Err(CborError::UnsortedOrDuplicateKey));
        assert_eq!(w.write_sorted_tstr_key(&mut prev_w, "ac"), Err(CborError::MapEntryCountMismatch { expected: 4, actual: 5 }));
        let written = w.try_finish().unwrap();

        let mut r = CanonicalCborReader::new(written);
        assert_eq!(r.expect_cbor_ld_tag_value(), Ok(CBOR_LD_TAG_COMPRESSED));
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

        // Also accept uncompressed tag 0x0500 and reject legacy 0x0600 or unclosed maps.
        let mut ubuf = [0u8; 32];
        let mut uw = CanonicalCborWriter::new(&mut ubuf);
        uw.write_cbor_ld_tag_uncompressed().unwrap();
        uw.write_map_len(1).unwrap();
        assert_eq!(uw.try_finish(), Err(CborError::UnclosedMap { remaining: 1 }));
        let mut ubuf2 = [0u8; 16];
        let mut uw2 = CanonicalCborWriter::new(&mut ubuf2);
        uw2.write_cbor_ld_tag_uncompressed().unwrap();
        assert_eq!(CanonicalCborReader::new(uw2.finish()).expect_cbor_ld_tag_value(), Ok(CBOR_LD_TAG_UNCOMPRESSED));
        let mut lbuf = [0u8; 16];
        let mut lw = CanonicalCborWriter::new(&mut lbuf);
        lw.write_tag(0x0600).unwrap();
        assert_eq!(
            CanonicalCborReader::new(lw.finish()).expect_cbor_ld_tag(),
            Err(CborError::TagMismatch { expected: 0x0501, got: 0x0600 })
        );
    }

    #[test]
    fn poseidon_mds_all_69_minors_nonzero_nums_rc_and_slope_compat() {
        let p = M31_PRIME as i64;
        let det3 = |m: &[[i64; 4]; 4]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
            - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
        let det = |sub: &[[i64; 4]; 4], k: usize| -> i64 {
            match k {
                1 => sub[0][0].rem_euclid(p),
                2 => (sub[0][0] * sub[1][1] - sub[0][1] * sub[1][0]).rem_euclid(p),
                3 => det3(sub).rem_euclid(p),
                _ => (0..4usize).fold(0i64, |acc, c| {
                    let mut m = [[0i64; 4]; 4];
                    for r in 1..4 { let mut mc = 0; for cc in 0..4 { if cc != c { m[r - 1][mc] = sub[r][cc]; mc += 1; } } }
                    acc + if c % 2 == 0 { sub[0][c] * det3(&m) } else { -sub[0][c] * det3(&m) }
                }).rem_euclid(p),
            }
        };
        let mut checked = 0usize;
        for mr in 1u8..16 {
            let k = mr.count_ones() as usize;
            for mc in 1u8..16 {
                if mc.count_ones() as usize != k { continue; }
                let (mut rs, mut cs, mut ri, mut ci) = ([0; 4], [0; 4], 0, 0);
                for b in 0..4 { if mr & (1 << b) != 0 { rs[ri] = b; ri += 1; } if mc & (1 << b) != 0 { cs[ci] = b; ci += 1; } }
                let mut sub = [[0i64; 4]; 4];
                for r in 0..k { for c in 0..k { sub[r][c] = MDS_4X4[rs[r]][cs[c]] as i64; } }
                assert_ne!(det(&sub, k), 0, "singular MDS minor mr={mr} mc={mc}");
                checked += 1;
            }
        }
        assert_eq!((checked, RLN_ZK_PROOF_LEN), (69, 96 + RLN_ZK_ROUNDS * 1_860));
        let (rc0, rcs, rc1) = rln_zk_circuit::nums_rc_arrays();
        let mut seen = [0u32; POSEIDON_TOTAL_ROUNDS * 12];
        let mut sc = 0usize;
        for (tag, table) in [(&b"qualia-vault/poseidon-m31/rc-c0/v1\0"[..], rc0), (&b"qualia-vault/poseidon-m31/rc-slope/v1\0"[..], rcs), (&b"qualia-vault/poseidon-m31/rc-c1/v1\0"[..], rc1)] {
            for (r, row) in table.iter().enumerate() {
                for (lane, &val) in row.iter().enumerate() {
                    let mut ctr = 0u8;
                    let w = loop {
                        let mut h = blake3::Hasher::new(); h.update(tag); h.update(&[r as u8, lane as u8, ctr]);
                        let d = h.finalize(); let b = d.as_bytes();
                        let cand = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) & M31_PRIME;
                        if cand > 0 && cand < M31_PRIME && !seen[..sc].contains(&cand) { break cand; }
                        ctr += 1;
                    };
                    assert_eq!(val, w); seen[sc] = w; sc += 1;
                }
            }
        }
        let msg = [0x5Au8; 32];
        let s_compat = evaluate_rln_share(0x1234_5678, 9, &msg);
        assert_eq!(s_compat, evaluate_rln_share_blinded(0x1234_5678, &[0u8; 32], 9, &msg).unwrap());
        assert_eq!(s_compat.y, m31_add(0x1234_5678, m31_mul(derive_slot_slope(0x1234_5678, 9), s_compat.x)));
    }
}
