// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-heap `#![no_std]` hierarchical 256-bit compact Patricia Merkle radix tree for QDNF sync.

use qualia_vault::ct_eq_32;

pub use crate::radix_wire::{
    decode_digest_batch, decode_prefix_frame, encode_digest_batch, encode_prefix_frame,
    RADIX_BATCH_FRAME_MAGIC, RADIX_LZ4_FRAME_MAGIC, RADIX_MAX_LZ4_RAW_BYTES,
    RADIX_PREFIX_FRAME_LEN, RADIX_PREFIX_FRAME_MAGIC,
};
#[cfg(feature = "std")]
pub use crate::radix_wire::{decode_digest_batch_lz4, encode_digest_batch_lz4};

const NONE_IDX: u16 = u16::MAX;
const BRANCH_HASH_CTX: &[u8] = b"qualia-qdnf/radix256-branch/v1\0";

/// Errors returned by hierarchical 256-bit radix tree operations and wire framing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum RadixError {
    ArenaFull,
    InvalidPrefixBits(u16),
    BufferTooSmall,
    InvalidMagic,
    TruncatedFrame,
    InvalidBatchLength,
    CompressionFailed,
    DecompressionFailed,
    DecompressionLimitExceeded,
}

/// Canonical digest summary covering all 256-bit keys sharing a `(prefix_key, prefix_bits)` prefix.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RadixPrefixDigest {
    pub prefix_bits: u16,
    pub prefix_key: [u8; 32],
    pub subtree_hash: [u8; 32],
    pub subtree_count: u32,
}

impl RadixPrefixDigest {
    #[inline]
    pub const fn empty(prefix_key: [u8; 32], prefix_bits: u16) -> Self {
        Self { prefix_bits, prefix_key, subtree_hash: [0u8; 32], subtree_count: 0 }
    }

