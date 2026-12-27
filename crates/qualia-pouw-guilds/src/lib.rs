// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Multi-Guild Useful PoUW Commons scheduler, Joule-normalized ASERT floors,
//! canonical `V1`–`V4` verifiers, and zero-copy charter ABI (`WP-22`).

#![no_std]
#![forbid(unsafe_code)]
#[cfg(feature = "alloc")]
extern crate alloc;

pub mod lrat;
pub mod verifiers;

use core::mem::{align_of, offset_of, size_of};
use anvil_core::power::DeterministicInstructionEstimator;
use ml_dsa::{EncodedSignature, MlDsa65, Signature as MlDsaSignature};
use qualia_juris::MerkleInclusionProof;
use qualia_vault::{ct_eq_32, decode_mldsa65_vk, q_hash};
pub use qualia_vault::{LeU128, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};
pub use verifiers::{
    compute_lrat_proof_commitment, eval_qubo_energy, parse_lrat_text_into, run_v3_int_sls_walk,
    verify_v1_fri_stark, verify_v2_m31_freivalds, verify_v3_int_sls_trajectory,
    verify_v4_lrat_proof_check, LratClause, LratClauseSlot, LratProofStep, ParsedLratStep,
    SlsWalkSpec, V3SlsChallenge, MAX_SLS_STEPS, MIN_SLS_STEPS, SLS_TRANSCRIPT_SAMPLE_INTERVAL,
};

pub const VERIFIER_FRI_STARK: u16 = 0x0001;
pub const VERIFIER_M31_FREIVALDS: u16 = 0x0002;
pub const VERIFIER_INT_SLS_TRAJECTORY: u16 = 0x0004;
pub const VERIFIER_LRAT_PROOF_CHECK: u16 = 0x0008;
pub const ALL_VERIFIER_MASK: u16 = 0x000F;
pub const MIN_G0_SELF_CLEAN_BPS: u16 = 2_500;
pub const MAX_GUILD_CONSENSUS_CAP_BPS: u16 = 3_500;
pub const BPS_ONE_HUNDRED_PCT: u16 = 10_000;
pub const MAX_GUILD_WORKING_SET_BYTES: u32 = 16_777_216;
pub const MAX_GUILD_VERIFY_USECS: u32 = 3_500;
pub const MIN_ALLOCATION_DELAY_EPOCHS: u64 = 2;
pub const MIN_FIDUCIARY_ENDORSEMENTS: usize = 2;
pub const MAX_CHARTER_ENDORSEMENTS: usize = 16;
pub const CTX_GUILD_CHARTER_ENDORSEMENT: &[u8] = b"qualia:pouw-guilds:charter:v1";
pub const CTX_WORKER_GUILD_PLEDGE: &[u8] = b"qualia:pouw-guilds:worker-pledge:v1";
pub const SHACL_SAFETY_SIEVE_TTL: &str = include_str!("../schemas/pouw-guilds-and-biomed.shacl.ttl");
pub const N3_ASERT_RULES: &str = include_str!("../schemas/pouw-guild-asert-and-bounties.n3");

pub const GUILD_CRYPTOGRAPHIC_COMMONS: u16 = 0x0000;
pub const GUILD_OPEN_MEDICINE: u16 = 0x0001;
pub const GUILD_PYRO_WATERSHED_CLIMATE: u16 = 0x0002;
pub const GUILD_EPISTEME_FORMAL_TONGUE: u16 = 0x0003;
pub const GUILD_MICROGRID_LOGISTICS: u16 = 0x0004;
pub const GUILD_CLEAN_MATERIALS_PHOTONICS: u16 = 0x0005;
pub const ENERGY_FLAG_SOLAR_SURPLUS_ONLY: u16 = 1 << 0;
pub const ENERGY_FLAG_THERMAL_65C_DEMAND: u16 = 1 << 1;

#[repr(u16)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum FoundingGuildKind {
    CryptographicCommons = 0x0000, OpenMedicineAndBiosphereHealth = 0x0001, PyroBotanyWatershedClimate = 0x0002,
    EpistemeFormalAndMotherTongue = 0x0003, MicrogridEnergyAndCivicLogistics = 0x0004, CleanMaterialsPhotonics = 0x0005,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GuildError {
    InvalidVerifierMask, InvalidEpochShareCap, G0FloorViolation, WorkingSetExceeded,
    VerifyBudgetExceeded, MissingCharterAnchor, GuildAlreadyRegistered, RegistryFull,
    InsufficientFiduciaryEndorsements, TooManyFiduciaryEndorsements, UntrustedFiduciary,
    DuplicateFiduciaryEndorsement, ExpiredEndorsement, InvalidEndorsementSignature,
    StewardQuorumRootMismatch, NonZeroPadding, MissingWorkerCommitment, InvalidPledgeSignature,
    InvalidEnergyBudget, InvalidG0Allocation, AllocationDelayNotMet, UnknownGuild,
    ArithmeticOverflow, V1FriStarkFailed, V2FreivaldsFailed, V3SlsInvalidSpec,
    V3SlsEnergyMismatch, V3SlsTranscriptMismatch, V3SlsStateMismatch, V4LratInvalidFormula,
    V4LratCapacityExceeded, V4LratInvalidClause, V4LratInvalidAntecedent, V4LratUnsoundStep,
    V4LratMissingEmptyClause, V4LratCommitmentMismatch, V4LratParseError,
}

