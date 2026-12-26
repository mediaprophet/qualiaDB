// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Dual-Facet Vital Issuance, irreversible ESG retirement, `k >= 25` cohort privacy,
//! `NonNettingAttestation` clean-hands enforcement, `PATCH-VOL2` SDG-3 open-medicine lots, and
//! offline RFC 8949 §4.2 `ASSA 5000` / `ISSA 5000` Auditor Assurance verification.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod assurance;

use core::mem::{align_of, offset_of, size_of};
pub use assurance::{
    build_and_sign_assurance_package, encode_assurance_bundle_bytes, verify_assurance_bundle_bytes,
    verify_assurance_bundle_pinned, AssuranceVerificationSummary, AuditorAssurancePackage,
    ASSURANCE_BUNDLE_MAX_BYTES, ASSURANCE_BUNDLE_VERSION, CTX_ESG_ASSURANCE,
};
pub use qualia_thermodynamics::{
    compute_base_resource_floor_units, compute_screening_campaign_energy_floor, EnergySourceClass,
    ScreeningCampaignEnergyFloor, ThermodynamicsError,
};
pub use qualia_vault::{ct_eq_32, q_hash, LeU128};

/// Minimum contributor cohort size enforcing `k`-anonymous regional privacy (`k >= 25`).
pub const MIN_COHORT_K_ANONYMITY: u32 = 25;

/// Taxonomy bitmask: UN SDG 7 Affordable and Clean Energy.
pub const SDG_07_CLEAN_ENERGY: u16 = 0x0001;
/// Taxonomy bitmask: UN SDG 13 Climate Action.
pub const SDG_13_CLIMATE_ACTION: u16 = 0x0002;
/// Taxonomy bitmask (`PATCH-VOL2`): UN SDG 3 Open-Medicine Screening & Biosphere Health.
pub const SDG_03_OPEN_MEDICINE_SCREENING: u16 = 0x0004;
/// Taxonomy bitmask: UN SDG 15 Life on Land.
pub const SDG_15_LIFE_ON_LAND: u16 = 0x0008;
/// Taxonomy bitmask: AUASB `ASSA 5000` Sustainability Assurance Alignment.
pub const ASSA_5000_ALIGNMENT: u16 = 0x0100;
/// Taxonomy bitmask: IAASB `ISSA 5000` Sustainability Assurance Alignment.
pub const ISSA_5000_ALIGNMENT: u16 = 0x0200;

/// Lifecycle state `0x00`: Escrowed ESG Contribution Lot available for institutional procurement.
pub const RETIREMENT_AVAILABLE_FOR_FUNDING: u8 = 0x00;
/// Lifecycle state `0x01`: Forward-funding escrow committed prior to milestone finalization.
pub const RETIREMENT_FORWARD_COMMITTED: u8 = 0x01;
/// Lifecycle state `0x02`: Permanently retired against an organizational reporting period.
pub const RETIREMENT_PERMANENTLY_RETIRED: u8 = 0x02;

/// Canonical encoded reporting period identifier for `FY2026-27`.
pub const REPORTING_PERIOD_FY2026_27: u32 = 2026_2027;

const NON_NETTING_DOMAIN_TAG: &[u8] = b"qualia-esg/non-netting-attestation/v1\0";

/// Lifecycle state discriminant for `DualFacetVitalIssuance.retirement_state`.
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

