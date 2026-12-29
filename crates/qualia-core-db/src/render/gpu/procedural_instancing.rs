// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Generalized 2-stage GPU procedural instancing contracts matching
//! `etalon-render/src/shaders/procedural_scatter.wgsl` bit-for-bit, with
//! unoverridable `Anvil H0..H6` caps and deterministic WebGL2 CPU chunk cache.

use bytemuck::{Pod, Zeroable};
use std::collections::BTreeMap;

pub const MAX_SCATTER_LAYERS: usize = 32;
pub const MAX_RECURSION_DEPTH: u8 = 2;
pub const DECISION5_MIN_COLLIDABLE_SPACING_M: f32 = 1.5;
pub const ANVIL_H0_MAX_INSTANCES: u32 = 8_000;
pub const ANVIL_H1_MAX_INSTANCES: u32 = 32_000;
pub const ANVIL_H2_MAX_INSTANCES: u32 = 64_000;
pub const ANVIL_H3_MAX_INSTANCES: u32 = 256_000;
pub const ANVIL_H4_MAX_INSTANCES: u32 = 1_000_000;
pub const ANVIL_H5_MAX_INSTANCES: u32 = 4_000_000;
pub const ANVIL_H6_MAX_INSTANCES: u32 = 4_000_000;
pub const INSTANCE_FLAG_SHADOW_CASTER: u32 = 1 << 0;
pub const INSTANCE_FLAG_GI_PARTICIPATION: u32 = 1 << 1;
pub const INSTANCE_FLAG_COLLIDABLE: u32 = 1 << 2;
pub const INSTANCE_FLAG_PERSISTENT_LANDMARK: u32 = 1 << 3;
pub const INSTANCE_FLAG_STREAM_HOLO: u32 = 1 << 4;
pub const INSTANCE_FLAG_STREAM_IMPOSTOR: u32 = 1 << 5;
pub const INSTANCE_FLAG_DEPTH_SHIFT: u32 = 8;
pub const MASK_FLAG_VALID: u32 = 1 << 0;
pub const XXH_PRIME32_1: u32 = 0x9E37_79B1;
pub const XXH_PRIME32_2: u32 = 0x85EB_CA77;
pub const XXH_PRIME32_3: u32 = 0xC2B2_AE3D;
pub const XXH_PRIME32_4: u32 = 0x27D4_EB2F;
pub const XXH_PRIME32_5: u32 = 0x1656_67B1;
pub const SCATTER_CANONICAL_SEED: u32 = 0x6A09_E667;
const PCG32_MULT: u32 = 747_796_405;
const PCG32_OUT_MULT: u32 = 277_803_737;
const INV_2_POW_24: f32 = 1.0 / 16_777_216.0;
const TWO_PI: f32 = core::f32::consts::TAU;

/// Unoverridable Anvil hardware tier instance ceilings (`H0..H6`).
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnvilInstanceTier { H0 = 0, H1 = 1, H2 = 2, H3 = 3, H4 = 4, H5 = 5, H6 = 6 }

impl AnvilInstanceTier {
    #[inline]
    pub const fn hard_cap(self) -> u32 {
        match self {
            Self::H0 => ANVIL_H0_MAX_INSTANCES,
            Self::H1 => ANVIL_H1_MAX_INSTANCES,
            Self::H2 => ANVIL_H2_MAX_INSTANCES,
            Self::H3 => ANVIL_H3_MAX_INSTANCES,
            Self::H4 => ANVIL_H4_MAX_INSTANCES,
            Self::H5 | Self::H6 => ANVIL_H5_MAX_INSTANCES,
        }
    }

