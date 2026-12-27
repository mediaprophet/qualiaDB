// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WGSL compute and depth-only occluder shaders for GPU HZB mip pyramid generation.

pub(super) const HZB_FROM_DEPTH_WGSL: &str = r#"
struct HzbReduceParams {
    src_dims: vec2<u32>,
    dst_dims: vec2<u32>,
    reverse_z: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

@group(0) @binding(0) var<uniform> params: HzbReduceParams;
@group(0) @binding(1) var src_depth: texture_depth_2d;
@group(0) @binding(2) var dst_mip: texture_storage_2d<r32float, write>;

@compute @workgroup_size(8, 8, 1)
fn cs_hzb_from_depth(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.dst_dims.x || gid.y >= params.dst_dims.y) {
        return;
    }
    let sx0 = (gid.x * params.src_dims.x) / max(params.dst_dims.x, 1u);
    let sy0 = (gid.y * params.src_dims.y) / max(params.dst_dims.y, 1u);
    let sx1 = max(((gid.x + 1u) * params.src_dims.x + params.dst_dims.x - 1u) / max(params.dst_dims.x, 1u), sx0 + 1u);
    let sy1 = max(((gid.y + 1u) * params.src_dims.y + params.dst_dims.y - 1u) / max(params.dst_dims.y, 1u), sy0 + 1u);
    let max_x = min(sx1, params.src_dims.x);
    let max_y = min(sy1, params.src_dims.y);
    let step_x = max((max_x - sx0) / 4u, 1u);
    let step_y = max((max_y - sy0) / 4u, 1u);

    var acc = select(0.0, 1.0, params.reverse_z != 0u);
    var sampled = false;
    var y = sy0;
    loop {
        if (y >= max_y) { break; }
        var x = sx0;
        loop {
            if (x >= max_x) { break; }
            let d = textureLoad(src_depth, vec2<i32>(i32(x), i32(y)), 0);
            if (!sampled) {
                acc = d;
                sampled = true;
            } else if (params.reverse_z != 0u) {
                acc = min(acc, d);
            } else {
                acc = max(acc, d);
            }
            x = x + step_x;
        }
        y = y + step_y;
    }
    if (!sampled) {
        acc = select(1.0, 0.0, params.reverse_z != 0u);
    }
    textureStore(dst_mip, vec2<i32>(i32(gid.x), i32(gid.y)), vec4<f32>(acc, 0.0, 0.0, 1.0));
}
"#;

pub(super) const HZB_REDUCE_MIP_WGSL: &str = r#"
struct HzbReduceParams {
    src_dims: vec2<u32>,
    dst_dims: vec2<u32>,
    reverse_z: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

@group(0) @binding(0) var<uniform> params: HzbReduceParams;
@group(0) @binding(1) var src_mip: texture_2d<f32>;
@group(0) @binding(2) var dst_mip: texture_storage_2d<r32float, write>;

@compute @workgroup_size(8, 8, 1)
fn cs_hzb_reduce_mip(@builtin(global_invocation_id) gid: vec3<u32>) {
    if (gid.x >= params.dst_dims.x || gid.y >= params.dst_dims.y) {
        return;
    }
    let max_coord = vec2<i32>(max(i32(params.src_dims.x) - 1, 0), max(i32(params.src_dims.y) - 1, 0));
    let base = vec2<i32>(i32(gid.x * 2u), i32(gid.y * 2u));
    let d00 = textureLoad(src_mip, clamp(base, vec2<i32>(0), max_coord), 0).r;
    let d10 = textureLoad(src_mip, clamp(base + vec2<i32>(1, 0), vec2<i32>(0), max_coord), 0).r;
    let d01 = textureLoad(src_mip, clamp(base + vec2<i32>(0, 1), vec2<i32>(0), max_coord), 0).r;
    let d11 = textureLoad(src_mip, clamp(base + vec2<i32>(1, 1), vec2<i32>(0), max_coord), 0).r;
    let reduced = select(
        max(max(d00, d10), max(d01, d11)),
        min(min(d00, d10), min(d01, d11)),
        params.reverse_z != 0u
    );
    textureStore(dst_mip, vec2<i32>(i32(gid.x), i32(gid.y)), vec4<f32>(reduced, 0.0, 0.0, 1.0));
}
"#;

pub(super) const HZB_OCCLUDER_DEPTH_WGSL: &str = r#"
struct OccluderUniform {
    view_proj: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> u_occ: OccluderUniform;

@vertex
fn vs_main(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
    return u_occ.view_proj * vec4<f32>(pos, 1.0);
}
"#;

#[cfg(all(test, any(feature = "wgsl-forge", feature = "webgl2")))]
mod tests {
    use super::{HZB_FROM_DEPTH_WGSL, HZB_OCCLUDER_DEPTH_WGSL, HZB_REDUCE_MIP_WGSL};

    #[test]
    fn gpu_hzb_compute_and_occluder_shaders_pass_prism_validation() {
        for (label, src) in [
            ("HZB_FROM_DEPTH_WGSL", HZB_FROM_DEPTH_WGSL),
            ("HZB_REDUCE_MIP_WGSL", HZB_REDUCE_MIP_WGSL),
            ("HZB_OCCLUDER_DEPTH_WGSL", HZB_OCCLUDER_DEPTH_WGSL),
        ] {
            let module = prism::front::wgsl::parse_str(src)
                .unwrap_or_else(|e| panic!("{label} parse failed: {e:?}"));
            prism::valid::Validator::new(
                prism::valid::ValidationFlags::all(),
                prism::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|e| panic!("{label} validate failed: {e:?}"));
        }
    }
}