/// Fail-closed errors returned by ESG issuance, retirement, and assurance verification.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EsgError {
    CohortTooSmall { count: u32, min: u32 },
    UnmatchedGridMixIneligible, ZeroSpendableUnits, EmptyTaxonomyMask, InvalidRetirementState,
    AlreadyRetired, AlreadyForwardCommitted, EmptyRequiredField, NonZeroPadding,
    InternalNettingForbidden, InvalidSdg3Configuration, DigestMismatch, BufferOverflow,
    InvalidCborLd, UnsortedOrDuplicateCborKey, TrailingBytes, UnsupportedBundleVersion,
    DuplicateSigner, InvalidMlDsaKeyOrSignature, UntrustedSigner,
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
    /// Facet A: Delivered to the human contributor's private `Wellfair` vault (offset 0).
    pub worker_mutual_credit_id: [u8; 32],
    /// Vital-work or open-medicine domain ontology IRI `Q42LEX` hash (offset 32).
    pub credit_domain_iri_id: u64,
    /// Spendable mutual-credit micro-units in 16-byte LE format (offset 40).
    pub spendable_micro_units: LeU128,
    /// Facet B: Escrowed institutional ESG Contribution Lot identifier (offset 56).
    pub esg_contribution_lot_id: [u8; 32],
    /// Coarse regional bioregion/postcode cohort identifier (offset 88).
    pub cohort_geohash_coarse: u32,
    /// Contributor cohort size; enforced `>= MIN_COHORT_K_ANONYMITY` (`25`) (offset 92).
    pub cohort_contributor_count: u32,
    /// Merkle root of SHACL-validated `.hmc` + `PROV-O` audit evidence (offset 96).
    pub hmc_assurance_bundle_root: [u8; 32],
    /// Bitmask of UN SDGs, `ASSA 5000` / `ISSA 5000`, and `AASB S2` alignment bits (offset 128).
    pub sdg_and_aasb_taxonomy_mask: u64,
    /// Lifecycle state: `0x00` Available, `0x01` ForwardCommitted, `0x02` PermanentlyRetired (offset 136).
    pub retirement_state: u8,
    /// Explicit zeroed padding preventing uninitialized stack byte leakage (offset 137).
    pub reserved_pad: [u8; 3],
    /// Reporting period code (e.g. `2026_2027` for `FY2026-27`) (offset 140).
    pub reporting_period_code: u32,
}

impl DualFacetVitalIssuance {
    /// Computes the deterministic BLAKE3 digest binding all fields of this issuance lot.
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
///
/// Strictly forbids representing external ESG contribution lots as netting out internal gross
/// Scope 1/2/3 emissions, labor violations, or environmental harm.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct NonNettingAttestation {
    /// Immutable covenant marker: must equal `1` (prohibits internal netting).
    pub forbids_internal_netting: u8,
    /// Must equal `1` (attests strictly positive external societal/ecological contribution).
    pub external_contribution_only: u8,
    /// Explicit zeroed alignment padding.
    pub reserved_pad: [u8; 6],
    /// BLAKE3 digest of the `qcur:NonNettingAttestation` SHACL/RDF covenant term.
    pub covenant_digest: [u8; 32],
}

impl NonNettingAttestation {
    /// Returns the canonical immutable `NonNettingAttestation` with `forbids_internal_netting = 1`.
    pub fn canonical_clean_hands() -> Self {
        Self {
            forbids_internal_netting: 1,
            external_contribution_only: 1,
            reserved_pad: [0u8; 6],
            covenant_digest: *blake3::hash(NON_NETTING_DOMAIN_TAG).as_bytes(),
        }
    }

    /// Validates that internal netting is strictly forbidden and padding/covenant fields are valid.
    pub fn validate(&self) -> Result<(), EsgError> {
        if self.reserved_pad != [0u8; 6] { return Err(EsgError::NonZeroPadding); }
        if self.forbids_internal_netting != 1 || self.external_contribution_only != 1 { return Err(EsgError::InternalNettingForbidden); }
        if self.covenant_digest == [0u8; 32] { return Err(EsgError::EmptyRequiredField); }
        Ok(())
    }
}

const _: () = {
    assert!(size_of::<NonNettingAttestation>() == 40 && align_of::<NonNettingAttestation>() == 8);
    assert!(offset_of!(NonNettingAttestation, forbids_internal_netting) == 0);
    assert!(offset_of!(NonNettingAttestation, external_contribution_only) == 1);
    assert!(offset_of!(NonNettingAttestation, reserved_pad) == 2);
    assert!(offset_of!(NonNettingAttestation, covenant_digest) == 8);
};

