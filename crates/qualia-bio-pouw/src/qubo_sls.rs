// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Kernel `BIO-A`: deterministic integer pairwise QUBO + Ofelimos `SHAKE-256` SLS solver
//! covering `BIO-A1` (one-hot rotamer GMEC packing + DEE validity) and `BIO-A2` (RNA stem conflicts),
//! using caller-owned scratch (`< 4 KiB` stack) and `i32` checked local fields.

use ctutils::CtEq;
use qualia_vault::ct_eq_32;
use shake::digest::{ExtendableOutput, Update};
use shake::Shake256;

use crate::{
    anneal_accept_threshold, derive_epoch_challenge_seed, ticket_meets_target, AdmittedBioJob,
    BioDiscoveryWitness, BioError, BioKernelClass, XofRng, MAX_BIO_WORKING_SET_BYTES,
    MAX_INLINE_WITNESS_BYTES, MIN_BIO_WALK_STEPS, WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT,
    WITNESS_FLAG_QUORUM_TICKET_WON,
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

/// Differentiated structural constraints separating `BIO-A1` rotamer packing from `BIO-A2` RNA stems.
#[derive(Copy, Clone, Debug)]
pub enum QuboConstraintSpec<'a> {
    /// `BIO-A1`: each `group_id` selects exactly one rotamer; `dee_eliminated[i] == 1` forbids `x_i = 1`.
    RotamerOneHot { group_ids: &'a [u16], dee_eliminated: &'a [u8] },
    /// `BIO-A2`: conflicting stem pairs `(a, b)` cannot both be active (`x_a == 1 && x_b == 1` forbidden).
    RnaStemConflicts { conflict_pairs: &'a [(u16, u16)] },
}

/// Caller-owned scratch buffers keeping `qubo_sls` stack usage strictly below `4 KiB`.
pub struct QuboSlsScratch<'a> {
    pub assign: &'a mut [u8],
    pub best_assign: &'a mut [u8],
    pub local_h: &'a mut [i32],
    pub tabu_until: &'a mut [u32],
}

/// Computes the canonical `BLAKE3` payload digest binding QUBO tables and constraint structure to `.m64` `0x26`.
pub fn compute_qubo_payload_blake3(
    self_e: &[i32],
    pair_e: &[i16],
    n_vars: usize,
    spec: &QuboConstraintSpec<'_>,
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-bio-pouw/m64-qubo/v2\0");
    h.update(&(n_vars as u32).to_le_bytes());
    for &s in self_e { h.update(&s.to_le_bytes()); }
    for &p in pair_e { h.update(&p.to_le_bytes()); }
    match spec {
        QuboConstraintSpec::RotamerOneHot { group_ids, dee_eliminated } => {
            h.update(&[BioKernelClass::RotamerGmecQuboSls.as_u8()]);
            h.update(&(group_ids.len() as u32).to_le_bytes());
            for &g in *group_ids { h.update(&g.to_le_bytes()); }
            h.update(&(dee_eliminated.len() as u32).to_le_bytes());
            h.update(dee_eliminated);
        }
        QuboConstraintSpec::RnaStemConflicts { conflict_pairs } => {
            h.update(&[BioKernelClass::RnaPseudoknotQuboSls.as_u8()]);
            h.update(&(conflict_pairs.len() as u32).to_le_bytes());
            for &(a, b) in *conflict_pairs {
                h.update(&a.to_le_bytes());
                h.update(&b.to_le_bytes());
            }
        }
    }
    *h.finalize().as_bytes()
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
        if pair_e[row + i] != 0 { return Err(BioError::InvalidQuboTable); }
        for j in (i + 1)..n_vars {
            if pair_e[row + j] != pair_e[j * n_vars + i] { return Err(BioError::InvalidQuboTable); }
        }
    }
    Ok(())
}

