// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Pinned officer `ML-DSA-65` attestation signing and verification helpers.

use crate::{AuthorityAttestation, AuthorityError, AuthorityOfficer, AuthorityProposal, EntityKind};
use ml_dsa::{EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{
    ct_eq_32, ct_eq_slice, decode_mldsa65_vk, encode_mldsa65_vk, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

/// Fixed FIPS 204 context string bound to every officer `ML-DSA-65` authority attestation.
pub const AUTHORITY_ATTESTATION_CTX: &[u8] = b"qualia-authority/officer-attestation/v1";

/// Computes the canonical signing digest for an officer `ML-DSA-65` attestation.
pub fn authority_attestation_message(
    proposal_id: &[u8; 32],
    subject_entity_id: &[u8; 32],
    attested_epoch_secs: u64,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-authority/attestation-msg/v1\0");
    h.update(proposal_id);
    h.update(subject_entity_id);
    h.update(&attested_epoch_secs.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Signs an `AuthorityAttestation` with a natural-person officer's `ML-DSA-65` expanded signing key.
pub fn sign_authority_attestation(
    proposal_id: [u8; 32],
    subject_entity_id: [u8; 32],
    signer_person_id: [u8; 32],
    attested_epoch_secs: u64,
    signer_sk: &ExpandedSigningKey<MlDsa65>,
) -> Result<AuthorityAttestation, AuthorityError> {
    let msg = authority_attestation_message(&proposal_id, &subject_entity_id, attested_epoch_secs);
    let sig = signer_sk
        .sign_deterministic(&msg, AUTHORITY_ATTESTATION_CTX)
        .map_err(|_| AuthorityError::SigningFailed)?;
    let mut ml_dsa_65_sig = [0u8; ML_DSA_65_SIG_LEN];
    ml_dsa_65_sig.copy_from_slice(sig.encode().as_slice());
    Ok(AuthorityAttestation {
        proposal_id,
        subject_entity_id,
        signer_person_id,
        attested_epoch_secs,
        ml_dsa_65_sig,
    })
}

/// Constructs an active natural-person `AuthorityOfficer` record pinned to `sk`'s verifying key.
pub fn derive_officer_identity(
    person_id: [u8; 32],
    role: crate::AuthorityRole,
    sk: &ExpandedSigningKey<MlDsa65>,
) -> AuthorityOfficer {
    AuthorityOfficer {
        person_id,
        pinned_mldsa65_vk: encode_mldsa65_vk(&sk.verifying_key()),
        role,
        entity_kind: EntityKind::NaturalPerson,
        active: true,
    }
}

pub(crate) fn verify_attestations_against_officers(
    proposal: &AuthorityProposal<'_>,
    officers: &[AuthorityOfficer],
    attestations: &[AuthorityAttestation],
) -> Result<(), AuthorityError> {
    for att in attestations {
        if !ct_eq_32(&att.proposal_id, &proposal.proposal_id) {
            return Err(AuthorityError::ProposalIdMismatch);
        }
        if !ct_eq_32(&att.subject_entity_id, &proposal.subject_entity_id) {
            return Err(AuthorityError::SubjectEntityMismatch);
        }
        if att.attested_epoch_secs < proposal.created_epoch_secs
            || att.attested_epoch_secs > proposal.current_epoch_secs
        {
            return Err(AuthorityError::InvalidAttestationTimestamp);
        }
        let mut pinned_vk: Option<&[u8; ML_DSA_65_PK_LEN]> = None;
        for o in officers.iter().filter(|o| o.active && ct_eq_32(&o.person_id, &att.signer_person_id)) {
            if o.entity_kind != EntityKind::NaturalPerson {
                return Err(AuthorityError::NonHumanOfficerRejected);
            }
            if let Some(prev_vk) = pinned_vk {
                if !ct_eq_slice(prev_vk, &o.pinned_mldsa65_vk) {
                    return Err(AuthorityError::ConflictingOfficerKey);
                }
            } else {
                pinned_vk = Some(&o.pinned_mldsa65_vk);
            }
        }
        let vk_bytes = pinned_vk.ok_or(AuthorityError::UnknownAttestationSigner)?;
        let vk = decode_mldsa65_vk(vk_bytes).map_err(|_| AuthorityError::InvalidAttestationSignature)?;
        let enc_sig = EncodedSignature::<MlDsa65>::try_from(att.ml_dsa_65_sig.as_slice())
            .map_err(|_| AuthorityError::InvalidAttestationSignature)?;
        let sig = MlDsaSignature::<MlDsa65>::decode(&enc_sig)
            .ok_or(AuthorityError::InvalidAttestationSignature)?;
        let msg = authority_attestation_message(
            &att.proposal_id,
            &att.subject_entity_id,
            att.attested_epoch_secs,
        );
        if !vk.verify_with_context(&msg, AUTHORITY_ATTESTATION_CTX, &sig) {
            return Err(AuthorityError::InvalidAttestationSignature);
        }
    }
    Ok(())
}
