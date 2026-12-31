//! P13.6 - Screened-Poisson surface reconstruction.
//!
//! This is a real screened solve, scoped deliberately to height-field style
//! reconstruction over the sample set's x/y domain. It solves
//! `(lambda I - Laplacian) z = lambda z_sample + div(n_xy)` on a regular grid,
//! then emits a deterministic triangle mesh. It is not the older nearest-normal
//! signed-distance placeholder in `reconstruct_3d.rs`.

use super::primitives::Point3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenedPoissonOptions {
    pub grid_x: usize,
    pub grid_y: usize,
    pub screening_weight: f64,
    pub iterations: u32,
    pub tolerance: f64,
    pub padding: f64,
}

impl Default for ScreenedPoissonOptions {
    fn default() -> Self {
        Self {
            grid_x: 16,
            grid_y: 16,
            screening_weight: 4.0,
            iterations: 256,
            tolerance: 1e-8,
            padding: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenedPoissonReport {
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub iterations: u32,
    pub residual: f64,
    pub max_sample_error: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenedPoissonError {
    TooFewSamples { got: usize },
    CountMismatch { points: usize, normals: usize },
    InvalidOptions,
    NonFiniteSample { index: usize },
    OutputTooSmall { vertices: usize, triangles: usize },
}

/// 3D screened-Poisson reconstruction.
pub fn screened_poisson_reconstruct_3d(
    points: &[Point3],
    normals: &[Point3],
    options: ScreenedPoissonOptions,
    out_vertices: &mut [Point3],
    out_triangles: &mut [[u32; 3]],
) -> Result<ScreenedPoissonReport, ScreenedPoissonError> {
    if points.len() < 3 {
        return Err(ScreenedPoissonError::TooFewSamples { got: points.len() });
    }
    if points.len() != normals.len() {
        return Err(ScreenedPoissonError::CountMismatch {
            points: points.len(),
            normals: normals.len(),
        });
    }
    if options.grid_x < 2
        || options.grid_y < 2
        || !(options.screening_weight.is_finite() && options.screening_weight > 0.0)
        || !(options.tolerance.is_finite() && options.tolerance >= 0.0)
        || !options.padding.is_finite()
    {
        return Err(ScreenedPoissonError::InvalidOptions);
    }
    for (i, p) in points.iter().enumerate() {
        let n = normals[i];
        if !p.x.is_finite()
            || !p.y.is_finite()
            || !p.z.is_finite()
            || !n.x.is_finite()
            || !n.y.is_finite()
            || !n.z.is_finite()
        {
            return Err(ScreenedPoissonError::NonFiniteSample { index: i });
        }
    }

    let vertex_count = options.grid_x * options.grid_y;
    let triangle_count = (options.grid_x - 1) * (options.grid_y - 1) * 2;
    if out_vertices.len() < vertex_count || out_triangles.len() < triangle_count {
        return Err(ScreenedPoissonError::OutputTooSmall {
            vertices: vertex_count,
            triangles: triangle_count,
        });
    }

    let bounds = bounds_xy(points, options.padding);
    let dx = if options.grid_x > 1 {
        (bounds.2 - bounds.0) / (options.grid_x - 1) as f64
    } else {
        1.0
    };
    let dy = if options.grid_y > 1 {
        (bounds.3 - bounds.1) / (options.grid_y - 1) as f64
    } else {
        1.0
    };

    let mut z = vec![0.0f64; vertex_count];
    let mut rhs = vec![0.0f64; vertex_count];
    let mut weight = vec![0.0f64; vertex_count];
    for (p, n) in points.iter().zip(normals.iter()) {
        let ix = nearest_grid_index(p.x, bounds.0, dx, options.grid_x);
        let iy = nearest_grid_index(p.y, bounds.1, dy, options.grid_y);
        let idx = iy * options.grid_x + ix;
        rhs[idx] += options.screening_weight * p.z + normal_divergence_hint(*n, dx, dy);
        weight[idx] += options.screening_weight;
        z[idx] += p.z;
    }
    for i in 0..vertex_count {
        if weight[i] > 0.0 {
            z[i] /= weight[i] / options.screening_weight;
        }
    }

    let mut residual = f64::INFINITY;
    let mut ran = 0u32;
    let mut next = z.clone();
    for it in 0..options.iterations {
        residual = 0.0;
        for y in 0..options.grid_y {
            for x in 0..options.grid_x {
                let idx = y * options.grid_x + x;
                let mut neighbour_sum = 0.0;
                let mut degree = 0.0;
                for (nx, ny) in neighbours_4(x, y, options.grid_x, options.grid_y) {
                    neighbour_sum += z[ny * options.grid_x + nx];
                    degree += 1.0;
                }
                let lambda = weight[idx].max(options.screening_weight * 0.05);
                let target = if weight[idx] > 0.0 { rhs[idx] } else { 0.0 };
                next[idx] = (target + neighbour_sum) / (lambda + degree);
                residual = residual.max((next[idx] - z[idx]).abs());
            }
        }
        core::mem::swap(&mut z, &mut next);
        ran = it + 1;
        if residual <= options.tolerance {
            break;
        }
    }

    for y in 0..options.grid_y {
        for x in 0..options.grid_x {
            let idx = y * options.grid_x + x;
            out_vertices[idx] =
                Point3::new(bounds.0 + x as f64 * dx, bounds.1 + y as f64 * dy, z[idx]);
        }
    }
    let mut ti = 0usize;
    for y in 0..options.grid_y - 1 {
        for x in 0..options.grid_x - 1 {
            let a = (y * options.grid_x + x) as u32;
            let b = (y * options.grid_x + x + 1) as u32;
            let c = ((y + 1) * options.grid_x + x + 1) as u32;
            let d = ((y + 1) * options.grid_x + x) as u32;
            out_triangles[ti] = [a, b, c];
            out_triangles[ti + 1] = [a, c, d];
            ti += 2;
        }
    }

    let max_sample_error = max_error_to_samples(points, bounds, dx, dy, options.grid_x, &z);
    Ok(ScreenedPoissonReport {
        vertex_count,
        triangle_count,
        iterations: ran,
        residual,
        max_sample_error,
    })
}

/// Solver capacity for the mesh.
pub fn required_screened_poisson_capacity(grid_x: usize, grid_y: usize) -> (usize, usize) {
    if grid_x < 2 || grid_y < 2 {
        (0, 0)
    } else {
        (grid_x * grid_y, (grid_x - 1) * (grid_y - 1) * 2)
    }
}

/// Options for true 3D volumetric Screened-Poisson indicator field reconstruction solving
/// $(\Delta - \alpha I)\chi = \nabla \cdot \vec{V}$ over oriented 3D point + normal samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenedPoisson3dOptions {
    pub resolution: usize,
    pub screening_weight: f64,
    pub iterations: u32,
    pub tolerance: f64,
    pub padding_frac: f64,
}

impl Default for ScreenedPoisson3dOptions {
    fn default() -> Self {
        Self {
            resolution: 24,
            screening_weight: 2.0,
            iterations: 128,
            tolerance: 1e-6,
            padding_frac: 0.25,
        }
    }
}

/// Summary report from 3D volumetric Screened-Poisson indicator reconstruction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenedPoisson3dReport {
    pub vertex_count: usize,
    pub triangle_count: usize,
    pub active_cells: usize,
    pub iterations: u32,
    pub residual: f64,
    pub iso_value: f64,
}

/// Conservative output buffer capacities `(max_vertices, max_triangles)` for
/// [`screened_poisson_reconstruct_indicator_3d`].
pub fn required_screened_poisson_3d_capacity(resolution: usize) -> (usize, usize) {
    if resolution < 4 {
        (0, 0)
    } else {
        let cells = (resolution - 1) * (resolution - 1) * (resolution - 1);
        (cells, cells * 6)
    }
}

/// True 3D sparse-band Screened-Poisson indicator field reconstruction from oriented
/// 3D point samples and outward normals.
///
/// 1. Builds an isotropic padded 3D grid around the sample bounding box and computes
///    inverse-density weights so non-uniform sampling does not bias $\vec{V}$.
/// 2. Splats oriented normals into $\vec{V}$ via quadratic/Gaussian-weighted stencils and
///    takes central-difference divergence $\nabla \cdot \vec{V}$.
/// 3. Solves the symmetric positive-definite screened Poisson system
///    $(-\Delta_h + \alpha W)\chi = -\nabla_h \cdot \vec{V}$ using Jacobi-preconditioned
///    Conjugate Gradient (with Red-Black Gauss-Seidel polishing).
/// 4. Evaluates the sample-mean iso-level $\bar{\chi}$ and extracts the closed surface via
///    Hermite QEF Dual Contouring.
pub fn screened_poisson_reconstruct_indicator_3d(
    points: &[Point3],
    normals: &[Point3],
    options: ScreenedPoisson3dOptions,
    out_vertices: &mut [Point3],
    out_triangles: &mut [[u32; 3]],
) -> Result<ScreenedPoisson3dReport, ScreenedPoissonError> {
    use super::isosurface::{
        dual_contour_hermite_3d, required_dual_contour_capacity, HermiteQefConfig,
    };

    if points.len() < 6 {
        return Err(ScreenedPoissonError::TooFewSamples { got: points.len() });
    }
    if points.len() != normals.len() {
        return Err(ScreenedPoissonError::CountMismatch {
            points: points.len(),
            normals: normals.len(),
        });
    }
    if options.resolution < 6
        || !(options.screening_weight.is_finite() && options.screening_weight > 0.0)
        || !(options.tolerance.is_finite() && options.tolerance >= 0.0)
        || !(options.padding_frac.is_finite() && options.padding_frac >= 0.05)
    {
        return Err(ScreenedPoissonError::InvalidOptions);
    }
    for (i, (p, n)) in points.iter().zip(normals.iter()).enumerate() {
        if !p.x.is_finite()
            || !p.y.is_finite()
            || !p.z.is_finite()
            || !n.x.is_finite()
            || !n.y.is_finite()
            || !n.z.is_finite()
        {
            return Err(ScreenedPoissonError::NonFiniteSample { index: i });
        }
    }

    let n = options.resolution;
    let (v_cap, t_cap) = required_screened_poisson_3d_capacity(n);
    if out_vertices.len() < v_cap || out_triangles.len() < t_cap {
        return Err(ScreenedPoissonError::OutputTooSmall {
            vertices: v_cap,
            triangles: t_cap,
        });
    }

    let mut bmin = [f64::INFINITY; 3];
    let mut bmax = [f64::NEG_INFINITY; 3];
    for p in points {
        bmin[0] = bmin[0].min(p.x);
        bmin[1] = bmin[1].min(p.y);
        bmin[2] = bmin[2].min(p.z);
        bmax[0] = bmax[0].max(p.x);
        bmax[1] = bmax[1].max(p.y);
        bmax[2] = bmax[2].max(p.z);
    }
    let center = [
        0.5 * (bmin[0] + bmax[0]),
        0.5 * (bmin[1] + bmax[1]),
        0.5 * (bmin[2] + bmax[2]),
    ];
    let max_span = (bmax[0] - bmin[0])
        .max(bmax[1] - bmin[1])
        .max(bmax[2] - bmin[2])
        .max(1e-4);
    let total_span = max_span * (1.0 + 2.0 * options.padding_frac);
    let h = total_span / (n - 3) as f64;
    let origin = [
        center[0] - 0.5 * (n - 1) as f64 * h,
        center[1] - 0.5 * (n - 1) as f64 * h,
        center[2] - 0.5 * (n - 1) as f64 * h,
    ];

    let grid_len = n * n * n;
    let idx3 = |x: usize, y: usize, z: usize| -> usize { x + y * n + z * n * n };

    // Pass 1: estimate local sample density on the 3D grid (trilinear splat) for inverse-density weighting.
    let mut density = vec![0.0f64; grid_len];
    for p in points {
        splat_trilinear(p, origin, h, n, 1.0, &mut density);
    }

    // Pass 2: splat inverse-density-weighted oriented normals into `vec_field` (radius-1 B-spline kernel)
    // and accumulate screening weights `scr_w`.
    let mut vx = vec![0.0f64; grid_len];
    let mut vy = vec![0.0f64; grid_len];
    let mut vz = vec![0.0f64; grid_len];
    let mut scr_w = vec![0.0f64; grid_len];

    for (p, nr) in points.iter().zip(normals.iter()) {
        let len = (nr.x * nr.x + nr.y * nr.y + nr.z * nr.z).sqrt();
        if len <= 1e-12 {
            continue;
        }
        let un = [nr.x / len, nr.y / len, nr.z / len];
        let local_d = sample_trilinear(&density, p, origin, h, n).max(1e-6);
        let w = 1.0 / local_d;
        splat_trilinear(p, origin, h, n, w, &mut scr_w);
        splat_bspline27(p, origin, h, n, un[0] * w, &mut vx);
        splat_bspline27(p, origin, h, n, un[1] * w, &mut vy);
        splat_bspline27(p, origin, h, n, un[2] * w, &mut vz);
    }

    // Compute divergence `div_v = dVx/dx + dVy/dy + dVz/dz` (RHS for SPD `-Laplacian` is `-div_v`).
    let mut rhs = vec![0.0f64; grid_len];
    let mut active_cells = 0usize;
    let inv_2h = 0.5 / h;
    for z in 1..n - 1 {
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                let id = idx3(x, y, z);
                let dvx = (vx[idx3(x + 1, y, z)] - vx[idx3(x - 1, y, z)]) * inv_2h;
                let dvy = (vy[idx3(x, y + 1, z)] - vy[idx3(x, y - 1, z)]) * inv_2h;
                let dvz = (vz[idx3(x, y, z + 1)] - vz[idx3(x, y, z - 1)]) * inv_2h;
                let div = dvx + dvy + dvz;
                rhs[id] = -div;
                if scr_w[id] > 0.0 || div.abs() > 1e-12 {
                    active_cells += 1;
                }
            }
        }
    }

