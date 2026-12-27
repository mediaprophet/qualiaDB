// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Pinned `ML-DSA-65` attestations for PoUW quorum tickets and Reserve Fiduciary WAN lease
//! reconciliation.

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{EncodedSignature, ExpandedSigningKey, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{
    ct_eq_32, decode_mldsa65_vk, LeU128, ScopedVelocityEnvelope, LEASE_FLAG_ISLAND_ACTIVE,
    LEASE_FLAG_RECONCILED_WAN, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN,
};

use crate::{is_valid_quorum_ticket, IslandLeaseAccount, QuorumTicket, SnowError};

/// Fixed FIPS 204 context for Reserve Fiduciary WAN reconciliation attestations.
pub const RECONCILE_MLDSA_CTX: &[u8] = b"qualia-snow/reserve-reconcile/v1";
/// Fixed FIPS 204 context for attested PoUW quorum ticket bindings.
pub const TICKET_MLDSA_CTX: &[u8] = b"qualia-snow/quorum-ticket/v1";

/// 3,432-byte attested PoUW quorum ticket pairing a `QuorumTicket` with its proof digest and `ML-DSA-65` signature.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AttestedQuorumTicket {
    pub ticket: QuorumTicket,
    pub proof_digest: [u8; 32],
    pub ml_dsa_65_sig: [u8; ML_DSA_65_SIG_LEN],
    pub _trailing_padding: [u8; 3],
}

/// 3,456-byte pinned Reserve Fiduciary `ML-DSA-65` attestation authorizing WAN lease reconciliation.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ReserveReconcileAttestation {
    pub lease_id: [u8; 32],
    pub envelope_id: [u8; 32],
    pub island_spent_units: LeU128,
    pub wan_committed_units: LeU128,
    pub expected_cb_usri: u32,
    pub reserved_pad: u32,
    pub attested_epoch: u64,
    pub signer_pk_digest: [u8; 32],
    pub ml_dsa_65_sig: [u8; ML_DSA_65_SIG_LEN],
    pub _trailing_padding: [u8; 3],
}

/// Computes the signing digest for an [`AttestedQuorumTicket`].
pub fn quorum_ticket_signing_digest(ticket: &QuorumTicket, proof_digest: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-snow/quorum-ticket-digest/v1\0");
    h.update(&ticket.ticket_id);
    h.update(&ticket.entity_class_commitment);
    h.update(&ticket.pouw_epoch.to_le_bytes());
    h.update(&ticket.expiry_epoch.to_le_bytes());
    h.update(&ticket.coarse_bioregion_cb_usri.to_le_bytes());
    h.update(&ticket.ticket_flags.to_le_bytes());
    h.update(proof_digest);
    *h.finalize().as_bytes()
}

/// Verifies an [`AttestedQuorumTicket`] against a pinned `ML-DSA-65` verifying key and epoch.
pub fn verify_attested_quorum_ticket(
    attested: &AttestedQuorumTicket,
    issuer_vk_bytes: &[u8; ML_DSA_65_PK_LEN],
    now_epoch: u64,
) -> Result<(), SnowError> {
    if attested._trailing_padding != [0u8; 3]
        || ct_eq_32(&attested.proof_digest, &[0u8; 32])
        || !is_valid_quorum_ticket(&attested.ticket, now_epoch)
    {
        return Err(SnowError::InvalidTicket);
    }
    let vk = decode_mldsa65_vk(issuer_vk_bytes).map_err(|_| SnowError::InvalidTicket)?;
    let enc = EncodedSignature::<MlDsa65>::try_from(attested.ml_dsa_65_sig.as_slice())
        .map_err(|_| SnowError::InvalidTicket)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(SnowError::InvalidTicket)?;
    let digest = quorum_ticket_signing_digest(&attested.ticket, &attested.proof_digest);
    if !vk.verify_with_context(&digest, TICKET_MLDSA_CTX, &sig) {
        return Err(SnowError::InvalidTicket);
    }
    Ok(())
}

/// Computes the pinned identity digest for a Reserve Fiduciary `ML-DSA-65` verifying key.
pub fn reserve_fiduciary_pk_digest(pk_bytes: &[u8; ML_DSA_65_PK_LEN]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-snow/reserve-fiduciary-pk/v1\0");
    h.update(pk_bytes);
    *h.finalize().as_bytes()
}

fn reconcile_attestation_digest(att: &ReserveReconcileAttestation) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-snow/reserve-reconcile-digest/v1\0");
    h.update(&att.lease_id);
    h.update(&att.envelope_id);
    h.update(&att.island_spent_units.0);
    h.update(&att.wan_committed_units.0);
    h.update(&att.expected_cb_usri.to_le_bytes());
    h.update(&att.attested_epoch.to_le_bytes());
    h.update(&att.signer_pk_digest);
    *h.finalize().as_bytes()
}

/// Signs a [`ReserveReconcileAttestation`] using the Reserve Fiduciary `ML-DSA-65` keypair.
#[allow(clippy::too_many_arguments)]
pub fn sign_reserve_reconcile_attestation(
    lease_id: [u8; 32],
    envelope_id: [u8; 32],
    island_spent_units: LeU128,
    wan_committed_units: LeU128,
    expected_cb_usri: u32,
    attested_epoch: u64,
    reserve_sk: &ExpandedSigningKey<MlDsa65>,
    reserve_vk_bytes: &[u8; ML_DSA_65_PK_LEN],
) -> Result<ReserveReconcileAttestation, SnowError> {
    let mut att = ReserveReconcileAttestation {
        lease_id,
        envelope_id,
        island_spent_units,
        wan_committed_units,
        expected_cb_usri,
        reserved_pad: 0,
        attested_epoch,
        signer_pk_digest: reserve_fiduciary_pk_digest(reserve_vk_bytes),
        ml_dsa_65_sig: [0u8; ML_DSA_65_SIG_LEN],
        _trailing_padding: [0u8; 3],
    };
    let digest = reconcile_attestation_digest(&att);
    let sig = reserve_sk
        .sign_deterministic(&digest, RECONCILE_MLDSA_CTX)
        .map_err(|_| SnowError::InvalidAttestation)?;
    att.ml_dsa_65_sig.copy_from_slice(sig.encode().as_slice());
    Ok(att)
}

