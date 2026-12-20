//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Spatial meshlet partitioning, seam-locked interior edge-collapse coarsening, and
//! mixed-LOD watertightness verification for `MSHL` v2 (`WP-SOTA-14`).

use std::collections::{HashMap, HashSet};

use super::{
    MshlV2Dag, MSHL_V2_MAX_MESHLET_TRIS, MSHL_V2_MAX_MESHLET_VERTS, MSHL_V2_TARGET_MIN_TRIS,
};

const TARGET_MESHLET_TRIS: usize = 96;

/// Diagnostics produced by [`verify_cut_watertightness`] on any active GPU/CPU meshlet cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CutWatertightReport {
    pub selected_clusters: usize,
    pub total_triangles: usize,
    pub shared_inter_cluster_edges: usize,
    pub unmatched_seam_cracks: usize,
    pub open_mesh_border_edges: usize,
}

#[inline]
pub(super) fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
pub(super) fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = sub3(a, b);
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
pub(super) fn undirected_edge(a: u32, b: u32) -> (u32, u32) {
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

fn tri_normal(positions: &[[f32; 3]], tri: [u32; 3]) -> [f32; 3] {
    let p0 = positions[tri[0] as usize];
    let p1 = positions[tri[1] as usize];
    let p2 = positions[tri[2] as usize];
    cross3(sub3(p1, p0), sub3(p2, p0))
}

fn tri_centroid(positions: &[[f32; 3]], tri: [u32; 3]) -> [f32; 3] {
    let p0 = positions[tri[0] as usize];
    let p1 = positions[tri[1] as usize];
    let p2 = positions[tri[2] as usize];
    [
        (p0[0] + p1[0] + p2[0]) / 3.0,
        (p0[1] + p1[1] + p2[1]) / 3.0,
        (p0[2] + p1[2] + p2[2]) / 3.0,
    ]
}

pub(super) fn compute_tris_sphere(positions: &[[f32; 3]], tris: &[[u32; 3]]) -> [f32; 4] {
    if tris.is_empty() {
        return [0.0; 4];
    }
    let mut min_p = [f32::INFINITY; 3];
    let mut max_p = [f32::NEG_INFINITY; 3];
    for tri in tris {
        for &vi in tri {
            let p = positions[vi as usize];
            for k in 0..3 {
                min_p[k] = min_p[k].min(p[k]);
                max_p[k] = max_p[k].max(p[k]);
            }
        }
    }
    let c = [
        0.5 * (min_p[0] + max_p[0]),
        0.5 * (min_p[1] + max_p[1]),
        0.5 * (min_p[2] + max_p[2]),
    ];
    let mut r = 0.0_f32;
    for tri in tris {
        for &vi in tri {
            r = r.max(dist3(c, positions[vi as usize]));
        }
    }
    [c[0], c[1], c[2], r.max(1.0e-5)]
}

pub(super) fn enclosing_sphere(spheres: &[[f32; 4]]) -> [f32; 4] {
    if spheres.is_empty() {
        return [0.0; 4];
    }
    let mut c = [0.0_f64; 3];
    for s in spheres {
        c[0] += f64::from(s[0]);
        c[1] += f64::from(s[1]);
        c[2] += f64::from(s[2]);
    }
    let inv = 1.0 / (spheres.len() as f64);
    let center = [
        (c[0] * inv) as f32,
        (c[1] * inv) as f32,
        (c[2] * inv) as f32,
    ];
    let mut radius = 0.0_f32;
    for s in spheres {
        radius = radius.max(dist3(center, [s[0], s[1], s[2]]) + s[3].max(0.0));
    }
    [
        center[0],
        center[1],
        center[2],
        (radius + 1.0e-4).max(1.0e-5),
    ]
}

fn sort_triangles_spatially(positions: &[[f32; 3]], tris: &mut [[u32; 3]]) {
    if tris.len() <= 1 {
        return;
    }
    let mut min_p = [f32::INFINITY; 3];
    let mut max_p = [f32::NEG_INFINITY; 3];
    for &t in tris.iter() {
        let c = tri_centroid(positions, t);
        for k in 0..3 {
            min_p[k] = min_p[k].min(c[k]);
            max_p[k] = max_p[k].max(c[k]);
        }
    }
    let ext = [
        (max_p[0] - min_p[0]).max(1.0e-5),
        (max_p[1] - min_p[1]).max(1.0e-5),
        (max_p[2] - min_p[2]).max(1.0e-5),
    ];
    let part1by2 = |mut x: u32| -> u32 {
        x &= 0x3FF;
        x = (x | (x << 16)) & 0x0300_00FF;
        x = (x | (x << 8)) & 0x0300_F00F;
        x = (x | (x << 4)) & 0x030C_30C3;
        x = (x | (x << 2)) & 0x0924_9249;
        x
    };
    tris.sort_by_key(|&t| {
        let c = tri_centroid(positions, t);
        let qx = (((c[0] - min_p[0]) / ext[0]).clamp(0.0, 1.0) * 1023.0) as u32;
        let qy = (((c[1] - min_p[1]) / ext[1]).clamp(0.0, 1.0) * 1023.0) as u32;
        let qz = (((c[2] - min_p[2]) / ext[2]).clamp(0.0, 1.0) * 1023.0) as u32;
        part1by2(qx) | (part1by2(qy) << 1) | (part1by2(qz) << 2)
    });
}

pub(super) fn partition_into_meshlets(
    positions: &[[f32; 3]],
    mut tris: Vec<[u32; 3]>,
) -> Vec<Vec<[u32; 3]>> {
    if tris.is_empty() {
        return Vec::new();
    }
    sort_triangles_spatially(positions, &mut tris);
    let mut meshlets: Vec<Vec<[u32; 3]>> = Vec::new();
    let mut cur_tris: Vec<[u32; 3]> = Vec::new();
    let mut cur_verts: HashSet<u32> = HashSet::new();

    for tri in tris {
        let new_verts = tri.iter().filter(|v| !cur_verts.contains(v)).count();
        if !cur_tris.is_empty()
            && (cur_verts.len() + new_verts > MSHL_V2_MAX_MESHLET_VERTS
                || cur_tris.len() >= TARGET_MESHLET_TRIS)
        {
            meshlets.push(std::mem::take(&mut cur_tris));
            cur_verts.clear();
        }
        cur_tris.push(tri);
        cur_verts.extend(tri);
    }
    if !cur_tris.is_empty() {
        if !meshlets.is_empty() && cur_tris.len() < MSHL_V2_TARGET_MIN_TRIS {
            if let Some(prev) = meshlets.last_mut() {
                if prev.len() + cur_tris.len() <= MSHL_V2_MAX_MESHLET_TRIS {
                    let mut combined: HashSet<u32> =
                        prev.iter().flat_map(|t| t.iter().copied()).collect();
                    combined.extend(cur_tris.iter().flat_map(|t| t.iter().copied()));
                    if combined.len() <= MSHL_V2_MAX_MESHLET_VERTS {
                        prev.extend(cur_tris);
                        return meshlets;
                    }
                }
            }
        }
        meshlets.push(cur_tris);
    }
    meshlets
}

pub(super) fn group_outer_boundary_vertices(group_tris: &[[u32; 3]]) -> HashSet<u32> {
    let mut edge_counts: HashMap<(u32, u32), u32> = HashMap::new();
    for &t in group_tris {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *edge_counts.entry(undirected_edge(a, b)).or_insert(0) += 1;
        }
    }
    let mut locked = HashSet::new();
    for ((a, b), count) in edge_counts {
        if count != 2 {
            locked.insert(a);
            locked.insert(b);
        }
    }
    locked
}

