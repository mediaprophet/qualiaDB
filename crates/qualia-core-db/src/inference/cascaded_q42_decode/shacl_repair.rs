// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Preserves moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c)).
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Phase 2 localized sub-graph SHACL / grammar repair for cascaded `.q42` decoding.
//!
//! Invoked **strictly** on sub-graphs flagged by [`inspect_subgraph`]; valid sibling sub-graphs
//! pass straight to canonical 48-byte `NQuin` emission without entering repair or re-decode.
//! Unrecoverable violations (SI-unit mismatch, untransformed frame mismatch, energy/conservation
//! breach, `.hmc` membrane escape, or corrupted 5-field XOR parity) fail closed.

use super::draft_parse::{
    seal_nquin, BindOp, DraftSubGraph, MutationStmt, RefFrame, SiUnits9, C_Q42_MUTATION_PLANE,
    DEFAULT_LOOP_BOUND, HARD_MAX_LOOP_BOUND, HARD_MAX_RAYMARCH_STEPS, P_Q42_CONSERVE,
    P_Q42_DEPTH_READ, P_Q42_ENERGY_RATIO, P_Q42_FRAME, P_Q42_LOOP_MAX, P_Q42_PARAM_PREFIX,
    P_Q42_STEPS, P_Q42_UNIT,
};
use crate::foundation::frame_layout::{pack_float_object, INLINE_TAG_BOOLEAN, INLINE_TAG_INTEGER};
use crate::{q_hash, NQuin};

/// Unrecoverable physical, isolation, or cryptographic violations that fail closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViolationKind {
    SiUnitMismatch { lhs: SiUnits9, rhs: SiUnits9 },
    FrameMismatch { src: RefFrame, dst: RefFrame },
    ConservationViolation { detail: String },
    ParityMismatch { expected: u64, declared: u64 },
    MembraneEscape { detail: String },
    UnknownFrame { raw: String },
    UnknownUnit { raw: String },
    UnparseableSubGraph { detail: String },
}

/// Deterministic repair action applied strictly to one invalid-but-recoverable sub-graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepairAction {
    NormalizedFrameAlias { from: String, to: RefFrame },
    NormalizedUnitAlias { from: String, to: SiUnits9 },
    ClampedRaymarchSteps { from: u32, to: u32 },
    ClampedLoopBound { from: u32, to: u32 },
    FilledDefaultLoopBound { to: u32 },
    FilledDefaultConservation { to: bool },
    FilledDefaultDepthRead { to: bool },
}

/// Rejection record for a sub-graph that failed closed in Phase 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubGraphRejection {
    pub subgraph_id: String,
    pub violations: Vec<ViolationKind>,
}

/// Diagnostic record for a sub-graph repaired locally without touching valid siblings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairedSubGraph {
    pub subgraph_id: String,
    pub actions: Vec<RepairAction>,
}

/// Outcome of validating/repairing a single sub-graph.
pub(crate) enum SubGraphOutcome {
    ValidUntouched { nquins: Vec<NQuin> },
    Repaired { actions: Vec<RepairAction>, nquins: Vec<NQuin> },
    Rejected(SubGraphRejection),
}

