// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

use crate::{ct_eq_32, JurisError};

const TAG_LEAF: u8 = 0x00;
const TAG_NODE: u8 = 0x01;
const TAG_ROOT: u8 = 0x02;

/// Maximum Merkle tree height supported without heap allocation (2^32 leaves).
pub const MAX_MERKLE_DEPTH: usize = 32;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MerkleInclusionProof {
    pub leaf: [u8; 32],
    pub leaf_index: u32,
    pub total_leaves: u32,
    pub depth: u8,
    pub siblings: [[u8; 32]; MAX_MERKLE_DEPTH],
}

/// Deterministic sorted-leaf BLAKE3 Merkle non-membership proof.
/// Used for sanctions UBO exclusion and IGSC/WHO/SSBA regulated toxin-motif exclusion.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MerkleExclusionProof {
    pub left: Option<MerkleInclusionProof>,
    pub right: Option<MerkleInclusionProof>,
}

fn hash_leaf(leaf: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(&[TAG_LEAF]); h.update(leaf);
    *h.finalize().as_bytes()
}

fn hash_node(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(&[TAG_NODE]); h.update(left); h.update(right);
    *h.finalize().as_bytes()
}

fn hash_root(total_leaves: u32, top_hash: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(&[TAG_ROOT]); h.update(&total_leaves.to_le_bytes()); h.update(top_hash);
    *h.finalize().as_bytes()
}

fn ensure_sorted_unique(leaves: &[[u8; 32]]) -> Result<u32, JurisError> {
    if leaves.is_empty() { return Err(JurisError::EmptyExclusionSet); }
    let total = u32::try_from(leaves.len()).map_err(|_| JurisError::InvalidMerkleProof)?;
    for w in leaves.windows(2) {
        if w[0] >= w[1] { return Err(JurisError::UnsortedOrDuplicateLeaves); }
    }
    Ok(total)
}

fn compute_subtree_hash(leaves: &[[u8; 32]]) -> [u8; 32] {
    let (mut frontier, mut occupied) = ([[0u8; 32]; MAX_MERKLE_DEPTH], [false; MAX_MERKLE_DEPTH]);
    for leaf in leaves {
        let (mut cur, mut level) = (hash_leaf(leaf), 0usize);
        while level < MAX_MERKLE_DEPTH && occupied[level] {
            cur = hash_node(&frontier[level], &cur);
            occupied[level] = false;
            level += 1;
        }
        if level < MAX_MERKLE_DEPTH {
            frontier[level] = cur;
            occupied[level] = true;
        }
    }
    let mut acc: Option<[u8; 32]> = None;
    for level in 0..MAX_MERKLE_DEPTH {
        if occupied[level] {
            acc = Some(match acc {
                None => frontier[level],
                Some(right) => hash_node(&frontier[level], &right),
            });
        }
    }
    acc.unwrap_or([0u8; 32])
}

pub fn compute_sorted_merkle_root(sorted_leaves: &[[u8; 32]]) -> Result<[u8; 32], JurisError> {
    let total = ensure_sorted_unique(sorted_leaves)?;
    Ok(hash_root(total, &compute_subtree_hash(sorted_leaves)))
}

pub fn build_inclusion_proof(sorted_leaves: &[[u8; 32]], leaf_index: usize) -> Result<MerkleInclusionProof, JurisError> {
    let total = ensure_sorted_unique(sorted_leaves)?;
    if leaf_index >= sorted_leaves.len() { return Err(JurisError::InvalidMerkleProof); }
    let (mut siblings, mut depth, mut idx, mut len, mut level) =
        ([[0u8; 32]; MAX_MERKLE_DEPTH], 0usize, leaf_index, sorted_leaves.len(), 0u32);
    while len > 1 {
        let stride = 1usize << level;
        if idx & 1 == 1 {
            siblings[depth] = compute_subtree_hash(&sorted_leaves[(idx - 1) * stride..idx * stride]);
            depth += 1;
        } else if idx + 1 < len {
            let end = ((idx + 2) * stride).min(sorted_leaves.len());
            siblings[depth] = compute_subtree_hash(&sorted_leaves[(idx + 1) * stride..end]);
            depth += 1;
        }
        idx >>= 1;
        len = (len + 1) >> 1;
        level += 1;
    }
    Ok(MerkleInclusionProof {
        leaf: sorted_leaves[leaf_index],
        leaf_index: leaf_index as u32,
        total_leaves: total,
        depth: depth as u8,
        siblings,
    })
}