/// 160-byte Chartered PoUW Guild Descriptor stored in `.q42` SuperBlocks.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PouwGuildCharter {
    pub guild_id: u16, pub allowed_verifier_mask: u16, pub min_epoch_share_bps: u16, pub max_epoch_share_bps: u16,
    pub max_working_set_bytes: u32, pub max_verify_microseconds: u32,
    pub guild_ontology_qhash: u64, pub commons_license_profile_qhash: u64,
    pub steward_fiduciary_quorum_root: [u8; 32], pub shacl_safety_sieve_blake3: [u8; 32],
    pub active_job_queue_merkle_root: [u8; 32], pub sponsored_bounty_pool: LeU128,
    pub guild_crest_blake3_prefix: [u8; 16],
}
impl PouwGuildCharter {
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia:pouw-guilds:charter-digest:v1\0");
        for bytes in [&self.guild_id.to_le_bytes()[..], &self.allowed_verifier_mask.to_le_bytes(), &self.min_epoch_share_bps.to_le_bytes(),
            &self.max_epoch_share_bps.to_le_bytes(), &self.max_working_set_bytes.to_le_bytes(), &self.max_verify_microseconds.to_le_bytes(),
            &self.guild_ontology_qhash.to_le_bytes(), &self.commons_license_profile_qhash.to_le_bytes(), &self.steward_fiduciary_quorum_root,
            &self.shacl_safety_sieve_blake3, &self.active_job_queue_merkle_root, &self.sponsored_bounty_pool.0, &self.guild_crest_blake3_prefix] { h.update(bytes); }
        *h.finalize().as_bytes()
    }
}

/// 96-byte Worker Guild Pledge (2-epoch pre-committed and `ML-DSA-65` signed).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WorkerGuildAllocation {
    pub worker_commitment_id: [u8; 32], pub primary_guild_id: u16, pub secondary_guild_id: u16,
    pub g0_self_clean_bps: u16, pub energy_schedule_flags: u16, pub effective_from_epoch: u64,
    pub bioregion_affinity_cb_usri: u32, pub reserved_pad: u32, pub max_daily_millijoules: u64,
    pub pledge_signature_digest: [u8; 32],
}

const _: () = {
    assert!(size_of::<PouwGuildCharter>() == 160 && align_of::<PouwGuildCharter>() == 8);
    assert!(offset_of!(PouwGuildCharter, guild_id) == 0 && offset_of!(PouwGuildCharter, allowed_verifier_mask) == 2 && offset_of!(PouwGuildCharter, min_epoch_share_bps) == 4 && offset_of!(PouwGuildCharter, max_epoch_share_bps) == 6);
    assert!(offset_of!(PouwGuildCharter, max_working_set_bytes) == 8 && offset_of!(PouwGuildCharter, max_verify_microseconds) == 12 && offset_of!(PouwGuildCharter, guild_ontology_qhash) == 16 && offset_of!(PouwGuildCharter, commons_license_profile_qhash) == 24);
    assert!(offset_of!(PouwGuildCharter, steward_fiduciary_quorum_root) == 32 && offset_of!(PouwGuildCharter, shacl_safety_sieve_blake3) == 64 && offset_of!(PouwGuildCharter, active_job_queue_merkle_root) == 96 && offset_of!(PouwGuildCharter, sponsored_bounty_pool) == 128 && offset_of!(PouwGuildCharter, guild_crest_blake3_prefix) == 144);
    assert!(size_of::<WorkerGuildAllocation>() == 96 && align_of::<WorkerGuildAllocation>() == 8);
    assert!(offset_of!(WorkerGuildAllocation, worker_commitment_id) == 0 && offset_of!(WorkerGuildAllocation, primary_guild_id) == 32 && offset_of!(WorkerGuildAllocation, secondary_guild_id) == 34 && offset_of!(WorkerGuildAllocation, g0_self_clean_bps) == 36 && offset_of!(WorkerGuildAllocation, energy_schedule_flags) == 38);
    assert!(offset_of!(WorkerGuildAllocation, effective_from_epoch) == 40 && offset_of!(WorkerGuildAllocation, bioregion_affinity_cb_usri) == 48 && offset_of!(WorkerGuildAllocation, reserved_pad) == 52 && offset_of!(WorkerGuildAllocation, max_daily_millijoules) == 56 && offset_of!(WorkerGuildAllocation, pledge_signature_digest) == 64);
};

#[derive(Copy, Clone)]
pub struct GuildCharterEndorsement {
    pub fiduciary_pk_bytes: [u8; ML_DSA_65_PK_LEN], pub signature_bytes: [u8; ML_DSA_65_SIG_LEN],
    pub issued_at_epoch: u64, pub expires_at_epoch: u64,
}

