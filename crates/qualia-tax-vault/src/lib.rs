// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Branch 4 statutory fiscal escrow vault, canonical `QL42` Lokad anchors,
//! bilateral-authorized pre-remittance adjustments, signed treasury remittance proofs,
//! co-signed ITC offsets, and `FiscalSeal` bindings.

#![no_std]
#![forbid(unsafe_code)]

pub mod ops;
pub mod seal;

use core::mem::{align_of, offset_of, size_of};
use hmc_kit::HmcError;
use qualia_tax::{JurisdictionalVerdict, SemanticInstrumentSettlementPlan};
use qualia_token_media::AnchorError;
use qualia_utxo::CashVmError;
use qualia_vault::{
    compute_70_20_10_split_u128, ct_eq_32, CborError, LeU128, SettlementRailMode, VaultBranch,
    ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

pub use ops::{
    adjustment_signing_digest, build_ql42_op_return, build_ql42_op_return_with_breakdown,
    compute_plan_digest, itc_offset_signing_digest, parse_tax_escrow_ql42_op_return,
    ql42_anchor_digest, remittance_receipt_digest, settlement_plan_from_dual_leg,
};
use ops::{ct_eq_8, mul_div_round_half_up_u128, verify_mldsa_cosign_with_ctx};
pub use seal::{
    build_fiscal_seal_tier_a_10d, decode_and_verify_fiscal_cert_cbor, encode_fiscal_cert_cbor,
    mint_fiscal_seal_hmc, seal_state_from_escrow, verify_fiscal_seal_hmc,
    verify_fiscal_seal_transition, FiscalCertificate, FiscalSealMintInput, FiscalSealState,
    VerifiedFiscalSeal, FISCAL_CERT_CBOR_MAX_BYTES, FISCAL_CERT_CONTEXT_IRI, FISCAL_CERT_KEY_COUNT,
    FISCAL_CERT_SCHEMA_KEYS, FISCAL_CERT_TYPE_IRI, STREAM_ID_FISCAL_CERT_CBOR_LD,
};

pub const QL42_OP_RETURN_LEN: usize = 83;
pub const QL42_LOKAD_MAGIC: [u8; 4] = *b"QL42";
pub const MAX_PINNED_ENDPOINTS: usize = 16;
pub const MAX_PINNED_ITC_SIGNERS: usize = 16;
pub const MAX_PINNED_ADJUSTMENT_SIGNERS: usize = 16;
pub const MAX_PINNED_REMITTANCE_SIGNERS: usize = 16;
/// Default ITC replay-ring capacity (`>= 512`; live `Escrowed`/`Adjusted` entries fail closed with `ReplayRingFull`).
pub const DEFAULT_REPLAY_RING: usize = 512;
pub const CTX_BRANCH4_ITC_OFFSET: &[u8] = b"qualia-tax-vault/branch4-itc-offset/v1";
pub const CTX_BRANCH4_ADJUSTMENT: &[u8] = b"qualia-tax-vault/branch4-adjustment/v1";
pub const CTX_BRANCH4_REMITTANCE: &[u8] = b"qualia-tax-vault/branch4-remittance/v1";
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
    ZeroAdjustmentAmount, InvalidAdjustmentId, DuplicateAdjustmentReplay, ReplayRingFull,
    NonMonotonicAdjustmentNonce { prev: u64, next: u64 },
    RefundExceedsEscrowed, InvalidEpoch, DuplicateItcCosigner, UntrustedItcCosigner,
    DuplicateAdjustmentCosigner, UntrustedAdjustmentSigner, UntrustedRemittanceSigner,
    InvalidRemittanceProof, InvalidMlDsaKeyOrSignature, ZeroItcOffset, OffsetExceedsEscrowed,
    InvalidCertSchemaKey, InvalidCertValue, InvalidSealTransition, SealStateMismatch,
    SealPlanMismatch, SealSizeLimitExceeded, UntrustedSealIssuer, OntologyQhashMismatch,
    UnexpectedBioBrick,
    Cbor(CborError), Hmc(HmcError), Anchor(AnchorError), CashVm(CashVmError),
}
impl From<CborError> for TaxVaultError { fn from(e: CborError) -> Self { Self::Cbor(e) } }
impl From<HmcError> for TaxVaultError { fn from(e: HmcError) -> Self { Self::Hmc(e) } }
impl From<AnchorError> for TaxVaultError { fn from(e: AnchorError) -> Self { Self::Anchor(e) } }
impl From<CashVmError> for TaxVaultError { fn from(e: CashVmError) -> Self { Self::CashVm(e) } }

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

