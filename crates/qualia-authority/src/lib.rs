// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` well-founded `PersonaFicta` UBO sieve, `BODS v0.4` CBOR-LD parser, and
//! pinned `ML-DSA-65` authority/guardianship tree evaluator.

#![no_std]
#![forbid(unsafe_code)]

mod attestation;
pub mod bods;
mod ubo;

pub use attestation::{
    authority_attestation_message, derive_officer_identity, sign_authority_attestation,
    AUTHORITY_ATTESTATION_CTX,
};
use attestation::verify_attestations_against_officers;
pub use bods::{
    compute_bods_witness_commitment, encode_bods_v04_cborld, parse_bods_v04_cborld,
    ParsedBodsUboGraph, BODS_SCHEMA_VERSION_STR, BODS_WITNESS_CTX,
};
use qualia_vault::{ct_eq_32, LeU128, ScopedVelocityEnvelope, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};
pub use ubo::{verify_well_founded_ubo_graph, UboEdge, UboEntity};

/// Hard zero-heap ceiling for iterative UBO graph traversal and officer deduplication.
pub const MAX_AUTHORITY_GRAPH_NODES: usize = 64;
/// Hard zero-heap ceiling for directed ownership/control edges.
pub const MAX_AUTHORITY_GRAPH_EDGES: usize = 256;
/// Mandatory 72-hour timelock (in seconds) for sole-guardian reserve recovery.
pub const SOLE_GUARDIAN_TIMELOCK_SECS: u64 = 72 * 3_600;
/// Statutory baseline UBO disclosure threshold (25.00% = 2,500 basis points).
pub const DEFAULT_UBO_THRESHOLD_BPS: u32 = 2_500;

/// Four-way actor classification keeping living human beings distinct from legal fictions and software agents.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum EntityKind {
    NaturalPerson = 0x01,
    PersonaFictaCommercial = 0x02,
    PersonaFictaFiduciary = 0x03,
    AutomatedAgent = 0x04,
}

/// Supported organisational and human-agency governance topologies (`N = 1` and `N >= 2`).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum GovernanceTopology {
    SinglePrincipalTopology = 0x01,
    CorporationsActS127 = 0x02,
    SupportedDecisionCrpd12 = 0x03,
    RelationalGuardianship = 0x04,
}

/// Accountable natural-person roles recognised by the authority and guardianship compiler.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum AuthorityRole {
    Principal = 0x01,
    Director = 0x02,
    CompanySecretary = 0x03,
    CooperativeSteward = 0x04,
    TrusteeOrAppointor = 0x05,
    TrustedSupporter = 0x06,
    CoGuardian = 0x07,
    ClinicalCivicSuccessionFiduciary = 0x08,
}

/// Specific statutory or guardianship satisfaction branch proved by `evaluate_authority_tree`.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SatisfactionPath {
    SinglePrincipal = 0x01,
    CorporationsActS127DualDirector = 0x02,
    CorporationsActS127DirectorAndSecretary = 0x03,
    Crpd12PrincipalOnly = 0x04,
    Crpd12SupportedDecision = 0x05,
    RelationalPrincipalAllowance = 0x06,
    PluralCoGuardians = 0x07,
    SoleGuardianTimelock = 0x08,
    ClinicalCivicSuccession = 0x09,
}

/// Fail-closed rejection codes for UBO grounding, `BODS v0.4` parsing, and authority evaluation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AuthorityError {
    InvalidGraphIndex, GraphTooLarge, ZeroOwnershipBps, InvalidOwnershipBps, OwnershipSumExceeded,
    DuplicateUboEdge, UboCycleDetected, MissingNaturalPersonLeaf, NaturalPersonCannotHaveUboParent,
    UboSubjectMismatch, ProposalIdMismatch, SubjectEntityMismatch, UnknownAttestationSigner,
    ConflictingOfficerKey, InvalidAttestationSignature, InvalidAttestationTimestamp,
    NonHumanOfficerRejected, CoercionCheckFailed, PrincipalProtectiveVeto, BeneficiaryUboConflict,
    InvalidTimestamp, InvalidEntityKindForTopology, InvalidTopologyForAction,
    MissingPrincipalAttestation, CompanySecretaryPresentForSinglePrincipal,
    CorporationsActS127NotMet, MissingTrustedSupporterAttestation, InsufficientCoGuardians,
    TimelockNotElapsed, InsufficientSuccessionFiduciaries, InvalidDomainMask, ZeroVelocityLimit,
    InvalidEnvelopeExpiry, InvalidEntityId, DuplicateEntityId, InvalidBodsPayload,
    UnsupportedBodsVersion, SigningFailed,
}


