// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` zero-surveillance QDNF packet carriage and verified human-attention micro-tick clearing.

#![no_std]
#![forbid(unsafe_code)]

mod presentation;
mod tables;

use core::fmt;
use core::mem::{align_of, offset_of, size_of};
pub use presentation::{
    issue_session_delegation, issuer_vk_digest, prepare_session_commitment,
    prepare_session_commitment_with_nonce, sign_attention_presentation,
    sign_attention_presentation_into, BlindedAttentionPresentation, RlnOpeningProof,
    SessionAttentionPresentation, SessionCommitmentRequest, ATTENTION_PRESENTATION_CTX,
    ATTENTION_SESSION_CTX, EPHEMERAL_POP_CTX,
};
use presentation::{
    session_pres_digest, verify_ephemeral_pop, verify_ephemeral_schnorr_presentation,
    verify_mldsa_issuer_presentation, verify_rln_opening_bound,
};
pub use qualia_qdnf::{
    compute_tick_authenticator, compute_tick_rln_msg_digest, AttentionProof, CarriageTaxTreatment,
    CarriageUnitKind, QdnfCarriageMicroTick, QdnfTickError, CARRIAGE_IS_NON_ROYALTY,
    QDNF_TICK_ALLOWED_FLAGS_MASK as TICK_ALLOWED_FLAGS_MASK,
    QDNF_TICK_FLAG_FINAL_FLUSH as TICK_FLAG_FINAL_FLUSH,
    QDNF_TICK_FLAG_MULTI_HOP_SPLIT as TICK_FLAG_MULTI_HOP_SPLIT,
    QDNF_TICK_FLAG_SPONSOR_SUBSIDIZED as TICK_FLAG_SPONSOR_SUBSIDIZED,
};
pub use qualia_vault::{compute_rln_c0_anchor, compute_rln_session_c0_anchor};
use qualia_vault::{
    create_rln_zk_proof_for_session_into, ct_eq_32, ct_eq_64, digest_to_m31_x,
    evaluate_rln_share_blinded, recover_slash_key, LeU128, RlnShare, SchnorrVerifyingKey,
    ScopedVelocityEnvelope, BASIS_POINTS_ONE_HUNDRED_PCT, M31_PRIME,
};
pub use tables::{MAX_ATTENTION_WINDOW_ENTRIES, MAX_RLN_SLOTS};
use tables::{AttentionCheck, AttentionWindow, RlnSlotCheck, RlnSlotTable};

/// Maximum number of distinct relay hops per cleared micro-tick.
pub const MAX_RELAY_HOPS: usize = 8;
/// Default minimum human dwell duration (seconds) required for CPC/CPM attention ticks.
pub const DEFAULT_MIN_ATTENTION_DWELL_SECS: u32 = 5;
/// Default anti-bot-wash cooldown duration (seconds) per `(session, artifact)`.
pub const DEFAULT_ATTENTION_COOLDOWN_SECS: u64 = 60;

/// Fail-closed validation and clearing errors for `qualia-carriage`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CarriageError {
    ChannelClosed, SessionIdMismatch, InvalidUnitKind, InvalidFlags, NonZeroPadding,
    DomainNotPermitted, EnvelopeExpired, InvalidEpochWindow, FutureIssuedEpoch, TickExpired,
    ClockRegression, InvalidRlnFieldElement, InvalidRlnSlashKey, RlnNullifierMismatch,
    RlnCommitmentInvalid, RlnAnchorMismatch, UnpinnedIssuerKey, SessionNotAuthorized,
    InvalidPresentationSignature, InvalidAuthenticator, NonMonotonicNonce, NonMonotonicUnits,
    ZeroDeltaNonFinal, VelocityCapExceeded, InsufficientAttentionDwell, DuplicateAttentionBotWash,
    DuplicateNullifier, RlnDoubleSpendSlashed { recovered_slash_key: Option<u32> }, RlnTableFull,
    AttentionRateLimitExceeded, EmptyRelayHops, TooManyRelayHops, InvalidMultiHopFlag,
    InvalidRelayNodeId, DuplicateRelayNodeId, ZeroRelayShare, RelaySplitSumMismatch,
    OutputBufferTooSmall, ArithmeticOverflow, SigningFailed,
}

/// Single relay hop share inside a multi-hop carriage split.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RelayHop { pub relay_node_id: [u8; 32], pub share_bps: u32 }

/// 136-byte cleared micro-tick receipt emitted by `CarriageChannelState`.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CarriageClearingReceipt {
    pub envelope_session_id: [u8; 32], pub unit_kind: u8, pub is_non_royalty: u8,
    pub hop_count: u8, pub flags: u8, pub rln_epoch_slot: u32,
    pub delta_micro_units: u64, pub cumulative_micro_units: u64, pub sequence_nonce: u64,
    pub cleared_epoch: u64, pub hop_amounts: [u64; MAX_RELAY_HOPS],
}

