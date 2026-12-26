// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` Multi-Guild Useful PoUW Commons scheduler, Joule-normalized ASERT floors,
//! canonical `V1`–`V4` verifiers, and zero-copy charter ABI (`WP-22`).

#![no_std]
#![forbid(unsafe_code)]
#[cfg(feature = "alloc")]
extern crate alloc;

pub mod verifiers;

use core::mem::{align_of, offset_of, size_of};
use ml_dsa::{EncodedSignature, MlDsa65, Signature as MlDsaSignature};
use qualia_vault::{ct_eq_32, decode_mldsa65_vk, q_hash};
pub use qualia_vault::{LeU128, ML_DSA_65_PK_LEN, ML_DSA_65_SIG_LEN};
pub use verifiers::{
    eval_qubo_energy, run_v3_int_sls_walk, verify_v1_fri_stark, verify_v2_m31_freivalds, verify_v3_int_sls_trajectory,
    verify_v4_lrat_proof_check, LratClause, LratProofStep, SlsWalkSpec, MAX_LRAT_CLAUSES, MAX_LRAT_VARS, MAX_SLS_STEPS,
    MAX_SLS_VARS, SLS_TRANSCRIPT_SAMPLE_INTERVAL,
};

pub const VERIFIER_FRI_STARK: u16 = 0x0001; // V1: Plonky3 BLAKE3/M31 FRI STARK
pub const VERIFIER_M31_FREIVALDS: u16 = 0x0002; // V2: Komargodski-Weinstein M31 rank-4 GEMM
pub const VERIFIER_INT_SLS_TRAJECTORY: u16 = 0x0004; // V3: Fixed-point QUBO / 3D Grid / Ensemble SLS
pub const VERIFIER_LRAT_PROOF_CHECK: u16 = 0x0008; // V4: Zero-heap LRAT / CIC linear proof checker
pub const ALL_VERIFIER_MASK: u16 = 0x000F;
pub const MIN_G0_SELF_CLEAN_BPS: u16 = 2_500;
pub const MAX_GUILD_CONSENSUS_CAP_BPS: u16 = 3_500;
pub const MAX_GUILD_WORKING_SET_BYTES: u32 = 16_777_216;
pub const MAX_GUILD_VERIFY_USECS: u32 = 3_500;
pub const MIN_ALLOCATION_DELAY_EPOCHS: u64 = 2;
pub const MIN_FIDUCIARY_ENDORSEMENTS: usize = 2;
pub const CTX_GUILD_CHARTER_ENDORSEMENT: &[u8] = b"qualia:pouw-guilds:charter:v1";

pub const GUILD_CRYPTOGRAPHIC_COMMONS: u16 = 0x0000;
pub const GUILD_OPEN_MEDICINE: u16 = 0x0001;
pub const GUILD_PYRO_WATERSHED_CLIMATE: u16 = 0x0002;
pub const GUILD_EPISTEME_FORMAL_TONGUE: u16 = 0x0003;
pub const GUILD_MICROGRID_LOGISTICS: u16 = 0x0004;
pub const GUILD_CLEAN_MATERIALS_PHOTONICS: u16 = 0x0005;
pub const ENERGY_FLAG_SOLAR_SURPLUS_ONLY: u16 = 1 << 0;
pub const ENERGY_FLAG_THERMAL_65C_DEMAND: u16 = 1 << 1;

/// Founding guild identifiers (`0x0000..=0x0005`).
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
    InsufficientFiduciaryEndorsements, UntrustedFiduciary, DuplicateFiduciaryEndorsement,
    ExpiredEndorsement, InvalidEndorsementSignature, NonZeroPadding, MissingWorkerCommitment,
    MissingPledgeSignature, InvalidEnergyBudget, InvalidG0Allocation, AllocationDelayNotMet, UnknownGuild,
    ArithmeticOverflow, V1FriStarkFailed, V2FreivaldsFailed, V3SlsInvalidSpec,
    V3SlsEnergyMismatch, V3SlsTranscriptMismatch, V3SlsStateMismatch, V4LratInvalidFormula,
    V4LratCapacityExceeded, V4LratInvalidClause, V4LratInvalidAntecedent, V4LratUnsoundStep,
    V4LratMissingEmptyClause,
}

/// 160-byte Chartered PoUW Guild Descriptor stored in `.q42` SuperBlocks.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PouwGuildCharter {
    pub guild_id: u16,
    pub allowed_verifier_mask: u16,
    pub min_epoch_share_bps: u16,
    pub max_epoch_share_bps: u16,
    pub max_working_set_bytes: u32,
    pub max_verify_microseconds: u32,
    pub guild_ontology_qhash: u64,
    pub commons_license_profile_qhash: u64,
    pub steward_fiduciary_quorum_root: [u8; 32],
    pub shacl_safety_sieve_blake3: [u8; 32],
    pub active_job_queue_merkle_root: [u8; 32],
    pub sponsored_bounty_pool: LeU128,
    pub guild_crest_blake3_prefix: [u8; 16],
}

