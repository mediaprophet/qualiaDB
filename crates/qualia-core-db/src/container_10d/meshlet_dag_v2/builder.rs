//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Multi-level hierarchical DAG builder for `MSHL` v2 (`WP-SOTA-14`).

use std::collections::HashMap;

use super::simplify::{
    compute_tris_sphere, enclosing_sphere, group_outer_boundary_vertices, partition_into_meshlets,
    simplify_group_seam_locked,
};
use super::{
    MshlV2Cluster, MshlV2Dag, MshlV2Error, MshlV2Group, FLAG_MSHL_HAS_COHORTS,
    FLAG_MSHL_LOSSLESS_LOD0, FLAG_MSHL_SEAM_LOCKED, MSHL_NO_PARENT_GROUP, MSHL_ROOT_ERROR_SENTINEL,
    MSHL_VERSION_V2,
};

const CHILDREN_PER_GROUP: usize = 4;
const MAX_DAG_LEVELS: u32 = 4;

#[derive(Clone)]
struct PendingCluster {
    cluster_id: u32,
    group_id: u32,
    lod_level: u32,
    cohort_id: u32,
    tris: Vec<[u32; 3]>,
    bounding_sphere: [f32; 4],
}

#[derive(Clone)]
struct PendingGroup {
    group_id: u32,
    cohort_id: u32,
    cluster_ids: Vec<u32>,
    error_sphere: [f32; 4],
    error_m: f32,
}

fn pack_cluster_streams(
    tris: &[[u32; 3]],
    vertex_indices: &mut Vec<u32>,
    triangle_micro_indices: &mut Vec<u8>,
) -> (u32, u16, u32, u16) {
    let v_offset = vertex_indices.len() as u32;
    let t_offset = triangle_micro_indices.len() as u32;
    let mut local_map: HashMap<u32, u8> = HashMap::new();
    let mut local_verts: Vec<u32> = Vec::new();
    for &tri in tris {
        for vi in tri {
            let local = *local_map.entry(vi).or_insert_with(|| {
                let idx = local_verts.len() as u8;
                local_verts.push(vi);
                idx
            });
            triangle_micro_indices.push(local);
        }
    }
    vertex_indices.extend_from_slice(&local_verts);
    (
        v_offset,
        local_verts.len() as u16,
        t_offset,
        tris.len() as u16,
    )
}

