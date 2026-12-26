// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Offline RFC 8949 §4.2 deterministic CBOR-LD `AuditorAssurancePackage` builder and verifier
//! for `AASB S2`, `ASSA 5000`, `ISSA 5000`, and EU `CSRD` sustainability assurance engagements.

use hmc_kit::verify_tier_b_hmc;
use ml_dsa::{ExpandedSigningKey, MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_snow::AttestedQuorumTicket;
use qualia_thermodynamics::EnergySourceClass;
use qualia_vault::{
    ct_eq_32, encode_mldsa65_vk, CanonicalCborReader, CanonicalCborWriter, CborError, LeU128,
    ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

use crate::registry::{verify_mldsa_ctx, verify_pouw_quorum_finality};
use crate::{
    derive_esg_lot_id_from_fields, validate_taxonomy_mask, DualFacetVitalIssuance, EsgError,
    EsgRetirementCertificate, NonNettingAttestation, MIN_COHORT_K_ANONYMITY,
    RETIREMENT_PERMANENTLY_RETIRED,
};

/// Wire version of the CBOR-LD `AuditorAssurancePackage` (v2 binds `cls` and `coh`).
pub const ASSURANCE_BUNDLE_VERSION: u16 = 2;
/// FIPS 204 `ML-DSA-65` context string bound to every offline ESG assurance signature.
pub const CTX_ESG_ASSURANCE: &[u8] = b"qualia:esg:assa5000:v1";
/// Maximum stack-safe encoded CBOR-LD byte length (`12 KiB`).
pub const ASSURANCE_BUNDLE_MAX_BYTES: usize = 12_288;
const ASSURANCE_MAP_KEY_COUNT: usize = 23;

/// Self-contained offline `ASSA 5000` / `ISSA 5000` CBOR-LD Auditor Assurance Package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditorAssurancePackage {
    pub version: u16,
    pub lot: DualFacetVitalIssuance,
    pub energy_source_class: u8,
    pub cohort_membership_commitment: [u8; 32],
    pub buyer_entity_commitment: [u8; 32],
    pub pouw_checkpoint_hash: [u8; 32],
    pub retired_at_epoch: u64,
    pub non_netting: NonNettingAttestation,
    pub steward_public_key: [u8; ML_DSA_65_PK_LEN],
    pub steward_signature: [u8; ML_DSA_65_SIG_LEN],
    pub fiduciary_public_key: [u8; ML_DSA_65_PK_LEN],
    pub fiduciary_signature: [u8; ML_DSA_65_SIG_LEN],
}

/// Verified offline summary returned by [`verify_assurance_bundle_pinned`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AssuranceVerificationSummary {
    pub esg_contribution_lot_id: [u8; 32],
    pub hmc_assurance_bundle_root: [u8; 32],
    pub cohort_membership_commitment: [u8; 32],
    pub buyer_entity_commitment: [u8; 32],
    pub pouw_checkpoint_hash: [u8; 32],
    pub steward_pk_digest: [u8; 32],
    pub fiduciary_pk_digest: [u8; 32],
    pub package_digest: [u8; 32],
    pub sdg_and_aasb_taxonomy_mask: u64,
    pub retired_at_epoch: u64,
    pub cohort_geohash_coarse: u32,
    pub cohort_contributor_count: u32,
    pub reporting_period_code: u32,
    pub energy_source_class: u8,
    pub retirement_state: u8,
    pub forbids_internal_netting: u8,
}

