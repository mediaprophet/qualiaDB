// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// GPU CDLOD Quadtree Morphing Terrain + Crack-Free Vertical Skirts + SLGA Subsurface Cutaway
// Dual-backend WebGPU (WGSL / SPIR-V) + WebGL2 (GLSL ES 300 via prism_webgl2)

struct CdlodFrameUniforms {
    view_proj: mat4x4<f32>,
    // xyz = camera render-relative ENU [east_m, up_m, north_m], w = planet_radius_m
    camera_rel_pos_and_planet_r: vec4<f32>,
    // xyz = normalized sun direction in ENU, w = sun illuminance multiplier
    sun_dir_and_intensity: vec4<f32>,
    // x = min_elev_m, y = max_elev_m, z = contour_interval_m, w = triplanar_freq_inv_m
    splat_elev_params: vec4<f32>,
    // rgb = aerial inscatter radiance, w = exponential haze extinction (1/m)
    aerial_inscatter_and_haze: vec4<f32>,
    // x = inv_grid_subdivisions, y = skirt_shade_factor, z = curvature_enabled, w = contour_strength
    grid_and_flags: vec4<f32>,
    // x = cutaway_plane_east_m, y = slga_cutaway_enabled, z = slga_total_depth_m, w = moisture_bias
    subsurface_cutaway: vec4<f32>,
};

@group(0) @binding(0) var<uniform> frame: CdlodFrameUniforms;
@group(0) @binding(1) var dem_height_tex: texture_2d<f32>;

struct CdlodVsIn {
    @location(0) grid_uv: vec2<f32>,
    @location(1) morph_parity: vec2<f32>,
    @location(2) skirt_info: vec2<f32>,
    // Instance attributes (CdlodNodeInstanceGpu, 64 B):
    // xyz = floating-origin relative [rel_east_m, rel_base_up_m, rel_north_m], w = patch_size_m
    @location(3) rel_origin_and_size: vec4<f32>,
    // xy = uv_min, zw = uv_span inside dem_height_tex
    @location(4) dem_uv_rect: vec4<f32>,
    // x = morph_start_m (or direct factor if y <= x), y = morph_end_m, z = skirt_drop_m, w = lod_level
    @location(5) morph_skirt_lod: vec4<f32>,
    // x = height_scale, y = height_bias_m, z = dem_texel_world_m, w = moisture_weight
    @location(6) elevation_and_layer: vec4<f32>,
};

struct CdlodVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_rel_pos: vec3<f32>,
    @location(1) dem_uv: vec2<f32>,
    @location(2) elev_and_morph: vec2<f32>,
    @location(3) skirt_texel_moisture: vec4<f32>,
};

fn sample_dem_bilinear(uv: vec2<f32>) -> f32 {
    let dims = textureDimensions(dem_height_tex, 0);
    let max_x = max(i32(dims.x) - 1, 0);
    let max_y = max(i32(dims.y) - 1, 0);
    let u_coord = clamp(uv.x, 0.0, 1.0) * f32(max_x);
    let v_coord = clamp(uv.y, 0.0, 1.0) * f32(max_y);
    let x0 = clamp(i32(floor(u_coord)), 0, max_x);
    let y0 = clamp(i32(floor(v_coord)), 0, max_y);
    let x1 = min(x0 + 1, max_x);
    let y1 = min(y0 + 1, max_y);
    let fx = u_coord - f32(x0);
    let fy = v_coord - f32(y0);
    let h00 = textureLoad(dem_height_tex, vec2<i32>(x0, y0), 0).x;
    let h10 = textureLoad(dem_height_tex, vec2<i32>(x1, y0), 0).x;
    let h01 = textureLoad(dem_height_tex, vec2<i32>(x0, y1), 0).x;
    let h11 = textureLoad(dem_height_tex, vec2<i32>(x1, y1), 0).x;
    return mix(mix(h00, h10, fx), mix(h01, h11, fx), fy);
}

