// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `V4`: `#![no_std]` zero-heap `LRAT` checker supporting `i32` signed antecedents
//! (positive RUP hints + negative **RAT** pivot clauses with full database completeness check),
//! caller-provided slice storage (no fixed 256/512 caps), `(epoch, job_id)` proof binding,
//! and a bounded `#![no_std]` `.lrat` text parser.

use qualia_vault::ct_eq_32;

use crate::GuildError;

/// Clause with its 1-based `LRAT` clause identifier.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LratClause<'a> {
    pub id: u32,
    pub literals: &'a [i32],
}

/// Single `LRAT` derivation step: positive antecedents are RUP hints; negative `-aid` entries
/// introduce RAT resolution obligations against active clause `aid` containing `-clause.literals[0]`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct LratProofStep<'a> {
    pub clause: LratClause<'a>,
    pub antecedents: &'a [i32],
    pub delete_ids: &'a [u32],
}

/// Caller-owned clause table entry indexed by 1-based clause ID (`slot 0` unused).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct LratClauseSlot<'a> {
    pub clause: Option<&'a [i32]>,
    pub used: bool,
}

/// Zero-heap parsed `.lrat` step referencing caller-provided literal/antecedent/deletion slices.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct ParsedLratStep {
    pub id: u32,
    pub is_deletion_only: bool,
    pub lit_start: usize,
    pub lit_len: usize,
    pub ant_start: usize,
    pub ant_len: usize,
    pub del_start: usize,
    pub del_len: usize,
}

impl ParsedLratStep {
    pub fn as_proof_step<'a>(
        &self,
        lits_buf: &'a [i32],
        ants_buf: &'a [i32],
        del_buf: &'a [u32],
    ) -> LratProofStep<'a> {
        LratProofStep {
            clause: LratClause { id: self.id, literals: &lits_buf[self.lit_start..self.lit_start + self.lit_len] },
            antecedents: &ants_buf[self.ant_start..self.ant_start + self.ant_len],
            delete_ids: &del_buf[self.del_start..self.del_start + self.del_len],
        }
    }
}

/// Computes the canonical `BLAKE3` commitment binding an `LRAT` proof to `(epoch, job_id, formula, steps)`.
pub fn compute_lrat_proof_commitment(
    epoch: u64,
    job_id: &[u8; 32],
    formula: &[&[i32]],
    steps: &[LratProofStep<'_>],
) -> [u8; 32] {
    let mut h = blake3::Hasher::new();
    h.update(b"qualia-pouw-guilds/v4-lrat/v2\0");
    h.update(&epoch.to_le_bytes());
    h.update(job_id);
    h.update(&(formula.len() as u64).to_le_bytes());
    for cl in formula {
        h.update(&(cl.len() as u32).to_le_bytes());
        for &l in *cl { h.update(&l.to_le_bytes()); }
    }
    h.update(&(steps.len() as u64).to_le_bytes());
    for st in steps {
        h.update(&st.clause.id.to_le_bytes());
        h.update(&(st.clause.literals.len() as u32).to_le_bytes());
        for &l in st.clause.literals { h.update(&l.to_le_bytes()); }
        h.update(&(st.antecedents.len() as u32).to_le_bytes());
        for &a in st.antecedents { h.update(&a.to_le_bytes()); }
        h.update(&(st.delete_ids.len() as u32).to_le_bytes());
        for &d in st.delete_ids { h.update(&d.to_le_bytes()); }
    }
    *h.finalize().as_bytes()
}

fn parse_i32_token(tok: &str) -> Result<i32, GuildError> {
    tok.parse::<i32>().map_err(|_| GuildError::V4LratParseError)
}

/// Bounded `#![no_std]` zero-heap `.lrat` text parser.
/// Line format: `<id> <lits...> 0 <signed-hints...> 0` or `<id> d <del-ids...> 0`.
pub fn parse_lrat_text_into(
    input: &str,
    lits_buf: &mut [i32],
    ants_buf: &mut [i32],
    del_buf: &mut [u32],
    steps_out: &mut [ParsedLratStep],
) -> Result<usize, GuildError> {
    let (mut li, mut ai, mut di, mut si) = (0usize, 0usize, 0usize, 0usize);
    for raw_line in input.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('c') { continue; }
        let mut toks = line.split_ascii_whitespace();
        let id = toks.next().ok_or(GuildError::V4LratParseError)?.parse::<u32>().map_err(|_| GuildError::V4LratParseError)?;
        if id == 0 { return Err(GuildError::V4LratInvalidClause); }
        let first = toks.next().ok_or(GuildError::V4LratParseError)?;
        if first == "d" {
            let del_start = di;
            let mut saw_zero = false;
            for tok in toks {
                let v = tok.parse::<u32>().map_err(|_| GuildError::V4LratParseError)?;
                if v == 0 { saw_zero = true; break; }
                if di >= del_buf.len() { return Err(GuildError::V4LratCapacityExceeded); }
                del_buf[di] = v; di += 1;
            }
            if !saw_zero || si >= steps_out.len() { return Err(GuildError::V4LratParseError); }
            steps_out[si] = ParsedLratStep { id, is_deletion_only: true, lit_start: li, lit_len: 0, ant_start: ai, ant_len: 0, del_start, del_len: di - del_start };
            si += 1;
            continue;
        }
        let lit_start = li;
        let mut saw_lits_zero = false;
        let mut cur_tok = Some(first);
        while let Some(tok) = cur_tok {
            let v = parse_i32_token(tok)?;
            if v == 0 { saw_lits_zero = true; break; }
            if li >= lits_buf.len() { return Err(GuildError::V4LratCapacityExceeded); }
            lits_buf[li] = v; li += 1;
            cur_tok = toks.next();
        }
        if !saw_lits_zero { return Err(GuildError::V4LratParseError); }
        let ant_start = ai;
        let mut saw_ants_zero = false;
        for tok in toks {
            let v = parse_i32_token(tok)?;
            if v == 0 { saw_ants_zero = true; break; }
            if ai >= ants_buf.len() { return Err(GuildError::V4LratCapacityExceeded); }
            ants_buf[ai] = v; ai += 1;
        }
        if !saw_ants_zero || si >= steps_out.len() { return Err(GuildError::V4LratParseError); }
        steps_out[si] = ParsedLratStep { id, is_deletion_only: false, lit_start, lit_len: li - lit_start, ant_start, ant_len: ai - ant_start, del_start: di, del_len: 0 };
        si += 1;
    }
    Ok(si)
}

