//! Engineering Analysis Library - Structural, Mechanical, and Systems Engineering Analysis
//!
//! This module provides high-performance engineering analysis operations leveraging Phase 2 enhancements:
//! - Linear Algebra Library for matrix computations and finite element analysis
//! - Physics Simulation Library for structural dynamics and thermal analysis
//! - Hardware-Sympathetic Storage (ZNS) for zero-copy engineering data
//! - Statistical Computing Library for reliability analysis and optimization

use super::linear_algebra::LinearAlgebraLibrary;
use super::physics_simulation::PhysicsSimulationLibrary;
use super::statistical_computing::StatisticalComputingLibrary;
use crate::zns_storage::ZnsZoneManager;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Standard normal random sample via the Box–Muller transform, using two uniform
/// draws from `rand::random()`. Returns a single N(0,1) value. Used by the Monte
/// Carlo reliability kernel — this is NOT a hot path (engineering analysis is a
/// planning/analysis module, not the evaluator loop), so `Vec`/`rand` are fine.
fn standard_normal_sample() -> f64 {
    // Draw two independent uniforms in (0, 1]; reject exact 0 to avoid log(0).
    let mut u1: f64 = rand::random();
    while u1 <= 0.0 {
        u1 = rand::random();
    }
    let u2: f64 = rand::random();
    let r = (-2.0 * u1.ln()).sqrt();
    let theta = 2.0 * std::f64::consts::PI * u2;
    r * theta.cos()
}

