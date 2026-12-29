// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Zero-duplication runtime `IOVR` material-variant binding, draw-call state
//! sorting `(Pipeline, MaterialBindGroup, MeshBuffer)`, and bounded uber-shader
//! PSO key registry preventing permutation explosion.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use crate::container_10d::archetype_ref_section::{
    PhysiologicalEmfOverride8, OVERRIDE_FLAG_MATERIAL_VARIANT, OVERRIDE_FLAG_PHYSIOLOGICAL_EMF,
};

pub const MAX_VARIANT_SLOTS: usize = 1024;
pub const MIN_UBER_PSO_KEYS: usize = 32;
pub const MAX_UBER_PSO_KEYS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MaterialVariantKey {
    pub archetype_id: u64,
    pub variant_hash: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialVariantSlot {
    pub archetype_mesh_id: u64,
    pub override_flags: u32,
    pub material_bind_group_slot: u32,
    pub wetness_q8: u8,
    pub char_q8: u8,
    pub season_phase_q8: u8,
    pub stylized_mode: u8,
}

impl MaterialVariantSlot {
    #[inline]
    pub const fn has_material_variant_override(&self) -> bool {
        (self.override_flags & OVERRIDE_FLAG_MATERIAL_VARIANT) != 0
    }
    #[inline]
    pub const fn has_physiological_emf_override(&self) -> bool {
        (self.override_flags & OVERRIDE_FLAG_PHYSIOLOGICAL_EMF) != 0
    }
    #[inline]
    pub fn wetness_f32(&self) -> f32 { f32::from(self.wetness_q8) / 255.0 }
    #[inline]
    pub fn char_f32(&self) -> f32 { f32::from(self.char_q8) / 255.0 }
    #[inline]
    pub fn season_phase_f32(&self) -> f32 { f32::from(self.season_phase_q8) / 255.0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialVariantError {
    CapacityExceeded { capacity: usize },
    InvalidArchetypeId,
    MissingMeshReference,
    MeshIdMismatch { archetype_id: u64, expected_mesh_id: u64, got_mesh_id: u64 },
    VariantNotFound,
}

impl core::fmt::Display for MaterialVariantError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::CapacityExceeded { capacity } => write!(f, "variant table exceeded cap {capacity}"),
            Self::InvalidArchetypeId => write!(f, "archetype_id must be non-zero"),
            Self::MissingMeshReference => write!(f, "archetype_mesh_id must be non-zero"),
            Self::MeshIdMismatch { archetype_id, expected_mesh_id, got_mesh_id } => {
                write!(f, "archetype {archetype_id} bound to mesh {expected_mesh_id}, got {got_mesh_id}")
            }
            Self::VariantNotFound => write!(f, "material variant slot not found"),
        }
    }
}

/// Combines canonical `IOVR` material-variant and physiological-EMF bitflags.
#[inline]
pub const fn resolve_iovr_override_flags(has_material_variant: bool, has_physiological_emf: bool) -> u32 {
    let mut flags = 0u32;
    if has_material_variant { flags |= OVERRIDE_FLAG_MATERIAL_VARIANT; }
    if has_physiological_emf { flags |= OVERRIDE_FLAG_PHYSIOLOGICAL_EMF; }
    flags
}

/// Bounded table sharing one resident mesh reference across N variants per archetype.
#[derive(Clone, Debug)]
pub struct MaterialVariantTable {
    max_slots: usize,
    archetype_meshes: BTreeMap<u64, u64>,
    archetype_ref_counts: BTreeMap<u64, usize>,
    slots: BTreeMap<MaterialVariantKey, MaterialVariantSlot>,
}

impl Default for MaterialVariantTable {
    fn default() -> Self { Self::new() }
}

impl MaterialVariantTable {
    pub const fn new() -> Self {
        Self {
            max_slots: MAX_VARIANT_SLOTS,
            archetype_meshes: BTreeMap::new(),
            archetype_ref_counts: BTreeMap::new(),
            slots: BTreeMap::new(),
        }
    }