pub fn build_exclusion_proof(sorted_leaves: &[[u8; 32]], target: &[u8; 32]) -> Result<MerkleExclusionProof, JurisError> {
    let _ = ensure_sorted_unique(sorted_leaves)?;
    match sorted_leaves.binary_search(target) {
        Ok(_) => Err(JurisError::InvalidMerkleProof),
        Err(0) => Ok(MerkleExclusionProof { left: None, right: Some(build_inclusion_proof(sorted_leaves, 0)?) }),
        Err(pos) if pos == sorted_leaves.len() => {
            Ok(MerkleExclusionProof { left: Some(build_inclusion_proof(sorted_leaves, pos - 1)?), right: None })
        }
        Err(pos) => Ok(MerkleExclusionProof {
            left: Some(build_inclusion_proof(sorted_leaves, pos - 1)?),
            right: Some(build_inclusion_proof(sorted_leaves, pos)?),
        }),
    }
}

impl MerkleInclusionProof {
    pub fn verify(&self, committed_root: &[u8; 32]) -> Result<(), JurisError> {
        if *committed_root == [0u8; 32] || self.total_leaves == 0
            || self.leaf_index >= self.total_leaves || (self.depth as usize) > MAX_MERKLE_DEPTH
        {
            return Err(JurisError::InvalidMerkleProof);
        }
        let (mut cur, mut idx, mut len, mut used) = (hash_leaf(&self.leaf), self.leaf_index, self.total_leaves, 0usize);
        while len > 1 {
            if idx & 1 == 1 {
                if used >= self.depth as usize { return Err(JurisError::InvalidMerkleProof); }
                cur = hash_node(&self.siblings[used], &cur);
                used += 1;
            } else if idx + 1 < len {
                if used >= self.depth as usize { return Err(JurisError::InvalidMerkleProof); }
                cur = hash_node(&cur, &self.siblings[used]);
                used += 1;
            }
            idx >>= 1;
            len = (len + 1) >> 1;
        }
        if used != self.depth as usize { return Err(JurisError::InvalidMerkleProof); }
        if self.siblings[used..].iter().any(|s| *s != [0u8; 32]) {
            return Err(JurisError::InvalidMerkleProof);
        }
        let candidate = hash_root(self.total_leaves, &cur);
        if ct_eq_32(&candidate, committed_root) { Ok(()) } else { Err(JurisError::InvalidMerkleProof) }
    }
}

impl MerkleExclusionProof {
    pub fn verify(&self, target: &[u8; 32], committed_root: &[u8; 32]) -> Result<(), JurisError> {
        if *committed_root == [0u8; 32] { return Err(JurisError::InvalidMerkleProof); }
        match (self.left.as_ref(), self.right.as_ref()) {
            (None, Some(r)) if r.leaf_index == 0 && *target < r.leaf => r.verify(committed_root),
            (Some(l), None) if l.total_leaves > 0 && l.leaf_index == l.total_leaves - 1 && *target > l.leaf => {
                l.verify(committed_root)
            }
            (Some(l), Some(r))
                if l.total_leaves == r.total_leaves && l.leaf_index.checked_add(1) == Some(r.leaf_index)
                    && l.leaf < *target && *target < r.leaf =>
            {
                l.verify(committed_root)?;
                r.verify(committed_root)
            }
            _ => Err(JurisError::InvalidMerkleProof),
        }
    }
}