const _: () = {
    assert!(size_of::<QdnfCarriageMicroTick>() == 128 && align_of::<QdnfCarriageMicroTick>() == 8);
    assert!(size_of::<AttentionProof>() == 64 && align_of::<AttentionProof>() == 8);
    assert!(size_of::<CarriageClearingReceipt>() == 136 && align_of::<CarriageClearingReceipt>() == 8);
    assert!(offset_of!(CarriageClearingReceipt, envelope_session_id) == 0 && offset_of!(CarriageClearingReceipt, unit_kind) == 32);
    assert!(offset_of!(CarriageClearingReceipt, is_non_royalty) == 33 && offset_of!(CarriageClearingReceipt, hop_count) == 34);
    assert!(offset_of!(CarriageClearingReceipt, flags) == 35 && offset_of!(CarriageClearingReceipt, rln_epoch_slot) == 36);
    assert!(offset_of!(CarriageClearingReceipt, delta_micro_units) == 40 && offset_of!(CarriageClearingReceipt, cumulative_micro_units) == 48);
    assert!(offset_of!(CarriageClearingReceipt, sequence_nonce) == 56 && offset_of!(CarriageClearingReceipt, cleared_epoch) == 64);
    assert!(offset_of!(CarriageClearingReceipt, hop_amounts) == 72);
};

/// Constructs a MAC-authenticated tick and writes its session-bound post-quantum ZKBoo RLN opening
/// proof directly into `out_opening` without large stack copies.
#[allow(clippy::too_many_arguments)]
pub fn sign_carriage_tick_into(
    session_mac_key: &[u8; 32], session_id: [u8; 32], cumulative_units: u64, nonce: u64,
    unit_kind: CarriageUnitKind, flags: u8, rln_slash_key: u32, rln_slot: u32,
    entity_blinding_salt: &[u8; 32], rln_commitment_salt: [u8; 32], dwell_secs: u32,
    artifact_digest: [u8; 32], issued_epoch: u64, expiry_epoch: u64,
    out_opening: &mut RlnOpeningProof,
) -> Result<(QdnfCarriageMicroTick, AttentionProof), CarriageError> {
    if (flags & !TICK_ALLOWED_FLAGS_MASK) != 0 { return Err(CarriageError::InvalidFlags); }
    if issued_epoch > expiry_epoch { return Err(CarriageError::InvalidEpochWindow); }
    if rln_slash_key == 0 || rln_slash_key >= M31_PRIME { return Err(CarriageError::InvalidRlnSlashKey); }
    let rln_msg = compute_tick_rln_msg_digest(&session_id, cumulative_units, nonce, unit_kind.as_u8(), flags, rln_slot, dwell_secs, &artifact_digest, issued_epoch, expiry_epoch);
    let share = evaluate_rln_share_blinded(rln_slash_key, entity_blinding_salt, rln_slot, &rln_msg)
        .ok_or(CarriageError::InvalidRlnSlashKey)?;
    create_rln_zk_proof_for_session_into(
        rln_slash_key, &share, entity_blinding_salt, &session_id, &rln_commitment_salt, &mut out_opening.zk_proof,
    ).ok_or(CarriageError::InvalidRlnSlashKey)?;
    let proof = AttentionProof { rln_epoch_slot: share.epoch_slot, rln_y_m31: share.y, rln_x_m31: share.x, dwell_duration_secs: dwell_secs, artifact_digest, issued_epoch, expiry_epoch };
    let mut tick = QdnfCarriageMicroTick { envelope_session_id: session_id, cumulative_micro_units: cumulative_units, sequence_nonce: nonce, unit_kind: unit_kind.as_u8(), flags, reserved_pad: [0u8; 14], compact_authenticator: [0u8; 64] };
    tick.seal_mac(session_mac_key, &proof);
    Ok((tick, proof))
}

/// Constructs a MAC-authenticated `QdnfCarriageMicroTick`, `AttentionProof`, and ZKBoo `RlnOpeningProof`.
#[allow(clippy::too_many_arguments)]
pub fn sign_carriage_tick(
    session_mac_key: &[u8; 32], session_id: [u8; 32], cumulative_units: u64, nonce: u64,
    unit_kind: CarriageUnitKind, flags: u8, rln_slash_key: u32, rln_slot: u32,
    entity_blinding_salt: &[u8; 32], rln_commitment_salt: [u8; 32], dwell_secs: u32,
    artifact_digest: [u8; 32], issued_epoch: u64, expiry_epoch: u64,
) -> Result<(QdnfCarriageMicroTick, AttentionProof, RlnOpeningProof), CarriageError> {
    let mut opening = RlnOpeningProof::EMPTY;
    let (tick, proof) = sign_carriage_tick_into(
        session_mac_key, session_id, cumulative_units, nonce, unit_kind, flags, rln_slash_key,
        rln_slot, entity_blinding_salt, rln_commitment_salt, dwell_secs, artifact_digest,
        issued_epoch, expiry_epoch, &mut opening,
    )?;
    Ok((tick, proof, opening))
}