    #[inline]
    pub const fn clamp_requested(self, hmc_requested: u32) -> u32 {
        let cap = self.hard_cap();
        if hmc_requested < cap { hmc_requested } else { cap }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ScatterStreamKind { #[default] MeshMshl = 0, HoloSdf = 1, OctahedralImpostor = 2 }

impl ScatterStreamKind {
    #[inline]
    pub const fn flag_bits(self) -> u32 {
        match self {
            Self::MeshMshl => 0,
            Self::HoloSdf => INSTANCE_FLAG_STREAM_HOLO,
            Self::OctahedralImpostor => INSTANCE_FLAG_STREAM_IMPOSTOR,
        }
    }

    #[inline]
    pub const fn from_flags(flags: u32) -> Self {
        if (flags & INSTANCE_FLAG_STREAM_IMPOSTOR) != 0 { Self::OctahedralImpostor }
        else if (flags & INSTANCE_FLAG_STREAM_HOLO) != 0 { Self::HoloSdf }
        else { Self::MeshMshl }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScatterValidationError {
    LayerIdOutOfRange { layer_id: u8 }, TooManyLayers { count: usize },
    RecursionDepthExceeded { depth: u8 }, InvalidAabb, InvalidSpacing,
    InvalidCellConfig, InvalidProbability,
}

/// Exact 64-byte aligned GPU instance record mirroring `procedural_scatter.wgsl`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct ProceduralInstanceGpu {
    pub pos_yaw: [f32; 4],
    pub ids_and_packed: [u32; 4],
    pub tint_chlorophyll: [f32; 4],
    pub env_and_scale: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<ProceduralInstanceGpu>() == 64);
const _: () = assert!(core::mem::align_of::<ProceduralInstanceGpu>() == 16);

impl ProceduralInstanceGpu {
    #[inline] pub fn pick_id(&self) -> u32 { self.ids_and_packed[1] }
    #[inline] pub fn archetype_id(&self) -> u32 { self.ids_and_packed[0] }
    #[inline] pub fn flags(&self) -> u32 { self.ids_and_packed[3] & 0xFFFF }
    #[inline] pub fn stream_kind(&self) -> ScatterStreamKind { ScatterStreamKind::from_flags(self.flags()) }
    #[inline] pub fn casts_shadow(&self) -> bool { (self.flags() & INSTANCE_FLAG_SHADOW_CASTER) != 0 }
    #[inline] pub fn participates_in_gi(&self) -> bool { (self.flags() & INSTANCE_FLAG_GI_PARTICIPATION) != 0 }
    #[inline] pub fn scale(&self) -> f32 { self.env_and_scale[3] }
}

/// 48-byte shared mask sample mirroring WGSL `ScatterMaskSampleGpu`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct ScatterMaskSample {
    pub topo: [f32; 4],
    pub context: [f32; 4],
    pub soil_and_env: [u32; 4],
}

const _: () = assert!(core::mem::size_of::<ScatterMaskSample>() == 48);
const _: () = assert!(core::mem::align_of::<ScatterMaskSample>() == 16);

impl ScatterMaskSample {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        elevation_m: f32, slope_deg: f32, solar_aspect_rad: f32, curvature: f32,
        water_distance_m: f32, exclusion_sdf_m: f32, burn_scar: f32, canopy_shade: f32,
        soil_class_slga: u8, wetness_hint: f32, snow_hint: f32, cell_id: u32, valid: bool,
    ) -> Self {
        Self {
            topo: [elevation_m, slope_deg, solar_aspect_rad, curvature],
            context: [water_distance_m, exclusion_sdf_m, burn_scar, canopy_shade],
            soil_and_env: [u32::from(soil_class_slga & 31), pack_unorm16_pair(wetness_hint, snow_hint), cell_id, if valid { MASK_FLAG_VALID } else { 0 }],
        }
    }
}

/// 160-byte GPU layer rule mirroring WGSL `ScatterLayerRuleGpu`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct ScatterLayerRuleGpu {
    pub level6_aabb_min: [f32; 4], pub level6_aabb_max: [f32; 4],
    pub elev_slope_range: [f32; 4], pub aspect_curv_range: [f32; 4],
    pub water_excl_burn: [f32; 4], pub canopy_scale: [f32; 4],
    pub age_wind_prob: [f32; 4], pub base_tint_chloro: [f32; 4],
    pub ids: [u32; 4], pub dispatch: [u32; 4],
}

const _: () = assert!(core::mem::size_of::<ScatterLayerRuleGpu>() == 160);
const _: () = assert!(core::mem::align_of::<ScatterLayerRuleGpu>() == 16);

#[derive(Clone, Debug, PartialEq)]
pub struct ScatterLayerRule {
    pub layer_id: u8, pub archetype_id: u32, pub archetype_hash: u32,
    pub stream_kind: ScatterStreamKind,
    pub level6_aabb_min: [f32; 3], pub level6_aabb_max: [f32; 3],
    pub cell_size_m: f32, pub cells_per_axis: u32, pub mask_offset: u32,
    pub elev_range_m: [f32; 2], pub slope_range_deg: [f32; 2],
    pub preferred_aspect_rad: f32, pub min_aspect_cos: f32,
    pub curvature_range: [f32; 2], pub soil_mask_bits: u32,
    pub water_dist_range_m: [f32; 2], pub min_exclusion_sdf_m: f32,
    pub max_burn_scar: f32, pub canopy_shade_range: [f32; 2],
    pub scale_range: [f32; 2], pub age_range: [f32; 2],
    pub wind_stiffness: f32, pub spawn_probability: f32,
    pub base_tint_rgb: [f32; 3], pub base_chlorophyll: f32,
    pub min_spacing_m: f32, pub collidable: bool,
    pub gi_participation: bool, pub casts_shadow: bool,
    pub persistent_landmark: bool, pub recursion_depth: u8,
}

impl ScatterLayerRule {
    pub fn validate(&self) -> Result<(), ScatterValidationError> {
        if usize::from(self.layer_id) >= MAX_SCATTER_LAYERS {
            return Err(ScatterValidationError::LayerIdOutOfRange { layer_id: self.layer_id });
        }
        if self.recursion_depth > MAX_RECURSION_DEPTH {
            return Err(ScatterValidationError::RecursionDepthExceeded { depth: self.recursion_depth });
        }
        for i in 0..3 {
            if !self.level6_aabb_min[i].is_finite() || !self.level6_aabb_max[i].is_finite()
                || self.level6_aabb_min[i] > self.level6_aabb_max[i]
            { return Err(ScatterValidationError::InvalidAabb); }
        }
        if !self.min_spacing_m.is_finite() || self.min_spacing_m < 0.0
            || (self.collidable && self.min_spacing_m < DECISION5_MIN_COLLIDABLE_SPACING_M)
        { return Err(ScatterValidationError::InvalidSpacing); }
        if self.elev_range_m.iter().chain(&self.slope_range_deg).any(|v| v.is_nan()) {
            return Err(ScatterValidationError::InvalidAabb);
        }
        if !self.cell_size_m.is_finite() || self.cell_size_m <= 0.0 || self.cells_per_axis == 0 {
            return Err(ScatterValidationError::InvalidCellConfig);
        }
        if !self.spawn_probability.is_finite() || !(0.0..=1.0).contains(&self.spawn_probability) {
            return Err(ScatterValidationError::InvalidProbability);
        }
        Ok(())
    }

