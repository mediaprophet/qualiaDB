// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! CPU math, GPU ABI structs, unit-patch + skirt mesh builder, and floating-origin
//! helpers for the CDLOD quadtree terrain pipeline (`cdlod_math.rs`).

use bytemuck::{Pod, Zeroable};
use etalon_render::geo_viewport::tessellation::CdlodNodeSpec;

/// Default even subdivision count per CDLOD patch edge (`32 x 32` quads + 4-edge skirt ring).
pub const DEFAULT_CDLOD_PATCH_SUBDIVISIONS: u32 = 32;
/// Default maximum resident CDLOD quadtree node instances per draw call.
pub const DEFAULT_MAX_CDLOD_INSTANCES: u32 = 2048;
/// Minimum recommended vertical skirt drop in metres (`>= 1.5 m`) sealing tile/mip seams.
pub const MIN_CDLOD_SKIRT_DROP_M: f32 = 1.5;

/// Shared unit-patch vertex (`24` bytes) replicated across all CDLOD quadtree instances.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct CdlodPatchVertex {
    /// Normalized `[0, 1]^2` grid coordinate inside the quadtree patch.
    pub grid_uv: [f32; 2],
    /// Even/odd grid parity `((ix & 1) as f32, (iy & 1) as f32)` for parent-LOD vertex snapping.
    pub morph_parity: [f32; 2],
    /// `[skirt_weight (0.0 surface, 1.0 skirt bottom), side_code (0 surface, 1 -Z, 2 +Z, 3 -X, 4 +X)]`.
    pub skirt_info: [f32; 2],
}

const _: () = assert!(core::mem::size_of::<CdlodPatchVertex>() == 24);

/// Per-instance GPU CDLOD quadtree node descriptor (`64` bytes, `f64 -> f32` floating-origin relative).
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct CdlodNodeInstanceGpu {
    /// `[rel_east_m, rel_base_up_m, rel_z_m, patch_size_m]` relative to `f64` floating origin.
    pub rel_origin_and_size: [f32; 4],
    /// `[uv_min_x, uv_min_y, uv_span_x, uv_span_y]` inside the bound `.f32` DEM texture.
    pub dem_uv_rect: [f32; 4],
    /// `[morph_start_m, morph_end_m, skirt_drop_m, lod_level_f32]`.
    pub morph_skirt_lod: [f32; 4],
    /// `[height_scale, height_bias_m, dem_texel_world_m, moisture_weight]`.
    pub elevation_and_layer: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<CdlodNodeInstanceGpu>() == 64);

/// `std140`-aligned `160`-byte frame uniform block for `cdlod_terrain.wgsl`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct CdlodFrameUniforms {
    pub view_proj: [[f32; 4]; 4],
    pub camera_rel_pos_and_planet_r: [f32; 4],
    pub sun_dir_and_intensity: [f32; 4],
    pub splat_elev_params: [f32; 4],
    pub aerial_inscatter_and_haze: [f32; 4],
    pub grid_and_flags: [f32; 4],
    pub subsurface_cutaway: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<CdlodFrameUniforms>() == 160);

impl Default for CdlodFrameUniforms {
    fn default() -> Self {
        Self {
            view_proj: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
            camera_rel_pos_and_planet_r: [0.0, 2.0, 0.0, 6_371_008.8],
            sun_dir_and_intensity: [0.35, 0.86, 0.37, 1.35],
            splat_elev_params: [0.0, 2_228.0, 10.0, 0.35],
            aerial_inscatter_and_haze: [0.58, 0.72, 0.88, 2.4e-5],
            grid_and_flags: [
                1.0 / DEFAULT_CDLOD_PATCH_SUBDIVISIONS as f32,
                0.82,
                1.0,
                0.22,
            ],
            subsurface_cutaway: [0.0, 0.0, 2.0, 0.0],
        }
    }
}

/// Fail-closed validation and GPU upload errors for `CdlodTerrainPipeline`.
#[derive(Debug, Clone, PartialEq)]
pub enum CdlodPipelineError {
    InvalidSubdivisions(u32),
    InvalidDemDimensions { width: u32, height: u32, len: usize },
    NonFiniteDemSample { index: usize },
    InstanceCapacityExceeded { requested: usize, capacity: u32 },
}

