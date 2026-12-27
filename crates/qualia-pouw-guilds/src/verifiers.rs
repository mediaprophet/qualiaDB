// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Canonical `#![no_std]` zero-heap PoUW verifier primitives (`V1`–`V4`).
//! `V1`/`V2` delegate to hardened `qualia-pouw`, `V3` unifies `BIO-A`/`BIO-B` directly through
//! `qualia-bio-pouw` plus unbiased generic QUBO SLS, and `V4` delegates to `crate::lrat`.

use qualia_bio_pouw::{
    anneal_accept_threshold, verify_grid_docking_witness, verify_qubo_sls_witness, AdmittedBioJob,
    BioDiscoveryWitness, GridView, LigandAtomQ16, LigandPoseQ16, QuboConstraintSpec,
    QuboSlsScratch, TorsionBond,
};
use qualia_vault::ct_eq_32;
use shake::digest::{ExtendableOutput, Update, XofReader};
use shake::Shake256;

pub use crate::lrat::{
    compute_lrat_proof_commitment, parse_lrat_text_into, verify_v4_lrat_proof_check, LratClause,
    LratClauseSlot, LratProofStep, ParsedLratStep,
};
use crate::GuildError;

pub const MAX_SLS_STEPS: u32 = 65_536;
pub const MIN_SLS_STEPS: u32 = qualia_bio_pouw::MIN_BIO_WALK_STEPS;
pub const SLS_TRANSCRIPT_SAMPLE_INTERVAL: u32 = 64;
const V3_SLS_DOMAIN: &[u8] = b"qualia-pouw-guilds/v3-sls/v2\0";

/// Epoch-salted generic integer QUBO SLS trajectory specification for `V3::GenericQubo`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SlsWalkSpec {
    pub epoch_dag_root: [u8; 32],
    pub prev_pouw_hash: [u8; 32],
    pub precommitted_worker_id: [u8; 32],
    pub job_id: [u8; 32],
    pub trial_nonce: u64,
    pub num_vars: u16,
    pub walk_steps: u32,
    pub expected_energy_i32: i32,
    pub expected_transcript_blake3: [u8; 32],
}

/// Tagged-dispatch `V3` challenge unifying `BIO-A`, `BIO-B`, and generic QUBO SLS verification.
pub enum V3SlsChallenge<'a> {
    BioA {
        admitted: &'a AdmittedBioJob,
        witness: &'a BioDiscoveryWitness,
        dag_root: &'a [u8; 32],
        prev_pouw_hash: &'a [u8; 32],
        self_e: &'a [i32],
        pair_e: &'a [i16],
        n_vars: usize,
        spec: &'a QuboConstraintSpec<'a>,
        assign: &'a [u8],
        asert_target: &'a [u8; 32],
    },
    BioB {
        admitted: &'a AdmittedBioJob,
        witness: &'a BioDiscoveryWitness,
        pose: &'a LigandPoseQ16,
        dag_root: &'a [u8; 32],
        prev_pouw_hash: &'a [u8; 32],
        grid: &'a GridView<'a>,
        atoms: &'a [LigandAtomQ16],
        bonds: &'a [TorsionBond],
        asert_target: &'a [u8; 32],
    },
    GenericQubo {
        spec: &'a SlsWalkSpec,
        linear_i32: &'a [i32],
        quad_i16: &'a [i16],
        claimed_state: &'a [u8],
    },
}

/// `V1`: Verifies hardened multi-query `qualia-pouw` `BLAKE3`/`M31` FRI proof with leaf openings.
#[inline]
pub fn verify_v1_fri_stark(
    proof: &qualia_pouw::StarkSignatureFoldProof,
    queries: &[qualia_pouw::FriQueryWitness; qualia_pouw::FRI_NUM_QUERIES],
) -> Result<(), GuildError> {
    qualia_pouw::verify_fri_multi_query(proof, queries).map_err(|_| GuildError::V1FriStarkFailed)
}

