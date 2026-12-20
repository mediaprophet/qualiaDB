//! Procedural geometry builders, PNG writers, and optical metric evaluators for WP-SOTA-01 probes.

#[allow(dead_code)]
pub mod anvil_parity_probe;
#[allow(dead_code)]
mod anvil_parity_scene;
#[allow(dead_code)]
pub mod anvil_zero_fallback_probe;
pub mod biome_probe;
mod biome_probe_assets;
mod biome_probe_textures;
pub mod cluster_light_probe;
pub mod cohort_probe;
pub mod gi_probe;
mod gi_probe_scene;
pub mod gtao_probe;
pub mod mat5_probe;
mod mat5_probe_scene;
pub mod meshlet_probe;
#[allow(dead_code)]
pub mod multi_gpu_topology_probe;
#[allow(dead_code)]
pub mod observer_lens_probe;
pub mod probes;
#[allow(dead_code)]
pub mod seam_multidisplay_probe;
#[allow(dead_code)]
mod seam_multidisplay_scene;
pub mod skinning_probe;
mod skinning_probe_glb;
pub mod svt_probe;
#[allow(dead_code)]
pub mod taa_probe;
pub mod terrain_probe;
mod terrain_probe_textures;
pub mod thermal_probe;
#[allow(dead_code)]
pub mod vertical_slice_scene;
#[allow(dead_code)]
pub mod volumetric_probe;
#[allow(dead_code)]
mod volumetric_probe_scene;
pub mod water_probe;
#[allow(dead_code)]
pub mod wind_probe_helpers;
#[allow(dead_code)]
pub mod wind_six_coupling_probe;

use qualia_core_db::container_10d::{
    MaterialRecord, OpacityMode, SubmeshRange, TextureAddressMode, TextureFilterMode,
    TextureMinFilter, TextureSampler,
};
use std::path::Path;

pub struct ProceduralScene {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub materials: Vec<MaterialRecord>,
    pub ranges: Vec<SubmeshRange>,
}

impl ProceduralScene {
    pub fn new() -> Self {
        Self {
            positions: Vec::new(),
            normals: Vec::new(),
            uvs: Vec::new(),
            indices: Vec::new(),
            materials: Vec::new(),
            ranges: Vec::new(),
        }
    }

    pub fn add_material(&mut self, mut mat: MaterialRecord) -> u64 {
        let id = (self.materials.len() as u64) + 1;
        mat.id = id;
        mat.opacity_mode = OpacityMode::Opaque;
        mat.multiply_vertex_color = false;
        self.materials.push(mat);
        id
    }

    pub fn add_quad(
        &mut self,
        corners: [[f32; 3]; 4],
        normal: [f32; 3],
        uv_scale: f32,
        material_id: u64,
    ) {
        let base = self.positions.len() as u32;
        let first_index = self.indices.len() as u32;
        self.positions.extend_from_slice(&corners);
        self.normals.extend_from_slice(&[normal; 4]);
        self.uvs.extend_from_slice(&[
            [0.0, 0.0],
            [uv_scale, 0.0],
            [uv_scale, uv_scale],
            [0.0, uv_scale],
        ]);
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        self.ranges.push(SubmeshRange {
            first_index,
            index_count: 6,
            material_id,
            semantic_id: material_id,
        });
    }

    pub fn add_box(&mut self, center: [f32; 3], half: [f32; 3], material_id: u64) {
        let [cx, cy, cz] = center;
        let [hx, hy, hz] = half;
        let faces: [([[f32; 3]; 4], [f32; 3]); 6] = [
            (
                [
                    [cx - hx, cy - hy, cz + hz],
                    [cx + hx, cy - hy, cz + hz],
                    [cx + hx, cy + hy, cz + hz],
                    [cx - hx, cy + hy, cz + hz],
                ],
                [0.0, 0.0, 1.0],
            ),
            (
                [
                    [cx + hx, cy - hy, cz - hz],
                    [cx - hx, cy - hy, cz - hz],
                    [cx - hx, cy + hy, cz - hz],
                    [cx + hx, cy + hy, cz - hz],
                ],
                [0.0, 0.0, -1.0],
            ),
            (
                [
                    [cx + hx, cy - hy, cz + hz],
                    [cx + hx, cy - hy, cz - hz],
                    [cx + hx, cy + hy, cz - hz],
                    [cx + hx, cy + hy, cz + hz],
                ],
                [1.0, 0.0, 0.0],
            ),
            (
                [
                    [cx - hx, cy - hy, cz - hz],
                    [cx - hx, cy - hy, cz + hz],
                    [cx - hx, cy + hy, cz + hz],
                    [cx - hx, cy + hy, cz - hz],
                ],
                [-1.0, 0.0, 0.0],
            ),
            (
                [
                    [cx - hx, cy + hy, cz + hz],
                    [cx + hx, cy + hy, cz + hz],
                    [cx + hx, cy + hy, cz - hz],
                    [cx - hx, cy + hy, cz - hz],
                ],
                [0.0, 1.0, 0.0],
            ),
            (
                [
                    [cx - hx, cy - hy, cz - hz],
                    [cx + hx, cy - hy, cz - hz],
                    [cx + hx, cy - hy, cz + hz],
                    [cx - hx, cy - hy, cz + hz],
                ],
                [0.0, -1.0, 0.0],
            ),
        ];
        for (corners, normal) in faces {
            self.add_quad(corners, normal, 1.0, material_id);
        }
    }