impl core::fmt::Display for CdlodPipelineError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::InvalidSubdivisions(n) => {
                write!(f, "CDLOD subdivisions ({n}) must be an even integer >= 2")
            }
            Self::InvalidDemDimensions { width, height, len } => write!(
                f,
                "invalid .f32 DEM dimensions {width}x{height} for slice length {len}"
            ),
            Self::NonFiniteDemSample { index } => {
                write!(f, "non-finite .f32 DEM elevation sample at index {index}")
            }
            Self::InstanceCapacityExceeded {
                requested,
                capacity,
            } => write!(
                f,
                "CDLOD instance count {requested} exceeds pipeline capacity {capacity}"
            ),
        }
    }
}

impl std::error::Error for CdlodPipelineError {}

/// Pipeline creation descriptor for `CdlodTerrainPipeline`.
#[derive(Debug, Clone, Copy)]
pub struct CdlodPipelineConfig {
    pub color_format: etalon::TextureFormat,
    pub depth_format: Option<etalon::TextureFormat>,
    pub reverse_z: bool,
    pub sample_count: u32,
    pub grid_subdivisions: u32,
    pub max_instances: u32,
}

impl Default for CdlodPipelineConfig {
    fn default() -> Self {
        Self {
            color_format: etalon::TextureFormat::Rgba8Unorm,
            depth_format: Some(etalon::TextureFormat::Depth32Float),
            reverse_z: true,
            sample_count: 1,
            grid_subdivisions: DEFAULT_CDLOD_PATCH_SUBDIVISIONS,
            max_instances: DEFAULT_MAX_CDLOD_INSTANCES,
        }
    }
}

/// Build the normalized `(N+1) x (N+1)` CDLOD unit patch mesh plus its crack-free 4-edge vertical skirt.
///
/// `subdivisions` MUST be an even integer `>= 2` so odd grid vertices snap cleanly onto parent-LOD
/// even vertices at `morph_k = 1.0`, while skirt bottom vertices share exact `grid_uv` and `morph_parity`.
/// Winding is CCW outward in right-handed `(+X East, +Y Up, +Z South)`.
pub fn build_cdlod_unit_patch_mesh(
    subdivisions: u32,
) -> Result<(Vec<CdlodPatchVertex>, Vec<u32>), CdlodPipelineError> {
    if subdivisions < 2 || subdivisions % 2 != 0 {
        return Err(CdlodPipelineError::InvalidSubdivisions(subdivisions));
    }
    let side = (subdivisions + 1) as usize;
    let total_verts = side * side + 4 * side;
    let total_indices =
        (subdivisions as usize * subdivisions as usize + 4 * subdivisions as usize) * 6;
    let mut verts = Vec::with_capacity(total_verts);
    let mut indices = Vec::with_capacity(total_indices);
    let inv = 1.0 / subdivisions as f32;

    for iy in 0..=subdivisions {
        for ix in 0..=subdivisions {
            verts.push(CdlodPatchVertex {
                grid_uv: [ix as f32 * inv, iy as f32 * inv],
                morph_parity: [(ix & 1) as f32, (iy & 1) as f32],
                skirt_info: [0.0, 0.0],
            });
        }
    }

    let s_u32 = side as u32;
    for iy in 0..subdivisions {
        for ix in 0..subdivisions {
            let i00 = iy * s_u32 + ix;
            let i10 = i00 + 1;
            let i01 = i00 + s_u32;
            let i11 = i01 + 1;
            indices.extend_from_slice(&[i00, i01, i10, i10, i01, i11]);
        }
    }

    // 4 perimeter vertical skirts (side 1: -Z, side 2: +Z, side 3: -X, side 4: +X)
    let edges: [(u32, f32, bool); 4] = [
        (0, 1.0, false),
        (1, 2.0, true),
        (2, 3.0, true),
        (3, 4.0, false),
    ];
    for (edge_kind, side_code, reverse_winding) in edges {
        let base_bot = verts.len() as u32;
        for step in 0..=subdivisions {
            let top_idx = match edge_kind {
                0 => step,
                1 => subdivisions * s_u32 + step,
                2 => step * s_u32,
                _ => step * s_u32 + subdivisions,
            };
            let top_v = verts[top_idx as usize];
            verts.push(CdlodPatchVertex {
                grid_uv: top_v.grid_uv,
                morph_parity: top_v.morph_parity,
                skirt_info: [1.0, side_code],
            });
        }
        for step in 0..subdivisions {
            let t0 = match edge_kind {
                0 => step,
                1 => subdivisions * s_u32 + step,
                2 => step * s_u32,
                _ => step * s_u32 + subdivisions,
            };
            let t1 = match edge_kind {
                0 | 1 => t0 + 1,
                _ => t0 + s_u32,
            };
            let b0 = base_bot + step;
            let b1 = base_bot + step + 1;
            if reverse_winding {
                indices.extend_from_slice(&[t0, b0, t1, t1, b0, b1]);
            } else {
                indices.extend_from_slice(&[t0, t1, b0, t1, b1, b0]);
            }
        }
    }

    Ok((verts, indices))
}

