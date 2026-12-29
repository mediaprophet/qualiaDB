// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Static vs. dynamic split CSM shadow caching and texel-snapped cascade staggering (`R1-C`).
//!
//! Static casters (terrain, buildings, static slab instances, and non-deforming meshes) render
//! into cached depth layers invalidated only on sun-angle hysteresis (`> Δθ`), static scene/chunk
//! residency generation changes, resolution/split changes, or frustum anchor shifts. Dynamic
//! casters (wind-deformed cohorts, skinned rigs, moving joints) mark only the dynamic layer and
//! composite over the cached static depth via hardware `copy_texture_to_texture` + `LoadOp::Load`.

pub mod index_format;
pub mod types;

pub(in crate::render::gpu) use index_format::CompactIndexSidecar;
#[allow(unused_imports)]
pub use types::{
    CascadeCachePlan, FrameShadowPlan, ShadowCacheTelemetry, ShadowFrameInputs,
    SplitShadowCacheConfig, CASCADE_STAGGER_CADENCE, DEFAULT_SUN_ANGLE_HYSTERESIS_RAD,
    DEFAULT_SUN_JUMP_FORCE_RAD, DEFAULT_TELEPORT_DISTANCE_M,
};

use crate::render::gpu::shadows::{sun_angle_delta_rad, CSM_4_CASCADE_COUNT};

/// Stateful controller tracking static cache validity, dynamic invalidation, and stagger cadence.
pub struct SplitShadowCacheState {
    config: SplitShadowCacheConfig,
    static_dirty: [bool; CSM_4_CASCADE_COUNT],
    static_valid: [bool; CSM_4_CASCADE_COUNT],
    dynamic_dirty: bool,
    dynamic_casters_active: bool,
    prev_mesh_dynamic: bool,
    cached_sun_dir: Option<[f32; 3]>,
    cached_resolution: u32,
    cached_active_cascades: usize,
    cached_splits: [f32; CSM_4_CASCADE_COUNT],
    cached_anchor: Option<[f32; 3]>,
    cached_cascade_vps: [[[f32; 4]; 4]; CSM_4_CASCADE_COUNT],
    static_scene_gen: u64,
    last_terrain_gen: u64,
    last_slab_gen: u64,
    last_mesh_gen: u64,
    last_instance_count: usize,
    last_cohort_gen: u64,
    last_model_motor_bits: Option<[u64; 8]>,
    frame_index: u64,
    static_cache_hits: u64,
    static_cache_misses: u64,
    dynamic_updates: u64,
    cascades_skipped_stagger: u64,
    forced_refreshes: u64,
}

impl Default for SplitShadowCacheState {
    fn default() -> Self {
        Self::new(SplitShadowCacheConfig::default())
    }
}

impl SplitShadowCacheState {
    pub fn new(config: SplitShadowCacheConfig) -> Self {
        Self {
            config,
            static_dirty: [true; CSM_4_CASCADE_COUNT],
            static_valid: [false; CSM_4_CASCADE_COUNT],
            dynamic_dirty: false,
            dynamic_casters_active: false,
            prev_mesh_dynamic: false,
            cached_sun_dir: None,
            cached_resolution: 0,
            cached_active_cascades: 0,
            cached_splits: [0.0; CSM_4_CASCADE_COUNT],
            cached_anchor: None,
            cached_cascade_vps: [[[0.0; 4]; 4]; CSM_4_CASCADE_COUNT],
            static_scene_gen: 0,
            last_terrain_gen: 0,
            last_slab_gen: 0,
            last_mesh_gen: 0,
            last_instance_count: 0,
            last_cohort_gen: 0,
            last_model_motor_bits: None,
            frame_index: 0,
            static_cache_hits: 0,
            static_cache_misses: 0,
            dynamic_updates: 0,
            cascades_skipped_stagger: 0,
            forced_refreshes: 0,
        }
    }

    pub fn config(&self) -> SplitShadowCacheConfig {
        self.config
    }

    pub fn static_scene_gen(&self) -> u64 {
        self.static_scene_gen
    }