fn map_cbor_err(err: CborError) -> EsgError {
    match err {
        CborError::BufferOverflow => EsgError::BufferOverflow,
        CborError::UnsortedOrDuplicateKey => EsgError::UnsortedOrDuplicateCborKey,
        CborError::TrailingBytes => EsgError::TrailingBytes,
        _ => EsgError::InvalidCborLd,
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn compute_package_signing_digest(
    version: u16,
    lot: &DualFacetVitalIssuance,
    energy_source_class: u8,
    cohort_membership_commitment: &[u8; 32],
    buyer_entity_commitment: &[u8; 32],
    pouw_checkpoint_hash: &[u8; 32],
    retired_at_epoch: u64,
    non_netting: &NonNettingAttestation,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-esg/assurance-signing/v2\0");
    h.update(&version.to_le_bytes());
    h.update(&lot.worker_mutual_credit_id);
    h.update(&lot.credit_domain_iri_id.to_le_bytes());
    h.update(&lot.spendable_micro_units.0);
    h.update(&lot.esg_contribution_lot_id);
    h.update(&lot.cohort_geohash_coarse.to_le_bytes());
    h.update(&lot.cohort_contributor_count.to_le_bytes());
    h.update(&[energy_source_class]);
    h.update(cohort_membership_commitment);
    h.update(&lot.hmc_assurance_bundle_root);
    h.update(&lot.sdg_and_aasb_taxonomy_mask.to_le_bytes());
    h.update(&[lot.retirement_state]);
    h.update(&lot.reporting_period_code.to_le_bytes());
    h.update(buyer_entity_commitment);
    h.update(pouw_checkpoint_hash);
    h.update(&retired_at_epoch.to_le_bytes());
    h.update(&[non_netting.forbids_internal_netting, non_netting.external_contribution_only]);
    h.update(&non_netting.covenant_digest);
    *h.finalize().as_bytes()
}

fn validate_assurance_invariants(
    version: u16,
    lot: &DualFacetVitalIssuance,
    energy_source_class: u8,
    cohort_membership_commitment: &[u8; 32],
    buyer_entity_commitment: &[u8; 32],
    pouw_checkpoint_hash: &[u8; 32],
    non_netting: &NonNettingAttestation,
) -> Result<(), EsgError> {
    if version != ASSURANCE_BUNDLE_VERSION { return Err(EsgError::UnsupportedBundleVersion); }
    if lot.reserved_pad != [0u8; 3] { return Err(EsgError::NonZeroPadding); }
    if lot.cohort_contributor_count < MIN_COHORT_K_ANONYMITY {
        return Err(EsgError::CohortTooSmall { count: lot.cohort_contributor_count, min: MIN_COHORT_K_ANONYMITY });
    }
    if lot.retirement_state != RETIREMENT_PERMANENTLY_RETIRED { return Err(EsgError::InvalidRetirementState); }
    if lot.spendable_micro_units.to_u128() == 0 { return Err(EsgError::ZeroSpendableUnits); }
    validate_taxonomy_mask(lot.sdg_and_aasb_taxonomy_mask)?;
    let energy_cls = EnergySourceClass::from_u8(energy_source_class)
        .ok_or(EsgError::InvalidEnergySourceClass)?;
    if lot.reporting_period_code == 0 || lot.credit_domain_iri_id == 0
        || lot.worker_mutual_credit_id == [0u8; 32] || lot.esg_contribution_lot_id == [0u8; 32]
        || lot.hmc_assurance_bundle_root == [0u8; 32] || *cohort_membership_commitment == [0u8; 32]
        || *buyer_entity_commitment == [0u8; 32] || *pouw_checkpoint_hash == [0u8; 32]
    {
        return Err(EsgError::EmptyRequiredField);
    }
    non_netting.validate()?;
    let expected_lot_id = derive_esg_lot_id_from_fields(
        &lot.worker_mutual_credit_id,
        lot.credit_domain_iri_id,
        lot.spendable_micro_units,
        lot.cohort_geohash_coarse,
        lot.cohort_contributor_count,
        cohort_membership_commitment,
        &lot.hmc_assurance_bundle_root,
        lot.sdg_and_aasb_taxonomy_mask,
        lot.reporting_period_code,
        energy_cls,
    );
    if !ct_eq_32(&lot.esg_contribution_lot_id, &expected_lot_id) {
        return Err(EsgError::DigestMismatch);
    }
    Ok(())
}

/// Builds and signs a dual-witness `AuditorAssurancePackage`, cross-checking ALL shared fields
/// between `lot` and `cert` and verifying `lot.esg_contribution_lot_id` derivation.
pub fn build_and_sign_assurance_package(
    lot: &DualFacetVitalIssuance,
    cert: &EsgRetirementCertificate,
    energy_source_class: EnergySourceClass,
    cohort_membership_commitment: [u8; 32],
    steward_sk: &ExpandedSigningKey<MlDsa65>,
    fiduciary_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<AuditorAssurancePackage, EsgError> {
    if !ct_eq_32(&lot.esg_contribution_lot_id, &cert.esg_contribution_lot_id)
        || !ct_eq_32(&lot.hmc_assurance_bundle_root, &cert.hmc_assurance_bundle_root)
        || lot.reporting_period_code != cert.reporting_period_code
        || lot.cohort_geohash_coarse != cert.cohort_geohash_coarse
        || lot.cohort_contributor_count != cert.cohort_contributor_count
        || lot.sdg_and_aasb_taxonomy_mask != cert.sdg_and_aasb_taxonomy_mask
    {
        return Err(EsgError::DigestMismatch);
    }
    validate_assurance_invariants(
        ASSURANCE_BUNDLE_VERSION, lot, energy_source_class as u8, &cohort_membership_commitment,
        &cert.buyer_entity_commitment, &cert.pouw_checkpoint_hash, &cert.non_netting,
    )?;
    let steward_public_key = encode_mldsa65_vk(&steward_sk.verifying_key().clone());
    let fiduciary_public_key = encode_mldsa65_vk(&fiduciary_sk.verifying_key().clone());
    if ct_eq_32(blake3::hash(&steward_public_key).as_bytes(), blake3::hash(&fiduciary_public_key).as_bytes()) {
        return Err(EsgError::DuplicateSigner);
    }
    let digest = compute_package_signing_digest(
        ASSURANCE_BUNDLE_VERSION, lot, energy_source_class as u8, &cohort_membership_commitment,
        &cert.buyer_entity_commitment, &cert.pouw_checkpoint_hash, cert.retired_at_epoch, &cert.non_netting,
    );
    let s_sig = steward_sk.sign_deterministic(&digest, CTX_ESG_ASSURANCE).map_err(|_| EsgError::InvalidMlDsaKeyOrSignature)?;
    let f_sig = fiduciary_sk.sign_deterministic(&digest, CTX_ESG_ASSURANCE).map_err(|_| EsgError::InvalidMlDsaKeyOrSignature)?;
    let (mut steward_signature, mut fiduciary_signature) = ([0u8; ML_DSA_65_SIG_LEN], [0u8; ML_DSA_65_SIG_LEN]);
    steward_signature.copy_from_slice(s_sig.encode().as_slice());
    fiduciary_signature.copy_from_slice(f_sig.encode().as_slice());
    Ok(AuditorAssurancePackage {
        version: ASSURANCE_BUNDLE_VERSION, lot: *lot, energy_source_class: energy_source_class as u8,
        cohort_membership_commitment, buyer_entity_commitment: cert.buyer_entity_commitment,
        pouw_checkpoint_hash: cert.pouw_checkpoint_hash, retired_at_epoch: cert.retired_at_epoch,
        non_netting: cert.non_netting, steward_public_key, steward_signature,
        fiduciary_public_key, fiduciary_signature,
    })
}

fn put_u64<'k>(w: &mut CanonicalCborWriter<'_>, prev: &mut Option<&'k str>, k: &'k str, v: u64) -> Result<(), EsgError> {
    w.write_sorted_tstr_key(prev, k).map_err(map_cbor_err)?;
    w.write_uint(v).map_err(map_cbor_err)
}

fn put_bstr<'k>(w: &mut CanonicalCborWriter<'_>, prev: &mut Option<&'k str>, k: &'k str, v: &[u8]) -> Result<(), EsgError> {
    w.write_sorted_tstr_key(prev, k).map_err(map_cbor_err)?;
    w.write_bstr(v).map_err(map_cbor_err)
}

pub(crate) fn write_package_cbor(pkg: &AuditorAssurancePackage, out: &mut [u8]) -> Result<usize, EsgError> {
    let mut w = CanonicalCborWriter::new(out);
    w.write_cbor_ld_tag().map_err(map_cbor_err)?;
    w.write_map_len(ASSURANCE_MAP_KEY_COUNT).map_err(map_cbor_err)?;
    let mut prev = None;
    put_bstr(&mut w, &mut prev, "buy", &pkg.buyer_entity_commitment)?;
    put_u64(&mut w, &mut prev, "cls", pkg.energy_source_class as u64)?;
    put_bstr(&mut w, &mut prev, "coh", &pkg.cohort_membership_commitment)?;
    put_bstr(&mut w, &mut prev, "cov", &pkg.non_netting.covenant_digest)?;
    put_u64(&mut w, &mut prev, "dom", pkg.lot.credit_domain_iri_id)?;
    put_u64(&mut w, &mut prev, "epc", pkg.retired_at_epoch)?;
    put_u64(&mut w, &mut prev, "ext", pkg.non_netting.external_contribution_only as u64)?;
    put_u64(&mut w, &mut prev, "geo", pkg.lot.cohort_geohash_coarse as u64)?;
    put_bstr(&mut w, &mut prev, "hmc", &pkg.lot.hmc_assurance_bundle_root)?;
    put_u64(&mut w, &mut prev, "kcn", pkg.lot.cohort_contributor_count as u64)?;
    put_bstr(&mut w, &mut prev, "lot", &pkg.lot.esg_contribution_lot_id)?;
    put_u64(&mut w, &mut prev, "net", pkg.non_netting.forbids_internal_netting as u64)?;
    put_bstr(&mut w, &mut prev, "pou", &pkg.pouw_checkpoint_hash)?;
    put_u64(&mut w, &mut prev, "prd", pkg.lot.reporting_period_code as u64)?;
    put_u64(&mut w, &mut prev, "ret", pkg.lot.retirement_state as u64)?;
    put_u64(&mut w, &mut prev, "tax", pkg.lot.sdg_and_aasb_taxonomy_mask)?;
    put_u64(&mut w, &mut prev, "ver", pkg.version as u64)?;
    put_bstr(&mut w, &mut prev, "wrk", &pkg.lot.worker_mutual_credit_id)?;
    put_bstr(&mut w, &mut prev, "unit", &pkg.lot.spendable_micro_units.0)?;
    put_bstr(&mut w, &mut prev, "fidPk", &pkg.fiduciary_public_key)?;
    put_bstr(&mut w, &mut prev, "fidSig", &pkg.fiduciary_signature)?;
    put_bstr(&mut w, &mut prev, "stewPk", &pkg.steward_public_key)?;
    put_bstr(&mut w, &mut prev, "stewSig", &pkg.steward_signature)?;
    Ok(w.try_finish().map_err(map_cbor_err)?.len())
}

pub fn encode_assurance_bundle_bytes(pkg: &AuditorAssurancePackage, out: &mut [u8]) -> Result<usize, EsgError> {
    validate_assurance_invariants(
        pkg.version, &pkg.lot, pkg.energy_source_class, &pkg.cohort_membership_commitment,
        &pkg.buyer_entity_commitment, &pkg.pouw_checkpoint_hash, &pkg.non_netting,
    )?;
    if ct_eq_32(blake3::hash(&pkg.steward_public_key).as_bytes(), blake3::hash(&pkg.fiduciary_public_key).as_bytes()) {
        return Err(EsgError::DuplicateSigner);
    }
    write_package_cbor(pkg, out)
}

fn read_key_u64<'a>(r: &mut CanonicalCborReader<'a>, prev: &mut Option<&'a str>, expected: &str) -> Result<u64, EsgError> {
    if r.read_sorted_tstr_key(prev).map_err(map_cbor_err)? != expected { return Err(EsgError::InvalidCborLd); }
    r.read_uint().map_err(map_cbor_err)
}