fn collapse_surface_error_m(positions: &[[f32; 3]], tris: &[[u32; 3]], src: u32, dst: u32) -> f32 {
    let diff = sub3(positions[src as usize], positions[dst as usize]);
    let mut max_plane_err = 0.0_f32;
    for &t in tris {
        if t[0] == src || t[1] == src || t[2] == src {
            let n = tri_normal(positions, t);
            let n_len = dot3(n, n).sqrt();
            if n_len > 1.0e-12 {
                let plane_d = (dot3(diff, n) / n_len).abs();
                max_plane_err = max_plane_err.max(plane_d);
            }
        }
    }
    max_plane_err
}

pub(super) fn simplify_group_seam_locked(
    positions: &[[f32; 3]],
    group_tris: &[[u32; 3]],
    locked_verts: &HashSet<u32>,
    target_tris: usize,
) -> (Vec<[u32; 3]>, f32) {
    let mut tris = group_tris.to_vec();
    if tris.len() <= target_tris {
        return (tris, 0.0);
    }
    let mut sum_sq_err = 0.0_f64;
    let mut collapsed_count = 0u64;
    let max_iters = (group_tris.len() - target_tris).min(2048);

    for _ in 0..max_iters {
        if tris.len() <= target_tris {
            break;
        }
        let mut best: Option<(u32, u32, f32, f32)> = None;
        let mut seen: HashSet<(u32, u32)> = HashSet::new();
        for &tri in &tris {
            for (a, b) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                if !seen.insert(undirected_edge(a, b)) {
                    continue;
                }
                let edge_len = dist3(positions[a as usize], positions[b as usize]);
                for (src, dst) in [(a, b), (b, a)] {
                    if locked_verts.contains(&src) {
                        continue;
                    }
                    let surf_err = collapse_surface_error_m(positions, &tris, src, dst);
                    let score = surf_err + 1.0e-4 * edge_len;
                    if best.is_none_or(|(_, _, _, bs)| score < bs)
                        && collapse_is_valid(positions, &tris, src, dst)
                    {
                        best = Some((src, dst, surf_err, score));
                    }
                }
            }
        }
        let Some((src, dst, err, _)) = best else {
            break;
        };
        sum_sq_err += f64::from(err) * f64::from(err);
        collapsed_count += 1;
        let mut next = Vec::with_capacity(tris.len());
        for mut tri in tris {
            for v in &mut tri {
                if *v == src {
                    *v = dst;
                }
            }
            if tri[0] != tri[1] && tri[1] != tri[2] && tri[2] != tri[0] {
                next.push(tri);
            }
        }
        tris = next;
    }
    let rms_err = if collapsed_count > 0 {
        (sum_sq_err / collapsed_count as f64).sqrt() as f32
    } else {
        0.0
    };
    (tris, rms_err)
}

