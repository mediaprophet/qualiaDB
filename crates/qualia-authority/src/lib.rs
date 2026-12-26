// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` well-founded `PersonaFicta` UBO sieve and authority/guardianship tree evaluator.

#![no_std]
#![forbid(unsafe_code)]

use qualia_vault::{ct_eq_32, LeU128, ScopedVelocityEnvelope, BASIS_POINTS_ONE_HUNDRED_PCT};

/// Hard zero-heap ceiling for iterative UBO graph traversal and officer deduplication.
pub const MAX_AUTHORITY_GRAPH_NODES: usize = 64;
/// Mandatory 72-hour timelock (in seconds) for sole-guardian reserve recovery.
pub const SOLE_GUARDIAN_TIMELOCK_SECS: u64 = 72 * 3_600;
/// Statutory baseline UBO disclosure threshold (25.00% = 2,500 basis points).
pub const DEFAULT_UBO_THRESHOLD_BPS: u32 = 2_500;

/// Four-way actor classification keeping living human beings distinct from legal fictions and software agents.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum EntityKind { NaturalPerson = 0x01, PersonaFictaCommercial = 0x02, PersonaFictaFiduciary = 0x03, AutomatedAgent = 0x04 }

/// Supported organisational and human-agency governance topologies (`N = 1` and `N >= 2`).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum GovernanceTopology { SinglePrincipalTopology = 0x01, CorporationsActS127 = 0x02, SupportedDecisionCrpd12 = 0x03, RelationalGuardianship = 0x04 }

/// Accountable natural-person roles recognised by the authority and guardianship compiler.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum AuthorityRole {
    Principal = 0x01, Director = 0x02, CompanySecretary = 0x03, CooperativeSteward = 0x04,
    TrusteeOrAppointor = 0x05, TrustedSupporter = 0x06, CoGuardian = 0x07, ClinicalCivicSuccessionFiduciary = 0x08,
}

/// Specific statutory or guardianship satisfaction branch proved by `evaluate_authority_tree`.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum SatisfactionPath {
    SinglePrincipal = 0x01, CorporationsActS127DualDirector = 0x02, CorporationsActS127DirectorAndSecretary = 0x03,
    Crpd12PrincipalOnly = 0x04, Crpd12SupportedDecision = 0x05, RelationalPrincipalAllowance = 0x06,
    PluralCoGuardians = 0x07, SoleGuardianTimelock = 0x08, ClinicalCivicSuccession = 0x09,
}

/// Fail-closed rejection codes for UBO graph grounding and authority tree evaluation.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AuthorityError {
    InvalidGraphIndex, GraphTooLarge, ZeroOwnershipBps, InvalidOwnershipBps, UboCycleDetected,
    MissingNaturalPersonLeaf, NaturalPersonCannotHaveUboParent, UboGraphNotWellFounded, ProposalIdMismatch,
    InvalidAttestationSignature, NonHumanOfficerRejected, CoercionCheckFailed, PrincipalProtectiveVeto,
    BeneficiaryUboConflict, InvalidTimestamp, InvalidEntityKindForTopology, InvalidTopologyForAction,
    MissingPrincipalAttestation, CorporationsActS127NotMet, MissingTrustedSupporterAttestation,
    InsufficientCoGuardians, TimelockNotElapsed, InsufficientSuccessionFiduciaries,
}

/// Node in a `PersonaFicta` or `AutomatedAgent` UBO ownership/control graph.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct UboEntity { pub entity_id: [u8; 32], pub kind: EntityKind }

/// Directed ownership or control edge from `child_idx` upward to parent/controller `parent_idx`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct UboEdge { pub child_idx: usize, pub parent_idx: usize, pub ownership_bps: u32 }

/// Natural-person officer, supporter, guardian, or succession fiduciary bound to an entity/vault.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AuthorityOfficer { pub person_id: [u8; 32], pub role: AuthorityRole, pub entity_kind: EntityKind, pub active: bool }

/// Cryptographically bound attestation referencing a specific `proposal_id`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AuthorityAttestation { pub proposal_id: [u8; 32], pub signer_person_id: [u8; 32], pub attested_epoch_secs: u64, pub signature_verified: bool }

