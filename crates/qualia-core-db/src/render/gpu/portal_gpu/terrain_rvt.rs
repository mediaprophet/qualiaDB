// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Runtime Virtual Texturing (RVT) page cache, bounded DBuffer decal queue,
//! 3-stage gravity wetness classifier, and WebGPU/WebGL2 uniform parity builder.

use bytemuck::{Pod, Zeroable};
use etalon_render::terrain::{
    TerrainDecalGpu, TerrainMaterialConfig, TerrainUniformGpu, MAX_TERRAIN_DECALS,
};
use std::collections::{BTreeMap, VecDeque};

/// Bounded terrain Runtime Virtual Texture (RVT) pool configuration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RvtConfig {
    pub world_extent_m: f32,
    pub page_table_dim: u32,
    pub tile_texel_size: u32,
    pub physical_atlas_slots: u32,
    pub mip_count: u8,
    pub dirty_ring_capacity: usize,
}

impl Default for RvtConfig {
    fn default() -> Self {
        Self { world_extent_m: 1024.0, page_table_dim: 64, tile_texel_size: 128, physical_atlas_slots: 64, mip_count: 4, dirty_ring_capacity: 64 }
    }
}

impl RvtConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !self.world_extent_m.is_finite() || self.world_extent_m <= 0.0 { return Err("rvt world_extent_m must be finite and positive".into()); }
        if self.page_table_dim == 0 || !self.page_table_dim.is_power_of_two() { return Err("rvt page_table_dim must be a non-zero power of two".into()); }
        if self.tile_texel_size < 8 || !self.tile_texel_size.is_power_of_two() { return Err("rvt tile_texel_size must be a power of two >= 8".into()); }
        if self.physical_atlas_slots == 0 { return Err("rvt physical_atlas_slots must be non-zero".into()); }
        if self.mip_count == 0 || (1u32 << (self.mip_count - 1).min(30)) > self.page_table_dim { return Err("rvt mip_count invalid for page_table_dim".into()); }
        if self.dirty_ring_capacity == 0 { return Err("rvt dirty_ring_capacity must be non-zero".into()); }
        Ok(())
    }

    pub fn mip_dim(&self, mip: u8) -> Option<u32> {
        (mip < self.mip_count).then(|| (self.page_table_dim >> u32::from(mip)).max(1))
    }

    pub fn world_to_page_key(
        &self, world_x: f32, world_z: f32, origin_xz: [f32; 2], mip: u8,
    ) -> Option<RvtPageKey> {
        let dim = self.mip_dim(mip)?;
        let u = (world_x - origin_xz[0]) / self.world_extent_m;
        let v = (world_z - origin_xz[1]) / self.world_extent_m;
        if !u.is_finite() || !v.is_finite() || !(0.0..1.0).contains(&u) || !(0.0..1.0).contains(&v) {
            return None;
        }
        Some(RvtPageKey {
            tile_x: ((u * dim as f32).floor() as u32).min(dim - 1),
            tile_z: ((v * dim as f32).floor() as u32).min(dim - 1),
            mip,
        })
    }
}

/// Unique virtual page coordinate in the RVT mip pyramid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RvtPageKey {
    pub tile_x: u32,
    pub tile_z: u32,
    pub mip: u8,
}

/// Reason a virtual page was invalidated for re-baking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RvtInvalidationReason { DecalWrite, ErosionUpdate, BurnScar, Explicit }

/// Page table entry mapping a virtual page key to a physical atlas slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RvtPageTableEntry {
    pub key: RvtPageKey, pub physical_slot: u32, pub last_touched_frame: u64,
    pub last_touch_seq: u64, pub generation: u32, pub dirty: bool, pub resident: bool,
}

/// Dirty invalidation event queued in the bounded ring buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RvtDirtyEntry { pub key: RvtPageKey, pub reason: RvtInvalidationReason, pub frame: u64 }

/// Deterministic LRU RVT page cache with bounded slots and dirty invalidation ring.
#[derive(Clone, Debug)]
pub struct RvtPool {
    config: RvtConfig,
    slots: Vec<Option<RvtPageTableEntry>>,
    free_slots: Vec<u32>,
    key_to_slot: BTreeMap<RvtPageKey, u32>,
    dirty_ring: VecDeque<RvtDirtyEntry>,
    touch_seq: u64,
    evictions: u64,
    dropped_invalidations: u64,
}

