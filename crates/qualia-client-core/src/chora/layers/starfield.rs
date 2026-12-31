// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Verified J2000 bright-star catalog (61 unique Hipparcos/HYG v4.2 + Gaia DR3 Proxima entries)
//! with exact equatorial-to-Cartesian parsec conversion and physical B-V blackbody coloring.

use serde::{Deserialize, Serialize};

/// Single J2000 ICRS star record with Hipparcos identifier, distance (parsecs),
/// visual magnitude, and Johnson B-V color index.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Star {
    pub hip: u32,
    pub ra_deg: f64,
    pub dec_deg: f64,
    pub dist_pc: f64,
    pub magnitude: f32,
    pub bv_color: f32,
    pub name: Option<&'static str>,
}

/// Convert Johnson B-V color index to approximate sRGB RGBA via Ballesteros (2012)
/// effective temperature and Tanner Helland blackbody chromaticity curve.
pub fn bv_to_rgb(bv: f32) -> [f32; 4] {
    let bv = if bv.is_finite() { bv.clamp(-0.4, 2.0) } else { 0.0 };
    let t_k = 4600.0_f64
        * (1.0 / (0.92 * f64::from(bv) + 1.7) + 1.0 / (0.92 * f64::from(bv) + 0.62));
    let t = (t_k / 100.0).clamp(10.0, 400.0);
    let r = if t <= 66.0 {
        255.0
    } else {
        329.698_727_446 * (t - 60.0).powf(-0.133_204_759_2)
    };
    let g = if t <= 66.0 {
        99.470_802_586_1 * t.ln() - 161.119_568_166_1
    } else {
        288.122_169_528_3 * (t - 60.0).powf(-0.075_514_849_2)
    };
    let b = if t >= 66.0 {
        255.0
    } else if t <= 19.0 {
        0.0
    } else {
        138.517_731_223_1 * (t - 10.0).ln() - 305.044_792_730_7
    };
    [
        (r / 255.0).clamp(0.0, 1.0) as f32,
        (g / 255.0).clamp(0.0, 1.0) as f32,
        (b / 255.0).clamp(0.0, 1.0) as f32,
        1.0,
    ]
}

/// Visual magnitude to billboard/point display size (clamped positive).
pub fn mag_to_size(magnitude: f32) -> f32 {
    if !magnitude.is_finite() {
        return 0.2;
    }
    ((6.5 - magnitude) / 6.5).max(0.1) * 2.0
}

/// Convert J2000 equatorial `(ra_deg, dec_deg)` to Y-up mesh coordinates on a sphere of `radius`.
pub fn celestial_to_cartesian(ra_deg: f64, dec_deg: f64, radius: f64) -> [f32; 3] {
    let ra = ra_deg.to_radians();
    let dec = dec_deg.clamp(-90.0, 90.0).to_radians();
    let cos_dec = dec.cos();
    let x = radius * cos_dec * ra.cos();
    let y = radius * dec.sin();
    let z = radius * cos_dec * ra.sin();
    [x as f32, y as f32, z as f32]
}

/// Convert J2000 ICRS `(ra_deg, dec_deg, dist_pc)` to exact right-handed equatorial
/// Cartesian parsecs `(x_pc, y_pc, z_pc)` with `+X` toward vernal equinox,
/// `+Y` toward RA 6h, and `+Z` toward the North Celestial Pole.
pub fn celestial_to_cartesian_pc(ra_deg: f64, dec_deg: f64, dist_pc: f64) -> [f64; 3] {
    let d = if dist_pc.is_finite() && dist_pc >= 0.0 { dist_pc } else { 0.0 };
    let ra = ra_deg.to_radians();
    let dec = dec_deg.clamp(-90.0, 90.0).to_radians();
    let cos_dec = dec.cos();
    [d * cos_dec * ra.cos(), d * cos_dec * ra.sin(), d * dec.sin()]
}

