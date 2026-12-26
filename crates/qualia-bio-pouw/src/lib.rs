// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` computational biology and open-medicine Tier-2 PoUW kernels (`WP-21`).

#![no_std]
#![forbid(unsafe_code)]

pub mod grid_docking;
pub mod qubo_sls;

use core::mem::{align_of, offset_of, size_of};
pub use grid_docking::{
    cos_q15, run_grid_docking_sls_trial, score_ligand_pose_q16, sin_q15, trilinear_sample_q16,
    verify_grid_docking_witness, GridView, LigandAtomQ16, LigandPoseQ16, DEFAULT_BIO_B_WALK_STEPS,
    MAX_DOCKING_WALK_STEPS, MAX_LIGAND_ATOMS, Q15_ONE, Q16_ONE, SIN_LUT_SIZE, SIN_Q15_LUT,
    VINA_CHANNELS, VINA_FULL_GRID_BYTES, VINA_FULL_GRID_DIM,
};
pub use qualia_vault::LeU128;
use qualia_vault::ct_eq_32;
pub use qubo_sls::{
    evaluate_qubo_energy, run_ofelimos_qubo_sls, verify_qubo_sls_witness,
    DEFAULT_BIO_A_WALK_STEPS, MAX_QUBO_VARS, MAX_QUBO_WALK_STEPS,
};
use shake::digest::XofReader;

pub const MAX_BIO_WORKING_SET_BYTES: u32 = 16_777_216;
pub const MAX_INLINE_WITNESS_BYTES: usize = 2_048;
pub const JOB_FLAG_ZERO_PHI_VERIFIED: u8 = 1 << 0;
pub const JOB_FLAG_OPEN_MEDICINE_COMMONS: u8 = 1 << 1;
pub const WITNESS_FLAG_QUORUM_TICKET_WON: u16 = 1 << 0;
pub const WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT: u16 = 1 << 1;
pub const SDG_03_OPEN_MEDICINE_SCREENING: u16 = 0x0004;
pub const STREAM_ID_BIO_POCKET_OR_QUBO_M64: u8 = hmc_kit::STREAM_ID_BIO_POCKET_OR_QUBO_M64;
pub const HDC_DIM_BITS: usize = 8_192;
pub const HDC_WORDS: usize = HDC_DIM_BITS / 64;
pub const HDC_CARTRIDGE_MAX_BYTES: usize = 1_048_576;
pub const MAGIC_HDC_CARTRIDGE: [u8; 4] = *b"HDC1";

/// Sub-mode selector within `qualia-pouw` Priority Tier 2 (Addendum §4.4).
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum BioKernelClass {
    RotamerGmecQuboSls = 0x01,
    RnaPseudoknotQuboSls = 0x02,
    FixedPointGridDocking = 0x03,
    BlindedM31PlmAndHdc = 0x04,
}

impl BioKernelClass {
    #[inline] pub const fn as_u8(self) -> u8 { self as u8 }
    #[inline]
    pub const fn from_u8(v: u8) -> Option<Self> {
        match v {
            0x01 => Some(Self::RotamerGmecQuboSls),
            0x02 => Some(Self::RnaPseudoknotQuboSls),
            0x03 => Some(Self::FixedPointGridDocking),
            0x04 => Some(Self::BlindedM31PlmAndHdc),
            _ => None,
        }
    }
}

/// 136-byte Biological PoUW Job Descriptor committed prior to worker dispatch.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BioPouwJobDescriptor {
    pub job_id: [u8; 32],
    pub target_structure_hmc_blake3: [u8; 32],
    pub bio_kernel_class: u8,
    pub biosafety_clearance_tier: u8,
    pub energy_unit_scale_shift: u8,
    pub reserved_flags: u8,
    pub working_set_bytes: u32,
    pub walk_steps_per_trial: u32,
    pub record_objective_score_i32: i32,
    pub bounty_pool_micro_units: LeU128,
    pub open_commons_license_qhash: u64,
    pub sponsor_entity_commitment: [u8; 32],
}

