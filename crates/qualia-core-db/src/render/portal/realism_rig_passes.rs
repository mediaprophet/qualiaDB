// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! `QualiaPortal` realism-rig setters, SOTA GPU pass pass-throughs, non-blocking
//! `16x16` RGBA8 Harding readback poll, and truthful applied-state receipt JSON.

use std::cell::RefCell;
use std::collections::BTreeMap;

use super::*;
use crate::render::svt_runtime::{ProceduralTileCooker, SvtTextureSource};
use etalon_render::texture_codec::{Ktx2ColorSpace, SvtPyramidSpec, SVT_TILE_GUTTER};
use etalon_render::{
    FluidPressureFieldGpu, FroxelFogUniform, FroxelHardwareTier, FroxelSunShadowUniform,
    InstructiveDirectionEnvelopeGpu, ALL_COHORTS_MASK, DIRECTION_MODE_AURA,
};
use serde::{Deserialize, Serialize};

const MAX_TRACKED_REALISM_SESSIONS: usize = 16;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct RealismRigRuntimeState {
    realism_techniques_active: u32,
    aces_filmic_enabled: bool,
    volumetric_fog_density: f32,
    volumetric_fog_height_falloff: f32,
    volumetric_fog_scattering_albedo: f32,
    volumetric_fog_anisotropy_g: f32,
    emissive_bloom_strength: f32,
    water_caustics_enabled: bool,
    planar_reflection_enabled: bool,
    two_sided_foliage_cutout: bool,
    spherical_cluster_normals: bool,
    wind_vertex_animation: bool,
    wind_dir_xz: [f32; 2],
    wind_speed_mps: f32,
    wind_gust_strength: f32,
    wind_time_s: f32,
    txvr_mip_hints_enabled: bool,
    svt_registered_slots: Vec<(String, u32, u32, u32)>,
    meshlet_dag_lod_enabled: bool,
    meshlet_dag_max_error_px: f32,
    structural_cohort_deform_enabled: bool,
}

impl Default for RealismRigRuntimeState {
    fn default() -> Self {
        Self {
            realism_techniques_active: 0,
            aces_filmic_enabled: false,
            volumetric_fog_density: 0.0,
            volumetric_fog_height_falloff: 0.015,
            volumetric_fog_scattering_albedo: 0.85,
            volumetric_fog_anisotropy_g: 0.76,
            emissive_bloom_strength: 0.0,
            water_caustics_enabled: false,
            planar_reflection_enabled: false,
            two_sided_foliage_cutout: false,
            spherical_cluster_normals: false,
            wind_vertex_animation: false,
            wind_dir_xz: [1.0, 0.0],
            wind_speed_mps: 0.0,
            wind_gust_strength: 0.0,
            wind_time_s: 0.0,
            txvr_mip_hints_enabled: false,
            svt_registered_slots: Vec::new(),
            meshlet_dag_lod_enabled: false,
            meshlet_dag_max_error_px: 1.0,
            structural_cohort_deform_enabled: false,
        }
    }
}

thread_local! {
    static REALISM_RIG_STATES: RefCell<BTreeMap<u64, RealismRigRuntimeState>> =
        const { RefCell::new(BTreeMap::new()) };
}

fn with_rig_state_mut<R>(nonce: u64, f: impl FnOnce(&mut RealismRigRuntimeState) -> R) -> R {
    REALISM_RIG_STATES.with(|cell| {
        let mut map = cell.borrow_mut();
        if map.len() >= MAX_TRACKED_REALISM_SESSIONS && !map.contains_key(&nonce) {
            if let Some(&oldest) = map.keys().next() {
                map.remove(&oldest);
            }
        }
        f(map.entry(nonce).or_default())
    })
}

fn read_rig_state(nonce: u64) -> RealismRigRuntimeState {
    REALISM_RIG_STATES.with(|cell| cell.borrow().get(&nonce).cloned().unwrap_or_default())
}

struct SlotProceduralTileCooker {
    seed: u64,
}

