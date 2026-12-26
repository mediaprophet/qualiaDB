// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Kernel `BIO-A`: deterministic integer pairwise QUBO + Ofelimos `SHAKE-256` SLS solver
//! covering `BIO-A1` (rotamer GMEC packing) and `BIO-A2` (RNA Turner 2004 stem-conflict folding).

use qualia_vault::ct_eq_32;
use shake::digest::{ExtendableOutput, Update};
use shake::Shake256;

use crate::{
    anneal_accept_threshold, derive_epoch_challenge_seed, ticket_meets_target, BioDiscoveryWitness,
    BioError, BioKernelClass, BioPouwJobDescriptor, XofRng, MAX_BIO_WORKING_SET_BYTES,
    MAX_INLINE_WITNESS_BYTES, WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT, WITNESS_FLAG_QUORUM_TICKET_WON,
};

/// Maximum binary variable count supported without heap allocation (`p=96, m=12 -> 1,152`).
pub const MAX_QUBO_VARS: usize = 1_152;
/// Standard canonical `BIO-A` step budget per trial walk.
pub const DEFAULT_BIO_A_WALK_STEPS: u32 = 16_384;
/// Upper safety ceiling on `BIO-A` walk steps per trial.
pub const MAX_QUBO_WALK_STEPS: u32 = 65_536;
const CANDIDATE_EVALS: usize = 8;
const TRANSCRIPT_FOLD_STRIDE: u32 = 64;
const NO_FLIP_SENTINEL: u32 = u32::MAX;

#[inline]
fn is_bio_a_class(raw: u8) -> bool {
    raw == BioKernelClass::RotamerGmecQuboSls.as_u8()
        || raw == BioKernelClass::RnaPseudoknotQuboSls.as_u8()
}

fn validate_qubo_table(self_e: &[i32], pair_e: &[i16], n_vars: usize) -> Result<(), BioError> {
    if n_vars == 0 || n_vars > MAX_QUBO_VARS || n_vars > MAX_INLINE_WITNESS_BYTES {
        return Err(BioError::InvalidDimensions);
    }
    let expected = n_vars.checked_mul(n_vars).ok_or(BioError::ArithmeticOverflow)?;
    if self_e.len() != n_vars || pair_e.len() != expected {
        return Err(BioError::InvalidDimensions);
    }
    let bytes = n_vars.checked_mul(4)
        .and_then(|s| expected.checked_mul(2).and_then(|p| s.checked_add(p)))
        .ok_or(BioError::ArithmeticOverflow)?;
    if bytes > MAX_BIO_WORKING_SET_BYTES as usize {
        return Err(BioError::WorkingSetExceeded);
    }
    for i in 0..n_vars {
        let row = i * n_vars;
        if pair_e[row + i] != 0 {
            return Err(BioError::InvalidQuboTable);
        }
        for j in (i + 1)..n_vars {
            if pair_e[row + j] != pair_e[j * n_vars + i] {
                return Err(BioError::InvalidQuboTable);
            }
        }
    }
    Ok(())
}

fn ct_eq_slice(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() { return false; }
    let mut diff = 0u8;
    for i in 0..a.len() { diff |= core::hint::black_box(a[i] ^ b[i]); }
    core::hint::black_box(diff) == 0
}

fn conformation_digest(job_id: &[u8; 32], n_vars: usize, assign: &[u8]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-bio-pouw/bio-a-conformation/v1\0");
    h.update(job_id);
    h.update(&(n_vars as u32).to_le_bytes());
    h.update(assign);
    *h.finalize().as_bytes()
}

/// Evaluates exact integer QUBO energy `sum_i x_i * self_e[i] + sum_{i < j} x_i * x_j * pair_e[i, j]`.
pub fn evaluate_qubo_energy(
    self_e: &[i32],
    pair_e: &[i16],
    n_vars: usize,
    assign: &[u8],
) -> Result<i32, BioError> {
    validate_qubo_table(self_e, pair_e, n_vars)?;
    if assign.len() != n_vars { return Err(BioError::InvalidDimensions); }
    for &b in assign {
        if b > 1 { return Err(BioError::InvalidAssignment); }
    }
    let mut total: i64 = 0;
    for i in 0..n_vars {
        if assign[i] == 1 {
            total = total.checked_add(i64::from(self_e[i])).ok_or(BioError::ArithmeticOverflow)?;
            let row = i * n_vars;
            for j in (i + 1)..n_vars {
                if assign[j] == 1 {
                    total = total.checked_add(i64::from(pair_e[row + j])).ok_or(BioError::ArithmeticOverflow)?;
                }
            }
        }
    }
    i32::try_from(total).map_err(|_| BioError::ArithmeticOverflow)
}

