// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Kernel `BIO-B`: zero-float `Q16.16` 3D trilinear affinity grid docking with a 2 KiB `i16` sin/cos LUT.

use core::mem::size_of;
use qualia_vault::ct_eq_32;
use shake::digest::{ExtendableOutput, Update};
use shake::Shake256;

use crate::{
    anneal_accept_threshold, derive_epoch_challenge_seed, ticket_meets_target, BioDiscoveryWitness,
    BioError, BioKernelClass, BioPouwJobDescriptor, XofRng, MAX_BIO_WORKING_SET_BYTES,
    WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT, WITNESS_FLAG_QUORUM_TICKET_WON,
};

pub const SIN_LUT_SIZE: usize = 1_024;
pub const VINA_FULL_GRID_DIM: usize = 64;
pub const VINA_CHANNELS: usize = 8;
pub const VINA_FULL_GRID_BYTES: usize =
    VINA_FULL_GRID_DIM * VINA_FULL_GRID_DIM * VINA_FULL_GRID_DIM * VINA_CHANNELS * 2;
pub const Q16_ONE: i32 = 1 << 16;
pub const Q15_ONE: i16 = 32_767;
pub const MAX_LIGAND_ATOMS: usize = 128;
pub const DEFAULT_BIO_B_WALK_STEPS: u32 = 4_096;
pub const MAX_DOCKING_WALK_STEPS: u32 = 16_384;
const TRANSCRIPT_FOLD_STRIDE: u32 = 64;
const Q30_SCALE: i128 = 1i128 << 30;
const PI_HALF_Q30: i128 = 1_686_629_713;
const MAX_TRANSLATION_STEP_Q16: i32 = 1 << 29;

/// Pure-integer `i128` Taylor construction of a quarter-wave mirrored `1,024`-entry `Q15` sine LUT.
const fn build_sin_q15_lut() -> [i16; SIN_LUT_SIZE] {
    let mut lut = [0i16; SIN_LUT_SIZE];
    let mut q = 0usize;
    while q <= 256 {
        let x = (PI_HALF_Q30 * (q as i128)) / 256;
        let x2 = (x * x) >> 30;
        let (mut term, mut sum, mut k) = (x, x, 1i128);
        while k < 7 {
            term = -(term * x2) / (Q30_SCALE * (2 * k) * (2 * k + 1));
            sum += term;
            k += 1;
        }
        let s = (sum * 32_767 + (Q30_SCALE / 2)) / Q30_SCALE;
        let v = if s < 0 { 0 } else if s > 32_767 { 32_767 } else { s as i16 };
        lut[q] = v;
        if q > 0 { lut[512 - q] = v; }
        q += 1;
    }
    let mut i = 1usize;
    while i < 512 { lut[512 + i] = -lut[i]; i += 1; }
    lut
}

/// 2 KiB L1-resident `Q15` sine lookup table (`1,024` signed `i16` entries, zero-float build).
pub const SIN_Q15_LUT: [i16; SIN_LUT_SIZE] = build_sin_q15_lut();

const _: () = {
    assert!(size_of::<[i16; SIN_LUT_SIZE]>() == 2_048);
    assert!(VINA_FULL_GRID_BYTES == 4_194_304);
};

/// Returns `sin(2 * pi * (angle_idx % 1024) / 1024)` scaled to `[-32_767, 32_767]`.
#[inline]
pub const fn sin_q15(angle_idx: u16) -> i16 {
    SIN_Q15_LUT[(angle_idx as usize) & (SIN_LUT_SIZE - 1)]
}

/// Returns `cos(2 * pi * (angle_idx % 1024) / 1024)` scaled to `[-32_767, 32_767]`.
#[inline]
pub const fn cos_q15(angle_idx: u16) -> i16 {
    SIN_Q15_LUT[((angle_idx as usize) + (SIN_LUT_SIZE / 4)) & (SIN_LUT_SIZE - 1)]
}

/// Borrowed zero-copy view over an `i16` 3D receptor pocket affinity grid (`[z][y][x][channel]`).
#[derive(Copy, Clone, Debug)]
pub struct GridView<'a> {
    pub dim_x: usize, pub dim_y: usize, pub dim_z: usize,
    pub channels: usize, pub spacing_q16: i32, pub data: &'a [i16],
}

