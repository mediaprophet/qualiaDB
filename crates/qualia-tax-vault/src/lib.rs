// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Branch 4 statutory fiscal escrow vault, `QL42` Lokad anchors, replay-protected
//! pre-remittance adjustments, co-signed ITC offsets, and `FiscalSeal` bindings.

#![no_std]
#![forbid(unsafe_code)]

pub mod seal;

use core::mem::{align_of, offset_of, size_of};
use hmc_kit::HmcError;
use ml_dsa::{EncodedSignature, MlDsa65, Signature as MlDsaSignature};
use qualia_tax::{DualLegBrokerTaxResult, JurisdictionalVerdict, SemanticInstrumentSettlementPlan};
use qualia_token_media::AnchorError;
use qualia_vault::{
    compute_70_20_10_split_u128, ct_eq_32, decode_mldsa65_vk, CborError, LeU128,
    SettlementRailMode, VaultBranch, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

pub use seal::{
    build_fiscal_seal_tier_a_10d, decode_and_verify_fiscal_cert_cbor, encode_fiscal_cert_cbor, mint_fiscal_seal_hmc,
    seal_state_from_escrow, verify_fiscal_seal_hmc, verify_fiscal_seal_transition, FiscalCertificate,
    FiscalSealMintInput, FiscalSealState, VerifiedFiscalSeal, FISCAL_CERT_CBOR_MAX_BYTES, FISCAL_CERT_CONTEXT_IRI,
    FISCAL_CERT_KEY_COUNT, FISCAL_CERT_SCHEMA_KEYS, FISCAL_CERT_TYPE_IRI,
};

pub const QL42_OP_RETURN_LEN: usize = 83;
pub const QL42_LOKAD_MAGIC: [u8; 4] = *b"QL42";
pub const MAX_PINNED_ENDPOINTS: usize = 16;
pub const MAX_PINNED_ITC_SIGNERS: usize = 16;
pub const CTX_BRANCH4_ITC_OFFSET: &[u8] = b"qualia-tax-vault/branch4-itc-offset/v1";
pub const SPLIT_FLAG_CONSERVED_70_20_10: u32 = 1 << 0;
pub const SPLIT_FLAG_EXEMPT_ZERO_RWT: u32 = 1 << 1;
pub const SPLIT_FLAG_DUAL_LEG_BROKERED: u32 = 1 << 2;
pub const SPLIT_KNOWN_FLAGS_MASK: u32 = SPLIT_FLAG_CONSERVED_70_20_10 | SPLIT_FLAG_EXEMPT_ZERO_RWT | SPLIT_FLAG_DUAL_LEG_BROKERED;
pub const ESCROW_FLAG_BRANCH4_LOCKED: u8 = 1 << 0;
pub const ESCROW_FLAG_ITC_OFFSET_SETTLED: u8 = 1 << 1;
pub const ESCROW_FLAG_PLAN_EXEMPT: u8 = 1 << 2;
pub const ESCROW_FLAG_DUAL_LEG_BROKERED: u8 = 1 << 3;
pub const ESCROW_KNOWN_FLAGS_MASK: u8 = 0x0F;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TaxVaultError {
    InvalidVaultBranch, VerdictNotPermitted, NonZeroPadding, InvalidFlags,
    InvalidRailMode, InvalidEscrowState, InvalidEndpoint, UnpinnedRemittanceEndpoint,
    EndpointMismatch, DuplicatePlan, PlanNotFound, VaultFull, PinTableFull,
    ArithmeticOverflow, ConservationMismatch, AlreadyRemitted, ExemptEscrowLocked,
    ZeroAdjustmentAmount, InvalidAdjustmentId, DuplicateAdjustmentReplay, ReplayRingFull, RefundExceedsEscrowed,
    InvalidEpoch, DuplicateItcCosigner, UntrustedItcCosigner, InvalidMlDsaKeyOrSignature,
    ZeroItcOffset, OffsetExceedsEscrowed, InvalidCertSchemaKey, InvalidCertValue,
    InvalidSealTransition, SealPlanMismatch, SealSizeLimitExceeded, UntrustedSealIssuer,
    OntologyQhashMismatch, UnexpectedBioBrick,
    Cbor(CborError), Hmc(HmcError), Anchor(AnchorError),
}
impl From<CborError> for TaxVaultError { fn from(e: CborError) -> Self { Self::Cbor(e) } }
impl From<HmcError> for TaxVaultError { fn from(e: HmcError) -> Self { Self::Hmc(e) } }
impl From<AnchorError> for TaxVaultError { fn from(e: AnchorError) -> Self { Self::Anchor(e) } }

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum EscrowState { Escrowed = 0, Remitted = 1, Exempt = 2, Adjusted = 3 }
impl EscrowState {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v { 0 => Some(Self::Escrowed), 1 => Some(Self::Remitted), 2 => Some(Self::Exempt), 3 => Some(Self::Adjusted), _ => None }
    }
}