/// 61 unique verified J2000 stars: top 60 bright Hipparcos/HYG v4.2 navigational stars
/// (matching `data/ewm/space-camp/hyg-bright-stars.n3`, no duplicates) plus
/// Proxima Centauri (HIP 70890, Gaia DR3 parallax 768.0665 mas -> 1.3020 pc).
pub static BRIGHT_STARS: &[Star] = &[
    Star { hip: 32349, ra_deg: 101.287215, dec_deg: -16.716116, dist_pc: 2.6371, magnitude: -1.44, bv_color: 0.009, name: Some("Sirius") },
    Star { hip: 30438, ra_deg: 95.987925, dec_deg: -52.69566, dist_pc: 94.7867, magnitude: -0.62, bv_color: 0.164, name: Some("Canopus") },
    Star { hip: 69673, ra_deg: 213.91545, dec_deg: 19.18241, dist_pc: 11.2575, magnitude: -0.05, bv_color: 1.239, name: Some("Arcturus") },
    Star { hip: 71683, ra_deg: 219.911475, dec_deg: -60.833976, dist_pc: 1.3248, magnitude: -0.01, bv_color: 0.71, name: Some("Alpha Centauri A (Rigil Kentaurus)") },
    Star { hip: 70890, ra_deg: 217.428952, dec_deg: -62.679490, dist_pc: 1.3020, magnitude: 11.13, bv_color: 1.82, name: Some("Proxima Centauri") },
    Star { hip: 91262, ra_deg: 279.2346, dec_deg: 38.783692, dist_pc: 7.6787, magnitude: 0.03, bv_color: -0.001, name: Some("Vega") },
    Star { hip: 24608, ra_deg: 79.17225, dec_deg: 45.997991, dist_pc: 13.1234, magnitude: 0.08, bv_color: 0.795, name: Some("Capella") },
    Star { hip: 24436, ra_deg: 78.63447, dec_deg: -8.20164, dist_pc: 264.5503, magnitude: 0.18, bv_color: -0.03, name: Some("Rigel") },
    Star { hip: 37279, ra_deg: 114.825495, dec_deg: 5.224993, dist_pc: 3.5142, magnitude: 0.4, bv_color: 0.432, name: Some("Procyon") },
    Star { hip: 7588, ra_deg: 24.42834, dec_deg: -57.236757, dist_pc: 42.7533, magnitude: 0.45, bv_color: -0.158, name: Some("Achernar") },
    Star { hip: 27989, ra_deg: 88.792935, dec_deg: 7.407063, dist_pc: 152.6718, magnitude: 0.45, bv_color: 1.5, name: Some("Betelgeuse") },
    Star { hip: 68702, ra_deg: 210.955935, dec_deg: -60.373039, dist_pc: 120.1923, magnitude: 0.61, bv_color: -0.231, name: Some("Hadar") },
    Star { hip: 97649, ra_deg: 297.69582, dec_deg: 8.868322, dist_pc: 5.1295, magnitude: 0.76, bv_color: 0.221, name: Some("Altair") },
    Star { hip: 60718, ra_deg: 186.649665, dec_deg: -63.099092, dist_pc: 98.7167, magnitude: 0.77, bv_color: -0.243, name: Some("Acrux") },
    Star { hip: 21421, ra_deg: 68.980155, dec_deg: 16.509301, dist_pc: 20.4332, magnitude: 0.87, bv_color: 1.538, name: Some("Aldebaran") },
    Star { hip: 65474, ra_deg: 201.298245, dec_deg: -11.161322, dist_pc: 76.5697, magnitude: 0.98, bv_color: -0.235, name: Some("Spica") },
    Star { hip: 80763, ra_deg: 247.35192, dec_deg: -26.432002, dist_pc: 169.7793, magnitude: 1.06, bv_color: 1.865, name: Some("Antares") },
    Star { hip: 37826, ra_deg: 116.329155, dec_deg: 28.026199, dist_pc: 10.3584, magnitude: 1.16, bv_color: 0.991, name: Some("Pollux") },
    Star { hip: 113368, ra_deg: 344.41257, dec_deg: -29.622236, dist_pc: 7.7036, magnitude: 1.17, bv_color: 0.145, name: Some("Fomalhaut") },
    Star { hip: 62434, ra_deg: 191.930385, dec_deg: -59.688764, dist_pc: 85.3971, magnitude: 1.25, bv_color: -0.238, name: Some("Mimosa") },
    Star { hip: 102098, ra_deg: 310.35798, dec_deg: 45.280338, dist_pc: 432.9004, magnitude: 1.25, bv_color: 0.092, name: Some("Deneb") },
    Star { hip: 71681, ra_deg: 219.90519, dec_deg: -60.8383, dist_pc: 1.3248, magnitude: 1.35, bv_color: 0.9, name: Some("Alpha Centauri B (Toliman)") },
    Star { hip: 49669, ra_deg: 152.09298, dec_deg: 11.967207, dist_pc: 24.3132, magnitude: 1.36, bv_color: -0.087, name: Some("Regulus") },
    Star { hip: 33579, ra_deg: 104.656455, dec_deg: -28.972084, dist_pc: 124.2236, magnitude: 1.5, bv_color: -0.211, name: Some("Adhara") },
    Star { hip: 36850, ra_deg: 113.64951, dec_deg: 31.888276, dist_pc: 15.5958, magnitude: 1.58, bv_color: 0.034, name: Some("Castor") },
    Star { hip: 61084, ra_deg: 187.791435, dec_deg: -57.113212, dist_pc: 27.1518, magnitude: 1.59, bv_color: 1.6, name: Some("Gacrux") },
    Star { hip: 85927, ra_deg: 263.402175, dec_deg: -37.103821, dist_pc: 175.1313, magnitude: 1.62, bv_color: -0.231, name: Some("Shaula") },
    Star { hip: 25336, ra_deg: 81.282765, dec_deg: 6.349702, dist_pc: 77.3994, magnitude: 1.64, bv_color: -0.224, name: Some("Bellatrix") },
    Star { hip: 25428, ra_deg: 81.57297, dec_deg: 28.60745, dist_pc: 41.0509, magnitude: 1.65, bv_color: -0.13, name: Some("Elnath") },
    Star { hip: 45238, ra_deg: 138.300615, dec_deg: -69.717208, dist_pc: 34.6981, magnitude: 1.67, bv_color: 0.07, name: Some("Miaplacidus") },
    Star { hip: 26311, ra_deg: 84.053385, dec_deg: -1.20192, dist_pc: 606.0606, magnitude: 1.69, bv_color: -0.184, name: Some("Alnilam") },
    Star { hip: 109268, ra_deg: 332.058135, dec_deg: -46.960975, dist_pc: 30.9693, magnitude: 1.73, bv_color: -0.07, name: Some("Alnair") },
    Star { hip: 26727, ra_deg: 85.189695, dec_deg: -1.942572, dist_pc: 225.7336, magnitude: 1.74, bv_color: -0.199, name: Some("Alnitak") },
    Star { hip: 62956, ra_deg: 193.50708, dec_deg: 55.959821, dist_pc: 25.31, magnitude: 1.76, bv_color: -0.022, name: Some("Alioth") },
    Star { hip: 15863, ra_deg: 51.08067, dec_deg: 49.86118, dist_pc: 155.2795, magnitude: 1.79, bv_color: 0.481, name: Some("Mirfak") },
    Star { hip: 90185, ra_deg: 276.04302, dec_deg: -34.384616, dist_pc: 43.9367, magnitude: 1.79, bv_color: -0.031, name: Some("Kaus Australis") },
    Star { hip: 54061, ra_deg: 165.932325, dec_deg: 61.751033, dist_pc: 37.679, magnitude: 1.81, bv_color: 1.061, name: Some("Dubhe") },
    Star { hip: 34444, ra_deg: 107.097855, dec_deg: -26.3932, dist_pc: 492.6108, magnitude: 1.83, bv_color: 0.671, name: Some("Wezen") },
    Star { hip: 67301, ra_deg: 206.88531, dec_deg: 49.313265, dist_pc: 31.8674, magnitude: 1.85, bv_color: -0.099, name: Some("Alkaid") },
    Star { hip: 41037, ra_deg: 125.62854, dec_deg: -59.509483, dist_pc: 185.5288, magnitude: 1.86, bv_color: 1.196, name: Some("Avior") },
    Star { hip: 86228, ra_deg: 264.3297, dec_deg: -42.997824, dist_pc: 92.081, magnitude: 1.86, bv_color: 0.406, name: Some("Sargas") },
    Star { hip: 28360, ra_deg: 89.882235, dec_deg: 44.947433, dist_pc: 24.8694, magnitude: 1.9, bv_color: 0.077, name: Some("Menkalinan") },
    Star { hip: 82273, ra_deg: 252.166155, dec_deg: -69.027715, dist_pc: 119.7605, magnitude: 1.91, bv_color: 1.447, name: Some("Atria") },
    Star { hip: 31681, ra_deg: 99.42792, dec_deg: 16.399252, dist_pc: 33.5121, magnitude: 1.93, bv_color: 0.001, name: Some("Alhena") },
    Star { hip: 42913, ra_deg: 131.175885, dec_deg: -54.708821, dist_pc: 24.6975, magnitude: 1.93, bv_color: 0.043, name: Some("Alsephina") },
    Star { hip: 100751, ra_deg: 306.411885, dec_deg: -56.73509, dist_pc: 54.8246, magnitude: 1.94, bv_color: -0.118, name: Some("Peacock") },
    Star { hip: 11767, ra_deg: 37.94625, dec_deg: 89.264109, dist_pc: 132.626, magnitude: 1.97, bv_color: 0.636, name: Some("Polaris") },
    Star { hip: 30324, ra_deg: 95.674935, dec_deg: -17.955918, dist_pc: 151.0574, magnitude: 1.98, bv_color: -0.24, name: Some("Mirzam") },
    Star { hip: 46390, ra_deg: 141.89685, dec_deg: -8.658603, dist_pc: 55.2792, magnitude: 1.99, bv_color: 1.44, name: Some("Alphard") },
    Star { hip: 9884, ra_deg: 31.793325, dec_deg: 23.462423, dist_pc: 20.1776, magnitude: 2.01, bv_color: 1.151, name: Some("Hamal") },
    Star { hip: 50583, ra_deg: 154.993095, dec_deg: 19.841489, dist_pc: 39.8883, magnitude: 2.01, bv_color: 1.128, name: Some("Algieba") },
    Star { hip: 3419, ra_deg: 10.89735, dec_deg: -17.986605, dist_pc: 29.5334, magnitude: 2.04, bv_color: 1.019, name: Some("Diphda") },
    Star { hip: 92855, ra_deg: 283.81635, dec_deg: -26.296722, dist_pc: 69.8324, magnitude: 2.05, bv_color: -0.134, name: Some("Nunki") },
    Star { hip: 68933, ra_deg: 211.670925, dec_deg: -36.369954, dist_pc: 18.0343, magnitude: 2.06, bv_color: 1.011, name: Some("Menkent") },
    Star { hip: 677, ra_deg: 2.096865, dec_deg: 29.090432, dist_pc: 29.7442, magnitude: 2.07, bv_color: -0.038, name: Some("Alpheratz") },
    Star { hip: 5447, ra_deg: 17.43291, dec_deg: 35.620558, dist_pc: 60.5327, magnitude: 2.07, bv_color: 1.576, name: Some("Mirach") },
    Star { hip: 27366, ra_deg: 86.939115, dec_deg: -9.669605, dist_pc: 198.4127, magnitude: 2.07, bv_color: -0.168, name: Some("Saiph") },
    Star { hip: 72607, ra_deg: 222.676575, dec_deg: 74.155505, dist_pc: 40.1445, magnitude: 2.07, bv_color: 1.465, name: Some("Kochab") },
    Star { hip: 112122, ra_deg: 340.666725, dec_deg: -46.884577, dist_pc: 54.2594, magnitude: 2.07, bv_color: 1.61, name: Some("Tiaki") },
    Star { hip: 86032, ra_deg: 263.733615, dec_deg: 12.560035, dist_pc: 14.8965, magnitude: 2.08, bv_color: 0.155, name: Some("Rasalhague") },
    Star { hip: 14576, ra_deg: 47.04222, dec_deg: 40.955648, dist_pc: 27.571, magnitude: 2.09, bv_color: -0.003, name: Some("Algol") },
];

