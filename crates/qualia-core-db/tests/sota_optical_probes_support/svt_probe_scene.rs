//! Procedural Roman ashlar corridor geometry (UDIM 1001 & 1002), 4096x4096 tiled KTX2
//! megatexture, and 8192x4096 UDIM 2x1 linear-space box-filtered ProceduralTileCooker with
//! seamless border gutters for WP-SOTA-13 SVT verification.

use super::super::{repeat_linear_sampler, ProceduralScene};
use etalon_render::texture_codec::{
    build_svt_ktx2_from_mips, downsample_rgba8_level_into, CpuTextureMipSemantic, Ktx2ColorSpace,
    SvtPyramidSpec,
};
use qualia_core_db::container_10d::{MaterialRecord, SubmeshRange};
use qualia_core_db::render::gpu::{PortalGpu, SceneLightGpu};
use qualia_core_db::render::svt_runtime::ProceduralTileCooker;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// Procedural Roman ashlar stone masonry pattern evaluated deterministically at `(u, v)`.
fn eval_stone_pixel(
    u: f32,
    v: f32,
    cols: f32,
    rows: f32,
    cool_flagstone: bool,
    udim_warm_shift: bool,
) -> [u8; 4] {
    let row = (v * rows).floor();
    let shift = if (row as i32) & 1 != 0 { 0.5 } else { 0.0 };
    let cu = (u * cols + shift).fract();
    let cv = (v * rows).fract();
    let cell = ((u * cols + shift).floor() as i32)
        .wrapping_mul(53)
        .wrapping_add((row as i32).wrapping_mul(97));
    let h = (((cell.wrapping_mul(1103515245).wrapping_add(12345)) >> 16) & 255) as f32 / 255.0;
    let edge = ((cu - 0.5).abs() * 2.0).max((cv - 0.5).abs() * 2.0);
    let mortar = edge > 0.89;
    let grain = ((u * cols * 19.0).sin() * (v * rows * 21.0).cos() * 0.5 + 0.5) * 14.0;
    if mortar {
        if cool_flagstone {
            [82, 80, 76, 255]
        } else {
            [96, 86, 74, 255]
        }
    } else if cool_flagstone {
        let tone = 0.80 + 0.28 * h;
        let r = (156.0 * tone + grain).clamp(40.0, 236.0) as u8;
        let g = (152.0 * tone + grain * 0.95).clamp(40.0, 234.0) as u8;
        let b = (146.0 * tone + grain * 0.90).clamp(40.0, 230.0) as u8;
        [r, g, b, 255]
    } else {
        let warm = 0.84 + 0.26 * h;
        let r_base = if udim_warm_shift { 194.0 } else { 180.0 };
        let g_base = if udim_warm_shift { 154.0 } else { 154.0 };
        let b_base = if udim_warm_shift { 112.0 } else { 122.0 };
        let r = (r_base * warm + grain).clamp(45.0, 244.0) as u8;
        let g = (g_base * (0.87 + 0.20 * h) + grain * 0.9).clamp(40.0, 236.0) as u8;
        let b = (b_base * (0.92 - 0.10 * h) + grain * 0.8).clamp(35.0, 224.0) as u8;
        [r, g, b, 255]
    }
}

/// Build a repeating 512x512 masonry sheet and its exact linear-space box-filtered mip chain
/// (`512..=1`) so every mip level preserves identical linear average luminance and mortar contrast.
fn build_linear_filtered_stone_chain(
    cols: f32,
    rows: f32,
    cool_flagstone: bool,
    udim_warm_shift: bool,
) -> Vec<(u32, Vec<u8>)> {
    let mut chain: Vec<(u32, Vec<u8>)> = Vec::new();
    let base_n = 512u32;
    let mut base512 = vec![0u8; (base_n * base_n * 4) as usize];
    for y in 0..base_n {
        let v = y as f32 / base_n as f32;
        for x in 0..base_n {
            let u = x as f32 / base_n as f32;
            let px = eval_stone_pixel(u, v, cols, rows, cool_flagstone, udim_warm_shift);
            let i = ((y * base_n + x) * 4) as usize;
            base512[i..i + 4].copy_from_slice(&px);
        }
    }
    chain.push((base_n, base512));
    while chain.last().unwrap().0 > 1 {
        let (pw, prev) = chain.last().unwrap();
        let cw = (*pw / 2).max(1);
        let mut next = vec![0u8; (cw * cw * 4) as usize];
        downsample_rgba8_level_into(prev, *pw, *pw, CpuTextureMipSemantic::Color, &mut next)
            .expect("downsample stone tile mip in linear light");
        chain.push((cw, next));
    }
    chain
}

