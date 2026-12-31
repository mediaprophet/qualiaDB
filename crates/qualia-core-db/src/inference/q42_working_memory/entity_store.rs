// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Preserves moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c)).
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Persistent deterministic `BTreeMap`-backed spatial entity working-memory store (`NS-WP4`, §4.5).
//!
//! Stores per-entity coordinate frame, SI dimensional invariant, axis-aligned bounds, material tag,
//! energy conservation ratio, temperature, and monotonic turn revision. Serializes losslessly to
//! verified 48-byte `NQuin` records (12 records per entity, capped strictly within the 42 MiB
//! Prolog Sentinel budget) and fails closed on corrupted 5-field XOR parity or invariant drift.

use std::collections::BTreeMap;

use crate::foundation::frame_layout::{
    pack_float_object, unpack_float_object, INLINE_TAG_FLOAT, INLINE_TAG_INTEGER, INLINE_TAG_MASK,
    INLINE_VALUE_MASK, MSB_FLAG,
};
use crate::inference::cascaded_q42_decode::{seal_nquin, RefFrame, SiUnits9};
use crate::{q_hash, NQuin};

/// Authoritative 42 MiB Prolog Sentinel ceiling (bytes).
pub const SENTINEL_MAX_BYTES: usize = 42 * 1024 * 1024;
/// Exact number of 48-byte `NQuin` records emitted per serialized spatial entity.
pub const QUINS_PER_ENTITY: usize = 12;
/// Maximum entity count fitting strictly inside the 42 MiB Prolog Sentinel (`65_536 * 12 * 48 = 36.0 MiB` / `37.75 MB`).
pub const MAX_WORKING_MEMORY_ENTITIES: usize = 65_536;

pub const P_WM_FRAME: u64 = q_hash("urn:qualia:wm:frame");
pub const P_WM_SI_UNIT: u64 = q_hash("urn:qualia:wm:siUnit");
pub const P_WM_BMIN_X: u64 = q_hash("urn:qualia:wm:boundsMinX");
pub const P_WM_BMIN_Y: u64 = q_hash("urn:qualia:wm:boundsMinY");
pub const P_WM_BMIN_Z: u64 = q_hash("urn:qualia:wm:boundsMinZ");
pub const P_WM_BMAX_X: u64 = q_hash("urn:qualia:wm:boundsMaxX");
pub const P_WM_BMAX_Y: u64 = q_hash("urn:qualia:wm:boundsMaxY");
pub const P_WM_BMAX_Z: u64 = q_hash("urn:qualia:wm:boundsMaxZ");
pub const P_WM_MATERIAL_TAG: u64 = q_hash("urn:qualia:wm:materialTag");
pub const P_WM_ENERGY_RATIO: u64 = q_hash("urn:qualia:wm:energyBudgetRatio");
pub const P_WM_TEMPERATURE_K: u64 = q_hash("urn:qualia:wm:temperatureK");
pub const P_WM_TURN_REV: u64 = q_hash("urn:qualia:wm:turnRevision");
pub const C_WM_PLANE: u64 = q_hash("urn:qualia:wm:plane:workingMemory");

/// Persistent physical/spatial state for one entity tracked across multi-turn synthesis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialEntityState {
    pub subject_hash: u64,
    pub frame: RefFrame,
    pub si_unit: SiUnits9,
    pub bounds_min_m: [f32; 3],
    pub bounds_max_m: [f32; 3],
    pub material_tag: u64,
    pub energy_budget_ratio: f32,
    pub temperature_k: f32,
    pub turn_revision: u64,
}

impl SpatialEntityState {
    /// Validate physical invariants fail-closed.
    pub fn validate(&self) -> Result<(), WorkingMemoryError> {
        if self.subject_hash == 0 {
            return Err(WorkingMemoryError::InvalidEntity {
                subject: self.subject_hash,
                detail: "subject_hash must be non-zero",
            });
        }
        if self.si_unit.pack_u64().is_none() {
            return Err(WorkingMemoryError::InvalidEntity {
                subject: self.subject_hash,
                detail: "SI unit exponent outside packable [-32, 31] range",
            });
        }
        for axis in 0..3 {
            let lo = self.bounds_min_m[axis];
            let hi = self.bounds_max_m[axis];
            if !lo.is_finite() || !hi.is_finite() || lo > hi {
                return Err(WorkingMemoryError::InvalidBounds {
                    subject: self.subject_hash,
                    axis: axis as u8,
                });
            }
        }
        if !self.energy_budget_ratio.is_finite() || !(0.0..=1.0).contains(&self.energy_budget_ratio) {
            return Err(WorkingMemoryError::InvalidInvariant {
                subject: self.subject_hash,
                detail: "energy_budget_ratio must be finite and within [0.0, 1.0]",
            });
        }
        if !self.temperature_k.is_finite() || self.temperature_k < 0.0 {
            return Err(WorkingMemoryError::InvalidInvariant {
                subject: self.subject_hash,
                detail: "temperature_k must be finite and >= 0.0",
            });
        }
        if self.turn_revision > INLINE_VALUE_MASK {
            return Err(WorkingMemoryError::InvalidInvariant {
                subject: self.subject_hash,
                detail: "turn_revision exceeds 60-bit inline integer lane",
            });
        }
        Ok(())
    }

