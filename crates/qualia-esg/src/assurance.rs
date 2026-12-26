// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Offline RFC 8949 §4.2 deterministic CBOR-LD `AuditorAssurancePackage` builder and verifier
//! for `AASB S2`, `ASSA 5000`, `ISSA 5000`, and EU `CSRD` sustainability assurance engagements.

use ml_dsa::{EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{
    ct_eq_32, decode_mldsa65_vk, encode_mldsa65_vk, CanonicalCborReader, CanonicalCborWriter,
    CborError, LeU128, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

use crate::{
    DualFacetVitalIssuance, EsgError, EsgRetirementCertificate, NonNettingAttestation,
    MIN_COHORT_K_ANONYMITY, RETIREMENT_PERMANENTLY_RETIRED,
};

/// Wire version of the CBOR-LD `AuditorAssurancePackage`.
pub const ASSURANCE_BUNDLE_VERSION: u16 = 1;
/// FIPS 204 `ML-DSA-65` context string bound to every offline ESG assurance signature.
pub const CTX_ESG_ASSURANCE: &[u8] = b"qualia:esg:assa5000:v1";
/// Maximum stack-safe encoded CBOR-LD byte length (`12 KiB`).
pub const ASSURANCE_BUNDLE_MAX_BYTES: usize = 12_288;
const ASSURANCE_MAP_KEY_COUNT: usize = 21;

/// Self-contained offline `ASSA 5000` / `ISSA 5000` CBOR-LD Auditor Assurance Package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditorAssurancePackage {
    pub version: u16,
    pub lot: DualFacetVitalIssuance,
    pub buyer_entity_commitment: [u8; 32],
    pub pouw_checkpoint_hash: [u8; 32],
    pub retired_at_epoch: u64,
    pub non_netting: NonNettingAttestation,
    pub steward_public_key: [u8; ML_DSA_65_PK_LEN],
    pub steward_signature: [u8; ML_DSA_65_SIG_LEN],
    pub fiduciary_public_key: [u8; ML_DSA_65_PK_LEN],
    pub fiduciary_signature: [u8; ML_DSA_65_SIG_LEN],
}

/// Verified offline summary returned by [`verify_assurance_bundle_bytes`] with caller key digests.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AssuranceVerificationSummary {
    pub esg_contribution_lot_id: [u8; 32],
    pub hmc_assurance_bundle_root: [u8; 32],
    pub buyer_entity_commitment: [u8; 32],
    pub pouw_checkpoint_hash: [u8; 32],
    /// `BLAKE3(steward_public_key)` for explicit caller pinning.
    pub steward_pk_digest: [u8; 32],
    /// `BLAKE3(fiduciary_public_key)` for explicit caller pinning.
    pub fiduciary_pk_digest: [u8; 32],
    /// `BLAKE3` digest of the canonical CBOR-LD bundle bytes.
    pub package_digest: [u8; 32],
    pub sdg_and_aasb_taxonomy_mask: u64,
    pub retired_at_epoch: u64,
    pub cohort_geohash_coarse: u32,
    pub cohort_contributor_count: u32,
    pub reporting_period_code: u32,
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

fn compute_package_signing_digest(
    version: u16, lot: &DualFacetVitalIssuance, buyer_entity_commitment: &[u8; 32],
    pouw_checkpoint_hash: &[u8; 32], retired_at_epoch: u64, non_netting: &NonNettingAttestation,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-esg/assurance-signing/v1\0");
    h.update(&version.to_le_bytes());
    h.update(&lot.worker_mutual_credit_id);
    h.update(&lot.credit_domain_iri_id.to_le_bytes());
    h.update(&lot.spendable_micro_units.0);
    h.update(&lot.esg_contribution_lot_id);
    h.update(&lot.cohort_geohash_coarse.to_le_bytes());
    h.update(&lot.cohort_contributor_count.to_le_bytes());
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
    version: u16, lot: &DualFacetVitalIssuance, buyer_entity_commitment: &[u8; 32],
    pouw_checkpoint_hash: &[u8; 32], non_netting: &NonNettingAttestation,
) -> Result<(), EsgError> {
    if version != ASSURANCE_BUNDLE_VERSION { return Err(EsgError::UnsupportedBundleVersion); }
    if lot.reserved_pad != [0u8; 3] { return Err(EsgError::NonZeroPadding); }
    if lot.cohort_contributor_count < MIN_COHORT_K_ANONYMITY {
        return Err(EsgError::CohortTooSmall { count: lot.cohort_contributor_count, min: MIN_COHORT_K_ANONYMITY });
    }
    if lot.retirement_state != RETIREMENT_PERMANENTLY_RETIRED { return Err(EsgError::InvalidRetirementState); }
    if lot.spendable_micro_units.to_u128() == 0 { return Err(EsgError::ZeroSpendableUnits); }
    if lot.sdg_and_aasb_taxonomy_mask == 0 { return Err(EsgError::EmptyTaxonomyMask); }
    if lot.reporting_period_code == 0 || lot.credit_domain_iri_id == 0
        || lot.worker_mutual_credit_id == [0u8; 32] || lot.esg_contribution_lot_id == [0u8; 32]
        || lot.hmc_assurance_bundle_root == [0u8; 32] || *buyer_entity_commitment == [0u8; 32]
        || *pouw_checkpoint_hash == [0u8; 32]
    {
        return Err(EsgError::EmptyRequiredField);
    }
    non_netting.validate()
}

/// Builds and signs a dual-witness `AuditorAssurancePackage` using distinct steward and fiduciary keys.
pub fn build_and_sign_assurance_package(
    lot: &DualFacetVitalIssuance, cert: &EsgRetirementCertificate,
    steward_sk: &ExpandedSigningKey<MlDsa65>, fiduciary_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<AuditorAssurancePackage, EsgError> {
    if !ct_eq_32(&lot.esg_contribution_lot_id, &cert.esg_contribution_lot_id)
        || !ct_eq_32(&lot.hmc_assurance_bundle_root, &cert.hmc_assurance_bundle_root)
    {
        return Err(EsgError::DigestMismatch);
    }
    validate_assurance_invariants(
        ASSURANCE_BUNDLE_VERSION, lot, &cert.buyer_entity_commitment, &cert.pouw_checkpoint_hash, &cert.non_netting,
    )?;
    let steward_public_key = encode_mldsa65_vk(&steward_sk.verifying_key().clone());
    let fiduciary_public_key = encode_mldsa65_vk(&fiduciary_sk.verifying_key().clone());
    if ct_eq_32(blake3::hash(&steward_public_key).as_bytes(), blake3::hash(&fiduciary_public_key).as_bytes()) {
        return Err(EsgError::DuplicateSigner);
    }
    let digest = compute_package_signing_digest(
        ASSURANCE_BUNDLE_VERSION, lot, &cert.buyer_entity_commitment,
        &cert.pouw_checkpoint_hash, cert.retired_at_epoch, &cert.non_netting,
    );
    let s_sig = steward_sk.sign_deterministic(&digest, CTX_ESG_ASSURANCE).map_err(|_| EsgError::InvalidMlDsaKeyOrSignature)?;
    let f_sig = fiduciary_sk.sign_deterministic(&digest, CTX_ESG_ASSURANCE).map_err(|_| EsgError::InvalidMlDsaKeyOrSignature)?;
    let (mut steward_signature, mut fiduciary_signature) = ([0u8; ML_DSA_65_SIG_LEN], [0u8; ML_DSA_65_SIG_LEN]);
    steward_signature.copy_from_slice(s_sig.encode().as_slice());
    fiduciary_signature.copy_from_slice(f_sig.encode().as_slice());
    Ok(AuditorAssurancePackage {
        version: ASSURANCE_BUNDLE_VERSION, lot: *lot, buyer_entity_commitment: cert.buyer_entity_commitment,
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

fn write_package_cbor(pkg: &AuditorAssurancePackage, out: &mut [u8]) -> Result<usize, EsgError> {
    let mut w = CanonicalCborWriter::new(out);
    w.write_cbor_ld_tag().map_err(map_cbor_err)?;
    w.write_map_len(ASSURANCE_MAP_KEY_COUNT).map_err(map_cbor_err)?;
    let mut prev = None;
    put_bstr(&mut w, &mut prev, "buy", &pkg.buyer_entity_commitment)?;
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
    Ok(w.len())
}

/// Validates package invariants and encodes an `AuditorAssurancePackage` into RFC 8949 §4.2 CBOR-LD.
pub fn encode_assurance_bundle_bytes(pkg: &AuditorAssurancePackage, out: &mut [u8]) -> Result<usize, EsgError> {
    validate_assurance_invariants(
        pkg.version, &pkg.lot, &pkg.buyer_entity_commitment, &pkg.pouw_checkpoint_hash, &pkg.non_netting,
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

fn verify_mldsa_sig(pk_bytes: &[u8; ML_DSA_65_PK_LEN], sig_bytes: &[u8; ML_DSA_65_SIG_LEN], digest: &[u8; 32]) -> Result<[u8; 32], EsgError> {
    let vk = decode_mldsa65_vk(pk_bytes).map_err(|_| EsgError::InvalidMlDsaKeyOrSignature)?;
    let enc = EncodedSignature::<MlDsa65>::try_from(sig_bytes.as_slice()).map_err(|_| EsgError::InvalidMlDsaKeyOrSignature)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(EsgError::InvalidMlDsaKeyOrSignature)?;
    if !vk.verify_with_context(digest, CTX_ESG_ASSURANCE, &sig) { return Err(EsgError::InvalidMlDsaKeyOrSignature); }
    Ok(*blake3::hash(pk_bytes).as_bytes())
}

/// Offline RFC 8949 §4.2 verifier checking canonical CBOR-LD keys, `k >= 25`, `NonNettingAttestation`,
/// permanent retirement state, and dual distinct `ML-DSA-65` (`steward` + `fiduciary`) signatures.
pub fn verify_assurance_bundle_bytes(bytes: &[u8]) -> Result<AssuranceVerificationSummary, EsgError> {
    let mut r = CanonicalCborReader::new(bytes);
    r.expect_cbor_ld_tag().map_err(map_cbor_err)?;
    if r.read_map_len().map_err(map_cbor_err)? != ASSURANCE_MAP_KEY_COUNT { return Err(EsgError::InvalidCborLd); }
    let mut prev = None;
    let buyer_entity_commitment: [u8; 32] = read_key_fixed(&mut r, &mut prev, "buy")?;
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
    validate_assurance_invariants(version, &lot, &buyer_entity_commitment, &pouw_checkpoint_hash, &non_netting)?;

    let digest = compute_package_signing_digest(
        version, &lot, &buyer_entity_commitment, &pouw_checkpoint_hash, retired_at_epoch, &non_netting,
    );
    let steward_pk_digest = verify_mldsa_sig(&steward_pk, &steward_sig, &digest)?;
    let fiduciary_pk_digest = verify_mldsa_sig(&fiduciary_pk, &fiduciary_sig, &digest)?;
    if ct_eq_32(&steward_pk_digest, &fiduciary_pk_digest) { return Err(EsgError::DuplicateSigner); }

    Ok(AssuranceVerificationSummary {
        esg_contribution_lot_id, hmc_assurance_bundle_root, buyer_entity_commitment, pouw_checkpoint_hash,
        steward_pk_digest, fiduciary_pk_digest, package_digest: *blake3::hash(bytes).as_bytes(),
        sdg_and_aasb_taxonomy_mask, retired_at_epoch, cohort_geohash_coarse, cohort_contributor_count,
        reporting_period_code, retirement_state, forbids_internal_netting: non_netting.forbids_internal_netting,
    })
}

/// Verifies an offline CBOR-LD assurance bundle and checks caller-pinned steward & fiduciary digests.
pub fn verify_assurance_bundle_pinned(
    bytes: &[u8], trusted_steward_pks: &[[u8; 32]], trusted_fiduciary_pks: &[[u8; 32]],
) -> Result<AssuranceVerificationSummary, EsgError> {
    let summary = verify_assurance_bundle_bytes(bytes)?;
    let steward_ok = trusted_steward_pks.iter().any(|p| ct_eq_32(p, &summary.steward_pk_digest));
    let fiduciary_ok = trusted_fiduciary_pks.iter().any(|p| ct_eq_32(p, &summary.fiduciary_pk_digest));
    if !steward_ok || !fiduciary_ok { return Err(EsgError::UntrustedSigner); }
    Ok(summary)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        issue_dual_facet_esg_lot, issue_sdg3_open_medicine_lot, retire_esg_lot,
        DualFacetIssuanceRequest, EsgRetirementRequest, Sdg3OpenMedicineLotRequest,
        ASSA_5000_ALIGNMENT, ISSA_5000_ALIGNMENT, REPORTING_PERIOD_FY2026_27,
        SDG_03_OPEN_MEDICINE_SCREENING, SDG_07_CLEAN_ENERGY, SDG_13_CLIMATE_ACTION, SDG_15_LIFE_ON_LAND,
    };
    use qualia_thermodynamics::EnergySourceClass;
    use qualia_vault::q_hash;

    fn key_and_digest(seed: [u8; 32]) -> (ExpandedSigningKey<MlDsa65>, [u8; 32]) {
        let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed.into());
        let pk = encode_mldsa65_vk(&sk.verifying_key().clone());
        (sk, *blake3::hash(&pk).as_bytes())
    }

    fn sign_unchecked_for_test(
        lot: &DualFacetVitalIssuance, non_netting: NonNettingAttestation,
        steward_sk: &ExpandedSigningKey<MlDsa65>, fiduciary_sk: &ExpandedSigningKey<MlDsa65>,
    ) -> AuditorAssurancePackage {
        let (buyer, pouw, epoch) = ([0x71u8; 32], [0x72u8; 32], 1_798_761_600u64);
        let digest = compute_package_signing_digest(ASSURANCE_BUNDLE_VERSION, lot, &buyer, &pouw, epoch, &non_netting);
        let (mut steward_signature, mut fiduciary_signature) = ([0u8; ML_DSA_65_SIG_LEN], [0u8; ML_DSA_65_SIG_LEN]);
        steward_signature.copy_from_slice(steward_sk.sign_deterministic(&digest, CTX_ESG_ASSURANCE).unwrap().encode().as_slice());
        fiduciary_signature.copy_from_slice(fiduciary_sk.sign_deterministic(&digest, CTX_ESG_ASSURANCE).unwrap().encode().as_slice());
        AuditorAssurancePackage {
            version: ASSURANCE_BUNDLE_VERSION, lot: *lot, buyer_entity_commitment: buyer,
            pouw_checkpoint_hash: pouw, retired_at_epoch: epoch, non_netting,
            steward_public_key: encode_mldsa65_vk(&steward_sk.verifying_key().clone()), steward_signature,
            fiduciary_public_key: encode_mldsa65_vk(&fiduciary_sk.verifying_key().clone()), fiduciary_signature,
        }
    }

    #[test]
    fn valid_fy2026_27_retired_bundle_and_sdg3_open_medicine_lot() {
        let ((stew_sk, stew_pin), (fid_sk, fid_pin)) = (key_and_digest([0xA1u8; 32]), key_and_digest([0xB2u8; 32]));
        let mut lot = issue_dual_facet_esg_lot(&DualFacetIssuanceRequest {
            worker_mutual_credit_id: [0x11u8; 32],
            credit_domain_iri_id: q_hash("https://ns.webcivics.net/vital-work#RegionalResilienceDuty"),
            spendable_micro_units: LeU128::from_u64(5_624_000), cohort_geohash_coarse: 0x0620_2612,
            cohort_contributor_count: 28, hmc_assurance_bundle_root: [0x22u8; 32],
            sdg_and_aasb_taxonomy_mask: (SDG_07_CLEAN_ENERGY | SDG_13_CLIMATE_ACTION | SDG_15_LIFE_ON_LAND | ASSA_5000_ALIGNMENT | ISSA_5000_ALIGNMENT) as u64,
            reporting_period_code: REPORTING_PERIOD_FY2026_27, energy_source_class: EnergySourceClass::CurtailedOrOffGridSolar,
            humanitarian_or_research_override: false, forward_committed: false,
        }).unwrap();
        let cert = retire_esg_lot(&mut lot, &EsgRetirementRequest {
            buyer_entity_commitment: [0x33u8; 32], reporting_period_code: REPORTING_PERIOD_FY2026_27,
            pouw_checkpoint_hash: [0x44u8; 32], retired_at_epoch: 1_798_761_600,
            non_netting: NonNettingAttestation::canonical_clean_hands(),
        }).unwrap();
        assert_eq!(build_and_sign_assurance_package(&lot, &cert, &stew_sk, &stew_sk), Err(EsgError::DuplicateSigner));

        let pkg = build_and_sign_assurance_package(&lot, &cert, &stew_sk, &fid_sk).unwrap();
        let mut buf = [0u8; ASSURANCE_BUNDLE_MAX_BYTES];
        let len = encode_assurance_bundle_bytes(&pkg, &mut buf).unwrap();
        let summary = verify_assurance_bundle_pinned(&buf[..len], &[stew_pin], &[fid_pin]).unwrap();
        assert_eq!((summary.steward_pk_digest, summary.fiduciary_pk_digest), (stew_pin, fid_pin));
        assert_eq!((summary.reporting_period_code, summary.cohort_contributor_count, summary.forbids_internal_netting), (REPORTING_PERIOD_FY2026_27, 28, 1));
        assert_eq!(verify_assurance_bundle_pinned(&buf[..len], &[fid_pin], &[fid_pin]), Err(EsgError::UntrustedSigner));

        let (mut sdg3_lot, _) = issue_sdg3_open_medicine_lot(&Sdg3OpenMedicineLotRequest {
            worker_mutual_credit_id: [0x55u8; 32],
            open_commons_license_qhash: q_hash("https://ns.webcivics.net/license#HealthCommonsOpenMedicine"),
            screening_tickets: 500_000, energy_source_class: EnergySourceClass::TimeMatchedGridRenewable,
            exergy_recovered_bps: 6_500, vital_work_hours: 12, cohort_geohash_coarse: 0x0620_0001,
            cohort_contributor_count: 30, hmc_assurance_bundle_root: [0x66u8; 32], extra_taxonomy_mask: SDG_07_CLEAN_ENERGY,
            reporting_period_code: REPORTING_PERIOD_FY2026_27, humanitarian_or_research_override: false, forward_committed: true,
        }).unwrap();
        let sdg3_cert = retire_esg_lot(&mut sdg3_lot, &EsgRetirementRequest {
            buyer_entity_commitment: [0x77u8; 32], reporting_period_code: REPORTING_PERIOD_FY2026_27,
            pouw_checkpoint_hash: [0x88u8; 32], retired_at_epoch: 1_798_761_700,
            non_netting: NonNettingAttestation::canonical_clean_hands(),
        }).unwrap();
        let sdg3_pkg = build_and_sign_assurance_package(&sdg3_lot, &sdg3_cert, &stew_sk, &fid_sk).unwrap();
        let sdg3_len = encode_assurance_bundle_bytes(&sdg3_pkg, &mut buf).unwrap();
        let sdg3_sum = verify_assurance_bundle_bytes(&buf[..sdg3_len]).unwrap();
        assert_ne!(sdg3_sum.sdg_and_aasb_taxonomy_mask & (SDG_03_OPEN_MEDICINE_SCREENING as u64), 0);
    }

    #[test]
    fn rejects_k24_duplicate_key_internal_netting_and_tampered_bytes() {
        let ((stew_sk, _), (fid_sk, _)) = (key_and_digest([0xC1u8; 32]), key_and_digest([0xD2u8; 32]));
        let base_lot = DualFacetVitalIssuance {
            worker_mutual_credit_id: [0x11u8; 32], credit_domain_iri_id: 42, spendable_micro_units: LeU128::from_u64(1_000_000),
            esg_contribution_lot_id: [0x22u8; 32], cohort_geohash_coarse: 0x0620_2612, cohort_contributor_count: 25,
            hmc_assurance_bundle_root: [0x33u8; 32], sdg_and_aasb_taxonomy_mask: (SDG_03_OPEN_MEDICINE_SCREENING | ASSA_5000_ALIGNMENT) as u64,
            retirement_state: RETIREMENT_PERMANENTLY_RETIRED, reserved_pad: [0u8; 3], reporting_period_code: REPORTING_PERIOD_FY2026_27,
        };
        let mut buf = [0u8; ASSURANCE_BUNDLE_MAX_BYTES];

        let mut k24_lot = base_lot;
        k24_lot.cohort_contributor_count = 24;
        let k24_pkg = sign_unchecked_for_test(&k24_lot, NonNettingAttestation::canonical_clean_hands(), &stew_sk, &fid_sk);
        let k24_len = write_package_cbor(&k24_pkg, &mut buf).unwrap();
        assert_eq!(verify_assurance_bundle_bytes(&buf[..k24_len]), Err(EsgError::CohortTooSmall { count: 24, min: 25 }));

        let mut bad_net = NonNettingAttestation::canonical_clean_hands();
        bad_net.forbids_internal_netting = 0;
        let net_pkg = sign_unchecked_for_test(&base_lot, bad_net, &stew_sk, &fid_sk);
        let net_len = write_package_cbor(&net_pkg, &mut buf).unwrap();
        assert_eq!(verify_assurance_bundle_bytes(&buf[..net_len]), Err(EsgError::InternalNettingForbidden));

        let ok_pkg = sign_unchecked_for_test(&base_lot, NonNettingAttestation::canonical_clean_hands(), &stew_sk, &fid_sk);
        let ok_len = write_package_cbor(&ok_pkg, &mut buf).unwrap();
        assert!(verify_assurance_bundle_bytes(&buf[..ok_len]).is_ok());

        let mut tampered = [0u8; ASSURANCE_BUNDLE_MAX_BYTES];
        tampered[..ok_len].copy_from_slice(&buf[..ok_len]);
        tampered[12] ^= 0x01;
        assert_eq!(verify_assurance_bundle_bytes(&tampered[..ok_len]), Err(EsgError::InvalidMlDsaKeyOrSignature));
        tampered[12] ^= 0x01;
        tampered[ok_len - 1] ^= 0x01;
        assert_eq!(verify_assurance_bundle_bytes(&tampered[..ok_len]), Err(EsgError::InvalidMlDsaKeyOrSignature));
        assert_eq!(verify_assurance_bundle_bytes(&buf[..ok_len + 1]), Err(EsgError::TrailingBytes));

        let mut dup_buf = [0u8; 128];
        let mut w = CanonicalCborWriter::new(&mut dup_buf);
        w.write_cbor_ld_tag().unwrap();
        w.write_map_len(ASSURANCE_MAP_KEY_COUNT).unwrap();
        w.write_tstr("buy").unwrap();
        w.write_bstr(&[0x71u8; 32]).unwrap();
        w.write_tstr("buy").unwrap();
        w.write_bstr(&[0x71u8; 32]).unwrap();
        let dup_len = w.len();
        assert_eq!(verify_assurance_bundle_bytes(&dup_buf[..dup_len]), Err(EsgError::UnsortedOrDuplicateCborKey));
    }
}
