//! P21.8 — Position-Based Dynamics / XPBD soft-body stepper
//! (Müller, Heidelberger, Hennix & Ratcliff 2007; Macklin, Müller & Chentanez
//! 2016 XPBD compliance).
//!
//! Verlet integration + deterministic Gauss–Seidel projection over distance
//! and tetrahedral-volume constraints, with a ground-plane collision clamp —
//! the minimal stable kernel for muscle/fat jiggle and foliage response.
//!
//! Tier-1 `HotZeroHeap`: all state lives in caller-owned slices.

use super::primitives::Point3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PbdConstraint {
    /// Stretch/shear spring: keep |p_b − p_a| = rest.
    Distance { a: u32, b: u32, rest: f64 },
    /// Tetrahedral volume preservation: keep vol(a,b,c,d) = rest.
    Volume {
        a: u32,
        b: u32,
        c: u32,
        d: u32,
        rest: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PbdReceipt {
    pub iterations_run: usize,
    pub max_residual: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PbdError {
    DimensionMismatch,
    InvalidParameters,
    IndexOutOfBounds { constraint: usize },
}

#[inline]
fn sub(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}
#[inline]
fn add(a: Point3, b: Point3) -> Point3 {
    Point3::new(a.x + b.x, a.y + b.y, a.z + b.z)
}
#[inline]
fn scale(a: Point3, s: f64) -> Point3 {
    Point3::new(a.x * s, a.y * s, a.z * s)
}
#[inline]
fn dot(a: Point3, b: Point3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}
#[inline]
fn cross(a: Point3, b: Point3) -> Point3 {
    Point3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

#[inline]
fn tet_volume(a: Point3, b: Point3, c: Point3, d: Point3) -> f64 {
    dot(cross(sub(b, a), sub(c, a)), sub(d, a)) / 6.0
}

/// One XPBD substep:
///   predict:  `p ← p + (p − p_prev) · (1 − damping) + g·dt²`
///   project:  `iterations` Gauss–Seidel sweeps over `constraints`
///   collide:  clamp `p.z ≥ ground_z` when `ground_z` is finite.
///
/// `positions` and `previous` swap roles each call; `inv_masses[i] = 0` pins
/// a particle. Deterministic scan order over constraints.
#[allow(clippy::too_many_arguments)]
pub fn pbd_step(
    positions: &mut [Point3],
    previous: &mut [Point3],
    inv_masses: &[f64],
    constraints: &[PbdConstraint],
    gravity: Point3,
    damping: f64,
    dt: f64,
    iterations: usize,
    ground_z: f64,
) -> Result<PbdReceipt, PbdError> {
    let n = positions.len();
    if previous.len() < n || inv_masses.len() < n {
        return Err(PbdError::DimensionMismatch);
    }
    if !(dt > 0.0 && dt.is_finite()) || iterations == 0 {
        return Err(PbdError::InvalidParameters);
    }
    let damp = (1.0 - damping.clamp(0.0, 1.0)).max(0.0);
    let g2 = dt * dt;

    // Predict (Verlet).
    for i in 0..n {
        if inv_masses[i] == 0.0 {
            previous[i] = positions[i];
            continue;
        }
        let vel = scale(sub(positions[i], previous[i]), damp);
        previous[i] = positions[i];
        positions[i] = add(
            add(positions[i], vel),
            Point3::new(gravity.x * g2, gravity.y * g2, gravity.z * g2),
        );
    }

    let mut max_res = 0.0f64;
    for _ in 0..iterations {
        for (ci, con) in constraints.iter().enumerate() {
            match *con {
                PbdConstraint::Distance { a, b, rest } => {
                    let (ia, ib) = (a as usize, b as usize);
                    if ia >= n || ib >= n {
                        return Err(PbdError::IndexOutOfBounds { constraint: ci });
                    }
                    let (wa, wb) = (inv_masses[ia], inv_masses[ib]);
                    let wsum = wa + wb;
                    if wsum <= 0.0 {
                        continue;
                    }
                    let d = sub(positions[ib], positions[ia]);
                    let len = dot(d, d).sqrt();
                    if len < 1e-12 {
                        continue;
                    }
                    let err = len - rest;
                    max_res = max_res.max(err.abs());
                    let corr = scale(d, err / (len * wsum));
                    positions[ia] = add(positions[ia], scale(corr, wa));
                    positions[ib] = add(positions[ib], scale(corr, -wb));
                }
                PbdConstraint::Volume { a, b, c, d, rest } => {
                    let (ia, ib, ic, id) = (a as usize, b as usize, c as usize, d as usize);
                    if ia >= n || ib >= n || ic >= n || id >= n {
                        return Err(PbdError::IndexOutOfBounds { constraint: ci });
                    }
                    let (pa, pb, pc, pd) =
                        (positions[ia], positions[ib], positions[ic], positions[id]);
                    let v = tet_volume(pa, pb, pc, pd);
                    let err = v - rest;
                    max_res = max_res.max(err.abs());
                    // Signed-volume gradients for V = det[b−a, c−a, d−a]/6:
                    //   ∇_b V = (c−a)×(d−a)/6, ∇_c V = (d−a)×(b−a)/6,
                    //   ∇_d V = (b−a)×(c−a)/6, ∇_a V = −(∇_b+∇_c+∇_d).
                    let (c1, c2, c3) = (sub(pb, pa), sub(pc, pa), sub(pd, pa));
                    let x23 = cross(c2, c3);
                    let x31 = cross(c3, c1);
                    let x12 = cross(c1, c2);
                    let g = [
                        scale(add(add(x23, x31), x12), -1.0 / 6.0),
                        scale(x23, 1.0 / 6.0),
                        scale(x31, 1.0 / 6.0),
                        scale(x12, 1.0 / 6.0),
                    ];
                    let w = [
                        inv_masses[ia],
                        inv_masses[ib],
                        inv_masses[ic],
                        inv_masses[id],
                    ];
                    let mut denom = 0.0;
                    for k in 0..4 {
                        denom += w[k] * dot(g[k], g[k]);
                    }
                    if denom < 1e-15 {
                        continue;
                    }
                    let lambda = err / denom;
                    for (k, idx) in [ia, ib, ic, id].iter().enumerate() {
                        positions[*idx] = add(positions[*idx], scale(g[k], -lambda * w[k]));
                    }
                }
            }
        }
    }

    // Ground-plane collision.
    if ground_z.is_finite() {
        for p in positions.iter_mut() {
            if p.z < ground_z {
                p.z = ground_z;
            }
        }
    }
    Ok(PbdReceipt {
        iterations_run: iterations,
        max_residual: max_res,
    })
}

/// Dynamic anatomical tendon / retinacular pulley constraint routing tension from a
/// barycentric origin enthesis across a 3D retinacular pulley sheath vertex to a
/// barycentric insertion enthesis.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetinacularPulleyConstraint {
    pub origin_verts: [u32; 3],
    pub origin_weights: [f64; 3],
    pub insertion_verts: [u32; 3],
    pub insertion_weights: [f64; 3],
    /// Particle index acting as the 3D retinacular pulley anchor
    /// (`inv_masses[pulley_vertex] == 0.0` for bone-anchored retinaculum, `> 0.0` for compliant sling).
    pub pulley_vertex: u32,
    pub rest_total_length: f64,
    pub compliance: f64,
    /// When `true`, behaves as an inextensible unilateral cable (`total_len > rest_total_length`).
    pub unilateral: bool,
}

/// Compliant accumulated-$\lambda$ XPBD soft-body / anatomical fiber constraint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum XpbdSoftConstraint {
    /// Compliant stretch/shear spring (`|p_b - p_a| = rest`).
    Distance {
        a: u32,
        b: u32,
        rest: f64,
        compliance: f64,
    },
    /// Bridson signed dihedral bending constraint across shared hinge edge `(a, b)`
    /// with opposite wing vertices `c` (triangle `(a, b, c)`) and `d` (triangle `(b, a, d)`).
    DihedralBending {
        a: u32,
        b: u32,
        c: u32,
        d: u32,
        rest_angle: f64,
        compliance: f64,
    },
    /// Signed $6 V_0 = \det[b - a, c - a, d - a]$ tetrahedral volume preservation with XPBD compliance.
    TetVolume6 {
        a: u32,
        b: u32,
        c: u32,
        d: u32,
        rest_6v: f64,
        compliance: f64,
    },
    /// Geodesic Long-Range Attachment unilateral tether (`|p_particle - p_anchor| <= max_dist`).
    LraTether {
        anchor: u32,
        particle: u32,
        max_dist: f64,
        compliance: f64,
    },
    /// Anatomical barycentric enthesis -> retinacular pulley -> enthesis cable constraint.
    RetinacularPulley(RetinacularPulleyConstraint),
}

#[inline]
fn wrap_angle_pi(mut a: f64) -> f64 {
    let pi = core::f64::consts::PI;
    let tau = core::f64::consts::TAU;
    while a > pi {
        a -= tau;
    }
    while a < -pi {
        a += tau;
    }
    a
}

/// Evaluates deterministic zero-heap multi-source geodesic edge distances from `pinned_roots`
/// using caller-provided scratch slices (`dist_scratch`, `nearest_root_scratch`, all length
/// `>= positions.len()`) and emits [`XpbdSoftConstraint::LraTether`] constraints into `out_tethers`.
///
/// Returns the number of [`XpbdSoftConstraint`] records written.
pub fn build_geodesic_lra_tethers_zero_heap(
    positions: &[Point3],
    edges: &[[u32; 2]],
    pinned_roots: &[u32],
    slack_ratio: f64,
    compliance: f64,
    dist_scratch: &mut [f64],
    nearest_root_scratch: &mut [u32],
    out_tethers: &mut [XpbdSoftConstraint],
) -> Result<usize, PbdError> {
    let n = positions.len();
    if dist_scratch.len() < n || nearest_root_scratch.len() < n {
        return Err(PbdError::DimensionMismatch);
    }
    if !(slack_ratio > 0.0 && slack_ratio.is_finite() && compliance >= 0.0 && compliance.is_finite()) {
        return Err(PbdError::InvalidParameters);
    }

    for i in 0..n {
        dist_scratch[i] = f64::INFINITY;
        nearest_root_scratch[i] = u32::MAX;
    }
    for &root in pinned_roots {
        let r = root as usize;
        if r >= n {
            return Err(PbdError::IndexOutOfBounds { constraint: r });
        }
        dist_scratch[r] = 0.0;
        nearest_root_scratch[r] = root;
    }
    if pinned_roots.is_empty() || n == 0 {
        return Ok(0);
    }

    // Bellman-Ford geodesic shortest-path relaxation on undirected surface/mesh edges (zero heap).
    let mut pass = 0usize;
    while pass < n {
        let mut changed = false;
        let mut ei = 0usize;
        while ei < edges.len() {
            let [ua, ub] = edges[ei];
            let (ia, ib) = (ua as usize, ub as usize);
            if ia >= n || ib >= n {
                return Err(PbdError::IndexOutOfBounds { constraint: ei });
            }
            let d = sub(positions[ib], positions[ia]);
            let w_len = dot(d, d).sqrt();

            let da = dist_scratch[ia];
            if da.is_finite() {
                let cand_b = da + w_len;
                let root_a = nearest_root_scratch[ia];
                if cand_b < dist_scratch[ib] - 1e-12
                    || ((cand_b - dist_scratch[ib]).abs() <= 1e-12 && root_a < nearest_root_scratch[ib])
                {
                    dist_scratch[ib] = cand_b;
                    nearest_root_scratch[ib] = root_a;
                    changed = true;
                }
            }

            let db = dist_scratch[ib];
            if db.is_finite() {
                let cand_a = db + w_len;
                let root_b = nearest_root_scratch[ib];
                if cand_a < dist_scratch[ia] - 1e-12
                    || ((cand_a - dist_scratch[ia]).abs() <= 1e-12 && root_b < nearest_root_scratch[ia])
                {
                    dist_scratch[ia] = cand_a;
                    nearest_root_scratch[ia] = root_b;
                    changed = true;
                }
            }
            ei += 1;
        }
        if !changed {
            break;
        }
        pass += 1;
    }

    let mut written = 0usize;
    let mut v = 0usize;
    while v < n && written < out_tethers.len() {
        let d = dist_scratch[v];
        let anchor = nearest_root_scratch[v];
        if d.is_finite() && d > 1e-12 && anchor != u32::MAX && anchor as usize != v {
            out_tethers[written] = XpbdSoftConstraint::LraTether {
                anchor,
                particle: v as u32,
                max_dist: d * slack_ratio,
                compliance,
            };
            written += 1;
        }
        v += 1;
    }
    Ok(written)
}

#[inline]
fn accumulate_grad_slot(
    indices: &mut [usize; 7],
    grads: &mut [Point3; 7],
    count: &mut usize,
    idx: usize,
    grad: Point3,
) {
    let mut k = 0usize;
    while k < *count {
        if indices[k] == idx {
            grads[k] = add(grads[k], grad);
            return;
        }
        k += 1;
    }
    if *count < 7 {
        indices[*count] = idx;
        grads[*count] = grad;
        *count += 1;
    }
}

/// Solves one accumulated-$\lambda$ compliant XPBD substep (`HotZeroHeap`) across
/// distance, Bridson dihedral bending, $6 V_0$ tetrahedral volume, geodesic LRA tether, and
/// [`RetinacularPulleyConstraint`] anatomical cable routing constraints.
///
/// Caller passes `lambdas` with `lambdas.len() >= constraints.len()`; multipliers are reset to
/// `0.0` at the beginning of each substep and accumulated deterministically across `iterations`.
#[allow(clippy::too_many_arguments)]
pub fn solve_xpbd_compliant_step(
    positions: &mut [Point3],
    previous: &mut [Point3],
    inv_masses: &[f64],
    constraints: &[XpbdSoftConstraint],
    lambdas: &mut [f64],
    gravity: Point3,
    damping: f64,
    dt: f64,
    iterations: usize,
    ground_z: f64,
) -> Result<PbdReceipt, PbdError> {
    let n = positions.len();
    if previous.len() < n || inv_masses.len() < n || lambdas.len() < constraints.len() {
        return Err(PbdError::DimensionMismatch);
    }
    if !(dt > 0.0 && dt.is_finite()) || iterations == 0 {
        return Err(PbdError::InvalidParameters);
    }

    let damp = (1.0 - damping.clamp(0.0, 1.0)).max(0.0);
    let dt_sq = dt * dt;
    let inv_dt_sq = 1.0 / dt_sq;

    // 1. Predict particle positions via damped Verlet integration
    for i in 0..n {
        if inv_masses[i] == 0.0 {
            previous[i] = positions[i];
            continue;
        }
        let vel = scale(sub(positions[i], previous[i]), damp);
        previous[i] = positions[i];
        positions[i] = add(
            add(positions[i], vel),
            Point3::new(gravity.x * dt_sq, gravity.y * dt_sq, gravity.z * dt_sq),
        );
    }

    for lam in &mut lambdas[..constraints.len()] {
        *lam = 0.0;
    }

    let mut max_res = 0.0f64;

    // 2. Deterministic accumulated-lambda Gauss-Seidel XPBD iterations
    for _ in 0..iterations {
        max_res = 0.0;
        for (ci, con) in constraints.iter().enumerate() {
            match *con {
                XpbdSoftConstraint::Distance {
                    a,
                    b,
                    rest,
                    compliance,
                } => {
                    let (ia, ib) = (a as usize, b as usize);
                    if ia >= n || ib >= n {
                        return Err(PbdError::IndexOutOfBounds { constraint: ci });
                    }
                    let (wa, wb) = (inv_masses[ia], inv_masses[ib]);
                    let wsum = wa + wb;
                    if wsum <= 0.0 {
                        continue;
                    }
                    let d = sub(positions[ib], positions[ia]);
                    let len = dot(d, d).sqrt();
                    if len < 1e-12 {
                        continue;
                    }
                    let c_val = len - rest;
                    max_res = max_res.max(c_val.abs());
                    let alpha_tilde = compliance.max(0.0) * inv_dt_sq;
                    let dl = (-c_val - alpha_tilde * lambdas[ci]) / (wsum + alpha_tilde);
                    lambdas[ci] += dl;
                    let dir = scale(d, 1.0 / len);
                    // Grad wrt a = -dir, grad wrt b = +dir
                    positions[ia] = add(positions[ia], scale(dir, -wa * dl));
                    positions[ib] = add(positions[ib], scale(dir, wb * dl));
                }

                XpbdSoftConstraint::TetVolume6 {
                    a,
                    b,
                    c,
                    d,
                    rest_6v,
                    compliance,
                } => {
                    let (ia, ib, ic, id) = (a as usize, b as usize, c as usize, d as usize);
                    if ia >= n || ib >= n || ic >= n || id >= n {
                        return Err(PbdError::IndexOutOfBounds { constraint: ci });
                    }
                    let (pa, pb, pc, pd) =
                        (positions[ia], positions[ib], positions[ic], positions[id]);
                    let (c1, c2, c3) = (sub(pb, pa), sub(pc, pa), sub(pd, pa));
                    let x23 = cross(c2, c3);
                    let x31 = cross(c3, c1);
                    let x12 = cross(c1, c2);
                    let c_val = dot(cross(c1, c2), c3) - rest_6v;
                    max_res = max_res.max(c_val.abs());
                    let g = [
                        scale(add(add(x23, x31), x12), -1.0),
                        x23,
                        x31,
                        x12,
                    ];
                    let w = [
                        inv_masses[ia],
                        inv_masses[ib],
                        inv_masses[ic],
                        inv_masses[id],
                    ];
                    let mut denom = 0.0;
                    for k in 0..4 {
                        denom += w[k] * dot(g[k], g[k]);
                    }
                    let alpha_tilde = compliance.max(0.0) * inv_dt_sq;
                    if denom + alpha_tilde < 1e-15 {
                        continue;
                    }
                    let dl = (-c_val - alpha_tilde * lambdas[ci]) / (denom + alpha_tilde);
                    lambdas[ci] += dl;
                    for (k, idx) in [ia, ib, ic, id].iter().enumerate() {
                        positions[*idx] = add(positions[*idx], scale(g[k], dl * w[k]));
                    }
                }

                XpbdSoftConstraint::DihedralBending {
                    a,
                    b,
                    c,
                    d,
                    rest_angle,
                    compliance,
                } => {
                    let (ia, ib, ic, id) = (a as usize, b as usize, c as usize, d as usize);
                    if ia >= n || ib >= n || ic >= n || id >= n {
                        return Err(PbdError::IndexOutOfBounds { constraint: ci });
                    }
                    let (pa, pb, pc, pd) =
                        (positions[ia], positions[ib], positions[ic], positions[id]);
                    let e = sub(pb, pa);
                    let e_len_sq = dot(e, e);
                    let e_len = e_len_sq.sqrt();
                    if e_len < 1e-12 {
                        continue;
                    }
                    let e_ac = sub(pc, pa);
                    let e_ad = sub(pd, pa);
                    let e_bc = sub(pc, pb);
                    let e_bd = sub(pd, pb);

                    let n1_raw = cross(e, e_ac);
                    let n2_raw = cross(e_ad, e);
                    let n1_sq = dot(n1_raw, n1_raw);
                    let n2_sq = dot(n2_raw, n2_raw);
                    if n1_sq < 1e-18 || n2_sq < 1e-18 {
                        continue;
                    }
                    let n1 = scale(n1_raw, 1.0 / n1_sq.sqrt());
                    let n2 = scale(n2_raw, 1.0 / n2_sq.sqrt());
                    let e_unit = scale(e, 1.0 / e_len);

                    let theta = dot(cross(n2, n1), e_unit).atan2(dot(n1, n2).clamp(-1.0, 1.0));
                    let c_val = wrap_angle_pi(theta - rest_angle);
                    max_res = max_res.max(c_val.abs());

                    let gc = scale(n1_raw, e_len / n1_sq);
                    let gd = scale(n2_raw, e_len / n2_sq);
                    let inv_e_sq = 1.0 / e_len_sq;
                    let ga = add(
                        scale(gc, dot(e_bc, e) * inv_e_sq),
                        scale(gd, dot(e_bd, e) * inv_e_sq),
                    );
                    let gb = add(
                        scale(gc, -dot(e_ac, e) * inv_e_sq),
                        scale(gd, -dot(e_ad, e) * inv_e_sq),
                    );

                    let grads = [ga, gb, gc, gd];
                    let w = [
                        inv_masses[ia],
                        inv_masses[ib],
                        inv_masses[ic],
                        inv_masses[id],
                    ];
                    let mut denom = 0.0;
                    for k in 0..4 {
                        denom += w[k] * dot(grads[k], grads[k]);
                    }
                    let alpha_tilde = compliance.max(0.0) * inv_dt_sq;
                    if denom + alpha_tilde < 1e-15 {
                        continue;
                    }
                    let dl = (-c_val - alpha_tilde * lambdas[ci]) / (denom + alpha_tilde);
                    lambdas[ci] += dl;
                    for (k, idx) in [ia, ib, ic, id].iter().enumerate() {
                        positions[*idx] = add(positions[*idx], scale(grads[k], dl * w[k]));
                    }
                }

                XpbdSoftConstraint::LraTether {
                    anchor,
                    particle,
                    max_dist,
                    compliance,
                } => {
                    let (ia, ip) = (anchor as usize, particle as usize);
                    if ia >= n || ip >= n {
                        return Err(PbdError::IndexOutOfBounds { constraint: ci });
                    }
                    let (wa, wp) = (inv_masses[ia], inv_masses[ip]);
                    let wsum = wa + wp;
                    if wsum <= 0.0 {
                        continue;
                    }
                    let d = sub(positions[ip], positions[ia]);
                    let len = dot(d, d).sqrt();
                    if len <= max_dist || len < 1e-12 {
                        continue;
                    }
                    let c_val = len - max_dist;
                    max_res = max_res.max(c_val);
                    let alpha_tilde = compliance.max(0.0) * inv_dt_sq;
                    let dl = (-c_val - alpha_tilde * lambdas[ci]) / (wsum + alpha_tilde);
                    lambdas[ci] += dl;
                    let dir = scale(d, 1.0 / len);
                    positions[ia] = add(positions[ia], scale(dir, -wa * dl));
                    positions[ip] = add(positions[ip], scale(dir, wp * dl));
                }

                XpbdSoftConstraint::RetinacularPulley(ref pulley) => {
                    let ip = pulley.pulley_vertex as usize;
                    if ip >= n {
                        return Err(PbdError::IndexOutOfBounds { constraint: ci });
                    }
                    let mut orig_sum = 0.0;
                    let mut ins_sum = 0.0;
                    let mut p_orig = Point3::default();
                    let mut p_ins = Point3::default();
                    for k in 0..3 {
                        let io = pulley.origin_verts[k] as usize;
                        let ii = pulley.insertion_verts[k] as usize;
                        if io >= n || ii >= n {
                            return Err(PbdError::IndexOutOfBounds { constraint: ci });
                        }
                        let wo = pulley.origin_weights[k];
                        let wi = pulley.insertion_weights[k];
                        orig_sum += wo;
                        ins_sum += wi;
                        p_orig = add(p_orig, scale(positions[io], wo));
                        p_ins = add(p_ins, scale(positions[ii], wi));
                    }
                    if orig_sum > 1e-12 && (orig_sum - 1.0).abs() > 1e-6 {
                        p_orig = scale(p_orig, 1.0 / orig_sum);
                    }
                    if ins_sum > 1e-12 && (ins_sum - 1.0).abs() > 1e-6 {
                        p_ins = scale(p_ins, 1.0 / ins_sum);
                    }

                    let p_pulley = positions[ip];
                    let op = sub(p_orig, p_pulley);
                    let ip_vec = sub(p_ins, p_pulley);
                    let len_op = dot(op, op).sqrt();
                    let len_ip = dot(ip_vec, ip_vec).sqrt();
                    if len_op < 1e-12 || len_ip < 1e-12 {
                        continue;
                    }
                    let total_len = len_op + len_ip;
                    if pulley.unilateral && total_len <= pulley.rest_total_length {
                        continue;
                    }
                    let c_val = total_len - pulley.rest_total_length;
                    max_res = max_res.max(c_val.abs());

                    let u = scale(op, 1.0 / len_op);
                    let v = scale(ip_vec, 1.0 / len_ip);
                    let o_norm = if orig_sum > 1e-12 { 1.0 / orig_sum } else { 1.0 };
                    let i_norm = if ins_sum > 1e-12 { 1.0 / ins_sum } else { 1.0 };

                    let mut slot_indices = [0usize; 7];
                    let mut slot_grads = [Point3::default(); 7];
                    let mut slot_count = 0usize;

                    for k in 0..3 {
                        let wo = pulley.origin_weights[k] * o_norm;
                        if wo.abs() > 1e-12 {
                            accumulate_grad_slot(
                                &mut slot_indices,
                                &mut slot_grads,
                                &mut slot_count,
                                pulley.origin_verts[k] as usize,
                                scale(u, wo),
                            );
                        }
                        let wi = pulley.insertion_weights[k] * i_norm;
                        if wi.abs() > 1e-12 {
                            accumulate_grad_slot(
                                &mut slot_indices,
                                &mut slot_grads,
                                &mut slot_count,
                                pulley.insertion_verts[k] as usize,
                                scale(v, wi),
                            );
                        }
                    }
                    accumulate_grad_slot(
                        &mut slot_indices,
                        &mut slot_grads,
                        &mut slot_count,
                        ip,
                        scale(add(u, v), -1.0),
                    );

                    let mut denom = 0.0;
                    for s in 0..slot_count {
                        let idx = slot_indices[s];
                        denom += inv_masses[idx] * dot(slot_grads[s], slot_grads[s]);
                    }
                    let alpha_tilde = pulley.compliance.max(0.0) * inv_dt_sq;
                    if denom + alpha_tilde < 1e-15 {
                        continue;
                    }
                    let dl = (-c_val - alpha_tilde * lambdas[ci]) / (denom + alpha_tilde);
                    lambdas[ci] += dl;
                    for s in 0..slot_count {
                        let idx = slot_indices[s];
                        let w_i = inv_masses[idx];
                        positions[idx] = add(positions[idx], scale(slot_grads[s], w_i * dl));
                    }
                }
            }
        }
    }

    if ground_z.is_finite() {
        for p in positions.iter_mut() {
            if p.z < ground_z {
                p.z = ground_z;
            }
        }
    }

    Ok(PbdReceipt {
        iterations_run: iterations,
        max_residual: max_res,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_constraint_restores_rest_length() {
        let mut pos = [Point3::new(0.0, 0.0, 0.0), Point3::new(2.0, 0.0, 0.0)];
        let mut prev = pos;
        let inv = [1.0, 1.0];
        let cons = [PbdConstraint::Distance {
            a: 0,
            b: 1,
            rest: 1.0,
        }];
        pbd_step(
            &mut pos,
            &mut prev,
            &inv,
            &cons,
            Point3::default(),
            0.0,
            0.016,
            8,
            f64::NAN,
        )
        .unwrap();
        let d = sub(pos[1], pos[0]);
        let len = dot(d, d).sqrt();
        assert!((len - 1.0).abs() < 1e-6, "rest length violated: {len}");
    }

    #[test]
    fn gravity_pulls_particle_to_ground() {
        // dt=0.5, g=−9.8 → Δz = −9.8·0.25 = −2.45 → clamps to z=0.
        let mut pos = [Point3::new(0.0, 0.0, 1.0)];
        let mut prev = pos;
        let inv = [1.0];
        pbd_step(
            &mut pos,
            &mut prev,
            &inv,
            &[],
            Point3::new(0.0, 0.0, -9.8),
            0.0,
            0.5,
            4,
            0.0,
        )
        .unwrap();
        assert!(pos[0].z <= 0.0 + 1e-9, "ground clamp failed: {}", pos[0].z);
    }

    #[test]
    fn volume_constraint_resists_tet_compression() {
        let mut pos = [
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(0.0, 0.0, 0.5),
        ];
        let rest = tet_volume(pos[0], pos[1], pos[2], pos[3]);
        let mut prev = pos;
        // Squash vertex 3 toward the base plane.
        pos[3].z = 0.05;
        prev[3] = pos[3];
        let inv = [1.0; 4];
        let cons = [PbdConstraint::Volume {
            a: 0,
            b: 1,
            c: 2,
            d: 3,
            rest,
        }];
        let rec = pbd_step(
            &mut pos,
            &mut prev,
            &inv,
            &cons,
            Point3::default(),
            1.0,
            0.016,
            20,
            f64::NAN,
        )
        .unwrap();
        let v = tet_volume(pos[0], pos[1], pos[2], pos[3]);
        assert!(
            (v - rest).abs() < rec.max_residual + 1e-6 || (v - rest).abs() < 1e-4,
            "volume not restored: {v} vs {rest}"
        );
        assert!((v - rest).abs() < 1e-3);
    }

    #[test]
    fn xpbd_compliant_geodesic_lra_dihedral_volume_and_zero_heap() {
        // 4-particle bend quad + geodesic chain LRA tether + zero-heap assertion
        let mut pos = [
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
            Point3::new(0.0, -1.0, 0.8),
        ];
        let mut prev = pos;
        let inv = [0.0, 0.0, 1.0, 1.0];

        // Build geodesic LRA on a bent 3-segment strip (0 pinned -> 1 -> 2 -> 3)
        let chain = [
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(1.0, 1.0, 0.0),
            Point3::new(1.0, 1.0, 1.0),
        ];
        let edges = [[0, 1], [1, 2], [2, 3]];
        let mut dist_s = [0.0; 4];
        let mut root_s = [0u32; 4];
        let mut tethers = [XpbdSoftConstraint::Distance {
            a: 0,
            b: 0,
            rest: 0.0,
            compliance: 0.0,
        }; 4];
        let written = build_geodesic_lra_tethers_zero_heap(
            &chain,
            &edges,
            &[0],
            1.0,
            0.0,
            &mut dist_s,
            &mut root_s,
            &mut tethers,
        )
        .unwrap();
        assert_eq!(written, 3);
        // Geodesic distance to vertex 3 is 3.0 (vs Euclidean sqrt(3) ~ 1.732)
        match tethers[2] {
            XpbdSoftConstraint::LraTether {
                anchor,
                particle,
                max_dist,
                ..
            } => {
                assert_eq!(anchor, 0);
                assert_eq!(particle, 3);
                assert!((max_dist - 3.0).abs() < 1e-9);
            }
            _ => panic!("expected LraTether"),
        }

        let cons = [XpbdSoftConstraint::DihedralBending {
            a: 0,
            b: 1,
            c: 2,
            d: 3,
            rest_angle: 0.0,
            compliance: 0.001,
        }];
        let mut lambdas = [0.0; 1];

        super::super::allocation_counter::assert_zero_alloc("solve_xpbd_compliant_step", || {
            for _ in 0..8 {
                let _ = solve_xpbd_compliant_step(
                    &mut pos,
                    &mut prev,
                    &inv,
                    &cons,
                    &mut lambdas,
                    Point3::default(),
                    0.1,
                    1.0 / 60.0,
                    8,
                    f64::NAN,
                )
                .unwrap();
            }
        });

        // Wing vertex d moves toward flattening z -> 0.0 (reducing crease angle toward rest 0.0)
        assert!(pos[3].z < 0.7);
    }

    #[test]
    fn retinacular_pulley_routes_barycentric_tendon_tension_across_anchor() {
        // 0..=2: origin enthesis triangle; 3: bone-fixed retinacular pulley at (0, 1, 0);
        // 4..=6: insertion enthesis triangle (mobile limb).
        let mut pos = [
            Point3::new(-1.0, 0.0, 0.0),
            Point3::new(-1.0, 0.0, 0.2),
            Point3::new(-1.0, 0.0, -0.2),
            Point3::new(0.0, 1.0, 0.0), // pulley anchor above gap
            Point3::new(2.0, 0.0, 0.0), // over-stretched insertion centroid at x=2 (dist sqrt(5) ~ 2.236)
            Point3::new(2.0, 0.0, 0.2),
            Point3::new(2.0, 0.0, -0.2),
        ];
        let mut prev = pos;
        // Origin + pulley pinned; insertion triangle mobile
        let inv = [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let rest_total_length = 2.5;
        let pulley = RetinacularPulleyConstraint {
            origin_verts: [0, 1, 2],
            origin_weights: [0.5, 0.25, 0.25],
            insertion_verts: [4, 5, 6],
            insertion_weights: [0.5, 0.25, 0.25],
            pulley_vertex: 3,
            rest_total_length,
            compliance: 0.0,
            unilateral: true,
        };
        let cons = [XpbdSoftConstraint::RetinacularPulley(pulley)];
        let mut lambdas = [0.0; 1];

        super::super::allocation_counter::assert_zero_alloc("retinacular_pulley_xpbd", || {
            let rec = solve_xpbd_compliant_step(
                &mut pos,
                &mut prev,
                &inv,
                &cons,
                &mut lambdas,
                Point3::default(),
                0.0,
                1.0 / 60.0,
                12,
                f64::NAN,
            )
            .unwrap();
            assert!(rec.max_residual < 1e-3);
        });

        let p_ins_new = Point3::new(
            0.5 * pos[4].x + 0.25 * pos[5].x + 0.25 * pos[6].x,
            0.5 * pos[4].y + 0.25 * pos[5].y + 0.25 * pos[6].y,
            0.5 * pos[4].z + 0.25 * pos[5].z + 0.25 * pos[6].z,
        );
        // Pulley must redirect tension UPWARD toward pulley (0, 1, 0) AND inward (-x)
        assert!(p_ins_new.y > 0.2, "insertion did not deflect toward pulley y=1: {:?}", p_ins_new);
        assert!(p_ins_new.x < 1.8, "insertion did not shorten along tendon path: {:?}", p_ins_new);

        let d_op = dot(sub(pos[0], pos[3]), sub(pos[0], pos[3])).sqrt();
        let d_ip = dot(sub(p_ins_new, pos[3]), sub(p_ins_new, pos[3])).sqrt();
        assert!((d_op + d_ip - rest_total_length).abs() < 1e-3);
    }
}
