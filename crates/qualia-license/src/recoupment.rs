// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Finite recoupment caps, 70/20/10 splits, delta vertices, and scalable per-channel tracking.

#[cfg(feature = "alloc")]
use alloc::vec::Vec;
use core::mem::{align_of, offset_of, size_of};
use k256::schnorr::VerifyingKey as SchnorrVerifyingKey;
use ml_dsa::{MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_vault::{
    compute_70_20_10_split_u128, ct_eq_32, verify_hybrid_voucher, HybridChannelVoucher, LeU128,
    ScopedVelocityEnvelope, DOMAIN_MASK_SOFTWARE_METERING,
};

use crate::quorum_cert::{
    bind_envelope_and_artifact, verify_threshold_certificate, vertex_subject_digest,
    ThresholdRecoupmentCertificate,
};
use crate::{LicenseError, LicenseProfile, RuntimeLicensePhase};

pub const HEALTH_COMMONS_MAX_PHARMA_FEE_BPS: u32 = 500;
pub const SPLIT_PRIMARY_OR_WET_LAB_BPS: u32 = 7_000;
pub const SPLIT_CORE_OR_UPSTREAM_SOLVER_BPS: u32 = 2_000;
pub const SPLIT_COOP_OR_HEALTH_RESERVE_BPS: u32 = 1_000;
pub const MAX_TRACKED_CHANNELS: usize = 1_024;
pub const ROLLING_WINDOW_24H_SECS: u64 = 86_400;
/// Maximum allowed finality epoch skew above the delta vertex epoch.
pub const MAX_CERT_EPOCH_SKEW: u64 = 300;

/// 64-byte deterministic 70/20/10 recoupment distribution (`align(8)`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RecoupmentSplit {
    pub gross_units: LeU128,
    pub primary_or_wet_lab_units: LeU128,
    pub core_deps_or_upstream_solver_units: LeU128,
    pub coop_or_community_health_reserve_units: LeU128,
}

#[inline]
pub fn compute_recoupment_splits(gross_units: LeU128) -> Result<RecoupmentSplit, LicenseError> {
    let (primary, core, coop) =
        compute_70_20_10_split_u128(gross_units).ok_or(LicenseError::ArithmeticOverflow)?;
    Ok(RecoupmentSplit {
        gross_units,
        primary_or_wet_lab_units: primary,
        core_deps_or_upstream_solver_units: core,
        coop_or_community_health_reserve_units: coop,
    })
}

pub fn compute_health_commons_pharma_fee(
    gross_pharma_proceeds: LeU128,
    fee_bps: u32,
) -> Result<RecoupmentSplit, LicenseError> {
    if fee_bps > HEALTH_COMMONS_MAX_PHARMA_FEE_BPS {
        return Err(LicenseError::ExcessivePharmaFeeBps);
    }
    compute_recoupment_splits(
        gross_pharma_proceeds
            .mul_bps_round_half_up(fee_bps)
            .ok_or(LicenseError::ArithmeticOverflow)?,
    )
}

/// 96-byte finite recoupment ceiling descriptor (`align(8)`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RecoupmentCap {
    pub artifact_merkle_root: [u8; 32],
    pub policy_digest: [u8; 32],
    pub cap_micro_units: LeU128,
    pub max_pharma_fee_bps: u32,
    pub profile: u8,
    pub perpetual_fees_prohibited: u8,
    pub _reserved_pad: [u8; 10],
}

/// 160-byte `qualia-snow` recoupment flush vertex (`align(8)`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RecoupmentDeltaVertex {
    pub vertex_id: [u8; 32],
    pub artifact_merkle_root: [u8; 32],
    pub channel_id: [u8; 32],
    pub voucher_digest: [u8; 32],
    pub delta_micro_units: LeU128,
    pub sequence_nonce: u64,
    pub epoch: u64,
}

impl RecoupmentDeltaVertex {
    pub fn compute_vertex_id(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia-license/recoupment-delta-vertex/v1\0");
        for bytes in [
            &self.artifact_merkle_root[..],
            &self.channel_id,
            &self.voucher_digest,
            &self.delta_micro_units.0,
            &self.sequence_nonce.to_le_bytes(),
            &self.epoch.to_le_bytes(),
        ] {
            h.update(bytes);
        }
        *h.finalize().as_bytes()
    }