    pub fn add_uv_sphere(
        &mut self,
        center: [f32; 3],
        radius: f32,
        stacks: u32,
        slices: u32,
        material_id: u64,
    ) {
        let base = self.positions.len() as u32;
        let first_index = self.indices.len() as u32;
        for stack in 0..=stacks {
            let v = stack as f32 / stacks as f32;
            let phi = v * std::f32::consts::PI;
            let sin_phi = phi.sin();
            let cos_phi = phi.cos();
            for slice in 0..=slices {
                let u = slice as f32 / slices as f32;
                let theta = u * std::f32::consts::TAU;
                let nx = sin_phi * theta.cos();
                let ny = cos_phi;
                let nz = sin_phi * theta.sin();
                self.positions.push([
                    center[0] + radius * nx,
                    center[1] + radius * ny,
                    center[2] + radius * nz,
                ]);
                self.normals.push([nx, ny, nz]);
                self.uvs.push([u, v]);
            }
        }
        let stride = slices + 1;
        for stack in 0..stacks {
            for slice in 0..slices {
                let i0 = base + stack * stride + slice;
                let i1 = i0 + 1;
                let i2 = i0 + stride;
                let i3 = i2 + 1;
                self.indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
            }
        }
        self.ranges.push(SubmeshRange {
            first_index,
            index_count: (self.indices.len() as u32) - first_index,
            material_id,
            semantic_id: material_id,
        });
    }

    /// UV sphere whose pole axis is strictly perpendicular to `view_dir` (putting both poles
    /// on the exact N·V = 0 silhouette limb) and whose theta=0 UV seam faces away from the camera,
    /// yielding distortion-free equatorial tangents across the entire visible hemisphere.
    pub fn add_uv_sphere_view_aligned(
        &mut self,
        center: [f32; 3],
        radius: f32,
        stacks: u32,
        slices: u32,
        material_id: u64,
        camera_pos: [f32; 3],
    ) {
        let vx = camera_pos[0] - center[0];
        let vy = camera_pos[1] - center[1];
        let vz = camera_pos[2] - center[2];
        let v_len = (vx * vx + vy * vy + vz * vz).sqrt().max(1e-6);
        let v_dir = [vx / v_len, vy / v_len, vz / v_len];
        // e2 = pole axis perpendicular to v_dir (horizontal limb)
        let px = v_dir[2];
        let py = 0.0f32;
        let pz = -v_dir[0];
        let p_len = (px * px + py * py + pz * pz).sqrt().max(1e-6);
        let e2 = [px / p_len, py / p_len, pz / p_len];
        // e1 = -v_dir (theta=0 seam sits on the hidden back side)
        let e1 = [-v_dir[0], -v_dir[1], -v_dir[2]];
        // e3 = cross(e1, e2) ensures right-handed det(e1, e2, e3) = +1 (outward winding)
        let e3 = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];

        let base = self.positions.len() as u32;
        let first_index = self.indices.len() as u32;
        for stack in 0..=stacks {
            let v = stack as f32 / stacks as f32;
            let phi = v * std::f32::consts::PI;
            let sin_phi = phi.sin();
            let cos_phi = phi.cos();
            for slice in 0..=slices {
                let u = slice as f32 / slices as f32;
                let theta = u * std::f32::consts::TAU;
                let lx = sin_phi * theta.cos();
                let ly = cos_phi;
                let lz = sin_phi * theta.sin();
                let nx = e1[0] * lx + e2[0] * ly + e3[0] * lz;
                let ny = e1[1] * lx + e2[1] * ly + e3[1] * lz;
                let nz = e1[2] * lx + e2[2] * ly + e3[2] * lz;
                self.positions.push([
                    center[0] + radius * nx,
                    center[1] + radius * ny,
                    center[2] + radius * nz,
                ]);
                self.normals.push([nx, ny, nz]);
                self.uvs.push([u, v]);
            }
        }
        let stride = slices + 1;
        for stack in 0..stacks {
            for slice in 0..slices {
                let i0 = base + stack * stride + slice;
                let i1 = i0 + 1;
                let i2 = i0 + stride;
                let i3 = i2 + 1;
                self.indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
            }
        }
        self.ranges.push(SubmeshRange {
            first_index,
            index_count: (self.indices.len() as u32) - first_index,
            material_id,
            semantic_id: material_id,
        });
    }
}

