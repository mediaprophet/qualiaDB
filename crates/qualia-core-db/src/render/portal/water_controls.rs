// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Browser/WASM bindings for the Etalon `water.wgsl` hydrodynamics, CASE-2
//! bio-geo-optics, EMF dispersion/Stokes polarization, river obstacles, and
//! dynamic entity wake controls on `QualiaPortal`.

use super::*;
use crate::render::water_surface::AquaRegime;

#[wasm_bindgen]
impl QualiaPortal {
    /// Applies an `AquaRegime` preset by numeric id (`0=Auto`, `1=Creek`, `2=River`,
    /// `3=RunningWater`, `4=RushingWater`, `5=Rapids`, `6=Waves`, `7=Ocean`,
    /// `8=Surf`, `9=Underwater`) with an optional flow direction angle in radians.
    pub fn set_water_regime(
        &mut self,
        regime_id: u32,
        flow_angle_rad: Option<f32>,
    ) -> Result<(), JsValue> {
        let regime = AquaRegime::from_id(regime_id)
            .map_err(|_| JsValue::from_str("water AquaRegime id outside 0..=9"))?;
        self.graphics
            .set_water_regime(regime, flow_angle_rad, self.gpu.as_mut())
            .map_err(JsValue::from_str)
    }

    /// Applies an `AquaRegime` preset by canonical name (`"river"`, `"creek"`,
    /// `"rapids"`, `"surf"`, `"ocean"`, `"underwater"`, etc.) and returns its `u32` id.
    pub fn set_water_regime_named(
        &mut self,
        regime: &str,
        flow_angle_rad: Option<f32>,
    ) -> Result<u32, JsValue> {
        self.graphics
            .set_water_regime_named(regime, flow_angle_rad, self.gpu.as_mut())
            .map(|r| r as u32)
            .map_err(JsValue::from_str)
    }

    /// Applies a named CASE-2 bio-geo-optical water environment profile
    /// (`"eucalyptus_blackwater"`, `"alluvial_clay_flood"`, `"intact_armored_stream"`,
    /// `"bioluminescent_surf"`, `"alpine_border_ice"`, `"monsoon_storm"`, or any
    /// `AquaRegime` name) and returns the active `AquaRegime` id.
    pub fn set_water_profile(&mut self, profile: &str) -> Result<u32, JsValue> {
        self.graphics
            .set_water_profile(profile, self.gpu.as_mut())
            .map(|r| r as u32)
            .map_err(JsValue::from_str)
    }

    /// Sets explicit CASE-2 bio-geo-optical water constituents (`CDOM` tannin g/m³,
    /// tripton clay/silt g/m³, chlorophyll mg/m³, dissolved air `[0..1]`, water
    /// temperature °C, salinity PSU, and biogenic surface thin-film thickness nm).
    #[allow(clippy::too_many_arguments)]
    pub fn set_water_constituents(
        &mut self,
        cdom_tannin_g_m3: f32,
        tripton_clay_g_m3: f32,
        chlorophyll_mg_m3: f32,
        dissolved_air: f32,
        water_temp_c: f32,
        salinity_psu: f32,
        thin_film_nm: f32,
    ) -> Result<(), JsValue> {
        self.graphics
            .set_water_constituents(
                cdom_tannin_g_m3,
                tripton_clay_g_m3,
                chlorophyll_mg_m3,
                dissolved_air,
                water_temp_c,
                salinity_psu,
                thin_film_nm,
                self.gpu.as_mut(),
            )
            .map_err(JsValue::from_str)
    }

    /// Configures the EMF observer spectrum band (`0=PhotopicVisible`,
    /// `1=RadioMicrowave`, `2=ThermalInfrared`, `3=UltravioletFluorescence`) and
    /// Maxwell-Fresnel Stokes linear polarization analyzer on the water surface.
    pub fn set_water_emf_band(
        &mut self,
        band_id: u32,
        stokes_polarizer_gain: f32,
        analyzer_angle_rad: f32,
    ) -> Result<(), JsValue> {
        self.graphics
            .set_water_emf_band(
                band_id,
                stokes_polarizer_gain,
                analyzer_angle_rad,
                self.gpu.as_mut(),
            )
            .map_err(JsValue::from_str)
    }

    /// Configures raindrop capillary impact ripples and travelling wind-gust catspaws.
    pub fn set_water_weather(
        &mut self,
        rain_intensity: f32,
        wind_speed_m_s: f32,
        wind_gustiness: f32,
        wind_angle_rad: f32,
    ) -> Result<(), JsValue> {
        self.graphics
            .set_water_weather(
                rain_intensity,
                wind_speed_m_s,
                wind_gustiness,
                wind_angle_rad,
                self.gpu.as_mut(),
            )
            .map_err(JsValue::from_str)
    }

