// HUD Glassmorphism & Chromatic Dispersion Dual-Pass Blur Compute Kernel
// Evaluates depth-aware frosted glass refraction and RGB dispersion for holographic UI.

struct GlassParams {
    width: u32,
    height: u32,
    blur_radius: f32,
    dispersion: f32, // Chromatic separation in pixels
    refraction_index: f32,
    opacity: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> params: GlassParams;
@group(0) @binding(1) var input_texture: texture_2d<f32>;
@group(0) @binding(2) var output_texture: texture_storage_2d<rgba8unorm, write>;

@compute @workgroup_size(16, 16)
fn hud_glass_blur_main(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let x = global_id.x;
    let y = global_id.y;

    if (x >= params.width || y >= params.height) {
        return;
    }

    let coord = vec2<i32>(i32(x), i32(y));
    let max_coord = vec2<i32>(i32(params.width - 1u), i32(params.height - 1u));
    let radius = clamp(i32(params.blur_radius), 0, 16);
    let disp = i32(params.dispersion);

    var r_sum = 0.0;
    var g_sum = 0.0;
    var b_sum = 0.0;
    var weight_sum = 0.0;

    let sigma = max(f32(radius) * 0.5, 1.0);
    let inv_two_sigma_sq = 1.0 / (2.0 * sigma * sigma);
    let radius_sq = radius * radius;

    if (disp == 0) {
        for (var dy = -radius; dy <= radius; dy = dy + 1) {
            for (var dx = -radius; dx <= radius; dx = dx + 1) {
                let dist_sq = dx * dx + dy * dy;
                if (dist_sq <= radius_sq) {
                    let w = exp(-f32(dist_sq) * inv_two_sigma_sq);
                    weight_sum = weight_sum + w;
                    let s_coord = clamp(coord + vec2<i32>(dx, dy), vec2<i32>(0, 0), max_coord);
                    let rgb = textureLoad(input_texture, s_coord, 0).rgb;
                    r_sum = r_sum + rgb.r * w;
                    g_sum = g_sum + rgb.g * w;
                    b_sum = b_sum + rgb.b * w;
                }
            }
        }
    } else {
        for (var dy = -radius; dy <= radius; dy = dy + 1) {
            for (var dx = -radius; dx <= radius; dx = dx + 1) {
                let dist_sq = dx * dx + dy * dy;
                if (dist_sq <= radius_sq) {
                    let w = exp(-f32(dist_sq) * inv_two_sigma_sq);
                    weight_sum = weight_sum + w;

                    let r_coord = clamp(coord + vec2<i32>(dx - disp, dy), vec2<i32>(0, 0), max_coord);
                    let g_coord = clamp(coord + vec2<i32>(dx, dy), vec2<i32>(0, 0), max_coord);
                    let b_coord = clamp(coord + vec2<i32>(dx + disp, dy), vec2<i32>(0, 0), max_coord);

                    r_sum = r_sum + textureLoad(input_texture, r_coord, 0).r * w;
                    g_sum = g_sum + textureLoad(input_texture, g_coord, 0).g * w;
                    b_sum = b_sum + textureLoad(input_texture, b_coord, 0).b * w;
                }
            }
        }
    }

    let inv_w = 1.0 / max(weight_sum, 1e-4);
    let blurred_color = vec4<f32>(r_sum * inv_w, g_sum * inv_w, b_sum * inv_w, params.opacity);

    textureStore(output_texture, coord, blurred_color);
}

// Separable 1D horizontal Gaussian pass (+ optional chromatic dispersion).
@compute @workgroup_size(16, 16)
fn hud_glass_blur_horiz(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let x = global_id.x;
    let y = global_id.y;
    if (x >= params.width || y >= params.height) {
        return;
    }

    let coord = vec2<i32>(i32(x), i32(y));
    let max_x = i32(params.width - 1u);
    let radius = clamp(i32(params.blur_radius), 0, 16);
    let disp = i32(params.dispersion);
    let sigma = max(f32(radius) * 0.5, 1.0);
    let inv_two_sigma_sq = 1.0 / (2.0 * sigma * sigma);

    var rgb_sum = vec3<f32>(0.0);
    var weight_sum = 0.0;

    if (disp == 0) {
        for (var dx = -radius; dx <= radius; dx = dx + 1) {
            let w = exp(-f32(dx * dx) * inv_two_sigma_sq);
            weight_sum = weight_sum + w;
            let sx = clamp(coord.x + dx, 0, max_x);
            rgb_sum = rgb_sum + textureLoad(input_texture, vec2<i32>(sx, coord.y), 0).rgb * w;
        }
    } else {
        for (var dx = -radius; dx <= radius; dx = dx + 1) {
            let w = exp(-f32(dx * dx) * inv_two_sigma_sq);
            weight_sum = weight_sum + w;
            let rx = clamp(coord.x + dx - disp, 0, max_x);
            let gx = clamp(coord.x + dx, 0, max_x);
            let bx = clamp(coord.x + dx + disp, 0, max_x);
            rgb_sum.r = rgb_sum.r + textureLoad(input_texture, vec2<i32>(rx, coord.y), 0).r * w;
            rgb_sum.g = rgb_sum.g + textureLoad(input_texture, vec2<i32>(gx, coord.y), 0).g * w;
            rgb_sum.b = rgb_sum.b + textureLoad(input_texture, vec2<i32>(bx, coord.y), 0).b * w;
        }
    }

    let inv_w = 1.0 / max(weight_sum, 1e-4);
    textureStore(output_texture, coord, vec4<f32>(rgb_sum * inv_w, 1.0));
}

// Separable 1D vertical Gaussian pass (pairs with `hud_glass_blur_horiz`).
@compute @workgroup_size(16, 16)
fn hud_glass_blur_vert(@builtin(global_invocation_id) global_id: vec3<u32>) {
    let x = global_id.x;
    let y = global_id.y;
    if (x >= params.width || y >= params.height) {
        return;
    }

    let coord = vec2<i32>(i32(x), i32(y));
    let max_y = i32(params.height - 1u);
    let radius = clamp(i32(params.blur_radius), 0, 16);
    let sigma = max(f32(radius) * 0.5, 1.0);
    let inv_two_sigma_sq = 1.0 / (2.0 * sigma * sigma);

    var rgb_sum = vec3<f32>(0.0);
    var weight_sum = 0.0;

    for (var dy = -radius; dy <= radius; dy = dy + 1) {
        let w = exp(-f32(dy * dy) * inv_two_sigma_sq);
        weight_sum = weight_sum + w;
        let sy = clamp(coord.y + dy, 0, max_y);
        rgb_sum = rgb_sum + textureLoad(input_texture, vec2<i32>(coord.x, sy), 0).rgb * w;
    }

    let inv_w = 1.0 / max(weight_sum, 1e-4);
    textureStore(output_texture, coord, vec4<f32>(rgb_sum * inv_w, params.opacity));
}
