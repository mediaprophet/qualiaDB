// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// SPDX-License-Identifier: MIT OR Apache-2.0
// Copyright (c) 2026 QualiaDB & Webizen Contributors (adapted from EarthCraft v0.2.0, Nerthus v2.3.1, and RustGIS v0.4.0)
//! `webizen-render` Planetary-to-Millimeter Geospatial Viewport (`SOTA-01D`):
//! - Etalon GPU CDLOD Quadtree Morphing Terrain + Crack-Free Vertical Skirts (`cdlod_pipeline`, `cdlod_math`)
//! - Etalon GPU Curved Earth-Surface PMTiles/MVT Vector Overlay & SDF Label Atlas (`vector_pipeline`, `vector_builders`, `vector_types`)
//! - Etalon GPU 6-Band Rayleigh/Mie/Ozone Planetary Horizon Limb (`limb_pipeline`)
//! - Preserved CPU re-exports: capped-angle polyline & earcut tessellation, MVT style & curved
//!   river/road labels, R-Tree screen-space collision solver, sky/water/hypsometric/picking math,
//!   and deterministic ambient vegetation/particle effects.

pub mod cdlod_math;
pub mod cdlod_pipeline;
pub mod geo_tessellation_capped;
pub mod limb_pipeline;
pub mod mvt_pmtiles_curved_labels;
pub mod sky_atmosphere_limb;
pub mod vector_builders;
pub mod vector_pipeline;
pub mod vector_types;
pub mod vegetation_effects;

#[cfg(test)]
mod validation_tests;

pub use self::geo_tessellation_capped as tessellation;
pub use self::mvt_pmtiles_curved_labels as curved_labels;
pub use self::sky_atmosphere_limb as sky_limb;

// New Etalon GPU render pipelines & `prism`-validated WGSL shaders (`SOTA-01D`)
pub use cdlod_pipeline::{
    build_cdlod_unit_patch_mesh, compute_curved_earth_drop_cpu,
    evaluate_cdlod_vertex_world_rel_cpu, max_adjacent_dem_seam_delta_m,
    prepare_cdlod_nodes_floating_origin_f64, sample_dem_bilinear_cpu, CdlodFrameUniforms,
    CdlodNodeInstanceGpu, CdlodPatchVertex, CdlodPipelineConfig, CdlodPipelineError,
    CdlodTerrainPipeline, DemHeightTexture, CDLOD_TERRAIN_WGSL, DEFAULT_CDLOD_PATCH_SUBDIVISIONS,
    DEFAULT_MAX_CDLOD_INSTANCES, MIN_CDLOD_SKIRT_DROP_M,
};
pub use limb_pipeline::{
    evaluate_limb_optical_depth_cpu, evaluate_ozone_density_cpu, AtmosphereLimbConfig,
    AtmosphereLimbPipeline, AtmosphereLimbUniforms, ATMOSPHERE_LIMB_WGSL, EARTH_BETA_OZONE_PER_M,
    EARTH_OZONE_HALF_WIDTH_M,
};
pub use vector_builders::{
    build_curved_building_extrusion_mesh, build_curved_polyline_overlay_mesh,
    mvt_tile_point_to_wgs84, pack_curved_glyph_quads_to_sdf_instances, pack_rgba8_u32,
    project_wgs84_to_floating_enu_f32, WGS84_MEAN_RADIUS_M,
};
pub use vector_pipeline::{
    SdfGlyphInstanceGpu, VectorFeatureKind, VectorOverlayPipeline, VectorOverlayUniforms,
    VectorOverlayVertex, VectorPipelineConfig, VectorPipelineError, DEFAULT_MAX_SDF_GLYPHS,
    DEFAULT_MAX_VECTOR_INDICES, DEFAULT_MAX_VECTOR_VERTICES, VECTOR_OVERLAY_WGSL,
};

// Preserved CPU re-exports for downstream compatibility
pub use geo_tessellation_capped::{
    build_terrain_patch_with_skirts, select_cdlod_quadtree_nodes, tessellate_polygon_earcut,
    tessellate_polyline_stroke_capped, CdlodNodeSpec, GeoRenderVertex, GeoTessError,
    StrokeJoinCapStyle,
};
pub use mvt_pmtiles_curved_labels::{
    evaluate_style_zoom_interpolated, layout_glyphs_along_centerline,
    solve_screen_space_label_collisions, CurvedGlyphQuad, GeoLabelError, LabelCandidate,
    PlacedLabel, RTreeNode, RTreeScreenIndex, StyleZoomStop, VectorTileLayerStyle, OFFSET_B,
    OFFSET_BL, OFFSET_BR, OFFSET_CENTER, OFFSET_L, OFFSET_R, OFFSET_T, OFFSET_TL, OFFSET_TR,
};
pub use sky_atmosphere_limb::{
    evaluate_sky_limb_and_aerial_perspective, evaluate_water_wave_and_foam,
    resolve_gpu_picking_id_aperture, shade_hypsometric_and_contours_into, AtmosphereParams,
    GeoAtmosphereError, PickingHitRecord, WaterSurfaceSample,
};
pub use vegetation_effects::{
    select_mode, stable_seed, EffectEvent, EffectPool, EffectsMode, GpuParticle, SpawnOutcome,
    SystemTelemetry, WindField, WorldFrame, DEFAULT_WORLD_SEED, MAX_AMBIENT_PARTICLES,
    MAX_EFFECT_EVENTS,
};