/// Fast Phase 1 validity predicate: returns `true` iff every statement in `sg` is already
/// canonical and satisfies grammar + SHACL invariants without any repair pass.
pub fn inspect_subgraph(sg: &DraftSubGraph) -> bool {
    if !sg.raw_syntax_errors.is_empty() || sg.stmts.is_empty() {
        return false;
    }
    for stmt in &sg.stmts {
        match stmt {
            MutationStmt::Node {
                frame, frame_raw, frame_aliased, unit, unit_raw, unit_aliased,
                steps, loop_max, depth_read, conserve, energy_ratio, params, ..
            } => {
                if frame_raw.is_some() && (frame.is_none() || *frame_aliased) { return false; }
                if unit_raw.is_some() && (unit.is_none() || *unit_aliased) { return false; }
                if let Some(s) = *steps {
                    if s > HARD_MAX_RAYMARCH_STEPS { return false; }
                }
                match *loop_max {
                    Some(l) if l <= HARD_MAX_LOOP_BOUND => {}
                    _ => return false,
                }
                if *depth_read != Some(false) { return false; }
                if *conserve != Some(true) { return false; }
                if let Some(er) = *energy_ratio {
                    if !er.is_finite() || !(0.0..=1.0).contains(&er) { return false; }
                }
                if params.iter().any(|(k, v)| !param_is_valid(k, *v)) { return false; }
            }
            MutationStmt::Bind {
                op, src_frame, src_frame_aliased, dst_frame, dst_frame_aliased,
                transform, src_unit, src_unit_aliased, dst_unit, dst_unit_aliased, ..
            } => {
                if *src_frame_aliased || *dst_frame_aliased || *src_unit_aliased || *dst_unit_aliased {
                    return false;
                }
                if let (Some(sf), Some(df)) = (*src_frame, *dst_frame) {
                    if sf != df && transform.as_deref().map_or(true, |t| t.trim().is_empty()) { return false; }
                }
                if let (Some(su), Some(du)) = (*src_unit, *dst_unit) {
                    if matches!(op, BindOp::Add | BindOp::Sub | BindOp::Pass) && su != du {
                        return false;
                    }
                }
            }
            MutationStmt::SetParam { params, .. } => {
                if params.is_empty() || params.iter().any(|(k, v)| !param_is_valid(k, *v)) {
                    return false;
                }
            }
            MutationStmt::RawNQuin { subject, predicate, object, context, metadata, declared_parity, .. } => {
                if let Some(dp) = *declared_parity {
                    if dp != NQuin::calculate_parity(*subject, *predicate, *object, *context, *metadata) {
                        return false;
                    }
                }
            }
        }
    }
    true
}

fn param_is_valid(key: &str, val: f32) -> bool {
    if !val.is_finite() {
        return false;
    }
    let k = key.to_ascii_lowercase();
    if k == "ior" || k.ends_with(".ior") || k.ends_with("_ior") {
        (1.0..=5.0).contains(&val)
    } else if k.contains("rough") || k.contains("metal") || k.contains("moisture") || k.contains("albedo") || k.contains("coat") {
        (0.0..=1.0).contains(&val)
    } else if k == "temp" || k.contains("temperature") || k.ends_with("_k") {
        val >= 0.0
    } else if k == "dt" || k.contains("visc") || k.contains("density") {
        val > 0.0
    } else {
        true
    }
}

/// Process a single sub-graph: fast-path emit when valid, otherwise run localized Phase 2 repair.
pub(crate) fn process_subgraph(sg: &DraftSubGraph) -> SubGraphOutcome {
    if inspect_subgraph(sg) {
        let nquins = emit_subgraph_nquins(&sg.stmts);
        return SubGraphOutcome::ValidUntouched { nquins };
    }
    repair_subgraph_local(sg)
}

