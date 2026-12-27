// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Curved Earth-Surface PMTiles/MVT Vector Mesh & SDF Label Instance Builders (`vector_builders.rs`).
//!
//! Projects Web Mercator MVT tile coordinates `(z, x, y, extent, px_x, px_y)` onto WGS84
//! geodetic coordinates and `f64 -> f32` floating-origin relative ENU vertices for roads,
//! waterways, 2.5D extruded building footprints, contours, and curve-following SDF labels.

use super::cdlod_pipeline::compute_curved_earth_drop_cpu;
use super::vector_pipeline::{SdfGlyphInstanceGpu, VectorFeatureKind, VectorOverlayVertex};
use crate::ui_msdf_text::glyph_slot_for_char;
use etalon_render::geo_viewport::curved_labels::CurvedGlyphQuad;
use etalon_render::geo_viewport::tessellation::{
    tessellate_polygon_earcut, tessellate_polyline_stroke_capped, GeoTessError, StrokeJoinCapStyle,
};

/// Mean WGS84 Earth radius (metres) used for Web Mercator / local curved-Earth projection.
pub const WGS84_MEAN_RADIUS_M: f64 = 6_371_008.8;

/// Pack `[r, g, b, a]` bytes into a little-endian `u32` matching `unpack_rgba8_unorm` in WGSL.
#[inline]
pub const fn pack_rgba8_u32(rgba: [u8; 4]) -> u32 {
    (rgba[0] as u32)
        | ((rgba[1] as u32) << 8)
        | ((rgba[2] as u32) << 16)
        | ((rgba[3] as u32) << 24)
}

/// Convert an MVT / PMTiles Web Mercator tile coordinate `(zoom, tile_x, tile_y)` and intra-tile
/// point `(px_x, px_y)` (typically `extent = 4096`) to WGS84 `(lat_deg, lon_deg)`.
pub fn mvt_tile_point_to_wgs84(
    zoom: u8,
    tile_x: u32,
    tile_y: u32,
    extent: u32,
    px_x: f64,
    px_y: f64,
) -> (f64, f64) {
    let ext = (extent.max(1)) as f64;
    let n = (1u64 << zoom.min(28)) as f64;
    let gx = (tile_x as f64 + px_x / ext) / n;
    let gy = (tile_y as f64 + px_y / ext) / n;
    let lon_deg = gx * 360.0 - 180.0;
    let merc_y = core::f64::consts::PI * (1.0 - 2.0 * gy);
    let lat_deg = merc_y.sinh().atan().to_degrees();
    (lat_deg, lon_deg)
}

/// Project a WGS84 `(lat_deg, lon_deg, elevation_ahd_m)` point into floating-origin relative
/// ENU `[rel_east_m, rel_up_m, rel_north_m]` (`f64` subtraction before `f32` cast), optionally
/// applying curved-Earth drop on CPU for collision/picking verification.
pub fn project_wgs84_to_floating_enu_f32(
    lat_deg: f64,
    lon_deg: f64,
    elevation_ahd_m: f64,
    datum_lat_deg: f64,
    datum_lon_deg: f64,
    datum_elev_ahd_m: f64,
    floating_origin_enu_f64: [f64; 3],
    apply_cpu_curve_drop: bool,
) -> [f32; 3] {
    let mean_lat_rad = 0.5 * (lat_deg + datum_lat_deg).to_radians();
    let east_m = (lon_deg - datum_lon_deg).to_radians() * WGS84_MEAN_RADIUS_M * mean_lat_rad.cos();
    let north_m = (lat_deg - datum_lat_deg).to_radians() * WGS84_MEAN_RADIUS_M;
    let up_m = elevation_ahd_m - datum_elev_ahd_m;

    let rel_e = (east_m - floating_origin_enu_f64[0]) as f32;
    let mut rel_u = (up_m - floating_origin_enu_f64[1]) as f32;
    let rel_n = (north_m - floating_origin_enu_f64[2]) as f32;
    if apply_cpu_curve_drop {
        rel_u += compute_curved_earth_drop_cpu(
            rel_e * rel_e + rel_n * rel_n,
            WGS84_MEAN_RADIUS_M as f32,
        );
    }
    [rel_e, rel_u, rel_n]
}

/// Build a capped-miter/round polyline ribbon mesh (road, waterway, or contour) in floating-origin
/// relative ENU (`+X = East`, `+Y = Up`, `+Z = North`).
#[allow(clippy::too_many_arguments)]
pub fn build_curved_polyline_overlay_mesh(
    centerline_rel_enu_m: &[[f32; 3]],
    half_width_m: f32,
    join_style: StrokeJoinCapStyle,
    kind: VectorFeatureKind,
    layer_bias_m: f32,
    fill_rgba8: [u8; 4],
    casing_rgba8: [u8; 4],
    byte_budget: usize,
) -> Result<(Vec<VectorOverlayVertex>, Vec<u32>), GeoTessError> {
    // Tessellate in horizontal XZ plane (mapped to XY for `tessellate_polyline_stroke_capped`, Z = elevation Y)
    let mut planar_pts = Vec::with_capacity(centerline_rel_enu_m.len());
    for p in centerline_rel_enu_m {
        planar_pts.push([p[0], p[2], p[1]]);
    }
    let (raw_verts, indices) =
        tessellate_polyline_stroke_capped(&planar_pts, half_width_m, join_style, byte_budget)?;

    let fill_u32 = pack_rgba8_u32(fill_rgba8);
    let casing_u32 = pack_rgba8_u32(casing_rgba8);
    let mut out_verts = Vec::with_capacity(raw_verts.len());
    for v in &raw_verts {
        out_verts.push(VectorOverlayVertex {
            rel_pos_m: [v.pos[0], v.pos[2], v.pos[1]],
            feature_kind: kind as u32,
            normal_enu: [0.0, 1.0, 0.0],
            layer_bias_m,
            edge_uv: v.uv,
            fill_rgba8: fill_u32,
            casing_rgba8: casing_u32,
        });
    }
    Ok((out_verts, indices))
}

