// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` vital-work semantic currency validation, 24h physiological dignity bounds,
//! pinned `ML-DSA-65` worker + co-attestation, consensus-rooted `.hmc` / history verification,
//! trust-graph max-flow redemption gating, and surplus demurrage.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod max_flow;
pub mod validation;

#[cfg(test)]
mod tests;

pub use max_flow::{edmonds_karp_max_flow, TrustEdge, MAX_TRUST_EDGES, MAX_TRUST_NODES};
pub use qualia_vault::{
    ct_eq_32, decode_mldsa65_vk, encode_mldsa65_vk, LeU128, BASIS_POINTS_ONE_HUNDRED_PCT,
    ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};
pub use validation::{
    compute_consensus_leaf, compute_trust_graph_root, compute_window_history_root,
    hash_consensus_pair, history_signing_digest, verify_consensus_receipt_proof,
    AuthenticatedWindowHistory, EndorsementReplayGuard, CTX_VITAL_WORK_WORKER,
    CTX_WINDOW_HISTORY, MAX_ENDORSEMENT_HISTORY, MAX_HISTORY_STALENESS_SECS, MAX_TRACKED_ANCHORS,
    MAX_TRACKED_WORKERS,
};
use validation::{
    is_pinned_digest, verify_authenticated_history, verify_hmc_container_binding,
    verify_mldsa65_sig,
};

/// Rolling 24-hour window duration in Unix seconds.
pub const WINDOW_24H_SECONDS: u64 = 86_400;
/// Hard physiological daily ceiling in minutes (`10 * 60 = 600` min; Volume II / Sheet 1 dignity cap).
pub const MAX_24H_WORK_MINUTES: u32 = 600;
/// FIPS 204 context string for vital-work co-signer attestations.
pub const CTX_VITAL_WORK_ISSUANCE: &[u8] = b"qualia:currency:vital-work-issuance:v1";
/// FIPS 204 context string for anchor fiduciary reserve endorsements.
pub const CTX_ANCHOR_ENDORSEMENT: &[u8] = b"qualia:currency:anchor-endorsement:v1";

/// Eligible vital societal work domain taxonomy (`qlab:VitalWorkDomain`).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum VitalWorkDomain {
    DirectHumanCare = 0,
    EcologicalStewardship = 1,
    RegionalResilienceDuty = 2,
    CommunityInfrastructure = 3,
    EpistemicAndCulturalCommons = 4,
}

impl VitalWorkDomain {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::DirectHumanCare),
            1 => Some(Self::EcologicalStewardship),
            2 => Some(Self::RegionalResilienceDuty),
            3 => Some(Self::CommunityInfrastructure),
            4 => Some(Self::EpistemicAndCulturalCommons),
            _ => None,
        }
    }

    /// Domain-specific ceiling on mintable micro-units per attested minute.
    #[inline]
    pub const fn max_units_per_minute(self) -> u64 {
        match self {
            Self::DirectHumanCare => 6_000,
            Self::EcologicalStewardship => 5_000,
            Self::RegionalResilienceDuty => 6_500,
            Self::CommunityInfrastructure => 5_500,
            Self::EpistemicAndCulturalCommons => 4_500,
        }
    }

    /// Strict domain <-> witness mode compatibility policy.
    #[inline]
    pub const fn allows_witness_mode(self, mode: WitnessMode) -> bool {
        match self {
            Self::DirectHumanCare => matches!(
                mode,
                WitnessMode::BilateralBeneficiaryCoSign | WitnessMode::AnchorFiduciaryEndorsement
            ),
            Self::EcologicalStewardship
            | Self::RegionalResilienceDuty
            | Self::CommunityInfrastructure => matches!(
                mode,
                WitnessMode::SiteStewardQuorumHmc | WitnessMode::AnchorFiduciaryEndorsement
            ),
            Self::EpistemicAndCulturalCommons => matches!(
                mode,
                WitnessMode::PeerEpistemicMerge | WitnessMode::AnchorFiduciaryEndorsement
            ),
        }
    }
}

