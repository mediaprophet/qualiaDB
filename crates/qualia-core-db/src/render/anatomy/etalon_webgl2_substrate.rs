// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Prism-validated canonical WGSL -> WebGL2 GLSL ES 300 substrate and fail-closed
//! `EmfObserverStandpoint` epistemic gate shared across browser and native renderers.

pub use crate::etalon_render::prism_webgl2::{
    compile_all_entry_points, CompiledGlsl, EmulatedStorageBinding,
    MAX_WEBGL2_COMBINED_TEXTURE_UNITS,
};
pub use crate::etalon_render::texture_codec::emf_standpoint::{
    validate_standpoint_epistemic_admission, BandValidityMask, DisplayGamut,
    EmfBandValidityMask, EmfEpistemicSourceClass, EmfObserverStandpoint,
    EpistemicBandViolation,
};

/// Vertex shader entry point name inside [`ANATOMY_EMF_UNIFIED_WGSL`].
pub const ANATOMY_EMF_VERTEX_ENTRY: &str = "vs_anatomy_emf";
/// Fragment shader entry point name inside [`ANATOMY_EMF_UNIFIED_WGSL`].
pub const ANATOMY_EMF_FRAGMENT_ENTRY: &str = "fs_anatomy_emf";
/// Canonical WGSL explicit resource binding count (`<= 4`).
pub const ANATOMY_EMF_BINDING_COUNT: usize = 2;

/// Uniform shader mode indices corresponding to [`AnatomyEmfStandpointPreset`].
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AnatomyEmfStandpointPreset {
    HumanPhotopicD65 = 0,
    HumanScotopic = 1,
    PollinatorUvTrichromat = 2,
    FalseColorNdvi = 3,
    ThermalLwIr8To14Um = 4,
    SwirMoisture1600Nm = 5,
    StokesDoLP = 6,
}

impl AnatomyEmfStandpointPreset {
    /// Converts a canonical preset into its [`EmfObserverStandpoint`] descriptor.
    #[inline]
    pub const fn to_observer_standpoint(self) -> EmfObserverStandpoint {
        match self {
            Self::HumanPhotopicD65 => EmfObserverStandpoint::HumanPhotopicCie1931 {
                target_gamut: DisplayGamut::Srgb,
                exposure_ev: 0.0,
                illuminant_temp_k: 6504.0,
            },
            Self::HumanScotopic => EmfObserverStandpoint::HumanMesopicPurkinje {
                scotopic_rod_weight: 1.0,
                exposure_ev: 0.0,
            },
            Self::PollinatorUvTrichromat => {
                EmfObserverStandpoint::PollinatorUvBlueGreen { exposure_ev: 0.0 }
            }
            Self::FalseColorNdvi | Self::SwirMoisture1600Nm => {
                EmfObserverStandpoint::MultispectralNdviSwir
            }
            Self::ThermalLwIr8To14Um => EmfObserverStandpoint::ThermalLwIrPlanck {
                ambient_kelvin: 293.15,
                min_k: 268.15,
                max_k: 348.15,
            },
            Self::StokesDoLP => EmfObserverStandpoint::PolarimetricDoLpAoLp,
        }
    }

    /// Numeric uniform mode passed to the shader's `standpoint_and_clip.x` / `u_standpoint_mode`.
    #[inline]
    pub const fn shader_mode(self) -> u32 {
        self as u32
    }
}

/// Maps an [`EmfObserverStandpoint`] to its deterministic WebGL2 / WGSL shader projection mode.
#[inline]
pub const fn standpoint_shader_mode(standpoint: EmfObserverStandpoint) -> u32 {
    match standpoint {
        EmfObserverStandpoint::HumanPhotopicCie1931 { .. } => {
            AnatomyEmfStandpointPreset::HumanPhotopicD65 as u32
        }
        EmfObserverStandpoint::HumanMesopicPurkinje { .. } => {
            AnatomyEmfStandpointPreset::HumanScotopic as u32
        }
        EmfObserverStandpoint::PollinatorUvBlueGreen { .. } => {
            AnatomyEmfStandpointPreset::PollinatorUvTrichromat as u32
        }
        EmfObserverStandpoint::MultispectralNdviSwir => {
            AnatomyEmfStandpointPreset::FalseColorNdvi as u32
        }
        EmfObserverStandpoint::ThermalLwIrPlanck { .. } => {
            AnatomyEmfStandpointPreset::ThermalLwIr8To14Um as u32
        }
        EmfObserverStandpoint::PolarimetricDoLpAoLp => {
            AnatomyEmfStandpointPreset::StokesDoLP as u32
        }
        EmfObserverStandpoint::HeadlessEmfSensor => 7,
    }
}

