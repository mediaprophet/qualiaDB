// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Preserves moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c)).
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Host / MCP query & atomic turn-mutation bridge over [`SpatialEntityStore`].
//!
//! Prevents multi-turn spatial entity drift and frame mismatches by validating every mutation
//! atomically against the stored reference frame, SI unit invariant, and monotonic turn clock
//! before committing and returning a deterministic BLAKE3 snapshot root.

use super::entity_store::{SpatialEntityState, SpatialEntityStore, WorkingMemoryError};
use crate::inference::cascaded_q42_decode::{
    decode_cascaded_strict, CascadedDecodeError, CascadedDecodeResult, RefFrame,
};
use crate::NQuin;

/// Mutation operation issued by a host turn or MCP tool call against working memory.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EntityMutation {
    /// Insert a new entity or update an existing one within the **same** frame and SI unit.
    Upsert(SpatialEntityState),
    /// Explicitly transform an existing entity into a target coordinate frame.
    TransformFrame {
        subject_hash: u64,
        target_frame: RefFrame,
        bounds_min_m: [f32; 3],
        bounds_max_m: [f32; 3],
    },
    /// Remove an entity from active working memory.
    Remove { subject_hash: u64 },
}

/// Deterministic commit receipt returned by [`apply_turn_mutations`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TurnCommitReceipt {
    pub turn: u64,
    pub applied_count: usize,
    pub entity_count: usize,
    pub nquin_count: usize,
    pub merkle_root: [u8; 32],
}

/// Combined error returned when cascaded decoding and working-memory commit are coupled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkingMemoryBridgeError {
    Decode(CascadedDecodeError),
    Memory(WorkingMemoryError),
}