/// 40-byte pinned statutory remittance endpoint descriptor (`align(8)`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash)]
pub struct RemittanceEndpoint { pub authority_jurisdiction_code: [u8; 8], pub endpoint_commitment: [u8; 32] }
impl RemittanceEndpoint {
    pub const EMPTY: Self = Self { authority_jurisdiction_code: [0u8; 8], endpoint_commitment: [0u8; 32] };
    #[inline] pub fn is_valid(&self) -> bool { self.authority_jurisdiction_code != [0u8; 8] && self.endpoint_commitment != [0u8; 32] }
    #[inline] pub fn matches(&self, o: &Self) -> bool { ct_eq_8(&self.authority_jurisdiction_code, &o.authority_jurisdiction_code) && ct_eq_32(&self.endpoint_commitment, &o.endpoint_commitment) }
    pub fn digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-tax-vault/remittance-endpoint/v1\0");
        h.update(&self.authority_jurisdiction_code); h.update(&self.endpoint_commitment);
        *h.finalize().as_bytes()
    }
}

/// 56-byte canonical 70/20/10 post-RWT distributable output split (`align(8)`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash)]
pub struct SettlementOutputSplit {
    pub author_units: LeU128, pub core_q42_units: LeU128, pub coop_reserve_units: LeU128,
    pub split_flags: u32, pub reserved_pad: [u8; 4],
}
impl SettlementOutputSplit {
    pub const EMPTY: Self = Self { author_units: LeU128::ZERO, core_q42_units: LeU128::ZERO, coop_reserve_units: LeU128::ZERO, split_flags: 0, reserved_pad: [0u8; 4] };
    #[inline] pub fn total_units(&self) -> Option<LeU128> { self.author_units.checked_add(self.core_q42_units)?.checked_add(self.coop_reserve_units) }
    #[inline] pub fn verify_conservation(&self, expected_net: LeU128) -> bool {
        self.reserved_pad == [0u8; 4] && (self.split_flags & !SPLIT_KNOWN_FLAGS_MASK) == 0 && self.total_units() == Some(expected_net)
    }
}

/// 144-byte Branch 4 statutory fiscal escrow instruction (`align(8)`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash)]
pub struct TaxEscrowInstruction {
    pub plan_digest: [u8; 32], pub endpoint: RemittanceEndpoint,
    pub escrowed_rwt_units: LeU128, pub escrowed_gst_units: LeU128, pub net_distributable_units: LeU128,
    pub epoch: u64, pub rail_mode: u8, pub escrow_state: u8, pub ql42_op_return_len: u8, pub flags: u8,
    pub reserved_pad: [u8; 12],
}
impl TaxEscrowInstruction {
    pub const EMPTY: Self = Self {
        plan_digest: [0u8; 32], endpoint: RemittanceEndpoint::EMPTY,
        escrowed_rwt_units: LeU128::ZERO, escrowed_gst_units: LeU128::ZERO, net_distributable_units: LeU128::ZERO,
        epoch: 0, rail_mode: 0, escrow_state: 0, ql42_op_return_len: 0, flags: 0, reserved_pad: [0u8; 12],
    };
    #[inline] pub fn total_escrowed(&self) -> Option<LeU128> { self.escrowed_rwt_units.checked_add(self.escrowed_gst_units) }
}

/// 144-byte pre-remittance partial refund or credit-note reversal record (`align(8)`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, Hash)]
pub struct TaxEscrowAdjustment {
    pub adjustment_id: [u8; 32], pub plan_digest: [u8; 32], pub credit_note_digest: [u8; 32],
    pub refund_rwt_units: LeU128, pub refund_gst_units: LeU128, pub adjustment_epoch: u64,
    pub reason_code: u8, pub reserved_pad: [u8; 7],
}

const _: () = {
    assert!(size_of::<RemittanceEndpoint>() == 40 && align_of::<RemittanceEndpoint>() == 8);
    assert!(offset_of!(RemittanceEndpoint, authority_jurisdiction_code) == 0 && offset_of!(RemittanceEndpoint, endpoint_commitment) == 8);
    assert!(size_of::<SettlementOutputSplit>() == 56 && align_of::<SettlementOutputSplit>() == 8);
    assert!(offset_of!(SettlementOutputSplit, author_units) == 0 && offset_of!(SettlementOutputSplit, core_q42_units) == 16 && offset_of!(SettlementOutputSplit, coop_reserve_units) == 32);
    assert!(offset_of!(SettlementOutputSplit, split_flags) == 48 && offset_of!(SettlementOutputSplit, reserved_pad) == 52);
    assert!(size_of::<TaxEscrowInstruction>() == 144 && align_of::<TaxEscrowInstruction>() == 8);
    assert!(offset_of!(TaxEscrowInstruction, plan_digest) == 0 && offset_of!(TaxEscrowInstruction, endpoint) == 32);
    assert!(offset_of!(TaxEscrowInstruction, escrowed_rwt_units) == 72 && offset_of!(TaxEscrowInstruction, escrowed_gst_units) == 88 && offset_of!(TaxEscrowInstruction, net_distributable_units) == 104);
    assert!(offset_of!(TaxEscrowInstruction, epoch) == 120 && offset_of!(TaxEscrowInstruction, rail_mode) == 128 && offset_of!(TaxEscrowInstruction, escrow_state) == 129);
    assert!(offset_of!(TaxEscrowInstruction, ql42_op_return_len) == 130 && offset_of!(TaxEscrowInstruction, flags) == 131 && offset_of!(TaxEscrowInstruction, reserved_pad) == 132);
    assert!(size_of::<TaxEscrowAdjustment>() == 144 && align_of::<TaxEscrowAdjustment>() == 8);
    assert!(offset_of!(TaxEscrowAdjustment, refund_rwt_units) == 96 && offset_of!(TaxEscrowAdjustment, adjustment_epoch) == 128 && offset_of!(TaxEscrowAdjustment, reserved_pad) == 137);
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItcOffsetCosign { pub signer_pk_digest: [u8; 32], pub signer_pk: [u8; ML_DSA_65_PK_LEN], pub signature: [u8; ML_DSA_65_SIG_LEN] }
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct EscrowRecord { pub instruction: TaxEscrowInstruction, pub split: SettlementOutputSplit, pub ql42_op_return: [u8; QL42_OP_RETURN_LEN], pub ql42_anchor_digest: [u8; 32], pub occupied: u8, pub _pad: [u8; 4] }
impl EscrowRecord {
    pub const EMPTY: Self = Self { instruction: TaxEscrowInstruction::EMPTY, split: SettlementOutputSplit::EMPTY, ql42_op_return: [0u8; QL42_OP_RETURN_LEN], ql42_anchor_digest: [0u8; 32], occupied: 0, _pad: [0u8; 4] };
}

#[inline] pub(crate) fn ct_eq_8(a: &[u8; 8], b: &[u8; 8]) -> bool {
    let mut d = 0u8; for i in 0..8 { d |= core::hint::black_box(a[i] ^ b[i]); } core::hint::black_box(d) == 0
}
#[inline] pub fn ql42_anchor_digest(op_return: &[u8; QL42_OP_RETURN_LEN]) -> [u8; 32] { *blake3::hash(op_return).as_bytes() }