/// Natural-person officer bound to a pinned FIPS 204 `ML-DSA-65` verifying key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorityOfficer {
    pub person_id: [u8; 32],
    pub pinned_mldsa65_vk: [u8; ML_DSA_65_PK_LEN],
    pub role: AuthorityRole,
    pub entity_kind: EntityKind,
    pub active: bool,
}

/// Cryptographically signed officer attestation over `(proposal_id, subject_entity_id, attested_epoch_secs)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthorityAttestation {
    pub proposal_id: [u8; 32],
    pub subject_entity_id: [u8; 32],
    pub signer_person_id: [u8; 32],
    pub attested_epoch_secs: u64,
    pub ml_dsa_65_sig: [u8; ML_DSA_65_SIG_LEN],
}

/// Proposed action submitted to `evaluate_authority_tree` for fail-closed authorisation.
#[derive(Copy, Clone, Debug)]
pub struct AuthorityProposal<'a> {
    pub proposal_id: [u8; 32],
    pub subject_entity_id: [u8; 32],
    pub subject_kind: EntityKind,
    pub topology: GovernanceTopology,
    pub ubo_entities: &'a [UboEntity],
    pub ubo_root_idx: usize,
    pub ubo_edges: &'a [UboEdge],
    pub amount_units: LeU128,
    pub threshold_units: LeU128,
    pub created_epoch_secs: u64,
    pub current_epoch_secs: u64,
    pub principal_protective_veto: bool,
    pub coercion_clear: bool,
    pub reserve_recovery: bool,
    pub succession_requested: bool,
    pub beneficiary_ubo_ids: &'a [[u8; 32]],
}

/// Canonical proof output emitted when an authority or guardianship tree is satisfied.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AuthorityVerdict {
    pub topology: GovernanceTopology,
    pub path: SatisfactionPath,
    pub distinct_signers_count: u8,
    pub ubo_witness_root: [u8; 32],
    pub proof_root: [u8; 32],
}


fn is_attested(attestations: &[AuthorityAttestation], person_id: &[u8; 32]) -> bool {
    attestations.iter().any(|a| ct_eq_32(&a.signer_person_id, person_id))
}


fn collect_unique_role(
    officers: &[AuthorityOfficer],
    attestations: &[AuthorityAttestation],
    role: AuthorityRole,
    only_attested: bool,
) -> Result<([[u8; 32]; MAX_AUTHORITY_GRAPH_NODES], usize), AuthorityError> {
    let (mut ids, mut len) = ([[0u8; 32]; MAX_AUTHORITY_GRAPH_NODES], 0usize);
    for o in officers {
        if !o.active || o.role != role { continue; }
        if o.entity_kind != EntityKind::NaturalPerson { return Err(AuthorityError::NonHumanOfficerRejected); }
        if only_attested && !is_attested(attestations, &o.person_id) { continue; }
        if !ids[..len].iter().any(|id| ct_eq_32(id, &o.person_id)) {
            if len >= MAX_AUTHORITY_GRAPH_NODES { return Err(AuthorityError::GraphTooLarge); }
            ids[len] = o.person_id;
            len += 1;
        }
    }
    Ok((ids, len))
}

