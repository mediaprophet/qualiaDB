//! Procedural multi-LOD slab assets, alpha-tested eucalyptus leaf-card textures, and deterministic
//! terrain-grounded Bézier grass scatter for the WP-SOTA-10 river-valley biome probe.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use qualia_core_db::render::gpu::mesh_slab::{REP_KIND_OCTAHEDRAL_IMPOSTOR, REP_KIND_SGGX_CANOPY};
use qualia_core_db::render::gpu::{MeshSlabVertex, SlabAssetInput, SLAB_REP_BREP};

use super::terrain_probe_textures::valley_height;

pub use super::biome_probe_textures::{build_slab_texture_layers, SLAB_TEX_DIM};

fn push_tapered_limb(
    verts: &mut Vec<MeshSlabVertex>,
    indices: &mut Vec<u32>,
    p0: [f32; 3],
    p1: [f32; 3],
    r0: f32,
    r1: f32,
    sides: u32,
    rings: u32,
) {
    let dir = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
    let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2])
        .sqrt()
        .max(1e-4);
    let up = [dir[0] / len, dir[1] / len, dir[2] / len];
    let ref_v = if up[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let rx = [
        ref_v[1] * up[2] - ref_v[2] * up[1],
        ref_v[2] * up[0] - ref_v[0] * up[2],
        ref_v[0] * up[1] - ref_v[1] * up[0],
    ];
    let rlen = (rx[0] * rx[0] + rx[1] * rx[1] + rx[2] * rx[2])
        .sqrt()
        .max(1e-4);
    let side_a = [rx[0] / rlen, rx[1] / rlen, rx[2] / rlen];
    let side_b = [
        up[1] * side_a[2] - up[2] * side_a[1],
        up[2] * side_a[0] - up[0] * side_a[2],
        up[0] * side_a[1] - up[1] * side_a[0],
    ];
    let base = verts.len() as u32;
    for ri in 0..=rings {
        let t = ri as f32 / rings as f32;
        let flare = if ri == 0 && p0[1] < 0.05 { 1.38 } else { 1.0 };
        let r = (r0 + (r1 - r0) * t) * flare;
        let sway = (t * std::f32::consts::PI).sin() * 0.05 * len;
        let cx = p0[0] + dir[0] * t + side_a[0] * sway;
        let cy = p0[1] + dir[1] * t;
        let cz = p0[2] + dir[2] * t + side_a[2] * sway;
        let ao = 0.68 + 0.32 * t;
        for si in 0..=sides {
            let a = (si as f32 / sides as f32) * std::f32::consts::TAU;
            let (sa, ca) = a.sin_cos();
            let nx = side_a[0] * ca + side_b[0] * sa;
            let ny = side_a[1] * ca + side_b[1] * sa;
            let nz = side_a[2] * ca + side_b[2] * sa;
            let tx = -side_a[0] * sa + side_b[0] * ca;
            let ty = -side_a[1] * sa + side_b[1] * ca;
            let tz = -side_a[2] * sa + side_b[2] * ca;
            verts.push(MeshSlabVertex {
                position: [cx + nx * r, cy + ny * r, cz + nz * r],
                uv0_x: (si as f32 / sides as f32) * 2.0,
                normal: [nx, ny, nz],
                uv0_y: t * len * 1.4,
                tangent: [tx, ty, tz, 1.0],
                color: [ao, ao, ao, 1.0],
            });
        }
    }
    let stride = sides + 1;
    for ri in 0..rings {
        for si in 0..sides {
            let i0 = base + ri * stride + si;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
        }
    }
}

