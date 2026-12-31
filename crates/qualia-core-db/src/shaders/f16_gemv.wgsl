// ─────────────────────────────────────────────────────────────────────────────
// QualiaDB — F16 GEMV baseline (benchmark reference for the ternary kernels).
//
//   out[i] = Σ_j  f16(W[i][j]) · act[j]      (batch = 1, decode shape)
//
// Same binding layout + `TernaryParams` uniform as `ternary_gemm{,_2bit}.wgsl` so a single bench
// harness can A/B all three. Reads 16-bit weights (2 per u32 word) → ~8× the weight traffic of the
// 2-bit ternary kernel; the comparison isolates the *bandwidth* win (decode is memory-bound).
// ─────────────────────────────────────────────────────────────────────────────

struct TernaryParams {
    n_in: u32,
    n_out: u32,
    n_batch: u32,
    in_row_stride: u32,
    out_row_stride: u32,
    scale: f32,
    _pad0: u32,
    _pad1: u32,
}

@group(0) @binding(0) var<storage, read> activations: array<f32>;
@group(0) @binding(1) var<storage, read> weights: array<u32>; // 2 × f16 per word
@group(0) @binding(2) var<uniform> params: TernaryParams;
@group(0) @binding(3) var<storage, read_write> gemv_output: array<f32>;

// f16 weight at linear index k (2 per u32 word) using hardware unpack2x16float.
fn weight_f32(k: u32) -> f32 {
    let pair = unpack2x16float(weights[k >> 1u]);
    return select(pair.x, pair.y, (k & 1u) == 1u);
}

@compute @workgroup_size(64)
fn f16_gemv(@builtin(global_invocation_id) gid: vec3<u32>) {
    let i = gid.x;
    if (i >= params.n_out) {
        return;
    }
    let row0 = i * params.n_in;
    var acc = 0.0;
    for (var j = 0u; j < params.n_in; j = j + 1u) {
        acc = acc + weight_f32(row0 + j) * activations[j];
    }
    gemv_output[i] = acc;
}
