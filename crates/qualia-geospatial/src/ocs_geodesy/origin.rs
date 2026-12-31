// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Quantized `f64 -> f32` floating-origin rebasing and atomic full-XYZ
//! [`rebase_floating_origin_xyz`] across GPU tile buffers, instance transforms,
//! and physics colliders (`1 cm` surface to `> 30 kpc` Milky Way).

use super::galactic_pose::{normalize_axis, valid_cell_size, OcsGalacticPose64};
use super::regimes::OcsCosmicRegime;

/// Default quantized floating-origin snap grid in metres (`2^7 = 128 m`, bit-exact in `f32` and `f64`).
pub const DEFAULT_OCS_SNAP_GRID_M: f64 = 128.0;
/// Default camera distance from local anchor (metres) triggering a quantized floating-origin rebase.
pub const DEFAULT_OCS_REBASE_THRESHOLD_M: f64 = 512.0;

/// Atomic rebase delta emitted when [`OcsFloatingOrigin64`] shifts its quantized `f64` anchor.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OcsRebaseDelta64 {
    pub old_anchor_m: [f64; 3],
    pub new_anchor_m: [f64; 3],
    /// Exact anchor shift `new_anchor_m - old_anchor_m` to subtract from all resident `f32` positions.
    pub shift_m: [f64; 3],
}

/// Atomic full-XYZ rebase delta emitted by [`rebase_floating_origin_xyz`].
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OcsXyzRebaseDelta {
    pub old_origin: OcsGalacticPose64,
    pub new_origin: OcsGalacticPose64,
    /// Exact integer cell shift `new_origin.coarse_cell - old_origin.coarse_cell`.
    pub delta_cell: [i64; 3],
    /// Exact sub-cell residual shift `new_origin.local_residual_m - old_origin.local_residual_m`.
    pub delta_residual_m: [f64; 3],
    /// Total shift `(delta_cell * cell_size_m + delta_residual_m)` narrowed to `f32`
    /// for atomic subtraction from near-field GPU tile buffers, instances, and colliders.
    pub shift_local_f32: [f32; 3],
    /// Total shift in `f64` metres.
    pub shift_world_m: [f64; 3],
    /// 6-regime classification at the new origin.
    pub regime: OcsCosmicRegime,
}

/// Mutable GPU tile, instance transform, and physics collider buffers rebased atomically
/// together in one [`rebase_floating_origin_xyz`] call.
pub struct OcsXyzRebaseTargets<'a> {
    pub gpu_tile_origins_f32: &'a mut [[f32; 3]],
    pub instance_matrices_f32: &'a mut [[[f32; 4]; 4]],
    /// Optional authoritative split-precision poses matching `instance_matrices_f32.len()`.
    /// When supplied, `col[3].xyz` is recomputed directly from `pose.relative_to_f32(&new_origin)`
    /// for zero cumulative drift regardless of distance or rebase count.
    pub instance_world_poses: Option<&'a [OcsGalacticPose64]>,
    pub physics_collider_origins_f32: &'a mut [[f32; 3]],
    pub extra_positions_f32: &'a mut [[f32; 3]],
}

