//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! Scene geometry, thermal container solver, and LWIR material helpers for
//! WP-SOTA-19 Phase 3 Reference Vertical Slice (`reference_vertical_slice_tree_and_thermal`).

use super::wind_probe_helpers::append_stem;
use etalon_render::{THERMAL_ENV_FLAG_LATENT_EVAP, THERMAL_ENV_FLAG_WIND_CONVECTION};
use qualia_core_db::container_10d::{MaterialRecord, OpacityMode, SubmeshRange};
use qualia_core_db::render::gpu::{
    ironbow_lwir_linear_rgb, CohortDescriptor, CohortRestVertexGpu, EmfWaveState, Matter64Record,
    PortalGpu, ThermalEnvUniform, ThermalNodeTopology, WaveMatterPreset,
    COHORT_FLAG_ACOUSTIC_EMITTER, COHORT_FLAG_THERMAL_ACTIVE, COHORT_FLAG_WIND_COUPLED,
    DEFAULT_AMBIENT_TEMP_K, THERMAL_NODE_FLAG_COUPLED_NEIGHBOR, THERMAL_NODE_FLAG_EXPOSED_SURFACE,
    THERMAL_NODE_UNCOUPLED,
};

const ALL_COHORT_FLAGS: u32 =
    COHORT_FLAG_WIND_COUPLED | COHORT_FLAG_ACOUSTIC_EMITTER | COHORT_FLAG_THERMAL_ACTIVE;

pub struct VerticalSliceGeometry {
    pub cohorts: [CohortDescriptor; 5],
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub tris: Vec<[u32; 3]>,
    pub indices: Vec<u32>,
    pub tri_cohorts: Vec<u32>,
    pub rest_verts: Vec<CohortRestVertexGpu>,
    pub ranges: Vec<SubmeshRange>,
}

fn compute_smooth_normals(positions: &[[f32; 3]], tris: &[[u32; 3]]) -> Vec<[f32; 3]> {
    let mut accum = vec![[0.0f32; 3]; positions.len()];
    for &[i0, i1, i2] in tris {
        let (p0, p1, p2) = (
            positions[i0 as usize],
            positions[i1 as usize],
            positions[i2 as usize],
        );
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        for idx in [i0 as usize, i1 as usize, i2 as usize] {
            accum[idx][0] += n[0];
            accum[idx][1] += n[1];
            accum[idx][2] += n[2];
        }
    }
    accum
        .into_iter()
        .map(|n| {
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if len > 1.0e-6 {
                [n[0] / len, n[1] / len, n[2] / len]
            } else {
                [0.0, 1.0, 0.0]
            }
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn append_box_static(
    positions: &mut Vec<[f32; 3]>,
    colors: &mut Vec<[f32; 4]>,
    uvs: &mut Vec<[f32; 2]>,
    tris: &mut Vec<[u32; 3]>,
    tri_cohorts: &mut Vec<u32>,
    rest_verts: &mut Vec<CohortRestVertexGpu>,
    c: [f32; 3],
    h: [f32; 3],
    cohort_id: u32,
    col: [f32; 4],
) {
    let (x0, x1) = (c[0] - h[0], c[0] + h[0]);
    let (y0, y1) = (c[1] - h[1], c[1] + h[1]);
    let (z0, z1) = (c[2] - h[2], c[2] + h[2]);
    let faces = [
        (
            [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]],
            [0.0, 0.0, 1.0],
        ),
        (
            [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]],
            [0.0, 0.0, -1.0],
        ),
        (
            [[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]],
            [0.0, 1.0, 0.0],
        ),
        (
            [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]],
            [-1.0, 0.0, 0.0],
        ),
        (
            [[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]],
            [1.0, 0.0, 0.0],
        ),
    ];
    for (corners, n) in faces {
        let base = positions.len() as u32;
        for (k, p) in corners.iter().enumerate() {
            positions.push(*p);
            colors.push(col);
            uvs.push([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]][k]);
            rest_verts.push(CohortRestVertexGpu {
                pos_s: [p[0], p[1], p[2], 0.0],
                normal_len: [n[0], n[1], n[2], 1.0],
                root_and_radius: [c[0], c[1], c[2], 1.0],
                ids: [cohort_id, 0, 0, 0],
            });
        }
        tris.push([base, base + 1, base + 2]);
        tris.push([base, base + 2, base + 3]);
        tri_cohorts.push(cohort_id);
        tri_cohorts.push(cohort_id);
    }
}

