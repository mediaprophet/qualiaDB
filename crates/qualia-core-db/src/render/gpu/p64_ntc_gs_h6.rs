// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Tier-3 matrix-accelerated `.p64` NTC latent material decoders, 4DGS temporal
//! slicing, `visbuffer_autodiff` inverse-rendering gradient checks, and `H6`
//! deterministic headless multi-GPU film export scheduling.
//! Paired with `etalon-render/src/shaders/ntc_gs_autodiff.wgsl`.

use bytemuck::{Pod, Zeroable};
use core::f32::consts::PI;

const INV_PI: f32 = 1.0 / PI;
const SH_C0: f32 = 0.28209479;
const SH_C1: f32 = 0.48860251;
const POW_EPS: f32 = 1.0e-6;

pub const NTC_ACT_RELU: u32 = 0;
pub const NTC_ACT_LEAKY_RELU: u32 = 1;
pub const NTC_ACT_GELU: u32 = 2;

#[inline] fn fin32(x: f32, fb: f32) -> f32 { if x.is_finite() && x.abs() <= 1.0e20 { x } else { fb } }
#[inline] fn safe_exp(x: f32) -> f32 { fin32(x, 0.0).clamp(-40.0, 40.0).exp() }
#[inline] fn sigmoid(x: f32) -> f32 { 1.0 / (1.0 + safe_exp(-x)) }
#[inline] fn safe_pow(b: f32, e: f32) -> f32 { fin32(b, POW_EPS).clamp(POW_EPS, 1.0e12).powf(fin32(e, 1.0).clamp(-16.0, 64.0)) }

#[inline]
fn norm3_or(v: [f32; 3], fb: [f32; 3]) -> [f32; 3] {
    let s = [fin32(v[0], fb[0]), fin32(v[1], fb[1]), fin32(v[2], fb[2])];
    let m2 = s[0] * s[0] + s[1] * s[1] + s[2] * s[2];
    if m2.is_finite() && m2 > 1.0e-12 && m2 <= 1.0e38 {
        let inv = 1.0 / m2.sqrt();
        [s[0] * inv, s[1] * inv, s[2] * inv]
    } else { fb }
}

/// IEEE-754 binary16 decode matching WGSL `ntc_f16_to_f32` (NaN/Inf mapped to 0).
pub fn ntc_f16_to_f32(bits_in: u16) -> f32 {
    let bits = bits_in as u32;
    let sign_bit = (bits & 0x8000) << 16;
    let exp_bits = (bits >> 10) & 0x1f;
    let frac_bits = bits & 0x3ff;
    if exp_bits == 0x1f { return 0.0; }
    if exp_bits == 0 {
        if frac_bits == 0 { return f32::from_bits(sign_bit); }
        let s = if sign_bit != 0 { -1.0 } else { 1.0 };
        return s * (frac_bits as f32) * 5.960_464_5e-8;
    }
    fin32(f32::from_bits(sign_bit | ((exp_bits + 112) << 23) | (frac_bits << 13)), 0.0)
}

/// IEEE-754 binary16 encode (round-to-nearest-even) for `.p64` NTC latent MLP packing.
pub fn ntc_f32_to_f16(v: f32) -> u16 {
    if !v.is_finite() { return 0; }
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let mant = bits & 0x7f_ffff;
    if exp <= 0 {
        if exp < -10 { return sign; }
        let shift = (14 - exp) as u32;
        let sig = mant | 0x80_0000;
        let (trunc, rem, half) = (sig >> shift, sig & ((1u32 << shift) - 1), 1u32 << (shift - 1));
        return sign | ((trunc + ((rem > half || (rem == half && (trunc & 1) != 0)) as u32)) as u16);
    }
    if exp >= 31 { return sign | 0x7bff; }
    let (trunc, rem) = (mant >> 13, mant & 0x1fff);
    let rounded = trunc + ((rem > 0x1000 || (rem == 0x1000 && (trunc & 1) != 0)) as u32);
    if rounded == 0x400 {
        return if exp + 1 >= 31 { sign | 0x7bff } else { sign | (((exp + 1) as u16) << 10) };
    }
    sign | ((exp as u16) << 10) | (rounded as u16)
}

#[inline] fn unpack_f16_at(packed: u32, is_hi: bool) -> f32 { ntc_f16_to_f32(if is_hi { (packed >> 16) & 0xffff } else { packed & 0xffff } as u16) }

/// Hardware matrix-multiply execution path for `.p64` NTC / NRC tiny MLPs.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum AccelMatrixPath { CudaTensorCore = 0, MetalSimdGroup = 1, VulkanCoopMat = 2, PortableFallback = 3 }