pub fn compute_plan_digest(plan: &SemanticInstrumentSettlementPlan) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-tax-vault/plan-digest/v1\0"); h.update(&[plan.verdict.as_u8()]);
    h.update(&plan.applied_withholding_bps_u16.to_le_bytes()); h.update(&plan.applied_indirect_tax_bps_u16.to_le_bytes());
    h.update(&plan.instrument_merkle_root); h.update(&plan.net_principal_micro_units.0);
    h.update(&plan.non_royalty_carriage_units.0); h.update(&plan.tax_escrow_withholding_units.0);
    h.update(&plan.tax_escrow_indirect_units.0); h.update(&plan.coarse_jurisdiction_pair.to_le_bytes());
    h.update(&plan.effective_tai64n_epoch.to_le_bytes()); *h.finalize().as_bytes()
}

pub fn build_ql42_op_return(instr: &TaxEscrowInstruction, split: &SettlementOutputSplit) -> [u8; QL42_OP_RETURN_LEN] {
    let mut bh = blake3::Hasher::new();
    bh.update(b"qualia-tax-vault/ql42-anchor/v1\0"); bh.update(&instr.endpoint.digest());
    bh.update(&instr.escrowed_rwt_units.0); bh.update(&instr.escrowed_gst_units.0); bh.update(&instr.net_distributable_units.0);
    bh.update(&split.author_units.0); bh.update(&split.core_q42_units.0); bh.update(&split.coop_reserve_units.0);
    bh.update(&split.split_flags.to_le_bytes());
    let mut out = [0u8; QL42_OP_RETURN_LEN];
    out[0..3].copy_from_slice(&[0x6A, 0x4C, 0x50]); out[3..7].copy_from_slice(&QL42_LOKAD_MAGIC);
    out[7] = 1; out[8] = instr.rail_mode; out[9] = instr.escrow_state; out[10] = instr.flags;
    out[11..19].copy_from_slice(&instr.epoch.to_le_bytes());
    out[19..51].copy_from_slice(&instr.plan_digest);
    out[51..83].copy_from_slice(bh.finalize().as_bytes()); out
}

pub fn itc_offset_signing_digest(plan_digest: &[u8; 32], offset_rwt_units: LeU128, offset_gst_units: LeU128, epoch: u64, counter_claim_digest: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-tax-vault/itc-offset-digest/v1\0"); h.update(plan_digest);
    h.update(&offset_rwt_units.0); h.update(&offset_gst_units.0); h.update(&epoch.to_le_bytes()); h.update(counter_claim_digest);
    *h.finalize().as_bytes()
}

#[allow(clippy::too_many_arguments)]
pub fn settlement_plan_from_dual_leg(
    res: &DualLegBrokerTaxResult, instrument_merkle_root: [u8; 32],
    source_iso3166: u16, residence_iso3166: u16, rwt_bps: u16, gst_bps: u16, epoch: u64,
) -> Result<SemanticInstrumentSettlementPlan, TaxVaultError> {
    if res.reconciliation_variance != LeU128::ZERO { return Err(TaxVaultError::ConservationMismatch); }
    let net_ip = res.ip_recoupment_leg.checked_sub(res.principal_rwt_escrow).ok_or(TaxVaultError::ArithmeticOverflow)?;
    let total_gst = res.principal_gst_escrow.checked_add(res.broker_gst_escrow).ok_or(TaxVaultError::ArithmeticOverflow)?;
    let net = net_ip.checked_add(res.non_royalty_compute_leg).ok_or(TaxVaultError::ArithmeticOverflow)?;
    if net != res.net_distributable_post_rwt { return Err(TaxVaultError::ConservationMismatch); }
    let (a, c, o) = compute_70_20_10_split_u128(net).ok_or(TaxVaultError::ArithmeticOverflow)?;
    if a != res.primary_author_payout || c != res.core_q42_payout || o != res.coop_reserve_payout { return Err(TaxVaultError::ConservationMismatch); }
    Ok(SemanticInstrumentSettlementPlan {
        verdict: JurisdictionalVerdict::Permitted, reserved_flags: [0u8; 3],
        applied_withholding_bps_u16: rwt_bps, applied_indirect_tax_bps_u16: gst_bps,
        instrument_merkle_root, net_principal_micro_units: net_ip, non_royalty_carriage_units: res.non_royalty_compute_leg,
        tax_escrow_withholding_units: res.principal_rwt_escrow, tax_escrow_indirect_units: total_gst,
        coarse_jurisdiction_pair: SemanticInstrumentSettlementPlan::pack_jurisdiction_pair(source_iso3166, residence_iso3166),
        reserved_tail_pad: 0, effective_tai64n_epoch: epoch,
    })
}