/// `V2`: Verifies an epoch-blinded `M31` GEMM product via `qualia-pouw` Freivalds projection.
#[allow(clippy::too_many_arguments)]
#[inline]
pub fn verify_v2_m31_freivalds(
    a: &[u32], b: &[u32], c_blind: &[u32], u: &[u32], v: &[u32],
    dim: usize, epoch_seed: &[u8; 32], transcript_root: &[u8; 32],
    scratch_r: &mut [u32], scratch_br: &mut [u32], scratch_vr: &mut [u32], scratch_cr: &mut [u32],
) -> Result<(), GuildError> {
    qualia_pouw::verify_freivalds_m31(
        a, b, c_blind, u, v, dim, epoch_seed, transcript_root,
        scratch_r, scratch_br, scratch_vr, scratch_cr,
    )
    .map_err(|_| GuildError::V2FreivaldsFailed)
}

/// Unbiased rejection sampling in `[0, upper)` from a `SHAKE-256` XOF stream.
fn sample_index_unbiased(xof: &mut impl XofReader, upper: usize) -> usize {
    let bound = upper as u64;
    let limit = u64::MAX - (u64::MAX % bound);
    let mut buf = [0u8; 8];
    loop {
        xof.read(&mut buf);
        let v = u64::from_le_bytes(buf);
        if v < limit {
            return (v % bound) as usize;
        }
    }
}

fn validate_qubo_table(n: usize, linear_i32: &[i32], quad_i16: &[i16]) -> Result<(), GuildError> {
    let expected = n.checked_mul(n).ok_or(GuildError::V3SlsInvalidSpec)?;
    if n == 0 || n > qualia_bio_pouw::MAX_QUBO_VARS || linear_i32.len() != n || quad_i16.len() != expected {
        return Err(GuildError::V3SlsInvalidSpec);
    }
    for i in 0..n {
        if quad_i16[i * n + i] != 0 { return Err(GuildError::V3SlsInvalidSpec); }
        for j in (i + 1)..n {
            if quad_i16[i * n + j] != quad_i16[j * n + i] {
                return Err(GuildError::V3SlsInvalidSpec);
            }
        }
    }
    Ok(())
}

/// Evaluates `sum_i linear[i]*x_i + sum_{i<j} quad[i,j]*x_i*x_j` via checked `i64` arithmetic.
pub fn eval_qubo_energy(state: &[u8], linear_i32: &[i32], quad_i16: &[i16]) -> Result<i64, GuildError> {
    let n = state.len();
    validate_qubo_table(n, linear_i32, quad_i16)?;
    let mut energy = 0i64;
    for i in 0..n {
        if state[i] > 1 { return Err(GuildError::V3SlsStateMismatch); }
        if state[i] == 1 {
            energy = energy.checked_add(linear_i32[i] as i64).ok_or(GuildError::ArithmeticOverflow)?;
            let row = i * n;
            for j in (i + 1)..n {
                if state[j] == 1 {
                    energy = energy.checked_add(quad_i16[row + j] as i64).ok_or(GuildError::ArithmeticOverflow)?;
                }
            }
        }
    }
    Ok(energy)
}

fn flip_delta(state: &[u8], n: usize, idx: usize, lin: &[i32], quad: &[i16]) -> Result<i64, GuildError> {
    let (mut local, row) = (lin[idx] as i64, idx * n);
    for j in 0..n {
        if j != idx && state[j] == 1 {
            local = local.checked_add(quad[row + j] as i64).ok_or(GuildError::ArithmeticOverflow)?;
        }
    }
    if state[idx] == 0 { Ok(local) } else { local.checked_neg().ok_or(GuildError::ArithmeticOverflow) }
}