/// Validates unique non-zero relay node IDs and splits `delta_micro_units` with exact conservation.
pub fn split_carriage_delta(delta: u64, hops: &[RelayHop], out: &mut [u64]) -> Result<usize, CarriageError> {
    if hops.is_empty() { return Err(CarriageError::EmptyRelayHops); }
    if hops.len() > MAX_RELAY_HOPS { return Err(CarriageError::TooManyRelayHops); }
    if out.len() < hops.len() { return Err(CarriageError::OutputBufferTooSmall); }
    let mut bps_sum: u32 = 0;
    for i in 0..hops.len() {
        if ct_eq_32(&hops[i].relay_node_id, &[0u8; 32]) { return Err(CarriageError::InvalidRelayNodeId); }
        if hops[i].share_bps == 0 { return Err(CarriageError::ZeroRelayShare); }
        for j in (i + 1)..hops.len() {
            if ct_eq_32(&hops[i].relay_node_id, &hops[j].relay_node_id) { return Err(CarriageError::DuplicateRelayNodeId); }
        }
        bps_sum = bps_sum.checked_add(hops[i].share_bps).ok_or(CarriageError::ArithmeticOverflow)?;
    }
    if bps_sum != BASIS_POINTS_ONE_HUNDRED_PCT { return Err(CarriageError::RelaySplitSumMismatch); }
    let (denom, total, last) = (BASIS_POINTS_ONE_HUNDRED_PCT as u128, delta as u128, hops.len() - 1);
    let mut allocated: u64 = 0;
    for i in 0..last {
        let amt = ((total * (hops[i].share_bps as u128)) / denom) as u64;
        out[i] = amt;
        allocated = allocated.checked_add(amt).ok_or(CarriageError::ArithmeticOverflow)?;
    }
    out[last] = delta.checked_sub(allocated).ok_or(CarriageError::ArithmeticOverflow)?;
    Ok(hops.len())
}

/// Recovers the RLN slashing secret when two conflicting shares share an `epoch_slot`.
#[inline] pub const fn detect_rln_double_spend(s1: &RlnShare, s2: &RlnShare) -> Option<u32> { recover_slash_key(s1, s2) }

/// Zero-heap clearing state machine enforcing anonymous shared-issuer delegations, mandatory
/// ephemeral Schnorr presentation authentication on every tick, ZKBoo RLN slashing, and conservation.
#[derive(Clone)]
pub struct CarriageChannelState {
    envelope_session_id: [u8; 32],
    session_mac_key: [u8; 32],
    pinned_issuer_vk_digest: [u8; 32],
    pinned_session_c0_anchor: [u8; 32],
    ephemeral_session_schnorr_vk: [u8; 32],
    max_session_units: u64,
    last_sequence_nonce: u64,
    last_cumulative_units: u64,
    last_epoch: u64,
    total_ticks_cleared: u64,
    total_non_royalty_units: u64,
    min_dwell_secs: u32,
    attention_cooldown_secs: u64,
    session_auth_expiry: u64,
    session_authorized: u8,
    has_seen_tick: u8,
    closed: u8,
    rln_table: RlnSlotTable,
    recent_attention: AttentionWindow,
}

impl fmt::Debug for CarriageChannelState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CarriageChannelState")
            .field("envelope_session_id", &self.envelope_session_id)
            .field("last_sequence_nonce", &self.last_sequence_nonce)
            .field("last_cumulative_units", &self.last_cumulative_units)
            .field("total_ticks_cleared", &self.total_ticks_cleared)
            .field("rln_slots_recorded", &self.rln_table.len())
            .field("closed", &self.closed)
            .finish_non_exhaustive()
    }
}

impl CarriageChannelState {
    /// Initializes a clearing state pinned to the shared Sanctuary Issuer digest and the
    /// session-re-randomized 32-byte ZKBoo `c0` anchor.
    #[allow(clippy::too_many_arguments)]
    pub const fn new(
        envelope_session_id: [u8; 32], session_mac_key: [u8; 32],
        pinned_issuer_vk_digest: [u8; 32], pinned_session_c0_anchor: [u8; 32],
        max_session_units: u64, min_dwell_secs: u32, attention_cooldown_secs: u64,
    ) -> Self {
        Self {
            envelope_session_id, session_mac_key, pinned_issuer_vk_digest, pinned_session_c0_anchor,
            ephemeral_session_schnorr_vk: [0u8; 32], max_session_units, last_sequence_nonce: 0,
            last_cumulative_units: 0, last_epoch: 0, total_ticks_cleared: 0,
            total_non_royalty_units: 0, min_dwell_secs, attention_cooldown_secs,
            session_auth_expiry: 0, session_authorized: 0, has_seen_tick: 0, closed: 0,
            rln_table: RlnSlotTable::new(), recent_attention: AttentionWindow::new(),
        }
    }
    #[inline] pub const fn total_ticks_cleared(&self) -> u64 { self.total_ticks_cleared }
    #[inline] pub const fn total_non_royalty_units(&self) -> u64 { self.total_non_royalty_units }
    #[inline] pub const fn rln_slots_recorded(&self) -> usize { self.rln_table.len() }
    #[inline] pub const fn is_closed(&self) -> bool { self.closed != 0 }