pub fn make_checker_png(size: u32, color_a: [u8; 4], color_b: [u8; 4], tiles: u32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    let tile_px = (size / tiles.max(1)).max(1);
    for y in 0..size {
        for x in 0..size {
            let even = ((x / tile_px) + (y / tile_px)) % 2 == 0;
            pixels.extend_from_slice(if even { &color_a } else { &color_b });
        }
    }
    encode_rgba8_png(size, size, &pixels)
}

pub fn encode_rgba8_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("PNG header");
        writer.write_image_data(rgba).expect("PNG image data");
    }
    bytes
}

pub fn write_rgba8_png(path: &Path, width: u32, height: u32, rgba: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create PNG parent dir");
    }
    let bytes = encode_rgba8_png(width, height, rgba);
    std::fs::write(path, bytes).expect("write PNG file");
}

pub fn repeat_linear_sampler() -> TextureSampler {
    TextureSampler {
        wrap_s: TextureAddressMode::Repeat,
        wrap_t: TextureAddressMode::Repeat,
        mag_filter: TextureFilterMode::Linear,
        min_filter: TextureMinFilter::Linear,
    }
}

pub fn srgb_u8_to_linear(v: u8) -> f64 {
    let s = f64::from(v) / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_luminance_from_srgb(pixel: &[u8]) -> f64 {
    0.2126 * srgb_u8_to_linear(pixel[0])
        + 0.7152 * srgb_u8_to_linear(pixel[1])
        + 0.0722 * srgb_u8_to_linear(pixel[2])
}

pub fn mean_and_stddev(values: &[f64]) -> (f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0);
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let var = values
        .iter()
        .map(|v| {
            let d = *v - mean;
            d * d
        })
        .sum::<f64>()
        / values.len() as f64;
    (mean, var.sqrt())
}

pub fn non_black_pixel_fraction(rgba: &[u8]) -> f64 {
    let total = rgba.len() / 4;
    if total == 0 {
        return 0.0;
    }
    let lit = rgba
        .chunks_exact(4)
        .filter(|p| p[0] > 2 || p[1] > 2 || p[2] > 2)
        .count();
    lit as f64 / total as f64
}

pub fn stitch_2x2_rgba8(
    tile_w: u32,
    tile_h: u32,
    tl: &[u8],
    tr: &[u8],
    bl: &[u8],
    br: &[u8],
) -> Vec<u8> {
    let out_w = tile_w * 2;
    let out_h = tile_h * 2;
    let mut out = vec![0u8; (out_w * out_h * 4) as usize];
    let tiles = [
        (0, 0, tl),
        (tile_w, 0, tr),
        (0, tile_h, bl),
        (tile_w, tile_h, br),
    ];
    for (ox, oy, src) in tiles {
        for y in 0..tile_h {
            let src_start = (y * tile_w * 4) as usize;
            let dst_start = (((oy + y) * out_w + ox) * 4) as usize;
            let row_bytes = (tile_w * 4) as usize;
            out[dst_start..dst_start + row_bytes]
                .copy_from_slice(&src[src_start..src_start + row_bytes]);
        }
    }
    out
}

pub fn measure_2x2_seam_deltas(tile_w: u32, tile_h: u32, stitched: &[u8]) -> (f64, f64, u8) {
    let out_w = (tile_w * 2) as usize;
    let out_h = (tile_h * 2) as usize;
    let mut sum_linear = 0.0f64;
    let mut max_linear = 0.0f64;
    let mut max_u8 = 0u8;
    let mut samples = 0usize;

    let sample_pair = |a: &[u8], b: &[u8], sum_lin: &mut f64, max_lin: &mut f64, max_b: &mut u8| {
        for c in 0..3 {
            let diff_u8 = a[c].abs_diff(b[c]);
            if diff_u8 > *max_b {
                *max_b = diff_u8;
            }
            let diff_lin = (srgb_u8_to_linear(a[c]) - srgb_u8_to_linear(b[c])).abs();
            *sum_lin += diff_lin;
            if diff_lin > *max_lin {
                *max_lin = diff_lin;
            }
        }
    };

    let vx_left = (tile_w - 1) as usize;
    let vx_right = tile_w as usize;
    for y in 0..out_h {
        let a = &stitched[(y * out_w + vx_left) * 4..][..4];
        let b = &stitched[(y * out_w + vx_right) * 4..][..4];
        sample_pair(a, b, &mut sum_linear, &mut max_linear, &mut max_u8);
        samples += 3;
    }

    let hy_top = (tile_h - 1) as usize;
    let hy_bot = tile_h as usize;
    for x in 0..out_w {
        let a = &stitched[(hy_top * out_w + x) * 4..][..4];
        let b = &stitched[(hy_bot * out_w + x) * 4..][..4];
        sample_pair(a, b, &mut sum_linear, &mut max_linear, &mut max_u8);
        samples += 3;
    }

    let mean_linear = if samples > 0 {
        sum_linear / samples as f64
    } else {
        0.0
    };
    (mean_linear, max_linear, max_u8)
}
