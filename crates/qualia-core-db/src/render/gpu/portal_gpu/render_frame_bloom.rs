// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Non-gutted low-power SDR policy (`REQ-RENDER-02`) and temporal-aware Kawase bloom (`SHD-10`).

/// Non-gutted feature contract for WebGL2 / `H0` low-power SDR renderers (`REQ-RENDER-02`).
/// Guarantees shadows (`1024² × 2` Vogel PCF), normal/ORM maps, CPU-populated IBL cubemaps,
/// fog/haze, skinning, bounded local lights, and explicit linear->sRGB encoding remain active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LowPowerSdrFeaturePolicy {
    pub shadows_enabled: bool,
    pub shadow_resolution: u32,
    pub shadow_cascades: u8,
    pub normal_maps_enabled: bool,
    pub orm_maps_enabled: bool,
    pub ibl_enabled: bool,
    pub ibl_cpu_fallback: bool,
    pub fog_haze_enabled: bool,
    pub gpu_skinning_enabled: bool,
    pub local_lights_enabled: bool,
    pub srgb_encode_enabled: bool,
    pub compute_passes_enabled: bool,
}

impl LowPowerSdrFeaturePolicy {
    /// Verifies that the low-power SDR feature contract retains all mandatory PBR features
    /// (`REQ-RENDER-02`: shadows >= 1024x2, normal/ORM maps, IBL, fog/haze, skinning, local lights).
    #[inline]
    pub(crate) const fn core_pbr_contract_intact(self) -> bool {
        self.shadows_enabled
            && self.shadow_resolution >= 1024
            && self.shadow_cascades >= 2
            && self.normal_maps_enabled
            && self.orm_maps_enabled
            && self.ibl_enabled
            && self.fog_haze_enabled
            && self.gpu_skinning_enabled
            && self.local_lights_enabled
    }

    /// Returns `true` when the active SDR surface requires explicit shader linear->sRGB encoding.
    #[inline]
    pub(crate) const fn requires_explicit_srgb_encode(self) -> bool {
        self.srgb_encode_enabled
    }

    /// Returns `true` when GPU compute prepasses and temporal resolve are supported on this adapter.
    #[inline]
    pub(crate) const fn allows_compute_passes(self) -> bool {
        self.compute_passes_enabled
    }
}

pub(crate) fn low_power_sdr_feature_policy(
    color_format: etalon::TextureFormat,
    emulated_storage_backend: bool,
    compute_supported: bool,
) -> LowPowerSdrFeaturePolicy {
    LowPowerSdrFeaturePolicy {
        shadows_enabled: true,
        shadow_resolution: 1024,
        shadow_cascades: 2,
        normal_maps_enabled: true,
        orm_maps_enabled: true,
        ibl_enabled: true,
        ibl_cpu_fallback: emulated_storage_backend || !compute_supported,
        fog_haze_enabled: true,
        gpu_skinning_enabled: true,
        local_lights_enabled: true,
        srgb_encode_enabled: !color_format.has_srgb_suffix(),
        compute_passes_enabled: compute_supported,
    }
}

/// Bloom execution gate (`SHD-10`): Bloom runs on HDR frames regardless of `temporal_recorded`.
#[inline]
pub(crate) const fn should_execute_bloom(
    hdr_bloom_ready: bool,
    low_power_wasm_sdr: bool,
    aov_bypass: bool,
    oa_replaces_bloom: bool,
    _temporal_recorded: bool,
) -> bool {
    hdr_bloom_ready && !low_power_wasm_sdr && !aov_bypass && !oa_replaces_bloom
}

/// Resolves the tonemap curve bloom should use when compositing from `TemporalResolveGpu::resolved_view()`.
#[inline]
pub(crate) const fn resolve_temporal_bloom_tonemap(
    cie_xyz_space_mode: f32,
    default_curve: etalon_render::output_adaptation::OutputTonemapCurve,
) -> Option<etalon_render::output_adaptation::OutputTonemapCurve> {
    etalon_render::bloom::resolve_temporal_bloom_tonemap(cie_xyz_space_mode, default_curve)
}