impl AccelMatrixPath {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CudaTensorCore => "cuda-tensor-core",
            Self::MetalSimdGroup => "metal-simdgroup",
            Self::VulkanCoopMat => "vulkan-coopmat",
            Self::PortableFallback => "portable-fallback",
        }
    }
    pub const fn is_hardware_matrix(self) -> bool { !matches!(self, Self::PortableFallback) }
}

/// Selects the highest-throughput matrix accelerator path deterministically.
pub const fn select_matrix_accel_path(has_cuda_tensor_core: bool, has_metal_simdgroup: bool, has_vulkan_coop_mat: bool) -> AccelMatrixPath {
    if has_cuda_tensor_core { AccelMatrixPath::CudaTensorCore }
    else if has_metal_simdgroup { AccelMatrixPath::MetalSimdGroup }
    else if has_vulkan_coop_mat { AccelMatrixPath::VulkanCoopMat }
    else { AccelMatrixPath::PortableFallback }
}

/// Descriptor for a quantized `.p64` NTC latent material tile (40 B, zero implicit padding).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct NtcLatentTileDesc {
    pub width: u32, pub height: u32, pub tile_size: u32, pub act_mode: u32,
    pub byte_offset: u64, pub byte_len: u64, pub latent_scale: f32, pub reserved: u32,
}

const _: () = assert!(core::mem::size_of::<NtcLatentTileDesc>() == 40);

impl NtcLatentTileDesc {
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.width == 0 || self.height == 0 || self.tile_size == 0 { return Err("ntc tile dimensions must be non-zero"); }
        if self.act_mode > NTC_ACT_GELU { return Err("ntc activation mode out of range"); }
        if !self.latent_scale.is_finite() || self.latent_scale <= 0.0 || self.latent_scale > 16.0 { return Err("ntc latent_scale must be in (0, 16]"); }
        let min_bytes = (self.width as u64).checked_mul(self.height as u64).and_then(|px| px.checked_mul(4)).ok_or("ntc byte length overflow")?;
        if self.byte_len < min_bytes { return Err("ntc byte_len smaller than packed latent texels"); }
        Ok(())
    }
}

/// Packed binary16 weights matching WGSL `NtcMlpWeightsF16` (8 -> 8 -> 8 -> 8).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NtcMlpWeightsF16Cpu {
    pub w1: [u32; 32], pub b1: [u32; 4], pub w2: [u32; 32], pub b2: [u32; 4],
    pub w3: [u32; 32], pub b3: [u32; 4], pub act_mode: u32, pub latent_scale: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NtcMaterialSampleCpu { pub albedo: [f32; 3], pub roughness: f32, pub normal_ts: [f32; 3], pub ao: f32 }

#[inline] fn tri_wave_u16(phase_in: u32) -> f32 {
    let p = phase_in & 0xffff;
    (if (p & 0x8000) != 0 { 0xffff - p } else { p } as f32) * (2.0 / 32767.0) - 1.0
}

#[inline]
fn uv_int_fourier4(uv: [f32; 2]) -> [f32; 4] {
    let (u, v) = (fin32(uv[0], 0.0), fin32(uv[1], 0.0));
    let pu = (((u - u.floor()).clamp(0.0, 0.999_985) * 65536.0) as u32) & 0xffff;
    let pv = (((v - v.floor()).clamp(0.0, 0.999_985) * 65536.0) as u32) & 0xffff;
    [tri_wave_u16(pu), tri_wave_u16(pu.wrapping_add(0x4000)), tri_wave_u16(pv.wrapping_mul(2)), tri_wave_u16(pv.wrapping_mul(2).wrapping_add(0x4000))]
}

#[inline]
fn ntc_activation(x_in: f32, mode: u32) -> f32 {
    let x = fin32(x_in, 0.0);
    match mode {
        NTC_ACT_LEAKY_RELU => if x >= 0.0 { x } else { 0.01 * x },
        NTC_ACT_GELU => {
            let xc = x.clamp(-10.0, 10.0);
            0.5 * xc * (1.0 + (0.797_884_56 * (xc + 0.044_715 * xc * xc * xc)).clamp(-12.0, 12.0).tanh())
        }
        _ => x.max(0.0),
    }
}

fn eval_dense_8x8(in_v: &[f32; 8], w: &[u32; 32], b: &[u32; 4], act: Option<u32>) -> [f32; 8] {
    let mut out = [0.0f32; 8];
    for o in 0..8usize {
        let mut acc = unpack_f16_at(b[o >> 1], (o & 1) != 0);
        for k in 0..8usize {
            let idx = o * 8 + k;
            acc += unpack_f16_at(w[idx >> 1], (idx & 1) != 0) * in_v[k];
        }
        out[o] = match act { Some(mode) => ntc_activation(acc, mode), None => fin32(acc, 0.0) };
    }
    out
}