    /// Constant-time structural equality over prefix length, prefix key, count, and subtree hash.
    #[inline]
    pub fn ct_matches(&self, other: &Self) -> bool {
        self.prefix_bits == other.prefix_bits
            && self.subtree_count == other.subtree_count
            && ct_eq_32(&self.prefix_key, &other.prefix_key)
            && ct_eq_32(&self.subtree_hash, &other.subtree_hash)
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum RadixNode {
    Empty,
    Leaf { key: [u8; 32] },
    Branch {
        prefix_bit_len: u16,
        prefix_key: [u8; 32],
        left: u16,
        right: u16,
        subtree_hash: [u8; 32],
        subtree_count: u32,
    },
}

#[inline]
const fn bit_at(key: &[u8; 32], bit_idx: u16) -> u8 {
    let byte = (bit_idx / 8) as usize;
    let shift = 7 - (bit_idx % 8);
    (key[byte] >> shift) & 1
}

#[inline]
fn set_bit(key: &mut [u8; 32], bit_idx: u16, one: bool) {
    let byte = (bit_idx / 8) as usize;
    let mask = 1u8 << (7 - (bit_idx % 8));
    if one {
        key[byte] |= mask;
    } else {
        key[byte] &= !mask;
    }
}

fn mask_prefix(key: &[u8; 32], bits: u16) -> [u8; 32] {
    let mut out = *key;
    if bits >= 256 {
        return out;
    }
    let full_bytes = (bits / 8) as usize;
    let rem_bits = bits % 8;
    if rem_bits != 0 {
        let mask = 0xFFu8 << (8 - rem_bits);
        out[full_bytes] &= mask;
        for b in &mut out[(full_bytes + 1)..] {
            *b = 0;
        }
    } else {
        for b in &mut out[full_bytes..] {
            *b = 0;
        }
    }
    out
}

fn first_diff_bit(a: &[u8; 32], b: &[u8; 32]) -> Option<u16> {
    for i in 0..32usize {
        let x = a[i] ^ b[i];
        if x != 0 {
            return Some(((i * 8) as u16) + (x.leading_zeros() as u16));
        }
    }
    None
}

#[inline]
fn prefixes_match(a: &[u8; 32], b: &[u8; 32], bits: u16) -> bool {
    match first_diff_bit(a, b) {
        None => true,
        Some(diff) => diff >= bits,
    }
}

fn compute_branch_hash(
    prefix_bit_len: u16,
    prefix_key: &[u8; 32],
    left_hash: &[u8; 32],
    right_hash: &[u8; 32],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(BRANCH_HASH_CTX);
    h.update(&prefix_bit_len.to_le_bytes());
    h.update(prefix_key);
    h.update(left_hash);
    h.update(right_hash);
    *h.finalize().as_bytes()
}

/// Fixed-capacity zero-heap compressed binary Patricia Merkle trie over 256-bit digests.
#[derive(Clone, Debug)]
pub struct Radix256Tree<const MAX_NODES: usize> {
    nodes: [RadixNode; MAX_NODES],
    next_slot: usize,
    root: u16,
    leaf_count: u32,
}

impl<const MAX_NODES: usize> Default for Radix256Tree<MAX_NODES> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const MAX_NODES: usize> Radix256Tree<MAX_NODES> {
    /// Creates an empty 256-bit compact radix tree with zero heap allocation.
    pub const fn new() -> Self {
        Self { nodes: [RadixNode::Empty; MAX_NODES], next_slot: 0, root: NONE_IDX, leaf_count: 0 }
    }

    #[inline]
    pub const fn len(&self) -> usize {
        self.leaf_count as usize
    }

    #[inline]
    pub const fn is_empty(&self) -> bool {
        self.leaf_count == 0
    }

    /// Returns the root Merkle hash (`[0u8; 32]` when empty).
    pub fn root_hash(&self) -> [u8; 32] {
        if self.root == NONE_IDX { [0u8; 32] } else { self.node_hash(self.root) }
    }

    fn alloc_node(&mut self, node: RadixNode) -> Result<u16, RadixError> {
        if self.next_slot >= MAX_NODES || self.next_slot >= (NONE_IDX as usize) {
            return Err(RadixError::ArenaFull);
        }
        let idx = self.next_slot as u16;
        self.nodes[self.next_slot] = node;
        self.next_slot += 1;
        Ok(idx)
    }

    #[inline]
    fn node_hash(&self, idx: u16) -> [u8; 32] {
        match self.nodes[idx as usize] {
            RadixNode::Empty => [0u8; 32],
            RadixNode::Leaf { key } => key,
            RadixNode::Branch { subtree_hash, .. } => subtree_hash,
        }
    }

    #[inline]
    fn node_count(&self, idx: u16) -> u32 {
        match self.nodes[idx as usize] {
            RadixNode::Empty => 0,
            RadixNode::Leaf { .. } => 1,
            RadixNode::Branch { subtree_count, .. } => subtree_count,
        }
    }

    fn recompute_branch(&mut self, idx: u16) {
        if let RadixNode::Branch { prefix_bit_len, prefix_key, left, right, .. } =
            self.nodes[idx as usize]
        {
            let l_hash = self.node_hash(left);
            let r_hash = self.node_hash(right);
            let count = self.node_count(left).saturating_add(self.node_count(right));
            let hash = compute_branch_hash(prefix_bit_len, &prefix_key, &l_hash, &r_hash);
            self.nodes[idx as usize] = RadixNode::Branch {
                prefix_bit_len,
                prefix_key,
                left,
                right,
                subtree_hash: hash,
                subtree_count: count,
            };
        }
    }

    fn attach_and_recompute(&mut self, path: &[(u16, bool)], new_child: u16) {
        if let Some(&(parent_idx, went_right)) = path.last() {
            if let RadixNode::Branch { left, right, .. } = &mut self.nodes[parent_idx as usize] {
                if went_right { *right = new_child; } else { *left = new_child; }
            }
        } else {
            self.root = new_child;
        }
        for &(branch_idx, _) in path.iter().rev() {
            self.recompute_branch(branch_idx);
        }
    }

    /// Inserts a 256-bit digest into the tree. Returns `Ok(true)` if newly added, `Ok(false)` if duplicate.
    pub fn insert(&mut self, key: [u8; 32]) -> Result<bool, RadixError> {
        if self.root == NONE_IDX {
            let idx = self.alloc_node(RadixNode::Leaf { key })?;
            self.root = idx;
            self.leaf_count = 1;
            return Ok(true);
        }
        let mut path = [(0u16, false); 256];
        let mut depth = 0usize;
        let mut cur_idx = self.root;
        loop {
            match self.nodes[cur_idx as usize] {
                RadixNode::Empty => return Err(RadixError::ArenaFull),
                RadixNode::Leaf { key: existing } => {
                    let Some(diff_bit) = first_diff_bit(&existing, &key) else {
                        return Ok(false);
                    };
                    if self.next_slot.saturating_add(2) > MAX_NODES
                        || self.next_slot.saturating_add(2) > (NONE_IDX as usize)
                    {
                        return Err(RadixError::ArenaFull);
                    }
                    let leaf_idx = self.alloc_node(RadixNode::Leaf { key })?;
                    let (left, right) = if bit_at(&key, diff_bit) == 0 {
                        (leaf_idx, cur_idx)
                    } else {
                        (cur_idx, leaf_idx)
                    };
                    let pkey = mask_prefix(&key, diff_bit);
                    let hash = compute_branch_hash(diff_bit, &pkey, &self.node_hash(left), &self.node_hash(right));
                    let branch_idx = self.alloc_node(RadixNode::Branch {
                        prefix_bit_len: diff_bit,
                        prefix_key: pkey,
                        left,
                        right,
                        subtree_hash: hash,
                        subtree_count: 2,
                    })?;
                    self.attach_and_recompute(&path[..depth], branch_idx);
                    self.leaf_count = self.leaf_count.saturating_add(1);
                    return Ok(true);
                }
                RadixNode::Branch { prefix_bit_len, prefix_key, left, right, subtree_count, .. } => {
                    if let Some(diff_bit) = first_diff_bit(&prefix_key, &key) {
                        if diff_bit < prefix_bit_len {
                            if self.next_slot.saturating_add(2) > MAX_NODES
                                || self.next_slot.saturating_add(2) > (NONE_IDX as usize)
                            {
                                return Err(RadixError::ArenaFull);
                            }
                            let leaf_idx = self.alloc_node(RadixNode::Leaf { key })?;
                            let (new_l, new_r) = if bit_at(&key, diff_bit) == 0 {
                                (leaf_idx, cur_idx)
                            } else {
                                (cur_idx, leaf_idx)
                            };
                            let pkey = mask_prefix(&key, diff_bit);
                            let hash = compute_branch_hash(diff_bit, &pkey, &self.node_hash(new_l), &self.node_hash(new_r));
                            let branch_idx = self.alloc_node(RadixNode::Branch {
                                prefix_bit_len: diff_bit,
                                prefix_key: pkey,
                                left: new_l,
                                right: new_r,
                                subtree_hash: hash,
                                subtree_count: subtree_count.saturating_add(1),
                            })?;
                            self.attach_and_recompute(&path[..depth], branch_idx);
                            self.leaf_count = self.leaf_count.saturating_add(1);
                            return Ok(true);
                        }
                    }
                    let go_right = bit_at(&key, prefix_bit_len) != 0;
                    path[depth] = (cur_idx, go_right);
                    depth += 1;
                    cur_idx = if go_right { right } else { left };
                }
            }
        }
    }

    fn find_covering_node(&self, prefix: &[u8; 32], bits: u16) -> Option<u16> {
        if self.root == NONE_IDX {
            return None;
        }
        let mut cur_idx = self.root;
        loop {
            match self.nodes[cur_idx as usize] {
                RadixNode::Empty => return None,
                RadixNode::Leaf { key } => {
                    return if prefixes_match(&key, prefix, bits) { Some(cur_idx) } else { None };
                }
                RadixNode::Branch { prefix_bit_len, prefix_key, left, right, .. } => {
                    if prefix_bit_len < bits {
                        if !prefixes_match(&prefix_key, prefix, prefix_bit_len) {
                            return None;
                        }
                        cur_idx = if bit_at(prefix, prefix_bit_len) != 0 { right } else { left };
                    } else {
                        return if prefixes_match(&prefix_key, prefix, bits) { Some(cur_idx) } else { None };
                    }
                }
            }
        }
    }

    /// Returns `true` when `key` is stored in the tree.
    pub fn contains(&self, key: &[u8; 32]) -> bool {
        self.find_covering_node(key, 256).is_some()
    }

    /// Computes the canonical Merkle prefix summary for `(prefix, prefix_bits)`.
    pub fn prefix_summary(&self, prefix: &[u8; 32], prefix_bits: u16) -> Result<RadixPrefixDigest, RadixError> {
        if prefix_bits > 256 {
            return Err(RadixError::InvalidPrefixBits(prefix_bits));
        }
        let masked = mask_prefix(prefix, prefix_bits);
        match self.find_covering_node(&masked, prefix_bits) {
            None => Ok(RadixPrefixDigest::empty(masked, prefix_bits)),
            Some(idx) => Ok(RadixPrefixDigest {
                prefix_bits,
                prefix_key: masked,
                subtree_hash: self.node_hash(idx),
                subtree_count: self.node_count(idx),
            }),
        }
    }

    /// Splits `(prefix, prefix_bits)` into its two child-bit probes (`bit = 0`, `bit = 1`) for sync.
    pub fn next_split_probes(
        &self,
        prefix: &[u8; 32],
        prefix_bits: u16,
    ) -> Result<Option<(RadixPrefixDigest, RadixPrefixDigest)>, RadixError> {
        if prefix_bits >= 256 {
            return Ok(None);
        }
        let Some(idx) = self.find_covering_node(prefix, prefix_bits) else {
            return Ok(None);
        };
        if matches!(self.nodes[idx as usize], RadixNode::Leaf { .. }) {
            return Ok(None);
        }
        let mut p0 = mask_prefix(prefix, prefix_bits);
        set_bit(&mut p0, prefix_bits, false);
        let mut p1 = p0;
        set_bit(&mut p1, prefix_bits, true);
        Ok(Some((self.prefix_summary(&p0, prefix_bits + 1)?, self.prefix_summary(&p1, prefix_bits + 1)?)))
    }

    /// Collects all digests matching `(prefix, prefix_bits)` into `out` in lexicographic bit order.
    pub fn collect_prefix(&self, prefix: &[u8; 32], prefix_bits: u16, out: &mut [[u8; 32]]) -> usize {
        if prefix_bits > 256 || out.is_empty() {
            return 0;
        }
        let Some(start) = self.find_covering_node(prefix, prefix_bits) else {
            return 0;
        };
        let mut stack = [0u16; 257];
        let mut sp = 1usize;
        stack[0] = start;
        let mut written = 0usize;
        while sp > 0 && written < out.len() {
            sp -= 1;
            match self.nodes[stack[sp] as usize] {
                RadixNode::Empty => {}
                RadixNode::Leaf { key } => {
                    out[written] = key;
                    written += 1;
                }
                RadixNode::Branch { left, right, .. } => {
                    stack[sp] = right;
                    sp += 1;
                    stack[sp] = left;
                    sp += 1;
                }
            }
        }
        written
    }

    /// Hierarchical DFS prefix reconciliation emitting digests present in `self` missing from `remote`.
    pub fn diff_missing_for<const R: usize>(&self, remote: &Radix256Tree<R>, out: &mut [[u8; 32]]) -> usize {
        let mut stack = [([0u8; 32], 0u16); 257];
        let mut sp = 1usize;
        let mut written = 0usize;
        while sp > 0 && written < out.len() {
            sp -= 1;
            let (prefix, bits) = stack[sp];
            let Ok(ls) = self.prefix_summary(&prefix, bits) else { continue };
            if ls.subtree_count == 0 {
                continue;
            }
            let Ok(rs) = remote.prefix_summary(&prefix, bits) else { continue };
            if ls.ct_matches(&rs) {
                continue;
            }
            if ls.subtree_count == 1 || bits == 256 {
                let mut leaf_buf = [[0u8; 32]; 1];
                if self.collect_prefix(&prefix, bits, &mut leaf_buf) == 1 && !remote.contains(&leaf_buf[0]) {
                    out[written] = leaf_buf[0];
                    written += 1;
                }
            } else {
                let mut p0 = prefix;
                set_bit(&mut p0, bits, false);
                let mut p1 = p0;
                set_bit(&mut p1, bits, true);
                stack[sp] = (p1, bits + 1);
                sp += 1;
                stack[sp] = (p0, bits + 1);
                sp += 1;
            }
        }
        written
    }
}