/// Executes an unbiased epoch-salted `SHAKE-256` generic integer SLS walk into `state_out`.
pub fn run_v3_int_sls_walk(
    spec: &SlsWalkSpec, linear_i32: &[i32], quad_i16: &[i16], state_out: &mut [u8],
) -> Result<(i32, [u8; 32]), GuildError> {
    let n = spec.num_vars as usize;
    if spec.walk_steps < MIN_SLS_STEPS || spec.walk_steps > MAX_SLS_STEPS || state_out.len() != n {
        return Err(GuildError::V3SlsInvalidSpec);
    }
    validate_qubo_table(n, linear_i32, quad_i16)?;
    let mut shake = Shake256::default();
    shake.update(V3_SLS_DOMAIN);
    for s in [
        spec.epoch_dag_root.as_slice(), &spec.prev_pouw_hash, &spec.precommitted_worker_id,
        &spec.job_id, &spec.trial_nonce.to_le_bytes(), &spec.num_vars.to_le_bytes(), &spec.walk_steps.to_le_bytes(),
    ] { shake.update(s); }
    let mut xof = shake.finalize_xof();
    xof.read(state_out);
    for bit in state_out.iter_mut() { *bit &= 1; }

    let mut energy = eval_qubo_energy(state_out, linear_i32, quad_i16)?;
    let mut transcript = blake3::Hasher::new();
    transcript.update(V3_SLS_DOMAIN);
    transcript.update(&spec.job_id);
    transcript.update(&spec.trial_nonce.to_le_bytes());

    let mut roll_buf = [0u8; 4];
    for step in 0..spec.walk_steps {
        let idx = sample_index_unbiased(&mut xof, n);
        xof.read(&mut roll_buf);
        let draw = u32::from_le_bytes(roll_buf) & 0xFFFF;
        let delta = flip_delta(state_out, n, idx, linear_i32, quad_i16)?;
        if delta <= 0 || draw < anneal_accept_threshold(delta, step, spec.walk_steps) {
            state_out[idx] ^= 1;
            energy = energy.checked_add(delta).ok_or(GuildError::ArithmeticOverflow)?;
        }
        if (step + 1) % SLS_TRANSCRIPT_SAMPLE_INTERVAL == 0 || step + 1 == spec.walk_steps {
            transcript.update(&step.to_le_bytes());
            transcript.update(&energy.to_le_bytes());
            transcript.update(state_out);
        }
    }
    let rechecked = eval_qubo_energy(state_out, linear_i32, quad_i16)?;
    if rechecked != energy { return Err(GuildError::V3SlsEnergyMismatch); }
    Ok((i32::try_from(rechecked).map_err(|_| GuildError::V3SlsEnergyMismatch)?, *transcript.finalize().as_bytes()))
}

/// `V3`: Unified tagged verifier dispatching `BIO-A`, `BIO-B`, and generic QUBO SLS through `qualia-bio-pouw`.
pub fn verify_v3_int_sls_trajectory(
    challenge: &V3SlsChallenge<'_>,
    scratch: &mut QuboSlsScratch<'_>,
    replayed_out: &mut [u8],
) -> Result<(), GuildError> {
    match challenge {
        V3SlsChallenge::BioA { admitted, witness, dag_root, prev_pouw_hash, self_e, pair_e, n_vars, spec, assign, asert_target } => {
            verify_qubo_sls_witness(admitted, witness, dag_root, prev_pouw_hash, self_e, pair_e, *n_vars, spec, scratch, replayed_out, assign, asert_target)
                .map_err(|_| GuildError::V3SlsTranscriptMismatch)
        }
        V3SlsChallenge::BioB { admitted, witness, pose, dag_root, prev_pouw_hash, grid, atoms, bonds, asert_target } => {
            verify_grid_docking_witness(admitted, witness, pose, dag_root, prev_pouw_hash, grid, atoms, bonds, asert_target)
                .map_err(|_| GuildError::V3SlsTranscriptMismatch)
        }
        V3SlsChallenge::GenericQubo { spec, linear_i32, quad_i16, claimed_state } => {
            let n = spec.num_vars as usize;
            if n == 0 || claimed_state.len() != n || replayed_out.len() < n { return Err(GuildError::V3SlsInvalidSpec); }
            let (energy_i32, tr) = run_v3_int_sls_walk(spec, linear_i32, quad_i16, &mut replayed_out[..n])?;
            if energy_i32 != spec.expected_energy_i32 { return Err(GuildError::V3SlsEnergyMismatch); }
            if !ct_eq_32(&tr, &spec.expected_transcript_blake3) { return Err(GuildError::V3SlsTranscriptMismatch); }
            if replayed_out[..n] != claimed_state[..n] { return Err(GuildError::V3SlsStateMismatch); }
            Ok(())
        }
    }
}