fn compute_curved_earth_drop_m(horiz_dist_sq_m2: f32, planet_radius_m: f32) -> f32 {
    if (planet_radius_m <= 1000.0) {
        return 0.0;
    }
    let ratio_sq = min(horiz_dist_sq_m2 / (planet_radius_m * planet_radius_m), 1.0);
    return -horiz_dist_sq_m2 / (planet_radius_m * (1.0 + sqrt(max(1.0 - ratio_sq, 0.0))));
}

@vertex
fn vs_cdlod_terrain(vs_in: CdlodVsIn) -> CdlodVsOut {
    let patch_size_m = vs_in.rel_origin_and_size.w;
    let unmorphed_xz = vs_in.rel_origin_and_size.xz + vs_in.grid_uv * patch_size_m;
    let unmorphed_dem_uv = vs_in.dem_uv_rect.xy + vs_in.grid_uv * vs_in.dem_uv_rect.zw;
    let prelim_h = sample_dem_bilinear(unmorphed_dem_uv) * vs_in.elevation_and_layer.x + vs_in.elevation_and_layer.y;
    let prelim_pos = vec3<f32>(unmorphed_xz.x, vs_in.rel_origin_and_size.y + prelim_h, unmorphed_xz.y);

    let cam_rel = frame.camera_rel_pos_and_planet_r.xyz;
    let dist_to_cam = length(prelim_pos - cam_rel);
    let morph_start = vs_in.morph_skirt_lod.x;
    let morph_end = vs_in.morph_skirt_lod.y;
    var morph_k = clamp(morph_start, 0.0, 1.0);
    if (morph_end > morph_start + 1.0e-4) {
        morph_k = clamp((dist_to_cam - morph_start) / (morph_end - morph_start), 0.0, 1.0);
    }

    let inv_subdiv = frame.grid_and_flags.x;
    let morphed_grid_uv = clamp(
        vs_in.grid_uv - morph_k * vs_in.morph_parity * inv_subdiv,
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
    );
    let morphed_dem_uv = vs_in.dem_uv_rect.xy + morphed_grid_uv * vs_in.dem_uv_rect.zw;
    let elev_ahd_m =
        sample_dem_bilinear(morphed_dem_uv) * vs_in.elevation_and_layer.x + vs_in.elevation_and_layer.y;

    let horiz_xz = vs_in.rel_origin_and_size.xz + morphed_grid_uv * patch_size_m;
    var curve_drop_m = 0.0;
    if (frame.grid_and_flags.z > 0.5) {
        let dxz = horiz_xz - cam_rel.xz;
        curve_drop_m = compute_curved_earth_drop_m(dot(dxz, dxz), frame.camera_rel_pos_and_planet_r.w);
    }

    let skirt_weight = vs_in.skirt_info.x;
    let skirt_drop_m = skirt_weight * vs_in.morph_skirt_lod.z;
    let world_rel = vec3<f32>(
        horiz_xz.x,
        vs_in.rel_origin_and_size.y + elev_ahd_m + curve_drop_m - skirt_drop_m,
        horiz_xz.y,
    );

    var out: CdlodVsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(world_rel, 1.0);
    out.world_rel_pos = world_rel;
    out.dem_uv = morphed_dem_uv;
    out.elev_and_morph = vec2<f32>(elev_ahd_m - skirt_drop_m, morph_k);
    out.skirt_texel_moisture = vec4<f32>(
        skirt_weight,
        vs_in.skirt_info.y,
        max(vs_in.elevation_and_layer.z, 0.25),
        clamp(vs_in.elevation_and_layer.w + frame.subsurface_cutaway.w, 0.0, 1.0),
    );
    return out;
}

