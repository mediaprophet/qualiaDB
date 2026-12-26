// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Dual-Facet Vital Issuance, irreversible ESG retirement, `k >= 25` cohort privacy,
//! pinned `NonNettingAttestation`, signed fiduciary override, SDG-3 lots, and offline
//! RFC 8949 §4.2 `ASSA 5000` / `ISSA 5000` Auditor Assurance verification.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod assurance;
pub mod registry;

#[cfg(test)]
mod tests;

use core::mem::{align_of, offset_of, size_of};
pub use assurance::{
    build_and_sign_assurance_package, encode_assurance_bundle_bytes,
    verify_assurance_bundle_bytes_unpinned_debug, verify_assurance_bundle_pinned,
    AssuranceVerificationSummary, AuditorAssurancePackage, ASSURANCE_BUNDLE_MAX_BYTES,
    ASSURANCE_BUNDLE_VERSION, CTX_ESG_ASSURANCE,
};
pub use qualia_thermodynamics::{
    compute_base_resource_floor_units, compute_screening_campaign_energy_floor, EnergySourceClass,
    ScreeningCampaignEnergyFloor, ThermodynamicsError,
};
pub use qualia_vault::{ct_eq_32, q_hash, LeU128};
pub use registry::{
    compute_cohort_commitment, sign_esg_quorum_ticket, validate_taxonomy_mask,
    verify_pouw_quorum_finality, FiduciaryOverrideCredential, RetiredLotRegistry,
    RetirementFinalityProof, ALL_DEFINED_TAXONOMY_MASK, CTX_ESG_RETIREMENT_BUYER,
    CTX_FIDUCIARY_OVERRIDE,
};

/// Minimum contributor cohort size enforcing `k`-anonymous regional privacy (`k >= 25`).
pub const MIN_COHORT_K_ANONYMITY: u32 = 25;

pub const SDG_07_CLEAN_ENERGY: u16 = 0x0001;
pub const SDG_13_CLIMATE_ACTION: u16 = 0x0002;
pub const SDG_03_OPEN_MEDICINE_SCREENING: u16 = 0x0004;
pub const SDG_15_LIFE_ON_LAND: u16 = 0x0008;
pub const ASSA_5000_ALIGNMENT: u16 = 0x0100;
pub const ISSA_5000_ALIGNMENT: u16 = 0x0200;

pub const RETIREMENT_AVAILABLE_FOR_FUNDING: u8 = 0x00;
pub const RETIREMENT_FORWARD_COMMITTED: u8 = 0x01;
pub const RETIREMENT_PERMANENTLY_RETIRED: u8 = 0x02;

pub const REPORTING_PERIOD_FY2026_27: u32 = 2026_2027;

const NON_NETTING_DOMAIN_TAG: &[u8] = b"qualia-esg/non-netting-attestation/v1\0";

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum EsgRetirementState {
    AvailableForFunding = RETIREMENT_AVAILABLE_FOR_FUNDING,
    ForwardCommitted = RETIREMENT_FORWARD_COMMITTED,
    PermanentlyRetired = RETIREMENT_PERMANENTLY_RETIRED,
}

impl EsgRetirementState {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            RETIREMENT_AVAILABLE_FOR_FUNDING => Some(Self::AvailableForFunding),
            RETIREMENT_FORWARD_COMMITTED => Some(Self::ForwardCommitted),
            RETIREMENT_PERMANENTLY_RETIRED => Some(Self::PermanentlyRetired),
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EsgError {
    CohortTooSmall { count: u32, min: u32 },
    InvalidCohortCommitment,
    UnmatchedGridMixIneligible,
    InvalidOverrideCredential,
    ZeroSpendableUnits,
    EmptyTaxonomyMask,
    UndefinedTaxonomyBits,
    InvalidRetirementState,
    AlreadyRetired,
    AlreadyForwardCommitted,
    ReportingPeriodMismatch,
    RegistryCapacityFull,
    EmptyRequiredField,
    NonZeroPadding,
    InternalNettingForbidden,
    InvalidCovenantDigest,
    InvalidEnergySourceClass,
    InvalidSdg3Configuration,
    InvalidFinalityProof,
    InvalidHmcContainer,
    DigestMismatch,
    BufferOverflow,
    InvalidCborLd,
    UnsortedOrDuplicateCborKey,
    TrailingBytes,
    UnsupportedBundleVersion,
    DuplicateSigner,
    InvalidMlDsaKeyOrSignature,
    UntrustedSigner,
    Thermodynamics(ThermodynamicsError),
}

impl From<ThermodynamicsError> for EsgError {
    #[inline]
    fn from(err: ThermodynamicsError) -> Self { Self::Thermodynamics(err) }
}

/// 144-byte Dual-Facet Vital Issuance record (`wasm32` / `x86_64` / `aarch64` uniform ABI).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DualFacetVitalIssuance {
    pub worker_mutual_credit_id: [u8; 32],
    pub credit_domain_iri_id: u64,
    pub spendable_micro_units: LeU128,
    pub esg_contribution_lot_id: [u8; 32],
    pub cohort_geohash_coarse: u32,
    pub cohort_contributor_count: u32,
    pub hmc_assurance_bundle_root: [u8; 32],
    pub sdg_and_aasb_taxonomy_mask: u64,
    pub retirement_state: u8,
    pub reserved_pad: [u8; 3],
    pub reporting_period_code: u32,
}