fn read_key_fixed<'a, const N: usize>(r: &mut CanonicalCborReader<'a>, prev: &mut Option<&'a str>, expected: &str) -> Result<[u8; N], EsgError> {
    if r.read_sorted_tstr_key(prev).map_err(map_cbor_err)? != expected { return Err(EsgError::InvalidCborLd); }
    <[u8; N]>::try_from(r.read_bstr().map_err(map_cbor_err)?).map_err(|_| EsgError::InvalidCborLd)
}

/// Unpinned structural/signature debug verifier; production callers MUST use [`verify_assurance_bundle_pinned`].
pub fn verify_assurance_bundle_bytes_unpinned_debug(bytes: &[u8]) -> Result<AssuranceVerificationSummary, EsgError> {
    let mut r = CanonicalCborReader::new(bytes);
    r.expect_cbor_ld_tag().map_err(map_cbor_err)?;
    if r.read_map_len().map_err(map_cbor_err)? != ASSURANCE_MAP_KEY_COUNT { return Err(EsgError::InvalidCborLd); }
    let mut prev = None;
    let buyer_entity_commitment: [u8; 32] = read_key_fixed(&mut r, &mut prev, "buy")?;
    let energy_source_class = u8::try_from(read_key_u64(&mut r, &mut prev, "cls")?).map_err(|_| EsgError::InvalidEnergySourceClass)?;
    let cohort_membership_commitment: [u8; 32] = read_key_fixed(&mut r, &mut prev, "coh")?;
    let covenant_digest: [u8; 32] = read_key_fixed(&mut r, &mut prev, "cov")?;
    let credit_domain_iri_id = read_key_u64(&mut r, &mut prev, "dom")?;
    let retired_at_epoch = read_key_u64(&mut r, &mut prev, "epc")?;
    let ext = u8::try_from(read_key_u64(&mut r, &mut prev, "ext")?).map_err(|_| EsgError::InternalNettingForbidden)?;
    let cohort_geohash_coarse = u32::try_from(read_key_u64(&mut r, &mut prev, "geo")?).map_err(|_| EsgError::InvalidCborLd)?;
    let hmc_assurance_bundle_root: [u8; 32] = read_key_fixed(&mut r, &mut prev, "hmc")?;
    let cohort_contributor_count = u32::try_from(read_key_u64(&mut r, &mut prev, "kcn")?).map_err(|_| EsgError::InvalidCborLd)?;
    let esg_contribution_lot_id: [u8; 32] = read_key_fixed(&mut r, &mut prev, "lot")?;
    let net = u8::try_from(read_key_u64(&mut r, &mut prev, "net")?).map_err(|_| EsgError::InternalNettingForbidden)?;
    let pouw_checkpoint_hash: [u8; 32] = read_key_fixed(&mut r, &mut prev, "pou")?;
    let reporting_period_code = u32::try_from(read_key_u64(&mut r, &mut prev, "prd")?).map_err(|_| EsgError::InvalidCborLd)?;
    let retirement_state = u8::try_from(read_key_u64(&mut r, &mut prev, "ret")?).map_err(|_| EsgError::InvalidRetirementState)?;
    let sdg_and_aasb_taxonomy_mask = read_key_u64(&mut r, &mut prev, "tax")?;
    let version = u16::try_from(read_key_u64(&mut r, &mut prev, "ver")?).map_err(|_| EsgError::UnsupportedBundleVersion)?;
    let worker_mutual_credit_id: [u8; 32] = read_key_fixed(&mut r, &mut prev, "wrk")?;
    let unit_bytes: [u8; 16] = read_key_fixed(&mut r, &mut prev, "unit")?;
    let fiduciary_pk: [u8; ML_DSA_65_PK_LEN] = read_key_fixed(&mut r, &mut prev, "fidPk")?;
    let fiduciary_sig: [u8; ML_DSA_65_SIG_LEN] = read_key_fixed(&mut r, &mut prev, "fidSig")?;
    let steward_pk: [u8; ML_DSA_65_PK_LEN] = read_key_fixed(&mut r, &mut prev, "stewPk")?;
    let steward_sig: [u8; ML_DSA_65_SIG_LEN] = read_key_fixed(&mut r, &mut prev, "stewSig")?;
    r.finish().map_err(map_cbor_err)?;

    let lot = DualFacetVitalIssuance {
        worker_mutual_credit_id, credit_domain_iri_id, spendable_micro_units: LeU128(unit_bytes),
        esg_contribution_lot_id, cohort_geohash_coarse, cohort_contributor_count, hmc_assurance_bundle_root,
        sdg_and_aasb_taxonomy_mask, retirement_state, reserved_pad: [0u8; 3], reporting_period_code,
    };
    let non_netting = NonNettingAttestation {
        forbids_internal_netting: net, external_contribution_only: ext, reserved_pad: [0u8; 6], covenant_digest,
    };
    validate_assurance_invariants(
        version, &lot, energy_source_class, &cohort_membership_commitment,
        &buyer_entity_commitment, &pouw_checkpoint_hash, &non_netting,
    )?;
    let digest = compute_package_signing_digest(
        version, &lot, energy_source_class, &cohort_membership_commitment,
        &buyer_entity_commitment, &pouw_checkpoint_hash, retired_at_epoch, &non_netting,
    );
    verify_mldsa_ctx(&steward_pk, &steward_sig, &digest, CTX_ESG_ASSURANCE)?;
    verify_mldsa_ctx(&fiduciary_pk, &fiduciary_sig, &digest, CTX_ESG_ASSURANCE)?;
    let steward_pk_digest = *blake3::hash(&steward_pk).as_bytes();
    let fiduciary_pk_digest = *blake3::hash(&fiduciary_pk).as_bytes();
    if ct_eq_32(&steward_pk_digest, &fiduciary_pk_digest) { return Err(EsgError::DuplicateSigner); }

    Ok(AssuranceVerificationSummary {
        esg_contribution_lot_id, hmc_assurance_bundle_root, cohort_membership_commitment,
        buyer_entity_commitment, pouw_checkpoint_hash, steward_pk_digest, fiduciary_pk_digest,
        package_digest: *blake3::hash(bytes).as_bytes(), sdg_and_aasb_taxonomy_mask, retired_at_epoch,
        cohort_geohash_coarse, cohort_contributor_count, reporting_period_code, energy_source_class,
        retirement_state, forbids_internal_netting: non_netting.forbids_internal_netting,
    })
}