#[inline]
fn validate_lrat_lit(lit: i32, max_var: usize) -> Result<usize, GuildError> {
    if lit == 0 || lit == i32::MIN { return Err(GuildError::V4LratInvalidClause); }
    let var = lit.unsigned_abs() as usize;
    if var > max_var { return Err(GuildError::V4LratCapacityExceeded); }
    Ok(var)
}

#[inline]
fn lit_val(assign: &[i8], lit: i32) -> i8 {
    let v = assign[lit.unsigned_abs() as usize];
    if lit > 0 { v } else { -v }
}

#[inline]
fn undo_trail_to(assign: &mut [i8], trail: &[u32], len: &mut usize, target: usize) {
    while *len > target { *len -= 1; assign[trail[*len] as usize] = 0; }
}

fn check_rup_hints(
    ants: &[i32], slots: &[LratClauseSlot<'_>], assign: &mut [i8], trail: &mut [u32], trail_len: &mut usize,
) -> Result<(), GuildError> {
    for (idx, &hint) in ants.iter().enumerate() {
        if hint <= 0 { return Err(GuildError::V4LratInvalidAntecedent); }
        let aid = hint as usize;
        let ant_lits = (aid > 0 && aid < slots.len()).then(|| slots[aid].clause).flatten().ok_or(GuildError::V4LratInvalidAntecedent)?;
        let (mut unassigned, mut last_lit, mut satisfied) = (0u8, 0i32, false);
        for &lit in ant_lits {
            match lit_val(assign, lit) {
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
        if satisfied || unassigned > 1 { return Err(GuildError::V4LratUnsoundStep); }
        if unassigned == 0 {
            if idx + 1 != ants.len() { return Err(GuildError::V4LratUnsoundStep); }
            return Ok(());
        }
        let var = last_lit.unsigned_abs() as usize;
        assign[var] = if last_lit > 0 { 1 } else { -1 };
        trail[*trail_len] = var as u32;
        *trail_len += 1;
    }
    Err(GuildError::V4LratUnsoundStep)
}

/// `V4`: Caller-storage zero-heap `LRAT` (RUP + **RAT**) proof checker bound to `(epoch, job_id)`.
#[allow(clippy::too_many_arguments)]
pub fn verify_v4_lrat_proof_check<'a>(
    epoch: u64,
    job_id: &[u8; 32],
    expected_commitment: &[u8; 32],
    formula: &[&'a [i32]],
    steps: &[LratProofStep<'a>],
    clause_slots: &mut [LratClauseSlot<'a>],
    assign: &mut [i8],
    trail: &mut [u32],
) -> Result<(), GuildError> {
    if formula.is_empty() { return Err(GuildError::V4LratInvalidFormula); }
    if steps.is_empty() { return Err(GuildError::V4LratMissingEmptyClause); }
    if clause_slots.len() <= formula.len() || assign.len() < 2 || trail.len() + 1 < assign.len() {
        return Err(GuildError::V4LratCapacityExceeded);
    }
    if !ct_eq_32(&compute_lrat_proof_commitment(epoch, job_id, formula, steps), expected_commitment) {
        return Err(GuildError::V4LratCommitmentMismatch);
    }
    let max_var = assign.len() - 1;
    clause_slots.fill(LratClauseSlot { clause: None, used: false });
    assign.fill(0);
    for (idx, &lits) in formula.iter().enumerate() {
        for &lit in lits { validate_lrat_lit(lit, max_var)?; }
        clause_slots[idx + 1] = LratClauseSlot { clause: Some(lits), used: true };
    }
    let mut trail_len = 0usize;
    for step in steps {
        let cid = step.clause.id as usize;
        if cid == 0 || cid >= clause_slots.len() { return Err(GuildError::V4LratCapacityExceeded); }
        if clause_slots[cid].used { return Err(GuildError::V4LratInvalidClause); }
        let mut tautology = false;
        for &lit in step.clause.literals {
            let var = validate_lrat_lit(lit, max_var).inspect_err(|_| undo_trail_to(assign, trail, &mut trail_len, 0))?;
            match lit_val(assign, lit) {
                1 => { tautology = true; break; }
                0 => { assign[var] = if lit > 0 { -1 } else { 1 }; trail[trail_len] = var as u32; trail_len += 1; }
                _ => {}
            }
        }
        if tautology { undo_trail_to(assign, trail, &mut trail_len, 0); return Err(GuildError::V4LratUnsoundStep); }

        let first_neg = step.antecedents.iter().position(|&a| a < 0);
        let ok = match first_neg {
            None => check_rup_hints(step.antecedents, clause_slots, assign, trail, &mut trail_len),
            Some(neg_pos) => (|| -> Result<(), GuildError> {
                let pivot = *step.clause.literals.first().ok_or(GuildError::V4LratUnsoundStep)?;
                let neg_pivot = -pivot;
                if neg_pos > 0 {
                    for &hint in &step.antecedents[..neg_pos] {
                        if hint <= 0 { return Err(GuildError::V4LratInvalidAntecedent); }
                        let ant_lits = clause_slots.get(hint as usize).and_then(|s| s.clause).ok_or(GuildError::V4LratInvalidAntecedent)?;
                        let (mut un, mut last, mut sat) = (0u8, 0i32, false);
                        for &l in ant_lits {
                            match lit_val(assign, l) {
                                1 => { sat = true; break; }
                                0 if l != last => { if l == -last { sat = true; break; } un = un.saturating_add(1); last = l; if un > 1 { break; } }
                                _ => {}
                            }
                        }
                        if sat || un > 1 { return Err(GuildError::V4LratUnsoundStep); }
                        if un == 0 { return Ok(()); }
                        let v = last.unsigned_abs() as usize;
                        assign[v] = if last > 0 { 1 } else { -1 };
                        trail[trail_len] = v as u32; trail_len += 1;
                    }
                }
                let mut pos = neg_pos;
                while pos < step.antecedents.len() {
                    let raw = step.antecedents[pos];
                    if raw >= 0 || raw == i32::MIN { return Err(GuildError::V4LratInvalidAntecedent); }
                    let rat_id = raw.unsigned_abs() as usize;
                    let rat_lits = clause_slots.get(rat_id).and_then(|s| s.clause).ok_or(GuildError::V4LratInvalidAntecedent)?;
                    if !rat_lits.contains(&neg_pivot) { return Err(GuildError::V4LratUnsoundStep); }
                    pos += 1;
                    let grp_start = pos;
                    while pos < step.antecedents.len() && step.antecedents[pos] > 0 { pos += 1; }
                    let snap = trail_len;
                    let mut grp_taut = false;
                    for &l in rat_lits {
                        if l == neg_pivot { continue; }
                        match lit_val(assign, l) {
                            1 => { grp_taut = true; break; }
                            0 => { let v = l.unsigned_abs() as usize; assign[v] = if l > 0 { -1 } else { 1 }; trail[trail_len] = v as u32; trail_len += 1; }
                            _ => {}
                        }
                    }
                    if !grp_taut {
                        check_rup_hints(&step.antecedents[grp_start..pos], clause_slots, assign, trail, &mut trail_len)?;
                    } else if grp_start != pos {
                        undo_trail_to(assign, trail, &mut trail_len, snap);
                        return Err(GuildError::V4LratUnsoundStep);
                    }
                    undo_trail_to(assign, trail, &mut trail_len, snap);
                }
                for (db_id, slot) in clause_slots.iter().enumerate().skip(1) {
                    if let Some(lits) = slot.clause {
                        if lits.contains(&neg_pivot) {
                            let marker = -(db_id as i32);
                            if !step.antecedents[neg_pos..].contains(&marker) {
                                return Err(GuildError::V4LratUnsoundStep);
                            }
                        }
                    }
                }
                Ok(())
            })(),
        };
        undo_trail_to(assign, trail, &mut trail_len, 0);
        ok?;
        clause_slots[cid] = LratClauseSlot { clause: Some(step.clause.literals), used: true };
        for &del_id in step.delete_ids {
            let did = del_id as usize;
            if did == 0 || did >= clause_slots.len() || clause_slots[did].clause.is_none() {
                return Err(GuildError::V4LratInvalidAntecedent);
            }
            clause_slots[did].clause = None;
        }
    }
    if !steps[steps.len() - 1].clause.literals.is_empty() { return Err(GuildError::V4LratMissingEmptyClause); }
    Ok(())
}