    /// Creates a bounded table clamping `max_slots` into `1..=MAX_VARIANT_SLOTS`
    /// so `with_capacity(0)` yields a usable single-slot table.
    pub fn with_capacity(max_slots: usize) -> Self {
        Self {
            max_slots: max_slots.clamp(1, MAX_VARIANT_SLOTS),
            archetype_meshes: BTreeMap::new(),
            archetype_ref_counts: BTreeMap::new(),
            slots: BTreeMap::new(),
        }
    }

    #[inline] pub fn capacity(&self) -> usize { self.max_slots }
    #[inline] pub fn len(&self) -> usize { self.slots.len() }
    #[inline] pub fn is_empty(&self) -> bool { self.slots.is_empty() }
    #[inline] pub fn resident_mesh_count(&self) -> usize { self.archetype_meshes.len() }
    #[inline] pub fn resident_mesh_for(&self, archetype_id: u64) -> Option<u64> {
        self.archetype_meshes.get(&archetype_id).copied()
    }
    #[inline] pub fn variants_for_archetype(&self, archetype_id: u64) -> usize {
        self.archetype_ref_counts.get(&archetype_id).copied().unwrap_or(0)
    }
    #[inline] pub fn get(&self, key: &MaterialVariantKey) -> Option<&MaterialVariantSlot> {
        self.slots.get(key)
    }

    /// Inserts/updates a variant while rejecting duplicate mesh buffers for one archetype.
    ///
    /// Replacing an existing key preserves `OVERRIDE_FLAG_PHYSIOLOGICAL_EMF` if
    /// the incoming entry leaves that flag unset.
    pub fn insert(&mut self, key: MaterialVariantKey, mut slot: MaterialVariantSlot) -> Result<bool, MaterialVariantError> {
        if key.archetype_id == 0 { return Err(MaterialVariantError::InvalidArchetypeId); }
        if slot.archetype_mesh_id == 0 { return Err(MaterialVariantError::MissingMeshReference); }
        if let Some(&expected_mesh_id) = self.archetype_meshes.get(&key.archetype_id) {
            if expected_mesh_id != slot.archetype_mesh_id {
                return Err(MaterialVariantError::MeshIdMismatch {
                    archetype_id: key.archetype_id,
                    expected_mesh_id,
                    got_mesh_id: slot.archetype_mesh_id,
                });
            }
        }
        let prev = self.slots.get(&key).copied();
        let is_new = prev.is_none();
        let preserved_flags = prev
            .map(|p| p.override_flags & OVERRIDE_FLAG_PHYSIOLOGICAL_EMF)
            .unwrap_or(0);
        if is_new && self.slots.len() >= self.max_slots {
            return Err(MaterialVariantError::CapacityExceeded { capacity: self.max_slots });
        }
        let has_mat = key.variant_hash != 0
            || slot.wetness_q8 != 0
            || slot.char_q8 != 0
            || slot.season_phase_q8 != 0
            || slot.stylized_mode != 0;
        slot.override_flags |= preserved_flags | resolve_iovr_override_flags(has_mat, false);
        self.slots.insert(key, slot);
        if is_new {
            self.archetype_meshes.entry(key.archetype_id).or_insert(slot.archetype_mesh_id);
            *self.archetype_ref_counts.entry(key.archetype_id).or_insert(0) += 1;
        }
        Ok(is_new)
    }

    /// Applies an `IOVR` v2 [`PhysiologicalEmfOverride8`] override to an existing variant slot.
    pub fn apply_physiological_emf(
        &mut self,
        key: &MaterialVariantKey,
        physiology: PhysiologicalEmfOverride8,
    ) -> Result<(), MaterialVariantError> {
        let slot = self.slots.get_mut(key).ok_or(MaterialVariantError::VariantNotFound)?;
        slot.wetness_q8 = (physiology.turgor_water_unorm16 >> 8) as u8;
        slot.char_q8 = (physiology.anthocyanin_scorch_unorm16 >> 8) as u8;
        slot.override_flags |= OVERRIDE_FLAG_PHYSIOLOGICAL_EMF;
        Ok(())
    }

    pub fn remove(&mut self, key: &MaterialVariantKey) -> Option<MaterialVariantSlot> {
        let removed = self.slots.remove(key)?;
        if let Some(count) = self.archetype_ref_counts.get_mut(&key.archetype_id) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.archetype_ref_counts.remove(&key.archetype_id);
                self.archetype_meshes.remove(&key.archetype_id);
            }
        }
        Some(removed)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrawSortKey {
    pub pipeline_key: u64,
    pub material_bind_group: u32,
    pub mesh_buffer_id: u32,
    pub submesh_index: u32,
    pub depth_quantized: u16,
    pub translucent: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StateSwitchStats {
    pub pipeline_switches: usize,
    pub material_switches: usize,
    pub mesh_switches: usize,
}

/// Sorts opaque draws front-to-back by `(pipeline, material, mesh, submesh, depth)`
/// and translucent draws strictly after, back-to-front by `(Reverse(depth), pipeline, material)`.
pub fn sort_draw_calls(items: &mut [DrawSortKey]) {
    items.sort_by(|a, b| match (a.translucent, b.translucent) {
        (false, true) => core::cmp::Ordering::Less,
        (true, false) => core::cmp::Ordering::Greater,
        (false, false) => (a.pipeline_key, a.material_bind_group, a.mesh_buffer_id, a.submesh_index, a.depth_quantized)
            .cmp(&(b.pipeline_key, b.material_bind_group, b.mesh_buffer_id, b.submesh_index, b.depth_quantized)),
        (true, true) => (Reverse(a.depth_quantized), a.pipeline_key, a.material_bind_group, a.mesh_buffer_id, a.submesh_index)
            .cmp(&(Reverse(b.depth_quantized), b.pipeline_key, b.material_bind_group, b.mesh_buffer_id, b.submesh_index)),
    });
}

/// Counts consecutive pipeline, material bind-group, and mesh-buffer switches.
pub fn count_state_switches(items: &[DrawSortKey]) -> StateSwitchStats {
    let mut stats = StateSwitchStats::default();
    for pair in items.windows(2) {
        if pair[0].pipeline_key != pair[1].pipeline_key { stats.pipeline_switches += 1; }
        if pair[0].material_bind_group != pair[1].material_bind_group { stats.material_switches += 1; }
        if pair[0].mesh_buffer_id != pair[1].mesh_buffer_id { stats.mesh_switches += 1; }
    }
    stats
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UberShaderFeatureMask(pub u16);

impl UberShaderFeatureMask {
    pub const NORMAL_MAP: u16 = 1 << 0;
    pub const ORM_MAP: u16 = 1 << 1;
    pub const EMISSIVE_MAP: u16 = 1 << 2;
    pub const CLEARCOAT: u16 = 1 << 3;
    pub const SSS: u16 = 1 << 4;
    pub const SHEEN: u16 = 1 << 5;
    pub const ANISOTROPY: u16 = 1 << 6;
    pub const TRANSMISSION: u16 = 1 << 7;
    pub const STYLIZED_CEL: u16 = 1 << 8;
    pub const ALPHA_MASK: u16 = 1 << 9;
    pub const ALPHA_BLEND: u16 = 1 << 10;
    pub const DOUBLE_SIDED: u16 = 1 << 11;
    pub const SKINNED: u16 = 1 << 12;
    pub const WIND_COHORT: u16 = 1 << 13;

    pub const ALL_KNOWN_BITS: u16 = (1 << 14) - 1;
    pub const CORRECTNESS_BITS: u16 =
        Self::ALPHA_MASK | Self::ALPHA_BLEND | Self::DOUBLE_SIDED | Self::SKINNED;
    pub const UBER_PBR_FEATURE_BITS: u16 = Self::NORMAL_MAP | Self::ORM_MAP | Self::EMISSIVE_MAP
        | Self::CLEARCOAT | Self::SSS | Self::SHEEN | Self::ANISOTROPY | Self::TRANSMISSION | Self::WIND_COHORT;

    #[inline] pub const fn empty() -> Self { Self(0) }
    #[inline] pub const fn bits(self) -> u16 { self.0 }
    #[inline] pub const fn contains(self, flag: u16) -> bool { (self.0 & flag) == flag }
    #[inline] pub const fn correctness_only(self) -> Self { Self(self.0 & Self::CORRECTNESS_BITS) }

    #[inline]
    pub const fn from_bits_checked(raw: u16) -> Option<Self> {
        if (raw & !Self::ALL_KNOWN_BITS) != 0 { None } else { Some(Self(raw)) }
    }

    /// Folds optional PBR/secondary bits into one uber-tier superset while strictly preserving
    /// `ALPHA_MASK`, `ALPHA_BLEND`, `DOUBLE_SIDED`, `SKINNED`, and `STYLIZED_CEL` (`<= 32` keys).
    #[inline]
    pub const fn coalesce_to_uber_tier(self) -> Self {
        let kept = self.0 & (Self::CORRECTNESS_BITS | Self::STYLIZED_CEL);
        Self(kept | Self::UBER_PBR_FEATURE_BITS)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PsoKeyRegistryError {
    InvalidReservedBits(u16),
    CapacityExceeded { capacity: usize },
}

/// Bounds distinct uber-shader PSO keys to [`MAX_UBER_PSO_KEYS`] via deterministic coalescing.
#[derive(Clone, Debug)]
pub struct BoundedPsoKeyRegistry {
    max_keys: usize,
    exact_threshold: usize,
    keys: BTreeSet<UberShaderFeatureMask>,
}

impl Default for BoundedPsoKeyRegistry {
    fn default() -> Self { Self::new() }
}

impl BoundedPsoKeyRegistry {
    pub fn new() -> Self { Self::with_capacity(MAX_UBER_PSO_KEYS) }
    /// Creates a registry clamping `max_keys` to `MIN_UBER_PSO_KEYS..=MAX_UBER_PSO_KEYS`
    /// so `exact_threshold + MIN_UBER_PSO_KEYS <= cap` always holds for all 32 coalesced tiers.
    pub fn with_capacity(max_keys: usize) -> Self {
        let cap = max_keys.clamp(MIN_UBER_PSO_KEYS, MAX_UBER_PSO_KEYS);
        let exact_threshold = cap.saturating_sub(MIN_UBER_PSO_KEYS);
        debug_assert!(exact_threshold + MIN_UBER_PSO_KEYS <= cap);
        Self { max_keys: cap, exact_threshold, keys: BTreeSet::new() }
    }
    #[inline] pub fn len(&self) -> usize { self.keys.len() }
    #[inline] pub fn is_empty(&self) -> bool { self.keys.is_empty() }
    #[inline] pub fn capacity(&self) -> usize { self.max_keys }
    #[inline] pub fn contains(&self, key: UberShaderFeatureMask) -> bool { self.keys.contains(&key) }

    /// Registers `requested`, coalescing optional flags once `len() >= exact_threshold (cap - MIN_UBER_PSO_KEYS)`.
    pub fn register(&mut self, requested: UberShaderFeatureMask) -> Result<UberShaderFeatureMask, PsoKeyRegistryError> {
        let checked = UberShaderFeatureMask::from_bits_checked(requested.bits())
            .ok_or(PsoKeyRegistryError::InvalidReservedBits(requested.bits()))?;
        if self.keys.contains(&checked) { return Ok(checked); }
        let chosen = if self.keys.len() < self.exact_threshold {
            checked
        } else {
            checked.coalesce_to_uber_tier()
        };
        if self.keys.contains(&chosen) { return Ok(chosen); }
        if self.keys.len() >= self.max_keys {
            return Err(PsoKeyRegistryError::CapacityExceeded { capacity: self.max_keys });
        }
        self.keys.insert(chosen);
        Ok(chosen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_slot(mesh_id: u64, bind_group: u32, wetness: u8, char_lvl: u8) -> MaterialVariantSlot {
        MaterialVariantSlot {
            archetype_mesh_id: mesh_id,
            override_flags: OVERRIDE_FLAG_MATERIAL_VARIANT,
            material_bind_group_slot: bind_group,
            wetness_q8: wetness,
            char_q8: char_lvl,
            season_phase_q8: 0,
            stylized_mode: 0,
        }
    }

    #[test]
    fn variant_table_shares_one_resident_mesh_and_wires_iovr_flags() {
        let mut table = MaterialVariantTable::new();
        let k_dry = MaterialVariantKey { archetype_id: 42, variant_hash: 1 };
        let k_wet = MaterialVariantKey { archetype_id: 42, variant_hash: 2 };
        let k_burnt = MaterialVariantKey { archetype_id: 42, variant_hash: 3 };
        assert_eq!(table.insert(k_dry, mk_slot(700, 10, 0, 0)), Ok(true));
        assert_eq!(table.insert(k_wet, mk_slot(700, 11, 220, 0)), Ok(true));
        assert_eq!(table.insert(k_burnt, mk_slot(700, 12, 0, 240)), Ok(true));
        assert_eq!((table.len(), table.resident_mesh_count(), table.variants_for_archetype(42)), (3, 1, 3));
        assert_eq!(table.resident_mesh_for(42), Some(700));
        assert_eq!(
            table.insert(MaterialVariantKey { archetype_id: 42, variant_hash: 4 }, mk_slot(999, 13, 0, 0)),
            Err(MaterialVariantError::MeshIdMismatch { archetype_id: 42, expected_mesh_id: 700, got_mesh_id: 999 })
        );
        let phys = PhysiologicalEmfOverride8::from_normalized(0.5, 0.25, 0.75, 1.5).unwrap();
        table.apply_physiological_emf(&k_dry, phys).unwrap();
        let updated = table.get(&k_dry).unwrap();
        assert!(updated.has_material_variant_override() && updated.has_physiological_emf_override());
        assert_eq!(updated.wetness_q8, (phys.turgor_water_unorm16 >> 8) as u8);
        assert_eq!(updated.char_q8, (phys.anthocyanin_scorch_unorm16 >> 8) as u8);
        table.remove(&k_dry);
        table.remove(&k_wet);
        assert_eq!(table.resident_mesh_count(), 1);
        table.remove(&k_burnt);
        assert_eq!(table.resident_mesh_count(), 0);
    }

    #[test]
    fn variant_table_fails_closed_at_capacity() {
        let mut table = MaterialVariantTable::with_capacity(2);
        assert!(table.insert(MaterialVariantKey { archetype_id: 1, variant_hash: 1 }, mk_slot(10, 0, 0, 0)).is_ok());
        assert!(table.insert(MaterialVariantKey { archetype_id: 1, variant_hash: 2 }, mk_slot(10, 1, 10, 0)).is_ok());
        assert_eq!(
            table.insert(MaterialVariantKey { archetype_id: 1, variant_hash: 3 }, mk_slot(10, 2, 20, 0)),
            Err(MaterialVariantError::CapacityExceeded { capacity: 2 })
        );
    }

    #[test]
    fn draw_sort_groups_opaque_front_to_back_and_translucent_back_to_front() {
        let mut draws = vec![
            DrawSortKey { pipeline_key: 2, material_bind_group: 5, mesh_buffer_id: 9, submesh_index: 0, depth_quantized: 50, translucent: true },
            DrawSortKey { pipeline_key: 2, material_bind_group: 3, mesh_buffer_id: 1, submesh_index: 0, depth_quantized: 100, translucent: false },
            DrawSortKey { pipeline_key: 1, material_bind_group: 2, mesh_buffer_id: 4, submesh_index: 1, depth_quantized: 80, translucent: false },
            DrawSortKey { pipeline_key: 1, material_bind_group: 2, mesh_buffer_id: 4, submesh_index: 0, depth_quantized: 20, translucent: false },
            DrawSortKey { pipeline_key: 2, material_bind_group: 3, mesh_buffer_id: 1, submesh_index: 0, depth_quantized: 30, translucent: false },
            DrawSortKey { pipeline_key: 1, material_bind_group: 1, mesh_buffer_id: 2, submesh_index: 0, depth_quantized: 200, translucent: true },
        ];
        let before = count_state_switches(&draws);
        sort_draw_calls(&mut draws);
        let after = count_state_switches(&draws);
        assert!(after.pipeline_switches <= before.pipeline_switches);
        assert!(!draws[0].translucent && !draws[3].translucent);
        assert_eq!((draws[0].pipeline_key, draws[0].submesh_index, draws[1].submesh_index), (1, 0, 1));
        assert_eq!((draws[2].depth_quantized, draws[3].depth_quantized), (30, 100));
        assert!(draws[4].translucent && draws[5].translucent);
        assert_eq!((draws[4].depth_quantized, draws[5].depth_quantized), (200, 50));
    }

    #[test]
    fn bounded_pso_registry_caps_at_64_and_preserves_correctness_bits() {
        let mut reg = BoundedPsoKeyRegistry::new();
        for bits in 0u16..(1 << 10) {
            let mask = UberShaderFeatureMask(bits | UberShaderFeatureMask::SKINNED | UberShaderFeatureMask::ALPHA_MASK);
            let out = reg.register(mask).expect("bounded coalesce must succeed");
            assert!(out.contains(UberShaderFeatureMask::SKINNED));
            assert!(out.contains(UberShaderFeatureMask::ALPHA_MASK));
        }
        assert!(reg.len() <= MAX_UBER_PSO_KEYS);
        assert_eq!(reg.register(UberShaderFeatureMask(1 << 15)), Err(PsoKeyRegistryError::InvalidReservedBits(1 << 15)));
    }

    #[test]
    fn variant_table_zero_cap_and_duplicate_insert_preserves_physiology_flag() {
        let mut table = MaterialVariantTable::with_capacity(0);
        assert_eq!(table.capacity(), 1);
        let key = MaterialVariantKey { archetype_id: 7, variant_hash: 1 };
        assert_eq!(table.insert(key, mk_slot(99, 0, 0, 0)), Ok(true));
        let phys = PhysiologicalEmfOverride8::from_normalized(0.4, 0.2, 0.8, 1.0).unwrap();
        table.apply_physiological_emf(&key, phys).unwrap();
        assert_eq!(table.insert(key, mk_slot(99, 5, 10, 20)), Ok(false));
        let slot = table.get(&key).unwrap();
        assert_eq!(slot.material_bind_group_slot, 5);
        assert!(slot.has_physiological_emf_override());
    }

    #[test]
    fn bounded_pso_registry_enforces_minimum_capacity_32() {
        let mut reg = BoundedPsoKeyRegistry::with_capacity(4);
        assert_eq!(reg.capacity(), MIN_UBER_PSO_KEYS);
        for bits in 0u16..(1 << 10) {
            let mask = UberShaderFeatureMask(bits | UberShaderFeatureMask::STYLIZED_CEL);
            assert!(reg.register(mask).is_ok());
        }
        assert!(reg.len() <= MIN_UBER_PSO_KEYS);
    }
}