/// Input parameters for minting a `DualFacetVitalIssuance` lot.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DualFacetIssuanceRequest {
    pub worker_mutual_credit_id: [u8; 32], pub credit_domain_iri_id: u64,
    pub spendable_micro_units: LeU128, pub cohort_geohash_coarse: u32,
    pub cohort_contributor_count: u32, pub hmc_assurance_bundle_root: [u8; 32],
    pub sdg_and_aasb_taxonomy_mask: u64, pub reporting_period_code: u32,
    pub energy_source_class: EnergySourceClass,
    pub humanitarian_or_research_override: bool, pub forward_committed: bool,
}

/// Input parameters for irreversible one-way retirement of an ESG contribution lot.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct EsgRetirementRequest {
    pub buyer_entity_commitment: [u8; 32], pub reporting_period_code: u32,
    pub pouw_checkpoint_hash: [u8; 32], pub retired_at_epoch: u64,
    pub non_netting: NonNettingAttestation,
}

/// Immutable certificate emitted upon permanent one-way retirement (`0x02`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct EsgRetirementCertificate {
    pub esg_contribution_lot_id: [u8; 32], pub buyer_entity_commitment: [u8; 32],
    pub pouw_checkpoint_hash: [u8; 32], pub hmc_assurance_bundle_root: [u8; 32],
    pub non_netting: NonNettingAttestation, pub sdg_and_aasb_taxonomy_mask: u64,
    pub retired_at_epoch: u64, pub reporting_period_code: u32,
    pub cohort_geohash_coarse: u32, pub cohort_contributor_count: u32,
    pub reserved_pad: u32, pub certificate_digest: [u8; 32],
}

const _: () = {
    assert!(size_of::<EsgRetirementCertificate>() == 232 && align_of::<EsgRetirementCertificate>() == 8);
    assert!(offset_of!(EsgRetirementCertificate, non_netting) == 128);
    assert!(offset_of!(EsgRetirementCertificate, certificate_digest) == 200);
};

/// Input parameters for issuing a `PATCH-VOL2` SDG-3 Open-Medicine Screening campaign lot.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Sdg3OpenMedicineLotRequest {
    pub worker_mutual_credit_id: [u8; 32], pub open_commons_license_qhash: u64,
    pub screening_tickets: u64, pub energy_source_class: EnergySourceClass,
    pub exergy_recovered_bps: u16, pub vital_work_hours: u64,
    pub cohort_geohash_coarse: u32, pub cohort_contributor_count: u32,
    pub hmc_assurance_bundle_root: [u8; 32], pub extra_taxonomy_mask: u16,
    pub reporting_period_code: u32,
    pub humanitarian_or_research_override: bool, pub forward_committed: bool,
}

fn derive_esg_lot_id(req: &DualFacetIssuanceRequest) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-esg/lot-id/v1\0");
    h.update(&req.worker_mutual_credit_id);
    h.update(&req.credit_domain_iri_id.to_le_bytes());
    h.update(&req.spendable_micro_units.0);
    h.update(&req.cohort_geohash_coarse.to_le_bytes());
    h.update(&req.cohort_contributor_count.to_le_bytes());
    h.update(&req.hmc_assurance_bundle_root);
    h.update(&req.sdg_and_aasb_taxonomy_mask.to_le_bytes());
    h.update(&req.reporting_period_code.to_le_bytes());
    h.update(&[req.energy_source_class as u8]);
    *h.finalize().as_bytes()
}

