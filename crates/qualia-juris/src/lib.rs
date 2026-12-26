// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

pub mod merkle_exclusion;

pub use merkle_exclusion::{
    build_exclusion_proof, build_inclusion_proof, compute_sorted_merkle_root, MerkleExclusionProof,
    MerkleInclusionProof, MAX_MERKLE_DEPTH,
};

use ml_dsa::{KeyInit, MlDsa65, Signature, VerifyingKey};

pub const ML_DSA_65_PK_LEN: usize = 1_952;
pub const ML_DSA_65_SIG_LEN: usize = 3_309;
pub const MIN_IBC_CLEARANCES: usize = 2;
pub const MAX_UBO_GRAPH_NODES: usize = 64;
pub const CTX_IBC_BIOSECURITY_CLEARANCE: &[u8] = b"qualia:juris:ibc-biosecurity:v1";

#[inline]
pub fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    let mut i = 0usize;
    while i < 32 {
        diff |= a[i] ^ b[i];
        i += 1;
    }
    core::hint::black_box(diff) == 0
}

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
    InsufficientIbcClearances,
    UntrustedIbcBody,
    DuplicateIbcClearance,
    ExpiredIbcClearance,
    InvalidMlDsaKeyOrSignature,
    ZeroPhiViolation,
    UboGraphCycleDetected,
    UboGraphTooDeep,
    MissingNaturalPersonLeaf,
    InvalidGraphIndex,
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

#[derive(Copy, Clone, Debug)]
pub struct UboNode<'a> {
    pub entity_digest: [u8; 32],
    pub entity_class: EntityClass,
    pub parent_indices: &'a [usize],
    pub exclusion_proof: Option<&'a MerkleExclusionProof>,
}

