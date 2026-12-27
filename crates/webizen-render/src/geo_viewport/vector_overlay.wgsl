// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// Curved Earth-Surface PMTiles/MVT Vector Overlay (Roads, Waterways, Buildings, Contours)
// + Curve-Following MSDF/SDF Label Atlas Shader
// Dual-backend WebGPU (WGSL / SPIR-V) + WebGL2 (GLSL ES 300 via prism_webgl2)

struct VectorOverlayUniforms {
    view_proj: mat4x4<f32>,
    // xyz = camera render-relative ENU [east_m, up_m, north_m], w = planet_radius_m
    camera_rel_pos_and_planet_r: vec4<f32>,
    // xy = viewport_size_px, z = style_zoom_level, w = curvature_enabled
    viewport_and_zoom: vec4<f32>,
    // xyz = normalized sun_dir_enu, w = time_seconds
    sun_and_time: vec4<f32>,
    // x = road_casing_start, y = edge_aa_feather, z = sdf_aa_width, w = sdf_halo_width
    style_and_sdf_params: vec4<f32>,
    // rgb = aerial_inscatter_rgb, w = haze_density_per_m
    aerial_inscatter_and_haze: vec4<f32>,
};

@group(0) @binding(0) var<uniform> overlay: VectorOverlayUniforms;
@group(0) @binding(1) var sdf_atlas_tex: texture_2d<f32>;
@group(0) @binding(2) var sdf_atlas_sampler: sampler;

fn unpack_rgba8_unorm(packed: u32) -> vec4<f32> {
    let r = f32(packed & 0xFFu) / 255.0;
    let g = f32((packed >> 8u) & 0xFFu) / 255.0;
    let b = f32((packed >> 16u) & 0xFFu) / 255.0;
    let a = f32((packed >> 24u) & 0xFFu) / 255.0;
    return vec4<f32>(r, g, b, a);
}

fn curved_earth_drop_m(horiz_dist_sq_m2: f32, planet_radius_m: f32) -> f32 {
    if (planet_radius_m <= 1000.0) {
        return 0.0;
    }
    let ratio_sq = min(horiz_dist_sq_m2 / (planet_radius_m * planet_radius_m), 1.0);
    return -horiz_dist_sq_m2 / (planet_radius_m * (1.0 + sqrt(max(1.0 - ratio_sq, 0.0))));
}

// -----------------------------------------------------------------------------
// Pass A: Curved Earth-Surface Vector Geometry (Roads, Waterways, Buildings, Contours)
// -----------------------------------------------------------------------------

struct VectorFeatureVsIn {
    @location(0) rel_pos_m: vec3<f32>,
    @location(1) feature_kind: u32,
    @location(2) normal_enu: vec3<f32>,
    @location(3) layer_bias_m: f32,
    @location(4) edge_uv: vec2<f32>,
    @location(5) fill_rgba8: u32,
    @location(6) casing_rgba8: u32,
};

struct VectorFeatureVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel_pos: vec3<f32>,
    @location(1) normal_enu: vec3<f32>,
    @location(2) edge_uv: vec2<f32>,
    @location(3) fill_rgba: vec4<f32>,
    @location(4) casing_rgba: vec4<f32>,
    @location(5) @interpolate(flat) feature_kind: u32,
};

@vertex
fn vs_vector_feature(vs_in: VectorFeatureVsIn) -> VectorFeatureVsOut {
    let cam_rel = overlay.camera_rel_pos_and_planet_r.xyz;
    var curve_drop = 0.0;
    if (overlay.viewport_and_zoom.w > 0.5) {
        let dxz = vs_in.rel_pos_m.xz - cam_rel.xz;
        curve_drop = curved_earth_drop_m(dot(dxz, dxz), overlay.camera_rel_pos_and_planet_r.w);
    }

    let n_safe = normalize(select(vec3<f32>(0.0, 1.0, 0.0), vs_in.normal_enu, length(vs_in.normal_enu) > 1.0e-4));
    let curved_pos = vec3<f32>(
        vs_in.rel_pos_m.x,
        vs_in.rel_pos_m.y + curve_drop,
        vs_in.rel_pos_m.z,
    ) + n_safe * vs_in.layer_bias_m;

    var out: VectorFeatureVsOut;
    out.clip_pos = overlay.view_proj * vec4<f32>(curved_pos, 1.0);
    out.world_rel_pos = curved_pos;
    out.normal_enu = n_safe;
    out.edge_uv = vs_in.edge_uv;
    out.fill_rgba = unpack_rgba8_unorm(vs_in.fill_rgba8);
    out.casing_rgba = unpack_rgba8_unorm(vs_in.casing_rgba8);
    out.feature_kind = vs_in.feature_kind;
    return out;
}