/// Fail-closed epistemic guard verifying whether `standpoint` is admitted under `mask`.
///
/// Rejects any non-visible standpoint (UV pollinator, NDVI/SWIR multispectral, LWIR thermal,
/// polarimetric Stokes) whenever `mask` only carries visible channels (`EmfBandValidityMask::VIS_ONLY`).
pub fn validate_standpoint_for_epistemic_mask(
    standpoint: EmfObserverStandpoint,
    mask: EmfBandValidityMask,
) -> Result<(), String> {
    let source_class = if mask.difference(EmfBandValidityMask::VIS_ONLY).is_empty() {
        EmfEpistemicSourceClass::InferredMetamericVisibleOnly
    } else {
        EmfEpistemicSourceClass::ConstitutiveBiophysicalModel
    };
    validate_standpoint_epistemic_admission(source_class, mask, standpoint.required_bands())
        .map_err(|err| err.to_string())
}

/// Canonical WGSL vertex + fragment shader shared across native WebGPU and WebGL2 GLSL ES 300.
///
/// Design invariants:
/// - `<= 4` bindings (`@binding(0)` uniform block, `@binding(1)` read-only EMF storage lowered to
///   `RGBA32UI` `usampler2D` in WebGL2 -> 1 combined texture unit `<= 14`).
/// - Zero `@compute` stages and zero writable storage buffers.
/// - Respects `EXT_clip_control` `[0, 1]` clip-space depth when `zero_to_one_clip != 0u`,
///   and remaps `clip.z = 2.0 * clip.z - clip.w` only when `EXT_clip_control` is absent.
/// - Lazy `EmfObserverStandpoint` projection (`0..=6`), Cook-Torrance microfacet PBR, botanical
///   subsurface scattering, height-stratified fog, and ACES filmic tonemapping.
pub const ANATOMY_EMF_UNIFIED_WGSL: &str = r#"
struct AnatomyEmfUniforms {
    view_projection: mat4x4<f32>,
    sun_dir_and_intensity: vec4<f32>,
    eye_and_ambient: vec4<f32>,
    fog_rgb_and_density: vec4<f32>,
    fog_params_and_time: vec4<f32>,
    native_material_and_exposure: vec4<f32>,
    blend_base: vec4<f32>,
    standpoint_and_clip: vec4<u32>,
};

@group(0) @binding(0) var<uniform> u_anatomy: AnatomyEmfUniforms;
@group(0) @binding(1) var<storage, read> emf_band_cells: array<vec4<u32>>;

struct AnatomyVertexInput {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) normal: vec3<f32>,
};

struct AnatomyVertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) normal: vec3<f32>,
};

fn anatomy_safe_normalize3(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
    let l2 = dot(v, v);
    return select(fallback, v * inverseSqrt(max(l2, 1e-12)), l2 > 1e-12);
}

fn anatomy_ironbow_palette(t_in: f32) -> vec3<f32> {
    let s = clamp(t_in, 0.0, 1.0);
    if (s < 0.25) {
        return mix(vec3<f32>(0.02, 0.01, 0.12), vec3<f32>(0.42, 0.05, 0.45), s * 4.0);
    }
    if (s < 0.5) {
        return mix(vec3<f32>(0.42, 0.05, 0.45), vec3<f32>(0.88, 0.24, 0.08), (s - 0.25) * 4.0);
    }
    if (s < 0.75) {
        return mix(vec3<f32>(0.88, 0.24, 0.08), vec3<f32>(0.98, 0.72, 0.10), (s - 0.5) * 4.0);
    }
    return mix(vec3<f32>(0.98, 0.72, 0.10), vec3<f32>(1.0, 0.99, 0.92), (s - 0.75) * 4.0);
}