    pub fn new(
        artifact_merkle_root: [u8; 32],
        channel_id: [u8; 32],
        voucher_digest: [u8; 32],
        delta_micro_units: LeU128,
        sequence_nonce: u64,
        epoch: u64,
    ) -> Self {
        let mut v = Self {
            vertex_id: [0u8; 32],
            artifact_merkle_root,
            channel_id,
            voucher_digest,
            delta_micro_units,
            sequence_nonce,
            epoch,
        };
        v.vertex_id = v.compute_vertex_id();
        v
    }
}

/// 120-byte high-water channel replay and 24h velocity record (`align(8)`).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct ChannelHighWater {
    pub channel_id: [u8; 32],
    pub last_vertex_id: [u8; 32],
    pub last_nonce: u64,
    pub window_start_epoch: u64,
    pub last_epoch: u64,
    pub last_cumulative_units: LeU128,
    pub window_24h_units: LeU128,
}

impl ChannelHighWater {
    pub const EMPTY: Self = Self {
        channel_id: [0u8; 32],
        last_vertex_id: [0u8; 32],
        last_nonce: 0,
        window_start_epoch: 0,
        last_epoch: 0,
        last_cumulative_units: LeU128::ZERO,
        window_24h_units: LeU128::ZERO,
    };
}

/// Validates `RecoupmentCap` padding, profile discriminant, cap, perpetual-fee ban, and pharma bps.
pub fn validate_recoupment_cap(cap: &RecoupmentCap) -> Result<LicenseProfile, LicenseError> {
    if cap._reserved_pad != [0u8; 10] {
        return Err(LicenseError::NonZeroPadding);
    }
    let profile = LicenseProfile::from_u8(cap.profile).ok_or(LicenseError::InvalidProfile)?;
    if ct_eq_32(&cap.artifact_merkle_root, &[0u8; 32]) || ct_eq_32(&cap.policy_digest, &[0u8; 32]) {
        return Err(LicenseError::InvalidArtifactOrPolicy);
    }
    if !cap.cap_micro_units.gt(LeU128::ZERO) {
        return Err(LicenseError::ZeroRecoupmentCap);
    }
    if cap.perpetual_fees_prohibited != 1 {
        return Err(LicenseError::PerpetualFeesProhibited);
    }
    if profile == LicenseProfile::HealthCommonsOpenMedicine
        && cap.max_pharma_fee_bps > HEALTH_COMMONS_MAX_PHARMA_FEE_BPS
    {
        return Err(LicenseError::ExcessivePharmaFeeBps);
    }
    Ok(profile)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn check_and_next_channel_state(
    existing: Option<&ChannelHighWater>,
    channel_id: &[u8; 32],
    vertex_id: &[u8; 32],
    sequence_nonce: u64,
    cumulative_units: LeU128,
    expected_delta: LeU128,
    epoch: u64,
    max_units_per_24h: LeU128,
) -> Result<ChannelHighWater, LicenseError> {
    if !expected_delta.gt(LeU128::ZERO) {
        return Err(LicenseError::ZeroDeltaUnits);
    }
    let (prev_cum, window_start, window_units) = match existing {
        Some(prev) => {
            if ct_eq_32(&prev.last_vertex_id, vertex_id) {
                return Err(LicenseError::DuplicateVertexId);
            }
            if sequence_nonce <= prev.last_nonce {
                return Err(LicenseError::NonMonotonicSequenceNonce);
            }
            if epoch < prev.window_start_epoch || epoch < prev.last_epoch {
                return Err(LicenseError::NonMonotonicEpoch);
            }
            let (ws, wu) = if epoch - prev.window_start_epoch < ROLLING_WINDOW_24H_SECS {
                (
                    prev.window_start_epoch,
                    prev.window_24h_units
                        .checked_add(expected_delta)
                        .ok_or(LicenseError::ArithmeticOverflow)?,
                )
            } else {
                (epoch, expected_delta)
            };
            (prev.last_cumulative_units, ws, wu)
        }
        None => (LeU128::ZERO, epoch, expected_delta),
    };
    let actual_delta = cumulative_units
        .checked_sub(prev_cum)
        .ok_or(LicenseError::VoucherDeltaMismatch)?;
    if actual_delta != expected_delta {
        return Err(LicenseError::VoucherDeltaMismatch);
    }
    if window_units.gt(max_units_per_24h) {
        return Err(LicenseError::VelocityLimitExceeded);
    }
    Ok(ChannelHighWater {
        channel_id: *channel_id,
        last_vertex_id: *vertex_id,
        last_nonce: sequence_nonce,
        window_start_epoch: window_start,
        last_epoch: epoch,
        last_cumulative_units: cumulative_units,
        window_24h_units: window_units,
    })
}

/// Zero-heap caller-slice-backed finite-recoupment tracker (supports `>= 1,024` channels).
#[derive(Debug)]
pub struct RecoupmentTracker<'a> {
    pub cap: RecoupmentCap,
    pub cumulative_recouped: LeU128,
    pub phase: RuntimeLicensePhase,
    pub accepted_vertices: u64,
    pub threshold_certificate_digest: [u8; 32],
    channels: &'a mut [ChannelHighWater],
    pub channel_count: usize,
}

