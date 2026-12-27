// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` computational biology and open-medicine Tier-2 PoUW kernels (`WP-21`).

#![no_std]
#![forbid(unsafe_code)]

pub mod grid_docking;
pub mod hdc;
pub mod qubo_sls;

use core::mem::{align_of, offset_of, size_of};
pub use grid_docking::{
    compute_docking_payload_blake3, cos_q15, isqrt_u128, run_grid_docking_sls_trial,
    score_ligand_pose_q16, sin_q15, trilinear_sample_q16, verify_grid_docking_witness, GridView,
    LigandAtomQ16, LigandPoseQ16, TorsionBond, DEFAULT_BIO_B_WALK_STEPS, MAX_DOCKING_WALK_STEPS,
    MAX_LIGAND_ATOMS, MAX_TORSION_GROUPS, Q15_ONE, Q16_ONE, SIN_LUT_SIZE, SIN_Q15_LUT,
    VINA_CHANNELS, VINA_FULL_GRID_BYTES, VINA_FULL_GRID_DIM,
};
pub use hdc::{
    hdc_bind_xor, hdc_bundle_majority, hdc_cartridge_signing_digest, hdc_classify_nearest,
    hdc_hamming_distance, hdc_permute_cyclic, verify_hdc_cartridge_signed, HdcClassifyResult,
    HdcSanctuaryCartridgeHeader, CTX_HDC_SANCTUARY_CARTRIDGE, HDC_CARTRIDGE_MAX_BYTES,
    HDC_DIM_BITS, HDC_PROTOTYPE_BYTES, HDC_WORDS, MAGIC_HDC_CARTRIDGE,
};
use ml_dsa::{MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_vault::ct_eq_32;
pub use qualia_vault::LeU128;
pub use qubo_sls::{
    check_qubo_assignment_constraints, compute_qubo_payload_blake3, evaluate_qubo_energy,
    run_ofelimos_qubo_sls, validate_qubo_constraint_spec, verify_qubo_sls_witness,
    QuboConstraintSpec, QuboSlsScratch, DEFAULT_BIO_A_WALK_STEPS, MAX_QUBO_VARS,
    MAX_QUBO_WALK_STEPS,
};
use shake::digest::XofReader;

pub const MAX_BIO_WORKING_SET_BYTES: u32 = 16_777_216;
pub const MAX_INLINE_WITNESS_BYTES: usize = 2_048;
/// Minimum SLS walk steps per trial (blocks 1-step grinding).
pub const MIN_BIO_WALK_STEPS: u32 = 256;
/// Pre-commitment lead time in epochs (`admit_epoch + 2 <= current_epoch`).
pub const MIN_WORKER_PRECOMMIT_EPOCHS: u64 = 2;
pub const JOB_FLAG_ZERO_PHI_VERIFIED: u8 = 1 << 0;
pub const JOB_FLAG_OPEN_MEDICINE_COMMONS: u8 = 1 << 1;
pub const WITNESS_FLAG_QUORUM_TICKET_WON: u16 = 1 << 0;
pub const WITNESS_FLAG_NEW_GLOBAL_RECORD_HIT: u16 = 1 << 1;
pub const SDG_03_OPEN_MEDICINE_SCREENING: u16 = 0x0004;
pub const STREAM_ID_BIO_POCKET_OR_QUBO_M64: u8 = hmc_kit::STREAM_ID_BIO_POCKET_OR_QUBO_M64;

/// Integer `exp(-x)` lookup table in Q16 at knots `x = 0.0, 0.5, ..., 8.0`.
const EXP_NEG_HALF_Q16: [u32; 17] = [
    65_536, 39_750, 24_109, 14_623, 8_869, 5_380, 3_263, 1_979, 1_200,
    728, 442, 268, 162, 99, 60, 36, 22,
];

/// Sub-mode selector within `qualia-pouw` Priority Tier 2.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum BioKernelClass {
    RotamerGmecQuboSls = 0x01,
    RnaPseudoknotQuboSls = 0x02,
    FixedPointGridDocking = 0x03,
    BlindedM31PlmAndHdc = 0x04,
}

