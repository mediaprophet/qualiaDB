// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WASM-compatible Omniversal Coordinate System (OCS v2.2.0) Earth geodesy spine,
//! 6-regime cosmic continuum, split-precision [`OcsGalacticPose64`], and atomic
//! full-XYZ floating-origin rebasing (`REQ-EARTH-01`, `SOTA-01D`, `F-06`).

mod galactic_pose;
mod origin;
mod regimes;

use crate::frame::{SRID_GDA2020, VERTICAL_DATUM_AHD};
pub use qualia_core_db::domains::geospatial::geodesy::{
    ausgeoid2020_undulation_m, earth_rotation_angle_rad, ecef_to_enu, ecef_to_geodetic_bowring,
    enu_basis, enu_to_ecef, geodetic_to_ecef, geodesic_direct, geodesic_intermediate,
    geodesic_inverse, unix_to_julian_date, EcefCoord, GeodesicDirectResult,
    GeodesicInverseResult, GeodeticCoord as Wgs84EllipsoidalCoord, WGS84_A, WGS84_B, WGS84_E2,
};

pub use galactic_pose::{
    split_f64_to_cell_residual, OcsGalacticPose64, DEFAULT_POSE_CELL_SIZE_M,
};
pub use origin::{
    rebase_floating_origin_xyz, OcsFloatingOrigin64, OcsRebaseDelta64, OcsXyzRebaseDelta,
    OcsXyzRebaseTargets, DEFAULT_OCS_REBASE_THRESHOLD_M, DEFAULT_OCS_SNAP_GRID_M,
};
pub use regimes::{
    OcsCosmicRegime, OcsScaleRegime, AU_M, KILOPARSEC_M, LIGHT_YEAR_M,
    OCS_CISLUNAR_TO_HELIOCENTRIC_ALT_M, OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M,
    OCS_HELIOCENTRIC_TO_INTERSTELLAR_ALT_M, OCS_INTERSTELLAR_TO_GALACTIC_ALT_M,
    OCS_LOCAL_TO_PLANETARY_ALT_M, OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M, PARSEC_M,
};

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

/// Orthonormal J2000 ICRF -> Galactic rotation matrix constructed from exact IAU pole angles.
pub fn icrf_to_galactic_matrix() -> [[f64; 3]; 3] {
    let a = (192.85948_f64 + 90.0).to_radians();
    let b = (90.0 - 27.12825_f64).to_radians();
    let g = (90.0 - 122.93192_f64).to_radians();
    let (sa, ca) = a.sin_cos();
    let (sb, cb) = b.sin_cos();
    let (sg, cg) = g.sin_cos();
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

#[cfg(test)]
#[path = "../ocs_geodesy_tests.rs"]
mod tests;

#[cfg(test)]
mod tests_pose_rebase;