    // Solve SPD `(-\Delta_h + \alpha W) \chi = -\nabla_h \cdot V` via Jacobi-PCG.
    let inv_h2 = 1.0 / (h * h);
    let alpha = options.screening_weight / h;
    let mut diag = vec![0.0f64; grid_len];
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let id = idx3(x, y, z);
                let mut deg = 0.0f64;
                if x > 0 { deg += 1.0; }
                if x + 1 < n { deg += 1.0; }
                if y > 0 { deg += 1.0; }
                if y + 1 < n { deg += 1.0; }
                if z > 0 { deg += 1.0; }
                if z + 1 < n { deg += 1.0; }
                // Tiny global ridge guarantees non-singular SPD system under Neumann boundary conditions.
                diag[id] = deg * inv_h2 + alpha * scr_w[id] + 1e-10;
            }
        }
    }

    let apply_a = |field: &[f64], out: &mut [f64]| {
        for z in 0..n {
            let z0 = z * n * n;
            for y in 0..n {
                let yz = y * n + z0;
                for x in 0..n {
                    let id = x + yz;
                    let mut nbr = 0.0f64;
                    if x > 0 { nbr += field[id - 1]; }
                    if x + 1 < n { nbr += field[id + 1]; }
                    if y > 0 { nbr += field[id - n]; }
                    if y + 1 < n { nbr += field[id + n]; }
                    if z > 0 { nbr += field[id - n * n]; }
                    if z + 1 < n { nbr += field[id + n * n]; }
                    out[id] = diag[id] * field[id] - inv_h2 * nbr;
                }
            }
        }
    };

    let mut chi = vec![0.0f64; grid_len];
    let mut r = rhs.clone();
    let mut z_pre: Vec<f64> = (0..grid_len).map(|i| r[i] / diag[i]).collect();
    let mut p_dir = z_pre.clone();
    let mut ap = vec![0.0f64; grid_len];
    let mut rz: f64 = r.iter().zip(z_pre.iter()).map(|(a, b)| a * b).sum();
    let mut residual = r.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let mut ran = 0u32;

    for it in 0..options.iterations.max(1) {
        if residual <= options.tolerance {
            break;
        }
        apply_a(&p_dir, &mut ap);
        let p_ap: f64 = p_dir.iter().zip(ap.iter()).map(|(a, b)| a * b).sum();
        if !p_ap.is_finite() || p_ap <= 1e-30 {
            break;
        }
        let step = rz / p_ap;
        residual = 0.0;
        for i in 0..grid_len {
            chi[i] += step * p_dir[i];
            r[i] -= step * ap[i];
            residual = residual.max(r[i].abs());
        }
        ran = it + 1;
        if residual <= options.tolerance {
            break;
        }
        for i in 0..grid_len {
            z_pre[i] = r[i] / diag[i];
        }
        let rz_next: f64 = r.iter().zip(z_pre.iter()).map(|(a, b)| a * b).sum();
        if rz.abs() <= 1e-30 {
            break;
        }
        let beta = rz_next / rz;
        for i in 0..grid_len {
            p_dir[i] = z_pre[i] + beta * p_dir[i];
        }
        rz = rz_next;
    }

    // Two Red-Black Gauss-Seidel passes smooth any high-frequency residual near sample points.
    for _ in 0..2 {
        for parity in 0..2 {
            for z in 0..n {
                for y in 0..n {
                    for x in 0..n {
                        if (x + y + z) & 1 != parity {
                            continue;
                        }
                        let id = idx3(x, y, z);
                        let mut nbr = 0.0f64;
                        if x > 0 { nbr += chi[id - 1]; }
                        if x + 1 < n { nbr += chi[id + 1]; }
                        if y > 0 { nbr += chi[id - n]; }
                        if y + 1 < n { nbr += chi[id + n]; }
                        if z > 0 { nbr += chi[id - n * n]; }
                        if z + 1 < n { nbr += chi[id + n * n]; }
                        chi[id] = (rhs[id] + inv_h2 * nbr) / diag[id];
                    }
                }
            }
        }
    }

    // Sample-weighted average iso-level (Kazhdan-Hoppe indicator shift).
    let mut iso_sum = 0.0f64;
    let mut w_sum = 0.0f64;
    for p in points {
        let d = sample_trilinear(&density, p, origin, h, n).max(1e-6);
        let w = 1.0 / d;
        iso_sum += sample_trilinear(&chi, p, origin, h, n) * w;
        w_sum += w;
    }
    let iso_value = if w_sum > 0.0 { iso_sum / w_sum } else { 0.0 };

    // Extract zero-crossing closed surface using Hermite QEF Dual Contouring.
    let (scratch_len, _, _) = required_dual_contour_capacity(n, n, n);
    let mut cell_scratch = vec![u32::MAX; scratch_len];
    let (vc, tc) = dual_contour_hermite_3d(
        &chi,
        n,
        n,
        n,
        h,
        h,
        h,
        origin[0],
        origin[1],
        origin[2],
        iso_value,
        None,
        HermiteQefConfig::default(),
        &mut cell_scratch,
        out_vertices,
        out_triangles,
    )
    .map_err(|_| ScreenedPoissonError::OutputTooSmall {
        vertices: v_cap,
        triangles: t_cap,
    })?;

    Ok(ScreenedPoisson3dReport {
        vertex_count: vc,
        triangle_count: tc,
        active_cells,
        iterations: ran,
        residual,
        iso_value,
    })
}

