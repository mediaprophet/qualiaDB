//! Procedural 128x128 4-layer slab PBR albedo & normal textures for the WP-SOTA-10 biome probe:
//! - Layer 0: Eucalyptus fibrous bark
//! - Layer 1: Lichen-mottled Australian granite boulder
//! - Layer 2: Crisp alpha-tested eucalyptus lanceolate leaf-sprig cluster
//! - Layer 3: Band 2 parallax eucalyptus crown silhouette impostor
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

pub const SLAB_TEX_DIM: u32 = 128;

fn hash_u32(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    (x & 0xFFFF) as f32 / 65535.0
}

fn srgb_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn sobel_normals(heights: &[f32], dim: usize, strength: f32) -> Vec<u8> {
    let mut out = vec![0u8; dim * dim * 4];
    let at = |x: isize, y: isize| {
        heights[y.rem_euclid(dim as isize) as usize * dim + x.rem_euclid(dim as isize) as usize]
    };
    for y in 0..dim as isize {
        for x in 0..dim as isize {
            let gx = (at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1))
                - (at(x - 1, y - 1) + 2.0 * at(x - 1, y) + at(x - 1, y + 1));
            let gy = (at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1))
                - (at(x - 1, y - 1) + 2.0 * at(x, y - 1) + at(x + 1, y - 1));
            let nx = -gx * strength;
            let ny = -gy * strength;
            let nz = 1.0f32;
            let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
            let idx = (y as usize * dim + x as usize) * 4;
            out[idx] = srgb_u8(nx * inv * 0.5 + 0.5);
            out[idx + 1] = srgb_u8(ny * inv * 0.5 + 0.5);
            out[idx + 2] = srgb_u8(nz * inv * 0.5 + 0.5);
            out[idx + 3] = 255;
        }
    }
    out
}

