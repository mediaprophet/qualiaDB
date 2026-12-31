//! Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0.
//!
//! Exact `4x4` column-major matrix inversion (`f64` cofactors) and screen-to-world ray
//! unprojection helpers split from `portal_camera_ext.rs`.

/// Exact `4x4` column-major matrix inversion (`f64` cofactors to eliminate catastrophic cancellation
/// across large far-plane ratios).
pub fn invert_mat4_col_f64(m: [[f32; 4]; 4]) -> Option<[[f32; 4]; 4]> {
    let mut a = [0.0_f64; 16];
    for c in 0..4 {
        for r in 0..4 {
            let v = f64::from(m[c][r]);
            if !v.is_finite() {
                return None;
            }
            a[c * 4 + r] = v;
        }
    }
    let s0 = a[0] * a[5] - a[4] * a[1];
    let s1 = a[0] * a[6] - a[4] * a[2];
    let s2 = a[0] * a[7] - a[4] * a[3];
    let s3 = a[1] * a[6] - a[5] * a[2];
    let s4 = a[1] * a[7] - a[5] * a[3];
    let s5 = a[2] * a[7] - a[6] * a[3];

    let c5 = a[10] * a[15] - a[14] * a[11];
    let c4 = a[9] * a[15] - a[13] * a[11];
    let c3 = a[9] * a[14] - a[13] * a[10];
    let c2 = a[8] * a[15] - a[12] * a[11];
    let c1 = a[8] * a[14] - a[12] * a[10];
    let c0 = a[8] * a[13] - a[12] * a[9];

    let det = s0 * c5 - s1 * c4 + s2 * c3 + s3 * c2 - s4 * c1 + s5 * c0;
    if !det.is_finite() || det.abs() < 1.0e-18 {
        return None;
    }
    let inv_det = 1.0 / det;
    let inv = [
        [
            ((a[5] * c5 - a[6] * c4 + a[7] * c3) * inv_det) as f32,
            ((-a[1] * c5 + a[2] * c4 - a[3] * c3) * inv_det) as f32,
            ((a[13] * s5 - a[14] * s4 + a[15] * s3) * inv_det) as f32,
            ((-a[9] * s5 + a[10] * s4 - a[11] * s3) * inv_det) as f32,
        ],
        [
            ((-a[4] * c5 + a[6] * c2 - a[7] * c1) * inv_det) as f32,
            ((a[0] * c5 - a[2] * c2 + a[3] * c1) * inv_det) as f32,
            ((-a[12] * s5 + a[14] * s2 - a[15] * s1) * inv_det) as f32,
            ((a[8] * s5 - a[10] * s2 + a[11] * s1) * inv_det) as f32,
        ],
        [
            ((a[4] * c4 - a[5] * c2 + a[7] * c0) * inv_det) as f32,
            ((-a[0] * c4 + a[1] * c2 - a[3] * c0) * inv_det) as f32,
            ((a[12] * s4 - a[13] * s2 + a[15] * s0) * inv_det) as f32,
            ((-a[8] * s4 + a[9] * s2 - a[11] * s0) * inv_det) as f32,
        ],
        [
            ((-a[4] * c3 + a[5] * c1 - a[6] * c0) * inv_det) as f32,
            ((a[0] * c3 - a[1] * c1 + a[2] * c0) * inv_det) as f32,
            ((-a[12] * s3 + a[13] * s1 - a[14] * s0) * inv_det) as f32,
            ((a[8] * s3 - a[9] * s1 + a[10] * s0) * inv_det) as f32,
        ],
    ];
    Some(inv)
}

#[inline]
fn unproject_point(inv_vp: [[f32; 4]; 4], ndc: [f32; 3]) -> Option<[f32; 3]> {
    let mut clip = [0.0_f64; 4];
    let p = [f64::from(ndc[0]), f64::from(ndc[1]), f64::from(ndc[2]), 1.0];
    for r in 0..4 {
        clip[r] = f64::from(inv_vp[0][r]) * p[0]
            + f64::from(inv_vp[1][r]) * p[1]
            + f64::from(inv_vp[2][r]) * p[2]
            + f64::from(inv_vp[3][r]) * p[3];
    }
    if !clip[3].is_finite() || clip[3].abs() < 1.0e-12 {
        return None;
    }
    let inv_w = 1.0 / clip[3];
    Some([
        (clip[0] * inv_w) as f32,
        (clip[1] * inv_w) as f32,
        (clip[2] * inv_w) as f32,
    ])
}

/// Unprojects viewport pixel `(px_x, px_y)` in `[0..width] x [0..height]` into a world-space ray
/// `[ox, oy, oz, dx, dy, dz]` using the exact active `view_projection` matrix.
pub fn unproject_screen_ray_from_vp(
    view_projection: [[f32; 4]; 4],
    fallback_eye: [f32; 3],
    fallback_forward: [f32; 3],
    px_x: f32,
    px_y: f32,
    width: u32,
    height: u32,
) -> [f32; 6] {
    unproject_screen_ray_from_vp_with_reverse_z(
        view_projection,
        fallback_eye,
        fallback_forward,
        px_x,
        px_y,
        width,
        height,
        false,
    )
}

/// Unprojects viewport pixel `(px_x, px_y)` into `[ox, oy, oz, dx, dy, dz]`, selecting NDC depth
/// planes `(1.0 -> 0.5)` when `reverse_z_infinite` is active or `(0.0 -> 0.5)` for standard `[0, 1]`.
#[allow(clippy::too_many_arguments)]
pub fn unproject_screen_ray_from_vp_with_reverse_z(
    view_projection: [[f32; 4]; 4],
    fallback_eye: [f32; 3],
    fallback_forward: [f32; 3],
    px_x: f32,
    px_y: f32,
    width: u32,
    height: u32,
    reverse_z_infinite: bool,
) -> [f32; 6] {
    let w = width.max(1) as f32;
    let h = height.max(1) as f32;
    let sx = if px_x.is_finite() { px_x } else { 0.5 * w };
    let sy = if px_y.is_finite() { px_y } else { 0.5 * h };
    let ndc_x = (2.0 * sx / w) - 1.0;
    let ndc_y = 1.0 - (2.0 * sy / h);
    let z_near = if reverse_z_infinite { 1.0 } else { 0.0 };

    if let Some(inv_vp) = invert_mat4_col_f64(view_projection) {
        if let (Some(p_near), Some(p_mid)) = (
            unproject_point(inv_vp, [ndc_x, ndc_y, z_near]),
            unproject_point(inv_vp, [ndc_x, ndc_y, 0.5]),
        ) {
            let raw = [
                p_mid[0] - p_near[0],
                p_mid[1] - p_near[1],
                p_mid[2] - p_near[2],
            ];
            let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt();
            if len.is_finite() && len > 1.0e-8 {
                let inv = 1.0 / len;
                return [
                    p_near[0],
                    p_near[1],
                    p_near[2],
                    raw[0] * inv,
                    raw[1] * inv,
                    raw[2] * inv,
                ];
            }
        }
    }
    [
        fallback_eye[0],
        fallback_eye[1],
        fallback_eye[2],
        fallback_forward[0],
        fallback_forward[1],
        fallback_forward[2],
    ]
}
