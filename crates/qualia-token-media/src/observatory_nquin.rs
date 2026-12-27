// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Zero-heap `#![no_std]` in-memory `.q42` `NQuin` observatory query evaluator enforcing `k >= 25`.

use qualia_vault::{q_hash, LeU128, NQuin};

use crate::sparql_registry::{
    validate_registry_entry, CommonsTokenRegistryEntry, RegistryError, MAX_ENERGY_CLASS,
    MAX_TRANCHE_CODE, MIN_ENERGY_CLASS, MIN_PUBLIC_COHORT_SIZE,
};

/// Number of `NQuin` assertions emitted per `CommonsTokenRegistryEntry`.
pub const ENTRY_NQUIN_COUNT: usize = 11;

#[inline] pub fn graph_commons_registry() -> u64 { q_hash("q42://registry/commons-tokens") }
#[inline] pub fn graph_observatory_bioregion() -> u64 { q_hash("https://observatory.civics.au/sparql") }
#[inline] fn pred_ontology_qhash() -> u64 { q_hash("https://ns.civics.au/qualiadb/token-media#ontologyQhash") }
#[inline] fn pred_active_branch_q() -> u64 { q_hash("https://ns.civics.au/qualiadb/token-media#activeBranchQ") }
#[inline] fn pred_recouped_lo() -> u64 { q_hash("https://ns.civics.au/qualiadb/token-media#recoupedUnitsLo") }
#[inline] fn pred_recouped_hi() -> u64 { q_hash("https://ns.civics.au/qualiadb/token-media#recoupedUnitsHi") }
#[inline] fn pred_cap_lo() -> u64 { q_hash("https://ns.civics.au/qualiadb/token-media#recoupmentCapUnitsLo") }
#[inline] fn pred_cap_hi() -> u64 { q_hash("https://ns.civics.au/qualiadb/token-media#recoupmentCapUnitsHi") }
#[inline] fn pred_energy_class() -> u64 { q_hash("https://ns.civics.au/qualiadb/token-media#energyClass") }
#[inline] fn pred_tranche() -> u64 { q_hash("https://ns.civics.au/qualiadb/token-media#tranche") }
#[inline] fn pred_flags() -> u64 { q_hash("https://ns.civics.au/qualiadb/token-media#registryFlags") }
#[inline] fn pred_cohort_size() -> u64 { q_hash("https://ns.civics.au/qualiadb/token-media#contributorCohortSize") }
#[inline] fn pred_cb_usri_cell() -> u64 { q_hash("https://ns.civics.au/qualiadb/token-media#cbUsriCell") }

/// Domain-separated 64-bit `.q42` subject identifier for a 32-byte `token_id`.
#[inline]
pub fn q_hash_token(token_id: &[u8; 32]) -> u64 {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-token-media/q42-token-id/v1\0");
    h.update(token_id);
    let b = h.finalize();
    let d = b.as_bytes();
    u64::from_le_bytes([d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]])
}

/// Domain-separated 64-bit `.q42` identifier for a 16-byte `CB-USRI` bioregion cell.
#[inline]
pub fn q_hash_cell(cb_usri_cell: &[u8; 16]) -> u64 {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-token-media/q42-cb-usri/v1\0");
    h.update(cb_usri_cell);
    let b = h.finalize();
    let d = b.as_bytes();
    u64::from_le_bytes([d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]])
}

#[inline]
fn split_leu128(v: LeU128) -> (u64, u64) {
    let lo = u64::from_le_bytes([v.0[0], v.0[1], v.0[2], v.0[3], v.0[4], v.0[5], v.0[6], v.0[7]]);
    let hi = u64::from_le_bytes([v.0[8], v.0[9], v.0[10], v.0[11], v.0[12], v.0[13], v.0[14], v.0[15]]);
    (lo, hi)
}

#[inline]
fn join_leu128(lo: u64, hi: u64) -> LeU128 {
    let mut b = [0u8; 16];
    b[0..8].copy_from_slice(&lo.to_le_bytes());
    b[8..16].copy_from_slice(&hi.to_le_bytes());
    LeU128(b)
}

