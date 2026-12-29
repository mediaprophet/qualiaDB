// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Incremental `O(delta)` GPU asset-slot residency store for `QualiaPortal` (`SOTA-01C`).

use std::collections::BTreeMap;

use crate::container_10d::skeletal_section::{SkeletalSection, SkeletalSectionPayload, SKL2_MAGIC};
use crate::container_10d::{
    self, header::Container10dHeader, MaterialContainerError, MaterialRecord, OpacityMode,
    SubmeshRange, TextureCoordinateContainerError,
};
use crate::render::portal_load_10d;
use crate::render::skeletal::GpuSkinMorphVertex;
use serde::{Deserialize, Serialize};

#[path = "skl2_runtime.rs"]
pub mod skl2_runtime;

pub const DEFAULT_SLOT_BUDGET_BYTES: u64 = 512 * 1024 * 1024;
pub const BYTES_PER_SLOT_INSTANCE: u64 = 40;
const MAX_SLOT_MATERIAL_RANGES: usize = 4_096;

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
    pub fn decode(self) -> Result<SlotMeshData, PortalError> {
        match self {
            Self::Mesh(mesh) => { mesh.validate()?; Ok(mesh) }
            Self::Encoded10d { mut bytes, rgba, lod_level } => decode_10d_to_slot_mesh(&mut bytes, rgba, lod_level),
        }
    }
}

