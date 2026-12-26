// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Canonical `#![no_std]` zero-heap PoUW verifier primitives (`V1`–`V4`).
//! All chartered guilds map onto these four primitives to prevent consensus binary bloat.

use qualia_vault::ct_eq_32;
use shake::digest::{ExtendableOutput, Update, XofReader};
use shake::Shake256;

use crate::GuildError;

pub const MAX_SLS_VARS: usize = 256;
pub const MAX_SLS_STEPS: u32 = 65_536;
pub const SLS_TRANSCRIPT_SAMPLE_INTERVAL: u32 = 64;
pub const MAX_LRAT_VARS: usize = 256;
pub const MAX_LRAT_CLAUSES: usize = 512;

const V3_SLS_DOMAIN: &[u8] = b"qualia-pouw-guilds/v3-sls/v1\0";

/// Epoch-salted integer QUBO / grid / ensemble SLS trajectory specification for `V3`.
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

/// Clause with its 1-based `LRAT` clause identifier.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LratClause<'a> {
    pub id: u32,
    pub literals: &'a [i32],
}

/// Single `LRAT` Reverse-Unit-Propagation derivation step and optional deletions.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LratProofStep<'a> {
    pub clause: LratClause<'a>,
    pub antecedents: &'a [u32],
    pub delete_ids: &'a [u32],
}

/// `V1`: Verifies a `qualia-pouw` `BLAKE3`/`M31` FRI `zk-STARK` signature-fold spot-check.
#[inline]
pub fn verify_v1_fri_stark(
    proof: &qualia_pouw::StarkSignatureFoldProof,
    queries: &[qualia_pouw::FriRoundQuery; qualia_pouw::FRI_ROUNDS],
) -> Result<(), GuildError> {
    qualia_pouw::verify_fri_spot_check(proof, queries).map_err(|_| GuildError::V1FriStarkFailed)
}

/// `V2`: Verifies a blinded `M31` GEMM product via `qualia-pouw` Freivalds projection.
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

