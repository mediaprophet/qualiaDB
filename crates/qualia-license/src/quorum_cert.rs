// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `qualia-snow` `>= 14/20` threshold recoupment finality certificates and binding digests.

use ml_dsa::{ExpandedSigningKey, MlDsa65};
use qualia_snow::{
    count_capped_quorum_weight, quorum_ticket_signing_digest, verify_attested_quorum_ticket,
    AttestedQuorumTicket, QuorumTicket, SNOW_ALPHA, SNOW_K, TICKET_FLAG_POUW_ATTESTED,
    TICKET_MLDSA_CTX,
};
use qualia_vault::{
    ct_eq_32, encode_mldsa65_vk, LeU128, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

use crate::LicenseError;

/// Domain-separated binding of BOTH `envelope_id` AND `artifact_merkle_root` (never OR).
pub fn bind_envelope_and_artifact(
    envelope_id: &[u8; 32],
    artifact_merkle_root: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia:license-bind:v1");
    h.update(envelope_id);
    h.update(artifact_merkle_root);
    *h.finalize().as_bytes()
}

pub fn vertex_subject_digest(
    artifact_merkle_root: &[u8; 32],
    vertex_id: &[u8; 32],
    voucher_digest: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-license/vertex-subject/v1\0");
    h.update(artifact_merkle_root);
    h.update(vertex_id);
    h.update(voucher_digest);
    *h.finalize().as_bytes()
}

pub fn sunset_subject_digest(
    artifact_merkle_root: &[u8; 32],
    cap_micro_units: LeU128,
    final_vertex_id: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-license/sunset-subject/v1\0");
    h.update(artifact_merkle_root);
    h.update(&cap_micro_units.0);
    h.update(final_vertex_id);
    *h.finalize().as_bytes()
}

pub fn gate_subject_digest(
    artifact_merkle_root: &[u8; 32],
    voucher_digest: &[u8; 32],
    requested_units: LeU128,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-license/gate-subject/v1\0");
    h.update(artifact_merkle_root);
    h.update(voucher_digest);
    h.update(&requested_units.0);
    *h.finalize().as_bytes()
}

/// Paired `qualia-snow` `AttestedQuorumTicket` and steward `ML-DSA-65` verifying key bytes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct StewardTicketAttestation {
    pub attested_ticket: AttestedQuorumTicket,
    pub steward_vk_bytes: [u8; ML_DSA_65_PK_LEN],
}

/// Finalized `qualia-snow` threshold certificate (`>= 14/20` pinned steward attestations).
#[derive(Copy, Clone, Debug)]
pub struct ThresholdRecoupmentCertificate<'a> {
    pub artifact_merkle_root: [u8; 32],
    pub cap_micro_units: LeU128,
    pub final_vertex_id: [u8; 32],
    pub subject_digest: [u8; 32],
    pub finality_epoch: u64,
    pub attestations: &'a [StewardTicketAttestation],
}

