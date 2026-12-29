// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Canonical reusable implementation supplied by Etalon plus R1-C shadow cache math helpers.

pub use etalon_render::shadow_math::*;

/// Angular distance in radians between two sun direction vectors.
/// Fails closed to `PI` on zero-length or non-finite inputs so invalid updates always refresh.
#[inline]
pub fn sun_angle_delta_rad(a: [f32; 3], b: [f32; 3]) -> f32 {
    if a.iter().chain(b.iter()).any(|v| !v.is_finite()) {
        return core::f32::consts::PI;
    }
    let la = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
    let lb = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt();
    if la <= 1.0e-6 || lb <= 1.0e-6 {
        return core::f32::consts::PI;
    }
    let dot = (a[0] * b[0] + a[1] * b[1] + a[2] * b[2]) / (la * lb);
    dot.clamp(-1.0, 1.0).acos()
}

/// Returns the texel-snapped world step size for a given orthographic cascade half-extent and map resolution.
#[inline]
pub fn cascade_texel_world_size(half_extent: f32, resolution: u32) -> f32 {
    if !half_extent.is_finite() || half_extent <= 0.0 {
        return 0.0;
    }
    (2.0 * half_extent) / resolution.max(1) as f32
}