/// CPU reference `.p64` NTC decoder matching WGSL `ntc_eval_mlp_f16_emu`.
pub fn eval_ntc_mlp_cpu(latent_packed: u32, uv: [f32; 2], weights: &NtcMlpWeightsF16Cpu) -> NtcMaterialSampleCpu {
    let inv = fin32(weights.latent_scale, 1.0).clamp(0.0, 16.0) / 127.0;
    let lat = [
        ((latent_packed & 0xff) as i8) as f32 * inv, (((latent_packed >> 8) & 0xff) as i8) as f32 * inv,
        (((latent_packed >> 16) & 0xff) as i8) as f32 * inv, (((latent_packed >> 24) & 0xff) as i8) as f32 * inv,
    ];
    let f = uv_int_fourier4(uv);
    let h0 = [lat[0], lat[1], lat[2], lat[3], f[0], f[1], f[2], f[3]];
    let h1 = eval_dense_8x8(&h0, &weights.w1, &weights.b1, Some(weights.act_mode));
    let h2 = eval_dense_8x8(&h1, &weights.w2, &weights.b2, Some(weights.act_mode));
    let raw = eval_dense_8x8(&h2, &weights.w3, &weights.b3, None);
    NtcMaterialSampleCpu {
        albedo: [sigmoid(raw[0]), sigmoid(raw[1]), sigmoid(raw[2])],
        roughness: sigmoid(raw[6]).clamp(0.04, 1.0),
        normal_ts: norm3_or([raw[3], raw[4], raw[5].max(1.0e-4)], [0.0, 0.0, 1.0]),
        ao: sigmoid(raw[7]).clamp(0.0, 1.0),
    }
}

/// 4D Gaussian Splatting primitive (128 B exact, zero implicit padding).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct Gaussian4dSplat {
    pub mean_xyz: [f32; 3], pub mean_t: f32, pub cov_xyz: [f32; 6], pub sigma_t: f32, pub opacity: f32,
    pub cov_xt: [f32; 3], pub reserved: f32, pub sh0: [f32; 3], pub pad0: f32,
    pub sh_x: [f32; 3], pub pad1: f32, pub sh_y: [f32; 3], pub pad2: f32, pub sh_z: [f32; 3], pub pad3: f32,
}

const _: () = assert!(core::mem::size_of::<Gaussian4dSplat>() == 128);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gaussian3dSlice {
    pub mean_3d: [f32; 3], pub cov_xyz: [f32; 6],
    pub temporal_weight: f32, pub effective_opacity: f32, pub valid: bool,
}

/// Conditional 3D Gaussian slice of a 4D splat at time `t_s` (guards `sigma_t > 0`).
pub fn slice_4d_gaussian_at_time(splat: &Gaussian4dSplat, t_s: f64) -> Gaussian3dSlice {
    if !t_s.is_finite() || !splat.sigma_t.is_finite() || splat.sigma_t <= 1.0e-6 {
        return Gaussian3dSlice { mean_3d: [0.0; 3], cov_xyz: [0.0; 6], temporal_weight: 0.0, effective_opacity: 0.0, valid: false };
    }
    let st = splat.sigma_t as f64;
    let inv_var_t = 1.0 / (st * st);
    let dt = t_s - fin32(splat.mean_t, 0.0) as f64;
    let t_weight = (-0.5 * dt * dt * inv_var_t).clamp(-40.0, 0.0).exp() as f32;
    let cxt = [fin32(splat.cov_xt[0], 0.0) as f64, fin32(splat.cov_xt[1], 0.0) as f64, fin32(splat.cov_xt[2], 0.0) as f64];
    let mean_3d = [
        (fin32(splat.mean_xyz[0], 0.0) as f64 + cxt[0] * dt * inv_var_t) as f32,
        (fin32(splat.mean_xyz[1], 0.0) as f64 + cxt[1] * dt * inv_var_t) as f32,
        (fin32(splat.mean_xyz[2], 0.0) as f64 + cxt[2] * dt * inv_var_t) as f32,
    ];
    let s = &splat.cov_xyz;
    let cxx = ((fin32(s[0], 1.0e-4) as f64) - cxt[0] * cxt[0] * inv_var_t).max(1.0e-6);
    let cyy = ((fin32(s[3], 1.0e-4) as f64) - cxt[1] * cxt[1] * inv_var_t).max(1.0e-6);
    let czz = ((fin32(s[5], 1.0e-4) as f64) - cxt[2] * cxt[2] * inv_var_t).max(1.0e-6);
    let (sx, sy, sz) = (cxx.sqrt(), cyy.sqrt(), czz.sqrt());
    let mut cxy = ((fin32(s[1], 0.0) as f64) - cxt[0] * cxt[1] * inv_var_t).clamp(-0.999 * sx * sy, 0.999 * sx * sy);
    let mut cxz = ((fin32(s[2], 0.0) as f64) - cxt[0] * cxt[2] * inv_var_t).clamp(-0.999 * sx * sz, 0.999 * sx * sz);
    let mut cyz = ((fin32(s[4], 0.0) as f64) - cxt[1] * cxt[2] * inv_var_t).clamp(-0.999 * sy * sz, 0.999 * sy * sz);
    for _ in 0..4 {
        let (rxy, rxz, ryz) = (cxy / (sx * sy).max(1.0e-12), cxz / (sx * sz).max(1.0e-12), cyz / (sy * sz).max(1.0e-12));
        if 1.0 + 2.0 * rxy * rxz * ryz - (rxy * rxy + rxz * rxz + ryz * ryz) > 1.0e-6 { break; }
        cxy *= 0.5; cxz *= 0.5; cyz *= 0.5;
    }
    let cov_xyz = [cxx as f32, cxy as f32, cxz as f32, cyy as f32, cyz as f32, czz as f32];
    let op = fin32(splat.opacity, 0.0).clamp(0.0, 0.99);
    Gaussian3dSlice { mean_3d, cov_xyz, temporal_weight: t_weight, effective_opacity: op * t_weight, valid: true }
}