impl DualFacetVitalIssuance {
    pub fn lot_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-esg/dual-facet-issuance/v1\0");
        h.update(&self.worker_mutual_credit_id);
        h.update(&self.credit_domain_iri_id.to_le_bytes());
        h.update(&self.spendable_micro_units.0);
        h.update(&self.esg_contribution_lot_id);
        h.update(&self.cohort_geohash_coarse.to_le_bytes());
        h.update(&self.cohort_contributor_count.to_le_bytes());
        h.update(&self.hmc_assurance_bundle_root);
        h.update(&self.sdg_and_aasb_taxonomy_mask.to_le_bytes());
        h.update(&[self.retirement_state]);
        h.update(&self.reserved_pad);
        h.update(&self.reporting_period_code.to_le_bytes());
        *h.finalize().as_bytes()
    }

    #[inline] pub const fn state(&self) -> Option<EsgRetirementState> { EsgRetirementState::from_u8(self.retirement_state) }
    #[inline] pub const fn has_taxonomy_bit(&self, bit: u16) -> bool { (self.sdg_and_aasb_taxonomy_mask & (bit as u64)) == (bit as u64) }
}

const _: () = {
    assert!(size_of::<DualFacetVitalIssuance>() == 144 && align_of::<DualFacetVitalIssuance>() == 8);
    assert!(offset_of!(DualFacetVitalIssuance, worker_mutual_credit_id) == 0);
    assert!(offset_of!(DualFacetVitalIssuance, credit_domain_iri_id) == 32);
    assert!(offset_of!(DualFacetVitalIssuance, spendable_micro_units) == 40);
    assert!(offset_of!(DualFacetVitalIssuance, esg_contribution_lot_id) == 56);
    assert!(offset_of!(DualFacetVitalIssuance, cohort_geohash_coarse) == 88);
    assert!(offset_of!(DualFacetVitalIssuance, cohort_contributor_count) == 92);
    assert!(offset_of!(DualFacetVitalIssuance, hmc_assurance_bundle_root) == 96);
    assert!(offset_of!(DualFacetVitalIssuance, sdg_and_aasb_taxonomy_mask) == 128);
    assert!(offset_of!(DualFacetVitalIssuance, retirement_state) == 136);
    assert!(offset_of!(DualFacetVitalIssuance, reserved_pad) == 137);
    assert!(offset_of!(DualFacetVitalIssuance, reporting_period_code) == 140);
};

/// Immutable `qcur:NonNettingAttestation` clean-hands covenant (`Vol II §4.4`, `CSRD` / `AASB S2`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NonNettingAttestation {
    pub forbids_internal_netting: u8,
    pub external_contribution_only: u8,
    pub reserved_pad: [u8; 6],
    pub covenant_digest: [u8; 32],
}

impl NonNettingAttestation {
    pub fn canonical_clean_hands() -> Self {
        Self {
            forbids_internal_netting: 1,
            external_contribution_only: 1,
            reserved_pad: [0u8; 6],
            covenant_digest: *blake3::hash(NON_NETTING_DOMAIN_TAG).as_bytes(),
        }
    }

