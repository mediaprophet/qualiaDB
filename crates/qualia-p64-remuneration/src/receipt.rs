// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-prompt `3,496`-byte `ML-DSA-65` invocation receipts, sunset threshold-certificate
//! enforcement, live ledger binding, and verified `qualia-tax` settlement bridge.

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{
    EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature,
    VerifyingKey as MlDsaVerifyingKey,
};
use qualia_license::{
    sunset_subject_digest, verify_threshold_certificate, ThresholdRecoupmentCertificate,
};
use qualia_tax::{
    evaluate_tr_2026_2_settlement, DoubleTaxAgreementRate, SemanticInstrumentSettlementPlan,
};
use qualia_vault::{ct_eq_32, encode_mldsa65_vk, LeU128, ML_DSA_65_SIG_LEN};

use crate::{
    split_four_class_pool, CartridgeRecoupmentLedger, ComputeWeightTier, ContributionPoolWeights,
    InvocationAccountingResult, RecoupmentPhase, RemunerationError,
};

/// Fixed FIPS 204 context string bound to every [`P64InvocationReceipt`] `ML-DSA-65` signature.
pub const P64_RECEIPT_MLDSA_CTX: &[u8] = b"qualia-p64-remuneration/invocation-receipt/v1";

/// Marks an invocation executed at zero monetary fee under an exempt credential.
pub const RECEIPT_FLAG_EXEMPT_ZERO_FEE: u16 = 1 << 0;
/// Alias matching the humanitarian zero-fee receipt flag name.
pub const RECEIPT_FLAG_HUMANITARIAN_ZERO_FEE: u16 = RECEIPT_FLAG_EXEMPT_ZERO_FEE;
/// Marks a commercial invocation that straddled the Phase 1 -> Phase 2 recoupment boundary.
pub const RECEIPT_FLAG_CAP_STRADDLED: u16 = 1 << 1;
/// Marks a non-commercial civic, research, or educational exempt invocation.
pub const RECEIPT_FLAG_NON_COMMERCIAL_CIVIC: u16 = 1 << 2;
/// Marks a receipt claiming permanent recoupment sunset (requires verified `ThresholdRecoupmentCertificate`).
pub const RECEIPT_FLAG_RECOUPED_SUNSET: u16 = 1 << 3;
/// Bitmask of all defined receipt flags; unknown bits fail closed during sign/verify.
pub const RECEIPT_FLAG_KNOWN_MASK: u16 = RECEIPT_FLAG_EXEMPT_ZERO_FEE
    | RECEIPT_FLAG_CAP_STRADDLED
    | RECEIPT_FLAG_NON_COMMERCIAL_CIVIC
    | RECEIPT_FLAG_RECOUPED_SUNSET;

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

#[allow(clippy::too_many_arguments)]
fn validate_receipt_invariants(
    cartridge_sha256: &[u8; 32],
    nonce: u64,
    u_p64: u64,
    u_q42: u64,
    obligation_due: LeU128,
    pool_splits: &[LeU128; 4],
    host_tier_id: u8,
    recoupment_phase: u8,
    flags: u16,
    allow_sunset_flag: bool,
) -> Result<(), RemunerationError> {
    if *cartridge_sha256 == [0u8; 32] {
        return Err(RemunerationError::InvalidCartridgeDigest);
    }
    if nonce == 0 {
        return Err(RemunerationError::ZeroNonce);
    }
    if (flags & !RECEIPT_FLAG_KNOWN_MASK) != 0 {
        return Err(RemunerationError::InvalidReceiptFlags);
    }
    if ComputeWeightTier::from_u8(host_tier_id).is_none() {
        return Err(RemunerationError::InvalidComputeTier);
    }
    let phase = RecoupmentPhase::from_u8(recoupment_phase)
        .ok_or(RemunerationError::InvalidRecoupmentPhase)?;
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
    if (flags & RECEIPT_FLAG_NON_COMMERCIAL_CIVIC) != 0
        && (flags & RECEIPT_FLAG_EXEMPT_ZERO_FEE) == 0
    {
        return Err(RemunerationError::InvalidReceiptFlags);
    }
    if (flags & RECEIPT_FLAG_CAP_STRADDLED) != 0
        && ((flags & exempt_mask) != 0
            || phase != RecoupmentPhase::CommonsMaintenance
            || (u_p64 == 0 && u_q42 == 0))
    {
        return Err(RemunerationError::InvalidReceiptFlags);
    }
    if (flags & RECEIPT_FLAG_RECOUPED_SUNSET) != 0 {
        if phase != RecoupmentPhase::CommonsMaintenance {
            return Err(RemunerationError::InvalidReceiptFlags);
        }
        if !allow_sunset_flag {
            return Err(RemunerationError::MissingThresholdCertificate);
        }
    }
    Ok(())
}