/// Reconciles an offline island [`IslandLeaseAccount`] onto WAN consensus with a pinned Reserve
/// Fiduciary `ML-DSA-65` attestation, active window checks, and strict quota enforcement.
#[allow(clippy::too_many_arguments)]
pub fn reconcile_island_with_wan(
    account: &mut IslandLeaseAccount,
    envelope: &ScopedVelocityEnvelope,
    wan_committed_units: LeU128,
    expected_cb_usri: u32,
    now_epoch: u64,
    attestation: &ReserveReconcileAttestation,
    reserve_vk_bytes: &[u8; ML_DSA_65_PK_LEN],
    pinned_reserve_pk_digests: &[[u8; 32]],
) -> Result<LeU128, SnowError> {
    if account.lease.is_reconciled_wan() { return Err(SnowError::LeaseAlreadyReconciled); }
    if !account.lease.is_island_active() { return Err(SnowError::LeaseNotActive); }
    if !envelope.is_active_at(now_epoch) { return Err(SnowError::EnvelopeExpired); }
    if !account.lease.is_active_at(now_epoch) { return Err(SnowError::LeaseExpired); }
    if !ct_eq_32(&account.lease.envelope_id, &envelope.envelope_id) { return Err(SnowError::EnvelopeMismatch); }
    if account.lease.coarse_bioregion_cb_usri != expected_cb_usri { return Err(SnowError::BioregionMismatch); }
    if account.spent_units.gt(account.allocated_quota_units) { return Err(SnowError::LeaseBudgetExceeded); }
    let combined = wan_committed_units.checked_add(account.spent_units).ok_or(SnowError::LeaseBudgetExceeded)?;
    if combined.gt(envelope.max_units_per_24h) { return Err(SnowError::LeaseBudgetExceeded); }

    if attestation.reserved_pad != 0
        || attestation._trailing_padding != [0u8; 3]
        || !ct_eq_32(&attestation.lease_id, &account.lease.lease_id)
        || !ct_eq_32(&attestation.envelope_id, &envelope.envelope_id)
        || attestation.island_spent_units != account.spent_units
        || attestation.wan_committed_units != wan_committed_units
        || attestation.expected_cb_usri != expected_cb_usri
        || attestation.attested_epoch > now_epoch
        || !account.lease.is_active_at(attestation.attested_epoch)
    {
        return Err(SnowError::InvalidAttestation);
    }
    let pk_digest = reserve_fiduciary_pk_digest(reserve_vk_bytes);
    if !ct_eq_32(&pk_digest, &attestation.signer_pk_digest) {
        return Err(SnowError::UntrustedAttestationSigner);
    }
    let mut trusted = false;
    for pin in pinned_reserve_pk_digests {
        trusted |= ct_eq_32(pin, &pk_digest);
    }
    if !trusted {
        return Err(SnowError::UntrustedAttestationSigner);
    }
    let vk = decode_mldsa65_vk(reserve_vk_bytes).map_err(|_| SnowError::InvalidAttestation)?;
    let enc = EncodedSignature::<MlDsa65>::try_from(attestation.ml_dsa_65_sig.as_slice())
        .map_err(|_| SnowError::InvalidAttestation)?;
    let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(SnowError::InvalidAttestation)?;
    let digest = reconcile_attestation_digest(attestation);
    if !vk.verify_with_context(&digest, RECONCILE_MLDSA_CTX, &sig) {
        return Err(SnowError::InvalidAttestation);
    }

    account.lease.lease_flags = (account.lease.lease_flags & !LEASE_FLAG_ISLAND_ACTIVE) | LEASE_FLAG_RECONCILED_WAN;
    Ok(combined)
}

const _: () = {
    assert!(size_of::<AttestedQuorumTicket>() == 3_432 && align_of::<AttestedQuorumTicket>() == 8);
    assert!(offset_of!(AttestedQuorumTicket, ticket) == 0 && offset_of!(AttestedQuorumTicket, proof_digest) == 88);
    assert!(offset_of!(AttestedQuorumTicket, ml_dsa_65_sig) == 120 && offset_of!(AttestedQuorumTicket, _trailing_padding) == 3_429);
    assert!(size_of::<ReserveReconcileAttestation>() == 3_456 && align_of::<ReserveReconcileAttestation>() == 8);
    assert!(offset_of!(ReserveReconcileAttestation, lease_id) == 0 && offset_of!(ReserveReconcileAttestation, envelope_id) == 32);
    assert!(offset_of!(ReserveReconcileAttestation, island_spent_units) == 64 && offset_of!(ReserveReconcileAttestation, wan_committed_units) == 80);
    assert!(offset_of!(ReserveReconcileAttestation, expected_cb_usri) == 96 && offset_of!(ReserveReconcileAttestation, reserved_pad) == 100);
    assert!(offset_of!(ReserveReconcileAttestation, attested_epoch) == 104 && offset_of!(ReserveReconcileAttestation, signer_pk_digest) == 112);
    assert!(offset_of!(ReserveReconcileAttestation, ml_dsa_65_sig) == 144 && offset_of!(ReserveReconcileAttestation, _trailing_padding) == 3_453);
};