@fragment
fn fs_vector_feature(fs_in: VectorFeatureVsOut) -> @location(0) vec4<f32> {
    let d_edge = abs(fs_in.edge_uv.y * 2.0 - 1.0);
    let aa_w = clamp(overlay.style_and_sdf_params.y, 0.01, 0.35);
    let casing_start = clamp(overlay.style_and_sdf_params.x, 0.35, 0.95);
    let sun_dir = normalize(overlay.sun_and_time.xyz);
    let n_dir = normalize(fs_in.normal_enu);

    var color = fs_in.fill_rgba.rgb;
    var alpha = fs_in.fill_rgba.a;

    if (fs_in.feature_kind == 0u) {
        // Road: inner surface + outer casing + anti-aliased shoulder feather
        let casing_t = smoothstep(casing_start - aa_w * 0.5, casing_start + aa_w * 0.5, d_edge);
        color = mix(fs_in.fill_rgba.rgb, fs_in.casing_rgba.rgb, casing_t);
        alpha = fs_in.fill_rgba.a * (1.0 - smoothstep(1.0 - aa_w, 1.0, d_edge));
    } else if (fs_in.feature_kind == 1u) {
        // Waterway: longitudinal ripple highlight + soft bank blend
        let ripple = 0.05 * sin(fs_in.edge_uv.x * 20.0 - overlay.sun_and_time.w * 2.2);
        let bank_t = smoothstep(0.65, 1.0, d_edge);
        color = clamp(mix(fs_in.fill_rgba.rgb + vec3<f32>(ripple), fs_in.casing_rgba.rgb, bank_t * 0.5), vec3<f32>(0.0), vec3<f32>(1.0));
        alpha = fs_in.fill_rgba.a * (1.0 - smoothstep(1.0 - aa_w * 1.4, 1.0, d_edge));
    } else if (fs_in.feature_kind == 2u) {
        // Building footprint / 2.5D extrusion: directional sun + hemisphere sky lighting
        let ndotl = max(dot(n_dir, sun_dir), 0.0);
        let ambient = mix(0.34, 0.56, n_dir.y * 0.5 + 0.5);
        let wall_band = select(1.0, 0.94 + 0.06 * cos(fs_in.edge_uv.y * 18.8495), abs(n_dir.y) < 0.5);
        color = fs_in.fill_rgba.rgb * (ambient + 0.62 * ndotl) * wall_band;
    } else {
        // Topographic contour / cadastral boundary stroke
        alpha = fs_in.fill_rgba.a * (1.0 - smoothstep(1.0 - aa_w * 1.5, 1.0, d_edge));
    }

    let cam_dist = length(fs_in.world_rel_pos - overlay.camera_rel_pos_and_planet_r.xyz);
    let trans = exp(-cam_dist * max(overlay.aerial_inscatter_and_haze.w, 0.0));
    let final_rgb = mix(overlay.aerial_inscatter_and_haze.rgb, color, trans);
    return vec4<f32>(max(final_rgb, vec3<f32>(0.0)), clamp(alpha, 0.0, 1.0));
}

// -----------------------------------------------------------------------------
// Pass B: Curve-Following MSDF / SDF Glyph Atlas Labels
// -----------------------------------------------------------------------------

struct SdfLabelVsIn {
    @builtin(vertex_index) vertex_index: u32,
    // xyz = world rel ENU (when w > 0.5) or xy = screen center_px (when w <= 0.5)
    @location(0) anchor_and_mode: vec4<f32>,
    // xy = half_size_px, zw = [cos_angle, sin_angle]
    @location(1) quad_metrics: vec4<f32>,
    // x = atlas_glyph_slot (0..95), y = fill_rgba8, z = halo_rgba8, w = flags
    @location(2) glyph_and_colors: vec4<u32>,
};

struct SdfLabelVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) atlas_uv: vec2<f32>,
    @location(1) fill_rgba: vec4<f32>,
    @location(2) halo_rgba: vec4<f32>,
};

