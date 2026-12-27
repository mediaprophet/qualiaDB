// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WASM-compatible Omniversal Coordinate System (OCS v2.2.0) Earth geodesy spine
//! and quantized `f64 -> f32` floating-origin rebasing (`REQ-EARTH-01`, `SOTA-01D`).
//!
//! Unifies `GDA2020 (EPSG:7844)` / `WGS84 (EPSG:4326)` + `AHD (EPSG:5711)` orthometric
//! elevations (`AusGeoid2020` undulation) with `Local ENU` <-> `ECEF/WGS84` <->
//! `Heliocentric ICRF` <-> `Galactic` transforms and sub-millimetre floating-origin rebasing.

use crate::frame::{SRID_GDA2020, VERTICAL_DATUM_AHD};
pub use qualia_core_db::domains::geospatial::geodesy::{
    ausgeoid2020_undulation_m, earth_rotation_angle_rad, ecef_to_enu, ecef_to_geodetic_bowring,
    enu_basis, enu_to_ecef, geodetic_to_ecef, geodesic_direct, geodesic_intermediate,
    geodesic_inverse, unix_to_julian_date, EcefCoord, GeodesicDirectResult,
    GeodesicInverseResult, GeodeticCoord as Wgs84EllipsoidalCoord, WGS84_A, WGS84_B, WGS84_E2,
};

/// Default quantized floating-origin snap grid in metres ($2^7 = 128\text{ m}$, bit-exact in `f32` and `f64`).
pub const DEFAULT_OCS_SNAP_GRID_M: f64 = 128.0;
/// Default camera distance from local anchor (metres) triggering a quantized floating-origin rebase.
pub const DEFAULT_OCS_REBASE_THRESHOLD_M: f64 = 512.0;

/// Altitude threshold (metres) transitioning from `LocalEnu` to `PlanetaryWgs84`.
pub const OCS_LOCAL_TO_PLANETARY_ALT_M: f64 = 80_000.0;
/// Altitude threshold (metres) transitioning from `PlanetaryWgs84` to `HeliocentricIcrf`.
pub const OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M: f64 = 100_000_000.0;
/// Altitude threshold (metres) transitioning from `HeliocentricIcrf` to `GalacticCosmos`.
pub const OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M: f64 = 1.0e14;

/// Canonical OCS v2.2.0 nested coordinate scale regimes (`M2` -> `M1` -> `M0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum OcsScaleRegime {
    /// Local East-North-Up tangent frame (`M2` / regional `M1`, $< 80\text{ km}$ altitude).
    LocalEnu,
    /// Earth-Centred Earth-Fixed WGS84 ellipsoidal frame (`M0` planetary orbit).
    PlanetaryWgs84,
    /// Barycentric / Heliocentric ICRF J2000 frame (`M0` interplanetary).
    HeliocentricIcrf,
    /// IAU J2000 Galactic Cartesian frame (`M0` interstellar).
    GalacticCosmos,
}

impl OcsScaleRegime {
    /// Classify altitude above WGS84 ellipsoid with hysteresis (`hysteresis_ratio` in `[0.0, 0.25]`)
    /// so boundary oscillations never thrash frame handoffs.
    pub fn update_with_hysteresis(
        self,
        altitude_m: f64,
        hysteresis_ratio: f64,
    ) -> OcsScaleRegime {
        let h = hysteresis_ratio.clamp(0.0, 0.25);
        let up = 1.0 + h;
        let down = 1.0 - h;
        let alt = if altitude_m.is_finite() { altitude_m } else { 0.0 };
        match self {
            Self::LocalEnu => {
                if alt >= OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M * up {
                    Self::GalacticCosmos
                } else if alt >= OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M * up {
                    Self::HeliocentricIcrf
                } else if alt >= OCS_LOCAL_TO_PLANETARY_ALT_M * up {
                    Self::PlanetaryWgs84
                } else {
                    Self::LocalEnu
                }
            }
            Self::PlanetaryWgs84 => {
                if alt < OCS_LOCAL_TO_PLANETARY_ALT_M * down {
                    Self::LocalEnu
                } else if alt >= OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M * up {
                    Self::GalacticCosmos
                } else if alt >= OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M * up {
                    Self::HeliocentricIcrf
                } else {
                    Self::PlanetaryWgs84
                }
            }
            Self::HeliocentricIcrf => {
                if alt < OCS_LOCAL_TO_PLANETARY_ALT_M * down {
                    Self::LocalEnu
                } else if alt < OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M * down {
                    Self::PlanetaryWgs84
                } else if alt >= OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M * up {
                    Self::GalacticCosmos
                } else {
                    Self::HeliocentricIcrf
                }
            }
            Self::GalacticCosmos => {
                if alt < OCS_LOCAL_TO_PLANETARY_ALT_M * down {
                    Self::LocalEnu
                } else if alt < OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M * down {
                    Self::PlanetaryWgs84
                } else if alt < OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M * down {
                    Self::HeliocentricIcrf
                } else {
                    Self::GalacticCosmos
                }
            }
        }
    }
}

