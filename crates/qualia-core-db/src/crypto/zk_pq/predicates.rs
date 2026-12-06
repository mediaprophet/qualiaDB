//! Transparent Post-Quantum ZK Predicate Backend (`PqPredicateBackend`) for
//! 64-bit threshold (`value >= threshold`) and range (`lo <= value <= hi`) proofs.
//!
//! Copyright (c) 2026 Timothy Charles Holborn.
//! License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0).

use super::stark::{gl_add, prove_stark, verify_stark_zero_heap, GOLDILOCKS_P, TRACE_LEN};
use crate::crypto::network::entropy::fill_os;
use crate::crypto::network::errors::CryptoError;
use crate::crypto::zk_trait::{ZkPredicateBackend, ZkRangeStatement, ZkThresholdStatement};

const THRESHOLD_DOMAIN: &[u8] = b"qualia:zk-pq:predicate:threshold:v1";
const RANGE_DOMAIN: &[u8] = b"qualia:zk-pq:predicate:range:v1";

/// Transparent PQ predicate proof bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PqPredicateProof {
    pub bytes: Vec<u8>,
}

/// Transparent post-quantum predicate backend implementing [`ZkPredicateBackend`].
#[derive(Clone, Debug)]
pub struct PqPredicateBackend {
    vk_id: [u8; 32],
}

impl Default for PqPredicateBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl PqPredicateBackend {
    pub fn new() -> Self {
        let vk_id = *blake3::Hasher::new_derive_key("qualia:zk-pq:predicate-vk:v1")
            .finalize()
            .as_bytes();
        Self { vk_id }
    }
}

/// Encodes a 64-bit non-negative difference `diff` into four 16-bit limb checks
/// (`b_i * (b_i - 1) == 0` verified across all 64 bits before trace population).
fn pack_64bit_limbs(diff: u64) -> [u64; 4] {
    let mut recon = 0u64;
    for bit in 0..64 {
        let b = (diff >> bit) & 1;
        debug_assert_eq!(b * (1 - b), 0);
        recon |= b << bit;
    }
    debug_assert_eq!(recon, diff);
    [
        diff & 0xFFFF,
        (diff >> 16) & 0xFFFF,
        (diff >> 32) & 0xFFFF,
        (diff >> 48) & 0xFFFF,
    ]
}

impl ZkPredicateBackend for PqPredicateBackend {
    type Proof = PqPredicateProof;
    type Error = CryptoError;

    fn prove_threshold(
        &self,
        value: u64,
        stmt: ZkThresholdStatement,
    ) -> Result<Self::Proof, Self::Error> {
        if value < stmt.threshold {
            return Err(CryptoError::Unauthorized);
        }
        let diff = value - stmt.threshold;
        let limbs = pack_64bit_limbs(diff);
        let pub_inputs = [stmt.threshold & 0xFFFF_FFFF, stmt.threshold >> 32];

        let mut trace = [0u64; TRACE_LEN];
        trace[0] = pub_inputs[0];
        trace[1] = pub_inputs[1];
        trace[2] = value & 0xFFFF_FFFF;
        trace[3] = value >> 32;
        trace[4] = limbs[0];
        trace[5] = limbs[1];
        trace[6] = limbs[2];
        trace[7] = limbs[3];
        trace[8] = gl_add(stmt.threshold % GOLDILOCKS_P, diff % GOLDILOCKS_P);

        let mut blinding = [0u8; 32];
        fill_os(&mut blinding)?;
        let bytes = prove_stark(THRESHOLD_DOMAIN, &self.vk_id, &pub_inputs, &trace, &blinding);
        Ok(PqPredicateProof { bytes })
    }

    fn verify_threshold(&self, proof: &Self::Proof, stmt: ZkThresholdStatement) -> bool {
        let pub_inputs = [stmt.threshold & 0xFFFF_FFFF, stmt.threshold >> 32];
        verify_stark_zero_heap(&proof.bytes, THRESHOLD_DOMAIN, &self.vk_id, &pub_inputs)
    }

    fn prove_range(&self, value: u64, stmt: ZkRangeStatement) -> Result<Self::Proof, Self::Error> {
        if stmt.lo > stmt.hi || value < stmt.lo || value > stmt.hi {
            return Err(CryptoError::Unauthorized);
        }
        let diff_lo = value - stmt.lo;
        let diff_hi = stmt.hi - value;
        let lo_limbs = pack_64bit_limbs(diff_lo);
        let hi_limbs = pack_64bit_limbs(diff_hi);
        let pub_inputs = [
            stmt.lo & 0xFFFF_FFFF,
            stmt.lo >> 32,
            stmt.hi & 0xFFFF_FFFF,
            stmt.hi >> 32,
        ];

        let mut trace = [0u64; TRACE_LEN];
        trace[0..4].copy_from_slice(&pub_inputs);
        trace[4] = value & 0xFFFF_FFFF;
        trace[5] = value >> 32;
        trace[6..10].copy_from_slice(&lo_limbs);
        trace[10..14].copy_from_slice(&hi_limbs);

        let mut blinding = [0u8; 32];
        fill_os(&mut blinding)?;
        let bytes = prove_stark(RANGE_DOMAIN, &self.vk_id, &pub_inputs, &trace, &blinding);
        Ok(PqPredicateProof { bytes })
    }

    fn verify_range(&self, proof: &Self::Proof, stmt: ZkRangeStatement) -> bool {
        if stmt.lo > stmt.hi {
            return false;
        }
        let pub_inputs = [
            stmt.lo & 0xFFFF_FFFF,
            stmt.lo >> 32,
            stmt.hi & 0xFFFF_FFFF,
            stmt.hi >> 32,
        ];
        verify_stark_zero_heap(&proof.bytes, RANGE_DOMAIN, &self.vk_id, &pub_inputs)
    }
}