/// Proposed action submitted to `evaluate_authority_tree` for fail-closed authorisation.
#[derive(Copy, Clone, Debug)]
pub struct AuthorityProposal<'a> {
    pub proposal_id: [u8; 32], pub subject_entity_id: [u8; 32], pub subject_kind: EntityKind,
    pub topology: GovernanceTopology, pub ubo_well_founded: bool, pub amount_units: LeU128,
    pub threshold_units: LeU128, pub created_epoch_secs: u64, pub current_epoch_secs: u64,
    pub principal_protective_veto: bool, pub coercion_clear: bool, pub reserve_recovery: bool,
    pub succession_requested: bool, pub beneficiary_ubo_ids: &'a [[u8; 32]],
}

/// Canonical proof output emitted when an authority or guardianship tree is satisfied.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AuthorityVerdict { pub topology: GovernanceTopology, pub path: SatisfactionPath, pub distinct_signers_count: u8, pub proof_root: [u8; 32] }

/// Iterative cycle-safe and diamond-safe UBO grounding verifier terminating strictly at `NaturalPerson` leaves.
pub fn verify_well_founded_ubo_graph(entities: &[UboEntity], root_idx: usize, edges: &[UboEdge]) -> Result<(), AuthorityError> {
    if entities.is_empty() || root_idx >= entities.len() { return Err(AuthorityError::InvalidGraphIndex); }
    if entities.len() > MAX_AUTHORITY_GRAPH_NODES { return Err(AuthorityError::GraphTooLarge); }
    for edge in edges {
        if edge.child_idx >= entities.len() || edge.parent_idx >= entities.len() { return Err(AuthorityError::InvalidGraphIndex); }
        if edge.ownership_bps == 0 { return Err(AuthorityError::ZeroOwnershipBps); }
        if edge.ownership_bps > BASIS_POINTS_ONE_HUNDRED_PCT { return Err(AuthorityError::InvalidOwnershipBps); }
    }
    let (mut visited, mut on_path) = ([false; MAX_AUTHORITY_GRAPH_NODES], [false; MAX_AUTHORITY_GRAPH_NODES]);
    let (mut stack, mut sp) = ([(0usize, 0usize); MAX_AUTHORITY_GRAPH_NODES], 1usize);
    on_path[root_idx] = true;
    stack[0] = (root_idx, 0);
    while sp > 0 {
        let (idx, cursor) = stack[sp - 1];
        if cursor == 0 && entities[idx].kind == EntityKind::NaturalPerson {
            if edges.iter().any(|e| e.child_idx == idx) { return Err(AuthorityError::NaturalPersonCannotHaveUboParent); }
            on_path[idx] = false;
            visited[idx] = true;
            sp -= 1;
            continue;
        }
        let mut next_pos = cursor;
        while next_pos < edges.len() && edges[next_pos].child_idx != idx { next_pos += 1; }
        if next_pos < edges.len() {
            let parent_idx = edges[next_pos].parent_idx;
            stack[sp - 1].1 = next_pos + 1;
            if on_path[parent_idx] { return Err(AuthorityError::UboCycleDetected); }
            if !visited[parent_idx] {
                if sp >= MAX_AUTHORITY_GRAPH_NODES { return Err(AuthorityError::GraphTooLarge); }
                on_path[parent_idx] = true;
                stack[sp] = (parent_idx, 0);
                sp += 1;
            }
        } else {
            if !edges.iter().any(|e| e.child_idx == idx) { return Err(AuthorityError::MissingNaturalPersonLeaf); }
            on_path[idx] = false;
            visited[idx] = true;
            sp -= 1;
        }
    }
    Ok(())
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

fn build_verdict(p: &AuthorityProposal<'_>, path: SatisfactionPath, selected: &[[u8; 32]]) -> AuthorityVerdict {
    let mut buf = [[0u8; 32]; MAX_AUTHORITY_GRAPH_NODES];
    let n = selected.len().min(MAX_AUTHORITY_GRAPH_NODES);
    buf[..n].copy_from_slice(&selected[..n]);
    for i in 1..n {
        let mut j = i;
        while j > 0 && buf[j] < buf[j - 1] { buf.swap(j, j - 1); j -= 1; }
    }
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"qualia-authority/tree-proof/v1\0");
    hasher.update(&p.proposal_id);
    hasher.update(&p.subject_entity_id);
    hasher.update(&[p.subject_kind as u8, p.topology as u8, path as u8]);
    hasher.update(&(n as u32).to_le_bytes());
    for signer in &buf[..n] { hasher.update(signer); }
    AuthorityVerdict { topology: p.topology, path, distinct_signers_count: n as u8, proof_root: *hasher.finalize().as_bytes() }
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
    if proposal.subject_kind != EntityKind::NaturalPerson && !proposal.ubo_well_founded { return Err(AuthorityError::UboGraphNotWellFounded); }
    for att in attestations {
        if !ct_eq_32(&att.proposal_id, &proposal.proposal_id) { return Err(AuthorityError::ProposalIdMismatch); }
        if !att.signature_verified { return Err(AuthorityError::InvalidAttestationSignature); }
    }
    for o in officers.iter().filter(|o| o.active) {
        if o.entity_kind != EntityKind::NaturalPerson { return Err(AuthorityError::NonHumanOfficerRejected); }
        if is_attested(attestations, &o.person_id) && proposal.beneficiary_ubo_ids.iter().any(|u| ct_eq_32(u, &o.person_id)) {
            return Err(AuthorityError::BeneficiaryUboConflict);
        }
    }
    if proposal.succession_requested {
        if proposal.topology == GovernanceTopology::CorporationsActS127 { return Err(AuthorityError::InvalidTopologyForAction); }
        let (fids, n) = collect_unique_role(officers, attestations, AuthorityRole::ClinicalCivicSuccessionFiduciary, true)?;
        if n < 2 { return Err(AuthorityError::InsufficientSuccessionFiduciaries); }
        return Ok(build_verdict(proposal, SatisfactionPath::ClinicalCivicSuccession, &fids[..n]));
    }
    match proposal.topology {
        GovernanceTopology::SinglePrincipalTopology => {
            let (p, n) = collect_unique_role(officers, attestations, AuthorityRole::Principal, true)?;
            if n >= 1 { return Ok(build_verdict(proposal, SatisfactionPath::SinglePrincipal, &p[..1])); }
            if matches!(proposal.subject_kind, EntityKind::PersonaFictaCommercial | EntityKind::PersonaFictaFiduciary) {
                let (_, total_d) = collect_unique_role(officers, attestations, AuthorityRole::Director, false)?;
                let (att_d, att_dn) = collect_unique_role(officers, attestations, AuthorityRole::Director, true)?;
                if total_d == 1 && att_dn == 1 { return Ok(build_verdict(proposal, SatisfactionPath::SinglePrincipal, &att_d[..1])); }
            }
            Err(AuthorityError::MissingPrincipalAttestation)
        }
        GovernanceTopology::CorporationsActS127 => {
            if !matches!(proposal.subject_kind, EntityKind::PersonaFictaCommercial | EntityKind::PersonaFictaFiduciary) {
                return Err(AuthorityError::InvalidEntityKindForTopology);
            }
            let (dirs, dn) = collect_unique_role(officers, attestations, AuthorityRole::Director, true)?;
            if dn >= 2 { return Ok(build_verdict(proposal, SatisfactionPath::CorporationsActS127DualDirector, &dirs[..2])); }
            if dn == 1 {
                let (secs, sn) = collect_unique_role(officers, attestations, AuthorityRole::CompanySecretary, true)?;
                if let Some(sec) = secs[..sn].iter().find(|s| !ct_eq_32(s, &dirs[0])) {
                    return Ok(build_verdict(proposal, SatisfactionPath::CorporationsActS127DirectorAndSecretary, &[dirs[0], *sec]));
                }
            }
            Err(AuthorityError::CorporationsActS127NotMet)
        }
        GovernanceTopology::SupportedDecisionCrpd12 => {
            let (p, pn) = collect_unique_role(officers, attestations, AuthorityRole::Principal, true)?;
            if pn == 0 { return Err(AuthorityError::MissingPrincipalAttestation); }
            if !proposal.amount_units.gt(proposal.threshold_units) && !proposal.reserve_recovery {
                return Ok(build_verdict(proposal, SatisfactionPath::Crpd12PrincipalOnly, &p[..1]));
            }
            let (sups, sn) = collect_unique_role(officers, attestations, AuthorityRole::TrustedSupporter, true)?;
            if let Some(sup) = sups[..sn].iter().find(|s| !ct_eq_32(s, &p[0])) {
                return Ok(build_verdict(proposal, SatisfactionPath::Crpd12SupportedDecision, &[p[0], *sup]));
            }
            Err(AuthorityError::MissingTrustedSupporterAttestation)
        }
        GovernanceTopology::RelationalGuardianship => {
            if proposal.threshold_units.gt(LeU128::ZERO) && !proposal.amount_units.gt(proposal.threshold_units) && !proposal.reserve_recovery {
                let (p, pn) = collect_unique_role(officers, attestations, AuthorityRole::Principal, true)?;
                if pn >= 1 { return Ok(build_verdict(proposal, SatisfactionPath::RelationalPrincipalAllowance, &p[..1])); }
            }
            let (_, total_g) = collect_unique_role(officers, attestations, AuthorityRole::CoGuardian, false)?;
            let (att_g, att_gn) = collect_unique_role(officers, attestations, AuthorityRole::CoGuardian, true)?;
            if att_gn >= 2 { return Ok(build_verdict(proposal, SatisfactionPath::PluralCoGuardians, &att_g[..att_gn])); }
            if total_g == 1 && att_gn == 1 {
                if proposal.current_epoch_secs - proposal.created_epoch_secs < SOLE_GUARDIAN_TIMELOCK_SECS { return Err(AuthorityError::TimelockNotElapsed); }
                return Ok(build_verdict(proposal, SatisfactionPath::SoleGuardianTimelock, &att_g[..1]));
            }
            Err(AuthorityError::InsufficientCoGuardians)
        }
    }
}

