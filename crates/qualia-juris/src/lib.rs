// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` international jurisprudence, UNSCR humanitarian carve-out verification,
//! acyclic UBO Merkle exclusion, ISO-3166 nexus enforcement, and biosecurity IBC gates.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod biosecurity;
pub mod merkle_exclusion;

pub use biosecurity::{
    compute_bio_motif_binding_digest, ibc_clearance_message, verify_bio_zero_phi_and_motifs,
    verify_biosecurity_ibc_clearance, zero_phi_forbidden_qhashes, BiosecurityClearanceInput,
    IbcClearanceAttestation, CTX_IBC_BIOSECURITY_CLEARANCE, MIN_IBC_CLEARANCES,
    ZERO_PHI_FORBIDDEN_IRIS,
};
pub use merkle_exclusion::{
    build_exclusion_proof, build_inclusion_proof, compute_sorted_merkle_root, MerkleExclusionProof,
    MerkleInclusionProof, MAX_MERKLE_DEPTH,
};
pub use qualia_vault::{ct_eq_32, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};

pub const MAX_UBO_GRAPH_NODES: usize = 64;

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum JurisOutcome {
    Permitted = 0x00,
    PermittedUnderHumanitarianCarveOut = 0x01,
    BlockedSanctionsOrProliferation = 0x10,
    BlockedMissingStatutoryPermit = 0x11,
    BlockedCustodialResidency = 0x12,
    BlockedBiosecurityOrToxin = 0x13,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum JurisError {
    InvalidMerkleProof,
    UnsortedOrDuplicateLeaves,
    EmptyExclusionSet,
    MissingToxinExclusionRoot,
    MissingMotifBinding,
    InsufficientIbcClearances,
    UntrustedIbcBody,
    DuplicateIbcClearance,
    ExpiredIbcClearance,
    InvalidMlDsaKeyOrSignature,
    ZeroPhiViolation,
    UboGraphCycleDetected,
    UboGraphTooDeep,
    MissingNaturalPersonLeaf,
    NaturalPersonWithParents,
    InvalidGraphIndex,
    InvalidJurisdictionCode,
    MissingFiduciaryEndorsement,
    UboRootSubjectMismatch,
}

/// Four-way actor classification firewall (NaturalPerson never reduced to PersonaFicta or AutomatedAgent).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum EntityClass {
    NaturalPerson = 0x01,
    PersonaFictaCommercial = 0x02,
    PersonaFictaFiduciary = 0x03,
    AutomatedAgent = 0x04,
}

/// Pinned proof digest matched in constant time against a caller-supplied allowlist.
#[derive(Copy, Clone, Debug)]
pub struct VerifiedCredentialDigest<'a> {
    pub proof_digest: [u8; 32],
    pub pinned_allowlist: &'a [[u8; 32]],
}

impl VerifiedCredentialDigest<'_> {
    pub fn is_valid(&self) -> bool {
        if self.proof_digest == [0u8; 32] || self.pinned_allowlist.is_empty() {
            return false;
        }
        let mut matched = false;
        for pinned in self.pinned_allowlist {
            if *pinned != [0u8; 32] {
                matched |= ct_eq_32(&self.proof_digest, pinned);
            }
        }
        matched
    }
}

fn verify_cred(cred: Option<&VerifiedCredentialDigest<'_>>) -> bool {
    cred.is_some_and(VerifiedCredentialDigest::is_valid)
}

#[derive(Copy, Clone, Debug)]
pub struct UboNode<'a> {
    pub entity_digest: [u8; 32],
    pub entity_class: EntityClass,
    pub parent_indices: &'a [usize],
    pub exclusion_proof: Option<&'a MerkleExclusionProof>,
}