/// Localized repair invoked ONLY on invalid sub-graphs. Never mutates or re-decodes siblings.
fn repair_subgraph_local(sg: &DraftSubGraph) -> SubGraphOutcome {
    let mut violations = Vec::new();
    let mut actions = Vec::new();
    let mut repaired_stmts = Vec::with_capacity(sg.stmts.len());

    if !sg.raw_syntax_errors.is_empty() {
        for err in &sg.raw_syntax_errors {
            violations.push(ViolationKind::UnparseableSubGraph { detail: err.clone() });
        }
    }
    if sg.stmts.is_empty() && violations.is_empty() {
        violations.push(ViolationKind::UnparseableSubGraph {
            detail: "empty sub-graph".to_string(),
        });
    }

    for stmt in &sg.stmts {
        match stmt {
            MutationStmt::Node {
                id, target, frame, frame_raw, frame_aliased, unit, unit_raw, unit_aliased,
                steps, loop_max, depth_read, conserve, energy_ratio, params,
            } => {
                let mut fixed_frame = *frame;
                if let Some(raw) = frame_raw {
                    match frame {
                        Some(f) if *frame_aliased => {
                            actions.push(RepairAction::NormalizedFrameAlias {
                                from: raw.clone(),
                                to: *f,
                            });
                            fixed_frame = Some(*f);
                        }
                        None => violations.push(ViolationKind::UnknownFrame { raw: raw.clone() }),
                        _ => {}
                    }
                }
                let mut fixed_unit = *unit;
                if let Some(raw) = unit_raw {
                    match unit {
                        Some(u) if *unit_aliased => {
                            actions.push(RepairAction::NormalizedUnitAlias {
                                from: raw.clone(),
                                to: *u,
                            });
                            fixed_unit = Some(*u);
                        }
                        None => violations.push(ViolationKind::UnknownUnit { raw: raw.clone() }),
                        _ => {}
                    }
                }
                let fixed_steps = steps.map(|s| {
                    if s > HARD_MAX_RAYMARCH_STEPS {
                        actions.push(RepairAction::ClampedRaymarchSteps {
                            from: s,
                            to: HARD_MAX_RAYMARCH_STEPS,
                        });
                        HARD_MAX_RAYMARCH_STEPS
                    } else {
                        s
                    }
                });
                let fixed_loop = match *loop_max {
                    Some(l) if l == 0 => {
                        violations.push(ViolationKind::MembraneEscape {
                            detail: "loop_max=0 denotes unbounded or disabled loop".to_string(),
                        });
                        Some(0)
                    }
                    Some(l) if l > HARD_MAX_LOOP_BOUND => {
                        actions.push(RepairAction::ClampedLoopBound {
                            from: l,
                            to: HARD_MAX_LOOP_BOUND,
                        });
                        Some(HARD_MAX_LOOP_BOUND)
                    }
                    Some(l) => Some(l),
                    None => {
                        actions.push(RepairAction::FilledDefaultLoopBound { to: DEFAULT_LOOP_BOUND });
                        Some(DEFAULT_LOOP_BOUND)
                    }
                };
                let fixed_depth = match *depth_read {
                    Some(true) => {
                        violations.push(ViolationKind::MembraneEscape {
                            detail: "untrusted .hmc mutation requested forbidden scene depth read".to_string(),
                        });
                        Some(true)
                    }
                    Some(false) => Some(false),
                    None => {
                        actions.push(RepairAction::FilledDefaultDepthRead { to: false });
                        Some(false)
                    }
                };
                let fixed_conserve = match *conserve {
                    Some(false) => {
                        violations.push(ViolationKind::ConservationViolation {
                            detail: format!("sub-graph '{id}' explicitly disabled conservation"),
                        });
                        Some(false)
                    }
                    Some(true) => Some(true),
                    None => {
                        actions.push(RepairAction::FilledDefaultConservation { to: true });
                        Some(true)
                    }
                };
                if let Some(er) = *energy_ratio {
                    if !er.is_finite() || !(0.0..=1.0).contains(&er) {
                        violations.push(ViolationKind::ConservationViolation {
                            detail: format!("energy_ratio={er} violates [0.0, 1.0] ceiling"),
                        });
                    }
                }
                for (k, v) in params {
                    if !param_is_valid(k, *v) {
                        violations.push(ViolationKind::ConservationViolation {
                            detail: format!("parameter '{k}={v}' violates physical bounds"),
                        });
                    }
                }
                repaired_stmts.push(MutationStmt::Node {
                    id: id.clone(),
                    target: target.clone(),
                    frame: fixed_frame,
                    frame_raw: fixed_frame.map(|f| f.canonical_name().to_string()),
                    frame_aliased: false,
                    unit: fixed_unit,
                    unit_raw: fixed_unit.and_then(|u| u.canonical_symbol().map(str::to_string)),
                    unit_aliased: false,
                    steps: fixed_steps,
                    loop_max: fixed_loop,
                    depth_read: fixed_depth,
                    conserve: fixed_conserve,
                    energy_ratio: *energy_ratio,
                    params: params.clone(),
                });
            }
            MutationStmt::Bind {
                id, src, dst, op,
                src_frame, src_frame_raw, src_frame_aliased,
                dst_frame, dst_frame_raw, dst_frame_aliased,
                transform,
                src_unit, src_unit_raw, src_unit_aliased,
                dst_unit, dst_unit_raw, dst_unit_aliased,
            } => {
                if *src_frame_aliased {
                    if let Some(f) = *src_frame {
                        actions.push(RepairAction::NormalizedFrameAlias {
                            from: src_frame_raw.clone().unwrap_or_else(|| f.canonical_name().to_string()),
                            to: f,
                        });
                    }
                }
                if *dst_frame_aliased {
                    if let Some(f) = *dst_frame {
                        actions.push(RepairAction::NormalizedFrameAlias {
                            from: dst_frame_raw.clone().unwrap_or_else(|| f.canonical_name().to_string()),
                            to: f,
                        });
                    }
                }
                if *src_unit_aliased {
                    if let Some(u) = *src_unit {
                        actions.push(RepairAction::NormalizedUnitAlias {
                            from: src_unit_raw.clone().unwrap_or_default(),
                            to: u,
                        });
                    }
                }
                if *dst_unit_aliased {
                    if let Some(u) = *dst_unit {
                        actions.push(RepairAction::NormalizedUnitAlias {
                            from: dst_unit_raw.clone().unwrap_or_default(),
                            to: u,
                        });
                    }
                }
                if let (Some(sf), Some(df)) = (*src_frame, *dst_frame) {
                    if sf != df && transform.as_deref().map_or(true, |t| t.trim().is_empty()) {
                        violations.push(ViolationKind::FrameMismatch { src: sf, dst: df });
                    }
                }
                if let (Some(su), Some(du)) = (*src_unit, *dst_unit) {
                    if matches!(op, BindOp::Add | BindOp::Sub | BindOp::Pass) && su != du {
                        violations.push(ViolationKind::SiUnitMismatch { lhs: su, rhs: du });
                    }
                }
                repaired_stmts.push(MutationStmt::Bind {
                    id: id.clone(), src: src.clone(), dst: dst.clone(), op: *op,
                    src_frame: *src_frame, src_frame_raw: src_frame.map(|f| f.canonical_name().to_string()), src_frame_aliased: false,
                    dst_frame: *dst_frame, dst_frame_raw: dst_frame.map(|f| f.canonical_name().to_string()), dst_frame_aliased: false,
                    transform: transform.clone(),
                    src_unit: *src_unit, src_unit_raw: src_unit.and_then(|u| u.canonical_symbol().map(str::to_string)), src_unit_aliased: false,
                    dst_unit: *dst_unit, dst_unit_raw: dst_unit.and_then(|u| u.canonical_symbol().map(str::to_string)), dst_unit_aliased: false,
                });
            }
            MutationStmt::SetParam { id, params } => {
                for (k, v) in params {
                    if !param_is_valid(k, *v) {
                        violations.push(ViolationKind::ConservationViolation {
                            detail: format!("parameter '{k}={v}' violates physical bounds"),
                        });
                    }
                }
                repaired_stmts.push(MutationStmt::SetParam { id: id.clone(), params: params.clone() });
            }
            MutationStmt::RawNQuin { id, subject, predicate, object, context, metadata, declared_parity } => {
                let expected = NQuin::calculate_parity(*subject, *predicate, *object, *context, *metadata);
                if let Some(declared) = *declared_parity {
                    if declared != expected {
                        violations.push(ViolationKind::ParityMismatch { expected, declared });
                    }
                }
                repaired_stmts.push(MutationStmt::RawNQuin {
                    id: id.clone(), subject: *subject, predicate: *predicate, object: *object,
                    context: *context, metadata: *metadata, declared_parity: Some(expected),
                });
            }
        }
    }

    if !violations.is_empty() {
        return SubGraphOutcome::Rejected(SubGraphRejection {
            subgraph_id: sg.id.clone(),
            violations,
        });
    }
    let nquins = emit_subgraph_nquins(&repaired_stmts);
    SubGraphOutcome::Repaired { actions, nquins }
}