/// Computes the deterministic sorted `BLAKE3` quorum root over distinct steward PK digests.
pub fn compute_steward_quorum_root(pk_digests: &[[u8; 32]]) -> Result<[u8; 32], GuildError> {
    if pk_digests.len() < MIN_FIDUCIARY_ENDORSEMENTS { return Err(GuildError::InsufficientFiduciaryEndorsements); }
    if pk_digests.len() > MAX_CHARTER_ENDORSEMENTS { return Err(GuildError::TooManyFiduciaryEndorsements); }
    let mut sorted = [[0u8; 32]; MAX_CHARTER_ENDORSEMENTS];
    sorted[..pk_digests.len()].copy_from_slice(pk_digests);
    sorted[..pk_digests.len()].sort_unstable();
    let mut h = blake3::Hasher::new();
    h.update(b"qualia:pouw-guilds:steward-quorum:v1\0");
    h.update(&(pk_digests.len() as u32).to_le_bytes());
    for d in &sorted[..pk_digests.len()] { h.update(d); }
    Ok(*h.finalize().as_bytes())
}

/// Constant NUMS genesis anchor digests for Founding Guilds `0x0000..=0x0005`
/// (`BLAKE3("qualia:pouw-guilds:founding-steward-pk-anchor:v2\0" || guild_u16_le || idx_u8)`).
///
/// Zero secret keys or key-derivation seeds are embedded in production code. Production genesis
/// deployments MUST supply externally generated offline steward `ML-DSA-65` verifying-key digests
/// via [`GuildRegistry::try_with_steward_digests`] / [`GuildRegistry::with_steward_digests`] or
/// [`GuildRegistry::register_chartered_guild`].
pub const FOUNDING_STEWARD_PK_DIGESTS: [[[u8; 32]; MIN_FIDUCIARY_ENDORSEMENTS]; 6] = [
    [[0x6a, 0xde, 0x97, 0x21, 0xbb, 0xc2, 0x75, 0x8a, 0x2e, 0xcc, 0xfa, 0x0d, 0x31, 0x16, 0xfa, 0xbf, 0x60, 0x0d, 0x63, 0x44, 0x07, 0x94, 0xc9, 0xd3, 0x45, 0x8c, 0x75, 0xbe, 0x95, 0xf9, 0x22, 0xfb],
     [0x1d, 0x8e, 0x31, 0x31, 0x3d, 0xa6, 0x69, 0x80, 0xa8, 0x4f, 0xcb, 0xef, 0x07, 0x8f, 0x68, 0x0a, 0xbb, 0x92, 0x82, 0xb5, 0x5e, 0xcd, 0x40, 0x70, 0xf2, 0xb6, 0x77, 0xfe, 0x28, 0x73, 0x19, 0x03]],
    [[0xf5, 0x90, 0x0b, 0x6a, 0x2c, 0x36, 0x18, 0x27, 0x89, 0xb5, 0x40, 0x42, 0x80, 0xa2, 0x28, 0x7b, 0x35, 0xcc, 0x41, 0x9d, 0x6b, 0xe5, 0xc5, 0xd5, 0x0c, 0xa5, 0xf9, 0x04, 0x40, 0x00, 0x51, 0xff],
     [0x87, 0x96, 0xae, 0xe0, 0xb5, 0x9b, 0x83, 0x00, 0x73, 0x0c, 0x86, 0x3b, 0x50, 0xe2, 0x78, 0x4d, 0x0e, 0x92, 0x09, 0x13, 0x0c, 0xb5, 0xb0, 0x80, 0x3a, 0x5a, 0x81, 0x69, 0x4c, 0x43, 0x5b, 0xac]],
    [[0x4f, 0xb5, 0xfd, 0x5b, 0x6d, 0x73, 0xf0, 0x00, 0x3f, 0x92, 0x14, 0x1b, 0x1b, 0x4f, 0x2b, 0x80, 0xc8, 0xdf, 0x29, 0x92, 0xea, 0x65, 0x7b, 0xad, 0xc8, 0x48, 0x31, 0xc1, 0x2c, 0x8e, 0xbe, 0x7e],
     [0x7c, 0x06, 0xdc, 0x94, 0xad, 0x07, 0xb8, 0x29, 0x01, 0x37, 0xd6, 0xef, 0x0c, 0x6b, 0xf0, 0x47, 0x9a, 0x9c, 0x15, 0x41, 0x7b, 0xce, 0x97, 0x24, 0x29, 0x9b, 0x18, 0x5f, 0xa8, 0x0e, 0x82, 0xea]],
    [[0x1c, 0xd5, 0x07, 0x19, 0x12, 0x0f, 0x4b, 0xb6, 0xe4, 0x99, 0x62, 0x97, 0xab, 0x7b, 0x71, 0x3e, 0xc4, 0xc7, 0x6b, 0x84, 0x5f, 0x41, 0x40, 0xf4, 0xb9, 0x79, 0x3c, 0xa6, 0x17, 0x4c, 0x4a, 0x0c],
     [0x45, 0xb7, 0xbe, 0x67, 0x33, 0xe4, 0x02, 0x62, 0xb7, 0xf0, 0x8e, 0x3b, 0x0b, 0xe4, 0x65, 0x27, 0x5e, 0xb6, 0x38, 0xb5, 0x5b, 0x99, 0xea, 0x91, 0xe4, 0x89, 0x7f, 0xf2, 0x13, 0x36, 0xc2, 0x77]],
    [[0xd0, 0x4f, 0xb4, 0xb4, 0x9a, 0x60, 0x10, 0x70, 0xf0, 0xdb, 0x85, 0x64, 0xa8, 0xe8, 0x6d, 0xd9, 0x8b, 0x28, 0x15, 0xa6, 0x1c, 0xb7, 0x45, 0x69, 0x23, 0x3f, 0x52, 0x7c, 0xb2, 0x55, 0xad, 0x2d],
     [0xe7, 0xc4, 0x7f, 0x5d, 0x4b, 0xa2, 0x0a, 0xce, 0x14, 0x16, 0x5d, 0x20, 0x5f, 0x20, 0xa8, 0x76, 0xfa, 0x08, 0x4c, 0xd6, 0x14, 0x09, 0x95, 0xc5, 0x1c, 0x21, 0xe3, 0xff, 0x0a, 0x64, 0x17, 0x5b]],
    [[0xe5, 0x31, 0xd7, 0xa3, 0x1f, 0xe4, 0xeb, 0x82, 0x09, 0xa7, 0xd2, 0x55, 0xa2, 0xc1, 0xb0, 0xf6, 0x31, 0x3e, 0x73, 0x1c, 0xc3, 0x06, 0xa8, 0xd8, 0x17, 0x17, 0xe7, 0xaa, 0x41, 0x0e, 0x24, 0x6a],
     [0x24, 0xd9, 0xec, 0x6f, 0x55, 0x54, 0xe1, 0xc4, 0xe0, 0x9a, 0xe0, 0x98, 0xa8, 0x0c, 0x48, 0x0c, 0xab, 0x2d, 0x20, 0x9e, 0x5f, 0xa9, 0x77, 0xc5, 0xb6, 0x72, 0x6f, 0x8b, 0x0c, 0x97, 0x8d, 0xc5]],
];