/// 176-byte Biological PoUW Ticket & Discovery Witness verified on a single CPU core.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct BioDiscoveryWitness {
    pub job_id: [u8; 32],
    pub worker_commitment_id: [u8; 32],
    pub epoch_challenge_seed: [u8; 32],
    pub winning_trial_nonce: u64,
    pub achieved_objective_score_i32: i32,
    pub pose_or_rotamer_byte_len: u16,
    pub discovery_flags: u16,
    pub conformation_witness_blake3: [u8; 32],
    pub walk_transcript_blake3: [u8; 32],
}

/// 64-byte header for an offline `<= 1 MiB` `Wellfair` (`Sphere::Selfhood`) `HDC` cartridge.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HdcSanctuaryCartridgeHeader {
    pub magic: [u8; 4], pub version: u16, pub class_count: u16,
    pub dim_bits: u32, pub payload_len: u32, pub zero_phi_flag: u8, pub reserved_pad: [u8; 7],
    pub ontology_qhash: u64, pub payload_blake3: [u8; 32],
}

impl HdcSanctuaryCartridgeHeader {
    /// Validates magic, version, `8,192`-bit width, zero-PHI flag, `<= 1 MiB` cap, and BLAKE3 digest.
    pub fn validate(&self, payload: &[u8]) -> Result<(), BioError> {
        if self.magic != MAGIC_HDC_CARTRIDGE || self.version != 1 { return Err(BioError::InvalidCartridge); }
        if self.reserved_pad != [0u8; 7] { return Err(BioError::NonZeroPadding); }
        if self.zero_phi_flag != 1 { return Err(BioError::ZeroPhiRequired); }
        if self.dim_bits != HDC_DIM_BITS as u32 || self.class_count == 0 { return Err(BioError::InvalidCartridge); }
        let expected = usize::from(self.class_count).checked_mul(HDC_WORDS * 8).ok_or(BioError::ArithmeticOverflow)?;
        if expected > HDC_CARTRIDGE_MAX_BYTES || payload.len() != expected
            || usize::try_from(self.payload_len).ok() != Some(expected)
        {
            return Err(BioError::InvalidCartridge);
        }
        if !ct_eq_32(&self.payload_blake3, blake3::hash(payload).as_bytes()) { return Err(BioError::WitnessMismatch); }
        Ok(())
    }
}

