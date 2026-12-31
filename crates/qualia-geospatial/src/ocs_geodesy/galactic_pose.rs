// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Split-precision [`OcsGalacticPose64`] combining `i64` coarse cells with sub-millimetre
//! `f64` local residuals across `1 cm` surface detail to `> 30 kpc` Milky Way distances.

use super::regimes::OcsCosmicRegime;
use super::{
    ecef_to_heliocentric_icrf_m, galactic_to_heliocentric_icrf_m, heliocentric_icrf_to_ecef_m,
    heliocentric_icrf_to_galactic_m, EcefCoord,
};

/// Canonical split-pose coarse cell size (`2^10 = 1024 m`, bit-exact in `f32` and `f64`).
///
/// With signed `i64` cell indices, each axis spans `+-306.08 kpc` (`+-998,320 ly`),
/// full `60 kpc` Milky Way diameter deltas fit inside `i64` without overflow, and the
/// normalized local residual `[-512 m, +512 m]` has `f64` ULP `0.11 pm` and `f32` ULP
/// `0.061 mm` (`16x` finer than `1 mm`).
pub const DEFAULT_POSE_CELL_SIZE_M: f64 = 1024.0;

const fn default_pose_cell_size_m() -> f64 {
    DEFAULT_POSE_CELL_SIZE_M
}

#[inline]
pub(super) fn valid_cell_size(cell_size_m: f64) -> f64 {
    if cell_size_m.is_finite() && cell_size_m >= 1.0 {
        cell_size_m
    } else {
        DEFAULT_POSE_CELL_SIZE_M
    }
}

/// Normalize one axis so `local_residual_m` stays within `[-cell_size_m/2, +cell_size_m/2]`,
/// carrying whole cells into `coarse_cell` without discarding residual on saturation.
#[inline]
pub(super) fn normalize_axis(cell: i64, residual_m: f64, cell_size_m: f64) -> (i64, f64) {
    let sz = valid_cell_size(cell_size_m);
    if !residual_m.is_finite() {
        return (cell, 0.0);
    }
    let q = (residual_m / sz).round();
    if !q.is_finite() || q == 0.0 {
        return (cell, residual_m);
    }
    let carry = if q >= i64::MAX as f64 {
        i64::MAX
    } else if q <= i64::MIN as f64 {
        i64::MIN
    } else {
        q as i64
    };
    let new_cell = cell.saturating_add(carry);
    let actual_carry = new_cell.saturating_sub(cell);
    let new_res = residual_m - (actual_carry as f64) * sz;
    (new_cell, if new_res.is_finite() { new_res } else { 0.0 })
}

/// Split an `f64` coordinate or displacement into `(coarse_cell, residual_m)`.
/// Note: flat `f64` inputs above `~2^52 m` (`~0.15 pc`) cannot carry sub-metre digits;
/// use [`OcsGalacticPose64::from_split`] for lossless Galactic coordinates.
#[inline]
pub fn split_f64_to_cell_residual(val: f64, cell_size_m: f64) -> (i64, f64) {
    let sz = valid_cell_size(cell_size_m);
    if !val.is_finite() {
        return (0, 0.0);
    }
    let q = (val / sz).round();
    if !q.is_finite() {
        return (0, 0.0);
    }
    let cell = if q >= i64::MAX as f64 {
        i64::MAX
    } else if q <= i64::MIN as f64 {
        i64::MIN
    } else {
        q as i64
    };
    let rem = val - (cell as f64) * sz;
    (cell, if rem.is_finite() { rem } else { 0.0 })
}

/// Authoritative hierarchical Galactic pose (`i64` coarse cell + sub-millimetre `f64` residual)
/// eliminating flat `f64` catastrophic cancellation (`32.77 km` ULP at Sgr A*, `131 km` at `100 kly`)
/// while retaining legacy `sun_galactic_offset_m` / `earth_center_icrf_m` / `local_galactic_residual_m`
/// fields for lossless ECEF <-> ICRF <-> Galactic round-trips.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OcsGalacticPose64 {
    pub sun_galactic_offset_m: [f64; 3],
    pub earth_center_icrf_m: [f64; 3],
    pub unix_time_s: f64,
    pub local_galactic_residual_m: [f64; 3],
    /// Quantized coarse cell indices along `[X, Y, Z]` in units of `cell_size_m`.
    #[serde(default)]
    pub coarse_cell: [i64; 3],
    /// Edge length (metres) of each coarse cell (`DEFAULT_POSE_CELL_SIZE_M = 1024.0`).
    #[serde(default = "default_pose_cell_size_m")]
    pub cell_size_m: f64,
    /// Sub-cell local residual (metres), normalized to `[-cell_size_m/2, +cell_size_m/2]`.
    #[serde(default)]
    pub local_residual_m: [f64; 3],
}

