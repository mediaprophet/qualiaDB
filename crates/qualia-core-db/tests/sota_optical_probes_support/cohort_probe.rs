//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-14 `cohort_euler_bernoulli_compute_probe`: verifies frozen 32-byte `CohortDescriptor`
//! GPU `@compute` cantilever deflection against exact analytical Euler-Bernoulli with 16x
//! `EI ~ r^4` scaling, zero CPU vertex re-uploads, and live pass-trace dispatches.

use std::path::Path;

use qualia_core_db::container_10d::{
    build_watertight_mshl_v2_dag, MaterialRecord, OpacityMode, SubmeshRange,
};
use qualia_core_db::render::gpu::{
    euler_bernoulli_deformed_vertex_pos_m, AovOutputMode, CohortDescriptor, CohortRestVertexGpu,
    PortalGpu, RenderPassTrace, COHORT_FLAG_WIND_COUPLED,
};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};

use super::meshlet_probe::compute_smooth_normals;
use super::write_rgba8_png;

const COLUMN_RING_SEGS: usize = 16;

#[allow(clippy::too_many_arguments)]
fn append_cantilever_column(
    positions: &mut Vec<[f32; 3]>,
    colors: &mut Vec<[f32; 4]>,
    uvs: &mut Vec<[f32; 2]>,
    tris: &mut Vec<[u32; 3]>,
    tri_cohorts: &mut Vec<u32>,
    rest_verts: &mut Vec<CohortRestVertexGpu>,
    center_x: f32,
    radius_m: f32,
    height_m: f32,
    cohort_id: u32,
    color: [f32; 4],
) -> usize {
    let segs = COLUMN_RING_SEGS;
    let rings = 20usize;
    let base = positions.len() as u32;
    for r in 0..=rings {
        let s = r as f32 / rings as f32;
        let y = s * height_m;
        for a in 0..segs {
            let theta = (a as f32 / segs as f32) * std::f32::consts::TAU;
            let (ct, st) = (theta.cos(), theta.sin());
            let pos = [center_x + radius_m * ct, y, radius_m * st];
            let norm = [ct, 0.0, st];
            positions.push(pos);
            colors.push(color);
            uvs.push([a as f32 / segs as f32, s]);
            rest_verts.push(CohortRestVertexGpu {
                pos_s: [pos[0], pos[1], pos[2], s],
                normal_len: [norm[0], norm[1], norm[2], height_m],
                root_and_radius: [center_x, 0.0, 0.0, radius_m],
                ids: [cohort_id, 0, 0, 0],
            });
        }
    }
    let tip_ring_start = (base as usize) + rings * segs;
    for r in 0..rings {
        for a in 0..segs {
            let a_next = (a + 1) % segs;
            let i0 = base + (r * segs + a) as u32;
            let i1 = base + (r * segs + a_next) as u32;
            let i2 = base + ((r + 1) * segs + a) as u32;
            let i3 = base + ((r + 1) * segs + a_next) as u32;
            tris.push([i0, i2, i1]);
            tris.push([i1, i2, i3]);
            tri_cohorts.push(cohort_id);
            tri_cohorts.push(cohort_id);
        }
    }
    tip_ring_start
}