impl BioKernelClass {
    #[inline]
    pub const fn as_u8(self) -> u8 { self as u8 }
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

const _: () = {
    assert!(size_of::<BioPouwJobDescriptor>() == 136 && align_of::<BioPouwJobDescriptor>() == 8);
    assert!(offset_of!(BioPouwJobDescriptor, job_id) == 0);
    assert!(offset_of!(BioPouwJobDescriptor, target_structure_hmc_blake3) == 32);
    assert!(offset_of!(BioPouwJobDescriptor, bio_kernel_class) == 64);
    assert!(offset_of!(BioPouwJobDescriptor, biosafety_clearance_tier) == 65);
    assert!(offset_of!(BioPouwJobDescriptor, energy_unit_scale_shift) == 66);
    assert!(offset_of!(BioPouwJobDescriptor, reserved_flags) == 67);
    assert!(offset_of!(BioPouwJobDescriptor, working_set_bytes) == 68);
    assert!(offset_of!(BioPouwJobDescriptor, walk_steps_per_trial) == 72);
    assert!(offset_of!(BioPouwJobDescriptor, record_objective_score_i32) == 76);
    assert!(offset_of!(BioPouwJobDescriptor, bounty_pool_micro_units) == 80);
    assert!(offset_of!(BioPouwJobDescriptor, open_commons_license_qhash) == 96);
    assert!(offset_of!(BioPouwJobDescriptor, sponsor_entity_commitment) == 104);

    assert!(size_of::<BioDiscoveryWitness>() == 176 && align_of::<BioDiscoveryWitness>() == 8);
    assert!(offset_of!(BioDiscoveryWitness, job_id) == 0);
    assert!(offset_of!(BioDiscoveryWitness, worker_commitment_id) == 32);
    assert!(offset_of!(BioDiscoveryWitness, epoch_challenge_seed) == 64);
    assert!(offset_of!(BioDiscoveryWitness, winning_trial_nonce) == 96);
    assert!(offset_of!(BioDiscoveryWitness, achieved_objective_score_i32) == 104);
    assert!(offset_of!(BioDiscoveryWitness, pose_or_rotamer_byte_len) == 108);
    assert!(offset_of!(BioDiscoveryWitness, discovery_flags) == 110);
    assert!(offset_of!(BioDiscoveryWitness, conformation_witness_blake3) == 112);
    assert!(offset_of!(BioDiscoveryWitness, walk_transcript_blake3) == 144);
};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BioError {
    UnsupportedKernelClass, InsufficientBiosafetyTier, WorkingSetExceeded, ZeroPhiRequired,
    OpenMedicineLicenseRequired, InvalidReservedFlags, TargetDigestMismatch,
    BiosecurityRejected(qualia_juris::JurisError), PouwRejected(qualia_pouw::PouwError),
    HmcRejected(hmc_kit::HmcError), MissingBioBrick, MissingWorkerCommitment,
    WorkerCommitmentMismatch, PrecommitDelayNotMet, InvalidDimensions, InvalidQuboTable,
    InvalidAssignment, ConstraintViolation, InvalidWalkSteps, InvalidDiscoveryFlags,
    JobIdMismatch, PoseOutOfBounds, NonZeroPadding, InvalidCartridge,
    UntrustedCartridgeIssuer, InvalidCartridgeSignature, ArithmeticOverflow, WitnessMismatch,
}

/// Capability token proving a [`BioPouwJobDescriptor`] cleared biosafety, dual-IBC `ML-DSA-65`,
/// zero-PHI, Open-Medicine Commons, and 2-epoch worker pre-commitment checks.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AdmittedBioJob {
    job: BioPouwJobDescriptor,
    worker_commitment_id: [u8; 32],
    admit_epoch: u64,
    current_epoch: u64,
}

impl AdmittedBioJob {
    #[inline] pub const fn job(&self) -> &BioPouwJobDescriptor { &self.job }
    #[inline] pub const fn worker_commitment_id(&self) -> &[u8; 32] { &self.worker_commitment_id }
    #[inline] pub const fn admit_epoch(&self) -> u64 { self.admit_epoch }
    #[inline] pub const fn current_epoch(&self) -> u64 { self.current_epoch }
    #[inline] pub const fn target_hmc_blake3(&self) -> &[u8; 32] { &self.job.target_structure_hmc_blake3 }
}