    /// Validates non-zero padding, strict non-netting flags, and pinned covenant digest.
    pub fn validate(&self) -> Result<(), EsgError> {
        if self.reserved_pad != [0u8; 6] { return Err(EsgError::NonZeroPadding); }
        if self.forbids_internal_netting != 1 || self.external_contribution_only != 1 {
            return Err(EsgError::InternalNettingForbidden);
        }
        let expected = *blake3::hash(NON_NETTING_DOMAIN_TAG).as_bytes();
        if !ct_eq_32(&self.covenant_digest, &expected) {
            return Err(EsgError::InvalidCovenantDigest);
        }
        Ok(())
    }
}

const _: () = {
    assert!(size_of::<NonNettingAttestation>() == 40 && align_of::<NonNettingAttestation>() == 8);
    assert!(offset_of!(NonNettingAttestation, covenant_digest) == 8);
};

/// Input parameters for minting a `DualFacetVitalIssuance` lot.
#[derive(Copy, Clone, Debug)]
pub struct DualFacetIssuanceRequest<'a> {
    pub worker_mutual_credit_id: [u8; 32],
    pub credit_domain_iri_id: u64,
    pub spendable_micro_units: LeU128,
    pub cohort_geohash_coarse: u32,
    pub cohort_contributor_count: u32,
    pub cohort_membership_commitment: [u8; 32],
    pub cohort_member_digests: &'a [[u8; 32]],
    pub hmc_assurance_bundle_root: [u8; 32],
    pub sdg_and_aasb_taxonomy_mask: u64,
    pub reporting_period_code: u32,
    pub energy_source_class: EnergySourceClass,
    pub now_epoch: u64,
    pub humanitarian_override: Option<&'a FiduciaryOverrideCredential>,
    pub trusted_fiduciary_pk_digests: &'a [[u8; 32]],
    pub forward_committed: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct EsgRetirementRequest {
    pub buyer_entity_commitment: [u8; 32],
    pub reporting_period_code: u32,
    pub pouw_checkpoint_hash: [u8; 32],
    pub retired_at_epoch: u64,
    pub non_netting: NonNettingAttestation,
    pub cohort_membership_commitment: [u8; 32],
    pub energy_source_class: EnergySourceClass,
}

#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct EsgRetirementCertificate {
    pub esg_contribution_lot_id: [u8; 32],
    pub buyer_entity_commitment: [u8; 32],
    pub pouw_checkpoint_hash: [u8; 32],
    pub hmc_assurance_bundle_root: [u8; 32],
    pub non_netting: NonNettingAttestation,
    pub sdg_and_aasb_taxonomy_mask: u64,
    pub retired_at_epoch: u64,
    pub reporting_period_code: u32,
    pub cohort_geohash_coarse: u32,
    pub cohort_contributor_count: u32,
    pub reserved_pad: u32,
    pub certificate_digest: [u8; 32],
}

const _: () = {
    assert!(size_of::<EsgRetirementCertificate>() == 232 && align_of::<EsgRetirementCertificate>() == 8);
    assert!(offset_of!(EsgRetirementCertificate, non_netting) == 128);
    assert!(offset_of!(EsgRetirementCertificate, certificate_digest) == 200);
};

#[derive(Copy, Clone, Debug)]
pub struct Sdg3OpenMedicineLotRequest<'a> {
    pub worker_mutual_credit_id: [u8; 32],
    pub open_commons_license_qhash: u64,
    pub screening_tickets: u64,
    pub energy_source_class: EnergySourceClass,
    pub exergy_recovered_bps: u16,
    pub vital_work_hours: u64,
    pub cohort_geohash_coarse: u32,
    pub cohort_contributor_count: u32,
    pub cohort_membership_commitment: [u8; 32],
    pub cohort_member_digests: &'a [[u8; 32]],
    pub hmc_assurance_bundle_root: [u8; 32],
    pub extra_taxonomy_mask: u16,
    pub reporting_period_code: u32,
    pub now_epoch: u64,
    pub humanitarian_override: Option<&'a FiduciaryOverrideCredential>,
    pub trusted_fiduciary_pk_digests: &'a [[u8; 32]],
    pub forward_committed: bool,
}

