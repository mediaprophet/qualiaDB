//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! WP-SOTA-17 End-to-End Anvil `H0..H6MultiDisplay` Specializer Wiring on `PortalGpu`.
//! Drives SVT residency, meshlet screen-space error, GI/reflections ladder, CSM shadows,
//! AO, froxel volumetric fog, TAA/CAS, `H6MultiDisplay` seam-safety, and output adaptation
//! atomically from one `EtalonTierKnobSet` with zero manual shader forks and fail-closed
//! `ETALON_STRICT_NO_FALLBACK=1` enforcement.

use super::super::{GiQualityTier, PortalGpu};
use etalon_render::texture_codec::AnvilSvtTier;
use etalon_render::{
    cas_sharpness_for_tier, strict_no_fallback_enabled, validate_no_silent_downgrade,
    verify_monotonic_tier_progression, AnvilAoMode, AnvilGiLadderTier, AnvilRuntimeError,
    AnvilRuntimeProfile, AnvilSsrMode, AnvilTraceSummary, EtalonTierKnobSet, FroxelHardwareTier,
};

fn map_svt_tier(profile: AnvilRuntimeProfile) -> AnvilSvtTier {
    match profile {
        AnvilRuntimeProfile::H0 => AnvilSvtTier::H0,
        AnvilRuntimeProfile::H1 => AnvilSvtTier::H1,
        AnvilRuntimeProfile::H2 => AnvilSvtTier::H2,
        AnvilRuntimeProfile::H3 => AnvilSvtTier::H3,
        AnvilRuntimeProfile::H4 => AnvilSvtTier::H4,
        AnvilRuntimeProfile::H5 => AnvilSvtTier::H5,
        AnvilRuntimeProfile::H6MultiDisplay => AnvilSvtTier::H6,
    }
}

fn map_gi_tier(tier: AnvilGiLadderTier) -> GiQualityTier {
    match tier {
        AnvilGiLadderTier::H0H1IblOnly => GiQualityTier::H0H1IblOnly,
        AnvilGiLadderTier::H2H3DdgiSsr => GiQualityTier::H2H3DdgiSsr,
        AnvilGiLadderTier::H4H5RtSurfelBvh => GiQualityTier::H4H5RtSurfelBvh,
        AnvilGiLadderTier::H4H5HardwareRayQuery => GiQualityTier::H4H5HardwareRayQuery,
    }
}

fn map_froxel_tier(profile: AnvilRuntimeProfile) -> FroxelHardwareTier {
    match profile {
        AnvilRuntimeProfile::H0 => FroxelHardwareTier::H0,
        AnvilRuntimeProfile::H1 => FroxelHardwareTier::H1,
        AnvilRuntimeProfile::H2 => FroxelHardwareTier::H2,
        AnvilRuntimeProfile::H3 => FroxelHardwareTier::H3,
        AnvilRuntimeProfile::H4 => FroxelHardwareTier::H4,
        AnvilRuntimeProfile::H5 => FroxelHardwareTier::H5,
        AnvilRuntimeProfile::H6MultiDisplay => FroxelHardwareTier::H6,
    }
}

impl PortalGpu {
    /// Atomically applies one Anvil `H0..H6MultiDisplay` runtime profile across every
    /// `PortalGpu` subsystem using a single canonical `EtalonTierKnobSet`.
    ///
    /// On adapters without hardware `EXPERIMENTAL_RAY_QUERY`, `H4`/`H5`/`H6` transparently
    /// resolve to `H4H5RtSurfelBvh` with `software_rt_bvh_fallback_active = true` recorded
    /// explicitly in `render_pass_trace.json`.
    pub fn apply_anvil_profile(
        &mut self,
        profile: AnvilRuntimeProfile,
    ) -> Result<AnvilTraceSummary, AnvilRuntimeError> {
        let _ = verify_monotonic_tier_progression()?;
        let requested = profile.knobs();
        let hw_rt = self.hardware_ray_query_supported();
        let (actual, _sw_rt_fallback) = requested.resolve_for_adapter(hw_rt);
        self.apply_anvil_knobs_with_strict(requested, actual, strict_no_fallback_enabled())
    }