/// Explicit dual-leg settlement breakdown preserving `broker_fee`, `principal_gst`, and `broker_gst`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DualLegSettlementBreakdown {
    pub plan: SemanticInstrumentSettlementPlan,
    pub broker_fee_units: LeU128,
    pub principal_gst_escrow_units: LeU128,
    pub broker_gst_escrow_units: LeU128,
    pub total_gst_escrow_units: LeU128,
    pub total_buyer_cash_outlay_units: LeU128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItcOffsetCosign { pub signer_pk_digest: [u8; 32], pub signer_pk: [u8; ML_DSA_65_PK_LEN], pub signature: [u8; ML_DSA_65_SIG_LEN] }

/// Signed treasury/bank remittance receipt proof required by `remit_to_endpoint`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemittanceReceiptProof { pub bank_receipt_ref: [u8; 32], pub attestation: ItcOffsetCosign }

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct EscrowRecord {
    pub instruction: TaxEscrowInstruction,
    pub split: SettlementOutputSplit,
    pub broker_fee_units: LeU128,
    pub principal_gst_escrow_units: LeU128,
    pub broker_gst_escrow_units: LeU128,
    pub last_adjustment_nonce: u64,
    pub ql42_op_return: [u8; QL42_OP_RETURN_LEN],
    pub ql42_anchor_digest: [u8; 32],
    pub occupied: u8,
    pub _pad: [u8; 4],
}
impl EscrowRecord {
    pub const EMPTY: Self = Self {
        instruction: TaxEscrowInstruction::EMPTY, split: SettlementOutputSplit::EMPTY,
        broker_fee_units: LeU128::ZERO, principal_gst_escrow_units: LeU128::ZERO, broker_gst_escrow_units: LeU128::ZERO,
        last_adjustment_nonce: 0, ql42_op_return: [0u8; QL42_OP_RETURN_LEN], ql42_anchor_digest: [0u8; 32], occupied: 0, _pad: [0u8; 4],
    };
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

/// Zero-heap Branch 4 statutory fiscal escrow vault with pinned endpoints, bilateral adjustment
/// signers, signed remittance receipt verifiers, per-plan adjustment nonce high-water tracking,
/// and parameterized replay ring (default `512`, fail-closed on live slots).
#[derive(Clone, Debug)]
pub struct Branch4FiscalEscrowVault<const MAX_RECORDS: usize = 64, const REPLAY_RING: usize = DEFAULT_REPLAY_RING> {
    branch: VaultBranch, records: [EscrowRecord; MAX_RECORDS], record_count: usize,
    replay_ring: [[u8; 32]; REPLAY_RING], replay_epochs: [u64; REPLAY_RING],
    replay_plan_idx: [usize; REPLAY_RING], replay_occupied: [u8; REPLAY_RING],
    replay_head: usize, replay_len: usize,
    pinned_endpoints: [RemittanceEndpoint; MAX_PINNED_ENDPOINTS], pinned_endpoint_count: usize,
    pinned_itc_signers: [[u8; 32]; MAX_PINNED_ITC_SIGNERS], pinned_itc_count: usize,
    pinned_adjustment_signers: [[u8; 32]; MAX_PINNED_ADJUSTMENT_SIGNERS], pinned_adjustment_count: usize,
    pinned_remittance_signers: [[u8; 32]; MAX_PINNED_REMITTANCE_SIGNERS], pinned_remittance_count: usize,
}
impl<const M: usize, const R: usize> Default for Branch4FiscalEscrowVault<M, R> { fn default() -> Self { Self::new() } }
impl<const M: usize, const R: usize> Branch4FiscalEscrowVault<M, R> {
    pub const fn new() -> Self {
        assert!(M > 0 && R > 0);
        Self {
            branch: VaultBranch::StatutoryFiscalEscrow, records: [EscrowRecord::EMPTY; M], record_count: 0,
            replay_ring: [[0u8; 32]; R], replay_epochs: [0u64; R], replay_plan_idx: [0usize; R],
            replay_occupied: [0u8; R], replay_head: 0, replay_len: 0,
            pinned_endpoints: [RemittanceEndpoint::EMPTY; MAX_PINNED_ENDPOINTS], pinned_endpoint_count: 0,
            pinned_itc_signers: [[0u8; 32]; MAX_PINNED_ITC_SIGNERS], pinned_itc_count: 0,
            pinned_adjustment_signers: [[0u8; 32]; MAX_PINNED_ADJUSTMENT_SIGNERS], pinned_adjustment_count: 0,
            pinned_remittance_signers: [[0u8; 32]; MAX_PINNED_REMITTANCE_SIGNERS], pinned_remittance_count: 0,
        }
    }
    pub const fn with_branch(branch: VaultBranch) -> Result<Self, TaxVaultError> {
        if branch as u8 != VaultBranch::StatutoryFiscalEscrow as u8 { Err(TaxVaultError::InvalidVaultBranch) } else { Ok(Self::new()) }
    }
    #[inline] pub const fn branch(&self) -> VaultBranch { self.branch }
    #[inline] pub const fn record_count(&self) -> usize { self.record_count }
    #[inline] pub const fn replay_count(&self) -> usize { self.replay_len }
    #[inline] fn ensure_branch4(&self) -> Result<(), TaxVaultError> {
        if self.branch == VaultBranch::StatutoryFiscalEscrow { Ok(()) } else { Err(TaxVaultError::InvalidVaultBranch) }
    }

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