/// Build a 2.5D extruded building footprint mesh (roof + vertical walls grounded to `base_rel_up_m`).
pub fn build_curved_building_extrusion_mesh(
    footprint_rel_xz_m: &[[f32; 2]],
    base_rel_up_m: f32,
    extrusion_height_m: f32,
    layer_bias_m: f32,
    roof_rgba8: [u8; 4],
    wall_rgba8: [u8; 4],
    byte_budget: usize,
) -> Result<(Vec<VectorOverlayVertex>, Vec<u32>), GeoTessError> {
    if footprint_rel_xz_m.len() < 3 {
        return Err(GeoTessError::InvalidInput(
            "building footprint requires >= 3 exterior vertices",
        ));
    }
    let roof_y = base_rel_up_m + extrusion_height_m.max(0.0);
    let (roof_raw, mut indices) =
        tessellate_polygon_earcut(footprint_rel_xz_m, roof_y, byte_budget)?;

    let roof_u32 = pack_rgba8_u32(roof_rgba8);
    let wall_u32 = pack_rgba8_u32(wall_rgba8);
    let wall_vert_count = if extrusion_height_m > 0.01 {
        footprint_rel_xz_m.len() * 4
    } else {
        0
    };
    let required_bytes = (roof_raw.len() + wall_vert_count)
        * core::mem::size_of::<VectorOverlayVertex>()
        + (indices.len() + footprint_rel_xz_m.len() * 6) * 4;
    if required_bytes > byte_budget {
        return Err(GeoTessError::ByteBudgetExceeded {
            required_bytes,
            byte_budget,
        });
    }

    let mut verts = Vec::with_capacity(roof_raw.len() + wall_vert_count);
    for v in &roof_raw {
        verts.push(VectorOverlayVertex {
            rel_pos_m: [v.pos[0], roof_y, v.pos[1]],
            feature_kind: VectorFeatureKind::BuildingFootprint as u32,
            normal_enu: [0.0, 1.0, 0.0],
            layer_bias_m,
            edge_uv: v.uv,
            fill_rgba8: roof_u32,
            casing_rgba8: wall_u32,
        });
    }

    if extrusion_height_m > 0.01 {
        let n_pts = footprint_rel_xz_m.len();
        for i in 0..n_pts {
            let p0 = footprint_rel_xz_m[i];
            let p1 = footprint_rel_xz_m[(i + 1) % n_pts];
            let dx = p1[0] - p0[0];
            let dz = p1[1] - p0[1];
            let seg_len = (dx * dx + dz * dz).sqrt().max(1.0e-5);
            let wall_n = [dz / seg_len, 0.0, -dx / seg_len];
            let base = verts.len() as u32;
            let wall_quad = [
                ([p0[0], base_rel_up_m, p0[1]], [0.0, 0.0]),
                ([p1[0], base_rel_up_m, p1[1]], [1.0, 0.0]),
                ([p1[0], roof_y, p1[1]], [1.0, 1.0]),
                ([p0[0], roof_y, p0[1]], [0.0, 1.0]),
            ];
            for (pos, uv) in wall_quad {
                verts.push(VectorOverlayVertex {
                    rel_pos_m: pos,
                    feature_kind: VectorFeatureKind::BuildingFootprint as u32,
                    normal_enu: wall_n,
                    layer_bias_m,
                    edge_uv: uv,
                    fill_rgba8: wall_u32,
                    casing_rgba8: roof_u32,
                });
            }
            indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
    }

    Ok((verts, indices))
}

/// Pack screen-space [`CurvedGlyphQuad`] records emitted by `layout_glyphs_along_centerline`
/// into GPU-instanced [`SdfGlyphInstanceGpu`] descriptors mapped to the procedural MSDF atlas.
pub fn pack_curved_glyph_quads_to_sdf_instances(
    quads: &[CurvedGlyphQuad],
    halo_rgba8: [u8; 4],
) -> Vec<SdfGlyphInstanceGpu> {
    let halo_u32 = pack_rgba8_u32(halo_rgba8);
    let mut out = Vec::with_capacity(quads.len());
    for q in quads {
        let ch = char::from_u32(q.codepoint).unwrap_or('?');
        let slot = glyph_slot_for_char(ch) as u32;
        out.push(SdfGlyphInstanceGpu {
            anchor_and_mode: [q.center_px[0], q.center_px[1], 0.0, 0.0],
            quad_metrics: [
                q.half_size_px[0],
                q.half_size_px[1],
                q.cos_sin_angle[0],
                q.cos_sin_angle[1],
            ],
            glyph_and_colors: [slot, q.color_rgba8, halo_u32, 0],
        });
    }
    out
}