impl RvtPool {
    pub fn new(config: RvtConfig) -> Result<Self, String> {
        config.validate()?;
        Ok(Self {
            slots: vec![None; config.physical_atlas_slots as usize],
            free_slots: (0..config.physical_atlas_slots).rev().collect(),
            key_to_slot: BTreeMap::new(),
            dirty_ring: VecDeque::with_capacity(config.dirty_ring_capacity),
            config, touch_seq: 0, evictions: 0, dropped_invalidations: 0,
        })
    }

    pub fn config(&self) -> RvtConfig { self.config }
    pub fn resident_count(&self) -> usize { self.key_to_slot.len() }
    pub fn free_slot_count(&self) -> usize { self.free_slots.len() }
    pub fn dirty_len(&self) -> usize { self.dirty_ring.len() }
    pub fn eviction_count(&self) -> u64 { self.evictions }
    pub fn dropped_invalidation_count(&self) -> u64 { self.dropped_invalidations }

    pub fn check_slot_invariant(&self) -> bool {
        let occupied = self.slots.iter().filter(|e| e.is_some()).count();
        occupied == self.key_to_slot.len()
            && occupied + self.free_slots.len() == self.config.physical_atlas_slots as usize
    }

    pub fn lookup(&self, key: RvtPageKey) -> Option<&RvtPageTableEntry> {
        let slot = *self.key_to_slot.get(&key)? as usize;
        self.slots.get(slot)?.as_ref()
    }

    fn validate_key(&self, key: RvtPageKey) -> Result<(), String> {
        let dim = self.config.mip_dim(key.mip)
            .ok_or_else(|| format!("rvt mip {} out of range", key.mip))?;
        if key.tile_x >= dim || key.tile_z >= dim {
            return Err(format!("rvt page ({},{},m{}) outside dim {dim}", key.tile_x, key.tile_z, key.mip));
        }
        Ok(())
    }

    fn next_seq(&mut self) -> u64 {
        self.touch_seq = self.touch_seq.wrapping_add(1);
        self.touch_seq
    }

    /// Requests residency for `key`, updating LRU recency or evicting oldest slot.
    pub fn request_page(
        &mut self, key: RvtPageKey, frame: u64,
    ) -> Result<(RvtPageTableEntry, Option<RvtPageKey>), String> {
        self.validate_key(key)?;
        let seq = self.next_seq();
        if let Some(&slot) = self.key_to_slot.get(&key) {
            let entry = self.slots[slot as usize].as_mut().expect("slot occupied");
            entry.last_touched_frame = frame;
            entry.last_touch_seq = seq;
            return Ok((*entry, None));
        }
        let (slot, evicted_key, next_gen) = if let Some(free) = self.free_slots.pop() {
            (free, None, 1u32)
        } else {
            let (lru_idx, lru_e) = self.slots.iter().enumerate()
                .filter_map(|(i, s)| s.as_ref().map(|e| (i, *e)))
                .min_by_key(|(_, e)| (e.last_touched_frame, e.last_touch_seq, e.physical_slot))
                .ok_or_else(|| "rvt pool has no slots to evict".to_string())?;
            self.key_to_slot.remove(&lru_e.key);
            self.evictions = self.evictions.wrapping_add(1);
            (lru_idx as u32, Some(lru_e.key), lru_e.generation.wrapping_add(1).max(1))
        };
        let entry = RvtPageTableEntry {
            key, physical_slot: slot, last_touched_frame: frame, last_touch_seq: seq,
            generation: next_gen, dirty: true, resident: true,
        };
        self.slots[slot as usize] = Some(entry);
        self.key_to_slot.insert(key, slot);
        Ok((entry, evicted_key))
    }

