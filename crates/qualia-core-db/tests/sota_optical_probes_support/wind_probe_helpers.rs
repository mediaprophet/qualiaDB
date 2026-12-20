//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Geometry and thermal-GPU helper routines for WP-SOTA-16 Probe 3 (`correlated_wind_six_coupling`).

use qualia_core_db::render::gpu::{
    CohortRestVertexGpu, EmfWaveState, Matter64Record, PortalGpu, SpectralOpticalBands,
    ThermalEnvUniform, ThermalNodeTopology, THERMAL_NODE_FLAG_EXPOSED_SURFACE,
    THERMAL_NODE_UNCOUPLED,
};

pub const RING_SEGS: usize = 12;

#[allow(clippy::too_many_arguments)]
pub fn append_stem(
    positions: &mut Vec<[f32; 3]>,
    colors: &mut Vec<[f32; 4]>,
    uvs: &mut Vec<[f32; 2]>,
    tris: &mut Vec<[u32; 3]>,
    tri_cohorts: &mut Vec<u32>,
    rest_verts: &mut Vec<CohortRestVertexGpu>,
    root_x: f32,
    root_z: f32,
    radius_m: f32,
    height_m: f32,
    cohort_id: u32,
    color: [f32; 4],
) -> usize {
    let rings = 12usize;
    let base = positions.len() as u32;
    for r in 0..=rings {
        let s = r as f32 / rings as f32;
        let y = s * height_m;
        for a in 0..RING_SEGS {
            let th = (a as f32 / RING_SEGS as f32) * std::f32::consts::TAU;
            let (ct, st) = (th.cos(), th.sin());
            let pos = [root_x + radius_m * ct, y, root_z + radius_m * st];
            positions.push(pos);
            colors.push(color);
            uvs.push([a as f32 / RING_SEGS as f32, s]);
            rest_verts.push(CohortRestVertexGpu {
                pos_s: [pos[0], pos[1], pos[2], s],
                normal_len: [ct, 0.0, st, height_m],
                root_and_radius: [root_x, 0.0, root_z, radius_m],
                ids: [cohort_id, 0, 0, 0],
            });
        }
    }
    let tip_start = (base as usize) + rings * RING_SEGS;
    for r in 0..rings {
        for a in 0..RING_SEGS {
            let an = (a + 1) % RING_SEGS;
            let i0 = base + (r * RING_SEGS + a) as u32;
            let i1 = base + (r * RING_SEGS + an) as u32;
            let i2 = base + ((r + 1) * RING_SEGS + a) as u32;
            let i3 = base + ((r + 1) * RING_SEGS + an) as u32;
            tris.push([i0, i2, i1]);
            tris.push([i1, i2, i3]);
            tri_cohorts.push(cohort_id);
            tri_cohorts.push(cohort_id);
        }
    }
    tip_start
}

pub fn run_gpu_thermal_sim(
    gpu: &mut PortalGpu,
    matter: &[Matter64Record; 3],
    optical: &[SpectralOpticalBands; 3],
    waves: &[EmfWaveState; 3],
    env: ThermalEnvUniform,
    steps: u32,
) -> Vec<Matter64Record> {
    let topo = [ThermalNodeTopology {
        thickness_m: 0.008,
        area_m2: 1.0,
        volume_m3: 0.008,
        cos_solar_incidence: 1.0,
        h_conv_w_m2_k: 5.0,
        h_internal_w_m2_k: 0.0,
        coupled_node_index: THERMAL_NODE_UNCOUPLED,
        flags: THERMAL_NODE_FLAG_EXPOSED_SURFACE,
        coupling_area_m2: 0.0,
        pad0: 0,
        pad1: 0,
        pad2: 0,
    }; 3];
    gpu.configure_thermal_emf_nodes(matter, optical, waves, &topo, env)
        .expect("configure GPU thermal_emf nodes");
    let (out_matter, _out_waves) = gpu
        .step_thermal_emf_gpu(steps, env.dt_s)
        .expect("step GPU thermal_emf_pass");
    out_matter
}