    /// Verifies and activates an anonymous shared-issuer `ML-DSA-65` session delegation binding
    /// `session_c0_anchor` and an ephemeral Schnorr key with proof-of-possession.
    pub fn authorize_natural_person_session(
        &mut self, presentation: &SessionAttentionPresentation, now_epoch: u64,
    ) -> Result<(), CarriageError> {
        if self.closed != 0 { return Err(CarriageError::ChannelClosed); }
        if now_epoch < self.last_epoch { return Err(CarriageError::ClockRegression); }
        if presentation.issued_epoch > presentation.expiry_epoch { return Err(CarriageError::InvalidEpochWindow); }
        if now_epoch < presentation.issued_epoch { return Err(CarriageError::FutureIssuedEpoch); }
        if now_epoch > presentation.expiry_epoch { return Err(CarriageError::TickExpired); }
        if ct_eq_32(&presentation.session_blinding_nonce, &[0u8; 32]) {
            return Err(CarriageError::InvalidPresentationSignature);
        }
        if !ct_eq_32(&presentation.session_c0_anchor, &self.pinned_session_c0_anchor) {
            return Err(CarriageError::RlnAnchorMismatch);
        }
        if SchnorrVerifyingKey::from_bytes(&presentation.ephemeral_session_schnorr_vk).is_err() {
            return Err(CarriageError::InvalidPresentationSignature);
        }
        let msg = session_pres_digest(
            &self.envelope_session_id,
            &presentation.session_blinding_nonce,
            &presentation.session_c0_anchor,
            &presentation.ephemeral_session_schnorr_vk,
            presentation.issued_epoch,
            presentation.expiry_epoch,
        );
        verify_mldsa_issuer_presentation(
            &self.pinned_issuer_vk_digest, &presentation.issuer_vk_bytes, &msg,
            ATTENTION_SESSION_CTX, &presentation.presentation_sig,
        )?;
        verify_ephemeral_pop(&presentation.ephemeral_session_schnorr_vk, &msg, &presentation.ephemeral_key_pop_sig)?;
        self.ephemeral_session_schnorr_vk = presentation.ephemeral_session_schnorr_vk;
        self.session_auth_expiry = presentation.expiry_epoch;
        self.session_authorized = 1;
        self.last_epoch = now_epoch;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn clear_tick_inner(
        &mut self, envelope: &ScopedVelocityEnvelope, tick: &QdnfCarriageMicroTick,
        proof: &AttentionProof, opening: &RlnOpeningProof, hops: &[RelayHop], now_epoch: u64,
    ) -> Result<CarriageClearingReceipt, CarriageError> {
        if self.closed != 0 { return Err(CarriageError::ChannelClosed); }
        if !ct_eq_32(&tick.envelope_session_id, &self.envelope_session_id)
            || !ct_eq_32(&envelope.envelope_id, &self.envelope_session_id) { return Err(CarriageError::SessionIdMismatch); }
        let kind = CarriageUnitKind::from_u8(tick.unit_kind).ok_or(CarriageError::InvalidUnitKind)?;
        if (tick.flags & !TICK_ALLOWED_FLAGS_MASK) != 0 { return Err(CarriageError::InvalidFlags); }
        if tick.reserved_pad != [0u8; 14] { return Err(CarriageError::NonZeroPadding); }
        if !envelope.is_domain_allowed(kind.required_domain_mask()) { return Err(CarriageError::DomainNotPermitted); }
        if !envelope.is_active_at(now_epoch) { return Err(CarriageError::EnvelopeExpired); }
        if proof.issued_epoch > proof.expiry_epoch { return Err(CarriageError::InvalidEpochWindow); }
        if now_epoch < proof.issued_epoch { return Err(CarriageError::FutureIssuedEpoch); }
        if now_epoch > proof.expiry_epoch { return Err(CarriageError::TickExpired); }
        if self.has_seen_tick != 0 && now_epoch < self.last_epoch { return Err(CarriageError::ClockRegression); }
        if proof.rln_y_m31 >= M31_PRIME { return Err(CarriageError::InvalidRlnFieldElement); }
        let rln_msg = compute_tick_rln_msg_digest(&tick.envelope_session_id, tick.cumulative_micro_units, tick.sequence_nonce, tick.unit_kind, tick.flags, proof.rln_epoch_slot, proof.dwell_duration_secs, &proof.artifact_digest, proof.issued_epoch, proof.expiry_epoch);
        if proof.rln_x_m31 == 0 || proof.rln_x_m31 != digest_to_m31_x(&rln_msg) { return Err(CarriageError::RlnNullifierMismatch); }
        let share = RlnShare { epoch_slot: proof.rln_epoch_slot, x: proof.rln_x_m31, y: proof.rln_y_m31 };
        verify_rln_opening_bound(&self.envelope_session_id, &self.pinned_session_c0_anchor, &share, opening)?;
        let expected_auth = compute_tick_authenticator(&self.session_mac_key, tick, proof);
        if !ct_eq_64(&expected_auth, &tick.compact_authenticator) { return Err(CarriageError::InvalidAuthenticator); }
        // Probe RLN slot table (c1 consistency + slashing) BEFORE NonMonotonicNonce so forked same-nonce spends slash.
        let rln_slot_idx = match self.rln_table.probe(&share, &opening.zk_proof.c1) {
            RlnSlotCheck::Available(idx) => idx,
            RlnSlotCheck::DuplicateNullifier => return Err(CarriageError::DuplicateNullifier),
            RlnSlotCheck::DoubleSpendSlashed { recovered_slash_key } => return Err(CarriageError::RlnDoubleSpendSlashed { recovered_slash_key }),
            RlnSlotCheck::TableFull => return Err(CarriageError::RlnTableFull),
        };
        if self.has_seen_tick != 0 && tick.sequence_nonce <= self.last_sequence_nonce { return Err(CarriageError::NonMonotonicNonce); }
        if tick.cumulative_micro_units < self.last_cumulative_units { return Err(CarriageError::NonMonotonicUnits); }
        let delta = tick.cumulative_micro_units - self.last_cumulative_units;
        if (tick.flags & TICK_FLAG_FINAL_FLUSH) == 0 && delta == 0 { return Err(CarriageError::ZeroDeltaNonFinal); }
        let env_cap = LeU128::from_u64(self.max_session_units);
        let eff_cap = if env_cap.gt(envelope.max_units_per_24h) { envelope.max_units_per_24h } else { env_cap };
        if LeU128::from_u64(tick.cumulative_micro_units).gt(eff_cap) { return Err(CarriageError::VelocityCapExceeded); }
        let is_multi_hop = (tick.flags & TICK_FLAG_MULTI_HOP_SPLIT) != 0;
        if (is_multi_hop && hops.len() < 2) || (!is_multi_hop && hops.len() != 1) { return Err(CarriageError::InvalidMultiHopFlag); }
        let mut hop_amounts = [0u64; MAX_RELAY_HOPS];
        let hop_count = split_carriage_delta(delta, hops, &mut hop_amounts)?;
        let attn_slot_idx = if kind == CarriageUnitKind::VerifiedHumanAttentionCpm {
            if proof.dwell_duration_secs < self.min_dwell_secs { return Err(CarriageError::InsufficientAttentionDwell); }
            match self.recent_attention.probe(&proof.artifact_digest, proof.rln_epoch_slot, proof.rln_x_m31, now_epoch, self.attention_cooldown_secs) {
                AttentionCheck::Available(idx) => Some(idx),
                AttentionCheck::DuplicateArtifact => return Err(CarriageError::DuplicateAttentionBotWash),
                AttentionCheck::DuplicateNullifier => return Err(CarriageError::DuplicateNullifier),
                AttentionCheck::WindowFull => return Err(CarriageError::AttentionRateLimitExceeded),
            }
        } else { None };
        let next_ticks = self.total_ticks_cleared.checked_add(1).ok_or(CarriageError::ArithmeticOverflow)?;
        let next_total = self.total_non_royalty_units.checked_add(delta).ok_or(CarriageError::ArithmeticOverflow)?;
        self.rln_table.commit(rln_slot_idx, &share, opening.zk_proof.c1);
        if let Some(idx) = attn_slot_idx {
            self.recent_attention.commit(idx, proof.artifact_digest, proof.rln_epoch_slot, proof.rln_x_m31, now_epoch);
        }
        self.last_sequence_nonce = tick.sequence_nonce;
        self.last_cumulative_units = tick.cumulative_micro_units;
        self.last_epoch = now_epoch;
        self.total_ticks_cleared = next_ticks;
        self.total_non_royalty_units = next_total;
        self.has_seen_tick = 1;
        if (tick.flags & TICK_FLAG_FINAL_FLUSH) != 0 { self.closed = 1; }
        Ok(CarriageClearingReceipt {
            envelope_session_id: tick.envelope_session_id, unit_kind: tick.unit_kind,
            is_non_royalty: u8::from(kind.is_non_royalty()), hop_count: hop_count as u8, flags: tick.flags,
            rln_epoch_slot: proof.rln_epoch_slot, delta_micro_units: delta,
            cumulative_micro_units: tick.cumulative_micro_units, sequence_nonce: tick.sequence_nonce,
            cleared_epoch: now_epoch, hop_amounts,
        })
    }

    /// Clears a tick requiring an authenticated per-tick `BlindedAttentionPresentation` signature.
    pub fn clear_tick(
        &mut self, envelope: &ScopedVelocityEnvelope, tick: &QdnfCarriageMicroTick,
        proof: &AttentionProof, presentation: &BlindedAttentionPresentation,
        hops: &[RelayHop], now_epoch: u64,
    ) -> Result<CarriageClearingReceipt, CarriageError> {
        self.clear_tick_with_presentation(envelope, tick, proof, presentation, hops, now_epoch)
    }

    /// Clears a tick accompanied by an unlinkable per-tick ephemeral Schnorr presentation.
    pub fn clear_tick_with_presentation(
        &mut self, envelope: &ScopedVelocityEnvelope, tick: &QdnfCarriageMicroTick,
        proof: &AttentionProof, presentation: &BlindedAttentionPresentation,
        hops: &[RelayHop], now_epoch: u64,
    ) -> Result<CarriageClearingReceipt, CarriageError> {
        if self.closed != 0 { return Err(CarriageError::ChannelClosed); }
        if self.session_authorized == 0 || now_epoch > self.session_auth_expiry {
            return Err(CarriageError::SessionNotAuthorized);
        }
        verify_ephemeral_schnorr_presentation(&self.ephemeral_session_schnorr_vk, tick, proof, presentation)?;
        self.clear_tick_inner(envelope, tick, proof, &presentation.opening, hops, now_epoch)
    }
}

#[cfg(test)]
mod tests {
    extern crate std;
    use super::*;
    use std::boxed::Box;
    use ml_dsa::{ExpandedSigningKey, MlDsa65};
    use qualia_vault::{
        encode_mldsa65_vk, SchnorrSigningKey, VaultBranch, VaultMasterSeed, DOMAIN_MASK_CARRIAGE,
        DOMAIN_MASK_CPC_CPM_MEDIA, RLN_ZK_PROOF_LEN,
    };