/// Returns the constant offline genesis steward verifying-key anchor digests for `guild`.
#[inline]
pub const fn founding_steward_pk_digests(guild: FoundingGuildKind) -> [[u8; 32]; MIN_FIDUCIARY_ENDORSEMENTS] {
    FOUNDING_STEWARD_PK_DIGESTS[guild as usize]
}

pub fn charter_endorsement_message(c: &PouwGuildCharter, iat: u64, exp: u64) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia:pouw-guilds:charter-endorsement-msg:v1\0");
    h.update(&c.signing_digest()); h.update(&iat.to_le_bytes()); h.update(&exp.to_le_bytes());
    *h.finalize().as_bytes()
}
pub fn worker_allocation_signing_message(alloc: &WorkerGuildAllocation) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia:pouw-guilds:worker-pledge-msg:v1\0");
    h.update(&alloc.worker_commitment_id); h.update(&alloc.primary_guild_id.to_le_bytes());
    h.update(&alloc.secondary_guild_id.to_le_bytes()); h.update(&alloc.g0_self_clean_bps.to_le_bytes());
    h.update(&alloc.energy_schedule_flags.to_le_bytes()); h.update(&alloc.effective_from_epoch.to_le_bytes());
    h.update(&alloc.bioregion_affinity_cb_usri.to_le_bytes()); h.update(&alloc.reserved_pad.to_le_bytes());
    h.update(&alloc.max_daily_millijoules.to_le_bytes());
    *h.finalize().as_bytes()
}

fn verify_mldsa65(pk_bytes: &[u8; ML_DSA_65_PK_LEN], msg: &[u8], ctx: &[u8], sig_bytes: &[u8; ML_DSA_65_SIG_LEN]) -> bool {
    let Ok(vk) = decode_mldsa65_vk(pk_bytes) else { return false };
    let Ok(enc) = EncodedSignature::<MlDsa65>::try_from(sig_bytes.as_slice()) else { return false };
    let Some(sig) = MlDsaSignature::<MlDsa65>::decode(&enc) else { return false };
    vk.verify_with_context(msg, ctx, &sig)
}

#[derive(Clone, Debug)]
pub struct GuildRegistry<const MAX_GUILDS: usize = 32> {
    entries: [Option<PouwGuildCharter>; MAX_GUILDS],
    count: usize,
}

impl<const MAX_GUILDS: usize> GuildRegistry<MAX_GUILDS> {
    #[inline] pub const fn empty() -> Self { Self { entries: [None; MAX_GUILDS], count: 0 } }

