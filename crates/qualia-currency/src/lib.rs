// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` vital-work semantic currency validation, 24h physiological dignity bounds,
//! pinned `ML-DSA-65` co-attestation, trust-graph max-flow redemption gating, and surplus demurrage.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod max_flow;

pub use max_flow::{edmonds_karp_max_flow, TrustEdge, MAX_TRUST_EDGES, MAX_TRUST_NODES};
pub use qualia_vault::{
    ct_eq_32, decode_mldsa65_vk, encode_mldsa65_vk, LeU128, BASIS_POINTS_ONE_HUNDRED_PCT,
    ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

use ml_dsa::{EncodedSignature, MlDsa65, Signature as MlDsaSignature};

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
    InvalidWindowTimestamp,
    SelfMintingForbidden,
    InsufficientCoSigners,
    DuplicateCoSigner,
    UntrustedCoSignerKey,
    InvalidMlDsaKeyOrSignature,
    MissingHmcSiteProof,
    UntrustedAnchorKey,
    ExpiredAnchorEndorsement,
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
    pub domain: VitalWorkDomain,
    pub tranche: CurrencyTranche,
    pub witness_mode: WitnessMode,
    pub duration_minutes: u32,
    pub minted_units: u64,
    pub issued_at_epoch: u64,
    pub hmc_site_proof_digest: Option<[u8; 32]>,
    pub prior_window_entries: &'a [PriorWindowEntry],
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

fn is_pinned_digest(digest: &[u8; 32], trusted: &[[u8; 32]]) -> bool {
    let mut found = false;
    for candidate in trusted {
        found |= ct_eq_32(digest, candidate);
    }
    found
}

fn verify_mldsa65_sig(
    pk_bytes: &[u8; ML_DSA_65_PK_LEN],
    sig_bytes: &[u8; ML_DSA_65_SIG_LEN],
    msg: &[u8; 32],
    ctx: &[u8],
) -> Result<(), CurrencyError> {
    let vk = decode_mldsa65_vk(pk_bytes).map_err(|_| CurrencyError::InvalidMlDsaKeyOrSignature)?;
    let enc_sig = EncodedSignature::<MlDsa65>::try_from(sig_bytes.as_slice())
        .map_err(|_| CurrencyError::InvalidMlDsaKeyOrSignature)?;
    let sig =
        MlDsaSignature::<MlDsa65>::decode(&enc_sig).ok_or(CurrencyError::InvalidMlDsaKeyOrSignature)?;
    if !vk.verify_with_context(msg, ctx, &sig) {
        return Err(CurrencyError::InvalidMlDsaKeyOrSignature);
    }
    Ok(())
}

/// Computes the canonical BLAKE3 message digest signed by vital-work co-signers.
pub fn issuance_signing_digest(req: &VitalWorkIssuanceRequest<'_>) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-currency/vital-work-issuance/v1\0");
    h.update(&req.worker_id);
    h.update(&[req.domain.as_u8(), req.tranche.as_u8(), req.witness_mode.as_u8()]);
    h.update(&req.duration_minutes.to_le_bytes());
    h.update(&req.minted_units.to_le_bytes());
    h.update(&req.issued_at_epoch.to_le_bytes());
    match req.hmc_site_proof_digest {
        Some(ref d) => { h.update(&[1u8]); h.update(d); }
        None => { h.update(&[0u8]); h.update(&[0u8; 32]); }
    }
    *h.finalize().as_bytes()
}

/// Computes the canonical BLAKE3 message digest signed by an anchor fiduciary for reserve clearing.
pub fn anchor_endorsement_digest(
    claimant_id: &[u8; 32], anchor_id: &[u8; 32], cluster_root: &[u8; 32],
    endorsed_cap_units: u64, expiry_epoch: u64,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-currency/anchor-endorsement/v1\0");
    h.update(claimant_id);
    h.update(anchor_id);
    h.update(cluster_root);
    h.update(&endorsed_cap_units.to_le_bytes());
    h.update(&expiry_epoch.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Validates a vital-work issuance request against rolling 24h physiological bounds,
/// `.hmc` site-proof presence, pinned co-signer key digests, and `ML-DSA-65` signatures.
pub fn validate_vital_work_issuance(
    req: &VitalWorkIssuanceRequest<'_>,
) -> Result<VitalWorkIssuanceReceipt, CurrencyError> {
    if req.duration_minutes == 0 || req.minted_units == 0 {
        return Err(CurrencyError::ZeroDurationOrAmount);
    }
    if req.duration_minutes > MAX_24H_WORK_MINUTES {
        return Err(CurrencyError::Physiological24hCapExceeded { window_minutes: req.duration_minutes });
    }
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
    if matches!(req.witness_mode, WitnessMode::SiteStewardQuorumHmc)
        && !matches!(req.hmc_site_proof_digest, Some(d) if d != [0u8; 32])
    {
        return Err(CurrencyError::MissingHmcSiteProof);
    }
    if req.co_signers.is_empty() {
        return Err(CurrencyError::InsufficientCoSigners);
    }
    let msg = issuance_signing_digest(req);
    for (idx, cs) in req.co_signers.iter().enumerate() {
        if ct_eq_32(&cs.signer_id, &req.worker_id) {
            return Err(CurrencyError::SelfMintingForbidden);
        }
        for prev in &req.co_signers[..idx] {
            if ct_eq_32(&prev.signer_id, &cs.signer_id) || prev.signer_pk == cs.signer_pk {
                return Err(CurrencyError::DuplicateCoSigner);
            }
        }
        let pk_digest = *blake3::hash(&cs.signer_pk).as_bytes();
        if !ct_eq_32(&cs.signer_id, &pk_digest) {
            return Err(CurrencyError::InvalidMlDsaKeyOrSignature);
        }
        if !is_pinned_digest(&cs.signer_id, req.trusted_peer_pk_digests) {
            return Err(CurrencyError::UntrustedCoSignerKey);
        }
        verify_mldsa65_sig(&cs.signer_pk, &cs.signature, &msg, CTX_VITAL_WORK_ISSUANCE)?;
    }
    Ok(VitalWorkIssuanceReceipt {
        issuance_digest: msg, worker_id: req.worker_id, domain: req.domain,
        tranche: req.tranche, minted_units: req.minted_units,
        window_minutes_total: total_minutes, issued_at_epoch: req.issued_at_epoch,
    })
}

/// Authorizes reserve clearing by verifying tranche eligibility, pinned anchor `ML-DSA-65`
/// endorsement, and zero-heap Edmonds-Karp trust-graph max-flow capacity.
#[allow(clippy::too_many_arguments)]
pub fn authorize_reserve_redemption(
    claimant_id: &[u8; 32], requested_units: u64, tranche: CurrencyTranche, now_epoch: u64,
    endorsement: &AnchorFiduciaryEndorsement, trusted_anchor_pk_digests: &[[u8; 32]],
    trust_node_count: usize, trust_edges: &[TrustEdge], source_node: u8, sink_node: u8,
) -> Result<ReserveRedemptionAuthorization, CurrencyError> {
    if tranche != CurrencyTranche::ReserveRedeemable { return Err(CurrencyError::FiatConversionForbidden); }
    if requested_units == 0 { return Err(CurrencyError::ZeroDurationOrAmount); }
    if now_epoch > endorsement.expiry_epoch { return Err(CurrencyError::ExpiredAnchorEndorsement); }

    let pk_digest = *blake3::hash(&endorsement.anchor_pk).as_bytes();
    if !ct_eq_32(&endorsement.anchor_id, &pk_digest) { return Err(CurrencyError::InvalidMlDsaKeyOrSignature); }
    if !is_pinned_digest(&endorsement.anchor_id, trusted_anchor_pk_digests) {
        return Err(CurrencyError::UntrustedAnchorKey);
    }
    let msg = anchor_endorsement_digest(
        claimant_id, &endorsement.anchor_id, &endorsement.cluster_root,
        endorsement.endorsed_cap_units, endorsement.expiry_epoch,
    );
    verify_mldsa65_sig(&endorsement.anchor_pk, &endorsement.signature, &msg, CTX_ANCHOR_ENDORSEMENT)?;

    let max_flow = edmonds_karp_max_flow(trust_node_count, trust_edges, source_node, sink_node)?;
    let ceiling = max_flow.min(endorsement.endorsed_cap_units);
    if requested_units > ceiling {
        return Err(CurrencyError::RedemptionExceedsTrustFlow { requested: requested_units, max_flow: ceiling });
    }
    Ok(ReserveRedemptionAuthorization { authorized_units: requested_units, max_flow_capacity: max_flow, anchor_id: endorsement.anchor_id })
}

/// Enforces `qcur:crossDomainConversionPermittedTo` scoped strictly to same-tranche reciprocity.
#[inline]
pub const fn validate_domain_conversion(
    from_domain: VitalWorkDomain, from_tranche: CurrencyTranche,
    to_domain: VitalWorkDomain, to_tranche: CurrencyTranche,
) -> Result<(), CurrencyError> {
    if from_tranche as u8 != to_tranche as u8 { return Err(CurrencyError::CrossDomainConversionForbidden); }
    if matches!(from_tranche, CurrencyTranche::ReserveRedeemable) && (from_domain as u8 != to_domain as u8) {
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
mod tests {
    use super::*;
    use qualia_vault::{VaultBranch, VaultMasterSeed};

    fn sign_peer(seed_byte: u8, sub: u64, msg: &[u8; 32]) -> (CoSignerAttestation, [u8; 32]) {
        let (sk, vk) = VaultMasterSeed::from_bytes([seed_byte; 32]).derive_mldsa65_keypair(VaultBranch::MutualCredit, sub, b"peer");
        let pk = encode_mldsa65_vk(&vk);
        let id = *blake3::hash(&pk).as_bytes();
        let sig = sk.sign_deterministic(msg, CTX_VITAL_WORK_ISSUANCE).unwrap();
        let mut sig_bytes = [0u8; ML_DSA_65_SIG_LEN];
        sig_bytes.copy_from_slice(sig.encode().as_slice());
        (CoSignerAttestation { signer_id: id, signer_pk: pk, signature: sig_bytes }, id)
    }

    fn sign_anchor(seed_byte: u8, claimant_id: &[u8; 32], cluster_root: &[u8; 32], cap: u64, expiry: u64) -> (AnchorFiduciaryEndorsement, [u8; 32]) {
        let (sk, vk) = VaultMasterSeed::from_bytes([seed_byte; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"anchor");
        let pk = encode_mldsa65_vk(&vk);
        let anchor_id = *blake3::hash(&pk).as_bytes();
        let msg = anchor_endorsement_digest(claimant_id, &anchor_id, cluster_root, cap, expiry);
        let sig = sk.sign_deterministic(&msg, CTX_ANCHOR_ENDORSEMENT).unwrap();
        let mut sig_bytes = [0u8; ML_DSA_65_SIG_LEN];
        sig_bytes.copy_from_slice(sig.encode().as_slice());
        (AnchorFiduciaryEndorsement { anchor_id, anchor_pk: pk, signature: sig_bytes, cluster_root: *cluster_root, endorsed_cap_units: cap, expiry_epoch: expiry }, anchor_id)
    }

    #[test]
    fn valid_issuance_and_untrusted_cosigner_rejection() {
        let prior = [PriorWindowEntry { issued_at_epoch: 100_000, duration_minutes: 240 }];
        let mut req = VitalWorkIssuanceRequest {
            worker_id: [0x11u8; 32], domain: VitalWorkDomain::DirectHumanCare,
            tranche: CurrencyTranche::CommunityReciprocity, witness_mode: WitnessMode::BilateralBeneficiaryCoSign,
            duration_minutes: 360, minted_units: 8_000, issued_at_epoch: 120_000,
            hmc_site_proof_digest: None, prior_window_entries: &prior, co_signers: &[], trusted_peer_pk_digests: &[],
        };
        let digest = issuance_signing_digest(&req);
        let (cs_ok, cs_ok_id) = sign_peer(0x22, 1, &digest);
        let (cs_rogue, _) = sign_peer(0x33, 2, &digest);
        let trusted = [cs_ok_id];
        let ok_slice = [cs_ok];
        req.co_signers = &ok_slice;
        req.trusted_peer_pk_digests = &trusted;
        let receipt = validate_vital_work_issuance(&req).unwrap();
        assert_eq!((receipt.window_minutes_total, receipt.minted_units), (600, 8_000));
        let rogue_slice = [cs_rogue];
        req.co_signers = &rogue_slice;
        assert_eq!(validate_vital_work_issuance(&req), Err(CurrencyError::UntrustedCoSignerKey));
        let over_cap = VitalWorkIssuanceRequest { duration_minutes: 361, ..req };
        assert_eq!(validate_vital_work_issuance(&over_cap), Err(CurrencyError::Physiological24hCapExceeded { window_minutes: 601 }));
    }

    #[test]
    fn future_timestamp_and_24h_cap_rejections() {
        let future = [PriorWindowEntry { issued_at_epoch: 200_001, duration_minutes: 60 }];
        let req_future = VitalWorkIssuanceRequest {
            worker_id: [0x11u8; 32], domain: VitalWorkDomain::EcologicalStewardship,
            tranche: CurrencyTranche::CommunityReciprocity, witness_mode: WitnessMode::SiteStewardQuorumHmc,
            duration_minutes: 120, minted_units: 1_000, issued_at_epoch: 200_000,
            hmc_site_proof_digest: Some([0xAAu8; 32]), prior_window_entries: &future,
            co_signers: &[], trusted_peer_pk_digests: &[],
        };
        assert_eq!(validate_vital_work_issuance(&req_future), Err(CurrencyError::InvalidWindowTimestamp));
        let heavy = [PriorWindowEntry { issued_at_epoch: 150_000, duration_minutes: 480 }];
        let req_cap = VitalWorkIssuanceRequest { duration_minutes: 121, prior_window_entries: &heavy, ..req_future };
        assert_eq!(validate_vital_work_issuance(&req_cap), Err(CurrencyError::Physiological24hCapExceeded { window_minutes: 601 }));
        let req_single = VitalWorkIssuanceRequest { duration_minutes: 601, prior_window_entries: &[], ..req_future };
        assert_eq!(validate_vital_work_issuance(&req_single), Err(CurrencyError::Physiological24hCapExceeded { window_minutes: 601 }));
    }

    #[test]
    fn max_flow_redemption_bottleneck_and_untrusted_anchor() {
        let (claimant, cluster) = ([0x44u8; 32], [0x55u8; 32]);
        let (anchor, anchor_id) = sign_anchor(0x77, &claimant, &cluster, 10_000, 500_000);
        let trusted = [anchor_id];
        let edges = [
            TrustEdge { from: 0, to: 1, capacity: 5_000 }, TrustEdge { from: 1, to: 3, capacity: 350 },
            TrustEdge { from: 0, to: 2, capacity: 5_000 }, TrustEdge { from: 2, to: 3, capacity: 250 },
        ];
        assert_eq!(edmonds_karp_max_flow(4, &edges, 0, 3), Ok(600));
        let ok = authorize_reserve_redemption(&claimant, 600, CurrencyTranche::ReserveRedeemable, 400_000, &anchor, &trusted, 4, &edges, 0, 3).unwrap();
        assert_eq!((ok.authorized_units, ok.max_flow_capacity), (600, 600));
        assert_eq!(
            authorize_reserve_redemption(&claimant, 601, CurrencyTranche::ReserveRedeemable, 400_000, &anchor, &trusted, 4, &edges, 0, 3),
            Err(CurrencyError::RedemptionExceedsTrustFlow { requested: 601, max_flow: 600 })
        );
        assert_eq!(
            authorize_reserve_redemption(&claimant, 100, CurrencyTranche::ReserveRedeemable, 400_000, &anchor, &[[0x99u8; 32]], 4, &edges, 0, 3),
            Err(CurrencyError::UntrustedAnchorKey)
        );
    }

    #[test]
    fn demurrage_conservation_and_tranche_conversion_scope() {
        let buffer = LeU128::from_u64(10_000);
        let below = apply_surplus_demurrage(LeU128::from_u64(8_000), buffer, 500).unwrap();
        assert_eq!((below.remaining_balance, below.recycled_to_commons_pool), (LeU128::from_u64(8_000), LeU128::ZERO));
        let bal = LeU128::from_u64(15_333);
        let out = apply_surplus_demurrage(bal, buffer, 250).unwrap();
        assert_eq!((out.protected_respite_units, out.recycled_to_commons_pool), (buffer, LeU128::from_u64(133)));
        assert_eq!(out.remaining_balance.checked_add(out.recycled_to_commons_pool), Some(bal));
        assert_eq!(validate_domain_conversion(VitalWorkDomain::DirectHumanCare, CurrencyTranche::CommunityReciprocity, VitalWorkDomain::CommunityInfrastructure, CurrencyTranche::CommunityReciprocity), Ok(()));
        assert_eq!(validate_domain_conversion(VitalWorkDomain::DirectHumanCare, CurrencyTranche::CommunityReciprocity, VitalWorkDomain::DirectHumanCare, CurrencyTranche::ReserveRedeemable), Err(CurrencyError::CrossDomainConversionForbidden));
    }
}