/// Bright-stars Y-up spherical mesh positions and RGBA colors for legacy sky domes.
pub fn bright_stars_mesh(radius: f64) -> (Vec<[f32; 3]>, Vec<[f32; 4]>) {
    let mut positions = Vec::with_capacity(BRIGHT_STARS.len());
    let mut colors = Vec::with_capacity(BRIGHT_STARS.len());
    for star in BRIGHT_STARS {
        positions.push(celestial_to_cartesian(star.ra_deg, star.dec_deg, radius));
        colors.push(bv_to_rgb(star.bv_color));
    }
    (positions, colors)
}

/// Exact J2000 ICRS Cartesian parsec positions `(x_pc, y_pc, z_pc)`, RGBA colors, and magnitudes.
pub fn bright_stars_icrf_pc() -> Vec<([f64; 3], [f32; 4], f32)> {
    BRIGHT_STARS
        .iter()
        .map(|star| {
            (
                celestial_to_cartesian_pc(star.ra_deg, star.dec_deg, star.dist_pc),
                bv_to_rgb(star.bv_color),
                star.magnitude,
            )
        })
        .collect()
}

/// Generates a deterministic synthetic sphere starfield (self-marking procedural fallback).
pub fn generate_synthetic_starfield(
    count: u32,
    radius: f64,
    seed: u64,
) -> (Vec<[f32; 3]>, Vec<[f32; 4]>) {
    let mut positions = Vec::with_capacity(count as usize);
    let mut colors = Vec::with_capacity(count as usize);
    let mut state = seed;
    for _ in 0..count {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let u = ((state >> 32) as f64) / (u32::MAX as f64);
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let v = ((state >> 32) as f64) / (u32::MAX as f64);
        let theta = 2.0 * std::f64::consts::PI * u;
        let phi = (2.0 * v - 1.0).acos();
        let x = radius * phi.sin() * theta.cos();
        let y = radius * phi.cos();
        let z = radius * phi.sin() * theta.sin();
        positions.push([x as f32, y as f32, z as f32]);
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let bv = (((state >> 32) as f32) / (u32::MAX as f32)) * 2.0 - 0.4;
        colors.push(bv_to_rgb(bv));
    }
    (positions, colors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn find(hip: u32) -> &'static Star {
        BRIGHT_STARS
            .iter()
            .find(|s| s.hip == hip)
            .unwrap_or_else(|| panic!("missing HIP {hip}"))
    }

    #[test]
    fn bright_stars_has_61_unique_verified_hips() {
        assert_eq!(BRIGHT_STARS.len(), 61);
        let hips: BTreeSet<u32> = BRIGHT_STARS.iter().map(|s| s.hip).collect();
        assert_eq!(hips.len(), 61, "duplicate HIP id detected in BRIGHT_STARS");
    }

    #[test]
    fn key_navigational_stars_have_repaired_j2000_catalog_fields() {
        let sirius = find(32349);
        assert_eq!(sirius.name, Some("Sirius"));
        assert!((sirius.magnitude - (-1.44)).abs() < 0.02);
        assert!((sirius.dist_pc - 2.6371).abs() < 1e-3);

        let canopus = find(30438);
        assert_eq!(canopus.name, Some("Canopus"));
        assert!((canopus.dec_deg - (-52.69566)).abs() < 1e-3);
        assert!((canopus.bv_color - 0.164).abs() < 1e-2);

        let alpha_a = find(71683);
        assert!(alpha_a.name.unwrap().contains("Alpha Centauri A"));
        assert!((alpha_a.dist_pc - 1.3248).abs() < 1e-3);

        let alpha_b = find(71681);
        assert!(alpha_b.name.unwrap().contains("Alpha Centauri B"));
        assert!((alpha_b.dist_pc - 1.3248).abs() < 1e-3);

        let proxima = find(70890);
        assert_eq!(proxima.name, Some("Proxima Centauri"));
        assert!((proxima.dist_pc - 1.3020).abs() < 1e-3);
        assert!((proxima.dec_deg - (-62.67949)).abs() < 1e-3);

        let arcturus = find(69673);
        assert!(arcturus.bv_color > 1.0, "Arcturus is a K-type orange giant");

        let hadar = find(68702);
        assert_eq!(hadar.name, Some("Hadar"));
        assert!(hadar.bv_color < 0.0, "Hadar is a blue B-type giant");

        let bellatrix = find(25336);
        assert_eq!(bellatrix.name, Some("Bellatrix"));
        let rigel = find(24436);
        assert_eq!(rigel.name, Some("Rigel"));
        let polaris = find(11767);
        assert_eq!(polaris.name, Some("Polaris"));
        assert!(polaris.dec_deg > 89.0);
    }

    #[test]
    fn cartesian_parsec_conversion_preserves_distance_and_axes() {
        for star in BRIGHT_STARS {
            let p = celestial_to_cartesian_pc(star.ra_deg, star.dec_deg, star.dist_pc);
            let norm = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
            assert!(
                (norm - star.dist_pc).abs() < 1e-9,
                "HIP {} norm {norm} != dist_pc {}",
                star.hip,
                star.dist_pc
            );
        }
        let eq = celestial_to_cartesian_pc(0.0, 0.0, 10.0);
        assert!((eq[0] - 10.0).abs() < 1e-12 && eq[1].abs() < 1e-12 && eq[2].abs() < 1e-12);
        let ncp = celestial_to_cartesian_pc(0.0, 90.0, 5.0);
        assert!(ncp[0].abs() < 1e-12 && ncp[1].abs() < 1e-12 && (ncp[2] - 5.0).abs() < 1e-12);
    }

    #[test]
    fn bv_to_rgb_orders_blue_hotter_than_red() {
        let hot = bv_to_rgb(-0.24);
        let cool = bv_to_rgb(1.80);
        assert!(hot[2] > cool[2]);
        assert!(cool[0] > cool[2]);
    }
}
