//! Procedural multi-layer PBR height/albedo/normal/ORM textures and C1 river-valley heightfield
//! generator for the WP-SOTA-09 terrain triplanar optical probe.

use qualia_core_db::render::gpu::TerrainLayerTextures;

pub const WATER_LEVEL_Y: f32 = 0.25;
pub const TEX_DIM: u32 = 128;

fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x.wrapping_mul(374_761_393)) as u32
        ^ (y.wrapping_mul(668_265_263)) as u32
        ^ seed.wrapping_mul(1_442_695_041);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65535.0
}

fn tile_noise(u: f32, v: f32, freq: i32, seed: u32) -> f32 {
    let fx = u.rem_euclid(1.0) * freq as f32;
    let fy = v.rem_euclid(1.0) * freq as f32;
    let x0 = fx.floor() as i32;
    let y0 = fy.floor() as i32;
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let sx = tx * tx * (3.0 - 2.0 * tx);
    let sy = ty * ty * (3.0 - 2.0 * ty);
    let ix0 = x0.rem_euclid(freq);
    let ix1 = (x0 + 1).rem_euclid(freq);
    let iy0 = y0.rem_euclid(freq);
    let iy1 = (y0 + 1).rem_euclid(freq);
    let a = hash2(ix0, iy0, seed);
    let b = hash2(ix1, iy0, seed);
    let c = hash2(ix0, iy1, seed);
    let d = hash2(ix1, iy1, seed);
    let ab = a + (b - a) * sx;
    let cd = c + (d - c) * sx;
    ab + (cd - ab) * sy
}

fn tile_fbm(u: f32, v: f32, base_freq: i32, seed: u32) -> f32 {
    0.52 * tile_noise(u, v, base_freq, seed)
        + 0.28 * tile_noise(u, v, base_freq * 2, seed.wrapping_add(17))
        + 0.14 * tile_noise(u, v, base_freq * 4, seed.wrapping_add(43))
        + 0.06 * tile_noise(u, v, base_freq * 8, seed.wrapping_add(89))
}

fn tiled_voronoi(u: f32, v: f32, cells_x: i32, cells_y: i32, seed: u32) -> (f32, f32, f32) {
    let gx = u.rem_euclid(1.0) * cells_x as f32;
    let gy = v.rem_euclid(1.0) * cells_y as f32;
    let cx = gx.floor() as i32;
    let cy = gy.floor() as i32;
    let mut best_d = 9.0f32;
    let mut second_d = 9.0f32;
    let mut cell_tone = 0.5f32;
    for oy in -1..=1 {
        for ox in -1..=1 {
            let nx = (cx + ox).rem_euclid(cells_x);
            let ny = (cy + oy).rem_euclid(cells_y);
            let px = (cx + ox) as f32 + 0.15 + 0.70 * hash2(nx, ny, seed);
            let py = (cy + oy) as f32 + 0.15 + 0.70 * hash2(nx, ny, seed.wrapping_add(31));
            let dist = ((gx - px).powi(2) + (gy - py).powi(2)).sqrt();
            if dist < best_d {
                second_d = best_d;
                best_d = dist;
                cell_tone = hash2(nx, ny, seed.wrapping_add(67));
            } else if dist < second_d {
                second_d = dist;
            }
        }
    }
    (best_d, second_d, cell_tone)
}

