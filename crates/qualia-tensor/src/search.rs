// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! CPU reference linear search over [`Tensor10D`] slices.

use crate::Tensor10D;

/// CPU reference for the GPU tensor-volume search (ALGEBRA_MANIFOLD_PLAN.md Phase 4.2).
///
/// A plain linear scan using the CANONICAL `Tensor10D::full_distance` metric — the same
/// metric `shaders/tensor_volume.wgsl` now ports (chosen by the QUERY's `v` topology
/// class: euclidean / cyclic / hyperbolic / boundary). All three paths — GPU, this
/// reference, and the substrate CPU fallback — therefore agree for ALL `v`. Makes the
/// 10D manifold search testable without a GPU.
///
/// Semantics match the shader: a node is a hit iff `distance <= max_distance`; indices
/// are written into `out` up to its capacity, and the FULL match count is returned
/// (which may exceed `out.len()`, exactly like the shader's `hit_count`).
pub fn cpu_tensor_search_into(
    query: &Tensor10D,
    nodes: &[Tensor10D],
    max_distance: f32,
    out: &mut [usize],
) -> usize {
    let mut matches = 0usize;
    for (idx, node) in nodes.iter().enumerate() {
        if query.full_distance(node) <= max_distance {
            if matches < out.len() {
                out[matches] = idx;
            }
            matches += 1;
        }
    }
    matches
}

#[cfg(test)]
mod cpu_reference_tests {
    use super::*;

    #[test]
    fn cpu_tensor_search_matches_metric() {
        // Nodes vary along single dimensions; query is the origin tensor. The metric
        // uses x,y,z,t,alpha,mu,sigma and ignores q,v,w.
        let zeros = Tensor10D::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let nodes = [
            zeros,                                                            // 0: dist 0
            Tensor10D::new(0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0), // 1: x=1 → dist 1
            Tensor10D::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 3.0), // 2: sigma=3 → dist 3
            // q,v,w set but METRIC-IRRELEVANT → still dist 0, must be a hit.
            Tensor10D::new(9.0, 9.0, 9.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0), // 3: dist 0
        ];
        let mut out = [usize::MAX; 8];

        // radius 1.5 → nodes 0,1,3 (not 2 at dist 3).
        let n = cpu_tensor_search_into(&zeros, &nodes, 1.5, &mut out);
        assert_eq!(n, 3);
        let hits: std::collections::BTreeSet<usize> = out[..n].iter().copied().collect();
        assert_eq!(hits, [0, 1, 3].into_iter().collect());

        // radius 5 → all four.
        assert_eq!(cpu_tensor_search_into(&zeros, &nodes, 5.0, &mut out), 4);
        // radius 0 → only the exact matches (nodes 0 and 3).
        assert_eq!(cpu_tensor_search_into(&zeros, &nodes, 0.0, &mut out), 2);
    }

    #[test]
    fn cpu_tensor_search_honors_topology_class() {
        // Proves the v-switched metric unification (§4.1). A CYCLIC query (v == 1) wraps
        // x modulo 1, so x=0 and x=0.9 are 0.1 apart — NOT 0.9 as under euclidean.
        // new(q, v, w, x, y, z, t, alpha, mu, sigma)
        let query = Tensor10D::new(0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let near_wrap = Tensor10D::new(0.0, 1.0, 0.0, 0.9, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let mut out = [usize::MAX; 4];
        // radius 0.2: cyclic distance 0.1 → HIT (euclidean 0.9 would miss).
        assert_eq!(
            cpu_tensor_search_into(&query, &[near_wrap], 0.2, &mut out),
            1,
            "cyclic metric must wrap x; node should be within 0.2"
        );
        // Same geometry under a euclidean query (v == 0) → MISS at radius 0.2.
        let euclid_query = Tensor10D::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        let euclid_node = Tensor10D::new(0.0, 0.0, 0.0, 0.9, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
        assert_eq!(
            cpu_tensor_search_into(&euclid_query, &[euclid_node], 0.2, &mut out),
            0
        );
    }
}