impl<'a> RecoupmentTracker<'a> {
    pub fn new(cap: RecoupmentCap, channels: &'a mut [ChannelHighWater]) -> Result<Self, LicenseError> {
        validate_recoupment_cap(&cap)?;
        if channels.is_empty() {
            return Err(LicenseError::EmptyChannelBuffer);
        }
        Ok(Self {
            cap,
            cumulative_recouped: LeU128::ZERO,
            phase: RuntimeLicensePhase::ActiveCostRecovery,
            accepted_vertices: 0,
            threshold_certificate_digest: [0u8; 32],
            channels,
            channel_count: 0,
        })
    }

    #[inline] pub fn channel_capacity(&self) -> usize { self.channels.len() }

    #[inline]
    pub fn is_recouped(&self) -> bool {
        self.phase == RuntimeLicensePhase::RecoupedCommonsMaintenance
            && self.cumulative_recouped.ge(self.cap.cap_micro_units)
            && !ct_eq_32(&self.threshold_certificate_digest, &[0u8; 32])
    }

    #[inline]
    pub fn remaining_cap_units(&self) -> LeU128 {
        if self.phase == RuntimeLicensePhase::RecoupedCommonsMaintenance {
            LeU128::ZERO
        } else {
            self.cap.cap_micro_units.saturating_sub(self.cumulative_recouped)
        }
    }

    pub fn channel_state(&self, channel_id: &[u8; 32]) -> Option<&ChannelHighWater> {
        self.channels[..self.channel_count].iter().find(|c| ct_eq_32(&c.channel_id, channel_id))
    }