    fn pin_digest<const N: usize>(table: &mut [[u8; 32]; N], count: &mut usize, pk_digest: [u8; 32]) -> Result<(), TaxVaultError> {
        if pk_digest == [0u8; 32] { return Err(TaxVaultError::InvalidMlDsaKeyOrSignature); }
        if table[..*count].iter().any(|p| ct_eq_32(p, &pk_digest)) { return Ok(()); }
        if *count >= N { return Err(TaxVaultError::PinTableFull); }
        table[*count] = pk_digest; *count += 1; Ok(())
    }
    pub fn pin_itc_signer(&mut self, pk_digest: [u8; 32]) -> Result<(), TaxVaultError> { Self::pin_digest(&mut self.pinned_itc_signers, &mut self.pinned_itc_count, pk_digest) }
    pub fn pin_adjustment_signer(&mut self, pk_digest: [u8; 32]) -> Result<(), TaxVaultError> { Self::pin_digest(&mut self.pinned_adjustment_signers, &mut self.pinned_adjustment_count, pk_digest) }
    pub fn pin_remittance_signer(&mut self, pk_digest: [u8; 32]) -> Result<(), TaxVaultError> { Self::pin_digest(&mut self.pinned_remittance_signers, &mut self.pinned_remittance_count, pk_digest) }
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
    fn replay_seen(&self, id: &[u8; 32]) -> bool {
        (0..R).any(|i| self.replay_occupied[i] == 1 && ct_eq_32(&self.replay_ring[i], id))
    }
    fn is_replay_evictable(&self, slot: usize, current_epoch: u64) -> bool {
        if self.replay_occupied[slot] == 0 { return true; }
        if self.replay_epochs[slot] >= current_epoch { return false; }
        let idx = self.replay_plan_idx[slot];
        if idx >= self.record_count || self.records[idx].occupied == 0 { return true; }
        matches!(EscrowState::from_u8(self.records[idx].instruction.escrow_state), Some(EscrowState::Remitted | EscrowState::Exempt))
    }
    fn record_replay(&mut self, id: [u8; 32], epoch: u64, plan_idx: usize) -> Result<(), TaxVaultError> {
        for off in 0..R {
            let s = (self.replay_head + off) % R;
            if self.replay_occupied[s] == 0 || (self.replay_len >= R && self.is_replay_evictable(s, epoch)) {
                let was_empty = self.replay_occupied[s] == 0;
                self.replay_ring[s] = id; self.replay_epochs[s] = epoch;
                self.replay_plan_idx[s] = plan_idx; self.replay_occupied[s] = 1;
                self.replay_head = (s + 1) % R;
                if was_empty { self.replay_len += 1; }
                return Ok(());
            }
        }
        Err(TaxVaultError::ReplayRingFull)
    }
    fn refresh_anchor(rec: &mut EscrowRecord) {
        rec.instruction.ql42_op_return_len = QL42_OP_RETURN_LEN as u8;
        rec.ql42_op_return = build_ql42_op_return_with_breakdown(
            &rec.instruction, &rec.split, rec.broker_fee_units,
            rec.principal_gst_escrow_units, rec.broker_gst_escrow_units,
        );
        rec.ql42_anchor_digest = ql42_anchor_digest(&rec.ql42_op_return);
    }