/// CPU bilinear `.f32` DEM sampler matching `cdlod_terrain.wgsl::sample_dem_bilinear`.
pub fn sample_dem_bilinear_cpu(dem: &[f32], width: u32, height: u32, uv: [f32; 2]) -> f32 {
    if dem.is_empty() || width == 0 || height == 0 {
        return 0.0;
    }
    let max_x = width.saturating_sub(1);
    let max_y = height.saturating_sub(1);
    let u = uv[0].clamp(0.0, 1.0) * max_x as f32;
    let v = uv[1].clamp(0.0, 1.0) * max_y as f32;
    let x0 = (u.floor() as u32).min(max_x);
    let y0 = (v.floor() as u32).min(max_y);
    let x1 = (x0 + 1).min(max_x);
    let y1 = (y0 + 1).min(max_y);
    let fx = u - x0 as f32;
    let fy = v - y0 as f32;
    let w = width as usize;
    let h00 = dem[y0 as usize * w + x0 as usize];
    let h10 = dem[y0 as usize * w + x1 as usize];
    let h01 = dem[y1 as usize * w + x0 as usize];
    let h11 = dem[y1 as usize * w + x1 as usize];
    let hx0 = h00 + (h10 - h00) * fx;
    let hx1 = h01 + (h11 - h01) * fx;
    hx0 + (hx1 - hx0) * fy
}

/// Cancellation-free spherical Earth curvature drop matching `cdlod_terrain.wgsl::compute_curved_earth_drop_m`.
#[inline]
pub fn compute_curved_earth_drop_cpu(horiz_dist_sq_m2: f32, planet_radius_m: f32) -> f32 {
    if planet_radius_m <= 1000.0 {
        return 0.0;
    }
    let ratio_sq = (horiz_dist_sq_m2 / (planet_radius_m * planet_radius_m)).min(1.0);
    -horiz_dist_sq_m2 / (planet_radius_m * (1.0 + (1.0 - ratio_sq).max(0.0).sqrt()))
}

/// Evaluate the exact morphed render-relative 3D vertex position on CPU matching `vs_cdlod_terrain`.
pub fn evaluate_cdlod_vertex_world_rel_cpu(
    vert: &CdlodPatchVertex,
    inst: &CdlodNodeInstanceGpu,
    frame: &CdlodFrameUniforms,
    dem: &[f32],
    dem_w: u32,
    dem_h: u32,
) -> ([f32; 3], f32) {
    let patch_size = inst.rel_origin_and_size[3];
    let unmorphed_x = inst.rel_origin_and_size[0] + vert.grid_uv[0] * patch_size;
    let unmorphed_z = inst.rel_origin_and_size[2] + vert.grid_uv[1] * patch_size;
    let unmorphed_uv = [
        inst.dem_uv_rect[0] + vert.grid_uv[0] * inst.dem_uv_rect[2],
        inst.dem_uv_rect[1] + vert.grid_uv[1] * inst.dem_uv_rect[3],
    ];
    let prelim_h = sample_dem_bilinear_cpu(dem, dem_w, dem_h, unmorphed_uv)
        * inst.elevation_and_layer[0]
        + inst.elevation_and_layer[1];
    let cam = frame.camera_rel_pos_and_planet_r;
    let dx0 = unmorphed_x - cam[0];
    let dy0 = (inst.rel_origin_and_size[1] + prelim_h) - cam[1];
    let dz0 = unmorphed_z - cam[2];
    let dist_to_cam = (dx0 * dx0 + dy0 * dy0 + dz0 * dz0).sqrt();

    let morph_start = inst.morph_skirt_lod[0];
    let morph_end = inst.morph_skirt_lod[1];
    let morph_k = if morph_end > morph_start + 1.0e-4 {
        ((dist_to_cam - morph_start) / (morph_end - morph_start)).clamp(0.0, 1.0)
    } else {
        morph_start.clamp(0.0, 1.0)
    };

    let inv_sub = frame.grid_and_flags[0];
    let morphed_grid_uv = [
        (vert.grid_uv[0] - morph_k * vert.morph_parity[0] * inv_sub).clamp(0.0, 1.0),
        (vert.grid_uv[1] - morph_k * vert.morph_parity[1] * inv_sub).clamp(0.0, 1.0),
    ];
    let morphed_dem_uv = [
        inst.dem_uv_rect[0] + morphed_grid_uv[0] * inst.dem_uv_rect[2],
        inst.dem_uv_rect[1] + morphed_grid_uv[1] * inst.dem_uv_rect[3],
    ];
    let elev_m = sample_dem_bilinear_cpu(dem, dem_w, dem_h, morphed_dem_uv)
        * inst.elevation_and_layer[0]
        + inst.elevation_and_layer[1];
    let hx = inst.rel_origin_and_size[0] + morphed_grid_uv[0] * patch_size;
    let hz = inst.rel_origin_and_size[2] + morphed_grid_uv[1] * patch_size;
    let curve_drop = if frame.grid_and_flags[2] > 0.5 {
        let cdx = hx - cam[0];
        let cdz = hz - cam[2];
        compute_curved_earth_drop_cpu(cdx * cdx + cdz * cdz, cam[3])
    } else {
        0.0
    };
    let skirt_drop = vert.skirt_info[0] * inst.morph_skirt_lod[2];
    (
        [
            hx,
            inst.rel_origin_and_size[1] + elev_m + curve_drop - skirt_drop,
            hz,
        ],
        morph_k,
    )
}