fn sample_dem_normal_enu(uv: vec2<f32>, texel_world_m: f32, height_scale: f32) -> vec3<f32> {
    let dims = textureDimensions(dem_height_tex, 0);
    let inv_w = 1.0 / max(f32(dims.x) - 1.0, 1.0);
    let inv_h = 1.0 / max(f32(dims.y) - 1.0, 1.0);
    let h_l = sample_dem_bilinear(uv - vec2<f32>(inv_w, 0.0)) * height_scale;
    let h_r = sample_dem_bilinear(uv + vec2<f32>(inv_w, 0.0)) * height_scale;
    let h_d = sample_dem_bilinear(uv - vec2<f32>(0.0, inv_h)) * height_scale;
    let h_u = sample_dem_bilinear(uv + vec2<f32>(0.0, inv_h)) * height_scale;
    let denom = max(2.0 * texel_world_m, 0.1);
    let dh_dx = (h_r - h_l) / denom;
    let dh_dz = (h_u - h_d) / denom;
    return normalize(vec3<f32>(-dh_dx, 1.0, -dh_dz));
}

fn evaluate_slga_6horizon_color(depth_below_surface_m: f32, total_depth_m: f32) -> vec3<f32> {
    let t = clamp(depth_below_surface_m / max(total_depth_m, 0.5), 0.0, 1.0);
    // 6-layer Australian SLGA soil stratigraphy horizons (0-5, 5-15, 15-30, 30-60, 60-100, 100-200 cm)
    let h0_organic = vec3<f32>(0.16, 0.13, 0.09);
    let h1_topsoil = vec3<f32>(0.24, 0.17, 0.11);
    let h2_eluvial = vec3<f32>(0.34, 0.24, 0.15);
    let h3_illuvial_clay = vec3<f32>(0.41, 0.23, 0.13);
    let h4_saprolite = vec3<f32>(0.37, 0.31, 0.24);
    let h5_bedrock = vec3<f32>(0.30, 0.29, 0.27);
    if (t < 0.05) {
        return mix(h0_organic, h1_topsoil, t / 0.05);
    } else if (t < 0.15) {
        return mix(h1_topsoil, h2_eluvial, (t - 0.05) / 0.10);
    } else if (t < 0.35) {
        return mix(h2_eluvial, h3_illuvial_clay, (t - 0.15) / 0.20);
    } else if (t < 0.65) {
        return mix(h3_illuvial_clay, h4_saprolite, (t - 0.35) / 0.30);
    }
    return mix(h4_saprolite, h5_bedrock, (t - 0.65) / 0.35);
}