    /// Pre-seeds Founding Guilds `0x0000..=0x0005` using externally supplied offline steward
    /// `ML-DSA-65` verifying-key digests (rejecting zero or duplicate digests per guild).
    pub fn try_with_steward_digests(
        steward_digests: &[[[u8; 32]; MIN_FIDUCIARY_ENDORSEMENTS]; 6],
    ) -> Result<Self, GuildError> {
        if MAX_GUILDS < 6 { return Err(GuildError::RegistryFull); }
        let shacl_digest = *blake3::hash(SHACL_SAFETY_SIEVE_TTL.as_bytes()).as_bytes();
        let seeds: [(FoundingGuildKind, &str, &str, u16, u16, u32, u32); 6] = [
            (FoundingGuildKind::CryptographicCommons, "https://schema.qualiadb.org/guild/v1#CryptographicCommons", "https://schema.qualiadb.org/license/v1#CryptographicCommonsProfile", VERIFIER_FRI_STARK, MIN_G0_SELF_CLEAN_BPS, 4_194_304, 2_400),
            (FoundingGuildKind::OpenMedicineAndBiosphereHealth, "https://schema.qualiadb.org/guild/v1#OpenMedicineAndBiosphereHealth", "https://schema.qualiadb.org/license/v1#HealthCommonsProfile", VERIFIER_INT_SLS_TRAJECTORY | VERIFIER_M31_FREIVALDS, 0, 4_194_304, 2_871),
            (FoundingGuildKind::PyroBotanyWatershedClimate, "https://schema.qualiadb.org/guild/v1#PyroBotanyWatershedClimate", "https://schema.qualiadb.org/license/v1#ClimateCommonsProfile", VERIFIER_INT_SLS_TRAJECTORY, 0, 6_291_456, 1_650),
            (FoundingGuildKind::EpistemeFormalAndMotherTongue, "https://schema.qualiadb.org/guild/v1#EpistemeFormalAndMotherTongue", "https://schema.qualiadb.org/license/v1#EpistemeCommonsProfile", VERIFIER_LRAT_PROOF_CHECK | VERIFIER_M31_FREIVALDS, 0, 8_388_608, 950),
            (FoundingGuildKind::MicrogridEnergyAndCivicLogistics, "https://schema.qualiadb.org/guild/v1#MicrogridEnergyAndCivicLogistics", "https://schema.qualiadb.org/license/v1#MicrogridCommonsProfile", VERIFIER_INT_SLS_TRAJECTORY, 0, 3_670_016, 420),
            (FoundingGuildKind::CleanMaterialsPhotonics, "https://schema.qualiadb.org/guild/v1#CleanMaterialsPhotonics", "https://schema.qualiadb.org/license/v1#MaterialsCommonsProfile", VERIFIER_INT_SLS_TRAJECTORY | VERIFIER_M31_FREIVALDS, 0, 4_718_592, 1_800),
        ];
        let mut reg = Self::empty();
        for (i, (kind, ont, lic, mask, min_bps, ws, us)) in seeds.into_iter().enumerate() {
            let pks = &steward_digests[i];
            if pks.iter().any(|d| *d == [0u8; 32]) { return Err(GuildError::MissingCharterAnchor); }
            for a in 0..pks.len() {
                for b in (a + 1)..pks.len() {
                    if ct_eq_32(&pks[a], &pks[b]) { return Err(GuildError::DuplicateFiduciaryEndorsement); }
                }
            }
            let cf = *blake3::hash(lic.as_bytes()).as_bytes();
            let mut crest = [0u8; 16];
            crest.copy_from_slice(&cf[..16]);
            reg.entries[i] = Some(PouwGuildCharter {
                guild_id: kind as u16, allowed_verifier_mask: mask, min_epoch_share_bps: min_bps,
                max_epoch_share_bps: MAX_GUILD_CONSENSUS_CAP_BPS, max_working_set_bytes: ws,
                max_verify_microseconds: us, guild_ontology_qhash: q_hash(ont),
                commons_license_profile_qhash: q_hash(lic),
                steward_fiduciary_quorum_root: compute_steward_quorum_root(pks)?,
                shacl_safety_sieve_blake3: shacl_digest,
                active_job_queue_merkle_root: [0u8; 32], sponsored_bounty_pool: LeU128::ZERO,
                guild_crest_blake3_prefix: crest,
            });
        }
        reg.count = seeds.len();
        Ok(reg)
    }

    /// Panicking convenience wrapper around [`Self::try_with_steward_digests`].
    pub fn with_steward_digests(steward_digests: &[[[u8; 32]; MIN_FIDUCIARY_ENDORSEMENTS]; 6]) -> Self {
        Self::try_with_steward_digests(steward_digests).expect("invalid founding steward verifying-key digests")
    }

    /// Pre-seeds Founding Guilds `0x0000..=0x0005` bound to [`FOUNDING_STEWARD_PK_DIGESTS`] and
    /// the embedded SHACL safety sieve digest. Production genesis charters MUST supply externally
    /// signed offline steward verifying-key digests via [`Self::with_steward_digests`].
    pub fn with_founding_guilds() -> Self {
        Self::with_steward_digests(&FOUNDING_STEWARD_PK_DIGESTS)
    }

    pub fn validate_charter(c: &PouwGuildCharter) -> Result<(), GuildError> {
        if c.allowed_verifier_mask == 0 || (c.allowed_verifier_mask & !ALL_VERIFIER_MASK) != 0 { return Err(GuildError::InvalidVerifierMask); }
        if c.max_epoch_share_bps == 0 || c.max_epoch_share_bps > MAX_GUILD_CONSENSUS_CAP_BPS || c.min_epoch_share_bps > c.max_epoch_share_bps { return Err(GuildError::InvalidEpochShareCap); }
        if c.guild_id == GUILD_CRYPTOGRAPHIC_COMMONS && c.min_epoch_share_bps < MIN_G0_SELF_CLEAN_BPS { return Err(GuildError::G0FloorViolation); }
        if c.max_working_set_bytes == 0 || c.max_working_set_bytes > MAX_GUILD_WORKING_SET_BYTES { return Err(GuildError::WorkingSetExceeded); }
        if c.max_verify_microseconds == 0 || c.max_verify_microseconds > MAX_GUILD_VERIFY_USECS { return Err(GuildError::VerifyBudgetExceeded); }
        if c.guild_ontology_qhash == 0 || c.commons_license_profile_qhash == 0
            || c.shacl_safety_sieve_blake3 == [0u8; 32] || c.steward_fiduciary_quorum_root == [0u8; 32]
            || c.guild_crest_blake3_prefix == [0u8; 16]
        { return Err(GuildError::MissingCharterAnchor); }
        Ok(())
    }

