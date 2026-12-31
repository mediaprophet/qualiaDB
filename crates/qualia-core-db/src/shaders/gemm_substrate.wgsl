// Substrate GEMM: C = A * B, row-major f32 (A: m x k, B: k x n, C: m x n).
// Coalesced X=col, Y=row dispatch with 16x16 workgroup-shared tiling and uniform barriers.

struct Dims {
    m: u32,
    k: u32,
    n: u32,
    _pad: u32,
};

const TILE: u32 = 16u;

@group(0) @binding(0) var<storage, read>       a: array<f32>;
@group(0) @binding(1) var<storage, read>       b: array<f32>;
@group(0) @binding(2) var<uniform>             d: Dims;
@group(0) @binding(3) var<storage, read_write> c: array<f32>;

var<workgroup> tile_a: array<f32, 256>;
var<workgroup> tile_b: array<f32, 256>;

@compute @workgroup_size(16, 16, 1)
fn gemm(
    @builtin(global_invocation_id) gid: vec3<u32>,
    @builtin(local_invocation_id) lid: vec3<u32>,
) {
    let row = gid.y;
    let col = gid.x;
    let local_row = lid.y;
    let local_col = lid.x;
    let tile_idx = local_row * TILE + local_col;

    var acc: f32 = 0.0;
    let num_tiles = (d.k / TILE) + select(0u, 1u, (d.k % TILE) != 0u);

    if (d.k > 0u) {
        var t: u32 = 0u;
        loop {
            let a_col = t * TILE + local_col;
            if (row < d.m && a_col < d.k) {
                tile_a[tile_idx] = a[row * d.k + a_col];
            } else {
                tile_a[tile_idx] = 0.0;
            }

            let b_row = t * TILE + local_row;
            if (b_row < d.k && col < d.n) {
                tile_b[tile_idx] = b[b_row * d.n + col];
            } else {
                tile_b[tile_idx] = 0.0;
            }

            workgroupBarrier();

            let row_off = local_row * TILE;
            var l: u32 = 0u;
            loop {
                acc = fma(tile_a[row_off + l], tile_b[l * TILE + local_col], acc);
                continuing {
                    l = l + 1u;
                    break if l >= TILE;
                }
            }

            workgroupBarrier();

            continuing {
                t = t + 1u;
                break if t >= num_tiles;
            }
        }
    }

    if (row < d.m && col < d.n) {
        c[row * d.n + col] = acc;
    }
}