fn build_verdict(p: &AuthorityProposal<'_>, path: SatisfactionPath, ubo_witness_root: [u8; 32], selected: &[[u8; 32]]) -> AuthorityVerdict {
    let mut buf = [[0u8; 32]; MAX_AUTHORITY_GRAPH_NODES];
    let n = selected.len().min(MAX_AUTHORITY_GRAPH_NODES);
    buf[..n].copy_from_slice(&selected[..n]);
    for i in 1..n {
        let mut j = i;
        while j > 0 && buf[j] < buf[j - 1] { buf.swap(j, j - 1); j -= 1; }
    }
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"qualia-authority/tree-proof/v2\0");
    hasher.update(&p.proposal_id);
    hasher.update(&p.subject_entity_id);
    hasher.update(&[p.subject_kind as u8, p.topology as u8, path as u8]);
    hasher.update(&ubo_witness_root);
    hasher.update(&(n as u32).to_le_bytes());
    for signer in &buf[..n] { hasher.update(signer); }
    AuthorityVerdict { topology: p.topology, path, distinct_signers_count: n as u8, ubo_witness_root, proof_root: *hasher.finalize().as_bytes() }
}

/// Evaluates organisational (`PersonaFicta`) and relational guardianship (`Wellfair`) authority trees.
pub fn evaluate_authority_tree(
    proposal: &AuthorityProposal<'_>,
    officers: &[AuthorityOfficer],
    attestations: &[AuthorityAttestation],
) -> Result<AuthorityVerdict, AuthorityError> {
    if !proposal.coercion_clear { return Err(AuthorityError::CoercionCheckFailed); }
    if proposal.principal_protective_veto { return Err(AuthorityError::PrincipalProtectiveVeto); }
    if proposal.current_epoch_secs < proposal.created_epoch_secs { return Err(AuthorityError::InvalidTimestamp); }
    let ubo_witness_root = if proposal.subject_kind != EntityKind::NaturalPerson {
        let root_hash = verify_well_founded_ubo_graph(proposal.ubo_entities, proposal.ubo_root_idx, proposal.ubo_edges)?;
        let root_ent = &proposal.ubo_entities[proposal.ubo_root_idx];
        if !ct_eq_32(&root_ent.entity_id, &proposal.subject_entity_id) || root_ent.kind != proposal.subject_kind {
            return Err(AuthorityError::UboSubjectMismatch);
        }
        root_hash
    } else if !proposal.ubo_edges.is_empty() {
        return Err(AuthorityError::NaturalPersonCannotHaveUboParent);
    } else {
        [0u8; 32]
    };
    for o in officers.iter().filter(|o| o.active) {
        if o.entity_kind != EntityKind::NaturalPerson { return Err(AuthorityError::NonHumanOfficerRejected); }
        if is_attested(attestations, &o.person_id) && proposal.beneficiary_ubo_ids.iter().any(|u| ct_eq_32(u, &o.person_id)) {
            return Err(AuthorityError::BeneficiaryUboConflict);
        }
    }
    verify_attestations_against_officers(proposal, officers, attestations)?;
    if proposal.succession_requested {
        if proposal.topology == GovernanceTopology::CorporationsActS127 { return Err(AuthorityError::InvalidTopologyForAction); }
        let (fids, n) = collect_unique_role(officers, attestations, AuthorityRole::ClinicalCivicSuccessionFiduciary, true)?;
        if n < 2 { return Err(AuthorityError::InsufficientSuccessionFiduciaries); }
        return Ok(build_verdict(proposal, SatisfactionPath::ClinicalCivicSuccession, ubo_witness_root, &fids[..n]));
    }
    match proposal.topology {
        GovernanceTopology::SinglePrincipalTopology => {
            let (secs, total_sec) = collect_unique_role(officers, attestations, AuthorityRole::CompanySecretary, false)?;
            let (p, n) = collect_unique_role(officers, attestations, AuthorityRole::Principal, true)?;
            if n >= 1 {
                let has_distinct_sec = secs[..total_sec].iter().any(|s| !ct_eq_32(s, &p[0]));
                if has_distinct_sec {
                    let (att_s, att_sn) = collect_unique_role(officers, attestations, AuthorityRole::CompanySecretary, true)?;
                    if let Some(sec) = att_s[..att_sn].iter().find(|s| !ct_eq_32(s, &p[0])) {
                        return Ok(build_verdict(proposal, SatisfactionPath::CorporationsActS127DirectorAndSecretary, ubo_witness_root, &[p[0], *sec]));
                    }
                    return Err(AuthorityError::CompanySecretaryPresentForSinglePrincipal);
                }
                return Ok(build_verdict(proposal, SatisfactionPath::SinglePrincipal, ubo_witness_root, &p[..1]));
            }
            if matches!(proposal.subject_kind, EntityKind::PersonaFictaCommercial | EntityKind::PersonaFictaFiduciary) {
                if total_sec > 0 { return Err(AuthorityError::CompanySecretaryPresentForSinglePrincipal); }
                let (_, total_d) = collect_unique_role(officers, attestations, AuthorityRole::Director, false)?;
                let (att_d, att_dn) = collect_unique_role(officers, attestations, AuthorityRole::Director, true)?;
                if total_d == 1 && att_dn == 1 {
                    return Ok(build_verdict(proposal, SatisfactionPath::SinglePrincipal, ubo_witness_root, &att_d[..1]));
                }
            }
            Err(AuthorityError::MissingPrincipalAttestation)
        }
        GovernanceTopology::CorporationsActS127 => {
            if !matches!(proposal.subject_kind, EntityKind::PersonaFictaCommercial | EntityKind::PersonaFictaFiduciary) {
                return Err(AuthorityError::InvalidEntityKindForTopology);
            }
            let (dirs, dn) = collect_unique_role(officers, attestations, AuthorityRole::Director, true)?;
            if dn >= 2 { return Ok(build_verdict(proposal, SatisfactionPath::CorporationsActS127DualDirector, ubo_witness_root, &dirs[..2])); }
            if dn == 1 {
                let (secs, sn) = collect_unique_role(officers, attestations, AuthorityRole::CompanySecretary, true)?;
                if let Some(sec) = secs[..sn].iter().find(|s| !ct_eq_32(s, &dirs[0])) {
                    return Ok(build_verdict(proposal, SatisfactionPath::CorporationsActS127DirectorAndSecretary, ubo_witness_root, &[dirs[0], *sec]));
                }
            }
            Err(AuthorityError::CorporationsActS127NotMet)
        }
        GovernanceTopology::SupportedDecisionCrpd12 => {
            let (p, pn) = collect_unique_role(officers, attestations, AuthorityRole::Principal, true)?;
            if pn == 0 { return Err(AuthorityError::MissingPrincipalAttestation); }
            if !proposal.amount_units.gt(proposal.threshold_units) && !proposal.reserve_recovery {
                return Ok(build_verdict(proposal, SatisfactionPath::Crpd12PrincipalOnly, ubo_witness_root, &p[..1]));
            }
            let (sups, sn) = collect_unique_role(officers, attestations, AuthorityRole::TrustedSupporter, true)?;
            if let Some(sup) = sups[..sn].iter().find(|s| !ct_eq_32(s, &p[0])) {
                return Ok(build_verdict(proposal, SatisfactionPath::Crpd12SupportedDecision, ubo_witness_root, &[p[0], *sup]));
            }
            Err(AuthorityError::MissingTrustedSupporterAttestation)
        }
        GovernanceTopology::RelationalGuardianship => {
            if proposal.threshold_units.gt(LeU128::ZERO) && !proposal.amount_units.gt(proposal.threshold_units) && !proposal.reserve_recovery {
                let (p, pn) = collect_unique_role(officers, attestations, AuthorityRole::Principal, true)?;
                if pn >= 1 { return Ok(build_verdict(proposal, SatisfactionPath::RelationalPrincipalAllowance, ubo_witness_root, &p[..1])); }
            }
            let (_, total_g) = collect_unique_role(officers, attestations, AuthorityRole::CoGuardian, false)?;
            let (att_g, att_gn) = collect_unique_role(officers, attestations, AuthorityRole::CoGuardian, true)?;
            if att_gn >= 2 { return Ok(build_verdict(proposal, SatisfactionPath::PluralCoGuardians, ubo_witness_root, &att_g[..att_gn])); }
            if total_g == 1 && att_gn == 1 {
                if proposal.current_epoch_secs - proposal.created_epoch_secs < SOLE_GUARDIAN_TIMELOCK_SECS { return Err(AuthorityError::TimelockNotElapsed); }
                return Ok(build_verdict(proposal, SatisfactionPath::SoleGuardianTimelock, ubo_witness_root, &att_g[..1]));
            }
            Err(AuthorityError::InsufficientCoGuardians)
        }
    }
}