impl PouwGuildCharter {
    pub fn signing_digest(&self) -> [u8; 32] {
        let mut h = blake3::Hasher::new();
        h.update(b"qualia:pouw-guilds:charter-digest:v1\0");
        for bytes in [&self.guild_id.to_le_bytes()[..], &self.allowed_verifier_mask.to_le_bytes(),
            &self.min_epoch_share_bps.to_le_bytes(), &self.max_epoch_share_bps.to_le_bytes(),
            &self.max_working_set_bytes.to_le_bytes(), &self.max_verify_microseconds.to_le_bytes(),
            &self.guild_ontology_qhash.to_le_bytes(), &self.commons_license_profile_qhash.to_le_bytes(),
            &self.steward_fiduciary_quorum_root, &self.shacl_safety_sieve_blake3,
            &self.active_job_queue_merkle_root, &self.sponsored_bounty_pool.0,
            &self.guild_crest_blake3_prefix] { h.update(bytes); }
        *h.finalize().as_bytes()
    }
}

/// 96-byte Worker Guild Pledge (2-epoch pre-committed to prevent hopping and seed grinding).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct WorkerGuildAllocation {
    pub worker_commitment_id: [u8; 32],
    pub primary_guild_id: u16,
    pub secondary_guild_id: u16,
    pub g0_self_clean_bps: u16,
    pub energy_schedule_flags: u16,
    pub effective_from_epoch: u64,
    pub bioregion_affinity_cb_usri: u32,
    pub reserved_pad: u32,
    pub max_daily_millijoules: u64,
    pub pledge_signature_digest: [u8; 32],
}

const _: () = {
    assert!(size_of::<PouwGuildCharter>() == 160 && align_of::<PouwGuildCharter>() == 8);
    assert!(offset_of!(PouwGuildCharter, sponsored_bounty_pool) == 128);
    assert!(size_of::<WorkerGuildAllocation>() == 96 && align_of::<WorkerGuildAllocation>() == 8);
    assert!(offset_of!(WorkerGuildAllocation, effective_from_epoch) == 40);
    assert!(offset_of!(WorkerGuildAllocation, bioregion_affinity_cb_usri) == 48);
    assert!(offset_of!(WorkerGuildAllocation, reserved_pad) == 52);
};

/// Accredited `PersonaFicta` `ML-DSA-65` endorsement authorizing a guild charter.
#[derive(Copy, Clone)]
pub struct GuildCharterEndorsement {
    pub fiduciary_pk_bytes: [u8; ML_DSA_65_PK_LEN],
    pub signature_bytes: [u8; ML_DSA_65_SIG_LEN],
    pub issued_at_epoch: u64,
    pub expires_at_epoch: u64,
}

pub fn charter_endorsement_message(c: &PouwGuildCharter, iat: u64, exp: u64) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia:pouw-guilds:charter-endorsement-msg:v1\0");
    h.update(&c.signing_digest());
    h.update(&iat.to_le_bytes());
    h.update(&exp.to_le_bytes());
    *h.finalize().as_bytes()
}

/// Extensible fixed-capacity zero-heap registry of chartered PoUW compute guilds.
#[derive(Clone, Debug)]
pub struct GuildRegistry<const MAX_GUILDS: usize = 32> {
    entries: [Option<PouwGuildCharter>; MAX_GUILDS],
    count: usize,
}

impl<const MAX_GUILDS: usize> GuildRegistry<MAX_GUILDS> {
    #[inline]
    pub const fn empty() -> Self { Self { entries: [None; MAX_GUILDS], count: 0 } }

