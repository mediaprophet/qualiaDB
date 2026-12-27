// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Real Plonky3 `p3-uni-stark` + `p3-fri` + `p3-circle` AIR prover & verifier over `Mersenne31`
//! using `BinomialExtensionField<Mersenne31, 3>` and `BLAKE3`-backed MMCS commitments.

use alloc::vec;
use alloc::vec::Vec;
use core::marker::PhantomData;

use anvil_core::reduce_m31_u32;
use p3_air::{Air, AirBuilder, BaseAir, WindowAccess};
use p3_challenger::{HashChallenger, SerializingChallenger32};
use p3_circle::CirclePcs;
use p3_commit::ExtensionMmcs;
use p3_field::extension::BinomialExtensionField;
use p3_field::PrimeCharacteristicRing;
use p3_fri::FriParameters;
use p3_matrix::dense::RowMajorMatrix as TraceRows;
use p3_merkle_tree::MerkleTreeMmcs;
use p3_mersenne_31::Mersenne31;
use p3_symmetric::{CompressionFunctionFromHasher, CryptographicHasher, SerializingHasher};
use p3_uni_stark::{prove, verify, Proof, StarkConfig};

use crate::PouwError;

/// Default FRI log blowup factor (`4x` LDE domain).
pub const STARK_LOG_BLOWUP: usize = 2;
/// Minimum FRI query count for Circle STARK proofs.
pub const STARK_NUM_QUERIES: usize = 16;

/// `BLAKE3` byte-hasher adapter implementing Plonky3 `CryptographicHasher<u8, [u8; 32]>`.
#[derive(Copy, Clone, Debug, Default)]
pub struct Blake3Hash;

impl CryptographicHasher<u8, [u8; 32]> for Blake3Hash {
    fn hash_iter<I>(&self, input: I) -> [u8; 32]
    where
        I: IntoIterator<Item = u8>,
    {
        let mut h = blake3::Hasher::new();
        let mut buf = [0u8; 64];
        let mut pos = 0usize;
        for byte in input {
            buf[pos] = byte;
            pos += 1;
            if pos == buf.len() {
                h.update(&buf);
                pos = 0;
            }
        }
        if pos > 0 {
            h.update(&buf[..pos]);
        }
        *h.finalize().as_bytes()
    }

    fn hash_iter_slices<'a, I>(&self, input: I) -> [u8; 32]
    where
        I: IntoIterator<Item = &'a [u8]>,
    {
        let mut h = blake3::Hasher::new();
        for slice in input {
            h.update(slice);
        }
        *h.finalize().as_bytes()
    }
}

pub type M31Val = Mersenne31;
pub type M31Challenge = BinomialExtensionField<M31Val, 3>;
pub type M31FieldHash = SerializingHasher<Blake3Hash>;
pub type M31Compress = CompressionFunctionFromHasher<Blake3Hash, 2, 32>;
pub type M31ValMmcs = MerkleTreeMmcs<M31Val, u8, M31FieldHash, M31Compress, 2, 32>;
pub type M31ChallengeMmcs = ExtensionMmcs<M31Val, M31Challenge, M31ValMmcs>;
pub type M31Challenger = SerializingChallenger32<M31Val, HashChallenger<u8, Blake3Hash, 32>>;
pub type M31CirclePcs = CirclePcs<M31Val, M31ValMmcs, M31ChallengeMmcs>;
pub type M31StarkConfig = StarkConfig<M31CirclePcs, M31Challenge, M31Challenger>;

/// Degree-3 `M31` state-transition AIR:
/// - `next.state = local.state^3 + local.acc + 1`
/// - `next.acc   = local.acc + local.state + 1`
/// Public values: `[init_state, init_acc, final_state, final_acc]`.
#[derive(Copy, Clone, Debug, Default)]
pub struct M31StateTransitionAir;

impl<F> BaseAir<F> for M31StateTransitionAir {
    fn width(&self) -> usize {
        2
    }

    fn num_public_values(&self) -> usize {
        4
    }

    fn max_constraint_degree(&self) -> Option<usize> {
        Some(3)
    }
}

impl<AB: AirBuilder> Air<AB> for M31StateTransitionAir {
    fn eval(&self, builder: &mut AB) {
        let main = builder.main();
        let local = main.current_slice();
        let next = main.next_slice();
        let (local_s, local_a) = (local[0], local[1]);
        let (next_s, next_a) = (next[0], next[1]);

        let pis = builder.public_values();
        let (init_s, init_a, final_s, final_a) = (pis[0], pis[1], pis[2], pis[3]);

        let mut first = builder.when_first_row();
        first.assert_eq(local_s, init_s);
        first.assert_eq(local_a, init_a);

        let s: AB::Expr = local_s.into();
        let a: AB::Expr = local_a.into();
        let s3 = s.clone() * s.clone() * s.clone();
        let mut trans = builder.when_transition();
        trans.assert_eq(s3 + a.clone() + AB::Expr::ONE, next_s);
        trans.assert_eq(a + s + AB::Expr::ONE, next_a);

        let mut last = builder.when_last_row();
        last.assert_eq(local_s, final_s);
        last.assert_eq(local_a, final_a);
    }
}