impl<'a> GridView<'a> {
    /// Validates grid dimensions, channel count (`8`), spacing, and L3 working-set ceiling.
    pub fn new(
        dim_x: usize, dim_y: usize, dim_z: usize, channels: usize, spacing_q16: i32, data: &'a [i16],
    ) -> Result<Self, BioError> {
        if dim_x == 0 || dim_y == 0 || dim_z == 0
            || dim_x > VINA_FULL_GRID_DIM || dim_y > VINA_FULL_GRID_DIM || dim_z > VINA_FULL_GRID_DIM
            || channels != VINA_CHANNELS || spacing_q16 <= 0
        {
            return Err(BioError::InvalidDimensions);
        }
        let cells = dim_x.checked_mul(dim_y).and_then(|v| v.checked_mul(dim_z))
            .and_then(|v| v.checked_mul(channels)).ok_or(BioError::ArithmeticOverflow)?;
        if data.len() != cells { return Err(BioError::InvalidDimensions); }
        if cells.checked_mul(2).ok_or(BioError::ArithmeticOverflow)? > MAX_BIO_WORKING_SET_BYTES as usize {
            return Err(BioError::WorkingSetExceeded);
        }
        Ok(Self { dim_x, dim_y, dim_z, channels, spacing_q16, data })
    }

    #[inline]
    fn voxel(&self, x: usize, y: usize, z: usize, ch: usize) -> i64 {
        i64::from(self.data[((z * self.dim_y + y) * self.dim_x + x) * self.channels + ch])
    }

    fn max_coord_q16(&self, dim: usize) -> Result<i32, BioError> {
        let span = i64::try_from(dim - 1).map_err(|_| BioError::ArithmeticOverflow)?
            .checked_mul(i64::from(self.spacing_q16)).ok_or(BioError::ArithmeticOverflow)?;
        i32::try_from(span).map_err(|_| BioError::PoseOutOfBounds)
    }
}

/// Fixed-point `Q16.16` ligand atom descriptor referencing one Vina interaction channel.
#[repr(C, align(4))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LigandAtomQ16 {
    pub x_q16: i32, pub y_q16: i32, pub z_q16: i32,
    pub channel: u8, pub torsion_group: u8, pub reserved_pad: u16,
}

/// Fixed-point rigid-body + torsion pose (`20` canonical little-endian bytes).
#[repr(C, align(4))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LigandPoseQ16 {
    pub tx_q16: i32, pub ty_q16: i32, pub tz_q16: i32,
    pub yaw_idx: u16, pub pitch_idx: u16, pub roll_idx: u16, pub torsion_idx: u16,
}

impl LigandPoseQ16 {
    pub const BYTE_LEN: usize = 20;

    /// Encodes this pose into 20 canonical little-endian bytes.
    pub fn to_le_bytes(self) -> [u8; Self::BYTE_LEN] {
        let mut o = [0u8; Self::BYTE_LEN];
        o[0..4].copy_from_slice(&self.tx_q16.to_le_bytes());
        o[4..8].copy_from_slice(&self.ty_q16.to_le_bytes());
        o[8..12].copy_from_slice(&self.tz_q16.to_le_bytes());
        o[12..14].copy_from_slice(&self.yaw_idx.to_le_bytes());
        o[14..16].copy_from_slice(&self.pitch_idx.to_le_bytes());
        o[16..18].copy_from_slice(&self.roll_idx.to_le_bytes());
        o[18..20].copy_from_slice(&self.torsion_idx.to_le_bytes());
        o
    }
}