/// Encodes a validated [`CommonsTokenRegistryEntry`] losslessly into `11` `.q42` `NQuin` records.
pub fn encode_registry_entry_nquins(
    entry: &CommonsTokenRegistryEntry,
    out: &mut [NQuin],
) -> Result<usize, RegistryError> {
    validate_registry_entry(entry)?;
    if out.len() < ENTRY_NQUIN_COUNT {
        return Err(RegistryError::BufferFull);
    }
    let subj = q_hash_token(&entry.token_id);
    let g_reg = graph_commons_registry();
    let g_obs = graph_observatory_bioregion();
    let ep = entry.updated_epoch;
    let ft = u64::from(entry.flags);
    let (rec_lo, rec_hi) = split_leu128(entry.recouped_units);
    let (cap_lo, cap_hi) = split_leu128(entry.recoupment_cap_units);
    let rows = [
        (pred_ontology_qhash(), entry.ontology_qhash, g_reg),
        (pred_active_branch_q(), u64::from(entry.active_branch_q), g_reg),
        (pred_recouped_lo(), rec_lo, g_reg),
        (pred_recouped_hi(), rec_hi, g_reg),
        (pred_cap_lo(), cap_lo, g_reg),
        (pred_cap_hi(), cap_hi, g_reg),
        (pred_energy_class(), u64::from(entry.energy_class), g_reg),
        (pred_tranche(), u64::from(entry.tranche), g_reg),
        (pred_flags(), u64::from(entry.flags), g_reg),
        (pred_cohort_size(), u64::from(entry.contributor_cohort_size), g_obs),
        (pred_cb_usri_cell(), q_hash_cell(&entry.cb_usri_cell), g_obs),
    ];
    for (i, (predicate_id, object_id, graph_context_id)) in rows.into_iter().enumerate() {
        out[i] = NQuin {
            subject_id: subj,
            predicate_id,
            object_id,
            graph_context_id,
            temporal_epoch: ep,
            flags_and_tier: ft,
        };
    }
    Ok(ENTRY_NQUIN_COUNT)
}

/// Filter specification for the `#![no_std]` in-memory `.q42` `NQuin` observatory evaluator.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ObservatoryQuery {
    pub cb_usri_cell_filter: Option<[u8; 16]>,
    pub branch_q_filter: Option<u8>,
    pub ontology_qhash_filter: Option<u64>,
    pub min_cohort_size: u32,
    pub required_flags: u8,
    pub graph_filter: Option<u64>,
}

/// Aggregated validated subject returned by [`execute_observatory_nquin_query`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ObservatoryMatch {
    pub subject_id: u64,
    pub ontology_qhash: u64,
    pub active_branch_q: u8,
    pub contributor_cohort_size: u32,
    pub cb_usri_cell_qhash: u64,
    pub recouped_units: LeU128,
    pub recoupment_cap_units: LeU128,
    pub energy_class: u8,
    pub tranche: u8,
    pub flags: u8,
    pub temporal_epoch: u64,
}