impl core::fmt::Display for WorkingMemoryBridgeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Decode(e) => write!(f, "{e}"),
            Self::Memory(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for WorkingMemoryBridgeError {}

/// Atomically validate and apply a batch of entity mutations for `turn`.
///
/// Stages changes on a validated copy so a failure on mutation #k leaves `store` completely
/// untouched (fail-closed multi-turn consistency).
pub fn apply_turn_mutations(
    store: &mut SpatialEntityStore,
    turn: u64,
    mutations: &[EntityMutation],
) -> Result<TurnCommitReceipt, WorkingMemoryError> {
    let mut staged = store.clone();
    if turn < staged.current_turn() {
        return Err(WorkingMemoryError::StaleTurnRevision {
            subject: 0,
            current: staged.current_turn(),
            attempted: turn,
        });
    }
    let mut applied_count = 0usize;

    for mutation in mutations {
        match *mutation {
            EntityMutation::Upsert(mut state) => {
                if state.turn_revision == 0 {
                    state.turn_revision = turn;
                }
                if state.turn_revision < staged.current_turn() {
                    return Err(WorkingMemoryError::StaleTurnRevision {
                        subject: state.subject_hash,
                        current: staged.current_turn(),
                        attempted: state.turn_revision,
                    });
                }
                staged.upsert(state, false)?;
                applied_count += 1;
            }
            EntityMutation::TransformFrame {
                subject_hash,
                target_frame,
                bounds_min_m,
                bounds_max_m,
            } => {
                let mut current = *staged
                    .get(subject_hash)
                    .ok_or(WorkingMemoryError::EntityNotFound {
                        subject: subject_hash,
                    })?;
                let min_turn = staged.current_turn().max(current.turn_revision);
                if turn < min_turn {
                    return Err(WorkingMemoryError::StaleTurnRevision {
                        subject: subject_hash,
                        current: min_turn,
                        attempted: turn,
                    });
                }
                current.frame = target_frame;
                current.bounds_min_m = bounds_min_m;
                current.bounds_max_m = bounds_max_m;
                current.turn_revision = turn;
                staged.upsert(current, true)?;
                applied_count += 1;
            }
            EntityMutation::Remove { subject_hash } => {
                if turn < staged.current_turn() {
                    return Err(WorkingMemoryError::StaleTurnRevision {
                        subject: subject_hash,
                        current: staged.current_turn(),
                        attempted: turn,
                    });
                }
                staged
                    .remove(subject_hash)
                    .ok_or(WorkingMemoryError::EntityNotFound {
                        subject: subject_hash,
                    })?;
                applied_count += 1;
            }
        }
    }

    staged.set_current_turn(turn);
    let snapshot = staged.to_nquins()?;
    let merkle_root = compute_nquin_merkle_root(&snapshot);
    let entity_count = staged.len();
    let nquin_count = snapshot.len();
    *store = staged;

    Ok(TurnCommitReceipt {
        turn,
        applied_count,
        entity_count,
        nquin_count,
        merkle_root,
    })
}

/// Query one spatial entity by `NQuin` subject hash without mutating state.
#[inline]
pub fn query_entity_state(
    store: &SpatialEntityStore,
    subject_hash: u64,
) -> Option<SpatialEntityState> {
    store.get(subject_hash).copied()
}

/// Query all entities anchored in `frame` in deterministic `BTreeMap` subject-hash order.
pub fn query_entities_in_frame(
    store: &SpatialEntityStore,
    frame: RefFrame,
) -> Vec<SpatialEntityState> {
    store
        .iter()
        .filter_map(|(_, state)| if state.frame == frame { Some(*state) } else { None })
        .collect()
}

/// Export the entire working memory store as verified 48-byte `NQuin` records inside the
/// 42 MiB Prolog Sentinel budget.
pub fn snapshot_nquins(store: &SpatialEntityStore) -> Result<Vec<NQuin>, WorkingMemoryError> {
    store.to_nquins()
}

/// Restore a [`SpatialEntityStore`] from 48-byte `NQuin` records, rejecting any corrupted
/// 5-field XOR parity, missing predicate, conflicting field, or invalid invariant fail-closed.
pub fn restore_nquins(quins: &[NQuin]) -> Result<SpatialEntityStore, WorkingMemoryError> {
    SpatialEntityStore::from_nquins(quins)
}

/// Deterministic BLAKE3 digest over a flat slice of 48-byte `NQuin` records.
#[inline]
pub fn compute_nquin_merkle_root(quins: &[NQuin]) -> [u8; 32] {
    let bytes: &[u8] = bytemuck::cast_slice(quins);
    *blake3::hash(bytes).as_bytes()
}

/// Decode a compact `.q42` draft via Phase 1/2 cascaded decoding and commit any resulting
/// entity-level frame/unit/energy records atomically into `store`.
pub fn decode_and_apply_turn(
    store: &mut SpatialEntityStore,
    turn: u64,
    draft: &str,
    default_bounds_min_m: [f32; 3],
    default_bounds_max_m: [f32; 3],
) -> Result<(CascadedDecodeResult, TurnCommitReceipt), WorkingMemoryBridgeError> {
    use crate::inference::cascaded_q42_decode::{
        P_Q42_ENERGY_RATIO, P_Q42_FRAME, P_Q42_UNIT, SiUnits9,
    };
    use crate::foundation::frame_layout::{
        unpack_float_object, INLINE_TAG_FLOAT, INLINE_TAG_MASK, INLINE_VALUE_MASK, MSB_FLAG,
    };
    use std::collections::BTreeMap;

    let decoded = decode_cascaded_strict(draft).map_err(WorkingMemoryBridgeError::Decode)?;
    let mut touched: BTreeMap<u64, (SpatialEntityState, Option<RefFrame>, Option<SiUnits9>, Option<f32>)> =
        BTreeMap::new();

    for q in &decoded.nquins {
        if !q.verify_ecc_parity() {
            return Err(WorkingMemoryBridgeError::Memory(
                WorkingMemoryError::ParityMismatch {
                    index: 0,
                    subject: q.subject,
                },
            ));
        }
        let (base, seen_frame, seen_unit, seen_energy) = touched.entry(q.subject).or_insert_with(|| {
            let st = store.get(q.subject).copied().unwrap_or(SpatialEntityState {
                subject_hash: q.subject,
                frame: RefFrame::WorldSpace,
                si_unit: SiUnits9::DIMENSIONLESS,
                bounds_min_m: default_bounds_min_m,
                bounds_max_m: default_bounds_max_m,
                material_tag: q.subject,
                energy_budget_ratio: 1.0,
                temperature_k: 293.15,
                turn_revision: turn,
            });
            (st, None, None, None)
        });
        base.turn_revision = turn;
        if q.predicate == P_Q42_FRAME || q.predicate == P_WM_FRAME_FALLBACK {
            let f = RefFrame::decode_object(q.object).ok_or(WorkingMemoryBridgeError::Memory(
                WorkingMemoryError::InvalidEncoding { subject: q.subject, predicate: q.predicate },
            ))?;
            if let Some(prev) = *seen_frame {
                if prev != f {
                    return Err(WorkingMemoryBridgeError::Memory(
                        WorkingMemoryError::ConflictingField { subject: q.subject, predicate: q.predicate },
                    ));
                }
            }
            *seen_frame = Some(f);
            base.frame = f;
        } else if q.predicate == P_Q42_UNIT {
            let u = SiUnits9::unpack_u64(q.object).ok_or(WorkingMemoryBridgeError::Memory(
                WorkingMemoryError::InvalidEncoding { subject: q.subject, predicate: q.predicate },
            ))?;
            if let Some(prev) = *seen_unit {
                if prev != u {
                    return Err(WorkingMemoryBridgeError::Memory(
                        WorkingMemoryError::ConflictingField { subject: q.subject, predicate: q.predicate },
                    ));
                }
            }
            *seen_unit = Some(u);
            base.si_unit = u;
        } else if q.predicate == P_Q42_ENERGY_RATIO {
            if (q.object & MSB_FLAG) != 0
                || (q.object & INLINE_TAG_MASK) != INLINE_TAG_FLOAT
                || (q.object & INLINE_VALUE_MASK) > u32::MAX as u64
            {
                return Err(WorkingMemoryBridgeError::Memory(
                    WorkingMemoryError::InvalidEncoding { subject: q.subject, predicate: q.predicate },
                ));
            }
            let er = unpack_float_object(q.object);
            if let Some(prev) = *seen_energy {
                if prev.to_bits() != er.to_bits() {
                    return Err(WorkingMemoryBridgeError::Memory(
                        WorkingMemoryError::ConflictingField { subject: q.subject, predicate: q.predicate },
                    ));
                }
            }
            *seen_energy = Some(er);
            base.energy_budget_ratio = er;
        }
    }

    let mutations: Vec<EntityMutation> = touched
        .into_values()
        .map(|(st, _, _, _)| EntityMutation::Upsert(st))
        .collect();
    let receipt = apply_turn_mutations(store, turn, &mutations)
        .map_err(WorkingMemoryBridgeError::Memory)?;
    Ok((decoded, receipt))
}

const P_WM_FRAME_FALLBACK: u64 = super::entity_store::P_WM_FRAME;