/// Signs a single `StewardTicketAttestation` binding `subject_digest` to the steward key digest.
pub fn sign_steward_ticket_attestation(
    subject_digest: [u8; 32],
    ticket_id: [u8; 32],
    pouw_epoch: u64,
    expiry_epoch: u64,
    coarse_bioregion_cb_usri: u32,
    steward_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<StewardTicketAttestation, LicenseError> {
    let steward_vk_bytes = encode_mldsa65_vk(&steward_sk.verifying_key());
    let entity_class_commitment = *blake3::hash(&steward_vk_bytes).as_bytes();
    let ticket = QuorumTicket {
        ticket_id,
        entity_class_commitment,
        pouw_epoch,
        expiry_epoch,
        coarse_bioregion_cb_usri,
        ticket_flags: TICKET_FLAG_POUW_ATTESTED,
    };
    let digest = quorum_ticket_signing_digest(&ticket, &subject_digest);
    let sig = steward_sk
        .sign_deterministic(&digest, TICKET_MLDSA_CTX)
        .map_err(|_| LicenseError::InvalidThresholdCertificate)?;
    let mut ml_dsa_65_sig = [0u8; ML_DSA_65_SIG_LEN];
    ml_dsa_65_sig.copy_from_slice(sig.encode().as_slice());
    Ok(StewardTicketAttestation {
        attested_ticket: AttestedQuorumTicket {
            ticket,
            proof_digest: subject_digest,
            ml_dsa_65_sig,
            _trailing_padding: [0u8; 3],
        },
        steward_vk_bytes,
    })
}

/// Verifies `>= 14/20` distinct pinned `ML-DSA-65` steward tickets bound to artifact and subject.
pub fn verify_threshold_certificate(
    cert: &ThresholdRecoupmentCertificate<'_>,
    expected_artifact_root: &[u8; 32],
    expected_subject_digest: &[u8; 32],
    min_finality_epoch: u64,
    max_finality_epoch: u64,
    trusted_quorum_pk_digests: &[[u8; 32]],
) -> Result<[u8; 32], LicenseError> {
    if !ct_eq_32(&cert.artifact_merkle_root, expected_artifact_root)
        || !ct_eq_32(&cert.subject_digest, expected_subject_digest)
        || min_finality_epoch == 0
        || min_finality_epoch > max_finality_epoch
        || max_finality_epoch == u64::MAX
        || cert.finality_epoch < min_finality_epoch
        || cert.finality_epoch > max_finality_epoch
        || trusted_quorum_pk_digests.is_empty()
        || cert.attestations.len() < SNOW_ALPHA
        || cert.attestations.len() > SNOW_K
    {
        return Err(LicenseError::InvalidThresholdCertificate);
    }
    let empty_ticket = QuorumTicket {
        ticket_id: [0u8; 32],
        entity_class_commitment: [0u8; 32],
        pouw_epoch: 0,
        expiry_epoch: 0,
        coarse_bioregion_cb_usri: 0,
        ticket_flags: 0,
    };
    let mut tickets = [empty_ticket; SNOW_K];
    let mut ticket_ids = [[0u8; 32]; SNOW_K];
    let mut seen_pks = [[0u8; 32]; SNOW_K];
    let mut count = 0usize;

    for att in cert.attestations {
        if !ct_eq_32(&att.attested_ticket.proof_digest, expected_subject_digest) {
            return Err(LicenseError::InvalidThresholdCertificate);
        }
        let pk_digest = *blake3::hash(&att.steward_vk_bytes).as_bytes();
        let mut pinned = false;
        for trusted in trusted_quorum_pk_digests {
            pinned |= ct_eq_32(&pk_digest, trusted);
        }
        if !pinned
            || !ct_eq_32(&att.attested_ticket.ticket.entity_class_commitment, &pk_digest)
            || seen_pks[..count].iter().any(|p| ct_eq_32(p, &pk_digest))
        {
            return Err(LicenseError::InvalidThresholdCertificate);
        }
        verify_attested_quorum_ticket(&att.attested_ticket, &att.steward_vk_bytes, cert.finality_epoch)
            .map_err(|_| LicenseError::InvalidThresholdCertificate)?;
        seen_pks[count] = pk_digest;
        tickets[count] = att.attested_ticket.ticket;
        ticket_ids[count] = att.attested_ticket.ticket.ticket_id;
        count += 1;
    }
    let weight = count_capped_quorum_weight(&mut tickets[..count], cert.finality_epoch);
    if weight < SNOW_ALPHA {
        return Err(LicenseError::InvalidThresholdCertificate);
    }
    // Canonical insertion sort over ticket_ids for order-independent certificate digests.
    for i in 1..count {
        let mut j = i;
        while j > 0 && ticket_ids[j] < ticket_ids[j - 1] {
            ticket_ids.swap(j, j - 1);
            j -= 1;
        }
    }
    let mut cert_hasher = blake3::Hasher::new();
    cert_hasher.update(b"qualia-license/threshold-recoupment-cert/v1\0");
    cert_hasher.update(&cert.artifact_merkle_root);
    cert_hasher.update(&cert.cap_micro_units.0);
    cert_hasher.update(&cert.final_vertex_id);
    cert_hasher.update(&cert.subject_digest);
    cert_hasher.update(&cert.finality_epoch.to_le_bytes());
    cert_hasher.update(&(count as u32).to_le_bytes());
    for tid in &ticket_ids[..count] {
        cert_hasher.update(tid);
    }
    Ok(*cert_hasher.finalize().as_bytes())
}