/// Validates that `spec` matches `kernel_class` and has well-formed group/DEE or stem-conflict tables.
pub fn validate_qubo_constraint_spec(kernel_class: u8, n_vars: usize, spec: &QuboConstraintSpec<'_>) -> Result<(), BioError> {
    match (BioKernelClass::from_u8(kernel_class), spec) {
        (Some(BioKernelClass::RotamerGmecQuboSls), QuboConstraintSpec::RotamerOneHot { group_ids, dee_eliminated }) => {
            if group_ids.len() != n_vars || dee_eliminated.len() != n_vars { return Err(BioError::InvalidDimensions); }
            for &d in *dee_eliminated {
                if d > 1 { return Err(BioError::InvalidQuboTable); }
            }
            for i in 0..n_vars {
                let g = group_ids[i];
                if (0..i).any(|p| group_ids[p] == g) { continue; }
                let has_live = (i..n_vars).any(|j| group_ids[j] == g && dee_eliminated[j] == 0);
                if !has_live { return Err(BioError::InvalidQuboTable); }
            }
            Ok(())
        }
        (Some(BioKernelClass::RnaPseudoknotQuboSls), QuboConstraintSpec::RnaStemConflicts { conflict_pairs }) => {
            for &(a, b) in *conflict_pairs {
                if usize::from(a) >= n_vars || usize::from(b) >= n_vars || a == b {
                    return Err(BioError::InvalidQuboTable);
                }
            }
            Ok(())
        }
        _ => Err(BioError::UnsupportedKernelClass),
    }
}

/// Checks one-hot + DEE validity (`BIO-A1`) or stem non-conflict (`BIO-A2`) for `assign`.
pub fn check_qubo_assignment_constraints(spec: &QuboConstraintSpec<'_>, n_vars: usize, assign: &[u8]) -> Result<(), BioError> {
    if assign.len() != n_vars { return Err(BioError::InvalidDimensions); }
    if assign.iter().any(|&b| b > 1) { return Err(BioError::InvalidAssignment); }
    match spec {
        QuboConstraintSpec::RotamerOneHot { group_ids, dee_eliminated } => {
            for i in 0..n_vars {
                if dee_eliminated[i] != 0 && assign[i] != 0 { return Err(BioError::ConstraintViolation); }
            }
            for i in 0..n_vars {
                let g = group_ids[i];
                if (0..i).any(|p| group_ids[p] == g) { continue; }
                let ones = (i..n_vars).filter(|&j| group_ids[j] == g && assign[j] == 1).count();
                if ones != 1 { return Err(BioError::ConstraintViolation); }
            }
            Ok(())
        }
        QuboConstraintSpec::RnaStemConflicts { conflict_pairs } => {
            for &(a, b) in *conflict_pairs {
                if assign[usize::from(a)] == 1 && assign[usize::from(b)] == 1 {
                    return Err(BioError::ConstraintViolation);
                }
            }
            Ok(())
        }
    }
}

fn conformation_digest(job_id: &[u8; 32], n_vars: usize, assign: &[u8]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-bio-pouw/bio-a-conformation/v2\0");
    h.update(job_id);
    h.update(&(n_vars as u32).to_le_bytes());
    h.update(assign);
    *h.finalize().as_bytes()
}