/// Single authoritative Earth place datum (`GDA2020 EPSG:7844` / `WGS84` + `AHD EPSG:5711`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OcsDatumAnchor {
    pub srid: u32,
    pub vertical_datum: u16,
    pub epoch_year: f32,
    pub lat_deg: f64,
    pub lon_deg: f64,
    pub elevation_ahd_m: f64,
    pub geoid_undulation_n_m: f64,
}

impl OcsDatumAnchor {
    /// Construct an authoritative `GDA2020 (EPSG:7844)` + `AHD (EPSG:5711)` datum anchor,
    /// evaluating `AusGeoid2020` geoid undulation $N$ automatically.
    pub fn from_gda2020_ahd(lat_deg: f64, lon_deg: f64, elevation_ahd_m: f64) -> Self {
        let n_m = ausgeoid2020_undulation_m(lat_deg, lon_deg);
        Self {
            srid: SRID_GDA2020,
            vertical_datum: VERTICAL_DATUM_AHD,
            epoch_year: 2020.0,
            lat_deg,
            lon_deg,
            elevation_ahd_m,
            geoid_undulation_n_m: n_m,
        }
    }

    /// Override geoid undulation $N$ (metres) when a surveyed local value is supplied.
    #[inline]
    pub const fn with_geoid_undulation_m(mut self, geoid_undulation_n_m: f64) -> Self {
        self.geoid_undulation_n_m = geoid_undulation_n_m;
        self
    }

    /// Ellipsoidal height $h = H_{\text{AHD}} + N_{\text{geoid}}$ above GRS80/WGS84 ellipsoid (metres).
    #[inline]
    pub fn ellipsoidal_height_m(&self) -> f64 {
        self.elevation_ahd_m + self.geoid_undulation_n_m
    }

    /// Anchor coordinate as a WGS84/GRS80 ellipsoidal coordinate.
    #[inline]
    pub fn to_ellipsoidal_coord(&self) -> Wgs84EllipsoidalCoord {
        Wgs84EllipsoidalCoord::new(self.lat_deg, self.lon_deg, self.ellipsoidal_height_m())
    }

    /// Anchor position in Earth-Centred Earth-Fixed (ECEF) metres.
    #[inline]
    pub fn anchor_ecef_m(&self) -> EcefCoord {
        geodetic_to_ecef(self.to_ellipsoidal_coord())
    }

    /// Transform local East-North-Up (`[east_m, north_m, up_m]`) offset to ECEF metres.
    #[inline]
    pub fn enu_to_ecef_m(&self, local_enu_m: [f64; 3]) -> EcefCoord {
        enu_to_ecef(local_enu_m, self.to_ellipsoidal_coord())
    }

    /// Transform ECEF metres into local East-North-Up (`[east_m, north_m, up_m]`) relative to this datum.
    #[inline]
    pub fn ecef_to_enu_m(&self, ecef_m: EcefCoord) -> [f64; 3] {
        ecef_to_enu(ecef_m, self.to_ellipsoidal_coord())
    }