    pub(crate) fn upsert_channel(&mut self, next: ChannelHighWater) -> Result<(), LicenseError> {
        if let Some(idx) = self.channels[..self.channel_count]
            .iter()
            .position(|c| ct_eq_32(&c.channel_id, &next.channel_id))
        {
            self.channels[idx] = next;
            return Ok(());
        }
        if self.channel_count >= self.channels.len() {
            return Err(LicenseError::ReplayTrackerCapacityFull);
        }
        self.channels[self.channel_count] = next;
        self.channel_count += 1;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn submit_delta_vertex(
        &mut self,
        vertex: &RecoupmentDeltaVertex,
        voucher: &HybridChannelVoucher,
        entity_class: u8,
        key_binding_salt: &[u8; 32],
        schnorr_vk: &SchnorrVerifyingKey,
        mldsa_vk: &MlDsaVerifyingKey<MlDsa65>,
        env: &ScopedVelocityEnvelope,
        cert: &ThresholdRecoupmentCertificate<'_>,
        trusted_quorum_pk_digests: &[[u8; 32]],
    ) -> Result<RuntimeLicensePhase, LicenseError> {
        if !ct_eq_32(&vertex.artifact_merkle_root, &self.cap.artifact_merkle_root) {
            return Err(LicenseError::ArtifactMismatch);
        }
        if vertex.epoch == 0 {
            return Err(LicenseError::InvalidEpochWindow);
        }
        if !vertex.delta_micro_units.gt(LeU128::ZERO) {
            return Err(LicenseError::ZeroDeltaUnits);
        }
        if !ct_eq_32(&vertex.vertex_id, &vertex.compute_vertex_id()) {
            return Err(LicenseError::InvalidVertexId);
        }
        if !env.is_active_at(vertex.epoch)
            || !env.is_domain_allowed(DOMAIN_MASK_SOFTWARE_METERING)
            || ct_eq_32(&env.entity_class_commitment, &[0u8; 32])
            || ct_eq_32(&env.authority_tree_proof_root, &[0u8; 32])
        {
            return Err(LicenseError::InvalidEnvelope);
        }
        if !matches!(entity_class, 0x04 | 0x05)
            || !ct_eq_32(
                &env.entity_class_commitment,
                &crate::compute_entity_key_commitment(entity_class, schnorr_vk, mldsa_vk, key_binding_salt),
            )
        {
            return Err(LicenseError::UnpinnedEntityKeys);
        }
        let expected_bind = bind_envelope_and_artifact(&env.envelope_id, &self.cap.artifact_merkle_root);
        let voucher_digest = voucher.signing_digest();
        if !ct_eq_32(&voucher.channel_id, &vertex.channel_id)
            || voucher.sequence_nonce != vertex.sequence_nonce
            || !ct_eq_32(&voucher_digest, &vertex.voucher_digest)
            || !ct_eq_32(&voucher.envelope_or_policy_hash, &expected_bind)
        {
            return Err(LicenseError::VoucherDeltaMismatch);
        }
        verify_hybrid_voucher(voucher, schnorr_vk, mldsa_vk)
            .map_err(|_| LicenseError::VoucherDeltaMismatch)?;
        let next_ch = check_and_next_channel_state(
            self.channel_state(&vertex.channel_id), &vertex.channel_id, &vertex.vertex_id,
            vertex.sequence_nonce, voucher.cumulative_units, vertex.delta_micro_units,
            vertex.epoch, env.max_units_per_24h,
        )?;
        let expected_subj =
            vertex_subject_digest(&self.cap.artifact_merkle_root, &vertex.vertex_id, &voucher_digest);
        let cert_digest = verify_threshold_certificate(
            cert, &self.cap.artifact_merkle_root, &expected_subj, vertex.epoch,
            vertex.epoch.saturating_add(MAX_CERT_EPOCH_SKEW), trusted_quorum_pk_digests,
        )?;
        if self.phase == RuntimeLicensePhase::RecoupedCommonsMaintenance {
            self.upsert_channel(next_ch)?;
            return Ok(RuntimeLicensePhase::RecoupedCommonsMaintenance);
        }
        let next_total = self.cumulative_recouped.checked_add(vertex.delta_micro_units)
            .ok_or(LicenseError::ArithmeticOverflow)?;
        self.upsert_channel(next_ch)?;
        if next_total.ge(self.cap.cap_micro_units) {
            self.cumulative_recouped = self.cap.cap_micro_units;
            self.phase = RuntimeLicensePhase::RecoupedCommonsMaintenance;
            self.threshold_certificate_digest = cert_digest;
        } else {
            self.cumulative_recouped = next_total;
        }
        self.accepted_vertices += 1;
        Ok(self.phase)
    }
}

/// Auto-expanding `alloc` wrapper for deployments scaling beyond `1,024` channels.
#[cfg(feature = "alloc")]
#[derive(Debug)]
pub struct AllocRecoupmentTracker {
    pub cap: RecoupmentCap,
    pub cumulative_recouped: LeU128,
    pub phase: RuntimeLicensePhase,
    pub accepted_vertices: u64,
    pub threshold_certificate_digest: [u8; 32],
    channels: Vec<ChannelHighWater>,
}

#[cfg(feature = "alloc")]
impl AllocRecoupmentTracker {
    pub fn new(cap: RecoupmentCap, initial_capacity: usize) -> Result<Self, LicenseError> {
        validate_recoupment_cap(&cap)?;
        Ok(Self {
            cap,
            cumulative_recouped: LeU128::ZERO,
            phase: RuntimeLicensePhase::ActiveCostRecovery,
            accepted_vertices: 0,
            threshold_certificate_digest: [0u8; 32],
            channels: Vec::with_capacity(initial_capacity.max(MAX_TRACKED_CHANNELS)),
        })
    }