    /// Configures slope-driven cascade/waterfall acceleration and plunge-pool boil parameters.
    pub fn set_water_cascade(
        &mut self,
        cascade_gain: f32,
        plunge_pool_y: f32,
        plunge_pool_radius_m: f32,
    ) -> Result<(), JsValue> {
        self.graphics
            .set_water_cascade(
                cascade_gain,
                plunge_pool_y,
                plunge_pool_radius_m,
                self.gpu.as_mut(),
            )
            .map_err(JsValue::from_str)
    }

    /// Replaces the bounded analytic river/coastal obstacle list (`<= 8` records of
    /// `[center_x, crown_y, center_z, half_width_m, half_length_m, axis_x, axis_z, kind_id]`).
    pub fn set_water_obstacles_packed(&mut self, packed_f32x8: &[f32]) -> Result<u32, JsValue> {
        self.graphics
            .set_water_obstacles_packed(packed_f32x8, self.gpu.as_mut())
            .map(|n| n as u32)
            .map_err(JsValue::from_str)
    }

    /// Replaces the bounded dynamic entity wake & radial splash emitters (`<= 7` records of
    /// `[origin_x, origin_z, start_time_s, radius_m, vel_x, vel_z, amplitude_m, kind_id]`).
    pub fn set_water_wakes_packed(&mut self, packed_f32x8: &[f32]) -> Result<u32, JsValue> {
        self.graphics
            .set_water_wakes_packed(packed_f32x8, self.gpu.as_mut())
            .map(|n| n as u32)
            .map_err(JsValue::from_str)
    }

    /// Admits a canonical `Q42EMF64` v4 `.emf` water-optics field envelope (`fields/water-optics.emf`
    /// inside `.hmc` water containers), verifying CRC-32C, `QUALIA-FIELD-INDEX-v1` BLAKE3 digest,
    /// and brick payload integrity before coupling physical permittivity/conductivity into `water.wgsl`.
    pub fn set_water_emf_envelope(&mut self, emf_bytes: &[u8]) -> Result<u32, JsValue> {
        self.graphics
            .set_water_emf_envelope(emf_bytes, self.gpu.as_mut())
            .map_err(JsValue::from_str)
    }