    /// Invalidates all static shadow layers (terrain, buildings, static slab, or static mesh change).
    pub fn mark_static_scene_changed(&mut self) {
        self.static_scene_gen = self.static_scene_gen.wrapping_add(1);
        self.static_dirty = [true; CSM_4_CASCADE_COUNT];
        self.static_valid = [false; CSM_4_CASCADE_COUNT];
    }

    /// Invalidates static shadow layers due to cascade count, resolution, or split change.
    pub fn mark_resolution_or_splits_changed(&mut self) {
        self.static_dirty = [true; CSM_4_CASCADE_COUNT];
        self.static_valid = [false; CSM_4_CASCADE_COUNT];
    }

    /// Marks only the dynamic shadow layer dirty (wind cohorts, skeletal skinning, moving props).
    /// Strictly preserves `static_dirty` and `static_valid` so static casters stay cached.
    pub fn mark_dynamic_dirty(&mut self) {
        self.dynamic_dirty = true;
        self.dynamic_casters_active = true;
    }

    pub fn set_dynamic_casters_active(&mut self, active: bool) {
        if active != self.prev_mesh_dynamic {
            // Re-bake static layer once when an actor enters or leaves the dynamic layer so no
            // stale rest-pose silhouette remains in the cached static depth map.
            self.static_dirty = [true; CSM_4_CASCADE_COUNT];
            self.static_valid = [false; CSM_4_CASCADE_COUNT];
            self.prev_mesh_dynamic = active;
        }
        self.dynamic_casters_active = active;
    }

    /// Tracks scene residency generations and dynamic deformation counters without relying on a
    /// single global `shadow_map_dirty` flag.
    pub fn observe_scene_state(
        &mut self,
        terrain_gen: u64,
        slab_gen: u64,
        mesh_gen: u64,
        instance_count: usize,
        cohort_gen: u64,
        model_motor_bits: [u64; 8],
        mesh_is_dynamic: bool,
    ) {
        if terrain_gen != self.last_terrain_gen
            || slab_gen != self.last_slab_gen
            || mesh_gen != self.last_mesh_gen
            || instance_count != self.last_instance_count
        {
            self.last_terrain_gen = terrain_gen;
            self.last_slab_gen = slab_gen;
            self.last_mesh_gen = mesh_gen;
            self.last_instance_count = instance_count;
            self.mark_static_scene_changed();
        }
        if cohort_gen != self.last_cohort_gen {
            self.last_cohort_gen = cohort_gen;
            self.mark_dynamic_dirty();
        }
        match self.last_model_motor_bits {
            Some(prev) if prev != model_motor_bits => {
                self.last_model_motor_bits = Some(model_motor_bits);
                self.mark_dynamic_dirty();
            }
            None => {
                self.last_model_motor_bits = Some(model_motor_bits);
            }
            _ => {}
        }
        self.set_dynamic_casters_active(mesh_is_dynamic);
    }

    /// Forces an immediate full refresh of all cascades, bypassing stagger cadence.
    pub fn force_full_refresh(&mut self) {
        self.static_dirty = [true; CSM_4_CASCADE_COUNT];
        self.static_valid = [false; CSM_4_CASCADE_COUNT];
        self.dynamic_dirty = true;
        self.cached_sun_dir = None;
        self.cached_anchor = None;
    }

    pub fn any_static_dirty(&self) -> bool {
        self.static_dirty.iter().any(|&d| d)
    }

    pub fn is_dirty_compat(&self) -> bool {
        self.any_static_dirty() || self.dynamic_dirty
    }