    #[inline] pub fn channel_count(&self) -> usize { self.channels.len() }

    #[inline]
    pub fn is_recouped(&self) -> bool {
        self.phase == RuntimeLicensePhase::RecoupedCommonsMaintenance
            && self.cumulative_recouped.ge(self.cap.cap_micro_units)
            && !ct_eq_32(&self.threshold_certificate_digest, &[0u8; 32])
    }

    #[inline]
    pub fn remaining_cap_units(&self) -> LeU128 {
        if self.phase == RuntimeLicensePhase::RecoupedCommonsMaintenance {
            LeU128::ZERO
        } else {
            self.cap.cap_micro_units.saturating_sub(self.cumulative_recouped)
        }
    }

    pub fn channel_state(&self, channel_id: &[u8; 32]) -> Option<&ChannelHighWater> {
        self.channels.iter().find(|c| ct_eq_32(&c.channel_id, channel_id))
    }

    #[allow(clippy::too_many_arguments)]
    pub fn submit_delta_vertex(
        &mut self,
        vertex: &RecoupmentDeltaVertex,
        voucher: &HybridChannelVoucher,
        entity_class: u8,
        key_binding_salt: &[u8; 32],
        schnorr_vk: &SchnorrVerifyingKey,
        mldsa_vk: &MlDsaVerifyingKey<MlDsa65>,
        env: &ScopedVelocityEnvelope,
        cert: &ThresholdRecoupmentCertificate<'_>,
        trusted_quorum_pk_digests: &[[u8; 32]],
    ) -> Result<RuntimeLicensePhase, LicenseError> {
        let needs_slot = self.channels.iter().all(|c| !ct_eq_32(&c.channel_id, &vertex.channel_id));
        if needs_slot { self.channels.push(ChannelHighWater::EMPTY); }
        let initial_count = self.channels.len() - usize::from(needs_slot);
        let mut temp = RecoupmentTracker {
            cap: self.cap, cumulative_recouped: self.cumulative_recouped, phase: self.phase,
            accepted_vertices: self.accepted_vertices,
            threshold_certificate_digest: self.threshold_certificate_digest,
            channels: self.channels.as_mut_slice(), channel_count: initial_count,
        };
        let res = temp.submit_delta_vertex(
            vertex, voucher, entity_class, key_binding_salt, schnorr_vk, mldsa_vk, env, cert,
            trusted_quorum_pk_digests,
        );
        let new_count = temp.channel_count;
        self.cumulative_recouped = temp.cumulative_recouped;
        self.phase = temp.phase;
        self.accepted_vertices = temp.accepted_vertices;
        self.threshold_certificate_digest = temp.threshold_certificate_digest;
        drop(temp);
        if needs_slot && new_count < self.channels.len() { self.channels.pop(); }
        res
    }
}

const _: () = {
    assert!(size_of::<RecoupmentSplit>() == 64 && align_of::<RecoupmentSplit>() == 8);
    assert!(size_of::<RecoupmentCap>() == 96 && align_of::<RecoupmentCap>() == 8);
    assert!(offset_of!(RecoupmentCap, cap_micro_units) == 64 && offset_of!(RecoupmentCap, _reserved_pad) == 86);
    assert!(size_of::<RecoupmentDeltaVertex>() == 160 && align_of::<RecoupmentDeltaVertex>() == 8);
    assert!(offset_of!(RecoupmentDeltaVertex, delta_micro_units) == 128);
    assert!(size_of::<ChannelHighWater>() == 120 && align_of::<ChannelHighWater>() == 8);
    assert!(offset_of!(ChannelHighWater, last_epoch) == 80);
    assert!(offset_of!(ChannelHighWater, last_cumulative_units) == 88 && offset_of!(ChannelHighWater, window_24h_units) == 104);
};