/// Atomically rebase `origin_pose` across ALL three axes (X, Y altitude, and Z) whenever
/// `observer_pose` exceeds `threshold_m` from `origin_pose`.
///
/// Computes exact `[i64; 3]` cell shifts and `[f32; 3]` local offset shifts and updates
/// GPU tile buffers, instance transforms, and physics colliders in the same call so
/// geometry and collision never tear apart (`< 1 mm` jitter from `1 cm` surface to `30 kpc`).
pub fn rebase_floating_origin_xyz(
    origin_pose: &mut OcsGalacticPose64,
    observer_pose: &OcsGalacticPose64,
    threshold_m: f64,
    targets: OcsXyzRebaseTargets<'_>,
) -> Option<OcsXyzRebaseDelta> {
    if !threshold_m.is_finite() || threshold_m <= 0.0 {
        return None;
    }
    if !origin_pose.is_finite() || !observer_pose.is_finite() {
        return None;
    }
    let sz = valid_cell_size(origin_pose.cell_size_m);
    if (observer_pose.cell_size_m - sz).abs() > 1e-9 {
        return None;
    }

    let obs_norm = observer_pose.normalize();
    let old_origin = origin_pose.normalize();
    let (dist_cell, dist_res) = obs_norm.delta_from(&old_origin)?;
    let dx = (dist_cell[0] as f64) * sz + dist_res[0];
    let dy = (dist_cell[1] as f64) * sz + dist_res[1];
    let dz = (dist_cell[2] as f64) * sz + dist_res[2];
    let dist_m = (dx * dx + dy * dy + dz * dz).sqrt();
    if !dist_m.is_finite() || dist_m <= threshold_m {
        return None;
    }

    // Snap across full X, Y (altitude), and Z to exact cell boundaries when threshold_m >= sz * 0.5,
    // or to an exact power-of-two sub-grid inside the cell for tighter local bubbles.
    let new_origin = if threshold_m >= sz * 0.5 {
        OcsGalacticPose64 {
            sun_galactic_offset_m: obs_norm.sun_galactic_offset_m,
            earth_center_icrf_m: obs_norm.earth_center_icrf_m,
            unix_time_s: obs_norm.unix_time_s,
            local_galactic_residual_m: obs_norm.local_galactic_residual_m,
            coarse_cell: obs_norm.coarse_cell,
            cell_size_m: sz,
            local_residual_m: [0.0; 3],
        }
    } else {
        let sub_grid = (threshold_m * 0.25).clamp(1.0, sz);
        let mut new_cell = [0i64; 3];
        let mut new_res = [0.0f64; 3];
        for k in 0..3 {
            let snapped = (obs_norm.local_residual_m[k] / sub_grid).round() * sub_grid;
            let (nc, nr) = normalize_axis(obs_norm.coarse_cell[k], snapped, sz);
            new_cell[k] = nc;
            new_res[k] = nr;
        }
        OcsGalacticPose64 {
            sun_galactic_offset_m: obs_norm.sun_galactic_offset_m,
            earth_center_icrf_m: obs_norm.earth_center_icrf_m,
            unix_time_s: obs_norm.unix_time_s,
            local_galactic_residual_m: obs_norm.local_galactic_residual_m,
            coarse_cell: new_cell,
            cell_size_m: sz,
            local_residual_m: new_res,
        }
    };

    let (norm_dc, norm_dr) = new_origin.delta_from(&old_origin)?;
    let shift_world_m = [
        (norm_dc[0] as f64) * sz + norm_dr[0],
        (norm_dc[1] as f64) * sz + norm_dr[1],
        (norm_dc[2] as f64) * sz + norm_dr[2],
    ];
    let mut delta_cell = [0i64; 3];
    for k in 0..3 {
        let diff = (new_origin.coarse_cell[k] as i128) - (old_origin.coarse_cell[k] as i128);
        if diff > i64::MAX as i128 || diff < i64::MIN as i128 {
            return None;
        }
        delta_cell[k] = diff as i64;
    }
    let delta_residual_m = [
        new_origin.local_residual_m[0] - old_origin.local_residual_m[0],
        new_origin.local_residual_m[1] - old_origin.local_residual_m[1],
        new_origin.local_residual_m[2] - old_origin.local_residual_m[2],
    ];
    if delta_cell == [0, 0, 0]
        && delta_residual_m[0].abs() < 1e-12
        && delta_residual_m[1].abs() < 1e-12
        && delta_residual_m[2].abs() < 1e-12
    {
        return None;
    }

    let shift_local_f32 = [
        shift_world_m[0] as f32,
        shift_world_m[1] as f32,
        shift_world_m[2] as f32,
    ];
    *origin_pose = new_origin;

    shift_positions_f32(targets.gpu_tile_origins_f32, shift_local_f32);
    shift_positions_f32(targets.physics_collider_origins_f32, shift_local_f32);
    shift_positions_f32(targets.extra_positions_f32, shift_local_f32);

    if let Some(world_poses) = targets.instance_world_poses {
        if world_poses.len() == targets.instance_matrices_f32.len() {
            for (pose, mat) in world_poses.iter().zip(targets.instance_matrices_f32.iter_mut()) {
                let rel = pose.relative_to_f32(&new_origin);
                mat[3][0] = rel[0];
                mat[3][1] = rel[1];
                mat[3][2] = rel[2];
            }
        } else {
            shift_matrices_f32(targets.instance_matrices_f32, shift_local_f32);
        }
    } else {
        shift_matrices_f32(targets.instance_matrices_f32, shift_local_f32);
    }

    Some(OcsXyzRebaseDelta {
        old_origin,
        new_origin,
        delta_cell,
        delta_residual_m,
        shift_local_f32,
        shift_world_m,
        regime: new_origin.regime(),
    })
}

#[inline]
fn shift_positions_f32(positions: &mut [[f32; 3]], shift: [f32; 3]) {
    for p in positions {
        p[0] -= shift[0];
        p[1] -= shift[1];
        p[2] -= shift[2];
    }
}

#[inline]
fn shift_matrices_f32(matrices: &mut [[[f32; 4]; 4]], shift: [f32; 3]) {
    for m in matrices {
        m[3][0] -= shift[0];
        m[3][1] -= shift[1];
        m[3][2] -= shift[2];
    }
}