/// Evaluates an in-memory `.q42` `NQuin` slice using zero heap allocation.
///
/// Unconditionally rejects queries requesting `min_cohort_size < 25` and suppresses any subject
/// failing `k >= 25`, `branch_q <= 3`, `energy_class in 1..=4`, `tranche <= 3`, or `recouped <= cap`.
pub fn execute_observatory_nquin_query(
    nquins: &[NQuin],
    query: &ObservatoryQuery,
    out: &mut [ObservatoryMatch],
) -> Result<usize, RegistryError> {
    if query.min_cohort_size < MIN_PUBLIC_COHORT_SIZE {
        return Err(RegistryError::CohortBelowK25);
    }
    if let Some(bq) = query.branch_q_filter {
        if bq > 3 {
            return Err(RegistryError::InvalidBranchState);
        }
    }
    let cell_filter_qhash = query.cb_usri_cell_filter.as_ref().map(q_hash_cell);
    let p_ont = pred_ontology_qhash();
    let p_bq = pred_active_branch_q();
    let p_rec_lo = pred_recouped_lo();
    let p_rec_hi = pred_recouped_hi();
    let p_cap_lo = pred_cap_lo();
    let p_cap_hi = pred_cap_hi();
    let p_ec = pred_energy_class();
    let p_tr = pred_tranche();
    let p_fl = pred_flags();
    let p_k = pred_cohort_size();
    let p_cell = pred_cb_usri_cell();

    let mut written = 0usize;
    for i in 0..nquins.len() {
        if written >= out.len() {
            break;
        }
        let subj = nquins[i].subject_id;
        if nquins[..i].iter().any(|prev| prev.subject_id == subj) {
            continue;
        }
        let (mut ont, mut bq, mut ec, mut tr, mut fl) = (None, None, None, None, None);
        let (mut rec_lo, mut rec_hi, mut cap_lo, mut cap_hi) = (None, 0u64, None, 0u64);
        let (mut cohort, mut cell, mut epoch) = (None, None, 0u64);
        let mut graph_matched = query.graph_filter.is_none();

        for q in &nquins[i..] {
            if q.subject_id != subj {
                continue;
            }
            if let Some(gf) = query.graph_filter {
                if q.graph_context_id == gf {
                    graph_matched = true;
                }
            }
            if q.temporal_epoch > epoch {
                epoch = q.temporal_epoch;
            }
            let pid = q.predicate_id;
            if pid == p_ont { ont = Some(q.object_id); }
            else if pid == p_bq { bq = u8::try_from(q.object_id).ok(); }
            else if pid == p_rec_lo { rec_lo = Some(q.object_id); }
            else if pid == p_rec_hi { rec_hi = q.object_id; }
            else if pid == p_cap_lo { cap_lo = Some(q.object_id); }
            else if pid == p_cap_hi { cap_hi = q.object_id; }
            else if pid == p_ec { ec = u8::try_from(q.object_id).ok(); }
            else if pid == p_tr { tr = u8::try_from(q.object_id).ok(); }
            else if pid == p_fl { fl = u8::try_from(q.object_id).ok(); }
            else if pid == p_k { cohort = u32::try_from(q.object_id).ok(); }
            else if pid == p_cell { cell = Some(q.object_id); }
        }
        if !graph_matched {
            continue;
        }
        let (Some(ontology_qhash), Some(active_branch_q), Some(energy_class), Some(tranche), Some(flags)) =
            (ont, bq, ec, tr, fl) else { continue; };
        let (Some(rlo), Some(clo), Some(contributor_cohort_size), Some(cb_usri_cell_qhash)) =
            (rec_lo, cap_lo, cohort, cell) else { continue; };

        if active_branch_q > 3
            || !(MIN_ENERGY_CLASS..=MAX_ENERGY_CLASS).contains(&energy_class)
            || tranche > MAX_TRANCHE_CODE
        {
            continue;
        }
        let recouped_units = join_leu128(rlo, rec_hi);
        let recoupment_cap_units = join_leu128(clo, cap_hi);
        if recouped_units.gt(recoupment_cap_units) {
            continue;
        }
        if contributor_cohort_size < query.min_cohort_size
            || contributor_cohort_size < MIN_PUBLIC_COHORT_SIZE
        {
            continue;
        }
        if (flags & query.required_flags) != query.required_flags {
            continue;
        }
        if let Some(cf) = cell_filter_qhash {
            if cb_usri_cell_qhash != cf {
                continue;
            }
        }
        if let Some(bf) = query.branch_q_filter {
            if active_branch_q != bf {
                continue;
            }
        }
        if let Some(of) = query.ontology_qhash_filter {
            if ontology_qhash != of {
                continue;
            }
        }
        out[written] = ObservatoryMatch {
            subject_id: subj,
            ontology_qhash,
            active_branch_q,
            contributor_cohort_size,
            cb_usri_cell_qhash,
            recouped_units,
            recoupment_cap_units,
            energy_class,
            tranche,
            flags,
            temporal_epoch: epoch,
        };
        written += 1;
    }
    Ok(written)
}
