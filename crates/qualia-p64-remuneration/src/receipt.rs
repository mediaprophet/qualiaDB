// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-prompt `3,496`-byte `ML-DSA-65` invocation receipts and `qualia-tax` settlement bridge.

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use qualia_tax::{
    evaluate_tr_2026_2_settlement, DoubleTaxAgreementRate, SemanticInstrumentSettlementPlan,
};
use qualia_vault::{ct_eq_32, encode_mldsa65_vk, LeU128, ML_DSA_65_SIG_LEN};

use crate::{ComputeWeightTier, RecoupmentPhase, RemunerationError};

/// Fixed FIPS 204 context string bound to every [`P64InvocationReceipt`] `ML-DSA-65` signature.
pub const P64_RECEIPT_MLDSA_CTX: &[u8] = b"qualia-p64-remuneration/invocation-receipt/v1";

/// Marks an invocation executed at zero monetary fee under an exempt credential.
pub const RECEIPT_FLAG_EXEMPT_ZERO_FEE: u16 = 1 << 0;
/// Marks a commercial invocation that straddled the Phase 1 -> Phase 2 recoupment boundary.
pub const RECEIPT_FLAG_CAP_STRADDLED: u16 = 1 << 1;
/// Marks a non-commercial civic, research, or educational exempt invocation.
pub const RECEIPT_FLAG_NON_COMMERCIAL_CIVIC: u16 = 1 << 2;
/// Bitmask of all defined receipt flags; unknown bits fail closed during sign/verify.
pub const RECEIPT_FLAG_KNOWN_MASK: u16 =
    RECEIPT_FLAG_EXEMPT_ZERO_FEE | RECEIPT_FLAG_CAP_STRADDLED | RECEIPT_FLAG_NON_COMMERCIAL_CIVIC;

/// Unsigned input fields used to construct and sign a [`P64InvocationReceipt`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct InvocationReceiptDraft {
    pub cartridge_sha256: [u8; 32],
    pub obligation_due: LeU128,
    pub pool_splits: [LeU128; 4],
    pub u_p64: u64,
    pub u_q42: u64,
    pub epoch: u64,
    pub nonce: u64,
    pub host_tier_id: u8,
    pub recoupment_phase: u8,
    pub flags: u16,
}

/// Axiom 5 zero-prompt, zero-implicit-padding `3,496`-byte `ML-DSA-65` invocation receipt.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct P64InvocationReceipt {
    pub cartridge_sha256: [u8; 32],
    pub issuer_pk_digest: [u8; 32],
    pub obligation_due: LeU128,
    pub pool_splits: [LeU128; 4],
    pub u_p64: u64,
    pub u_q42: u64,
    pub epoch: u64,
    pub nonce: u64,
    pub host_tier_id: u8,
    pub recoupment_phase: u8,
    pub flags: u16,
    pub reserved_pad: [u8; 4],
    pub mldsa_sig: [u8; ML_DSA_65_SIG_LEN],
    pub trailing_pad: [u8; 3],
}

impl P64InvocationReceipt {
    /// Computes the canonical zero-prompt BLAKE3 digest over all non-signature fields.
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-p64-remuneration/receipt-digest/v1\0");
        h.update(&self.cartridge_sha256);
        h.update(&self.issuer_pk_digest);
        h.update(&self.obligation_due.0);
        for s in &self.pool_splits {
            h.update(&s.0);
        }
        h.update(&self.u_p64.to_le_bytes());
        h.update(&self.u_q42.to_le_bytes());
        h.update(&self.epoch.to_le_bytes());
        h.update(&self.nonce.to_le_bytes());
        h.update(&[self.host_tier_id, self.recoupment_phase]);
        h.update(&self.flags.to_le_bytes());
        h.update(&self.reserved_pad);
        *h.finalize().as_bytes()
    }
}

