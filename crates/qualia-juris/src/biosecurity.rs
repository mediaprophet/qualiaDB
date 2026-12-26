// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! PATCH-VOL4 biosecurity IBC `ML-DSA-65` attestation verification, `.q42` zero-PHI `NQuin`
//! firewall scanning, and multi-motif IGSC/WHO/SSBA toxin-exclusion binding.

use ml_dsa::{EncodedSignature, MlDsa65, Signature};
use qualia_vault::{
    ct_eq_32, decode_mldsa65_vk, q_hash, NQuin, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

use crate::{JurisError, MerkleExclusionProof};

/// Minimum distinct accredited IBC `ML-DSA-65` clearances required for biosecurity admission.
pub const MIN_IBC_CLEARANCES: usize = 2;
/// Fixed FIPS 204 context string bound to every IBC biosecurity clearance signature.
pub const CTX_IBC_BIOSECURITY_CLEARANCE: &[u8] = b"qualia:juris:ibc-biosecurity:v1";

const BIO_MOTIF_BIND_CTX: &[u8] = b"qualia:juris:bio-motifs:v1\0";

/// Forbidden canonical PHI / biometric shape and predicate IRIs rejected from public PoUW `.q42` slices.
pub const ZERO_PHI_FORBIDDEN_IRIS: [&str; 10] = [
    "https://schema.qualiadb.org/juris/v1#NaturalPersonShape",
    "https://schema.qualiadb.org/wellfair/v1#InalienableBiometricShape",
    "https://schema.qualiadb.org/juris/v1#NaturalPerson",
    "https://schema.qualiadb.org/wellfair/v1#patientIdentifier",
    "https://schema.qualiadb.org/wellfair/v1#biometricTemplate",
    "https://schema.qualiadb.org/wellfair/v1#medicareNumber",
    "https://schema.qualiadb.org/juris/v1#taxFileNumber",
    "qjur:NaturalPersonShape",
    "wellfair:InalienableBiometricShape",
    "NaturalPersonShape",
];

/// Returns the deterministic `Q42LEX` `q_hash` values for all forbidden zero-PHI markers.
pub fn zero_phi_forbidden_qhashes() -> [u64; 10] {
    let mut out = [0u64; 10];
    let mut i = 0;
    while i < 10 {
        out[i] = q_hash(ZERO_PHI_FORBIDDEN_IRIS[i]);
        i += 1;
    }
    out
}

/// Computes the canonical `BLAKE3` digest binding a target `.hmc` digest to a sequence of motif digests.
pub fn compute_bio_motif_binding_digest(
    target_hmc_blake3: &[u8; 32],
    motif_digests: &[[u8; 32]],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(BIO_MOTIF_BIND_CTX);
    h.update(target_hmc_blake3);
    h.update(&(motif_digests.len() as u64).to_le_bytes());
    for motif in motif_digests {
        h.update(motif);
    }
    *h.finalize().as_bytes()
}

/// Scans a `.q42` `NQuin` slice for forbidden PHI/biometric shape markers (`NaturalPersonShape`,
/// `InalienableBiometricShape`, and patient/biometric predicates) and verifies multi-motif toxin
/// Merkle exclusion bound cryptographically to `target_hmc_blake3`.
pub fn verify_bio_zero_phi_and_motifs(
    nquins: &[NQuin],
    target_hmc_blake3: &[u8; 32],
    motif_digests: &[[u8; 32]],
    motif_binding_digest: &[u8; 32],
    toxin_exclusion_root: &[u8; 32],
    toxin_exclusion_proofs: &[MerkleExclusionProof],
) -> Result<(), JurisError> {
    if *target_hmc_blake3 == [0u8; 32] {
        return Err(JurisError::MissingMotifBinding);
    }
    if *toxin_exclusion_root == [0u8; 32] {
        return Err(JurisError::MissingToxinExclusionRoot);
    }
    let forbidden = zero_phi_forbidden_qhashes();
    for nq in nquins {
        for &id in &forbidden {
            if nq.predicate_id == id
                || nq.object_id == id
                || nq.graph_context_id == id
                || nq.subject_id == id
            {
                return Err(JurisError::ZeroPhiViolation);
            }
        }
    }
    if motif_digests.is_empty() || motif_digests.len() != toxin_exclusion_proofs.len() {
        return Err(JurisError::MissingMotifBinding);
    }
    let expected_binding = compute_bio_motif_binding_digest(target_hmc_blake3, motif_digests);
    if !ct_eq_32(&expected_binding, motif_binding_digest) {
        return Err(JurisError::MissingMotifBinding);
    }
    for (motif, proof) in motif_digests.iter().zip(toxin_exclusion_proofs.iter()) {
        if *motif == [0u8; 32] {
            return Err(JurisError::MissingMotifBinding);
        }
        proof.verify(motif, toxin_exclusion_root)?;
    }
    Ok(())
}

/// Accredited Institutional Biosafety Committee `ML-DSA-65` clearance attestation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IbcClearanceAttestation {
    pub ibc_public_key: [u8; ML_DSA_65_PK_LEN],
    pub signature: [u8; ML_DSA_65_SIG_LEN],
    pub accredited_body_id: [u8; 32],
    pub expiry_epoch: u64,
}

