// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Deterministic zero-float `Q16.16` 64x64 4-view rasterizer (3 perspective + 1 ortho top-down)
//! with alpha-cutout silhouette masking, normal orientation checks, transient `.emf` solar heating,
//! and 8x8 windowed 3-scale MS-SSIM.

use alloc::vec;
use alloc::vec::Vec;
use serde::{Deserialize, Serialize};

pub const Q16_ONE: i64 = 1 << 16;
pub const PARITY_RASTER_SIDE: usize = 64;
pub const MIN_SILHOUETTE_IOU_BPS: u32 = 9_200;
pub const MIN_DEPTH_IOU_BPS: u32 = 9_200;
pub const MIN_MS_SSIM_BPS: u32 = 8_800;
const DEPTH_MAX_Q16: i64 = 1_000_000 * Q16_ONE;
const MIN_DEPTH_TOL_Q16: i64 = Q16_ONE / 32; // ~0.031 m

#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ParityView { FrontElevation, Isometric34, OrthoTopDown, HeroCloseUp }

pub const ALL_PARITY_VIEWS: [ParityView; 4] = [
    ParityView::FrontElevation, ParityView::Isometric34, ParityView::OrthoTopDown, ParityView::HeroCloseUp,
];

/// Pure-integer fixed-point scene node representation (`Q16.16` spatial, `bps` optical).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedNode {
    pub center_q16: [i64; 3],
    pub half_extents_q16: [i64; 3],
    pub quat_q16: [i64; 4],
    pub normal_sign: i64,
    pub albedo_bps: i64,
    pub absorptivity_bps: i64,
    pub emissivity_bps: i64,
    pub transmittance_bps: i64,
    pub specific_heat_j_kg_k: i64,
    pub is_foliage_cutout: bool,
    pub cutout_active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedCameraRig {
    pub center_q16: [i64; 3],
    pub radius_q16: i64,
    pub sun_dir_q16: [i64; 3],
    pub hero_center_q16: [i64; 3],
    pub hero_radius_q16: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ViewFrameBuffer {
    pub view: ParityView,
    pub side: usize,
    pub silhouette: Vec<u8>,
    pub linear_depth_q16: Vec<i64>,
    pub luma_bps: Vec<u16>,
    pub inverted_normal_pixels: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewParityMetrics {
    pub view: ParityView,
    pub silhouette_iou_bps: u32,
    pub depth_iou_bps: u32,
    pub ms_ssim_bps: u32,
    pub ref_foreground_pixels: usize,
    pub cand_foreground_pixels: usize,
    pub inverted_normal_pixels: usize,
    pub passed: bool,
}

#[inline]
pub const fn isqrt_u128(n: u128) -> u128 {
    if n < 2 { return n; }
    let mut bit = 1u128 << ((127 - n.leading_zeros()) & !1);
    let (mut rem, mut res) = (n, 0u128);
    while bit != 0 {
        if rem >= res + bit { rem -= res + bit; res = (res >> 1) + bit; } else { res >>= 1; }
        bit >>= 2;
    }
    res
}

#[inline]
fn mul_q16(a: i64, b: i64) -> i64 { ((a as i128 * b as i128) >> 16) as i64 }

#[inline]
fn div_q16(a: i64, b: i64) -> i64 {
    if b == 0 { return 0; }
    (((a as i128) << 16) / (b as i128)).clamp(i64::MIN as i128 / 4, i64::MAX as i128 / 4) as i64
}

#[inline]
fn dot3_q16(a: [i64; 3], b: [i64; 3]) -> i64 {
    ((a[0] as i128 * b[0] as i128 + a[1] as i128 * b[1] as i128 + a[2] as i128 * b[2] as i128) >> 16) as i64
}

#[inline]
fn cross3_q16(a: [i64; 3], b: [i64; 3]) -> [i64; 3] {
    [
        ((a[1] as i128 * b[2] as i128 - a[2] as i128 * b[1] as i128) >> 16) as i64,
        ((a[2] as i128 * b[0] as i128 - a[0] as i128 * b[2] as i128) >> 16) as i64,
        ((a[0] as i128 * b[1] as i128 - a[1] as i128 * b[0] as i128) >> 16) as i64,
    ]
}

#[inline]
pub fn norm3_q16(v: [i64; 3]) -> [i64; 3] {
    let mag_sq = (v[0] as i128) * (v[0] as i128) + (v[1] as i128) * (v[1] as i128) + (v[2] as i128) * (v[2] as i128);
    if mag_sq == 0 { return [0, 0, Q16_ONE]; }
    let mag = isqrt_u128(mag_sq as u128) as i128;
    if mag == 0 { return [0, 0, Q16_ONE]; }
    [
        (((v[0] as i128) << 16) / mag) as i64,
        (((v[1] as i128) << 16) / mag) as i64,
        (((v[2] as i128) << 16) / mag) as i64,
    ]
}

#[inline]
fn norm_quat_q16(q: [i64; 4]) -> Option<[i64; 4]> {
    let mut sq = 0i128;
    for v in q {
        let c = v as i128;
        sq = sq.checked_add(c.checked_mul(c)?)?;
    }
    if sq <= 0 { return None; }
    let norm = isqrt_u128(sq as u128) as i128;
    if norm == 0 { return None; }
    Some([
        (((q[0] as i128) << 16) / norm) as i64,
        (((q[1] as i128) << 16) / norm) as i64,
        (((q[2] as i128) << 16) / norm) as i64,
        (((q[3] as i128) << 16) / norm) as i64,
    ])
}

#[inline]
fn quat_rot_q16(q: [i64; 4], v: [i64; 3]) -> [i64; 3] {
    let u = [q[0], q[1], q[2]];
    let t = cross3_q16(u, v);
    let t2 = [t[0] * 2, t[1] * 2, t[2] * 2];
    let ct = cross3_q16(u, t2);
    [
        v[0] + mul_q16(q[3], t2[0]) + ct[0],
        v[1] + mul_q16(q[3], t2[1]) + ct[1],
        v[2] + mul_q16(q[3], t2[2]) + ct[2],
    ]
}

/// Deterministic integer foliage alpha-cutout mask in local hit-face UV coordinates.
fn alpha_cutout_opaque(hit_local: [i64; 3], half: [i64; 3], hit_ax: usize, node: &FixedNode) -> bool {
    if !node.is_foliage_cutout || !node.cutout_active {
        return true;
    }
    let (u_ax, v_ax) = match hit_ax { 0 => (1, 2), 1 => (0, 2), _ => (0, 1) };
    let u_span = (half[u_ax] * 2).max(1);
    let v_span = (half[v_ax] * 2).max(1);
    let u_cell = (((hit_local[u_ax] + half[u_ax]).clamp(0, u_span) as i128 * 8) / u_span as i128).clamp(0, 7);
    let v_cell = (((hit_local[v_ax] + half[v_ax]).clamp(0, v_span) as i128 * 8) / v_span as i128).clamp(0, 7);
    // Punch open-crown falcate canopy perforations inside interior UV cells.
    !((u_cell > 0 && u_cell < 7 && v_cell > 0 && v_cell < 7) && ((u_cell + v_cell) & 3) == 0)
}

fn ray_obb_q16(ro: [i64; 3], rd: [i64; 3], node: &FixedNode) -> Option<(i64, [i64; 3], bool)> {
    let qn = norm_quat_q16(node.quat_q16)?;
    let qc = [-qn[0], -qn[1], -qn[2], qn[3]];
    let r_o = quat_rot_q16(qc, [ro[0] - node.center_q16[0], ro[1] - node.center_q16[1], ro[2] - node.center_q16[2]]);
    let r_d = quat_rot_q16(qc, rd);
    let (mut tmin, mut tmax, mut hit_ax, mut hit_sgn) = (-DEPTH_MAX_Q16, DEPTH_MAX_Q16, 0usize, 1i64);
    for ax in 0..3 {
        let h = node.half_extents_q16[ax].max(Q16_ONE / 20);
        if r_d[ax].abs() < 4 {
            if r_o[ax] < -h || r_o[ax] > h { return None; }
        } else {
            let mut t0 = div_q16(-h - r_o[ax], r_d[ax]);
            let mut t1 = div_q16(h - r_o[ax], r_d[ax]);
            let mut sgn = -1i64;
            if t0 > t1 { core::mem::swap(&mut t0, &mut t1); sgn = 1; }
            if t0 > tmin { tmin = t0; hit_ax = ax; hit_sgn = sgn; }
            if t1 < tmax { tmax = t1; }
            if tmin > tmax { return None; }
        }
    }
    let t_hit = if tmin >= 0 { tmin } else if tmax >= 0 { tmax } else { return None; };
    let hit_local = [r_o[0] + mul_q16(r_d[0], t_hit), r_o[1] + mul_q16(r_d[1], t_hit), r_o[2] + mul_q16(r_d[2], t_hit)];
    if !alpha_cutout_opaque(hit_local, node.half_extents_q16, hit_ax, node) {
        return None;
    }
    let mut n_loc = [0i64; 3];
    n_loc[hit_ax] = hit_sgn * Q16_ONE * node.normal_sign;
    let n_world = norm3_q16(quat_rot_q16(qn, n_loc));
    let inverted = dot3_q16(n_world, [-rd[0], -rd[1], -rd[2]]) < 0;
    Some((t_hit, n_world, inverted))
}

pub fn build_camera_rig(nodes: &[FixedNode], sun_dir_q16: [i64; 3]) -> FixedCameraRig {
    if nodes.is_empty() {
        return FixedCameraRig {
            center_q16: [0; 3], radius_q16: 2 * Q16_ONE, sun_dir_q16: norm3_q16(sun_dir_q16),
            hero_center_q16: [0; 3], hero_radius_q16: Q16_ONE,
        };
    }
    let (mut mn, mut mx) = ([i64::MAX / 4; 3], [i64::MIN / 4; 3]);
    for n in nodes {
        for i in 0..3 {
            mn[i] = mn[i].min(n.center_q16[i] - n.half_extents_q16[i]);
            mx[i] = mx[i].max(n.center_q16[i] + n.half_extents_q16[i]);
        }
    }
    let center_q16 = [(mn[0] + mx[0]) / 2, (mn[1] + mx[1]) / 2, (mn[2] + mx[2]) / 2];
    let d = [mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]];
    let diag = isqrt_u128((d[0] as i128).pow(2) as u128 + (d[1] as i128).pow(2) as u128 + (d[2] as i128).pow(2) as u128) as i64;
    let h0 = &nodes[0];
    let hd = [h0.half_extents_q16[0] * 2, h0.half_extents_q16[1] * 2, h0.half_extents_q16[2] * 2];
    let hdiag = isqrt_u128((hd[0] as i128).pow(2) as u128 + (hd[1] as i128).pow(2) as u128 + (hd[2] as i128).pow(2) as u128) as i64;
    FixedCameraRig {
        center_q16, radius_q16: (diag / 2).max(Q16_ONE), sun_dir_q16: norm3_q16(sun_dir_q16),
        hero_center_q16: h0.center_q16, hero_radius_q16: (hdiag / 2).max(Q16_ONE / 2),
    }
}

pub fn render_4_views_fixed(nodes: &[FixedNode], rig: &FixedCameraRig, side: usize) -> Vec<ViewFrameBuffer> {
    ALL_PARITY_VIEWS.iter().map(|&view| {
        let (target, rad, fwd, up_hint, perspective, span_mul_q16) = match view {
            ParityView::FrontElevation => (rig.center_q16, rig.radius_q16, [0, 0, -Q16_ONE], [0, Q16_ONE, 0], true, (Q16_ONE * 12) / 5),
            ParityView::Isometric34 => (rig.center_q16, rig.radius_q16, norm3_q16([-Q16_ONE, -(Q16_ONE * 7) / 10, -Q16_ONE]), [0, Q16_ONE, 0], true, (Q16_ONE * 13) / 5),
            ParityView::OrthoTopDown => (rig.center_q16, rig.radius_q16, [0, -Q16_ONE, 0], [0, 0, -Q16_ONE], false, (Q16_ONE * 12) / 5),
            ParityView::HeroCloseUp => (rig.hero_center_q16, rig.hero_radius_q16, norm3_q16([-(Q16_ONE * 35) / 100, -(Q16_ONE * 25) / 100, -(Q16_ONE * 90) / 100]), [0, Q16_ONE, 0], true, (Q16_ONE * 5) / 4),
        };
        let right = norm3_q16(cross3_q16(fwd, up_hint));
        let up = norm3_q16(cross3_q16(right, fwd));
        let span = mul_q16(rad, span_mul_q16);
        let cam_dist = rad * 4;
        let cam_pos = [
            target[0] - mul_q16(fwd[0], cam_dist),
            target[1] - mul_q16(fwd[1], cam_dist),
            target[2] - mul_q16(fwd[2], cam_dist),
        ];
        let focal_q16 = (rad * 7) / 2;
        let side_i = side as i64;
        let (mut sil, mut depth, mut luma) = (vec![0u8; side * side], vec![0i64; side * side], vec![200u16; side * side]);
        let mut inverted_normal_pixels = 0usize;
        for y in 0..side {
            let py = (((side_i - 1 - 2 * (y as i64)) * Q16_ONE) / (2 * side_i)) as i64;
            let v = mul_q16(py, span);
            for x in 0..side {
                let px = (((2 * (x as i64) + 1 - side_i) * Q16_ONE) / (2 * side_i)) as i64;
                let u = mul_q16(px, span);
                let (ro, rd) = if perspective {
                    let dir = [
                        mul_q16(fwd[0], focal_q16) + mul_q16(right[0], u) + mul_q16(up[0], v),
                        mul_q16(fwd[1], focal_q16) + mul_q16(right[1], u) + mul_q16(up[1], v),
                        mul_q16(fwd[2], focal_q16) + mul_q16(right[2], u) + mul_q16(up[2], v),
                    ];
                    (cam_pos, norm3_q16(dir))
                } else {
                    (
                        [cam_pos[0] + mul_q16(right[0], u) + mul_q16(up[0], v),
                         cam_pos[1] + mul_q16(right[1], u) + mul_q16(up[1], v),
                         cam_pos[2] + mul_q16(right[2], u) + mul_q16(up[2], v)],
                        fwd,
                    )
                };
                let (mut best_t, mut best_inv, mut hit) = (DEPTH_MAX_Q16, false, false);
                let idx = y * side + x;
                for node in nodes {
                    if let Some((t, nrm, inv)) = ray_obb_q16(ro, rd, node) {
                        if t < best_t {
                            best_t = t; best_inv = inv; hit = true;
                            let ndotl = dot3_q16(nrm, rig.sun_dir_q16).max(0);
                            let shade_bps = 1_500 + ((ndotl as i128 * 8_500) / Q16_ONE as i128) as i64;
                            let lm = ((node.albedo_bps as i128 * shade_bps as i128) / 10_000).clamp(0, 10_000) as u16;
                            sil[idx] = 1;
                            depth[idx] = t;
                            luma[idx] = lm;
                        }
                    }
                }
                if hit && best_inv { inverted_normal_pixels += 1; }
            }
        }
        ViewFrameBuffer { view, side, silhouette: sil, linear_depth_q16: depth, luma_bps: luma, inverted_normal_pixels }
    }).collect()
}

fn downsample_2x2_u16(buf: &[u16], side: usize) -> Vec<u16> {
    let half = side / 2;
    let mut out = Vec::with_capacity(half * half);
    for y in 0..half {
        for x in 0..half {
            let i = (y * 2) * side + x * 2;
            let avg = (buf[i] as u32 + buf[i + 1] as u32 + buf[i + side] as u32 + buf[i + side + 1] as u32) / 4;
            out.push(avg as u16);
        }
    }
    out
}

/// Pure-integer 8x8 windowed SSIM in basis points (`0..=10_000`).
fn ssim_windowed_8x8_bps(a: &[u16], b: &[u16], side: usize) -> u32 {
    const C1: i128 = 10_000;  // (0.01 * 10_000)^2
    const C2: i128 = 90_000;  // (0.03 * 10_000)^2
    let win = if side >= 8 { 8 } else { side.max(1) };
    let blocks = side / win;
    let mut total_bps = 0u128;
    let mut count = 0u128;
    let n = (win * win) as i128;
    for by in 0..blocks {
        for bx in 0..blocks {
            let (mut sa, mut sb) = (0i128, 0i128);
            for dy in 0..win {
                let row = (by * win + dy) * side + bx * win;
                for dx in 0..win { sa += a[row + dx] as i128; sb += b[row + dx] as i128; }
            }
            let (ma, mb) = (sa / n, sb / n);
            let (mut va, mut vb, mut cov) = (0i128, 0i128, 0i128);
            for dy in 0..win {
                let row = (by * win + dy) * side + bx * win;
                for dx in 0..win {
                    let da = a[row + dx] as i128 - ma;
                    let db = b[row + dx] as i128 - mb;
                    va += da * da; vb += db * db; cov += da * db;
                }
            }
            va /= n; vb /= n; cov /= n;
            let num_c = (2 * cov + C2).max(0);
            let num = (2 * ma * mb + C1) * num_c;
            let den = (ma * ma + mb * mb + C1) * (va + vb + C2);
            let ssim = if den <= 0 { 0 } else { ((num * 10_000) / den).clamp(0, 10_000) };
            total_bps += ssim as u128;
            count += 1;
        }
    }
    if count == 0 { 0 } else { (total_bps / count) as u32 }
}

/// Compares two rendered views with empty-silhouette rejection, scale-relative depth tolerance,
/// normal orientation check, and 8x8 windowed 3-scale MS-SSIM.
pub fn compare_view_buffers(a: &ViewFrameBuffer, b: &ViewFrameBuffer) -> ViewParityMetrics {
    let (mut inter, mut uni, mut d_match, mut ref_fg, mut cand_fg) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for i in 0..a.silhouette.len() {
        let (sa, sb) = (a.silhouette[i] > 0, b.silhouette[i] > 0);
        if sa { ref_fg += 1; }
        if sb { cand_fg += 1; }
        if sa && sb {
            inter += 1;
            let tol = ((a.linear_depth_q16[i].abs().max(Q16_ONE) * 300) / 10_000).max(MIN_DEPTH_TOL_Q16);
            if (a.linear_depth_q16[i] - b.linear_depth_q16[i]).abs() <= tol { d_match += 1; }
        }
        if sa || sb { uni += 1; }
    }
    let inv_total = a.inverted_normal_pixels + b.inverted_normal_pixels;
    if uni == 0 || ref_fg == 0 || cand_fg == 0 {
        return ViewParityMetrics {
            view: a.view, silhouette_iou_bps: 0, depth_iou_bps: 0, ms_ssim_bps: 0,
            ref_foreground_pixels: ref_fg, cand_foreground_pixels: cand_fg,
            inverted_normal_pixels: inv_total, passed: false,
        };
    }
    let sil_iou_bps = ((inter as u64 * 10_000) / uni as u64) as u32;
    let depth_iou_bps = ((d_match as u64 * 10_000) / uni as u64) as u32;
    let s0 = ssim_windowed_8x8_bps(&a.luma_bps, &b.luma_bps, a.side);
    let (a1, b1) = (downsample_2x2_u16(&a.luma_bps, a.side), downsample_2x2_u16(&b.luma_bps, b.side));
    let s1 = ssim_windowed_8x8_bps(&a1, &b1, a.side / 2);
    let (a2, b2) = (downsample_2x2_u16(&a1, a.side / 2), downsample_2x2_u16(&b1, b.side / 2));
    let s2 = ssim_windowed_8x8_bps(&a2, &b2, a.side / 4);
    let ms_ssim_bps = (5 * s0 + 3 * s1 + 2 * s2) / 10;
    let passed = sil_iou_bps >= MIN_SILHOUETTE_IOU_BPS
        && depth_iou_bps >= MIN_DEPTH_IOU_BPS
        && ms_ssim_bps >= MIN_MS_SSIM_BPS
        && inv_total == 0;
    ViewParityMetrics {
        view: a.view, silhouette_iou_bps: sil_iou_bps, depth_iou_bps, ms_ssim_bps,
        ref_foreground_pixels: ref_fg, cand_foreground_pixels: cand_fg,
        inverted_normal_pixels: inv_total, passed,
    }
}

/// 4-step pure-integer transient solar heating step returning temperature rise in millikelvin (`mK`).
pub fn transient_solar_heating_delta_mk(node: &FixedNode, irradiance_wm2: i64) -> i64 {
    if node.specific_heat_j_kg_k <= 0 || irradiance_wm2 <= 0 { return 0; }
    let q_abs_mw = (node.absorptivity_bps as i128 * irradiance_wm2 as i128 * 1_000) / 10_000;
    let mut delta_mk = 0i128;
    for _ in 0..4 {
        let q_loss_mw = (8 * node.emissivity_bps as i128 * delta_mk) / 10_000;
        delta_mk += ((q_abs_mw - q_loss_mw) * 15) / node.specific_heat_j_kg_k as i128;
    }
    delta_mk.max(0) as i64
}