/// Ledger tranche isolating peer mutual credit from anchor-backed reserve redemptions.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CurrencyTranche {
    CommunityReciprocity = 0,
    ReserveRedeemable = 1,
}

impl CurrencyTranche {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline] pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::CommunityReciprocity),
            1 => Some(Self::ReserveRedeemable),
            _ => None,
        }
    }
}

/// Dignity-preserving verification mode (`qcur:WitnessMode`).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum WitnessMode {
    BilateralBeneficiaryCoSign = 0,
    SiteStewardQuorumHmc = 1,
    PeerEpistemicMerge = 2,
    AnchorFiduciaryEndorsement = 3,
}

impl WitnessMode {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
}

/// Errors produced during vital-work issuance, reserve authorization, conversion, or demurrage.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CurrencyError {
    ZeroDurationOrAmount,
    Physiological24hCapExceeded { window_minutes: u32 },
    RateCapExceeded { minted: u64, max_allowed: u64 },
    DomainWitnessModeMismatch,
    InvalidWindowTimestamp,
    UntrustedLedgerHistoryKey,
    InvalidLedgerHistoryRoot,
    StaleWindowHistory,
    UntrustedConsensusRoot,
    InvalidConsensusProof,
    SelfMintingForbidden,
    InsufficientCoSigners,
    DuplicateCoSigner,
    UntrustedCoSignerKey,
    InvalidMlDsaKeyOrSignature,
    MissingHmcSiteProof,
    UntrustedAnchorKey,
    ExpiredAnchorEndorsement,
    ClusterRootMismatch,
    NodeIdentityBindingMismatch,
    EndorsementAlreadyRedeemed,
    ReplayedEndorsementNonce,
    ReplayGuardCapacityFull,
    CrossDomainConversionForbidden,
    FiatConversionForbidden,
    InvalidBasisPoints,
    InvalidTrustGraph,
    RedemptionExceedsTrustFlow { requested: u64, max_flow: u64 },
    ArithmeticOverflow,
}

/// Prior issuance entry used when accumulating the rolling 24-hour physiological window.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PriorWindowEntry {
    pub issued_at_epoch: u64,
    pub duration_minutes: u32,
}

/// Detached `ML-DSA-65` co-signer attestation binding `signer_id = blake3(signer_pk)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoSignerAttestation {
    pub signer_id: [u8; 32],
    pub signer_pk: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
}

/// Vital-work issuance request validated before minting mutual-credit or reserve-backed units.
#[derive(Copy, Clone, Debug)]
pub struct VitalWorkIssuanceRequest<'a> {
    pub worker_id: [u8; 32],
    pub worker_pk: [u8; ML_DSA_65_PK_LEN],
    pub worker_signature: [u8; ML_DSA_65_SIG_LEN],
    pub domain: VitalWorkDomain,
    pub tranche: CurrencyTranche,
    pub witness_mode: WitnessMode,
    pub duration_minutes: u32,
    pub minted_units: u64,
    pub issued_at_epoch: u64,
    pub hmc_site_proof_digest: Option<[u8; 32]>,
    pub hmc_container_bytes: Option<&'a [u8]>,
    pub hmc_issuer_pk: Option<&'a [u8; ML_DSA_65_PK_LEN]>,
    pub consensus_root: [u8; 32],
    pub consensus_proof_branch: &'a [[u8; 32]],
    pub trusted_consensus_roots: &'a [[u8; 32]],
    pub prior_window_entries: &'a [PriorWindowEntry],
    pub authenticated_history: &'a AuthenticatedWindowHistory,
    pub trusted_ledger_pk_digests: &'a [[u8; 32]],
    pub co_signers: &'a [CoSignerAttestation],
    pub trusted_peer_pk_digests: &'a [[u8; 32]],
}

/// Verified vital-work issuance receipt emitted on success.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct VitalWorkIssuanceReceipt {
    pub issuance_digest: [u8; 32],
    pub worker_id: [u8; 32],
    pub domain: VitalWorkDomain,
    pub tranche: CurrencyTranche,
    pub minted_units: u64,
    pub window_minutes_total: u32,
    pub issued_at_epoch: u64,
}