/// Computes the canonical BLAKE3 digest of an encoded `ML-DSA-65` verifying key.
#[inline]
pub fn issuer_pk_digest_of(vk: &MlDsaVerifyingKey<MlDsa65>) -> [u8; 32] {
    *blake3::hash(&encode_mldsa65_vk(vk)).as_bytes()
}

fn validate_receipt_invariants(
    obligation_due: LeU128,
    pool_splits: &[LeU128; 4],
    host_tier_id: u8,
    recoupment_phase: u8,
    flags: u16,
) -> Result<(), RemunerationError> {
    if (flags & !RECEIPT_FLAG_KNOWN_MASK) != 0 {
        return Err(RemunerationError::InvalidReceiptFlags);
    }
    if ComputeWeightTier::from_u8(host_tier_id).is_none() {
        return Err(RemunerationError::InvalidComputeTier);
    }
    if RecoupmentPhase::from_u8(recoupment_phase).is_none() {
        return Err(RemunerationError::InvalidRecoupmentPhase);
    }
    let mut sum = LeU128::ZERO;
    for s in pool_splits {
        sum = sum.checked_add(*s).ok_or(RemunerationError::ArithmeticOverflow)?;
    }
    if sum != obligation_due {
        return Err(RemunerationError::PoolConservationMismatch);
    }
    let exempt_mask = RECEIPT_FLAG_EXEMPT_ZERO_FEE | RECEIPT_FLAG_NON_COMMERCIAL_CIVIC;
    if (flags & exempt_mask) != 0
        && (obligation_due != LeU128::ZERO || pool_splits.iter().any(|s| *s != LeU128::ZERO))
    {
        return Err(RemunerationError::ExemptFeeViolation);
    }
    Ok(())
}