    fn fixture() -> (ScopedVelocityEnvelope, [u8; 32], u32, [u8; 32], ExpandedSigningKey<MlDsa65>, SchnorrSigningKey, [u8; 32], [RelayHop; 3]) {
        let seed = VaultMasterSeed::from_bytes([0x42u8; 32]);
        let mac_key = seed.derive_bytes::<32>(VaultBranch::CarriageAndMedia, 1, b"mac").unwrap();
        let slash_key = seed.derive_rln_slash_key(VaultBranch::CarriageAndMedia, 1, b"rln").unwrap();
        let (issuer_sk, issuer_vk) = seed.derive_mldsa65_keypair(VaultBranch::CarriageAndMedia, 2, b"sanctuary-issuer");
        let eph_sk = seed.derive_schnorr_key(VaultBranch::CarriageAndMedia, 3, b"eph-session");
        let env = ScopedVelocityEnvelope {
            envelope_id: [0x10u8; 32], entity_class_commitment: [0x20u8; 32],
            allowed_domain_mask: DOMAIN_MASK_CARRIAGE | DOMAIN_MASK_CPC_CPM_MEDIA,
            max_units_per_24h: LeU128::from_u64(5_000_000), expiry_epoch: 1_000_000,
            authority_tree_proof_root: [0x30u8; 32],
        };
        let hops = [
            RelayHop { relay_node_id: [0x01u8; 32], share_bps: 5_000 },
            RelayHop { relay_node_id: [0x02u8; 32], share_bps: 3_000 },
            RelayHop { relay_node_id: [0x03u8; 32], share_bps: 2_000 },
        ];
        (env, mac_key, slash_key, [0x99u8; 32], issuer_sk, eph_sk, issuer_vk_digest(&encode_mldsa65_vk(&issuer_vk)), hops)
    }