/// Evaluates exact integer `Q16.16` trilinear interpolation in millikcal/mol at `(x, y, z)`.
pub fn trilinear_sample_q16(
    grid: &GridView<'_>, x_q16: i32, y_q16: i32, z_q16: i32, channel: usize,
) -> Result<i32, BioError> {
    if channel >= grid.channels { return Err(BioError::InvalidDimensions); }
    if x_q16 < 0 || y_q16 < 0 || z_q16 < 0 { return Err(BioError::PoseOutOfBounds); }
    let sp = i64::from(grid.spacing_q16);
    let (ux, uy, uz) = ((i64::from(x_q16) << 16) / sp, (i64::from(y_q16) << 16) / sp, (i64::from(z_q16) << 16) / sp);
    if ux > (i64::from((grid.dim_x - 1) as u32) << 16)
        || uy > (i64::from((grid.dim_y - 1) as u32) << 16)
        || uz > (i64::from((grid.dim_z - 1) as u32) << 16)
    {
        return Err(BioError::PoseOutOfBounds);
    }
    let ((ix0, fx), (iy0, fy), (iz0, fz)) = (((ux >> 16) as usize, ux & 0xFFFF), ((uy >> 16) as usize, uy & 0xFFFF), ((uz >> 16) as usize, uz & 0xFFFF));
    let (ix1, iy1, iz1) = ((ix0 + 1).min(grid.dim_x - 1), (iy0 + 1).min(grid.dim_y - 1), (iz0 + 1).min(grid.dim_z - 1));
    let one = i64::from(Q16_ONE);
    let (wx0, wy0, wz0) = (one - fx, one - fy, one - fz);
    let c00 = grid.voxel(ix0, iy0, iz0, channel) * wx0 + grid.voxel(ix1, iy0, iz0, channel) * fx;
    let c10 = grid.voxel(ix0, iy1, iz0, channel) * wx0 + grid.voxel(ix1, iy1, iz0, channel) * fx;
    let c01 = grid.voxel(ix0, iy0, iz1, channel) * wx0 + grid.voxel(ix1, iy0, iz1, channel) * fx;
    let c11 = grid.voxel(ix0, iy1, iz1, channel) * wx0 + grid.voxel(ix1, iy1, iz1, channel) * fx;
    let c0 = (c00 * wy0 + c10 * fy) >> 16;
    let c1 = (c01 * wy0 + c11 * fy) >> 16;
    i32::try_from((c0 * wz0 + c1 * fz) >> 32).map_err(|_| BioError::ArithmeticOverflow)
}

#[inline]
fn rot_pair_q15(a: i64, b: i64, angle_idx: u16) -> (i64, i64) {
    let (s, c) = (i64::from(sin_q15(angle_idx)), i64::from(cos_q15(angle_idx)));
    ((a * c - b * s) >> 15, (a * s + b * c) >> 15)
}

/// Scores a ligand pose in exact `i32` millikcal/mol using integer LUT kinematics and trilinear lookup.
pub fn score_ligand_pose_q16(
    grid: &GridView<'_>, atoms: &[LigandAtomQ16], pose: &LigandPoseQ16,
) -> Result<i32, BioError> {
    if atoms.is_empty() || atoms.len() > MAX_LIGAND_ATOMS { return Err(BioError::InvalidDimensions); }
    let mut total: i64 = 0;
    for atom in atoms {
        if atom.reserved_pad != 0 { return Err(BioError::NonZeroPadding); }
        let ch = usize::from(atom.channel);
        if ch >= grid.channels { return Err(BioError::InvalidDimensions); }
        let (mut x, mut y, mut z) = (i64::from(atom.x_q16), i64::from(atom.y_q16), i64::from(atom.z_q16));
        if atom.torsion_group > 0 {
            (x, y) = rot_pair_q15(x, y, pose.torsion_idx.wrapping_mul(u16::from(atom.torsion_group)));
        }
        (y, z) = rot_pair_q15(y, z, pose.roll_idx);
        (z, x) = rot_pair_q15(z, x, pose.pitch_idx);
        (x, y) = rot_pair_q15(x, y, pose.yaw_idx);
        let gx = i32::try_from(x).ok().and_then(|v| v.checked_add(pose.tx_q16)).ok_or(BioError::PoseOutOfBounds)?;
        let gy = i32::try_from(y).ok().and_then(|v| v.checked_add(pose.ty_q16)).ok_or(BioError::PoseOutOfBounds)?;
        let gz = i32::try_from(z).ok().and_then(|v| v.checked_add(pose.tz_q16)).ok_or(BioError::PoseOutOfBounds)?;
        total = total.checked_add(i64::from(trilinear_sample_q16(grid, gx, gy, gz, ch)?))
            .ok_or(BioError::ArithmeticOverflow)?;
    }
    i32::try_from(total).map_err(|_| BioError::ArithmeticOverflow)
}