fn orthonormal_tangent(n: [f32; 3]) -> [f32; 4] {
    let a = if n[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let c = [n[1] * a[2] - n[2] * a[1], n[2] * a[0] - n[0] * a[2], n[0] * a[1] - n[1] * a[0]];
    let len = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    if len > f32::EPSILON && len.is_finite() { [c[0] / len, c[1] / len, c[2] / len, 1.0] } else { [1.0, 0.0, 0.0, 1.0] }
}

pub fn decode_10d_to_slot_mesh(bytes: &mut [u8], rgba: [f32; 4], lod_level: u8) -> Result<SlotMeshData, PortalError> {
    if bytes.is_empty() { return Err(PortalError::EmptyPayload); }
    let header = Container10dHeader::parse(bytes).map_err(|e| PortalError::DecodeFailed(format!("10d header: {e:?}")))?;
    container_10d::verify_whole_file_crc32c(bytes).map_err(|e| PortalError::DecodeFailed(format!("10d crc32c: {e:?}")))?;
    let sdf = portal_load_10d::decode_sdfb_mesh(bytes).map_err(|e| PortalError::DecodeFailed(format!("10d sdfb: {e:?}")))?;
    let descs = container_10d::parse_section_table(bytes, &header).map_err(|e| PortalError::DecodeFailed(format!("10d sections: {e:?}")))?;
    let (mut mesh_opt, mut has_holo, mut surface_colors, mut skel_range) = (None, false, None, None);
    for desc in descs.iter() {
        let Some(st) = container_10d::SectionType::from_u8(desc.section_type) else { continue; };
        let (off, len) = (desc.byte_offset as usize, desc.byte_length as usize);
        if off.saturating_add(len) > bytes.len() { continue; }
        match st {
            container_10d::SectionType::QuantizedMesh if sdf.is_none() => mesh_opt = container_10d::decode_mesh_section(&bytes[off..off + len]).ok(),
            container_10d::SectionType::SurfaceReading => surface_colors = container_10d::surface_reading::decode_surface_reading(&bytes[off..off + len]),
            container_10d::SectionType::SkeletalAnimation => skel_range = Some((off, len, desc.stride, desc.element_count)),
            container_10d::SectionType::ManifoldIdentityV2 | container_10d::SectionType::ProceduralSynthesis | container_10d::SectionType::EntityOntology => has_holo = true,
            _ => {}
        }
    }
    let had_explicit = mesh_opt.is_some();
    let (mesh, sdf_ranges) = if let Some(s) = sdf { (s.mesh, Some(s.ranges)) } else {
        match mesh_opt {
            Some(m) => (m, None),
            None if has_holo => (portal_load_10d::synthesize_holographic_proxy_box_mesh([-0.5; 3], [0.5; 3]), None),
            None => return Err(PortalError::DecodeFailed("missing mesh section".into())),
        }
    };
    let vlen = mesh.positions.len();
    let indices: Vec<u32> = mesh.triangles.iter().flatten().copied().collect();
    let index_count = u32::try_from(indices.len()).map_err(|_| PortalError::DecodeFailed("index count overflow".into()))?;
    if vlen == 0 || index_count == 0 { return Err(PortalError::EmptyPayload); }

    let mut uvs = vec![[0.0f32; 2]; vlen];
    if had_explicit {
        match container_10d::read_texture_coordinate_section_into(bytes, vlen, &mut uvs) {
            Ok(_) | Err(TextureCoordinateContainerError::Missing) => {}
            Err(e) => return Err(PortalError::DecodeFailed(format!("10d uv0: {e:?}"))),
        }
    }
    let (authored_n, authored_t) = if had_explicit {
        container_10d::read_container_mesh_frames_with_limits(
            bytes, vlen, container_10d::MeshFrameDecodeLimits { max_vertices: container_10d::MAX_NORMAL_COUNT, max_payload_bytes: 64 << 20, max_decoded_bytes: 256 << 20 },
        ).map_err(|e| PortalError::DecodeFailed(format!("10d frames: {e:?}")))?.map(|f| (f.normals, f.tangents)).unwrap_or_default()
    } else { (None, None) };
    let mut normals = match authored_n {
        Some(n) if n.len() == vlen => n,
        _ => { let mut n = vec![[0.0f32; 3]; vlen]; let _ = crate::render::mesh_surface_frames::vertex_normals_into(&mesh.positions, &mesh.triangles, &mut n); n }
    };
    for n in &mut normals {
        let l2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
        if !l2.is_finite() || l2 <= f32::EPSILON { *n = [0.0, 1.0, 0.0]; }
    }
    let tangents = match authored_t {
        Some(t) if t.len() == vlen => t,
        _ => {
            let (mut frames, mut scratch) = (vec![[0.0f32; 4]; vlen], vec![[0.0f32; 6]; vlen]);
            if vlen <= 1_048_576 && crate::render::mesh_tangent_frames::tangents_from_uvs_into(&mesh.positions, &uvs, &normals, &indices, &mut frames, &mut scratch).is_ok() {
                for (t, &n) in frames.iter_mut().zip(&normals) {
                    let l2 = t[0] * t[0] + t[1] * t[1] + t[2] * t[2];
                    if !l2.is_finite() || l2 <= f32::EPSILON || (t[3].abs() - 1.0).abs() > 1e-3 { *t = orthonormal_tangent(n); }
                }
                frames
            } else { normals.iter().copied().map(orthonormal_tangent).collect() }
        }
    };
    let req_alpha = rgba[3].clamp(0.0, 1.0);
    let colors = match surface_colors {
        Some(mut sc) if sc.len() == vlen => { for c in &mut sc { c[3] = (c[3] * req_alpha).clamp(0.0, 1.0); } sc }
        _ => vec![[rgba[0], rgba[1], rgba[2], req_alpha]; vlen],
    };
    let def = MaterialRecord::legacy_default();
    let default_mats = || (vec![def], vec![SubmeshRange { first_index: 0, index_count, material_id: def.id, semantic_id: 0 }]);
    let (mut materials, submesh_ranges) = if let Some(ranges) = sdf_ranges { (vec![def], ranges) }
    else if !had_explicit { default_mats() }
    else {
        match container_10d::material_container_counts(bytes) {
            Ok((mc, rc)) if mc > 0 && rc > 0 && rc <= MAX_SLOT_MATERIAL_RANGES => {
                let mut mats = vec![def; mc];
                let mut rngs = vec![SubmeshRange { first_index: 0, index_count: 0, material_id: 0, semantic_id: 0 }; rc];
                container_10d::read_material_section_into(bytes, index_count, &mut mats, &mut rngs)
                    .map_err(|e| PortalError::DecodeFailed(format!("10d mat: {e:?}")))?;
                mats.sort_by_key(|m| m.id);
                (mats, rngs)
            }
            Err(MaterialContainerError::Missing) => default_mats(),
            _ => return Err(PortalError::DecodeFailed("invalid 10d material section".into())),
        }
    };
    if req_alpha < 0.999 {
        for m in &mut materials {
            m.opacity_mode = OpacityMode::Blend;
            if !m.multiply_vertex_color { m.base_color[3] = (m.base_color[3] * req_alpha).clamp(0.0, 1.0); }
        }
    }
    let material_ids: Vec<u64> = materials.iter().map(|m| m.id).collect();
    let (mut skin_morph, mut skl2_payload) = (vec![GpuSkinMorphVertex::static_neutral(); vlen], None);
    if let Some((off, len, stride, elem_count)) = skel_range {
        let sl = &bytes[off..off + len];
        if sl.starts_with(&SKL2_MAGIC) {
            let skl2 = SkeletalSectionPayload::from_bytes(sl).map_err(|e| PortalError::DecodeFailed(format!("10d skl2: {e:?}")))?;
            skin_morph = skl2_runtime::build_skl2_skin_morph_vertices(&skl2, &mesh.positions, &mesh.triangles, 0);
            skl2_payload = Some(skl2);
        } else if had_explicit && stride == 0 && elem_count == 0 {
            let skl1 = SkeletalSection::parse(sl, vlen).map_err(|e| PortalError::DecodeFailed(format!("10d skl1: {e:?}")))?;
            let ml = skl1.counts().joints.saturating_sub(1) as u16;
            for (vi, dst) in skin_morph.iter_mut().enumerate() {
                if let Some(sw) = skl1.skin(vi) {
                    *dst = GpuSkinMorphVertex { joints: sw.joints.map(|j| j.min(ml)), weights: sw.weights, ..GpuSkinMorphVertex::static_neutral() };
                }
            }
        }
    }
    let data = SlotMeshData { positions: mesh.positions, colors, normals, tangents, uvs, indices, material_ids, materials, submesh_ranges, skin_morph, skl2_payload, lod_level };
    data.validate()?;
    Ok(data)
}

#[derive(Debug, Clone)]
struct SlotEntry {
    handle: AssetSlotHandle, mesh: SlotMeshData, instances: Vec<SlotTransform>,
    skl2_actor: Option<skl2_runtime::Skl2RuntimeActor>, last_used_frame: u64,
    pinned: bool, skeletal_time_s: f64,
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

    fn init_slot_skl2(&mut self, id: &str, mesh: &mut SlotMeshData, existing_offset: Option<u16>) -> Result<Option<skl2_runtime::Skl2RuntimeActor>, PortalError> {
        let Some(skl2) = mesh.skl2_payload.clone() else { return Ok(None); };
        let jc = skl2.joints.len();
        if jc == 0 { return Ok(None); }
        let offset = match existing_offset {
            Some(off) if usize::from(off).saturating_add(jc) <= skl2_runtime::MAX_SKL2_GPU_PALETTE_JOINTS => off,
            _ => {
                let off = self.next_skl2_joint_cursor;
                let end = usize::from(off).saturating_add(jc);
                if end > skl2_runtime::MAX_SKL2_GPU_PALETTE_JOINTS { return Err(PortalError::GpuPaletteError(format!("SKL2 palette exceeded ({end} > 4096)"))); }
                self.next_skl2_joint_cursor = end as u16;
                off
            }
        };
        if offset > 0 {
            let max_p = (skl2_runtime::MAX_SKL2_GPU_PALETTE_JOINTS - 1) as u16;
            for sm in &mut mesh.skin_morph { for j in &mut sm.joints { *j = j.saturating_add(offset).min(max_p); } }
        }
        let actor = skl2_runtime::Skl2RuntimeActor::new(skl2, crate::q_hash(id), 0, mesh.positions.len() as u32, offset)
            .map_err(|e| PortalError::GpuPaletteError(format!("SKL2 actor init failed: {e:?}")))?;
        Ok(Some(actor))
    }

    pub fn add_asset_slot(&mut self, slot_id: &str, payload: SlotPayload) -> Result<AssetSlotHandle, PortalError> {
        let id = slot_id.trim();
        if id.is_empty() { return Err(PortalError::DecodeFailed("slot_id must be non-empty".into())); }
        self.pending_removed.retain(|r| r != id);
        if self.slots.contains_key(id) { return self.replace_slot_inner(id, payload, true); }
        let mut mesh = payload.decode()?;
        let skl2_actor = self.init_slot_skl2(id, &mut mesh, None)?;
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
        self.slots.insert(id.to_string(), SlotEntry { handle: handle.clone(), mesh, instances: Vec::new(), skl2_actor, last_used_frame: self.frame_counter, pinned: false, skeletal_time_s: 0.0, mesh_dirty: true, instances_dirty: false, instances_explicit: false });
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
        let mut mesh = payload.decode()?;
        let (old_b, inst_b, prev_off) = {
            let e = self.slots.get(id).ok_or_else(|| PortalError::SlotNotFound(id.to_string()))?;
            (e.mesh.byte_size(), (e.instances.len() as u64).saturating_mul(BYTES_PER_SLOT_INSTANCE), e.skl2_actor.as_ref().map(|a| a.gpu_joint_offset))
        };
        let skl2_actor = self.init_slot_skl2(id, &mut mesh, prev_off)?;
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

    pub fn skl2_actors(&self) -> impl Iterator<Item = &skl2_runtime::Skl2RuntimeActor> { self.slots.values().filter_map(|e| e.skl2_actor.as_ref()) }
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
    pub fn slot_ids(&self) -> Vec<String> { self.slots.keys().cloned().collect() }
    pub fn dirty_slot_ids(&self) -> Vec<String> { self.slots.iter().filter(|(_, e)| e.mesh_dirty).map(|(k, _)| k.clone()).collect() }
    pub fn instance_dirty_slot_ids(&self) -> Vec<String> { self.slots.iter().filter(|(_, e)| !e.mesh_dirty && e.instances_dirty).map(|(k, _)| k.clone()).collect() }
    pub fn slot_instances_explicit(&self, slot_id: &str) -> bool { self.slots.get(slot_id.trim()).is_some_and(|e| e.instances_explicit) }
    pub fn mark_instances_clean(&mut self, slot_id: &str) { if let Some(e) = self.slots.get_mut(slot_id.trim()) { e.instances_dirty = false; } }
    pub fn mark_clean(&mut self, slot_id: &str) { if let Some(e) = self.slots.get_mut(slot_id.trim()) { e.mesh_dirty = false; e.instances_dirty = false; } }
}