    /// Pre-seeds Founding Guilds `0x0000..=0x0005` (requires `MAX_GUILDS >= 6`).
    pub fn with_founding_guilds() -> Self {
        assert!(MAX_GUILDS >= 6, "capacity must hold founding guilds 0x0000..=0x0005");
        let seeds: [(FoundingGuildKind, &str, &str, u16, u16, u32, u32, &[u8]); 6] = [
            (FoundingGuildKind::CryptographicCommons, "https://schema.qualiadb.org/guild/v1#CryptographicCommons", "https://schema.qualiadb.org/license/v1#CryptographicCommonsProfile", VERIFIER_FRI_STARK, MIN_G0_SELF_CLEAN_BPS, 4_194_304, 2_400, b"qguild:sieve:0x0000:stark-folding"),
            (FoundingGuildKind::OpenMedicineAndBiosphereHealth, "https://schema.qualiadb.org/guild/v1#OpenMedicineAndBiosphereHealth", "https://schema.qualiadb.org/license/v1#HealthCommonsProfile", VERIFIER_INT_SLS_TRAJECTORY | VERIFIER_M31_FREIVALDS, 0, 4_194_304, 2_871, b"qguild:sieve:0x0001:ibc-biosecurity-zero-phi"),
            (FoundingGuildKind::PyroBotanyWatershedClimate, "https://schema.qualiadb.org/guild/v1#PyroBotanyWatershedClimate", "https://schema.qualiadb.org/license/v1#ClimateCommonsProfile", VERIFIER_INT_SLS_TRAJECTORY, 0, 6_291_456, 1_650, b"qguild:sieve:0x0002:pyro-watershed-safety"),
            (FoundingGuildKind::EpistemeFormalAndMotherTongue, "https://schema.qualiadb.org/guild/v1#EpistemeFormalAndMotherTongue", "https://schema.qualiadb.org/license/v1#EpistemeCommonsProfile", VERIFIER_LRAT_PROOF_CHECK | VERIFIER_M31_FREIVALDS, 0, 8_388_608, 950, b"qguild:sieve:0x0003:lrat-mother-tongue-dignity"),
            (FoundingGuildKind::MicrogridEnergyAndCivicLogistics, "https://schema.qualiadb.org/guild/v1#MicrogridEnergyAndCivicLogistics", "https://schema.qualiadb.org/license/v1#MicrogridCommonsProfile", VERIFIER_INT_SLS_TRAJECTORY, 0, 3_670_016, 420, b"qguild:sieve:0x0004:microgrid-opf-safety"),
            (FoundingGuildKind::CleanMaterialsPhotonics, "https://schema.qualiadb.org/guild/v1#CleanMaterialsPhotonics", "https://schema.qualiadb.org/license/v1#MaterialsCommonsProfile", VERIFIER_INT_SLS_TRAJECTORY | VERIFIER_M31_FREIVALDS, 0, 4_718_592, 1_800, b"qguild:sieve:0x0005:clean-materials-non-toxic"),
        ];
        let mut reg = Self::empty();
        for (i, (kind, ont, lic, mask, min_bps, ws, us, sieve)) in seeds.into_iter().enumerate() {
            let cf = *blake3::hash(lic.as_bytes()).as_bytes();
            let mut crest = [0u8; 16];
            crest.copy_from_slice(&cf[..16]);
            reg.entries[i] = Some(PouwGuildCharter {
                guild_id: kind as u16, allowed_verifier_mask: mask, min_epoch_share_bps: min_bps,
                max_epoch_share_bps: MAX_GUILD_CONSENSUS_CAP_BPS, max_working_set_bytes: ws,
                max_verify_microseconds: us, guild_ontology_qhash: q_hash(ont),
                commons_license_profile_qhash: q_hash(lic),
                steward_fiduciary_quorum_root: *blake3::hash(ont.as_bytes()).as_bytes(),
                shacl_safety_sieve_blake3: *blake3::hash(sieve).as_bytes(),
                active_job_queue_merkle_root: [0u8; 32], sponsored_bounty_pool: LeU128::ZERO,
                guild_crest_blake3_prefix: crest,
            });
        }
        reg.count = seeds.len();
        reg
    }

    pub fn validate_charter(c: &PouwGuildCharter) -> Result<(), GuildError> {
        if c.allowed_verifier_mask == 0 || (c.allowed_verifier_mask & !ALL_VERIFIER_MASK) != 0 { return Err(GuildError::InvalidVerifierMask); }
        if c.max_epoch_share_bps == 0 || c.max_epoch_share_bps > MAX_GUILD_CONSENSUS_CAP_BPS || c.min_epoch_share_bps > c.max_epoch_share_bps { return Err(GuildError::InvalidEpochShareCap); }
        if c.guild_id == GUILD_CRYPTOGRAPHIC_COMMONS && c.min_epoch_share_bps < MIN_G0_SELF_CLEAN_BPS { return Err(GuildError::G0FloorViolation); }
        if c.max_working_set_bytes == 0 || c.max_working_set_bytes > MAX_GUILD_WORKING_SET_BYTES { return Err(GuildError::WorkingSetExceeded); }
        if c.max_verify_microseconds == 0 || c.max_verify_microseconds > MAX_GUILD_VERIFY_USECS { return Err(GuildError::VerifyBudgetExceeded); }
        if c.guild_ontology_qhash == 0 || c.commons_license_profile_qhash == 0 || c.shacl_safety_sieve_blake3 == [0u8; 32] || c.steward_fiduciary_quorum_root == [0u8; 32] { return Err(GuildError::MissingCharterAnchor); }
        Ok(())
    }

