//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-14 `meshlet_watertight_probe` + `master_lod0_integrity` on headless Vulkan (`llvmpipe`).

use std::path::Path;

use qualia_core_db::container_10d::{
    attach_meshlet_dag_v2_section, build_watertight_mshl_v2_dag, read_meshlet_dag_v2_section,
    verify_cut_watertightness, MaterialRecord, OpacityMode, SubmeshRange,
};
use qualia_core_db::render::assets::Mesh;
use qualia_core_db::render::compile_10d::{compile_mesh_to_10d, decode_10d_mesh};
use qualia_core_db::render::gpu::{
    meshlet_error_threshold_px_for_tier, AovOutputMode, PortalGpu, RenderPassTrace,
};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use super::write_rgba8_png;

pub(super) fn compute_smooth_normals(positions: &[[f32; 3]], tris: &[[u32; 3]]) -> Vec<[f32; 3]> {
    let mut normals = vec![[0.0f32; 3]; positions.len()];
    for &[a, b, c] in tris {
        let p0 = positions[a as usize];
        let p1 = positions[b as usize];
        let p2 = positions[c as usize];
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        for idx in [a as usize, b as usize, c as usize] {
            normals[idx][0] += n[0];
            normals[idx][1] += n[1];
            normals[idx][2] += n[2];
        }
    }
    for n in &mut normals {
        let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if l > 1.0e-6 {
            n[0] /= l;
            n[1] /= l;
            n[2] /= l;
        } else {
            *n = [0.0, 1.0, 0.0];
        }
    }
    normals
}

fn build_canyon_terrain(
    nx: usize,
    nz: usize,
) -> (Vec<[f32; 3]>, Vec<[f32; 2]>, Vec<[f32; 4]>, Vec<[u32; 3]>) {
    let mut positions = Vec::with_capacity((nx + 1) * (nz + 1));
    let mut uvs = Vec::with_capacity((nx + 1) * (nz + 1));
    let mut colors = Vec::with_capacity((nx + 1) * (nz + 1));
    for iz in 0..=nz {
        for ix in 0..=nx {
            let u = ix as f32 / nx as f32;
            let v = iz as f32 / nz as f32;
            let x = (u - 0.5) * 14.0;
            let z = 3.0 - v * 46.0;
            let ridge = 0.22 * (x * 0.55).cos() * (z * 0.28).sin()
                + 0.14 * ((x * 1.15 + z * 0.72).sin())
                + 0.045 * x * x;
            positions.push([x, ridge, z]);
            uvs.push([u * 6.0, v * 16.0]);
            let t = ((ridge + 0.4) / 2.2).clamp(0.0, 1.0);
            colors.push([0.36 + 0.34 * t, 0.42 + 0.20 * t, 0.28 + 0.14 * t, 1.0]);
        }
    }
    let mut tris = Vec::with_capacity(nx * nz * 2);
    let stride = (nx + 1) as u32;
    for iz in 0..nz as u32 {
        for ix in 0..nx as u32 {
            let a = iz * stride + ix;
            let b = a + 1;
            let c = (iz + 1) * stride + ix;
            let d = c + 1;
            tris.push([a, b, c]);
            tris.push([b, d, c]);
        }
    }
    (positions, uvs, colors, tris)
}

fn count_lod_heatmap_bands(rgba: &[u8]) -> (usize, usize, usize, usize) {
    let (mut emerald, mut gold, mut orange, mut cobalt) = (0, 0, 0, 0);
    for px in rgba.chunks_exact(4) {
        let (r, g, b) = (px[0], px[1], px[2]);
        if g > 140 && r < 95 && b < 120 {
            emerald += 1;
        } else if r > 150 && g > 135 && b < 90 {
            gold += 1;
        } else if r > 165 && g > 60 && g <= 135 && b < 80 {
            orange += 1;
        } else if b > 140 && r < 95 {
            cobalt += 1;
        }
    }
    (emerald, gold, orange, cobalt)
}