fn verify_ubo_graph_inner(
    nodes: &[UboNode<'_>],
    root_index: usize,
    subject_digest: Option<&[u8; 32]>,
    sanctions_root: Option<&[u8; 32]>,
) -> Result<(), JurisError> {
    if nodes.is_empty() || root_index >= nodes.len() {
        return Err(JurisError::InvalidGraphIndex);
    }
    if nodes.len() > MAX_UBO_GRAPH_NODES {
        return Err(JurisError::UboGraphTooDeep);
    }
    if let Some(expected_subj) = subject_digest {
        if !ct_eq_32(&nodes[root_index].entity_digest, expected_subj) {
            return Err(JurisError::UboRootSubjectMismatch);
        }
    }
    let (mut visited, mut on_path) = ([false; MAX_UBO_GRAPH_NODES], [false; MAX_UBO_GRAPH_NODES]);
    let (mut stack, mut sp) = ([(0usize, 0usize); MAX_UBO_GRAPH_NODES], 1usize);
    on_path[root_index] = true;
    stack[0] = (root_index, 0);

    while sp > 0 {
        let (idx, child_pos) = stack[sp - 1];
        let node = &nodes[idx];
        if child_pos == 0 {
            if node.entity_digest == [0u8; 32] {
                return Err(JurisError::InvalidMerkleProof);
            }
            if node.entity_class == EntityClass::NaturalPerson && !node.parent_indices.is_empty() {
                return Err(JurisError::NaturalPersonWithParents);
            }
            if let Some(root) = sanctions_root {
                let proof = node.exclusion_proof.ok_or(JurisError::InvalidMerkleProof)?;
                proof.verify(&node.entity_digest, root)?;
            }
            if node.entity_class != EntityClass::NaturalPerson && node.parent_indices.is_empty() {
                return Err(JurisError::MissingNaturalPersonLeaf);
            }
        }
        if child_pos < node.parent_indices.len() {
            let next_idx = node.parent_indices[child_pos];
            stack[sp - 1].1 = child_pos + 1;
            if next_idx >= nodes.len() {
                return Err(JurisError::InvalidGraphIndex);
            }
            if on_path[next_idx] {
                return Err(JurisError::UboGraphCycleDetected);
            }
            if !visited[next_idx] {
                if sp >= MAX_UBO_GRAPH_NODES {
                    return Err(JurisError::UboGraphTooDeep);
                }
                on_path[next_idx] = true;
                stack[sp] = (next_idx, 0);
                sp += 1;
            }
        } else {
            on_path[idx] = false;
            visited[idx] = true;
            sp -= 1;
        }
    }
    Ok(())
}

/// Iterative cycle-safe UBO Merkle-exclusion traversal enforcing acyclic resolution to sink
/// `NaturalPerson` leaves (rejecting any `NaturalPerson` carrying parent nodes).
pub fn verify_persona_ficta_ubo_exclusions(
    nodes: &[UboNode<'_>],
    root_index: usize,
    sanctions_root: &[u8; 32],
) -> Result<(), JurisError> {
    verify_ubo_graph_inner(nodes, root_index, None, Some(sanctions_root))
}

#[derive(Copy, Clone, Debug)]
pub struct JurisdictionalGateInput<'a> {
    pub entity_class: EntityClass,
    pub subject_digest: [u8; 32],
    pub origin_iso3166: u16,
    pub destination_iso3166: u16,
    pub is_humanitarian_basic_needs: bool,
    pub humanitarian_credential: Option<VerifiedCredentialDigest<'a>>,
    pub is_protected_humanitarian_subject: bool,
    pub humanitarian_fiduciary_endorsement: Option<VerifiedCredentialDigest<'a>>,
    pub has_state_tax_id: bool,
    pub unsc_sanctions_root: Option<[u8; 32]>,
    pub subject_unsc_exclusion_proof: Option<&'a MerkleExclusionProof>,
    pub autonomous_sanctions_active: bool,
    pub autonomous_sanctions_nexus_iso3166: Option<u16>,
    pub autonomous_sanctions_root: Option<[u8; 32]>,
    pub subject_autonomous_exclusion_proof: Option<&'a MerkleExclusionProof>,
    pub domestic_statutory_permit: Option<VerifiedCredentialDigest<'a>>,
    pub custodial_residency_locked: bool,
    pub custodial_residency_proof: Option<VerifiedCredentialDigest<'a>>,
    pub dual_use_controlled: bool,
    pub dual_use_permit: Option<VerifiedCredentialDigest<'a>>,
    pub ubo_graph: Option<&'a [UboNode<'a>]>,
    pub ubo_root_index: usize,
    pub biosecurity: Option<&'a BiosecurityClearanceInput<'a>>,
}