#[allow(clippy::too_many_arguments)]
pub fn derive_esg_lot_id_from_fields(
    worker_mutual_credit_id: &[u8; 32],
    credit_domain_iri_id: u64,
    spendable_micro_units: LeU128,
    cohort_geohash_coarse: u32,
    cohort_contributor_count: u32,
    cohort_membership_commitment: &[u8; 32],
    hmc_assurance_bundle_root: &[u8; 32],
    sdg_and_aasb_taxonomy_mask: u64,
    reporting_period_code: u32,
    energy_source_class: EnergySourceClass,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-esg/lot-id/v2\0");
    h.update(worker_mutual_credit_id);
    h.update(&credit_domain_iri_id.to_le_bytes());
    h.update(&spendable_micro_units.0);
    h.update(&cohort_geohash_coarse.to_le_bytes());
    h.update(&cohort_contributor_count.to_le_bytes());
    h.update(cohort_membership_commitment);
    h.update(hmc_assurance_bundle_root);
    h.update(&sdg_and_aasb_taxonomy_mask.to_le_bytes());
    h.update(&reporting_period_code.to_le_bytes());
    h.update(&[energy_source_class as u8]);
    *h.finalize().as_bytes()
}

pub fn compute_retirement_signing_digest(
    lot: &DualFacetVitalIssuance,
    req: &EsgRetirementRequest,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-esg/retirement-sign/v2\0");
    h.update(&lot.esg_contribution_lot_id);
    h.update(&req.buyer_entity_commitment);
    h.update(&req.pouw_checkpoint_hash);
    h.update(&lot.hmc_assurance_bundle_root);
    h.update(&req.non_netting.covenant_digest);
    h.update(&lot.sdg_and_aasb_taxonomy_mask.to_le_bytes());
    h.update(&req.retired_at_epoch.to_le_bytes());
    h.update(&req.reporting_period_code.to_le_bytes());
    h.update(&lot.cohort_geohash_coarse.to_le_bytes());
    h.update(&lot.cohort_contributor_count.to_le_bytes());
    h.update(&req.cohort_membership_commitment);
    h.update(&[req.energy_source_class as u8]);
    *h.finalize().as_bytes()
}

/// Mints a `DualFacetVitalIssuance` lot enforcing `k >= 25` verified cohort commitment,
/// defined taxonomy bits, and signed fiduciary override for `UnmatchedGridMix`.
pub fn issue_dual_facet_esg_lot(req: &DualFacetIssuanceRequest<'_>) -> Result<DualFacetVitalIssuance, EsgError> {
    if req.cohort_contributor_count < MIN_COHORT_K_ANONYMITY {
        return Err(EsgError::CohortTooSmall { count: req.cohort_contributor_count, min: MIN_COHORT_K_ANONYMITY });
    }
    if req.cohort_member_digests.len() != req.cohort_contributor_count as usize {
        return Err(EsgError::InvalidCohortCommitment);
    }
    let derived_cohort = compute_cohort_commitment(req.cohort_member_digests)?;
    if !ct_eq_32(&derived_cohort, &req.cohort_membership_commitment) {
        return Err(EsgError::InvalidCohortCommitment);
    }
    if req.energy_source_class == EnergySourceClass::UnmatchedGridMix {
        let Some(override_cred) = req.humanitarian_override else {
            return Err(EsgError::UnmatchedGridMixIneligible);
        };
        override_cred.verify_pinned(
            &req.worker_mutual_credit_id, &req.cohort_membership_commitment,
            req.reporting_period_code, req.now_epoch, req.trusted_fiduciary_pk_digests,
        )?;
    }
    if req.spendable_micro_units.to_u128() == 0 { return Err(EsgError::ZeroSpendableUnits); }
    validate_taxonomy_mask(req.sdg_and_aasb_taxonomy_mask)?;
    if req.reporting_period_code == 0 || req.credit_domain_iri_id == 0
        || req.worker_mutual_credit_id == [0u8; 32] || req.hmc_assurance_bundle_root == [0u8; 32]
    {
        return Err(EsgError::EmptyRequiredField);
    }
    let esg_contribution_lot_id = derive_esg_lot_id_from_fields(
        &req.worker_mutual_credit_id, req.credit_domain_iri_id, req.spendable_micro_units,
        req.cohort_geohash_coarse, req.cohort_contributor_count, &req.cohort_membership_commitment,
        &req.hmc_assurance_bundle_root, req.sdg_and_aasb_taxonomy_mask, req.reporting_period_code,
        req.energy_source_class,
    );
    let retirement_state = if req.forward_committed { RETIREMENT_FORWARD_COMMITTED } else { RETIREMENT_AVAILABLE_FOR_FUNDING };
    Ok(DualFacetVitalIssuance {
        worker_mutual_credit_id: req.worker_mutual_credit_id, credit_domain_iri_id: req.credit_domain_iri_id,
        spendable_micro_units: req.spendable_micro_units, esg_contribution_lot_id,
        cohort_geohash_coarse: req.cohort_geohash_coarse, cohort_contributor_count: req.cohort_contributor_count,
        hmc_assurance_bundle_root: req.hmc_assurance_bundle_root, sdg_and_aasb_taxonomy_mask: req.sdg_and_aasb_taxonomy_mask,
        retirement_state, reserved_pad: [0u8; 3], reporting_period_code: req.reporting_period_code,
    })
}