    /// Plans static rebuilds, hardware static->active copies, dynamic redraws, and stagger skips.
    pub fn plan_frame(&mut self, input: &ShadowFrameInputs) -> FrameShadowPlan {
        let active = input.active_cascades.clamp(1, CSM_4_CASCADE_COUNT);
        let inputs_valid = input.sun_dir.iter().all(|v| v.is_finite())
            && input.camera_anchor.iter().all(|v| v.is_finite())
            && input.splits.iter().all(|v| v.is_finite())
            && input.light_vps.iter().flatten().flatten().all(|v| v.is_finite());

        let mut plan = FrameShadowPlan::default();
        if !inputs_valid {
            plan.forced_refresh = true;
            plan.scene_invalidated_static = true;
            self.static_dirty = [true; CSM_4_CASCADE_COUNT];
            self.static_valid = [false; CSM_4_CASCADE_COUNT];
            self.forced_refreshes = self.forced_refreshes.saturating_add(1);
            for (c, slot) in plan.cascades[..active].iter_mut().enumerate() {
                slot.rebuild_static = true;
                slot.composite_static_copy = input.static_copy_supported;
                slot.render_dynamic = self.dynamic_casters_active || self.dynamic_dirty;
                self.static_cache_misses = self.static_cache_misses.saturating_add(1);
                self.cached_cascade_vps[c] = input.light_vps[c];
            }
            if plan.any_dynamic_render() {
                self.dynamic_updates = self.dynamic_updates.saturating_add(1);
            }
            self.frame_index = self.frame_index.wrapping_add(1);
            return plan;
        }

        let sun_jump_force = self.config.sun_jump_force_rad.max(0.0);
        let sun_hyst = self.config.sun_angle_hysteresis_rad.max(0.0);
        let mut sun_angle = 0.0_f32;
        if let Some(prev_sun) = self.cached_sun_dir {
            sun_angle = sun_direction_angle_rad(prev_sun, input.sun_dir);
            if sun_angle > sun_jump_force {
                plan.forced_refresh = true;
                plan.sun_invalidated_static = true;
            } else if sun_angle > sun_hyst {
                plan.sun_invalidated_static = true;
            }
        } else {
            plan.forced_refresh = true;
            plan.sun_invalidated_static = true;
        }

        if self.cached_resolution != input.resolution
            || self.cached_active_cascades != active
            || self.cached_splits != input.splits
        {
            plan.scene_invalidated_static = true;
            plan.forced_refresh = true;
        }

        let anchor_moved = if let Some(prev_anchor) = self.cached_anchor {
            let dist = vec3_dist(prev_anchor, input.camera_anchor);
            if dist > self.config.teleport_distance_m.max(0.0) {
                plan.forced_refresh = true;
                plan.anchor_invalidated_static = true;
                true
            } else {
                dist > 1.0e-4
            }
        } else {
            plan.forced_refresh = true;
            plan.anchor_invalidated_static = true;
            true
        };

        if plan.sun_invalidated_static || plan.scene_invalidated_static {
            self.static_dirty[..active].fill(true);
            if plan.forced_refresh {
                self.static_valid[..active].fill(false);
            }
        }

        let has_uninitialized = self.static_valid[..active].iter().any(|&v| !v);
        if has_uninitialized {
            plan.forced_refresh = true;
        }
        if plan.forced_refresh {
            self.forced_refreshes = self.forced_refreshes.saturating_add(1);
        }

        let need_dynamic = self.dynamic_casters_active || self.dynamic_dirty;
        let frame_idx = self.frame_index;
        let mut any_static_rebuilt = false;

        for c in 0..active {
            let cadence = self.config.cascade_cadence[c].max(1);
            let on_cadence = frame_idx % cadence == 0;
            let vp_shifted = self.cached_cascade_vps[c] != input.light_vps[c];
            let clip_shifted = anchor_moved
                && frustum_clip_translation_shifted(&self.cached_cascade_vps[c], &input.light_vps[c]);
            if clip_shifted {
                self.static_dirty[c] = true;
                plan.anchor_invalidated_static = true;
            } else if vp_shifted && self.static_valid[c] {
                self.static_dirty[c] = true;
            }
            let force_this = plan.forced_refresh || !self.static_valid[c];
            let want_static = self.static_dirty[c];

            if force_this {
                plan.cascades[c].rebuild_static = true;
                plan.cascades[c].composite_static_copy = input.static_copy_supported;
                plan.cascades[c].render_dynamic = need_dynamic;
                self.static_cache_misses = self.static_cache_misses.saturating_add(1);
                self.cached_cascade_vps[c] = input.light_vps[c];
                any_static_rebuilt = true;
                continue;
            }

            if want_static {
                if on_cadence {
                    plan.cascades[c].rebuild_static = true;
                    plan.cascades[c].composite_static_copy = input.static_copy_supported;
                    plan.cascades[c].render_dynamic = need_dynamic;
                    self.static_cache_misses = self.static_cache_misses.saturating_add(1);
                    self.cached_cascade_vps[c] = input.light_vps[c];
                    any_static_rebuilt = true;
                } else {
                    // Never composite a stale static depth layer or render dynamic casters under a
                    // shifted VP onto an un-rebuilt staggered cascade.
                    plan.cascades[c].skipped_stagger = true;
                    self.cascades_skipped_stagger = self.cascades_skipped_stagger.saturating_add(1);
                    self.static_cache_hits = self.static_cache_hits.saturating_add(1);
                }
                continue;
            }

            // Static layer is valid and clean (and cached VP matches input VP) -> cache hit!
            self.static_cache_hits = self.static_cache_hits.saturating_add(1);
            if need_dynamic {
                if on_cadence || !anchor_moved {
                    plan.cascades[c].composite_static_copy = input.static_copy_supported;
                    plan.cascades[c].render_dynamic = true;
                } else {
                    plan.cascades[c].skipped_stagger = true;
                    self.cascades_skipped_stagger = self.cascades_skipped_stagger.saturating_add(1);
                }
            }
        }

        if plan.any_dynamic_render() {
            self.dynamic_updates = self.dynamic_updates.saturating_add(1);
        }
        // Only latch a new sun anchor once hysteresis is actually crossed so slow drift accumulates.
        if plan.sun_invalidated_static || plan.forced_refresh || self.cached_sun_dir.is_none() {
            let _ = sun_angle;
            self.cached_sun_dir = Some(input.sun_dir);
        }
        if any_static_rebuilt || self.cached_anchor.is_none() || plan.forced_refresh {
            self.cached_anchor = Some(input.camera_anchor);
            self.cached_resolution = input.resolution;
            self.cached_active_cascades = active;
            self.cached_splits = input.splits;
        }
        self.frame_index = self.frame_index.wrapping_add(1);
        plan
    }

