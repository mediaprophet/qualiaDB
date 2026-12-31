// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Canonical 6-regime OCS v2.2.0 scale continuum and astronomical unit constants.
//!
//! Preserves the legacy 4-variant [`OcsScaleRegime`] for backward compatibility while
//! providing the full 6-regime [`OcsCosmicRegime`] spanning `LocalEnu` -> `PlanetaryOrbit`
//! -> `CisLunar` -> `Heliocentric` -> `Interstellar` -> `GalacticMilkyWay`.

/// One astronomical unit (IAU 2012 exact definition, metres).
pub const AU_M: f64 = 149_597_870_700.0;
/// One Julian light-year (metres).
pub const LIGHT_YEAR_M: f64 = 9_460_730_472_580_800.0;
/// One parsec (`648000 / pi * AU`, metres).
pub const PARSEC_M: f64 = 30_856_775_814_913_673.0;
/// One kiloparsec (metres).
pub const KILOPARSEC_M: f64 = 30_856_775_814_913_673_000.0;

/// Altitude threshold (metres) transitioning from `LocalEnu` to `PlanetaryOrbit` / `PlanetaryWgs84`.
pub const OCS_LOCAL_TO_PLANETARY_ALT_M: f64 = 10_000.0;
/// Altitude threshold (metres) transitioning from `PlanetaryOrbit` / `PlanetaryWgs84` to `CisLunar`.
pub const OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M: f64 = 10_000_000.0;
/// Altitude threshold (metres) transitioning from `CisLunar` to `Heliocentric` (Earth Hill sphere `1.5 Gm`).
pub const OCS_CISLUNAR_TO_HELIOCENTRIC_ALT_M: f64 = 1_500_000_000.0;
/// Altitude threshold (metres) transitioning from `Heliocentric` to `GalacticCosmos` / `Interstellar` (`~1.057 ly`).
pub const OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M: f64 = 1.0e16;
/// Alias matching `OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M` for the 6-regime continuum.
pub const OCS_HELIOCENTRIC_TO_INTERSTELLAR_ALT_M: f64 = OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M;
/// Distance threshold (metres) transitioning from `Interstellar` to `GalacticMilkyWay` (`1 kpc`).
pub const OCS_INTERSTELLAR_TO_GALACTIC_ALT_M: f64 = KILOPARSEC_M;

const COSMIC_THRESHOLDS_M: [f64; 5] = [
    OCS_LOCAL_TO_PLANETARY_ALT_M,
    OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M,
    OCS_CISLUNAR_TO_HELIOCENTRIC_ALT_M,
    OCS_HELIOCENTRIC_TO_INTERSTELLAR_ALT_M,
    OCS_INTERSTELLAR_TO_GALACTIC_ALT_M,
];

/// Canonical OCS v2.2.0 4-tier nested coordinate scale regimes (`M2` -> `M1` -> `M0`).
/// Retained for backward compatibility with existing exhaustive matches; prefer
/// [`OcsCosmicRegime`] for full 6-regime space continuum classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum OcsScaleRegime {
    /// Local East-North-Up tangent frame (`M2` / regional `M1`, `< 10 km` altitude).
    LocalEnu,
    /// Earth-Centred Earth-Fixed WGS84 ellipsoidal frame (`M0` planetary orbit).
    PlanetaryWgs84,
    /// Barycentric / Heliocentric ICRF J2000 frame (`M0` interplanetary, up to `1.0e16 m`).
    HeliocentricIcrf,
    /// IAU J2000 Galactic Cartesian frame (`M0` interstellar and Milky Way, `>= 1.0e16 m`).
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
        let alt = if altitude_m.is_finite() { altitude_m.max(0.0) } else { 0.0 };
        let boundaries = [
            OCS_LOCAL_TO_PLANETARY_ALT_M,
            OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M,
            OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M,
        ];
        let variants = [
            Self::LocalEnu,
            Self::PlanetaryWgs84,
            Self::HeliocentricIcrf,
            Self::GalacticCosmos,
        ];
        let idx = match self {
            Self::LocalEnu => 0,
            Self::PlanetaryWgs84 => 1,
            Self::HeliocentricIcrf => 2,
            Self::GalacticCosmos => 3,
        };
        let mut next = idx;
        for (b_idx, &thresh) in boundaries.iter().enumerate() {
            if b_idx >= idx && alt >= thresh * up {
                next = b_idx + 1;
            }
        }
        if next == idx {
            for (b_idx, &thresh) in boundaries.iter().enumerate() {
                if b_idx < idx && alt < thresh * down {
                    next = b_idx;
                    break;
                }
            }
        }
        variants[next]
    }
}

/// Full 6-regime OCS v2.2.0 cosmic continuum from local surface to the Milky Way disc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum OcsCosmicRegime {
    /// Local East-North-Up tangent surface frame (`< 10 km`).
    LocalEnu,
    /// Planetary WGS84 orbit (`10 km .. 10,000 km`, LEO/MEO/GEO).
    PlanetaryOrbit,
    /// Earth-Moon Cis-Lunar Hill sphere (`10,000 km .. 1.5 Gm`).
    CisLunar,
    /// Heliocentric / Solar System ICRF frame (`1.5 Gm .. 1.0e16 m`, `~1.057 ly`).
    Heliocentric,
    /// Interstellar solar neighbourhood (`1.0e16 m .. 1 kpc`).
    Interstellar,
    /// Milky Way Galactic frame (`>= 1 kpc`, including Sgr A* at `8.178 kpc` and `30+ kpc` halo).
    GalacticMilkyWay,
}