/// Evaluates SH bands 0-1 matching WGSL `gs_eval_sh_band01`.
pub fn eval_gs_sh_band01_cpu(splat: &Gaussian4dSplat, view_dir: [f32; 3]) -> [f32; 3] {
    let d = norm3_or(view_dir, [0.0, 0.0, 1.0]);
    let mut rgb = [0.0f32; 3];
    for c in 0..3 {
        let v = SH_C0 * fin32(splat.sh0[c], 0.0)
            + SH_C1 * (d[1] * fin32(splat.sh_y[c], 0.0) + d[2] * fin32(splat.sh_z[c], 0.0) + d[0] * fin32(splat.sh_x[c], 0.0));
        rgb[c] = (v + 0.5).max(0.0);
    }
    rgb
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdGradCheckResult {
    pub rgb: [f32; 3], pub analytical_dl_dalbedo: [f32; 3], pub fd_dl_dalbedo: [f32; 3],
    pub analytical_dl_droughness: f32, pub fd_dl_droughness: f32,
    pub max_abs_err: f32, pub passed: bool,
}

fn ad_lambert_ggx_eval_and_grad(
    albedo: [f32; 3], roughness: f32, n_in: [f32; 3], v_in: [f32; 3], l_in: [f32; 3],
    light_rgb: [f32; 3], dl_drgb: [f32; 3],
) -> ([f32; 3], [f32; 3], f32) {
    let (n, v, l) = (norm3_or(n_in, [0.0, 0.0, 1.0]), norm3_or(v_in, [0.0, 0.0, 1.0]), norm3_or(l_in, [0.0, 0.0, 1.0]));
    let dot3 = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (raw_nl, raw_nv) = (dot3(n, l), dot3(n, v));
    if raw_nl <= 0.0 || raw_nv <= 0.0 { return ([0.0; 3], [0.0; 3], 0.0); }
    let alb_raw = [fin32(albedo[0], 0.5), fin32(albedo[1], 0.5), fin32(albedo[2], 0.5)];
    let alb = [alb_raw[0].clamp(0.0, 1.0), alb_raw[1].clamp(0.0, 1.0), alb_raw[2].clamp(0.0, 1.0)];
    let r_raw = fin32(roughness, 0.5);
    let r = r_raw.clamp(0.04, 1.0);
    let lrgb = [fin32(light_rgb[0], 1.0).max(0.0), fin32(light_rgb[1], 1.0).max(0.0), fin32(light_rgb[2], 1.0).max(0.0)];
    let (ndotl, ndotv) = (raw_nl.clamp(1.0e-4, 1.0), raw_nv.clamp(1.0e-4, 1.0));
    let h = norm3_or([l[0] + v[0], l[1] + v[1], l[2] + v[2]], n);
    let (ndoth, vdoth) = (dot3(n, h).clamp(0.0, 1.0), dot3(v, h).clamp(0.0, 1.0));
    let (a, a2, nh2) = (r * r, r * r * r * r, ndoth * ndoth);
    let den = (nh2 * a2 + (1.0 - nh2)).max(1.0e-6);
    let inv_den = 1.0 / den;
    let inv_den2 = inv_den * inv_den;
    let ndf = a2 * INV_PI * inv_den2;
    let dndf_da2 = (den - 2.0 * a2 * nh2) * INV_PI * inv_den2 * inv_den;
    let rp1 = r + 1.0;
    let (k, dk_dr) = (rp1 * rp1 * 0.125, rp1 * 0.25);
    let (dl_k, dv_k) = ((ndotl * (1.0 - k) + k).max(1.0e-6), (ndotv * (1.0 - k) + k).max(1.0e-6));
    let (g1_l, g1_v) = (ndotl / dl_k, ndotv / dv_k);
    let dg_dr = ((-ndotl * (1.0 - ndotl) / (dl_k * dl_k).max(1.0e-9)) * g1_v
        + g1_l * (-ndotv * (1.0 - ndotv) / (dv_k * dv_k).max(1.0e-9))) * dk_dr;
    let fres = 0.04 + 0.96 * safe_pow(1.0 - vdoth, 5.0);
    let inv_spec = 1.0 / (4.0 * ndotl * ndotv).max(1.0e-6);
    let f_spec = ndf * g1_l * g1_v * fres * inv_spec;
    let df_spec_dr = (dndf_da2 * (4.0 * r * a) * g1_l * g1_v + ndf * dg_dr) * fres * inv_spec;
    let rad = [lrgb[0] * ndotl, lrgb[1] * ndotl, lrgb[2] * ndotl];
    let rgb = [(alb[0] * INV_PI + f_spec) * rad[0], (alb[1] * INV_PI + f_spec) * rad[1], (alb[2] * INV_PI + f_spec) * rad[2]];
    let alb_mask = |x: f32| if x > 0.0 && x < 1.0 { 1.0 } else { 0.0 };
    let dl_da = [dl_drgb[0] * rad[0] * INV_PI * alb_mask(alb_raw[0]), dl_drgb[1] * rad[1] * INV_PI * alb_mask(alb_raw[1]), dl_drgb[2] * rad[2] * INV_PI * alb_mask(alb_raw[2])];
    let dl_dr = (dl_drgb[0] * rad[0] + dl_drgb[1] * rad[1] + dl_drgb[2] * rad[2]) * df_spec_dr * if r_raw > 0.04 && r_raw < 1.0 { 1.0 } else { 0.0 };
    (rgb, dl_da, dl_dr)
}

/// Verifies analytical reverse-mode Lambert+GGX gradients against central finite differences.
pub fn ad_lambert_ggx_grad_check(
    albedo: [f32; 3], roughness: f32, n: [f32; 3], v: [f32; 3], l: [f32; 3],
    light_rgb: [f32; 3], dl_drgb: [f32; 3], eps: f32, tol: f32,
) -> AdGradCheckResult {
    let e = fin32(eps, 1.0e-3).clamp(1.0e-4, 5.0e-2);
    let (rgb, ana_a, ana_r) = ad_lambert_ggx_eval_and_grad(albedo, roughness, n, v, l, light_rgb, dl_drgb);
    let loss = |a: [f32; 3], r: f32| {
        let out = ad_lambert_ggx_eval_and_grad(a, r, n, v, l, light_rgb, dl_drgb).0;
        out[0] * dl_drgb[0] + out[1] * dl_drgb[1] + out[2] * dl_drgb[2]
    };
    let (mut fd_a, mut max_err) = ([0.0f32; 3], 0.0f32);
    for c in 0..3 {
        let (mut ap, mut am) = (albedo, albedo);
        ap[c] = (ap[c] + e).min(1.0);
        am[c] = (am[c] - e).max(0.0);
        fd_a[c] = (loss(ap, roughness) - loss(am, roughness)) / (ap[c] - am[c]).max(1.0e-6);
        max_err = max_err.max((ana_a[c] - fd_a[c]).abs());
    }
    let (rp, rm) = ((roughness + e).min(1.0), (roughness - e).max(0.04));
    let fd_r = (loss(albedo, rp) - loss(albedo, rm)) / (rp - rm).max(1.0e-6);
    max_err = max_err.max((ana_r - fd_r).abs());
    AdGradCheckResult {
        rgb, analytical_dl_dalbedo: ana_a, fd_dl_dalbedo: fd_a,
        analytical_dl_droughness: ana_r, fd_dl_droughness: fd_r,
        max_abs_err: max_err, passed: max_err.is_finite() && max_err < tol,
    }
}

/// Configuration for `H6` headless deterministic multi-GPU film export.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct H6ExportConfig { pub width: u32, pub height: u32, pub fps: u32, pub frame_count: u32, pub subframes_per_frame: u32, pub gpu_count: u32 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct H6SubframeSchedule {
    pub frame_index: u32, pub subframe_index: u32, pub gpu_index: u32,
    pub time_s: f64, pub dt_s: f64, pub halton_jitter_px: [f32; 2], pub stbn_seed: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct H6ExportPlan {
    pub config: H6ExportConfig, pub locked_dt_s: f64, pub subframe_dt_s: f64,
    pub schedule: Vec<H6SubframeSchedule>, pub reproducibility_digest: u64,
}

#[inline] fn halton_radical_inverse(mut index: u64, base: u64) -> f64 {
    let (mut f, mut r, bf) = (1.0_f64, 0.0_f64, base as f64);
    while index > 0 { f /= bf; r += f * ((index % base) as f64); index /= base; }
    r
}
#[inline] fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}
#[inline] fn fnv_u64(hash: &mut u64, val: u64) {
    for b in val.to_le_bytes() { *hash ^= b as u64; *hash = hash.wrapping_mul(0x0000_0100_0000_01b3); }
}