    pub fn flag_bits(&self) -> u32 {
        let mut f = self.stream_kind.flag_bits();
        if self.casts_shadow { f |= INSTANCE_FLAG_SHADOW_CASTER; }
        if self.gi_participation { f |= INSTANCE_FLAG_GI_PARTICIPATION; }
        if self.collidable { f |= INSTANCE_FLAG_COLLIDABLE; }
        if self.persistent_landmark { f |= INSTANCE_FLAG_PERSISTENT_LANDMARK; }
        f | (u32::from(self.recursion_depth.min(MAX_RECURSION_DEPTH)) << INSTANCE_FLAG_DEPTH_SHIFT)
    }

    pub fn to_gpu(&self) -> Result<ScatterLayerRuleGpu, ScatterValidationError> {
        self.validate()?;
        Ok(ScatterLayerRuleGpu {
            level6_aabb_min: [self.level6_aabb_min[0], self.level6_aabb_min[1], self.level6_aabb_min[2], self.cell_size_m],
            level6_aabb_max: [self.level6_aabb_max[0], self.level6_aabb_max[1], self.level6_aabb_max[2], self.min_spacing_m],
            elev_slope_range: [self.elev_range_m[0], self.elev_range_m[1], self.slope_range_deg[0], self.slope_range_deg[1]],
            aspect_curv_range: [self.preferred_aspect_rad, self.min_aspect_cos, self.curvature_range[0], self.curvature_range[1]],
            water_excl_burn: [self.water_dist_range_m[0], self.water_dist_range_m[1], self.min_exclusion_sdf_m, self.max_burn_scar],
            canopy_scale: [self.canopy_shade_range[0], self.canopy_shade_range[1], self.scale_range[0], self.scale_range[1]],
            age_wind_prob: [self.age_range[0], self.age_range[1], self.wind_stiffness, self.spawn_probability],
            base_tint_chloro: [self.base_tint_rgb[0], self.base_tint_rgb[1], self.base_tint_rgb[2], self.base_chlorophyll],
            ids: [u32::from(self.layer_id), self.archetype_id, self.archetype_hash, self.soil_mask_bits],
            dispatch: [self.flag_bits(), u32::from(self.recursion_depth.min(MAX_RECURSION_DEPTH)), self.cells_per_axis, self.mask_offset],
        })
    }
}

#[inline]
pub const fn pack_pick_id(layer_id: u8, instance_seed_id: u32) -> u32 {
    ((layer_id as u32) << 24) | (instance_seed_id & 0x00FF_FFFF)
}

#[inline]
pub const fn unpack_pick_id(packed: u32) -> (u8, u32) { ((packed >> 24) as u8, packed & 0x00FF_FFFF) }

#[inline]
fn xxh32_round(acc: u32, lane: u32) -> u32 {
    acc.wrapping_add(lane.wrapping_mul(XXH_PRIME32_2)).rotate_left(13).wrapping_mul(XXH_PRIME32_1)
}

/// Bit-exact XXHash32 over 5 quantized canonical words (matches WGSL).
#[inline]
pub fn xxhash32_seed5_with_seed(
    tile_q_x: i32, tile_q_z: i32, cell_id: u32, layer_id: u32, archetype_hash: u32, seed: u32,
) -> u32 {
    let v1 = xxh32_round(seed.wrapping_add(XXH_PRIME32_1).wrapping_add(XXH_PRIME32_2), tile_q_x as u32);
    let v2 = xxh32_round(seed.wrapping_add(XXH_PRIME32_2), tile_q_z as u32);
    let v3 = xxh32_round(seed, cell_id);
    let v4 = xxh32_round(seed.wrapping_sub(XXH_PRIME32_1), layer_id);
    let mut h = v1.rotate_left(1).wrapping_add(v2.rotate_left(7))
        .wrapping_add(v3.rotate_left(12)).wrapping_add(v4.rotate_left(18));
    h = h.wrapping_add(20).wrapping_add(archetype_hash.wrapping_mul(XXH_PRIME32_3));
    h = h.rotate_left(17).wrapping_mul(XXH_PRIME32_4);
    h ^= h >> 15; h = h.wrapping_mul(XXH_PRIME32_2);
    h ^= h >> 13; h = h.wrapping_mul(XXH_PRIME32_3);
    h ^ (h >> 16)
}

#[inline]
pub fn xxhash32_seed5(tile_q_x: i32, tile_q_z: i32, cell_id: u32, layer_id: u32, archetype_hash: u32) -> u32 {
    xxhash32_seed5_with_seed(tile_q_x, tile_q_z, cell_id, layer_id, archetype_hash, SCATTER_CANONICAL_SEED)
}

/// Bit-exact RXS-M-XS-32 PCG step matching WGSL `pcg32_next`.
#[inline]
pub fn pcg32_step(state: &mut u32, inc: u32) -> u32 {
    let old = *state;
    *state = old.wrapping_mul(PCG32_MULT).wrapping_add(inc | 1);
    let word = ((old >> ((old >> 28) + 4)) ^ old).wrapping_mul(PCG32_OUT_MULT);
    (word >> 22) ^ word
}

#[inline]
pub fn pcg32_unit_f32(state: &mut u32, inc: u32) -> f32 { ((pcg32_step(state, inc) >> 8) as f32) * INV_2_POW_24 }

#[inline]
pub fn tombstone_hash(packed_pick: u32) -> u32 {
    xxhash32_seed5_with_seed((packed_pick >> 24) as i32, 0, packed_pick & 0x00FF_FFFF, packed_pick >> 24, XXH_PRIME32_1, SCATTER_CANONICAL_SEED)
}

#[inline]
pub fn rebase_world_pos_f64_to_f32(canon_pos_f64: [f64; 3], origin_f64: [f64; 3]) -> [f32; 3] {
    [(canon_pos_f64[0] - origin_f64[0]) as f32, (canon_pos_f64[1] - origin_f64[1]) as f32, (canon_pos_f64[2] - origin_f64[2]) as f32]
}

#[inline]
fn pack_unorm16_pair(lo: f32, hi: f32) -> u32 {
    let a = (lo.clamp(0.0, 1.0) * 65535.0 + 0.5) as u32;
    let b = (hi.clamp(0.0, 1.0) * 65535.0 + 0.5) as u32;
    (a & 0xFFFF) | ((b & 0xFFFF) << 16)
}

/// Sorted WebGL2 fallback draw batch for one `(stream_kind, archetype_id)` pair.
#[derive(Clone, Debug, PartialEq)]
pub struct WebGl2ScatterBatch {
    pub stream_kind: ScatterStreamKind,
    pub archetype_id: u32,
    pub instances: Vec<ProceduralInstanceGpu>,
}

/// Deterministic CPU chunk-tile scatter cache for WebGL2 hosts without compute shaders.
pub struct WebGl2ScatterChunkCache {
    tier: AnvilInstanceTier,
    tiles: BTreeMap<(i32, i32), Vec<WebGl2ScatterBatch>>,
}

impl WebGl2ScatterChunkCache {
    pub fn new(tier: AnvilInstanceTier) -> Self { Self { tier, tiles: BTreeMap::new() } }
    pub fn tier(&self) -> AnvilInstanceTier { self.tier }
    pub fn cached_tile_count(&self) -> usize { self.tiles.len() }
    pub fn invalidate_tile(&mut self, tile_q_x: i32, tile_q_z: i32) { self.tiles.remove(&(tile_q_x, tile_q_z)); }
    pub fn clear(&mut self) { self.tiles.clear(); }

