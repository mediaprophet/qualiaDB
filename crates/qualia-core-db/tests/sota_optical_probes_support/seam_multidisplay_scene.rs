//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Scene builder, overscan cropping, tile stitching, and internal seam metrics for
//! WP-SOTA-21 & WP-SOTA-22 multi-display probes (`seam_2x2` & `seam_4x4_multidisplay`).

use super::srgb_u8_to_linear;
use qualia_core_db::container_10d::{MaterialRecord, OpacityMode, SubmeshRange};
use qualia_core_db::render::gpu::{AnvilRuntimeProfile, PortalGpu, SceneLightGpu};
use sha2::{Digest, Sha256};

#[derive(Default)]
struct SeamSceneBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
    ranges: Vec<SubmeshRange>,
}

impl SeamSceneBuilder {
    fn add_quad(&mut self, corners: [[f32; 3]; 4], n: [f32; 3]) {
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&corners);
        self.normals.extend_from_slice(&[n; 4]);
        self.uvs
            .extend_from_slice(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]);
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }

    fn add_box(&mut self, c: [f32; 3], h: [f32; 3]) {
        let (x0, x1) = (c[0] - h[0], c[0] + h[0]);
        let (y0, y1) = (c[1] - h[1], c[1] + h[1]);
        let (z0, z1) = (c[2] - h[2], c[2] + h[2]);
        self.add_quad(
            [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
            [0.0, 0.0, 1.0],
        );
        self.add_quad(
            [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
            [0.0, 0.0, -1.0],
        );
        self.add_quad(
            [[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]],
            [0.0, 1.0, 0.0],
        );
        self.add_quad(
            [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
            [-1.0, 0.0, 0.0],
        );
        self.add_quad(
            [[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]],
            [1.0, 0.0, 0.0],
        );
    }

    fn add_sphere(&mut self, center: [f32; 3], radius: f32, rings: u32, segs: u32) {
        let base = self.positions.len() as u32;
        let stride = segs + 1;
        for r in 0..=rings {
            let v = r as f32 / rings as f32;
            let (sp, cp) = (
                (v * std::f32::consts::PI).sin(),
                (v * std::f32::consts::PI).cos(),
            );
            for s in 0..=segs {
                let u = s as f32 / segs as f32;
                let th = u * std::f32::consts::TAU;
                let n = [sp * th.cos(), cp, sp * th.sin()];
                self.positions.push([
                    center[0] + radius * n[0],
                    center[1] + radius * n[1],
                    center[2] + radius * n[2],
                ]);
                self.normals.push(n);
                self.uvs.push([u, v]);
            }
        }
        for r in 0..rings {
            for s in 0..segs {
                let i0 = base + r * stride + s;
                let (i1, i2) = (i0 + 1, i0 + stride);
                self.indices
                    .extend_from_slice(&[i0, i1, i2, i1, i2 + 1, i2]);
            }
        }
    }

    fn finish_range(&mut self, first: u32, mat_id: u64) {
        self.ranges.push(SubmeshRange {
            first_index: first,
            index_count: self.indices.len() as u32 - first,
            material_id: mat_id,
            semantic_id: mat_id,
        });
    }
}

pub(super) fn setup_seam_scene(gpu: &mut PortalGpu, exposure_ev: f32) -> [u8; 32] {
    gpu.apply_anvil_profile(AnvilRuntimeProfile::H6MultiDisplay)
        .expect("apply H6MultiDisplay seam-safe profile");
    // Disable screen-space GTAO & bloom in favor of world-space DDGI + RT BVH + CSM-4 so every
    // pixel across co-planar off-axis frustums depends strictly on world-space rays & fields.
    gpu.set_screen_space_ao_enabled(false);
    gpu.set_sky_preset(0);
    gpu.set_lighting(0.42, 0.76, 0.49, 2.5, 0.52);
    gpu.set_camera_target(0.0, 0.14, 5.4, 0.0, 0.65, 0.0);
    gpu.set_exposure_compensation(exposure_ev);
    gpu.set_scene_lights(&[SceneLightGpu::point(
        [-1.8, 3.2, 1.4],
        12.0,
        [1.0, 0.94, 0.84],
        14.0,
    )]);

    let mut sb = SeamSceneBuilder::default();
    let f0 = 0u32;
    for iz in 0..8u32 {
        let z0 = 6.0 - (iz as f32) * (14.0 / 8.0);
        let z1 = 6.0 - ((iz + 1) as f32) * (14.0 / 8.0);
        for ix in 0..8u32 {
            let x0 = -8.0 + (ix as f32) * (16.0 / 8.0);
            let x1 = -8.0 + ((ix + 1) as f32) * (16.0 / 8.0);
            sb.add_quad(
                [
                    [x0, -0.45, z0],
                    [x1, -0.45, z0],
                    [x1, -0.45, z1],
                    [x0, -0.45, z1],
                ],
                [0.0, 1.0, 0.0],
            );
        }
    }
    sb.add_box([0.0, -0.10, -0.3], [1.45, 0.35, 1.1]);
    sb.finish_range(f0, 1);

    let f1 = sb.indices.len() as u32;
    sb.add_box([-1.85, 0.85, -0.6], [0.28, 1.30, 0.28]);
    sb.add_box([1.85, 0.85, -0.6], [0.28, 1.30, 0.28]);
    sb.finish_range(f1, 2);

    let f2 = sb.indices.len() as u32;
    sb.add_sphere([0.0, 0.92, -0.3], 0.68, 28, 40);
    sb.finish_range(f2, 3);

    let f3 = sb.indices.len() as u32;
    sb.add_box([-2.9, 1.1, -2.5], [0.18, 1.55, 1.4]);
    sb.finish_range(f3, 4);
    let f4 = sb.indices.len() as u32;
    sb.add_box([2.9, 1.1, -2.5], [0.18, 1.55, 1.4]);
    sb.finish_range(f4, 5);

    let mut stone = MaterialRecord::legacy_default();
    stone.id = 1;
    stone.base_color = [0.66, 0.65, 0.63, 1.0];
    stone.roughness = 0.78;
    stone.opacity_mode = OpacityMode::Opaque;

    let mut pillar = MaterialRecord::legacy_default();
    pillar.id = 2;
    pillar.base_color = [0.76, 0.72, 0.62, 1.0];
    pillar.roughness = 0.62;
    pillar.opacity_mode = OpacityMode::Opaque;

    let mut chrome = MaterialRecord::legacy_default();
    chrome.id = 3;
    chrome.base_color = [0.92, 0.94, 0.96, 1.0];
    chrome.metallic = 0.94;
    chrome.roughness = 0.10;
    chrome.clearcoat_weight = 0.65;
    chrome.clearcoat_roughness = 0.06;
    chrome.opacity_mode = OpacityMode::Opaque;

    let mut terra = MaterialRecord::legacy_default();
    terra.id = 4;
    terra.base_color = [0.84, 0.14, 0.10, 1.0];
    terra.roughness = 0.86;
    terra.opacity_mode = OpacityMode::Opaque;

    let mut emerald = MaterialRecord::legacy_default();
    emerald.id = 5;
    emerald.base_color = [0.10, 0.72, 0.18, 1.0];
    emerald.roughness = 0.86;
    emerald.opacity_mode = OpacityMode::Opaque;

    let mats = [stone, pillar, chrome, terra, emerald];
    let colors = vec![[1.0f32, 1.0, 1.0, 1.0]; sb.positions.len()];
    gpu.upload_mesh_colored_with_frames_and_materials_and_uv0(
        &sb.positions,
        &colors,
        Some(&sb.normals),
        None,
        Some(&sb.uvs),
        &sb.indices,
        &mats,
        &sb.ranges,
    )
    .expect("upload seam-test scene");

    let water_pos = [
        [-7.5, -0.05, 5.2],
        [7.5, -0.05, 5.2],
        [7.5, -0.05, 0.85],
        [-7.5, -0.05, 0.85],
    ];
    let water_idx = [0u32, 1, 2, 0, 2, 3];
    gpu.upload_water_geometry(&water_pos, &water_idx)
        .expect("upload world-space water plane");
    gpu.set_water_surface([0.06, 0.24, 0.34], 0.86, 0.045, 2.2);

    let mut h = Sha256::new();
    h.update(bytemuck::cast_slice(&sb.positions));
    h.update(bytemuck::cast_slice(&sb.indices));
    h.finalize().into()
}

pub(super) fn crop_overscan(src: &[u8], src_w: u32, pad: u32, dst_w: u32, dst_h: u32) -> Vec<u8> {
    let mut out = vec![0u8; (dst_w * dst_h * 4) as usize];
    for y in 0..dst_h {
        let s_off = (((y + pad) * src_w + pad) * 4) as usize;
        let d_off = ((y * dst_w) * 4) as usize;
        let row_bytes = (dst_w * 4) as usize;
        out[d_off..d_off + row_bytes].copy_from_slice(&src[s_off..s_off + row_bytes]);
    }
    out
}

pub(super) fn stitch_grid(tiles: &[Vec<u8>], cols: u32, rows: u32, tw: u32, th: u32) -> Vec<u8> {
    let fw = cols * tw;
    let fh = rows * th;
    let mut out = vec![0u8; (fw * fh * 4) as usize];
    for r in 0..rows {
        for c in 0..cols {
            let tile = &tiles[(r * cols + c) as usize];
            for y in 0..th {
                let s_off = ((y * tw) * 4) as usize;
                let d_off = (((r * th + y) * fw + c * tw) * 4) as usize;
                let row_bytes = (tw * 4) as usize;
                out[d_off..d_off + row_bytes].copy_from_slice(&tile[s_off..s_off + row_bytes]);
            }
        }
    }
    out
}

/// Evaluates seam error at ALL internal vertical & horizontal tile edges (`(cols-1)*rows + cols*(rows-1)`)
/// against the single-frustum ground-truth reference, isolating genuine multi-frustum seam error.
pub(super) fn measure_internal_seam_error(
    stitched: &[u8],
    reference: &[u8],
    cols: u32,
    rows: u32,
    tw: u32,
    th: u32,
    is_linear_aov: bool,
) -> (f32, u8, usize) {
    let fw = cols * tw;
    let mut max_lin = 0.0f32;
    let mut max_u8 = 0u8;
    let mut edges_checked = 0usize;

    let decode = |v: u8| -> f32 {
        if is_linear_aov {
            f32::from(v) / 255.0
        } else {
            srgb_u8_to_linear(v) as f32
        }
    };
    let mut check_px = |x: u32, y: u32| {
        let i = ((y * fw + x) * 4) as usize;
        for ch in 0..3 {
            let du = stitched[i + ch].abs_diff(reference[i + ch]);
            let dl = (decode(stitched[i + ch]) - decode(reference[i + ch])).abs();
            max_lin = max_lin.max(dl);
            max_u8 = max_u8.max(du);
        }
    };

    for r in 0..rows {
        for c in 1..cols {
            edges_checked += 1;
            let seam_x = c * tw;
            for y in (r * th)..((r + 1) * th) {
                check_px(seam_x - 1, y);
                check_px(seam_x, y);
            }
        }
    }
    for r in 1..rows {
        for c in 0..cols {
            edges_checked += 1;
            let seam_y = r * th;
            for x in (c * tw)..((c + 1) * tw) {
                check_px(x, seam_y - 1);
                check_px(x, seam_y);
            }
        }
    }
    (max_lin, max_u8, edges_checked)
}
