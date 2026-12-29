// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Characters, soft bodies, continuum snow/mud, 4D Voronoi fracture, and crowd steering.
//! CPU reference kernels and GPU-mirrored ABI structs paired with `character_hair_cloth_dqs.wgsl`.

use bytemuck::{Pod, Zeroable};

const EPS: f32 = 1.0e-6;
const NORM_SQ_EPS: f32 = 1.0e-12;

#[inline] fn fin(x: f32, fb: f32) -> f32 { if x.is_finite() { x } else { fb } }
#[inline] fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
#[inline] fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
#[inline] fn mul3(a: [f32; 3], s: f32) -> [f32; 3] { [a[0] * s, a[1] * s, a[2] * s] }
#[inline] fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
#[inline] fn len3(a: [f32; 3]) -> f32 { dot3(a, a).max(0.0).sqrt() }
#[inline] fn add4(a: [f32; 4], b: [f32; 4]) -> [f32; 4] { [a[0] + b[0], a[1] + b[1], a[2] + b[2], a[3] + b[3]] }
#[inline] fn mul4(a: [f32; 4], s: f32) -> [f32; 4] { [a[0] * s, a[1] * s, a[2] * s, a[3] * s] }
#[inline] fn q_dot(a: [f32; 4], b: [f32; 4]) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3] }
#[inline] fn q_conj(q: [f32; 4]) -> [f32; 4] { [q[0], -q[1], -q[2], -q[3]] }
#[inline] fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
#[inline] fn norm3_or(a: [f32; 3], fb: [f32; 3]) -> [f32; 3] {
    let ls = dot3(a, a);
    if !ls.is_finite() || ls < NORM_SQ_EPS { fb } else { mul3(a, 1.0 / ls.sqrt()) }
}
#[inline] fn q_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [a[0] * b[0] - a[1] * b[1] - a[2] * b[2] - a[3] * b[3], a[0] * b[1] + a[1] * b[0] + a[2] * b[3] - a[3] * b[2],
     a[0] * b[2] - a[1] * b[3] + a[2] * b[0] + a[3] * b[1], a[0] * b[3] + a[1] * b[2] - a[2] * b[1] + a[3] * b[0]]
}
#[inline] fn q_norm(q: [f32; 4]) -> [f32; 4] {
    let ls = q_dot(q, q);
    if !ls.is_finite() || ls < NORM_SQ_EPS { [1.0, 0.0, 0.0, 0.0] } else { mul4(q, 1.0 / ls.sqrt()) }
}
#[inline] fn q_rot(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let qn = q_norm(q);
    let qv = [qn[1], qn[2], qn[3]];
    let t = mul3(cross3(qv, v), 2.0);
    add3(add3(v, mul3(t, qn[0])), cross3(qv, t))
}

// 1. Dual-Quaternion Skinning (DQS) + Pose-Space Deformation (PSD)

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct DualQuatR4e { pub real: [f32; 4], pub dual: [f32; 4] }

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct PsdDeltaR4e { pub pos_delta: [f32; 3], pub weight: f32, pub nrm_delta: [f32; 3], pub pad0: f32 }

impl DualQuatR4e {
    pub const IDENTITY: Self = Self { real: [1.0, 0.0, 0.0, 0.0], dual: [0.0; 4] };

    pub fn from_rot_trans(rot: [f32; 4], t: [f32; 3]) -> Self {
        let r = q_norm(rot);
        Self { real: r, dual: mul4(q_mul([0.0, t[0], t[1], t[2]], r), 0.5) }
    }

    pub fn normalized(self) -> Self {
        let ls = q_dot(self.real, self.real);
        if !ls.is_finite() || ls < NORM_SQ_EPS { return Self::IDENTITY; }
        let inv = 1.0 / ls.sqrt();
        let (r, ds) = (mul4(self.real, inv), mul4(self.dual, inv));
        let proj = q_dot(r, ds);
        Self { real: r, dual: [ds[0] - r[0] * proj, ds[1] - r[1] * proj, ds[2] - r[2] * proj, ds[3] - r[3] * proj] }
    }

    pub fn transform_point(self, p: [f32; 3]) -> [f32; 3] {
        let nq = self.normalized();
        let (r, d) = (nq.real, nq.dual);
        let t = [2.0 * (d[1] * r[0] - d[0] * r[1] + d[3] * r[2] - d[2] * r[3]),
                 2.0 * (d[2] * r[0] - d[3] * r[1] - d[0] * r[2] + d[1] * r[3]),
                 2.0 * (d[3] * r[0] + d[2] * r[1] - d[1] * r[2] - d[0] * r[3])];
        add3(q_rot(r, p), t)
    }
}