/// Plans a deterministic `H6` headless multi-GPU film export with locked `dt_s`,
/// Halton(2,3) sub-pixel jitter, per-subframe STBN seeds, and frame-affine GPU routing.
pub fn plan_h6_deterministic_film_export(
    width: u32, height: u32, fps: u32, frame_count: u32, subframes_per_frame: u32, gpu_count: u32,
) -> Result<H6ExportPlan, &'static str> {
    if width == 0 || height == 0 { return Err("h6 export dimensions must be non-zero"); }
    if fps == 0 { return Err("h6 fps must be non-zero"); }
    if frame_count == 0 || subframes_per_frame == 0 { return Err("h6 frame/subframe counts must be non-zero"); }
    if gpu_count == 0 { return Err("h6 gpu_count must be non-zero"); }
    let total = (frame_count as usize).checked_mul(subframes_per_frame as usize).ok_or("h6 total subframe count overflow")?;
    let (locked_dt_s, subframe_dt_s) = (1.0 / (fps as f64), 1.0 / ((fps as f64) * (subframes_per_frame as f64)));
    let config = H6ExportConfig { width, height, fps, frame_count, subframes_per_frame, gpu_count };
    let (mut schedule, mut digest) = (Vec::with_capacity(total), 0xcbf2_9ce4_8422_2325_u64);
    for v in [width, height, fps, frame_count, subframes_per_frame, gpu_count] { fnv_u64(&mut digest, v as u64); }
    for frame in 0..frame_count {
        let gpu_index = frame % gpu_count;
        for sf in 0..subframes_per_frame {
            let seq = (frame as u64) * (subframes_per_frame as u64) + (sf as u64) + 1;
            let (jx, jy) = ((halton_radical_inverse(seq, 2) - 0.5) as f32, (halton_radical_inverse(seq, 3) - 0.5) as f32);
            let time_s = (frame as f64) * locked_dt_s + (sf as f64) * subframe_dt_s;
            let stbn_seed = mix64((frame as u64).rotate_left(32) ^ (sf as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
                ^ ((gpu_index as u64) << 16) ^ ((width as u64) << 8) ^ (height as u64) ^ (fps as u64).rotate_left(16));
            for v in [seq, gpu_index as u64, time_s.to_bits(), jx.to_bits() as u64, jy.to_bits() as u64, stbn_seed] {
                fnv_u64(&mut digest, v);
            }
            schedule.push(H6SubframeSchedule { frame_index: frame, subframe_index: sf, gpu_index, time_s, dt_s: subframe_dt_s, halton_jitter_px: [jx, jy], stbn_seed });
        }
    }
    Ok(H6ExportPlan { config, locked_dt_s, subframe_dt_s, schedule, reproducibility_digest: digest })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accel_matrix_path_selection_and_tile_validation() {
        assert_eq!(select_matrix_accel_path(true, true, true), AccelMatrixPath::CudaTensorCore);
        assert_eq!(select_matrix_accel_path(false, true, true), AccelMatrixPath::MetalSimdGroup);
        assert_eq!(select_matrix_accel_path(false, false, true), AccelMatrixPath::VulkanCoopMat);
        assert_eq!(select_matrix_accel_path(false, false, false), AccelMatrixPath::PortableFallback);
        assert!(!AccelMatrixPath::PortableFallback.is_hardware_matrix() && AccelMatrixPath::VulkanCoopMat.is_hardware_matrix());
        let ok = NtcLatentTileDesc { width: 16, height: 16, tile_size: 4, act_mode: NTC_ACT_GELU, byte_offset: 0, byte_len: 1024, latent_scale: 1.0, reserved: 0 };
        assert!(ok.validate().is_ok() && NtcLatentTileDesc { byte_len: 16, ..ok }.validate().is_err() && NtcLatentTileDesc { act_mode: 9, ..ok }.validate().is_err());
    }

    #[test]
    fn ntc_decoder_output_bounds_and_f16_roundtrip() {
        let half = ntc_f32_to_f16(0.25);
        assert!((ntc_f16_to_f32(half) - 0.25).abs() < 1.0e-4 && ntc_f16_to_f32(0x7e00) == 0.0);
        let pw = (half as u32) | ((ntc_f32_to_f16(-0.125) as u32) << 16);
        let pb = (ntc_f32_to_f16(0.1) as u32) | ((ntc_f32_to_f16(-0.2) as u32) << 16);
        for mode in [NTC_ACT_RELU, NTC_ACT_LEAKY_RELU, NTC_ACT_GELU] {
            let w = NtcMlpWeightsF16Cpu { w1: [pw; 32], b1: [pb; 4], w2: [pw; 32], b2: [pb; 4], w3: [pw; 32], b3: [pb; 4], act_mode: mode, latent_scale: 2.0 };
            let s = eval_ntc_mlp_cpu(0x7f80_40c0, [f32::NAN, 1.375], &w);
            assert!(s.albedo.iter().all(|&c| c.is_finite() && (0.0..=1.0).contains(&c)));
            assert!(s.roughness.is_finite() && (0.04..=1.0).contains(&s.roughness) && s.ao.is_finite() && (0.0..=1.0).contains(&s.ao));
            let nlen = (s.normal_ts[0].powi(2) + s.normal_ts[1].powi(2) + s.normal_ts[2].powi(2)).sqrt();
            assert!((nlen - 1.0).abs() < 1.0e-4 && s.normal_ts[2] > 0.0);
        }
    }

    #[test]
    fn gs4d_temporal_slice_falloff_and_guards() {
        let sp = Gaussian4dSplat {
            mean_xyz: [1.0, 2.0, 3.0], mean_t: 0.5, cov_xyz: [1.0, 0.1, 0.0, 1.0, 0.0, 1.0],
            sigma_t: 0.25, opacity: 0.8, cov_xt: [0.05, 0.0, 0.0], reserved: 0.0,
            sh0: [0.0; 3], pad0: 0.0, sh_x: [0.0; 3], pad1: 0.0, sh_y: [0.0; 3], pad2: 0.0, sh_z: [0.0; 3], pad3: 0.0,
        };
        let (peak, sig, neg) = (slice_4d_gaussian_at_time(&sp, 0.5), slice_4d_gaussian_at_time(&sp, 0.75), slice_4d_gaussian_at_time(&sp, 0.25));
        assert!(peak.valid && (peak.temporal_weight - 1.0).abs() < 1.0e-6 && (sig.temporal_weight - (-0.5f32).exp()).abs() < 1.0e-5);
        assert!((sig.temporal_weight - neg.temporal_weight).abs() < 1.0e-6 && peak.cov_xyz[0] < sp.cov_xyz[0] && sig.mean_3d[0] > sp.mean_xyz[0]);
        assert!(!slice_4d_gaussian_at_time(&Gaussian4dSplat { sigma_t: 0.0, ..sp }, 0.5).valid);
        assert!(!slice_4d_gaussian_at_time(&Gaussian4dSplat { sigma_t: f32::NAN, ..sp }, 0.5).valid);
        assert!((eval_gs_sh_band01_cpu(&sp, [0.0, 1.0, 0.0])[0] - 0.5).abs() < 1.0e-6);
    }

    #[test]
    fn ad_lambert_ggx_grad_matches_finite_diff() {
        for (alb, r, n, v, l) in [
            ([0.6, 0.3, 0.2], 0.25, [0.0, 1.0, 0.0], [0.2, 0.9, 0.3], [-0.3, 0.8, 0.5]),
            ([0.8, 0.8, 0.7], 0.55, [0.1, 0.95, 0.2], [0.0, 0.5, 0.86], [0.4, 0.7, 0.5]),
            ([0.1, 0.4, 0.9], 0.82, [0.0, 0.0, 1.0], [0.3, 0.2, 0.9], [-0.2, 0.4, 0.85]),
        ] {
            let res = ad_lambert_ggx_grad_check(alb, r, n, v, l, [2.0, 1.8, 1.5], [0.7, -0.4, 0.3], 5.0e-4, 1.0e-3);
            assert!(res.passed, "max_err={} ana_r={} fd_r={}", res.max_abs_err, res.analytical_dl_droughness, res.fd_dl_droughness);
        }
        let (rgb, da, dr) = ad_lambert_ggx_eval_and_grad([0.5; 3], 0.4, [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [1.0; 3], [1.0; 3]);
        assert!(rgb == [0.0; 3] && da == [0.0; 3] && dr == 0.0);
        // Smooth grazing-free GGX roughness derivative at r=0.05 and r=0.10 (n = v = l).
        for r in [0.05_f32, 0.10_f32] {
            let n = [0.0, 1.0, 0.0];
            let res = ad_lambert_ggx_grad_check([0.5; 3], r, n, n, n, [1.0; 3], [1.0; 3], 1.0e-4, f32::INFINITY);
            let rel = (res.analytical_dl_droughness - res.fd_dl_droughness).abs() / res.analytical_dl_droughness.abs().max(1.0);
            assert!(res.analytical_dl_droughness.is_finite() && rel < 1.0e-3, "r={r} ana={} fd={} rel={rel}", res.analytical_dl_droughness, res.fd_dl_droughness);
        }
        // Clamped albedo channels must report zero gradient.
        let (_, da_clamp, _) = ad_lambert_ggx_eval_and_grad([0.0, 0.5, 1.0], 0.4, [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [1.0; 3], [1.0; 3]);
        assert!(da_clamp[0] == 0.0 && da_clamp[1] > 0.0 && da_clamp[2] == 0.0);
    }

    #[test]
    fn f16_round_to_nearest_even_and_psd_clamp() {
        assert_eq!(ntc_f32_to_f16(2.0_f32.powi(-25)), 0x0000);
        assert_eq!(ntc_f32_to_f16(f32::from_bits(2.0_f32.powi(-25).to_bits() + 1)), 0x0001);
        assert_eq!(ntc_f32_to_f16(1.5 * 2.0_f32.powi(-24)), 0x0002);
        assert_eq!(ntc_f32_to_f16(1.0 + 2.0_f32.powi(-11)), 0x3c00);
        assert_eq!(ntc_f32_to_f16(1.0 + 2.0_f32.powi(-10) + 2.0_f32.powi(-11)), 0x3c02);
        let non_psd = Gaussian4dSplat {
            mean_xyz: [0.0; 3], mean_t: 0.0, cov_xyz: [1.0, 0.9, -0.9, 1.0, 0.9, 1.0],
            sigma_t: 1.0, opacity: 0.5, cov_xt: [0.0; 3], reserved: 0.0,
            sh0: [0.0; 3], pad0: 0.0, sh_x: [0.0; 3], pad1: 0.0, sh_y: [0.0; 3], pad2: 0.0, sh_z: [0.0; 3], pad3: 0.0,
        };
        let sl = slice_4d_gaussian_at_time(&non_psd, 0.0);
        let [cxx, cxy, cxz, cyy, cyz, czz] = sl.cov_xyz;
        let det = cxx * (cyy * czz - cyz * cyz) - cxy * (cxy * czz - cyz * cxz) + cxz * (cxy * cyz - cyy * cxz);
        assert!(sl.valid && cxx > 0.0 && cxx * cyy - cxy * cxy > 0.0 && det > 0.0, "det={det}");
    }

    #[test]
    fn h6_export_plan_is_deterministic_and_fail_closed() {
        let a = plan_h6_deterministic_film_export(1920, 1080, 24, 6, 4, 3).expect("plan a");
        let b = plan_h6_deterministic_film_export(1920, 1080, 24, 6, 4, 3).expect("plan b");
        assert_eq!(a, b);
        assert_eq!(a.schedule.len(), 24);
        assert!((a.locked_dt_s - 1.0 / 24.0).abs() < 1.0e-12);
        for s in &a.schedule {
            assert_eq!(s.gpu_index, s.frame_index % 3);
            assert!((-0.5..=0.5).contains(&s.halton_jitter_px[0]) && (-0.5..=0.5).contains(&s.halton_jitter_px[1]));
        }
        assert_ne!(a.reproducibility_digest, plan_h6_deterministic_film_export(1920, 1080, 24, 6, 4, 2).expect("plan c").reproducibility_digest);
        for bad in [(0, 1080, 24, 1, 1, 1), (1920, 1080, 0, 1, 1, 1), (1920, 1080, 24, 1, 0, 1), (1920, 1080, 24, 1, 1, 0)] {
            assert!(plan_h6_deterministic_film_export(bad.0, bad.1, bad.2, bad.3, bad.4, bad.5).is_err());
        }
    }
}
