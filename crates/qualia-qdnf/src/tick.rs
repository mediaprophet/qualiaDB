// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Canonical 128-byte `QdnfCarriageMicroTick`, `AttentionProof`, and keyed `BLAKE3-XOF` MAC.

use core::mem::{align_of, offset_of, size_of};
use qualia_vault::{
    ct_eq_32, ct_eq_64, LeU128, ScopedVelocityEnvelope, DOMAIN_MASK_CARRIAGE,
    DOMAIN_MASK_CPC_CPM_MEDIA,
};

/// Wire discriminant for per-MiB packet carriage metering ticks.
pub const QDNF_CARRIAGE_UNIT_PER_MIB: u8 = 0x01;
/// Wire discriminant for verified human-attention CPC/CPM ticks.
pub const QDNF_CARRIAGE_UNIT_ATTENTION_CPM: u8 = 0x02;
/// Wire discriminant for SPARQL/query compute carriage ticks.
pub const QDNF_CARRIAGE_UNIT_SPARQL_TICK: u8 = 0x03;

/// Tick flag marking the final flush closing the carriage channel session.
pub const QDNF_TICK_FLAG_FINAL_FLUSH: u8 = 1 << 0;
/// Tick flag marking sponsor-subsidized commons media or carriage delivery.
pub const QDNF_TICK_FLAG_SPONSOR_SUBSIDIZED: u8 = 1 << 1;
/// Tick flag marking a multi-hop relay split across two or more distinct relays.
pub const QDNF_TICK_FLAG_MULTI_HOP_SPLIT: u8 = 1 << 2;
/// Bitmask of all valid `QdnfCarriageMicroTick.flags` bits.
pub const QDNF_TICK_ALLOWED_FLAGS_MASK: u8 =
    QDNF_TICK_FLAG_FINAL_FLUSH | QDNF_TICK_FLAG_SPONSOR_SUBSIDIZED | QDNF_TICK_FLAG_MULTI_HOP_SPLIT;

/// All carriage, compute, and verified human-attention ticks receive non-royalty treatment.
pub const CARRIAGE_IS_NON_ROYALTY: bool = true;

/// Domain-separated context for the canonical 64-byte keyed `BLAKE3-XOF` micro-tick MAC.
pub const QDNF_TICK_MAC_CTX: &[u8] = b"qualia-carriage/micro-tick-mac/v1\0";
/// Domain-separated context for the RLN message digest mapped into `M31`.
pub const QDNF_RLN_MSG_CTX: &[u8] = b"qualia-carriage/rln-msg/v1\0";

/// Errors returned by canonical micro-tick verification and progression checks.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum QdnfTickError {
    NonZeroPadding,
    InvalidUnitKind(u8),
    InvalidFlags(u8),
    InvalidMac,
    SessionMismatch,
    DomainNotPermitted,
    EnvelopeExpired,
    InvalidEpochWindow,
    TickNotActiveAtEpoch,
    ChannelAlreadyClosed,
    NonMonotonicNonce,
    NonMonotonicUnits,
    ZeroDeltaNonFinal,
    VelocityCapExceeded,
}

/// Discriminant for `QdnfCarriageMicroTick.unit_kind` (non-royalty carriage classifications).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CarriageUnitKind {
    PerMiBCarriage = 0x01,
    VerifiedHumanAttentionCpm = 0x02,
    SparqlComputeTick = 0x03,
}

impl CarriageUnitKind {
    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            QDNF_CARRIAGE_UNIT_PER_MIB => Some(Self::PerMiBCarriage),
            QDNF_CARRIAGE_UNIT_ATTENTION_CPM => Some(Self::VerifiedHumanAttentionCpm),
            QDNF_CARRIAGE_UNIT_SPARQL_TICK => Some(Self::SparqlComputeTick),
            _ => None,
        }
    }

    #[inline]
    pub const fn required_domain_mask(self) -> u64 {
        match self {
            Self::PerMiBCarriage | Self::SparqlComputeTick => DOMAIN_MASK_CARRIAGE,
            Self::VerifiedHumanAttentionCpm => DOMAIN_MASK_CPC_CPM_MEDIA,
        }
    }

    #[inline]
    pub const fn is_non_royalty(self) -> bool {
        CARRIAGE_IS_NON_ROYALTY
    }

    #[inline]
    pub const fn tax_treatment(self) -> CarriageTaxTreatment {
        match self {
            Self::PerMiBCarriage => CarriageTaxTreatment::NonRoyaltyPacketCarriage,
            Self::VerifiedHumanAttentionCpm => CarriageTaxTreatment::NonRoyaltyMediaAttention,
            Self::SparqlComputeTick => CarriageTaxTreatment::NonRoyaltyComputeCarriage,
        }
    }
}