impl OcsCosmicRegime {
    pub const ALL: [Self; 6] = [
        Self::LocalEnu,
        Self::PlanetaryOrbit,
        Self::CisLunar,
        Self::Heliocentric,
        Self::Interstellar,
        Self::GalacticMilkyWay,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LocalEnu => "LocalEnu",
            Self::PlanetaryOrbit => "PlanetaryOrbit",
            Self::CisLunar => "CisLunar",
            Self::Heliocentric => "Heliocentric",
            Self::Interstellar => "Interstellar",
            Self::GalacticMilkyWay => "GalacticMilkyWay",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::LocalEnu => 0,
            Self::PlanetaryOrbit => 1,
            Self::CisLunar => 2,
            Self::Heliocentric => 3,
            Self::Interstellar => 4,
            Self::GalacticMilkyWay => 5,
        }
    }

    pub const fn min_distance_m(self) -> f64 {
        match self {
            Self::LocalEnu => 1.0e-2,
            Self::PlanetaryOrbit => OCS_LOCAL_TO_PLANETARY_ALT_M,
            Self::CisLunar => OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M,
            Self::Heliocentric => OCS_CISLUNAR_TO_HELIOCENTRIC_ALT_M,
            Self::Interstellar => OCS_HELIOCENTRIC_TO_INTERSTELLAR_ALT_M,
            Self::GalacticMilkyWay => OCS_INTERSTELLAR_TO_GALACTIC_ALT_M,
        }
    }

    pub const fn max_distance_m(self) -> f64 {
        match self {
            Self::LocalEnu => OCS_LOCAL_TO_PLANETARY_ALT_M,
            Self::PlanetaryOrbit => OCS_PLANETARY_TO_HELIOCENTRIC_ALT_M,
            Self::CisLunar => OCS_CISLUNAR_TO_HELIOCENTRIC_ALT_M,
            Self::Heliocentric => OCS_HELIOCENTRIC_TO_INTERSTELLAR_ALT_M,
            Self::Interstellar => OCS_INTERSTELLAR_TO_GALACTIC_ALT_M,
            Self::GalacticMilkyWay => f64::INFINITY,
        }
    }

    pub const fn hierarchy_level_num(self) -> u8 {
        match self {
            Self::LocalEnu => 6,
            Self::PlanetaryOrbit => 5,
            Self::CisLunar => 7,
            Self::Heliocentric => 7,
            Self::Interstellar => 8,
            Self::GalacticMilkyWay => 9,
        }
    }

    pub const fn parent(self) -> Option<Self> {
        match self {
            Self::LocalEnu => Some(Self::PlanetaryOrbit),
            Self::PlanetaryOrbit => Some(Self::CisLunar),
            Self::CisLunar => Some(Self::Heliocentric),
            Self::Heliocentric => Some(Self::Interstellar),
            Self::Interstellar => Some(Self::GalacticMilkyWay),
            Self::GalacticMilkyWay => None,
        }
    }

    pub const fn child(self) -> Option<Self> {
        match self {
            Self::LocalEnu => None,
            Self::PlanetaryOrbit => Some(Self::LocalEnu),
            Self::CisLunar => Some(Self::PlanetaryOrbit),
            Self::Heliocentric => Some(Self::CisLunar),
            Self::Interstellar => Some(Self::Heliocentric),
            Self::GalacticMilkyWay => Some(Self::Interstellar),
        }
    }

    /// Map lossily onto the legacy 4-tier [`OcsScaleRegime`].
    pub const fn to_legacy_regime(self) -> OcsScaleRegime {
        match self {
            Self::LocalEnu => OcsScaleRegime::LocalEnu,
            Self::PlanetaryOrbit => OcsScaleRegime::PlanetaryWgs84,
            Self::CisLunar | Self::Heliocentric => OcsScaleRegime::HeliocentricIcrf,
            Self::Interstellar | Self::GalacticMilkyWay => OcsScaleRegime::GalacticCosmos,
        }
    }

    /// Lift a legacy 4-tier [`OcsScaleRegime`] into the canonical 6-regime continuum.
    pub const fn from_legacy_regime(regime: OcsScaleRegime) -> Self {
        match regime {
            OcsScaleRegime::LocalEnu => Self::LocalEnu,
            OcsScaleRegime::PlanetaryWgs84 => Self::PlanetaryOrbit,
            OcsScaleRegime::HeliocentricIcrf => Self::Heliocentric,
            OcsScaleRegime::GalacticCosmos => Self::GalacticMilkyWay,
        }
    }

    /// Classify a radial distance or altitude (metres) directly into one of the 6 regimes.
    pub fn from_distance_m(distance_m: f64) -> Self {
        let d = if distance_m.is_finite() { distance_m.max(0.0) } else { 0.0 };
        for (i, &thresh) in COSMIC_THRESHOLDS_M.iter().enumerate() {
            if d < thresh {
                return Self::ALL[i];
            }
        }
        Self::GalacticMilkyWay
    }

    /// Transition across all 6 regimes with symmetric hysteresis (`hysteresis_ratio` in `[0.0, 0.25]`).
    pub fn update_with_hysteresis(self, distance_m: f64, hysteresis_ratio: f64) -> Self {
        let h = hysteresis_ratio.clamp(0.0, 0.25);
        let up = 1.0 + h;
        let down = 1.0 - h;
        let d = if distance_m.is_finite() { distance_m.max(0.0) } else { 0.0 };
        let idx = self.index();
        let mut next = idx;
        for (b_idx, &thresh) in COSMIC_THRESHOLDS_M.iter().enumerate() {
            if b_idx >= idx && d >= thresh * up {
                next = b_idx + 1;
            }
        }
        if next == idx {
            for (b_idx, &thresh) in COSMIC_THRESHOLDS_M.iter().enumerate() {
                if b_idx < idx && d < thresh * down {
                    next = b_idx;
                    break;
                }
            }
        }
        Self::ALL[next]
    }
}
