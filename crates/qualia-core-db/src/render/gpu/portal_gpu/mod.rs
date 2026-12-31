// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Decomposed portal GPU lifecycle, pass dispatch, and execution submodules.

pub(super) mod anvil_profile;
pub(super) mod biome_scatter;
pub(super) mod cohort_deform;
pub(super) mod constructors;
pub(super) mod frame_graph_driver;
pub(super) mod gi_ddgi;
mod gi_ddgi_atlas;
mod gi_ddgi_pipelines;
mod gi_ray_query;
pub(super) mod gi_reflections;
mod gi_reflections_dispatch;
mod gi_reflections_pipelines;
pub(super) mod holograph;
pub(super) mod indirect_slab;
mod indirect_slab_cull;
mod indirect_slab_hzb;
mod indirect_slab_pipelines;
mod indirect_slab_record;
pub(super) mod init;
pub(super) mod init_pipelines;
mod init_resources;
pub(super) mod lighting_passes;
pub(super) mod material_variants;
pub(super) mod meshlet_dag_gpu;
#[allow(unused_imports)]
pub use material_variants::{
    count_state_switches, resolve_iovr_override_flags, sort_draw_calls, BoundedPsoKeyRegistry,
    DrawSortKey, MaterialVariantError, MaterialVariantKey, MaterialVariantSlot,
    MaterialVariantTable, PsoKeyRegistryError, StateSwitchStats, UberShaderFeatureMask,
    MAX_UBER_PSO_KEYS, MAX_VARIANT_SLOTS,
};
pub(super) mod msaa_foliage;
pub(super) mod picking;
pub(super) mod post_optics;
pub(super) mod pso_cache;
pub(super) mod plenum_holo_pass;
pub(super) mod readback;
pub(super) mod refraction_glass;
mod refraction_glass_pipelines;
pub(super) mod render_frame;
mod render_frame_bloom;
mod render_frame_hdr;
mod render_frame_sdr;
mod section_plane;
pub(super) mod settings;
pub(super) mod skinning;
pub(super) mod skinning_plan;
pub(super) mod slot_buffers;
pub(super) mod sota16_bundle;
pub(super) mod svt;
mod svt_atlas;
mod svt_feedback;
pub(super) mod tensor_data;
pub(super) mod terrain;
pub(super) mod terrain_rvt;
mod terrain_textures;
pub(super) mod thermal_emf;
pub(super) mod tile_emf_ring0;
pub(super) mod uniforms;
pub(super) mod verification;
pub(super) mod volumetric_fog;
mod volumetric_fog_composite;
pub(super) mod volumetric_fog_plume;
pub(super) mod wind_field;

/// Canonical vertical field of view in radians matching `CAMERA_TAN_HALF_FOV` (`tan(pi/8)`).
pub const PORTAL_FOV_Y_RAD: f32 = core::f32::consts::FRAC_PI_4;

#[cfg(all(test, not(target_arch = "wasm32")))]
pub(super) mod tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod sota01b_tests;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod sota01c_gpu_slot_tests;

/// Effective read-only storage buffer binding limit in bytes.
///
/// On backends without native SSBOs (WebGL2/GLES with `READ_ONLY_STORAGE_EMULATION`),
/// `max_storage_buffer_binding_size` is `0`, while `etalon-core` admits read-only storage
/// bindings up to the `RGBA32UI` 2D shadow texture capacity (`max_texture_dimension_2d^2 * 16`).
pub(super) fn effective_readonly_storage_binding_size(device: &etalon::Device) -> u64 {
    let limits = device.limits();
    let native = u64::from(limits.max_storage_buffer_binding_size);
    if native > 0 {
        return native;
    }
    let dim = u64::from(limits.max_texture_dimension_2d);
    dim.saturating_mul(dim)
        .saturating_mul(16)
        .min(i32::MAX as u64)
}