    /// Marks a resident page dirty and enqueues an invalidation in the bounded ring.
    pub fn invalidate_region(
        &mut self, key: RvtPageKey, reason: RvtInvalidationReason, frame: u64,
    ) -> Result<bool, String> {
        self.validate_key(key)?;
        let marked = self.key_to_slot.get(&key).and_then(|&slot| {
            self.slots[slot as usize].as_mut().map(|e| { e.dirty = true; true })
        }).unwrap_or(false);
        if self.dirty_ring.len() == self.config.dirty_ring_capacity {
            self.dirty_ring.pop_front();
            self.dropped_invalidations = self.dropped_invalidations.wrapping_add(1);
        }
        self.dirty_ring.push_back(RvtDirtyEntry { key, reason, frame });
        Ok(marked)
    }

    pub fn invalidate_world_bounds(
        &mut self, origin_xz: [f32; 2], min_xz: [f32; 2], max_xz: [f32; 2],
        mip: u8, reason: RvtInvalidationReason, frame: u64,
    ) -> Result<usize, String> {
        let dim = self.config.mip_dim(mip)
            .ok_or_else(|| format!("rvt mip {mip} out of range"))?;
        let inv = 1.0 / self.config.world_extent_m;
        let map = |v: f32, o: f32| (((v - o) * inv).clamp(0.0, 1.0) * dim as f32).floor().min((dim - 1) as f32) as u32;
        let (tx0, tx1) = (map(min_xz[0].min(max_xz[0]), origin_xz[0]), map(min_xz[0].max(max_xz[0]), origin_xz[0]));
        let (tz0, tz1) = (map(min_xz[1].min(max_xz[1]), origin_xz[1]), map(min_xz[1].max(max_xz[1]), origin_xz[1]));
        let mut count = 0usize;
        for tz in tz0..=tz1 {
            for tx in tx0..=tx1 {
                self.invalidate_region(RvtPageKey { tile_x: tx, tile_z: tz, mip }, reason, frame)?;
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn pop_dirty(&mut self) -> Option<RvtDirtyEntry> { self.dirty_ring.pop_front() }

    pub fn mark_clean(&mut self, key: RvtPageKey, frame: u64) -> bool {
        let Some(&slot) = self.key_to_slot.get(&key) else { return false; };
        let seq = self.next_seq();
        if let Some(entry) = self.slots[slot as usize].as_mut() {
            entry.dirty = false;
            entry.last_touched_frame = frame;
            entry.last_touch_seq = seq;
            return true;
        }
        false
    }

    pub fn clear(&mut self) {
        self.slots.fill(None);
        self.key_to_slot.clear();
        self.dirty_ring.clear();
        self.free_slots = (0..self.config.physical_atlas_slots).rev().collect();
    }
}

/// 64-byte DBuffer decal record matching `TerrainDecalGpu` and WGSL `TerrainDecal`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct DBufferDecalRecord {
    pub center_and_radius_x: [f32; 4],
    pub axis_and_radius_z: [f32; 4],
    pub color_and_opacity: [f32; 4],
    pub material_and_shape: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<DBufferDecalRecord>() == 64);
const _: () = assert!(core::mem::size_of::<DBufferDecalRecord>() == core::mem::size_of::<TerrainDecalGpu>());
const _: () = assert!(core::mem::align_of::<DBufferDecalRecord>() == 4);

impl DBufferDecalRecord {
    pub fn from_terrain_decal_gpu(d: TerrainDecalGpu) -> Self {
        Self { center_and_radius_x: d.center_and_radius_x, axis_and_radius_z: d.axis_and_radius_z, color_and_opacity: d.color_and_opacity, material_and_shape: d.material_and_shape }
    }

    pub fn to_terrain_decal_gpu(self) -> TerrainDecalGpu {
        TerrainDecalGpu { center_and_radius_x: self.center_and_radius_x, axis_and_radius_z: self.axis_and_radius_z, color_and_opacity: self.color_and_opacity, material_and_shape: self.material_and_shape }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn disk(
        center: [f32; 3], radius: f32, half_height_y: f32, albedo_rgb: [f32; 3],
        opacity: f32, target_roughness: f32, normal_flatten: f32, edge_softness: f32,
    ) -> Self {
        Self::from_terrain_decal_gpu(TerrainDecalGpu::disk(
            center, radius, half_height_y, albedo_rgb, opacity,
            target_roughness, normal_flatten, edge_softness,
        ))
    }

    pub fn center(self) -> [f32; 3] {
        [self.center_and_radius_x[0], self.center_and_radius_x[1], self.center_and_radius_x[2]]
    }

    pub fn bounding_radius(self) -> f32 {
        let (rx, rz, ry) = (self.center_and_radius_x[3], self.axis_and_radius_z[2], self.axis_and_radius_z[3]);
        (rx * rx + ry * ry + rz * rz).sqrt()
    }
}

/// Bounded frustum-culled DBuffer decal queue sorted by priority desc, distance asc.
#[derive(Clone, Debug)]
pub struct DBufferDecalQueue {
    max_visible: usize,
    entries: Vec<(DBufferDecalRecord, i32, u64)>,
    next_order: u64,
}

impl DBufferDecalQueue {
    pub fn new(max_visible: usize) -> Self {
        Self { max_visible: max_visible.min(MAX_TERRAIN_DECALS), entries: Vec::new(), next_order: 0 }
    }

    pub fn push(&mut self, record: DBufferDecalRecord, priority: i32) -> bool {
        let (c, r) = (record.center(), record.bounding_radius());
        if !c.iter().all(|v| v.is_finite()) || !r.is_finite() || r <= 0.0 {
            return false;
        }
        let ord = self.next_order;
        self.next_order = self.next_order.wrapping_add(1);
        self.entries.push((record, priority, ord));
        true
    }

    pub fn len(&self) -> usize { self.entries.len() }
    pub fn is_empty(&self) -> bool { self.entries.is_empty() }
    pub fn clear(&mut self) { self.entries.clear(); }

    pub fn select_visible(
        &self, camera_pos: [f32; 3], frustum_planes: &[[f32; 4]; 6],
    ) -> Vec<DBufferDecalRecord> {
        let mut vis: Vec<(i32, f32, u64, DBufferDecalRecord)> = self.entries.iter().filter_map(|&(rec, prio, ord)| {
            let (c, r) = (rec.center(), rec.bounding_radius());
            if frustum_planes.iter().any(|p| p[0] * c[0] + p[1] * c[1] + p[2] * c[2] + p[3] < -r) {
                return None;
            }
            let (dx, dy, dz) = (c[0] - camera_pos[0], c[1] - camera_pos[1], c[2] - camera_pos[2]);
            Some((prio, dx * dx + dy * dy + dz * dz, ord, rec))
        }).collect();
        vis.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.total_cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
        vis.into_iter().take(self.max_visible).map(|(_, _, _, r)| r).collect()
    }
}

/// 3-stage gravity wetness classification matching `terrain_surface_grad.wgsl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerrainWetnessStage { Dry = 0, CapillaryDamp = 1, FilmWet = 2, PooledPuddle = 3 }

fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub fn classify_wetness_stage(
    world_pos: [f32; 3], geo_n: [f32; 3], water_level_y: f32, wetness_amount: f32, puddle_mask: f32,
) -> TerrainWetnessStage {
    let wet = wetness_amount.clamp(0.0, 1.0);
    if wet <= 0.001 { return TerrainWetnessStage::Dry; }
    let h_above = world_pos[1] - water_level_y;
    let flatness = smoothstep(0.84, 0.985, geo_n[1].clamp(0.0, 1.0));
    let vertical_face = (1.0 - geo_n[1].abs() * 0.65).clamp(0.25, 1.0);
    let shore_band = 1.0 - smoothstep(-0.05, 0.95, h_above);
    let capillary = (shore_band.max(wet * 0.55 * vertical_face) * wet).clamp(0.0, 1.0);
    let film = (smoothstep(0.28, 0.85, shore_band.max(wet * (0.45 + 0.55 * flatness))) * wet).clamp(0.0, 1.0);
    let shore_pool = (1.0 - smoothstep(-0.02, 0.14, h_above)) * flatness * wet;
    let puddle = smoothstep(0.18, 0.62, (puddle_mask.clamp(0.0, 1.0) * flatness * wet).max(shore_pool));
    if puddle > 0.25 { TerrainWetnessStage::PooledPuddle }
    else if film > 0.25 { TerrainWetnessStage::FilmWet }
    else if capillary > 0.05 { TerrainWetnessStage::CapillaryDamp }
    else { TerrainWetnessStage::Dry }
}

/// Produces identical `TerrainUniformGpu` params for WebGPU and WebGL2 paths.
#[derive(Clone, Debug)]
pub struct TerrainSurfaceUniformParity {
    pub config: TerrainMaterialConfig,
    pub hex_tiling_enabled: bool,
    pub wetness_amount: f32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
}

impl TerrainSurfaceUniformParity {
    pub fn new(config: TerrainMaterialConfig, bounds_min: [f32; 3], bounds_max: [f32; 3]) -> Self {
        let wetness_amount = if config.wetness_enabled { 1.0 } else { 0.0 };
        Self { config, hex_tiling_enabled: true, wetness_amount, bounds_min, bounds_max }
    }

    fn build_shared(&self, decals: &[DBufferDecalRecord]) -> TerrainUniformGpu {
        let gpu_decals: Vec<TerrainDecalGpu> = decals.iter().take(MAX_TERRAIN_DECALS).map(|d| d.to_terrain_decal_gpu()).collect();
        let mut u = self.config.to_uniform(self.bounds_min, self.bounds_max, &gpu_decals);
        u.params1[3] = if self.config.wetness_enabled { self.wetness_amount.clamp(0.0, 1.0) } else { 0.0 };
        let sharp = u.params2[3].abs().clamp(1.0, 12.0);
        u.params2[3] = if self.hex_tiling_enabled { sharp } else { -sharp };
        u
    }

    pub fn build_webgpu(&self, decals: &[DBufferDecalRecord]) -> TerrainUniformGpu { self.build_shared(decals) }
    pub fn build_webgl2(&self, decals: &[DBufferDecalRecord]) -> TerrainUniformGpu { self.build_shared(decals) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_frustum() -> [[f32; 4]; 6] {
        [[1.0,0.0,0.0,100.0],[-1.0,0.0,0.0,100.0],[0.0,1.0,0.0,100.0],[0.0,-1.0,0.0,100.0],[0.0,0.0,1.0,100.0],[0.0,0.0,-1.0,100.0]]
    }

    #[test]
    fn rvt_lru_residency_eviction_and_no_slot_leak() {
        let cfg = RvtConfig { physical_atlas_slots: 3, mip_count: 3, page_table_dim: 16, ..Default::default() };
        let mut pool = RvtPool::new(cfg).expect("rvt pool");
        let (p0, p1, p2, p3) = (
            RvtPageKey { tile_x: 0, tile_z: 0, mip: 0 }, RvtPageKey { tile_x: 1, tile_z: 0, mip: 0 },
            RvtPageKey { tile_x: 2, tile_z: 0, mip: 0 }, RvtPageKey { tile_x: 3, tile_z: 0, mip: 0 },
        );
        assert!(pool.request_page(p0, 1).unwrap().1.is_none());
        assert!(pool.request_page(p1, 1).unwrap().1.is_none());
        assert!(pool.request_page(p2, 1).unwrap().1.is_none());
        assert_eq!(pool.free_slot_count(), 0);
        assert!(pool.request_page(p0, 2).unwrap().1.is_none());
        let (e3, evicted) = pool.request_page(p3, 3).unwrap();
        assert_eq!(evicted, Some(p1));
        assert!(e3.resident && e3.dirty && pool.lookup(p1).is_none() && pool.eviction_count() == 1 && pool.check_slot_invariant());
        pool.clear();
        assert!(pool.resident_count() == 0 && pool.free_slot_count() == 3 && pool.check_slot_invariant());
    }

    #[test]
    fn rvt_invalidation_ring_and_world_bounds() {
        let cfg = RvtConfig { world_extent_m: 100.0, page_table_dim: 1024, physical_atlas_slots: 8, mip_count: 4, dirty_ring_capacity: 2, ..Default::default() };
        let mut pool = RvtPool::new(cfg).expect("rvt pool");
        let k0 = cfg.world_to_page_key(1.0, 1.0, [0.0, 0.0], 0).expect("k0");
        assert!(cfg.world_to_page_key(-5.0, 1.0, [0.0, 0.0], 0).is_none());
        pool.request_page(k0, 1).unwrap();
        assert!(pool.mark_clean(k0, 2) && !pool.lookup(k0).unwrap().dirty);
        assert!(pool.invalidate_region(k0, RvtInvalidationReason::DecalWrite, 3).unwrap() && pool.lookup(k0).unwrap().dirty);
        pool.invalidate_region(RvtPageKey { tile_x: 1, tile_z: 0, mip: 0 }, RvtInvalidationReason::ErosionUpdate, 4).unwrap();
        pool.invalidate_region(RvtPageKey { tile_x: 2, tile_z: 0, mip: 0 }, RvtInvalidationReason::BurnScar, 5).unwrap();
        assert_eq!((pool.dirty_len(), pool.dropped_invalidation_count()), (2, 1));
        assert_eq!(pool.pop_dirty().unwrap().reason, RvtInvalidationReason::ErosionUpdate);
        assert_eq!(pool.pop_dirty().unwrap().reason, RvtInvalidationReason::BurnScar);
        assert!(pool.invalidate_world_bounds([0.0, 0.0], [10.0, 10.0], [10.1, 10.1], 3, RvtInvalidationReason::Explicit, 6).unwrap() >= 1);
    }

    #[test]
    fn dbuffer_decal_layout_culling_and_priority_sort() {
        assert_eq!(core::mem::size_of::<DBufferDecalRecord>(), 64);
        let mut q = DBufferDecalQueue::new(2);
        let d_far = DBufferDecalRecord::disk([0.0, 0.0, 30.0], 2.0, 1.0, [0.2; 3], 1.0, 0.5, 0.5, 0.2);
        let d_near = DBufferDecalRecord::disk([0.0, 0.0, 5.0], 2.0, 1.0, [0.3; 3], 1.0, 0.5, 0.5, 0.2);
        let d_prio = DBufferDecalRecord::disk([0.0, 0.0, 20.0], 2.0, 1.0, [0.4; 3], 1.0, 0.5, 0.5, 0.2);
        let d_out = DBufferDecalRecord::disk([500.0, 0.0, 0.0], 1.0, 1.0, [0.5; 3], 1.0, 0.5, 0.5, 0.2);
        assert!(q.push(d_far, 0) && q.push(d_near, 0) && q.push(d_prio, 10) && q.push(d_out, 99));
        let vis = q.select_visible([0.0, 0.0, 0.0], &open_frustum());
        assert_eq!(vis, vec![d_prio, d_near]);
        assert_eq!(DBufferDecalRecord::from_terrain_decal_gpu(d_prio.to_terrain_decal_gpu()), d_prio);
    }

    #[test]
    fn wetness_stages_and_uniform_parity() {
        assert_eq!(classify_wetness_stage([0.0, 5.0, 0.0], [0.0, 1.0, 0.0], 0.0, 0.0, 0.0), TerrainWetnessStage::Dry);
        assert_eq!(classify_wetness_stage([0.0, 0.7, 0.0], [0.2, 0.8, 0.0], 0.0, 0.5, 0.0), TerrainWetnessStage::CapillaryDamp);
        assert_eq!(classify_wetness_stage([0.0, 0.2, 0.0], [0.0, 1.0, 0.0], 0.0, 0.7, 0.0), TerrainWetnessStage::FilmWet);
        assert_eq!(classify_wetness_stage([0.0, 2.0, 0.0], [0.0, 1.0, 0.0], 0.0, 1.0, 0.9), TerrainWetnessStage::PooledPuddle);
        let d = DBufferDecalRecord::disk([1.0, 0.0, 2.0], 3.0, 1.0, [0.2, 0.1, 0.05], 0.8, 0.3, 0.5, 0.2);
        let mut p = TerrainSurfaceUniformParity::new(TerrainMaterialConfig::default(), [0.0; 3], [64.0, 8.0, 64.0]);
        assert_eq!(p.build_webgpu(&[d]), p.build_webgl2(&[d]));
        assert!(p.build_webgpu(&[d]).params2[3] > 0.0);
        p.hex_tiling_enabled = false;
        assert!(p.build_webgl2(&[d]).params2[3] < 0.0);
    }
}