    /// Encode this entity into exactly [`QUINS_PER_ENTITY`] parity-verified 48-byte `NQuin`s.
    pub fn encode_nquins(&self) -> Result<[NQuin; QUINS_PER_ENTITY], WorkingMemoryError> {
        self.validate()?;
        let s = self.subject_hash;
        let meta = self.turn_revision & 0xFFFF_FFFF;
        let unit_packed = self.si_unit.pack_u64().ok_or(WorkingMemoryError::InvalidEntity {
            subject: s,
            detail: "SI unit packing failed",
        })?;
        Ok([
            seal_nquin(s, P_WM_FRAME, self.frame.encode_object(), C_WM_PLANE, meta),
            seal_nquin(s, P_WM_SI_UNIT, unit_packed, C_WM_PLANE, meta),
            seal_nquin(s, P_WM_BMIN_X, pack_float_object(self.bounds_min_m[0]), C_WM_PLANE, meta),
            seal_nquin(s, P_WM_BMIN_Y, pack_float_object(self.bounds_min_m[1]), C_WM_PLANE, meta),
            seal_nquin(s, P_WM_BMIN_Z, pack_float_object(self.bounds_min_m[2]), C_WM_PLANE, meta),
            seal_nquin(s, P_WM_BMAX_X, pack_float_object(self.bounds_max_m[0]), C_WM_PLANE, meta),
            seal_nquin(s, P_WM_BMAX_Y, pack_float_object(self.bounds_max_m[1]), C_WM_PLANE, meta),
            seal_nquin(s, P_WM_BMAX_Z, pack_float_object(self.bounds_max_m[2]), C_WM_PLANE, meta),
            seal_nquin(s, P_WM_MATERIAL_TAG, self.material_tag, C_WM_PLANE, meta),
            seal_nquin(s, P_WM_ENERGY_RATIO, pack_float_object(self.energy_budget_ratio), C_WM_PLANE, meta),
            seal_nquin(s, P_WM_TEMPERATURE_K, pack_float_object(self.temperature_k), C_WM_PLANE, meta),
            seal_nquin(s, P_WM_TURN_REV, INLINE_TAG_INTEGER | self.turn_revision, C_WM_PLANE, meta),
        ])
    }
}

