// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//!
//! GLSL ES 300 (`#version 300 es`) vertex and fragment shaders for `AnatomyWebGl2`,
//! supporting `a_uv` -> `v_uv` base-color `sampler2D` sampling, alpha-mask cutout,
//! and hardware `drawElementsInstanced` per-instance `mat4` transforms.

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(super) const VERTEX_SHADER: &str = r#"#version 300 es
precision highp float;
layout(location = 0) in vec3 a_position;
layout(location = 1) in vec4 a_color;
layout(location = 2) in vec3 a_normal;
layout(location = 3) in vec2 a_uv;
layout(location = 4) in vec4 a_inst_col0;
layout(location = 5) in vec4 a_inst_col1;
layout(location = 6) in vec4 a_inst_col2;
layout(location = 7) in vec4 a_inst_col3;
layout(location = 8) in uvec4 a_joints;
layout(location = 9) in vec4 a_weights;
uniform mat4 u_view_projection;
uniform vec2 u_native_material;
uniform float u_zero_to_one_clip;
uniform int u_instanced;
uniform int u_skinned;
uniform int u_joint_offset;
uniform sampler2D u_bone_palette_tex;
uniform vec4 u_uv_offset_scale;
uniform vec2 u_uv_rot_cs;
out vec3 v_world;
out vec4 v_color;
out vec3 v_normal;
out vec2 v_uv;

mat4 fetch_bone_mat4(int j) {
    int clamped = clamp(j, 0, 4095);
    int y = clamped >> 6;
    int x = (clamped & 63) << 2;
    vec4 c0 = texelFetch(u_bone_palette_tex, ivec2(x + 0, y), 0);
    vec4 c1 = texelFetch(u_bone_palette_tex, ivec2(x + 1, y), 0);
    vec4 c2 = texelFetch(u_bone_palette_tex, ivec2(x + 2, y), 0);
    vec4 c3 = texelFetch(u_bone_palette_tex, ivec2(x + 3, y), 0);
    return mat4(c0, c1, c2, c3);
}

void main() {
    vec3 local_pos = a_position;
    vec3 local_nrm = a_normal;
    if (u_skinned != 0) {
        float w_sum = a_weights.x + a_weights.y + a_weights.z + a_weights.w;
        if (w_sum > 1e-5) {
            vec4 w = a_weights / w_sum;
            mat4 skin_m =
                w.x * fetch_bone_mat4(u_joint_offset + int(a_joints.x)) +
                w.y * fetch_bone_mat4(u_joint_offset + int(a_joints.y)) +
                w.z * fetch_bone_mat4(u_joint_offset + int(a_joints.z)) +
                w.w * fetch_bone_mat4(u_joint_offset + int(a_joints.w));
            local_pos = (skin_m * vec4(a_position, 1.0)).xyz;
            local_nrm = mat3(skin_m) * a_normal;
        }
    }
    vec3 world_pos = local_pos;
    vec3 world_nrm = local_nrm;
    if (u_instanced != 0) {
        mat4 inst_m = mat4(a_inst_col0, a_inst_col1, a_inst_col2, a_inst_col3);
        world_pos = (inst_m * vec4(local_pos, 1.0)).xyz;
        world_nrm = mat3(inst_m) * local_nrm;
    }
    v_world = world_pos;
    v_color = a_color;
    v_normal = world_nrm;
    vec2 scaled_uv = a_uv * u_uv_offset_scale.zw;
    vec2 rot_uv = vec2(
        scaled_uv.x * u_uv_rot_cs.x - scaled_uv.y * u_uv_rot_cs.y,
        scaled_uv.x * u_uv_rot_cs.y + scaled_uv.y * u_uv_rot_cs.x
    );
    v_uv = rot_uv + u_uv_offset_scale.xy;
    gl_Position = u_view_projection * vec4(world_pos, 1.0);
    // The native lens supplies zero-to-one clip depth. WebGL clips at -w and +w unless EXT_clip_control is active.
    if (u_zero_to_one_clip < 0.5 && u_native_material.x >= 0.0) {
        gl_Position.z = 2.0 * gl_Position.z - gl_Position.w;
    }
}
"#;