/// Institutional anchor fiduciary endorsement authorizing reserve-redeemable clearing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnchorFiduciaryEndorsement {
    pub anchor_id: [u8; 32],
    pub anchor_pk: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
    pub cluster_root: [u8; 32],
    pub endorsed_cap_units: u64,
    pub nonce: u64,
    pub expiry_epoch: u64,
}

/// Authorized reserve redemption bounded by both anchor cap and trust-graph max-flow.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ReserveRedemptionAuthorization {
    pub authorized_units: u64,
    pub max_flow_capacity: u64,
    pub anchor_id: [u8; 32],
}

/// Exact-conservation output from applying surplus demurrage above `respite_buffer_units`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DemurrageOutcome {
    pub remaining_balance: LeU128,
    pub recycled_to_commons_pool: LeU128,
    pub protected_respite_units: LeU128,
}

/// Computes the canonical BLAKE3 message digest signed by the worker and co-signers.
pub fn issuance_signing_digest(req: &VitalWorkIssuanceRequest<'_>) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-currency/vital-work-issuance/v2\0");
    h.update(&req.worker_id);
    h.update(&[req.domain.as_u8(), req.tranche.as_u8(), req.witness_mode.as_u8()]);
    h.update(&req.duration_minutes.to_le_bytes());
    h.update(&req.minted_units.to_le_bytes());
    h.update(&req.issued_at_epoch.to_le_bytes());
    h.update(&req.authenticated_history.sequence_no.to_le_bytes());
    h.update(&req.authenticated_history.prev_snapshot_digest);
    h.update(&req.authenticated_history.history_root);
    h.update(&req.consensus_root);
    match req.hmc_site_proof_digest {
        Some(ref d) => { h.update(&[1u8]); h.update(d); }
        None => { h.update(&[0u8]); h.update(&[0u8; 32]); }
    }
    *h.finalize().as_bytes()
}