pub fn build_vertical_slice_geometry() -> VerticalSliceGeometry {
    let (e_wood, e_leaf) = (1.2e10_f32, 4.0e7_f32);
    let cohorts = [
        CohortDescriptor::from_circular_cantilever(
            0,
            1,
            0.35,
            1001,
            e_wood,
            0.08,
            ALL_COHORT_FLAGS,
        ),
        CohortDescriptor::from_circular_cantilever(
            1,
            7,
            0.12,
            1001,
            e_wood,
            0.08,
            ALL_COHORT_FLAGS,
        ),
        CohortDescriptor::from_circular_cantilever(
            8,
            42,
            0.035,
            1002,
            e_wood,
            0.065,
            ALL_COHORT_FLAGS,
        ),
        CohortDescriptor::from_circular_cantilever(
            50,
            380,
            0.007,
            1002,
            e_wood,
            0.065,
            ALL_COHORT_FLAGS,
        ),
        CohortDescriptor::from_circular_cantilever(
            430,
            48000,
            0.0008,
            1014,
            e_leaf,
            0.14,
            ALL_COHORT_FLAGS,
        ),
    ];

    let (mut positions, mut colors, mut uvs) = (Vec::new(), Vec::new(), Vec::new());
    let (mut tris, mut tri_cohorts, mut rest_verts) = (Vec::new(), Vec::new(), Vec::new());
    let mut ranges = Vec::new();

    let f0 = 0u32;
    append_box_static(
        &mut positions,
        &mut colors,
        &mut uvs,
        &mut tris,
        &mut tri_cohorts,
        &mut rest_verts,
        [0.0, -0.25, 0.0],
        [5.2, 0.25, 4.5],
        0,
        [0.44, 0.42, 0.36, 1.0],
    );
    append_stem(
        &mut positions,
        &mut colors,
        &mut uvs,
        &mut tris,
        &mut tri_cohorts,
        &mut rest_verts,
        -1.35,
        -0.3,
        0.22,
        2.8,
        0,
        [0.48, 0.42, 0.36, 1.0],
    );
    for &(dx, dz) in &[(-0.42, -0.15), (0.45, 0.12)] {
        append_stem(
            &mut positions,
            &mut colors,
            &mut uvs,
            &mut tris,
            &mut tri_cohorts,
            &mut rest_verts,
            -1.35 + dx,
            -0.3 + dz,
            0.11,
            2.9,
            1,
            [0.54, 0.46, 0.38, 1.0],
        );
    }
    ranges.push(SubmeshRange {
        first_index: f0,
        index_count: (tris.len() * 3) as u32 - f0,
        material_id: 1,
        semantic_id: 1,
    });

    let f1 = (tris.len() * 3) as u32;
    for &(dx, dz, r, h, cid) in &[
        (-0.85, -0.25, 0.055, 3.1, 2u32),
        (0.85, -0.10, 0.055, 3.1, 2u32),
        (-1.10, 0.20, 0.032, 3.3, 3u32),
        (1.05, 0.18, 0.032, 3.3, 3u32),
        (-0.55, 0.30, 0.020, 3.5, 4u32),
        (0.0, 0.22, 0.020, 3.65, 4u32),
        (0.55, 0.28, 0.020, 3.5, 4u32),
    ] {
        append_stem(
            &mut positions,
            &mut colors,
            &mut uvs,
            &mut tris,
            &mut tri_cohorts,
            &mut rest_verts,
            -1.35 + dx,
            -0.3 + dz,
            r,
            h,
            cid,
            [0.34, 0.54, 0.42, 1.0],
        );
    }
    ranges.push(SubmeshRange {
        first_index: f1,
        index_count: (tris.len() * 3) as u32 - f1,
        material_id: 2,
        semantic_id: 2,
    });

    let f2 = (tris.len() * 3) as u32;
    append_box_static(
        &mut positions,
        &mut colors,
        &mut uvs,
        &mut tris,
        &mut tri_cohorts,
        &mut rest_verts,
        [1.15, 0.52, 0.35],
        [0.58, 0.52, 0.48],
        0,
        [1.0, 1.0, 1.0, 1.0],
    );
    ranges.push(SubmeshRange {
        first_index: f2,
        index_count: (tris.len() * 3) as u32 - f2,
        material_id: 3,
        semantic_id: 3,
    });

    let f3 = (tris.len() * 3) as u32;
    append_box_static(
        &mut positions,
        &mut colors,
        &mut uvs,
        &mut tris,
        &mut tri_cohorts,
        &mut rest_verts,
        [2.55, 0.52, 0.35],
        [0.58, 0.52, 0.48],
        0,
        [1.0, 1.0, 1.0, 1.0],
    );
    ranges.push(SubmeshRange {
        first_index: f3,
        index_count: (tris.len() * 3) as u32 - f3,
        material_id: 4,
        semantic_id: 4,
    });

    let normals = compute_smooth_normals(&positions, &tris);
    let indices: Vec<u32> = tris.iter().flat_map(|t| t.iter().copied()).collect();
    VerticalSliceGeometry {
        cohorts,
        positions,
        normals,
        colors,
        uvs,
        tris,
        indices,
        tri_cohorts,
        rest_verts,
        ranges,
    }
}