pub fn forward_commit_esg_lot(lot: &mut DualFacetVitalIssuance) -> Result<(), EsgError> {
    if lot.reserved_pad != [0u8; 3] { return Err(EsgError::NonZeroPadding); }
    match lot.state() {
        Some(EsgRetirementState::AvailableForFunding) => { lot.retirement_state = RETIREMENT_FORWARD_COMMITTED; Ok(()) }
        Some(EsgRetirementState::ForwardCommitted) => Err(EsgError::AlreadyForwardCommitted),
        Some(EsgRetirementState::PermanentlyRetired) => Err(EsgError::AlreadyRetired),
        None => Err(EsgError::InvalidRetirementState),
    }
}

/// Executes irreversible retirement requiring matching reporting period, unique retired-lot registry,
/// pinned `NonNettingAttestation`, buyer `ML-DSA-65` signature, and `>= 14/20` `qualia-snow` finality.
pub fn retire_esg_lot(
    lot: &mut DualFacetVitalIssuance,
    req: &EsgRetirementRequest,
    finality: &RetirementFinalityProof<'_>,
    registry: &mut RetiredLotRegistry<'_>,
) -> Result<EsgRetirementCertificate, EsgError> {
    if lot.reserved_pad != [0u8; 3] { return Err(EsgError::NonZeroPadding); }
    if lot.cohort_contributor_count < MIN_COHORT_K_ANONYMITY {
        return Err(EsgError::CohortTooSmall { count: lot.cohort_contributor_count, min: MIN_COHORT_K_ANONYMITY });
    }
    validate_taxonomy_mask(lot.sdg_and_aasb_taxonomy_mask)?;
    if lot.spendable_micro_units.to_u128() == 0 { return Err(EsgError::ZeroSpendableUnits); }
    if lot.credit_domain_iri_id == 0 || lot.worker_mutual_credit_id == [0u8; 32]
        || lot.hmc_assurance_bundle_root == [0u8; 32] || lot.esg_contribution_lot_id == [0u8; 32]
        || req.cohort_membership_commitment == [0u8; 32]
    {
        return Err(EsgError::EmptyRequiredField);
    }
    let expected_lot_id = derive_esg_lot_id_from_fields(
        &lot.worker_mutual_credit_id, lot.credit_domain_iri_id, lot.spendable_micro_units,
        lot.cohort_geohash_coarse, lot.cohort_contributor_count, &req.cohort_membership_commitment,
        &lot.hmc_assurance_bundle_root, lot.sdg_and_aasb_taxonomy_mask, lot.reporting_period_code,
        req.energy_source_class,
    );
    if !ct_eq_32(&lot.esg_contribution_lot_id, &expected_lot_id) { return Err(EsgError::DigestMismatch); }
    match lot.state() {
        Some(EsgRetirementState::AvailableForFunding | EsgRetirementState::ForwardCommitted) => {}
        Some(EsgRetirementState::PermanentlyRetired) => return Err(EsgError::AlreadyRetired),
        None => return Err(EsgError::InvalidRetirementState),
    }
    if registry.contains(&lot.esg_contribution_lot_id) { return Err(EsgError::AlreadyRetired); }
    if lot.reporting_period_code != req.reporting_period_code { return Err(EsgError::ReportingPeriodMismatch); }
    req.non_netting.validate()?;
    if req.buyer_entity_commitment == [0u8; 32] || req.pouw_checkpoint_hash == [0u8; 32] || req.reporting_period_code == 0 {
        return Err(EsgError::EmptyRequiredField);
    }
    let buyer_pk_digest = *blake3::hash(&finality.buyer_vk_bytes).as_bytes();
    if !ct_eq_32(&buyer_pk_digest, &req.buyer_entity_commitment) {
        return Err(EsgError::UntrustedSigner);
    }
    let sign_digest = compute_retirement_signing_digest(lot, req);
    registry::verify_mldsa_ctx(&finality.buyer_vk_bytes, &finality.buyer_signature, &sign_digest, CTX_ESG_RETIREMENT_BUYER)?;
    verify_pouw_quorum_finality(
        finality.quorum_tickets, &req.pouw_checkpoint_hash, finality.finality_epoch,
        0, req.retired_at_epoch, finality.trusted_quorum_pks,
    )?;
    registry.insert(lot.esg_contribution_lot_id)?;
    lot.retirement_state = RETIREMENT_PERMANENTLY_RETIRED;

    let mut h = blake3::Hasher::new();
    h.update(b"qualia-esg/retirement-cert/v1\0");
    h.update(&sign_digest);
    Ok(EsgRetirementCertificate {
        esg_contribution_lot_id: lot.esg_contribution_lot_id, buyer_entity_commitment: req.buyer_entity_commitment,
        pouw_checkpoint_hash: req.pouw_checkpoint_hash, hmc_assurance_bundle_root: lot.hmc_assurance_bundle_root,
        non_netting: req.non_netting, sdg_and_aasb_taxonomy_mask: lot.sdg_and_aasb_taxonomy_mask,
        retired_at_epoch: req.retired_at_epoch, reporting_period_code: lot.reporting_period_code,
        cohort_geohash_coarse: lot.cohort_geohash_coarse, cohort_contributor_count: lot.cohort_contributor_count,
        reserved_pad: 0, certificate_digest: *h.finalize().as_bytes(),
    })
}