    /// Convert a geodetic `(lat_deg, lon_deg, elevation_ahd_m)` point into local ENU metres.
    pub fn geodetic_ahd_to_enu_m(
        &self,
        lat_deg: f64,
        lon_deg: f64,
        elevation_ahd_m: f64,
    ) -> [f64; 3] {
        let n_m = ausgeoid2020_undulation_m(lat_deg, lon_deg);
        let pt_ecef = geodetic_to_ecef(Wgs84EllipsoidalCoord::new(
            lat_deg,
            lon_deg,
            elevation_ahd_m + n_m,
        ));
        self.ecef_to_enu_m(pt_ecef)
    }

    /// Convert local ENU metres back into `(lat_deg, lon_deg, elevation_ahd_m)`.
    pub fn enu_to_geodetic_ahd(&self, local_enu_m: [f64; 3]) -> (f64, f64, f64) {
        let ecef = self.enu_to_ecef_m(local_enu_m);
        let geo = ecef_to_geodetic_bowring(ecef);
        let n_m = ausgeoid2020_undulation_m(geo.lat_deg, geo.lon_deg);
        (geo.lat_deg, geo.lon_deg, geo.alt_m - n_m)
    }
}

/// Transform ECEF metres to Heliocentric ICRF J2000 metres using IAU Earth Rotation Angle (ERA).
pub fn ecef_to_heliocentric_icrf_m(
    ecef_m: EcefCoord,
    unix_time_s: f64,
    earth_center_icrf_m: [f64; 3],
) -> [f64; 3] {
    let jd = unix_to_julian_date(unix_time_s);
    let era = earth_rotation_angle_rad(jd);
    let (s, c) = era.sin_cos();
    [
        earth_center_icrf_m[0] + (c * ecef_m.x - s * ecef_m.y),
        earth_center_icrf_m[1] + (s * ecef_m.x + c * ecef_m.y),
        earth_center_icrf_m[2] + ecef_m.z,
    ]
}

/// Inverse transform: Heliocentric ICRF J2000 metres back to ECEF metres.
pub fn heliocentric_icrf_to_ecef_m(
    icrf_m: [f64; 3],
    unix_time_s: f64,
    earth_center_icrf_m: [f64; 3],
) -> EcefCoord {
    let jd = unix_to_julian_date(unix_time_s);
    let era = earth_rotation_angle_rad(jd);
    let (s, c) = era.sin_cos();
    let dx = icrf_m[0] - earth_center_icrf_m[0];
    let dy = icrf_m[1] - earth_center_icrf_m[1];
    let dz = icrf_m[2] - earth_center_icrf_m[2];
    EcefCoord::new(c * dx + s * dy, -s * dx + c * dy, dz)
}

/// Orthonormal J2000 ICRF -> Galactic rotation matrix constructed from exact IAU pole angles
/// ($\alpha_{\text{NGP}} = 192.85948^\circ$, $\delta_{\text{NGP}} = 27.12825^\circ$, $l_{\text{NCP}} = 122.93192^\circ$).
pub fn icrf_to_galactic_matrix() -> [[f64; 3]; 3] {
    let a = (192.85948_f64 + 90.0).to_radians();
    let b = (90.0 - 27.12825_f64).to_radians();
    let g = (90.0 - 122.93192_f64).to_radians();
    let (sa, ca) = a.sin_cos();
    let (sb, cb) = b.sin_cos();
    let (sg, cg) = g.sin_cos();
    // R = R_z(g) * R_x(b) * R_z(a)
    [
        [cg * ca - sg * cb * sa, cg * sa + sg * cb * ca, sg * sb],
        [-sg * ca - cg * cb * sa, -sg * sa + cg * cb * ca, cg * sb],
        [sb * sa, -sb * ca, cb],
    ]
}

/// Transform Heliocentric ICRF J2000 metres into Galactic Cartesian metres (offset by solar galactic pose).
pub fn heliocentric_icrf_to_galactic_m(
    icrf_m: [f64; 3],
    sun_galactic_offset_m: [f64; 3],
) -> [f64; 3] {
    let r = icrf_to_galactic_matrix();
    [
        sun_galactic_offset_m[0] + r[0][0] * icrf_m[0] + r[0][1] * icrf_m[1] + r[0][2] * icrf_m[2],
        sun_galactic_offset_m[1] + r[1][0] * icrf_m[0] + r[1][1] * icrf_m[1] + r[1][2] * icrf_m[2],
        sun_galactic_offset_m[2] + r[2][0] * icrf_m[0] + r[2][1] * icrf_m[1] + r[2][2] * icrf_m[2],
    ]
}