/// Non-royalty fiscal classification attached to every cleared carriage/attention receipt.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CarriageTaxTreatment {
    NonRoyaltyPacketCarriage = 0x01,
    NonRoyaltyMediaAttention = 0x02,
    NonRoyaltyComputeCarriage = 0x03,
}

/// Canonical 64-byte RLN nullifier, dwell, artifact, and epoch validity proof bound to a micro-tick.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AttentionProof {
    pub rln_epoch_slot: u32,
    pub rln_y_m31: u32,
    pub rln_x_m31: u32,
    pub dwell_duration_secs: u32,
    pub artifact_digest: [u8; 32],
    pub issued_epoch: u64,
    pub expiry_epoch: u64,
}

/// Canonical 128-byte zero-surveillance QDNF carriage and CPC/CPM micro-payment wire tick.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct QdnfCarriageMicroTick {
    pub envelope_session_id: [u8; 32],
    pub cumulative_micro_units: u64,
    pub sequence_nonce: u64,
    pub unit_kind: u8,
    pub flags: u8,
    pub reserved_pad: [u8; 14],
    pub compact_authenticator: [u8; 64],
}

const _: () = {
    assert!(size_of::<QdnfCarriageMicroTick>() == 128);
    assert!(align_of::<QdnfCarriageMicroTick>() == 8);
    assert!(offset_of!(QdnfCarriageMicroTick, envelope_session_id) == 0);
    assert!(offset_of!(QdnfCarriageMicroTick, cumulative_micro_units) == 32);
    assert!(offset_of!(QdnfCarriageMicroTick, sequence_nonce) == 40);
    assert!(offset_of!(QdnfCarriageMicroTick, unit_kind) == 48);
    assert!(offset_of!(QdnfCarriageMicroTick, flags) == 49);
    assert!(offset_of!(QdnfCarriageMicroTick, reserved_pad) == 50);
    assert!(offset_of!(QdnfCarriageMicroTick, compact_authenticator) == 64);

    assert!(size_of::<AttentionProof>() == 64);
    assert!(align_of::<AttentionProof>() == 8);
    assert!(offset_of!(AttentionProof, rln_epoch_slot) == 0);
    assert!(offset_of!(AttentionProof, rln_y_m31) == 4);
    assert!(offset_of!(AttentionProof, rln_x_m31) == 8);
    assert!(offset_of!(AttentionProof, dwell_duration_secs) == 12);
    assert!(offset_of!(AttentionProof, artifact_digest) == 16);
    assert!(offset_of!(AttentionProof, issued_epoch) == 48);
    assert!(offset_of!(AttentionProof, expiry_epoch) == 56);
};