/// Build a genuine 4096x4096 tiled KTX2 SVT pyramid with exact linear-space box-filtered mips.
pub(super) fn build_4096_stone_svt_ktx2() -> (SvtPyramidSpec, Vec<u8>) {
    let spec = SvtPyramidSpec::new(4096, 4096, 128, 1, 1, Ktx2ColorSpace::Srgb).unwrap();
    let tile_mips = build_linear_filtered_stone_chain(8.0, 12.0, true, false);
    let mut mips: Vec<Vec<u8>> = Vec::with_capacity(usize::from(spec.mip_count));
    for mip in 0..spec.mip_count {
        let (mw, mh) = spec.mip_dimensions(mip);
        let (src_dim, src_buf) = if usize::from(mip) < tile_mips.len() {
            &tile_mips[usize::from(mip)]
        } else {
            tile_mips.last().unwrap()
        };
        let mut buf = vec![0u8; (mw as usize) * (mh as usize) * 4];
        for y in 0..mh as usize {
            let sy = y % (*src_dim as usize);
            let src_row = sy * (*src_dim as usize) * 4;
            let dst_row = y * (mw as usize) * 4;
            if mw >= *src_dim {
                let reps = (mw / *src_dim) as usize;
                let span = (*src_dim as usize) * 4;
                for r in 0..reps {
                    buf[dst_row + r * span..dst_row + (r + 1) * span]
                        .copy_from_slice(&src_buf[src_row..src_row + span]);
                }
            } else {
                let exact_idx = (tile_mips.len() - 1).saturating_sub(mw.trailing_zeros() as usize);
                let (edim, ebuf) = &tile_mips[exact_idx];
                let ey = y.min((*edim as usize) - 1);
                let span = (mw as usize) * 4;
                let erow = ey * (*edim as usize) * 4;
                buf[dst_row..dst_row + span].copy_from_slice(&ebuf[erow..erow + span]);
            }
        }
        mips.push(buf);
    }
    let refs: Vec<&[u8]> = mips.iter().map(Vec::as_slice).collect();
    let ktx2 = build_svt_ktx2_from_mips(&spec, &refs).expect("build 4096x4096 SVT KTX2");
    (spec, ktx2)
}

/// On-demand Procedural Material DAG tile cooker for 8192x4096 UDIM 2x1 (`1001` & `1002`)
/// backed by pre-filtered linear-light masonry mip chains and seamless neighbor gutter padding.
pub(super) struct StoneDagTileCooker {
    pub cooked_tiles: Arc<AtomicU64>,
    pub min_cooked_mip: Arc<AtomicU64>,
    udim_1001_mips: Vec<(u32, Vec<u8>)>,
    udim_1002_mips: Vec<(u32, Vec<u8>)>,
}

impl StoneDagTileCooker {
    pub fn new(cooked_tiles: Arc<AtomicU64>, min_cooked_mip: Arc<AtomicU64>) -> Self {
        Self {
            cooked_tiles,
            min_cooked_mip,
            udim_1001_mips: build_linear_filtered_stone_chain(8.0, 12.0, false, false),
            udim_1002_mips: build_linear_filtered_stone_chain(8.0, 12.0, false, true),
        }
    }
}