    fn insert_plan(
        &mut self, plan: &SemanticInstrumentSettlementPlan, endpoint: RemittanceEndpoint,
        rail_mode: SettlementRailMode, broker_fee: LeU128, principal_gst: LeU128, broker_gst: LeU128, dual_leg: bool,
    ) -> Result<&EscrowRecord, TaxVaultError> {
        self.ensure_branch4()?;
        if !plan.verdict.is_permitted() { return Err(TaxVaultError::VerdictNotPermitted); }
        if plan.reserved_flags != [0u8; 3] || plan.reserved_tail_pad != 0 { return Err(TaxVaultError::NonZeroPadding); }
        if u32::from(plan.carriage_rwt_bps) > qualia_tax::BASIS_POINTS_ONE_HUNDRED_PCT { return Err(TaxVaultError::InvalidCertValue); }
        if !self.is_endpoint_pinned(&endpoint) { return Err(TaxVaultError::UnpinnedRemittanceEndpoint); }
        if self.record_count >= M { return Err(TaxVaultError::VaultFull); }
        let plan_digest = compute_plan_digest(plan);
        if self.find_index(&plan_digest).is_some() { return Err(TaxVaultError::DuplicatePlan); }
        let net = plan.net_principal_micro_units.checked_add(plan.non_royalty_carriage_units).ok_or(TaxVaultError::ArithmeticOverflow)?;
        let (author_units, core_q42_units, coop_reserve_units) = compute_70_20_10_split_u128(net).ok_or(TaxVaultError::ArithmeticOverflow)?;
        let exempt = plan.verdict == JurisdictionalVerdict::PermittedUnderHumanitarianCarveOut
            && plan.tax_escrow_withholding_units == LeU128::ZERO && plan.tax_escrow_indirect_units == LeU128::ZERO;
        let split_flags = SPLIT_FLAG_CONSERVED_70_20_10
            | if exempt { SPLIT_FLAG_EXEMPT_ZERO_RWT } else { 0 }
            | if dual_leg { SPLIT_FLAG_DUAL_LEG_BROKERED } else { 0 };
        let split = SettlementOutputSplit { author_units, core_q42_units, coop_reserve_units, split_flags, reserved_pad: [0u8; 4] };
        if !split.verify_conservation(net) { return Err(TaxVaultError::ConservationMismatch); }
        let flags = ESCROW_FLAG_BRANCH4_LOCKED
            | if exempt { ESCROW_FLAG_PLAN_EXEMPT } else { 0 }
            | if dual_leg { ESCROW_FLAG_DUAL_LEG_BROKERED } else { 0 };
        let instruction = TaxEscrowInstruction {
            plan_digest, endpoint, escrowed_rwt_units: plan.tax_escrow_withholding_units,
            escrowed_gst_units: plan.tax_escrow_indirect_units, net_distributable_units: net,
            epoch: plan.effective_tai64n_epoch, rail_mode: rail_mode.as_u8(),
            escrow_state: if exempt { EscrowState::Exempt.as_u8() } else { EscrowState::Escrowed.as_u8() },
            ql42_op_return_len: QL42_OP_RETURN_LEN as u8, flags, reserved_pad: [0u8; 12],
        };
        let mut rec = EscrowRecord {
            instruction, split, broker_fee_units: broker_fee,
            principal_gst_escrow_units: principal_gst, broker_gst_escrow_units: broker_gst,
            last_adjustment_nonce: 0, ql42_op_return: [0u8; QL42_OP_RETURN_LEN],
            ql42_anchor_digest: [0u8; 32], occupied: 1, _pad: [0u8; 4],
        };
        Self::refresh_anchor(&mut rec);
        let idx = self.record_count; self.records[idx] = rec; self.record_count += 1; Ok(&self.records[idx])
    }

