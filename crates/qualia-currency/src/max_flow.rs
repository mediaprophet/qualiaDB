// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-heap Edmonds-Karp max-flow solver for bounded trust-graph collusion resistance.

use crate::CurrencyError;

/// Maximum nodes permitted in a single zero-heap trust-graph evaluation.
pub const MAX_TRUST_NODES: usize = 32;
/// Maximum directed trust edges permitted in a single zero-heap evaluation.
pub const MAX_TRUST_EDGES: usize = 64;

const MAX_RESIDUAL_ARCS: usize = MAX_TRUST_EDGES * 2;

/// Directed capacity-bounded trust edge between two cluster nodes (`0..node_count`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TrustEdge {
    pub from: u8,
    pub to: u8,
    pub capacity: u64,
}

/// Computes the exact maximum flow from `source` to `sink` using zero-heap Edmonds-Karp BFS.
///
/// Fails closed with [`CurrencyError::InvalidTrustGraph`] if node/edge bounds are exceeded,
/// `source == sink`, or any endpoint index is `>= node_count`.
pub fn edmonds_karp_max_flow(
    node_count: usize,
    edges: &[TrustEdge],
    source: u8,
    sink: u8,
) -> Result<u64, CurrencyError> {
    if node_count == 0 || node_count > MAX_TRUST_NODES || edges.len() > MAX_TRUST_EDGES {
        return Err(CurrencyError::InvalidTrustGraph);
    }
    let src = source as usize;
    let snk = sink as usize;
    if src >= node_count || snk >= node_count || src == snk {
        return Err(CurrencyError::InvalidTrustGraph);
    }

    let mut head = [-1i16; MAX_TRUST_NODES];
    let mut to = [0u8; MAX_RESIDUAL_ARCS];
    let mut cap = [0u64; MAX_RESIDUAL_ARCS];
    let mut next = [-1i16; MAX_RESIDUAL_ARCS];
    let mut arc_count = 0usize;

    for edge in edges {
        let u = edge.from as usize;
        let v = edge.to as usize;
        if u >= node_count || v >= node_count {
            return Err(CurrencyError::InvalidTrustGraph);
        }
        if u == v || edge.capacity == 0 {
            continue;
        }
        let fwd = arc_count;
        let rev = arc_count + 1;
        to[fwd] = edge.to;
        cap[fwd] = edge.capacity;
        next[fwd] = head[u];
        head[u] = fwd as i16;

        to[rev] = edge.from;
        cap[rev] = 0;
        next[rev] = head[v];
        head[v] = rev as i16;

        arc_count += 2;
    }

    let mut total_flow: u64 = 0;

    loop {
        let mut parent_arc = [-1i16; MAX_TRUST_NODES];
        let mut visited = [false; MAX_TRUST_NODES];
        let mut queue = [0u8; MAX_TRUST_NODES];
        let mut q_head = 0usize;
        let mut q_tail = 0usize;

        visited[src] = true;
        queue[q_tail] = source;
        q_tail += 1;

        while q_head < q_tail && !visited[snk] {
            let u = queue[q_head] as usize;
            q_head += 1;

            let mut arc = head[u];
            while arc != -1 {
                let idx = arc as usize;
                let v = to[idx] as usize;
                if !visited[v] && cap[idx] > 0 {
                    visited[v] = true;
                    parent_arc[v] = arc;
                    if v == snk {
                        break;
                    }
                    queue[q_tail] = v as u8;
                    q_tail += 1;
                }
                arc = next[idx];
            }
        }

        if !visited[snk] {
            break;
        }

        let mut bottleneck = u64::MAX;
        let mut curr = snk;
        while curr != src {
            let arc = parent_arc[curr] as usize;
            if cap[arc] < bottleneck {
                bottleneck = cap[arc];
            }
            curr = to[arc ^ 1] as usize;
        }

        let mut curr = snk;
        while curr != src {
            let arc = parent_arc[curr] as usize;
            cap[arc] -= bottleneck;
            cap[arc ^ 1] += bottleneck;
            curr = to[arc ^ 1] as usize;
        }

        total_flow = total_flow
            .checked_add(bottleneck)
            .ok_or(CurrencyError::ArithmeticOverflow)?;
    }

    Ok(total_flow)
}