    #[test]
    fn verifies_anonymous_issuer_zk_presentation_unlinkability_and_slashes() {
        std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let (env, mac_key, slash_key, salt, issuer_sk, eph_sk, issuer_dig, hops) = fixture();
            let eph_sk_b = VaultMasterSeed::from_bytes([0x43u8; 32]).derive_schnorr_key(VaultBranch::CarriageAndMedia, 4, b"eph-b");
            let req_a = prepare_session_commitment(slash_key, &salt, &env.envelope_id, &eph_sk, 1_000, 2_000).unwrap();
            let req_b = prepare_session_commitment(slash_key, &salt, &[0x11u8; 32], &eph_sk_b, 1_000, 2_000).unwrap();
            let mut bad_req_pop = req_a; bad_req_pop.ephemeral_key_pop_sig[0] ^= 1;
            assert_eq!(issue_session_delegation(&issuer_sk, &env.envelope_id, &bad_req_pop), Err(CarriageError::InvalidPresentationSignature));
            let mut bad_req_anchor = req_a; bad_req_anchor.session_c0_anchor[0] ^= 1;
            assert_eq!(issue_session_delegation(&issuer_sk, &env.envelope_id, &bad_req_anchor), Err(CarriageError::InvalidPresentationSignature));
            let sess_a = issue_session_delegation(&issuer_sk, &env.envelope_id, &req_a).unwrap();
            let sess_b = issue_session_delegation(&issuer_sk, &[0x11u8; 32], &req_b).unwrap();
            // Same natural person across distinct sessions shares only the issuer VK; anchors & ephemeral keys are unlinkable.
            assert_eq!(sess_a.issuer_vk_bytes, sess_b.issuer_vk_bytes);
            assert_ne!(sess_a.session_c0_anchor, sess_b.session_c0_anchor);
            assert_ne!(sess_a.ephemeral_session_schnorr_vk, sess_b.ephemeral_session_schnorr_vk);

            let anchor = compute_rln_session_c0_anchor(slash_key, &salt, &env.envelope_id).unwrap();
            let mut st = Box::new(CarriageChannelState::new(env.envelope_id, mac_key, issuer_dig, anchor, 5_000_000, DEFAULT_MIN_ATTENTION_DWELL_SECS, DEFAULT_ATTENTION_COOLDOWN_SECS));
            let mut pres1 = Box::new(BlindedAttentionPresentation::EMPTY);
            let (t1, p1) = sign_carriage_tick_into(&mac_key, env.envelope_id, 100, 1, CarriageUnitKind::VerifiedHumanAttentionCpm, 0, slash_key, 7, &salt, [0x51; 32], 12, [0xAA; 32], 1_000, 1_100, &mut pres1.opening).unwrap();
            sign_attention_presentation_into(&eph_sk, &t1, &p1, [0xD1; 32], &mut pres1).unwrap();
            assert_eq!(size_of::<BlindedAttentionPresentation>(), 96 + RLN_ZK_PROOF_LEN);
            assert_eq!(st.clear_tick(&env, &t1, &p1, &pres1, &hops[..1], 1_010), Err(CarriageError::SessionNotAuthorized));

            let (eve_sk, _) = VaultMasterSeed::from_bytes([0xFE; 32]).derive_mldsa65_keypair(VaultBranch::CarriageAndMedia, 9, b"eve");
            let eve_req = prepare_session_commitment_with_nonce(slash_key, &salt, &env.envelope_id, &eph_sk, [0x73; 32], 1_000, 2_000).unwrap();
            let eve_sess = issue_session_delegation(&eve_sk, &env.envelope_id, &eve_req).unwrap();
            assert_eq!(st.authorize_natural_person_session(&eve_sess, 1_005), Err(CarriageError::UnpinnedIssuerKey));
            let mut bad_pop = sess_a.clone(); bad_pop.ephemeral_key_pop_sig[0] ^= 1;
            assert_eq!(st.authorize_natural_person_session(&bad_pop, 1_005), Err(CarriageError::InvalidPresentationSignature));
            st.authorize_natural_person_session(&sess_a, 1_005).unwrap();
            assert_eq!(st.authorize_natural_person_session(&sess_a, 1_004), Err(CarriageError::ClockRegression));

            let copy_pres = |src: &BlindedAttentionPresentation| -> Box<BlindedAttentionPresentation> {
                let mut dst = Box::new(BlindedAttentionPresentation::EMPTY);
                dst.ephemeral_session_schnorr_sig = src.ephemeral_session_schnorr_sig; dst.tick_blinding_nonce = src.tick_blinding_nonce;
                dst.opening.zk_proof.c0 = src.opening.zk_proof.c0; dst.opening.zk_proof.c1 = src.opening.zk_proof.c1;
                dst.opening.zk_proof.challenge_digest = src.opening.zk_proof.challenge_digest;
                dst.opening.zk_proof.rounds.copy_from_slice(&src.opening.zk_proof.rounds); dst
            };
            let mut bad_sig = copy_pres(&pres1); bad_sig.ephemeral_session_schnorr_sig[0] ^= 1;
            assert_eq!(st.clear_tick_with_presentation(&env, &t1, &p1, &bad_sig, &hops[..1], 1_010), Err(CarriageError::InvalidPresentationSignature));
            let mut bad_open = copy_pres(&pres1); bad_open.opening.zk_proof.c1[1] ^= 1;
            assert_eq!(st.clear_tick_with_presentation(&env, &t1, &p1, &bad_open, &hops[..1], 1_010), Err(CarriageError::InvalidPresentationSignature));
            sign_attention_presentation_into(&eph_sk, &t1, &p1, [0xD9; 32], &mut bad_open).unwrap();
            assert_eq!(st.clear_tick_with_presentation(&env, &t1, &p1, &bad_open, &hops[..1], 1_010), Err(CarriageError::RlnCommitmentInvalid));
            let single_hop = [RelayHop { relay_node_id: [0x01; 32], share_bps: 10_000 }];
            assert_eq!(st.clear_tick_with_presentation(&env, &t1, &p1, &pres1, &single_hop, 1_010).unwrap().is_non_royalty, 1);

            let mut pres_z = Box::new(BlindedAttentionPresentation::EMPTY);
            let (t_zero, p_zero) = sign_carriage_tick_into(&mac_key, env.envelope_id, 100, 2, CarriageUnitKind::PerMiBCarriage, 0, slash_key, 8, &salt, [0x52; 32], 0, [0xBB; 32], 1_020, 1_120, &mut pres_z.opening).unwrap();
            sign_attention_presentation_into(&eph_sk, &t_zero, &p_zero, [0xD2; 32], &mut pres_z).unwrap();
            assert_eq!(st.clear_tick(&env, &t_zero, &p_zero, &pres_z, &single_hop, 1_020), Err(CarriageError::ZeroDeltaNonFinal));

            // Same-nonce double-spend reusing RLN slot 7 MUST slash before NonMonotonicNonce!
            let mut pres_ds = Box::new(BlindedAttentionPresentation::EMPTY);
            let (t_ds, p_ds) = sign_carriage_tick_into(&mac_key, env.envelope_id, 250, 1, CarriageUnitKind::PerMiBCarriage, 0, slash_key, 7, &salt, [0x53; 32], 0, [0xCC; 32], 1_020, 1_120, &mut pres_ds.opening).unwrap();
            sign_attention_presentation_into(&eph_sk, &t_ds, &p_ds, [0xD3; 32], &mut pres_ds).unwrap();
            assert_eq!(st.clear_tick_with_presentation(&env, &t_ds, &p_ds, &pres_ds, &single_hop, 1_020), Err(CarriageError::RlnDoubleSpendSlashed { recovered_slash_key: Some(slash_key) }));

            let share_eq = RlnShare { epoch_slot: 7, x: p_ds.rln_x_m31, y: p_ds.rln_y_m31 };
            let mut wrong_c1 = pres1.opening.zk_proof.c1; wrong_c1[1] ^= 0x01;
            assert_eq!(st.rln_table.probe(&share_eq, &wrong_c1), RlnSlotCheck::DoubleSpendSlashed { recovered_slash_key: None });
        }).unwrap().join().unwrap();
    }

    #[test]
    fn ten_thousand_tick_unique_rln_conservation_and_closed_reauth_test() {
        std::thread::Builder::new().stack_size(8 * 1024 * 1024).spawn(|| {
            let (env, mac_key, slash_key, salt, issuer_sk, eph_sk, issuer_dig, hops) = fixture();
            let anchor = compute_rln_session_c0_anchor(slash_key, &salt, &env.envelope_id).unwrap();
            let mut st = Box::new(CarriageChannelState::new(env.envelope_id, mac_key, issuer_dig, anchor, 5_000_000, DEFAULT_MIN_ATTENTION_DWELL_SECS, DEFAULT_ATTENTION_COOLDOWN_SECS));
            let req = prepare_session_commitment(slash_key, &salt, &env.envelope_id, &eph_sk, 10_000, 900_000).unwrap();
            let sess = issue_session_delegation(&issuer_sk, &env.envelope_id, &req).unwrap();
            st.authorize_natural_person_session(&sess, 10_000).unwrap();
            let (mut relay_totals, mut cum, mut epoch) = ([0u64; 3], 0u64, 10_000u64);
            let mut pres = Box::new(BlindedAttentionPresentation::EMPTY);
            for seq in 1u64..=10_000 {
                let delta = 17 + (seq % 13); cum += delta;
                let kind = match seq % 3 {
                    0 => CarriageUnitKind::VerifiedHumanAttentionCpm,
                    1 => CarriageUnitKind::PerMiBCarriage,
                    _ => CarriageUnitKind::SparqlComputeTick,
                };
                let flags = if seq == 10_000 { TICK_FLAG_MULTI_HOP_SPLIT | TICK_FLAG_FINAL_FLUSH } else { TICK_FLAG_MULTI_HOP_SPLIT };
                let mut art = [0u8; 32]; art[..8].copy_from_slice(&seq.to_le_bytes());
                epoch += if kind == CarriageUnitKind::VerifiedHumanAttentionCpm { 1 } else { 0 };
                let (t, p) = sign_carriage_tick_into(&mac_key, env.envelope_id, cum, seq, kind, flags, slash_key, seq as u32, &salt, art, if kind == CarriageUnitKind::VerifiedHumanAttentionCpm { 10 } else { 0 }, art, epoch, epoch + 100, &mut pres.opening).unwrap();
                sign_attention_presentation_into(&eph_sk, &t, &p, art, &mut pres).unwrap();
                let r = st.clear_tick(&env, &t, &p, &pres, &hops, epoch + 1).unwrap();
                assert_eq!(r.hop_amounts[..r.hop_count as usize].iter().sum::<u64>(), delta);
                for i in 0..3 { relay_totals[i] += r.hop_amounts[i]; }
            }
            assert_eq!((st.total_ticks_cleared(), st.rln_slots_recorded(), st.total_non_royalty_units()), (10_000, 10_000, cum));
            assert_eq!(relay_totals[0] + relay_totals[1] + relay_totals[2], cum);
            assert!(st.is_closed());
            assert_eq!(st.authorize_natural_person_session(&sess, epoch + 2), Err(CarriageError::ChannelClosed));
        }).unwrap().join().unwrap();
    }
}
