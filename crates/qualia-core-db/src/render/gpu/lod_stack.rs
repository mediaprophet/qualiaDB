// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Full 4-dimension LOD stack for Qualia/Etalon rendering:
//! 1. Material / shader feature LOD (`MaterialShaderLodFlags`) across calibrated distance bands.
//! 2. Shadow-caster geometric LOD bias across CSM cascades.
//! 3. Blue-noise dithered cross-fade with zero `sin()` integer temporal Weyl scrambling.
//! 4. Animation / skinning update cadence LOD (`1`, `2`, `4`, `8`, or `0` culled).

/// Bitflags for expensive per-pixel material shader features controlled by distance LOD.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MaterialShaderLodFlags(pub u16);

impl MaterialShaderLodFlags {
    pub const NONE: Self = Self(0);
    pub const POM_HEIGHT: Self = Self(1 << 0);
    pub const MICRO_DETAIL: Self = Self(1 << 1);
    pub const CLEARCOAT: Self = Self(1 << 2);
    pub const IRIDESCENCE: Self = Self(1 << 3);
    pub const SUBSURFACE_SSS: Self = Self(1 << 4);
    pub const SHEEN: Self = Self(1 << 5);
    pub const ANISOTROPY: Self = Self(1 << 6);
    pub const TRANSMISSION: Self = Self(1 << 7);
    pub const SPECULAR_AA: Self = Self(1 << 8);
    pub const ALL: Self = Self(0x01FF);

    #[inline]
    pub const fn bits(self) -> u16 {
        self.0
    }

    #[inline]
    pub const fn from_bits_truncate(bits: u16) -> Self {
        Self(bits & Self::ALL.0)
    }