/// Convert selected [`CdlodNodeSpec`] quadtree leaves into floating-origin relative
/// [`CdlodNodeInstanceGpu`] records by subtracting `floating_origin_enu_f64` in `f64` BEFORE `f32` cast.
pub fn prepare_cdlod_nodes_floating_origin_f64(
    nodes: &[CdlodNodeSpec],
    tile_origin_east_north_f64: [f64; 2],
    tile_extent_m_f64: f64,
    floating_origin_enu_f64: [f64; 3],
    skirt_drop_m: f32,
    dem_texel_world_m: f32,
) -> Vec<CdlodNodeInstanceGpu> {
    let inv_tile = if tile_extent_m_f64.abs() > 1.0e-6 {
        1.0 / tile_extent_m_f64
    } else {
        1.0
    };
    let safe_skirt = skirt_drop_m.max(MIN_CDLOD_SKIRT_DROP_M);
    let mut out = Vec::with_capacity(nodes.len());
    for node in nodes {
        let node_east_f64 = tile_origin_east_north_f64[0] + node.min_xy[0] as f64;
        let node_north_f64 = tile_origin_east_north_f64[1] + node.min_xy[1] as f64;
        let rel_east = (node_east_f64 - floating_origin_enu_f64[0]) as f32;
        let rel_up_base = (-floating_origin_enu_f64[1]) as f32;
        let rel_north = (node_north_f64 - floating_origin_enu_f64[2]) as f32;

        let u0 = ((node.min_xy[0] as f64) * inv_tile).clamp(0.0, 1.0) as f32;
        let v0 = ((node.min_xy[1] as f64) * inv_tile).clamp(0.0, 1.0) as f32;
        let span = ((node.size_m as f64) * inv_tile).clamp(0.0, 1.0) as f32;

        out.push(CdlodNodeInstanceGpu {
            rel_origin_and_size: [rel_east, rel_up_base, rel_north, node.size_m],
            dem_uv_rect: [u0, v0, span, span],
            // Direct morph factor mode when morph_end <= morph_start
            morph_skirt_lod: [
                node.morph_factor.clamp(0.0, 1.0),
                0.0,
                safe_skirt,
                node.lod_level as f32,
            ],
            elevation_and_layer: [1.0, 0.0, dem_texel_world_m.max(0.25), 0.35],
        });
    }
    out
}

/// Measure the maximum elevation delta (metres) across the shared border of two adjacent `.f32` DEM tiles.
pub fn max_adjacent_dem_seam_delta_m(
    west_or_south_dem: &[f32],
    east_or_north_dem: &[f32],
    side_samples: usize,
    horizontal_east_west_join: bool,
) -> Option<f32> {
    if side_samples == 0
        || west_or_south_dem.len() < side_samples * side_samples
        || east_or_north_dem.len() < side_samples * side_samples
    {
        return None;
    }
    let mut max_delta = 0.0_f32;
    for i in 0..side_samples {
        let (a, b) = if horizontal_east_west_join {
            (
                west_or_south_dem[i * side_samples + (side_samples - 1)],
                east_or_north_dem[i * side_samples],
            )
        } else {
            (
                west_or_south_dem[(side_samples - 1) * side_samples + i],
                east_or_north_dem[i],
            )
        };
        max_delta = max_delta.max((a - b).abs());
    }
    Some(max_delta)
}