fn verify_itc_cosign(digest: &[u8; 32], cs: &ItcOffsetCosign, trusted: &[[u8; 32]]) -> Result<(), TaxVaultError> {
    let pk_digest = *blake3::hash(&cs.signer_pk).as_bytes();
    if !ct_eq_32(&cs.signer_pk_digest, &pk_digest) { return Err(TaxVaultError::InvalidMlDsaKeyOrSignature); }
    let mut pinned = false;
    for t in trusted { pinned |= ct_eq_32(&pk_digest, t); }
    if !pinned { return Err(TaxVaultError::UntrustedItcCosigner); }
    let vk = decode_mldsa65_vk(&cs.signer_pk).map_err(|_| TaxVaultError::InvalidMlDsaKeyOrSignature)?;
    let enc = EncodedSignature::<MlDsa65>::try_from(cs.signature.as_slice()).map_err(|_| TaxVaultError::InvalidMlDsaKeyOrSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(TaxVaultError::InvalidMlDsaKeyOrSignature)?;
    if !vk.verify_with_context(digest, CTX_BRANCH4_ITC_OFFSET, &sig) { return Err(TaxVaultError::InvalidMlDsaKeyOrSignature); }
    Ok(())
}

/// Zero-heap Branch 4 statutory fiscal escrow vault with pinned endpoints and bounded replay ring.
#[derive(Clone, Debug)]
pub struct Branch4FiscalEscrowVault<const MAX_RECORDS: usize = 64, const REPLAY_RING: usize = 32> {
    branch: VaultBranch, records: [EscrowRecord; MAX_RECORDS], record_count: usize,
    replay_ring: [[u8; 32]; REPLAY_RING], replay_head: usize, replay_len: usize,
    pinned_endpoints: [RemittanceEndpoint; MAX_PINNED_ENDPOINTS], pinned_endpoint_count: usize,
    pinned_itc_signers: [[u8; 32]; MAX_PINNED_ITC_SIGNERS], pinned_itc_count: usize,
}
impl<const M: usize, const R: usize> Default for Branch4FiscalEscrowVault<M, R> { fn default() -> Self { Self::new() } }
impl<const M: usize, const R: usize> Branch4FiscalEscrowVault<M, R> {
    pub const fn new() -> Self {
        assert!(M > 0 && R > 0);
        Self { branch: VaultBranch::StatutoryFiscalEscrow, records: [EscrowRecord::EMPTY; M], record_count: 0, replay_ring: [[0u8; 32]; R], replay_head: 0, replay_len: 0, pinned_endpoints: [RemittanceEndpoint::EMPTY; MAX_PINNED_ENDPOINTS], pinned_endpoint_count: 0, pinned_itc_signers: [[0u8; 32]; MAX_PINNED_ITC_SIGNERS], pinned_itc_count: 0 }
    }
    pub const fn with_branch(branch: VaultBranch) -> Result<Self, TaxVaultError> { if branch as u8 != VaultBranch::StatutoryFiscalEscrow as u8 { Err(TaxVaultError::InvalidVaultBranch) } else { Ok(Self::new()) } }
    #[inline] pub const fn branch(&self) -> VaultBranch { self.branch }
    #[inline] pub const fn record_count(&self) -> usize { self.record_count }
    #[inline] pub const fn replay_count(&self) -> usize { self.replay_len }
    #[inline] fn ensure_branch4(&self) -> Result<(), TaxVaultError> { if self.branch == VaultBranch::StatutoryFiscalEscrow { Ok(()) } else { Err(TaxVaultError::InvalidVaultBranch) } }
    pub fn pin_endpoint(&mut self, endpoint: RemittanceEndpoint) -> Result<(), TaxVaultError> {
        if !endpoint.is_valid() { return Err(TaxVaultError::InvalidEndpoint); }
        if self.is_endpoint_pinned(&endpoint) { return Ok(()); }
        if self.pinned_endpoint_count >= MAX_PINNED_ENDPOINTS { return Err(TaxVaultError::PinTableFull); }
        self.pinned_endpoints[self.pinned_endpoint_count] = endpoint; self.pinned_endpoint_count += 1; Ok(())
    }
    pub fn unpin_endpoint(&mut self, endpoint: &RemittanceEndpoint) -> bool {
        for i in 0..self.pinned_endpoint_count {
            if self.pinned_endpoints[i].matches(endpoint) {
                self.pinned_endpoint_count -= 1;
                self.pinned_endpoints[i] = self.pinned_endpoints[self.pinned_endpoint_count];
                self.pinned_endpoints[self.pinned_endpoint_count] = RemittanceEndpoint::EMPTY; return true;
            }
        }
        false
    }
    pub fn is_endpoint_pinned(&self, ep: &RemittanceEndpoint) -> bool { ep.is_valid() && self.pinned_endpoints[..self.pinned_endpoint_count].iter().any(|p| p.matches(ep)) }
    pub fn pin_itc_signer(&mut self, pk_digest: [u8; 32]) -> Result<(), TaxVaultError> {
        if pk_digest == [0u8; 32] { return Err(TaxVaultError::InvalidMlDsaKeyOrSignature); }
        if self.is_itc_signer_pinned(&pk_digest) { return Ok(()); }
        if self.pinned_itc_count >= MAX_PINNED_ITC_SIGNERS { return Err(TaxVaultError::PinTableFull); }
        self.pinned_itc_signers[self.pinned_itc_count] = pk_digest; self.pinned_itc_count += 1; Ok(())
    }
    pub fn is_itc_signer_pinned(&self, pk_digest: &[u8; 32]) -> bool { self.pinned_itc_signers[..self.pinned_itc_count].iter().any(|p| ct_eq_32(p, pk_digest)) }
    fn find_mutable_index(&self, plan_digest: &[u8; 32]) -> Result<usize, TaxVaultError> {
        let idx = self.find_index(plan_digest).ok_or(TaxVaultError::PlanNotFound)?;
        match EscrowState::from_u8(self.records[idx].instruction.escrow_state).ok_or(TaxVaultError::InvalidEscrowState)? {
            EscrowState::Remitted => Err(TaxVaultError::AlreadyRemitted),
            EscrowState::Exempt => Err(TaxVaultError::ExemptEscrowLocked),
            EscrowState::Escrowed | EscrowState::Adjusted => Ok(idx),
        }
    }
    fn find_index(&self, plan_digest: &[u8; 32]) -> Option<usize> {
        (0..self.record_count).find(|&i| self.records[i].occupied == 1 && ct_eq_32(&self.records[i].instruction.plan_digest, plan_digest))
    }
    pub fn get_record(&self, plan_digest: &[u8; 32]) -> Option<&EscrowRecord> { self.find_index(plan_digest).map(|i| &self.records[i]) }
    fn replay_seen(&self, id: &[u8; 32]) -> bool { self.replay_ring[..self.replay_len].iter().any(|s| ct_eq_32(s, id)) }
    fn record_replay(&mut self, id: [u8; 32]) -> Result<(), TaxVaultError> {
        if self.replay_len >= R { return Err(TaxVaultError::ReplayRingFull); }
        self.replay_ring[self.replay_head] = id; self.replay_head = (self.replay_head + 1) % R;
        self.replay_len += 1;
        Ok(())
    }
    fn refresh_anchor(rec: &mut EscrowRecord) {
        rec.instruction.ql42_op_return_len = QL42_OP_RETURN_LEN as u8;
        rec.ql42_op_return = build_ql42_op_return(&rec.instruction, &rec.split);
        rec.ql42_anchor_digest = ql42_anchor_digest(&rec.ql42_op_return);
    }

    pub fn escrow_settlement_plan(
        &mut self, plan: &SemanticInstrumentSettlementPlan, endpoint: RemittanceEndpoint, rail_mode: SettlementRailMode,
    ) -> Result<&EscrowRecord, TaxVaultError> {
        self.ensure_branch4()?;
        if !plan.verdict.is_permitted() { return Err(TaxVaultError::VerdictNotPermitted); }
        if plan.reserved_flags != [0u8; 3] || plan.reserved_tail_pad != 0 { return Err(TaxVaultError::NonZeroPadding); }
        if !self.is_endpoint_pinned(&endpoint) { return Err(TaxVaultError::UnpinnedRemittanceEndpoint); }
        if self.record_count >= M { return Err(TaxVaultError::VaultFull); }
        let plan_digest = compute_plan_digest(plan);
        if self.find_index(&plan_digest).is_some() { return Err(TaxVaultError::DuplicatePlan); }
        let net = plan.net_principal_micro_units.checked_add(plan.non_royalty_carriage_units).ok_or(TaxVaultError::ArithmeticOverflow)?;
        let (author_units, core_q42_units, coop_reserve_units) = compute_70_20_10_split_u128(net).ok_or(TaxVaultError::ArithmeticOverflow)?;
        let exempt = plan.verdict == JurisdictionalVerdict::PermittedUnderHumanitarianCarveOut
            && plan.tax_escrow_withholding_units == LeU128::ZERO && plan.tax_escrow_indirect_units == LeU128::ZERO;
        let split = SettlementOutputSplit { author_units, core_q42_units, coop_reserve_units, split_flags: SPLIT_FLAG_CONSERVED_70_20_10 | if exempt { SPLIT_FLAG_EXEMPT_ZERO_RWT } else { 0 }, reserved_pad: [0u8; 4] };
        if !split.verify_conservation(net) { return Err(TaxVaultError::ConservationMismatch); }
        let instruction = TaxEscrowInstruction {
            plan_digest, endpoint, escrowed_rwt_units: plan.tax_escrow_withholding_units,
            escrowed_gst_units: plan.tax_escrow_indirect_units, net_distributable_units: net,
            epoch: plan.effective_tai64n_epoch, rail_mode: rail_mode.as_u8(),
            escrow_state: if exempt { EscrowState::Exempt.as_u8() } else { EscrowState::Escrowed.as_u8() },
            ql42_op_return_len: QL42_OP_RETURN_LEN as u8, flags: ESCROW_FLAG_BRANCH4_LOCKED | if exempt { ESCROW_FLAG_PLAN_EXEMPT } else { 0 }, reserved_pad: [0u8; 12],
        };
        let mut rec = EscrowRecord { instruction, split, ql42_op_return: [0u8; QL42_OP_RETURN_LEN], ql42_anchor_digest: [0u8; 32], occupied: 1, _pad: [0u8; 4] };
        Self::refresh_anchor(&mut rec);
        let idx = self.record_count; self.records[idx] = rec; self.record_count += 1; Ok(&self.records[idx])
    }

    pub fn apply_adjustment(&mut self, adj: &TaxEscrowAdjustment) -> Result<&EscrowRecord, TaxVaultError> {
        self.ensure_branch4()?;
        if adj.reserved_pad != [0u8; 7] { return Err(TaxVaultError::NonZeroPadding); }
        if adj.adjustment_id == [0u8; 32] { return Err(TaxVaultError::InvalidAdjustmentId); }
        if self.replay_seen(&adj.adjustment_id) { return Err(TaxVaultError::DuplicateAdjustmentReplay); }
        if adj.refund_rwt_units == LeU128::ZERO && adj.refund_gst_units == LeU128::ZERO { return Err(TaxVaultError::ZeroAdjustmentAmount); }
        let idx = self.find_mutable_index(&adj.plan_digest)?;
        if adj.adjustment_epoch < self.records[idx].instruction.epoch { return Err(TaxVaultError::InvalidEpoch); }
        let new_rwt = self.records[idx].instruction.escrowed_rwt_units.checked_sub(adj.refund_rwt_units).ok_or(TaxVaultError::RefundExceedsEscrowed)?;
        let new_gst = self.records[idx].instruction.escrowed_gst_units.checked_sub(adj.refund_gst_units).ok_or(TaxVaultError::RefundExceedsEscrowed)?;
        self.record_replay(adj.adjustment_id)?;
        let rec = &mut self.records[idx];
        rec.instruction.escrowed_rwt_units = new_rwt; rec.instruction.escrowed_gst_units = new_gst;
        rec.instruction.epoch = adj.adjustment_epoch; rec.instruction.escrow_state = EscrowState::Adjusted.as_u8();
        Self::refresh_anchor(rec); Ok(rec)
    }

    pub fn remit_to_endpoint(&mut self, plan_digest: &[u8; 32], target: &RemittanceEndpoint, epoch: u64) -> Result<&EscrowRecord, TaxVaultError> {
        self.ensure_branch4()?;
        if !self.is_endpoint_pinned(target) { return Err(TaxVaultError::UnpinnedRemittanceEndpoint); }
        let idx = self.find_mutable_index(plan_digest)?;
        if !target.matches(&self.records[idx].instruction.endpoint) { return Err(TaxVaultError::EndpointMismatch); }
        if epoch < self.records[idx].instruction.epoch { return Err(TaxVaultError::InvalidEpoch); }
        let rec = &mut self.records[idx];
        rec.instruction.escrow_state = EscrowState::Remitted.as_u8(); rec.instruction.epoch = epoch;
        Self::refresh_anchor(rec); Ok(rec)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn settle_itc_offset(
        &mut self, plan_digest: &[u8; 32], offset_rwt: LeU128, offset_gst: LeU128,
        counter_claim_digest: [u8; 32], epoch: u64, signer_a: &ItcOffsetCosign, signer_b: &ItcOffsetCosign,
    ) -> Result<&EscrowRecord, TaxVaultError> {
        self.ensure_branch4()?;
        if offset_rwt == LeU128::ZERO && offset_gst == LeU128::ZERO { return Err(TaxVaultError::ZeroItcOffset); }
        if ct_eq_32(&signer_a.signer_pk_digest, &signer_b.signer_pk_digest) || signer_a.signer_pk == signer_b.signer_pk { return Err(TaxVaultError::DuplicateItcCosigner); }
        let digest = itc_offset_signing_digest(plan_digest, offset_rwt, offset_gst, epoch, &counter_claim_digest);
        if self.replay_seen(&digest) { return Err(TaxVaultError::DuplicateAdjustmentReplay); }
        let idx = self.find_mutable_index(plan_digest)?;
        if epoch < self.records[idx].instruction.epoch { return Err(TaxVaultError::InvalidEpoch); }
        let new_rwt = self.records[idx].instruction.escrowed_rwt_units.checked_sub(offset_rwt).ok_or(TaxVaultError::OffsetExceedsEscrowed)?;
        let new_gst = self.records[idx].instruction.escrowed_gst_units.checked_sub(offset_gst).ok_or(TaxVaultError::OffsetExceedsEscrowed)?;
        let trusted = &self.pinned_itc_signers[..self.pinned_itc_count];
        verify_itc_cosign(&digest, signer_a, trusted)?; verify_itc_cosign(&digest, signer_b, trusted)?;
        self.record_replay(digest)?;
        let rec = &mut self.records[idx];
        rec.instruction.escrowed_rwt_units = new_rwt; rec.instruction.escrowed_gst_units = new_gst;
        rec.instruction.epoch = epoch; rec.instruction.flags |= ESCROW_FLAG_ITC_OFFSET_SETTLED;
        rec.instruction.escrow_state = if new_rwt == LeU128::ZERO && new_gst == LeU128::ZERO { EscrowState::Remitted.as_u8() } else { EscrowState::Adjusted.as_u8() };
        Self::refresh_anchor(rec); Ok(rec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_tax::evaluate_dual_leg_brokered_settlement;
    use qualia_vault::{encode_mldsa65_vk, VaultMasterSeed};

    fn ato_ep() -> RemittanceEndpoint { RemittanceEndpoint { authority_jurisdiction_code: *b"AU-ATO\0\0", endpoint_commitment: [0xA7u8; 32] } }
    fn sheet3_plan(merkle: [u8; 32], epoch: u64) -> SemanticInstrumentSettlementPlan {
        let res = evaluate_dual_leg_brokered_settlement(LeU128::from_u64(3_586_965), 150, 4_000, 1_000, 1_000, false).unwrap();
        settlement_plan_from_dual_leg(&res, merkle, 36, 840, 1_000, 1_000, epoch).unwrap()
    }
    fn sign_itc(seed_byte: u8, sub: u64, digest: &[u8; 32]) -> (ItcOffsetCosign, [u8; 32]) {
        let (sk, vk) = VaultMasterSeed::from_bytes([seed_byte; 32]).derive_mldsa65_keypair(VaultBranch::StatutoryFiscalEscrow, sub, b"itc");
        let signer_pk = encode_mldsa65_vk(&vk);
        let signer_pk_digest = *blake3::hash(&signer_pk).as_bytes();
        let sig = sk.sign_deterministic(digest, CTX_BRANCH4_ITC_OFFSET).unwrap();
        let mut signature = [0u8; ML_DSA_65_SIG_LEN];
        signature.copy_from_slice(sig.encode().as_slice());
        (ItcOffsetCosign { signer_pk_digest, signer_pk, signature }, signer_pk_digest)
    }

    #[test]
    fn sheet3_cross_border_split_and_ql42_anchor() {
        assert_eq!(Branch4FiscalEscrowVault::<8, 8>::with_branch(VaultBranch::MutualCredit).unwrap_err(), TaxVaultError::InvalidVaultBranch);
        let mut vault = Branch4FiscalEscrowVault::<8, 8>::new();
        let ep = ato_ep(); vault.pin_endpoint(ep).unwrap();
        let rec = vault.escrow_settlement_plan(&sheet3_plan([0x42u8; 32], 1_780_000_000), ep, SettlementRailMode::NativeCovenantEscrow).unwrap();
        assert_eq!((rec.instruction.escrowed_rwt_units, rec.instruction.escrowed_gst_units, rec.instruction.total_escrowed()), (LeU128::from_u64(141_326), LeU128::from_u64(358_697), Some(LeU128::from_u64(500_023))));
        assert_eq!(rec.instruction.net_distributable_units, LeU128::from_u64(3_391_835));
        assert_eq!((rec.split.author_units, rec.split.core_q42_units, rec.split.coop_reserve_units), (LeU128::from_u64(2_374_285), LeU128::from_u64(678_367), LeU128::from_u64(339_183)));
        assert_eq!(&rec.ql42_op_return[0..7], &[0x6A, 0x4C, 0x50, b'Q', b'L', b'4', b'2']);
        assert_eq!((rec.ql42_op_return.len(), rec.ql42_anchor_digest), (83, ql42_anchor_digest(&rec.ql42_op_return)));
    }

    #[test]
    fn endpoint_pin_replay_partial_refund_and_post_remittance_rejection() {
        let plan = sheet3_plan([0x11u8; 32], 100);
        let mut vault = Branch4FiscalEscrowVault::<8, 4>::new();
        let (ep, rogue) = (ato_ep(), RemittanceEndpoint { authority_jurisdiction_code: *b"AU-ATO\0\0", endpoint_commitment: [0xEEu8; 32] });
        assert_eq!(vault.escrow_settlement_plan(&plan, rogue, SettlementRailMode::CooperativeFiatReserve), Err(TaxVaultError::UnpinnedRemittanceEndpoint));
        vault.pin_endpoint(ep).unwrap();
        let pd = vault.escrow_settlement_plan(&plan, ep, SettlementRailMode::CooperativeFiatReserve).unwrap().instruction.plan_digest;
        assert_eq!(vault.remit_to_endpoint(&pd, &rogue, 110), Err(TaxVaultError::UnpinnedRemittanceEndpoint));
        let adj = TaxEscrowAdjustment { adjustment_id: [0x51u8; 32], plan_digest: pd, credit_note_digest: [0x52u8; 32], refund_rwt_units: LeU128::from_u64(10_000), refund_gst_units: LeU128::from_u64(20_000), adjustment_epoch: 105, reason_code: 1, reserved_pad: [0u8; 7] };
        let after = vault.apply_adjustment(&adj).unwrap();
        assert_eq!((after.instruction.escrow_state, after.instruction.escrowed_rwt_units, after.instruction.escrowed_gst_units), (EscrowState::Adjusted.as_u8(), LeU128::from_u64(131_326), LeU128::from_u64(338_697)));
        assert_eq!(vault.apply_adjustment(&adj), Err(TaxVaultError::DuplicateAdjustmentReplay));
        assert_eq!(vault.apply_adjustment(&TaxEscrowAdjustment { adjustment_id: [0x53u8; 32], refund_rwt_units: LeU128::from_u64(131_327), ..adj }), Err(TaxVaultError::RefundExceedsEscrowed));
        assert_eq!(vault.remit_to_endpoint(&pd, &ep, 120).unwrap().instruction.escrow_state, EscrowState::Remitted.as_u8());
        assert_eq!(vault.apply_adjustment(&TaxEscrowAdjustment { adjustment_id: [0x54u8; 32], adjustment_epoch: 130, ..adj }), Err(TaxVaultError::AlreadyRemitted));
    }

    #[test]
    fn itc_offset_requires_two_distinct_pinned_mldsa65_cosigners() {
        let mut vault = Branch4FiscalEscrowVault::<8, 4>::new();
        let ep = ato_ep(); vault.pin_endpoint(ep).unwrap();
        let pd = vault.escrow_settlement_plan(&sheet3_plan([0x77u8; 32], 200), ep, SettlementRailMode::AtomicDvpDepositTokenOrCbdc).unwrap().instruction.plan_digest;
        let msg = itc_offset_signing_digest(&pd, LeU128::from_u64(41_326), LeU128::from_u64(58_697), 210, &[0x99u8; 32]);
        let ((sa, pa), (sb, pb), (rogue, _)) = (sign_itc(0x21, 1, &msg), sign_itc(0x22, 2, &msg), sign_itc(0x99, 9, &msg));
        vault.pin_itc_signer(pa).unwrap(); vault.pin_itc_signer(pb).unwrap();
        assert_eq!(vault.settle_itc_offset(&pd, LeU128::from_u64(41_326), LeU128::from_u64(58_697), [0x99u8; 32], 210, &sa, &sa), Err(TaxVaultError::DuplicateItcCosigner));
        assert_eq!(vault.settle_itc_offset(&pd, LeU128::from_u64(41_326), LeU128::from_u64(58_697), [0x99u8; 32], 210, &sa, &rogue), Err(TaxVaultError::UntrustedItcCosigner));
        let settled = vault.settle_itc_offset(&pd, LeU128::from_u64(41_326), LeU128::from_u64(58_697), [0x99u8; 32], 210, &sa, &sb).unwrap();
        assert_eq!((settled.instruction.escrowed_rwt_units, settled.instruction.escrowed_gst_units), (LeU128::from_u64(100_000), LeU128::from_u64(300_000)));
        assert_ne!(settled.instruction.flags & ESCROW_FLAG_ITC_OFFSET_SETTLED, 0);
        assert_eq!(vault.settle_itc_offset(&pd, LeU128::from_u64(41_326), LeU128::from_u64(58_697), [0x99u8; 32], 210, &sa, &sb), Err(TaxVaultError::DuplicateAdjustmentReplay));
        assert_eq!(vault.settle_itc_offset(&pd, LeU128::from_u64(41_326), LeU128::from_u64(58_697), [0x99u8; 32], 210, &sb, &sa), Err(TaxVaultError::DuplicateAdjustmentReplay));
        let rec = vault.get_record(&pd).unwrap();
        assert_eq!((rec.instruction.escrowed_rwt_units, rec.instruction.escrowed_gst_units), (LeU128::from_u64(100_000), LeU128::from_u64(300_000)));
    }

    #[test]
    fn replay_ring_fails_closed_without_overwriting() {
        let mut vault = Branch4FiscalEscrowVault::<4, 1>::new();
        let ep = ato_ep(); vault.pin_endpoint(ep).unwrap();
        let pd = vault.escrow_settlement_plan(&sheet3_plan([0x88u8; 32], 300), ep, SettlementRailMode::CooperativeFiatReserve).unwrap().instruction.plan_digest;
        let adj1 = TaxEscrowAdjustment { adjustment_id: [0xA1u8; 32], plan_digest: pd, credit_note_digest: [0xB1u8; 32], refund_rwt_units: LeU128::from_u64(1_000), refund_gst_units: LeU128::ZERO, adjustment_epoch: 301, reason_code: 1, reserved_pad: [0u8; 7] };
        vault.apply_adjustment(&adj1).unwrap();
        assert_eq!(vault.replay_count(), 1);
        assert_eq!(vault.apply_adjustment(&adj1), Err(TaxVaultError::DuplicateAdjustmentReplay));
        let adj2 = TaxEscrowAdjustment { adjustment_id: [0xA2u8; 32], adjustment_epoch: 302, ..adj1 };
        assert_eq!(vault.apply_adjustment(&adj2), Err(TaxVaultError::ReplayRingFull));
        let msg = itc_offset_signing_digest(&pd, LeU128::from_u64(1_000), LeU128::ZERO, 303, &[0xC1u8; 32]);
        let ((sa, pa), (sb, pb)) = (sign_itc(0x41, 1, &msg), sign_itc(0x42, 2, &msg));
        vault.pin_itc_signer(pa).unwrap(); vault.pin_itc_signer(pb).unwrap();
        assert_eq!(vault.settle_itc_offset(&pd, LeU128::from_u64(1_000), LeU128::ZERO, [0xC1u8; 32], 303, &sa, &sb), Err(TaxVaultError::ReplayRingFull));
        assert_eq!(vault.apply_adjustment(&adj1), Err(TaxVaultError::DuplicateAdjustmentReplay));
    }
}