impl Default for OcsGalacticPose64 {
    fn default() -> Self {
        Self::zero()
    }
}

impl OcsGalacticPose64 {
    /// Zero Galactic pose at the origin with canonical `1024 m` cells (usable in `const` contexts).
    pub const fn zero() -> Self {
        Self {
            sun_galactic_offset_m: [0.0; 3],
            earth_center_icrf_m: [0.0; 3],
            unix_time_s: 0.0,
            local_galactic_residual_m: [0.0; 3],
            coarse_cell: [0; 3],
            cell_size_m: DEFAULT_POSE_CELL_SIZE_M,
            local_residual_m: [0.0; 3],
        }
    }

    /// Construct a lossless split-precision pose from `[i64; 3]` coarse cell indices and
    /// sub-millimetre `[f64; 3]` local residual using [`DEFAULT_POSE_CELL_SIZE_M`].
    pub fn from_split(coarse_cell: [i64; 3], local_residual_m: [f64; 3], unix_time_s: f64) -> Self {
        Self::from_split_with_cell_size(
            coarse_cell,
            local_residual_m,
            DEFAULT_POSE_CELL_SIZE_M,
            unix_time_s,
        )
    }

    /// Construct a lossless split-precision pose with an explicit `cell_size_m >= 1.0`.
    pub fn from_split_with_cell_size(
        coarse_cell: [i64; 3],
        local_residual_m: [f64; 3],
        cell_size_m: f64,
        unix_time_s: f64,
    ) -> Self {
        let sz = valid_cell_size(cell_size_m);
        let (cx, rx) = normalize_axis(coarse_cell[0], local_residual_m[0], sz);
        let (cy, ry) = normalize_axis(coarse_cell[1], local_residual_m[1], sz);
        let (cz, rz) = normalize_axis(coarse_cell[2], local_residual_m[2], sz);
        Self {
            sun_galactic_offset_m: [0.0; 3],
            earth_center_icrf_m: [0.0; 3],
            unix_time_s: if unix_time_s.is_finite() { unix_time_s } else { 0.0 },
            local_galactic_residual_m: [0.0; 3],
            coarse_cell: [cx, cy, cz],
            cell_size_m: sz,
            local_residual_m: [rx, ry, rz],
        }
    }

    /// Construct an exact pose for local ENU / planetary / heliocentric coordinates (`|pos| < 2^52 m`).
    pub fn from_local_enu_m(enu_m: [f64; 3], unix_time_s: f64) -> Self {
        let sz = DEFAULT_POSE_CELL_SIZE_M;
        let (cx, rx) = split_f64_to_cell_residual(enu_m[0], sz);
        let (cy, ry) = split_f64_to_cell_residual(enu_m[1], sz);
        let (cz, rz) = split_f64_to_cell_residual(enu_m[2], sz);
        Self::from_split_with_cell_size([cx, cy, cz], [rx, ry, rz], sz, unix_time_s)
    }

    /// Approximate conversion from flat `f64` Galactic metres (lossy above `~0.15 pc`).
    pub fn from_galactic_meters_approx(pos_m: [f64; 3], unix_time_s: f64) -> Self {
        let sz = DEFAULT_POSE_CELL_SIZE_M;
        let (cx, rx) = split_f64_to_cell_residual(pos_m[0], sz);
        let (cy, ry) = split_f64_to_cell_residual(pos_m[1], sz);
        let (cz, rz) = split_f64_to_cell_residual(pos_m[2], sz);
        let mut pose = Self::from_split_with_cell_size([cx, cy, cz], [rx, ry, rz], sz, unix_time_s);
        pose.sun_galactic_offset_m = pos_m;
        pose
    }