impl ProceduralTileCooker for StoneDagTileCooker {
    fn cook_tile_with_gutter_rgba8(
        &self,
        spec: &SvtPyramidSpec,
        mip: u8,
        tile_x: u32,
        tile_y: u32,
        gutter: u32,
        out_rgba8: &mut [u8],
    ) -> Result<(u32, u32), String> {
        self.cooked_tiles.fetch_add(1, Ordering::Relaxed);
        self.min_cooked_mip
            .fetch_min(u64::from(mip), Ordering::Relaxed);
        let (mw, mh) = spec.mip_dimensions(mip);
        let ts = spec.tile_size;
        let bx = tile_x.saturating_mul(ts);
        let by = tile_y.saturating_mul(ts);
        let valid_w = mw.saturating_sub(bx).min(ts).max(1);
        let valid_h = mh.saturating_sub(by).min(ts).max(1);
        let stride = ts.saturating_add(gutter.saturating_mul(2)) as usize;
        let m_idx = usize::from(mip).min(self.udim_1001_mips.len() - 1);
        let (dim0, buf0) = &self.udim_1001_mips[m_idx];
        let (dim1, buf1) = &self.udim_1002_mips[m_idx];
        let half_w = (mw / 2).max(1) as i64;
        let g_i = gutter as i64;
        let (bx_i, by_i, mw_i, mh_i) = (bx as i64, by as i64, mw as i64, mh as i64);
        let (min_x, max_x) = if spec.udim_cols > 1 && half_w >= i64::from(ts) {
            if bx_i < half_w {
                (0, half_w - 1)
            } else {
                (half_w, mw_i - 1)
            }
        } else {
            (0, mw_i - 1)
        };

        for row in 0..stride {
            let ly = row as i64 - g_i;
            let sy = (by_i + ly).clamp(0, mh_i - 1);
            let drow = row * stride * 4;
            for col in 0..stride {
                let lx = col as i64 - g_i;
                let sx = (bx_i + lx).clamp(min_x, max_x);
                let (src_dim, src_buf) = if sx < half_w {
                    (*dim0 as usize, buf0.as_slice())
                } else {
                    (*dim1 as usize, buf1.as_slice())
                };
                let px = (sx as usize) % src_dim;
                let py = (sy as usize) % src_dim;
                let s = (py * src_dim + px) * 4;
                let d = drow + col * 4;
                out_rgba8[d..d + 4].copy_from_slice(&src_buf[s..s + 4]);
            }
        }
        Ok((valid_w, valid_h))
    }
}

fn add_uv_quad(
    scene: &mut ProceduralScene,
    corners: [[f32; 3]; 4],
    uvs: [[f32; 2]; 4],
    normal: [f32; 3],
    material_id: u64,
) {
    let base = scene.positions.len() as u32;
    let first_index = scene.indices.len() as u32;
    scene.positions.extend_from_slice(&corners);
    scene.normals.extend_from_slice(&[normal; 4]);
    scene.uvs.extend_from_slice(&uvs);
    scene
        .indices
        .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    scene.ranges.push(SubmeshRange {
        first_index,
        index_count: 6,
        material_id,
        semantic_id: material_id,
    });
}