/// Runs `meshlet_watertight_probe` + `master_lod0_integrity` on headless Vulkan (`llvmpipe`).
pub fn run_meshlet_watertight_and_lod0_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace) {
    let (positions, uvs, colors, tris) = build_canyon_terrain(32, 48);
    let normals = compute_smooth_normals(&positions, &tris);
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in &positions {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    let mesh_3d = Mesh {
        positions: positions.clone(),
        triangles: tris.clone(),
        min,
        max,
    };
    let master_10d = compile_mesh_to_10d(&mesh_3d).expect("compile master 10d");
    let master_sha_before: [u8; 32] = Sha256::digest(&master_10d).into();

    let cohorts = vec![0u32; tris.len()];
    let dag = build_watertight_mshl_v2_dag(&positions, &tris, &cohorts, 1)
        .expect("build watertight MSHL v2 DAG");
    let sealed_10d =
        attach_meshlet_dag_v2_section(&master_10d, &dag).expect("attach MSHL v2 to .10d");
    let decoded_dag = read_meshlet_dag_v2_section(&sealed_10d).expect("read MSHL v2 from .10d");
    assert_eq!(decoded_dag, dag);

    let master_sha_after: [u8; 32] = Sha256::digest(&master_10d).into();
    assert_eq!(master_sha_before, master_sha_after);
    let decoded_master = decode_10d_mesh(&sealed_10d).expect("decode master mesh");
    assert_eq!(decoded_master.triangles.len(), tris.len());
    let mut expected_sorted = tris.clone();
    let mut lod0_sorted = decoded_dag.reconstruct_lod0_triangles();
    expected_sorted.sort_unstable();
    lod0_sorted.sort_unstable();
    assert_eq!(
        lod0_sorted, expected_sorted,
        "LOD0 lossless integrity failed"
    );

    let mut gpu = PortalGpu::new_offscreen(width, height, 0).expect("offscreen PortalGpu");
    gpu.set_sky_preset(0);
    gpu.set_lighting(0.45, 0.80, 0.38, 2.5, 0.30);
    gpu.set_shadows_enabled(true);
    gpu.set_screen_space_ao_enabled(true);
    gpu.set_camera_target(0.0, 0.28, 19.5, 0.0, 0.4, -14.0);

    let mut mat = MaterialRecord::legacy_default();
    mat.id = 1;
    mat.base_color = [0.76, 0.72, 0.64, 1.0];
    mat.roughness = 0.78;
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
    .expect("upload canyon mesh");
    gpu.configure_meshlet_dag(&decoded_dag, 3)
        .expect("configure MSHL v2 DAG on GPU");

    let telemetry = SystemTelemetry::default();
    let mut tier_rows = Vec::new();
    let mut h3_trace = RenderPassTrace::default();
    let mut h3_heatmap_bands = (0usize, 0usize, 0usize, 0usize);

    for tier in [0u32, 3u32, 5u32] {
        gpu.set_meshlet_error_tier(tier);
        let beauty = gpu
            .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &telemetry)
            .expect("render meshlet beauty");
        assert!(
            gpu.fallback_counters().is_clean(),
            "ETALON_STRICT_NO_FALLBACK violation in meshlet probe"
        );
        let (counters, selected) = gpu
            .readback_meshlet_cut_results()
            .expect("readback GPU meshlet cut");
        let threshold = meshlet_error_threshold_px_for_tier(tier);
        let max_err_px = counters.max_error_px_milli as f32 / 1000.0;
        assert!(
            counters.selected_clusters > 0 && selected.len() == counters.selected_clusters as usize,
            "GPU cut must select active clusters on tier H{tier}"
        );
        assert!(
            max_err_px <= threshold + 0.02,
            "GPU projected error {max_err_px} exceeded H{tier} threshold {threshold}"
        );
        let watertight = verify_cut_watertightness(&decoded_dag, &tris, &selected);
        assert_eq!(
            watertight.unmatched_seam_cracks, 0,
            "tier H{tier} cut had seam cracks: {watertight:?}"
        );

        if tier == 3 {
            h3_trace = gpu.last_pass_trace().clone();
            assert!(
                h3_trace
                    .passes
                    .iter()
                    .any(|p| p.pass_name == "meshlet_dag_cut" && p.dispatches > 0),
                "meshlet_dag_cut GPU dispatch missing from pass trace"
            );
            write_rgba8_png(
                &out_dir.join("meshlet_lod_beauty.png"),
                width,
                height,
                &beauty,
            );
            let heatmap = gpu
                .render_aov_rgba8(AovOutputMode::LodHeatmap, 0.0, &telemetry)
                .expect("render meshlet LodHeatmap");
            h3_heatmap_bands = count_lod_heatmap_bands(&heatmap);
            write_rgba8_png(
                &out_dir.join("meshlet_lod_heatmap.png"),
                width,
                height,
                &heatmap,
            );
            write_rgba8_png(&out_dir.join("lod_heatmap.png"), width, height, &heatmap);
        }
        tier_rows.push((tier, threshold, counters, watertight));
    }

    assert!(
        tier_rows[0].2.selected_clusters <= tier_rows[1].2.selected_clusters
            && tier_rows[1].2.selected_clusters <= tier_rows[2].2.selected_clusters,
        "expected monotonic GPU cluster counts H0 <= H3 <= H5"
    );
    assert!(
        tier_rows[0].2.selected_triangles < tier_rows[2].2.selected_triangles,
        "expected H0 coarse cut to reduce triangles strictly vs H5"
    );
    let active_bands = [
        h3_heatmap_bands.0 > 40,
        h3_heatmap_bands.1 > 40,
        h3_heatmap_bands.2 > 40,
        h3_heatmap_bands.3 > 40,
    ]
    .into_iter()
    .filter(|&b| b)
    .count();
    assert!(
        active_bands >= 2,
        "meshlet_lod_heatmap.png must exhibit >= 2 distinct LOD bands, got {h3_heatmap_bands:?}"
    );

    let metrics = json!({
        "master_triangles": tris.len(),
        "master_lod0_exact_match": true,
        "master_sha256_preserved": true,
        "dag_total_clusters": decoded_dag.clusters.len(),
        "dag_total_groups": decoded_dag.groups.len(),
        "dag_max_lod": decoded_dag.max_lod_level,
        "h3_heatmap_pixel_bands": {
            "lod0_emerald": h3_heatmap_bands.0,
            "lod1_gold": h3_heatmap_bands.1,
            "lod2_orange": h3_heatmap_bands.2,
            "lod3_cobalt": h3_heatmap_bands.3,
        },
        "tiers": tier_rows.iter().map(|(tier, thr, c, w)| json!({
            "tier": format!("H{tier}"),
            "threshold_px": thr,
            "selected_clusters": c.selected_clusters,
            "selected_triangles": c.selected_triangles,
            "max_error_px": c.max_error_px_milli as f32 / 1000.0,
            "lod_counts": c.lod_counts,
            "shared_inter_cluster_edges": w.shared_inter_cluster_edges,
            "unmatched_seam_cracks": w.unmatched_seam_cracks,
        })).collect::<Vec<_>>(),
    });
    (metrics, h3_trace)
}