    #[allow(clippy::too_many_arguments)]
    pub fn get_or_build_tile(
        &mut self, tile_q_x: i32, tile_q_z: i32, rules: &[ScatterLayerRule],
        masks: &[ScatterMaskSample], origin_rebase_offset: [f32; 3],
        tombstones: &[u32], requested_cap: u32,
    ) -> Result<&[WebGl2ScatterBatch], ScatterValidationError> {
        if rules.len() > MAX_SCATTER_LAYERS {
            return Err(ScatterValidationError::TooManyLayers { count: rules.len() });
        }
        let key = (tile_q_x, tile_q_z);
        if !self.tiles.contains_key(&key) {
            let cap = self.tier.clamp_requested(requested_cap) as usize;
            let mut grouped: BTreeMap<(ScatterStreamKind, u32), Vec<ProceduralInstanceGpu>> = BTreeMap::new();
            let mut emitted = 0usize;
            for rule in rules {
                rule.validate()?;
                let total = rule.cells_per_axis.saturating_mul(rule.cells_per_axis);
                let inc = (u32::from(rule.layer_id) << 1) | 1;
                let margin = (0.5 * rule.min_spacing_m).min(0.49 * rule.cell_size_m);
                let span = (rule.cell_size_m - 2.0 * margin).max(0.0);
                for cell_id in 0..total {
                    if emitted >= cap { break; }
                    let Some(s) = masks.get(rule.mask_offset.saturating_add(cell_id) as usize) else { continue };
                    if (s.soil_and_env[3] & MASK_FLAG_VALID) == 0 { continue; }
                    let (elev, slope, aspect, curv) = (s.topo[0], s.topo[1], s.topo[2], s.topo[3]);
                    let (wd, excl, burn, shade) = (s.context[0], s.context[1], s.context[2], s.context[3]);
                    if (rule.soil_mask_bits & (1u32 << (s.soil_and_env[0] & 31))) == 0
                        || !(elev >= rule.elev_range_m[0] && elev <= rule.elev_range_m[1])
                        || !(slope >= rule.slope_range_deg[0] && slope <= rule.slope_range_deg[1])
                        || !((aspect - rule.preferred_aspect_rad).cos() >= rule.min_aspect_cos)
                        || !(curv >= rule.curvature_range[0] && curv <= rule.curvature_range[1])
                        || !(wd >= rule.water_dist_range_m[0] && wd <= rule.water_dist_range_m[1])
                        || !(excl >= rule.min_exclusion_sdf_m) || !(burn <= rule.max_burn_scar)
                        || !(shade >= rule.canopy_shade_range[0] && shade <= rule.canopy_shade_range[1])
                    { continue; }
                    let seed = xxhash32_seed5(tile_q_x, tile_q_z, cell_id, u32::from(rule.layer_id), rule.archetype_hash);
                    let picked = pack_pick_id(rule.layer_id, seed);
                    if tombstones.contains(&picked) { continue; }
                    let mut rng = seed;
                    if pcg32_unit_f32(&mut rng, inc) > rule.spawn_probability { continue; }
                    let (cx, cz) = (cell_id % rule.cells_per_axis, cell_id / rule.cells_per_axis);
                    let pos = [
                        (cx as f32) * rule.cell_size_m + margin + pcg32_unit_f32(&mut rng, inc) * span,
                        elev,
                        (cz as f32) * rule.cell_size_m + margin + pcg32_unit_f32(&mut rng, inc) * span,
                    ];
                    if (0..3).any(|i| !(pos[i] >= rule.level6_aabb_min[i] && pos[i] <= rule.level6_aabb_max[i])) { continue; }
                    let yaw = pcg32_unit_f32(&mut rng, inc) * TWO_PI;
                    let age = rule.age_range[0] + (rule.age_range[1] - rule.age_range[0]) * pcg32_unit_f32(&mut rng, inc);
                    let sc = (rule.scale_range[0] + (rule.scale_range[1] - rule.scale_range[0]) * pcg32_unit_f32(&mut rng, inc))
                        * (0.65 + 0.35 * age.clamp(0.0, 1.0));
                    let wp = pcg32_unit_f32(&mut rng, inc);
                    let tj = 0.88 + 0.24 * pcg32_unit_f32(&mut rng, inc);
                    let cm = burn.clamp(0.0, 1.0);
                    let wet = (((s.soil_and_env[1] & 0xFFFF) as f32) / 65535.0).max(1.0 - wd / 8.0).clamp(0.0, 1.0);
                    let snow = ((((s.soil_and_env[1] >> 16) & 0xFFFF) as f32) / 65535.0).clamp(0.0, 1.0);
                    let chloro = (rule.base_chlorophyll * (1.0 - 0.75 * cm) * (1.0 - 0.25 * shade.clamp(0.0, 1.0))).clamp(0.0, 1.0);
                    let rel = rebase_world_pos_f64_to_f32(
                        [f64::from(pos[0]), f64::from(pos[1]), f64::from(pos[2])],
                        [f64::from(origin_rebase_offset[0]), f64::from(origin_rebase_offset[1]), f64::from(origin_rebase_offset[2])],
                    );
                    let inst = ProceduralInstanceGpu {
                        pos_yaw: [rel[0], rel[1], rel[2], yaw],
                        ids_and_packed: [rule.archetype_id, picked, pack_unorm16_pair(age, rule.wind_stiffness), (rule.flag_bits() & 0xFFFF) | (pack_unorm16_pair(wp, 0.0) << 16)],
                        tint_chlorophyll: [rule.base_tint_rgb[0] * tj * (1.0 - 0.65 * cm), rule.base_tint_rgb[1] * tj * (1.0 - 0.65 * cm), rule.base_tint_rgb[2] * tj * (1.0 - 0.65 * cm), chloro],
                        env_and_scale: [wet, cm, snow, sc],
                    };
                    grouped.entry((rule.stream_kind, rule.archetype_id)).or_default().push(inst);
                    emitted += 1;
                }
            }
            let batches = grouped.into_iter().map(|((stream_kind, archetype_id), mut instances)| {
                instances.sort_by_key(|i| i.pick_id());
                WebGl2ScatterBatch { stream_kind, archetype_id, instances }
            }).collect();
            self.tiles.insert(key, batches);
        }
        Ok(self.tiles.get(&key).map(Vec::as_slice).unwrap_or(&[]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_rule() -> ScatterLayerRule {
        ScatterLayerRule {
            layer_id: 3, archetype_id: 42, archetype_hash: 0x1234_5678,
            stream_kind: ScatterStreamKind::MeshMshl,
            level6_aabb_min: [0.0, -10.0, 0.0], level6_aabb_max: [16.0, 100.0, 16.0],
            cell_size_m: 4.0, cells_per_axis: 4, mask_offset: 0,
            elev_range_m: [-5.0, 50.0], slope_range_deg: [0.0, 35.0],
            preferred_aspect_rad: 0.0, min_aspect_cos: -1.0, curvature_range: [-1.0, 1.0],
            soil_mask_bits: 0xFFFF_FFFF, water_dist_range_m: [0.0, 500.0],
            min_exclusion_sdf_m: 0.0, max_burn_scar: 0.8, canopy_shade_range: [0.0, 1.0],
            scale_range: [0.8, 1.4], age_range: [0.2, 1.0], wind_stiffness: 0.4,
            spawn_probability: 1.0, base_tint_rgb: [0.2, 0.5, 0.1], base_chlorophyll: 0.9,
            min_spacing_m: 1.5, collidable: true, gi_participation: true,
            casts_shadow: true, persistent_landmark: false, recursion_depth: 1,
        }
    }

    #[test]
    fn gpu_struct_sizes_and_alignment() {
        assert_eq!(core::mem::size_of::<ProceduralInstanceGpu>(), 64);
        assert_eq!(core::mem::align_of::<ProceduralInstanceGpu>(), 16);
        assert_eq!(core::mem::size_of::<ScatterMaskSample>(), 48);
        assert_eq!(core::mem::size_of::<ScatterLayerRuleGpu>(), 160);
    }

    #[test]
    fn anvil_h0_to_h6_hard_caps_are_unoverridable() {
        assert_eq!(AnvilInstanceTier::H0.clamp_requested(9_999_999), 8_000);
        assert_eq!(AnvilInstanceTier::H1.clamp_requested(9_999_999), 32_000);
        assert_eq!(AnvilInstanceTier::H2.clamp_requested(9_999_999), 64_000);
        assert_eq!(AnvilInstanceTier::H3.clamp_requested(9_999_999), 256_000);
        assert_eq!(AnvilInstanceTier::H4.clamp_requested(9_999_999), 1_000_000);
        assert_eq!(AnvilInstanceTier::H5.clamp_requested(9_999_999), 4_000_000);
        assert_eq!(AnvilInstanceTier::H6.clamp_requested(9_999_999), 4_000_000);
        assert_eq!(AnvilInstanceTier::H0.clamp_requested(512), 512);
    }

    #[test]
    fn pick_id_roundtrip_and_recursion_depth_guard() {
        assert_eq!(unpack_pick_id(pack_pick_id(31, 0xABCD_1234)), (31, 0x00CD_1234));
        let mut r = sample_rule();
        r.recursion_depth = MAX_RECURSION_DEPTH + 1;
        assert_eq!(r.validate(), Err(ScatterValidationError::RecursionDepthExceeded { depth: 3 }));
    }

    #[test]
    fn xxhash32_and_pcg32_determinism() {
        let h_a = xxhash32_seed5(12, -7, 5, 3, 0x1234_5678);
        assert_eq!(h_a, xxhash32_seed5(12, -7, 5, 3, 0x1234_5678));
        assert_ne!(h_a, xxhash32_seed5(13, -7, 5, 3, 0x1234_5678));
        let mut s = h_a;
        assert!((0..32).all(|_| (0.0..1.0).contains(&pcg32_unit_f32(&mut s, 7))));
    }

    #[test]
    fn webgl2_cache_sorted_and_tombstone_consistent() {
        let rule = sample_rule();
        let masks: Vec<_> = (0..16).map(|c| ScatterMaskSample::new(10.0, 5.0, 0.0, 0.0, 20.0, 5.0, 0.0, 0.2, 2, 0.1, 0.0, c, true)).collect();
        let drop_id = pack_pick_id(rule.layer_id, xxhash32_seed5(1, 2, 0, u32::from(rule.layer_id), rule.archetype_hash));
        let mut c1 = WebGl2ScatterChunkCache::new(AnvilInstanceTier::H0);
        let b1 = c1.get_or_build_tile(1, 2, &[rule.clone()], &masks, [0.0; 3], &[drop_id], 99_999).unwrap();
        assert_eq!(b1[0].instances.len(), 15);
        assert!(b1[0].instances.iter().all(|i| i.pick_id() != drop_id));
        let mut c2 = WebGl2ScatterChunkCache::new(AnvilInstanceTier::H0);
        let b2 = c2.get_or_build_tile(1, 2, &[rule], &masks, [512.0, 0.0, 1024.0], &[drop_id], 99_999).unwrap();
        assert_eq!(b2[0].instances[0].pick_id(), b1[0].instances[0].pick_id());
        assert!((b2[0].instances[0].pos_yaw[0] - (b1[0].instances[0].pos_yaw[0] - 512.0)).abs() < 1e-4);
    }

    #[test]
    fn gr3a_spacing_nan_and_f64_rebase_guards() {
        let mut r = sample_rule();
        r.collidable = true; r.min_spacing_m = 0.5;
        assert_eq!(r.validate(), Err(ScatterValidationError::InvalidSpacing));
        r.min_spacing_m = f32::NAN;
        assert_eq!(r.validate(), Err(ScatterValidationError::InvalidSpacing));
        r.collidable = false; r.min_spacing_m = 0.5;
        assert_eq!(r.validate(), Ok(()));
        let mut nr = sample_rule(); nr.slope_range_deg[0] = f32::NAN;
        assert_eq!(nr.validate(), Err(ScatterValidationError::InvalidAabb));
        nr.slope_range_deg[0] = 0.0; nr.elev_range_m[1] = f32::NAN;
        assert_eq!(nr.validate(), Err(ScatterValidationError::InvalidAabb));
        let masks = [
            ScatterMaskSample::new(f32::NAN, 5.0, 0.0, 0.0, 20.0, 5.0, 0.0, 0.2, 2, 0.1, 0.0, 0, true),
            ScatterMaskSample::new(10.0, f32::NAN, 0.0, 0.0, 20.0, 5.0, 0.0, 0.2, 2, 0.1, 0.0, 1, true),
        ];
        let mut cache = WebGl2ScatterChunkCache::new(AnvilInstanceTier::H0);
        assert!(cache.get_or_build_tile(0, 0, &[sample_rule()], &masks, [0.0; 3], &[], 99_999).unwrap().is_empty());
        let local = [1.25_f64, 3.5_f64, -2.75_f64];
        let shifted = rebase_world_pos_f64_to_f32([local[0] + 512.0, local[1] + 512.0, local[2] + 512.0], [512.0, 512.0, 512.0]);
        assert!((0..3).all(|i| (f64::from(shifted[i]) - local[i]).abs() < 1e-5));
    }
}