    /// Charters a new guild enforcing `>= 2` distinct pinned `PersonaFicta` `ML-DSA-65` endorsements.
    pub fn register_chartered_guild(
        &mut self, charter: PouwGuildCharter, endorsements: &[GuildCharterEndorsement],
        trusted_fiduciary_pk_digests: &[[u8; 32]], now_epoch: u64,
    ) -> Result<(), GuildError> {
        Self::validate_charter(&charter)?;
        if self.get(charter.guild_id).is_some() { return Err(GuildError::GuildAlreadyRegistered); }
        if self.count >= MAX_GUILDS { return Err(GuildError::RegistryFull); }
        if endorsements.len() < MIN_FIDUCIARY_ENDORSEMENTS { return Err(GuildError::InsufficientFiduciaryEndorsements); }
        for (idx, e) in endorsements.iter().enumerate() {
            let pk_digest = *blake3::hash(&e.fiduciary_pk_bytes).as_bytes();
            let mut trusted = false;
            for pinned in trusted_fiduciary_pk_digests { if ct_eq_32(&pk_digest, pinned) { trusted = true; } }
            if !trusted { return Err(GuildError::UntrustedFiduciary); }
            for prev in &endorsements[..idx] {
                if ct_eq_32(&pk_digest, blake3::hash(&prev.fiduciary_pk_bytes).as_bytes()) { return Err(GuildError::DuplicateFiduciaryEndorsement); }
            }
            if now_epoch < e.issued_at_epoch || now_epoch > e.expires_at_epoch { return Err(GuildError::ExpiredEndorsement); }
            let vk = decode_mldsa65_vk(&e.fiduciary_pk_bytes).map_err(|_| GuildError::InvalidEndorsementSignature)?;
            let enc = EncodedSignature::<MlDsa65>::try_from(e.signature_bytes.as_slice()).map_err(|_| GuildError::InvalidEndorsementSignature)?;
            let sig = MlDsaSignature::<MlDsa65>::decode(&enc).ok_or(GuildError::InvalidEndorsementSignature)?;
            let msg = charter_endorsement_message(&charter, e.issued_at_epoch, e.expires_at_epoch);
            if !vk.verify_with_context(&msg, CTX_GUILD_CHARTER_ENDORSEMENT, &sig) { return Err(GuildError::InvalidEndorsementSignature); }
        }
        self.entries[self.count] = Some(charter);
        self.count += 1;
        Ok(())
    }

    #[inline] pub fn get(&self, guild_id: u16) -> Option<&PouwGuildCharter> {
        self.entries[..self.count].iter().filter_map(Option::as_ref).find(|c| c.guild_id == guild_id)
    }
    #[inline] pub const fn len(&self) -> usize { self.count }
    #[inline] pub const fn is_empty(&self) -> bool { self.count == 0 }
    #[inline] pub fn iter(&self) -> impl Iterator<Item = &PouwGuildCharter> {
        self.entries[..self.count].iter().filter_map(Option::as_ref)
    }
}

/// Validates a worker's 2-epoch pre-committed `WorkerGuildAllocation` pledge against `registry`.
pub fn validate_worker_allocation(
    alloc: &WorkerGuildAllocation, submission_epoch: u64,
    unfolded_mldsa_batches_exist: bool, registry: &GuildRegistry<32>,
) -> Result<(), GuildError> {
    if alloc.reserved_pad != 0 { return Err(GuildError::NonZeroPadding); }
    if alloc.worker_commitment_id == [0u8; 32] { return Err(GuildError::MissingWorkerCommitment); }
    if alloc.pledge_signature_digest == [0u8; 32] { return Err(GuildError::MissingPledgeSignature); }
    if alloc.max_daily_millijoules == 0 { return Err(GuildError::InvalidEnergyBudget); }
    if alloc.g0_self_clean_bps > 10_000 { return Err(GuildError::InvalidG0Allocation); }
    if unfolded_mldsa_batches_exist && alloc.g0_self_clean_bps < MIN_G0_SELF_CLEAN_BPS { return Err(GuildError::G0FloorViolation); }
    let min_epoch = submission_epoch.checked_add(MIN_ALLOCATION_DELAY_EPOCHS).ok_or(GuildError::ArithmeticOverflow)?;
    if alloc.effective_from_epoch < min_epoch { return Err(GuildError::AllocationDelayNotMet); }
    if registry.get(alloc.primary_guild_id).is_none() || registry.get(alloc.secondary_guild_id).is_none() { return Err(GuildError::UnknownGuild); }
    Ok(())
}