/// Mints a `DualFacetVitalIssuance` lot enforcing `k >= 25` contributor anonymity and rejecting
/// `0x04 UnmatchedGridMix` unless `humanitarian_or_research_override` is explicitly authorized.
pub fn issue_dual_facet_esg_lot(req: &DualFacetIssuanceRequest) -> Result<DualFacetVitalIssuance, EsgError> {
    if req.cohort_contributor_count < MIN_COHORT_K_ANONYMITY {
        return Err(EsgError::CohortTooSmall { count: req.cohort_contributor_count, min: MIN_COHORT_K_ANONYMITY });
    }
    if req.energy_source_class == EnergySourceClass::UnmatchedGridMix && !req.humanitarian_or_research_override {
        return Err(EsgError::UnmatchedGridMixIneligible);
    }
    if req.spendable_micro_units.to_u128() == 0 { return Err(EsgError::ZeroSpendableUnits); }
    if req.sdg_and_aasb_taxonomy_mask == 0 { return Err(EsgError::EmptyTaxonomyMask); }
    if req.reporting_period_code == 0 || req.credit_domain_iri_id == 0
        || req.worker_mutual_credit_id == [0u8; 32] || req.hmc_assurance_bundle_root == [0u8; 32]
    {
        return Err(EsgError::EmptyRequiredField);
    }
    let retirement_state = if req.forward_committed { RETIREMENT_FORWARD_COMMITTED } else { RETIREMENT_AVAILABLE_FOR_FUNDING };
    Ok(DualFacetVitalIssuance {
        worker_mutual_credit_id: req.worker_mutual_credit_id, credit_domain_iri_id: req.credit_domain_iri_id,
        spendable_micro_units: req.spendable_micro_units, esg_contribution_lot_id: derive_esg_lot_id(req),
        cohort_geohash_coarse: req.cohort_geohash_coarse, cohort_contributor_count: req.cohort_contributor_count,
        hmc_assurance_bundle_root: req.hmc_assurance_bundle_root, sdg_and_aasb_taxonomy_mask: req.sdg_and_aasb_taxonomy_mask,
        retirement_state, reserved_pad: [0u8; 3], reporting_period_code: req.reporting_period_code,
    })
}

/// Transitions an `AvailableForFunding` (`0x00`) lot one-way into `ForwardCommitted` (`0x01`).
pub fn forward_commit_esg_lot(lot: &mut DualFacetVitalIssuance) -> Result<(), EsgError> {
    if lot.reserved_pad != [0u8; 3] { return Err(EsgError::NonZeroPadding); }
    match lot.state() {
        Some(EsgRetirementState::AvailableForFunding) => { lot.retirement_state = RETIREMENT_FORWARD_COMMITTED; Ok(()) }
        Some(EsgRetirementState::ForwardCommitted) => Err(EsgError::AlreadyForwardCommitted),
        Some(EsgRetirementState::PermanentlyRetired) => Err(EsgError::AlreadyRetired),
        None => Err(EsgError::InvalidRetirementState),
    }
}

/// Executes irreversible one-way retirement (`0x00` or `0x01` -> `0x02`), enforcing `k >= 25`
/// and `NonNettingAttestation` (`forbids_internal_netting == 1`), and returns the certificate.
pub fn retire_esg_lot(lot: &mut DualFacetVitalIssuance, req: &EsgRetirementRequest) -> Result<EsgRetirementCertificate, EsgError> {
    if lot.reserved_pad != [0u8; 3] { return Err(EsgError::NonZeroPadding); }
    if lot.cohort_contributor_count < MIN_COHORT_K_ANONYMITY {
        return Err(EsgError::CohortTooSmall { count: lot.cohort_contributor_count, min: MIN_COHORT_K_ANONYMITY });
    }
    match lot.state() {
        Some(EsgRetirementState::AvailableForFunding | EsgRetirementState::ForwardCommitted) => {}
        Some(EsgRetirementState::PermanentlyRetired) => return Err(EsgError::AlreadyRetired),
        None => return Err(EsgError::InvalidRetirementState),
    }
    req.non_netting.validate()?;
    if req.buyer_entity_commitment == [0u8; 32] || req.pouw_checkpoint_hash == [0u8; 32] || req.reporting_period_code == 0 {
        return Err(EsgError::EmptyRequiredField);
    }
    lot.retirement_state = RETIREMENT_PERMANENTLY_RETIRED;
    lot.reporting_period_code = req.reporting_period_code;

    let mut h = blake3::Hasher::new();
    h.update(b"qualia-esg/retirement-cert/v1\0");
    h.update(&lot.esg_contribution_lot_id); h.update(&req.buyer_entity_commitment);
    h.update(&req.pouw_checkpoint_hash); h.update(&lot.hmc_assurance_bundle_root);
    h.update(&req.non_netting.covenant_digest); h.update(&lot.sdg_and_aasb_taxonomy_mask.to_le_bytes());
    h.update(&req.retired_at_epoch.to_le_bytes()); h.update(&req.reporting_period_code.to_le_bytes());
    h.update(&lot.cohort_geohash_coarse.to_le_bytes()); h.update(&lot.cohort_contributor_count.to_le_bytes());

    Ok(EsgRetirementCertificate {
        esg_contribution_lot_id: lot.esg_contribution_lot_id, buyer_entity_commitment: req.buyer_entity_commitment,
        pouw_checkpoint_hash: req.pouw_checkpoint_hash, hmc_assurance_bundle_root: lot.hmc_assurance_bundle_root,
        non_netting: req.non_netting, sdg_and_aasb_taxonomy_mask: lot.sdg_and_aasb_taxonomy_mask,
        retired_at_epoch: req.retired_at_epoch, reporting_period_code: req.reporting_period_code,
        cohort_geohash_coarse: lot.cohort_geohash_coarse, cohort_contributor_count: lot.cohort_contributor_count,
        reserved_pad: 0, certificate_digest: *h.finalize().as_bytes(),
    })
}