    /// Commits a recorded plan: marks rebuilt static layers clean/valid and clears `dynamic_dirty`.
    pub fn commit_plan(&mut self, plan: &FrameShadowPlan) {
        for (c, slot) in plan.cascades.iter().enumerate() {
            if slot.rebuild_static {
                self.static_dirty[c] = false;
                self.static_valid[c] = true;
            }
        }
        if plan.any_dynamic_render() {
            self.dynamic_dirty = false;
        }
    }

    pub fn telemetry(&self, static_cache_copy_supported: bool) -> ShadowCacheTelemetry {
        let mut static_dirty_mask = 0u8;
        for (i, &dirty) in self.static_dirty.iter().enumerate() {
            if dirty {
                static_dirty_mask |= 1u8 << i;
            }
        }
        ShadowCacheTelemetry {
            frame_index: self.frame_index,
            static_cache_hits: self.static_cache_hits,
            static_cache_misses: self.static_cache_misses,
            dynamic_updates: self.dynamic_updates,
            cascades_skipped_stagger: self.cascades_skipped_stagger,
            forced_refreshes: self.forced_refreshes,
            static_dirty_mask,
            dynamic_dirty: self.dynamic_dirty,
            dynamic_casters_active: self.dynamic_casters_active,
            static_cache_copy_supported,
        }
    }
}

/// Re-exported canonical sun angle delta helper from `shadow_math.rs`.
#[inline]
pub fn sun_direction_angle_rad(a: [f32; 3], b: [f32; 3]) -> f32 {
    sun_angle_delta_rad(a, b)
}

#[inline]
fn vec3_dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

#[inline]
fn frustum_clip_translation_shifted(prev: &[[f32; 4]; 4], next: &[[f32; 4]; 4]) -> bool {
    const EPS: f32 = 1.0e-4;
    (prev[3][0] - next[3][0]).abs() > EPS
        || (prev[3][1] - next[3][1]).abs() > EPS
        || (prev[3][2] - next[3][2]).abs() > EPS
}

#[cfg(test)]
mod tests;