/// Asset 0: Sculpted branching Australian river red gum trunk + 4 forked boughs.
pub fn build_eucalyptus_trunk_asset() -> SlabAssetInput {
    let mut verts = Vec::new();
    let mut lod0 = Vec::new();
    let mut lod1 = Vec::new();
    let boughs: [([f32; 3], [f32; 3], f32, f32); 6] = [
        ([0.0, -0.18, 0.0], [0.06, 1.55, -0.04], 0.22, 0.12),
        ([0.05, 1.25, -0.03], [0.78, 2.38, 0.42], 0.11, 0.045),
        ([0.04, 1.38, -0.02], [-0.74, 2.48, 0.34], 0.10, 0.042),
        ([0.05, 1.48, -0.04], [0.36, 2.68, -0.68], 0.095, 0.040),
        ([0.03, 1.32, -0.03], [-0.46, 2.28, -0.58], 0.09, 0.038),
        ([0.06, 1.52, -0.04], [-0.08, 2.86, 0.08], 0.085, 0.032),
    ];
    for &(p0, p1, r0, r1) in &boughs {
        push_tapered_limb(&mut verts, &mut lod0, p0, p1, r0, r1, 8, 4);
    }
    for &(p0, p1, r0, r1) in &boughs[..4] {
        push_tapered_limb(&mut verts, &mut lod1, p0, p1, r0, r1, 5, 2);
    }
    let mut lod2 = Vec::new();
    push_tapered_limb(
        &mut verts,
        &mut lod2,
        [0.0, -0.15, 0.0],
        [0.0, 2.4, 0.0],
        0.22,
        0.08,
        5,
        1,
    );
    SlabAssetInput {
        asset_id: 1001,
        vertices: verts,
        lod_indices: [lod0, lod1, lod2.clone(), lod2],
        lod_rep_kinds: [SLAB_REP_BREP; 4],
        bounding_sphere: [0.0, 1.4, 0.0, 1.9],
    }
}

