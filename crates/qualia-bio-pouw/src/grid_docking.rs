// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Kernel `BIO-B`: zero-float `Q16.16` 3D trilinear affinity grid docking with `Q15` unit quaternion
//! rotation, bond-axis Rodrigues/quaternion torsion-tree kinematics, and ligand intramolecular steric clash penalty.

use core::mem::{align_of, offset_of, size_of};
use qualia_vault::ct_eq_32;
use shake::digest::{ExtendableOutput, Update};
use shake::Shake256;

use crate::{
    anneal_accept_threshold, derive_epoch_challenge_seed, ticket_meets_target, AdmittedBioJob,
    BioDiscoveryWitness, BioError, BioKernelClass, XofRng, MAX_BIO_WORKING_SET_BYTES,
    MIN_BIO_WALK_STEPS, WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT, WITNESS_FLAG_QUORUM_TICKET_WON,
};

pub const SIN_LUT_SIZE: usize = 1_024;
pub const VINA_FULL_GRID_DIM: usize = 64;
pub const VINA_CHANNELS: usize = 8;
pub const VINA_FULL_GRID_BYTES: usize = VINA_FULL_GRID_DIM * VINA_FULL_GRID_DIM * VINA_FULL_GRID_DIM * VINA_CHANNELS * 2;
pub const Q16_ONE: i32 = 1 << 16;
pub const Q15_ONE: i16 = 32_767;
pub const MAX_LIGAND_ATOMS: usize = 128;
pub const MAX_TORSION_GROUPS: usize = 4;
pub const DEFAULT_BIO_B_WALK_STEPS: u32 = 4_096;
pub const MAX_DOCKING_WALK_STEPS: u32 = 16_384;
const TRANSCRIPT_FOLD_STRIDE: u32 = 64;
const Q30_SCALE: i128 = 1i128 << 30;
const PI_HALF_Q30: i128 = 1_686_629_713;
const MAX_TRANSLATION_STEP_Q16: i32 = 1 << 29;
const QUAT_NORM_SQ_REF: i64 = (Q15_ONE as i64) * (Q15_ONE as i64);
const QUAT_NORM_TOL_SQ: i64 = 2_000_000;
const CLASH_DIST_Q16: i64 = Q16_ONE as i64 / 2;
const CLASH_DIST_SQ_Q16: i128 = (CLASH_DIST_Q16 as i128) * (CLASH_DIST_Q16 as i128);
const CLASH_WEIGHT_MILLIKCAL: i128 = 4_000;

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

#[inline] pub const fn sin_q15(angle_idx: u16) -> i16 { SIN_Q15_LUT[(angle_idx as usize) & (SIN_LUT_SIZE - 1)] }
#[inline] pub const fn cos_q15(angle_idx: u16) -> i16 { SIN_Q15_LUT[((angle_idx as usize) + (SIN_LUT_SIZE / 4)) & (SIN_LUT_SIZE - 1)] }

/// Exact integer floor square root over `u128`.
pub const fn isqrt_u128(n: u128) -> u128 {
    if n < 2 { return n; }
    let mut shift = (127 - n.leading_zeros()) & !1;
    let mut res = 0u128;
    let mut rem = n;
    loop {
        let bit = 1u128 << shift;
        if rem >= res + bit {
            rem -= res + bit;
            res = (res >> 1) + bit;
        } else {
            res >>= 1;
        }
        if shift == 0 { break; }
        shift -= 2;
    }
    res
}

/// Borrowed zero-copy view over an `i16` 3D receptor pocket affinity grid (`[z][y][x][channel]`).
#[derive(Copy, Clone, Debug)]
pub struct GridView<'a> {
    pub dim_x: usize, pub dim_y: usize, pub dim_z: usize,
    pub channels: usize, pub spacing_q16: i32, pub data: &'a [i16],
}