@fragment
fn fs_cdlod_terrain(fs_in: CdlodVsOut) -> @location(0) vec4<f32> {
    let skirt_w = fs_in.skirt_texel_moisture.x;
    let texel_m = fs_in.skirt_texel_moisture.z;
    let moisture = fs_in.skirt_texel_moisture.w;
    let elev_m = fs_in.elev_and_morph.x;

    var normal_enu = sample_dem_normal_enu(fs_in.dem_uv, texel_m, 1.0);
    let side_code = fs_in.skirt_texel_moisture.y;
    if (skirt_w > 0.05) {
        var skirt_n = vec3<f32>(0.0, 1.0, 0.0);
        if (side_code < 1.5) {
            skirt_n = vec3<f32>(0.0, 0.15, -1.0);
        } else if (side_code < 2.5) {
            skirt_n = vec3<f32>(0.0, 0.15, 1.0);
        } else if (side_code < 3.5) {
            skirt_n = vec3<f32>(-1.0, 0.15, 0.0);
        } else {
            skirt_n = vec3<f32>(1.0, 0.15, 0.0);
        }
        normal_enu = normalize(mix(normal_enu, normalize(skirt_n), clamp(skirt_w * 1.5, 0.0, 1.0)));
    }

    let slope = clamp(1.0 - normal_enu.y, 0.0, 1.0);
    let min_e = frame.splat_elev_params.x;
    let max_e = max(frame.splat_elev_params.y, min_e + 1.0);
    let elev_norm = clamp((elev_m - min_e) / (max_e - min_e), 0.0, 1.0);

    // Multi-scale triplanar micro-variation (anti-0.59m/texel blur)
    let freq = max(frame.splat_elev_params.w, 0.05);
    let p_tri = fs_in.world_rel_pos * freq;
    let tri_w = abs(normal_enu);
    let tri_sum = max(tri_w.x + tri_w.y + tri_w.z, 1.0e-4);
    let micro_yz = sin(p_tri.y * 3.1) * cos(p_tri.z * 2.7);
    let micro_xz = sin(p_tri.x * 2.9) * cos(p_tri.z * 3.3);
    let micro_xy = sin(p_tri.x * 3.5) * cos(p_tri.y * 2.5);
    let triplanar_detail =
        ((micro_yz * tri_w.x + micro_xz * tri_w.y + micro_xy * tri_w.z) / tri_sum) * 0.06;

    // 4-biome elevation / slope / moisture splat (riparian shingle, woodland duff, grassland, cliff rock)
    let riparian_col = vec3<f32>(0.24, 0.22, 0.16);
    let grassland_col = vec3<f32>(0.27, 0.25, 0.12);
    let woodland_col = vec3<f32>(0.16, 0.20, 0.10);
    let volcanic_rock_col = vec3<f32>(0.31, 0.29, 0.26);
    let alpine_col = vec3<f32>(0.68, 0.70, 0.73);

    var base_albedo = mix(grassland_col, woodland_col, clamp(moisture * 0.85 + 0.15, 0.0, 1.0));
    base_albedo = mix(riparian_col, base_albedo, smoothstep(0.02, 0.18, elev_norm));
    let rock_mask = smoothstep(0.22, 0.52, slope);
    base_albedo = mix(base_albedo, volcanic_rock_col, rock_mask);
    base_albedo = mix(base_albedo, alpine_col, smoothstep(0.84, 0.96, elev_norm) * (1.0 - rock_mask * 0.6));
    base_albedo = clamp(base_albedo + vec3<f32>(triplanar_detail), vec3<f32>(0.02), vec3<f32>(0.95));

    // Optional 6-layer SLGA soil stratigraphy cutaway on vertical skirt / trench faces
    if (frame.subsurface_cutaway.y > 0.5 && skirt_w > 0.02) {
        let slga_col = evaluate_slga_6horizon_color(
            skirt_w * frame.subsurface_cutaway.z,
            frame.subsurface_cutaway.z,
        );
        base_albedo = mix(base_albedo, slga_col, clamp(skirt_w * 2.0, 0.0, 1.0));
    }

    // Hypsometric contour overlay when contour_interval_m > 0
    let contour_step = frame.splat_elev_params.z;
    let contour_strength = frame.grid_and_flags.w;
    if (contour_step > 0.1 && contour_strength > 0.001 && skirt_w < 0.01) {
        let phase = abs(fract(elev_m / contour_step + 0.5) - 0.5);
        let line_w = clamp(0.035 + slope * 0.08, 0.02, 0.18);
        let contour_mask = 1.0 - smoothstep(0.0, line_w, phase);
        base_albedo = mix(base_albedo, base_albedo * 0.48, contour_mask * contour_strength);
    }

    let sun_dir = normalize(frame.sun_dir_and_intensity.xyz);
    let sun_int = max(frame.sun_dir_and_intensity.w, 0.0);
    let ndotl = max(dot(normal_enu, sun_dir), 0.0);
    let hemi_sky = mix(vec3<f32>(0.10, 0.09, 0.08), vec3<f32>(0.22, 0.28, 0.38), normal_enu.y * 0.5 + 0.5);
    let skirt_atten = mix(1.0, frame.grid_and_flags.y, clamp(skirt_w, 0.0, 1.0));
    var lit_rgb = base_albedo * (hemi_sky + vec3<f32>(1.0, 0.96, 0.90) * ndotl * sun_int) * skirt_atten;

    // Exponential Rayleigh/Mie aerial perspective blend over camera range
    let cam_dist = length(fs_in.world_rel_pos - frame.camera_rel_pos_and_planet_r.xyz);
    let haze_k = max(frame.aerial_inscatter_and_haze.w, 0.0);
    let transmittance = exp(-cam_dist * haze_k);
    lit_rgb = mix(frame.aerial_inscatter_and_haze.xyz, lit_rgb, transmittance);

    return vec4<f32>(max(lit_rgb, vec3<f32>(0.0)), 1.0);
}