    /// Charters a new guild enforcing `2..=16` distinct pinned `PersonaFicta` `ML-DSA-65` endorsements
    /// and matching `charter.steward_fiduciary_quorum_root` without `O(k^2)` re-hashing.
    pub fn register_chartered_guild(
        &mut self, charter: PouwGuildCharter, endorsements: &[GuildCharterEndorsement],
        trusted_fiduciary_pk_digests: &[[u8; 32]], now_epoch: u64,
    ) -> Result<(), GuildError> {
        Self::validate_charter(&charter)?;
        if self.get(charter.guild_id).is_some() { return Err(GuildError::GuildAlreadyRegistered); }
        if self.count >= MAX_GUILDS { return Err(GuildError::RegistryFull); }
        if endorsements.len() < MIN_FIDUCIARY_ENDORSEMENTS { return Err(GuildError::InsufficientFiduciaryEndorsements); }
        if endorsements.len() > MAX_CHARTER_ENDORSEMENTS { return Err(GuildError::TooManyFiduciaryEndorsements); }
        let mut seen = [[0u8; 32]; MAX_CHARTER_ENDORSEMENTS];
        for (idx, e) in endorsements.iter().enumerate() {
            let pk_digest = *blake3::hash(&e.fiduciary_pk_bytes).as_bytes();
            let mut trusted = false;
            for pinned in trusted_fiduciary_pk_digests { trusted |= ct_eq_32(&pk_digest, pinned); }
            if !trusted { return Err(GuildError::UntrustedFiduciary); }
            for prev in &seen[..idx] {
                if ct_eq_32(&pk_digest, prev) { return Err(GuildError::DuplicateFiduciaryEndorsement); }
            }
            if now_epoch < e.issued_at_epoch || now_epoch > e.expires_at_epoch { return Err(GuildError::ExpiredEndorsement); }
            let msg = charter_endorsement_message(&charter, e.issued_at_epoch, e.expires_at_epoch);
            if !verify_mldsa65(&e.fiduciary_pk_bytes, &msg, CTX_GUILD_CHARTER_ENDORSEMENT, &e.signature_bytes) {
                return Err(GuildError::InvalidEndorsementSignature);
            }
            seen[idx] = pk_digest;
        }
        let exp_root = compute_steward_quorum_root(&seen[..endorsements.len()])?;
        if !ct_eq_32(&charter.steward_fiduciary_quorum_root, &exp_root) { return Err(GuildError::StewardQuorumRootMismatch); }
        self.entries[self.count] = Some(charter);
        self.count += 1;
        Ok(())
    }

    #[inline] pub fn get(&self, guild_id: u16) -> Option<&PouwGuildCharter> {
        self.entries[..self.count].iter().filter_map(Option::as_ref).find(|c| c.guild_id == guild_id)
    }
    #[inline] pub fn get_mut(&mut self, guild_id: u16) -> Option<&mut PouwGuildCharter> {
        self.entries[..self.count].iter_mut().filter_map(Option::as_mut).find(|c| c.guild_id == guild_id)
    }
    #[inline] pub const fn len(&self) -> usize { self.count }
    #[inline] pub const fn is_empty(&self) -> bool { self.count == 0 }
    #[inline] pub fn iter(&self) -> impl Iterator<Item = &PouwGuildCharter> { self.entries[..self.count].iter().filter_map(Option::as_ref) }
}

/// Validates a 2-epoch pre-committed `WorkerGuildAllocation` with real worker `ML-DSA-65` pledge signature.
pub fn validate_worker_allocation<const MAX_GUILDS: usize>(
    alloc: &WorkerGuildAllocation,
    worker_pk_bytes: &[u8; ML_DSA_65_PK_LEN],
    worker_pledge_sig: &[u8; ML_DSA_65_SIG_LEN],
    submission_epoch: u64,
    unfolded_mldsa_batches_exist: bool,
    registry: &GuildRegistry<MAX_GUILDS>,
) -> Result<(), GuildError> {
    if alloc.reserved_pad != 0 { return Err(GuildError::NonZeroPadding); }
    if alloc.worker_commitment_id == [0u8; 32] { return Err(GuildError::MissingWorkerCommitment); }
    if !ct_eq_32(&alloc.worker_commitment_id, blake3::hash(worker_pk_bytes).as_bytes()) { return Err(GuildError::InvalidPledgeSignature); }
    if !ct_eq_32(&alloc.pledge_signature_digest, blake3::hash(worker_pledge_sig).as_bytes()) { return Err(GuildError::InvalidPledgeSignature); }
    let msg = worker_allocation_signing_message(alloc);
    if !verify_mldsa65(worker_pk_bytes, &msg, CTX_WORKER_GUILD_PLEDGE, worker_pledge_sig) { return Err(GuildError::InvalidPledgeSignature); }
    if alloc.max_daily_millijoules == 0 { return Err(GuildError::InvalidEnergyBudget); }
    if alloc.g0_self_clean_bps > BPS_ONE_HUNDRED_PCT { return Err(GuildError::InvalidG0Allocation); }
    if unfolded_mldsa_batches_exist && alloc.g0_self_clean_bps < MIN_G0_SELF_CLEAN_BPS { return Err(GuildError::G0FloorViolation); }
    let min_epoch = submission_epoch.checked_add(MIN_ALLOCATION_DELAY_EPOCHS).ok_or(GuildError::ArithmeticOverflow)?;
    if alloc.effective_from_epoch < min_epoch { return Err(GuildError::AllocationDelayNotMet); }
    if registry.get(alloc.primary_guild_id).is_none() || registry.get(alloc.secondary_guild_id).is_none() { return Err(GuildError::UnknownGuild); }
    Ok(())
}

