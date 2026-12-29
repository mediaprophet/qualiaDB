// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Configuration, frame execution plan, and telemetry types for split CSM shadow caching (`R1-C`).

use crate::render::gpu::shadows::CSM_4_CASCADE_COUNT;

/// Default angular hysteresis threshold before sun rotation invalidates static shadows (`0.25°`).
pub const DEFAULT_SUN_ANGLE_HYSTERESIS_RAD: f32 = 0.25_f32 * core::f32::consts::PI / 180.0;

/// Sun jump threshold that bypasses stagger cadence and refreshes all cascades (`2.0°`).
pub const DEFAULT_SUN_JUMP_FORCE_RAD: f32 = 2.0_f32 * core::f32::consts::PI / 180.0;

/// Camera displacement threshold treated as a teleport (forces immediate refresh of all cascades).
pub const DEFAULT_TELEPORT_DISTANCE_M: f32 = 25.0;

/// Per-cascade steady-state update cadences: `C0=1`, `C1=2`, `C2=4`, `C3=8`.
pub const CASCADE_STAGGER_CADENCE: [u64; CSM_4_CASCADE_COUNT] = [1, 2, 4, 8];

/// Configurable policy governing static/dynamic shadow invalidation and cascade staggering.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitShadowCacheConfig {
    pub sun_angle_hysteresis_rad: f32,
    pub sun_jump_force_rad: f32,
    pub teleport_distance_m: f32,
    pub cascade_cadence: [u64; CSM_4_CASCADE_COUNT],
}

impl Default for SplitShadowCacheConfig {
    fn default() -> Self {
        Self {
            sun_angle_hysteresis_rad: DEFAULT_SUN_ANGLE_HYSTERESIS_RAD,
            sun_jump_force_rad: DEFAULT_SUN_JUMP_FORCE_RAD,
            teleport_distance_m: DEFAULT_TELEPORT_DISTANCE_M,
            cascade_cadence: CASCADE_STAGGER_CADENCE,
        }
    }
}

/// Execution plan for a single shadow cascade layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CascadeCachePlan {
    /// Re-render static casters into the static cache layer (`LoadOp::Clear(1.0)`).
    pub rebuild_static: bool,
    /// Copy cached static depth layer into the active sampled shadow texture.
    pub composite_static_copy: bool,
    /// Render dynamic casters on top of the active shadow layer (`LoadOp::Load` when copied).
    pub render_dynamic: bool,
    /// Cascade update was deferred this frame due to steady-state stagger cadence.
    pub skipped_stagger: bool,
}

impl CascadeCachePlan {
    #[inline]
    pub const fn needs_any_work(&self) -> bool {
        self.rebuild_static || self.composite_static_copy || self.render_dynamic
    }
}

/// Full frame execution plan across all 4 CSM cascades.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameShadowPlan {
    pub cascades: [CascadeCachePlan; CSM_4_CASCADE_COUNT],
    pub forced_refresh: bool,
    pub sun_invalidated_static: bool,
    pub scene_invalidated_static: bool,
    pub anchor_invalidated_static: bool,
}

impl FrameShadowPlan {
    pub fn any_static_rebuild(&self) -> bool {
        self.cascades.iter().any(|c| c.rebuild_static)
    }

    pub fn any_dynamic_render(&self) -> bool {
        self.cascades.iter().any(|c| c.render_dynamic)
    }

    pub fn any_work(&self) -> bool {
        self.cascades.iter().any(CascadeCachePlan::needs_any_work)
    }
}

/// Live telemetry counters proving static shadow caching and stagger effectiveness.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShadowCacheTelemetry {
    pub frame_index: u64,
    pub static_cache_hits: u64,
    pub static_cache_misses: u64,
    pub dynamic_updates: u64,
    pub cascades_skipped_stagger: u64,
    pub forced_refreshes: u64,
    pub static_dirty_mask: u8,
    pub dynamic_dirty: bool,
    pub dynamic_casters_active: bool,
    pub static_cache_copy_supported: bool,
}

impl ShadowCacheTelemetry {
    pub fn hit_rate(&self) -> f64 {
        let total = self.static_cache_hits.saturating_add(self.static_cache_misses);
        if total == 0 {
            0.0
        } else {
            self.static_cache_hits as f64 / total as f64
        }
    }
}

/// Inputs describing the current frame's lighting, frustum, and scene generation.
#[derive(Clone, Copy, Debug)]
pub struct ShadowFrameInputs {
    pub sun_dir: [f32; 3],
    pub resolution: u32,
    pub active_cascades: usize,
    pub splits: [f32; CSM_4_CASCADE_COUNT],
    pub camera_anchor: [f32; 3],
    pub light_vps: [[[f32; 4]; 4]; CSM_4_CASCADE_COUNT],
    pub static_copy_supported: bool,
}