pub fn run_cohort_euler_bernoulli_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace) {
    let e_modulus_pa = 3.2e8_f32;
    let r_thin = 0.08_f32;
    let r_thick = 0.16_f32; // exact 2x radius => exact 16x flexural rigidity EI
    let beam_len_m = 3.0_f32;
    let wind_load = [360.0_f32, 0.0, 0.0];

    let cohorts = [
        CohortDescriptor::from_circular_cantilever(
            0,
            1,
            r_thin,
            1,
            e_modulus_pa,
            0.12,
            COHORT_FLAG_WIND_COUPLED,
        ),
        CohortDescriptor::from_circular_cantilever(
            1,
            1,
            r_thick,
            1,
            e_modulus_pa,
            0.12,
            COHORT_FLAG_WIND_COUPLED,
        ),
        CohortDescriptor::from_circular_cantilever(2, 1, 1.0, 2, 1.0e10, 0.5, 0),
    ];

    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut uvs = Vec::new();
    let mut tris = Vec::new();
    let mut tri_cohorts = Vec::new();
    let mut rest_verts = Vec::new();

    let thin_tip_ring = append_cantilever_column(
        &mut positions,
        &mut colors,
        &mut uvs,
        &mut tris,
        &mut tri_cohorts,
        &mut rest_verts,
        -0.85,
        r_thin,
        beam_len_m,
        0,
        [0.86, 0.56, 0.24, 1.0],
    );
    let thick_tip_ring = append_cantilever_column(
        &mut positions,
        &mut colors,
        &mut uvs,
        &mut tris,
        &mut tri_cohorts,
        &mut rest_verts,
        0.85,
        r_thick,
        beam_len_m,
        1,
        [0.44, 0.30, 0.18, 1.0],
    );

    let floor_base = positions.len();
    let (fnx, fnz) = (8usize, 8usize);
    for iz in 0..=fnz {
        for ix in 0..=fnx {
            let x = (ix as f32 / fnx as f32 - 0.5) * 6.0;
            let z = (iz as f32 / fnz as f32 - 0.5) * 6.0;
            positions.push([x, 0.0, z]);
            colors.push([0.48, 0.52, 0.44, 1.0]);
            uvs.push([ix as f32 / fnx as f32, iz as f32 / fnz as f32]);
            rest_verts.push(CohortRestVertexGpu {
                pos_s: [x, 0.0, z, 0.0],
                normal_len: [0.0, 1.0, 0.0, 1.0],
                root_and_radius: [0.0, 0.0, 0.0, 0.0],
                ids: [2, 0, 0, 0],
            });
        }
    }
    let fstride = (fnx + 1) as u32;
    for iz in 0..fnz as u32 {
        for ix in 0..fnx as u32 {
            let a = floor_base as u32 + iz * fstride + ix;
            let b = a + 1;
            let c = floor_base as u32 + (iz + 1) * fstride + ix;
            let d = c + 1;
            tris.push([a, c, b]);
            tris.push([b, c, d]);
            tri_cohorts.push(2);
            tri_cohorts.push(2);
        }
    }

    let normals = compute_smooth_normals(&positions, &tris);
    let dag = build_watertight_mshl_v2_dag(&positions, &tris, &tri_cohorts, cohorts.len() as u32)
        .expect("build multi-cohort MSHL v2 DAG");

    let mut gpu = PortalGpu::new_offscreen(width, height, 0).expect("offscreen PortalGpu");
    gpu.set_sky_preset(0);
    gpu.set_lighting(0.52, 0.78, 0.35, 2.5, 0.30);
    gpu.set_shadows_enabled(true);
    gpu.set_screen_space_ao_enabled(true);
    gpu.set_camera_target(0.08, 0.14, 5.4, 0.0, 1.45, 0.0);

    let mut mat = MaterialRecord::legacy_default();
    mat.id = 1;
    mat.base_color = [1.0, 1.0, 1.0, 1.0];
    mat.roughness = 0.65;
    mat.metallic = 0.0;
    mat.multiply_vertex_color = true;
    mat.opacity_mode = OpacityMode::Opaque;
    let flat_indices: Vec<u32> = tris.iter().flat_map(|t| t.iter().copied()).collect();
    let range = SubmeshRange {
        first_index: 0,
        index_count: flat_indices.len() as u32,
        material_id: 1,
        semantic_id: 1,
    };
    gpu.upload_mesh_colored_with_frames_and_materials_and_uv0(
        &positions,
        &colors,
        Some(&normals),
        None,
        Some(&uvs),
        &flat_indices,
        &[mat],
        &[range],
    )
    .expect("upload cohort columns mesh");
    gpu.configure_meshlet_dag(&dag, 5)
        .expect("configure multi-cohort MSHL v2 DAG");
    gpu.configure_structural_cohorts(&cohorts, &rest_verts)
        .expect("configure frozen 32B CohortDescriptor GPU buffers");

    let telemetry = SystemTelemetry::default();
    gpu.set_cohort_wind_forcing([40.0, 0.0, 0.0], [0.0; 3], beam_len_m, 0.0, 0.0);
    let _ = gpu
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &telemetry)
        .expect("render initial wind frame");
    gpu.set_cohort_wind_forcing(wind_load, [0.0; 3], beam_len_m, 0.0, 0.0);
    let beauty = gpu
        .render_aov_rgba8(AovOutputMode::Beauty, 1.0, &telemetry)
        .expect("render final Euler-Bernoulli beauty");
    assert!(
        gpu.fallback_counters().is_clean(),
        "ETALON_STRICT_NO_FALLBACK violation in cohort compute probe"
    );
    assert_eq!(
        gpu.cohort_cpu_vertex_reuploads(),
        0,
        "GPU cohort deformation must perform ZERO CPU vertex re-uploads"
    );
    let trace = gpu.last_pass_trace().clone();
    let cohort_pass = trace
        .passes
        .iter()
        .find(|p| p.pass_name == "cohort_deform")
        .expect("cohort_deform pass missing from render_pass_trace");
    assert!(cohort_pass.dispatches > 0);
    assert!(trace
        .passes
        .iter()
        .any(|p| p.pass_name == "meshlet_dag_cut" && p.dispatches > 0));

    let deformed = gpu
        .readback_deformed_mesh_vertices()
        .expect("readback GPU-deformed vertices directly from mesh.vertex_buf");
    assert_eq!(deformed.len(), positions.len());

    let mut max_err_m = 0.0_f32;
    for (i, rv) in rest_verts.iter().enumerate() {
        let cid = rv.ids[0] as usize;
        let expected_pos = euler_bernoulli_deformed_vertex_pos_m(
            &cohorts[cid],
            rv,
            beam_len_m,
            wind_load,
            [0.0; 3],
            0.0,
            0.0,
            1.25,
            1.0,
        );
        let err = ((deformed[i][0] - expected_pos[0]).powi(2)
            + (deformed[i][1] - expected_pos[1]).powi(2)
            + (deformed[i][2] - expected_pos[2]).powi(2))
        .sqrt();
        max_err_m = max_err_m.max(err);
    }
    assert!(
        max_err_m < 1.0e-4,
        "GPU deformed vertices diverged from analytical Euler-Bernoulli + Rodrigues rotation: max_err={max_err_m} m"
    );

    let ring_center_dx = |ring_start: usize| -> f32 {
        let sum: f32 = (0..COLUMN_RING_SEGS)
            .map(|k| deformed[ring_start + k][0] - rest_verts[ring_start + k].pos_s[0])
            .sum();
        sum / (COLUMN_RING_SEGS as f32)
    };
    let thin_tip_dx = ring_center_dx(thin_tip_ring);
    let thick_tip_dx = ring_center_dx(thick_tip_ring);
    let floor_dx = deformed[floor_base][0] - rest_verts[floor_base].pos_s[0];
    let ratio = thin_tip_dx / thick_tip_dx;
    assert!(
        (ratio - 16.0).abs() < 1.0e-3,
        "expected thin/thick centerline deflection ratio == 16.0 (EI ~ r^4), got {ratio}"
    );
    assert!(floor_dx.abs() < 1.0e-6);

    write_rgba8_png(
        &out_dir.join("cohort_euler_bernoulli_beauty.png"),
        width,
        height,
        &beauty,
    );

    let metrics = json!({
        "cohort_descriptor_bytes": std::mem::size_of::<CohortDescriptor>(),
        "thin_radius_m": r_thin,
        "thick_radius_m": r_thick,
        "ei_thin_n_m2": cohorts[0].flexural_rigidity_ei,
        "ei_thick_n_m2": cohorts[1].flexural_rigidity_ei,
        "ei_ratio_thick_over_thin": cohorts[1].flexural_rigidity_ei / cohorts[0].flexural_rigidity_ei,
        "thin_tip_deflection_m": thin_tip_dx,
        "thick_tip_deflection_m": thick_tip_dx,
        "deflection_ratio_thin_over_thick": ratio,
        "rigid_floor_deflection_m": floor_dx,
        "max_analytical_error_m": max_err_m,
        "cpu_vertex_reuploads": gpu.cohort_cpu_vertex_reuploads(),
        "cohort_deform_dispatches": cohort_pass.dispatches,
    });
    (metrics, trace)
}
