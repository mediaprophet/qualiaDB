//! Game-facing Qualia graphics controls and truthful execution receipts.
//!
//! The portal facade owns the WebGPU device lifecycle. This module owns the
//! settings that must survive asynchronous device adoption and recovery.

use js_sys::{Object, Reflect};
use wasm_bindgen::prelude::*;

use crate::render::gpu::PortalGpu;
use crate::render::lighting::environment_lighting::{
    ENVIRONMENT_SPECULAR_LEVELS, EnvironmentProbe, EnvironmentProbeSet,
};
use crate::render::portal_water_state::PortalWaterState;
use crate::render::water_surface::AquaRegime;

pub(crate) struct PortalGraphicsState {
    pub(crate) auto_temporal_enabled: bool,
    last_temporal_execution_observed: bool,
    temporal_execution_count: u32,
    shadows_enabled: bool,
    screen_space_ao_enabled: bool,
    screen_space_ao_params: [f32; 3],
    screen_space_ao_samples: u32,
    environment_probes: Option<EnvironmentProbeSet>,
    environment_fallback_radiance: [f32; 3],
    water: PortalWaterState,
}

impl Default for PortalGraphicsState {
    fn default() -> Self {
        Self {
            auto_temporal_enabled: false,
            last_temporal_execution_observed: false,
            temporal_execution_count: 0,
            shadows_enabled: true,
            screen_space_ao_enabled: true,
            screen_space_ao_params: [0.45, 0.55, 0.025],
            screen_space_ao_samples: 8,
            environment_probes: None,
            environment_fallback_radiance: [0.18, 0.22, 0.26],
            water: PortalWaterState::default(),
        }
    }
}

impl PortalGraphicsState {
    /// Toggles auto temporal accumulation; returns whether the state actually changed.
    pub(crate) fn set_auto_temporal_enabled(&mut self, enabled: bool) -> bool {
        if self.auto_temporal_enabled == enabled {
            return false;
        }
        self.auto_temporal_enabled = enabled;
        self.last_temporal_execution_observed = false;
        true
    }

    /// Flags temporal history reset on the GPU state so accumulation restarts clean.
    pub(crate) fn invalidate_temporal_history(&mut self, gpu: Option<&mut PortalGpu>) {
        self.last_temporal_execution_observed = false;
        if let Some(gpu) = gpu {
            gpu.invalidate_temporal_history();
        }
    }

    /// Toggles shadow rendering and updates the GPU when present.
    pub(crate) fn set_shadows_enabled(&mut self, enabled: bool, gpu: Option<&mut PortalGpu>) {
        self.shadows_enabled = enabled;
        if let Some(gpu) = gpu {
            gpu.set_shadows_enabled(enabled);
        }
    }

    /// `true` when the GPU has shadow-map support allocated.
    pub(crate) fn shadows_available(gpu: Option<&PortalGpu>) -> bool {
        gpu.map(PortalGpu::shadows_enabled).unwrap_or(false)
    }

    /// Toggles the SSAO pass and applies to GPU when present.
    pub(crate) fn set_screen_space_ao_enabled(
        &mut self,
        enabled: bool,
        gpu: Option<&mut PortalGpu>,
    ) {
        self.screen_space_ao_enabled = enabled;
        if let Some(gpu) = gpu {
            gpu.set_screen_space_ao_enabled(enabled);
        }
    }

    /// Sets SSAO radius/strength/bias on state and GPU.
    pub(crate) fn set_screen_space_ao(
        &mut self,
        radius: f32,
        strength: f32,
        bias: f32,
        gpu: Option<&mut PortalGpu>,
    ) {
        self.screen_space_ao_params = [radius, strength, bias];
        if let Some(gpu) = gpu {
            gpu.set_screen_space_ao(radius, strength, bias);
        }
    }

    /// Sets the bounded SSAO tap count (4/8/12).
    pub(crate) fn set_screen_space_ao_sample_count(
        &mut self,
        samples: u32,
        gpu: Option<&mut PortalGpu>,
    ) {
        self.screen_space_ao_samples = samples;
        if let Some(gpu) = gpu {
            gpu.set_screen_space_ao_sample_count(samples);
        }
    }

    /// `true` when SSAO targets exist on the GPU.
    pub(crate) fn screen_space_ao_available(gpu: Option<&PortalGpu>) -> bool {
        gpu.map(PortalGpu::screen_space_ao_available)
            .unwrap_or(false)
    }