impl<'a> GridView<'a> {
    pub fn new(dim_x: usize, dim_y: usize, dim_z: usize, channels: usize, spacing_q16: i32, data: &'a [i16]) -> Result<Self, BioError> {
        if dim_x == 0 || dim_y == 0 || dim_z == 0
            || dim_x > VINA_FULL_GRID_DIM || dim_y > VINA_FULL_GRID_DIM || dim_z > VINA_FULL_GRID_DIM
            || channels != VINA_CHANNELS || spacing_q16 <= 0
        { return Err(BioError::InvalidDimensions); }
        let cells = dim_x.checked_mul(dim_y).and_then(|v| v.checked_mul(dim_z)).and_then(|v| v.checked_mul(channels)).ok_or(BioError::ArithmeticOverflow)?;
        if data.len() != cells { return Err(BioError::InvalidDimensions); }
        if cells.checked_mul(2).ok_or(BioError::ArithmeticOverflow)? > MAX_BIO_WORKING_SET_BYTES as usize { return Err(BioError::WorkingSetExceeded); }
        Ok(Self { dim_x, dim_y, dim_z, channels, spacing_q16, data })
    }
    #[inline] fn voxel(&self, x: usize, y: usize, z: usize, ch: usize) -> i64 { i64::from(self.data[((z * self.dim_y + y) * self.dim_x + x) * self.channels + ch]) }
    fn max_coord_q16(&self, dim: usize) -> Result<i32, BioError> {
        let span = i64::try_from(dim - 1).map_err(|_| BioError::ArithmeticOverflow)?.checked_mul(i64::from(self.spacing_q16)).ok_or(BioError::ArithmeticOverflow)?;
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

/// Rotatable covalent bond axis for bond-axis quaternion torsion-tree kinematics.
#[repr(C, align(2))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TorsionBond {
    pub parent_atom: u16, pub child_atom: u16, pub torsion_group: u8, pub reserved_pad: u8,
}

/// Fixed-point rigid-body `Q15` unit quaternion + 4-group torsion pose (`28` canonical LE bytes).
#[repr(C, align(4))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LigandPoseQ16 {
    pub tx_q16: i32, pub ty_q16: i32, pub tz_q16: i32,
    pub quat_w_q15: i16, pub quat_x_q15: i16, pub quat_y_q15: i16, pub quat_z_q15: i16,
    pub torsion_angles_idx: [u16; MAX_TORSION_GROUPS],
}

const _: () = {
    assert!(size_of::<[i16; SIN_LUT_SIZE]>() == 2_048 && VINA_FULL_GRID_BYTES == 4_194_304);
    assert!(size_of::<LigandAtomQ16>() == 16 && align_of::<LigandAtomQ16>() == 4);
    assert!(offset_of!(LigandAtomQ16, x_q16) == 0 && offset_of!(LigandAtomQ16, y_q16) == 4 && offset_of!(LigandAtomQ16, z_q16) == 8);
    assert!(offset_of!(LigandAtomQ16, channel) == 12 && offset_of!(LigandAtomQ16, torsion_group) == 13 && offset_of!(LigandAtomQ16, reserved_pad) == 14);
    assert!(size_of::<TorsionBond>() == 6 && align_of::<TorsionBond>() == 2);
    assert!(offset_of!(TorsionBond, parent_atom) == 0 && offset_of!(TorsionBond, child_atom) == 2 && offset_of!(TorsionBond, torsion_group) == 4 && offset_of!(TorsionBond, reserved_pad) == 5);
    assert!(size_of::<LigandPoseQ16>() == 28 && align_of::<LigandPoseQ16>() == 4);
    assert!(offset_of!(LigandPoseQ16, tx_q16) == 0 && offset_of!(LigandPoseQ16, ty_q16) == 4 && offset_of!(LigandPoseQ16, tz_q16) == 8);
    assert!(offset_of!(LigandPoseQ16, quat_w_q15) == 12 && offset_of!(LigandPoseQ16, quat_x_q15) == 14);
    assert!(offset_of!(LigandPoseQ16, quat_y_q15) == 16 && offset_of!(LigandPoseQ16, quat_z_q15) == 18);
    assert!(offset_of!(LigandPoseQ16, torsion_angles_idx) == 20);
};

impl LigandPoseQ16 {
    pub const BYTE_LEN: usize = 28;
    pub const fn identity(tx_q16: i32, ty_q16: i32, tz_q16: i32) -> Self {
        Self { tx_q16, ty_q16, tz_q16, quat_w_q15: Q15_ONE, quat_x_q15: 0, quat_y_q15: 0, quat_z_q15: 0, torsion_angles_idx: [0; MAX_TORSION_GROUPS] }
    }
    pub fn to_le_bytes(self) -> [u8; Self::BYTE_LEN] {
        let mut o = [0u8; Self::BYTE_LEN];
        o[0..4].copy_from_slice(&self.tx_q16.to_le_bytes());
        o[4..8].copy_from_slice(&self.ty_q16.to_le_bytes());
        o[8..12].copy_from_slice(&self.tz_q16.to_le_bytes());
        o[12..14].copy_from_slice(&self.quat_w_q15.to_le_bytes());
        o[14..16].copy_from_slice(&self.quat_x_q15.to_le_bytes());
        o[16..18].copy_from_slice(&self.quat_y_q15.to_le_bytes());
        o[18..20].copy_from_slice(&self.quat_z_q15.to_le_bytes());
        for (i, &t) in self.torsion_angles_idx.iter().enumerate() {
            o[20 + i * 2..22 + i * 2].copy_from_slice(&t.to_le_bytes());
        }
        o
    }
}