    /// Applies an explicit `(requested, actual)` Anvil knob pair while enforcing
    /// `validate_no_silent_downgrade` under `ETALON_STRICT_NO_FALLBACK=1`.
    pub fn apply_anvil_knobs(
        &mut self,
        requested: EtalonTierKnobSet,
        actual: EtalonTierKnobSet,
    ) -> Result<AnvilTraceSummary, AnvilRuntimeError> {
        self.apply_anvil_knobs_with_strict(requested, actual, strict_no_fallback_enabled())
    }

    /// Explicit-strictness variant used by both runtime and strict-mode fault-injection tests.
    pub fn apply_anvil_knobs_with_strict(
        &mut self,
        requested: EtalonTierKnobSet,
        actual: EtalonTierKnobSet,
        strict_no_fallback: bool,
    ) -> Result<AnvilTraceSummary, AnvilRuntimeError> {
        let hw_rt = self.hardware_ray_query_supported();
        let summary = validate_no_silent_downgrade(&requested, &actual, strict_no_fallback, hw_rt)?;

        // 1. SVT physical page atlas tier & min-allowed mip budget.
        self.set_svt_tier(map_svt_tier(actual.profile));

        // 2. Hierarchical meshlet screen-space geometric error budget.
        self.set_meshlet_error_threshold_px(actual.meshlet_error_threshold_px);

        // 3. Scalable GI & reflections ladder + H6MultiDisplay seam-safe guard.
        self.set_gi_quality_tier(map_gi_tier(actual.gi_quality_tier));
        let ssr_active =
            !actual.multi_display_seam_safe && !matches!(actual.ssr_mode, AnvilSsrMode::Off);
        self.set_ssr_enabled(ssr_active);
        self.set_multi_display_seam_safe(actual.multi_display_seam_safe);

        // 4. CSM sun shadows cascade count.
        self.set_shadows_enabled(actual.shadow_cascade_count > 0);
        if let Some(target) = self.shadow_target.as_mut() {
            target.set_active_cascades(actual.shadow_cascade_count as usize);
            self.shadow_map_dirty = true;
        }

        // 5. Ambient occlusion ladder (`Off` -> `HalfResSsao` -> `HalfResGtao` -> `FullResGtao`).
        match actual.ao_mode {
            AnvilAoMode::Off => {
                self.set_screen_space_ao_enabled(false);
            }
            AnvilAoMode::HalfResSsao => {
                self.set_screen_space_ao_enabled(true);
                self.set_screen_space_ao_sample_count(4);
            }
            AnvilAoMode::HalfResGtao => {
                self.set_screen_space_ao_enabled(true);
                self.set_screen_space_ao_sample_count(8);
            }
            AnvilAoMode::FullResGtao => {
                self.set_screen_space_ao_enabled(true);
                self.set_screen_space_ao_sample_count(12);
            }
        }

        // 6. Tier-adaptive froxel volumetric fog (`None` on H0/H1 disables cleanly).
        let froxel_tier = map_froxel_tier(actual.profile);
        if froxel_tier.froxel_dimensions().is_some() {
            self.sota16
                .ensure_volumetric_fog(&self.device)
                .apply_tier(&self.device, froxel_tier);
        } else if let Some(vf) = self.sota16.volumetric_fog.as_mut() {
            vf.apply_tier(&self.device, froxel_tier);
        }

        // 7. TAA Halton phase count + single-pass AMD CAS (0.0 on H6 seam-safe; disable unsynced jitter).
        let tier_u8 = actual.profile.as_u8();
        let phase_count = if tier_u8 >= 3 { 16 } else { 8 };
        let cas = if actual.multi_display_seam_safe {
            0.0
        } else {
            cas_sharpness_for_tier(0.35, tier_u8)
        };
        self.configure_taa_post(
            actual.taa_enabled && !actual.multi_display_seam_safe,
            phase_count,
            1.4,
            cas,
            tier_u8,
        );

        // 8. Output adaptation mode + rig-locked exposure + seam-safe bloom/dither/water on H6MultiDisplay.
        self.sota16
            .post_optics
            .apply_anvil_output_mode(actual.output_adaptation_mode, actual.rig_locked_exposure);
        if let Some(bloom) = self.bloom.as_mut() {
            bloom.bloom_strength = if actual.multi_display_seam_safe {
                0.0
            } else {
                etalon_render::bloom::BLOOM_STRENGTH
            };
            bloom.dither_strength = if actual.multi_display_seam_safe {
                0.0
            } else {
                etalon_render::bloom::DEFAULT_BLOOM_DITHER_STRENGTH
            };
        }
        self.water
            .set_seam_safe_refraction_disabled(actual.multi_display_seam_safe);

        // Record active Anvil state for `render_pass_trace.json`.
        self.sota16.anvil_knobs = Some(actual);
        self.sota16.anvil_summary = Some(summary.clone());
        Ok(summary)
    }