const _: () = {
    assert!(size_of::<BioPouwJobDescriptor>() == 136 && align_of::<BioPouwJobDescriptor>() == 8);
    assert!(offset_of!(BioPouwJobDescriptor, bounty_pool_micro_units) == 80);
    assert!(size_of::<BioDiscoveryWitness>() == 176 && align_of::<BioDiscoveryWitness>() == 8);
    assert!(size_of::<HdcSanctuaryCartridgeHeader>() == 64 && align_of::<HdcSanctuaryCartridgeHeader>() == 8);
    assert!(offset_of!(HdcSanctuaryCartridgeHeader, payload_blake3) == 32);
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BioError {
    UnsupportedKernelClass, InsufficientBiosafetyTier, WorkingSetExceeded, ZeroPhiRequired,
    OpenMedicineLicenseRequired, InvalidReservedFlags, TargetDigestMismatch,
    BiosecurityRejected(qualia_juris::JurisError), PouwRejected(qualia_pouw::PouwError),
    InvalidDimensions, InvalidQuboTable, InvalidAssignment, InvalidWalkSteps, InvalidDiscoveryFlags,
    JobIdMismatch, PoseOutOfBounds, NonZeroPadding, InvalidCartridge, ArithmeticOverflow, WitnessMismatch,
}

pub(crate) struct XofRng<R: XofReader> { reader: R, buf: [u8; 64], pos: usize }
impl<R: XofReader> XofRng<R> {
    pub(crate) fn new(reader: R) -> Self { Self { reader, buf: [0u8; 64], pos: 64 } }
    pub(crate) fn next_u8(&mut self) -> u8 {
        if self.pos >= self.buf.len() { self.reader.read(&mut self.buf); self.pos = 0; }
        let b = self.buf[self.pos];
        self.pos += 1;
        b
    }
    pub(crate) fn next_u32(&mut self) -> u32 {
        let mut out = [0u8; 4];
        for slot in &mut out { *slot = self.next_u8(); }
        u32::from_le_bytes(out)
    }
    pub(crate) fn next_bounded(&mut self, upper: usize) -> usize {
        if upper == 0 { 0 } else { (((u64::from(self.next_u32()) as u128) * (upper as u128)) >> 32) as usize }
    }
}

pub(crate) fn derive_epoch_challenge_seed(dag_root: &[u8; 32], prev_pouw_hash: &[u8; 32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-bio-pouw/epoch-seed/v1\0");
    h.update(dag_root);
    h.update(prev_pouw_hash);
    *h.finalize().as_bytes()
}

#[inline]
pub(crate) fn ticket_meets_target(walk_transcript_blake3: &[u8; 32], asert_target: &[u8; 32]) -> bool {
    *blake3::hash(walk_transcript_blake3).as_bytes() < *asert_target
}

#[inline]
pub(crate) fn anneal_accept_threshold(step: u32, steps: u32) -> u32 {
    if steps <= 1 { return 256; }
    let progress_q16 = (u64::from(step) << 16) / u64::from(steps - 1);
    16_384u64.saturating_sub((progress_q16 * (16_384 - 256)) >> 16) as u32
}

/// Fail-closed admission gate enforcing biosafety tier, `<= 16 MiB` fairness, zero-PHI,
/// Humanitarian Open-Medicine Commons binding, and `qualia-juris` dual-IBC clearance.
pub fn validate_bio_job_admission(
    job: &BioPouwJobDescriptor,
    biosec: &qualia_juris::BiosecurityClearanceInput<'_>,
) -> Result<(), BioError> {
    if BioKernelClass::from_u8(job.bio_kernel_class).is_none() { return Err(BioError::UnsupportedKernelClass); }
    if job.biosafety_clearance_tier < 1 { return Err(BioError::InsufficientBiosafetyTier); }
    if job.working_set_bytes == 0 || job.working_set_bytes > MAX_BIO_WORKING_SET_BYTES { return Err(BioError::WorkingSetExceeded); }
    let known = JOB_FLAG_ZERO_PHI_VERIFIED | JOB_FLAG_OPEN_MEDICINE_COMMONS;
    if (job.reserved_flags & !known) != 0 { return Err(BioError::InvalidReservedFlags); }
    if (job.reserved_flags & JOB_FLAG_ZERO_PHI_VERIFIED) == 0 { return Err(BioError::ZeroPhiRequired); }
    if (job.reserved_flags & JOB_FLAG_OPEN_MEDICINE_COMMONS) == 0 || job.open_commons_license_qhash == 0 {
        return Err(BioError::OpenMedicineLicenseRequired);
    }
    if !ct_eq_32(&job.target_structure_hmc_blake3, &biosec.target_structure_hmc_blake3) { return Err(BioError::TargetDigestMismatch); }
    qualia_juris::verify_biosecurity_ibc_clearance(biosec).map_err(BioError::BiosecurityRejected)
}

/// Kernel `BIO-C` route delegating blinded `M31` tile checks to `qualia_pouw::verify_freivalds_m31`.
#[allow(clippy::too_many_arguments)]
pub fn verify_bio_c_m31_tile(
    job: &BioPouwJobDescriptor,
    a: &[u32], b: &[u32], c_blind: &[u32], u: &[u32], v: &[u32],
    dim: usize, epoch_seed: &[u8; 32], transcript_root: &[u8; 32],
    scratch_r: &mut [u32], scratch_br: &mut [u32], scratch_vr: &mut [u32], scratch_cr: &mut [u32],
) -> Result<(), BioError> {
    if job.bio_kernel_class != BioKernelClass::BlindedM31PlmAndHdc.as_u8() { return Err(BioError::UnsupportedKernelClass); }
    if job.working_set_bytes == 0 || job.working_set_bytes > MAX_BIO_WORKING_SET_BYTES { return Err(BioError::WorkingSetExceeded); }
    let uv_bytes = dim.checked_mul(qualia_pouw::BLIND_RANK_R).and_then(|n| n.checked_mul(8)).ok_or(BioError::ArithmeticOverflow)?;
    let tile_bytes = dim.checked_mul(dim).and_then(|n| n.checked_mul(12)).and_then(|n| n.checked_add(uv_bytes)).ok_or(BioError::ArithmeticOverflow)?;
    if tile_bytes > MAX_BIO_WORKING_SET_BYTES as usize { return Err(BioError::WorkingSetExceeded); }
    qualia_pouw::verify_freivalds_m31(
        a, b, c_blind, u, v, dim, epoch_seed, transcript_root, scratch_r, scratch_br, scratch_vr, scratch_cr,
    ).map_err(BioError::PouwRejected)
}

/// Bipolar `8,192`-bit `HDC` XOR binding (`a ^ b`).
pub fn hdc_bind_xor(a: &[u64; HDC_WORDS], b: &[u64; HDC_WORDS]) -> [u64; HDC_WORDS] {
    let mut out = [0u64; HDC_WORDS];
    for i in 0..HDC_WORDS { out[i] = a[i] ^ b[i]; }
    out
}

/// Bit-exact cyclic permutation across an `8,192`-bit `HDC` hypervector.
pub fn hdc_permute_cyclic(v: &[u64; HDC_WORDS], shift_bits: usize) -> [u64; HDC_WORDS] {
    let shift = shift_bits % HDC_DIM_BITS;
    if shift == 0 { return *v; }
    let (word_shift, bit_shift) = (shift / 64, shift % 64);
    let mut out = [0u64; HDC_WORDS];
    for i in 0..HDC_WORDS {
        let lo = v[(i + HDC_WORDS - word_shift) % HDC_WORDS];
        out[i] = if bit_shift == 0 { lo } else {
            let hi = v[(i + HDC_WORDS - word_shift - 1) % HDC_WORDS];
            (lo << bit_shift) | (hi >> (64 - bit_shift))
        };
    }
    out
}

/// Deterministic integer majority-vote bundling of `8,192`-bit `HDC` hypervectors.
pub fn hdc_bundle_majority(vectors: &[[u64; HDC_WORDS]]) -> Result<[u64; HDC_WORDS], BioError> {
    if vectors.is_empty() { return Err(BioError::InvalidDimensions); }
    let n = vectors.len();
    let mut out = [0u64; HDC_WORDS];
    for w in 0..HDC_WORDS {
        let mut word = 0u64;
        for b in 0..64 {
            let mut ones = 0usize;
            for vec in vectors { ones += ((vec[w] >> b) & 1) as usize; }
            if ones * 2 > n || (ones * 2 == n && ((vectors[0][w] >> b) & 1) == 1) { word |= 1u64 << b; }
        }
        out[w] = word;
    }
    Ok(out)
}

/// Exact Hamming distance (`0..=8,192`) between two `8,192`-bit `HDC` hypervectors.
pub fn hdc_hamming_distance(a: &[u64; HDC_WORDS], b: &[u64; HDC_WORDS]) -> u32 {
    let mut dist = 0u32;
    for i in 0..HDC_WORDS { dist += (a[i] ^ b[i]).count_ones(); }
    dist
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_juris::{
        build_exclusion_proof, compute_sorted_merkle_root, ibc_clearance_message,
        BiosecurityClearanceInput, IbcClearanceAttestation, JurisError,
        CTX_IBC_BIOSECURITY_CLEARANCE, ML_DSA_65_SIG_LEN,
    };
    use qualia_vault::{compute_70_20_10_split_u128, encode_mldsa65_vk, VaultBranch, VaultMasterSeed};

    fn sample_job(class: BioKernelClass, steps: u32, record: i32) -> BioPouwJobDescriptor {
        BioPouwJobDescriptor {
            job_id: [0x11; 32], target_structure_hmc_blake3: [0xAA; 32],
            bio_kernel_class: class.as_u8(), biosafety_clearance_tier: 1, energy_unit_scale_shift: 3,
            reserved_flags: JOB_FLAG_ZERO_PHI_VERIFIED | JOB_FLAG_OPEN_MEDICINE_COMMONS,
            working_set_bytes: 2 * 1024 * 1024, walk_steps_per_trial: steps,
            record_objective_score_i32: record, bounty_pool_micro_units: LeU128::from_u64(250_000_000_000),
            open_commons_license_qhash: 0x0303_2026, sponsor_entity_commitment: [0x55; 32],
        }
    }

    fn sign_ibc(seed: u8, hmc: [u8; 32], motif: [u8; 32], root: [u8; 32], exp: u64) -> (IbcClearanceAttestation, [u8; 32]) {
        let (sk, vk) = VaultMasterSeed::from_bytes([seed; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"ibc");
        let pk = encode_mldsa65_vk(&vk);
        let id = *blake3::hash(&pk).as_bytes();
        let msg = ibc_clearance_message(&hmc, &motif, &root, &id, exp);
        let sig = sk.sign_deterministic(&msg, CTX_IBC_BIOSECURITY_CLEARANCE).unwrap();
        let mut sig_b = [0u8; ML_DSA_65_SIG_LEN];
        sig_b.copy_from_slice(sig.encode().as_slice());
        (IbcClearanceAttestation { ibc_public_key: pk, signature: sig_b, accredited_body_id: id, expiry_epoch: exp }, id)
    }

    #[test]
    fn bio_a1_a2_qubo_sls_replay_tamper_and_decoupled_flags() {
        let n = 6usize;
        let self_e = [-120i32, -80, -40, 30, -90, -50];
        let mut pair_e = [0i16; 36];
        for (i, j, w) in [(0, 1, 200i16), (1, 2, -60), (2, 4, 150), (0, 5, -90), (3, 4, -40)] {
            pair_e[i * n + j] = w; pair_e[j * n + i] = w;
        }
        let (dag, prev, worker, mut assign) = ([0x01; 32], [0x02; 32], [0x03; 32], [0u8; 6]);
        let job_a1 = sample_job(BioKernelClass::RotamerGmecQuboSls, 256, 100);
        let w_rec = run_ofelimos_qubo_sls(&job_a1, &dag, &prev, &worker, 7, &self_e, &pair_e, n, &mut assign, &[0x00; 32]).unwrap();
        assert_eq!(w_rec.discovery_flags, WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT);
        verify_qubo_sls_witness(&job_a1, &w_rec, &dag, &prev, &self_e, &pair_e, n, &assign, &[0x00; 32]).unwrap();
        let job_tkt = sample_job(BioKernelClass::RnaPseudoknotQuboSls, 256, -5_000);
        let w_tkt = run_ofelimos_qubo_sls(&job_tkt, &dag, &prev, &worker, 7, &self_e, &pair_e, n, &mut assign, &[0xFF; 32]).unwrap();
        assert_eq!(w_tkt.discovery_flags, WITNESS_FLAG_QUORUM_TICKET_WON);
        verify_qubo_sls_witness(&job_tkt, &w_tkt, &dag, &prev, &self_e, &pair_e, n, &assign, &[0xFF; 32]).unwrap();
        let mut bad_a = assign; bad_a[0] ^= 1;
        assert_eq!(verify_qubo_sls_witness(&job_tkt, &w_tkt, &dag, &prev, &self_e, &pair_e, n, &bad_a, &[0xFF; 32]), Err(BioError::WitnessMismatch));
        assert_eq!(evaluate_qubo_energy(&self_e, &pair_e, n, &[0, 2, 0, 0, 0, 0]), Err(BioError::InvalidAssignment));
        pair_e[1] = 199;
        assert_eq!(evaluate_qubo_energy(&self_e, &pair_e, n, &assign), Err(BioError::InvalidQuboTable));
    }

    #[test]
    fn bio_b_lut_bounds_trilinear_docking_and_replay() {
        assert_eq!((sin_q15(0), sin_q15(256), sin_q15(512), sin_q15(768)), (0, Q15_ONE, 0, -Q15_ONE));
        assert_eq!((cos_q15(0), cos_q15(256), cos_q15(512), cos_q15(768)), (Q15_ONE, 0, -Q15_ONE, 0));
        let ref_sq = i64::from(Q15_ONE) * i64::from(Q15_ONE);
        for a in 0u16..1_024 {
            assert_eq!(sin_q15(a), -sin_q15(a.wrapping_add(512)));
            let sq = i64::from(sin_q15(a)) * i64::from(sin_q15(a)) + i64::from(cos_q15(a)) * i64::from(cos_q15(a));
            assert!((sq - ref_sq).abs() <= 100_000);
        }
        let mut data = [0i16; 4 * 4 * 4 * VINA_CHANNELS];
        for z in 0..4usize { for y in 0..4usize { for x in 0..4usize {
            let b = ((z * 4 + y) * 4 + x) * VINA_CHANNELS;
            data[b] = ((x as i16 - 1).abs() + (y as i16 - 1).abs() + (z as i16 - 1).abs()) * 100 - 500;
            data[b + 1] = (x * 40) as i16;
        }}}
        let grid = GridView::new(4, 4, 4, VINA_CHANNELS, Q16_ONE, &data).unwrap();
        assert_eq!(trilinear_sample_q16(&grid, Q16_ONE / 2, 0, 0, 1), Ok(20));
        assert_eq!(trilinear_sample_q16(&grid, 0, 0, 0, 0), Ok(-200));
        let atoms = [
            LigandAtomQ16 { x_q16: 0, y_q16: 0, z_q16: 0, channel: 0, torsion_group: 0, reserved_pad: 0 },
            LigandAtomQ16 { x_q16: Q16_ONE / 4, y_q16: 0, z_q16: 0, channel: 1, torsion_group: 1, reserved_pad: 0 },
        ];
        let job = sample_job(BioKernelClass::FixedPointGridDocking, 256, 0);
        let (dag, prev, worker) = ([0x0A; 32], [0x0B; 32], [0x0C; 32]);
        let (w, pose) = run_grid_docking_sls_trial(&job, &dag, &prev, &worker, 9, &grid, &atoms, &[0xFF; 32]).unwrap();
        verify_grid_docking_witness(&job, &w, &pose, &dag, &prev, &grid, &atoms, &[0xFF; 32]).unwrap();
        let mut bad_w = w; bad_w.achieved_objective_score_i32 -= 1;
        assert_eq!(verify_grid_docking_witness(&job, &bad_w, &pose, &dag, &prev, &grid, &atoms, &[0xFF; 32]), Err(BioError::WitnessMismatch));
    }

    #[test]
    fn bio_c_hdc_recall_and_m31_tile_routing() {
        let (mut proto, mut noise, mut other) = ([0u64; HDC_WORDS], [0u64; HDC_WORDS], [0u64; HDC_WORDS]);
        for i in 0..HDC_WORDS {
            proto[i] = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul((i as u64) + 1);
            other[i] = 0xD1B5_4A32_D192_ED03u64.wrapping_mul((i as u64) + 7);
            noise[i] = if i % 4 == 0 { 0xFF } else { 0 };
        }
        assert_eq!(hdc_bind_xor(&hdc_bind_xor(&proto, &other), &other), proto);
        assert_eq!(hdc_permute_cyclic(&hdc_permute_cyclic(&proto, 137), HDC_DIM_BITS - 137), proto);
        let bundle = hdc_bundle_majority(&[proto, hdc_bind_xor(&proto, &noise), proto]).unwrap();
        assert_eq!(hdc_hamming_distance(&bundle, &proto), 0);
        assert!(hdc_hamming_distance(&bundle, &other) > 3_000);
        let payload = [0x42u8; HDC_WORDS * 8];
        let hdr = HdcSanctuaryCartridgeHeader {
            magic: MAGIC_HDC_CARTRIDGE, version: 1, class_count: 1, dim_bits: HDC_DIM_BITS as u32,
            payload_len: payload.len() as u32, zero_phi_flag: 1, reserved_pad: [0; 7],
            ontology_qhash: 99, payload_blake3: *blake3::hash(&payload).as_bytes(),
        };
        assert_eq!(hdr.validate(&payload), Ok(()));
        assert_eq!(HdcSanctuaryCartridgeHeader { zero_phi_flag: 0, ..hdr }.validate(&payload), Err(BioError::ZeroPhiRequired));

        let (dim, seed) = (4usize, [0x77; 32]);
        let a = [1u32, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let b = [16u32, 15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1];
        let (mut u, mut v, mut c) = ([0u32; 16], [0u32; 16], [0u32; 16]);
        qualia_pouw::expand_low_rank_blinding(&seed, dim, &mut u, &mut v).unwrap();
        qualia_pouw::blinded_m31_gemm(&a, &b, &u, &v, dim, &mut c).unwrap();
        let root = qualia_pouw::compute_freivalds_transcript_root(&seed, dim, &c);
        let (mut r, mut br, mut vr, mut cr) = ([0u32; 4], [0u32; 4], [0u32; 4], [0u32; 4]);
        let job = sample_job(BioKernelClass::BlindedM31PlmAndHdc, 1, 0);
        assert_eq!(verify_bio_c_m31_tile(&job, &a, &b, &c, &u, &v, dim, &seed, &root, &mut r, &mut br, &mut vr, &mut cr), Ok(()));
        c[0] ^= 1;
        let bad_root = qualia_pouw::compute_freivalds_transcript_root(&seed, dim, &c);
        assert_eq!(verify_bio_c_m31_tile(&job, &a, &b, &c, &u, &v, dim, &seed, &bad_root, &mut r, &mut br, &mut vr, &mut cr), Err(BioError::PouwRejected(qualia_pouw::PouwError::FreivaldsRejected)));
    }

    #[test]
    fn admission_fail_closed_and_sheet5_recoupment_split() {
        let toxins = [[0x20u8; 32], [0x40; 32], [0x60; 32]];
        let root = compute_sorted_merkle_root(&toxins).unwrap();
        let safe_motif = [0x30u8; 32];
        let proof = build_exclusion_proof(&toxins, &safe_motif).unwrap();
        let job = sample_job(BioKernelClass::RotamerGmecQuboSls, 256, 0);
        let (att1, id1) = sign_ibc(1, job.target_structure_hmc_blake3, safe_motif, root, 500);
        let (att2, id2) = sign_ibc(2, job.target_structure_hmc_blake3, safe_motif, root, 500);
        let trusted = [id1, id2];
        let ok_in = BiosecurityClearanceInput {
            target_structure_hmc_blake3: job.target_structure_hmc_blake3, motif_digest: safe_motif,
            toxin_exclusion_root: root, toxin_exclusion_proof: &proof, zero_phi_verified: true,
            now_epoch: 100, trusted_ibc_pk_digests: &trusted, attestations: &[att1.clone(), att2],
        };
        assert_eq!(validate_bio_job_admission(&job, &ok_in), Ok(()));
        assert_eq!(validate_bio_job_admission(&job, &BiosecurityClearanceInput { attestations: &[], ..ok_in }), Err(BioError::BiosecurityRejected(JurisError::InsufficientIbcClearances)));
        assert_eq!(validate_bio_job_admission(&job, &BiosecurityClearanceInput { attestations: &[att1], ..ok_in }), Err(BioError::BiosecurityRejected(JurisError::InsufficientIbcClearances)));
        assert_eq!(validate_bio_job_admission(&job, &BiosecurityClearanceInput { motif_digest: [0x40; 32], ..ok_in }), Err(BioError::BiosecurityRejected(JurisError::InvalidMerkleProof)));
        assert_eq!(validate_bio_job_admission(&BioPouwJobDescriptor { reserved_flags: JOB_FLAG_OPEN_MEDICINE_COMMONS, ..job }, &ok_in), Err(BioError::ZeroPhiRequired));
        assert_eq!(validate_bio_job_admission(&BioPouwJobDescriptor { biosafety_clearance_tier: 0, ..job }, &ok_in), Err(BioError::InsufficientBiosafetyTier));
        assert_eq!(validate_bio_job_admission(&BioPouwJobDescriptor { open_commons_license_qhash: 0, ..job }, &ok_in), Err(BioError::OpenMedicineLicenseRequired));
        let (wet_lab, upstream, coop) = compute_70_20_10_split_u128(LeU128::from_u64(250_000)).unwrap();
        assert_eq!((wet_lab.to_u128(), upstream.to_u128(), coop.to_u128()), (175_000, 50_000, 25_000));
        assert_eq!((STREAM_ID_BIO_POCKET_OR_QUBO_M64, SDG_03_OPEN_MEDICINE_SCREENING), (0x26, 0x0004));
    }
}