/// Issues a `PATCH-VOL2` SDG-3 Open-Medicine Screening campaign lot grounded in
/// `qualia-thermodynamics` energy floor math with `SDG_03_OPEN_MEDICINE_SCREENING` (`0x0004`) set.
pub fn issue_sdg3_open_medicine_lot(
    req: &Sdg3OpenMedicineLotRequest,
) -> Result<(DualFacetVitalIssuance, ScreeningCampaignEnergyFloor), EsgError> {
    if req.screening_tickets == 0 || req.open_commons_license_qhash == 0 {
        return Err(EsgError::InvalidSdg3Configuration);
    }
    let campaign_floor = compute_screening_campaign_energy_floor(req.screening_tickets, req.energy_source_class, req.exergy_recovered_bps)?;
    let base_floor = compute_base_resource_floor_units(
        campaign_floor.expended_millijoules, req.exergy_recovered_bps, req.energy_source_class, req.screening_tickets, req.vital_work_hours,
    )?;
    let taxonomy_mask = (SDG_03_OPEN_MEDICINE_SCREENING | ASSA_5000_ALIGNMENT | ISSA_5000_ALIGNMENT | req.extra_taxonomy_mask) as u64;
    let lot = issue_dual_facet_esg_lot(&DualFacetIssuanceRequest {
        worker_mutual_credit_id: req.worker_mutual_credit_id, credit_domain_iri_id: req.open_commons_license_qhash,
        spendable_micro_units: LeU128::from_u128(base_floor.max(1)), cohort_geohash_coarse: req.cohort_geohash_coarse,
        cohort_contributor_count: req.cohort_contributor_count, hmc_assurance_bundle_root: req.hmc_assurance_bundle_root,
        sdg_and_aasb_taxonomy_mask: taxonomy_mask, reporting_period_code: req.reporting_period_code,
        energy_source_class: req.energy_source_class, humanitarian_or_research_override: req.humanitarian_or_research_override,
        forward_committed: req.forward_committed,
    })?;
    Ok((lot, campaign_floor))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_req(k: u32, src: EnergySourceClass, override_grid: bool) -> DualFacetIssuanceRequest {
        DualFacetIssuanceRequest {
            worker_mutual_credit_id: [0x11u8; 32], credit_domain_iri_id: q_hash("https://ns.webcivics.net/vital-work#EcologicalStewardship"),
            spendable_micro_units: LeU128::from_u64(1_381_370), cohort_geohash_coarse: 0x0620_2612,
            cohort_contributor_count: k, hmc_assurance_bundle_root: [0x22u8; 32],
            sdg_and_aasb_taxonomy_mask: (SDG_07_CLEAN_ENERGY | SDG_13_CLIMATE_ACTION | SDG_15_LIFE_ON_LAND | ASSA_5000_ALIGNMENT | ISSA_5000_ALIGNMENT) as u64,
            reporting_period_code: REPORTING_PERIOD_FY2026_27, energy_source_class: src,
            humanitarian_or_research_override: override_grid, forward_committed: false,
        }
    }

    #[test]
    fn issuance_k_anonymity_grid_mix_and_one_way_retirement() {
        assert_eq!(issue_dual_facet_esg_lot(&sample_req(24, EnergySourceClass::CurtailedOrOffGridSolar, false)), Err(EsgError::CohortTooSmall { count: 24, min: 25 }));
        assert_eq!(issue_dual_facet_esg_lot(&sample_req(25, EnergySourceClass::UnmatchedGridMix, false)), Err(EsgError::UnmatchedGridMixIneligible));
        assert!(issue_dual_facet_esg_lot(&sample_req(25, EnergySourceClass::UnmatchedGridMix, true)).is_ok());

        let mut lot = issue_dual_facet_esg_lot(&sample_req(25, EnergySourceClass::CurtailedOrOffGridSolar, false)).unwrap();
        assert_eq!(lot.state(), Some(EsgRetirementState::AvailableForFunding));
        forward_commit_esg_lot(&mut lot).unwrap();
        assert_eq!(forward_commit_esg_lot(&mut lot), Err(EsgError::AlreadyForwardCommitted));

        let mut bad_netting = NonNettingAttestation::canonical_clean_hands();
        bad_netting.forbids_internal_netting = 0;
        let bad_ret_req = EsgRetirementRequest {
            buyer_entity_commitment: [0x33u8; 32], reporting_period_code: REPORTING_PERIOD_FY2026_27,
            pouw_checkpoint_hash: [0x44u8; 32], retired_at_epoch: 1_798_761_600, non_netting: bad_netting,
        };
        assert_eq!(retire_esg_lot(&mut lot, &bad_ret_req), Err(EsgError::InternalNettingForbidden));

        let ok_ret_req = EsgRetirementRequest { non_netting: NonNettingAttestation::canonical_clean_hands(), ..bad_ret_req };
        let cert = retire_esg_lot(&mut lot, &ok_ret_req).unwrap();
        assert_eq!(lot.state(), Some(EsgRetirementState::PermanentlyRetired));
        assert_eq!(cert.non_netting.forbids_internal_netting, 1);
        assert_eq!(retire_esg_lot(&mut lot, &ok_ret_req), Err(EsgError::AlreadyRetired));
    }

    #[test]
    fn sdg3_open_medicine_campaign_lot_sets_patch_vol2_bit() {
        let req = Sdg3OpenMedicineLotRequest {
            worker_mutual_credit_id: [0x55u8; 32], open_commons_license_qhash: q_hash("https://ns.webcivics.net/license#HealthCommonsOpenMedicine"),
            screening_tickets: 500_000, energy_source_class: EnergySourceClass::CurtailedOrOffGridSolar,
            exergy_recovered_bps: 6_500, vital_work_hours: 10, cohort_geohash_coarse: 0x0620_0001,
            cohort_contributor_count: 32, hmc_assurance_bundle_root: [0x66u8; 32], extra_taxonomy_mask: SDG_07_CLEAN_ENERGY,
            reporting_period_code: REPORTING_PERIOD_FY2026_27, humanitarian_or_research_override: false, forward_committed: true,
        };
        let (lot, floor) = issue_sdg3_open_medicine_lot(&req).unwrap();
        assert!(lot.has_taxonomy_bit(SDG_03_OPEN_MEDICINE_SCREENING));
        assert!(lot.has_taxonomy_bit(ASSA_5000_ALIGNMENT | ISSA_5000_ALIGNMENT | SDG_07_CLEAN_ENERGY));
        assert_eq!(lot.state(), Some(EsgRetirementState::ForwardCommitted));
        assert_eq!((floor.energy_micro_kwh, floor.energy_cost_nano_aud), (62_500_000, 437_500_000));
    }
}
