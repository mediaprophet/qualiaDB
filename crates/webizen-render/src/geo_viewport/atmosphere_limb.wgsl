// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
// 6-Band Rayleigh / Mie / Ozone Planetary Horizon Limb & Aerial Perspective Shader
// Scales seamlessly from Orbital (M0) through Stratosphere to Ground (M2).
// Dual-backend WebGPU (WGSL / SPIR-V) + WebGL2 (GLSL ES 300 via prism_webgl2)

struct AtmosphereLimbUniforms {
    // Columns of inverse view-projection matrix (maps NDC -> ray direction in ENU/ECEF)
    inv_view_proj: mat4x4<f32>,
    // xyz = camera position relative to planet center (metres), w = camera_altitude_m
    cam_from_center_and_alt_m: vec4<f32>,
    // xyz = normalized sun direction, w = sun_intensity
    sun_dir_and_intensity: vec4<f32>,
    // x = planet_radius_m, y = atmosphere_top_m, z = rayleigh_scale_h_m, w = mie_scale_h_m
    radii_and_scales_m: vec4<f32>,
    // xyz = beta_rayleigh (1/m), w = mie_g (Henyey-Greenstein asymmetry)
    beta_rayleigh_and_mie_g: vec4<f32>,
    // xyz = beta_mie (1/m), w = ozone_peak_h_m
    beta_mie_and_ozone_h: vec4<f32>,
    // xyz = beta_ozone (Chappuis absorption 1/m), w = ozone_half_width_m
    beta_ozone_and_width: vec4<f32>,
    // x = view_step_count, y = sun_step_count, z = exposure, w = ground_albedo_factor
    integrator_and_tone: vec4<f32>,
};

@group(0) @binding(0) var<uniform> atmo: AtmosphereLimbUniforms;

struct LimbVsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) ndc_xy: vec2<f32>,
};

@vertex
fn vs_atmosphere_limb(@builtin(vertex_index) vertex_index: u32) -> LimbVsOut {
    // Fullscreen triangle covering NDC [-1, 1]^2 with 0 vertex buffer bindings
    var pos = vec2<f32>(-1.0, -1.0);
    if (vertex_index == 1u) {
        pos = vec2<f32>(3.0, -1.0);
    } else if (vertex_index == 2u) {
        pos = vec2<f32>(-1.0, 3.0);
    }
    var out: LimbVsOut;
    out.clip_pos = vec4<f32>(pos, 0.0, 1.0);
    out.ndc_xy = pos;
    return out;
}

fn ray_sphere_intersect(ro: vec3<f32>, rd: vec3<f32>, radius: f32) -> vec2<f32> {
    let b = dot(ro, rd);
    let c = dot(ro, ro) - radius * radius;
    let disc = b * b - c;
    if (disc < 0.0) {
        return vec2<f32>(1.0, -1.0);
    }
    let s = sqrt(disc);
    return vec2<f32>(-b - s, -b + s);
}

fn ozone_density(altitude_m: f32, peak_h_m: f32, half_width_m: f32) -> f32 {
    let hw = max(half_width_m, 1000.0);
    return max(0.0, 1.0 - abs(altitude_m - peak_h_m) / hw);
}

fn optical_depth_to_sun(p: vec3<f32>, sun_dir: vec3<f32>, r_p: f32, r_top: f32) -> vec3<f32> {
    let sun_hit = ray_sphere_intersect(p, sun_dir, r_top);
    if (sun_hit.y <= 0.0) {
        return vec3<f32>(0.0);
    }
    let n_sun = clamp(i32(atmo.integrator_and_tone.y), 2, 8);
    let ds = sun_hit.y / f32(n_sun);
    let h_r = max(atmo.radii_and_scales_m.z, 1.0);
    let h_m = max(atmo.radii_and_scales_m.w, 1.0);
    let oz_peak = atmo.beta_mie_and_ozone_h.w;
    let oz_hw = atmo.beta_ozone_and_width.w;

    var od_r = 0.0;
    var od_m = 0.0;
    var od_oz = 0.0;
    for (var j: i32 = 0; j < 8; j = j + 1) {
        if (j >= n_sun) {
            break;
        }
        let tj = (f32(j) + 0.5) * ds;
        let pj = p + sun_dir * tj;
        let hj = max(length(pj) - r_p, 0.0);
        od_r = od_r + exp(-hj / h_r) * ds;
        od_m = od_m + exp(-hj / h_m) * ds;
        od_oz = od_oz + ozone_density(hj, oz_peak, oz_hw) * ds;
    }
    let beta_r = atmo.beta_rayleigh_and_mie_g.xyz;
    let beta_m = atmo.beta_mie_and_ozone_h.xyz * 1.11;
    let beta_oz = atmo.beta_ozone_and_width.xyz;
    return beta_r * od_r + beta_m * od_m + beta_oz * od_oz;
}