/// Builds a watertight 64–128 tri `MSHL` v2 Meshlet Cluster DAG with lossless `LOD0` and
/// seam-locked multi-level parent groups per `cohort_id`.
pub fn build_watertight_mshl_v2_dag(
    positions: &[[f32; 3]],
    triangles: &[[u32; 3]],
    triangle_cohorts: &[u32],
    cohort_count: u32,
) -> Result<MshlV2Dag, MshlV2Error> {
    if positions.is_empty() || triangles.is_empty() {
        return Err(MshlV2Error::EmptyMesh);
    }
    if positions.iter().any(|p| !p.iter().all(|v| v.is_finite())) {
        return Err(MshlV2Error::InvalidSphere);
    }
    let v_max = positions.len() as u32;
    for &t in triangles {
        if t[0] >= v_max || t[1] >= v_max || t[2] >= v_max {
            return Err(MshlV2Error::VertexIndexOutOfRange {
                cluster_id: 0,
                index: t[0].max(t[1]).max(t[2]),
            });
        }
    }
    let eff_cohorts = cohort_count.max(1);
    let mut by_cohort: HashMap<u32, Vec<[u32; 3]>> = HashMap::new();
    for (ti, &tri) in triangles.iter().enumerate() {
        let cid = triangle_cohorts.get(ti).copied().unwrap_or(0);
        if cid >= eff_cohorts {
            return Err(MshlV2Error::CohortOutOfRange {
                id: cid,
                cohort_count: eff_cohorts,
            });
        }
        by_cohort.entry(cid).or_default().push(tri);
    }
    let mut cohort_keys: Vec<u32> = by_cohort.keys().copied().collect();
    cohort_keys.sort_unstable();

    let mut groups: Vec<MshlV2Group> = Vec::new();
    let mut pending_clusters: Vec<PendingCluster> = Vec::new();
    let mut levels: Vec<Vec<PendingGroup>> = Vec::new();
    let mut lod0_groups: Vec<PendingGroup> = Vec::new();

    for cid in cohort_keys {
        let tris = by_cohort.remove(&cid).unwrap_or_default();
        let meshlets = partition_into_meshlets(positions, tris);
        for chunk in meshlets.chunks(CHILDREN_PER_GROUP) {
            let gid = groups.len() as u32;
            let first_c = pending_clusters.len() as u32;
            let mut cids = Vec::with_capacity(chunk.len());
            let mut spheres = Vec::with_capacity(chunk.len());
            for m_tris in chunk {
                let sphere = compute_tris_sphere(positions, m_tris);
                let cl_id = pending_clusters.len() as u32;
                pending_clusters.push(PendingCluster {
                    cluster_id: cl_id,
                    group_id: gid,
                    lod_level: 0,
                    cohort_id: cid,
                    tris: m_tris.clone(),
                    bounding_sphere: sphere,
                });
                cids.push(cl_id);
                spheres.push(sphere);
            }
            let g_sphere = enclosing_sphere(&spheres);
            groups.push(MshlV2Group {
                group_id: gid,
                parent_group_id: MSHL_NO_PARENT_GROUP,
                lod_level: 0,
                first_cluster: first_c,
                cluster_count: cids.len() as u32,
                cohort_id: cid,
                error_sphere: g_sphere,
                error_m: 0.0,
                flags: FLAG_MSHL_SEAM_LOCKED | FLAG_MSHL_LOSSLESS_LOD0,
            });
            lod0_groups.push(PendingGroup {
                group_id: gid,
                cohort_id: cid,
                cluster_ids: cids,
                error_sphere: g_sphere,
                error_m: 0.0,
            });
        }
    }
    levels.push(lod0_groups);

    let mut max_lod = 0u32;
    for level in 1..MAX_DAG_LEVELS {
        let prev = levels.last().unwrap().clone();
        let mut by_coh: HashMap<u32, Vec<PendingGroup>> = HashMap::new();
        for pg in prev {
            by_coh.entry(pg.cohort_id).or_default().push(pg);
        }
        let mut coh_ids: Vec<u32> = by_coh.keys().copied().collect();
        coh_ids.sort_unstable();

        let mut next_level: Vec<PendingGroup> = Vec::new();
        for cid in coh_ids {
            let mut cohort_groups = by_coh.remove(&cid).unwrap_or_default();
            cohort_groups.sort_by(|a, b| {
                a.error_sphere[2]
                    .total_cmp(&b.error_sphere[2])
                    .then_with(|| a.error_sphere[0].total_cmp(&b.error_sphere[0]))
                    .then_with(|| a.error_sphere[1].total_cmp(&b.error_sphere[1]))
            });
            let pair_stride = if level == 1 { 1 } else { 2 };
            for slice in cohort_groups.chunks(pair_stride) {
                let mut combined_tris: Vec<[u32; 3]> = Vec::new();
                let mut child_spheres = Vec::new();
                let mut child_max_err = 0.0_f32;
                for cg in slice {
                    child_spheres.push(cg.error_sphere);
                    child_max_err = child_max_err.max(cg.error_m);
                    for &cl_id in &cg.cluster_ids {
                        combined_tris.extend_from_slice(&pending_clusters[cl_id as usize].tris);
                    }
                }
                if combined_tris.len() <= 8 {
                    continue;
                }
                let locked = group_outer_boundary_vertices(&combined_tris);
                let target = (combined_tris.len() / 2).max(4);
                let (simplified, collapse_err) =
                    simplify_group_seam_locked(positions, &combined_tris, &locked, target);
                if simplified.len() >= combined_tris.len() {
                    continue;
                }
                let parent_sphere = enclosing_sphere(&child_spheres);
                let delta_err = collapse_err.max(0.002 * parent_sphere[3]).max(1.0e-5);
                let parent_err = (child_max_err + delta_err).max(child_max_err.next_up());
                let parent_meshlets = partition_into_meshlets(positions, simplified);
                let p_gid = groups.len() as u32;
                let first_c = pending_clusters.len() as u32;
                let mut p_cids = Vec::with_capacity(parent_meshlets.len());
                for m_tris in parent_meshlets {
                    let sphere = compute_tris_sphere(positions, &m_tris);
                    let cl_id = pending_clusters.len() as u32;
                    pending_clusters.push(PendingCluster {
                        cluster_id: cl_id,
                        group_id: p_gid,
                        lod_level: level,
                        cohort_id: cid,
                        tris: m_tris,
                        bounding_sphere: sphere,
                    });
                    p_cids.push(cl_id);
                }
                groups.push(MshlV2Group {
                    group_id: p_gid,
                    parent_group_id: MSHL_NO_PARENT_GROUP,
                    lod_level: level,
                    first_cluster: first_c,
                    cluster_count: p_cids.len() as u32,
                    cohort_id: cid,
                    error_sphere: parent_sphere,
                    error_m: parent_err,
                    flags: FLAG_MSHL_SEAM_LOCKED,
                });
                for cg in slice {
                    groups[cg.group_id as usize].parent_group_id = p_gid;
                }
                next_level.push(PendingGroup {
                    group_id: p_gid,
                    cohort_id: cid,
                    cluster_ids: p_cids,
                    error_sphere: parent_sphere,
                    error_m: parent_err,
                });
                max_lod = max_lod.max(level);
            }
        }
        if next_level.is_empty() {
            break;
        }
        levels.push(next_level);
    }

    let mut vertex_indices = Vec::new();
    let mut triangle_micro_indices = Vec::new();
    let mut clusters = Vec::with_capacity(pending_clusters.len());
    for pc in &pending_clusters {
        let g = groups[pc.group_id as usize];
        let (p_sphere, p_err) = if g.parent_group_id != MSHL_NO_PARENT_GROUP {
            let pg = groups[g.parent_group_id as usize];
            (pg.error_sphere, pg.error_m)
        } else {
            (g.error_sphere, MSHL_ROOT_ERROR_SENTINEL)
        };
        let (v_off, v_cnt, t_off, t_cnt) =
            pack_cluster_streams(&pc.tris, &mut vertex_indices, &mut triangle_micro_indices);
        clusters.push(MshlV2Cluster {
            cluster_id: pc.cluster_id,
            group_id: pc.group_id,
            parent_group_id: g.parent_group_id,
            lod_level: pc.lod_level,
            cohort_id: pc.cohort_id,
            material_slot: 0,
            bounding_sphere: pc.bounding_sphere,
            parent_error_sphere: p_sphere,
            lod_error_self_m: g.error_m,
            lod_error_parent_m: p_err,
            vertex_offset: v_off,
            triangle_offset: t_off,
            vertex_count: v_cnt,
            triangle_count: t_cnt,
            flags: g.flags,
        });
    }

    let dag = MshlV2Dag {
        version: MSHL_VERSION_V2,
        flags: FLAG_MSHL_SEAM_LOCKED | FLAG_MSHL_LOSSLESS_LOD0 | FLAG_MSHL_HAS_COHORTS,
        master_vertex_count: positions.len() as u32,
        master_triangle_count: triangles.len() as u32,
        cohort_count: eff_cohorts,
        max_lod_level: max_lod,
        groups,
        clusters,
        vertex_indices,
        triangle_micro_indices,
    };
    dag.validate()?;
    Ok(dag)
}