/// Build an architectural stone corridor whose continuous megatexture UVs span Mip 0 (near) to
/// Mip 5+ (far) smoothly on a 512x320 viewport, with genuine UDIM 1001 `[0..1]` on the left wall
/// and UDIM 1002 `[1..2]` on the right wall.
pub(super) fn build_corridor_scene(
    floor_digest: [u8; 32],
    wall_digest: [u8; 32],
) -> ProceduralScene {
    let mut scene = ProceduralScene::new();
    let floor_mat = scene.add_material(MaterialRecord {
        base_color: [1.0, 1.0, 1.0, 1.0],
        metallic: 0.0,
        roughness: 0.58,
        base_color_texture: floor_digest,
        texture_samplers: [repeat_linear_sampler(); 6],
        ..MaterialRecord::legacy_default()
    });
    let wall_mat = scene.add_material(MaterialRecord {
        base_color: [0.98, 0.96, 0.92, 1.0],
        metallic: 0.0,
        roughness: 0.68,
        base_color_texture: wall_digest,
        texture_samplers: [repeat_linear_sampler(); 6],
        ..MaterialRecord::legacy_default()
    });
    // Camera eye sits near z = +3.0; foreground archway pilasters at z = +0.55 (~2.4 m from eye)
    // project ~0.85 virtual texels/px -> genuine Mip 0 under H5, Mip 1 under H3, Mip 4 under H0!
    let (z_near, z_far) = (2.7f32, -29.3f32);
    let (u_span_floor, v_span_wall) = (0.060f32, 0.048f32);
    let segs = 12usize;
    for s in 0..segs {
        let (t0, t1) = (s as f32 / segs as f32, (s + 1) as f32 / segs as f32);
        let (z0, z1) = (
            z_near + (z_far - z_near) * t0,
            z_near + (z_far - z_near) * t1,
        );
        add_uv_quad(
            &mut scene,
            [
                [-2.4, 0.0, z0],
                [2.4, 0.0, z0],
                [2.4, 0.0, z1],
                [-2.4, 0.0, z1],
            ],
            [[0.0, t0], [u_span_floor, t0], [u_span_floor, t1], [0.0, t1]],
            [0.0, 1.0, 0.0],
            floor_mat,
        );
        // Left wall: genuine UDIM 1001 (`u in [0.0, 1.0]`)
        add_uv_quad(
            &mut scene,
            [
                [-2.4, 0.0, z1],
                [-2.4, 0.0, z0],
                [-2.4, 3.0, z0],
                [-2.4, 3.0, z1],
            ],
            [[t1, 0.0], [t0, 0.0], [t0, v_span_wall], [t1, v_span_wall]],
            [1.0, 0.0, 0.0],
            wall_mat,
        );
        // Right wall: genuine UDIM 1002 (`u in [1.0, 2.0]`, never fract-collapsed!)
        add_uv_quad(
            &mut scene,
            [
                [2.4, 0.0, z0],
                [2.4, 0.0, z1],
                [2.4, 3.0, z1],
                [2.4, 3.0, z0],
            ],
            [
                [1.0 + t0, 0.0],
                [1.0 + t1, 0.0],
                [1.0 + t1, v_span_wall],
                [1.0 + t0, v_span_wall],
            ],
            [-1.0, 0.0, 0.0],
            wall_mat,
        );
    }
    // Foreground left & right archway pilasters (UDIM 1001 & 1002) clearly framed at z = -1.8:
    // 0.042 UDIM width (~172 virtual px) x 0.056 height (~230 virtual px) spans 2x2 Mip-0 tiles
    // per pilaster under H5 while collapsing into 1x1 Mip-1 tile under H3 -> strict H0 < H3 < H5!
    add_uv_quad(
        &mut scene,
        [
            [-2.4, 0.0, -1.8],
            [-1.35, 0.0, -1.8],
            [-1.35, 3.0, -1.8],
            [-2.4, 3.0, -1.8],
        ],
        [[0.0, 0.0], [0.042, 0.0], [0.042, 0.056], [0.0, 0.056]],
        [0.0, 0.0, 1.0],
        wall_mat,
    );
    add_uv_quad(
        &mut scene,
        [
            [1.35, 0.0, -1.8],
            [2.4, 0.0, -1.8],
            [2.4, 3.0, -1.8],
            [1.35, 3.0, -1.8],
        ],
        [[1.0, 0.0], [1.042, 0.0], [1.042, 0.056], [1.0, 0.056]],
        [0.0, 0.0, 1.0],
        wall_mat,
    );
    scene
}

pub(super) fn configure_corridor_camera(renderer: &mut PortalGpu) {
    renderer.set_sky_preset(0);
    renderer.set_lighting(0.42, 0.80, 0.36, 2.4, 0.40);
    renderer.set_shadows_enabled(true);
    renderer.set_screen_space_ao_enabled(true);
    renderer.set_screen_space_ao(0.75, 0.85, 0.02);
    renderer.set_camera_target(0.0, 0.07, 15.0, 0.0, 0.55, -12.0);
    let lamp = SceneLightGpu::point([0.0, 2.5, -2.5], 16.0, [1.0, 0.90, 0.74], 20.0);
    renderer.set_scene_lights(&[lamp]);
}