pub fn build_slab_texture_layers() -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let d = SLAB_TEX_DIM as usize;
    let mut albedos = vec![vec![0u8; d * d * 4]; 4];
    let mut heights = vec![vec![0.5f32; d * d]; 4];

    // Layer 0: Eucalyptus fibrous bark (warm silver-grey with cinnamon fissures).
    for y in 0..d {
        let v = y as f32 / d as f32;
        for x in 0..d {
            let u = x as f32 / d as f32;
            let furrow = (u * 38.0 + (v * 6.28318).sin() * 1.4).sin() * 0.5 + 0.5;
            let fiber = (u * 95.0 + v * 12.0).sin() * 0.5 + 0.5;
            let n = hash_u32((x as u32).wrapping_mul(131) ^ (y as u32).wrapping_mul(977));
            let h = (0.55 * furrow + 0.30 * fiber + 0.15 * n).clamp(0.0, 1.0);
            heights[0][y * d + x] = h;
            let idx = (y * d + x) * 4;
            albedos[0][idx] = srgb_u8(0.28 + 0.24 * h);
            albedos[0][idx + 1] = srgb_u8(0.24 + 0.20 * h);
            albedos[0][idx + 2] = srgb_u8(0.20 + 0.16 * h);
            albedos[0][idx + 3] = 255;
        }
    }

    // Layer 1: Granite boulder with subtle ochre weathering and pale sage lichen patches.
    for y in 0..d {
        let v = y as f32 / d as f32;
        for x in 0..d {
            let u = x as f32 / d as f32;
            let macro_n = ((u * 9.0).sin() * (v * 8.0).cos()) * 0.25 + 0.5;
            let grain = hash_u32((x as u32).wrapping_mul(257) ^ (y as u32).wrapping_mul(613) ^ 19);
            let crack = ((u * 21.0 + v * 15.0).sin().abs()).powf(0.4);
            let h = (0.45 * macro_n + 0.35 * crack + 0.20 * grain).clamp(0.0, 1.0);
            heights[1][y * d + x] = h;
            let lichen = ((u - 0.32).hypot(v - 0.38) < 0.16 || (u - 0.72).hypot(v - 0.66) < 0.12)
                && grain > 0.35;
            let idx = (y * d + x) * 4;
            let (r, g, b) = if lichen {
                (0.38 + 0.12 * h, 0.44 + 0.12 * h, 0.31 + 0.08 * h)
            } else {
                (0.40 + 0.20 * h, 0.37 + 0.18 * h, 0.33 + 0.15 * h)
            };
            albedos[1][idx] = srgb_u8(r);
            albedos[1][idx + 1] = srgb_u8(g);
            albedos[1][idx + 2] = srgb_u8(b);
            albedos[1][idx + 3] = 255;
        }
    }

    // Layer 2: Crisp alpha-tested eucalyptus lanceolate leaf-sprig cluster.
    let leaf_specs: [(f32, f32, f32, f32, f32, f32); 18] = [
        (0.50, 0.16, 0.05, 0.17, 0.044, 0.12),
        (0.35, 0.24, -0.55, 0.19, 0.048, -0.15),
        (0.66, 0.25, 0.58, 0.18, 0.046, 0.18),
        (0.24, 0.37, -0.95, 0.20, 0.050, -0.18),
        (0.76, 0.38, 0.92, 0.20, 0.048, 0.16),
        (0.42, 0.38, -0.28, 0.18, 0.048, 0.10),
        (0.59, 0.39, 0.32, 0.19, 0.048, -0.12),
        (0.20, 0.53, -1.25, 0.19, 0.050, 0.14),
        (0.80, 0.54, 1.20, 0.19, 0.048, -0.14),
        (0.36, 0.52, -0.58, 0.21, 0.054, -0.10),
        (0.64, 0.52, 0.55, 0.21, 0.054, 0.12),
        (0.50, 0.50, 0.02, 0.20, 0.052, 0.08),
        (0.28, 0.68, -0.82, 0.19, 0.048, -0.14),
        (0.72, 0.68, 0.84, 0.19, 0.048, 0.14),
        (0.43, 0.66, -0.34, 0.19, 0.050, 0.12),
        (0.57, 0.67, 0.36, 0.19, 0.050, -0.10),
        (0.35, 0.80, -0.48, 0.16, 0.044, -0.08),
        (0.65, 0.80, 0.48, 0.16, 0.044, 0.08),
    ];
    for y in 0..d {
        let v = y as f32 / d as f32;
        for x in 0..d {
            let u = x as f32 / d as f32;
            let idx = (y * d + x) * 4;
            let mut hit_alpha = 0.0f32;
            let mut best_rgb = [0.0f32; 3];
            let mut best_h = 0.5f32;
            if v > 0.20 && v < 0.94 && (u - 0.50).abs() < 0.015 {
                hit_alpha = 1.0;
                best_rgb = [0.27, 0.21, 0.15];
                best_h = 0.42;
            }
            for (li, &(cx, cy, ang, len, wid, curve)) in leaf_specs.iter().enumerate() {
                let dx = u - cx;
                let dy = v - cy;
                let (s, c) = ang.sin_cos();
                let lx = dx * c + dy * s;
                let ly = -dx * s + dy * c;
                let t = ly / len;
                if !(-1.0..=1.0).contains(&t) {
                    continue;
                }
                let bent_x = lx - curve * (t * t) * len;
                let half_w = wid * (1.0 - t * t).max(0.0).powf(0.65);
                if bent_x.abs() <= half_w {
                    let edge_f = 1.0 - (bent_x.abs() / half_w.max(1e-4)).powf(3.0);
                    let vein = 1.0 - (bent_x.abs() / (half_w * 0.22 + 1e-4)).min(1.0);
                    let tone = hash_u32(li as u32 * 97 + 13);
                    hit_alpha = 1.0;
                    best_rgb = [
                        0.24 + 0.14 * tone + 0.06 * (1.0 - t.abs()),
                        0.41 + 0.16 * tone + 0.07 * edge_f,
                        0.19 + 0.09 * (1.0 - tone) + 0.04 * vein,
                    ];
                    best_h = 0.55 + 0.25 * edge_f + 0.12 * vein;
                }
            }
            heights[2][y * d + x] = best_h;
            albedos[2][idx] = srgb_u8(best_rgb[0]);
            albedos[2][idx + 1] = srgb_u8(best_rgb[1]);
            albedos[2][idx + 2] = srgb_u8(best_rgb[2]);
            albedos[2][idx + 3] = srgb_u8(hit_alpha);
        }
    }

    // Layer 3: Band 2 parallax eucalyptus crown impostor silhouette.
    let puffs: [(f32, f32, f32, f32); 11] = [
        (0.50, 0.30, 0.22, 0.85),
        (0.32, 0.38, 0.19, 0.72),
        (0.68, 0.38, 0.19, 0.78),
        (0.24, 0.52, 0.18, 0.65),
        (0.46, 0.46, 0.23, 0.90),
        (0.66, 0.52, 0.20, 0.74),
        (0.77, 0.55, 0.15, 0.62),
        (0.36, 0.62, 0.19, 0.60),
        (0.56, 0.63, 0.20, 0.64),
        (0.49, 0.19, 0.15, 0.92),
        (0.48, 0.74, 0.12, 0.45),
    ];
    for y in 0..d {
        let v = y as f32 / d as f32;
        for x in 0..d {
            let u = x as f32 / d as f32;
            let idx = (y * d + x) * 4;
            let grain = hash_u32((x as u32).wrapping_mul(311) ^ (y as u32).wrapping_mul(757));
            let mut cov = 0.0f32;
            let mut depth = 0.4f32;
            for &(px, py, rad, z) in &puffs {
                let dist = (u - px).hypot(v - py);
                let jitter = (u * 29.0 + v * 23.0).sin() * 0.025 + (grain - 0.5) * 0.03;
                if dist + jitter < rad {
                    cov = 1.0;
                    depth = depth.max(z * (1.0 - (dist / rad).powi(2) * 0.45));
                }
            }
            let trunk = v > 0.66 && v < 0.97 && (u - 0.50).abs() < 0.042;
            let (r, g, b, a) = if cov > 0.5 {
                // Sunlit upper-left olive-gold crown volume + cool lower-right sage bounce + leafy dapple.
                let sun_lobe = ((1.0 - v) * 0.65 + (1.0 - u) * 0.35).clamp(0.0, 1.0);
                let dapple =
                    ((u * 42.0 + v * 31.0).sin() * (u * 27.0 - v * 37.0).cos()) * 0.5 + 0.5;
                let lift = 0.72 + 0.42 * depth + 0.24 * sun_lobe + 0.12 * dapple;
                let warm = 0.08 * sun_lobe * depth;
                (
                    (0.27 * lift + warm).clamp(0.0, 1.0),
                    (0.46 * lift + 0.04 * sun_lobe).clamp(0.0, 1.0),
                    (0.20 * lift + 0.03 * (1.0 - sun_lobe)).clamp(0.0, 1.0),
                    1.0,
                )
            } else if trunk {
                (0.42, 0.35, 0.28, 1.0)
            } else {
                (0.0, 0.0, 0.0, 0.0)
            };
            heights[3][y * d + x] = depth;
            albedos[3][idx] = srgb_u8(r);
            albedos[3][idx + 1] = srgb_u8(g);
            albedos[3][idx + 2] = srgb_u8(b);
            albedos[3][idx + 3] = srgb_u8(a);
        }
    }

    let normals = vec![
        sobel_normals(&heights[0], d, 2.2),
        sobel_normals(&heights[1], d, 2.6),
        sobel_normals(&heights[2], d, 1.8),
        sobel_normals(&heights[3], d, 2.4),
    ];
    (albedos, normals)
}