/// Inputs required for fail-closed dual-IBC biosecurity clearance verification.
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

/// Serializes the canonical 136-byte message signed by each accredited IBC.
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

/// Fail-closed verification requiring zero-PHI compliance, non-zero IGSC/WHO/SSBA toxin-motif
/// Merkle exclusion, and `>= 2` distinct, unexpired, pinned IBC `ML-DSA-65` signatures.
pub fn verify_biosecurity_ibc_clearance(
    input: &BiosecurityClearanceInput<'_>,
) -> Result<(), JurisError> {
    if !input.zero_phi_verified {
        return Err(JurisError::ZeroPhiViolation);
    }
    if input.toxin_exclusion_root == [0u8; 32] {
        return Err(JurisError::MissingToxinExclusionRoot);
    }
    if input.target_structure_hmc_blake3 == [0u8; 32] || input.motif_digest == [0u8; 32] {
        return Err(JurisError::MissingMotifBinding);
    }
    input
        .toxin_exclusion_proof
        .verify(&input.motif_digest, &input.toxin_exclusion_root)?;
    if input.attestations.len() < MIN_IBC_CLEARANCES {
        return Err(JurisError::InsufficientIbcClearances);
    }
    let mut verified_count = 0usize;
    for (idx, att) in input.attestations.iter().enumerate() {
        if input.now_epoch > att.expiry_epoch {
            return Err(JurisError::ExpiredIbcClearance);
        }
        let pk_digest = *blake3::hash(&att.ibc_public_key).as_bytes();
        if !ct_eq_32(&pk_digest, &att.accredited_body_id) {
            return Err(JurisError::InvalidMlDsaKeyOrSignature);
        }
        let mut is_trusted = false;
        for pinned in input.trusted_ibc_pk_digests {
            is_trusted |= ct_eq_32(&pk_digest, pinned);
        }
        if !is_trusted {
            return Err(JurisError::UntrustedIbcBody);
        }
        for prev in &input.attestations[..idx] {
            if ct_eq_32(&prev.accredited_body_id, &att.accredited_body_id)
                || prev.ibc_public_key == att.ibc_public_key
            {
                return Err(JurisError::DuplicateIbcClearance);
            }
        }
        let vk = decode_mldsa65_vk(&att.ibc_public_key)
            .map_err(|_| JurisError::InvalidMlDsaKeyOrSignature)?;
        let enc_sig = EncodedSignature::<MlDsa65>::try_from(att.signature.as_slice())
            .map_err(|_| JurisError::InvalidMlDsaKeyOrSignature)?;
        let sig =
            Signature::<MlDsa65>::decode(&enc_sig).ok_or(JurisError::InvalidMlDsaKeyOrSignature)?;
        let msg = ibc_clearance_message(
            &input.target_structure_hmc_blake3,
            &input.motif_digest,
            &input.toxin_exclusion_root,
            &att.accredited_body_id,
            att.expiry_epoch,
        );
        if !vk.verify_with_context(&msg, CTX_IBC_BIOSECURITY_CLEARANCE, &sig) {
            return Err(JurisError::InvalidMlDsaKeyOrSignature);
        }
        verified_count += 1;
    }
    if verified_count >= MIN_IBC_CLEARANCES {
        Ok(())
    } else {
        Err(JurisError::InsufficientIbcClearances)
    }
}