fn sobel_normal_from_height(heights: &[f32], dim: u32, strength: f32) -> Vec<u8> {
    let d = dim as usize;
    let mut out = vec![0u8; d * d * 4];
    let at = |x: isize, y: isize| -> f32 {
        let wx = x.rem_euclid(d as isize) as usize;
        let wy = y.rem_euclid(d as isize) as usize;
        heights[wy * d + wx]
    };
    for y in 0..d as isize {
        for x in 0..d as isize {
            let gx = (at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1))
                - (at(x - 1, y - 1) + 2.0 * at(x - 1, y) + at(x - 1, y + 1));
            let gy = (at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1))
                - (at(x - 1, y - 1) + 2.0 * at(x, y - 1) + at(x + 1, y - 1));
            let nx = -gx * strength;
            let ny = -gy * strength;
            let nz = 1.0f32;
            let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
            let idx = (y as usize * d + x as usize) * 4;
            out[idx] = ((nx * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 1] = ((ny * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 2] = ((nz * inv * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            out[idx + 3] = 255;
        }
    }
    out
}

pub fn build_layer_textures() -> TerrainLayerTextures {
    let dim = TEX_DIM as usize;
    let mut albedos = Vec::with_capacity(4);
    let mut normals = Vec::with_capacity(4);
    let mut orms = Vec::with_capacity(4);

    // Layer 0: Upland meadow grass & natural clover/moss variation
    {
        let mut alb = vec![0u8; dim * dim * 4];
        let mut hmap = vec![0.0f32; dim * dim];
        let mut orm = vec![0u8; dim * dim * 4];
        for y in 0..dim {
            let v = y as f32 / dim as f32;
            for x in 0..dim {
                let u = x as f32 / dim as f32;
                let macro_f = tile_fbm(u, v, 4, 11);
                let blades = tile_noise(u, v, 32, 29);
                let tuft = (0.62 * macro_f + 0.38 * blades).clamp(0.0, 1.0);
                hmap[y * dim + x] = 0.25 + 0.65 * tuft;
                let idx = (y * dim + x) * 4;
                alb[idx] = (68.0 + 46.0 * tuft + 14.0 * macro_f).clamp(0.0, 255.0) as u8;
                alb[idx + 1] = (102.0 + 50.0 * tuft).clamp(0.0, 255.0) as u8;
                alb[idx + 2] = (44.0 + 24.0 * macro_f).clamp(0.0, 255.0) as u8;
                alb[idx + 3] = (hmap[y * dim + x] * 255.0).round() as u8;
                orm[idx] = (205.0 + 50.0 * tuft).round() as u8;
                orm[idx + 1] = (218.0 + 22.0 * (1.0 - tuft)).round() as u8;
                orm[idx + 2] = 0;
                orm[idx + 3] = 255;
            }
        }
        albedos.push(alb);
        normals.push(sobel_normal_from_height(&hmap, TEX_DIM, 2.0));
        orms.push(orm);
    }

    // Layer 1: Rounded river cobbles & gravel with high-contrast stone-vs-mortar height map
    {
        let mut alb = vec![0u8; dim * dim * 4];
        let mut hmap = vec![0.0f32; dim * dim];
        let mut orm = vec![0u8; dim * dim * 4];
        for y in 0..dim {
            let v = y as f32 / dim as f32;
            for x in 0..dim {
                let u = x as f32 / dim as f32;
                let (best_d, second_d, cell_tone) = tiled_voronoi(u, v, 5, 5, 41);
                let edge = ((second_d - best_d) * 4.2).clamp(0.0, 1.0);
                let dome = (1.0 - (best_d * 1.4).min(1.0).powi(2)).max(0.0);
                let grit = tile_fbm(u, v, 8, 53);
                let cobble_h =
                    (0.10 + 0.84 * edge * (0.45 + 0.55 * dome) + 0.06 * grit).clamp(0.0, 1.0);
                hmap[y * dim + x] = cobble_h;
                let warm = 0.78 + 0.36 * cell_tone;
                let idx = (y * dim + x) * 4;
                alb[idx] = ((94.0 + 78.0 * cobble_h) * warm).clamp(0.0, 255.0) as u8;
                alb[idx + 1] =
                    ((86.0 + 70.0 * cobble_h) * (0.94 + 0.12 * grit)).clamp(0.0, 255.0) as u8;
                alb[idx + 2] =
                    ((76.0 + 60.0 * cobble_h) * (0.88 + 0.18 * grit)).clamp(0.0, 255.0) as u8;
                alb[idx + 3] = (cobble_h * 255.0).round() as u8;
                orm[idx] = (150.0 + 105.0 * cobble_h).round() as u8;
                orm[idx + 1] = (188.0 + 46.0 * (1.0 - cobble_h)).round() as u8;
                orm[idx + 2] = 0;
                orm[idx + 3] = 255;
            }
        }
        albedos.push(alb);
        normals.push(sobel_normal_from_height(&hmap, TEX_DIM, 3.2));
        orms.push(orm);
    }

    // Layer 2: Natural fractured granite cliff (Voronoi rock blocks + domain-warped fBm strata)
    {
        let mut alb = vec![0u8; dim * dim * 4];
        let mut hmap = vec![0.0f32; dim * dim];
        let mut orm = vec![0u8; dim * dim * 4];
        for y in 0..dim {
            let v = y as f32 / dim as f32;
            for x in 0..dim {
                let u = x as f32 / dim as f32;
                let wx = (tile_fbm(u, v, 4, 131) - 0.5) * 0.14;
                let wy = (tile_fbm(u, v, 4, 173) - 0.5) * 0.12;
                let (d1, d2, block_tone) = tiled_voronoi(u + wx, v + wy, 3, 5, 191);
                let fissure = ((d2 - d1) * 5.2).clamp(0.0, 1.0);
                let strata_fbm = tile_fbm(u * 0.5 + wx, v * 2.0 + wy, 4, 211);
                let grain = tile_fbm(u, v, 12, 239);
                let rock_h = (0.12
                    + 0.48 * fissure * (0.65 + 0.35 * block_tone)
                    + 0.24 * strata_fbm
                    + 0.16 * grain)
                    .clamp(0.0, 1.0);
                hmap[y * dim + x] = rock_h;
                let ochre = 0.88 + 0.24 * block_tone;
                let slate = 0.90 + 0.18 * strata_fbm;
                let idx = (y * dim + x) * 4;
                alb[idx] = ((78.0 + 96.0 * rock_h) * ochre).clamp(0.0, 255.0) as u8;
                alb[idx + 1] = ((72.0 + 88.0 * rock_h) * slate).clamp(0.0, 255.0) as u8;
                alb[idx + 2] =
                    ((66.0 + 80.0 * rock_h) * (0.92 + 0.16 * grain)).clamp(0.0, 255.0) as u8;
                alb[idx + 3] = (rock_h * 255.0).round() as u8;
                orm[idx] = (155.0 + 100.0 * rock_h).round() as u8;
                orm[idx + 1] = (196.0 + 40.0 * (1.0 - rock_h)).round() as u8;
                orm[idx + 2] = 0;
                orm[idx + 3] = 255;
            }
        }
        albedos.push(alb);
        normals.push(sobel_normal_from_height(&hmap, TEX_DIM, 3.6));
        orms.push(orm);
    }

    // Layer 3: Riverbank fine silt & warm sandy loam
    {
        let mut alb = vec![0u8; dim * dim * 4];
        let mut hmap = vec![0.0f32; dim * dim];
        let mut orm = vec![0u8; dim * dim * 4];
        for y in 0..dim {
            let v = y as f32 / dim as f32;
            for x in 0..dim {
                let u = x as f32 / dim as f32;
                let flow = tile_fbm(u, v, 6, 263);
                let grain = tile_noise(u, v, 28, 281);
                let h = (0.28 + 0.44 * flow + 0.24 * grain).clamp(0.0, 1.0);
                hmap[y * dim + x] = h;
                let idx = (y * dim + x) * 4;
                alb[idx] = (132.0 + 38.0 * h).round() as u8;
                alb[idx + 1] = (108.0 + 32.0 * h).round() as u8;
                alb[idx + 2] = (78.0 + 24.0 * h).round() as u8;
                alb[idx + 3] = (h * 255.0).round() as u8;
                orm[idx] = (205.0 + 50.0 * h).round() as u8;
                orm[idx + 1] = (212.0 + 24.0 * (1.0 - h)).round() as u8;
                orm[idx + 2] = 0;
                orm[idx + 3] = 255;
            }
        }
        albedos.push(alb);
        normals.push(sobel_normal_from_height(&hmap, TEX_DIM, 1.6));
        orms.push(orm);
    }

    TerrainLayerTextures {
        width: TEX_DIM,
        height: TEX_DIM,
        albedo_height_rgba8: albedos,
        normal_rgba8: normals,
        orm_rgba8: orms,
    }
}

pub fn valley_height(x: f32, z: f32) -> f32 {
    let meander = 0.32 * (z * 0.45).sin();
    let xr = x - (0.45 + meander);
    if xr > 0.75 {
        let t = ((xr - 0.75) / 1.45).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        let crag = 0.16 * (z * 1.15).sin() * (t * (1.0 - t) * 4.0);
        0.24 + smooth * 3.70 + crag
    } else if xr > -0.75 {
        let u = xr / 0.75;
        -0.32 + 0.56 * u * u
    } else {
        let dist = (-xr - 0.75).max(0.0);
        let bank = (dist / 2.25).clamp(0.0, 1.0);
        let smooth = bank * bank * (3.0 - 2.0 * bank);
        let undulation = 0.08 * (z * 0.85).cos() * (x * 0.7).sin() * smooth;
        0.24 + smooth * 1.42 + undulation
    }
}

pub fn build_splat_map(dim: u32, min_xz: [f32; 2], max_xz: [f32; 2]) -> Vec<u8> {
    let d = dim as usize;
    let mut splat = vec![0u8; d * d * 4];
    for r in 0..d {
        let v = r as f32 / (d - 1) as f32;
        let z = min_xz[1] + v * (max_xz[1] - min_xz[1]);
        for c in 0..d {
            let u = c as f32 / (d - 1) as f32;
            let x = min_xz[0] + u * (max_xz[0] - min_xz[0]);
            let h = valley_height(x, z);
            let w_silt = (1.0 - ((h - (WATER_LEVEL_Y + 0.05)) / 0.55).clamp(0.0, 1.0)).max(0.0);
            let w_cobble = (1.0 - ((h - 0.88).abs() / 0.65).clamp(0.0, 1.0)).max(0.0);
            let w_grass = if x < 0.8 {
                ((h - 0.95) / 0.55).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let w_rock = if x > 1.2 {
                ((h - 0.40) / 1.2).clamp(0.0, 1.0)
            } else {
                0.05
            };
            let sum = (w_grass + w_cobble + w_rock + w_silt).max(1e-5);
            let idx = (r * d + c) * 4;
            splat[idx] = ((w_grass / sum) * 255.0).round() as u8;
            splat[idx + 1] = ((w_cobble / sum) * 255.0).round() as u8;
            splat[idx + 2] = ((w_rock / sum) * 255.0).round() as u8;
            splat[idx + 3] = ((w_silt / sum) * 255.0).round() as u8;
        }
    }
    splat
}