/// Inverse transform: Galactic Cartesian metres back into Heliocentric ICRF J2000 metres.
pub fn galactic_to_heliocentric_icrf_m(
    galactic_m: [f64; 3],
    sun_galactic_offset_m: [f64; 3],
) -> [f64; 3] {
    let r = icrf_to_galactic_matrix();
    let dx = galactic_m[0] - sun_galactic_offset_m[0];
    let dy = galactic_m[1] - sun_galactic_offset_m[1];
    let dz = galactic_m[2] - sun_galactic_offset_m[2];
    [
        r[0][0] * dx + r[1][0] * dy + r[2][0] * dz,
        r[0][1] * dx + r[1][1] * dy + r[2][1] * dz,
        r[0][2] * dx + r[1][2] * dy + r[2][2] * dz,
    ]
}

/// Hierarchical Galactic + ICRF + ECEF pose avoiding `f64` catastrophic cancellation at
/// `~2.5e20 m` Galactic distances (1 flat `f64` ULP = `32.7 km` vs. `< 1e-8 m` split).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OcsGalacticPose64 {
    pub sun_galactic_offset_m: [f64; 3],
    pub earth_center_icrf_m: [f64; 3],
    pub unix_time_s: f64,
    pub local_galactic_residual_m: [f64; 3],
}

impl OcsGalacticPose64 {
    pub fn from_ecef(
        ecef_m: EcefCoord,
        unix_time_s: f64,
        earth_center_icrf_m: [f64; 3],
        sun_galactic_offset_m: [f64; 3],
    ) -> Self {
        let local_icrf = ecef_to_heliocentric_icrf_m(ecef_m, unix_time_s, [0.0; 3]);
        Self {
            sun_galactic_offset_m,
            earth_center_icrf_m,
            unix_time_s,
            local_galactic_residual_m: heliocentric_icrf_to_galactic_m(local_icrf, [0.0; 3]),
        }
    }

    pub fn to_ecef(&self) -> EcefCoord {
        let local_icrf = galactic_to_heliocentric_icrf_m(self.local_galactic_residual_m, [0.0; 3]);
        heliocentric_icrf_to_ecef_m(local_icrf, self.unix_time_s, [0.0; 3])
    }
}

/// Atomic rebase delta emitted when [`OcsFloatingOrigin64`] shifts its quantized `f64` anchor.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct OcsRebaseDelta64 {
    pub old_anchor_m: [f64; 3],
    pub new_anchor_m: [f64; 3],
    /// Exact anchor shift `new_anchor_m - old_anchor_m` to subtract from all resident `f32` positions.
    pub shift_m: [f64; 3],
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
        if dist <= self.rebase_threshold_m {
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
        let sx = delta.shift_m[0] as f32;
        let sy = delta.shift_m[1] as f32;
        let sz = delta.shift_m[2] as f32;
        for pos in positions {
            pos[0] -= sx;
            pos[1] -= sy;
            pos[2] -= sz;
        }
    }

    /// Atomically subtract a rebase shift from near-field `f32` instance matrices (`|rel| <= 8,192 m`).
    /// For far-field entities, regenerate translations with [`Self::rebase_instance_matrices_from_world_f64`].
    pub fn apply_rebase_to_instance_matrices(
        col_major_matrices: &mut [[[f32; 4]; 4]],
        delta: &OcsRebaseDelta64,
    ) {
        let sx = delta.shift_m[0] as f32;
        let sy = delta.shift_m[1] as f32;
        let sz = delta.shift_m[2] as f32;
        for mat in col_major_matrices {
            mat[3][0] -= sx;
            mat[3][1] -= sy;
            mat[3][2] -= sz;
        }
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

#[cfg(test)]
#[path = "ocs_geodesy_tests.rs"]
mod tests;