/// Iterative cycle-safe UBO Merkle-exclusion traversal enforcing acyclic resolution to NaturalPerson leaves.
pub fn verify_persona_ficta_ubo_exclusions(
    nodes: &[UboNode<'_>],
    root_index: usize,
    sanctions_root: &[u8; 32],
) -> Result<(), JurisError> {
    if nodes.is_empty() || root_index >= nodes.len() { return Err(JurisError::InvalidGraphIndex); }
    if nodes.len() > MAX_UBO_GRAPH_NODES { return Err(JurisError::UboGraphTooDeep); }
    let (mut visited, mut on_path) = ([false; MAX_UBO_GRAPH_NODES], [false; MAX_UBO_GRAPH_NODES]);
    let (mut stack, mut sp) = ([(0usize, 0usize); MAX_UBO_GRAPH_NODES], 1usize);
    on_path[root_index] = true;
    stack[0] = (root_index, 0);

    while sp > 0 {
        let (idx, child_pos) = stack[sp - 1];
        let node = &nodes[idx];
        if child_pos == 0 {
            let proof = node.exclusion_proof.ok_or(JurisError::InvalidMerkleProof)?;
            proof.verify(&node.entity_digest, sanctions_root)?;
            if node.entity_class != EntityClass::NaturalPerson && node.parent_indices.is_empty() {
                return Err(JurisError::MissingNaturalPersonLeaf);
            }
        }
        if child_pos < node.parent_indices.len() {
            let next_idx = node.parent_indices[child_pos];
            stack[sp - 1].1 = child_pos + 1;
            if next_idx >= nodes.len() { return Err(JurisError::InvalidGraphIndex); }
            if on_path[next_idx] { return Err(JurisError::UboGraphCycleDetected); }
            if !visited[next_idx] {
                if sp >= MAX_UBO_GRAPH_NODES { return Err(JurisError::UboGraphTooDeep); }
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IbcClearanceAttestation {
    pub ibc_public_key: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
    pub accredited_body_id: [u8; 32],
    pub expiry_epoch: u64,
}

#[derive(Copy, Clone, Debug)]
pub struct BiosecurityClearanceInput<'a> {
    pub target_structure_hmc_blake3: [u8; 32],
    pub motif_digest: [u8; 32],
    pub toxin_exclusion_root: [u8; 32],
    pub toxin_exclusion_proof: &'a MerkleExclusionProof,
    pub zero_phi_verified: bool,
    pub now_epoch: u64,
    pub trusted_ibc_pk_digests: &'a [[u8; 32]],
    pub attestations: &'a [IbcClearanceAttestation],
}

pub fn ibc_clearance_message(
    target_structure_hmc_blake3: &[u8; 32],
    motif_digest: &[u8; 32],
    toxin_exclusion_root: &[u8; 32],
    accredited_body_id: &[u8; 32],
    expiry_epoch: u64,
) -> [u8; 136] {
    let mut msg = [0u8; 136];
    msg[0..32].copy_from_slice(target_structure_hmc_blake3);
    msg[32..64].copy_from_slice(motif_digest);
    msg[64..96].copy_from_slice(toxin_exclusion_root);
    msg[96..128].copy_from_slice(accredited_body_id);
    msg[128..136].copy_from_slice(&expiry_epoch.to_le_bytes());
    msg
}

/// PATCH-VOL4: Fail-closed verification requiring zero-PHI compliance, non-zero IGSC/WHO/SSBA
/// toxin-motif Merkle exclusion, and >= 2 distinct, unexpired, pinned IBC ML-DSA-65 signatures.
pub fn verify_biosecurity_ibc_clearance(input: &BiosecurityClearanceInput<'_>) -> Result<(), JurisError> {
    if !input.zero_phi_verified { return Err(JurisError::ZeroPhiViolation); }
    if input.toxin_exclusion_root == [0u8; 32] { return Err(JurisError::MissingToxinExclusionRoot); }
    input.toxin_exclusion_proof.verify(&input.motif_digest, &input.toxin_exclusion_root)?;
    if input.attestations.len() < MIN_IBC_CLEARANCES { return Err(JurisError::InsufficientIbcClearances); }
    let mut verified_count = 0usize;
    for (idx, att) in input.attestations.iter().enumerate() {
        if input.now_epoch > att.expiry_epoch { return Err(JurisError::ExpiredIbcClearance); }
        let pk_digest = *blake3::hash(&att.ibc_public_key).as_bytes();
        if !ct_eq_32(&pk_digest, &att.accredited_body_id) { return Err(JurisError::InvalidMlDsaKeyOrSignature); }
        let mut is_trusted = false;
        for pinned in input.trusted_ibc_pk_digests { is_trusted |= ct_eq_32(&pk_digest, pinned); }
        if !is_trusted { return Err(JurisError::UntrustedIbcBody); }
        for prev in &input.attestations[..idx] {
            if ct_eq_32(&prev.accredited_body_id, &att.accredited_body_id) || prev.ibc_public_key == att.ibc_public_key {
                return Err(JurisError::DuplicateIbcClearance);
            }
        }
        let vk = VerifyingKey::<MlDsa65>::new_from_slice(&att.ibc_public_key).map_err(|_| JurisError::InvalidMlDsaKeyOrSignature)?;
        let sig = Signature::<MlDsa65>::try_from(att.signature.as_slice()).map_err(|_| JurisError::InvalidMlDsaKeyOrSignature)?;
        let msg = ibc_clearance_message(&input.target_structure_hmc_blake3, &input.motif_digest, &input.toxin_exclusion_root, &att.accredited_body_id, att.expiry_epoch);
        if !vk.verify_with_context(&msg, CTX_IBC_BIOSECURITY_CLEARANCE, &sig) {
            return Err(JurisError::InvalidMlDsaKeyOrSignature);
        }
        verified_count += 1;
    }
    if verified_count >= MIN_IBC_CLEARANCES { Ok(()) } else { Err(JurisError::InsufficientIbcClearances) }
}

#[derive(Copy, Clone, Debug)]
pub struct JurisdictionalGateInput<'a> {
    pub entity_class: EntityClass,
    pub subject_digest: [u8; 32],
    pub origin_iso3166: u16,
    pub destination_iso3166: u16,
    pub is_humanitarian_basic_needs: bool,
    pub is_protected_humanitarian_subject: bool,
    pub has_state_tax_id: bool,
    pub unsc_sanctions_root: Option<[u8; 32]>,
    pub subject_unsc_exclusion_proof: Option<&'a MerkleExclusionProof>,
    pub autonomous_sanctions_active: bool,
    pub autonomous_sanctions_root: Option<[u8; 32]>,
    pub subject_autonomous_exclusion_proof: Option<&'a MerkleExclusionProof>,
    pub has_valid_domestic_statutory_permit: bool,
    pub custodial_residency_locked: bool,
    pub custodial_residency_satisfied: bool,
    pub dual_use_controlled: bool,
    pub dual_use_exempt_or_permitted: bool,
    pub ubo_graph: Option<&'a [UboNode<'a>]>,
    pub ubo_root_index: usize,
    pub biosecurity: Option<&'a BiosecurityClearanceInput<'a>>,
}

fn check_ubo_or_map(nodes: &[UboNode<'_>], root_idx: usize, root: &[u8; 32]) -> Result<bool, JurisError> {
    match verify_persona_ficta_ubo_exclusions(nodes, root_idx, root) {
        Ok(()) => Ok(true),
        Err(JurisError::InvalidMerkleProof | JurisError::EmptyExclusionSet) => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn evaluate_jurisdictional_gate(input: &JurisdictionalGateInput<'_>) -> Result<JurisOutcome, JurisError> {
    if let Some(bio) = input.biosecurity {
        if verify_biosecurity_ibc_clearance(bio).is_err() {
            return Ok(JurisOutcome::BlockedBiosecurityOrToxin);
        }
    }
    if input.custodial_residency_locked && !input.custodial_residency_satisfied {
        return Ok(JurisOutcome::BlockedCustodialResidency);
    }
    let mut used_carve_out = false;
    let humanitarian_actor = input.is_humanitarian_basic_needs
        && matches!(input.entity_class, EntityClass::NaturalPerson | EntityClass::PersonaFictaFiduciary);

    if let Some(unsc_root) = input.unsc_sanctions_root {
        let subj_ok = input.subject_unsc_exclusion_proof.is_some_and(|p| p.verify(&input.subject_digest, &unsc_root).is_ok());
        let ubo_ok = match input.ubo_graph {
            Some(nodes) => check_ubo_or_map(nodes, input.ubo_root_index, &unsc_root)?,
            None => true,
        };
        if !subj_ok || !ubo_ok {
            if humanitarian_actor { used_carve_out = true; } else { return Ok(JurisOutcome::BlockedSanctionsOrProliferation); }
        }
    }

    if input.autonomous_sanctions_active {
        let auto_ok = if let Some(auto_root) = input.autonomous_sanctions_root {
            let subj = input.subject_autonomous_exclusion_proof.is_some_and(|p| p.verify(&input.subject_digest, &auto_root).is_ok());
            let ubo = match input.ubo_graph {
                Some(nodes) => check_ubo_or_map(nodes, input.ubo_root_index, &auto_root)?,
                None => true,
            };
            subj && ubo
        } else {
            false
        };
        if !auto_ok && !input.has_valid_domestic_statutory_permit {
            return Ok(JurisOutcome::BlockedMissingStatutoryPermit);
        }
    }

    if input.dual_use_controlled && !input.dual_use_exempt_or_permitted {
        return Ok(JurisOutcome::BlockedMissingStatutoryPermit);
    }
    let _ = (input.origin_iso3166, input.destination_iso3166, input.is_protected_humanitarian_subject, input.has_state_tax_id);
    if used_carve_out { Ok(JurisOutcome::PermittedUnderHumanitarianCarveOut) } else { Ok(JurisOutcome::Permitted) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ml_dsa::{KeyExport, Keypair, SignatureEncoding, SigningKey};

    fn base_gate(entity_class: EntityClass, subject_digest: [u8; 32]) -> JurisdictionalGateInput<'static> {
        JurisdictionalGateInput {
            entity_class, subject_digest, origin_iso3166: 36, destination_iso3166: 36,
            is_humanitarian_basic_needs: false, is_protected_humanitarian_subject: false, has_state_tax_id: true,
            unsc_sanctions_root: None, subject_unsc_exclusion_proof: None,
            autonomous_sanctions_active: false, autonomous_sanctions_root: None, subject_autonomous_exclusion_proof: None,
            has_valid_domestic_statutory_permit: false, custodial_residency_locked: false, custodial_residency_satisfied: true,
            dual_use_controlled: false, dual_use_exempt_or_permitted: true, ubo_graph: None, ubo_root_index: 0, biosecurity: None,
        }
    }

    fn sign_ibc(seed: [u8; 32], hmc: [u8; 32], motif: [u8; 32], root: [u8; 32], expiry: u64) -> (IbcClearanceAttestation, [u8; 32]) {
        let sk = SigningKey::<MlDsa65>::new_from_slice(&seed).unwrap();
        let mut pk_bytes = [0u8; ML_DSA_65_PK_LEN];
        pk_bytes.copy_from_slice(sk.verifying_key().to_bytes().as_slice());
        let body_id = *blake3::hash(&pk_bytes).as_bytes();
        let msg = ibc_clearance_message(&hmc, &motif, &root, &body_id, expiry);
        let sig = sk.expanded_key().sign_deterministic(&msg, CTX_IBC_BIOSECURITY_CLEARANCE).unwrap();
        let mut sig_bytes = [0u8; ML_DSA_65_SIG_LEN];
        sig_bytes.copy_from_slice(sig.to_bytes().as_slice());
        (IbcClearanceAttestation { ibc_public_key: pk_bytes, signature: sig_bytes, accredited_body_id: body_id, expiry_epoch: expiry }, body_id)
    }

    #[test]
    fn unscr_humanitarian_carve_out_and_autonomous_divergence() {
        let designated = [[0x10u8; 32], [0x30u8; 32]];
        let unsc_root = compute_sorted_merkle_root(&designated).unwrap();
        let mut gate = base_gate(EntityClass::PersonaFictaFiduciary, [0x10u8; 32]);
        gate.is_humanitarian_basic_needs = true;
        gate.unsc_sanctions_root = Some(unsc_root);
        assert_eq!(evaluate_jurisdictional_gate(&gate), Ok(JurisOutcome::PermittedUnderHumanitarianCarveOut));
        gate.autonomous_sanctions_active = true;
        assert_eq!(evaluate_jurisdictional_gate(&gate), Ok(JurisOutcome::BlockedMissingStatutoryPermit));
        gate.has_valid_domestic_statutory_permit = true;
        assert_eq!(evaluate_jurisdictional_gate(&gate), Ok(JurisOutcome::PermittedUnderHumanitarianCarveOut));
    }

    #[test]
    fn protected_humanitarian_subject_never_fails_without_tax_id() {
        let mut gate = base_gate(EntityClass::NaturalPerson, [0x22u8; 32]);
        gate.is_protected_humanitarian_subject = true;
        gate.has_state_tax_id = false;
        assert_eq!(evaluate_jurisdictional_gate(&gate), Ok(JurisOutcome::Permitted));
    }

    #[test]
    fn four_layer_ubo_exclusion_blocks_designated_and_cycles() {
        let sanctioned = [[0x05u8; 32], [0x50u8; 32]];
        let root = compute_sorted_merkle_root(&sanctioned).unwrap();
        let p0 = build_exclusion_proof(&sanctioned, &[0x11u8; 32]).unwrap();
        let p1 = build_exclusion_proof(&sanctioned, &[0x12u8; 32]).unwrap();
        let p2 = build_exclusion_proof(&sanctioned, &[0x13u8; 32]).unwrap();
        let p3 = build_exclusion_proof(&sanctioned, &[0x14u8; 32]).unwrap();
        let clean = [
            UboNode { entity_digest: [0x11u8; 32], entity_class: EntityClass::PersonaFictaCommercial, parent_indices: &[1], exclusion_proof: Some(&p0) },
            UboNode { entity_digest: [0x12u8; 32], entity_class: EntityClass::PersonaFictaCommercial, parent_indices: &[2], exclusion_proof: Some(&p1) },
            UboNode { entity_digest: [0x13u8; 32], entity_class: EntityClass::PersonaFictaCommercial, parent_indices: &[3], exclusion_proof: Some(&p2) },
            UboNode { entity_digest: [0x14u8; 32], entity_class: EntityClass::NaturalPerson, parent_indices: &[], exclusion_proof: Some(&p3) },
        ];
        assert_eq!(verify_persona_ficta_ubo_exclusions(&clean, 0, &root), Ok(()));
        let mut bad = clean;
        bad[3].entity_digest = [0x50u8; 32];
        let mut gate = base_gate(EntityClass::PersonaFictaCommercial, [0x11u8; 32]);
        gate.unsc_sanctions_root = Some(root);
        gate.subject_unsc_exclusion_proof = Some(&p0);
        gate.ubo_graph = Some(&bad);
        assert_eq!(evaluate_jurisdictional_gate(&gate), Ok(JurisOutcome::BlockedSanctionsOrProliferation));
        let cyclic = [
            UboNode { entity_digest: [0x11u8; 32], entity_class: EntityClass::PersonaFictaCommercial, parent_indices: &[1], exclusion_proof: Some(&p0) },
            UboNode { entity_digest: [0x12u8; 32], entity_class: EntityClass::PersonaFictaCommercial, parent_indices: &[0], exclusion_proof: Some(&p1) },
        ];
        assert_eq!(verify_persona_ficta_ubo_exclusions(&cyclic, 0, &root), Err(JurisError::UboGraphCycleDetected));
    }

    #[test]
    fn biosecurity_ibc_clearances_and_toxin_exclusion() {
        let toxins = [[0x20u8; 32], [0x40u8; 32], [0x60u8; 32]];
        let toxin_root = compute_sorted_merkle_root(&toxins).unwrap();
        let (hmc, safe_motif) = ([0xAAu8; 32], [0x30u8; 32]);
        let proof = build_exclusion_proof(&toxins, &safe_motif).unwrap();
        let (att1, id1) = sign_ibc([1u8; 32], hmc, safe_motif, toxin_root, 500);
        let (att2, id2) = sign_ibc([2u8; 32], hmc, safe_motif, toxin_root, 500);
        let (untrusted, _) = sign_ibc([3u8; 32], hmc, safe_motif, toxin_root, 500);
        let trusted = [id1, id2];

        let ok_in = BiosecurityClearanceInput {
            target_structure_hmc_blake3: hmc, motif_digest: safe_motif, toxin_exclusion_root: toxin_root,
            toxin_exclusion_proof: &proof, zero_phi_verified: true, now_epoch: 100,
            trusted_ibc_pk_digests: &trusted, attestations: &[att1.clone(), att2.clone()],
        };
        assert_eq!(verify_biosecurity_ibc_clearance(&ok_in), Ok(()));
        let mut gate = base_gate(EntityClass::PersonaFictaFiduciary, [0x77u8; 32]);
        gate.biosecurity = Some(&ok_in);
        assert_eq!(evaluate_jurisdictional_gate(&gate), Ok(JurisOutcome::Permitted));

        let dup_in = BiosecurityClearanceInput { attestations: &[att1.clone(), att1], ..ok_in };
        assert_eq!(verify_biosecurity_ibc_clearance(&dup_in), Err(JurisError::DuplicateIbcClearance));
        let untrusted_in = BiosecurityClearanceInput { attestations: &[att2, untrusted], ..ok_in };
        assert_eq!(verify_biosecurity_ibc_clearance(&untrusted_in), Err(JurisError::UntrustedIbcBody));
        let toxin_hit = BiosecurityClearanceInput { motif_digest: [0x40u8; 32], ..ok_in };
        assert_eq!(verify_biosecurity_ibc_clearance(&toxin_hit), Err(JurisError::InvalidMerkleProof));
        gate.biosecurity = Some(&toxin_hit);
        assert_eq!(evaluate_jurisdictional_gate(&gate), Ok(JurisOutcome::BlockedBiosecurityOrToxin));
        let zero_root = BiosecurityClearanceInput { toxin_exclusion_root: [0u8; 32], ..ok_in };
        assert_eq!(verify_biosecurity_ibc_clearance(&zero_root), Err(JurisError::MissingToxinExclusionRoot));
    }
}