@fragment
fn fs_atmosphere_limb(fs_in: LimbVsOut) -> @location(0) vec4<f32> {
    let p_near = atmo.inv_view_proj * vec4<f32>(fs_in.ndc_xy, 1.0, 1.0);
    let p_far = atmo.inv_view_proj * vec4<f32>(fs_in.ndc_xy, 0.0, 1.0);
    let near_w = p_near.xyz / select(p_near.w, 1.0e-5, abs(p_near.w) < 1.0e-5);
    let far_w = p_far.xyz / select(p_far.w, 1.0e-5, abs(p_far.w) < 1.0e-5);
    let ray_delta = far_w - near_w;
    let view_dir = normalize(select(vec3<f32>(0.0, 1.0, 0.0), ray_delta, length(ray_delta) > 1.0e-6));

    let r_p = max(atmo.radii_and_scales_m.x, 1000.0);
    let atmo_h = max(atmo.radii_and_scales_m.y, 1000.0);
    let r_top = r_p + atmo_h;
    let ro = atmo.cam_from_center_and_alt_m.xyz;
    let sun_dir = normalize(atmo.sun_dir_and_intensity.xyz);

    let top_hit = ray_sphere_intersect(ro, view_dir, r_top);
    if (top_hit.y <= 0.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    let t_start = max(top_hit.x, 0.0);
    var t_end = top_hit.y;
    var hits_planet = false;
    let planet_hit = ray_sphere_intersect(ro, view_dir, r_p);
    if (planet_hit.x > t_start && planet_hit.x < t_end) {
        t_end = planet_hit.x;
        hits_planet = true;
    }
    if (t_end <= t_start + 1.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    let n_steps = clamp(i32(atmo.integrator_and_tone.x), 4, 32);
    let ds = (t_end - t_start) / f32(n_steps);
    let mu = dot(view_dir, sun_dir);
    let pi = 3.14159265;
    let phase_r = (3.0 / (16.0 * pi)) * (1.0 + mu * mu);
    let g = clamp(atmo.beta_rayleigh_and_mie_g.w, -0.98, 0.98);
    let mie_den = max(1.0 + g * g - 2.0 * g * mu, 1.0e-4);
    let phase_m =
        (3.0 * (1.0 - g * g) / (8.0 * pi * (2.0 + g * g))) * ((1.0 + mu * mu) / (mie_den * sqrt(mie_den)));

    let beta_r = atmo.beta_rayleigh_and_mie_g.xyz;
    let beta_m = atmo.beta_mie_and_ozone_h.xyz;
    let beta_oz = atmo.beta_ozone_and_width.xyz;
    let h_r = max(atmo.radii_and_scales_m.z, 1.0);
    let h_m = max(atmo.radii_and_scales_m.w, 1.0);
    let oz_peak = atmo.beta_mie_and_ozone_h.w;
    let oz_hw = atmo.beta_ozone_and_width.w;
    let sun_intensity = max(atmo.sun_dir_and_intensity.w, 0.0);

    var tau_view = vec3<f32>(0.0);
    var in_scatter = vec3<f32>(0.0);

    for (var i: i32 = 0; i < 32; i = i + 1) {
        if (i >= n_steps) {
            break;
        }
        let t = t_start + (f32(i) + 0.5) * ds;
        let p = ro + view_dir * t;
        let r_len = length(p);
        let h = max(r_len - r_p, 0.0);
        if (h > atmo_h) {
            continue;
        }

        let rho_r = exp(-h / h_r);
        let rho_m = exp(-h / h_m);
        let rho_oz = ozone_density(h, oz_peak, oz_hw);

        // Earth shadow umbra test
        let p_dot_s = dot(p, sun_dir);
        let in_shadow = p_dot_s < 0.0 && (r_len * r_len - p_dot_s * p_dot_s) < (r_p * r_p);
        var trans_sun = vec3<f32>(0.0);
        if (!in_shadow) {
            let tau_sun = optical_depth_to_sun(p, sun_dir, r_p, r_top);
            trans_sun = exp(-tau_sun);
        }

        let ext = beta_r * rho_r + beta_m * (rho_m * 1.11) + beta_oz * rho_oz;
        let scat = beta_r * (rho_r * phase_r) + beta_m * (rho_m * phase_m);
        let trans_view = exp(-tau_view);
        in_scatter = in_scatter + scat * sun_intensity * trans_sun * trans_view * ds;
        tau_view = tau_view + ext * ds;
    }

    let trans_total = exp(-tau_view);

    // Solar disc highlight (visible above horizon and unobscured by planet body)
    if (!hits_planet) {
        let sun_disc = smoothstep(0.99945, 0.99985, mu);
        in_scatter = in_scatter + vec3<f32>(1.0, 0.96, 0.90) * (sun_intensity * 2.5 * sun_disc) * trans_total;
    }

    // Subtle planet limb albedo glow when viewed from orbital altitude (M0)
    let alt_m = max(atmo.cam_from_center_and_alt_m.w, 0.0);
    if (hits_planet && alt_m > 15000.0) {
        let gp = normalize(ro + view_dir * t_end);
        let ndotl_g = max(dot(gp, sun_dir), 0.0);
        let ocean_tint = vec3<f32>(0.03, 0.09, 0.22);
        let ground_col = ocean_tint * ndotl_g * sun_intensity * atmo.integrator_and_tone.w;
        in_scatter = in_scatter + ground_col * trans_total;
    }

    let exposure = max(atmo.integrator_and_tone.z, 0.01);
    let mapped = vec3<f32>(1.0) - exp(-in_scatter * exposure);
    let avg_opacity = clamp(1.0 - (trans_total.x + trans_total.y + trans_total.z) * 0.3333333, 0.0, 1.0);
    let limb_alpha = select(avg_opacity, 1.0, hits_planet || alt_m < 80000.0);
    return vec4<f32>(clamp(mapped, vec3<f32>(0.0), vec3<f32>(1.0)), limb_alpha);
}