/// Joule-normalized Design B ASERT difficulty with ceiling division and `<= 10_000` bps guard.
/// Cross-checks `anvil_core::power::DeterministicInstructionEstimator::normalize_guild_asert_difficulty`.
pub fn normalize_guild_asert_difficulty(
    d_global_scaled: u128,
    reference_ticket_mj: u64,
    guild_ticket_mj: u64,
    active_share_bps: u16,
) -> Result<u128, GuildError> {
    if active_share_bps > BPS_ONE_HUNDRED_PCT { return Err(GuildError::InvalidEpochShareCap); }
    if reference_ticket_mj == 0 || guild_ticket_mj == 0 { return Err(GuildError::InvalidEnergyBudget); }
    let est = DeterministicInstructionEstimator::canonical();
    if let Ok(v) = est.normalize_guild_asert_difficulty(d_global_scaled, reference_ticket_mj, guild_ticket_mj, active_share_bps) {
        return Ok(v.max(1));
    }
    let share_num = u128::from(active_share_bps.max(MAX_GUILD_CONSENSUS_CAP_BPS));
    let den = u128::from(MAX_GUILD_CONSENSUS_CAP_BPS) * u128::from(guild_ticket_mj);
    let q = d_global_scaled / den;
    let r = d_global_scaled % den;
    let num_factor = share_num.checked_mul(u128::from(reference_ticket_mj)).ok_or(GuildError::ArithmeticOverflow)?;
    let hi = q.checked_mul(num_factor).ok_or(GuildError::ArithmeticOverflow)?;
    let lo_prod = r.checked_mul(num_factor).ok_or(GuildError::ArithmeticOverflow)?;
    Ok(hi.checked_add(lo_prod / den + u128::from(lo_prod % den != 0)).ok_or(GuildError::ArithmeticOverflow)?.max(1))
}

#[inline]
pub fn effective_guild_difficulty_scaled(d_global_scaled: u128, active_share_bps: u32) -> Result<u128, GuildError> {
    let bps = u16::try_from(active_share_bps).map_err(|_| GuildError::InvalidEpochShareCap)?;
    normalize_guild_asert_difficulty(d_global_scaled, 1, 1, bps)
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct QueuedGuildJob {
    pub job_id: [u8; 32], pub guild_id: u16, pub required_verifier_mask: u16,
    pub bioregion_cb_usri: u32, pub working_set_bytes: u32, pub estimated_millijoules: u64,
}

impl QueuedGuildJob {
    pub fn queue_leaf_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia:pouw-guilds:queued-job:v2\0");
        h.update(&self.job_id); h.update(&self.guild_id.to_le_bytes()); h.update(&self.required_verifier_mask.to_le_bytes());
        h.update(&self.bioregion_cb_usri.to_le_bytes()); h.update(&self.working_set_bytes.to_le_bytes());
        h.update(&self.estimated_millijoules.to_le_bytes());
        *h.finalize().as_bytes()
    }
}

fn find_pref<'a, const MAX_GUILDS: usize>(
    guild_id: u16, cb_usri: u32, remaining_mj: u64, reg: &GuildRegistry<MAX_GUILDS>,
    q: &'a [QueuedGuildJob], proofs: &[MerkleInclusionProof],
) -> Option<&'a QueuedGuildJob> {
    let ok = |idx: usize, j: &QueuedGuildJob| {
        reg.get(j.guild_id).is_some_and(|c| {
            j.required_verifier_mask != 0 && (j.required_verifier_mask & !c.allowed_verifier_mask) == 0
                && j.working_set_bytes > 0 && j.working_set_bytes <= c.max_working_set_bytes
                && j.estimated_millijoules > 0 && j.estimated_millijoules <= remaining_mj
                && ct_eq_32(&proofs[idx].leaf, &j.queue_leaf_digest())
                && proofs[idx].verify(&c.active_job_queue_merkle_root).is_ok()
        })
    };
    if cb_usri != 0 {
        if let Some((_, j)) = q.iter().enumerate().find(|(i, j)| j.guild_id == guild_id && j.bioregion_cb_usri == cb_usri && ok(*i, j)) { return Some(j); }
    }
    q.iter().enumerate().find(|(i, j)| j.guild_id == guild_id && ok(*i, j)).map(|(_, j)| j)
}