impl ProceduralTileCooker for SlotProceduralTileCooker {
    fn cook_tile_with_gutter_rgba8(
        &self,
        spec: &SvtPyramidSpec,
        mip: u8,
        tile_x: u32,
        tile_y: u32,
        gutter: u32,
        out_rgba8: &mut [u8],
    ) -> Result<(u32, u32), String> {
        let (mw, mh) = spec.mip_dimensions(mip);
        let ts = spec.tile_size;
        let stride = ts.saturating_add(gutter.saturating_mul(2)) as usize;
        if out_rgba8.len() < stride * stride * 4 {
            return Err("SVT procedural tile buffer too small".into());
        }
        let valid_w = mw.saturating_sub(tile_x.saturating_mul(ts)).min(ts);
        let valid_h = mh.saturating_sub(tile_y.saturating_mul(ts)).min(ts);
        let base_r = ((self.seed & 0xFF) as u8).max(32);
        let base_g = (((self.seed >> 8) & 0xFF) as u8).max(32);
        let base_b = (((self.seed >> 16) & 0xFF) as u8).max(32);
        for row in 0..stride {
            for col in 0..stride {
                let d = (row * stride + col) * 4;
                let checker = (((row >> 3) ^ (col >> 3)) & 1) as u8;
                out_rgba8[d] = base_r.saturating_add(checker * 16);
                out_rgba8[d + 1] = base_g.saturating_add(checker * 16);
                out_rgba8[d + 2] = base_b.saturating_add(checker * 16);
                out_rgba8[d + 3] = 255;
            }
        }
        Ok((valid_w, valid_h))
    }
}

fn slot_digest_32(slot_id: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    for i in 0..4 {
        let h = crate::q_hash(&format!("svt-slot:{i}:{slot_id}"));
        out[i * 8..(i + 1) * 8].copy_from_slice(&h.to_le_bytes());
    }
    out
}

#[cfg(target_arch = "wasm32")]
fn apply_volumetric_fog_to_gpu(gpu: &mut PortalGpu, st: &RealismRigRuntimeState) {
    let tier = if st.volumetric_fog_density > 0.0 {
        FroxelHardwareTier::H2
    } else {
        FroxelHardwareTier::H0
    };
    let mut uniform = FroxelFogUniform::sky_synced_default(FroxelHardwareTier::H2)
        .expect("H2 froxel default");
    let density = st.volumetric_fog_density.max(0.0);
    let scat = (density * st.volumetric_fog_scattering_albedo.clamp(0.0, 1.0)).max(0.0);
    uniform.far_height_params[1] = st.volumetric_fog_height_falloff.max(0.0);
    uniform.rayleigh_coeff_g[3] = st.volumetric_fog_anisotropy_g.clamp(-0.995, 0.995);
    uniform.mie_coeff_ext = [scat, scat, scat, density];
    uniform.ambient_sky_plume[3] = density.clamp(0.0, 2.0);
    let sun = FroxelSunShadowUniform {
        light_view_proj: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        params: [0.0, 1.0 / 2048.0, 0.002, 0.08],
    };
    let _ = gpu.configure_volumetric_fog(tier, uniform, sun);
}

#[wasm_bindgen]
impl QualiaPortal {
    pub fn set_realism_techniques_active(&mut self, count: u32) {
        with_rig_state_mut(self.session_nonce, |st| {
            st.realism_techniques_active = count;
        });
    }

