// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Well-founded `PersonaFicta` UBO graph grounding verifier terminating strictly at `NaturalPerson` leaves.

use crate::{AuthorityError, EntityKind, MAX_AUTHORITY_GRAPH_EDGES, MAX_AUTHORITY_GRAPH_NODES};
use qualia_vault::BASIS_POINTS_ONE_HUNDRED_PCT;

/// Node in a `PersonaFicta` or `AutomatedAgent` UBO ownership/control graph.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct UboEntity {
    pub entity_id: [u8; 32],
    pub kind: EntityKind,
}

/// Directed ownership or control edge from `child_idx` upward to parent/controller `parent_idx`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct UboEdge {
    pub child_idx: usize,
    pub parent_idx: usize,
    pub ownership_bps: u32,
}

/// Iterative cycle-safe and diamond-safe UBO grounding verifier terminating strictly at `NaturalPerson` leaves.
///
/// Rejects duplicate `(child_idx, parent_idx)` edges, any `NaturalPerson` node with parent edges,
/// self-loops, outgoing `ownership_bps` sums exceeding `10_000`, and returns a deterministic witness root.
pub fn verify_well_founded_ubo_graph(
    entities: &[UboEntity],
    root_idx: usize,
    edges: &[UboEdge],
) -> Result<[u8; 32], AuthorityError> {
    if entities.is_empty() || root_idx >= entities.len() {
        return Err(AuthorityError::InvalidGraphIndex);
    }
    if entities.len() > MAX_AUTHORITY_GRAPH_NODES || edges.len() > MAX_AUTHORITY_GRAPH_EDGES {
        return Err(AuthorityError::GraphTooLarge);
    }
    let mut outgoing_sum = [0u32; MAX_AUTHORITY_GRAPH_NODES];
    for (i, edge) in edges.iter().enumerate() {
        if edge.child_idx >= entities.len() || edge.parent_idx >= entities.len() {
            return Err(AuthorityError::InvalidGraphIndex);
        }
        if edge.child_idx == edge.parent_idx {
            return Err(AuthorityError::UboCycleDetected);
        }
        if entities[edge.child_idx].kind == EntityKind::NaturalPerson {
            return Err(AuthorityError::NaturalPersonCannotHaveUboParent);
        }
        if edge.ownership_bps == 0 {
            return Err(AuthorityError::ZeroOwnershipBps);
        }
        if edge.ownership_bps > BASIS_POINTS_ONE_HUNDRED_PCT {
            return Err(AuthorityError::InvalidOwnershipBps);
        }
        for prev in &edges[..i] {
            if prev.child_idx == edge.child_idx && prev.parent_idx == edge.parent_idx {
                return Err(AuthorityError::DuplicateUboEdge);
            }
        }
        let next_sum = outgoing_sum[edge.child_idx]
            .checked_add(edge.ownership_bps)
            .ok_or(AuthorityError::OwnershipSumExceeded)?;
        if next_sum > BASIS_POINTS_ONE_HUNDRED_PCT {
            return Err(AuthorityError::OwnershipSumExceeded);
        }
        outgoing_sum[edge.child_idx] = next_sum;
    }
    let (mut visited, mut on_path) = (
        [false; MAX_AUTHORITY_GRAPH_NODES],
        [false; MAX_AUTHORITY_GRAPH_NODES],
    );
    let (mut stack, mut sp) = ([(0usize, 0usize); MAX_AUTHORITY_GRAPH_NODES], 1usize);
    on_path[root_idx] = true;
    stack[0] = (root_idx, 0);
    while sp > 0 {
        let (idx, cursor) = stack[sp - 1];
        if cursor == 0 && entities[idx].kind == EntityKind::NaturalPerson {
            on_path[idx] = false;
            visited[idx] = true;
            sp -= 1;
            continue;
        }
        let mut next_pos = cursor;
        while next_pos < edges.len() && edges[next_pos].child_idx != idx {
            next_pos += 1;
        }
        if next_pos < edges.len() {
            let parent_idx = edges[next_pos].parent_idx;
            stack[sp - 1].1 = next_pos + 1;
            if on_path[parent_idx] {
                return Err(AuthorityError::UboCycleDetected);
            }
            if !visited[parent_idx] {
                if sp >= MAX_AUTHORITY_GRAPH_NODES {
                    return Err(AuthorityError::GraphTooLarge);
                }
                on_path[parent_idx] = true;
                stack[sp] = (parent_idx, 0);
                sp += 1;
            }
        } else {
            if outgoing_sum[idx] == 0 {
                return Err(AuthorityError::MissingNaturalPersonLeaf);
            }
            on_path[idx] = false;
            visited[idx] = true;
            sp -= 1;
        }
    }
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-authority/ubo-witness/v1\0");
    h.update(&(root_idx as u64).to_le_bytes());
    h.update(&(entities.len() as u32).to_le_bytes());
    for e in entities {
        h.update(&e.entity_id);
        h.update(&[e.kind as u8]);
    }
    h.update(&(edges.len() as u32).to_le_bytes());
    for edge in edges {
        h.update(&(edge.child_idx as u32).to_le_bytes());
        h.update(&(edge.parent_idx as u32).to_le_bytes());
        h.update(&edge.ownership_bps.to_le_bytes());
    }
    Ok(*h.finalize().as_bytes())
}