/// Exact integer Design B difficulty: `d_global * max(1, active_share_bps / 3_500)` (ceil above cap).
pub fn effective_guild_difficulty_scaled(d_global_scaled: u128, active_share_bps: u32) -> u128 {
    let cap = MAX_GUILD_CONSENSUS_CAP_BPS as u128;
    if active_share_bps <= MAX_GUILD_CONSENSUS_CAP_BPS as u32 { return d_global_scaled; }
    let scaled = match d_global_scaled.checked_mul(active_share_bps as u128) {
        Some(prod) => (prod / cap).saturating_add(u128::from(prod % cap != 0)),
        None => {
            let (q, r) = (d_global_scaled / cap, d_global_scaled % cap);
            let rem = r.saturating_mul(active_share_bps as u128);
            q.saturating_mul(active_share_bps as u128).saturating_add(rem / cap + u128::from(rem % cap != 0))
        }
    };
    if scaled < d_global_scaled { d_global_scaled } else { scaled }
}

/// Candidate work unit queued inside a guild's Merkle dispatch queue.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct QueuedGuildJob {
    pub job_id: [u8; 32],
    pub guild_id: u16,
    pub required_verifier_mask: u16,
    pub bioregion_cb_usri: u32,
    pub working_set_bytes: u32,
}

fn find_pref<'a>(guild_id: u16, cb_usri: u32, reg: &GuildRegistry<32>, q: &'a [QueuedGuildJob]) -> Option<&'a QueuedGuildJob> {
    let ok = |j: &QueuedGuildJob| {
        reg.get(j.guild_id).is_some_and(|c| {
            j.required_verifier_mask != 0 && (j.required_verifier_mask & !c.allowed_verifier_mask) == 0
                && j.working_set_bytes > 0 && j.working_set_bytes <= c.max_working_set_bytes
        })
    };
    if cb_usri != 0 {
        if let Some(j) = q.iter().find(|j| j.guild_id == guild_id && j.bioregion_cb_usri == cb_usri && ok(j)) { return Some(j); }
    }
    q.iter().find(|j| j.guild_id == guild_id && ok(j))
}