/// Runs the exact 6-stage Kawase bloom extract -> 4 blur (`[1, 2, 4, 8]`) -> graded composite pass
/// using dedicated per-stage uniform buffers and reading from an explicit linear HDR `source_hdr_view`
/// (such as `TemporalResolveGpu::resolved_view()`).
#[allow(clippy::too_many_arguments)]
pub(super) fn run_bloom_passes_from_view_with_curve<R>(
    encoder: &mut etalon::CommandEncoder,
    bloom: &etalon_render::bloom::BloomChain<R>,
    queue: &etalon::Queue,
    device: &etalon::Device,
    source_hdr_view: &etalon::TextureView,
    surface_view: &etalon::TextureView,
    clear_color: [f64; 4],
    tonemap_curve: etalon_render::output_adaptation::OutputTonemapCurve,
) {
    etalon_render::bloom::run_bloom_passes_from_view_with_curve(
        encoder,
        bloom,
        queue,
        device,
        source_hdr_view,
        surface_view,
        clear_color,
        tonemap_curve,
    );
}

impl super::super::PortalGpu {
    pub(super) fn mesh_has_mask_draws(&self) -> bool {
        self.mesh.as_ref().is_some_and(|m| {
            m.material_gpu
                .draws
                .iter()
                .any(|d| d.opacity_mode == crate::container_10d::OpacityMode::Mask)
        })
    }

    pub(super) fn ensure_msaa_foliage_overlay(
        &mut self,
        color_format: etalon::TextureFormat,
    ) -> &super::msaa_foliage::MsaaFoliageOverlay {
        let needs_new = !self
            .msaa_foliage_overlay
            .as_ref()
            .is_some_and(|ov| ov.matches(self.width, self.height, color_format));
        if needs_new {
            self.msaa_foliage_overlay = Some(super::msaa_foliage::MsaaFoliageOverlay::new(
                &self.device,
                self.width,
                self.height,
                color_format,
            ));
        }
        self.msaa_foliage_overlay.as_ref().expect("msaa foliage")
    }

    /// Record scheduled temporal output using internal renderer-owned motion vectors and reactive mask.
    pub fn record_scheduled_temporal_output_auto(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        target: &etalon::TextureView,
        schedule: crate::render::frame_graph::TemporalOutputSchedule,
    ) -> bool {
        let schedule = self.effective_temporal_schedule(schedule);
        if !schedule.is_valid() {
            return false;
        }
        let Some(temporal_extent) = self.temporal_resolve.as_ref().map(|owner| owner.extent())
        else {
            return false;
        };
        let extent = (self.width, self.height);
        if extent != temporal_extent || (schedule.reads_history && !self.temporal_history_valid()) {
            return false;
        }
        let Some(scene) = self.temporal_scene_color_view().cloned() else {
            return false;
        };
        let Some(temporal) = self.temporal_resolve.as_ref() else {
            return false;
        };
        if !temporal.scheduled_output_is_admissible(
            extent,
            schedule,
            self.hdr_exposure_ev,
            self.white_balance_gains,
        ) {
            return false;
        }
        let Some(temporal) = self.temporal_resolve.as_mut() else {
            return false;
        };
        let eff_near = self.camera_ext.effective_near_plane(&self.camera);
        let eff_far = self.camera_ext.far_plane.max(eff_near * 4.0 + 10.0);
        if !temporal.record_linear_depth_producer_with_mode(
            &self.device,
            &self.queue,
            encoder,
            self.scene_depth.view(),
            eff_near,
            eff_far,
            self.camera_ext.reverse_z_infinite,
        ) {
            return false;
        }
        let current_linear_depth = temporal.linear_depth_view().clone();
        let Some(producers) = self.temporal_producers.as_ref() else {
            return false;
        };
        let inputs = super::super::temporal_resolve_gpu::TemporalResolveInputs {
            extent,
            current_scene: &scene,
            current_linear_depth: &current_linear_depth,
            motion_vectors: producers.motion_view(),
            reactive_mask: producers.reactive_view(),
        };
        let (taa_gamma, taa_cas, taa_jitter) = self.sota16.post_optics.taa_tuning();
        let Some(temporal) = self.temporal_resolve.as_mut() else {
            return false;
        };
        temporal.set_taa_tuning(taa_gamma, taa_cas, taa_jitter);
        let recorded = temporal.record_scheduled_output(
            &self.device,
            &self.queue,
            encoder,
            inputs,
            target,
            schedule,
            self.hdr_exposure_ev,
            self.white_balance_gains,
            self.color_format.has_srgb_suffix(),
        );
        if recorded {
            self.temporal_reset_pending = false;
        }
        recorded
    }