fn validate_qubo_table(n: usize, linear_i32: &[i32], quad_i16: &[i16]) -> Result<(), GuildError> {
    let expected_quad = n.checked_mul(n).ok_or(GuildError::V3SlsInvalidSpec)?;
    if n == 0 || n > MAX_SLS_VARS || linear_i32.len() != n || quad_i16.len() != expected_quad {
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

/// Evaluates `sum_i linear[i]*x_i + sum_{i<j} quad[i,j]*x_i*x_j` using checked `i64` arithmetic.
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

/// Executes an epoch-salted `SHAKE-256` integer SLS walk, writing final bits to `state_out`.
/// Returns `(final_energy_i32, walk_transcript_blake3)`.
pub fn run_v3_int_sls_walk(
    spec: &SlsWalkSpec, linear_i32: &[i32], quad_i16: &[i16], state_out: &mut [u8],
) -> Result<(i32, [u8; 32]), GuildError> {
    let n = spec.num_vars as usize;
    if spec.walk_steps == 0 || spec.walk_steps > MAX_SLS_STEPS || state_out.len() != n {
        return Err(GuildError::V3SlsInvalidSpec);
    }
    validate_qubo_table(n, linear_i32, quad_i16)?;

    let mut shake = Shake256::default();
    shake.update(V3_SLS_DOMAIN);
    shake.update(&spec.epoch_dag_root);
    shake.update(&spec.prev_pouw_hash);
    shake.update(&spec.precommitted_worker_id);
    shake.update(&spec.job_id);
    shake.update(&spec.trial_nonce.to_le_bytes());
    shake.update(&spec.num_vars.to_le_bytes());
    shake.update(&spec.walk_steps.to_le_bytes());
    let mut xof = shake.finalize_xof();

    xof.read(state_out);
    for bit in state_out.iter_mut() { *bit &= 1; }

    let mut energy = eval_qubo_energy(state_out, linear_i32, quad_i16)?;
    let mut transcript = blake3::Hasher::new();
    transcript.update(V3_SLS_DOMAIN);
    transcript.update(&spec.job_id);
    transcript.update(&spec.trial_nonce.to_le_bytes());

    let steps_u64 = spec.walk_steps as u64;
    let mut draw = [0u8; 6];
    for step in 0..spec.walk_steps {
        xof.read(&mut draw);
        let idx = (u32::from_le_bytes([draw[0], draw[1], draw[2], draw[3]]) as usize) % n;
        let accept_roll = u16::from_le_bytes([draw[4], draw[5]]);
        let delta = flip_delta(state_out, n, idx, linear_i32, quad_i16)?;
        let temp_thresh = (((spec.walk_steps - step) as u64) * 16_384 / steps_u64) as u16;
        if delta <= 0 || accept_roll < temp_thresh {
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
    let final_i32 = i32::try_from(rechecked).map_err(|_| GuildError::V3SlsEnergyMismatch)?;
    Ok((final_i32, *transcript.finalize().as_bytes()))
}

/// `V3`: Replays a generic epoch-salted integer SLS walk and verifies state, energy, and transcript.
pub fn verify_v3_int_sls_trajectory(
    spec: &SlsWalkSpec, linear_i32: &[i32], quad_i16: &[i16], claimed_state: &[u8],
) -> Result<(), GuildError> {
    let n = spec.num_vars as usize;
    if n == 0 || n > MAX_SLS_VARS || claimed_state.len() != n {
        return Err(GuildError::V3SlsInvalidSpec);
    }
    let mut replay_state = [0u8; MAX_SLS_VARS];
    let (energy_i32, transcript_root) =
        run_v3_int_sls_walk(spec, linear_i32, quad_i16, &mut replay_state[..n])?;
    if energy_i32 != spec.expected_energy_i32 { return Err(GuildError::V3SlsEnergyMismatch); }
    if !ct_eq_32(&transcript_root, &spec.expected_transcript_blake3) {
        return Err(GuildError::V3SlsTranscriptMismatch);
    }
    if replay_state[..n] != claimed_state[..n] { return Err(GuildError::V3SlsStateMismatch); }
    Ok(())
}

#[inline]
fn validate_lrat_lit(lit: i32) -> Result<usize, GuildError> {
    if lit == 0 || lit == i32::MIN { return Err(GuildError::V4LratInvalidClause); }
    let var = lit.unsigned_abs() as usize;
    if var > MAX_LRAT_VARS { return Err(GuildError::V4LratCapacityExceeded); }
    Ok(var)
}

#[inline]
fn lit_val(assign: &[i8; MAX_LRAT_VARS + 1], lit: i32) -> i8 {
    let v = assign[lit.unsigned_abs() as usize];
    if lit > 0 { v } else { -v }
}

#[inline]
fn undo_trail(assign: &mut [i8; MAX_LRAT_VARS + 1], trail: &[u32], len: &mut usize) {
    while *len > 0 { *len -= 1; assign[trail[*len] as usize] = 0; }
}

/// `V4`: Zero-heap linear-pass `LRAT` Reverse-Unit-Propagation (RUP) proof checker.
/// Loads `formula[k]` at 1-based ID `k + 1`, checks every derived clause against its ordered
/// active antecedents, tombstones deletions without ID reuse, and requires final empty clause `[]`.
pub fn verify_v4_lrat_proof_check(formula: &[&[i32]], steps: &[LratProofStep<'_>]) -> Result<(), GuildError> {
    if formula.is_empty() { return Err(GuildError::V4LratInvalidFormula); }
    if formula.len() > MAX_LRAT_CLAUSES { return Err(GuildError::V4LratCapacityExceeded); }
    if steps.is_empty() { return Err(GuildError::V4LratMissingEmptyClause); }

    let mut clauses: [Option<&[i32]>; MAX_LRAT_CLAUSES + 1] = [None; MAX_LRAT_CLAUSES + 1];
    let mut used = [false; MAX_LRAT_CLAUSES + 1];
    for (idx, &lits) in formula.iter().enumerate() {
        for &lit in lits { validate_lrat_lit(lit)?; }
        clauses[idx + 1] = Some(lits);
        used[idx + 1] = true;
    }

    let mut assign = [0i8; MAX_LRAT_VARS + 1];
    let mut trail = [0u32; MAX_LRAT_VARS];
    let mut trail_len = 0usize;

    for step in steps {
        let cid = step.clause.id as usize;
        if cid == 0 || cid > MAX_LRAT_CLAUSES { return Err(GuildError::V4LratCapacityExceeded); }
        if used[cid] { return Err(GuildError::V4LratInvalidClause); }
        for &lit in step.clause.literals {
            let var = validate_lrat_lit(lit).inspect_err(|_| undo_trail(&mut assign, &trail, &mut trail_len))?;
            let cur = lit_val(&assign, lit);
            if cur == 1 {
                undo_trail(&mut assign, &trail, &mut trail_len);
                return Err(GuildError::V4LratUnsoundStep);
            }
            if cur == 0 {
                assign[var] = if lit > 0 { -1 } else { 1 };
                trail[trail_len] = var as u32;
                trail_len += 1;
            }
        }

        let mut conflict = false;
        for (ant_idx, &ant_id) in step.antecedents.iter().enumerate() {
            let aid = ant_id as usize;
            let Some(ant_lits) = (aid > 0 && aid <= MAX_LRAT_CLAUSES).then(|| clauses[aid]).flatten() else {
                undo_trail(&mut assign, &trail, &mut trail_len);
                return Err(GuildError::V4LratInvalidAntecedent);
            };
            let (mut unassigned, mut last_lit, mut satisfied) = (0u8, 0i32, false);
            for &lit in ant_lits {
                match lit_val(&assign, lit) {
                    1 => { satisfied = true; break; }
                    0 if lit != last_lit => {
                        if lit == -last_lit { satisfied = true; break; }
                        unassigned = unassigned.saturating_add(1);
                        last_lit = lit;
                        if unassigned > 1 { break; }
                    }
                    _ => {}
                }
            }
            if satisfied || unassigned > 1 {
                undo_trail(&mut assign, &trail, &mut trail_len);
                return Err(GuildError::V4LratUnsoundStep);
            }
            if unassigned == 0 {
                if ant_idx + 1 != step.antecedents.len() {
                    undo_trail(&mut assign, &trail, &mut trail_len);
                    return Err(GuildError::V4LratUnsoundStep);
                }
                conflict = true;
                break;
            }
            let var = last_lit.unsigned_abs() as usize;
            assign[var] = if last_lit > 0 { 1 } else { -1 };
            trail[trail_len] = var as u32;
            trail_len += 1;
        }

        undo_trail(&mut assign, &trail, &mut trail_len);
        if !conflict { return Err(GuildError::V4LratUnsoundStep); }
        clauses[cid] = Some(step.clause.literals);
        used[cid] = true;
        for &del_id in step.delete_ids {
            let did = del_id as usize;
            if did == 0 || did > MAX_LRAT_CLAUSES || clauses[did].is_none() {
                return Err(GuildError::V4LratInvalidAntecedent);
            }
            clauses[did] = None;
        }
    }

    if !steps[steps.len() - 1].clause.literals.is_empty() {
        return Err(GuildError::V4LratMissingEmptyClause);
    }
    Ok(())
}