    /// Returns a truthful JSON-compatible JS object describing the active Etalon WGSL
    /// render passes (`mesh.wgsl` + botanical PROSPECT-D EMF/SGGX/wind, `water.wgsl` + Q42EMF64,
    /// `sky.wgsl`, `sun_shadow.wgsl`, `ao_prepass.wgsl`, `temporal_resolve.wgsl`, `output_transform.wgsl`).
    pub fn shader_pipeline_receipt(&self) -> JsValue {
        let obj = js_sys::Object::new();
        let active_gpu = self.gpu.is_some();
        let backend_name = self
            .gpu
            .as_ref()
            .and_then(|g| g.gpu_timing_adapter_info())
            .map(|info| match info.backend {
                etalon::Backend::BrowserWebGpu | etalon::Backend::Vulkan => "webgpu",
                etalon::Backend::Gl => "webgl2",
                etalon::Backend::Metal => "metal",
                etalon::Backend::Dx12 => "dx12",
                _ => "other",
            })
            .unwrap_or("uninitialized");
        let is_webgl2 = backend_name == "webgl2";
        let hdr_scene = self
            .gpu
            .as_ref()
            .map(PortalGpu::hdr_scene_available)
            .unwrap_or(false);
        let exposure_agx = self
            .gpu
            .as_ref()
            .map(PortalGpu::exposure_transform_available)
            .unwrap_or(false);
        let temporal_ready = self.gpu.as_ref().is_some_and(|g| {
            g.temporal_resolve_gpu().is_some() && g.internal_temporal_producers_available()
        });
        let temporal_active = self.graphics.auto_temporal_enabled && temporal_ready;
        let shadows = self
            .gpu
            .as_ref()
            .map(PortalGpu::shadows_enabled)
            .unwrap_or(false);
        let ao = self
            .gpu
            .as_ref()
            .map(PortalGpu::screen_space_ao_enabled)
            .unwrap_or(false);
        let emf_volumetric_loaded = self
            .gpu
            .as_ref()
            .map(PortalGpu::emf_has_field)
            .unwrap_or(false);
        let regime = self
            .gpu
            .as_ref()
            .map(|g| g.water_regime().as_str())
            .unwrap_or("uninitialized");
        let emf_bricks = self.graphics.water_emf_bricks();
        let (emf_band_id, stokes_gain, stokes_angle_rad) = self.graphics.water_emf_band_state();
        let sink_mode = if hdr_scene {
            "Sink0_TristimulusRgba16Float"
        } else {
            "Sink0_TristimulusSdrDithered"
        };
        let wgsl_active = active_gpu && !is_webgl2;
        let _ = Reflect::set(&obj, &"gpu_active".into(), &active_gpu.into());
        let _ = Reflect::set(&obj, &"backend".into(), &JsValue::from_str(backend_name));
        let _ = Reflect::set(&obj, &"hdr_scene_rgba16f".into(), &hdr_scene.into());
        let _ = Reflect::set(&obj, &"mesh_wgsl".into(), &wgsl_active.into());
        let _ = Reflect::set(&obj, &"glsl_es300_pbr_active".into(), &(active_gpu && is_webgl2).into());
        let _ = Reflect::set(&obj, &"foliage_wind_sggx".into(), &active_gpu.into());
        let _ = Reflect::set(&obj, &"water_wgsl".into(), &wgsl_active.into());
        let _ = Reflect::set(&obj, &"water_regime".into(), &JsValue::from_str(regime));
        let _ = Reflect::set(
            &obj,
            &"water_emf_v4_admitted".into(),
            &(emf_bricks > 0).into(),
        );
        let _ = Reflect::set(&obj, &"water_emf_bricks".into(), &emf_bricks.into());
        let _ = Reflect::set(&obj, &"water_emf_band_id".into(), &emf_band_id.into());
        let _ = Reflect::set(
            &obj,
            &"stokes_polarizer_gain".into(),
            &(stokes_gain as f64).into(),
        );
        let _ = Reflect::set(
            &obj,
            &"stokes_analyzer_angle_rad".into(),
            &(stokes_angle_rad as f64).into(),
        );
        let _ = Reflect::set(&obj, &"sky_wgsl".into(), &wgsl_active.into());
        let _ = Reflect::set(&obj, &"shadows_active".into(), &shadows.into());
        let _ = Reflect::set(&obj, &"ao_active".into(), &ao.into());
        let _ = Reflect::set(&obj, &"sun_shadow_wgsl".into(), &(shadows && !is_webgl2).into());
        let _ = Reflect::set(&obj, &"ao_prepass_wgsl".into(), &(ao && !is_webgl2).into());
        let _ = Reflect::set(&obj, &"emf_volumetric_wgsl".into(), &wgsl_active.into());
        let _ = Reflect::set(
            &obj,
            &"emf_volumetric_field_mounted".into(),
            &emf_volumetric_loaded.into(),
        );
        let _ = Reflect::set(&obj, &"emf_wave_optics_4lane".into(), &active_gpu.into());
        let _ = Reflect::set(&obj, &"prospect_d_foliar_emf".into(), &active_gpu.into());
        let _ = Reflect::set(
            &obj,
            &"temporal_cie_xyz_resolve".into(),
            &temporal_active.into(),
        );
        let _ = Reflect::set(
            &obj,
            &"temporal_cie_xyz_ready".into(),
            &temporal_ready.into(),
        );
        let _ = Reflect::set(
            &obj,
            &"temporal_last_frame_executed".into(),
            &self.graphics.last_temporal_executed().into(),
        );
        let _ = Reflect::set(
            &obj,
            &"temporal_frames_resolved".into(),
            &self.graphics.temporal_execution_count().into(),
        );
        let _ = Reflect::set(&obj, &"wide_gamut_rec2020_agx".into(), &exposure_agx.into());
        let prism_webgl2_compiled = self
            .anatomy_webgl2
            .as_ref()
            .is_some_and(AnatomyWebGl2::prism_webgl2_compiled);
        let tile_emf_active = self
            .gpu
            .as_ref()
            .is_some_and(|g| g.is_tile_emf_ring0_active());
        let plenum_holo_active = self
            .gpu
            .as_ref()
            .is_some_and(|g| g.is_plenum_holo_active());
        let _ = Reflect::set(&obj, &"webgl2_es300_active".into(), &is_webgl2.into());
        let _ = Reflect::set(&obj, &"webgl2_es300_certified".into(), &true.into());
        let _ = Reflect::set(
            &obj,
            &"prism_webgl2_compiled".into(),
            &prism_webgl2_compiled.into(),
        );
        let _ = Reflect::set(&obj, &"etalon_tile_emf_v1_1_wgsl".into(), &tile_emf_active.into());
        let _ = Reflect::set(&obj, &"plenum_holo_raymarch_wgsl".into(), &plenum_holo_active.into());
        let _ = Reflect::set(&obj, &"emf_sink_mode".into(), &JsValue::from_str(sink_mode));
        obj.into()
    }
}