/// True `f64 -> f32` quantized floating-origin rebaser (`REQ-EARTH-01`, `< 1 mm` precision over `> 50 km`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OcsFloatingOrigin64 {
    pub anchor_m: [f64; 3],
    pub snap_grid_m: f64,
    pub rebase_threshold_m: f64,
    pub rebase_count: u64,
}

impl Default for OcsFloatingOrigin64 {
    fn default() -> Self {
        Self::new([0.0, 0.0, 0.0])
    }
}

impl OcsFloatingOrigin64 {
    pub fn new(initial_world_m: [f64; 3]) -> Self {
        let snap = DEFAULT_OCS_SNAP_GRID_M;
        Self {
            anchor_m: Self::snap_point(initial_world_m, snap),
            snap_grid_m: snap,
            rebase_threshold_m: DEFAULT_OCS_REBASE_THRESHOLD_M,
            rebase_count: 0,
        }
    }

    #[inline]
    fn snap_point(p: [f64; 3], grid_m: f64) -> [f64; 3] {
        let g = grid_m.abs().max(1.0);
        [
            (p[0] / g).round() * g,
            (p[1] / g).round() * g,
            (p[2] / g).round() * g,
        ]
    }

    /// Rebase quantized `f64` anchor whenever observer distance from `anchor_m` exceeds `rebase_threshold_m`.
    pub fn recenter_quantized_if_needed(
        &mut self,
        observer_world_m: [f64; 3],
    ) -> Option<OcsRebaseDelta64> {
        let dx = observer_world_m[0] - self.anchor_m[0];
        let dy = observer_world_m[1] - self.anchor_m[1];
        let dz = observer_world_m[2] - self.anchor_m[2];
        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
        if !dist.is_finite() || dist <= self.rebase_threshold_m {
            return None;
        }
        let old = self.anchor_m;
        let new = Self::snap_point(observer_world_m, self.snap_grid_m);
        if new == old {
            return None;
        }
        self.anchor_m = new;
        self.rebase_count = self.rebase_count.saturating_add(1);
        Some(OcsRebaseDelta64 {
            old_anchor_m: old,
            new_anchor_m: new,
            shift_m: [new[0] - old[0], new[1] - old[1], new[2] - old[2]],
        })
    }

    /// Subtract `anchor_m` in `f64` BEFORE narrowing to `f32` for GPU rendering.
    #[inline]
    pub fn to_render_f32(&self, world_m: [f64; 3]) -> [f32; 3] {
        [
            (world_m[0] - self.anchor_m[0]) as f32,
            (world_m[1] - self.anchor_m[1]) as f32,
            (world_m[2] - self.anchor_m[2]) as f32,
        ]
    }

    /// Recover `f64` world coordinates from a render-relative `f32` offset.
    #[inline]
    pub fn from_render_f32(&self, render_rel_m: [f32; 3]) -> [f64; 3] {
        [
            self.anchor_m[0] + render_rel_m[0] as f64,
            self.anchor_m[1] + render_rel_m[1] as f64,
            self.anchor_m[2] + render_rel_m[2] as f64,
        ]
    }

    /// Atomically subtract a rebase shift from resident `f32` render-relative positions in the same frame.
    pub fn apply_rebase_to_render_positions(
        positions: &mut [[f32; 3]],
        delta: &OcsRebaseDelta64,
    ) {
        let shift = [
            delta.shift_m[0] as f32,
            delta.shift_m[1] as f32,
            delta.shift_m[2] as f32,
        ];
        shift_positions_f32(positions, shift);
    }

    /// Atomically subtract a rebase shift from near-field `f32` instance matrices (`|rel| <= 8,192 m`).
    /// For far-field entities, regenerate translations with [`Self::rebase_instance_matrices_from_world_f64`].
    pub fn apply_rebase_to_instance_matrices(
        col_major_matrices: &mut [[[f32; 4]; 4]],
        delta: &OcsRebaseDelta64,
    ) {
        let shift = [
            delta.shift_m[0] as f32,
            delta.shift_m[1] as f32,
            delta.shift_m[2] as f32,
        ];
        shift_matrices_f32(col_major_matrices, shift);
    }

    /// Recompute `col[3].xyz` directly from authoritative `f64` world poses after a rebase,
    /// guaranteeing `< 1 mm` precision within the active bubble regardless of travel distance.
    pub fn rebase_instance_matrices_from_world_f64(
        &self,
        world_origins_m: &[[f64; 3]],
        col_major_matrices: &mut [[[f32; 4]; 4]],
    ) {
        for (world, mat) in world_origins_m.iter().zip(col_major_matrices.iter_mut()) {
            let rel = self.to_render_f32(*world);
            mat[3][0] = rel[0];
            mat[3][1] = rel[1];
            mat[3][2] = rel[2];
        }
    }
}