/// Emit canonical 48-byte `NQuin` records with 5-field XOR parity for validated statements.
pub(crate) fn emit_subgraph_nquins(stmts: &[MutationStmt]) -> Vec<NQuin> {
    let mut out = Vec::new();
    for stmt in stmts {
        match stmt {
            MutationStmt::Node { id, frame, unit, steps, loop_max, depth_read, conserve, energy_ratio, params, .. } => {
                let s = q_hash(id);
                if let Some(f) = frame {
                    out.push(seal_nquin(s, P_Q42_FRAME, f.encode_object(), C_Q42_MUTATION_PLANE, 0));
                }
                if let Some(u) = unit.and_then(|u| u.pack_u64()) {
                    out.push(seal_nquin(s, P_Q42_UNIT, u, C_Q42_MUTATION_PLANE, 0));
                }
                if let Some(st) = steps {
                    out.push(seal_nquin(s, P_Q42_STEPS, INLINE_TAG_INTEGER | (*st as u64), C_Q42_MUTATION_PLANE, 0));
                }
                if let Some(lm) = loop_max {
                    out.push(seal_nquin(s, P_Q42_LOOP_MAX, INLINE_TAG_INTEGER | (*lm as u64), C_Q42_MUTATION_PLANE, 0));
                }
                if let Some(dr) = depth_read {
                    out.push(seal_nquin(s, P_Q42_DEPTH_READ, INLINE_TAG_BOOLEAN | (*dr as u64), C_Q42_MUTATION_PLANE, 0));
                }
                if let Some(cs) = conserve {
                    out.push(seal_nquin(s, P_Q42_CONSERVE, INLINE_TAG_BOOLEAN | (*cs as u64), C_Q42_MUTATION_PLANE, 0));
                }
                if let Some(er) = energy_ratio {
                    out.push(seal_nquin(s, P_Q42_ENERGY_RATIO, pack_float_object(*er), C_Q42_MUTATION_PLANE, 0));
                }
                for (k, v) in params {
                    let pred = q_hash(&format!("{P_Q42_PARAM_PREFIX}{k}"));
                    out.push(seal_nquin(s, pred, pack_float_object(*v), C_Q42_MUTATION_PLANE, 0));
                }
            }
            MutationStmt::Bind { id, src, dst, src_frame, dst_frame, src_unit, .. } => {
                let s = q_hash(id);
                let p = q_hash(&format!("urn:qualia:q42:bind:{src}"));
                let meta = src_frame.map(|f| f as u64).unwrap_or(0)
                    | (dst_frame.map(|f| (f as u64) << 8).unwrap_or(0));
                let obj = q_hash(dst);
                out.push(seal_nquin(s, p, obj, C_Q42_MUTATION_PLANE, meta));
                if let Some(u) = src_unit.and_then(|u| u.pack_u64()) {
                    out.push(seal_nquin(s, P_Q42_UNIT, u, C_Q42_MUTATION_PLANE, meta));
                }
            }
            MutationStmt::SetParam { id, params } => {
                let s = q_hash(id);
                for (k, v) in params {
                    let pred = q_hash(&format!("{P_Q42_PARAM_PREFIX}{k}"));
                    out.push(seal_nquin(s, pred, pack_float_object(*v), C_Q42_MUTATION_PLANE, 0));
                }
            }
            MutationStmt::RawNQuin { subject, predicate, object, context, metadata, .. } => {
                out.push(seal_nquin(*subject, *predicate, *object, *context, *metadata));
            }
        }
    }
    out
}