/// Computes the canonical BLAKE3 message digest signed by an anchor fiduciary for reserve clearing.
pub fn anchor_endorsement_digest(
    claimant_id: &[u8; 32], anchor_id: &[u8; 32], cluster_root: &[u8; 32],
    endorsed_cap_units: u64, nonce: u64, expiry_epoch: u64,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-currency/anchor-endorsement/v2\0");
    h.update(claimant_id);
    h.update(anchor_id);
    h.update(cluster_root);
    h.update(&endorsed_cap_units.to_le_bytes());
    h.update(&nonce.to_le_bytes());
    h.update(&expiry_epoch.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Validates vital-work issuance against 24h physiological bounds, domain rate cap,
/// domain <-> witness mode mapping, authenticated ledger history, `.hmc` / consensus proof,
/// worker `ML-DSA-65` signature, and distinct pinned co-signers (`>= 2` for site steward quorum).
pub fn validate_vital_work_issuance(
    req: &VitalWorkIssuanceRequest<'_>,
    replay_guard: &mut EndorsementReplayGuard,
) -> Result<VitalWorkIssuanceReceipt, CurrencyError> {
    if req.duration_minutes == 0 || req.minted_units == 0 {
        return Err(CurrencyError::ZeroDurationOrAmount);
    }
    if req.duration_minutes > MAX_24H_WORK_MINUTES {
        return Err(CurrencyError::Physiological24hCapExceeded { window_minutes: req.duration_minutes });
    }
    if !req.domain.allows_witness_mode(req.witness_mode) {
        return Err(CurrencyError::DomainWitnessModeMismatch);
    }
    let max_allowed_u128 = (req.duration_minutes as u128)
        .checked_mul(req.domain.max_units_per_minute() as u128)
        .ok_or(CurrencyError::ArithmeticOverflow)?;
    let max_allowed = u64::try_from(max_allowed_u128).unwrap_or(u64::MAX);
    if req.minted_units > max_allowed {
        return Err(CurrencyError::RateCapExceeded { minted: req.minted_units, max_allowed });
    }
    let worker_pk_digest = *blake3::hash(&req.worker_pk).as_bytes();
    if !ct_eq_32(&worker_pk_digest, &req.worker_id) {
        return Err(CurrencyError::InvalidMlDsaKeyOrSignature);
    }
    replay_guard.evict_expired(req.issued_at_epoch);
    verify_authenticated_history(
        &req.worker_id, req.issued_at_epoch, req.prior_window_entries,
        req.authenticated_history, req.trusted_ledger_pk_digests,
    )?;
    replay_guard.check_worker_history(&req.worker_id, req.authenticated_history)?;
    let mut window_minutes: u32 = 0;
    for entry in req.prior_window_entries {
        if entry.issued_at_epoch > req.issued_at_epoch {
            return Err(CurrencyError::InvalidWindowTimestamp);
        }
        if req.issued_at_epoch - entry.issued_at_epoch < WINDOW_24H_SECONDS {
            window_minutes = window_minutes.checked_add(entry.duration_minutes).ok_or(CurrencyError::ArithmeticOverflow)?;
        }
    }
    let total_minutes = window_minutes.checked_add(req.duration_minutes).ok_or(CurrencyError::ArithmeticOverflow)?;
    if total_minutes > MAX_24H_WORK_MINUTES {
        return Err(CurrencyError::Physiological24hCapExceeded { window_minutes: total_minutes });
    }
    if let Some(issuer_pk) = req.hmc_issuer_pk {
        let hmc_issuer_digest = *blake3::hash(issuer_pk).as_bytes();
        if ct_eq_32(&hmc_issuer_digest, &worker_pk_digest) {
            return Err(CurrencyError::SelfMintingForbidden);
        }
    }
    if matches!(req.witness_mode, WitnessMode::SiteStewardQuorumHmc | WitnessMode::PeerEpistemicMerge) {
        let Some(ref receipt_digest) = req.hmc_site_proof_digest else {
            return Err(CurrencyError::MissingHmcSiteProof);
        };
        if ct_eq_32(receipt_digest, &[0u8; 32]) {
            return Err(CurrencyError::MissingHmcSiteProof);
        }
        if matches!(req.witness_mode, WitnessMode::SiteStewardQuorumHmc) {
            let (Some(bytes), Some(issuer_pk)) = (req.hmc_container_bytes, req.hmc_issuer_pk) else {
                return Err(CurrencyError::MissingHmcSiteProof);
            };
            verify_hmc_container_binding(bytes, issuer_pk, receipt_digest, req.trusted_peer_pk_digests)?;
        }
        verify_consensus_receipt_proof(
            receipt_digest, req.consensus_proof_branch, &req.consensus_root, req.trusted_consensus_roots,
        )?;
    }
    let min_co_signers = if matches!(req.witness_mode, WitnessMode::SiteStewardQuorumHmc) { 2 } else { 1 };
    if req.co_signers.len() < min_co_signers {
        return Err(CurrencyError::InsufficientCoSigners);
    }
    let msg = issuance_signing_digest(req);
    verify_mldsa65_sig(&req.worker_pk, &req.worker_signature, &msg, CTX_VITAL_WORK_WORKER)?;
    for (idx, cs) in req.co_signers.iter().enumerate() {
        if ct_eq_32(&cs.signer_id, &req.worker_id) { return Err(CurrencyError::SelfMintingForbidden); }
        for prev in &req.co_signers[..idx] {
            if ct_eq_32(&prev.signer_id, &cs.signer_id) || prev.signer_pk == cs.signer_pk {
                return Err(CurrencyError::DuplicateCoSigner);
            }
        }
        let pk_digest = *blake3::hash(&cs.signer_pk).as_bytes();
        if !ct_eq_32(&cs.signer_id, &pk_digest) { return Err(CurrencyError::InvalidMlDsaKeyOrSignature); }
        if !is_pinned_digest(&cs.signer_id, req.trusted_peer_pk_digests) { return Err(CurrencyError::UntrustedCoSignerKey); }
        verify_mldsa65_sig(&cs.signer_pk, &cs.signature, &msg, CTX_VITAL_WORK_ISSUANCE)?;
    }
    replay_guard.record_worker_history(&req.worker_id, req.authenticated_history, req.issued_at_epoch)?;
    Ok(VitalWorkIssuanceReceipt {
        issuance_digest: msg, worker_id: req.worker_id, domain: req.domain,
        tranche: req.tranche, minted_units: req.minted_units,
        window_minutes_total: total_minutes, issued_at_epoch: req.issued_at_epoch,
    })
}

/// Authorizes reserve clearing verifying tranche eligibility, pinned anchor `ML-DSA-65`
/// endorsement, canonical sorted trust-graph root commitment, node-identity binding,
/// single-use endorsement replay protection, and Edmonds-Karp trust-graph max-flow.
#[allow(clippy::too_many_arguments)]
pub fn authorize_reserve_redemption(
    claimant_id: &[u8; 32], requested_units: u64, tranche: CurrencyTranche, now_epoch: u64,
    endorsement: &AnchorFiduciaryEndorsement, trusted_anchor_pk_digests: &[[u8; 32]],
    trust_node_count: usize, node_ids: &[[u8; 32]], trust_edges: &[TrustEdge],
    source_node: u8, sink_node: u8, replay_guard: &mut EndorsementReplayGuard,
) -> Result<ReserveRedemptionAuthorization, CurrencyError> {
    if tranche != CurrencyTranche::ReserveRedeemable { return Err(CurrencyError::FiatConversionForbidden); }
    if requested_units == 0 { return Err(CurrencyError::ZeroDurationOrAmount); }
    if now_epoch > endorsement.expiry_epoch
        || endorsement.expiry_epoch > now_epoch.saturating_add(WINDOW_24H_SECONDS)
    {
        return Err(CurrencyError::ExpiredAnchorEndorsement);
    }
    let pk_digest = *blake3::hash(&endorsement.anchor_pk).as_bytes();
    if !ct_eq_32(&endorsement.anchor_id, &pk_digest) { return Err(CurrencyError::InvalidMlDsaKeyOrSignature); }
    if !is_pinned_digest(&endorsement.anchor_id, trusted_anchor_pk_digests) { return Err(CurrencyError::UntrustedAnchorKey); }
    let canonical_root = compute_trust_graph_root(trust_node_count, node_ids, trust_edges)?;
    if !ct_eq_32(&canonical_root, &endorsement.cluster_root) { return Err(CurrencyError::ClusterRootMismatch); }
    let (src_idx, snk_idx) = (source_node as usize, sink_node as usize);
    if src_idx >= trust_node_count || snk_idx >= trust_node_count || src_idx == snk_idx {
        return Err(CurrencyError::InvalidTrustGraph);
    }
    if !ct_eq_32(&node_ids[src_idx], claimant_id) || !ct_eq_32(&node_ids[snk_idx], &endorsement.anchor_id) {
        return Err(CurrencyError::NodeIdentityBindingMismatch);
    }
    let msg = anchor_endorsement_digest(
        claimant_id, &endorsement.anchor_id, &endorsement.cluster_root,
        endorsement.endorsed_cap_units, endorsement.nonce, endorsement.expiry_epoch,
    );
    replay_guard.evict_expired(now_epoch);
    replay_guard.check_available(&endorsement.anchor_id, endorsement.nonce, &msg)?;
    verify_mldsa65_sig(&endorsement.anchor_pk, &endorsement.signature, &msg, CTX_ANCHOR_ENDORSEMENT)?;
    let max_flow = edmonds_karp_max_flow(trust_node_count, trust_edges, source_node, sink_node)?;
    let ceiling = max_flow.min(endorsement.endorsed_cap_units);
    if requested_units > ceiling {
        return Err(CurrencyError::RedemptionExceedsTrustFlow { requested: requested_units, max_flow: ceiling });
    }
    replay_guard.record(&endorsement.anchor_id, endorsement.nonce, &msg, now_epoch)?;
    Ok(ReserveRedemptionAuthorization { authorized_units: requested_units, max_flow_capacity: max_flow, anchor_id: endorsement.anchor_id })
}

/// Enforces strict same-tranche AND same-domain separation (forbids swapping across sub-domains).
#[inline]
pub const fn validate_domain_conversion(
    from_domain: VitalWorkDomain, from_tranche: CurrencyTranche,
    to_domain: VitalWorkDomain, to_tranche: CurrencyTranche,
) -> Result<(), CurrencyError> {
    if from_tranche as u8 != to_tranche as u8 || from_domain as u8 != to_domain as u8 {
        return Err(CurrencyError::CrossDomainConversionForbidden);
    }
    Ok(())
}

/// Applies gentle basis-point demurrage strictly to surplus balances above `respite_buffer_units`,
/// preserving exact conservation (`remaining_balance + recycled_to_commons_pool == balance`).
pub fn apply_surplus_demurrage(
    balance: LeU128, respite_buffer_units: LeU128, demurrage_bps: u32,
) -> Result<DemurrageOutcome, CurrencyError> {
    if demurrage_bps > BASIS_POINTS_ONE_HUNDRED_PCT { return Err(CurrencyError::InvalidBasisPoints); }
    if !balance.gt(respite_buffer_units) {
        return Ok(DemurrageOutcome {
            remaining_balance: balance, recycled_to_commons_pool: LeU128::ZERO, protected_respite_units: balance,
        });
    }
    let surplus = balance.checked_sub(respite_buffer_units).ok_or(CurrencyError::ArithmeticOverflow)?;
    let recycled = surplus.mul_bps_round_half_up(demurrage_bps).ok_or(CurrencyError::ArithmeticOverflow)?;
    let remaining = balance.checked_sub(recycled).ok_or(CurrencyError::ArithmeticOverflow)?;
    Ok(DemurrageOutcome { remaining_balance: remaining, recycled_to_commons_pool: recycled, protected_respite_units: respite_buffer_units })
}

#[cfg(test)]
mod r6_tests {
    use super::*;
    use qualia_vault::{VaultBranch, VaultMasterSeed};
    #[test]
    fn anchor_endorsement_expiry_capped_at_24h_replay_window() {
        let claimant = [0x44u8; 32];
        let (sk, vk) = VaultMasterSeed::from_bytes([0x77; 32]).derive_mldsa65_keypair(VaultBranch::MutualCredit, 1, b"anchor");
        let anchor_pk = encode_mldsa65_vk(&vk);
        let anchor_id = *blake3::hash(&anchor_pk).as_bytes();
        let nodes = [claimant, anchor_id];
        let edges = [TrustEdge { from: 0, to: 1, capacity: 1_000 }];
        let root = compute_trust_graph_root(2, &nodes, &edges).unwrap();
        let now = 400_000u64;
        let make_end = |nonce: u64, exp: u64| {
            let msg = anchor_endorsement_digest(&claimant, &anchor_id, &root, 1_000, nonce, exp);
            let sig = sk.sign_deterministic(&msg, CTX_ANCHOR_ENDORSEMENT).unwrap();
            let mut sb = [0u8; ML_DSA_65_SIG_LEN];
            sb.copy_from_slice(sig.encode().as_slice());
            AnchorFiduciaryEndorsement { anchor_id, anchor_pk, signature: sb, cluster_root: root, endorsed_cap_units: 1_000, nonce, expiry_epoch: exp }
        };
        let mut guard = EndorsementReplayGuard::new();
        let e_ok = make_end(1, now + WINDOW_24H_SECONDS);
        assert!(authorize_reserve_redemption(&claimant, 100, CurrencyTranche::ReserveRedeemable, now, &e_ok, &[anchor_id], 2, &nodes, &edges, 0, 1, &mut guard).is_ok());
        let e_far = make_end(2, now + WINDOW_24H_SECONDS + 1);
        assert_eq!(authorize_reserve_redemption(&claimant, 100, CurrencyTranche::ReserveRedeemable, now, &e_far, &[anchor_id], 2, &nodes, &edges, 0, 1, &mut guard), Err(CurrencyError::ExpiredAnchorEndorsement));
    }
}