fn init_local_fields(
    self_e: &[i32],
    pair_e: &[i16],
    n_vars: usize,
    assign: &[u8],
    h_out: &mut [i64; MAX_QUBO_VARS],
) -> Result<i64, BioError> {
    for i in 0..n_vars { h_out[i] = i64::from(self_e[i]); }
    let mut energy: i64 = 0;
    for i in 0..n_vars {
        if assign[i] == 1 {
            energy = energy.checked_add(i64::from(self_e[i])).ok_or(BioError::ArithmeticOverflow)?;
            let row = i * n_vars;
            for j in 0..n_vars {
                h_out[j] += i64::from(pair_e[row + j]);
                if j > i && assign[j] == 1 {
                    energy = energy.checked_add(i64::from(pair_e[row + j])).ok_or(BioError::ArithmeticOverflow)?;
                }
            }
        }
    }
    Ok(energy)
}

/// Runs a deterministic `SHAKE-256`-seeded Ofelimos Tabu/SA SLS walk for `BIO-A1` or `BIO-A2`.
#[allow(clippy::too_many_arguments)]
pub fn run_ofelimos_qubo_sls(
    job: &BioPouwJobDescriptor,
    dag_root: &[u8; 32],
    prev_pouw_hash: &[u8; 32],
    worker_id: &[u8; 32],
    trial_nonce: u64,
    self_e: &[i32],
    pair_e: &[i16],
    n_vars: usize,
    assign_out: &mut [u8],
    asert_target: &[u8; 32],
) -> Result<BioDiscoveryWitness, BioError> {
    if !is_bio_a_class(job.bio_kernel_class) { return Err(BioError::UnsupportedKernelClass); }
    if job.working_set_bytes == 0 || job.working_set_bytes > MAX_BIO_WORKING_SET_BYTES {
        return Err(BioError::WorkingSetExceeded);
    }
    if job.walk_steps_per_trial == 0 || job.walk_steps_per_trial > MAX_QUBO_WALK_STEPS {
        return Err(BioError::InvalidWalkSteps);
    }
    validate_qubo_table(self_e, pair_e, n_vars)?;
    if assign_out.len() != n_vars { return Err(BioError::InvalidDimensions); }

    let mut shake = Shake256::default();
    shake.update(b"qualia-bio-pouw/bio-a-sls/v1\0");
    shake.update(dag_root);
    shake.update(prev_pouw_hash);
    shake.update(worker_id);
    shake.update(&job.job_id);
    shake.update(&[job.bio_kernel_class]);
    shake.update(&trial_nonce.to_le_bytes());
    let mut rng = XofRng::new(shake.finalize_xof());

    let mut assign = [0u8; MAX_QUBO_VARS];
    let mut best_assign = [0u8; MAX_QUBO_VARS];
    let mut local_h = [0i64; MAX_QUBO_VARS];
    let mut tabu_until = [0u32; MAX_QUBO_VARS];
    for bit in assign.iter_mut().take(n_vars) { *bit = rng.next_u8() & 1; }

    let mut energy = init_local_fields(self_e, pair_e, n_vars, &assign[..n_vars], &mut local_h)?;
    let mut best_energy = energy;
    best_assign[..n_vars].copy_from_slice(&assign[..n_vars]);

    let steps = job.walk_steps_per_trial;
    let tabu_tenure = (n_vars / 8).clamp(4, 32) as u32;
    let mut transcript = blake3::Hasher::new();
    transcript.update(b"qualia-bio-pouw/bio-a-transcript/v1\0");
    transcript.update(&job.job_id);
    transcript.update(worker_id);
    transcript.update(dag_root);
    transcript.update(prev_pouw_hash);
    transcript.update(&[job.bio_kernel_class]);
    transcript.update(&trial_nonce.to_le_bytes());
    transcript.update(&steps.to_le_bytes());
    transcript.update(&(n_vars as u32).to_le_bytes());
    transcript.update(&energy.to_le_bytes());

    for step in 0..steps {
        let (mut chosen, mut chosen_delta) = (NO_FLIP_SENTINEL, i64::MAX);
        let (mut fallback, mut fallback_delta) = (0usize, i64::MAX);
        for _ in 0..CANDIDATE_EVALS {
            let idx = rng.next_bounded(n_vars);
            let delta = if assign[idx] == 0 { local_h[idx] } else { -local_h[idx] };
            let cand_e = energy.saturating_add(delta);
            if delta < fallback_delta { fallback = idx; fallback_delta = delta; }
            if (tabu_until[idx] <= step || cand_e < best_energy) && delta < chosen_delta {
                chosen = idx as u32;
                chosen_delta = delta;
            }
        }
        if chosen == NO_FLIP_SENTINEL { chosen = fallback as u32; chosen_delta = fallback_delta; }
        let draw = rng.next_u32() & 0xFFFF;
        let next_e = energy.checked_add(chosen_delta).ok_or(BioError::ArithmeticOverflow)?;
        let accepted = chosen_delta <= 0 || next_e < best_energy || draw < anneal_accept_threshold(step, steps);
        let mut flipped = NO_FLIP_SENTINEL;
        if accepted {
            let k = chosen as usize;
            let row = k * n_vars;
            if assign[k] == 0 {
                assign[k] = 1;
                for j in 0..n_vars { local_h[j] += i64::from(pair_e[row + j]); }
            } else {
                assign[k] = 0;
                for j in 0..n_vars { local_h[j] -= i64::from(pair_e[row + j]); }
            }
            energy = next_e;
            tabu_until[k] = step.saturating_add(1 + tabu_tenure);
            flipped = chosen;
            if energy < best_energy {
                best_energy = energy;
                best_assign[..n_vars].copy_from_slice(&assign[..n_vars]);
            }
        }
        if (step + 1) % TRANSCRIPT_FOLD_STRIDE == 0 || step + 1 == steps {
            transcript.update(&step.to_le_bytes());
            transcript.update(&energy.to_le_bytes());
            transcript.update(&best_energy.to_le_bytes());
            transcript.update(&flipped.to_le_bytes());
        }
    }

    let walk_transcript_blake3 = *transcript.finalize().as_bytes();
    let achieved_score = evaluate_qubo_energy(self_e, pair_e, n_vars, &best_assign[..n_vars])?;
    if i64::from(achieved_score) != best_energy { return Err(BioError::WitnessMismatch); }
    assign_out.copy_from_slice(&best_assign[..n_vars]);

    let mut discovery_flags = 0u16;
    if ticket_meets_target(&walk_transcript_blake3, asert_target) {
        discovery_flags |= WITNESS_FLAG_QUORUM_TICKET_WON;
    }
    if achieved_score < job.record_objective_score_i32 {
        discovery_flags |= WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT;
    }
    Ok(BioDiscoveryWitness {
        job_id: job.job_id,
        worker_commitment_id: *worker_id,
        epoch_challenge_seed: derive_epoch_challenge_seed(dag_root, prev_pouw_hash),
        winning_trial_nonce: trial_nonce,
        achieved_objective_score_i32: achieved_score,
        pose_or_rotamer_byte_len: u16::try_from(n_vars).map_err(|_| BioError::InvalidDimensions)?,
        discovery_flags,
        conformation_witness_blake3: conformation_digest(&job.job_id, n_vars, assign_out),
        walk_transcript_blake3,
    })
}