    /// Stores environment probe (IBL) data on state.
    pub(crate) fn set_environment_probe_data(
        &mut self,
        packed_probes: &[f32],
        fallback_radiance: &[f32],
        gpu: Option<&mut PortalGpu>,
    ) -> Result<bool, JsValue> {
        const RECORD_FLOATS: usize = 3 + 1 + 3 + ENVIRONMENT_SPECULAR_LEVELS * 3 + 3;
        if packed_probes.len() % RECORD_FLOATS != 0
            || packed_probes.len() / RECORD_FLOATS
                > crate::render::lighting::environment_lighting::MAX_ENVIRONMENT_PROBES
            || fallback_radiance.len() != 3
            || !packed_probes
                .iter()
                .chain(fallback_radiance)
                .all(|value| value.is_finite())
        {
            return Err(JsValue::from_str("invalid environment probe data"));
        }
        let mut probes = EnvironmentProbeSet::new();
        for record in packed_probes.chunks_exact(RECORD_FLOATS) {
            let mut specular_levels = [[0.0; 3]; ENVIRONMENT_SPECULAR_LEVELS];
            for (level, rgb) in specular_levels.iter_mut().enumerate() {
                let offset = 7 + level * 3;
                for axis in 0..3 {
                    rgb[axis] = record[offset + axis].max(0.0);
                }
            }
            let probe = EnvironmentProbe {
                position: [record[0], record[1], record[2]],
                radius: record[3].max(0.0),
                irradiance: [record[4].max(0.0), record[5].max(0.0), record[6].max(0.0)],
                specular_levels,
                dominant_direction: [record[22], record[23], record[24]],
                valid: record[3] > 0.0,
            };
            if !probes.push(probe) {
                return Err(JsValue::from_str("environment probe capacity exceeded"));
            }
        }
        self.environment_probes = if probes.is_empty() {
            None
        } else {
            Some(probes)
        };
        self.environment_fallback_radiance = [
            fallback_radiance[0].max(0.0),
            fallback_radiance[1].max(0.0),
            fallback_radiance[2].max(0.0),
        ];
        if let Some(gpu) = gpu {
            self.apply_environment_to_gpu(gpu);
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Pushes the stored environment probe data to the GPU.
    pub(crate) fn apply_environment_to_gpu(&self, gpu: &mut PortalGpu) {
        gpu.set_environment_probes(
            self.environment_probes.as_ref(),
            self.environment_fallback_radiance,
        );
    }

    /// Stores water-geometry buffers on state for the water pass.
    pub(crate) fn set_water_geometry(
        &mut self,
        positions_xyz: &[f32],
        indices: &[u32],
        gpu: Option<&mut PortalGpu>,
    ) -> Result<bool, JsValue> {
        let vertex_count = positions_xyz.len() / 3;
        if positions_xyz.len() % 3 != 0
            || indices.len() % 3 != 0
            || vertex_count > crate::container_10d::MAX_VERTEX_COUNT as usize
            || indices.len() / 3 > crate::container_10d::MAX_TRIANGLE_COUNT as usize
            || !positions_xyz.iter().all(|value| value.is_finite())
            || indices.iter().any(|index| *index as usize >= vertex_count)
        {
            return Err(JsValue::from_str("invalid water mesh geometry"));
        }
        let positions: Vec<[f32; 3]> = positions_xyz
            .chunks_exact(3)
            .map(|point| [point[0], point[1], point[2]])
            .collect();
        if let Some(gpu) = gpu {
            if positions.is_empty() || indices.is_empty() {
                gpu.clear_water_geometry();
            } else {
                gpu.upload_water_geometry(&positions, indices)
                    .map_err(|error| JsValue::from_str(&error))?;
                self.water.apply_surface_to_gpu(gpu);
            }
            self.water.positions = positions;
            self.water.indices = indices.to_vec();
            Ok(true)
        } else {
            self.water.positions = positions;
            self.water.indices = indices.to_vec();
            Ok(false)
        }
    }

    /// Stores the water surface descriptor.
    pub(crate) fn set_water_surface(
        &mut self,
        surface: [f32; 6],
        quality: u32,
        gpu: Option<&mut PortalGpu>,
    ) {
        self.water.set_surface(surface, quality);
        if let Some(gpu) = gpu {
            self.water.apply_surface_to_gpu(gpu);
        }
    }

    pub(crate) fn set_water_regime(
        &mut self,
        regime: AquaRegime,
        flow_angle_rad: Option<f32>,
        gpu: Option<&mut PortalGpu>,
    ) -> Result<(), &'static str> {
        self.water.set_regime(regime, flow_angle_rad)?;
        if let Some(gpu) = gpu {
            self.water.apply_surface_to_gpu(gpu);
        }
        Ok(())
    }

    pub(crate) fn set_water_regime_named(
        &mut self,
        regime_name: &str,
        flow_angle_rad: Option<f32>,
        gpu: Option<&mut PortalGpu>,
    ) -> Result<AquaRegime, &'static str> {
        let regime = self.water.set_regime_by_name(regime_name, flow_angle_rad)?;
        if let Some(gpu) = gpu {
            self.water.apply_surface_to_gpu(gpu);
        }
        Ok(regime)
    }