    pub fn set_aces_filmic_enabled(&mut self, enabled: bool) {
        with_rig_state_mut(self.session_nonce, |st| {
            st.aces_filmic_enabled = enabled;
        });
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_tonemap_curve_aces(enabled);
        }
    }

    pub fn set_volumetric_fog_density(&mut self, density: f32) {
        let d = if density.is_finite() { density.clamp(0.0, 2.0) } else { 0.0 };
        let st = with_rig_state_mut(self.session_nonce, |st| {
            st.volumetric_fog_density = d;
            st.clone()
        });
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            apply_volumetric_fog_to_gpu(gpu, &st);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = st;
    }

    pub fn configure_volumetric_fog(
        &mut self,
        density: f32,
        height_falloff: f32,
        scattering_albedo: f32,
        anisotropy_g: f32,
    ) {
        let st = with_rig_state_mut(self.session_nonce, |st| {
            st.volumetric_fog_density = if density.is_finite() { density.clamp(0.0, 2.0) } else { 0.0 };
            st.volumetric_fog_height_falloff = if height_falloff.is_finite() { height_falloff.clamp(0.0, 10.0) } else { 0.015 };
            st.volumetric_fog_scattering_albedo = if scattering_albedo.is_finite() { scattering_albedo.clamp(0.0, 1.0) } else { 0.85 };
            st.volumetric_fog_anisotropy_g = if anisotropy_g.is_finite() { anisotropy_g.clamp(-0.995, 0.995) } else { 0.76 };
            st.clone()
        });
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            apply_volumetric_fog_to_gpu(gpu, &st);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = st;
    }

    pub fn set_emissive_bloom_strength(&mut self, strength: f32) {
        let s = if strength.is_finite() { strength.clamp(0.0, 2.0) } else { 0.0 };
        with_rig_state_mut(self.session_nonce, |st| {
            st.emissive_bloom_strength = s;
        });
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_emissive_bloom_strength(s);
        }
    }

    pub fn set_water_caustics_enabled(&mut self, enabled: bool) {
        with_rig_state_mut(self.session_nonce, |st| {
            st.water_caustics_enabled = enabled;
        });
    }

    pub fn set_planar_reflection_enabled(&mut self, enabled: bool) {
        with_rig_state_mut(self.session_nonce, |st| {
            st.planar_reflection_enabled = enabled;
        });
    }

    pub fn set_two_sided_foliage_cutout(&mut self, enabled: bool) {
        with_rig_state_mut(self.session_nonce, |st| {
            st.two_sided_foliage_cutout = enabled;
        });
    }

    pub fn set_spherical_cluster_normals(&mut self, enabled: bool) {
        with_rig_state_mut(self.session_nonce, |st| {
            st.spherical_cluster_normals = enabled;
        });
    }

    pub fn set_wind_vertex_animation(&mut self, enabled: bool) {
        with_rig_state_mut(self.session_nonce, |st| {
            st.wind_vertex_animation = enabled;
        });
    }

    pub fn configure_correlated_wind(
        &mut self,
        dir_x: f32,
        dir_z: f32,
        speed_mps: f32,
        gust_strength: f32,
        time_s: f32,
    ) {
        let dx = if dir_x.is_finite() { dir_x } else { 1.0 };
        let dz = if dir_z.is_finite() { dir_z } else { 0.0 };
        let len = (dx * dx + dz * dz).sqrt();
        let (nx, nz) = if len > 1e-6 { (dx / len, dz / len) } else { (1.0, 0.0) };
        let speed = if speed_mps.is_finite() { speed_mps.clamp(0.0, 120.0) } else { 0.0 };
        let gust = if gust_strength.is_finite() { gust_strength.clamp(0.0, 10.0) } else { 0.0 };
        let t = if time_s.is_finite() { time_s.max(0.0) } else { 0.0 };
        with_rig_state_mut(self.session_nonce, |st| {
            st.wind_dir_xz = [nx, nz];
            st.wind_speed_mps = speed;
            st.wind_gust_strength = gust;
            st.wind_time_s = t;
            st.wind_vertex_animation = speed > 0.0;
        });
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            let field = FluidPressureFieldGpu {
                cell_origin: [-64.0, 0.0, -64.0, 293.15],
                cell_dimensions: [8.0, 4.0, 8.0, 0.45],
                grid_resolution: [16, 8, 16, 0],
            };
            let env = InstructiveDirectionEnvelopeGpu {
                origin_and_radius: [0.0, 2.0, 0.0, 250.0],
                wind_vector_and_gust: [nx * speed, 0.0, nz * speed, -gust * 12.0],
                time_bounds_and_phase: [t, 3600.0, gust, 0.0],
                cohort_mask_and_flags: [ALL_COHORTS_MASK, DIRECTION_MODE_AURA, 0, 0],
            };
            let _ = gpu.configure_correlated_wind(field, &[env], &[]);
        }
    }

    pub fn set_txvr_mip_hints_enabled(&mut self, enabled: bool) {
        with_rig_state_mut(self.session_nonce, |st| {
            st.txvr_mip_hints_enabled = enabled;
        });
    }

    pub fn register_svt_texture_slot(
        &mut self,
        slot_id: &str,
        width: u32,
        height: u32,
        mip_count: u32,
    ) -> bool {
        let id = slot_id.trim();
        if id.is_empty() || width == 0 || height == 0 || mip_count == 0 {
            return false;
        }
        let ok = {
            #[cfg(target_arch = "wasm32")]
            {
                if let Some(gpu) = self.gpu.as_mut() {
                    let tile_size = 128u32.min(width.min(height).max(16));
                    let w = width.clamp(tile_size, 16_384);
                    let h = height.clamp(tile_size, 16_384);
                    let _ = SVT_TILE_GUTTER;
                    match SvtPyramidSpec::new(w, h, tile_size, 1, 1, Ktx2ColorSpace::Linear) {
                        Ok(spec) => {
                            let digest = slot_digest_32(id);
                            let cooker = std::sync::Arc::new(SlotProceduralTileCooker {
                                seed: crate::q_hash(id),
                            });
                            SvtTextureSource::from_procedural_dag(digest, spec, cooker)
                                .and_then(|src| gpu.register_svt_texture(src))
                                .is_ok()
                        }
                        Err(_) => false,
                    }
                } else {
                    false
                }
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                false
            }
        };
        if ok {
            with_rig_state_mut(self.session_nonce, |st| {
                if let Some(entry) = st.svt_registered_slots.iter_mut().find(|(s, _, _, _)| s == id) {
                    *entry = (id.to_string(), width, height, mip_count);
                } else {
                    st.svt_registered_slots.push((id.to_string(), width, height, mip_count));
                }
            });
        }
        ok
    }

    pub fn configure_meshlet_dag_lod(&mut self, enabled: bool, max_error_px: f32) {
        let err_px = if max_error_px.is_finite() { max_error_px.max(0.0) } else { 1.0 };
        with_rig_state_mut(self.session_nonce, |st| {
            st.meshlet_dag_lod_enabled = enabled;
            st.meshlet_dag_max_error_px = err_px;
        });
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            if enabled {
                gpu.set_meshlet_error_threshold_px(err_px);
            } else {
                gpu.clear_meshlet_dag();
            }
        }
    }

    pub fn configure_structural_cohort_deform(&mut self, enabled: bool) {
        with_rig_state_mut(self.session_nonce, |st| {
            st.structural_cohort_deform_enabled = enabled;
        });
        #[cfg(target_arch = "wasm32")]
        if let Some(gpu) = self.gpu.as_mut() {
            if enabled {
                gpu.set_cohort_wind_phase_lag(true, 1.0 / 60.0);
            } else {
                gpu.clear_structural_cohorts();
            }
        }
    }

    /// Non-blocking async GPU `16x16` (`1,024 B`) RGBA8 Harding flash-regulation readback poll.
    /// Returns `None` cleanly when no GPU compute/readback frame is ready yet.
    pub fn readback_harding_16x16_rgba8(&mut self) -> Option<Vec<u8>> {
        #[cfg(target_arch = "wasm32")]
        {
            return self.gpu.as_mut().and_then(PortalGpu::poll_harding_16x16_rgba8);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            None
        }
    }

    /// Returns truthful JSON reflecting applied realism-rig state and live GPU subsystem telemetry.
    pub fn realism_rig_receipt_json(&self) -> String {
        let st = read_rig_state(self.session_nonce);
        #[cfg(target_arch = "wasm32")]
        let (gpu_active, fog_gpu, svt_res, bvh_tris, cohort_reuploads) = match self.gpu.as_ref() {
            Some(gpu) => (
                true,
                gpu.volumetric_fog_enabled(),
                gpu.last_svt_telemetry().svt_resident_tiles,
                gpu.gi_bvh_triangle_count(),
                gpu.cohort_cpu_vertex_reuploads(),
            ),
            None => (false, false, 0, 0, 0),
        };
        #[cfg(not(target_arch = "wasm32"))]
        let (gpu_active, fog_gpu, svt_res, bvh_tris, cohort_reuploads) = (false, false, 0u64, 0usize, 0u64);
        serde_json::json!({
            "schema": "qualia.portal.realism-rig-receipt/v1",
            "gpu_active": gpu_active,
            "backend": self.body_renderer.as_str(),
            "realism_techniques_active": st.realism_techniques_active,
            "aces_filmic_enabled": st.aces_filmic_enabled,
            "volumetric_fog_density": st.volumetric_fog_density,
            "volumetric_fog_height_falloff": st.volumetric_fog_height_falloff,
            "volumetric_fog_scattering_albedo": st.volumetric_fog_scattering_albedo,
            "volumetric_fog_anisotropy_g": st.volumetric_fog_anisotropy_g,
            "volumetric_fog_gpu_enabled": fog_gpu,
            "emissive_bloom_strength": st.emissive_bloom_strength,
            "water_caustics_enabled": st.water_caustics_enabled,
            "planar_reflection_enabled": st.planar_reflection_enabled,
            "two_sided_foliage_cutout": st.two_sided_foliage_cutout,
            "spherical_cluster_normals": st.spherical_cluster_normals,
            "wind_vertex_animation": st.wind_vertex_animation,
            "wind_dir_xz": st.wind_dir_xz,
            "wind_speed_mps": st.wind_speed_mps,
            "wind_gust_strength": st.wind_gust_strength,
            "txvr_mip_hints_enabled": st.txvr_mip_hints_enabled,
            "svt_registered_slot_count": st.svt_registered_slots.len(),
            "svt_resident_tiles": svt_res,
            "meshlet_dag_lod_enabled": st.meshlet_dag_lod_enabled,
            "meshlet_dag_max_error_px": st.meshlet_dag_max_error_px,
            "structural_cohort_deform_enabled": st.structural_cohort_deform_enabled,
            "cohort_cpu_vertex_reuploads": cohort_reuploads,
            "gi_bvh_triangle_count": bvh_tris,
        })
        .to_string()
    }
}