/// Computes the canonical `BLAKE3` digest mapped into the RLN `M31` `x` coordinate.
#[allow(clippy::too_many_arguments)]
pub fn compute_tick_rln_msg_digest(
    session_id: &[u8; 32],
    cumulative_units: u64,
    nonce: u64,
    unit_kind: u8,
    flags: u8,
    rln_slot: u32,
    dwell_secs: u32,
    artifact_digest: &[u8; 32],
    issued: u64,
    expiry: u64,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(QDNF_RLN_MSG_CTX);
    h.update(session_id);
    h.update(&cumulative_units.to_le_bytes());
    h.update(&nonce.to_le_bytes());
    h.update(&[unit_kind, flags]);
    h.update(&rln_slot.to_le_bytes());
    h.update(&dwell_secs.to_le_bytes());
    h.update(artifact_digest);
    h.update(&issued.to_le_bytes());
    h.update(&expiry.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Computes the canonical 64-byte keyed `BLAKE3-XOF` MAC binding every tick and `AttentionProof` field.
pub fn compute_tick_authenticator(
    session_mac_key: &[u8; 32],
    tick: &QdnfCarriageMicroTick,
    proof: &AttentionProof,
) -> [u8; 64] {
    let mut h = blake3::Hasher::new_keyed(session_mac_key);
    h.update(QDNF_TICK_MAC_CTX);
    h.update(&tick.envelope_session_id);
    h.update(&tick.cumulative_micro_units.to_le_bytes());
    h.update(&tick.sequence_nonce.to_le_bytes());
    h.update(&[tick.unit_kind, tick.flags]);
    h.update(&tick.reserved_pad);
    h.update(&proof.rln_epoch_slot.to_le_bytes());
    h.update(&proof.rln_y_m31.to_le_bytes());
    h.update(&proof.rln_x_m31.to_le_bytes());
    h.update(&proof.dwell_duration_secs.to_le_bytes());
    h.update(&proof.artifact_digest);
    h.update(&proof.issued_epoch.to_le_bytes());
    h.update(&proof.expiry_epoch.to_le_bytes());
    let mut out = [0u8; 64];
    h.finalize_xof().fill(&mut out);
    out
}

impl QdnfCarriageMicroTick {
    /// Computes the canonical 64-byte keyed `BLAKE3-XOF` MAC covering all tick and proof fields.
    #[inline]
    pub fn compute_mac(&self, session_key: &[u8; 32], proof: &AttentionProof) -> [u8; 64] {
        compute_tick_authenticator(session_key, self, proof)
    }

    /// Seals `compact_authenticator` with the canonical 64-byte keyed `BLAKE3-XOF` MAC.
    #[inline]
    pub fn seal_mac(&mut self, session_key: &[u8; 32], proof: &AttentionProof) {
        self.compact_authenticator = self.compute_mac(session_key, proof);
    }

    /// Verifies `compact_authenticator` in constant time against all tick and proof fields.
    #[inline]
    pub fn verify_mac(&self, session_key: &[u8; 32], proof: &AttentionProof) -> bool {
        let expected = self.compute_mac(session_key, proof);
        ct_eq_64(&self.compact_authenticator, &expected)
    }

    fn validate_self(
        &self,
        proof: &AttentionProof,
        session_key: &[u8; 32],
    ) -> Result<CarriageUnitKind, QdnfTickError> {
        if self.reserved_pad != [0u8; 14] {
            return Err(QdnfTickError::NonZeroPadding);
        }
        let kind =
            CarriageUnitKind::from_u8(self.unit_kind).ok_or(QdnfTickError::InvalidUnitKind(self.unit_kind))?;
        if (self.flags & !QDNF_TICK_ALLOWED_FLAGS_MASK) != 0 {
            return Err(QdnfTickError::InvalidFlags(self.flags));
        }
        if proof.issued_epoch > proof.expiry_epoch {
            return Err(QdnfTickError::InvalidEpochWindow);
        }
        if !self.verify_mac(session_key, proof) {
            return Err(QdnfTickError::InvalidMac);
        }
        Ok(kind)
    }

    /// Verifies full progression from `prev` to `next` under `session_key` and `envelope`.
    ///
    /// Enforces allowed `flags` mask, zero `reserved_pad`, valid `unit_kind`, MAC validity on both
    /// `prev` and `next`, closed-channel guard, monotonic nonce/units, `delta > 0` on non-final
    /// ticks, `ScopedVelocityEnvelope` domain/cap/expiry, and active `next_proof` epoch window.
    pub fn verify_progression(
        prev: &Self,
        prev_proof: &AttentionProof,
        next: &Self,
        next_proof: &AttentionProof,
        session_key: &[u8; 32],
        envelope: &ScopedVelocityEnvelope,
        now_epoch: u64,
    ) -> Result<u64, QdnfTickError> {
        let _prev_kind = prev.validate_self(prev_proof, session_key)?;
        let next_kind = next.validate_self(next_proof, session_key)?;
        if (prev.flags & QDNF_TICK_FLAG_FINAL_FLUSH) != 0 {
            return Err(QdnfTickError::ChannelAlreadyClosed);
        }
        if !ct_eq_32(&prev.envelope_session_id, &next.envelope_session_id)
            || !ct_eq_32(&next.envelope_session_id, &envelope.envelope_id)
        {
            return Err(QdnfTickError::SessionMismatch);
        }
        if !envelope.is_domain_allowed(next_kind.required_domain_mask()) {
            return Err(QdnfTickError::DomainNotPermitted);
        }
        if !envelope.is_active_at(now_epoch) {
            return Err(QdnfTickError::EnvelopeExpired);
        }
        if now_epoch < next_proof.issued_epoch || now_epoch > next_proof.expiry_epoch {
            return Err(QdnfTickError::TickNotActiveAtEpoch);
        }
        if next.sequence_nonce <= prev.sequence_nonce {
            return Err(QdnfTickError::NonMonotonicNonce);
        }
        if next.cumulative_micro_units < prev.cumulative_micro_units {
            return Err(QdnfTickError::NonMonotonicUnits);
        }
        let delta = next.cumulative_micro_units - prev.cumulative_micro_units;
        if (next.flags & QDNF_TICK_FLAG_FINAL_FLUSH) == 0 && delta == 0 {
            return Err(QdnfTickError::ZeroDeltaNonFinal);
        }
        if LeU128::from_u64(next.cumulative_micro_units).gt(envelope.max_units_per_24h) {
            return Err(QdnfTickError::VelocityCapExceeded);
        }
        Ok(delta)
    }
}