/// Offline pinned verifier checking RFC 8949 CBOR-LD invariants, dual `ML-DSA-65` signatures,
/// and constant-time key pinning against `trusted_steward_pks` and `trusted_fiduciary_pks`.
pub fn verify_assurance_bundle_offline_pinned(
    bytes: &[u8],
    trusted_steward_pks: &[[u8; 32]],
    trusted_fiduciary_pks: &[[u8; 32]],
) -> Result<AssuranceVerificationSummary, EsgError> {
    let summary = verify_assurance_bundle_bytes_unpinned_debug(bytes)?;
    let steward_ok = trusted_steward_pks.iter().any(|p| ct_eq_32(p, &summary.steward_pk_digest));
    let fiduciary_ok = trusted_fiduciary_pks.iter().any(|p| ct_eq_32(p, &summary.fiduciary_pk_digest));
    if !steward_ok || !fiduciary_ok { return Err(EsgError::UntrustedSigner); }
    Ok(summary)
}

/// Canonical verifier checking pinned steward & fiduciary keys, `.hmc` container bytes against
/// `hmc_assurance_bundle_root`, and `qualia-snow` `>= 14/20` finality of `pouw_checkpoint_hash`.
#[allow(clippy::too_many_arguments)]
pub fn verify_assurance_bundle_pinned(
    bytes: &[u8],
    trusted_steward_pks: &[[u8; 32]],
    trusted_fiduciary_pks: &[[u8; 32]],
    hmc_bytes: &[u8],
    hmc_issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
    pouw_finality_tickets: &[(AttestedQuorumTicket, [u8; ML_DSA_65_PK_LEN])],
    trusted_quorum_pks: &[[u8; 32]],
    finality_epoch: u64,
) -> Result<AssuranceVerificationSummary, EsgError> {
    let summary = verify_assurance_bundle_offline_pinned(bytes, trusted_steward_pks, trusted_fiduciary_pks)?;
    let hmc_issuer_digest = *blake3::hash(&encode_mldsa65_vk(hmc_issuer_vk)).as_bytes();
    if !trusted_steward_pks.iter().any(|p| ct_eq_32(p, &hmc_issuer_digest)) {
        return Err(EsgError::UntrustedSigner);
    }
    let verified_hmc = verify_tier_b_hmc(hmc_bytes, hmc_issuer_vk)
        .map_err(|_| EsgError::InvalidHmcContainer)?;
    if !ct_eq_32(&verified_hmc.header.merkle_root, &summary.hmc_assurance_bundle_root) {
        return Err(EsgError::DigestMismatch);
    }
    verify_pouw_quorum_finality(
        pouw_finality_tickets, &summary.pouw_checkpoint_hash, finality_epoch,
        0, summary.retired_at_epoch, trusted_quorum_pks,
    )?;
    Ok(summary)
}