/// Mints a validated blinded `ScopedVelocityEnvelope` from a satisfied `AuthorityVerdict`.
#[allow(clippy::too_many_arguments)]
pub fn mint_scoped_velocity_envelope(
    verdict: &AuthorityVerdict, subject_entity_id: &[u8; 32], subject_kind: EntityKind,
    branch_kdf_salt: &[u8; 32], allowed_domain_mask: u64, max_units_per_24h: LeU128,
    now_epoch: u64, expiry_epoch: u64,
) -> Result<ScopedVelocityEnvelope, AuthorityError> {
    if ct_eq_32(subject_entity_id, &[0u8; 32]) { return Err(AuthorityError::InvalidEntityId); }
    if allowed_domain_mask == 0 { return Err(AuthorityError::InvalidDomainMask); }
    if !max_units_per_24h.gt(LeU128::ZERO) { return Err(AuthorityError::ZeroVelocityLimit); }
    if expiry_epoch <= now_epoch { return Err(AuthorityError::InvalidEnvelopeExpiry); }
    let (mut env_h, mut cls_h) = (blake3::Hasher::new(), blake3::Hasher::new());
    env_h.update(b"qualia-authority/velocity-envelope/v1\0");
    env_h.update(&verdict.proof_root);
    env_h.update(branch_kdf_salt);
    cls_h.update(b"qualia-authority/entity-class-commitment/v1\0");
    cls_h.update(subject_entity_id);
    cls_h.update(&[subject_kind as u8]);
    cls_h.update(branch_kdf_salt);
    Ok(ScopedVelocityEnvelope {
        envelope_id: *env_h.finalize().as_bytes(), entity_class_commitment: *cls_h.finalize().as_bytes(),
        allowed_domain_mask, max_units_per_24h, expiry_epoch, authority_tree_proof_root: verdict.proof_root,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ml_dsa::{ExpandedSigningKey, MlDsa65};
    use qualia_vault::{VaultBranch, VaultMasterSeed, DOMAIN_MASK_CARRIAGE};

    fn id(tag: u8) -> [u8; 32] { [tag; 32] }
    fn key(seed: u8) -> ExpandedSigningKey<MlDsa65> {
        VaultMasterSeed::from_bytes([seed; 32]).derive_mldsa65_keypair(VaultBranch::CommercialContracts, u64::from(seed), b"auth").0
    }
    fn base_proposal<'a>(prop: u8, subj: u8, kind: EntityKind, topology: GovernanceTopology, ents: &'a [UboEntity], edges: &'a [UboEdge]) -> AuthorityProposal<'a> {
        AuthorityProposal {
            proposal_id: id(prop), subject_entity_id: id(subj), subject_kind: kind, topology,
            ubo_entities: ents, ubo_root_idx: 0, ubo_edges: edges,
            amount_units: LeU128::from_u64(100), threshold_units: LeU128::from_u64(500),
            created_epoch_secs: 1_000, current_epoch_secs: 1_500, principal_protective_veto: false,
            coercion_clear: true, reserve_recovery: false, succession_requested: false, beneficiary_ubo_ids: &[],
        }
    }

    #[test]
    fn ubo_graph_and_bods_v04_roundtrip_and_rejections() {
        let nodes = [
            UboEntity { entity_id: id(1), kind: EntityKind::PersonaFictaCommercial },
            UboEntity { entity_id: id(2), kind: EntityKind::PersonaFictaCommercial },
            UboEntity { entity_id: id(3), kind: EntityKind::PersonaFictaFiduciary },
            UboEntity { entity_id: id(4), kind: EntityKind::NaturalPerson },
        ];
        let diamond = [
            UboEdge { child_idx: 0, parent_idx: 1, ownership_bps: 5_000 },
            UboEdge { child_idx: 0, parent_idx: 2, ownership_bps: 5_000 },
            UboEdge { child_idx: 1, parent_idx: 3, ownership_bps: 10_000 },
            UboEdge { child_idx: 2, parent_idx: 3, ownership_bps: 10_000 },
        ];
        let mut buf = [0u8; 512];
        let (len, commit) = encode_bods_v04_cborld(&nodes, 0, &diamond, 1_234, &mut buf).unwrap();
        let parsed = parse_bods_v04_cborld(&buf[..len]).unwrap();
        assert_eq!(parsed.bods_witness_commitment, commit);
        assert_eq!((parsed.entity_count, parsed.edge_count, parsed.root_idx), (4, 4, 0));

        let over_sum = [UboEdge { child_idx: 0, parent_idx: 1, ownership_bps: 6_000 }, UboEdge { child_idx: 0, parent_idx: 2, ownership_bps: 5_000 }];
        assert_eq!(verify_well_founded_ubo_graph(&nodes, 0, &over_sum), Err(AuthorityError::OwnershipSumExceeded));
        let dup_edge = [UboEdge { child_idx: 0, parent_idx: 3, ownership_bps: 5_000 }, UboEdge { child_idx: 0, parent_idx: 3, ownership_bps: 5_000 }];
        assert_eq!(verify_well_founded_ubo_graph(&nodes, 0, &dup_edge), Err(AuthorityError::DuplicateUboEdge));
        let np_parent = [UboEdge { child_idx: 3, parent_idx: 1, ownership_bps: 5_000 }];
        assert_eq!(verify_well_founded_ubo_graph(&nodes, 0, &np_parent), Err(AuthorityError::NaturalPersonCannotHaveUboParent));
    }

    #[test]
    fn pinned_mldsa_attestation_s127_secretary_guard_and_envelope_validation() {
        let nodes = [UboEntity { entity_id: id(0xAA), kind: EntityKind::PersonaFictaCommercial }, UboEntity { entity_id: id(0x09), kind: EntityKind::NaturalPerson }];
        let edges = [UboEdge { child_idx: 0, parent_idx: 1, ownership_bps: 10_000 }];
        let (sk1, sk2, sk_eve) = (key(0x41), key(0x42), key(0x99));
        let o_dir = derive_officer_identity(id(0x41), AuthorityRole::Director, &sk1);
        let o_sec = derive_officer_identity(id(0x42), AuthorityRole::CompanySecretary, &sk2);
        let a_dir = sign_authority_attestation(id(3), id(0xAA), id(0x41), 1_200, &sk1).unwrap();
        let a_sec = sign_authority_attestation(id(3), id(0xAA), id(0x42), 1_200, &sk2).unwrap();
        let a_forged = sign_authority_attestation(id(3), id(0xAA), id(0x41), 1_200, &sk_eve).unwrap();
        let a_future = sign_authority_attestation(id(3), id(0xAA), id(0x41), 1_600, &sk1).unwrap();

        let sp_corp = base_proposal(3, 0xAA, EntityKind::PersonaFictaCommercial, GovernanceTopology::SinglePrincipalTopology, &nodes, &edges);
        assert_eq!(evaluate_authority_tree(&sp_corp, &[o_dir.clone(), o_sec.clone()], &[a_dir.clone()]), Err(AuthorityError::CompanySecretaryPresentForSinglePrincipal));
        assert_eq!(evaluate_authority_tree(&sp_corp, &[o_dir.clone()], &[a_forged]), Err(AuthorityError::InvalidAttestationSignature));
        assert_eq!(evaluate_authority_tree(&sp_corp, &[o_dir.clone()], &[a_future]), Err(AuthorityError::InvalidAttestationTimestamp));
        assert_eq!(evaluate_authority_tree(&sp_corp, &[o_dir.clone()], &[a_dir.clone()]).unwrap().path, SatisfactionPath::SinglePrincipal);

        let corp = base_proposal(3, 0xAA, EntityKind::PersonaFictaCommercial, GovernanceTopology::CorporationsActS127, &nodes, &edges);
        let v = evaluate_authority_tree(&corp, &[o_dir, o_sec], &[a_dir, a_sec]).unwrap();
        assert_eq!(v.path, SatisfactionPath::CorporationsActS127DirectorAndSecretary);
        assert_eq!(mint_scoped_velocity_envelope(&v, &id(0xAA), EntityKind::PersonaFictaCommercial, &id(7), 0, LeU128::from_u64(100), 1_500, 9_999), Err(AuthorityError::InvalidDomainMask));
        assert_eq!(mint_scoped_velocity_envelope(&v, &id(0xAA), EntityKind::PersonaFictaCommercial, &id(7), DOMAIN_MASK_CARRIAGE, LeU128::ZERO, 1_500, 9_999), Err(AuthorityError::ZeroVelocityLimit));
        assert_eq!(mint_scoped_velocity_envelope(&v, &id(0xAA), EntityKind::PersonaFictaCommercial, &id(7), DOMAIN_MASK_CARRIAGE, LeU128::from_u64(100), 1_500, 1_500), Err(AuthorityError::InvalidEnvelopeExpiry));
        assert!(mint_scoped_velocity_envelope(&v, &id(0xAA), EntityKind::PersonaFictaCommercial, &id(7), DOMAIN_MASK_CARRIAGE, LeU128::from_u64(100), 1_500, 9_999).is_ok());
    }

    #[test]
    fn single_principal_with_distinct_secretary_and_bods_encode_uniqueness() {
        let nodes = [UboEntity { entity_id: id(0xAA), kind: EntityKind::PersonaFictaCommercial }, UboEntity { entity_id: id(0x09), kind: EntityKind::NaturalPerson }];
        let edges = [UboEdge { child_idx: 0, parent_idx: 1, ownership_bps: 10_000 }];
        let (sk_p, sk_s) = (key(0x51), key(0x52));
        let o_p = derive_officer_identity(id(0x51), AuthorityRole::Principal, &sk_p);
        let o_p_sec = derive_officer_identity(id(0x51), AuthorityRole::CompanySecretary, &sk_p);
        let o_s = derive_officer_identity(id(0x52), AuthorityRole::CompanySecretary, &sk_s);
        let a_p = sign_authority_attestation(id(4), id(0xAA), id(0x51), 1_200, &sk_p).unwrap();
        let a_s = sign_authority_attestation(id(4), id(0xAA), id(0x52), 1_200, &sk_s).unwrap();
        let prop = base_proposal(4, 0xAA, EntityKind::PersonaFictaCommercial, GovernanceTopology::SinglePrincipalTopology, &nodes, &edges);

        // Sole Principal allowed when no distinct CompanySecretary exists (including same dual-hatted person).
        assert_eq!(evaluate_authority_tree(&prop, &[o_p.clone()], &[a_p.clone()]).unwrap().path, SatisfactionPath::SinglePrincipal);
        assert_eq!(evaluate_authority_tree(&prop, &[o_p.clone(), o_p_sec], &[a_p.clone()]).unwrap().path, SatisfactionPath::SinglePrincipal);
        // Distinct CompanySecretary registered without co-signature MUST fail closed; co-signed succeeds.
        assert_eq!(evaluate_authority_tree(&prop, &[o_p.clone(), o_s.clone()], &[a_p.clone()]), Err(AuthorityError::CompanySecretaryPresentForSinglePrincipal));
        let cosigned = evaluate_authority_tree(&prop, &[o_p, o_s], &[a_p, a_s]).unwrap();
        assert_eq!((cosigned.path, cosigned.distinct_signers_count), (SatisfactionPath::CorporationsActS127DirectorAndSecretary, 2));

        // BODS encode rejects duplicate and zero entity_id.
        let mut buf = [0u8; 256];
        let dup_nodes = [UboEntity { entity_id: id(0x01), kind: EntityKind::PersonaFictaCommercial }, UboEntity { entity_id: id(0x01), kind: EntityKind::NaturalPerson }];
        assert_eq!(encode_bods_v04_cborld(&dup_nodes, 0, &edges, 100, &mut buf), Err(AuthorityError::DuplicateEntityId));
        let zero_nodes = [UboEntity { entity_id: [0u8; 32], kind: EntityKind::PersonaFictaCommercial }, UboEntity { entity_id: id(0x02), kind: EntityKind::NaturalPerson }];
        assert_eq!(encode_bods_v04_cborld(&zero_nodes, 0, &edges, 100, &mut buf), Err(AuthorityError::InvalidEntityId));
    }
}
