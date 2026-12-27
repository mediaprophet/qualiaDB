// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Binary BLAKE3 Merkle tree and streaming Byte-Range chunk inclusion proofs for `.hmc` v1.1.

use qualia_vault::ct_eq_32;

use crate::{HmccChunkHeader, HmcError, MAX_HMC_CHUNKS};

/// Maximum non-footer data chunks in an `.hmc` v1.1 container (`MAX_HMC_CHUNKS - 1`).
pub const MAX_MERKLE_LEAVES: usize = MAX_HMC_CHUNKS - 1;
/// Maximum binary Merkle tree depth for up to 15 leaves (`ceil(log2(15)) = 4`).
pub const MAX_MERKLE_DEPTH: usize = 4;

/// Sibling position marker indicating the sibling hash precedes the running node hash.
pub const MERKLE_SIDE_LEFT: u8 = 0;
/// Sibling position marker indicating the sibling hash follows the running node hash.
pub const MERKLE_SIDE_RIGHT: u8 = 1;

const LEAF_DOMAIN_TAG: &[u8] = b"qualia-hmc-kit/merkle-leaf/v2\0";
const NODE_DOMAIN_TAG: &[u8] = b"qualia-hmc-kit/merkle-node/v2\0";
const ROOT_DOMAIN_TAG: &[u8] = b"qualia-hmc-kit/merkle-root/v2\0";

/// Single binary Merkle sibling step used for streaming chunk inclusion verification.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MerkleProofStep {
    pub sibling: [u8; 32],
    pub sibling_side: u8,
    pub reserved_pad: [u8; 7],
}

impl MerkleProofStep {
    pub const ZERO: Self = Self {
        sibling: [0u8; 32],
        sibling_side: MERKLE_SIDE_LEFT,
        reserved_pad: [0u8; 7],
    };
}

/// Fixed-size zero-heap binary BLAKE3 Merkle inclusion proof for a single `.hmc` data chunk.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ChunkInclusionProof {
    pub leaf_index: u16,
    pub leaf_count: u16,
    pub depth: u8,
    pub reserved_pad: [u8; 3],
    pub steps: [MerkleProofStep; MAX_MERKLE_DEPTH],
}

const _: () = {
    assert!(core::mem::size_of::<MerkleProofStep>() == 40);
    assert!(core::mem::size_of::<ChunkInclusionProof>() == 8 + 4 * 40);
};

#[inline]
fn merkle_leaf_hash(index: u16, ch: &HmccChunkHeader) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(LEAF_DOMAIN_TAG);
    h.update(&index.to_le_bytes());
    h.update(&ch.to_le_bytes());
    *h.finalize().as_bytes()
}

#[inline]
fn merkle_node_hash(left: &[u8; 32], right: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(NODE_DOMAIN_TAG);
    h.update(left);
    h.update(right);
    *h.finalize().as_bytes()
}

#[inline]
fn finalize_merkle_root(leaf_count: u16, top: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(ROOT_DOMAIN_TAG);
    h.update(&leaf_count.to_le_bytes());
    h.update(top);
    *h.finalize().as_bytes()
}

/// Computes the domain-separated binary BLAKE3 Merkle root over `chunks`.
///
/// Unpaired trailing nodes on odd-width levels are promoted directly without duplication,
/// and the root binds `chunks.len()` to prevent tree-shape second-preimage ambiguity.
pub fn compute_merkle_root(chunks: &[HmccChunkHeader]) -> [u8; 32] {
    if chunks.is_empty() {
        return finalize_merkle_root(0, &[0u8; 32]);
    }
    debug_assert!(chunks.len() <= MAX_MERKLE_LEAVES);
    let mut level = [[0u8; 32]; MAX_MERKLE_LEAVES];
    let mut width = chunks.len().min(MAX_MERKLE_LEAVES);
    for (i, ch) in chunks.iter().take(width).enumerate() {
        level[i] = merkle_leaf_hash(i as u16, ch);
    }
    while width > 1 {
        let mut next = [[0u8; 32]; MAX_MERKLE_LEAVES];
        let mut next_width = 0usize;
        let mut i = 0usize;
        while i < width {
            if i + 1 < width {
                next[next_width] = merkle_node_hash(&level[i], &level[i + 1]);
            } else {
                next[next_width] = level[i];
            }
            next_width += 1;
            i += 2;
        }
        level = next;
        width = next_width;
    }
    finalize_merkle_root(chunks.len().min(MAX_MERKLE_LEAVES) as u16, &level[0])
}