fn anatomy_hsv_to_rgb(h: f32, s: f32, v: f32) -> vec3<f32> {
    let hue = fract(h) * 6.0;
    let sector = clamp(i32(floor(hue)), 0, 5);
    let f = hue - floor(hue);
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    if (sector == 0) {
        return vec3<f32>(v, t, p);
    }
    if (sector == 1) {
        return vec3<f32>(q, v, p);
    }
    if (sector == 2) {
        return vec3<f32>(p, v, t);
    }
    if (sector == 3) {
        return vec3<f32>(p, q, v);
    }
    if (sector == 4) {
        return vec3<f32>(t, p, v);
    }
    return vec3<f32>(v, p, q);
}

@vertex
fn vs_anatomy_emf(v_in: AnatomyVertexInput) -> AnatomyVertexOutput {
    var out_v: AnatomyVertexOutput;
    out_v.world_pos = v_in.position;
    out_v.color = v_in.color;
    out_v.normal = v_in.normal;

    var clip = u_anatomy.view_projection * vec4<f32>(v_in.position, 1.0);
    let zero_to_one_clip = u_anatomy.standpoint_and_clip.y;
    if (zero_to_one_clip == 0u) {
        clip.z = 2.0 * clip.z - clip.w;
    }
    out_v.clip_pos = clip;
    return out_v;
}