/// Antipodal hemisphere-aligned 4-bone DQS blend matching `ch_dq_blend4`.
pub fn dqs_blend4(qs: [DualQuatR4e; 4], weights: [f32; 4]) -> DualQuatR4e {
    let w = [fin(weights[0], 0.0).max(0.0), fin(weights[1], 0.0).max(0.0),
             fin(weights[2], 0.0).max(0.0), fin(weights[3], 0.0).max(0.0)];
    let w_sum = w[0] + w[1] + w[2] + w[3];
    if w_sum < EPS { return DualQuatR4e::IDENTITY; }
    let anchor = (0..4).find(|&i| w[i] > 0.0).map(|i| qs[i].real).unwrap_or(qs[0].real);
    let (mut r_sum, mut d_sum) = ([0.0f32; 4], [0.0f32; 4]);
    for i in 0..4 {
        let wi = (w[i] / w_sum) * if q_dot(anchor, qs[i].real) < 0.0 { -1.0 } else { 1.0 };
        for k in 0..4 { r_sum[k] += qs[i].real[k] * wi; d_sum[k] += qs[i].dual[k] * wi; }
    }
    DualQuatR4e { real: r_sum, dual: d_sum }.normalized()
}

pub fn dqs_psd_skin_vertex(
    rest_pos: [f32; 3], rest_nrm: [f32; 3], deltas: [PsdDeltaR4e; 2],
    qs: [DualQuatR4e; 4], weights: [f32; 4],
) -> ([f32; 3], [f32; 3]) {
    let (mut p, mut n) = (rest_pos, rest_nrm);
    for d in deltas {
        let w = fin(d.weight, 0.0);
        p = add3(p, mul3(d.pos_delta, w));
        n = add3(n, mul3(d.nrm_delta, w));
    }
    let b = dqs_blend4(qs, weights);
    (b.transform_point(p), norm3_or(q_rot(b.real, norm3_or(n, [0.0, 1.0, 0.0])), [0.0, 1.0, 0.0]))
}