fn pose_digest(job_id: &[u8; 32], pose: &LigandPoseQ16) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-bio-pouw/bio-b-pose/v1\0");
    h.update(job_id);
    h.update(&pose.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Runs a deterministic `SHAKE-256`-seeded `Q16.16` flexible docking SLS walk (`BIO-B`).
#[allow(clippy::too_many_arguments)]
pub fn run_grid_docking_sls_trial(
    job: &BioPouwJobDescriptor, dag_root: &[u8; 32], prev_pouw_hash: &[u8; 32],
    worker_id: &[u8; 32], trial_nonce: u64, grid: &GridView<'_>, atoms: &[LigandAtomQ16],
    asert_target: &[u8; 32],
) -> Result<(BioDiscoveryWitness, LigandPoseQ16), BioError> {
    if job.bio_kernel_class != BioKernelClass::FixedPointGridDocking.as_u8() { return Err(BioError::UnsupportedKernelClass); }
    if job.working_set_bytes == 0 || job.working_set_bytes > MAX_BIO_WORKING_SET_BYTES { return Err(BioError::WorkingSetExceeded); }
    if job.walk_steps_per_trial == 0 || job.walk_steps_per_trial > MAX_DOCKING_WALK_STEPS { return Err(BioError::InvalidWalkSteps); }
    let (max_x, max_y, max_z) = (grid.max_coord_q16(grid.dim_x)?, grid.max_coord_q16(grid.dim_y)?, grid.max_coord_q16(grid.dim_z)?);
    let mut shake = Shake256::default();
    shake.update(b"qualia-bio-pouw/bio-b-dock/v1\0");
    for s in [dag_root.as_slice(), prev_pouw_hash, worker_id, &job.job_id, &trial_nonce.to_le_bytes()] { shake.update(s); }
    let mut rng = XofRng::new(shake.finalize_xof());

    let seeded = LigandPoseQ16 {
        tx_q16: max_x / 2, ty_q16: max_y / 2, tz_q16: max_z / 2,
        yaw_idx: (rng.next_u32() as u16) & 1_023, pitch_idx: (rng.next_u32() as u16) & 1_023,
        roll_idx: (rng.next_u32() as u16) & 1_023, torsion_idx: (rng.next_u32() as u16) & 1_023,
    };
    let (mut cur_pose, mut cur_score) = match score_ligand_pose_q16(grid, atoms, &seeded) {
        Ok(s) => (seeded, s),
        Err(BioError::PoseOutOfBounds) => {
            let p = LigandPoseQ16 { tx_q16: max_x / 2, ty_q16: max_y / 2, tz_q16: max_z / 2, yaw_idx: 0, pitch_idx: 0, roll_idx: 0, torsion_idx: 0 };
            (p, score_ligand_pose_q16(grid, atoms, &p)?)
        }
        Err(e) => return Err(e),
    };
    let (mut best_pose, mut best_score) = (cur_pose, cur_score);
    let steps = job.walk_steps_per_trial;
    let mut transcript = blake3::Hasher::new();
    transcript.update(b"qualia-bio-pouw/bio-b-transcript/v1\0");
    for s in [job.job_id.as_slice(), worker_id, dag_root, prev_pouw_hash, &trial_nonce.to_le_bytes(), &steps.to_le_bytes(), &cur_score.to_le_bytes(), &cur_pose.to_le_bytes()] {
        transcript.update(s);
    }
    for step in 0..steps {
        let phase = ((u64::from(step) * 4) / u64::from(steps)) as i32;
        let t_step = (grid.spacing_q16 >> phase).clamp(1, MAX_TRANSLATION_STEP_Q16);
        let a_step = (64u16 >> phase).max(4);
        let mut cand = cur_pose;
        let dt = (rng.next_bounded((t_step as usize) * 2 + 1) as i64) - i64::from(t_step);
        match rng.next_u8() % 3 {
            0 => cand.tx_q16 = (i64::from(cand.tx_q16) + dt).clamp(0, i64::from(max_x)) as i32,
            1 => cand.ty_q16 = (i64::from(cand.ty_q16) + dt).clamp(0, i64::from(max_y)) as i32,
            _ => cand.tz_q16 = (i64::from(cand.tz_q16) + dt).clamp(0, i64::from(max_z)) as i32,
        }
        let da = (rng.next_bounded(usize::from(a_step) * 2 + 1) as i32) - i32::from(a_step);
        match rng.next_u8() & 3 {
            0 => cand.yaw_idx = (i32::from(cand.yaw_idx) + da).rem_euclid(1_024) as u16,
            1 => cand.pitch_idx = (i32::from(cand.pitch_idx) + da).rem_euclid(1_024) as u16,
            2 => cand.roll_idx = (i32::from(cand.roll_idx) + da).rem_euclid(1_024) as u16,
            _ => cand.torsion_idx = (i32::from(cand.torsion_idx) + da).rem_euclid(1_024) as u16,
        }
        let draw = rng.next_u32() & 0xFFFF;
        if let Ok(cs) = score_ligand_pose_q16(grid, atoms, &cand) {
            if cs <= cur_score || draw < anneal_accept_threshold(step, steps) {
                cur_pose = cand;
                cur_score = cs;
                if cur_score < best_score { best_score = cur_score; best_pose = cur_pose; }
            }
        }
        if (step + 1) % TRANSCRIPT_FOLD_STRIDE == 0 || step + 1 == steps {
            transcript.update(&step.to_le_bytes());
            transcript.update(&cur_score.to_le_bytes());
            transcript.update(&best_score.to_le_bytes());
            transcript.update(&cur_pose.to_le_bytes());
        }
    }
    let walk_transcript_blake3 = *transcript.finalize().as_bytes();
    let mut discovery_flags = 0u16;
    if ticket_meets_target(&walk_transcript_blake3, asert_target) { discovery_flags |= WITNESS_FLAG_QUORUM_TICKET_WON; }
    if best_score < job.record_objective_score_i32 { discovery_flags |= WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT; }
    Ok((BioDiscoveryWitness {
        job_id: job.job_id, worker_commitment_id: *worker_id,
        epoch_challenge_seed: derive_epoch_challenge_seed(dag_root, prev_pouw_hash),
        winning_trial_nonce: trial_nonce, achieved_objective_score_i32: best_score,
        pose_or_rotamer_byte_len: LigandPoseQ16::BYTE_LEN as u16, discovery_flags,
        conformation_witness_blake3: pose_digest(&job.job_id, &best_pose), walk_transcript_blake3,
    }, best_pose))
}

/// Replays the exact `BIO-B` walk and directly verifies pose binding score, transcript, and flags.
#[allow(clippy::too_many_arguments)]
pub fn verify_grid_docking_witness(
    job: &BioPouwJobDescriptor, witness: &BioDiscoveryWitness, pose: &LigandPoseQ16,
    dag_root: &[u8; 32], prev_pouw_hash: &[u8; 32], grid: &GridView<'_>,
    atoms: &[LigandAtomQ16], asert_target: &[u8; 32],
) -> Result<(), BioError> {
    if !ct_eq_32(&job.job_id, &witness.job_id) { return Err(BioError::JobIdMismatch); }
    let known = WITNESS_FLAG_QUORUM_TICKET_WON | WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT;
    if (witness.discovery_flags & !known) != 0 { return Err(BioError::InvalidDiscoveryFlags); }
    if usize::from(witness.pose_or_rotamer_byte_len) != LigandPoseQ16::BYTE_LEN { return Err(BioError::InvalidDimensions); }
    if score_ligand_pose_q16(grid, atoms, pose)? != witness.achieved_objective_score_i32 { return Err(BioError::WitnessMismatch); }
    let (r, r_pose) = run_grid_docking_sls_trial(
        job, dag_root, prev_pouw_hash, &witness.worker_commitment_id,
        witness.winning_trial_nonce, grid, atoms, asert_target,
    )?;
    if r_pose != *pose || !ct_eq_32(&r.epoch_challenge_seed, &witness.epoch_challenge_seed)
        || !ct_eq_32(&r.walk_transcript_blake3, &witness.walk_transcript_blake3)
        || !ct_eq_32(&r.conformation_witness_blake3, &witness.conformation_witness_blake3)
        || r.achieved_objective_score_i32 != witness.achieved_objective_score_i32
        || r.discovery_flags != witness.discovery_flags
    {
        return Err(BioError::WitnessMismatch);
    }
    Ok(())
}