pub(crate) struct XofRng<R: XofReader> { reader: R, buf: [u8; 64], pos: usize }
impl<R: XofReader> XofRng<R> {
    pub(crate) fn new(reader: R) -> Self { Self { reader, buf: [0u8; 64], pos: 64 } }
    pub(crate) fn next_u8(&mut self) -> u8 {
        if self.pos >= self.buf.len() { self.reader.read(&mut self.buf); self.pos = 0; }
        let b = self.buf[self.pos]; self.pos += 1; b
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

/// Metropolis acceptance probability threshold in `[0, 65_536]` using integer Q16 `exp(-delta / T)`.
/// Large positive `delta_energy` is exponentially suppressed toward `0`.
pub fn anneal_accept_threshold(delta_energy: i64, step: u32, steps: u32) -> u32 {
    if delta_energy <= 0 { return 65_536; }
    let temp: u64 = if steps <= 1 {
        16
    } else {
        let progress_q16 = (u64::from(step) << 16) / u64::from(steps - 1);
        1_024u64.saturating_sub((progress_q16 * (1_024 - 16)) >> 16).max(16)
    };
    let x_q8 = ((delta_energy as u128) << 8) / u128::from(temp);
    if x_q8 >= 16u128 << 7 { return 0; }
    let idx = (x_q8 >> 7) as usize;
    let frac = (x_q8 & 0x7F) as u32;
    let (y0, y1) = (EXP_NEG_HALF_Q16[idx], EXP_NEG_HALF_Q16[idx + 1]);
    y0 - (((y0 - y1) * frac) >> 7)
}

/// Fail-closed admission gate constructing an [`AdmittedBioJob`] after verifying biosafety tier,
/// `<= 16 MiB` working set, minimum walk steps, zero-PHI, Open-Medicine Commons binding,
/// `qualia_juris::verify_biosecurity_ibc_clearance`, and 2-epoch worker pre-commitment.
pub fn validate_bio_job_admission(
    job: &BioPouwJobDescriptor,
    biosec: &qualia_juris::BiosecurityClearanceInput<'_>,
    worker_commitment_id: [u8; 32],
    admit_epoch: u64,
    current_epoch: u64,
) -> Result<AdmittedBioJob, BioError> {
    let class = BioKernelClass::from_u8(job.bio_kernel_class).ok_or(BioError::UnsupportedKernelClass)?;
    if job.biosafety_clearance_tier < 1 { return Err(BioError::InsufficientBiosafetyTier); }
    if job.working_set_bytes == 0 || job.working_set_bytes > MAX_BIO_WORKING_SET_BYTES { return Err(BioError::WorkingSetExceeded); }
    if matches!(class, BioKernelClass::RotamerGmecQuboSls | BioKernelClass::RnaPseudoknotQuboSls | BioKernelClass::FixedPointGridDocking)
        && job.walk_steps_per_trial < MIN_BIO_WALK_STEPS
    { return Err(BioError::InvalidWalkSteps); }
    let known = JOB_FLAG_ZERO_PHI_VERIFIED | JOB_FLAG_OPEN_MEDICINE_COMMONS;
    if (job.reserved_flags & !known) != 0 { return Err(BioError::InvalidReservedFlags); }
    if (job.reserved_flags & JOB_FLAG_ZERO_PHI_VERIFIED) == 0 { return Err(BioError::ZeroPhiRequired); }
    if (job.reserved_flags & JOB_FLAG_OPEN_MEDICINE_COMMONS) == 0 || job.open_commons_license_qhash == 0 {
        return Err(BioError::OpenMedicineLicenseRequired);
    }
    if worker_commitment_id == [0u8; 32] { return Err(BioError::MissingWorkerCommitment); }
    let ready_epoch = admit_epoch.checked_add(MIN_WORKER_PRECOMMIT_EPOCHS).ok_or(BioError::ArithmeticOverflow)?;
    if current_epoch < ready_epoch { return Err(BioError::PrecommitDelayNotMet); }
    if !ct_eq_32(&job.target_structure_hmc_blake3, &biosec.target_structure_hmc_blake3) { return Err(BioError::TargetDigestMismatch); }
    qualia_juris::verify_biosecurity_ibc_clearance(biosec).map_err(BioError::BiosecurityRejected)?;
    Ok(AdmittedBioJob { job: *job, worker_commitment_id, admit_epoch, current_epoch })
}

/// Parses and verifies a signed Tier-B `.hmc` container carrying `STREAM_ID_BIO_POCKET_OR_QUBO_M64` (`0x26`),
/// enforces a pinned `issuer_vk` digest (empty pin lists fail closed), and binds payload `BLAKE3` to `admitted`.
pub fn extract_verified_bio_m64_payload<'a>(
    hmc_container: &'a [u8],
    issuer_vk: &MlDsaVerifyingKey<MlDsa65>,
    trusted_issuer_pk_digests: &[[u8; 32]],
    admitted: &AdmittedBioJob,
) -> Result<&'a [u8], BioError> {
    let vk_digest = *blake3::hash(&qualia_vault::encode_mldsa65_vk(issuer_vk)).as_bytes();
    let mut pinned = false;
    for t in trusted_issuer_pk_digests {
        if *t != [0u8; 32] { pinned |= ct_eq_32(&vk_digest, t); }
    }
    if !pinned { return Err(BioError::UntrustedCartridgeIssuer); }
    let verified = hmc_kit::verify_tier_b_hmc(hmc_container, issuer_vk).map_err(BioError::HmcRejected)?;
    let payload = verified.chunk_payload(hmc_container, STREAM_ID_BIO_POCKET_OR_QUBO_M64).ok_or(BioError::MissingBioBrick)?;
    if !ct_eq_32(blake3::hash(payload).as_bytes(), admitted.target_hmc_blake3()) {
        return Err(BioError::TargetDigestMismatch);
    }
    Ok(payload)
}