// 2. XPBD Distance + Cosserat Rod Stretch/Bend Constraints

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XpbdParticle { pub pos: [f32; 3], pub inv_mass: f32, pub quat: [f32; 4], pub inv_inertia: f32 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct XpbdDistanceConstraint { pub a: usize, pub b: usize, pub rest_len: f32, pub compliance: f32, pub lambda: f32 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CosseratRodConstraint {
    pub a: usize, pub b: usize, pub rest_len: f32,
    pub stretch_compliance: f32, pub bend_compliance: f32,
    pub rest_darboux: [f32; 3], pub lambda_stretch: f32, pub lambda_bend: f32,
}

/// Exact XPBD scaled compliance `alpha_tilde = compliance / (dt * dt)`.
#[inline]
pub fn xpbd_alpha_tilde(compliance: f32, dt: f32) -> f32 {
    let safe_dt = fin(dt, 0.016).max(EPS);
    fin(compliance, 0.0).max(0.0) / (safe_dt * safe_dt)
}

pub fn xpbd_solve_distance(particles: &mut [XpbdParticle], c: &mut XpbdDistanceConstraint, dt: f32) -> f32 {
    if c.a >= particles.len() || c.b >= particles.len() || c.a == c.b { return 0.0; }
    let (w_a, w_b) = (particles[c.a].inv_mass.max(0.0), particles[c.b].inv_mass.max(0.0));
    let w_sum = w_a + w_b;
    if w_sum <= EPS { return 0.0; }
    let delta = sub3(particles[c.b].pos, particles[c.a].pos);
    let dist = len3(delta);
    let n = if dist > EPS { mul3(delta, 1.0 / dist) } else { [0.0, 1.0, 0.0] };
    let rest = c.rest_len.max(0.0);
    let alpha_tilde = xpbd_alpha_tilde(c.compliance, dt);
    let dl = (-(dist - rest) - alpha_tilde * c.lambda) / (w_sum + alpha_tilde);
    if dl.is_finite() {
        c.lambda += dl;
        particles[c.a].pos = add3(particles[c.a].pos, mul3(n, -w_a * dl));
        particles[c.b].pos = add3(particles[c.b].pos, mul3(n, w_b * dl));
    }
    (len3(sub3(particles[c.b].pos, particles[c.a].pos)) - rest).abs()
}

/// Solves Cosserat rod stretch-shear and Darboux bend/twist constraints via XPBD.
pub fn xpbd_solve_cosserat_stretch_bend(
    particles: &mut [XpbdParticle], c: &mut CosseratRodConstraint, dt: f32,
) -> (f32, f32) {
    if c.a >= particles.len() || c.b >= particles.len() || c.a == c.b { return (0.0, 0.0); }
    let l0 = c.rest_len.max(EPS);
    let inv_l0 = 1.0 / l0;
    let (w_a, w_b) = (particles[c.a].inv_mass.max(0.0), particles[c.b].inv_mass.max(0.0));
    let (i_a, i_b) = (particles[c.a].inv_inertia.max(0.0), particles[c.b].inv_inertia.max(0.0));
    let c_s = sub3(mul3(sub3(particles[c.b].pos, particles[c.a].pos), inv_l0), q_rot(particles[c.a].quat, [0.0, 0.0, 1.0]));
    let s_err = len3(c_s);
    let alpha_s = xpbd_alpha_tilde(c.stretch_compliance, dt);
    let denom_s = (w_a + w_b) * inv_l0 * inv_l0 + alpha_s;
    if s_err > EPS && denom_s > EPS {
        let dir = mul3(c_s, 1.0 / s_err);
        let dl = (-s_err - alpha_s * c.lambda_stretch) / denom_s;
        if dl.is_finite() {
            c.lambda_stretch += dl;
            particles[c.a].pos = add3(particles[c.a].pos, mul3(dir, -w_a * inv_l0 * dl));
            particles[c.b].pos = add3(particles[c.b].pos, mul3(dir, w_b * inv_l0 * dl));
        }
    }
    let darboux = |qa: [f32; 4], qb: [f32; 4]| {
        let qr = q_mul(q_conj(q_norm(qa)), q_norm(qb));
        let sg = if qr[0] < 0.0 { -1.0 } else { 1.0 };
        mul3([qr[1] * sg, qr[2] * sg, qr[3] * sg], 2.0 * inv_l0)
    };
    let c_b = sub3(darboux(particles[c.a].quat, particles[c.b].quat), c.rest_darboux);
    let b_err = len3(c_b);
    let alpha_b = xpbd_alpha_tilde(c.bend_compliance, dt);
    let denom_b = (i_a + i_b) * inv_l0 * inv_l0 + alpha_b;
    if b_err > EPS && denom_b > EPS {
        let dl = (-b_err - alpha_b * c.lambda_bend) / denom_b;
        if dl.is_finite() {
            c.lambda_bend += dl;
            let step = mul3(c_b, (dl / b_err) * 0.5 * inv_l0);
            let dq = [0.0, step[0], step[1], step[2]];
            particles[c.a].quat = q_norm(add4(particles[c.a].quat, mul4(q_mul(particles[c.a].quat, dq), -i_a)));
            particles[c.b].quat = q_norm(add4(particles[c.b].quat, mul4(q_mul(particles[c.b].quat, dq), i_b)));
        }
    }
    let res_s = len3(sub3(mul3(sub3(particles[c.b].pos, particles[c.a].pos), inv_l0), q_rot(particles[c.a].quat, [0.0, 0.0, 1.0])));
    let res_b = len3(sub3(darboux(particles[c.a].quat, particles[c.b].quat), c.rest_darboux));
    (res_s, res_b)
}

// 3. MPM Snow/Mud Continuum Update (Jacobi polar SVD + theta_c/theta_s clamp)

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MpmSnowMudParams {
    pub youngs_modulus_pa: f32, pub poisson_ratio: f32,
    pub theta_c: f32, pub theta_s: f32, pub hardening_coeff: f32, pub mud_saturation: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MpmParticle {
    pub def_grad_e: [[f32; 3]; 3], pub def_grad_p: [[f32; 3]; 3],
    pub j_p: f32, pub hardening_factor: f32, pub singular_values: [f32; 3], pub cauchy_stress: [[f32; 3]; 3],
}

fn mat3_mul(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut o = [[0.0f32; 3]; 3];
    for i in 0..3 { for j in 0..3 { o[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j]; } }
    o
}
fn mat3_t(a: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    [[a[0][0], a[1][0], a[2][0]], [a[0][1], a[1][1], a[2][1]], [a[0][2], a[1][2], a[2][2]]]
}
fn mat3_det(m: [[f32; 3]; 3]) -> f32 {
    m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
        - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
}
fn sym_jacobi_eigen3(mut a: [[f32; 3]; 3]) -> ([f32; 3], [[f32; 3]; 3]) {
    let mut v = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..16 {
        let (p, q) = [(0, 1), (0, 2), (1, 2)].into_iter().max_by(|&(i, j), &(k, l)| a[i][j].abs().total_cmp(&a[k][l].abs())).unwrap_or((0, 1));
        if !a[p][q].is_finite() || a[p][q].abs() < 1.0e-7 { break; }
        let tau = (a[q][q] - a[p][p]) / (2.0 * a[p][q]);
        let t = if tau >= 0.0 { 1.0 / (tau + (1.0 + tau * tau).sqrt()) } else { -1.0 / (-tau + (1.0 + tau * tau).sqrt()) };
        let c = 1.0 / (1.0 + t * t).sqrt();
        let s = t * c;
        let (app, aqq, apq) = (a[p][p], a[q][q], a[p][q]);
        a[p][p] = app - t * apq; a[q][q] = aqq + t * apq; a[p][q] = 0.0; a[q][p] = 0.0;
        for r in 0..3 {
            if r != p && r != q {
                let (arp, arq) = (a[r][p], a[r][q]);
                a[r][p] = c * arp - s * arq; a[p][r] = a[r][p];
                a[r][q] = s * arp + c * arq; a[q][r] = a[r][q];
            }
            let (vrp, vrq) = (v[r][p], v[r][q]);
            v[r][p] = c * vrp - s * vrq; v[r][q] = s * vrp + c * vrq;
        }
    }
    ([a[0][0].max(NORM_SQ_EPS), a[1][1].max(NORM_SQ_EPS), a[2][2].max(NORM_SQ_EPS)], v)
}

/// Updates snow/mud deformation gradients via polar SVD clamping to `[1 - theta_c, 1 + theta_s]`.
pub fn mpm_snow_mud_update_particle(p: &mut MpmParticle, params: &MpmSnowMudParams) {
    let (lo, hi) = (1.0 - fin(params.theta_c, 0.025).clamp(0.0, 0.95), 1.0 + fin(params.theta_s, 0.0075).clamp(0.0, 2.0));
    let (evals, mut v) = sym_jacobi_eigen3(mat3_mul(mat3_t(p.def_grad_e), p.def_grad_e));
    if mat3_det(v) < 0.0 { for r in 0..3 { v[r][2] = -v[r][2]; } }
    let vt = mat3_t(v);
    let recon = |d: [f32; 3]| mat3_mul(mat3_mul(v, [[d[0], 0.0, 0.0], [0.0, d[1], 0.0], [0.0, 0.0, d[2]]]), vt);
    let raw_s = [0, 1, 2].map(|k| if evals[k].is_finite() { evals[k].max(0.0).sqrt() } else { 0.0 });
    let det_f = mat3_det(p.def_grad_e);
    let mut signed_s = raw_s;
    let rot = if det_f.is_finite() && raw_s[0] > EPS && raw_s[1] > EPS && raw_s[2] > EPS {
        let mut u = mat3_mul(mat3_mul(p.def_grad_e, v), [[1.0 / raw_s[0], 0.0, 0.0], [0.0, 1.0 / raw_s[1], 0.0], [0.0, 0.0, 1.0 / raw_s[2]]]);
        if det_f < 0.0 || mat3_det(u) < 0.0 {
            let min_k = (1..3).fold(0usize, |mk, k| if raw_s[k] < raw_s[mk] { k } else { mk });
            signed_s[min_k] = -signed_s[min_k];
            for r in 0..3 { u[r][min_k] = -u[r][min_k]; }
        }
        mat3_mul(u, vt)
    } else { [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] };
    let cl_s = [signed_s[0].clamp(lo, hi), signed_s[1].clamp(lo, hi), signed_s[2].clamp(lo, hi)];
    p.def_grad_e = mat3_mul(rot, recon(cl_s));
    p.def_grad_p = mat3_mul(recon([raw_s[0].max(EPS) / cl_s[0], raw_s[1].max(EPS) / cl_s[1], raw_s[2].max(EPS) / cl_s[2]]), p.def_grad_p);
    p.singular_values = cl_s;
    let j_e = mat3_det(p.def_grad_e).max(EPS);
    let j_p = mat3_det(p.def_grad_p).clamp(0.05, 20.0);
    p.j_p = j_p;
    let mud_soften = 1.0 / (1.0 + 3.0 * fin(params.mud_saturation, 0.0).clamp(0.0, 1.0));
    let harden = (fin(params.hardening_coeff, 10.0) * (1.0 - j_p)).clamp(-4.0, 4.0).exp() * mud_soften;
    p.hardening_factor = harden;
    let (e, nu) = (fin(params.youngs_modulus_pa, 1.4e5).max(1.0), fin(params.poisson_ratio, 0.2).clamp(0.0, 0.48));
    let mu = (e / (2.0 * (1.0 + nu))) * harden;
    let lam = (e * nu / ((1.0 + nu) * (1.0 - 2.0 * nu))) * harden;
    let mut fmr = [[0.0f32; 3]; 3];
    for i in 0..3 { for j in 0..3 { fmr[i][j] = p.def_grad_e[i][j] - rot[i][j]; } }
    let corot = mat3_mul(fmr, mat3_t(p.def_grad_e));
    let vol_term = lam * (j_e - 1.0) * j_e;
    for i in 0..3 { for j in 0..3 {
        p.cauchy_stress[i][j] = fin((2.0 * mu * corot[i][j] + if i == j { vol_term } else { 0.0 }) / j_e, 0.0);
    } }
}

// 4. 4D Voronoi Brittle Fracture Threshold Detector

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoronoiCell4d {
    pub id: u32, pub site: [f32; 4], pub volume: f32,
    pub crack_area: f32, pub stress_energy_density: f32, pub fracture_toughness_gc: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FractureSplitResult {
    pub parent_id: u32, pub neighbor_id: u32, pub plane_point: [f32; 3], pub plane_normal: [f32; 3],
    pub released_energy: f32, pub child_volumes: [f32; 2], pub distance_4d: f32,
}

/// Splits cell along nearest 4D Voronoi bisector plane when stress energy exceeds `G_c * crack_area`.
pub fn voronoi_4d_brittle_fracture_check(cell: &VoronoiCell4d, neighbors: &[VoronoiCell4d]) -> Option<FractureSplitResult> {
    let energy = fin(cell.stress_energy_density, 0.0).max(0.0) * fin(cell.volume, 0.0).max(0.0);
    let threshold = fin(cell.fracture_toughness_gc, 0.0).max(0.0) * fin(cell.crack_area, 0.0).max(EPS);
    if energy <= threshold || neighbors.is_empty() { return None; }
    let mut best: Option<(&VoronoiCell4d, f32)> = None;
    for nb in neighbors {
        if nb.id == cell.id { continue; }
        let d2: f32 = (0..4).map(|k| { let d = nb.site[k] - cell.site[k]; d * d }).sum();
        if d2.is_finite() && d2 > NORM_SQ_EPS && best.map_or(true, |(_, bd)| d2 < bd) { best = Some((nb, d2)); }
    }
    let (nb, d2) = best?;
    let mid = [0.5 * (cell.site[0] + nb.site[0]), 0.5 * (cell.site[1] + nb.site[1]), 0.5 * (cell.site[2] + nb.site[2])];
    let half_v = 0.5 * cell.volume.max(0.0);
    Some(FractureSplitResult {
        parent_id: cell.id, neighbor_id: nb.id, plane_point: mid,
        plane_normal: norm3_or([nb.site[0] - cell.site[0], nb.site[1] - cell.site[1], nb.site[2] - cell.site[2]], [0.0, 1.0, 0.0]),
        released_energy: energy - threshold, child_volumes: [half_v, half_v], distance_4d: d2.sqrt(),
    })
}

// 5. GPU Boids & Continuum Crowd Flow Field

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct BoidAgentGpu { pub pos: [f32; 3], pub pad0: f32, pub vel: [f32; 3], pub pad1: f32 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoidParams {
    pub separation_radius: f32, pub neighbor_radius: f32,
    pub w_separation: f32, pub w_alignment: f32, pub w_cohesion: f32, pub w_flow_field: f32,
    pub min_speed: f32, pub max_speed: f32, pub max_accel: f32,
}

pub struct CrowdFlowField {
    pub width: usize, pub height: usize, pub origin_xz: [f32; 2], pub cell_size: f32, pub vectors: Vec<[f32; 2]>,
}

impl CrowdFlowField {
    pub fn sample_bilinear(&self, pos: [f32; 3]) -> [f32; 3] {
        if self.width == 0 || self.height == 0 || self.vectors.len() < self.width * self.height || self.cell_size <= EPS {
            return [0.0; 3];
        }
        let gx = ((fin(pos[0], 0.0) - self.origin_xz[0]) / self.cell_size).clamp(0.0, (self.width - 1) as f32);
        let gz = ((fin(pos[2], 0.0) - self.origin_xz[1]) / self.cell_size).clamp(0.0, (self.height - 1) as f32);
        let (x0, z0) = (gx.floor() as usize, gz.floor() as usize);
        let (x1, z1) = ((x0 + 1).min(self.width - 1), (z0 + 1).min(self.height - 1));
        let (fx, fz) = (gx - x0 as f32, gz - z0 as f32);
        let g = |x: usize, z: usize| self.vectors[z * self.width + x];
        let (v00, v10, v01, v11) = (g(x0, z0), g(x1, z0), g(x0, z1), g(x1, z1));
        let b = |k: usize| v00[k] * (1.0 - fx) * (1.0 - fz) + v10[k] * fx * (1.0 - fz) + v01[k] * (1.0 - fx) * fz + v11[k] * fx * fz;
        [fin(b(0), 0.0), 0.0, fin(b(1), 0.0)]
    }
}

/// Steering step: separation + alignment + cohesion + goal flow-field, speed-clamped and NaN-safe.
pub fn boid_step_cpu(idx: usize, agents: &[BoidAgentGpu], flow: Option<&CrowdFlowField>, params: &BoidParams, dt: f32) -> BoidAgentGpu {
    let me = agents[idx];
    let safe_dt = fin(dt, 0.016).clamp(0.0, 0.25);
    let (mut sep, mut align, mut coh) = ([0.0f32; 3], [0.0f32; 3], [0.0f32; 3]);
    let (mut n_sep, mut n_nb) = (0u32, 0u32);
    let (sep_r2, nb_r2) = (params.separation_radius.max(EPS).powi(2), params.neighbor_radius.max(EPS).powi(2));
    for (j, other) in agents.iter().enumerate() {
        if j == idx { continue; }
        let d = sub3(other.pos, me.pos);
        let d2 = dot3(d, d);
        if !d2.is_finite() || d2 <= NORM_SQ_EPS { continue; }
        if d2 < sep_r2 { sep = add3(sep, mul3(d, -1.0 / d2)); n_sep += 1; }
        if d2 < nb_r2 { align = add3(align, other.vel); coh = add3(coh, other.pos); n_nb += 1; }
    }
    let mut accel = [0.0f32; 3];
    if n_sep > 0 { accel = add3(accel, mul3(sep, params.w_separation / n_sep as f32)); }
    if n_nb > 0 {
        let inv = 1.0 / n_nb as f32;
        accel = add3(accel, mul3(sub3(mul3(align, inv), me.vel), params.w_alignment));
        accel = add3(accel, mul3(sub3(mul3(coh, inv), me.pos), params.w_cohesion));
    }
    if let Some(f) = flow { accel = add3(accel, mul3(f.sample_bilinear(me.pos), params.w_flow_field)); }
    let a_len = len3(accel);
    if a_len > params.max_accel.max(0.0) && a_len > EPS { accel = mul3(accel, params.max_accel.max(0.0) / a_len); }
    let mut vel = add3(me.vel, mul3(accel, safe_dt));
    let v_len = len3(vel);
    let (v_min, v_max) = (params.min_speed.max(0.0), params.max_speed.max(params.min_speed.max(0.0)));
    if v_len > v_max && v_len > EPS { vel = mul3(vel, v_max / v_len); }
    else if v_len < v_min && v_len > EPS { vel = mul3(vel, v_min / v_len); }
    let pos = add3(me.pos, mul3(vel, safe_dt));
    BoidAgentGpu {
        pos: [
            fin(pos[0], fin(me.pos[0], 0.0)),
            fin(pos[1], fin(me.pos[1], 0.0)),
            fin(pos[2], fin(me.pos[2], 0.0)),
        ], pad0: 0.0,
        vel: [fin(vel[0], 0.0), fin(vel[1], 0.0), fin(vel[2], 0.0)], pad1: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dqs_antipodal_blend_prevents_candy_wrapper_and_stays_unit() {
        let q0 = DualQuatR4e::from_rot_trans([1.0, 0.0, 0.0, 0.0], [0.0; 3]);
        let q1_pos = DualQuatR4e::from_rot_trans([0.6_f32.cos(), 0.0, 0.6_f32.sin(), 0.0], [0.0, 1.0, 0.0]);
        let q1_neg = DualQuatR4e { real: mul4(q1_pos.real, -1.0), dual: mul4(q1_pos.dual, -1.0) };
        let b_pos = dqs_blend4([q0, q1_pos, q0, q0], [0.5, 0.5, 0.0, 0.0]);
        let b_neg = dqs_blend4([q0, q1_neg, q0, q0], [0.5, 0.5, 0.0, 0.0]);
        assert!((q_dot(b_pos.real, b_pos.real) - 1.0).abs() < 1.0e-5 && q_dot(b_pos.real, b_neg.real) > 0.9999);
        let d = PsdDeltaR4e { pos_delta: [0.1, 0.0, 0.0], weight: 1.0, nrm_delta: [0.0; 3], pad0: 0.0 };
        let (o1, n1) = dqs_psd_skin_vertex([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [d, d], [q0, q1_neg, q0, q0], [0.5, 0.5, 0.0, 0.0]);
        assert!(o1.iter().all(|v| v.is_finite()) && (len3(sub3(o1, [0.0, 0.5, 0.0])) - 1.2).abs() < 1.0e-4);
        assert!((len3(n1) - 1.0).abs() < 1.0e-5);
    }

    #[test]
    fn xpbd_distance_and_cosserat_rod_converge() {
        let mut pts = [
            XpbdParticle { pos: [0.0; 3], inv_mass: 0.0, quat: [1.0, 0.0, 0.0, 0.0], inv_inertia: 0.0 },
            XpbdParticle { pos: [0.0, 0.0, 2.0], inv_mass: 1.0, quat: q_norm([0.92, 0.39, 0.0, 0.0]), inv_inertia: 1.0 },
        ];
        let mut dc = XpbdDistanceConstraint { a: 0, b: 1, rest_len: 1.0, compliance: 0.0, lambda: 0.0 };
        for _ in 0..8 { xpbd_solve_distance(&mut pts, &mut dc, 1.0 / 60.0); }
        assert!((len3(sub3(pts[1].pos, pts[0].pos)) - 1.0).abs() < 1.0e-4 && (xpbd_alpha_tilde(0.01, 0.1) - 1.0).abs() < 1.0e-5);
        let mut rc = CosseratRodConstraint { a: 0, b: 1, rest_len: 1.0, stretch_compliance: 0.0, bend_compliance: 0.0, rest_darboux: [0.0; 3], lambda_stretch: 0.0, lambda_bend: 0.0 };
        pts[1].pos = [0.2, 0.0, 1.4];
        let mut errs = (1.0, 1.0);
        for _ in 0..12 { errs = xpbd_solve_cosserat_stretch_bend(&mut pts, &mut rc, 1.0 / 60.0); }
        assert!(errs.0 < 1.0e-3 && errs.1 < 0.02);
    }

    #[test]
    fn mpm_snow_hardening_clamps_theta_c_and_theta_s() {
        let params = MpmSnowMudParams { youngs_modulus_pa: 1.4e5, poisson_ratio: 0.2, theta_c: 0.025, theta_s: 0.0075, hardening_coeff: 10.0, mud_saturation: 0.0 };
        let mut p = MpmParticle {
            def_grad_e: [[0.8, 0.0, 0.0], [0.0, 1.2, 0.0], [0.0, 0.0, 1.0]],
            def_grad_p: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            j_p: 1.0, hardening_factor: 1.0, singular_values: [1.0; 3], cauchy_stress: [[0.0; 3]; 3],
        };
        mpm_snow_mud_update_particle(&mut p, &params);
        for &s in &p.singular_values { assert!(s >= 0.9749 && s <= 1.0076, "s={s}"); }
        assert!(p.hardening_factor > 1.0 && p.cauchy_stress[0][0].is_finite());
        let mut mud = MpmParticle { def_grad_e: [[0.8, 0.0, 0.0], [0.0, 1.2, 0.0], [0.0, 0.0, 1.0]], def_grad_p: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], j_p: 1.0, hardening_factor: 1.0, singular_values: [1.0; 3], cauchy_stress: [[0.0; 3]; 3] };
        mpm_snow_mud_update_particle(&mut mud, &MpmSnowMudParams { mud_saturation: 1.0, ..params });
        assert!(mud.hardening_factor < p.hardening_factor);
    }

    #[test]
    fn mpm_inverted_and_collapsed_svd_stays_proper_and_finite() {
        let params = MpmSnowMudParams { youngs_modulus_pa: 1.4e5, poisson_ratio: 0.2, theta_c: 0.025, theta_s: 0.0075, hardening_coeff: 10.0, mud_saturation: 0.0 };
        let id = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let mut inv = MpmParticle { def_grad_e: [[-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], def_grad_p: id, j_p: 1.0, hardening_factor: 1.0, singular_values: [1.0; 3], cauchy_stress: [[0.0; 3]; 3] };
        mpm_snow_mud_update_particle(&mut inv, &params);
        assert!(mat3_det(inv.def_grad_e) > 0.0 && inv.singular_values[0] <= 0.9751 && inv.cauchy_stress.iter().flatten().all(|v| v.is_finite()));
        let mut col = MpmParticle { def_grad_e: [[0.0; 3]; 3], def_grad_p: id, j_p: 1.0, hardening_factor: 1.0, singular_values: [1.0; 3], cauchy_stress: [[0.0; 3]; 3] };
        mpm_snow_mud_update_particle(&mut col, &params);
        assert!(mat3_det(col.def_grad_e) > 0.0 && col.cauchy_stress.iter().flatten().all(|v| v.is_finite()));
    }

    #[test]
    fn voronoi_4d_fracture_respects_gc_threshold() {
        let nb = VoronoiCell4d { id: 2, site: [2.0, 0.0, 0.0, 0.2], volume: 1.0, crack_area: 1.0, stress_energy_density: 0.0, fracture_toughness_gc: 10.0 };
        let safe = VoronoiCell4d { id: 1, site: [0.0; 4], volume: 2.0, crack_area: 1.0, stress_energy_density: 4.0, fracture_toughness_gc: 10.0 };
        assert!(voronoi_4d_brittle_fracture_check(&safe, &[nb]).is_none());
        let res = voronoi_4d_brittle_fracture_check(&VoronoiCell4d { stress_energy_density: 12.0, ..safe }, &[nb]).expect("split");
        assert_eq!(res.neighbor_id, 2);
        assert!((res.released_energy - 14.0).abs() < 1.0e-5 && (res.plane_normal[0] - 1.0).abs() < 1.0e-5 && res.distance_4d > 2.0);
    }

    #[test]
    fn boids_cohesion_separation_flow_and_speed_clamp() {
        let params = BoidParams { separation_radius: 1.0, neighbor_radius: 8.0, w_separation: 4.0, w_alignment: 1.0, w_cohesion: 1.0, w_flow_field: 2.0, min_speed: 0.5, max_speed: 3.0, max_accel: 10.0 };
        let flow = CrowdFlowField { width: 2, height: 2, origin_xz: [0.0; 2], cell_size: 4.0, vectors: vec![[1.0, 0.0]; 4] };
        let agents = [
            BoidAgentGpu { pos: [0.0; 3], pad0: 0.0, vel: [2.0, 0.0, 0.0], pad1: 0.0 },
            BoidAgentGpu { pos: [0.4, 0.0, 0.0], pad0: 0.0, vel: [1.0, 0.0, 0.0], pad1: 0.0 },
            BoidAgentGpu { pos: [5.0, 0.0, 0.0], pad0: 0.0, vel: [1.0, 0.0, 0.0], pad1: 0.0 },
        ];
        let next = boid_step_cpu(0, &agents, Some(&flow), &params, 0.1);
        assert!(next.pos.iter().all(|v| v.is_finite()) && len3(next.vel) <= params.max_speed + 1.0e-5);
        let far_cohesion = boid_step_cpu(0, &[agents[0], agents[2]], None, &params, 0.1);
        assert!(far_cohesion.vel[0] >= 1.9 && next.vel[0] < far_cohesion.vel[0]);
        let nan_agent = BoidAgentGpu { pos: [f32::NAN, 0.0, 0.0], pad0: 0.0, vel: [f32::NAN, 0.0, 0.0], pad1: 0.0 };
        assert!(boid_step_cpu(0, &[nan_agent], Some(&flow), &params, f32::NAN).pos.iter().all(|v| v.is_finite()));
    }
}