    pub fn escrow_settlement_plan(
        &mut self, plan: &SemanticInstrumentSettlementPlan, endpoint: RemittanceEndpoint, rail_mode: SettlementRailMode,
    ) -> Result<&EscrowRecord, TaxVaultError> {
        self.insert_plan(plan, endpoint, rail_mode, LeU128::ZERO, plan.tax_escrow_indirect_units, LeU128::ZERO, false)
    }

    /// Escrows a dual-leg brokered plan preserving `broker_fee_units`, `principal_gst_escrow_units`, and `broker_gst_escrow_units`.
    pub fn escrow_dual_leg_settlement(
        &mut self, breakdown: &DualLegSettlementBreakdown, endpoint: RemittanceEndpoint, rail_mode: SettlementRailMode,
    ) -> Result<&EscrowRecord, TaxVaultError> {
        let sum_gst = breakdown.principal_gst_escrow_units.checked_add(breakdown.broker_gst_escrow_units).ok_or(TaxVaultError::ArithmeticOverflow)?;
        if sum_gst != breakdown.total_gst_escrow_units || sum_gst != breakdown.plan.tax_escrow_indirect_units {
            return Err(TaxVaultError::ConservationMismatch);
        }
        self.insert_plan(&breakdown.plan, endpoint, rail_mode, breakdown.broker_fee_units, breakdown.principal_gst_escrow_units, breakdown.broker_gst_escrow_units, true)
    }