/// Replays the exact `SHAKE-256` SLS walk and directly verifies transcript, energy, and decoupled flags.
#[allow(clippy::too_many_arguments)]
pub fn verify_qubo_sls_witness(
    job: &BioPouwJobDescriptor,
    witness: &BioDiscoveryWitness,
    dag_root: &[u8; 32],
    prev_pouw_hash: &[u8; 32],
    self_e: &[i32],
    pair_e: &[i16],
    n_vars: usize,
    assign: &[u8],
    asert_target: &[u8; 32],
) -> Result<(), BioError> {
    if !ct_eq_32(&job.job_id, &witness.job_id) { return Err(BioError::JobIdMismatch); }
    let known = WITNESS_FLAG_QUORUM_TICKET_WON | WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT;
    if (witness.discovery_flags & !known) != 0 { return Err(BioError::InvalidDiscoveryFlags); }
    if usize::from(witness.pose_or_rotamer_byte_len) != n_vars
        || assign.len() != n_vars
        || n_vars > MAX_QUBO_VARS
    {
        return Err(BioError::InvalidDimensions);
    }
    if evaluate_qubo_energy(self_e, pair_e, n_vars, assign)? != witness.achieved_objective_score_i32 {
        return Err(BioError::WitnessMismatch);
    }
    let mut replayed_assign = [0u8; MAX_QUBO_VARS];
    let replayed = run_ofelimos_qubo_sls(
        job, dag_root, prev_pouw_hash, &witness.worker_commitment_id, witness.winning_trial_nonce,
        self_e, pair_e, n_vars, &mut replayed_assign[..n_vars], asert_target,
    )?;
    if !ct_eq_32(&replayed.epoch_challenge_seed, &witness.epoch_challenge_seed)
        || !ct_eq_32(&replayed.walk_transcript_blake3, &witness.walk_transcript_blake3)
        || !ct_eq_32(&replayed.conformation_witness_blake3, &witness.conformation_witness_blake3)
        || !ct_eq_slice(&replayed_assign[..n_vars], assign)
        || replayed.achieved_objective_score_i32 != witness.achieved_objective_score_i32
        || replayed.discovery_flags != witness.discovery_flags
    {
        return Err(BioError::WitnessMismatch);
    }
    Ok(())
}