fn verify_sunset_cert_for_receipt(
    cartridge_sha256: &[u8; 32],
    sunset_cert: &ThresholdRecoupmentCertificate<'_>,
    expected_cap_micro_units: LeU128,
    min_finality_epoch: u64,
    max_finality_epoch: u64,
    trusted_quorum_pk_digests: &[[u8; 32]],
) -> Result<(), RemunerationError> {
    let expected_subject = sunset_subject_digest(
        cartridge_sha256,
        expected_cap_micro_units,
        &sunset_cert.final_vertex_id,
    );
    verify_threshold_certificate(
        sunset_cert,
        cartridge_sha256,
        &expected_subject,
        min_finality_epoch,
        max_finality_epoch,
        trusted_quorum_pk_digests,
    )
    .map(|_| ())
    .map_err(|_| RemunerationError::InvalidThresholdCertificate)
}

fn sign_validated_draft(
    draft: &InvocationReceiptDraft,
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<P64InvocationReceipt, RemunerationError> {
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

/// Deterministically signs a zero-prompt [`P64InvocationReceipt`] with FIPS 204 `ML-DSA-65`.
/// Rejects `RECEIPT_FLAG_RECOUPED_SUNSET` without a verified `ThresholdRecoupmentCertificate`.
pub fn sign_invocation_receipt(
    draft: &InvocationReceiptDraft,
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<P64InvocationReceipt, RemunerationError> {
    validate_receipt_invariants(
        &draft.cartridge_sha256, draft.nonce, draft.u_p64, draft.u_q42, draft.obligation_due,
        &draft.pool_splits, draft.host_tier_id, draft.recoupment_phase, draft.flags, false,
    )?;
    sign_validated_draft(draft, issuer_sk)
}

/// Signs a receipt after verifying a `qualia-snow` `ThresholdRecoupmentCertificate` when
/// `RECEIPT_FLAG_RECOUPED_SUNSET` is set.
#[allow(clippy::too_many_arguments)]
pub fn sign_invocation_receipt_with_sunset(
    draft: &InvocationReceiptDraft,
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
    sunset_cert: &ThresholdRecoupmentCertificate<'_>,
    expected_cap_micro_units: LeU128,
    min_finality_epoch: u64,
    max_finality_epoch: u64,
    trusted_quorum_pk_digests: &[[u8; 32]],
) -> Result<P64InvocationReceipt, RemunerationError> {
    validate_receipt_invariants(
        &draft.cartridge_sha256, draft.nonce, draft.u_p64, draft.u_q42, draft.obligation_due,
        &draft.pool_splits, draft.host_tier_id, draft.recoupment_phase, draft.flags, true,
    )?;
    if (draft.flags & RECEIPT_FLAG_RECOUPED_SUNSET) != 0 {
        verify_sunset_cert_for_receipt(
            &draft.cartridge_sha256, sunset_cert, expected_cap_micro_units,
            min_finality_epoch, max_finality_epoch, trusted_quorum_pk_digests,
        )?;
    }
    sign_validated_draft(draft, issuer_sk)
}

/// Binds every signed receipt field directly to live [`CartridgeRecoupmentLedger`] state.
#[allow(clippy::too_many_arguments)]
pub fn sign_invocation_receipt_from_ledger<const MAX_SESSIONS: usize, const MAX_REFORGES: usize>(
    ledger: &CartridgeRecoupmentLedger<MAX_SESSIONS, MAX_REFORGES>,
    accounting: &InvocationAccountingResult,
    pool_weights: &ContributionPoolWeights,
    session_id: [u8; 32],
    u_p64: u64,
    u_q42: u64,
    epoch: u64,
    host_tier: ComputeWeightTier,
    issuer_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<P64InvocationReceipt, RemunerationError> {
    let last = ledger.last_invocation().ok_or(RemunerationError::LedgerStateMismatch)?;
    let recorded_nonce = ledger.session_nonce(&session_id).ok_or(RemunerationError::UnknownSession)?;
    if recorded_nonce == 0 {
        return Err(RemunerationError::ZeroNonce);
    }
    let pw = ledger.pool_weights_bps();
    if pool_weights.knowledge_custodianship_bps != u32::from(pw[0])
        || pool_weights.empirical_field_sensor_bps != u32::from(pw[1])
        || pool_weights.vital_epistemic_attestation_bps != u32::from(pw[2])
        || pool_weights.thermodynamic_compute_forge_bps != u32::from(pw[3])
        || host_tier != ledger.host_tier()
    {
        return Err(RemunerationError::CharterMismatch);
    }
    if epoch < ledger.active_epoch() {
        return Err(RemunerationError::NonMonotonicEpoch);
    }
    if !ct_eq_32(&last.session_id, &session_id)
        || last.sequence_nonce != recorded_nonce
        || last.u_p64 != u_p64
        || last.u_q42 != u_q42
        || last.accounting != *accounting
        || ledger.phase() != accounting.phase_after
    {
        return Err(RemunerationError::LedgerStateMismatch);
    }
    let splits = split_four_class_pool(accounting.total_fee, pool_weights)?;
    let draft = InvocationReceiptDraft {
        cartridge_sha256: *ledger.cartridge_sha256(),
        obligation_due: accounting.total_fee,
        pool_splits: splits,
        u_p64,
        u_q42,
        epoch,
        nonce: recorded_nonce,
        host_tier_id: host_tier.as_u8(),
        recoupment_phase: ledger.phase().as_u8(),
        flags: accounting.receipt_flags,
    };
    sign_invocation_receipt(&draft, issuer_sk)
}

fn verify_receipt_inner(
    receipt: &P64InvocationReceipt,
    pinned_issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
    pinned_issuer_pk_digest: &[u8; 32],
    allow_sunset_flag: bool,
) -> Result<(), RemunerationError> {
    if receipt.reserved_pad != [0u8; 4] || receipt.trailing_pad != [0u8; 3] {
        return Err(RemunerationError::NonZeroPadding);
    }
    let vk_digest = issuer_pk_digest_of(pinned_issuer_vk);
    if ct_eq_32(pinned_issuer_pk_digest, &[0u8; 32])
        || !ct_eq_32(&vk_digest, pinned_issuer_pk_digest)
        || !ct_eq_32(&receipt.issuer_pk_digest, pinned_issuer_pk_digest)
    {
        return Err(RemunerationError::UntrustedReceiptIssuer);
    }
    validate_receipt_invariants(
        &receipt.cartridge_sha256, receipt.nonce, receipt.u_p64, receipt.u_q42,
        receipt.obligation_due, &receipt.pool_splits, receipt.host_tier_id,
        receipt.recoupment_phase, receipt.flags, allow_sunset_flag,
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

/// Verifies padding, pinned issuer identity, invariants, and `ML-DSA-65` signature.
pub fn verify_invocation_receipt_pinned(
    receipt: &P64InvocationReceipt,
    pinned_issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
    pinned_issuer_pk_digest: &[u8; 32],
) -> Result<(), RemunerationError> {
    verify_receipt_inner(receipt, pinned_issuer_vk, pinned_issuer_pk_digest, false)
}

/// Verifies a pinned receipt including `ThresholdRecoupmentCertificate` proof when
/// `RECEIPT_FLAG_RECOUPED_SUNSET` is set.
#[allow(clippy::too_many_arguments)]
pub fn verify_invocation_receipt_pinned_with_sunset(
    receipt: &P64InvocationReceipt,
    pinned_issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
    pinned_issuer_pk_digest: &[u8; 32],
    sunset_cert: &ThresholdRecoupmentCertificate<'_>,
    expected_cap_micro_units: LeU128,
    min_finality_epoch: u64,
    max_finality_epoch: u64,
    trusted_quorum_pk_digests: &[[u8; 32]],
) -> Result<(), RemunerationError> {
    verify_receipt_inner(receipt, pinned_issuer_vk, pinned_issuer_pk_digest, true)?;
    if (receipt.flags & RECEIPT_FLAG_RECOUPED_SUNSET) != 0 {
        verify_sunset_cert_for_receipt(
            &receipt.cartridge_sha256, sunset_cert, expected_cap_micro_units,
            min_finality_epoch, max_finality_epoch, trusted_quorum_pk_digests,
        )?;
    }
    Ok(())
}

/// Bridges a verified [`P64InvocationReceipt`] into a `qualia-tax` settlement plan, isolating
/// IP recoupment shares (`pool_splits[0..3]`) from the non-royalty compute forge share (`pool_splits[3]`).
fn build_settlement_tax_plan_inner(
    receipt: &P64InvocationReceipt,
    dta: &DoubleTaxAgreementRate,
    b2b_reverse_charge: bool,
) -> Result<SemanticInstrumentSettlementPlan, RemunerationError> {
    if receipt.reserved_pad != [0u8; 4] || receipt.trailing_pad != [0u8; 3] {
        return Err(RemunerationError::NonZeroPadding);
    }
    validate_receipt_invariants(
        &receipt.cartridge_sha256, receipt.nonce, receipt.u_p64, receipt.u_q42,
        receipt.obligation_due, &receipt.pool_splits, receipt.host_tier_id,
        receipt.recoupment_phase, receipt.flags, false,
    )?;
    let ip_recoupment = receipt.pool_splits[0]
        .checked_add(receipt.pool_splits[1])
        .and_then(|v| v.checked_add(receipt.pool_splits[2]))
        .ok_or(RemunerationError::ArithmeticOverflow)?;
    evaluate_tr_2026_2_settlement(
        ip_recoupment, receipt.pool_splits[3], dta, b2b_reverse_charge,
        receipt.cartridge_sha256, receipt.epoch,
    )
    .map_err(RemunerationError::TaxEvaluation)
}

/// Verifies `receipt` against `pinned_issuer_vk` and non-empty `trusted_issuer_pk_digests`
/// with `ML-DSA-65` before bridging into a `qualia-tax` settlement plan.
pub fn to_settlement_tax_plan_verified(
    receipt: &P64InvocationReceipt,
    pinned_issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
    trusted_issuer_pk_digests: &[[u8; 32]],
    dta: &DoubleTaxAgreementRate,
    b2b_reverse_charge: bool,
) -> Result<SemanticInstrumentSettlementPlan, RemunerationError> {
    let vk_digest = issuer_pk_digest_of(pinned_issuer_vk);
    let mut trusted = false;
    for p in trusted_issuer_pk_digests {
        trusted |= !ct_eq_32(p, &[0u8; 32]) && ct_eq_32(&vk_digest, p);
    }
    if trusted_issuer_pk_digests.is_empty() || !trusted {
        return Err(RemunerationError::UntrustedReceiptIssuer);
    }
    verify_invocation_receipt_pinned(receipt, pinned_issuer_vk, &vk_digest)?;
    build_settlement_tax_plan_inner(receipt, dta, b2b_reverse_charge)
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
#[path = "receipt_tests.rs"]
mod tests;