fn push_card_quad(
    verts: &mut Vec<MeshSlabVertex>,
    indices: &mut Vec<u32>,
    center: [f32; 3],
    yaw: f32,
    pitch: f32,
    half_w: f32,
    half_h: f32,
    ao: f32,
) {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let right = [cy, 0.0, -sy];
    let up = [sy * sp, cp, cy * sp];
    let norm = [sy * cp, -sp, cy * cp];
    let base = verts.len() as u32;
    let corners = [
        (-1.0, -1.0, 0.0, 1.0),
        (1.0, -1.0, 1.0, 1.0),
        (1.0, 1.0, 1.0, 0.0),
        (-1.0, 1.0, 0.0, 0.0),
    ];
    for &(sx, sy_c, u, v) in &corners {
        verts.push(MeshSlabVertex {
            position: [
                center[0] + right[0] * (sx * half_w) + up[0] * (sy_c * half_h),
                center[1] + right[1] * (sx * half_w) + up[1] * (sy_c * half_h),
                center[2] + right[2] * (sx * half_w) + up[2] * (sy_c * half_h),
            ],
            uv0_x: u,
            normal: norm,
            uv0_y: v,
            tangent: [right[0], right[1], right[2], 1.0],
            color: [
                ao,
                ao,
                ao,
                (0.45 + 0.55 * (sy_c * 0.5 + 0.5)).clamp(0.0, 1.0),
            ],
        });
    }
    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

/// Asset 1: Multi-LOD eucalyptus canopy:
/// - LOD0: 32 crisp alpha-tested crossed leaf-sprig cards
/// - LOD1: 16 alpha-tested leaf-sprig cards
/// - LOD2: Band 2 Parallax Impostor crossed crown billboards (`REP_KIND_OCTAHEDRAL_IMPOSTOR`)
/// - LOD3: Band 3 SGGX anisotropic microflake far-horizon crown (`REP_KIND_SGGX_CANOPY`)
pub fn build_eucalyptus_canopy_asset() -> SlabAssetInput {
    let mut verts = Vec::new();
    let mut lod0 = Vec::new();
    let mut lod1 = Vec::new();
    let clusters: [([f32; 3], f32); 16] = [
        ([0.78, 2.48, 0.42], 0.56),
        ([-0.74, 2.58, 0.34], 0.58),
        ([0.36, 2.74, -0.68], 0.55),
        ([-0.46, 2.38, -0.58], 0.54),
        ([-0.08, 2.95, 0.08], 0.62),
        ([0.42, 2.86, 0.14], 0.52),
        ([-0.38, 2.84, 0.18], 0.54),
        ([0.05, 2.66, 0.58], 0.52),
        ([0.08, 2.56, -0.45], 0.50),
        ([0.92, 2.26, -0.10], 0.48),
        ([-0.88, 2.32, -0.14], 0.48),
        ([0.52, 2.28, 0.66], 0.46),
        ([-0.52, 2.30, 0.62], 0.46),
        ([0.22, 3.10, -0.22], 0.50),
        ([-0.24, 3.06, -0.18], 0.48),
        ([0.02, 2.42, 0.02], 0.52),
    ];
    for (ci, &(c, sz)) in clusters.iter().enumerate() {
        let yaw_a = ci as f32 * 1.13;
        let yaw_b = yaw_a + 1.57;
        let pitch_a = 0.25 * ((ci as f32 * 1.7).sin());
        let pitch_b = -0.22 * ((ci as f32 * 2.1).cos());
        let ao = (0.72 + 0.28 * ((c[1] - 2.1) / 1.1).clamp(0.0, 1.0)).clamp(0.65, 1.0);
        push_card_quad(&mut verts, &mut lod0, c, yaw_a, pitch_a, sz, sz * 0.92, ao);
        push_card_quad(
            &mut verts,
            &mut lod0,
            c,
            yaw_b,
            pitch_b,
            sz * 0.95,
            sz * 0.88,
            ao,
        );
        if ci < 10 {
            push_card_quad(
                &mut verts,
                &mut lod1,
                c,
                yaw_a,
                pitch_a,
                sz * 1.15,
                sz * 1.05,
                ao,
            );
        }
    }

    // LOD2: Band 2 Parallax Impostor crossed crown cards (layer 3 texture).
    let mut lod2 = Vec::new();
    for k in 0..3 {
        let yaw = (k as f32) * (std::f32::consts::PI / 3.0);
        push_card_quad(
            &mut verts,
            &mut lod2,
            [0.0, 1.72, 0.0],
            yaw,
            0.0,
            1.38,
            1.68,
            0.92,
        );
    }

    // LOD3: Band 3 SGGX anisotropic microflake far-horizon crown silhouette seated at ground level.
    let mut lod3 = Vec::new();
    let (s_verts, s_idx) = build_perturbed_dome([0.0, 0.52, 0.0], [1.12, 0.84, 1.06], 10, 6, 41);
    let base3 = verts.len() as u32;
    verts.extend(s_verts);
    lod3.extend(s_idx.into_iter().map(|i| i + base3));

    SlabAssetInput {
        asset_id: 1002,
        vertices: verts,
        lod_indices: [lod0, lod1, lod2, lod3],
        lod_rep_kinds: [
            SLAB_REP_BREP,
            SLAB_REP_BREP,
            REP_KIND_OCTAHEDRAL_IMPOSTOR,
            REP_KIND_SGGX_CANOPY,
        ],
        bounding_sphere: [0.0, 2.4, 0.0, 1.9],
    }
}

fn build_perturbed_dome(
    center: [f32; 3],
    radii: [f32; 3],
    seg_u: u32,
    seg_v: u32,
    seed: u32,
) -> (Vec<MeshSlabVertex>, Vec<u32>) {
    let mut verts = Vec::new();
    let mut indices = Vec::new();
    for iv in 0..=seg_v {
        let v = iv as f32 / seg_v as f32;
        let phi = v * std::f32::consts::PI;
        let sp = phi.sin();
        let cp = phi.cos();
        for iu in 0..=seg_u {
            let u = iu as f32 / seg_u as f32;
            let theta = u * std::f32::consts::TAU;
            let (st, ct) = theta.sin_cos();
            let nx = sp * ct;
            let ny = cp;
            let nz = sp * st;
            let noise = 0.86
                + 0.14 * (nx * 3.7 + seed as f32).sin() * (nz * 4.1 - seed as f32 * 0.5).cos()
                + 0.08 * (ny * 5.3 + nx * 2.9).cos();
            let flat_bottom = if ny < -0.35 { 0.62 } else { 1.0 };
            let px = center[0] + nx * radii[0] * noise;
            let py = center[1] + ny * radii[1] * noise * flat_bottom;
            let pz = center[2] + nz * radii[2] * noise;
            let ao = 0.62 + 0.38 * (ny * 0.5 + 0.5);
            verts.push(MeshSlabVertex {
                position: [px, py, pz],
                uv0_x: u * 2.0,
                normal: [nx, ny, nz],
                uv0_y: v * 2.0,
                tangent: [-st, 0.0, ct, 1.0],
                color: [ao, ao, ao, 1.0],
            });
        }
    }
    let stride = seg_u + 1;
    for iv in 0..seg_v {
        for iu in 0..seg_u {
            let i0 = iv * stride + iu;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }
    (verts, indices)
}

/// Asset 2: Sculpted angular Australian granite riverbank boulder with flat bedded base.
pub fn build_riverbank_boulder_asset() -> SlabAssetInput {
    let (mut verts, lod0) = build_perturbed_dome([0.0, 0.24, 0.0], [0.58, 0.36, 0.48], 14, 10, 7);
    let (v1, i1) = build_perturbed_dome([0.0, 0.24, 0.0], [0.58, 0.36, 0.48], 8, 6, 7);
    let b1 = verts.len() as u32;
    verts.extend(v1);
    let lod1: Vec<u32> = i1.into_iter().map(|i| i + b1).collect();
    SlabAssetInput {
        asset_id: 1003,
        vertices: verts,
        lod_indices: [lod0, lod1.clone(), lod1.clone(), lod1],
        lod_rep_kinds: [SLAB_REP_BREP; 4],
        bounding_sphere: [0.0, 0.24, 0.0, 0.68],
    }
}

/// Asset 3: Weathered fallen eucalyptus timber log.
pub fn build_fallen_timber_asset() -> SlabAssetInput {
    let mut verts = Vec::new();
    let mut lod0 = Vec::new();
    let mut lod1 = Vec::new();
    push_tapered_limb(
        &mut verts,
        &mut lod0,
        [-0.85, 0.14, 0.0],
        [0.85, 0.11, 0.06],
        0.17,
        0.11,
        9,
        4,
    );
    push_tapered_limb(
        &mut verts,
        &mut lod1,
        [-0.85, 0.14, 0.0],
        [0.85, 0.11, 0.06],
        0.17,
        0.11,
        5,
        2,
    );
    SlabAssetInput {
        asset_id: 1004,
        vertices: verts,
        lod_indices: [lod0, lod1.clone(), lod1.clone(), lod1],
        lod_rep_kinds: [SLAB_REP_BREP; 4],
        bounding_sphere: [0.0, 0.14, 0.0, 0.92],
    }
}

/// Evaluates terrain normal at `(x, z)` via central finite differences on `valley_height`.
pub fn valley_normal(x: f32, z: f32) -> [f32; 3] {
    let eps = 0.06;
    let hx = valley_height(x + eps, z) - valley_height(x - eps, z);
    let hz = valley_height(x, z + eps) - valley_height(x, z - eps);
    let nx = -hx / (2.0 * eps);
    let nz = -hz / (2.0 * eps);
    let inv = 1.0 / (nx * nx + 1.0 + nz * nz).sqrt();
    [nx * inv, inv, nz * inv]
}

/// Builds the `(height, nx, ny, nz)` terrain grid uploaded to the GPU for
/// `foliage_lod.wgsl::biome_grass_scatter_indirect`.
pub fn build_valley_terrain_scatter_grid(
    grid_dim: u32,
    min_xz: [f32; 2],
    max_xz: [f32; 2],
) -> Vec<[f32; 4]> {
    let n = grid_dim.max(2) as usize;
    let mut samples = Vec::with_capacity(n * n);
    let denom = (n - 1) as f32;
    for iz in 0..n {
        let vz = iz as f32 / denom;
        let z = min_xz[1] + (max_xz[1] - min_xz[1]) * vz;
        for ix in 0..n {
            let ux = ix as f32 / denom;
            let x = min_xz[0] + (max_xz[0] - min_xz[0]) * ux;
            let h = valley_height(x, z);
            let norm = valley_normal(x, z);
            samples.push([h, norm[0], norm[1], norm[2]]);
        }
    }
    samples
}
