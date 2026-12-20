//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Unit tests for `MSHL` v2 watertight Meshlet Cluster DAG codec, lossless `LOD0` integrity,
//! backward-compatible `MSHL` v1 / `CDAG` v1 reading, and fail-closed validation (`WP-SOTA-14`).

use sha2::{Digest, Sha256};

use super::{
    attach_meshlet_dag_v2_section, build_watertight_mshl_v2_dag, decode_meshlet_dag_any,
    encode_mshl_v2_section, read_meshlet_dag_v2_section, verify_cut_watertightness, MshlV2Error,
    MAGIC_MSHL, MSHL_V2_MAX_MESHLET_TRIS, MSHL_V2_MAX_MESHLET_VERTS, MSHL_VERSION_V1,
    MSHL_VERSION_V2,
};
use crate::container_10d::cluster_dag_section::{
    encode_cluster_dag_section, ClusterDagMiniHeader, MeshletClusterNode,
};
use crate::render::assets::Mesh;
use crate::render::compile_10d::{compile_mesh_to_10d, decode_10d_mesh};

fn make_terrain_grid(
    nx: usize,
    nz: usize,
    span_x: f32,
    span_z: f32,
) -> (Vec<[f32; 3]>, Vec<[u32; 3]>) {
    let mut positions = Vec::with_capacity((nx + 1) * (nz + 1));
    for iz in 0..=nz {
        for ix in 0..=nx {
            let u = ix as f32 / nx as f32;
            let v = iz as f32 / nz as f32;
            let x = (u - 0.5) * span_x;
            let z = -v * span_z;
            let y = 0.28 * (x * 0.45).sin() * (z * 0.16).cos() + 0.06 * ((x + z) * 0.5).sin();
            positions.push([x, y, z]);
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
            tris.push([a, c, b]);
            tris.push([b, c, d]);
        }
    }
    (positions, tris)
}