    #[inline]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[inline]
    pub const fn intersects(self, other: Self) -> bool {
        (self.0 & other.0) != 0
    }

    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[inline]
    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    #[inline]
    pub const fn difference(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    #[inline]
    pub const fn active_feature_count(self) -> u32 {
        (self.0 & Self::ALL.0).count_ones()
    }
}

/// Calibrated baseline material shader LOD distance bands in metres (`tier_scale == 1.0`).
pub const MATERIAL_LOD_BAND_DISTANCES_M: [f32; 4] = [12.0, 25.0, 50.0, 100.0];

/// Highest geometric LOD index admitted by shadow-caster biasing.
pub const MAX_SHADOW_CASTER_LOD: u8 = 4;

/// 4x4 ordered toroidal blue-noise rank lattice (all 16 values `0..=15` unique; zero clumping).
const BLUE_NOISE_4X4_RANK: [u8; 16] = [
     0,  8,  2, 10,
    12,  4, 14,  6,
     3, 11,  1,  9,
    15,  7, 13,  5,
];

/// Golden-ratio 32-bit Weyl multiplier `floor(2^32 / phi)` for integer temporal scrambling.
const GOLDEN_WEYL_U32: u32 = 0x9E37_79B9;

/// Returns the material LOD band index `0..=4` after applying `tier_scale`.
#[inline]
pub fn material_shader_lod_band(distance_m: f32, tier_scale: f32) -> u8 {
    if !distance_m.is_finite() {
        return 4;
    }
    let scale = if tier_scale.is_finite() && tier_scale > 0.0 {
        tier_scale.clamp(0.1, 4.0)
    } else {
        1.0
    };
    let effective_m = distance_m.max(0.0) / scale;
    if effective_m > MATERIAL_LOD_BAND_DISTANCES_M[3] {
        4
    } else if effective_m > MATERIAL_LOD_BAND_DISTANCES_M[2] {
        3
    } else if effective_m > MATERIAL_LOD_BAND_DISTANCES_M[1] {
        2
    } else if effective_m > MATERIAL_LOD_BAND_DISTANCES_M[0] {
        1
    } else {
        0
    }
}

/// Progressively strips expensive shader features at calibrated distance bands
/// (`> 12 m`, `> 25 m`, `> 50 m`, `> 100 m`), scaled by `tier_scale`.
#[inline]
pub fn resolve_material_shader_lod(
    distance_m: f32,
    tier_scale: f32,
    base_flags: MaterialShaderLodFlags,
) -> MaterialShaderLodFlags {
    let sanitized = MaterialShaderLodFlags::from_bits_truncate(base_flags.bits());
    let allowed = match material_shader_lod_band(distance_m, tier_scale) {
        0 => MaterialShaderLodFlags::ALL,
        1 => MaterialShaderLodFlags::ALL
            .difference(MaterialShaderLodFlags::POM_HEIGHT)
            .difference(MaterialShaderLodFlags::MICRO_DETAIL),
        2 => MaterialShaderLodFlags::CLEARCOAT
            .union(MaterialShaderLodFlags::SUBSURFACE_SSS)
            .union(MaterialShaderLodFlags::TRANSMISSION)
            .union(MaterialShaderLodFlags::SPECULAR_AA),
        3 => MaterialShaderLodFlags::TRANSMISSION.union(MaterialShaderLodFlags::SPECULAR_AA),
        _ => MaterialShaderLodFlags::SPECULAR_AA,
    };
    sanitized.intersection(allowed)
}

/// Biases shadow-caster geometric LOD toward `LOD1`/`LOD2` on outer CSM cascades
/// while keeping crisp `LOD0`/`LOD1` on cascade `0`.
#[inline]
pub fn shadow_caster_lod_bias(geo_lod: u8, cascade_index: u8) -> u8 {
    let clamped = geo_lod.min(MAX_SHADOW_CASTER_LOD);
    match cascade_index {
        0 => clamped,
        1 => clamped.saturating_add(1).clamp(1, MAX_SHADOW_CASTER_LOD),
        2 => clamped.saturating_add(1).max(2).min(MAX_SHADOW_CASTER_LOD),
        _ => clamped.saturating_add(2).max(2).min(MAX_SHADOW_CASTER_LOD),
    }
}

/// Computes complementary `(outgoing_fine_alpha, incoming_coarse_alpha)` cross-fade weights
/// across `[transition_start_m, transition_end_m]`, guaranteeing `fine + coarse == 1.0`.
#[inline]
pub fn lod_crossfade_dither_alpha(
    dist_m: f32,
    transition_start_m: f32,
    transition_end_m: f32,
) -> (f32, f32) {
    if !dist_m.is_finite() || !transition_start_m.is_finite() || !transition_end_m.is_finite() {
        return (0.0, 1.0);
    }
    if transition_end_m <= transition_start_m {
        return if dist_m < transition_start_m {
            (1.0, 0.0)
        } else {
            (0.0, 1.0)
        };
    }
    if dist_m <= transition_start_m {
        return (1.0, 0.0);
    }
    if dist_m >= transition_end_m {
        return (0.0, 1.0);
    }
    let span = transition_end_m - transition_start_m;
    let coarse = ((dist_m - transition_start_m) / span).clamp(0.0, 1.0);
    let fine = 1.0 - coarse;
    (fine, coarse)
}

/// Deterministic integer-only 4x4 blue-noise dither threshold in `[0.0, 1.0)` (zero `sin()`).
/// Matches WGSL `blue_noise_threshold_4x4_wgsl` bit-for-bit.
#[inline]
pub fn blue_noise_threshold_4x4(px: u32, py: u32, frame_index: u32) -> f32 {
    let x = px & 3;
    let y = py & 3;
    let idx = ((y << 2) | x) as usize;
    let base = (BLUE_NOISE_4X4_RANK[idx] as f32 + 0.5) * (1.0 / 16.0);
    let weyl = ((frame_index.wrapping_mul(GOLDEN_WEYL_U32)) >> 8) as f32 * (1.0 / 16_777_216.0);
    let sum = base + weyl;
    if sum >= 1.0 { sum - 1.0 } else { sum }
}

/// Returns `true` if a fragment with cross-fade coverage `alpha` survives dither testing.
#[inline]
pub fn crossfade_keep_pixel(alpha: f32, px: u32, py: u32, frame_index: u32) -> bool {
    if alpha >= 1.0 {
        return true;
    }
    if !alpha.is_finite() || alpha <= 0.0 {
        return false;
    }
    alpha > blue_noise_threshold_4x4(px, py, frame_index)
}

/// Selects animation/skinning update stride in frames:
/// - `1`: every frame
/// - `2`: every 2nd frame
/// - `4`: every 4th frame
/// - `8`: distant background cadence
/// - `0`: culled (do not evaluate skinning)
#[inline]
pub fn animation_skinning_lod_stride(dist_m: f32, screen_radius_px: f32, is_hero: bool) -> u32 {
    if !dist_m.is_finite() || !screen_radius_px.is_finite() || dist_m < 0.0 {
        return 0;
    }
    if is_hero {
        if dist_m > 320.0 || (screen_radius_px <= 1.5 && dist_m > 10.0) {
            0
        } else if dist_m <= 25.0 || screen_radius_px >= 48.0 {
            1
        } else if dist_m <= 60.0 || screen_radius_px >= 20.0 {
            2
        } else if dist_m <= 140.0 || screen_radius_px >= 8.0 {
            4
        } else {
            8
        }
    } else if dist_m > 160.0 || screen_radius_px <= 1.5 {
        0
    } else if (dist_m <= 15.0 && screen_radius_px >= 64.0)
        || (dist_m <= 10.0 && screen_radius_px >= 16.0)
    {
        1
    } else if dist_m <= 35.0 && screen_radius_px >= 24.0 {
        2
    } else if dist_m <= 75.0 && screen_radius_px >= 8.0 {
        4
    } else {
        8
    }
}

/// Staggers skinning evaluations across frames using an entity phase offset.
#[inline]
pub const fn should_evaluate_skinning(frame_index: u32, entity_phase: u32, stride: u32) -> bool {
    match stride {
        0 => false,
        1 => true,
        _ => frame_index.wrapping_add(entity_phase) % stride == 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn material_shader_lod_progressively_strips_features() {
        let full = MaterialShaderLodFlags::ALL;
        let b0 = resolve_material_shader_lod(5.0, 1.0, full);
        let b1 = resolve_material_shader_lod(18.0, 1.0, full);
        let b2 = resolve_material_shader_lod(35.0, 1.0, full);
        let b3 = resolve_material_shader_lod(75.0, 1.0, full);
        let b4 = resolve_material_shader_lod(150.0, 1.0, full);

        assert_eq!(b0, full);
        assert!(!b1.contains(MaterialShaderLodFlags::POM_HEIGHT));
        assert!(!b1.contains(MaterialShaderLodFlags::MICRO_DETAIL));
        assert!(b1.contains(MaterialShaderLodFlags::CLEARCOAT));
        assert!(!b2.contains(MaterialShaderLodFlags::IRIDESCENCE));
        assert!(!b2.contains(MaterialShaderLodFlags::ANISOTROPY));
        assert!(!b2.contains(MaterialShaderLodFlags::SHEEN));
        assert!(!b3.contains(MaterialShaderLodFlags::CLEARCOAT));
        assert!(!b3.contains(MaterialShaderLodFlags::SUBSURFACE_SSS));
        assert!(b3.contains(MaterialShaderLodFlags::TRANSMISSION));
        assert_eq!(b4, MaterialShaderLodFlags::SPECULAR_AA);

        assert!(b0.active_feature_count() > b1.active_feature_count());
        assert!(b1.active_feature_count() > b2.active_feature_count());
        assert!(b2.active_feature_count() > b3.active_feature_count());
        assert!(b3.active_feature_count() > b4.active_feature_count());

        assert_eq!(resolve_material_shader_lod(20.0, 2.0, full), full);
        assert_eq!(resolve_material_shader_lod(f32::NAN, 1.0, full), MaterialShaderLodFlags::SPECULAR_AA);
    }

    #[test]
    fn shadow_caster_lod_bias_is_monotonic_and_cascade_aware() {
        assert_eq!(shadow_caster_lod_bias(0, 0), 0);
        assert_eq!(shadow_caster_lod_bias(1, 0), 1);
        assert_eq!(shadow_caster_lod_bias(0, 1), 1);
        assert_eq!(shadow_caster_lod_bias(1, 1), 2);
        assert_eq!(shadow_caster_lod_bias(0, 2), 2);
        assert_eq!(shadow_caster_lod_bias(0, 3), 2);
        assert_eq!(shadow_caster_lod_bias(2, 3), 4);
        assert_eq!(shadow_caster_lod_bias(4, 3), 4);
        assert_eq!(shadow_caster_lod_bias(99, 99), MAX_SHADOW_CASTER_LOD);

        for g in 0u8..=MAX_SHADOW_CASTER_LOD {
            let mut prev = shadow_caster_lod_bias(g, 0);
            for c in 1u8..=4 {
                let next = shadow_caster_lod_bias(g, c);
                assert!(next >= prev && next >= g && next <= MAX_SHADOW_CASTER_LOD);
                prev = next;
            }
        }
    }

    #[test]
    fn crossfade_alphas_partition_unity_and_blue_noise_covers_4x4_uniformly() {
        assert_eq!(lod_crossfade_dither_alpha(10.0, 20.0, 30.0), (1.0, 0.0));
        assert_eq!(lod_crossfade_dither_alpha(35.0, 20.0, 30.0), (0.0, 1.0));
        let (fine, coarse) = lod_crossfade_dither_alpha(22.5, 20.0, 30.0);
        assert!((fine - 0.75).abs() < 1e-6);
        assert!((coarse - 0.25).abs() < 1e-6);
        assert!((fine + coarse - 1.0).abs() < 1e-6);

        assert_eq!(lod_crossfade_dither_alpha(19.0, 20.0, 20.0), (1.0, 0.0));
        assert_eq!(lod_crossfade_dither_alpha(20.0, 20.0, 20.0), (0.0, 1.0));
        assert_eq!(lod_crossfade_dither_alpha(f32::NAN, 20.0, 30.0), (0.0, 1.0));

        let mut seen = [false; 16];
        for py in 0..4 {
            for px in 0..4 {
                let t = blue_noise_threshold_4x4(px, py, 0);
                assert!((0.0..1.0).contains(&t));
                let bin = (t * 16.0).floor() as usize;
                assert!(!seen[bin], "duplicate threshold bin {bin}");
                seen[bin] = true;
            }
        }
        assert!(seen.into_iter().all(|v| v));

        let mut kept = 0u32;
        for py in 0..4 {
            for px in 0..4 {
                let t = blue_noise_threshold_4x4(px, py, 7);
                assert!((0.0..1.0).contains(&t));
                if crossfade_keep_pixel(0.5, px, py, 0) {
                    kept += 1;
                }
            }
        }
        assert_eq!(kept, 8);
        assert!(crossfade_keep_pixel(1.0, 0, 0, 3));
        assert!(!crossfade_keep_pixel(0.0, 0, 0, 3));
    }

    #[test]
    fn animation_skinning_lod_stride_covers_all_tiers_and_culling() {
        assert_eq!(animation_skinning_lod_stride(8.0, 80.0, false), 1);
        assert_eq!(animation_skinning_lod_stride(25.0, 32.0, false), 2);
        assert_eq!(animation_skinning_lod_stride(55.0, 14.0, false), 4);
        assert_eq!(animation_skinning_lod_stride(110.0, 6.0, false), 8);
        assert_eq!(animation_skinning_lod_stride(180.0, 20.0, false), 0);
        assert_eq!(animation_skinning_lod_stride(12.0, 1.0, false), 0);

        assert_eq!(animation_skinning_lod_stride(20.0, 30.0, true), 1);
        assert_eq!(animation_skinning_lod_stride(50.0, 24.0, true), 2);
        assert_eq!(animation_skinning_lod_stride(100.0, 12.0, true), 4);
        assert_eq!(animation_skinning_lod_stride(200.0, 4.0, true), 8);
        assert_eq!(animation_skinning_lod_stride(350.0, 4.0, true), 0);
        assert_eq!(animation_skinning_lod_stride(f32::NAN, 10.0, true), 0);

        assert!(!should_evaluate_skinning(0, 0, 0));
        assert!(should_evaluate_skinning(5, 3, 1));
        assert!(should_evaluate_skinning(4, 0, 4));
        assert!(!should_evaluate_skinning(5, 0, 4));
        assert!(should_evaluate_skinning(5, 3, 4));
    }
}