@vertex
fn vs_sdf_label(vs_in: SdfLabelVsIn) -> SdfLabelVsOut {
    let vid = vs_in.vertex_index % 6u;
    var corner = vec2<f32>(-1.0, -1.0);
    if (vid == 1u) {
        corner = vec2<f32>(1.0, -1.0);
    } else if (vid == 2u || vid == 4u) {
        corner = vec2<f32>(1.0, 1.0);
    } else if (vid == 5u) {
        corner = vec2<f32>(-1.0, 1.0);
    }

    let vp = max(overlay.viewport_and_zoom.xy, vec2<f32>(1.0, 1.0));
    let half_px = vs_in.quad_metrics.xy;
    let cos_a = vs_in.quad_metrics.z;
    let sin_a = vs_in.quad_metrics.w;
    let local_px = corner * half_px;
    let rotated_px = vec2<f32>(
        local_px.x * cos_a - local_px.y * sin_a,
        local_px.x * sin_a + local_px.y * cos_a,
    );
    let ndc_delta = vec2<f32>(rotated_px.x * 2.0 / vp.x, -rotated_px.y * 2.0 / vp.y);

    var base_clip = vec4<f32>(0.0, 0.0, 0.5, 1.0);
    if (vs_in.anchor_and_mode.w > 0.5) {
        var world_anchor = vs_in.anchor_and_mode.xyz;
        if (overlay.viewport_and_zoom.w > 0.5) {
            let dxz = world_anchor.xz - overlay.camera_rel_pos_and_planet_r.xz;
            world_anchor.y = world_anchor.y + curved_earth_drop_m(
                dot(dxz, dxz),
                overlay.camera_rel_pos_and_planet_r.w,
            );
        }
        base_clip = overlay.view_proj * vec4<f32>(world_anchor, 1.0);
    } else {
        let ndc_center = vec2<f32>(
            (vs_in.anchor_and_mode.x / vp.x) * 2.0 - 1.0,
            1.0 - (vs_in.anchor_and_mode.y / vp.y) * 2.0,
        );
        base_clip = vec4<f32>(ndc_center, 0.5, 1.0);
    }

    let safe_w = select(base_clip.w, 1.0e-4, abs(base_clip.w) < 1.0e-4);
    let final_clip = vec4<f32>(
        base_clip.xy + ndc_delta * abs(safe_w),
        base_clip.z,
        safe_w,
    );

    // 16 cols x 6 rows procedural MSDF glyph atlas (96 ASCII glyphs, 32x32 px per cell)
    let slot = min(vs_in.glyph_and_colors.x, 95u);
    let col = f32(slot % 16u);
    let row = f32(slot / 16u);
    let local_uv = clamp(corner * 0.5 + vec2<f32>(0.5, 0.5), vec2<f32>(0.02), vec2<f32>(0.98));
    let atlas_uv = vec2<f32>((col + local_uv.x) / 16.0, (row + local_uv.y) / 6.0);

    var out: SdfLabelVsOut;
    out.clip_pos = final_clip;
    out.atlas_uv = atlas_uv;
    out.fill_rgba = unpack_rgba8_unorm(vs_in.glyph_and_colors.y);
    out.halo_rgba = unpack_rgba8_unorm(vs_in.glyph_and_colors.z);
    return out;
}

@fragment
fn fs_sdf_label(fs_in: SdfLabelVsOut) -> @location(0) vec4<f32> {
    let msdf = textureSample(sdf_atlas_tex, sdf_atlas_sampler, fs_in.atlas_uv).rgb;
    let sd = max(min(msdf.r, msdf.g), min(max(msdf.r, msdf.g), msdf.b));
    let aa_w = clamp(overlay.style_and_sdf_params.z, 0.01, 0.25);
    let halo_w = clamp(overlay.style_and_sdf_params.w, 0.02, 0.42);

    let halo_alpha = smoothstep(0.5 - halo_w - aa_w, 0.5 - halo_w + aa_w, sd) * fs_in.halo_rgba.a;
    let fill_alpha = smoothstep(0.5 - aa_w, 0.5 + aa_w, sd) * fs_in.fill_rgba.a;
    let out_alpha = max(halo_alpha, fill_alpha);
    let out_rgb = mix(fs_in.halo_rgba.rgb, fs_in.fill_rgba.rgb, clamp(fill_alpha / max(out_alpha, 1.0e-4), 0.0, 1.0));
    return vec4<f32>(out_rgb, out_alpha);
}