    /// Construct from ECEF + flat ICRF/Galactic offsets (backward-compatible signature).
    pub fn from_ecef(
        ecef_m: EcefCoord,
        unix_time_s: f64,
        earth_center_icrf_m: [f64; 3],
        sun_galactic_offset_m: [f64; 3],
    ) -> Self {
        let sz = DEFAULT_POSE_CELL_SIZE_M;
        let mut sun_cell = [0i64; 3];
        let mut sun_rem = [0.0f64; 3];
        for k in 0..3 {
            let (c, r) = split_f64_to_cell_residual(sun_galactic_offset_m[k], sz);
            sun_cell[k] = c;
            sun_rem[k] = r;
        }
        let mut pose = Self::from_ecef_with_split_origin(
            ecef_m,
            unix_time_s,
            earth_center_icrf_m,
            sun_cell,
            sun_rem,
        );
        pose.sun_galactic_offset_m = sun_galactic_offset_m;
        pose
    }

    /// Lossless ECEF -> Galactic pose using an exact split Solar Galactic origin.
    pub fn from_ecef_with_split_origin(
        ecef_m: EcefCoord,
        unix_time_s: f64,
        earth_center_icrf_m: [f64; 3],
        sun_galactic_cell: [i64; 3],
        sun_galactic_residual_m: [f64; 3],
    ) -> Self {
        let sz = DEFAULT_POSE_CELL_SIZE_M;
        let local_icrf = ecef_to_heliocentric_icrf_m(ecef_m, unix_time_s, [0.0; 3]);
        let local_gal = heliocentric_icrf_to_galactic_m(local_icrf, [0.0; 3]);
        let earth_gal = heliocentric_icrf_to_galactic_m(earth_center_icrf_m, [0.0; 3]);
        let mut coarse_cell = [0i64; 3];
        let mut local_residual_m = [0.0f64; 3];
        for k in 0..3 {
            let (ce, re) = split_f64_to_cell_residual(earth_gal[k], sz);
            let (cl, rl) = split_f64_to_cell_residual(local_gal[k], sz);
            let sum_cell = sun_galactic_cell[k].saturating_add(ce).saturating_add(cl);
            let sum_res = sun_galactic_residual_m[k] + re + rl;
            let (nc, nr) = normalize_axis(sum_cell, sum_res, sz);
            coarse_cell[k] = nc;
            local_residual_m[k] = nr;
        }
        let sun_approx = [
            (sun_galactic_cell[0] as f64) * sz + sun_galactic_residual_m[0],
            (sun_galactic_cell[1] as f64) * sz + sun_galactic_residual_m[1],
            (sun_galactic_cell[2] as f64) * sz + sun_galactic_residual_m[2],
        ];
        Self {
            sun_galactic_offset_m: sun_approx,
            earth_center_icrf_m,
            unix_time_s: if unix_time_s.is_finite() { unix_time_s } else { 0.0 },
            local_galactic_residual_m: local_gal,
            coarse_cell,
            cell_size_m: sz,
            local_residual_m,
        }
    }

    /// Recover Earth-local ECEF coordinates without flat Galactic cancellation (`< 1e-8 m`).
    pub fn to_ecef(&self) -> EcefCoord {
        let local_icrf = galactic_to_heliocentric_icrf_m(self.local_galactic_residual_m, [0.0; 3]);
        heliocentric_icrf_to_ecef_m(local_icrf, self.unix_time_s, [0.0; 3])
    }

    /// True if every floating-point field in this pose is finite and `cell_size_m >= 1.0`.
    pub fn is_finite(&self) -> bool {
        self.cell_size_m.is_finite()
            && self.cell_size_m >= 1.0
            && self.unix_time_s.is_finite()
            && self.local_residual_m.iter().all(|v| v.is_finite())
            && self.local_galactic_residual_m.iter().all(|v| v.is_finite())
            && self.earth_center_icrf_m.iter().all(|v| v.is_finite())
            && self.sun_galactic_offset_m.iter().all(|v| v.is_finite())
    }