/// Selects next admissible job honoring `G0` self-clean priority, `CB-USRI` affinity, and primary -> secondary fallback.
pub fn select_next_guild_job<'a>(
    alloc: &WorkerGuildAllocation, registry: &GuildRegistry<32>, queue: &'a [QueuedGuildJob],
    unfolded_mldsa_batches_exist: bool, current_g0_done_bps: u16,
) -> Option<&'a QueuedGuildJob> {
    if unfolded_mldsa_batches_exist && current_g0_done_bps < alloc.g0_self_clean_bps.max(MIN_G0_SELF_CLEAN_BPS) {
        if let Some(j) = find_pref(GUILD_CRYPTOGRAPHIC_COMMONS, alloc.bioregion_affinity_cb_usri, registry, queue) { return Some(j); }
    }
    find_pref(alloc.primary_guild_id, alloc.bioregion_affinity_cb_usri, registry, queue)
        .or_else(|| find_pref(alloc.secondary_guild_id, alloc.bioregion_affinity_cb_usri, registry, queue))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ml_dsa::ExpandedSigningKey;
    use qualia_vault::encode_mldsa65_vk;

    fn sign_charter(seed: [u8; 32], c: &PouwGuildCharter, iat: u64, exp: u64) -> ([u8; 32], GuildCharterEndorsement) {
        let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&seed.into());
        let vk = sk.verifying_key().clone();
        let pk_bytes = encode_mldsa65_vk(&vk);
        let sig = sk.sign_deterministic(&charter_endorsement_message(c, iat, exp), CTX_GUILD_CHARTER_ENDORSEMENT).expect("sign");
        let mut sig_bytes = [0u8; ML_DSA_65_SIG_LEN];
        sig_bytes.copy_from_slice(sig.encode().as_slice());
        (*blake3::hash(&pk_bytes).as_bytes(), GuildCharterEndorsement { fiduciary_pk_bytes: pk_bytes, signature_bytes: sig_bytes, issued_at_epoch: iat, expires_at_epoch: exp })
    }

    #[test]
    fn sheet5_section_b_minority_attack_design_b_vs_a() {
        let honest: [u128; 10] = [250, 310, 190, 110, 60, 40, 10, 10, 10, 10];
        let attack: [u128; 10] = [0, 0, 0, 0, 0, 0, 25, 25, 25, 25];
        let (total_h, total_a) = (honest.iter().sum::<u128>(), attack.iter().sum::<u128>());
        let (total_w, scale, target) = (total_h + total_a, 1_000_000u128, 1_000u128);
        assert_eq!((total_h, total_a, total_w), (1_000, 100, 1_100));
        let d_global = total_w * scale / target;
        let (mut b_tot, mut b_att, mut a_att) = (0u128, 0u128, 0u128);
        for g in 0..10 {
            let gw = honest[g] + attack[g];
            let d_g = effective_guild_difficulty_scaled(d_global, (gw * 10_000 / total_w) as u32);
            assert_eq!(d_g, d_global);
            b_tot += gw * scale * 1_000 / d_g;
            b_att += attack[g] * scale * 1_000 / d_g;
            a_att += attack[g] * 100_000 / gw;
        }
        let (b_ppm, phys_ppm, a_ppm) = (b_att * 1_000_000 / b_tot, total_a * 1_000_000 / total_w, a_att * 1_000_000 / (target * 1_000));
        assert!((90_900..=90_910).contains(&b_ppm) && b_ppm / 100 == phys_ppm / 100);
        assert!((285_700..=285_720).contains(&a_ppm) && a_ppm * 100 / phys_ppm == 314);
    }

    #[test]
    fn sheet5_section_c_epidemic_surge_cap() {
        let scale = 1_000_000u128;
        let (d0, d1, dr) = (effective_guild_difficulty_scaled(scale, 2_500), effective_guild_difficulty_scaled(scale, 6_000), effective_guild_difficulty_scaled(scale, 1_500));
        assert_eq!((d0, dr), (scale, scale));
        assert!(d1 >= 1_714_286);
        let (t0, t1, tr) = (250 * scale * 1_000 / d0, 600 * scale * 1_000 / d1, 150 * scale * 1_000 / dr);
        assert_eq!((t0, tr), (250_000, 150_000));
        assert!((349_990..=350_000).contains(&t1) && t0 + t1 + tr <= 750_000);
        assert_eq!((600u64 * 240, 250u64 * 240, 150u64 * 240), (144_000, 60_000, 36_000));
    }

    #[test]
    fn dynamic_charter_0x000a_allocation_and_scheduler() {
        let mut reg = GuildRegistry::<32>::with_founding_guilds();
        assert_eq!(reg.len(), 6);
        let mut c = *reg.get(GUILD_OPEN_MEDICINE).unwrap();
        c.guild_id = 0x000A;
        c.allowed_verifier_mask = VERIFIER_INT_SLS_TRAJECTORY | VERIFIER_LRAT_PROOF_CHECK;
        c.sponsored_bounty_pool = LeU128::from_u64(50_000);
        let ((pk1, e1), (_, e2), (_, e3)) = (sign_charter([0x11; 32], &c, 10, 50), sign_charter([0x22; 32], &c, 10, 50), sign_charter([0x33; 32], &c, 10, 50));
        let pk2 = *blake3::hash(&e2.fiduciary_pk_bytes).as_bytes();
        let pinned = [pk1, pk2];
        assert_eq!(reg.register_chartered_guild(c, &[e1, e1], &pinned, 12), Err(GuildError::DuplicateFiduciaryEndorsement));
        assert_eq!(reg.register_chartered_guild(c, &[e1, e3], &pinned, 12), Err(GuildError::UntrustedFiduciary));
        assert_eq!(reg.register_chartered_guild(c, &[e1, e2], &pinned, 51), Err(GuildError::ExpiredEndorsement));
        assert_eq!(reg.register_chartered_guild(c, &[e1], &pinned, 12), Err(GuildError::InsufficientFiduciaryEndorsements));
        let (mut bad, mut g0_bad) = (c, *reg.get(GUILD_CRYPTOGRAPHIC_COMMONS).unwrap());
        bad.max_epoch_share_bps = 3_501; assert_eq!(GuildRegistry::<32>::validate_charter(&bad), Err(GuildError::InvalidEpochShareCap));
        bad = c; bad.allowed_verifier_mask = 16; assert_eq!(GuildRegistry::<32>::validate_charter(&bad), Err(GuildError::InvalidVerifierMask));
        bad = c; bad.max_working_set_bytes = MAX_GUILD_WORKING_SET_BYTES + 1; assert_eq!(GuildRegistry::<32>::validate_charter(&bad), Err(GuildError::WorkingSetExceeded));
        bad = c; bad.max_verify_microseconds = MAX_GUILD_VERIFY_USECS + 1; assert_eq!(GuildRegistry::<32>::validate_charter(&bad), Err(GuildError::VerifyBudgetExceeded));
        g0_bad.min_epoch_share_bps = 2_499; assert_eq!(GuildRegistry::<32>::validate_charter(&g0_bad), Err(GuildError::G0FloorViolation));
        reg.register_chartered_guild(c, &[e1, e2], &pinned, 12).unwrap();
        assert!(reg.get(0x000A).is_some() && reg.len() == 7);

        let mut alloc = WorkerGuildAllocation {
            worker_commitment_id: [0xA5; 32], primary_guild_id: 0x000A, secondary_guild_id: GUILD_OPEN_MEDICINE,
            g0_self_clean_bps: 2_500, energy_schedule_flags: ENERGY_FLAG_SOLAR_SURPLUS_ONLY,
            effective_from_epoch: 12, bioregion_affinity_cb_usri: 42, reserved_pad: 0,
            max_daily_millijoules: 5_000_000, pledge_signature_digest: [0x77; 32],
        };
        validate_worker_allocation(&alloc, 10, true, &reg).unwrap();
        alloc.effective_from_epoch = 11; assert_eq!(validate_worker_allocation(&alloc, 10, true, &reg), Err(GuildError::AllocationDelayNotMet));
        alloc.effective_from_epoch = 12; alloc.g0_self_clean_bps = 2_000; assert_eq!(validate_worker_allocation(&alloc, 10, true, &reg), Err(GuildError::G0FloorViolation));
        alloc.g0_self_clean_bps = 2_500; alloc.reserved_pad = 1; assert_eq!(validate_worker_allocation(&alloc, 10, true, &reg), Err(GuildError::NonZeroPadding));
        alloc.reserved_pad = 0;
        alloc.pledge_signature_digest = [0u8; 32]; assert_eq!(validate_worker_allocation(&alloc, 10, true, &reg), Err(GuildError::MissingPledgeSignature));
        alloc.pledge_signature_digest = [0x77; 32];

        let jobs = [
            QueuedGuildJob { job_id: [1; 32], guild_id: 0x000A, required_verifier_mask: VERIFIER_INT_SLS_TRAJECTORY, bioregion_cb_usri: 7, working_set_bytes: 1_024 },
            QueuedGuildJob { job_id: [2; 32], guild_id: 0x000A, required_verifier_mask: VERIFIER_LRAT_PROOF_CHECK, bioregion_cb_usri: 42, working_set_bytes: 1_024 },
            QueuedGuildJob { job_id: [3; 32], guild_id: GUILD_CRYPTOGRAPHIC_COMMONS, required_verifier_mask: VERIFIER_FRI_STARK, bioregion_cb_usri: 0, working_set_bytes: 2_048 },
        ];
        assert_eq!(select_next_guild_job(&alloc, &reg, &jobs, true, 1_000).unwrap().job_id, [3; 32]);
        assert_eq!(select_next_guild_job(&alloc, &reg, &jobs, true, 2_500).unwrap().job_id, [2; 32]);
        alloc.primary_guild_id = GUILD_MICROGRID_LOGISTICS;
        assert_eq!(select_next_guild_job(&alloc, &reg, &[QueuedGuildJob { job_id: [4; 32], guild_id: GUILD_OPEN_MEDICINE, required_verifier_mask: VERIFIER_M31_FREIVALDS, bioregion_cb_usri: 9, working_set_bytes: 4_096 }], false, 0).unwrap().job_id, [4; 32]);
    }

    #[test]
    fn v1_v2_v3_v4_verifier_primitives() {
        let mut digests = [[0u8; 32]; 16];
        for (i, d) in digests.iter_mut().enumerate() { d[0] = i as u8; d[1] = 0x5A; }
        let proof = qualia_pouw::fold_ml_dsa_batch_fri(&digests, 7).unwrap();
        let fs_pair = qualia_pouw::derive_fri_pair_index(&proof.sig_merkle_root, proof.batch_count, 0, &proof.fri_folding_roots[0], 8);
        let queries = qualia_pouw::open_fri_spot_check(&digests, 7, fs_pair).unwrap();
        verify_v1_fri_stark(&proof, &queries).unwrap();
        let mut bad_q = queries;
        bad_q[0].folded_m31 = qualia_pouw::m31_add(bad_q[0].folded_m31, 1);
        assert_eq!(verify_v1_fri_stark(&proof, &bad_q), Err(GuildError::V1FriStarkFailed));

        const DIM: usize = 8;
        let (mut a, mut b, mut c) = ([0u32; DIM * DIM], [0u32; DIM * DIM], [0u32; DIM * DIM]);
        for i in 0..(DIM * DIM) { a[i] = (i as u32 * 7 + 3) % qualia_pouw::M31_PRIME; b[i] = (i as u32 * 11 + 5) % qualia_pouw::M31_PRIME; }
        let seed = [0x33u8; 32];
        let (mut u, mut v) = ([0u32; DIM * qualia_pouw::BLIND_RANK_R], [0u32; qualia_pouw::BLIND_RANK_R * DIM]);
        qualia_pouw::expand_low_rank_blinding(&seed, DIM, &mut u, &mut v).unwrap();
        qualia_pouw::blinded_m31_gemm(&a, &b, &u, &v, DIM, &mut c).unwrap();
        let root = qualia_pouw::compute_freivalds_transcript_root(&seed, DIM, &c);
        let (mut sr, mut sbr, mut svr, mut scr) = ([0u32; DIM], [0u32; DIM], [0u32; qualia_pouw::BLIND_RANK_R], [0u32; DIM]);
        verify_v2_m31_freivalds(&a, &b, &c, &u, &v, DIM, &seed, &root, &mut sr, &mut sbr, &mut svr, &mut scr).unwrap();
        let mut bad_c = c; bad_c[0] = qualia_pouw::m31_add(bad_c[0], 1);
        assert_eq!(verify_v2_m31_freivalds(&a, &b, &bad_c, &u, &v, DIM, &seed, &root, &mut sr, &mut sbr, &mut svr, &mut scr), Err(GuildError::V2FreivaldsFailed));

        let lin = [-5i32, 3, -7, 4];
        let quad = [0i16, -4, 6, 0, -4, 0, 2, -3, 6, 2, 0, -5, 0, -3, -5, 0];
        let mut spec = SlsWalkSpec {
            epoch_dag_root: [0x11; 32], prev_pouw_hash: [0x22; 32], precommitted_worker_id: [0x33; 32],
            job_id: [0x44; 32], trial_nonce: 9, num_vars: 4, walk_steps: 256,
            expected_energy_i32: 0, expected_transcript_blake3: [0u8; 32],
        };
        let mut state = [0u8; 4];
        let (e, tr) = run_v3_int_sls_walk(&spec, &lin, &quad, &mut state).unwrap();
        spec.expected_energy_i32 = e; spec.expected_transcript_blake3 = tr;
        verify_v3_int_sls_trajectory(&spec, &lin, &quad, &state).unwrap();
        let mut bad_state = state; bad_state[0] ^= 1;
        assert_eq!(verify_v3_int_sls_trajectory(&spec, &lin, &quad, &bad_state), Err(GuildError::V3SlsStateMismatch));
        let mut bad_tr = spec; bad_tr.expected_transcript_blake3[0] ^= 1;
        assert_eq!(verify_v3_int_sls_trajectory(&bad_tr, &lin, &quad, &state), Err(GuildError::V3SlsTranscriptMismatch));
        spec.expected_energy_i32 += 1;
        assert_eq!(verify_v3_int_sls_trajectory(&spec, &lin, &quad, &state), Err(GuildError::V3SlsEnergyMismatch));

        let formula: [&[i32]; 4] = [&[1, 2], &[-1, 2], &[1, -2], &[-1, -2]];
        let valid_steps = [
            LratProofStep { clause: LratClause { id: 5, literals: &[2] }, antecedents: &[1, 2], delete_ids: &[1, 2] },
            LratProofStep { clause: LratClause { id: 6, literals: &[-2] }, antecedents: &[3, 4], delete_ids: &[3, 4] },
            LratProofStep { clause: LratClause { id: 7, literals: &[] }, antecedents: &[5, 6], delete_ids: &[] },
        ];
        verify_v4_lrat_proof_check(&formula, &valid_steps).unwrap();
        assert_eq!(verify_v4_lrat_proof_check(&formula, &[LratProofStep { clause: LratClause { id: 5, literals: &[] }, antecedents: &[1], delete_ids: &[] }]), Err(GuildError::V4LratUnsoundStep));
        assert_eq!(verify_v4_lrat_proof_check(&formula, &[LratProofStep { clause: LratClause { id: 5, literals: &[1, -1] }, antecedents: &[1], delete_ids: &[] }]), Err(GuildError::V4LratUnsoundStep));
        assert_eq!(verify_v4_lrat_proof_check(&formula, &[valid_steps[0], LratProofStep { clause: LratClause { id: 6, literals: &[] }, antecedents: &[1, 5], delete_ids: &[] }]), Err(GuildError::V4LratInvalidAntecedent));
        assert_eq!(verify_v4_lrat_proof_check(&formula, &[valid_steps[0], LratProofStep { clause: LratClause { id: 5, literals: &[] }, antecedents: &[3, 4], delete_ids: &[] }]), Err(GuildError::V4LratInvalidClause));
        assert_eq!(verify_v4_lrat_proof_check(&formula, &valid_steps[..2]), Err(GuildError::V4LratMissingEmptyClause));
    }
}