    /// Applies a pre-remittance adjustment authorized by two distinct pinned `ML-DSA-65` signers,
    /// enforced via per-plan strictly monotonic `nonce` (never bricks globally on `REPLAY_RING`),
    /// and proportionally scales `net_distributable_units`, `split`, and dual-leg fields.
    pub fn apply_adjustment(
        &mut self, adj: &TaxEscrowAdjustment, nonce: u64,
        fiduciary_a: &ItcOffsetCosign, fiduciary_b: &ItcOffsetCosign,
    ) -> Result<&EscrowRecord, TaxVaultError> {
        self.ensure_branch4()?;
        if adj.reserved_pad != [0u8; 7] { return Err(TaxVaultError::NonZeroPadding); }
        if adj.adjustment_id == [0u8; 32] { return Err(TaxVaultError::InvalidAdjustmentId); }
        if adj.refund_rwt_units == LeU128::ZERO && adj.refund_gst_units == LeU128::ZERO { return Err(TaxVaultError::ZeroAdjustmentAmount); }
        if ct_eq_32(&fiduciary_a.signer_pk_digest, &fiduciary_b.signer_pk_digest) || fiduciary_a.signer_pk == fiduciary_b.signer_pk {
            return Err(TaxVaultError::DuplicateAdjustmentCosigner);
        }
        let idx = self.find_mutable_index(&adj.plan_digest)?;
        let prev_nonce = self.records[idx].last_adjustment_nonce;
        if nonce <= prev_nonce { return Err(TaxVaultError::NonMonotonicAdjustmentNonce { prev: prev_nonce, next: nonce }); }
        if adj.adjustment_epoch < self.records[idx].instruction.epoch { return Err(TaxVaultError::InvalidEpoch); }
        let digest = adjustment_signing_digest(adj, nonce);
        let trusted = &self.pinned_adjustment_signers[..self.pinned_adjustment_count];
        verify_mldsa_cosign_with_ctx(&digest, CTX_BRANCH4_ADJUSTMENT, fiduciary_a, trusted, TaxVaultError::UntrustedAdjustmentSigner)?;
        verify_mldsa_cosign_with_ctx(&digest, CTX_BRANCH4_ADJUSTMENT, fiduciary_b, trusted, TaxVaultError::UntrustedAdjustmentSigner)?;
        let old_rwt = self.records[idx].instruction.escrowed_rwt_units;
        let old_gst = self.records[idx].instruction.escrowed_gst_units;
        let new_rwt = old_rwt.checked_sub(adj.refund_rwt_units).ok_or(TaxVaultError::RefundExceedsEscrowed)?;
        let new_gst = old_gst.checked_sub(adj.refund_gst_units).ok_or(TaxVaultError::RefundExceedsEscrowed)?;
        let old_net = self.records[idx].instruction.net_distributable_units;
        let gross_ex_gst = old_net.checked_add(old_rwt).ok_or(TaxVaultError::ArithmeticOverflow)?;
        let new_net = gross_ex_gst.checked_sub(new_rwt).ok_or(TaxVaultError::ConservationMismatch)?;
        let (author_units, core_q42_units, coop_reserve_units) = compute_70_20_10_split_u128(new_net).ok_or(TaxVaultError::ArithmeticOverflow)?;
        let rec = &mut self.records[idx];
        let (new_p_gst, new_b_gst) = if new_gst == LeU128::ZERO || old_gst == LeU128::ZERO {
            (LeU128::ZERO, LeU128::ZERO)
        } else if new_gst == old_gst {
            (rec.principal_gst_escrow_units, rec.broker_gst_escrow_units)
        } else {
            let p = LeU128::from_u128(mul_div_round_half_up_u128(rec.principal_gst_escrow_units.to_u128(), new_gst.to_u128(), old_gst.to_u128()).ok_or(TaxVaultError::ArithmeticOverflow)?);
            (p, new_gst.checked_sub(p).ok_or(TaxVaultError::ConservationMismatch)?)
        };
        rec.instruction.escrowed_rwt_units = new_rwt; rec.instruction.escrowed_gst_units = new_gst;
        rec.instruction.net_distributable_units = new_net;
        rec.instruction.epoch = adj.adjustment_epoch;
        rec.instruction.escrow_state = if new_rwt == LeU128::ZERO && new_gst == LeU128::ZERO { EscrowState::Exempt.as_u8() } else { EscrowState::Adjusted.as_u8() };
        rec.split = SettlementOutputSplit { author_units, core_q42_units, coop_reserve_units, split_flags: rec.split.split_flags, reserved_pad: [0u8; 4] };
        rec.principal_gst_escrow_units = new_p_gst; rec.broker_gst_escrow_units = new_b_gst;
        rec.last_adjustment_nonce = nonce;
        Self::refresh_anchor(rec); Ok(rec)
    }