    /// Re-normalize all three local residual axes into `[-cell_size_m/2, +cell_size_m/2]`.
    pub fn normalize(mut self) -> Self {
        let sz = valid_cell_size(self.cell_size_m);
        self.cell_size_m = sz;
        for k in 0..3 {
            let (nc, nr) = normalize_axis(self.coarse_cell[k], self.local_residual_m[k], sz);
            self.coarse_cell[k] = nc;
            self.local_residual_m[k] = nr;
        }
        self
    }

    /// Translate by an exact split `(delta_cell, delta_residual_m)` offset at any scale.
    pub fn translate_split(&self, delta_cell: [i64; 3], delta_residual_m: [f64; 3]) -> Self {
        let mut next = *self;
        let sz = valid_cell_size(next.cell_size_m);
        next.cell_size_m = sz;
        for k in 0..3 {
            let sum_c = next.coarse_cell[k].saturating_add(delta_cell[k]);
            let sum_r = next.local_residual_m[k] + delta_residual_m[k];
            let (nc, nr) = normalize_axis(sum_c, sum_r, sz);
            next.coarse_cell[k] = nc;
            next.local_residual_m[k] = nr;
        }
        next
    }

    /// Translate by a metre displacement vector (`|delta_m| < 2^52 m` exact sub-mm precision).
    pub fn translate_m(&self, delta_m: [f64; 3]) -> Self {
        let sz = valid_cell_size(self.cell_size_m);
        let mut dc = [0i64; 3];
        let mut dr = [0.0f64; 3];
        for k in 0..3 {
            let (c, r) = split_f64_to_cell_residual(delta_m[k], sz);
            dc[k] = c;
            dr[k] = r;
        }
        self.translate_split(dc, dr)
    }

    /// Compute normalized split displacement `(self - origin)` using `i128` intermediate cells
    /// to prevent overflow across full `60 kpc` Milky Way diameters.
    pub fn delta_from(&self, origin: &Self) -> Option<([i64; 3], [f64; 3])> {
        if !self.is_finite() || !origin.is_finite() {
            return None;
        }
        let sz = valid_cell_size(self.cell_size_m);
        if (origin.cell_size_m - sz).abs() > 1e-9 {
            return None;
        }
        let mut dc = [0i64; 3];
        let mut dr = [0.0f64; 3];
        for k in 0..3 {
            let raw_c = (self.coarse_cell[k] as i128) - (origin.coarse_cell[k] as i128);
            let raw_r = self.local_residual_m[k] - origin.local_residual_m[k];
            let q = (raw_r / sz).round();
            if !q.is_finite() {
                return None;
            }
            let carry = q as i128;
            let adj_c = raw_c + carry;
            if adj_c > i64::MAX as i128 || adj_c < i64::MIN as i128 {
                return None;
            }
            dc[k] = adj_c as i64;
            dr[k] = raw_r - (carry as f64) * sz;
        }
        Some((dc, dr))
    }

    /// Exact relative offset `(self - origin)` in `f64` metres.
    pub fn relative_to_m(&self, origin: &Self) -> [f64; 3] {
        let sz = valid_cell_size(self.cell_size_m);
        if let Some((dc, dr)) = self.delta_from(origin) {
            [
                (dc[0] as f64) * sz + dr[0],
                (dc[1] as f64) * sz + dr[1],
                (dc[2] as f64) * sz + dr[2],
            ]
        } else {
            let osz = valid_cell_size(origin.cell_size_m);
            [
                ((self.coarse_cell[0] as f64) * sz - (origin.coarse_cell[0] as f64) * osz)
                    + (self.local_residual_m[0] - origin.local_residual_m[0]),
                ((self.coarse_cell[1] as f64) * sz - (origin.coarse_cell[1] as f64) * osz)
                    + (self.local_residual_m[1] - origin.local_residual_m[1]),
                ((self.coarse_cell[2] as f64) * sz - (origin.coarse_cell[2] as f64) * osz)
                    + (self.local_residual_m[2] - origin.local_residual_m[2]),
            ]
        }
    }

    /// Subtract `origin` in split `i64 + f64` precision BEFORE narrowing to `f32` for GPU shaders.
    pub fn relative_to_f32(&self, origin: &Self) -> [f32; 3] {
        let rel = self.relative_to_m(origin);
        [rel[0] as f32, rel[1] as f32, rel[2] as f32]
    }