/// Computes canonical `BLAKE3` payload digest binding `BIO-C` input tiles `(dim, a, b)` to `.m64` `0x26`.
pub fn compute_bio_c_payload_blake3(dim: usize, a: &[u32], b: &[u32]) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-bio-pouw/m64-bioc/v2\0");
    h.update(&(dim as u64).to_le_bytes());
    for &x in a { h.update(&x.to_le_bytes()); }
    for &y in b { h.update(&y.to_le_bytes()); }
    *h.finalize().as_bytes()
}

/// Kernel `BIO-C` route requiring an [`AdmittedBioJob`], exact `.m64` tile digest binding,
/// `tile_bytes <= job.working_set_bytes`, and epoch-blinded `qualia_pouw::verify_freivalds_m31`.
#[allow(clippy::too_many_arguments)]
pub fn verify_bio_c_m31_tile(
    admitted: &AdmittedBioJob,
    a: &[u32], b: &[u32], c_blind: &[u32], u: &[u32], v: &[u32],
    dim: usize, epoch_seed: &[u8; 32], transcript_root: &[u8; 32],
    scratch_r: &mut [u32], scratch_br: &mut [u32], scratch_vr: &mut [u32], scratch_cr: &mut [u32],
) -> Result<(), BioError> {
    let job = admitted.job();
    if job.bio_kernel_class != BioKernelClass::BlindedM31PlmAndHdc.as_u8() { return Err(BioError::UnsupportedKernelClass); }
    let uv_bytes = dim.checked_mul(qualia_pouw::BLIND_RANK_R).and_then(|n| n.checked_mul(8)).ok_or(BioError::ArithmeticOverflow)?;
    let tile_bytes = dim.checked_mul(dim).and_then(|n| n.checked_mul(12)).and_then(|n| n.checked_add(uv_bytes)).ok_or(BioError::ArithmeticOverflow)?;
    if tile_bytes > job.working_set_bytes as usize || tile_bytes > MAX_BIO_WORKING_SET_BYTES as usize {
        return Err(BioError::WorkingSetExceeded);
    }
    if !ct_eq_32(&compute_bio_c_payload_blake3(dim, a, b), &job.target_structure_hmc_blake3) {
        return Err(BioError::TargetDigestMismatch);
    }
    qualia_pouw::verify_freivalds_m31(
        a, b, c_blind, u, v, dim, epoch_seed, transcript_root, scratch_r, scratch_br, scratch_vr, scratch_cr,
    ).map_err(BioError::PouwRejected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_juris::{
        build_exclusion_proof, compute_sorted_merkle_root, ibc_clearance_message,
        BiosecurityClearanceInput, IbcClearanceAttestation, CTX_IBC_BIOSECURITY_CLEARANCE,
        ML_DSA_65_SIG_LEN,
    };
    use qualia_vault::{encode_mldsa65_vk, VaultBranch, VaultMasterSeed};

    fn sign_ibc(seed: u8, hmc: [u8; 32], motif: [u8; 32], root: [u8; 32], exp: u64) -> (IbcClearanceAttestation, [u8; 32]) {
        let (sk, vk) = VaultMasterSeed::from_bytes([seed; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 1, b"ibc");
        let pk = encode_mldsa65_vk(&vk);
        let id = *blake3::hash(&pk).as_bytes();
        let sig = sk.sign_deterministic(&ibc_clearance_message(&hmc, &motif, &root, &id, exp), CTX_IBC_BIOSECURITY_CLEARANCE).unwrap();
        let mut sig_b = [0u8; ML_DSA_65_SIG_LEN];
        sig_b.copy_from_slice(sig.encode().as_slice());
        (IbcClearanceAttestation { ibc_public_key: pk, signature: sig_b, accredited_body_id: id, expiry_epoch: exp }, id)
    }

    fn admit(class: BioKernelClass, target: [u8; 32], steps: u32, record: i32, worker: [u8; 32]) -> AdmittedBioJob {
        let job = BioPouwJobDescriptor {
            job_id: [0x11; 32], target_structure_hmc_blake3: target, bio_kernel_class: class.as_u8(),
            biosafety_clearance_tier: 1, energy_unit_scale_shift: 3,
            reserved_flags: JOB_FLAG_ZERO_PHI_VERIFIED | JOB_FLAG_OPEN_MEDICINE_COMMONS,
            working_set_bytes: 2 * 1024 * 1024, walk_steps_per_trial: steps, record_objective_score_i32: record,
            bounty_pool_micro_units: LeU128::from_u64(250_000), open_commons_license_qhash: 0x0303_2026,
            sponsor_entity_commitment: [0x55; 32],
        };
        let toxins = [[0x20u8; 32], [0x60u8; 32]];
        let root = compute_sorted_merkle_root(&toxins).unwrap();
        let proof = build_exclusion_proof(&toxins, &[0x30u8; 32]).unwrap();
        let ((a1, id1), (a2, id2)) = (sign_ibc(1, target, [0x30; 32], root, 500), sign_ibc(2, target, [0x30; 32], root, 500));
        let trusted = [id1, id2];
        let bio = BiosecurityClearanceInput {
            target_structure_hmc_blake3: target, motif_digest: [0x30; 32], toxin_exclusion_root: root,
            toxin_exclusion_proof: &proof, zero_phi_verified: true, now_epoch: 100,
            trusted_ibc_pk_digests: &trusted, attestations: &[a1, a2],
        };
        assert_eq!(validate_bio_job_admission(&job, &bio, worker, 99, 100), Err(BioError::PrecommitDelayNotMet));
        validate_bio_job_admission(&job, &bio, worker, 98, 100).unwrap()
    }

    #[test]
    fn anneal_suppresses_large_uphill_and_qubo_a1_a2_enforced() {
        assert_eq!(anneal_accept_threshold(-10, 0, 256), 65_536);
        assert!(anneal_accept_threshold(10, 0, 256) > anneal_accept_threshold(10_000, 0, 256));
        assert_eq!(anneal_accept_threshold(100_000, 255, 256), 0);

        let self_e = [-120i32, -80, -40, 30, -90, -50];
        let mut pair_e = [0i16; 36];
        for (i, j, w) in [(0, 1, 200i16), (1, 2, -60), (2, 4, 150), (0, 5, -90), (3, 4, -40)] { pair_e[i * 6 + j] = w; pair_e[j * 6 + i] = w; }
        let groups = [0u16, 0, 1, 1, 2, 2];
        let dee = [0u8, 0, 0, 1, 0, 0];
        let spec_a1 = QuboConstraintSpec::RotamerOneHot { group_ids: &groups, dee_eliminated: &dee };
        let h_a1 = compute_qubo_payload_blake3(&self_e, &pair_e, 6, &spec_a1);
        let worker = [0x03; 32];
        let adm_a1 = admit(BioKernelClass::RotamerGmecQuboSls, h_a1, 256, 100, worker);
        let (mut a, mut ba, mut lh, mut tb, mut out, mut rep) = ([0u8; 6], [0u8; 6], [0i32; 6], [0u32; 6], [0u8; 6], [0u8; 6]);
        let mut sc = QuboSlsScratch { assign: &mut a, best_assign: &mut ba, local_h: &mut lh, tabu_until: &mut tb };
        let w = run_ofelimos_qubo_sls(&adm_a1, &[1; 32], &[2; 32], &worker, 7, &self_e, &pair_e, 6, &spec_a1, &mut sc, &mut out, &[0xFF; 32]).unwrap();
        assert_eq!(out[3], 0);
        verify_qubo_sls_witness(&adm_a1, &w, &[1; 32], &[2; 32], &self_e, &pair_e, 6, &spec_a1, &mut sc, &mut rep, &out, &[0xFF; 32]).unwrap();

        let conflicts = [(0u16, 1u16), (2, 4)];
        let spec_a2 = QuboConstraintSpec::RnaStemConflicts { conflict_pairs: &conflicts };
        let adm_a2 = admit(BioKernelClass::RnaPseudoknotQuboSls, compute_qubo_payload_blake3(&self_e, &pair_e, 6, &spec_a2), 256, 0, worker);
        let w2 = run_ofelimos_qubo_sls(&adm_a2, &[1; 32], &[2; 32], &worker, 9, &self_e, &pair_e, 6, &spec_a2, &mut sc, &mut out, &[0xFF; 32]).unwrap();
        assert!(!(out[0] == 1 && out[1] == 1) && !(out[2] == 1 && out[4] == 1));
        verify_qubo_sls_witness(&adm_a2, &w2, &[1; 32], &[2; 32], &self_e, &pair_e, 6, &spec_a2, &mut sc, &mut rep, &out, &[0xFF; 32]).unwrap();
    }

    #[test]
    fn docking_quaternion_clash_hdc_and_bioc_m64_binding() {
        let mut data = [0i16; 4 * 4 * 4 * VINA_CHANNELS];
        for z in 0..4usize { for y in 0..4usize { for x in 0..4usize { data[((z * 4 + y) * 4 + x) * VINA_CHANNELS] = -200; } } }
        let grid = GridView::new(4, 4, 4, VINA_CHANNELS, Q16_ONE, &data).unwrap();
        let atoms = [
            LigandAtomQ16 { x_q16: 0, y_q16: 0, z_q16: 0, channel: 0, torsion_group: 0, reserved_pad: 0 },
            LigandAtomQ16 { x_q16: Q16_ONE / 2, y_q16: 0, z_q16: 0, channel: 0, torsion_group: 0, reserved_pad: 0 },
            LigandAtomQ16 { x_q16: Q16_ONE / 10, y_q16: 0, z_q16: 0, channel: 0, torsion_group: 1, reserved_pad: 0 },
        ];
        let bonds = [TorsionBond { parent_atom: 0, child_atom: 1, torsion_group: 1, reserved_pad: 0 }];
        let clash_score = score_ligand_pose_q16(&grid, &atoms, &bonds, &LigandPoseQ16::identity(Q16_ONE, Q16_ONE, Q16_ONE)).unwrap();
        assert!(clash_score > -600);
        let worker = [0x0C; 32];
        let adm_b = admit(BioKernelClass::FixedPointGridDocking, compute_docking_payload_blake3(&grid, &atoms, &bonds), 256, 0, worker);
        let (wb, pose) = run_grid_docking_sls_trial(&adm_b, &[0xA; 32], &[0xB; 32], &worker, 5, &grid, &atoms, &bonds, &[0xFF; 32]).unwrap();
        verify_grid_docking_witness(&adm_b, &wb, &pose, &[0xA; 32], &[0xB; 32], &grid, &atoms, &bonds, &[0xFF; 32]).unwrap();

        let (sk, vk) = VaultMasterSeed::from_bytes([0x44; 32]).derive_mldsa65_keypair(VaultBranch::EsgsAndCommons, 3, b"hdc");
        let pk = encode_mldsa65_vk(&vk);
        let mut payload = [0u8; HDC_PROTOTYPE_BYTES * 2];
        payload[..HDC_PROTOTYPE_BYTES].fill(0x0F);
        payload[HDC_PROTOTYPE_BYTES..].fill(0xF0);
        let hdr = HdcSanctuaryCartridgeHeader { magic: MAGIC_HDC_CARTRIDGE, version: 1, class_count: 2, dim_bits: HDC_DIM_BITS as u32, payload_len: payload.len() as u32, zero_phi_flag: 1, reserved_pad: [0; 7], ontology_qhash: 9, payload_blake3: *blake3::hash(&payload).as_bytes() };
        let sig = sk.sign_deterministic(&hdc_cartridge_signing_digest(&hdr), CTX_HDC_SANCTUARY_CARTRIDGE).unwrap();
        let mut sb = [0u8; ML_DSA_65_SIG_LEN]; sb.copy_from_slice(sig.encode().as_slice());
        verify_hdc_cartridge_signed(&hdr, &payload, &pk, &sb, &[*blake3::hash(&pk).as_bytes()]).unwrap();
        assert_eq!(hdc_classify_nearest(&hdr, &payload, &[0x0F0F_0F0F_0F0F_0F0F; HDC_WORDS]).unwrap(), HdcClassifyResult::Unique { class_index: 0, distance: 0 });
        assert!(matches!(hdc_classify_nearest(&hdr, &payload, &[0x00FF_00FF_00FF_00FF; HDC_WORDS]).unwrap(), HdcClassifyResult::AmbiguousTie { .. }));

        let (dim, seed) = (4usize, [0x77; 32]);
        let (a, b) = ([1u32; 16], [2u32; 16]);
        let (mut u, mut v, mut c) = ([0u32; 16], [0u32; 16], [0u32; 16]);
        qualia_pouw::expand_low_rank_blinding(&seed, dim, &mut u, &mut v).unwrap();
        qualia_pouw::blinded_m31_gemm(&a, &b, &u, &v, dim, &mut c).unwrap();
        let root = qualia_pouw::compute_freivalds_transcript_root(&seed, dim, &a, &b, &u, &v, &c);
        let adm_c = admit(BioKernelClass::BlindedM31PlmAndHdc, compute_bio_c_payload_blake3(dim, &a, &b), 256, 0, worker);
        let (mut r, mut br, mut vr, mut cr) = ([0u32; 4], [0u32; 4], [0u32; 4], [0u32; 4]);
        verify_bio_c_m31_tile(&adm_c, &a, &b, &c, &u, &v, dim, &seed, &root, &mut r, &mut br, &mut vr, &mut cr).unwrap();

        let brick = [0x5Au8; 128];
        let mut hmc_buf = [0u8; 16_384];
        let written = hmc_kit::write_tier_b_hmc(
            &[hmc_kit::HmcStreamInput { stream_id: STREAM_ID_BIO_POCKET_OR_QUBO_M64, codec: 0, flags: 0, stride_bytes: 2, payload: &brick }],
            1, 0, &sk, &vk, &mut hmc_buf,
        ).unwrap();
        let adm_hmc = admit(BioKernelClass::FixedPointGridDocking, *blake3::hash(&brick).as_bytes(), 256, 0, worker);
        let issuer_pin = [*blake3::hash(&pk).as_bytes()];
        assert_eq!(extract_verified_bio_m64_payload(&hmc_buf[..written], &vk, &[], &adm_hmc), Err(BioError::UntrustedCartridgeIssuer));
        assert_eq!(extract_verified_bio_m64_payload(&hmc_buf[..written], &vk, &[[0x99; 32]], &adm_hmc), Err(BioError::UntrustedCartridgeIssuer));
        assert_eq!(extract_verified_bio_m64_payload(&hmc_buf[..written], &vk, &issuer_pin, &adm_hmc), Ok(&brick[..]));
        assert_eq!(extract_verified_bio_m64_payload(&hmc_buf[..written], &vk, &issuer_pin, &adm_b), Err(BioError::TargetDigestMismatch));
    }
}