    /// Record scheduled temporal output using explicit producer views.
    pub fn record_scheduled_temporal_output_from_producers(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
        producers: super::super::TemporalProducerViews<'_>,
        target: &etalon::TextureView,
        schedule: crate::render::frame_graph::TemporalOutputSchedule,
    ) -> bool {
        let schedule = self.effective_temporal_schedule(schedule);
        let has_motion = producers.motion_vectors.is_some();
        let has_reactive = producers.reactive_mask.is_some();
        if !schedule.is_valid() || !has_motion || !has_reactive {
            return false;
        }
        let Some(temporal_extent) = self.temporal_resolve.as_ref().map(|owner| owner.extent())
        else {
            return false;
        };
        if producers.extent != temporal_extent
            || (schedule.reads_history && !self.temporal_history_valid())
        {
            return false;
        }
        let Some(scene) = self.temporal_scene_color_view().cloned() else {
            return false;
        };
        let Some(temporal) = self.temporal_resolve.as_ref() else {
            return false;
        };
        if !temporal.scheduled_output_is_admissible(
            producers.extent,
            schedule,
            self.hdr_exposure_ev,
            self.white_balance_gains,
        ) {
            return false;
        }
        if producers.current_linear_depth.is_none() {
            let Some(temporal) = self.temporal_resolve.as_mut() else {
                return false;
            };
            let eff_near = self.camera_ext.effective_near_plane(&self.camera);
            let eff_far = self.camera_ext.far_plane.max(eff_near * 4.0 + 10.0);
            if !temporal.record_linear_depth_producer_with_mode(
                &self.device,
                &self.queue,
                encoder,
                self.scene_depth.view(),
                eff_near,
                eff_far,
                self.camera_ext.reverse_z_infinite,
            ) {
                return false;
            }
        }
        let (taa_gamma, taa_cas, taa_jitter) = self.sota16.post_optics.taa_tuning();
        let Some(temporal) = self.temporal_resolve.as_mut() else {
            return false;
        };
        temporal.set_taa_tuning(taa_gamma, taa_cas, taa_jitter);
        let current_linear_depth = producers
            .current_linear_depth
            .cloned()
            .unwrap_or_else(|| temporal.linear_depth_view().clone());
        let (Some(motion_vectors), Some(reactive_mask)) =
            (producers.motion_vectors, producers.reactive_mask)
        else {
            return false;
        };
        let inputs = super::super::temporal_resolve_gpu::TemporalResolveInputs {
            extent: producers.extent,
            current_scene: &scene,
            current_linear_depth: &current_linear_depth,
            motion_vectors,
            reactive_mask,
        };
        let recorded = temporal.record_scheduled_output(
            &self.device,
            &self.queue,
            encoder,
            inputs,
            target,
            schedule,
            self.hdr_exposure_ev,
            self.white_balance_gains,
            self.color_format.has_srgb_suffix(),
        );
        if recorded {
            self.temporal_reset_pending = false;
        }
        recorded
    }
}