    /// Remits escrowed funds to a pinned endpoint only with a verified signed treasury/bank receipt proof.
    pub fn remit_to_endpoint(
        &mut self, plan_digest: &[u8; 32], target: &RemittanceEndpoint,
        epoch: u64, proof: &RemittanceReceiptProof,
    ) -> Result<&EscrowRecord, TaxVaultError> {
        self.ensure_branch4()?;
        if !self.is_endpoint_pinned(target) { return Err(TaxVaultError::UnpinnedRemittanceEndpoint); }
        if proof.bank_receipt_ref == [0u8; 32] { return Err(TaxVaultError::InvalidRemittanceProof); }
        let idx = self.find_mutable_index(plan_digest)?;
        if !target.matches(&self.records[idx].instruction.endpoint) { return Err(TaxVaultError::EndpointMismatch); }
        if self.records[idx].instruction.escrowed_rwt_units == LeU128::ZERO
            && self.records[idx].instruction.escrowed_gst_units == LeU128::ZERO
        {
            return Err(TaxVaultError::ExemptEscrowLocked);
        }
        if epoch < self.records[idx].instruction.epoch { return Err(TaxVaultError::InvalidEpoch); }
        let digest = remittance_receipt_digest(
            plan_digest, target, self.records[idx].instruction.escrowed_rwt_units,
            self.records[idx].instruction.escrowed_gst_units, epoch, &proof.bank_receipt_ref,
        );
        let trusted = &self.pinned_remittance_signers[..self.pinned_remittance_count];
        verify_mldsa_cosign_with_ctx(&digest, CTX_BRANCH4_REMITTANCE, &proof.attestation, trusted, TaxVaultError::UntrustedRemittanceSigner)?;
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
        if ct_eq_32(&signer_a.signer_pk_digest, &signer_b.signer_pk_digest) || signer_a.signer_pk == signer_b.signer_pk {
            return Err(TaxVaultError::DuplicateItcCosigner);
        }
        let digest = itc_offset_signing_digest(plan_digest, offset_rwt, offset_gst, epoch, &counter_claim_digest);
        if self.replay_seen(&digest) { return Err(TaxVaultError::DuplicateAdjustmentReplay); }
        let idx = self.find_mutable_index(plan_digest)?;
        if epoch < self.records[idx].instruction.epoch { return Err(TaxVaultError::InvalidEpoch); }
        let new_rwt = self.records[idx].instruction.escrowed_rwt_units.checked_sub(offset_rwt).ok_or(TaxVaultError::OffsetExceedsEscrowed)?;
        let new_gst = self.records[idx].instruction.escrowed_gst_units.checked_sub(offset_gst).ok_or(TaxVaultError::OffsetExceedsEscrowed)?;
        let trusted = &self.pinned_itc_signers[..self.pinned_itc_count];
        verify_mldsa_cosign_with_ctx(&digest, CTX_BRANCH4_ITC_OFFSET, signer_a, trusted, TaxVaultError::UntrustedItcCosigner)?;
        verify_mldsa_cosign_with_ctx(&digest, CTX_BRANCH4_ITC_OFFSET, signer_b, trusted, TaxVaultError::UntrustedItcCosigner)?;
        self.record_replay(digest, epoch, idx)?;
        let rec = &mut self.records[idx];
        rec.instruction.escrowed_rwt_units = new_rwt; rec.instruction.escrowed_gst_units = new_gst;
        rec.instruction.epoch = epoch; rec.instruction.flags |= ESCROW_FLAG_ITC_OFFSET_SETTLED;
        rec.instruction.escrow_state = if new_rwt == LeU128::ZERO && new_gst == LeU128::ZERO { EscrowState::Remitted.as_u8() } else { EscrowState::Adjusted.as_u8() };
        Self::refresh_anchor(rec); Ok(rec)
    }
}

#[cfg(test)] mod tests;