/// Selects next admissible job honoring `effective_from_epoch`, energy budget/flags,
/// Merkle queue inclusion proof, `G0` self-clean priority, `CB-USRI` affinity, and fallback.
#[allow(clippy::too_many_arguments)]
pub fn select_next_guild_job<'a, const MAX_GUILDS: usize>(
    alloc: &WorkerGuildAllocation, registry: &GuildRegistry<MAX_GUILDS>, queue: &'a [QueuedGuildJob],
    job_proofs: &[MerkleInclusionProof], current_epoch: u64, energy_flags: u16, remaining_daily_mj: u64,
    unfolded_mldsa_batches_exist: bool, current_g0_done_bps: u16,
) -> Option<&'a QueuedGuildJob> {
    if queue.len() != job_proofs.len() || alloc.effective_from_epoch > current_epoch { return None; }
    if (alloc.energy_schedule_flags & !energy_flags) != 0 || remaining_daily_mj == 0 { return None; }
    if unfolded_mldsa_batches_exist && current_g0_done_bps < alloc.g0_self_clean_bps.max(MIN_G0_SELF_CLEAN_BPS) {
        if let Some(j) = find_pref(GUILD_CRYPTOGRAPHIC_COMMONS, alloc.bioregion_affinity_cb_usri, remaining_daily_mj, registry, queue, job_proofs) { return Some(j); }
    }
    find_pref(alloc.primary_guild_id, alloc.bioregion_affinity_cb_usri, remaining_daily_mj, registry, queue, job_proofs)
        .or_else(|| find_pref(alloc.secondary_guild_id, alloc.bioregion_affinity_cb_usri, remaining_daily_mj, registry, queue, job_proofs))
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod r5_tests {
    use super::*;
    use ml_dsa::{ExpandedSigningKey, VerifyingKey as MlDsaVerifyingKey};
    use qualia_vault::{encode_mldsa65_vk, VaultBranch, VaultMasterSeed};

    fn founding_steward_keypair(
        guild: FoundingGuildKind,
        idx: usize,
    ) -> (ExpandedSigningKey<MlDsa65>, MlDsaVerifyingKey<MlDsa65>) {
        assert!(idx < MIN_FIDUCIARY_ENDORSEMENTS, "test steward index out of range");
        let mut h = blake3::Hasher::new();
        h.update(b"qualia:pouw-guilds:test-steward-seed:v2\0");
        h.update(&(guild as u16).to_le_bytes());
        h.update(&(idx as u8).to_le_bytes());
        VaultMasterSeed::from_bytes(*h.finalize().as_bytes()).derive_mldsa65_keypair(
            VaultBranch::EsgsAndCommons,
            (guild as u64) * 16 + (idx as u64) + 1,
            b"test-founding-steward",
        )
    }

    #[test]
    fn founding_guilds_use_nums_anchors_and_external_steward_digests() {
        let kinds = [
            FoundingGuildKind::CryptographicCommons,
            FoundingGuildKind::OpenMedicineAndBiosphereHealth,
            FoundingGuildKind::PyroBotanyWatershedClimate,
            FoundingGuildKind::EpistemeFormalAndMotherTongue,
            FoundingGuildKind::MicrogridEnergyAndCivicLogistics,
            FoundingGuildKind::CleanMaterialsPhotonics,
        ];
        let reg = GuildRegistry::<8>::with_founding_guilds();
        let mut seen = [[0u8; 32]; 12];
        let mut ext_digests = [[[0u8; 32]; MIN_FIDUCIARY_ENDORSEMENTS]; 6];
        for (gi, kind) in kinds.into_iter().enumerate() {
            let pks = founding_steward_pk_digests(kind);
            let mut msg_b = [0u8; 52];
            msg_b[..49].copy_from_slice(b"qualia:pouw-guilds:founding-steward-pk-anchor:v2\0");
            msg_b[49..51].copy_from_slice(&(kind as u16).to_le_bytes());
            for si in 0..MIN_FIDUCIARY_ENDORSEMENTS {
                msg_b[51] = si as u8;
                assert_eq!(pks[si], *blake3::hash(&msg_b).as_bytes());
                assert_ne!(pks[si], [0u8; 32]);
                for prev in &seen[..gi * 2 + si] { assert_ne!(pks[si], *prev); }
                seen[gi * 2 + si] = pks[si];
                let (_, vk) = founding_steward_keypair(kind, si);
                ext_digests[gi][si] = *blake3::hash(&encode_mldsa65_vk(&vk)).as_bytes();
            }
            let charter = reg.get(kind as u16).unwrap();
            assert_eq!(charter.steward_fiduciary_quorum_root, compute_steward_quorum_root(&pks).unwrap());
        }
        let ext_reg = GuildRegistry::<8>::try_with_steward_digests(&ext_digests).unwrap();
        for (gi, kind) in kinds.into_iter().enumerate() {
            let (sk0, vk0) = founding_steward_keypair(kind, 0);
            let charter = ext_reg.get(kind as u16).unwrap();
            let msg = charter_endorsement_message(charter, 1, 10);
            let sig = sk0.sign_deterministic(&msg, CTX_GUILD_CHARTER_ENDORSEMENT).unwrap();
            assert!(vk0.verify_with_context(&msg, CTX_GUILD_CHARTER_ENDORSEMENT, &sig));
            assert_eq!(charter.steward_fiduciary_quorum_root, compute_steward_quorum_root(&ext_digests[gi]).unwrap());
        }
        let mut dup = ext_digests;
        dup[0][1] = dup[0][0];
        assert_eq!(GuildRegistry::<8>::try_with_steward_digests(&dup).err(), Some(GuildError::DuplicateFiduciaryEndorsement));
        let mut zero = ext_digests;
        zero[2][0] = [0u8; 32];
        assert_eq!(GuildRegistry::<8>::try_with_steward_digests(&zero).err(), Some(GuildError::MissingCharterAnchor));
    }
}