    pub(crate) fn set_water_profile(
        &mut self,
        profile: &str,
        gpu: Option<&mut PortalGpu>,
    ) -> Result<AquaRegime, &'static str> {
        let regime = self.water.set_profile(profile)?;
        if let Some(gpu) = gpu {
            self.water.apply_surface_to_gpu(gpu);
        }
        Ok(regime)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn set_water_constituents(
        &mut self,
        cdom_tannin_g_m3: f32,
        tripton_clay_g_m3: f32,
        chlorophyll_mg_m3: f32,
        dissolved_air: f32,
        water_temp_c: f32,
        salinity_psu: f32,
        thin_film_nm: f32,
        gpu: Option<&mut PortalGpu>,
    ) -> Result<(), &'static str> {
        self.water.set_constituents(
            cdom_tannin_g_m3,
            tripton_clay_g_m3,
            chlorophyll_mg_m3,
            dissolved_air,
            water_temp_c,
            salinity_psu,
            thin_film_nm,
        )?;
        if let Some(gpu) = gpu {
            self.water.apply_surface_to_gpu(gpu);
        }
        Ok(())
    }

    pub(crate) fn set_water_emf_band(
        &mut self,
        band_id: u32,
        stokes_polarizer_gain: f32,
        analyzer_angle_rad: f32,
        gpu: Option<&mut PortalGpu>,
    ) -> Result<(), &'static str> {
        self.water
            .set_emf_band(band_id, stokes_polarizer_gain, analyzer_angle_rad)?;
        if let Some(gpu) = gpu {
            self.water.apply_surface_to_gpu(gpu);
        }
        Ok(())
    }

    pub(crate) fn set_water_emf_envelope(
        &mut self,
        emf_bytes: &[u8],
        gpu: Option<&mut PortalGpu>,
    ) -> Result<u32, &'static str> {
        let receipt = self.water.admit_emf_optics_envelope(emf_bytes)?;
        if let Some(gpu) = gpu {
            self.water.apply_surface_to_gpu(gpu);
        }
        Ok(receipt.entry_count)
    }

    pub(crate) fn water_emf_bricks(&self) -> u32 {
        self.water.emf_receipt.map(|r| r.entry_count).unwrap_or(0)
    }

    pub(crate) fn water_emf_band_state(&self) -> (u32, f32, f32) {
        self.water
            .environment
            .map(|env| {
                (
                    env.emf_control[0] as u32,
                    env.emf_control[1],
                    env.emf_control[2],
                )
            })
            .unwrap_or((0, 0.0, 0.0))
    }

    pub(crate) fn temporal_execution_count(&self) -> u32 {
        self.temporal_execution_count
    }

    pub(crate) fn last_temporal_executed(&self) -> bool {
        self.last_temporal_execution_observed
    }

    pub(crate) fn set_water_weather(
        &mut self,
        rain_intensity: f32,
        wind_speed_m_s: f32,
        wind_gustiness: f32,
        wind_angle_rad: f32,
        gpu: Option<&mut PortalGpu>,
    ) -> Result<(), &'static str> {
        self.water.set_weather(
            rain_intensity,
            wind_speed_m_s,
            wind_gustiness,
            wind_angle_rad,
        )?;
        if let Some(gpu) = gpu {
            self.water.apply_surface_to_gpu(gpu);
        }
        Ok(())
    }

    pub(crate) fn set_water_cascade(
        &mut self,
        cascade_gain: f32,
        plunge_pool_y: f32,
        plunge_pool_radius_m: f32,
        gpu: Option<&mut PortalGpu>,
    ) -> Result<(), &'static str> {
        self.water
            .set_cascade(cascade_gain, plunge_pool_y, plunge_pool_radius_m)?;
        if let Some(gpu) = gpu {
            self.water.apply_surface_to_gpu(gpu);
        }
        Ok(())
    }

    pub(crate) fn set_water_obstacles_packed(
        &mut self,
        packed_f32x8: &[f32],
        gpu: Option<&mut PortalGpu>,
    ) -> Result<usize, &'static str> {
        let count = self.water.set_obstacles_packed(packed_f32x8)?;
        if let Some(gpu) = gpu {
            gpu.set_water_obstacles(&self.water.obstacles);
        }
        Ok(count)
    }

    pub(crate) fn set_water_wakes_packed(
        &mut self,
        packed_f32x8: &[f32],
        gpu: Option<&mut PortalGpu>,
    ) -> Result<usize, &'static str> {
        let count = self.water.set_wakes_packed(packed_f32x8)?;
        if let Some(gpu) = gpu {
            gpu.set_water_wakes(&self.water.wakes);
        }
        Ok(count)
    }

    /// Applies the full graphics state (camera, lighting, AO, shadows, water, environment) to `gpu`.
    pub(crate) fn apply_to_gpu(&self, gpu: &mut PortalGpu) {
        gpu.set_shadows_enabled(self.shadows_enabled);
        gpu.set_screen_space_ao_enabled(self.screen_space_ao_enabled);
        gpu.set_screen_space_ao(
            self.screen_space_ao_params[0],
            self.screen_space_ao_params[1],
            self.screen_space_ao_params[2],
        );
        gpu.set_screen_space_ao_sample_count(self.screen_space_ao_samples);
        self.apply_environment_to_gpu(gpu);
        if !self.water.positions.is_empty() && !self.water.indices.is_empty() {
            let _ = gpu.upload_water_geometry(&self.water.positions, &self.water.indices);
        }
        self.water.apply_surface_to_gpu(gpu);
    }

    /// Records whether the temporal pass executed this frame for receipt reporting.
    pub(crate) fn record_temporal_execution(&mut self, executed: bool) {
        self.last_temporal_execution_observed = executed;
        if executed {
            self.temporal_execution_count = self.temporal_execution_count.saturating_add(1);
        }
    }

    /// Builds a `JsValue` receipt describing the temporal execution state.
    pub(crate) fn temporal_receipt(&self, gpu: Option<&PortalGpu>) -> JsValue {
        let (
            scene_color,
            linear_depth,
            motion_vectors,
            reactive_mask,
            history_valid,
            submission_state,
        ) = if let Some(gpu) = gpu {
            (
                gpu.temporal_scene_color_view().is_some(),
                gpu.temporal_resolve_gpu().is_some(),
                gpu.temporal_motion_view().is_some(),
                gpu.temporal_reactive_view().is_some(),
                gpu.temporal_history_valid(),
                format!("{:?}", gpu.temporal_submission_state()),
            )
        } else {
            (false, false, false, false, false, "idle".to_string())
        };
        let producer_ready = scene_color && linear_depth && motion_vectors && reactive_mask;
        let producers = Object::new();
        let receipt = Object::new();
        let _ = Reflect::set(&producers, &"scene_color".into(), &scene_color.into());
        let _ = Reflect::set(&producers, &"linear_depth".into(), &linear_depth.into());
        let _ = Reflect::set(&producers, &"motion_vectors".into(), &motion_vectors.into());
        let _ = Reflect::set(&producers, &"reactive_mask".into(), &reactive_mask.into());
        let _ = Reflect::set(&receipt, &"producer_views".into(), &producers.into());
        let _ = Reflect::set(&receipt, &"producer_ready".into(), &producer_ready.into());
        let _ = Reflect::set(
            &receipt,
            &"enabled".into(),
            &self.auto_temporal_enabled.into(),
        );
        let _ = Reflect::set(
            &receipt,
            &"execution_observed".into(),
            &self.last_temporal_execution_observed.into(),
        );
        let _ = Reflect::set(
            &receipt,
            &"execution_count".into(),
            &JsValue::from_f64(self.temporal_execution_count as f64),
        );
        let _ = Reflect::set(&receipt, &"history_valid".into(), &history_valid.into());
        let _ = Reflect::set(
            &receipt,
            &"submission_state".into(),
            &JsValue::from_str(&submission_state),
        );
        receipt.into()
    }
}