/// Generates a binary BLAKE3 Merkle inclusion proof for data chunk `leaf_index` in `chunks`.
pub fn compute_chunk_inclusion_proof(
    chunks: &[HmccChunkHeader],
    leaf_index: usize,
) -> Result<ChunkInclusionProof, HmcError> {
    if chunks.is_empty() {
        return Err(HmcError::EmptyChunkList);
    }
    if chunks.len() > MAX_MERKLE_LEAVES {
        return Err(HmcError::TooManyChunks);
    }
    if leaf_index >= chunks.len() {
        return Err(HmcError::InvalidProof);
    }
    let mut level = [[0u8; 32]; MAX_MERKLE_LEAVES];
    let mut width = chunks.len();
    for (i, ch) in chunks.iter().enumerate() {
        level[i] = merkle_leaf_hash(i as u16, ch);
    }
    let mut steps = [MerkleProofStep::ZERO; MAX_MERKLE_DEPTH];
    let mut depth = 0usize;
    let mut idx = leaf_index;
    while width > 1 {
        if (idx & 1) == 0 {
            if idx + 1 < width {
                if depth >= MAX_MERKLE_DEPTH {
                    return Err(HmcError::InvalidProof);
                }
                steps[depth] = MerkleProofStep {
                    sibling: level[idx + 1],
                    sibling_side: MERKLE_SIDE_RIGHT,
                    reserved_pad: [0u8; 7],
                };
                depth += 1;
            }
        } else {
            if depth >= MAX_MERKLE_DEPTH {
                return Err(HmcError::InvalidProof);
            }
            steps[depth] = MerkleProofStep {
                sibling: level[idx - 1],
                sibling_side: MERKLE_SIDE_LEFT,
                reserved_pad: [0u8; 7],
            };
            depth += 1;
        }
        let mut next = [[0u8; 32]; MAX_MERKLE_LEAVES];
        let mut next_width = 0usize;
        let mut i = 0usize;
        while i < width {
            if i + 1 < width {
                next[next_width] = merkle_node_hash(&level[i], &level[i + 1]);
            } else {
                next[next_width] = level[i];
            }
            next_width += 1;
            i += 2;
        }
        level = next;
        width = next_width;
        idx >>= 1;
    }
    Ok(ChunkInclusionProof {
        leaf_index: leaf_index as u16,
        leaf_count: chunks.len() as u16,
        depth: depth as u8,
        reserved_pad: [0u8; 3],
        steps,
    })
}

/// Verifies a chunk header's binary BLAKE3 Merkle inclusion proof against `expected_root`.
pub fn verify_chunk_header_inclusion(
    expected_root: &[u8; 32],
    chunk_hdr: &HmccChunkHeader,
    proof: &ChunkInclusionProof,
) -> Result<(), HmcError> {
    if proof.reserved_pad != [0u8; 3] {
        return Err(HmcError::NonZeroPadding);
    }
    let leaf_count = usize::from(proof.leaf_count);
    let mut idx = usize::from(proof.leaf_index);
    let depth = usize::from(proof.depth);
    if leaf_count == 0 || leaf_count > MAX_MERKLE_LEAVES || idx >= leaf_count {
        return Err(HmcError::InvalidProof);
    }
    if depth > MAX_MERKLE_DEPTH {
        return Err(HmcError::InvalidProof);
    }
    for unused in &proof.steps[depth..] {
        if *unused != MerkleProofStep::ZERO {
            return Err(HmcError::NonZeroPadding);
        }
    }
    let mut acc = merkle_leaf_hash(proof.leaf_index, chunk_hdr);
    let mut width = leaf_count;
    let mut step_idx = 0usize;
    while width > 1 {
        if (idx & 1) == 0 {
            if idx + 1 < width {
                if step_idx >= depth {
                    return Err(HmcError::InvalidProof);
                }
                let step = &proof.steps[step_idx];
                if step.reserved_pad != [0u8; 7] {
                    return Err(HmcError::NonZeroPadding);
                }
                if step.sibling_side != MERKLE_SIDE_RIGHT {
                    return Err(HmcError::InvalidProof);
                }
                acc = merkle_node_hash(&acc, &step.sibling);
                step_idx += 1;
            }
        } else {
            if step_idx >= depth {
                return Err(HmcError::InvalidProof);
            }
            let step = &proof.steps[step_idx];
            if step.reserved_pad != [0u8; 7] {
                return Err(HmcError::NonZeroPadding);
            }
            if step.sibling_side != MERKLE_SIDE_LEFT {
                return Err(HmcError::InvalidProof);
            }
            acc = merkle_node_hash(&step.sibling, &acc);
            step_idx += 1;
        }
        width = width.div_ceil(2);
        idx >>= 1;
    }
    if step_idx != depth {
        return Err(HmcError::InvalidProof);
    }
    let computed = finalize_merkle_root(proof.leaf_count, &acc);
    if !ct_eq_32(expected_root, &computed) {
        return Err(HmcError::DigestMismatch);
    }
    Ok(())
}

/// Verifies a streamed Byte-Range chunk payload and header against the container's `expected_root`.
pub fn verify_chunk_inclusion_proof(
    expected_root: &[u8; 32],
    chunk_hdr: &HmccChunkHeader,
    payload: &[u8],
    proof: &ChunkInclusionProof,
) -> Result<(), HmcError> {
    if u64::try_from(payload.len()).map_err(|_| HmcError::IntegerOverflow)? != chunk_hdr.payload_len
    {
        return Err(HmcError::LengthMismatch);
    }
    if !ct_eq_32(&chunk_hdr.blake3_hash, blake3::hash(payload).as_bytes()) {
        return Err(HmcError::DigestMismatch);
    }
    verify_chunk_header_inclusion(expected_root, chunk_hdr, proof)
}