/// Mints a blinded `ScopedVelocityEnvelope` from a satisfied `AuthorityVerdict` without leaking internal trees.
pub fn mint_scoped_velocity_envelope(
    verdict: &AuthorityVerdict, subject_entity_id: &[u8; 32], subject_kind: EntityKind,
    branch_kdf_salt: &[u8; 32], allowed_domain_mask: u64, max_units_per_24h: LeU128, expiry_epoch: u64,
) -> ScopedVelocityEnvelope {
    let (mut env_h, mut cls_h) = (blake3::Hasher::new(), blake3::Hasher::new());
    env_h.update(b"qualia-authority/velocity-envelope/v1\0");
    env_h.update(&verdict.proof_root);
    env_h.update(branch_kdf_salt);
    cls_h.update(b"qualia-authority/entity-class-commitment/v1\0");
    cls_h.update(subject_entity_id);
    cls_h.update(&[subject_kind as u8]);
    cls_h.update(branch_kdf_salt);
    ScopedVelocityEnvelope {
        envelope_id: *env_h.finalize().as_bytes(), entity_class_commitment: *cls_h.finalize().as_bytes(),
        allowed_domain_mask, max_units_per_24h, expiry_epoch, authority_tree_proof_root: verdict.proof_root,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_vault::DOMAIN_MASK_CARRIAGE;

    fn id(tag: u8) -> [u8; 32] { [tag; 32] }
    fn officer(tag: u8, role: AuthorityRole) -> AuthorityOfficer {
        AuthorityOfficer { person_id: id(tag), role, entity_kind: EntityKind::NaturalPerson, active: true }
    }
    fn att(prop: u8, signer: u8) -> AuthorityAttestation {
        AuthorityAttestation { proposal_id: id(prop), signer_person_id: id(signer), attested_epoch_secs: 100, signature_verified: true }
    }
    fn base_proposal<'a>(prop: u8, kind: EntityKind, topology: GovernanceTopology) -> AuthorityProposal<'a> {
        AuthorityProposal {
            proposal_id: id(prop), subject_entity_id: id(0xAA), subject_kind: kind, topology,
            ubo_well_founded: true, amount_units: LeU128::from_u64(100), threshold_units: LeU128::from_u64(500),
            created_epoch_secs: 1_000, current_epoch_secs: 1_000, principal_protective_veto: false,
            coercion_clear: true, reserve_recovery: false, succession_requested: false, beneficiary_ubo_ids: &[],
        }
    }

    #[test]
    fn ubo_graph_diamond_accepted_and_cycle_or_zero_bps_rejected() {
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
        assert_eq!(verify_well_founded_ubo_graph(&nodes, 0, &diamond), Ok(()));

        let zero_bps = [UboEdge { child_idx: 0, parent_idx: 3, ownership_bps: 0 }];
        assert_eq!(verify_well_founded_ubo_graph(&nodes, 0, &zero_bps), Err(AuthorityError::ZeroOwnershipBps));

        let cycle = [
            UboEdge { child_idx: 0, parent_idx: 1, ownership_bps: 5_000 },
            UboEdge { child_idx: 1, parent_idx: 0, ownership_bps: 5_000 },
        ];
        assert_eq!(verify_well_founded_ubo_graph(&nodes, 0, &cycle), Err(AuthorityError::UboCycleDetected));
        assert_eq!(verify_well_founded_ubo_graph(&nodes, 0, &[]), Err(AuthorityError::MissingNaturalPersonLeaf));
    }

    #[test]
    fn duplicate_person_id_coguardian_and_succession_fiduciary_rejected() {
        let mut prop = base_proposal(1, EntityKind::NaturalPerson, GovernanceTopology::RelationalGuardianship);
        prop.reserve_recovery = true;
        let dup_guardians = [officer(0x11, AuthorityRole::CoGuardian), officer(0x11, AuthorityRole::CoGuardian)];
        assert_eq!(evaluate_authority_tree(&prop, &dup_guardians, &[att(1, 0x11)]), Err(AuthorityError::TimelockNotElapsed));

        let distinct_guardians = [officer(0x11, AuthorityRole::CoGuardian), officer(0x12, AuthorityRole::CoGuardian)];
        assert_eq!(evaluate_authority_tree(&prop, &distinct_guardians, &[att(1, 0x11), att(1, 0x11)]), Err(AuthorityError::InsufficientCoGuardians));
        let ok = evaluate_authority_tree(&prop, &distinct_guardians, &[att(1, 0x11), att(1, 0x12)]).unwrap();
        assert_eq!(ok.path, SatisfactionPath::PluralCoGuardians);

        prop.succession_requested = true;
        let dup_fids = [officer(0x21, AuthorityRole::ClinicalCivicSuccessionFiduciary), officer(0x21, AuthorityRole::ClinicalCivicSuccessionFiduciary)];
        assert_eq!(evaluate_authority_tree(&prop, &dup_fids, &[att(1, 0x21), att(1, 0x21)]), Err(AuthorityError::InsufficientSuccessionFiduciaries));
        let ok_fids = [officer(0x21, AuthorityRole::ClinicalCivicSuccessionFiduciary), officer(0x22, AuthorityRole::ClinicalCivicSuccessionFiduciary)];
        assert_eq!(evaluate_authority_tree(&prop, &ok_fids, &[att(1, 0x21), att(1, 0x22)]).unwrap().path, SatisfactionPath::ClinicalCivicSuccession);
    }

    #[test]
    fn mismatched_proposal_id_and_sole_guardian_timelock_enforced() {
        let mut prop = base_proposal(9, EntityKind::NaturalPerson, GovernanceTopology::RelationalGuardianship);
        let sole = [officer(0x31, AuthorityRole::CoGuardian)];
        assert_eq!(evaluate_authority_tree(&prop, &sole, &[att(8, 0x31)]), Err(AuthorityError::ProposalIdMismatch));
        prop.current_epoch_secs = 1_000 + SOLE_GUARDIAN_TIMELOCK_SECS - 1;
        assert_eq!(evaluate_authority_tree(&prop, &sole, &[att(9, 0x31)]), Err(AuthorityError::TimelockNotElapsed));
        prop.current_epoch_secs = 1_000 + SOLE_GUARDIAN_TIMELOCK_SECS;
        assert_eq!(evaluate_authority_tree(&prop, &sole, &[att(9, 0x31)]).unwrap().path, SatisfactionPath::SoleGuardianTimelock);
    }

    #[test]
    fn single_principal_and_corporations_act_s127_crpd12_veto_coercion_conflict() {
        let sp = base_proposal(2, EntityKind::NaturalPerson, GovernanceTopology::SinglePrincipalTopology);
        assert_eq!(evaluate_authority_tree(&sp, &[officer(0x10, AuthorityRole::Principal)], &[att(2, 0x10)]).unwrap().path, SatisfactionPath::SinglePrincipal);

        let mut corp = base_proposal(3, EntityKind::PersonaFictaCommercial, GovernanceTopology::CorporationsActS127);
        let same_person = [officer(0x41, AuthorityRole::Director), officer(0x41, AuthorityRole::CompanySecretary)];
        assert_eq!(evaluate_authority_tree(&corp, &same_person, &[att(3, 0x41)]), Err(AuthorityError::CorporationsActS127NotMet));

        let two_dirs = [officer(0x41, AuthorityRole::Director), officer(0x43, AuthorityRole::Director)];
        assert_eq!(evaluate_authority_tree(&corp, &two_dirs, &[att(3, 0x41), att(3, 0x43)]).unwrap().path, SatisfactionPath::CorporationsActS127DualDirector);

        let dir_sec = [officer(0x41, AuthorityRole::Director), officer(0x42, AuthorityRole::CompanySecretary)];
        assert_eq!(evaluate_authority_tree(&corp, &dir_sec, &[att(3, 0x41), att(3, 0x42)]).unwrap().path, SatisfactionPath::CorporationsActS127DirectorAndSecretary);

        let conflicts = [id(0x42)];
        corp.beneficiary_ubo_ids = &conflicts;
        assert_eq!(evaluate_authority_tree(&corp, &dir_sec, &[att(3, 0x41), att(3, 0x42)]), Err(AuthorityError::BeneficiaryUboConflict));

        let mut crpd = base_proposal(4, EntityKind::NaturalPerson, GovernanceTopology::SupportedDecisionCrpd12);
        let crpd_officers = [officer(0x51, AuthorityRole::Principal), officer(0x52, AuthorityRole::TrustedSupporter)];
        assert_eq!(evaluate_authority_tree(&crpd, &crpd_officers, &[att(4, 0x51)]).unwrap().path, SatisfactionPath::Crpd12PrincipalOnly);

        crpd.amount_units = LeU128::from_u64(600);
        assert_eq!(evaluate_authority_tree(&crpd, &crpd_officers, &[att(4, 0x51)]), Err(AuthorityError::MissingTrustedSupporterAttestation));
        let v = evaluate_authority_tree(&crpd, &crpd_officers, &[att(4, 0x51), att(4, 0x52)]).unwrap();
        assert_eq!(v.path, SatisfactionPath::Crpd12SupportedDecision);

        let env = mint_scoped_velocity_envelope(&v, &id(0xAA), EntityKind::NaturalPerson, &id(0x77), DOMAIN_MASK_CARRIAGE, LeU128::from_u64(2_500), 9_999);
        assert_eq!(env.authority_tree_proof_root, v.proof_root);

        crpd.principal_protective_veto = true;
        assert_eq!(evaluate_authority_tree(&crpd, &crpd_officers, &[att(4, 0x51), att(4, 0x52)]), Err(AuthorityError::PrincipalProtectiveVeto));
        crpd.principal_protective_veto = false;
        crpd.coercion_clear = false;
        assert_eq!(evaluate_authority_tree(&crpd, &crpd_officers, &[att(4, 0x51), att(4, 0x52)]), Err(AuthorityError::CoercionCheckFailed));
    }
}