fn check_ubo_or_map(
    nodes: &[UboNode<'_>],
    root_idx: usize,
    subject_digest: Option<&[u8; 32]>,
    root: Option<&[u8; 32]>,
) -> Result<bool, JurisError> {
    match verify_ubo_graph_inner(nodes, root_idx, subject_digest, root) {
        Ok(()) => Ok(true),
        Err(JurisError::InvalidMerkleProof | JurisError::EmptyExclusionSet) => Ok(false),
        Err(e) => Err(e),
    }
}

fn is_valid_iso3166(code: u16) -> bool {
    (1..=999).contains(&code)
}

/// Evaluates biosecurity, custodial residency, `ProtectedHumanitarianSubject` fiduciary fail-safe,
/// mandatory `PersonaFicta` UBO Merkle exclusions, ISO-3166 nexus rules, and pinned credential proofs.
pub fn evaluate_jurisdictional_gate(
    input: &JurisdictionalGateInput<'_>,
) -> Result<JurisOutcome, JurisError> {
    if let Some(bio) = input.biosecurity {
        if verify_biosecurity_ibc_clearance(bio).is_err() {
            return Ok(JurisOutcome::BlockedBiosecurityOrToxin);
        }
    }
    if input.origin_iso3166 > 999 || input.destination_iso3166 > 999 {
        return Err(JurisError::InvalidJurisdictionCode);
    }
    if let Some(nexus) = input.autonomous_sanctions_nexus_iso3166 {
        if !is_valid_iso3166(nexus) {
            return Err(JurisError::InvalidJurisdictionCode);
        }
    }

    if input.custodial_residency_locked && !verify_cred(input.custodial_residency_proof.as_ref()) {
        return Ok(JurisOutcome::BlockedCustodialResidency);
    }

    if input.is_protected_humanitarian_subject
        && !verify_cred(input.humanitarian_fiduciary_endorsement.as_ref())
    {
        return Err(JurisError::MissingFiduciaryEndorsement);
    }
    let is_persona_ficta = matches!(
        input.entity_class,
        EntityClass::PersonaFictaCommercial | EntityClass::PersonaFictaFiduciary
    );
    let protected_humanitarian = input.entity_class == EntityClass::NaturalPerson
        && input.is_protected_humanitarian_subject
        && verify_cred(input.humanitarian_fiduciary_endorsement.as_ref());
    let verified_humanitarian_carveout = input.is_humanitarian_basic_needs
        && matches!(
            input.entity_class,
            EntityClass::NaturalPerson | EntityClass::PersonaFictaFiduciary
        )
        && verify_cred(input.humanitarian_credential.as_ref());

    // Fail-closed: PersonaFictaCommercial and PersonaFictaFiduciary always require an acyclic UBO graph.
    if is_persona_ficta && input.ubo_graph.is_none() {
        return Ok(JurisOutcome::BlockedSanctionsOrProliferation);
    }
    if input.unsc_sanctions_root.is_none() {
        if let Some(nodes) = input.ubo_graph {
            if !check_ubo_or_map(nodes, input.ubo_root_index, Some(&input.subject_digest), None)? {
                return Ok(JurisOutcome::BlockedSanctionsOrProliferation);
            }
        }
    }

    // Non-protected actors require valid ISO-3166 origin/destination codes; commercial entities require tax ID.
    let missing_nexus =
        !is_valid_iso3166(input.origin_iso3166) || !is_valid_iso3166(input.destination_iso3166);
    if !protected_humanitarian {
        if missing_nexus {
            return Ok(JurisOutcome::BlockedMissingStatutoryPermit);
        }
        if input.entity_class == EntityClass::PersonaFictaCommercial && !input.has_state_tax_id {
            return Ok(JurisOutcome::BlockedMissingStatutoryPermit);
        }
    }

    let mut used_carve_out = false;
    if let Some(unsc_root) = input.unsc_sanctions_root {
        let subj_ok = input
            .subject_unsc_exclusion_proof
            .is_some_and(|p| p.verify(&input.subject_digest, &unsc_root).is_ok());
        let ubo_ok = match input.ubo_graph {
            Some(nodes) => check_ubo_or_map(nodes, input.ubo_root_index, Some(&input.subject_digest), Some(&unsc_root))?,
            None => !is_persona_ficta,
        };
        if !subj_ok || !ubo_ok {
            if verified_humanitarian_carveout {
                used_carve_out = true;
            } else {
                return Ok(JurisOutcome::BlockedSanctionsOrProliferation);
            }
        }
    }

    let auto_nexus_applies = input.autonomous_sanctions_active
        && match input.autonomous_sanctions_nexus_iso3166 {
            Some(nexus) => nexus == input.origin_iso3166 || nexus == input.destination_iso3166,
            None => true,
        };
    if auto_nexus_applies {
        let auto_ok = if let Some(auto_root) = input.autonomous_sanctions_root {
            let subj = input
                .subject_autonomous_exclusion_proof
                .is_some_and(|p| p.verify(&input.subject_digest, &auto_root).is_ok());
            let ubo = match input.ubo_graph {
                Some(nodes) => check_ubo_or_map(nodes, input.ubo_root_index, Some(&input.subject_digest), Some(&auto_root))?,
                None => !is_persona_ficta,
            };
            subj && ubo
        } else {
            false
        };
        if !auto_ok && !verify_cred(input.domestic_statutory_permit.as_ref()) {
            return Ok(JurisOutcome::BlockedMissingStatutoryPermit);
        }
    }

    if input.dual_use_controlled
        && !protected_humanitarian
        && !verify_cred(input.dual_use_permit.as_ref())
    {
        return Ok(JurisOutcome::BlockedMissingStatutoryPermit);
    }

    if used_carve_out || (protected_humanitarian && verify_cred(input.humanitarian_fiduciary_endorsement.as_ref())) {
        Ok(JurisOutcome::PermittedUnderHumanitarianCarveOut)
    } else {
        Ok(JurisOutcome::Permitted)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod r5_security_tests {
    use super::*;

    fn gate(class: EntityClass, subject_digest: [u8; 32]) -> JurisdictionalGateInput<'static> {
        JurisdictionalGateInput {
            entity_class: class, subject_digest, origin_iso3166: 36, destination_iso3166: 36,
            is_humanitarian_basic_needs: false, humanitarian_credential: None,
            is_protected_humanitarian_subject: false, humanitarian_fiduciary_endorsement: None,
            has_state_tax_id: true, unsc_sanctions_root: None, subject_unsc_exclusion_proof: None,
            autonomous_sanctions_active: false, autonomous_sanctions_nexus_iso3166: None,
            autonomous_sanctions_root: None, subject_autonomous_exclusion_proof: None,
            domestic_statutory_permit: None, custodial_residency_locked: false,
            custodial_residency_proof: None, dual_use_controlled: false, dual_use_permit: None,
            ubo_graph: None, ubo_root_index: 0, biosecurity: None,
        }
    }

    #[test]
    fn protected_humanitarian_requires_verified_fiduciary_endorsement() {
        let mut g = gate(EntityClass::NaturalPerson, [0x22u8; 32]);
        g.is_protected_humanitarian_subject = true;
        g.origin_iso3166 = 0;
        g.destination_iso3166 = 0;
        g.dual_use_controlled = true;
        assert_eq!(evaluate_jurisdictional_gate(&g), Err(JurisError::MissingFiduciaryEndorsement));
        let pin = [[0xF1u8; 32]];
        g.humanitarian_fiduciary_endorsement = Some(VerifiedCredentialDigest { proof_digest: [0xF2u8; 32], pinned_allowlist: &pin });
        assert_eq!(evaluate_jurisdictional_gate(&g), Err(JurisError::MissingFiduciaryEndorsement));
        g.humanitarian_fiduciary_endorsement = Some(VerifiedCredentialDigest { proof_digest: [0xF1u8; 32], pinned_allowlist: &pin });
        assert_eq!(evaluate_jurisdictional_gate(&g), Ok(JurisOutcome::PermittedUnderHumanitarianCarveOut));
    }

    #[test]
    fn ubo_root_subject_mismatch_rejected() {
        let sanctioned = [[0x10u8; 32], [0x30u8; 32]];
        let root = compute_sorted_merkle_root(&sanctioned).unwrap();
        let p_fid = build_exclusion_proof(&sanctioned, &[0x21u8; 32]).unwrap();
        let p_nat = build_exclusion_proof(&sanctioned, &[0x22u8; 32]).unwrap();
        let ubo = [
            UboNode { entity_digest: [0x21u8; 32], entity_class: EntityClass::PersonaFictaFiduciary, parent_indices: &[1], exclusion_proof: Some(&p_fid) },
            UboNode { entity_digest: [0x22u8; 32], entity_class: EntityClass::NaturalPerson, parent_indices: &[], exclusion_proof: Some(&p_nat) },
        ];
        let mut g = gate(EntityClass::PersonaFictaFiduciary, [0x10u8; 32]);
        g.ubo_graph = Some(&ubo);
        assert_eq!(evaluate_jurisdictional_gate(&g), Err(JurisError::UboRootSubjectMismatch));
        g.unsc_sanctions_root = Some(root);
        assert_eq!(evaluate_jurisdictional_gate(&g), Err(JurisError::UboRootSubjectMismatch));
        g.subject_digest = [0x21u8; 32];
        assert_eq!(evaluate_jurisdictional_gate(&g), Ok(JurisOutcome::BlockedSanctionsOrProliferation));
    }
}