/// Fail-closed error surface for working-memory persistence, frame guards, and parity checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkingMemoryError {
    ParityMismatch { index: usize, subject: u64 },
    FrameMismatch { subject: u64, existing: RefFrame, requested: RefFrame },
    UnitMismatch { subject: u64, existing: SiUnits9, requested: SiUnits9 },
    StaleTurnRevision { subject: u64, current: u64, attempted: u64 },
    EntityNotFound { subject: u64 },
    IncompleteRecord { subject: u64, missing_field: &'static str },
    ConflictingField { subject: u64, predicate: u64 },
    InvalidEncoding { subject: u64, predicate: u64 },
    InvalidBounds { subject: u64, axis: u8 },
    InvalidInvariant { subject: u64, detail: &'static str },
    InvalidEntity { subject: u64, detail: &'static str },
    SentinelBudgetExceeded { entities: usize, max_entities: usize },
}

impl core::fmt::Display for WorkingMemoryError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for WorkingMemoryError {}

/// Deterministic `BTreeMap`-backed spatial entity store keyed by `NQuin` subject hash.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpatialEntityStore {
    entities: BTreeMap<u64, SpatialEntityState>,
    current_turn: u64,
}

impl SpatialEntityStore {
    pub fn new() -> Self {
        Self::default()
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    #[inline]
    pub fn current_turn(&self) -> u64 {
        self.current_turn
    }

    #[inline]
    pub fn set_current_turn(&mut self, turn: u64) {
        if turn > self.current_turn {
            self.current_turn = turn;
        }
    }

    #[inline]
    pub fn get(&self, subject_hash: u64) -> Option<&SpatialEntityState> {
        self.entities.get(&subject_hash)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&u64, &SpatialEntityState)> {
        self.entities.iter()
    }

    /// Insert or update an entity while enforcing frame consistency, SI-unit consistency,
    /// monotonic turn revision, physical invariants, and the 42 MiB Sentinel entity cap.
    pub fn upsert(
        &mut self,
        state: SpatialEntityState,
        allow_frame_transform: bool,
    ) -> Result<(), WorkingMemoryError> {
        state.validate()?;
        if let Some(existing) = self.entities.get(&state.subject_hash) {
            if state.turn_revision < existing.turn_revision {
                return Err(WorkingMemoryError::StaleTurnRevision {
                    subject: state.subject_hash,
                    current: existing.turn_revision,
                    attempted: state.turn_revision,
                });
            }
            if existing.frame != state.frame && !allow_frame_transform {
                return Err(WorkingMemoryError::FrameMismatch {
                    subject: state.subject_hash,
                    existing: existing.frame,
                    requested: state.frame,
                });
            }
            if existing.si_unit != state.si_unit {
                return Err(WorkingMemoryError::UnitMismatch {
                    subject: state.subject_hash,
                    existing: existing.si_unit,
                    requested: state.si_unit,
                });
            }
        } else if self.entities.len() >= MAX_WORKING_MEMORY_ENTITIES {
            return Err(WorkingMemoryError::SentinelBudgetExceeded {
                entities: self.entities.len() + 1,
                max_entities: MAX_WORKING_MEMORY_ENTITIES,
            });
        }
        self.current_turn = self.current_turn.max(state.turn_revision);
        self.entities.insert(state.subject_hash, state);
        Ok(())
    }

    pub fn remove(&mut self, subject_hash: u64) -> Option<SpatialEntityState> {
        self.entities.remove(&subject_hash)
    }

    /// Serialize the full store in deterministic `BTreeMap` key order as 48-byte `NQuin` records.
    pub fn to_nquins(&self) -> Result<Vec<NQuin>, WorkingMemoryError> {
        let total_bytes = self
            .entities
            .len()
            .saturating_mul(QUINS_PER_ENTITY)
            .saturating_mul(core::mem::size_of::<NQuin>());
        if total_bytes > SENTINEL_MAX_BYTES {
            return Err(WorkingMemoryError::SentinelBudgetExceeded {
                entities: self.entities.len(),
                max_entities: MAX_WORKING_MEMORY_ENTITIES,
            });
        }
        let mut out = Vec::with_capacity(self.entities.len() * QUINS_PER_ENTITY);
        for state in self.entities.values() {
            out.extend_from_slice(&state.encode_nquins()?);
        }
        Ok(out)
    }

    /// Reconstruct a store from 48-byte `NQuin` records, verifying 5-field XOR parity on EVERY
    /// record first and rejecting incomplete, conflicting, or physically invalid entities.
    pub fn from_nquins(quins: &[NQuin]) -> Result<Self, WorkingMemoryError> {
        if quins.len().saturating_mul(core::mem::size_of::<NQuin>()) > SENTINEL_MAX_BYTES {
            return Err(WorkingMemoryError::SentinelBudgetExceeded {
                entities: quins.len() / QUINS_PER_ENTITY,
                max_entities: MAX_WORKING_MEMORY_ENTITIES,
            });
        }
        let mut builders: BTreeMap<u64, EntityBuilder> = BTreeMap::new();
        for (index, q) in quins.iter().enumerate() {
            if !q.verify_ecc_parity() {
                return Err(WorkingMemoryError::ParityMismatch {
                    index,
                    subject: q.subject,
                });
            }
            if q.context != C_WM_PLANE {
                continue;
            }
            let entry = builders.entry(q.subject).or_default();
            entry.apply(q)?;
        }
        let mut store = Self::new();
        for (subject, builder) in builders {
            let state = builder.finish(subject)?;
            store.upsert(state, false)?;
        }
        Ok(store)
    }
}

#[derive(Default)]
struct EntityBuilder {
    frame: Option<RefFrame>,
    si_unit: Option<SiUnits9>,
    bmin: [Option<f32>; 3],
    bmax: [Option<f32>; 3],
    material_tag: Option<u64>,
    energy_ratio: Option<f32>,
    temperature_k: Option<f32>,
    turn_revision: Option<u64>,
}

fn set_unique<T: Copy + PartialEq>(
    slot: &mut Option<T>,
    val: T,
    subject: u64,
    predicate: u64,
) -> Result<(), WorkingMemoryError> {
    match *slot {
        Some(prev) if prev != val => Err(WorkingMemoryError::ConflictingField { subject, predicate }),
        _ => {
            *slot = Some(val);
            Ok(())
        }
    }
}

fn set_unique_f32(
    slot: &mut Option<f32>,
    val: f32,
    subject: u64,
    predicate: u64,
) -> Result<(), WorkingMemoryError> {
    match *slot {
        Some(prev) if prev.to_bits() != val.to_bits() => {
            Err(WorkingMemoryError::ConflictingField { subject, predicate })
        }
        _ => {
            *slot = Some(val);
            Ok(())
        }
    }
}

fn decode_float_strict(raw: u64, subject: u64, predicate: u64) -> Result<f32, WorkingMemoryError> {
    if (raw & MSB_FLAG) != 0
        || (raw & INLINE_TAG_MASK) != INLINE_TAG_FLOAT
        || (raw & INLINE_VALUE_MASK) > u32::MAX as u64
    {
        return Err(WorkingMemoryError::InvalidEncoding { subject, predicate });
    }
    Ok(unpack_float_object(raw))
}

impl EntityBuilder {
    fn apply(&mut self, q: &NQuin) -> Result<(), WorkingMemoryError> {
        let s = q.subject;
        let p = q.predicate;
        match p {
            P_WM_FRAME => {
                let f = RefFrame::decode_object(q.object)
                    .ok_or(WorkingMemoryError::InvalidEncoding { subject: s, predicate: p })?;
                set_unique(&mut self.frame, f, s, p)
            }
            P_WM_SI_UNIT => {
                let u = SiUnits9::unpack_u64(q.object)
                    .ok_or(WorkingMemoryError::InvalidEncoding { subject: s, predicate: p })?;
                set_unique(&mut self.si_unit, u, s, p)
            }
            P_WM_BMIN_X => set_unique_f32(&mut self.bmin[0], decode_float_strict(q.object, s, p)?, s, p),
            P_WM_BMIN_Y => set_unique_f32(&mut self.bmin[1], decode_float_strict(q.object, s, p)?, s, p),
            P_WM_BMIN_Z => set_unique_f32(&mut self.bmin[2], decode_float_strict(q.object, s, p)?, s, p),
            P_WM_BMAX_X => set_unique_f32(&mut self.bmax[0], decode_float_strict(q.object, s, p)?, s, p),
            P_WM_BMAX_Y => set_unique_f32(&mut self.bmax[1], decode_float_strict(q.object, s, p)?, s, p),
            P_WM_BMAX_Z => set_unique_f32(&mut self.bmax[2], decode_float_strict(q.object, s, p)?, s, p),
            P_WM_MATERIAL_TAG => set_unique(&mut self.material_tag, q.object, s, p),
            P_WM_ENERGY_RATIO => set_unique_f32(&mut self.energy_ratio, decode_float_strict(q.object, s, p)?, s, p),
            P_WM_TEMPERATURE_K => set_unique_f32(&mut self.temperature_k, decode_float_strict(q.object, s, p)?, s, p),
            P_WM_TURN_REV => {
                if (q.object & MSB_FLAG) != 0 || (q.object & INLINE_TAG_MASK) != INLINE_TAG_INTEGER {
                    return Err(WorkingMemoryError::InvalidEncoding { subject: s, predicate: p });
                }
                set_unique(&mut self.turn_revision, q.object & INLINE_VALUE_MASK, s, p)
            }
            _ => Ok(()),
        }
    }

    fn finish(self, subject: u64) -> Result<SpatialEntityState, WorkingMemoryError> {
        Ok(SpatialEntityState {
            subject_hash: subject,
            frame: self.frame.ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "frame" })?,
            si_unit: self.si_unit.ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "si_unit" })?,
            bounds_min_m: [
                self.bmin[0].ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "bounds_min_x" })?,
                self.bmin[1].ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "bounds_min_y" })?,
                self.bmin[2].ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "bounds_min_z" })?,
            ],
            bounds_max_m: [
                self.bmax[0].ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "bounds_max_x" })?,
                self.bmax[1].ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "bounds_max_y" })?,
                self.bmax[2].ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "bounds_max_z" })?,
            ],
            material_tag: self.material_tag.ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "material_tag" })?,
            energy_budget_ratio: self.energy_ratio.ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "energy_budget_ratio" })?,
            temperature_k: self.temperature_k.ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "temperature_k" })?,
            turn_revision: self.turn_revision.ok_or(WorkingMemoryError::IncompleteRecord { subject, missing_field: "turn_revision" })?,
        })
    }
}