/// Evaluates exact integer QUBO energy `sum_i x_i * self_e[i] + sum_{i < j} x_i * x_j * pair_e[i, j]`.
pub fn evaluate_qubo_energy(self_e: &[i32], pair_e: &[i16], n_vars: usize, assign: &[u8]) -> Result<i32, BioError> {
    validate_qubo_table(self_e, pair_e, n_vars)?;
    if assign.len() != n_vars { return Err(BioError::InvalidDimensions); }
    for &b in assign { if b > 1 { return Err(BioError::InvalidAssignment); } }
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

fn init_local_fields_i32(
    self_e: &[i32], pair_e: &[i16], n_vars: usize, assign: &[u8], h_out: &mut [i32],
) -> Result<i64, BioError> {
    h_out[..n_vars].copy_from_slice(self_e);
    let mut energy: i64 = 0;
    for i in 0..n_vars {
        if assign[i] == 1 {
            energy = energy.checked_add(i64::from(self_e[i])).ok_or(BioError::ArithmeticOverflow)?;
            let row = i * n_vars;
            for j in 0..n_vars {
                h_out[j] = h_out[j].checked_add(i32::from(pair_e[row + j])).ok_or(BioError::ArithmeticOverflow)?;
                if j > i && assign[j] == 1 {
                    energy = energy.checked_add(i64::from(pair_e[row + j])).ok_or(BioError::ArithmeticOverflow)?;
                }
            }
        }
    }
    Ok(energy)
}

fn apply_flip(k: usize, n_vars: usize, assign: &mut [u8], pair_e: &[i16], h: &mut [i32]) -> Result<(), BioError> {
    let row = k * n_vars;
    if assign[k] == 0 {
        assign[k] = 1;
        for j in 0..n_vars {
            h[j] = h[j].checked_add(i32::from(pair_e[row + j])).ok_or(BioError::ArithmeticOverflow)?;
        }
    } else {
        assign[k] = 0;
        for j in 0..n_vars {
            h[j] = h[j].checked_sub(i32::from(pair_e[row + j])).ok_or(BioError::ArithmeticOverflow)?;
        }
    }
    Ok(())
}

fn has_rna_conflict(pairs: &[(u16, u16)], assign: &[u8], idx: usize) -> bool {
    pairs.iter().any(|&(a, b)| {
        let (au, bu) = (usize::from(a), usize::from(b));
        (au == idx && assign[bu] == 1) || (bu == idx && assign[au] == 1)
    })
}

fn seed_feasible_assign<R: shake::digest::XofReader>(
    spec: &QuboConstraintSpec<'_>, n_vars: usize, rng: &mut XofRng<R>, assign: &mut [u8],
) {
    assign[..n_vars].fill(0);
    match spec {
        QuboConstraintSpec::RotamerOneHot { group_ids, dee_eliminated } => {
            for i in 0..n_vars {
                let g = group_ids[i];
                if (0..i).any(|p| group_ids[p] == g) { continue; }
                let live_count = (i..n_vars).filter(|&j| group_ids[j] == g && dee_eliminated[j] == 0).count();
                let pick = rng.next_bounded(live_count);
                let mut seen = 0usize;
                for j in i..n_vars {
                    if group_ids[j] == g && dee_eliminated[j] == 0 {
                        if seen == pick { assign[j] = 1; break; }
                        seen += 1;
                    }
                }
            }
        }
        QuboConstraintSpec::RnaStemConflicts { conflict_pairs } => {
            for i in 0..n_vars {
                if (rng.next_u8() & 1) == 1 && !has_rna_conflict(conflict_pairs, assign, i) {
                    assign[i] = 1;
                }
            }
        }
    }
}

/// Runs a deterministic `SHAKE-256`-seeded Ofelimos Tabu/SA SLS walk for an [`AdmittedBioJob`].
#[allow(clippy::too_many_arguments)]
pub fn run_ofelimos_qubo_sls(
    admitted: &AdmittedBioJob,
    dag_root: &[u8; 32],
    prev_pouw_hash: &[u8; 32],
    worker_id: &[u8; 32],
    trial_nonce: u64,
    self_e: &[i32],
    pair_e: &[i16],
    n_vars: usize,
    spec: &QuboConstraintSpec<'_>,
    scratch: &mut QuboSlsScratch<'_>,
    assign_out: &mut [u8],
    asert_target: &[u8; 32],
) -> Result<BioDiscoveryWitness, BioError> {
    let job = admitted.job();
    if !ct_eq_32(admitted.worker_commitment_id(), worker_id) { return Err(BioError::WorkerCommitmentMismatch); }
    if job.walk_steps_per_trial < MIN_BIO_WALK_STEPS || job.walk_steps_per_trial > MAX_QUBO_WALK_STEPS {
        return Err(BioError::InvalidWalkSteps);
    }
    validate_qubo_table(self_e, pair_e, n_vars)?;
    validate_qubo_constraint_spec(job.bio_kernel_class, n_vars, spec)?;
    if assign_out.len() != n_vars || scratch.assign.len() < n_vars || scratch.best_assign.len() < n_vars
        || scratch.local_h.len() < n_vars || scratch.tabu_until.len() < n_vars
    { return Err(BioError::InvalidDimensions); }
    let payload_hash = compute_qubo_payload_blake3(self_e, pair_e, n_vars, spec);
    if !ct_eq_32(&payload_hash, &job.target_structure_hmc_blake3) { return Err(BioError::TargetDigestMismatch); }

    let mut shake = Shake256::default();
    shake.update(b"qualia-bio-pouw/bio-a-sls/v2\0");
    for s in [dag_root.as_slice(), prev_pouw_hash, worker_id, &job.job_id, &payload_hash, &[job.bio_kernel_class], &trial_nonce.to_le_bytes()] {
        shake.update(s);
    }
    let mut rng = XofRng::new(shake.finalize_xof());
    let assign = &mut scratch.assign[..n_vars];
    let best_assign = &mut scratch.best_assign[..n_vars];
    let local_h = &mut scratch.local_h[..n_vars];
    let tabu_until = &mut scratch.tabu_until[..n_vars];
    tabu_until.fill(0);
    seed_feasible_assign(spec, n_vars, &mut rng, assign);
    check_qubo_assignment_constraints(spec, n_vars, assign)?;

    let mut energy = init_local_fields_i32(self_e, pair_e, n_vars, assign, local_h)?;
    let mut best_energy = energy;
    best_assign.copy_from_slice(assign);
    let steps = job.walk_steps_per_trial;
    let tabu_tenure = (n_vars / 8).clamp(4, 32) as u32;
    let mut transcript = blake3::Hasher::new();
    transcript.update(b"qualia-bio-pouw/bio-a-transcript/v2\0");
    for s in [job.job_id.as_slice(), worker_id, dag_root, prev_pouw_hash, &payload_hash, &[job.bio_kernel_class], &trial_nonce.to_le_bytes(), &steps.to_le_bytes(), &(n_vars as u32).to_le_bytes(), &energy.to_le_bytes()] {
        transcript.update(s);
    }

    for step in 0..steps {
        let (mut chosen_a, mut chosen_b, mut chosen_delta) = (NO_FLIP_SENTINEL, NO_FLIP_SENTINEL, i64::MAX);
        let (mut fb_a, mut fb_b, mut fb_delta) = (NO_FLIP_SENTINEL, NO_FLIP_SENTINEL, i64::MAX);
        for _ in 0..CANDIDATE_EVALS {
            let idx = rng.next_bounded(n_vars);
            let (cand_a, cand_b, delta) = match spec {
                QuboConstraintSpec::RotamerOneHot { group_ids, dee_eliminated } => {
                    if assign[idx] == 1 || dee_eliminated[idx] != 0 { continue; }
                    let g = group_ids[idx];
                    let Some(old) = (0..n_vars).find(|&j| group_ids[j] == g && assign[j] == 1) else { continue };
                    let d = i64::from(local_h[idx]).checked_sub(i64::from(local_h[old]))
                        .and_then(|v| v.checked_sub(i64::from(pair_e[old * n_vars + idx])))
                        .ok_or(BioError::ArithmeticOverflow)?;
                    (old as u32, idx as u32, d)
                }
                QuboConstraintSpec::RnaStemConflicts { conflict_pairs } => {
                    if assign[idx] == 0 && has_rna_conflict(conflict_pairs, assign, idx) { continue; }
                    let d = if assign[idx] == 0 { i64::from(local_h[idx]) } else { i64::from(local_h[idx]).checked_neg().ok_or(BioError::ArithmeticOverflow)? };
                    (idx as u32, NO_FLIP_SENTINEL, d)
                }
            };
            let cand_e = energy.checked_add(delta).ok_or(BioError::ArithmeticOverflow)?;
            if delta < fb_delta { fb_a = cand_a; fb_b = cand_b; fb_delta = delta; }
            if (tabu_until[idx] <= step || cand_e < best_energy) && delta < chosen_delta {
                chosen_a = cand_a; chosen_b = cand_b; chosen_delta = delta;
            }
        }
        if chosen_a == NO_FLIP_SENTINEL { chosen_a = fb_a; chosen_b = fb_b; chosen_delta = fb_delta; }
        let draw = rng.next_u32() & 0xFFFF;
        let mut flipped = NO_FLIP_SENTINEL;
        if chosen_a != NO_FLIP_SENTINEL {
            let next_e = energy.checked_add(chosen_delta).ok_or(BioError::ArithmeticOverflow)?;
            if chosen_delta <= 0 || next_e < best_energy || draw < anneal_accept_threshold(chosen_delta, step, steps) {
                apply_flip(chosen_a as usize, n_vars, assign, pair_e, local_h)?;
                tabu_until[chosen_a as usize] = step.saturating_add(1 + tabu_tenure);
                if chosen_b != NO_FLIP_SENTINEL {
                    apply_flip(chosen_b as usize, n_vars, assign, pair_e, local_h)?;
                    tabu_until[chosen_b as usize] = step.saturating_add(1 + tabu_tenure);
                    flipped = chosen_b;
                } else {
                    flipped = chosen_a;
                }
                energy = next_e;
                if energy < best_energy { best_energy = energy; best_assign.copy_from_slice(assign); }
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
    check_qubo_assignment_constraints(spec, n_vars, best_assign)?;
    let achieved_score = evaluate_qubo_energy(self_e, pair_e, n_vars, best_assign)?;
    if i64::from(achieved_score) != best_energy { return Err(BioError::WitnessMismatch); }
    assign_out.copy_from_slice(best_assign);

    let mut discovery_flags = 0u16;
    if ticket_meets_target(&walk_transcript_blake3, asert_target) { discovery_flags |= WITNESS_FLAG_QUORUM_TICKET_WON; }
    if achieved_score < job.record_objective_score_i32 { discovery_flags |= WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT; }
    Ok(BioDiscoveryWitness {
        job_id: job.job_id, worker_commitment_id: *worker_id,
        epoch_challenge_seed: derive_epoch_challenge_seed(dag_root, prev_pouw_hash),
        winning_trial_nonce: trial_nonce, achieved_objective_score_i32: achieved_score,
        pose_or_rotamer_byte_len: u16::try_from(n_vars).map_err(|_| BioError::InvalidDimensions)?,
        discovery_flags, conformation_witness_blake3: conformation_digest(&job.job_id, n_vars, assign_out),
        walk_transcript_blake3,
    })
}

/// Replays the exact `SHAKE-256` SLS walk using caller scratch and verifies constraints, transcript, and flags.
#[allow(clippy::too_many_arguments)]
pub fn verify_qubo_sls_witness(
    admitted: &AdmittedBioJob,
    witness: &BioDiscoveryWitness,
    dag_root: &[u8; 32],
    prev_pouw_hash: &[u8; 32],
    self_e: &[i32],
    pair_e: &[i16],
    n_vars: usize,
    spec: &QuboConstraintSpec<'_>,
    scratch: &mut QuboSlsScratch<'_>,
    replayed_out: &mut [u8],
    assign: &[u8],
    asert_target: &[u8; 32],
) -> Result<(), BioError> {
    let job = admitted.job();
    if !ct_eq_32(&job.job_id, &witness.job_id) { return Err(BioError::JobIdMismatch); }
    let known = WITNESS_FLAG_QUORUM_TICKET_WON | WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT;
    if (witness.discovery_flags & !known) != 0 { return Err(BioError::InvalidDiscoveryFlags); }
    if usize::from(witness.pose_or_rotamer_byte_len) != n_vars || assign.len() != n_vars || replayed_out.len() != n_vars {
        return Err(BioError::InvalidDimensions);
    }
    check_qubo_assignment_constraints(spec, n_vars, assign)?;
    if evaluate_qubo_energy(self_e, pair_e, n_vars, assign)? != witness.achieved_objective_score_i32 {
        return Err(BioError::WitnessMismatch);
    }
    let replayed = run_ofelimos_qubo_sls(
        admitted, dag_root, prev_pouw_hash, &witness.worker_commitment_id, witness.winning_trial_nonce,
        self_e, pair_e, n_vars, spec, scratch, replayed_out, asert_target,
    )?;
    if !ct_eq_32(&replayed.epoch_challenge_seed, &witness.epoch_challenge_seed)
        || !ct_eq_32(&replayed.walk_transcript_blake3, &witness.walk_transcript_blake3)
        || !ct_eq_32(&replayed.conformation_witness_blake3, &witness.conformation_witness_blake3)
        || !bool::from((&*replayed_out).ct_eq(assign))
        || replayed.achieved_objective_score_i32 != witness.achieved_objective_score_i32
        || replayed.discovery_flags != witness.discovery_flags
    {
        return Err(BioError::WitnessMismatch);
    }
    Ok(())
}