pub fn issue_sdg3_open_medicine_lot(
    req: &Sdg3OpenMedicineLotRequest<'_>,
) -> Result<(DualFacetVitalIssuance, ScreeningCampaignEnergyFloor), EsgError> {
    if req.screening_tickets == 0 || req.open_commons_license_qhash == 0 {
        return Err(EsgError::InvalidSdg3Configuration);
    }
    if ((req.extra_taxonomy_mask as u64) & !ALL_DEFINED_TAXONOMY_MASK) != 0 {
        return Err(EsgError::UndefinedTaxonomyBits);
    }
    let campaign_floor = compute_screening_campaign_energy_floor(req.screening_tickets, req.energy_source_class, req.exergy_recovered_bps)?;
    let base_floor = compute_base_resource_floor_units(
        campaign_floor.expended_millijoules, req.exergy_recovered_bps, req.energy_source_class, req.screening_tickets, req.vital_work_hours,
    )?;
    let taxonomy_mask = (SDG_03_OPEN_MEDICINE_SCREENING | ASSA_5000_ALIGNMENT | ISSA_5000_ALIGNMENT | req.extra_taxonomy_mask) as u64;
    let lot = issue_dual_facet_esg_lot(&DualFacetIssuanceRequest {
        worker_mutual_credit_id: req.worker_mutual_credit_id, credit_domain_iri_id: req.open_commons_license_qhash,
        spendable_micro_units: LeU128::from_u128(base_floor.max(1)), cohort_geohash_coarse: req.cohort_geohash_coarse,
        cohort_contributor_count: req.cohort_contributor_count, cohort_membership_commitment: req.cohort_membership_commitment,
        cohort_member_digests: req.cohort_member_digests, hmc_assurance_bundle_root: req.hmc_assurance_bundle_root,
        sdg_and_aasb_taxonomy_mask: taxonomy_mask, reporting_period_code: req.reporting_period_code,
        energy_source_class: req.energy_source_class, now_epoch: req.now_epoch,
        humanitarian_override: req.humanitarian_override, trusted_fiduciary_pk_digests: req.trusted_fiduciary_pk_digests,
        forward_committed: req.forward_committed,
    })?;
    Ok((lot, campaign_floor))
}