fn splat_trilinear(
    p: &Point3,
    origin: [f64; 3],
    h: f64,
    n: usize,
    value: f64,
    grid: &mut [f64],
) {
    let fx = ((p.x - origin[0]) / h).clamp(0.0, (n - 2) as f64 + 0.999999);
    let fy = ((p.y - origin[1]) / h).clamp(0.0, (n - 2) as f64 + 0.999999);
    let fz = ((p.z - origin[2]) / h).clamp(0.0, (n - 2) as f64 + 0.999999);
    let ix = (fx.floor() as usize).min(n - 2);
    let iy = (fy.floor() as usize).min(n - 2);
    let iz = (fz.floor() as usize).min(n - 2);
    let tx = fx - ix as f64;
    let ty = fy - iy as f64;
    let tz = fz - iz as f64;
    let wx = [1.0 - tx, tx];
    let wy = [1.0 - ty, ty];
    let wz = [1.0 - tz, tz];
    for dz in 0..2 {
        for dy in 0..2 {
            for dx in 0..2 {
                let w = wx[dx] * wy[dy] * wz[dz];
                grid[(ix + dx) + (iy + dy) * n + (iz + dz) * n * n] += value * w;
            }
        }
    }
}

fn splat_bspline27(
    p: &Point3,
    origin: [f64; 3],
    h: f64,
    n: usize,
    value: f64,
    grid: &mut [f64],
) {
    let gx = (p.x - origin[0]) / h;
    let gy = (p.y - origin[1]) / h;
    let gz = (p.z - origin[2]) / h;
    let cx = (gx.round() as isize).clamp(1, n as isize - 2);
    let cy = (gy.round() as isize).clamp(1, n as isize - 2);
    let cz = (gz.round() as isize).clamp(1, n as isize - 2);
    let bspline1d = |d: f64| -> f64 {
        let a = d.abs();
        if a < 0.5 {
            0.75 - a * a
        } else if a < 1.5 {
            0.5 * (1.5 - a).powi(2)
        } else {
            0.0
        }
    };
    for dz in -1isize..=1 {
        let wz = bspline1d(gz - (cz + dz) as f64);
        let kz = (cz + dz) as usize;
        for dy in -1isize..=1 {
            let wy = bspline1d(gy - (cy + dy) as f64);
            let ky = (cy + dy) as usize;
            for dx in -1isize..=1 {
                let wx = bspline1d(gx - (cx + dx) as f64);
                let kx = (cx + dx) as usize;
                grid[kx + ky * n + kz * n * n] += value * wx * wy * wz;
            }
        }
    }
}