/// Deterministically signs a zero-prompt [`P64InvocationReceipt`] with FIPS 204 `ML-DSA-65`.
pub fn sign_invocation_receipt(
    draft: &InvocationReceiptDraft,
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<P64InvocationReceipt, RemunerationError> {
    validate_receipt_invariants(
        draft.obligation_due,
        &draft.pool_splits,
        draft.host_tier_id,
        draft.recoupment_phase,
        draft.flags,
    )?;
    let mut receipt = P64InvocationReceipt {
        cartridge_sha256: draft.cartridge_sha256,
        issuer_pk_digest: issuer_pk_digest_of(&issuer_sk.verifying_key()),
        obligation_due: draft.obligation_due,
        pool_splits: draft.pool_splits,
        u_p64: draft.u_p64,
        u_q42: draft.u_q42,
        epoch: draft.epoch,
        nonce: draft.nonce,
        host_tier_id: draft.host_tier_id,
        recoupment_phase: draft.recoupment_phase,
        flags: draft.flags,
        reserved_pad: [0u8; 4],
        mldsa_sig: [0u8; ML_DSA_65_SIG_LEN],
        trailing_pad: [0u8; 3],
    };
    let sig = issuer_sk
        .sign_deterministic(&receipt.signing_digest(), P64_RECEIPT_MLDSA_CTX)
        .map_err(|_| RemunerationError::InvalidMlDsaSignature)?;
    receipt.mldsa_sig.copy_from_slice(sig.encode().as_slice());
    Ok(receipt)
}

/// Verifies padding, pinned issuer identity, pool conservation, zero-fee invariant, and `ML-DSA-65`.
pub fn verify_invocation_receipt_pinned(
    receipt: &P64InvocationReceipt,
    pinned_issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
    pinned_issuer_pk_digest: &[u8; 32],
) -> Result<(), RemunerationError> {
    if receipt.reserved_pad != [0u8; 4] || receipt.trailing_pad != [0u8; 3] {
        return Err(RemunerationError::NonZeroPadding);
    }
    let vk_digest = issuer_pk_digest_of(pinned_issuer_vk);
    if !ct_eq_32(&vk_digest, pinned_issuer_pk_digest)
        || !ct_eq_32(&receipt.issuer_pk_digest, pinned_issuer_pk_digest)
    {
        return Err(RemunerationError::UntrustedReceiptIssuer);
    }
    validate_receipt_invariants(
        receipt.obligation_due,
        &receipt.pool_splits,
        receipt.host_tier_id,
        receipt.recoupment_phase,
        receipt.flags,
    )?;
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(receipt.mldsa_sig.as_slice())
        .map_err(|_| RemunerationError::InvalidMlDsaSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig)
        .ok_or(RemunerationError::InvalidMlDsaSignature)?;
    if !pinned_issuer_vk.verify_with_context(&receipt.signing_digest(), P64_RECEIPT_MLDSA_CTX, &sig) {
        return Err(RemunerationError::InvalidMlDsaSignature);
    }
    Ok(())
}

/// Bridges a [`P64InvocationReceipt`] into a `qualia-tax` settlement plan, isolating IP recoupment
/// shares (`pool_splits[0..3]`) from the non-royalty compute forge share (`pool_splits[3]`).
///
/// Note: this helper does not verify the receipt's `ML-DSA-65` signature; callers handling
/// untrusted receipts should use [`to_settlement_tax_plan_verified`].
pub fn to_settlement_tax_plan(
    receipt: &P64InvocationReceipt,
    dta: &DoubleTaxAgreementRate,
    b2b_reverse_charge: bool,
) -> Result<SemanticInstrumentSettlementPlan, RemunerationError> {
    if receipt.reserved_pad != [0u8; 4] || receipt.trailing_pad != [0u8; 3] {
        return Err(RemunerationError::NonZeroPadding);
    }
    validate_receipt_invariants(
        receipt.obligation_due,
        &receipt.pool_splits,
        receipt.host_tier_id,
        receipt.recoupment_phase,
        receipt.flags,
    )?;
    let ip_recoupment = receipt.pool_splits[0]
        .checked_add(receipt.pool_splits[1])
        .and_then(|v| v.checked_add(receipt.pool_splits[2]))
        .ok_or(RemunerationError::ArithmeticOverflow)?;
    Ok(evaluate_tr_2026_2_settlement(
        ip_recoupment,
        receipt.pool_splits[3],
        dta,
        b2b_reverse_charge,
        receipt.cartridge_sha256,
        receipt.epoch,
    ))
}

/// Verifies `receipt` against a caller-pinned `(vk, pk_digest)` with `ML-DSA-65` before bridging
/// into a `qualia-tax` settlement plan.
pub fn to_settlement_tax_plan_verified(
    receipt: &P64InvocationReceipt,
    pinned_issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
    pinned_issuer_pk_digest: &[u8; 32],
    dta: &DoubleTaxAgreementRate,
    b2b_reverse_charge: bool,
) -> Result<SemanticInstrumentSettlementPlan, RemunerationError> {
    verify_invocation_receipt_pinned(receipt, pinned_issuer_vk, pinned_issuer_pk_digest)?;
    to_settlement_tax_plan(receipt, dta, b2b_reverse_charge)
}

const _: () = {
    assert!(size_of::<P64InvocationReceipt>() == 3_496 && align_of::<P64InvocationReceipt>() == 8);
    assert!(offset_of!(P64InvocationReceipt, cartridge_sha256) == 0);
    assert!(offset_of!(P64InvocationReceipt, issuer_pk_digest) == 32);
    assert!(offset_of!(P64InvocationReceipt, obligation_due) == 64);
    assert!(offset_of!(P64InvocationReceipt, pool_splits) == 80);
    assert!(offset_of!(P64InvocationReceipt, u_p64) == 144);
    assert!(offset_of!(P64InvocationReceipt, u_q42) == 152);
    assert!(offset_of!(P64InvocationReceipt, epoch) == 160);
    assert!(offset_of!(P64InvocationReceipt, nonce) == 168);
    assert!(offset_of!(P64InvocationReceipt, host_tier_id) == 176);
    assert!(offset_of!(P64InvocationReceipt, recoupment_phase) == 177);
    assert!(offset_of!(P64InvocationReceipt, flags) == 178);
    assert!(offset_of!(P64InvocationReceipt, reserved_pad) == 180);
    assert!(offset_of!(P64InvocationReceipt, mldsa_sig) == 184);
    assert!(offset_of!(P64InvocationReceipt, trailing_pad) == 3_493);
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        compute_u_p64, compute_u_q42, evaluate_agent_obligation, split_four_class_pool,
        CartridgeLedgerConfig, CartridgeRecoupmentLedger, ContributionPoolWeights,
        P64AgentObligationClass, Q42LineageUsage, Q42LineageWeights, SpecialistActivationSpan,
    };
    use qualia_license::{BlindedHumanitarianCredential, LicenseCallerClass};
    use qualia_tax::JurisdictionalVerdict;
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    fn test_draft(obligation: u64, splits: [u64; 4], flags: u16) -> InvocationReceiptDraft {
        InvocationReceiptDraft {
            cartridge_sha256: [0xA1u8; 32], obligation_due: LeU128::from_u64(obligation),
            pool_splits: splits.map(LeU128::from_u64), u_p64: 320, u_q42: 80,
            epoch: 1_800_000_000, nonce: 7, host_tier_id: ComputeWeightTier::Mid4b12b.as_u8(),
            recoupment_phase: RecoupmentPhase::ActiveRecoupment.as_u8(), flags,
        }
    }

    #[test]
    fn receipt_pinned_verification_and_tamper_rejections() {
        let (sk, vk) = VaultMasterSeed::from_bytes([0x21u8; 32])
            .derive_mldsa65_keypair(VaultBranch::CommercialContracts, 1, b"p64");
        let pin = issuer_pk_digest_of(&vk);
        let (_, rogue_vk) = VaultMasterSeed::from_bytes([0x99u8; 32])
            .derive_mldsa65_keypair(VaultBranch::CommercialContracts, 0, b"rogue");
        let rogue_pin = issuer_pk_digest_of(&rogue_vk);

        let receipt = sign_invocation_receipt(&test_draft(100_000, [40_000, 20_000, 15_000, 25_000], 0), &sk).unwrap();
        verify_invocation_receipt_pinned(&receipt, &vk, &pin).unwrap();
        assert_eq!(verify_invocation_receipt_pinned(&receipt, &rogue_vk, &rogue_pin), Err(RemunerationError::UntrustedReceiptIssuer));
        assert_eq!(verify_invocation_receipt_pinned(&receipt, &rogue_vk, &pin), Err(RemunerationError::UntrustedReceiptIssuer));
        assert_eq!(verify_invocation_receipt_pinned(&receipt, &vk, &rogue_pin), Err(RemunerationError::UntrustedReceiptIssuer));

        let mut bad_pad = receipt; bad_pad.reserved_pad[0] = 1;
        assert_eq!(verify_invocation_receipt_pinned(&bad_pad, &vk, &pin), Err(RemunerationError::NonZeroPadding));
        let mut bad_tail = receipt; bad_tail.trailing_pad[2] = 1;
        assert_eq!(verify_invocation_receipt_pinned(&bad_tail, &vk, &pin), Err(RemunerationError::NonZeroPadding));
        let mut bad_flags = receipt; bad_flags.flags = 1 << 15;
        assert_eq!(verify_invocation_receipt_pinned(&bad_flags, &vk, &pin), Err(RemunerationError::InvalidReceiptFlags));
        let mut bad_sum = receipt; bad_sum.obligation_due = LeU128::from_u64(100_001);
        assert_eq!(verify_invocation_receipt_pinned(&bad_sum, &vk, &pin), Err(RemunerationError::PoolConservationMismatch));
        let mut bad_bal = receipt; bad_bal.obligation_due = LeU128::from_u64(100_001); bad_bal.pool_splits[0] = LeU128::from_u64(40_001);
        assert_eq!(verify_invocation_receipt_pinned(&bad_bal, &vk, &pin), Err(RemunerationError::InvalidMlDsaSignature));
        let mut bad_sig = receipt; bad_sig.mldsa_sig[12] ^= 0x40;
        assert_eq!(verify_invocation_receipt_pinned(&bad_sig, &vk, &pin), Err(RemunerationError::InvalidMlDsaSignature));
        assert_eq!(sign_invocation_receipt(&test_draft(10, [10, 0, 0, 0], RECEIPT_FLAG_EXEMPT_ZERO_FEE), &sk), Err(RemunerationError::ExemptFeeViolation));
        assert_eq!(sign_invocation_receipt(&test_draft(10, [10, 0, 0, 0], RECEIPT_FLAG_NON_COMMERCIAL_CIVIC), &sk), Err(RemunerationError::ExemptFeeViolation));
    }

    #[test]
    fn tax_bridge_isolates_ip_vs_compute_and_end_to_end_flow() {
        let (sk, vk) = VaultMasterSeed::from_bytes([0x33u8; 32])
            .derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 2, b"p64");
        let pin = issuer_pk_digest_of(&vk);
        let cred = BlindedHumanitarianCredential::sign(
            LicenseCallerClass::HumanitarianCommons, [0x44u8; 32], 100, 2_000_000_000, [0x55u8; 32], &sk,
        ).unwrap();
        let ex_dec = evaluate_agent_obligation(
            P64AgentObligationClass::NonCommercialCivicResearchEdu, Some(&cred), &[pin], 1_800_000_000, LeU128::from_u64(99_999),
        ).unwrap();
        let ex_receipt = sign_invocation_receipt(&test_draft(0, [0, 0, 0, 0], ex_dec.receipt_flags), &sk).unwrap();
        verify_invocation_receipt_pinned(&ex_receipt, &vk, &pin).unwrap();

        let dta = DoubleTaxAgreementRate {
            source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1_000,
            non_royalty_rwt_bps: 0, indirect_tax_b2c_bps: 1_000, has_treaty: true,
        };
        let ex_plan = to_settlement_tax_plan(&ex_receipt, &dta, false).unwrap();
        assert_eq!((ex_plan.verdict, ex_plan.net_principal_micro_units, ex_plan.non_royalty_carriage_units, ex_plan.tax_escrow_withholding_units),
            (JurisdictionalVerdict::Permitted, LeU128::ZERO, LeU128::ZERO, LeU128::ZERO));

        let u_p64 = compute_u_p64(&[SpecialistActivationSpan { tokens_or_cues: 50, alpha_bps: 10_000, tier: ComputeWeightTier::Mid4b12b }]).unwrap();
        let u_q42 = compute_u_q42(
            &Q42LineageUsage { nquins_resolved: 100, n3_rules_fired: 50, hmc_media_uris_cited: 0 },
            &Q42LineageWeights { nquin_weight: 1, n3_rule_weight: 2, hmc_media_uri_weight: 5 },
        ).unwrap();
        assert_eq!((u_p64, u_q42), (800, 200));

        let mut ledger: CartridgeRecoupmentLedger<4, 2> = CartridgeRecoupmentLedger::new(CartridgeLedgerConfig {
            cartridge_sha256: [0xA1u8; 32], initial_host_backbone_sha256: [0x10u8; 32], recoupment_cap_units: 5_000,
            thermodynamic_and_effort_floor_per_unit: LeU128::from_u64(100), commons_maintenance_rate_per_unit: LeU128::from_u64(10),
        }).unwrap();
        let acct = ledger.record_commercial_invocation([0xB1u8; 32], 1, u_p64, u_q42, LeU128::from_u64(100)).unwrap();
        let weights = ContributionPoolWeights::new(4_000, 2_000, 1_500, 2_500).unwrap();
        let splits = split_four_class_pool(acct.total_fee, &weights).unwrap();
        assert_eq!(splits.map(LeU128::to_u128), [40_000, 20_000, 15_000, 25_000]);

        let comm_receipt = sign_invocation_receipt(&InvocationReceiptDraft {
            cartridge_sha256: [0xA1u8; 32], obligation_due: acct.total_fee, pool_splits: splits,
            u_p64, u_q42, epoch: 1_800_000_000, nonce: 1, host_tier_id: ComputeWeightTier::Mid4b12b.as_u8(),
            recoupment_phase: acct.phase_after.as_u8(), flags: acct.receipt_flags,
        }, &sk).unwrap();
        verify_invocation_receipt_pinned(&comm_receipt, &vk, &pin).unwrap();

        let b2c = to_settlement_tax_plan(&comm_receipt, &dta, false).unwrap();
        assert_eq!((b2c.verdict, b2c.net_principal_micro_units.to_u128(), b2c.non_royalty_carriage_units.to_u128(),
                    b2c.tax_escrow_withholding_units.to_u128(), b2c.tax_escrow_indirect_units.to_u128()),
            (JurisdictionalVerdict::Permitted, 67_500, 25_000, 7_500, 10_000));
        assert_eq!(b2c.net_principal_micro_units.checked_add(b2c.non_royalty_carriage_units).unwrap().checked_add(b2c.tax_escrow_withholding_units).unwrap(), comm_receipt.obligation_due);
        assert_eq!(to_settlement_tax_plan(&comm_receipt, &dta, true).unwrap().tax_escrow_indirect_units, LeU128::ZERO);
    }

    #[test]
    fn verified_tax_plan_checks_mldsa65_and_issuer_pin() {
        let (sk, vk) = VaultMasterSeed::from_bytes([0x61u8; 32])
            .derive_mldsa65_keypair(VaultBranch::CommercialContracts, 3, b"p64-tax");
        let pin = issuer_pk_digest_of(&vk);
        let (_, rogue_vk) = VaultMasterSeed::from_bytes([0x62u8; 32])
            .derive_mldsa65_keypair(VaultBranch::CommercialContracts, 3, b"rogue-tax");
        let rogue_pin = issuer_pk_digest_of(&rogue_vk);
        let dta = DoubleTaxAgreementRate {
            source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1_000,
            non_royalty_rwt_bps: 0, indirect_tax_b2c_bps: 1_000, has_treaty: true,
        };
        let receipt = sign_invocation_receipt(&test_draft(100_000, [40_000, 20_000, 15_000, 25_000], 0), &sk).unwrap();
        let verified = to_settlement_tax_plan_verified(&receipt, &vk, &pin, &dta, false).unwrap();
        assert_eq!(verified, to_settlement_tax_plan(&receipt, &dta, false).unwrap());
        assert_eq!(to_settlement_tax_plan_verified(&receipt, &rogue_vk, &rogue_pin, &dta, false), Err(RemunerationError::UntrustedReceiptIssuer));
        assert_eq!(to_settlement_tax_plan_verified(&receipt, &vk, &rogue_pin, &dta, false), Err(RemunerationError::UntrustedReceiptIssuer));
        let mut forged = receipt; forged.mldsa_sig[0] ^= 0x80;
        assert_eq!(to_settlement_tax_plan_verified(&forged, &vk, &pin, &dta, false), Err(RemunerationError::InvalidMlDsaSignature));
        let mut rebalanced = receipt;
        rebalanced.pool_splits[0] = LeU128::from_u64(39_000);
        rebalanced.pool_splits[3] = LeU128::from_u64(26_000);
        assert_eq!(to_settlement_tax_plan_verified(&rebalanced, &vk, &pin, &dta, false), Err(RemunerationError::InvalidMlDsaSignature));
    }
}