/// Constructs the canonical `Mersenne31` Circle STARK config (`log_blowup = 2`, `num_queries = 16`).
pub fn make_m31_circle_stark_config() -> M31StarkConfig {
    let byte_hash = Blake3Hash;
    let field_hash = M31FieldHash::new(byte_hash);
    let compress = M31Compress::new(byte_hash);
    let val_mmcs = M31ValMmcs::new(field_hash, compress, 0);
    let challenge_mmcs = M31ChallengeMmcs::new(val_mmcs.clone());
    let fri_params = FriParameters {
        log_blowup: STARK_LOG_BLOWUP,
        log_final_poly_len: 0,
        max_log_arity: 1,
        num_queries: STARK_NUM_QUERIES,
        batch_proof_of_work_bits: 0,
        commit_proof_of_work_bits: 0,
        query_proof_of_work_bits: 8,
        mmcs: challenge_mmcs,
    };
    let pcs = M31CirclePcs {
        mmcs: val_mmcs,
        fri_params,
        _phantom: PhantomData,
    };
    let challenger = M31Challenger::from_hasher(vec![], byte_hash);
    StarkConfig::new(pcs, challenger)
}

/// Builds a power-of-two (`>= 4`) `M31` state-transition trace and returns `(trace, public_values)`.
pub fn build_m31_transition_trace(
    init_state: u32,
    init_acc: u32,
    rows: usize,
) -> Result<(TraceRows<M31Val>, [M31Val; 4]), PouwError> {
    if rows < 4 || !rows.is_power_of_two() {
        return Err(PouwError::InvalidDimensions);
    }
    let mut values: Vec<M31Val> = Vec::with_capacity(rows * 2);
    let mut s = Mersenne31::new(reduce_m31_u32(init_state));
    let mut a = Mersenne31::new(reduce_m31_u32(init_acc));
    let (s0, a0) = (s, a);
    for row in 0..rows {
        values.push(s);
        values.push(a);
        if row + 1 < rows {
            let next_s = s * s * s + a + Mersenne31::ONE;
            let next_a = a + s + Mersenne31::ONE;
            s = next_s;
            a = next_a;
        }
    }
    Ok((TraceRows::new(values, 2), [s0, a0, s, a]))
}

/// Proves an `M31` state-transition trace using Plonky3 `p3-uni-stark` + `p3-fri` + `p3-circle`.
pub fn prove_m31_transition(
    init_state: u32,
    init_acc: u32,
    rows: usize,
) -> Result<(Proof<M31StarkConfig>, [M31Val; 4]), PouwError> {
    let (trace, public_values) = build_m31_transition_trace(init_state, init_acc, rows)?;
    let config = make_m31_circle_stark_config();
    let proof = prove(&config, &M31StateTransitionAir, trace, &public_values)
        .map_err(|_| PouwError::InvalidStarkProof)?;
    Ok((proof, public_values))
}

/// Verifies an `M31` state-transition Circle STARK proof against its public inputs/outputs.
pub fn verify_m31_transition(
    proof: &Proof<M31StarkConfig>,
    public_values: &[M31Val; 4],
) -> Result<(), PouwError> {
    let config = make_m31_circle_stark_config();
    verify(&config, &M31StateTransitionAir, proof, public_values)
        .map_err(|_| PouwError::InvalidStarkProof)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_stark_m31_transition_verifies_and_rejects_tampers() {
        assert_eq!(prove_m31_transition(3, 5, 3).err(), Some(PouwError::InvalidDimensions));
        assert_eq!(prove_m31_transition(3, 5, 6).err(), Some(PouwError::InvalidDimensions));

        let (mut proof, mut pis) = prove_m31_transition(3, 5, 16).expect("prove 16 rows");
        assert!(verify_m31_transition(&proof, &pis).is_ok());

        let orig_final = pis[2];
        pis[2] = orig_final + Mersenne31::ONE;
        assert_eq!(verify_m31_transition(&proof, &pis), Err(PouwError::InvalidStarkProof));
        pis[2] = orig_final;

        proof.opened_values.trace_local[0] += M31Challenge::ONE;
        assert_eq!(verify_m31_transition(&proof, &pis), Err(PouwError::InvalidStarkProof));
    }
}