@fragment
fn fs_anatomy_emf(
    f_in: AnatomyVertexOutput,
    @builtin(front_facing) front_facing: bool,
) -> @location(0) vec4<f32> {
    let standby_mode = u_anatomy.standpoint_and_clip.x;
    let dpdx_w = dpdx(f_in.world_pos);
    let dpdy_w = dpdy(f_in.world_pos);
    var n = anatomy_safe_normalize3(cross(dpdx_w, dpdy_w), vec3<f32>(0.0, 1.0, 0.0));
    let is_native = u_anatomy.native_material_and_exposure.x >= 0.0;
    if (is_native && dot(f_in.normal, f_in.normal) > 0.0) {
        let face_sign = select(-1.0, 1.0, front_facing);
        n = anatomy_safe_normalize3(f_in.normal, vec3<f32>(0.0, 1.0, 0.0)) * face_sign;
    }

    var sun = u_anatomy.sun_dir_and_intensity.xyz;
    if (dot(sun, sun) < 0.01) {
        sun = vec3<f32>(0.42, 0.86, 0.30);
    }
    let key = anatomy_safe_normalize3(sun, vec3<f32>(0.42, 0.86, 0.30));
    let sun_int = select(1.45, u_anatomy.sun_dir_and_intensity.w, u_anatomy.sun_dir_and_intensity.w > 0.0);
    let amb = select(0.30, u_anatomy.eye_and_ambient.w, u_anatomy.eye_and_ambient.w > 0.0);
    let view_dir = anatomy_safe_normalize3(u_anatomy.eye_and_ambient.xyz - f_in.world_pos, vec3<f32>(0.0, 0.0, 1.0));
    let half_vec = anatomy_safe_normalize3(key + view_dir, key);

    let is_water = !is_native && (f_in.color.b > 0.30 && f_in.color.b > f_in.color.r * 1.12 && f_in.world_pos.y < 0.25);
    let is_rock = !is_native && (f_in.color.r > 0.42 && f_in.color.r < 0.62 && abs(f_in.color.r - f_in.color.g) < 0.06 && abs(f_in.color.g - f_in.color.b) < 0.06 && !is_water);
    let is_foliage = !is_native && (f_in.color.g > 0.25 && f_in.color.g > f_in.color.r * 1.05 && f_in.color.g > f_in.color.b * 1.02 && !is_rock && !is_water && f_in.world_pos.y > 0.30);
    let is_timber = !is_native && (f_in.color.r > 0.22 && f_in.color.r > f_in.color.b * 1.08 && !is_foliage && !is_rock && !is_water);
    let is_ground = !is_native && (!is_foliage && !is_timber && !is_rock && !is_water && n.y > 0.35);

    let time_s = u_anatomy.fog_params_and_time.w;
    if (is_foliage) {
        let f_noise = sin(f_in.world_pos.x * 12.0) * cos(f_in.world_pos.z * 12.0) * sin(f_in.world_pos.y * 16.0);
        n = anatomy_safe_normalize3(n + vec3<f32>(dpdx(f_noise) * 0.35, 0.08, dpdy(f_noise) * 0.35), n);
    } else if (is_timber) {
        let b_noise = sin(f_in.world_pos.y * 22.0 + sin(f_in.world_pos.x * 6.0) * 1.2) * 0.06;
        n = anatomy_safe_normalize3(n + vec3<f32>(0.0, b_noise, 0.0), n);
    } else if (is_rock) {
        let rock_uv = f_in.world_pos.xz * 3.6 + f_in.world_pos.y * 1.4;
        let r_grid = floor(rock_uv);
        let r_frac = fract(rock_uv);
        var min_d = 1.0;
        for (var j: i32 = -1; j <= 1; j = j + 1) {
            for (var i: i32 = -1; i <= 1; i = i + 1) {
                let g = vec2<f32>(f32(i), f32(j));
                let seed_xy = vec2<f32>(
                    dot(r_grid + g, vec2<f32>(127.1, 311.7)),
                    dot(r_grid + g, vec2<f32>(269.5, 183.3))
                );
                let o = fract(sin(seed_xy) * 43758.5453);
                let diff = g + o - r_frac;
                min_d = min(min_d, dot(diff, diff));
            }
        }
        let rock_facet = sqrt(max(min_d, 0.0));
        n = anatomy_safe_normalize3(n + vec3<f32>(dpdx(rock_facet) * 0.45, 0.06, dpdy(rock_facet) * 0.45), n);
    } else if (is_water) {
        let wave1 = sin(f_in.world_pos.x * 2.8 + f_in.world_pos.z * 1.9 + time_s * 2.0);
        let wave2 = cos(f_in.world_pos.x * 4.2 - f_in.world_pos.z * 3.1 + time_s * 2.8);
        let w_wave = wave1 * 0.035 + wave2 * 0.025;
        n = anatomy_safe_normalize3(n + vec3<f32>(dpdx(w_wave) * 0.85, 0.0, dpdy(w_wave) * 0.85), n);
    } else if (is_ground) {
        let g_noise = sin(f_in.world_pos.x * 2.2 + sin(f_in.world_pos.z * 1.8)) * 0.025;
        n = anatomy_safe_normalize3(n + vec3<f32>(dpdx(g_noise) * 0.4, 0.0, dpdy(g_noise) * 0.4), n);
    }

    let ndl = clamp(dot(n, key), 0.0, 1.0);
    let diffuse = ndl * sun_int;
    let facing = clamp(abs(dot(n, view_dir)), 0.0, 1.0);
    let rim = pow(max(1.0 - facing, 1e-6), 3.5);

    let surface = select(f_in.color, u_anatomy.blend_base, is_native && u_anatomy.blend_base.a >= 0.0);
    var base_rgb = surface.rgb;
    if (is_ground) {
        let g_tex = sin(f_in.world_pos.x * 2.4) * cos(f_in.world_pos.z * 2.4) * 0.02 + sin(f_in.world_pos.x * 6.0) * 0.01;
        base_rgb = base_rgb + vec3<f32>(g_tex * 0.6, g_tex * 1.1, g_tex * 0.4);
    } else if (is_rock) {
        let mineral_fleck = fract(sin(dot(floor(f_in.world_pos * 16.0), vec3<f32>(12.9898, 78.233, 45.164))) * 43758.5453);
        if (mineral_fleck > 0.86) {
            base_rgb = base_rgb + vec3<f32>(0.07, 0.05, 0.04);
        } else if (mineral_fleck < 0.14) {
            base_rgb = base_rgb - vec3<f32>(0.05, 0.05, 0.05);
        }
    } else if (is_water) {
        base_rgb = mix(vec3<f32>(0.06, 0.24, 0.36), vec3<f32>(0.14, 0.44, 0.54), clamp(n.y * 1.4 - 0.4, 0.0, 1.0));
    }

    var col = base_rgb * (amb + diffuse) + base_rgb * rim * 0.28;

    // Cook-Torrance microfacet specular reflection.
    let ndh = max(dot(n, half_vec), 0.0);
    let ndv = max(dot(n, view_dir), 0.001);
    var rough = select(0.72, 0.42, is_foliage);
    if (is_timber) {
        rough = 0.62;
    }
    if (is_rock) {
        rough = 0.46;
    }
    if (is_water) {
        rough = 0.04;
    }
    if (is_native) {
        rough = clamp(u_anatomy.native_material_and_exposure.x, 0.045, 1.0);
    }
    let alpha2 = rough * rough;
    let denom = ndh * ndh * (alpha2 - 1.0) + 1.0;
    let d_ggx = alpha2 / (3.14159265 * denom * denom);
    var f0 = select(0.04, 0.06, is_rock);
    if (is_water) {
        f0 = 0.02;
    }
    if (is_native) {
        f0 = 0.04 * u_anatomy.native_material_and_exposure.y;
    }
    let fresnel = f0 + (1.0 - f0) * pow(max(1.0 - max(dot(half_vec, view_dir), 0.0), 1e-6), 5.0);
    let spec = clamp((d_ggx * fresnel) / (4.0 * ndv * ndl + 0.05), 0.0, 2.5);
    let spec_weight = select(select(0.18, 0.32, is_rock), 0.95, is_water);
    col = col + vec3<f32>(spec * ndl * sun_int * spec_weight);

    // Botanical subsurface scattering.
    if (is_foliage) {
        let sss = pow(max(clamp(dot(view_dir, -key), 0.0, 1.0), 1e-6), 3.0) * sun_int;
        col = col + vec3<f32>(0.14, 0.42, 0.16) * sss * 0.55;
    }

    if (!is_native) {
        let contact_ao = clamp((f_in.world_pos.y + 0.22) * 2.4, 0.42, 1.0);
        col = col * contact_ao;
    }

    // Height-stratified fog.
    let fog_density = u_anatomy.fog_rgb_and_density.w;
    if (u_anatomy.fog_params_and_time.z > 0.5 && fog_density > 0.0) {
        let dist_eye = length(f_in.world_pos - u_anatomy.eye_and_ambient.xyz);
        let eff_dist = max(0.0, dist_eye - 35.0);
        if (eff_dist > 0.0) {
            let valley = exp(-max(0.0, f_in.world_pos.y) * u_anatomy.fog_params_and_time.x);
            let extinction = fog_density * 0.4 * valley;
            let fog = clamp(1.0 - exp(-extinction * eff_dist), 0.0, u_anatomy.fog_params_and_time.y);
            col = mix(col, u_anatomy.fog_rgb_and_density.rgb, fog);
        }
    }

    // Extract retained physical EMF lanes when bound in emf_band_cells.
    var uv_350 = clamp(base_rgb.b * 0.45, 0.0, 1.0);
    var nir_850 = clamp(select(base_rgb.g * 0.65, base_rgb.g * 1.45, is_foliage), 0.0, 1.0);
    var swir_1600 = clamp(select(base_rgb.r * 0.55, base_rgb.g * 0.48, is_foliage), 0.0, 1.0);
    var lwir_temp_norm = clamp(dot(col, vec3<f32>(0.299, 0.587, 0.114)) * 0.65 + (1.0 - rough) * 0.25, 0.0, 1.0);
    var stokes_q = (n.x * n.x - n.z * n.z) * 0.5;
    var stokes_u = n.x * n.z;
    let cell_count = u_anatomy.standpoint_and_clip.w;
    if (cell_count > 0u) {
        let stride = max(u_anatomy.standpoint_and_clip.z, 3u);
        let coord = abs(f_in.world_pos.x * 4.0 + f_in.world_pos.z * 4.0);
        let idx = min(u32(coord), cell_count - 1u);
        let base_word = idx * stride;
        let e1_u = emf_band_cells[base_word + 1u];
        let e2_u = emf_band_cells[base_word + 2u];
        uv_350 = clamp(bitcast<f32>(e1_u.x), 0.0, 1.0);
        nir_850 = clamp(bitcast<f32>(e1_u.y), 0.0, 1.0);
        swir_1600 = clamp(bitcast<f32>(e1_u.z), 0.0, 1.0);
        lwir_temp_norm = clamp((bitcast<f32>(e1_u.w) + 10.0) / 50.0, 0.0, 1.0);
        stokes_q = bitcast<f32>(e2_u.x);
        stokes_u = bitcast<f32>(e2_u.y);
    }

    // Lazy EmfObserverStandpoint projection.
    if (standby_mode == 1u) {
        // HumanScotopic (CIE 1951 Purkinje 507 nm rod shift).
        let rod_y = clamp(dot(col, vec3<f32>(0.165, 0.695, 0.340)), 0.0, 1.0);
        col = vec3<f32>(0.72 * rod_y, 0.94 * rod_y, 1.18 * rod_y);
    } else if (standby_mode == 2u) {
        // PollinatorUvTrichromat (UV_350 -> B, 440 nm -> G, 540 nm -> R).
        let b_440 = clamp(base_rgb.b, 0.0, 1.0);
        let g_540 = clamp(base_rgb.g, 0.0, 1.0);
        col = vec3<f32>(g_540 * (0.4 + 0.6 * ndl), b_440 * (0.4 + 0.6 * ndl), uv_350);
    } else if (standby_mode == 3u) {
        // FalseColorNdvi.
        let red_660 = clamp(base_rgb.r, 0.0, 1.0);
        let ndvi = clamp((nir_850 - red_660) / (nir_850 + red_660 + 1e-5), -1.0, 1.0);
        if (ndvi >= 0.0) {
            col = mix(vec3<f32>(0.78, 0.42, 0.14), vec3<f32>(0.08, 0.78, 0.24), clamp(ndvi / 0.85, 0.0, 1.0));
        } else {
            col = mix(vec3<f32>(0.34, 0.32, 0.30), vec3<f32>(0.10, 0.28, 0.56), clamp(-ndvi, 0.0, 1.0));
        }
    } else if (standby_mode == 4u) {
        // ThermalLwIr8To14Um.
        col = anatomy_ironbow_palette(lwir_temp_norm);
    } else if (standby_mode == 5u) {
        // SwirMoisture1600Nm.
        let ndwi = clamp((nir_850 - swir_1600) / (nir_850 + swir_1600 + 1e-5), 0.0, 1.0);
        col = mix(vec3<f32>(0.84, 0.44, 0.14), vec3<f32>(0.08, 0.58, 0.88), ndwi);
    } else if (standby_mode == 6u) {
        // StokesDoLP.
        let dolp = clamp(sqrt(stokes_q * stokes_q + stokes_u * stokes_u), 0.0, 1.0);
        let safe_q = select(stokes_q, 1e-6, abs(stokes_q) + abs(stokes_u) < 1e-8);
        let aolp = 0.5 * atan2(stokes_u, safe_q);
        let hue = fract(aolp / 3.14159265);
        col = anatomy_hsv_to_rgb(hue, dolp, 0.25 + 0.75 * dolp);
    }

    // ACES filmic tonemapping for calibrated photopic/scotopic displays.
    let exp_gain = select(0.95, max(u_anatomy.native_material_and_exposure.z, 0.05), u_anatomy.native_material_and_exposure.z > 0.0);
    if (standby_mode <= 1u) {
        let x = col * exp_gain;
        let num = x * (x * 2.51 + vec3<f32>(0.03));
        let den = x * (x * 2.43 + vec3<f32>(0.59)) + vec3<f32>(0.14);
        col = clamp(num / den, vec3<f32>(0.0), vec3<f32>(1.0));
    }

    if (standby_mode >= 7u) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    return vec4<f32>(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), surface.a);
}
"#;