/// Computes canonical `BLAKE3` payload digest binding grid, atoms, and torsion bonds to `.m64` `0x26`.
pub fn compute_docking_payload_blake3(grid: &GridView<'_>, atoms: &[LigandAtomQ16], bonds: &[TorsionBond]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-bio-pouw/m64-dock/v2\0");
    for d in [grid.dim_x, grid.dim_y, grid.dim_z, grid.channels] { h.update(&(d as u32).to_le_bytes()); }
    h.update(&grid.spacing_q16.to_le_bytes());
    for &v in grid.data { h.update(&v.to_le_bytes()); }
    h.update(&(atoms.len() as u32).to_le_bytes());
    for a in atoms {
        for v in [a.x_q16, a.y_q16, a.z_q16] { h.update(&v.to_le_bytes()); }
        h.update(&[a.channel, a.torsion_group]);
        h.update(&a.reserved_pad.to_le_bytes());
    }
    h.update(&(bonds.len() as u32).to_le_bytes());
    for b in bonds {
        h.update(&b.parent_atom.to_le_bytes());
        h.update(&b.child_atom.to_le_bytes());
        h.update(&[b.torsion_group, b.reserved_pad]);
    }
    *h.finalize().as_bytes()
}

/// Evaluates exact integer `Q16.16` trilinear interpolation in millikcal/mol at `(x, y, z)`.
pub fn trilinear_sample_q16(grid: &GridView<'_>, x_q16: i32, y_q16: i32, z_q16: i32, channel: usize) -> Result<i32, BioError> {
    if channel >= grid.channels { return Err(BioError::InvalidDimensions); }
    if x_q16 < 0 || y_q16 < 0 || z_q16 < 0 { return Err(BioError::PoseOutOfBounds); }
    let sp = i64::from(grid.spacing_q16);
    let (ux, uy, uz) = ((i64::from(x_q16) << 16) / sp, (i64::from(y_q16) << 16) / sp, (i64::from(z_q16) << 16) / sp);
    if ux > (i64::from((grid.dim_x - 1) as u32) << 16) || uy > (i64::from((grid.dim_y - 1) as u32) << 16) || uz > (i64::from((grid.dim_z - 1) as u32) << 16) {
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

fn normalize_quat_q15(w: i128, x: i128, y: i128, z: i128) -> Result<(i16, i16, i16, i16), BioError> {
    let norm_sq = (w * w + x * x + y * y + z * z) as u128;
    let norm = isqrt_u128(norm_sq) as i128;
    if norm == 0 { return Err(BioError::PoseOutOfBounds); }
    let s = |v: i128| ((v * i128::from(Q15_ONE)) / norm).clamp(-i128::from(Q15_ONE), i128::from(Q15_ONE)) as i16;
    Ok((s(w), s(x), s(y), s(z)))
}

fn quat_mul_q15(a: (i16, i16, i16, i16), b: (i16, i16, i16, i16)) -> Result<(i16, i16, i16, i16), BioError> {
    let (aw, ax, ay, az) = (i128::from(a.0), i128::from(a.1), i128::from(a.2), i128::from(a.3));
    let (bw, bx, by, bz) = (i128::from(b.0), i128::from(b.1), i128::from(b.2), i128::from(b.3));
    normalize_quat_q15(
        aw * bw - ax * bx - ay * by - az * bz,
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
    )
}

fn rotate_vec_quat_q15(v: [i64; 3], q: (i16, i16, i16, i16)) -> [i64; 3] {
    let (qw, qx, qy, qz) = (i128::from(q.0), i128::from(q.1), i128::from(q.2), i128::from(q.3));
    let (vx, vy, vz) = (i128::from(v[0]), i128::from(v[1]), i128::from(v[2]));
    let tx = 2 * (qy * vz - qz * vy);
    let ty = 2 * (qz * vx - qx * vz);
    let tz = 2 * (qx * vy - qy * vx);
    [
        (vx + ((qw * tx + (qy * tz - qz * ty)) >> 30)) as i64,
        (vy + ((qw * ty + (qz * tx - qx * tz)) >> 30)) as i64,
        (vz + ((qw * tz + (qx * ty - qy * tx)) >> 30)) as i64,
    ]
}

fn is_bonded(bonds: &[TorsionBond], i: usize, j: usize) -> bool {
    bonds.iter().any(|b| {
        let (p, c) = (usize::from(b.parent_atom), usize::from(b.child_atom));
        (p == i && c == j) || (p == j && c == i)
    })
}

/// Scores a ligand pose in exact `i32` millikcal/mol using `Q15` unit quaternion rigid rotation,
/// bond-axis quaternion torsion kinematics, intramolecular steric clash penalty, and trilinear grid lookup.
pub fn score_ligand_pose_q16(
    grid: &GridView<'_>, atoms: &[LigandAtomQ16], bonds: &[TorsionBond], pose: &LigandPoseQ16,
) -> Result<i32, BioError> {
    if atoms.is_empty() || atoms.len() > MAX_LIGAND_ATOMS { return Err(BioError::InvalidDimensions); }
    let q = (pose.quat_w_q15, pose.quat_x_q15, pose.quat_y_q15, pose.quat_z_q15);
    let norm_sq = i64::from(q.0) * i64::from(q.0) + i64::from(q.1) * i64::from(q.1)
        + i64::from(q.2) * i64::from(q.2) + i64::from(q.3) * i64::from(q.3);
    if (norm_sq - QUAT_NORM_SQ_REF).abs() > QUAT_NORM_TOL_SQ { return Err(BioError::PoseOutOfBounds); }
    let mut local = [[0i64; 3]; MAX_LIGAND_ATOMS];
    for (i, atom) in atoms.iter().enumerate() {
        if atom.reserved_pad != 0 { return Err(BioError::NonZeroPadding); }
        if usize::from(atom.channel) >= grid.channels || usize::from(atom.torsion_group) > MAX_TORSION_GROUPS {
            return Err(BioError::InvalidDimensions);
        }
        local[i] = [i64::from(atom.x_q16), i64::from(atom.y_q16), i64::from(atom.z_q16)];
    }
    for bond in bonds {
        if bond.reserved_pad != 0 { return Err(BioError::NonZeroPadding); }
        let (p, c) = (usize::from(bond.parent_atom), usize::from(bond.child_atom));
        if p >= atoms.len() || c >= atoms.len() || p == c || bond.torsion_group == 0 || usize::from(bond.torsion_group) > MAX_TORSION_GROUPS {
            return Err(BioError::InvalidDimensions);
        }
        let pivot = local[p];
        let dir = [local[c][0] - pivot[0], local[c][1] - pivot[1], local[c][2] - pivot[2]];
        let d_norm = isqrt_u128((i128::from(dir[0]).pow(2) + i128::from(dir[1]).pow(2) + i128::from(dir[2]).pow(2)) as u128) as i128;
        if d_norm == 0 { return Err(BioError::InvalidDimensions); }
        let half_idx = pose.torsion_angles_idx[usize::from(bond.torsion_group - 1)];
        let (s, c_w) = (i128::from(sin_q15(half_idx)), cos_q15(half_idx));
        let qb = (
            c_w,
            ((i128::from(dir[0]) * s) / d_norm) as i16,
            ((i128::from(dir[1]) * s) / d_norm) as i16,
            ((i128::from(dir[2]) * s) / d_norm) as i16,
        );
        for (idx, atom) in atoms.iter().enumerate() {
            if atom.torsion_group == bond.torsion_group {
                let rel = [local[idx][0] - pivot[0], local[idx][1] - pivot[1], local[idx][2] - pivot[2]];
                let rot = rotate_vec_quat_q15(rel, qb);
                local[idx] = [pivot[0] + rot[0], pivot[1] + rot[1], pivot[2] + rot[2]];
            }
        }
    }
    let mut total: i64 = 0;
    for i in 0..atoms.len() {
        for j in (i + 1)..atoms.len() {
            if is_bonded(bonds, i, j) { continue; }
            let dx = i128::from(local[i][0] - local[j][0]);
            let dy = i128::from(local[i][1] - local[j][1]);
            let dz = i128::from(local[i][2] - local[j][2]);
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 < CLASH_DIST_SQ_Q16 {
                let pen = ((CLASH_DIST_Q16 as i128 - isqrt_u128(d2 as u128) as i128) * CLASH_WEIGHT_MILLIKCAL) >> 16;
                total = total.checked_add(i64::try_from(pen).map_err(|_| BioError::ArithmeticOverflow)?).ok_or(BioError::ArithmeticOverflow)?;
            }
        }
    }
    for (i, atom) in atoms.iter().enumerate() {
        let r = rotate_vec_quat_q15(local[i], q);
        let gx = i32::try_from(r[0]).ok().and_then(|v| v.checked_add(pose.tx_q16)).ok_or(BioError::PoseOutOfBounds)?;
        let gy = i32::try_from(r[1]).ok().and_then(|v| v.checked_add(pose.ty_q16)).ok_or(BioError::PoseOutOfBounds)?;
        let gz = i32::try_from(r[2]).ok().and_then(|v| v.checked_add(pose.tz_q16)).ok_or(BioError::PoseOutOfBounds)?;
        total = total.checked_add(i64::from(trilinear_sample_q16(grid, gx, gy, gz, usize::from(atom.channel))?)).ok_or(BioError::ArithmeticOverflow)?;
    }
    i32::try_from(total).map_err(|_| BioError::ArithmeticOverflow)
}

fn pose_digest(job_id: &[u8; 32], pose: &LigandPoseQ16) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-bio-pouw/bio-b-pose/v2\0");
    h.update(job_id);
    h.update(&pose.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Runs a deterministic `SHAKE-256`-seeded `Q16.16` quaternion docking SLS walk for an [`AdmittedBioJob`].
#[allow(clippy::too_many_arguments)]
pub fn run_grid_docking_sls_trial(
    admitted: &AdmittedBioJob, dag_root: &[u8; 32], prev_pouw_hash: &[u8; 32],
    worker_id: &[u8; 32], trial_nonce: u64, grid: &GridView<'_>, atoms: &[LigandAtomQ16],
    bonds: &[TorsionBond], asert_target: &[u8; 32],
) -> Result<(BioDiscoveryWitness, LigandPoseQ16), BioError> {
    let job = admitted.job();
    if !ct_eq_32(admitted.worker_commitment_id(), worker_id) { return Err(BioError::WorkerCommitmentMismatch); }
    if job.bio_kernel_class != BioKernelClass::FixedPointGridDocking.as_u8() { return Err(BioError::UnsupportedKernelClass); }
    if job.walk_steps_per_trial < MIN_BIO_WALK_STEPS || job.walk_steps_per_trial > MAX_DOCKING_WALK_STEPS { return Err(BioError::InvalidWalkSteps); }
    let payload_hash = compute_docking_payload_blake3(grid, atoms, bonds);
    if !ct_eq_32(&payload_hash, &job.target_structure_hmc_blake3) { return Err(BioError::TargetDigestMismatch); }
    let (max_x, max_y, max_z) = (grid.max_coord_q16(grid.dim_x)?, grid.max_coord_q16(grid.dim_y)?, grid.max_coord_q16(grid.dim_z)?);
    let mut shake = Shake256::default();
    shake.update(b"qualia-bio-pouw/bio-b-dock/v2\0");
    for s in [dag_root.as_slice(), prev_pouw_hash, worker_id, &job.job_id, &payload_hash, &trial_nonce.to_le_bytes()] { shake.update(s); }
    let mut rng = XofRng::new(shake.finalize_xof());
    let (qw, qx, qy, qz) = normalize_quat_q15(
        i128::from((rng.next_u32() as i32) | 1), i128::from(rng.next_u32() as i32),
        i128::from(rng.next_u32() as i32), i128::from(rng.next_u32() as i32),
    )?;
    let seeded = LigandPoseQ16 {
        tx_q16: max_x / 2, ty_q16: max_y / 2, tz_q16: max_z / 2, quat_w_q15: qw, quat_x_q15: qx, quat_y_q15: qy, quat_z_q15: qz,
        torsion_angles_idx: core::array::from_fn(|_| (rng.next_u32() as u16) & 1_023),
    };
    let (mut cur_pose, mut cur_score) = match score_ligand_pose_q16(grid, atoms, bonds, &seeded) {
        Ok(s) => (seeded, s),
        Err(BioError::PoseOutOfBounds) => { let p = LigandPoseQ16::identity(max_x / 2, max_y / 2, max_z / 2); (p, score_ligand_pose_q16(grid, atoms, bonds, &p)?) }
        Err(e) => return Err(e),
    };
    let (mut best_pose, mut best_score) = (cur_pose, cur_score);
    let steps = job.walk_steps_per_trial;
    let mut transcript = blake3::Hasher::new();
    transcript.update(b"qualia-bio-pouw/bio-b-transcript/v2\0");
    for s in [job.job_id.as_slice(), worker_id, dag_root, prev_pouw_hash, &payload_hash, &trial_nonce.to_le_bytes(), &steps.to_le_bytes(), &cur_score.to_le_bytes(), &cur_pose.to_le_bytes()] { transcript.update(s); }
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
        let axis = rng.next_u8() & 3;
        if axis < 3 {
            let ha = da.rem_euclid(1_024) as u16;
            let (s, c) = (sin_q15(ha), cos_q15(ha));
            let dq = match axis { 0 => (c, s, 0, 0), 1 => (c, 0, s, 0), _ => (c, 0, 0, s) };
            let (nw, nx, ny, nz) = quat_mul_q15(dq, (cand.quat_w_q15, cand.quat_x_q15, cand.quat_y_q15, cand.quat_z_q15))?;
            cand.quat_w_q15 = nw; cand.quat_x_q15 = nx; cand.quat_y_q15 = ny; cand.quat_z_q15 = nz;
        } else {
            let g = rng.next_bounded(MAX_TORSION_GROUPS);
            cand.torsion_angles_idx[g] = (i32::from(cand.torsion_angles_idx[g]) + da).rem_euclid(1_024) as u16;
        }
        let draw = rng.next_u32() & 0xFFFF;
        if let Ok(cs) = score_ligand_pose_q16(grid, atoms, bonds, &cand) {
            let delta = i64::from(cs) - i64::from(cur_score);
            if delta <= 0 || draw < anneal_accept_threshold(delta, step, steps) {
                cur_pose = cand; cur_score = cs;
                if cur_score < best_score { best_score = cur_score; best_pose = cur_pose; }
            }
        }
        if (step + 1) % TRANSCRIPT_FOLD_STRIDE == 0 || step + 1 == steps {
            transcript.update(&step.to_le_bytes()); transcript.update(&cur_score.to_le_bytes());
            transcript.update(&best_score.to_le_bytes()); transcript.update(&cur_pose.to_le_bytes());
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
    admitted: &AdmittedBioJob, witness: &BioDiscoveryWitness, pose: &LigandPoseQ16,
    dag_root: &[u8; 32], prev_pouw_hash: &[u8; 32], grid: &GridView<'_>,
    atoms: &[LigandAtomQ16], bonds: &[TorsionBond], asert_target: &[u8; 32],
) -> Result<(), BioError> {
    let job = admitted.job();
    if !ct_eq_32(&job.job_id, &witness.job_id) { return Err(BioError::JobIdMismatch); }
    let known = WITNESS_FLAG_QUORUM_TICKET_WON | WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT;
    if (witness.discovery_flags & !known) != 0 { return Err(BioError::InvalidDiscoveryFlags); }
    if usize::from(witness.pose_or_rotamer_byte_len) != LigandPoseQ16::BYTE_LEN { return Err(BioError::InvalidDimensions); }
    if score_ligand_pose_q16(grid, atoms, bonds, pose)? != witness.achieved_objective_score_i32 { return Err(BioError::WitnessMismatch); }
    let (r, r_pose) = run_grid_docking_sls_trial(
        admitted, dag_root, prev_pouw_hash, &witness.worker_commitment_id, witness.winning_trial_nonce, grid, atoms, bonds, asert_target,
    )?;
    if r_pose != *pose || !ct_eq_32(&r.epoch_challenge_seed, &witness.epoch_challenge_seed)
        || !ct_eq_32(&r.walk_transcript_blake3, &witness.walk_transcript_blake3)
        || !ct_eq_32(&r.conformation_witness_blake3, &witness.conformation_witness_blake3)
        || r.achieved_objective_score_i32 != witness.achieved_objective_score_i32
        || r.discovery_flags != witness.discovery_flags
    { return Err(BioError::WitnessMismatch); }
    Ok(())
}