#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub(super) const FRAGMENT_SHADER: &str = r#"#version 300 es
precision highp float;
in vec3 v_world;
in vec4 v_color;
in vec3 v_normal;
in vec2 v_uv;
uniform vec2 u_native_material;
uniform vec4 u_blend_base;
uniform vec4 u_base_factor;
uniform int u_multiply_vcol;
uniform sampler2D u_base_tex;
uniform int u_has_tex;
uniform float u_alpha_cutoff;
uniform vec3 u_sun_dir;
uniform float u_sun_int;
uniform float u_amb;
uniform vec3 u_eye;
uniform vec3 u_fog_rgb;
uniform float u_fog_density;
uniform float u_fog_falloff;
uniform float u_fog_max_opacity;
uniform float u_fog_enabled;
uniform float u_time;
uniform int u_standpoint_mode;
out vec4 out_color;

void main() {
    vec4 texel = vec4(1.0);
    if (u_has_tex != 0) {
        texel = texture(u_base_tex, v_uv);
        if (texel.a < u_alpha_cutoff) {
            discard;
        }
    }

    vec3 n = normalize(cross(dFdx(v_world), dFdy(v_world)));
    bool native = u_native_material.x >= 0.0;
    if (native && dot(v_normal, v_normal) > 0.0) {
        n = normalize(v_normal) * (gl_FrontFacing ? 1.0 : -1.0);
    }

    vec3 sun = u_sun_dir;
    if (dot(sun, sun) < 0.01) {
        sun = vec3(0.42, 0.86, 0.30);
    }
    vec3 key = normalize(sun);
    float sun_int = u_sun_int > 0.0 ? u_sun_int : 1.45;
    float amb = u_amb > 0.0 ? u_amb : 0.30;
    vec3 view_dir = normalize(u_eye - v_world);
    vec3 h = normalize(key + view_dir);

    bool is_water = !native && (v_color.b > 0.30 && v_color.b > v_color.r * 1.12 && v_world.y < 0.25);
    bool is_rock = !native && (v_color.r > 0.42 && v_color.r < 0.62 && abs(v_color.r - v_color.g) < 0.06 && abs(v_color.g - v_color.b) < 0.06 && !is_water);
    bool is_foliage = !native && (v_color.g > 0.25 && v_color.g > v_color.r * 1.05 && v_color.g > v_color.b * 1.02 && !is_rock && !is_water && v_world.y > 0.30);
    bool is_timber = !native && (v_color.r > 0.22 && v_color.r > v_color.b * 1.08 && !is_foliage && !is_rock && !is_water);
    bool is_ground = !native && (!is_foliage && !is_timber && !is_rock && !is_water && n.y > 0.35);

    if (is_foliage) {
        float f_noise = sin(v_world.x * 12.0) * cos(v_world.z * 12.0) * sin(v_world.y * 16.0);
        n = normalize(n + vec3(dFdx(f_noise) * 0.35, 0.08, dFdy(f_noise) * 0.35));
    } else if (is_timber) {
        float b_noise = sin(v_world.y * 22.0 + sin(v_world.x * 6.0) * 1.2) * 0.06;
        n = normalize(n + vec3(0.0, b_noise, 0.0));
    } else if (is_rock) {
        vec2 rock_uv = v_world.xz * 3.6 + v_world.y * 1.4;
        vec2 r_grid = floor(rock_uv);
        vec2 r_frac = fract(rock_uv);
        float min_d = 1.0;
        for (int j = -1; j <= 1; j++) {
            for (int i = -1; i <= 1; i++) {
                vec2 g = vec2(float(i), float(j));
                vec2 o = fract(sin(vec2(dot(r_grid + g, vec2(127.1, 311.7)), dot(r_grid + g, vec2(269.5, 183.3)))) * 43758.5453);
                vec2 diff = g + o - r_frac;
                min_d = min(min_d, dot(diff, diff));
            }
        }
        float rock_facet = sqrt(min_d);
        n = normalize(n + vec3(dFdx(rock_facet) * 0.45, 0.06, dFdy(rock_facet) * 0.45));
    } else if (is_water) {
        float wave1 = sin(v_world.x * 2.8 + v_world.z * 1.9 + u_time * 2.0);
        float wave2 = cos(v_world.x * 4.2 - v_world.z * 3.1 + u_time * 2.8);
        float w_wave = wave1 * 0.035 + wave2 * 0.025;
        n = normalize(n + vec3(dFdx(w_wave) * 0.85, 0.0, dFdy(w_wave) * 0.85));
    } else if (is_ground) {
        float g_noise = sin(v_world.x * 2.2 + sin(v_world.z * 1.8)) * 0.025;
        n = normalize(n + vec3(dFdx(g_noise) * 0.4, 0.0, dFdy(g_noise) * 0.4));
    }

    float ndl = clamp(dot(n, key), 0.0, 1.0);
    float diffuse = ndl * sun_int;
    float facing = clamp(abs(dot(n, view_dir)), 0.0, 1.0);
    float rim = pow(1.0 - facing, 3.5);

    vec4 surface;
    if (u_has_tex != 0) {
        vec3 tex_lin = pow(clamp(texel.rgb, 0.0, 1.0), vec3(2.2));
        vec4 factor = u_base_factor;
        if (u_multiply_vcol != 0) {
            factor *= v_color;
        }
        surface = vec4(tex_lin * factor.rgb, texel.a * factor.a);
    } else if (native && u_blend_base.a >= 0.0) {
        surface = u_blend_base;
    } else if (native && u_multiply_vcol == 0) {
        surface = u_base_factor;
    } else if (native) {
        surface = v_color * u_base_factor;
    } else {
        surface = v_color;
    }
    vec3 base_rgb = surface.rgb;
    if (is_ground) {
        float g_tex = sin(v_world.x * 2.4) * cos(v_world.z * 2.4) * 0.02 + sin(v_world.x * 6.0) * 0.01;
        base_rgb += vec3(g_tex * 0.6, g_tex * 1.1, g_tex * 0.4);
    } else if (is_rock) {
        float mineral_fleck = fract(sin(dot(floor(v_world.xyz * 16.0), vec3(12.9898, 78.233, 45.164))) * 43758.5453);
        if (mineral_fleck > 0.86) {
            base_rgb += vec3(0.07, 0.05, 0.04);
        } else if (mineral_fleck < 0.14) {
            base_rgb -= vec3(0.05, 0.05, 0.05);
        }
    } else if (is_water) {
        base_rgb = mix(vec3(0.06, 0.24, 0.36), vec3(0.14, 0.44, 0.54), clamp(n.y * 1.4 - 0.4, 0.0, 1.0));
    }

    vec3 col = base_rgb * (amb + diffuse) + base_rgb * rim * 0.28;

    float ndh = max(dot(n, h), 0.0);
    float ndv = max(dot(n, view_dir), 0.001);
    float rough = is_water ? 0.04 : (is_rock ? 0.46 : (is_timber ? 0.62 : (is_foliage ? 0.42 : 0.72)));
    if (native) rough = clamp(u_native_material.x, 0.045, 1.0);
    float alpha2 = rough * rough;
    float denom = (ndh * ndh * (alpha2 - 1.0) + 1.0);
    float D = alpha2 / (3.14159265 * denom * denom);
    float F0 = native ? 0.04 * u_native_material.y : (is_water ? 0.02 : (is_rock ? 0.06 : 0.04));
    float F = F0 + (1.0 - F0) * pow(1.0 - max(dot(h, view_dir), 0.0), 5.0);
    float spec = clamp((D * F) / (4.0 * ndv * ndl + 0.05), 0.0, 2.5);
    col += vec3(spec * ndl * sun_int * (is_water ? 0.95 : (is_rock ? 0.32 : 0.18)));

    if (is_foliage) {
        float sss = pow(clamp(dot(view_dir, -key), 0.0, 1.0), 3.0) * sun_int;
        col += vec3(0.14, 0.42, 0.16) * sss * 0.55;
    }

    float contact_ao = clamp((v_world.y + 0.22) * 2.4, 0.42, 1.0);
    if (!native) col *= contact_ao;

    if (u_fog_enabled > 0.5 && u_fog_density > 0.0) {
        float distance_to_eye = length(v_world - u_eye);
        float effective_dist = max(0.0, distance_to_eye - 35.0);
        if (effective_dist > 0.0) {
            float valley_factor = exp(-max(0.0, v_world.y) * u_fog_falloff);
            float extinction = u_fog_density * 0.4 * valley_factor;
            float fog = clamp(1.0 - exp(-extinction * effective_dist), 0.0, u_fog_max_opacity);
            col = mix(col, u_fog_rgb, fog);
        }
    }

    if (u_standpoint_mode == 1) {
        float rod_y = clamp(dot(col, vec3(0.165, 0.695, 0.340)), 0.0, 1.0);
        col = vec3(0.72 * rod_y, 0.94 * rod_y, 1.18 * rod_y);
    } else if (u_standpoint_mode == 2) {
        float uv_350 = clamp(base_rgb.b * 0.45, 0.0, 1.0);
        col = vec3(clamp(base_rgb.g, 0.0, 1.0) * (0.4 + 0.6 * ndl), clamp(base_rgb.b, 0.0, 1.0) * (0.4 + 0.6 * ndl), uv_350);
    } else if (u_standpoint_mode == 3) {
        float nir = clamp(is_foliage ? base_rgb.g * 1.45 : base_rgb.g * 0.65, 0.0, 1.0);
        float red_band = clamp(base_rgb.r, 0.0, 1.0);
        float ndvi = clamp((nir - red_band) / (nir + red_band + 1e-5), -1.0, 1.0);
        col = ndvi >= 0.0
            ? mix(vec3(0.78, 0.42, 0.14), vec3(0.08, 0.78, 0.24), clamp(ndvi / 0.85, 0.0, 1.0))
            : mix(vec3(0.34, 0.32, 0.30), vec3(0.10, 0.28, 0.56), clamp(-ndvi, 0.0, 1.0));
    } else if (u_standpoint_mode == 4) {
        float temp_norm = clamp(dot(col, vec3(0.299, 0.587, 0.114)) * 0.65 + (1.0 - rough) * 0.25, 0.0, 1.0);
        col = temp_norm < 0.5
            ? mix(vec3(0.02, 0.01, 0.12), vec3(0.88, 0.24, 0.08), temp_norm * 2.0)
            : mix(vec3(0.88, 0.24, 0.08), vec3(1.0, 0.99, 0.92), (temp_norm - 0.5) * 2.0);
    } else if (u_standpoint_mode == 5) {
        float nir = clamp(is_foliage ? base_rgb.g * 1.45 : base_rgb.g * 0.65, 0.0, 1.0);
        float swir = clamp(is_foliage ? base_rgb.g * 0.48 : base_rgb.r * 0.55, 0.0, 1.0);
        float ndwi = clamp((nir - swir) / (nir + swir + 1e-5), 0.0, 1.0);
        col = mix(vec3(0.84, 0.44, 0.14), vec3(0.08, 0.58, 0.88), ndwi);
    } else if (u_standpoint_mode == 6) {
        float q = (n.x * n.x - n.z * n.z) * 0.5;
        float u = n.x * n.z;
        float dolp = clamp(sqrt(q * q + u * u), 0.0, 1.0);
        float aolp = 0.5 * atan(u, abs(q) + abs(u) < 1e-8 ? 1e-6 : q);
        float phase = fract(aolp / 3.14159265);
        col = mix(vec3(0.25), vec3(0.5 + 0.5 * cos(phase * 6.2831853), 0.5 + 0.5 * sin(phase * 6.2831853), 0.85), dolp);
    }

    if (u_standpoint_mode <= 1) {
        vec3 x = col * 0.95;
        col = clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
    }

    if (u_standpoint_mode >= 7) {
        out_color = vec4(0.0, 0.0, 0.0, 0.0);
        return;
    }

    out_color = vec4(clamp(col, 0.0, 1.0), surface.a);
}
"#;