pub fn build_river_valley_slab_instances(
    trunk_slot: u32,
    canopy_slot: u32,
    boulder_slot: u32,
    timber_slot: u32,
) -> Vec<qualia_core_db::render::gpu::SlabInstanceInput> {
    use super::terrain_probe_textures::valley_height;
    use qualia_core_db::render::gpu::{
        RepresentationPolicy, SlabInstanceInput, SlabInstanceVertex, SlabShadingMode,
    };

    let mut instances = Vec::new();
    let mut add_tree = |x: f32,
                        z: f32,
                        scale: f32,
                        yaw: f32,
                        policy: RepresentationPolicy,
                        layer: f32,
                        phase: f32| {
        let y = valley_height(x, z);
        if policy != RepresentationPolicy::OctahedralImpostor
            && policy != RepresentationPolicy::GaussianSurfelCloud
        {
            let mut tr = SlabInstanceVertex::from_trs([x, y, z], yaw, [scale, scale, scale]);
            tr.pbr_flags = [0.88, 0.0, 0.0, 0.0];
            tr.extra = [0.0, SlabShadingMode::OpaquePbr.as_f32(), phase, 0.0];
            instances.push(SlabInstanceInput {
                asset_slot: trunk_slot,
                transform: tr,
                local_bounding_radius: 1.9,
                rep_policy: policy,
                alpha_tested: false,
                alpha_salience: 1.0,
            });
        }
        let mut can = SlabInstanceVertex::from_trs([x, y, z], yaw, [scale, scale, scale]);
        let mode = match policy {
            RepresentationPolicy::OctahedralImpostor => SlabShadingMode::Band2Impostor,
            RepresentationPolicy::GaussianSurfelCloud => SlabShadingMode::Band3SggxCanopy,
            _ => SlabShadingMode::AlphaLeafCard,
        };
        let alpha_cutoff = if mode.is_alpha_tested() { 0.45 } else { 0.0 };
        can.pbr_flags = [0.64, 0.0, alpha_cutoff, 0.65];
        can.extra = [layer, mode.as_f32(), phase, 0.95];
        instances.push(SlabInstanceInput {
            asset_slot: canopy_slot,
            transform: can,
            local_bounding_radius: 1.9,
            rep_policy: policy,
            alpha_tested: mode.is_alpha_tested(),
            alpha_salience: 1.0,
        });
    };

    // Hero foreground eucalyptus trees (LOD0: branching trunks + crisp alpha-tested leaf cards).
    add_tree(
        -2.65,
        0.95,
        0.85,
        0.4,
        RepresentationPolicy::ExplicitMeshLod,
        2.0,
        0.3,
    );
    add_tree(
        -3.45,
        -1.65,
        0.95,
        1.8,
        RepresentationPolicy::ExplicitMeshLod,
        2.0,
        1.4,
    );
    add_tree(
        -2.15,
        -2.55,
        0.80,
        2.9,
        RepresentationPolicy::Auto,
        2.0,
        2.5,
    );

    // Mid-valley Band 2 Parallax Impostor trees (LOD2 -> gold in LodHeatmap).
    add_tree(
        -4.05,
        -3.65,
        0.88,
        0.9,
        RepresentationPolicy::OctahedralImpostor,
        3.0,
        3.1,
    );
    add_tree(
        -1.05,
        -4.15,
        0.82,
        1.5,
        RepresentationPolicy::OctahedralImpostor,
        3.0,
        4.0,
    );

    // Far-ridge Band 3 SGGX microflake canopy crowns seated firmly on the cliff-top plateau.
    add_tree(
        3.25,
        -3.55,
        0.78,
        2.4,
        RepresentationPolicy::GaussianSurfelCloud,
        2.0,
        5.1,
    );
    add_tree(
        4.10,
        -4.15,
        0.84,
        0.6,
        RepresentationPolicy::GaussianSurfelCloud,
        2.0,
        5.6,
    );
    add_tree(
        3.55,
        -1.65,
        0.74,
        1.3,
        RepresentationPolicy::GaussianSurfelCloud,
        2.0,
        6.1,
    );

    // Grounded riverbank granite boulders & cobble clusters — strictly on gentle bank/terrace.
    let boulders: [(f32, f32, [f32; 3], f32); 7] = [
        (-1.45, 1.65, [0.76, 0.62, 0.68], 0.3),
        (-1.05, 0.95, [0.44, 0.38, 0.42], 1.4),
        (-2.15, 2.35, [0.62, 0.48, 0.56], 2.2),
        (-1.45, -0.55, [0.72, 0.56, 0.64], 0.9),
        (-1.95, -1.45, [0.52, 0.42, 0.48], 1.9),
        (-3.55, 1.45, [0.84, 0.66, 0.74], 1.1),
        (-3.10, -0.15, [0.58, 0.46, 0.52], 2.6),
    ];
    for (bi, &(x, z, sc, yaw)) in boulders.iter().enumerate() {
        let y = valley_height(x, z) - 0.06;
        let mut b = SlabInstanceVertex::from_trs([x, y, z], yaw, sc);
        b.tint_lod = [0.95 - (bi % 3) as f32 * 0.06, 0.93, 0.90, 0.0];
        b.pbr_flags = [0.82, 0.0, 0.0, 0.0];
        b.extra = [1.0, SlabShadingMode::OpaquePbr.as_f32(), 0.0, 0.0];
        instances.push(SlabInstanceInput {
            asset_slot: boulder_slot,
            transform: b,
            local_bounding_radius: 0.68,
            rep_policy: RepresentationPolicy::Auto,
            alpha_tested: false,
            alpha_salience: 1.0,
        });
    }

    // Weathered fallen eucalyptus timber logs solidly grounded on the flat grassy terrace.
    for &(x, z, yaw, sc) in &[
        (-3.25f32, 1.85f32, 0.45f32, 0.95f32),
        (-2.65, 2.55, -0.25, 0.80),
    ] {
        let (sy, cy) = yaw.sin_cos();
        let h_a = valley_height(x - cy * 0.75 * sc, z + sy * 0.75 * sc);
        let h_b = valley_height(x + cy * 0.75 * sc, z - sy * 0.75 * sc);
        let y = h_a.min(h_b) - 0.04;
        let mut log = SlabInstanceVertex::from_trs([x, y, z], yaw, [sc, sc, sc]);
        log.tint_lod = [0.86, 0.82, 0.76, 0.0];
        log.pbr_flags = [0.90, 0.0, 0.0, 0.0];
        log.extra = [0.0, SlabShadingMode::OpaquePbr.as_f32(), 0.0, 0.0];
        instances.push(SlabInstanceInput {
            asset_slot: timber_slot,
            transform: log,
            local_bounding_radius: 0.92,
            rep_policy: RepresentationPolicy::Auto,
            alpha_tested: false,
            alpha_salience: 1.0,
        });
    }

    // Off-frustum instances (behind camera) to verify 6-plane frustum culling.
    for k in 0..6 {
        let mut off = SlabInstanceVertex::from_trs(
            [14.0 + k as f32 * 2.5, 1.0, 18.0 + k as f32 * 2.0],
            0.0,
            [1.0, 1.0, 1.0],
        );
        off.extra = [1.0, SlabShadingMode::OpaquePbr.as_f32(), 0.0, 0.0];
        instances.push(SlabInstanceInput {
            asset_slot: boulder_slot,
            transform: off,
            local_bounding_radius: 0.68,
            rep_policy: RepresentationPolicy::Auto,
            alpha_tested: false,
            alpha_salience: 1.0,
        });
    }

    // Cliff-occluded instances (inside camera frustum, deep behind sheer granite cliff wall) for HZB culling.
    for &(x, y, z) in &[
        (3.65, 0.45, -0.55),
        (3.85, 0.55, -1.25),
        (3.55, 0.35, -1.95),
        (3.95, 0.50, -2.55),
    ] {
        let mut occ = SlabInstanceVertex::from_trs([x, y, z], 0.0, [0.30, 0.30, 0.30]);
        occ.extra = [1.0, SlabShadingMode::OpaquePbr.as_f32(), 0.0, 0.0];
        instances.push(SlabInstanceInput {
            asset_slot: boulder_slot,
            transform: occ,
            local_bounding_radius: 0.30,
            rep_policy: RepresentationPolicy::Auto,
            alpha_tested: false,
            alpha_salience: 1.0,
        });
    }
    instances
}