    /// Approximate flat `f64` world position (lossy above `~0.15 pc`; prefer split methods).
    pub fn to_world_m_approx(&self) -> [f64; 3] {
        let sz = valid_cell_size(self.cell_size_m);
        [
            (self.coarse_cell[0] as f64) * sz + self.local_residual_m[0],
            (self.coarse_cell[1] as f64) * sz + self.local_residual_m[1],
            (self.coarse_cell[2] as f64) * sz + self.local_residual_m[2],
        ]
    }

    /// Euclidean distance from Galactic origin (metres) for regime classification.
    pub fn distance_from_origin_m(&self) -> f64 {
        let p = self.to_world_m_approx();
        (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt()
    }

    /// Split-precision distance between two poses (metres), preserving sub-mm accuracy at `8.178 kpc`.
    pub fn distance_to_m(&self, other: &Self) -> f64 {
        let r = self.relative_to_m(other);
        (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt()
    }

    /// Classify the current pose into the 6-regime OCS continuum.
    pub fn regime(&self) -> OcsCosmicRegime {
        OcsCosmicRegime::from_distance_m(self.distance_from_origin_m())
    }

    /// Update a previous 6-regime classification with hysteresis based on this pose's radius.
    pub fn update_regime_with_hysteresis(
        &self,
        current: OcsCosmicRegime,
        hysteresis_ratio: f64,
    ) -> OcsCosmicRegime {
        current.update_with_hysteresis(self.distance_from_origin_m(), hysteresis_ratio)
    }

    /// Lossless split-precision linear interpolation (`t` clamped to `[0.0, 1.0]`) between two poses.
    /// Splits `i128` cell deltas into high/low limbs so midpoint interpolation at `8.178 kpc` (`2.52e20 m`)
    /// preserves exact cell parity and sub-millimetre residuals.
    pub fn lerp_split(&self, target: &Self, t: f64) -> Self {
        let u = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        if u <= 0.0 {
            return *self;
        }
        if u >= 1.0 {
            return *target;
        }
        let sz = valid_cell_size(self.cell_size_m);
        if (target.cell_size_m - sz).abs() > 1e-9 || !self.is_finite() || !target.is_finite() {
            return *self;
        }
        let mut out_cell = [0i64; 3];
        let mut out_res = [0.0f64; 3];
        for k in 0..3 {
            let dc128 = (target.coarse_cell[k] as i128) - (self.coarse_cell[k] as i128);
            let dr = target.local_residual_m[k] - self.local_residual_m[k];
            let hi = dc128 >> 30;
            let lo = dc128 - (hi << 30);
            let hi_scaled = (hi as f64) * u;
            let hi_whole = hi_scaled.round();
            let hi_frac = hi_scaled - hi_whole;
            let rem_cells = hi_frac * ((1u64 << 30) as f64) + (lo as f64) * u;
            let rem_whole = rem_cells.round();
            let rem_frac_m = (rem_cells - rem_whole) * sz + dr * u;
            let step_cells = ((hi_whole as i128) << 30) + (rem_whole as i128);
            let raw_c = ((self.coarse_cell[k] as i128) + step_cells)
                .clamp(i64::MIN as i128, i64::MAX as i128) as i64;
            let (nc, nr) = normalize_axis(raw_c, self.local_residual_m[k] + rem_frac_m, sz);
            out_cell[k] = nc;
            out_res[k] = nr;
        }
        let lerp3 = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] {
            [
                a[0] + (b[0] - a[0]) * u,
                a[1] + (b[1] - a[1]) * u,
                a[2] + (b[2] - a[2]) * u,
            ]
        };
        Self {
            sun_galactic_offset_m: lerp3(self.sun_galactic_offset_m, target.sun_galactic_offset_m),
            earth_center_icrf_m: lerp3(self.earth_center_icrf_m, target.earth_center_icrf_m),
            unix_time_s: self.unix_time_s + (target.unix_time_s - self.unix_time_s) * u,
            local_galactic_residual_m: lerp3(
                self.local_galactic_residual_m,
                target.local_galactic_residual_m,
            ),
            coarse_cell: out_cell,
            cell_size_m: sz,
            local_residual_m: out_res,
        }
    }
}