#[cfg(test)]
mod tests {
    use super::{FRAGMENT_SHADER, VERTEX_SHADER};

    #[test]
    fn webgl2_shaders_bind_uv_sampler2d_alpha_cutout_and_hardware_instancing() {
        assert!(VERTEX_SHADER.starts_with("#version 300 es"));
        assert!(VERTEX_SHADER.contains("layout(location = 3) in vec2 a_uv;"));
        assert!(VERTEX_SHADER.contains("layout(location = 4) in vec4 a_inst_col0;"));
        assert!(VERTEX_SHADER.contains("layout(location = 8) in uvec4 a_joints;"));
        assert!(VERTEX_SHADER.contains("layout(location = 9) in vec4 a_weights;"));
        assert!(VERTEX_SHADER.contains("uniform sampler2D u_bone_palette_tex;"));
        assert!(VERTEX_SHADER.contains("texelFetch(u_bone_palette_tex"));
        assert!(VERTEX_SHADER.contains("out vec2 v_uv;"));
        assert!(FRAGMENT_SHADER.starts_with("#version 300 es"));
        assert!(FRAGMENT_SHADER.contains("uniform sampler2D u_base_tex;"));
        assert!(FRAGMENT_SHADER.contains("if (texel.a < u_alpha_cutoff)"));
        assert!(FRAGMENT_SHADER.contains("discard;"));
    }
}