/// Approximate inverse of the standard normal CDF (Φ⁻¹) via the Acklam/Wichura
/// rational approximation. Given a failure probability `p` ∈ (0, 1), returns the
/// reliability index β = −Φ⁻¹(p). Clamps `p` away from 0/1 to keep the result
/// finite.
fn inverse_normal_cdf(p: f64) -> f64 {
    let p = p.clamp(1e-12, 1.0 - 1e-12);
    // Acklam's algorithm.
    let a = [
        -3.969_683_028_665_376e+01,
        2.209_460_984_245_205e+02,
        -2.759_285_104_469_687e+02,
        1.383_577_518_672_69e+02,
        -3.066_479_806_617_929e+01,
        2.506_628_277_459_239e+00,
    ];
    let b = [
        -5.447_609_879_822_406e+01,
        1.615_858_368_580_409e+02,
        -1.556_989_798_598_866e+02,
        6.680_131_188_771_972e+01,
        -1.328_068_155_288_362e+01,
    ];
    let c = [
        -7.784_894_002_430_993e-03,
        -3.223_964_580_411_365e-01,
        -2.400_758_277_161_838e+00,
        -2.549_732_539_349_742e+00,
        4.374_664_141_464_968e+00,
        2.938_163_982_698_783e+00,
    ];
    let d = [
        7.784_695_709_041_462e-03,
        3.224_671_290_700_398e-01,
        2.445_134_137_232_851e+00,
        3.754_408_661_907_416e+00,
    ];

    let plow = 0.02425;
    let phigh = 1.0 - plow;
    if p < plow {
        let q = (-2.0 * p.ln()).sqrt();
        (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    } else if p <= phigh {
        let q = p - 0.5;
        let r = q * q;
        (((((a[0] * r + a[1]) * r + a[2]) * r + a[3]) * r + a[4]) * r + a[5]) * q
            / (((((b[0] * r + b[1]) * r + b[2]) * r + b[3]) * r + b[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    }
}

/// Standard normal CDF Φ(x) via the Abramowitz & Stegun 7.1.26 approximation
/// (maximum absolute error < 7.5e-8). Used to compute failure probability
/// from the reliability index: P(fail) = Φ(−β).
fn normal_cdf(x: f64) -> f64 {
    // Φ(x) = ½ [1 + erf(x / √2)]
    let z = x / std::f64::consts::SQRT_2;
    let erf = if z >= 0.0 {
        // erf(z) for z ≥ 0 via A&S 7.1.26
        let t = 1.0 / (1.0 + 0.3275911 * z);
        let poly = t
            * (0.254829592
                + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
        1.0 - poly * (-z * z).exp()
    } else {
        // erf(-z) = -erf(z)
        let az = -z;
        let t = 1.0 / (1.0 + 0.3275911 * az);
        let poly = t
            * (0.254829592
                + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
        -(1.0 - poly * (-az * az).exp())
    };
    0.5 * (1.0 + erf)
}

/// Solve the undamped free-vibration generalized eigenproblem `K φ = ω² M φ` for a
/// symmetric stiffness matrix `stiffness` (row-major `n×n`) and a **lumped
/// (diagonal)** mass matrix given by its `n` positive diagonal entries `mass_diag`.
/// Returns `(ω, φ)` pairs sorted by ascending natural angular frequency ω (rad/s).
///
/// Method (mass pre/post-scaling to standard form): let `M^{-1/2}` be the diagonal
/// matrix of `1/√mᵢ`. Then `Ã = M^{-1/2} K M^{-1/2}` is symmetric and
/// `Ã ψ = ω² ψ` with `ψ = M^{1/2} φ`. The standard symmetric eigenproblem is solved
/// by the crate's Jacobi eigensolver
/// (`solvers::linear_algebra::eigen::symmetric_eigen`) — **no eigen algorithm is
/// re-derived here** — and the physical mode is recovered as `φ = M^{-1/2} ψ`.
/// Eigenvalues that come out marginally negative from round-off are clamped to 0
/// before the square root. Mode shapes are scaled to unit maximum component.
fn solve_modal_eigen(
    stiffness: &[f64],
    mass_diag: &[f64],
    n: usize,
) -> Result<Vec<(f64, Vec<f64>)>, EngineeringError> {
    if n == 0 {
        return Err(EngineeringError::InsufficientData(
            "system has zero degrees of freedom".to_string(),
        ));
    }
    if stiffness.len() != n * n {
        return Err(EngineeringError::ValidationError(format!(
            "stiffness must have n*n = {} entries, got {}",
            n * n,
            stiffness.len()
        )));
    }
    if mass_diag.len() != n {
        return Err(EngineeringError::ValidationError(format!(
            "mass diagonal must have n = {} entries, got {}",
            n,
            mass_diag.len()
        )));
    }
    if mass_diag.iter().any(|&m| !(m > 0.0)) {
        return Err(EngineeringError::ValidationError(
            "all lumped masses must be positive".to_string(),
        ));
    }

    // Ã = M^{-1/2} K M^{-1/2}.
    let inv_sqrt_m: Vec<f64> = mass_diag.iter().map(|&m| 1.0 / m.sqrt()).collect();
    let mut a = vec![0.0_f64; n * n];
    for i in 0..n {
        for j in 0..n {
            a[i * n + j] = stiffness[i * n + j] * inv_sqrt_m[i] * inv_sqrt_m[j];
        }
    }

    let mut eigvecs = vec![0.0_f64; n * n];
    crate::solvers::linear_algebra::eigen::symmetric_eigen(n, &mut a, &mut eigvecs).map_err(
        |e| EngineeringError::SolverError(format!("symmetric eigensolver failed: {:?}", e)),
    )?;

    // Diagonal of the transformed matrix now holds the eigenvalues λ = ω²; column
    // `j` of `eigvecs` is the corresponding ψ.
    let mut modes: Vec<(f64, Vec<f64>)> = Vec::with_capacity(n);
    for j in 0..n {
        let lambda = a[j * n + j];
        let omega = lambda.max(0.0).sqrt();
        // Physical mode φ = M^{-1/2} ψ (column j of eigvecs).
        let mut phi: Vec<f64> = (0..n).map(|i| eigvecs[i * n + j] * inv_sqrt_m[i]).collect();
        let max_abs = phi.iter().fold(0.0_f64, |m, &v| m.max(v.abs()));
        if max_abs > 0.0 {
            for v in phi.iter_mut() {
                *v /= max_abs;
            }
        }
        modes.push((omega, phi));
    }
    modes.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(core::cmp::Ordering::Equal));
    Ok(modes)
}

/// Real 1-D steady-state heat-conduction solver (Fourier's law, finite-difference
/// + tridiagonal Thomas algorithm) backing `perform_thermal_analysis`. Split into
/// its own library submodule (PROJECT RULE §11); carries its own correctness tests
/// against the analytic conduction solutions.
pub mod thermal_conduction;

/// Real 2-D incompressible Navier–Stokes finite-volume solver (Chorin projection
/// method on a staggered Cartesian grid). Backs `perform_fluid_analysis`. Split
/// into its own library submodule (PROJECT RULE §11); carries its own correctness
/// tests (lid-driven cavity, channel flow, pressure outlet).
pub mod cfd;

/// Real finite-element subsystem (element library, global assembly, static solve,
/// Newmark-β time integration, Newton–Raphson nonlinear solve). Backs the structural
/// `NonlinearStatic` / `LinearDynamic` / `NonlinearDynamic` analysis types. Split into
/// its own library submodule (PROJECT RULE §11); carries its own reference tests
/// (cantilever tip deflection, axial/two-bar truss, SDOF Newmark, cubic-spring Newton).
pub mod fem;

// ── Library-ized submodules (PROJECT RULE §11: mechanical code-motion split of a
// ~6.7k-line mod.rs into single-purpose siblings; no logic/signature change). Each
// submodule uses `use super::*` for shared types and helper fns; `mod.rs` re-exports
// the full public surface via `pub use <name>::*` so every existing external path
// (`crate::specialized_libs::engineering_analysis::<Item>`) resolves exactly as before.
mod buckling;
mod dynamics;
mod errors;
mod fluid;
mod library;
mod mechanical;
mod model;
mod reliability;
mod structural;
mod survival;
mod thermal;
mod vibration;

pub use buckling::*;
pub use dynamics::*;
pub use errors::*;
pub use fluid::*;
pub use library::*;
pub use mechanical::*;
pub use model::*;
pub use reliability::*;
pub use structural::*;
pub use survival::*;
pub use thermal::*;
pub use vibration::*;

// ── Deterministic 3D Dead-Load Equilibrium Audit ─────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssemblyPartInput {
    pub part_id: String,
    pub bounds_min_m: [f64; 3],
    pub bounds_max_m: [f64; 3],
    pub com_world_m: [f64; 3],
    pub mass_kg: f64,
    /// Optional explicit horizontal support footprint `[u, w]` points in the ground plane.
    /// When empty and the part rests on the ground elevation, bottom AABB corners are used.
    pub support_footprint_xz: Vec<[f64; 2]>,
    /// Optional structural flexural capacity in N*m; if `None`, ratio uses arm / thickness.
    pub flexural_capacity_n_m: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DeadLoadEquilibriumConfig {
    pub gravity_mps2: [f64; 3],
    pub ground_plane_elevation_m: Option<f64>,
    pub contact_tolerance_m: f64,
    pub min_tipping_safety_factor: f64,
    pub max_cantilever_ratio: f64,
}

impl Default for DeadLoadEquilibriumConfig {
    fn default() -> Self {
        Self {
            gravity_mps2: [0.0, -9.80665, 0.0],
            ground_plane_elevation_m: None,
            contact_tolerance_m: 1.0e-3,
            min_tipping_safety_factor: 1.0,
            max_cantilever_ratio: 4.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartEquilibriumVerdict {
    pub part_id: String,
    pub grounded: bool,
    pub floating: bool,
    pub mass_kg: f64,
    pub com_world_m: [f64; 3],
    pub cantilever_arm_m: f64,
    pub bending_moment_n_m: f64,
    pub cantilever_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeadLoadEquilibriumAudit {
    pub stable: bool,
    pub total_mass_kg: f64,
    pub com_world: [f64; 3],
    pub support_polygon_xz: Vec<[f64; 2]>,
    pub support_polygon_margin_m: f64,
    pub tipping_safety_factor: f64,
    pub floating_part_count: usize,
    pub max_cantilever_ratio: f64,
    pub part_verdicts: Vec<PartEquilibriumVerdict>,
}

/// Deterministic 3D rigid/voxel assembly dead-load equilibrium audit under gravity $\vec{g}$.
pub fn audit_deadload_equilibrium_3d(
    parts: &[AssemblyPartInput],
    config: DeadLoadEquilibriumConfig,
) -> Result<DeadLoadEquilibriumAudit, EngineeringError> {
    use super::computational_geometry::{convex_hull_indices_2, Point2};

    if parts.is_empty() {
        return Err(EngineeringError::InsufficientData(
            "dead-load equilibrium requires at least one part".into(),
        ));
    }
    let g_vec = config.gravity_mps2;
    let g_mag = (g_vec[0] * g_vec[0] + g_vec[1] * g_vec[1] + g_vec[2] * g_vec[2]).sqrt();
    if !g_mag.is_finite() || g_mag <= 1e-8 {
        return Err(EngineeringError::ValidationError(
            "gravity vector must be finite and non-zero".into(),
        ));
    }
    let up = [-g_vec[0] / g_mag, -g_vec[1] / g_mag, -g_vec[2] / g_mag];
    let (u_axis, w_axis) = if up[1] > 0.9999 {
        ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0])
    } else {
        let hint = if up[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let u_raw = [
            hint[1] * up[2] - hint[2] * up[1],
            hint[2] * up[0] - hint[0] * up[2],
            hint[0] * up[1] - hint[1] * up[0],
        ];
        let ul = (u_raw[0].powi(2) + u_raw[1].powi(2) + u_raw[2].powi(2))
            .sqrt()
            .max(1e-12);
        let u = [u_raw[0] / ul, u_raw[1] / ul, u_raw[2] / ul];
        let w = [
            up[1] * u[2] - up[2] * u[1],
            up[2] * u[0] - up[0] * u[2],
            up[0] * u[1] - up[1] * u[0],
        ];
        (u, w)
    };

    let dot3 = |a: [f64; 3], b: [f64; 3]| -> f64 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] };
    let proj_2d = |p: [f64; 3]| -> [f64; 2] { [dot3(p, u_axis), dot3(p, w_axis)] };

    let mut total_mass = 0.0f64;
    let mut weighted_com = [0.0f64; 3];
    let mut part_min_elev = Vec::with_capacity(parts.len());
    let mut part_max_elev = Vec::with_capacity(parts.len());
    let mut global_min_elev = f64::INFINITY;

    for (idx, part) in parts.iter().enumerate() {
        if !part.mass_kg.is_finite()
            || part.mass_kg <= 0.0
            || part.bounds_min_m.iter().any(|v| !v.is_finite())
            || part.bounds_max_m.iter().any(|v| !v.is_finite())
            || part.com_world_m.iter().any(|v| !v.is_finite())
        {
            return Err(EngineeringError::ValidationError(format!(
                "part {idx} ('{}') contains non-finite bounds/CoM or non-positive mass",
                part.part_id
            )));
        }
        let mut p_min_e = f64::INFINITY;
        let mut p_max_e = f64::NEG_INFINITY;
        for cx in 0..2 {
            for cy in 0..2 {
                for cz in 0..2 {
                    let c = [
                        if cx == 0 { part.bounds_min_m[0] } else { part.bounds_max_m[0] },
                        if cy == 0 { part.bounds_min_m[1] } else { part.bounds_max_m[1] },
                        if cz == 0 { part.bounds_min_m[2] } else { part.bounds_max_m[2] },
                    ];
                    let e = dot3(c, up);
                    p_min_e = p_min_e.min(e);
                    p_max_e = p_max_e.max(e);
                }
            }
        }
        global_min_elev = global_min_elev.min(p_min_e);
        part_min_elev.push(p_min_e);
        part_max_elev.push(p_max_e);
        total_mass += part.mass_kg;
        for a in 0..3 {
            weighted_com[a] += part.mass_kg * part.com_world_m[a];
        }
    }

    let com_world = [
        weighted_com[0] / total_mass,
        weighted_com[1] / total_mass,
        weighted_com[2] / total_mass,
    ];
    let com_2d = proj_2d(com_world);
    let ground_elev = config.ground_plane_elevation_m.unwrap_or(global_min_elev);
    let tol = config.contact_tolerance_m.max(1e-6);

    let mut grounded = vec![false; parts.len()];
    let mut contact_pts: Vec<Point2> = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        if !part.support_footprint_xz.is_empty() || part_min_elev[i] <= ground_elev + tol {
            grounded[i] = true;
            if !part.support_footprint_xz.is_empty() {
                for &pt in &part.support_footprint_xz {
                    contact_pts.push(Point2::new(pt[0], pt[1]));
                }
            } else {
                for cx in 0..2 {
                    for cy in 0..2 {
                        for cz in 0..2 {
                            let c = [
                                if cx == 0 { part.bounds_min_m[0] } else { part.bounds_max_m[0] },
                                if cy == 0 { part.bounds_min_m[1] } else { part.bounds_max_m[1] },
                                if cz == 0 { part.bounds_min_m[2] } else { part.bounds_max_m[2] },
                            ];
                            if dot3(c, up) <= ground_elev + tol {
                                let p2 = proj_2d(c);
                                contact_pts.push(Point2::new(p2[0], p2[1]));
                            }
                        }
                    }
                }
            }
        }
    }

    let mut support_polygon_xz = Vec::new();
    if !contact_pts.is_empty() {
        let mut scratch = vec![0u32; contact_pts.len() * 3];
        let mut hull_idx = vec![0u32; contact_pts.len()];
        let h_len = convex_hull_indices_2(&contact_pts, &mut scratch, &mut hull_idx)
            .map_err(|e| EngineeringError::SolverError(format!("support convex hull: {e:?}")))?;
        for &hi in &hull_idx[..h_len] {
            let pt = contact_pts[hi as usize];
            support_polygon_xz.push([pt.x, pt.y]);
        }
    }

    // BFS over AABB contact graph seeded from directly grounded parts to detect floaters.
    let mut supported = grounded.clone();
    let mut bfs = std::collections::VecDeque::new();
    for (i, &g) in grounded.iter().enumerate() {
        if g {
            bfs.push_back(i);
        }
    }
    let aabb_gap_sq = |a: &AssemblyPartInput, b: &AssemblyPartInput| -> f64 {
        let mut d2 = 0.0f64;
        for axis in 0..3 {
            let min_a = a.bounds_min_m[axis].min(a.bounds_max_m[axis]);
            let max_a = a.bounds_min_m[axis].max(a.bounds_max_m[axis]);
            let min_b = b.bounds_min_m[axis].min(b.bounds_max_m[axis]);
            let max_b = b.bounds_min_m[axis].max(b.bounds_max_m[axis]);
            if max_a < min_b {
                d2 += (min_b - max_a).powi(2);
            } else if max_b < min_a {
                d2 += (min_a - max_b).powi(2);
            }
        }
        d2
    };
    while let Some(u) = bfs.pop_front() {
        for v in 0..parts.len() {
            if !supported[v] && aabb_gap_sq(&parts[u], &parts[v]) <= tol * tol {
                supported[v] = true;
                bfs.push_back(v);
            }
        }
    }
    let floating_part_count = supported.iter().filter(|&&s| !s).count();

    // 2D support polygon signed margin and rigid-body tipping safety factor about convex hull edges.
    let h_com = (dot3(com_world, up) - ground_elev).max(1e-3);
    let (support_polygon_margin_m, tipping_safety_factor) = if support_polygon_xz.len() >= 3 {
        let m = support_polygon_xz.len();
        let mut min_margin = f64::INFINITY;
        let mut min_sf = f64::INFINITY;
        for ei in 0..m {
            let a = support_polygon_xz[ei];
            let b = support_polygon_xz[(ei + 1) % m];
            let ex = b[0] - a[0];
            let ey = b[1] - a[1];
            let elen = (ex * ex + ey * ey).sqrt();
            if elen <= 1e-12 {
                continue;
            }
            let signed_dist = |p: [f64; 2]| -> f64 {
                (ex * (p[1] - a[1]) - ey * (p[0] - a[0])) / elen
            };
            let d_com = signed_dist(com_2d);
            min_margin = min_margin.min(d_com);

            let mut m_restore = 0.0f64;
            let mut m_over = 0.0f64;
            for part in parts {
                let d_part = signed_dist(proj_2d(part.com_world_m));
                if d_part >= 0.0 {
                    m_restore += part.mass_kg * g_mag * d_part;
                } else {
                    m_over += part.mass_kg * g_mag * (-d_part);
                }
            }
            let edge_sf = if m_over > 1e-12 {
                m_restore / m_over
            } else if d_com >= 0.0 {
                (d_com / (0.1 * h_com)).clamp(2.0, 100.0)
            } else {
                0.0
            };
            min_sf = min_sf.min(edge_sf);
        }
        (min_margin, min_sf)
    } else if support_polygon_xz.len() == 2 {
        let a = support_polygon_xz[0];
        let b = support_polygon_xz[1];
        let d = point_segment_dist_2d(com_2d, a, b);
        (-d, if d <= tol { 1.0 } else { 0.0 })
    } else if support_polygon_xz.len() == 1 {
        let p = support_polygon_xz[0];
        let d = (com_2d[0] - p[0]).hypot(com_2d[1] - p[1]);
        (-d, if d <= tol { 1.0 } else { 0.0 })
    } else {
        (-1.0e6, 0.0)
    };

    // Per-part cantilever arm to nearest grounded footprint/part AABB + bending ratio.
    let mut part_verdicts = Vec::with_capacity(parts.len());
    let mut max_cantilever_ratio = 0.0f64;
    for (i, part) in parts.iter().enumerate() {
        let is_floating = !supported[i];
        let arm = if grounded[i] {
            0.0
        } else if support_polygon_xz.len() >= 3 {
            let p2 = proj_2d(part.com_world_m);
            let m = support_polygon_xz.len();
            let mut inside = true;
            let mut min_edge_dist = f64::INFINITY;
            for ei in 0..m {
                let a = support_polygon_xz[ei];
                let b = support_polygon_xz[(ei + 1) % m];
                let cross_z = (b[0] - a[0]) * (p2[1] - a[1]) - (b[1] - a[1]) * (p2[0] - a[0]);
                if cross_z < -1e-9 {
                    inside = false;
                }
                min_edge_dist = min_edge_dist.min(point_segment_dist_2d(p2, a, b));
            }
            if inside {
                0.0
            } else if min_edge_dist.is_finite() {
                min_edge_dist
            } else {
                0.0
            }
        } else {
            let p2 = proj_2d(part.com_world_m);
            let mut best = f64::INFINITY;
            for (gi, g_part) in parts.iter().enumerate() {
                if !grounded[gi] {
                    continue;
                }
                let mut corners_2d = [[0.0f64; 2]; 4];
                let mut c_count = 0usize;
                for cx in 0..2 {
                    for cz in 0..2 {
                        let corner = [
                            if cx == 0 { g_part.bounds_min_m[0] } else { g_part.bounds_max_m[0] },
                            0.5 * (g_part.bounds_min_m[1] + g_part.bounds_max_m[1]),
                            if cz == 0 { g_part.bounds_min_m[2] } else { g_part.bounds_max_m[2] },
                        ];
                        corners_2d[c_count] = proj_2d(corner);
                        c_count += 1;
                    }
                }
                let u_min = corners_2d[..c_count].iter().fold(f64::INFINITY, |m, v| m.min(v[0]));
                let u_max = corners_2d[..c_count].iter().fold(f64::NEG_INFINITY, |m, v| m.max(v[0]));
                let w_min = corners_2d[..c_count].iter().fold(f64::INFINITY, |m, v| m.min(v[1]));
                let w_max = corners_2d[..c_count].iter().fold(f64::NEG_INFINITY, |m, v| m.max(v[1]));
                let du = if p2[0] < u_min { u_min - p2[0] } else if p2[0] > u_max { p2[0] - u_max } else { 0.0 };
                let dw = if p2[1] < w_min { w_min - p2[1] } else if p2[1] > w_max { p2[1] - w_max } else { 0.0 };
                best = best.min(du.hypot(dw));
            }
            if best.is_finite() { best } else { 0.0 }
        };
        let moment = part.mass_kg * g_mag * arm;
        let thickness = (part_max_elev[i] - part_min_elev[i]).max(0.05);
        let ratio = if let Some(cap) = part.flexural_capacity_n_m {
            moment / cap.max(1e-9)
        } else {
            arm / thickness
        };
        max_cantilever_ratio = max_cantilever_ratio.max(ratio);
        part_verdicts.push(PartEquilibriumVerdict {
            part_id: part.part_id.clone(),
            grounded: grounded[i],
            floating: is_floating,
            mass_kg: part.mass_kg,
            com_world_m: part.com_world_m,
            cantilever_arm_m: arm,
            bending_moment_n_m: moment,
            cantilever_ratio: ratio,
        });
    }

    let stable = floating_part_count == 0
        && support_polygon_margin_m >= -tol
        && tipping_safety_factor >= config.min_tipping_safety_factor
        && max_cantilever_ratio <= config.max_cantilever_ratio;

    Ok(DeadLoadEquilibriumAudit {
        stable,
        total_mass_kg: total_mass,
        com_world,
        support_polygon_xz,
        support_polygon_margin_m,
        tipping_safety_factor,
        floating_part_count,
        max_cantilever_ratio,
        part_verdicts,
    })
}

#[inline]
fn point_segment_dist_2d(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
    let denom = abx * abx + aby * aby;
    if denom <= 1e-18 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / denom).clamp(0.0, 1.0);
    let px = a[0] + t * abx;
    let py = a[1] + t * aby;
    (p[0] - px).hypot(p[1] - py)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod deadload_tests {
    use super::*;

    #[test]
    fn deadload_equilibrium_accepts_balanced_table_and_rejects_overhang_or_floater() {
        // Stable four-legged table supporting a symmetric tabletop.
        let stable_table = vec![
            AssemblyPartInput {
                part_id: "leg_fl".into(),
                bounds_min_m: [-0.5, 0.0, -0.5],
                bounds_max_m: [-0.4, 0.7, -0.4],
                com_world_m: [-0.45, 0.35, -0.45],
                mass_kg: 3.0,
                support_footprint_xz: vec![],
                flexural_capacity_n_m: None,
            },
            AssemblyPartInput {
                part_id: "leg_fr".into(),
                bounds_min_m: [0.4, 0.0, -0.5],
                bounds_max_m: [0.5, 0.7, -0.4],
                com_world_m: [0.45, 0.35, -0.45],
                mass_kg: 3.0,
                support_footprint_xz: vec![],
                flexural_capacity_n_m: None,
            },
            AssemblyPartInput {
                part_id: "leg_bl".into(),
                bounds_min_m: [-0.5, 0.0, 0.4],
                bounds_max_m: [-0.4, 0.7, 0.5],
                com_world_m: [-0.45, 0.35, 0.45],
                mass_kg: 3.0,
                support_footprint_xz: vec![],
                flexural_capacity_n_m: None,
            },
            AssemblyPartInput {
                part_id: "leg_br".into(),
                bounds_min_m: [0.4, 0.0, 0.4],
                bounds_max_m: [0.5, 0.7, 0.5],
                com_world_m: [0.45, 0.35, 0.45],
                mass_kg: 3.0,
                support_footprint_xz: vec![],
                flexural_capacity_n_m: None,
            },
            AssemblyPartInput {
                part_id: "tabletop".into(),
                bounds_min_m: [-0.55, 0.7, -0.55],
                bounds_max_m: [0.55, 0.8, 0.55],
                com_world_m: [0.0, 0.75, 0.0],
                mass_kg: 15.0,
                support_footprint_xz: vec![],
                flexural_capacity_n_m: None,
            },
        ];

        let ok = audit_deadload_equilibrium_3d(&stable_table, DeadLoadEquilibriumConfig::default())
            .unwrap();
        assert!(ok.stable, "symmetric 4-legged table must be stable: {ok:?}");
        assert_eq!(ok.floating_part_count, 0);
        assert!(ok.support_polygon_margin_m > 0.35);
        assert!(ok.tipping_safety_factor > 1.0);

        // Unstable heavy cantilevered overhang pulling CoM well outside support polygon + floater.
        let mut unstable = stable_table;
        unstable.push(AssemblyPartInput {
            part_id: "heavy_overhang".into(),
            bounds_min_m: [0.4, 0.8, -0.2],
            bounds_max_m: [2.8, 1.0, 0.2],
            com_world_m: [1.8, 0.9, 0.0],
            mass_kg: 60.0,
            support_footprint_xz: vec![],
            flexural_capacity_n_m: None,
        });
        unstable.push(AssemblyPartInput {
            part_id: "detached_floater".into(),
            bounds_min_m: [0.0, 1.5, 0.0],
            bounds_max_m: [0.2, 1.7, 0.2],
            com_world_m: [0.1, 1.6, 0.1],
            mass_kg: 2.0,
            support_footprint_xz: vec![],
            flexural_capacity_n_m: None,
        });

        let bad = audit_deadload_equilibrium_3d(&unstable, DeadLoadEquilibriumConfig::default())
            .unwrap();
        assert!(!bad.stable, "tipping overhang + floater must fail audit");
        assert_eq!(bad.floating_part_count, 1);
        assert!(bad.support_polygon_margin_m < 0.0);
        assert!(bad.tipping_safety_factor < 1.0);
    }
}