#[test]
fn master_lod0_integrity_preserves_exact_topology_and_master_sha256() {
    let (positions, triangles) = make_terrain_grid(24, 32, 8.0, 28.0);
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in &positions {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    let mesh = Mesh {
        positions: positions.clone(),
        triangles: triangles.clone(),
        min,
        max,
    };
    let master_10d = compile_mesh_to_10d(&mesh).expect("compile master 10d");
    let master_sha_before: [u8; 32] = Sha256::digest(&master_10d).into();

    let cohorts = vec![0u32; triangles.len()];
    let dag = build_watertight_mshl_v2_dag(&positions, &triangles, &cohorts, 1)
        .expect("build watertight MSHL v2 DAG");
    assert!(dag.max_lod_level >= 1, "expected multi-level DAG hierarchy");

    for c in &dag.clusters {
        assert!(usize::from(c.triangle_count) <= MSHL_V2_MAX_MESHLET_TRIS);
        assert!(usize::from(c.vertex_count) <= MSHL_V2_MAX_MESHLET_VERTS);
    }

    let with_dag =
        attach_meshlet_dag_v2_section(&master_10d, &dag).expect("attach MSHL v2 to .10d container");
    let decoded_dag =
        read_meshlet_dag_v2_section(&with_dag).expect("decode MSHL v2 from .10d container");
    assert_eq!(decoded_dag, dag);

    let master_sha_after: [u8; 32] = Sha256::digest(&master_10d).into();
    assert_eq!(master_sha_before, master_sha_after);

    let decoded_master = decode_10d_mesh(&with_dag).expect("decode master mesh from sealed 10d");
    assert_eq!(decoded_master.triangles.len(), triangles.len());

    let mut expected_tris = triangles.clone();
    let mut lod0_tris = decoded_dag.reconstruct_lod0_triangles();
    expected_tris.sort_unstable();
    lod0_tris.sort_unstable();
    assert_eq!(
        lod0_tris, expected_tris,
        "LOD0 must reconstruct Master triangles losslessly"
    );
}

#[test]
fn watertight_mixed_lod_cuts_have_zero_cracks_and_monotonic_tier_progression() {
    let (positions, triangles) = make_terrain_grid(24, 36, 10.0, 40.0);
    let cohorts = vec![0u32; triangles.len()];
    let dag = build_watertight_mshl_v2_dag(&positions, &triangles, &cohorts, 1)
        .expect("build MSHL v2 DAG");
    let (_indices, gpu_clusters) = dag.build_gpu_cluster_buffers();

    let proj_scale = etalon_render::meshlet_projection_scale(720.0, 50.0_f32.to_radians());
    let camera_pos = [0.0, 4.0, 3.0];

    let mut counts_by_tier = Vec::new();
    for tier in [0u32, 3u32, 5u32] {
        let threshold = etalon_render::meshlet_error_threshold_px_for_tier(tier);
        let uniform = etalon_render::MeshletCutUniform {
            camera_pos_and_proj_scale: [camera_pos[0], camera_pos[1], camera_pos[2], proj_scale],
            error_params: [threshold, 0.0, 0.0, 0.0],
            counts: [gpu_clusters.len() as u32, 1, 0, 0],
            reserved: [0; 4],
        };
        let (cmds, counters) = etalon_render::cpu_select_meshlet_cut(&gpu_clusters, &uniform);
        let selected: Vec<usize> = cmds
            .iter()
            .enumerate()
            .filter_map(|(i, cmd)| (cmd[1] > 0).then_some(i))
            .collect();
        assert!(
            !selected.is_empty(),
            "tier H{tier} must select active clusters"
        );
        assert!(
            counters.max_error_px_milli as f32 / 1000.0 <= threshold + 0.01,
            "projected error exceeded tier H{tier} threshold {threshold}"
        );
        let report = verify_cut_watertightness(&dag, &triangles, &selected);
        assert_eq!(
            report.unmatched_seam_cracks, 0,
            "tier H{tier} mixed-LOD cut must have 0 seam cracks (report={report:?})"
        );
        assert!(report.shared_inter_cluster_edges > 0);
        counts_by_tier.push((
            tier,
            counters.selected_clusters,
            counters.selected_triangles,
        ));
    }

    assert!(
        counts_by_tier[0].1 <= counts_by_tier[1].1 && counts_by_tier[1].1 <= counts_by_tier[2].1,
        "expected monotonic cluster progression H0 <= H3 <= H5, got {counts_by_tier:?}"
    );
    assert!(
        counts_by_tier[0].2 < counts_by_tier[2].2,
        "expected coarse H0 cut to reduce triangles strictly vs H5, got {counts_by_tier:?}"
    );
}

#[test]
fn backward_compat_reads_cdag_v1_and_mshl_v1() {
    let nodes = [MeshletClusterNode {
        bounding_sphere: [0.0, 1.0, 0.0, 0.5],
        parent_error_sphere: [0.0, 1.0, 0.0, 0.8],
        lod_error_self: 0.0,
        lod_error_parent: 0.02,
        cone_axis_oct16: [0, 0],
        cone_cutoff_snorm16: 0,
        lod_level: 0,
        vertex_count: 32,
        triangle_count: 64,
        material_slot: 0,
        child_group_first: 0,
        vertex_data_offset: 0,
        triangle_data_offset: 0,
        semantic_subpart_id: 0,
    }];
    let hdr = ClusterDagMiniHeader {
        cluster_count: 1,
        group_count: 1,
        total_meshlet_vertices: 32,
        total_meshlet_triangles: 64,
        ..Default::default()
    };
    let mut cdag_bytes = vec![0u8; 32 + 64];
    let n = encode_cluster_dag_section(&hdr, &nodes, &mut cdag_bytes).expect("encode CDAG v1");
    cdag_bytes.truncate(n);

    let from_cdag = decode_meshlet_dag_any(&cdag_bytes).expect("read legacy CDAG v1");
    assert_eq!(from_cdag.version, MSHL_VERSION_V1);
    assert_eq!(from_cdag.clusters.len(), 1);

    let mut mshl_v1 = cdag_bytes.clone();
    mshl_v1[0..4].copy_from_slice(&MAGIC_MSHL);
    let from_mshl_v1 = decode_meshlet_dag_any(&mshl_v1).expect("read legacy MSHL v1");
    assert_eq!(from_mshl_v1.version, MSHL_VERSION_V1);
    assert_eq!(from_mshl_v1.clusters.len(), 1);
}

#[test]
fn fail_closed_rejects_cycles_oob_non_monotonic_and_corrupt_dags() {
    let (positions, triangles) = make_terrain_grid(12, 12, 4.0, 4.0);
    let cohorts = vec![0u32; triangles.len()];
    let base = build_watertight_mshl_v2_dag(&positions, &triangles, &cohorts, 1).expect("base DAG");
    assert_eq!(base.version, MSHL_VERSION_V2);

    let mut cyclic = base.clone();
    assert!(cyclic.groups.len() >= 2);
    let g0 = cyclic.groups[0].group_id;
    let g1 = cyclic.groups[1].group_id;
    cyclic.groups[0].parent_group_id = g1;
    cyclic.groups[1].parent_group_id = g0;
    cyclic.groups[1].lod_level = cyclic.groups[0].lod_level + 1;
    cyclic.groups[0].lod_level = cyclic.groups[1].lod_level + 1;
    assert!(matches!(
        cyclic.validate(),
        Err(MshlV2Error::CycleDetected { .. } | MshlV2Error::NonMonotonicError)
    ));

    let mut self_cycle = base.clone();
    self_cycle.groups[0].parent_group_id = 0;
    assert!(self_cycle.validate().is_err());

    let mut bad_vert = base.clone();
    bad_vert.vertex_indices[0] = bad_vert.master_vertex_count + 5;
    assert!(matches!(
        bad_vert.validate(),
        Err(MshlV2Error::VertexIndexOutOfRange { .. })
    ));

    let mut bad_cohort = base.clone();
    bad_cohort.clusters[0].cohort_id = bad_cohort.cohort_count + 1;
    assert!(matches!(
        bad_cohort.validate(),
        Err(MshlV2Error::CohortOutOfRange { .. })
    ));

    let mut bad_sphere = base.clone();
    bad_sphere.clusters[0].bounding_sphere[3] = f32::NAN;
    assert_eq!(bad_sphere.validate(), Err(MshlV2Error::InvalidSphere));

    let mut encoded = encode_mshl_v2_section(&base).expect("encode MSHL v2");
    encoded.push(0xAA);
    assert!(matches!(
        decode_meshlet_dag_any(&encoded),
        Err(MshlV2Error::TrailingBytes { .. })
    ));
    encoded.pop();
    encoded[0..4].copy_from_slice(b"NOPE");
    assert_eq!(
        decode_meshlet_dag_any(&encoded),
        Err(MshlV2Error::BadMagic(*b"NOPE"))
    );

    // Strict monotonicity: equal parent/child error must fail closed (no epsilon slack).
    let non_root_g = base
        .groups
        .iter()
        .find(|g| g.parent_group_id != super::MSHL_NO_PARENT_GROUP)
        .expect("expected non-root group");
    let mut eq_group_err = base.clone();
    eq_group_err.groups[non_root_g.parent_group_id as usize].error_m = non_root_g.error_m;
    assert_eq!(eq_group_err.validate(), Err(MshlV2Error::NonMonotonicError));

    let non_root_c_idx = base
        .clusters
        .iter()
        .position(|c| c.parent_group_id != super::MSHL_NO_PARENT_GROUP)
        .expect("expected non-root cluster");
    let mut eq_cluster_err = base.clone();
    eq_cluster_err.clusters[non_root_c_idx].lod_error_parent_m =
        eq_cluster_err.clusters[non_root_c_idx].lod_error_self_m;
    assert_eq!(
        eq_cluster_err.validate(),
        Err(MshlV2Error::NonMonotonicError)
    );

    // Sibling / group self-error mismatch must fail closed.
    let mut bad_self_err = base.clone();
    bad_self_err.clusters[non_root_c_idx].lod_error_self_m += 1.0e-4;
    assert!(matches!(
        bad_self_err.validate(),
        Err(MshlV2Error::SiblingCutMismatch { .. })
    ));

    // Parent-link sphere mismatch against parent group must fail closed.
    let mut bad_parent_sphere = base.clone();
    bad_parent_sphere.clusters[non_root_c_idx].parent_error_sphere[3] += 0.25;
    assert!(matches!(
        bad_parent_sphere.validate(),
        Err(MshlV2Error::SiblingCutMismatch { .. })
    ));

    // Legacy v1 DAG has empty geometry streams; cluster_triangles() must return empty without panic.
    let v1_nodes = [MeshletClusterNode {
        bounding_sphere: [0.0, 0.0, 0.0, 1.0],
        parent_error_sphere: [0.0, 0.0, 0.0, 1.5],
        lod_error_self: 0.0,
        lod_error_parent: 0.05,
        cone_axis_oct16: [0, 0],
        cone_cutoff_snorm16: 0,
        lod_level: 0,
        vertex_count: 16,
        triangle_count: 8,
        material_slot: 0,
        child_group_first: 0,
        vertex_data_offset: 0,
        triangle_data_offset: 0,
        semantic_subpart_id: 0,
    }];
    let v1_hdr = ClusterDagMiniHeader {
        cluster_count: 1,
        group_count: 1,
        total_meshlet_vertices: 16,
        total_meshlet_triangles: 8,
        ..Default::default()
    };
    let mut v1_bytes = vec![0u8; 32 + 64];
    let v1_len = encode_cluster_dag_section(&v1_hdr, &v1_nodes, &mut v1_bytes).expect("v1 encode");
    v1_bytes.truncate(v1_len);
    let legacy_v1 = decode_meshlet_dag_any(&v1_bytes).expect("decode legacy v1");
    assert!(legacy_v1.cluster_triangles(0).is_empty());
    assert!(legacy_v1.reconstruct_lod0_triangles().is_empty());
}