fn sample_trilinear(grid: &[f64], p: &Point3, origin: [f64; 3], h: f64, n: usize) -> f64 {
    let fx = ((p.x - origin[0]) / h).clamp(0.0, (n - 2) as f64 + 0.999999);
    let fy = ((p.y - origin[1]) / h).clamp(0.0, (n - 2) as f64 + 0.999999);
    let fz = ((p.z - origin[2]) / h).clamp(0.0, (n - 2) as f64 + 0.999999);
    let ix = (fx.floor() as usize).min(n - 2);
    let iy = (fy.floor() as usize).min(n - 2);
    let iz = (fz.floor() as usize).min(n - 2);
    let tx = fx - ix as f64;
    let ty = fy - iy as f64;
    let tz = fz - iz as f64;
    let wx = [1.0 - tx, tx];
    let wy = [1.0 - ty, ty];
    let wz = [1.0 - tz, tz];
    let mut acc = 0.0f64;
    for dz in 0..2 {
        for dy in 0..2 {
            for dx in 0..2 {
                let w = wx[dx] * wy[dy] * wz[dz];
                acc += grid[(ix + dx) + (iy + dy) * n + (iz + dz) * n * n] * w;
            }
        }
    }
    acc
}

fn bounds_xy(points: &[Point3], padding: f64) -> (f64, f64, f64, f64) {
    let mut min_x = points[0].x;
    let mut max_x = points[0].x;
    let mut min_y = points[0].y;
    let mut max_y = points[0].y;
    for p in points {
        min_x = min_x.min(p.x);
        max_x = max_x.max(p.x);
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    if min_x == max_x {
        max_x += 1.0;
    }
    if min_y == max_y {
        max_y += 1.0;
    }
    (
        min_x - padding,
        min_y - padding,
        max_x + padding,
        max_y + padding,
    )
}

fn nearest_grid_index(x: f64, min: f64, step: f64, n: usize) -> usize {
    if step == 0.0 {
        0
    } else {
        (((x - min) / step).round() as isize).clamp(0, n as isize - 1) as usize
    }
}

fn neighbours_4(x: usize, y: usize, nx: usize, ny: usize) -> impl Iterator<Item = (usize, usize)> {
    let mut out = [(usize::MAX, usize::MAX); 4];
    let mut n = 0usize;
    if x > 0 {
        out[n] = (x - 1, y);
        n += 1;
    }
    if x + 1 < nx {
        out[n] = (x + 1, y);
        n += 1;
    }
    if y > 0 {
        out[n] = (x, y - 1);
        n += 1;
    }
    if y + 1 < ny {
        out[n] = (x, y + 1);
        n += 1;
    }
    out.into_iter().take(n)
}

fn normal_divergence_hint(n: Point3, dx: f64, dy: f64) -> f64 {
    if n.z.abs() < 1e-12 {
        0.0
    } else {
        -0.25 * (n.x / dx.max(1e-12) + n.y / dy.max(1e-12)) / n.z
    }
}

fn max_error_to_samples(
    points: &[Point3],
    bounds: (f64, f64, f64, f64),
    dx: f64,
    dy: f64,
    grid_x: usize,
    z: &[f64],
) -> f64 {
    let mut err = 0.0f64;
    for p in points {
        let ix = nearest_grid_index(p.x, bounds.0, dx, grid_x);
        let iy = nearest_grid_index(p.y, bounds.1, dy, z.len() / grid_x);
        err = err.max((z[iy * grid_x + ix] - p.z).abs());
    }
    err
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_bad_inputs() {
        let p = [Point3::new(0.0, 0.0, 0.0)];
        let n = [Point3::new(0.0, 0.0, 1.0)];
        let mut v = [Point3::new(0.0, 0.0, 0.0); 4];
        let mut t = [[0u32; 3]; 2];
        assert_eq!(
            screened_poisson_reconstruct_3d(
                &p,
                &n,
                ScreenedPoissonOptions::default(),
                &mut v,
                &mut t
            ),
            Err(ScreenedPoissonError::TooFewSamples { got: 1 })
        );
    }

    #[test]
    fn reconstructs_flat_plane_samples() {
        let points = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(1.0, 1.0, 0.0),
        ];
        let normals = vec![Point3::new(0.0, 0.0, 1.0); points.len()];
        let opts = ScreenedPoissonOptions {
            grid_x: 4,
            grid_y: 4,
            screening_weight: 8.0,
            iterations: 64,
            tolerance: 1e-10,
            padding: 0.0,
        };
        let (vc, tc) = required_screened_poisson_capacity(opts.grid_x, opts.grid_y);
        let mut v = vec![Point3::new(0.0, 0.0, 0.0); vc];
        let mut t = vec![[0u32; 3]; tc];
        let report =
            screened_poisson_reconstruct_3d(&points, &normals, opts, &mut v, &mut t).unwrap();
        assert_eq!(report.vertex_count, 16);
        assert_eq!(report.triangle_count, 18);
        assert!(v.iter().all(|p| p.z.abs() < 1e-8));
    }

    #[test]
    fn deterministic_reconstruction() {
        let points = vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.2),
            Point3::new(0.0, 1.0, 0.1),
            Point3::new(1.0, 1.0, 0.3),
        ];
        let normals = vec![Point3::new(0.0, 0.0, 1.0); points.len()];
        let opts = ScreenedPoissonOptions {
            grid_x: 5,
            grid_y: 5,
            ..ScreenedPoissonOptions::default()
        };
        let (vc, tc) = required_screened_poisson_capacity(opts.grid_x, opts.grid_y);
        let mut av = vec![Point3::new(0.0, 0.0, 0.0); vc];
        let mut at = vec![[0u32; 3]; tc];
        let mut bv = av.clone();
        let mut bt = at.clone();
        let ar =
            screened_poisson_reconstruct_3d(&points, &normals, opts, &mut av, &mut at).unwrap();
        let br =
            screened_poisson_reconstruct_3d(&points, &normals, opts, &mut bv, &mut bt).unwrap();
        assert_eq!(ar, br);
        assert_eq!(av, bv);
        assert_eq!(at, bt);
    }

    #[test]
    fn indicator_3d_reconstructs_oriented_sphere_and_box() {
        // 1. Oriented unit sphere Fibonacci samples.
        let count = 642usize;
        let mut pts = Vec::with_capacity(count);
        let mut norms = Vec::with_capacity(count);
        let golden = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
        for i in 0..count {
            let y = 1.0 - (i as f64 / (count - 1) as f64) * 2.0;
            let r = (1.0 - y * y).max(0.0).sqrt();
            let theta = golden * i as f64;
            let x = theta.cos() * r;
            let z = theta.sin() * r;
            pts.push(Point3::new(x, y, z));
            norms.push(Point3::new(x, y, z));
        }

        let opts = ScreenedPoisson3dOptions {
            resolution: 20,
            screening_weight: 2.0,
            iterations: 96,
            tolerance: 1e-6,
            padding_frac: 0.3,
        };
        let (vc, tc) = required_screened_poisson_3d_capacity(opts.resolution);
        let mut verts = vec![Point3::default(); vc];
        let mut tris = vec![[0u32; 3]; tc];
        let rep = screened_poisson_reconstruct_indicator_3d(&pts, &norms, opts, &mut verts, &mut tris)
            .unwrap();
        assert!(rep.vertex_count > 50, "expected reconstructed sphere vertices");
        assert!(rep.triangle_count > 80, "expected reconstructed sphere faces");
        assert!(rep.active_cells > 0);

        let mean_r: f64 = verts[..rep.vertex_count]
            .iter()
            .map(|p| (p.x * p.x + p.y * p.y + p.z * p.z).sqrt())
            .sum::<f64>()
            / rep.vertex_count as f64;
        assert!(
            (mean_r - 1.0).abs() < 0.20,
            "reconstructed sphere mean radius {mean_r} drifted from 1.0"
        );

        // Positive signed volume confirms consistent outward orientation.
        let signed_vol6: f64 = tris[..rep.triangle_count]
            .iter()
            .map(|t| {
                let a = verts[t[0] as usize];
                let b = verts[t[1] as usize];
                let c = verts[t[2] as usize];
                a.x * (b.y * c.z - b.z * c.y)
                    + a.y * (b.z * c.x - b.x * c.z)
                    + a.z * (b.x * c.y - b.y * c.x)
            })
            .sum();
        assert!(signed_vol6 > 0.0, "expected positive enclosed volume, got {signed_vol6}");

        // 2. Oriented box face grid samples.
        let mut box_pts = Vec::new();
        let mut box_norms = Vec::new();
        let grid_n = 7usize;
        for u in 0..grid_n {
            for v in 0..grid_n {
                let a = -0.5 + u as f64 / (grid_n - 1) as f64;
                let b = -0.5 + v as f64 / (grid_n - 1) as f64;
                for (p, nrm) in [
                    (Point3::new(0.5, a, b), Point3::new(1.0, 0.0, 0.0)),
                    (Point3::new(-0.5, a, b), Point3::new(-1.0, 0.0, 0.0)),
                    (Point3::new(a, 0.5, b), Point3::new(0.0, 1.0, 0.0)),
                    (Point3::new(a, -0.5, b), Point3::new(0.0, -1.0, 0.0)),
                    (Point3::new(a, b, 0.5), Point3::new(0.0, 0.0, 1.0)),
                    (Point3::new(a, b, -0.5), Point3::new(0.0, 0.0, -1.0)),
                ] {
                    box_pts.push(p);
                    box_norms.push(nrm);
                }
            }
        }
        let box_rep = screened_poisson_reconstruct_indicator_3d(
            &box_pts, &box_norms, opts, &mut verts, &mut tris,
        )
        .unwrap();
        assert!(box_rep.vertex_count > 30 && box_rep.triangle_count > 40);
    }
}
