//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Scene builders and matrix utilities for WP-SOTA-16 Probe 2 (`volumetric_aerial_sync`).

use super::{srgb_u8_to_linear, ProceduralScene};
use qualia_core_db::container_10d::MaterialRecord;
use qualia_core_db::render::gpu::RefractiveGlassVertex;

pub fn build_horizon_shadow_scene() -> ProceduralScene {
    let mut scene = ProceduralScene::new();
    let mut ground = MaterialRecord::legacy_default();
    ground.base_color = [0.28, 0.34, 0.24, 1.0];
    ground.roughness = 0.90;
    let m_ground = scene.add_material(ground);

    let mut pillar = MaterialRecord::legacy_default();
    pillar.base_color = [0.42, 0.39, 0.36, 1.0];
    pillar.roughness = 0.80;
    let m_pillar = scene.add_material(pillar);

    // Wide horizon plane extending out to z = -260 m for live GPU sky-synced aerial perspective.
    scene.add_quad(
        [
            [-260.0, -1.0, -260.0],
            [260.0, -1.0, -260.0],
            [260.0, -1.0, 20.0],
            [-260.0, -1.0, 20.0],
        ],
        [0.0, 1.0, 0.0],
        40.0,
        m_ground,
    );
    // Tall sun-occluding stone monolith on the left casting a live CSM shadow shaft into the froxel grid.
    scene.add_box([-3.6, 3.8, -6.5], [1.8, 4.8, 1.2], m_pillar);
    // Mid-distance and far silhouette ridges to visually reveal aerial perspective fade toward the horizon.
    scene.add_box([4.8, 2.2, -24.0], [3.2, 3.2, 1.8], m_pillar);
    scene.add_box([-8.0, 4.5, -58.0], [14.0, 5.5, 4.0], m_pillar);
    scene.add_box([8.0, 4.2, -88.0], [10.0, 5.2, 4.0], m_pillar);
    scene
}

pub fn build_stripe_backdrop_scene() -> ProceduralScene {
    let mut scene = ProceduralScene::new();
    let mut light = MaterialRecord::legacy_default();
    light.base_color = [0.92, 0.92, 0.90, 1.0];
    light.roughness = 0.8;
    let m_light = scene.add_material(light);

    let mut dark = MaterialRecord::legacy_default();
    dark.base_color = [0.05, 0.08, 0.16, 1.0];
    dark.roughness = 0.8;
    let m_dark = scene.add_material(dark);

    // Sharp vertical high-contrast stripes behind the refractive glass prism.
    for i in -6..6 {
        let x0 = (i as f32) * 0.45;
        let x1 = x0 + 0.45;
        let mat = if i % 2 == 0 { m_light } else { m_dark };
        scene.add_quad(
            [
                [x0, -2.5, -2.2],
                [x1, -2.5, -2.2],
                [x1, 2.5, -2.2],
                [x0, 2.5, -2.2],
            ],
            [0.0, 0.0, 1.0],
            1.0,
            mat,
        );
    }
    scene
}

pub fn build_angled_glass_prism() -> (Vec<RefractiveGlassVertex>, Vec<u32>) {
    // Angled thick glass lens/wedge in front of the center vertical stripe edge (x in [-0.75, 0.75]).
    // Tilted normal (+0.52, 0.0, 0.854) bends background rays horizontally via Snell's law (ior=1.5).
    let n = [0.52f32, 0.0, 0.854166];
    let t = [0.854166f32, 0.0, -0.52, 1.0];
    let verts = vec![
        RefractiveGlassVertex {
            position: [-0.78, -0.82, 0.35],
            normal: n,
            tangent: t,
            uv: [0.0, 1.0],
        },
        RefractiveGlassVertex {
            position: [0.78, -0.82, 0.35],
            normal: n,
            tangent: t,
            uv: [1.0, 1.0],
        },
        RefractiveGlassVertex {
            position: [0.78, 0.82, 0.35],
            normal: n,
            tangent: t,
            uv: [1.0, 0.0],
        },
        RefractiveGlassVertex {
            position: [-0.78, 0.82, 0.35],
            normal: n,
            tangent: t,
            uv: [0.0, 0.0],
        },
    ];
    let indices = vec![0, 1, 2, 0, 2, 3];
    (verts, indices)
}

pub fn find_stripe_edge_x(rgba: &[u8], w: u32, y: u32, x_start: u32, x_end: u32) -> f64 {
    let mut best_x = x_start as f64;
    let mut best_grad = -1.0f64;
    for x in (x_start + 1)..(x_end - 1) {
        let l0 = {
            let i = ((y * w + (x - 1)) * 4) as usize;
            0.2126 * srgb_u8_to_linear(rgba[i])
                + 0.7152 * srgb_u8_to_linear(rgba[i + 1])
                + 0.0722 * srgb_u8_to_linear(rgba[i + 2])
        };
        let l1 = {
            let i = ((y * w + (x + 1)) * 4) as usize;
            0.2126 * srgb_u8_to_linear(rgba[i])
                + 0.7152 * srgb_u8_to_linear(rgba[i + 1])
                + 0.0722 * srgb_u8_to_linear(rgba[i + 2])
        };
        let g = (l1 - l0).abs();
        if g > best_grad {
            best_grad = g;
            best_x = x as f64;
        }
    }
    best_x
}

pub fn mean_linear_rgb_band(rgba: &[u8], w: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> [f64; 3] {
    let mut acc = [0.0f64; 3];
    let mut n = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * w + x) * 4) as usize;
            acc[0] += srgb_u8_to_linear(rgba[i]);
            acc[1] += srgb_u8_to_linear(rgba[i + 1]);
            acc[2] += srgb_u8_to_linear(rgba[i + 2]);
            n += 1;
        }
    }
    let inv = 1.0 / (n.max(1) as f64);
    [acc[0] * inv, acc[1] * inv, acc[2] * inv]
}

pub fn invert_4x4(m: [[f32; 4]; 4]) -> [[f32; 4]; 4] {
    let mut a = [[0.0f64; 8]; 4];
    for c in 0..4 {
        for r in 0..4 {
            a[r][c] = f64::from(m[c][r]);
        }
        a[c][4 + c] = 1.0;
    }
    for i in 0..4 {
        let mut piv = i;
        for r in (i + 1)..4 {
            if a[r][i].abs() > a[piv][i].abs() {
                piv = r;
            }
        }
        a.swap(i, piv);
        let d = a[i][i];
        if d.abs() < 1.0e-12 {
            continue;
        }
        for k in 0..8 {
            a[i][k] /= d;
        }
        for r in 0..4 {
            if r != i {
                let f = a[r][i];
                for k in 0..8 {
                    a[r][k] -= f * a[i][k];
                }
            }
        }
    }
    let mut out = [[0.0f32; 4]; 4];
    for c in 0..4 {
        for r in 0..4 {
            out[c][r] = a[r][4 + c] as f32;
        }
    }
    out
}