/// Validates [`ANATOMY_EMF_UNIFIED_WGSL`] with Prism and compiles it to WebGL2 `#version 300 es`
/// vertex + fragment GLSL strings, returning `(vertex_glsl, fragment_glsl, combined_texture_units)`
/// while asserting `combined_texture_units <= 14`.
pub fn validate_and_translate_anatomy_webgl2_es300() -> Result<(String, String, usize), String> {
    let compiled = compile_all_entry_points(ANATOMY_EMF_UNIFIED_WGSL)
        .map_err(|err| format!("anatomy WGSL -> GLSL ES 300 translation failed: {err}"))?;

    let vs = compiled
        .iter()
        .find(|entry| entry.entry_point == ANATOMY_EMF_VERTEX_ENTRY)
        .ok_or_else(|| format!("missing vertex entry point `{ANATOMY_EMF_VERTEX_ENTRY}`"))?;
    let fs = compiled
        .iter()
        .find(|entry| entry.entry_point == ANATOMY_EMF_FRAGMENT_ENTRY)
        .ok_or_else(|| format!("missing fragment entry point `{ANATOMY_EMF_FRAGMENT_ENTRY}`"))?;

    if !vs.source.contains("#version 300 es") || !fs.source.contains("#version 300 es") {
        return Err("translated anatomy GLSL missing `#version 300 es` directive".to_string());
    }

    let mut used_emulated_units = Vec::new();
    for unit in vs
        .emulated_storage_bindings
        .iter()
        .chain(fs.emulated_storage_bindings.iter())
        .map(|binding| binding.texture_unit)
    {
        if !used_emulated_units.contains(&unit) {
            used_emulated_units.push(unit);
        }
    }

    let mut non_emulated_samplers: Vec<String> = Vec::new();
    for src in [&vs.source, &fs.source] {
        for line in src.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("uniform ")
                && (trimmed.contains("sampler2D")
                    || trimmed.contains("sampler3D")
                    || trimmed.contains("samplerCube"))
                && !trimmed.contains("_prism_ro_")
                && !non_emulated_samplers
                    .iter()
                    .any(|existing| existing.as_str() == trimmed)
            {
                non_emulated_samplers.push(trimmed.to_string());
            }
        }
    }

    let combined_texture_units = used_emulated_units.len() + non_emulated_samplers.len();
    if combined_texture_units > MAX_WEBGL2_COMBINED_TEXTURE_UNITS {
        return Err(format!(
            "anatomy GLSL uses {combined_texture_units} combined texture units, exceeding WebGL2 cap {MAX_WEBGL2_COMBINED_TEXTURE_UNITS}"
        ));
    }

    Ok((vs.source.clone(), fs.source.clone(), combined_texture_units))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prism_translates_anatomy_emf_wgsl_to_webgl2_es300_within_14_units() {
        let (vs_glsl, fs_glsl, combined_units) = validate_and_translate_anatomy_webgl2_es300()
            .expect("ANATOMY_EMF_UNIFIED_WGSL must translate cleanly to GLSL ES 300");

        assert!(vs_glsl.starts_with("#version 300 es"));
        assert!(fs_glsl.starts_with("#version 300 es"));
        assert!(
            combined_units <= MAX_WEBGL2_COMBINED_TEXTURE_UNITS,
            "combined_units ({combined_units}) exceeded {MAX_WEBGL2_COMBINED_TEXTURE_UNITS}"
        );
        assert!(combined_units >= 1, "emulated EMF storage buffer must account for >= 1 unit");
        assert!(
            !vs_glsl.contains("layout(std430") && !fs_glsl.contains("layout(std430"),
            "std430 SSBO blocks must never be emitted for WebGL2 ES 300"
        );
        assert!(
            fs_glsl.contains("uniform highp usampler2D "),
            "readonly EMF storage buffer must lower to usampler2D"
        );
        assert!(
            vs_glsl.contains("2.0"),
            "vertex shader must emit fallback clip-space remap when EXT_clip_control is absent"
        );
    }

    #[test]
    fn vis_only_epistemic_mask_rejects_non_visible_standpoints_fail_closed() {
        assert_eq!(
            validate_standpoint_for_epistemic_mask(
                AnatomyEmfStandpointPreset::HumanPhotopicD65.to_observer_standpoint(),
                EmfBandValidityMask::VIS_ONLY,
            ),
            Ok(())
        );
        assert_eq!(
            validate_standpoint_for_epistemic_mask(
                AnatomyEmfStandpointPreset::HumanScotopic.to_observer_standpoint(),
                EmfBandValidityMask::VIS_ONLY,
            ),
            Ok(())
        );

        for forbidden in [
            AnatomyEmfStandpointPreset::FalseColorNdvi,
            AnatomyEmfStandpointPreset::ThermalLwIr8To14Um,
            AnatomyEmfStandpointPreset::SwirMoisture1600Nm,
            AnatomyEmfStandpointPreset::PollinatorUvTrichromat,
            AnatomyEmfStandpointPreset::StokesDoLP,
        ] {
            assert!(
                validate_standpoint_for_epistemic_mask(
                    forbidden.to_observer_standpoint(),
                    EmfBandValidityMask::VIS_ONLY,
                )
                .is_err(),
                "{forbidden:?} must fail closed on EmfBandValidityMask::VIS_ONLY"
            );
            assert!(
                validate_standpoint_for_epistemic_mask(
                    forbidden.to_observer_standpoint(),
                    EmfBandValidityMask::ALL_BIOPHYSICAL,
                )
                .is_ok(),
                "{forbidden:?} must be admitted when ALL_BIOPHYSICAL is declared"
            );
        }
    }
}
