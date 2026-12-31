// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Incremental `O(delta)` GPU asset-slot residency store for `QualiaPortal` (`SOTA-01C`).

use std::collections::BTreeMap;

use crate::container_10d::skeletal_section::SkeletalSectionPayload;
use crate::container_10d::{MaterialRecord, SubmeshRange};
use crate::render::skeletal::{GpuSkinMorphVertex, Motor, SkeletalError};
use serde::{Deserialize, Serialize};

#[path = "skl2_runtime.rs"]
pub mod skl2_runtime;
#[path = "slot_residency_skl.rs"]
pub mod slot_residency_skl;

pub use slot_residency_skl::{Skl1ClipRecord, Skl1DecodedRig};

pub const DEFAULT_SLOT_BUDGET_BYTES: u64 = 512 * 1024 * 1024;
pub const BYTES_PER_SLOT_INSTANCE: u64 = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortalError {
    SlotNotFound(String),
    EmptyPayload,
    DecodeFailed(String),
    BudgetExceeded { requested_bytes: u64, available_bytes: u64 },
    InvalidTransform,
    GpuPaletteError(String),
    UnsupportedFormat(String),
}

impl std::fmt::Display for PortalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SlotNotFound(id) => write!(f, "asset slot not found: {id}"),
            Self::EmptyPayload => write!(f, "asset slot payload is empty"),
            Self::DecodeFailed(msg) => write!(f, "asset slot decode failed: {msg}"),
            Self::BudgetExceeded { requested_bytes, available_bytes } => {
                write!(f, "asset slot budget exceeded: requested {requested_bytes} B, available {available_bytes} B")
            }
            Self::InvalidTransform => write!(f, "slot instance transform contains non-finite values"),
            Self::GpuPaletteError(msg) => write!(f, "GPU skinning palette error: {msg}"),
            Self::UnsupportedFormat(msg) => write!(f, "unsupported asset slot format: {msg}"),
        }
    }
}
impl std::error::Error for PortalError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssetSlotHandle {
    pub slot_id: String,
    pub generation: u64,
    pub vertex_start: u32,
    pub vertex_count: u32,
    pub index_start: u32,
    pub index_count: u32,
    pub material_count: u32,
    pub resident_bytes: u64,
    pub lod_level: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResidencyMetrics {
    pub slots_added: u64,
    pub slots_swapped: u64,
    pub slots_evicted: u64,
    pub active_slots: usize,
    pub resident_bytes: u64,
    pub last_op_bytes_uploaded: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SlotTransform {
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

impl Default for SlotTransform { fn default() -> Self { Self::identity() } }

impl SlotTransform {
    #[inline] pub const fn identity() -> Self { Self { translation: [0.0; 3], rotation: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3] } }
    #[inline] pub fn is_valid(&self) -> bool {
        self.translation.iter().all(|v| v.is_finite()) && self.rotation.iter().all(|v| v.is_finite()) && self.scale.iter().all(|v| v.is_finite())
    }
    #[inline] pub fn as_trs_tuple(&self) -> ([f32; 3], [f32; 4], [f32; 3]) { (self.translation, self.rotation, self.scale) }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlotMeshData {
    pub positions: Vec<[f32; 3]>,
    pub colors: Vec<[f32; 4]>,
    pub normals: Vec<[f32; 3]>,
    pub tangents: Vec<[f32; 4]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub material_ids: Vec<u64>,
    pub materials: Vec<MaterialRecord>,
    pub submesh_ranges: Vec<SubmeshRange>,
    pub skin_morph: Vec<GpuSkinMorphVertex>,
    pub skl2_payload: Option<SkeletalSectionPayload>,
    pub lod_level: u8,
}

impl SlotMeshData {
    pub fn byte_size(&self) -> u64 {
        let sm = std::mem::size_of::<GpuSkinMorphVertex>() as u64;
        (self.positions.len() as u64).saturating_mul(12)
            .saturating_add((self.colors.len() as u64).saturating_mul(16))
            .saturating_add((self.normals.len() as u64).saturating_mul(12))
            .saturating_add((self.tangents.len() as u64).saturating_mul(16))
            .saturating_add((self.uvs.len() as u64).saturating_mul(8))
            .saturating_add((self.skin_morph.len() as u64).saturating_mul(sm))
            .saturating_add((self.indices.len() as u64).saturating_mul(4))
            .saturating_add((self.material_ids.len() as u64).saturating_mul(8))
    }

    pub fn validate(&self) -> Result<(), PortalError> {
        if self.positions.is_empty() || self.indices.is_empty() { return Err(PortalError::EmptyPayload); }
        let n = self.positions.len();
        if self.normals.len() != n || self.tangents.len() != n {
            return Err(PortalError::DecodeFailed("normals and tangents must match positions".into()));
        }
        for (len, name) in [(self.colors.len(), "color"), (self.uvs.len(), "uv"), (self.skin_morph.len(), "skin_morph")] {
            if len != 0 && len != n { return Err(PortalError::DecodeFailed(format!("{name} length mismatch"))); }
        }
        if self.indices.iter().any(|&i| i >= n as u32) { return Err(PortalError::DecodeFailed("index out of bounds".into())); }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub enum SlotPayload {
    Encoded10d { bytes: Vec<u8>, rgba: [f32; 4], lod_level: u8 },
    Mesh(SlotMeshData),
}

impl SlotPayload {
    pub fn decode_with_skl1(self) -> Result<(SlotMeshData, Option<Skl1DecodedRig>), PortalError> {
        match self {
            Self::Mesh(mesh) => { mesh.validate()?; Ok((mesh, None)) }
            Self::Encoded10d { mut bytes, rgba, lod_level } => decode_10d_to_slot_mesh_with_skl1(&mut bytes, rgba, lod_level),
        }
    }

    pub fn decode(self) -> Result<SlotMeshData, PortalError> {
        self.decode_with_skl1().map(|(mesh, _)| mesh)
    }
}

pub use slot_residency_skl::{decode_10d_to_slot_mesh, decode_10d_to_slot_mesh_with_skl1};

#[derive(Debug, Clone)]
struct SlotEntry {
    handle: AssetSlotHandle, mesh: SlotMeshData, instances: Vec<SlotTransform>,
    skl2_actor: Option<skl2_runtime::Skl2RuntimeActor>, skl1_rig: Option<Skl1DecodedRig>,
    last_used_frame: u64, pinned: bool, skeletal_time_s: f64,
    mesh_dirty: bool, instances_dirty: bool, instances_explicit: bool,
}

#[derive(Debug)]
pub struct SlotResidencyStore {
    budget_bytes: u64,
    slots: BTreeMap<String, SlotEntry>,
    pending_removed: Vec<String>,
    next_vertex_cursor: u32,
    next_index_cursor: u32,
    next_skl2_joint_cursor: u16,
    frame_counter: u64,
    metrics: ResidencyMetrics,
}

impl Default for SlotResidencyStore { fn default() -> Self { Self::new(DEFAULT_SLOT_BUDGET_BYTES) } }

impl SlotResidencyStore {
    pub fn new(budget_bytes: u64) -> Self {
        Self {
            budget_bytes, slots: BTreeMap::new(), pending_removed: Vec::new(),
            next_vertex_cursor: 0, next_index_cursor: 0, next_skl2_joint_cursor: 0,
            frame_counter: 0, metrics: ResidencyMetrics::default(),
        }
    }

    fn reserve_palette_offset(&mut self, jc: usize, existing_offset: Option<u16>) -> Result<u16, PortalError> {
        match existing_offset {
            Some(off) if usize::from(off).saturating_add(jc) <= skl2_runtime::MAX_SKL2_GPU_PALETTE_JOINTS => Ok(off),
            _ => {
                let off = self.next_skl2_joint_cursor;
                let end = usize::from(off).saturating_add(jc);
                if end > skl2_runtime::MAX_SKL2_GPU_PALETTE_JOINTS {
                    return Err(PortalError::GpuPaletteError(format!("skeletal palette exceeded ({end} > 4096)")));
                }
                self.next_skl2_joint_cursor = end as u16;
                Ok(off)
            }
        }
    }

    fn init_slot_skl2(&mut self, id: &str, mesh: &mut SlotMeshData, existing_offset: Option<u16>) -> Result<Option<skl2_runtime::Skl2RuntimeActor>, PortalError> {
        let Some(skl2) = mesh.skl2_payload.clone() else { return Ok(None); };
        let jc = skl2.joints.len();
        if jc == 0 { return Ok(None); }
        let offset = self.reserve_palette_offset(jc, existing_offset)?;
        if offset > 0 {
            let max_p = (skl2_runtime::MAX_SKL2_GPU_PALETTE_JOINTS - 1) as u16;
            for sm in &mut mesh.skin_morph { for j in &mut sm.joints { *j = j.saturating_add(offset).min(max_p); } }
        }
        let tris: Vec<[u32; 3]> = mesh.indices.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        let actor = skl2_runtime::Skl2RuntimeActor::new_with_mesh(skl2, crate::q_hash(id), 0, mesh.positions.len() as u32, offset, &mesh.positions, &tris)
            .map_err(|e| PortalError::GpuPaletteError(format!("SKL2 actor init failed: {e:?}")))?;
        Ok(Some(actor))
    }

    fn init_slot_skl1(&mut self, mesh: &mut SlotMeshData, skl1_rig: &mut Option<Skl1DecodedRig>, existing_offset: Option<u16>) -> Result<(), PortalError> {
        let Some(rig) = skl1_rig.as_mut() else { return Ok(()); };
        if rig.joints.is_empty() { return Ok(()); }
        let offset = self.reserve_palette_offset(rig.joints.len(), existing_offset)?;
        rig.gpu_joint_offset = offset;
        if offset > 0 {
            let max_p = (skl2_runtime::MAX_SKL2_GPU_PALETTE_JOINTS - 1) as u16;
            for sm in &mut mesh.skin_morph { for j in &mut sm.joints { *j = j.saturating_add(offset).min(max_p); } }
        }
        Ok(())
    }

    pub fn add_asset_slot(&mut self, slot_id: &str, payload: SlotPayload) -> Result<AssetSlotHandle, PortalError> {
        let id = slot_id.trim();
        if id.is_empty() { return Err(PortalError::DecodeFailed("slot_id must be non-empty".into())); }
        self.pending_removed.retain(|r| r != id);
        if self.slots.contains_key(id) { return self.replace_slot_inner(id, payload, true); }
        let (mut mesh, mut skl1_rig) = payload.decode_with_skl1()?;
        let skl2_actor = self.init_slot_skl2(id, &mut mesh, None)?;
        if skl2_actor.is_none() { self.init_slot_skl1(&mut mesh, &mut skl1_rig, None)?; }
        let bytes = mesh.byte_size();
        if self.metrics.resident_bytes.saturating_add(bytes) > self.budget_bytes {
            return Err(PortalError::BudgetExceeded { requested_bytes: bytes, available_bytes: self.budget_bytes.saturating_sub(self.metrics.resident_bytes) });
        }
        self.frame_counter = self.frame_counter.saturating_add(1);
        let (vertex_start, vertex_count) = (self.next_vertex_cursor, mesh.positions.len() as u32);
        let (index_start, index_count) = (self.next_index_cursor, mesh.indices.len() as u32);
        self.next_vertex_cursor = self.next_vertex_cursor.saturating_add(vertex_count);
        self.next_index_cursor = self.next_index_cursor.saturating_add(index_count);
        let handle = AssetSlotHandle {
            slot_id: id.to_string(), generation: 1, vertex_start, vertex_count, index_start, index_count,
            material_count: mesh.materials.len().max(mesh.material_ids.len()) as u32, resident_bytes: bytes, lod_level: mesh.lod_level,
        };
        self.slots.insert(id.to_string(), SlotEntry { handle: handle.clone(), mesh, instances: Vec::new(), skl2_actor, skl1_rig, last_used_frame: self.frame_counter, pinned: false, skeletal_time_s: 0.0, mesh_dirty: true, instances_dirty: false, instances_explicit: false });
        self.metrics.slots_added = self.metrics.slots_added.saturating_add(1);
        self.metrics.active_slots = self.slots.len();
        self.metrics.resident_bytes = self.metrics.resident_bytes.saturating_add(bytes);
        self.metrics.last_op_bytes_uploaded = bytes;
        Ok(handle)
    }

    pub fn swap_asset_lod(&mut self, slot_id: &str, new_lod: SlotPayload) -> Result<(), PortalError> {
        let id = slot_id.trim();
        if !self.slots.contains_key(id) { return Err(PortalError::SlotNotFound(id.to_string())); }
        self.replace_slot_inner(id, new_lod, false).map(|_| ())
    }

    fn replace_slot_inner(&mut self, id: &str, payload: SlotPayload, count_as_add: bool) -> Result<AssetSlotHandle, PortalError> {
        let (mut mesh, mut skl1_rig) = payload.decode_with_skl1()?;
        let (old_b, inst_b, prev_off) = {
            let e = self.slots.get(id).ok_or_else(|| PortalError::SlotNotFound(id.to_string()))?;
            let off = e.skl2_actor.as_ref().map(|a| a.gpu_joint_offset).or_else(|| e.skl1_rig.as_ref().map(|r| r.gpu_joint_offset));
            (e.mesh.byte_size(), (e.instances.len() as u64).saturating_mul(BYTES_PER_SLOT_INSTANCE), off)
        };
        let skl2_actor = self.init_slot_skl2(id, &mut mesh, prev_off)?;
        if skl2_actor.is_none() { self.init_slot_skl1(&mut mesh, &mut skl1_rig, prev_off)?; }
        let new_b = mesh.byte_size();
        let base_b = self.metrics.resident_bytes.saturating_sub(old_b);
        let projected = base_b.saturating_add(new_b);
        if projected > self.budget_bytes {
            return Err(PortalError::BudgetExceeded { requested_bytes: new_b, available_bytes: self.budget_bytes.saturating_sub(base_b) });
        }
        self.frame_counter = self.frame_counter.saturating_add(1);
        let e = self.slots.get_mut(id).ok_or_else(|| PortalError::SlotNotFound(id.to_string()))?;
        let (vc, ic) = (mesh.positions.len() as u32, mesh.indices.len() as u32);
        if vc > e.handle.vertex_count { e.handle.vertex_start = self.next_vertex_cursor; self.next_vertex_cursor = self.next_vertex_cursor.saturating_add(vc); }
        if ic > e.handle.index_count { e.handle.index_start = self.next_index_cursor; self.next_index_cursor = self.next_index_cursor.saturating_add(ic); }
        e.handle.generation = e.handle.generation.saturating_add(1);
        e.handle.vertex_count = vc; e.handle.index_count = ic;
        e.handle.material_count = mesh.materials.len().max(mesh.material_ids.len()) as u32;
        e.handle.lod_level = mesh.lod_level;
        e.handle.resident_bytes = new_b.saturating_add(inst_b);
        e.mesh = mesh;
        if skl2_actor.is_some() { e.skl2_actor = skl2_actor; }
        if skl1_rig.is_some() { e.skl1_rig = skl1_rig; }
        e.last_used_frame = self.frame_counter;
        e.mesh_dirty = true;
        let handle = e.handle.clone();
        self.metrics.resident_bytes = projected;
        self.metrics.last_op_bytes_uploaded = new_b;
        if count_as_add { self.metrics.slots_added = self.metrics.slots_added.saturating_add(1); } else { self.metrics.slots_swapped = self.metrics.slots_swapped.saturating_add(1); }
        self.metrics.active_slots = self.slots.len();
        Ok(handle)
    }

    pub fn remove_asset_slot(&mut self, slot_id: &str) -> bool {
        let id = slot_id.trim();
        let Some(removed) = self.slots.remove(id) else { return false; };
        self.pending_removed.push(id.to_string());
        self.metrics.resident_bytes = self.metrics.resident_bytes.saturating_sub(removed.handle.resident_bytes);
        self.metrics.slots_evicted = self.metrics.slots_evicted.saturating_add(1);
        self.metrics.active_slots = self.slots.len();
        self.metrics.last_op_bytes_uploaded = 0;
        true
    }

    pub fn set_slot_instances(&mut self, slot_id: &str, transforms: Vec<SlotTransform>) -> Result<(), PortalError> {
        if transforms.iter().any(|t| !t.is_valid()) { return Err(PortalError::InvalidTransform); }
        let id = slot_id.trim();
        let e = self.slots.get_mut(id).ok_or_else(|| PortalError::SlotNotFound(id.to_string()))?;
        if e.instances_explicit && e.instances == transforms {
            self.frame_counter = self.frame_counter.saturating_add(1);
            e.last_used_frame = self.frame_counter; self.metrics.last_op_bytes_uploaded = 0; return Ok(());
        }
        let (old_b, new_b) = ((e.instances.len() as u64).saturating_mul(BYTES_PER_SLOT_INSTANCE), (transforms.len() as u64).saturating_mul(BYTES_PER_SLOT_INSTANCE));
        let base = self.metrics.resident_bytes.saturating_sub(old_b);
        let projected = base.saturating_add(new_b);
        if projected > self.budget_bytes {
            return Err(PortalError::BudgetExceeded { requested_bytes: new_b, available_bytes: self.budget_bytes.saturating_sub(base) });
        }
        self.frame_counter = self.frame_counter.saturating_add(1);
        e.instances = transforms; e.handle.resident_bytes = e.mesh.byte_size().saturating_add(new_b);
        e.last_used_frame = self.frame_counter; e.instances_explicit = true; e.instances_dirty = true;
        self.metrics.resident_bytes = projected; self.metrics.last_op_bytes_uploaded = new_b;
        Ok(())
    }

    /// Drops unpinned LRU slots until `target_bytes_to_free` are released; returns `(bytes_freed, evicted_ids)`.
    pub fn evict_lru_with_ids(&mut self, target_bytes_to_free: u64) -> (u64, Vec<String>) {
        let (mut freed, mut evicted) = (0u64, Vec::new());
        while freed < target_bytes_to_free {
            let victim = self.slots.iter().filter(|(_, e)| !e.pinned).min_by_key(|(_, e)| e.last_used_frame).map(|(k, _)| k.clone());
            let Some(id) = victim else { break; };
            if let Some(rem) = self.slots.remove(&id) {
                freed = freed.saturating_add(rem.handle.resident_bytes);
                self.metrics.resident_bytes = self.metrics.resident_bytes.saturating_sub(rem.handle.resident_bytes);
                self.metrics.slots_evicted = self.metrics.slots_evicted.saturating_add(1);
                self.pending_removed.push(id.clone());
                evicted.push(id);
            }
        }
        self.metrics.active_slots = self.slots.len();
        if freed > 0 { self.metrics.last_op_bytes_uploaded = 0; }
        (freed, evicted)
    }

    pub fn evict_lru(&mut self, target_bytes_to_free: u64) -> u64 { self.evict_lru_with_ids(target_bytes_to_free).0 }

    pub fn advance_slot_skeletal_time(&mut self, slot_id: &str, dt_s: f64) -> Result<f64, PortalError> {
        if !dt_s.is_finite() || dt_s < 0.0 { return Err(PortalError::DecodeFailed("invalid skeletal dt".into())); }
        let e = self.slots.get_mut(slot_id.trim()).ok_or_else(|| PortalError::SlotNotFound(slot_id.to_string()))?;
        e.skeletal_time_s += dt_s;
        if let Some(a) = e.skl2_actor.as_mut() { a.step(dt_s).map_err(|err| PortalError::GpuPaletteError(format!("SKL2 step: {err:?}")))?; }
        Ok(e.skeletal_time_s)
    }

    pub fn step_all_skl2_actors(&mut self, dt_s: f64) -> Result<bool, PortalError> {
        if !dt_s.is_finite() || dt_s < 0.0 { return Err(PortalError::DecodeFailed("invalid skeletal dt".into())); }
        let mut stepped = false;
        for e in self.slots.values_mut() {
            if let Some(a) = e.skl2_actor.as_mut() {
                e.skeletal_time_s += dt_s;
                a.step(dt_s).map_err(|err| PortalError::GpuPaletteError(format!("SKL2 step: {err:?}")))?;
                stepped = true;
            }
        }
        Ok(stepped)
    }

    pub fn evaluate_slot_skl1_palette(&self, slot_id: &str, clip_index: usize, time_s: f64) -> Option<Result<Vec<Motor>, SkeletalError>> {
        self.slots.get(slot_id.trim()).and_then(|e| e.skl1_rig.as_ref()).map(|r| r.evaluate_skin_palette(clip_index, time_s))
    }

    pub fn skl2_actors(&self) -> impl Iterator<Item = &skl2_runtime::Skl2RuntimeActor> { self.slots.values().filter_map(|e| e.skl2_actor.as_ref()) }
    pub fn skl1_rigs(&self) -> impl Iterator<Item = (&Skl1DecodedRig, f64)> { self.slots.values().filter_map(|e| e.skl1_rig.as_ref().map(|r| (r, e.skeletal_time_s))) }
    pub fn total_skl2_palette_joints(&self) -> usize { self.next_skl2_joint_cursor as usize }
    pub fn drain_removed_slots(&mut self) -> Vec<String> { std::mem::take(&mut self.pending_removed) }
    pub fn touch_slot(&mut self, slot_id: &str) {
        self.frame_counter = self.frame_counter.saturating_add(1);
        if let Some(e) = self.slots.get_mut(slot_id.trim()) { e.last_used_frame = self.frame_counter; }
    }
    pub fn set_slot_pinned(&mut self, slot_id: &str, pinned: bool) { if let Some(e) = self.slots.get_mut(slot_id.trim()) { e.pinned = pinned; } }
    #[inline] pub fn metrics(&self) -> ResidencyMetrics { self.metrics }
    #[inline] pub fn handle(&self, slot_id: &str) -> Option<&AssetSlotHandle> { self.slots.get(slot_id.trim()).map(|e| &e.handle) }
    #[inline] pub fn slot_skeletal_time(&self, slot_id: &str) -> Option<f64> { self.slots.get(slot_id.trim()).map(|e| e.skeletal_time_s) }
    #[inline] pub fn slot_instances(&self, slot_id: &str) -> Option<&[SlotTransform]> { self.slots.get(slot_id.trim()).map(|e| e.instances.as_slice()) }
    #[inline] pub fn slot_mesh(&self, slot_id: &str) -> Option<&SlotMeshData> { self.slots.get(slot_id.trim()).map(|e| &e.mesh) }
    #[inline] pub fn slot_skl2_actor(&self, slot_id: &str) -> Option<&skl2_runtime::Skl2RuntimeActor> { self.slots.get(slot_id.trim()).and_then(|e| e.skl2_actor.as_ref()) }
    #[inline] pub fn slot_skl1_rig(&self, slot_id: &str) -> Option<&Skl1DecodedRig> { self.slots.get(slot_id.trim()).and_then(|e| e.skl1_rig.as_ref()) }
    pub fn slot_ids(&self) -> Vec<String> { self.slots.keys().cloned().collect() }
    pub fn dirty_slot_ids(&self) -> Vec<String> { self.slots.iter().filter(|(_, e)| e.mesh_dirty).map(|(k, _)| k.clone()).collect() }
    pub fn instance_dirty_slot_ids(&self) -> Vec<String> { self.slots.iter().filter(|(_, e)| !e.mesh_dirty && e.instances_dirty).map(|(k, _)| k.clone()).collect() }
    pub fn slot_instances_explicit(&self, slot_id: &str) -> bool { self.slots.get(slot_id.trim()).is_some_and(|e| e.instances_explicit) }
    pub fn mark_instances_clean(&mut self, slot_id: &str) { if let Some(e) = self.slots.get_mut(slot_id.trim()) { e.instances_dirty = false; } }
    pub fn mark_clean(&mut self, slot_id: &str) { if let Some(e) = self.slots.get_mut(slot_id.trim()) { e.mesh_dirty = false; e.instances_dirty = false; } }
}