fn collapse_is_valid(positions: &[[f32; 3]], tris: &[[u32; 3]], src: u32, dst: u32) -> bool {
    let mut nbr_src: HashSet<u32> = HashSet::new();
    let mut nbr_dst: HashSet<u32> = HashSet::new();
    let mut opp: HashSet<u32> = HashSet::new();
    for &t in tris {
        let hs = t[0] == src || t[1] == src || t[2] == src;
        let hd = t[0] == dst || t[1] == dst || t[2] == dst;
        if hs {
            for &v in &t {
                if v != src {
                    nbr_src.insert(v);
                }
            }
        }
        if hd {
            for &v in &t {
                if v != dst {
                    nbr_dst.insert(v);
                }
            }
        }
        if hs && hd {
            for &v in &t {
                if v != src && v != dst {
                    opp.insert(v);
                }
            }
        }
    }
    if nbr_src.intersection(&nbr_dst).count() != opp.len() {
        return false;
    }
    for &t in tris {
        let hs = t[0] == src || t[1] == src || t[2] == src;
        let hd = t[0] == dst || t[1] == dst || t[2] == dst;
        if !hs || hd {
            continue;
        }
        let n_old = tri_normal(positions, t);
        let old_len = dot3(n_old, n_old).sqrt();
        if old_len <= 1.0e-12 {
            continue;
        }
        let mut t_new = t;
        for v in &mut t_new {
            if *v == src {
                *v = dst;
            }
        }
        let n_new = tri_normal(positions, t_new);
        let new_len = dot3(n_new, n_new).sqrt();
        if new_len <= 1.0e-12 || dot3(n_old, n_new) / (old_len * new_len) < 0.25 {
            return false;
        }
    }
    true
}

pub fn verify_cut_watertightness(
    dag: &MshlV2Dag,
    master_triangles: &[[u32; 3]],
    selected_cluster_indices: &[usize],
) -> CutWatertightReport {
    let mut master_counts: HashMap<(u32, u32), u32> = HashMap::new();
    for &t in master_triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            *master_counts.entry(undirected_edge(a, b)).or_insert(0) += 1;
        }
    }
    let open_master: HashSet<(u32, u32)> = master_counts
        .into_iter()
        .filter_map(|(e, c)| (c == 1).then_some(e))
        .collect();

    let mut cut_edges: HashMap<(u32, u32), Vec<usize>> = HashMap::new();
    let mut total_triangles = 0usize;
    for &ci in selected_cluster_indices {
        let tris = dag.cluster_triangles(ci);
        total_triangles += tris.len();
        for t in tris {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                cut_edges.entry(undirected_edge(a, b)).or_default().push(ci);
            }
        }
    }
    let mut shared_inter_cluster_edges = 0usize;
    let mut unmatched_seam_cracks = 0usize;
    let mut open_mesh_border_edges = 0usize;
    for (edge, owners) in cut_edges {
        if owners.len() == 2 {
            if owners[0] != owners[1] {
                shared_inter_cluster_edges += 1;
            }
        } else if owners.len() == 1 {
            if open_master.contains(&edge) {
                open_mesh_border_edges += 1;
            } else {
                unmatched_seam_cracks += 1;
            }
        }
    }
    CutWatertightReport {
        selected_clusters: selected_cluster_indices.len(),
        total_triangles,
        shared_inter_cluster_edges,
        unmatched_seam_cracks,
        open_mesh_border_edges,
    }
}