    /// Configures an asymmetric off-axis display frustum sharing the camera's nodal eye & orientation
    /// (`WP-SOTA-21`). Pass `None` to return to symmetric `PORTAL_FOV_Y_RAD` projection.
    pub fn set_off_axis_frustum(
        &mut self,
        frustum: Option<etalon_render::OffAxisFrustum>,
    ) -> Result<(), String> {
        if let Some(f) = frustum {
            f.validate()
                .map_err(|e| format!("invalid OffAxisFrustum: {e}"))?;
        }
        self.sota16.off_axis_frustum = frustum;
        self.previous_camera_view_projection = None;
        if let Some(temporal) = self.temporal_resolve.as_mut() {
            temporal.invalidate_history();
        }
        Ok(())
    }

    /// Returns the currently configured off-axis display frustum, if any.
    pub fn off_axis_frustum(&self) -> Option<etalon_render::OffAxisFrustum> {
        self.sota16.off_axis_frustum
    }

    /// Builds the active `CameraUniform` using `Hor+` portrait FOV, configurable far plane,
    /// 6-DOF quaternion pose (when active), and `OffAxisFrustum` projection override.
    pub(in crate::render::gpu) fn active_camera_uniform(
        &self,
        tensor_mode: bool,
    ) -> etalon_render::spatial_math::telemetry::CameraUniform {
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let mut uniform = crate::render::portal_camera_ext::effective_camera_uniform(
            &self.camera,
            &self.camera_ext,
            aspect,
            tensor_mode,
        );
        if let Some(frustum) = self.sota16.off_axis_frustum {
            if let Ok(proj) = frustum.build_off_axis_projection_matrix() {
                let view = crate::render::portal_camera_ext::effective_view_matrix(
                    &self.camera,
                    &self.camera_ext,
                );
                uniform.view_projection = crate::render::camera::mat4_mul_col(proj, view);
            }
        }
        uniform
    }

    /// Attaches live `ClusterSyncTelemetry` (`WP-SOTA-22`) mirrored under `"cluster_sync"` in
    /// `render_pass_trace.json`.
    pub fn set_cluster_sync_telemetry(
        &mut self,
        telemetry: Option<&super::super::cluster_sync::ClusterSyncTelemetry>,
    ) {
        self.sota16.cluster_sync_telemetry = telemetry.and_then(|t| serde_json::to_value(t).ok());
    }

    /// Returns the active Anvil profile trace summary, if an Anvil profile has been applied.
    pub fn active_anvil_summary(&self) -> Option<&AnvilTraceSummary> {
        self.sota16.anvil_summary.as_ref()
    }

    /// Returns the active applied `EtalonTierKnobSet`, if an Anvil profile has been applied.
    pub fn active_anvil_knobs(&self) -> Option<EtalonTierKnobSet> {
        self.sota16.anvil_knobs
    }

    /// Fail-closed check asserting zero neutral texture fallbacks, dropped materials,
    /// strided decimations, or swallowed GPU errors under strict verification mode.
    pub fn assert_strict_no_fallback_clean(&self) -> Result<(), String> {
        let counters = self.fallback_counters();
        if counters.is_clean() {
            Ok(())
        } else {
            Err(format!(
                "ETALON_STRICT_NO_FALLBACK violation: neutral_texture_fallbacks={}, \
                 missing_digests={}, dropped_materials={}, strided_decimations={}, \
                 swallowed_gpu_errors={}",
                counters.neutral_texture_fallbacks,
                counters.missing_sha256_digests.len(),
                counters.dropped_materials,
                counters.strided_decimations,
                counters.swallowed_gpu_errors,
            ))
        }
    }
}