/// Solves a 30-minute (`1,800 s`, 360 steps x 5 s) coupled solar-thermal + conductive-water +
/// forced-convection GPU simulation (`thermal_emf.wgsl`) for Black vs White vehicle/water containers.
pub fn solve_paired_thermal_containers(
    gpu: &mut PortalGpu,
    wind_speed_m_s: f32,
) -> (Vec<Matter64Record>, Vec<EmfWaveState>) {
    let p_black = WaveMatterPreset::carbon_black_enamel_panel();
    let p_white = WaveMatterPreset::titanium_white_enamel_panel();
    let p_water = WaveMatterPreset::liquid_water_interior();
    let p_leaf = WaveMatterPreset::foliage_leaf();

    let matter = [
        p_black.matter,
        p_water.matter,
        p_white.matter,
        p_water.matter,
        p_leaf.matter,
    ];
    let optical = [
        p_black.optical,
        p_water.optical,
        p_white.optical,
        p_water.optical,
        p_leaf.optical,
    ];
    let waves = [
        p_black.initial_wave,
        p_water.initial_wave,
        p_white.initial_wave,
        p_water.initial_wave,
        p_leaf.initial_wave,
    ];

    let panel_topo = |water_idx: u32| ThermalNodeTopology {
        thickness_m: 0.002,
        area_m2: 1.0,
        volume_m3: 0.002,
        cos_solar_incidence: 1.0,
        h_conv_w_m2_k: 5.0,
        h_internal_w_m2_k: 45.0,
        coupled_node_index: water_idx,
        flags: THERMAL_NODE_FLAG_EXPOSED_SURFACE | THERMAL_NODE_FLAG_COUPLED_NEIGHBOR,
        coupling_area_m2: 1.0,
        pad0: 0,
        pad1: 0,
        pad2: 0,
    };
    let water_topo = |panel_idx: u32| ThermalNodeTopology {
        thickness_m: 0.02,
        area_m2: 1.0,
        volume_m3: 0.02,
        cos_solar_incidence: 0.0,
        h_conv_w_m2_k: 0.0,
        h_internal_w_m2_k: 45.0,
        coupled_node_index: panel_idx,
        flags: THERMAL_NODE_FLAG_COUPLED_NEIGHBOR,
        coupling_area_m2: 1.0,
        pad0: 0,
        pad1: 0,
        pad2: 0,
    };
    let leaf_topo = ThermalNodeTopology {
        thickness_m: 0.001,
        area_m2: 1.0,
        volume_m3: 0.001,
        cos_solar_incidence: 0.65,
        h_conv_w_m2_k: 5.0,
        h_internal_w_m2_k: 0.0,
        coupled_node_index: THERMAL_NODE_UNCOUPLED,
        flags: THERMAL_NODE_FLAG_EXPOSED_SURFACE,
        coupling_area_m2: 0.0,
        pad0: 0,
        pad1: 0,
        pad2: 0,
    };
    let topo = [
        panel_topo(1),
        water_topo(0),
        panel_topo(3),
        water_topo(2),
        leaf_topo,
    ];
    let flags = if wind_speed_m_s > 0.05 {
        THERMAL_ENV_FLAG_WIND_CONVECTION | THERMAL_ENV_FLAG_LATENT_EVAP
    } else {
        0
    };
    let env = ThermalEnvUniform::new_solar_1000(DEFAULT_AMBIENT_TEMP_K, 263.15, 5.0, 5)
        .with_wind_and_evap(wind_speed_m_s, 0.48, 2.5, 1.0, 80.0, 0.5, 40.0, flags);
    gpu.configure_thermal_emf_nodes(&matter, &optical, &waves, &topo, env)
        .expect("configure paired thermal_emf nodes");
    gpu.step_thermal_emf_gpu(360, 5.0)
        .expect("step GPU thermal_emf_pass")
}

pub fn lwir_mat(id: u64, temp_k: f32, t_min: f32, t_max: f32) -> MaterialRecord {
    let norm = ((temp_k - t_min) / (t_max - t_min).max(1.0)).clamp(0.0, 1.0);
    let rgb = ironbow_lwir_linear_rgb(norm);
    MaterialRecord {
        id,
        base_color: [rgb[0] * 0.2, rgb[1] * 0.2, rgb[2] * 0.2, 1.0],
        emissive: [rgb[0] * 1.15, rgb[1] * 1.15, rgb[2] * 1.15],
        roughness: 0.85,
        opacity_mode: OpacityMode::Opaque,
        ..MaterialRecord::legacy_default()
    }
}

pub fn mean_abs_rgb_diff(a: &[u8], b: &[u8]) -> f32 {
    assert_eq!(a.len(), b.len());
    let mut sum = 0.0f64;
    let pixels = (a.len() / 4).max(1);
    for px in 0..pixels {
        let i = px * 4;
        for c in 0..3 {
            sum += f64::from(a[i + c].abs_diff(b[i + c])) / 255.0;
        }
    }
    (sum / (pixels as f64 * 3.0)) as f32
}
