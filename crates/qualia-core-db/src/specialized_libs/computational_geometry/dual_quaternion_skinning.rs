//! P21.7 — Dual-quaternion skinning (DQS) for skeletal articulation
//! (Kavan, Collins, Žára & O'Sullivan 2007).
//!
//! A unit dual quaternion `q̂ = q_r + ε q_d` encodes rigid rotation +
//! translation. Blending `q̂`s and transforming points avoids the
//! "candy-wrapper" volume collapse of linear blend skinning (LBS) under
//! twist — volume and bone length are preserved.
//!
//! All kernels are Tier-1 `HotZeroHeap`.

use super::math_geometry::Quaternion;
use super::primitives::Point3;

/// Unit dual quaternion: `re` is the rotation quaternion, `du` carries the
/// translation (`du = ½ · t · re`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DualQuaternion {
    pub re: Quaternion,
    pub du: Quaternion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DualQuaternionError {
    NonUnit,
    DimensionMismatch,
}

#[inline]
fn q_mul(a: Quaternion, b: Quaternion) -> Quaternion {
    Quaternion {
        w: a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
        x: a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
        y: a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
        z: a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
    }
}
#[inline]
fn q_add(a: Quaternion, b: Quaternion) -> Quaternion {
    Quaternion {
        w: a.w + b.w,
        x: a.x + b.x,
        y: a.y + b.y,
        z: a.z + b.z,
    }
}
#[inline]
fn q_scale(a: Quaternion, s: f64) -> Quaternion {
    Quaternion {
        w: a.w * s,
        x: a.x * s,
        y: a.y * s,
        z: a.z * s,
    }
}
#[inline]
fn q_conj(a: Quaternion) -> Quaternion {
    Quaternion {
        w: a.w,
        x: -a.x,
        y: -a.y,
        z: -a.z,
    }
}
#[inline]
fn q_dot(a: Quaternion, b: Quaternion) -> f64 {
    a.w * b.w + a.x * b.x + a.y * b.y + a.z * b.z
}
#[inline]
fn q_norm(a: Quaternion) -> f64 {
    q_dot(a, a).sqrt()
}

impl DualQuaternion {
    /// Identity rigid transform.
    pub const IDENTITY: Self = Self {
        re: Quaternion {
            w: 1.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        du: Quaternion {
            w: 0.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
    };

    /// Build a unit dual quaternion from rotation `q` and translation `t`.
    pub fn from_rotation_translation(q: Quaternion, t: Point3) -> Self {
        let qt = Quaternion {
            w: 0.0,
            x: t.x,
            y: t.y,
            z: t.z,
        };
        Self {
            re: q,
            du: q_scale(q_mul(qt, q), 0.5),
        }
    }

    /// `q̂₁ ⊗ q̂₂` — rigid-transform composition.
    pub fn mul(self, o: DualQuaternion) -> Self {
        Self {
            re: q_mul(self.re, o.re),
            du: q_add(q_mul(self.re, o.du), q_mul(self.du, o.re)),
        }
    }

    /// Normalize to a unit dual quaternion (`|re| = 1`, `re · du = 0`).
    pub fn normalized(self) -> Result<Self, DualQuaternionError> {
        let n = q_norm(self.re);
        if !(n > 1e-12) {
            return Err(DualQuaternionError::NonUnit);
        }
        let inv_n = 1.0 / n;
        let re = q_scale(self.re, inv_n);
        let du_scaled = q_scale(self.du, inv_n);
        let proj = q_dot(re, du_scaled);
        let du = q_add(du_scaled, q_scale(re, -proj));
        Ok(Self { re, du })
    }

    /// ScLERP — exact Screw Linear Interpolation `q0 * (q0* * q1)^t` using
    /// Plücker screw parameters `(theta, d, l, m)`, with smooth Taylor fallback
    /// as `theta -> 0` and shortest-arc sign alignment.
    pub fn sclerp(a: Self, b: Self, t: f64) -> Self {
        let a_unit = a.normalized().unwrap_or(Self::IDENTITY);
        let mut b_unit = b.normalized().unwrap_or(Self::IDENTITY);

        if q_dot(a_unit.re, b_unit.re) < 0.0 {
            b_unit.re = q_scale(b_unit.re, -1.0);
            b_unit.du = q_scale(b_unit.du, -1.0);
        }

        let a_inv = Self {
            re: q_conj(a_unit.re),
            du: q_conj(a_unit.du),
        };
        let mut delta = a_inv.mul(b_unit).normalized().unwrap_or(Self::IDENTITY);
        if delta.re.w < 0.0 {
            delta.re = q_scale(delta.re, -1.0);
            delta.du = q_scale(delta.du, -1.0);
        }
        let rd = q_dot(delta.re, delta.du);
        delta.du = q_add(delta.du, q_scale(delta.re, -rd));

        let sin_half =
            (delta.re.x * delta.re.x + delta.re.y * delta.re.y + delta.re.z * delta.re.z).sqrt();
        let half_theta = sin_half.atan2(delta.re.w);

        let delta_t = if sin_half < 1e-4 {
            let h2 = half_theta * half_theta;
            let t2 = t * t;
            let one_minus_t2 = 1.0 - t2;
            let alpha = t
                * (1.0
                    + (one_minus_t2 / 6.0) * h2
                    + (one_minus_t2 * (7.0 - 3.0 * t2) / 360.0) * h2 * h2);
            let beta = (t * one_minus_t2 / 3.0) * (1.0 + ((4.0 - t2) / 10.0) * h2);
            let cos_th = (t * half_theta).cos();

            Self {
                re: Quaternion {
                    w: cos_th,
                    x: alpha * delta.re.x,
                    y: alpha * delta.re.y,
                    z: alpha * delta.re.z,
                },
                du: Quaternion {
                    w: t * alpha * delta.du.w,
                    x: alpha * delta.du.x - beta * delta.du.w * delta.re.x,
                    y: alpha * delta.du.y - beta * delta.du.w * delta.re.y,
                    z: alpha * delta.du.z - beta * delta.du.w * delta.re.z,
                },
            }
        } else {
            let inv_sin = 1.0 / sin_half;
            let theta = 2.0 * half_theta;
            let l = [
                delta.re.x * inv_sin,
                delta.re.y * inv_sin,
                delta.re.z * inv_sin,
            ];
            let d = -2.0 * delta.du.w * inv_sin;
            let half_d_cos = 0.5 * d * delta.re.w;
            let m = [
                (delta.du.x - half_d_cos * l[0]) * inv_sin,
                (delta.du.y - half_d_cos * l[1]) * inv_sin,
                (delta.du.z - half_d_cos * l[2]) * inv_sin,
            ];

            let half_t_theta = 0.5 * t * theta;
            let cos_th = half_t_theta.cos();
            let sin_th = half_t_theta.sin();
            let half_td = 0.5 * t * d;

            Self {
                re: Quaternion {
                    w: cos_th,
                    x: sin_th * l[0],
                    y: sin_th * l[1],
                    z: sin_th * l[2],
                },
                du: Quaternion {
                    w: -half_td * sin_th,
                    x: sin_th * m[0] + half_td * cos_th * l[0],
                    y: sin_th * m[1] + half_td * cos_th * l[1],
                    z: sin_th * m[2] + half_td * cos_th * l[2],
                },
            }
        };

        a_unit.mul(delta_t).normalized().unwrap_or(Self::IDENTITY)
    }

    /// Transform point `p` by this unit dual quaternion.
    pub fn transform_point(self, p: Point3) -> Point3 {
        let dq = self.normalized().unwrap_or(self);
        // rotation: p' = re · p · conj(re); translation from 2·du·conj(re).
        let qp = Quaternion {
            w: 0.0,
            x: p.x,
            y: p.y,
            z: p.z,
        };
        let pr = q_mul(q_mul(dq.re, qp), q_conj(dq.re));
        let tq = q_mul(dq.du, q_conj(dq.re));
        Point3::new(pr.x + 2.0 * tq.x, pr.y + 2.0 * tq.y, pr.z + 2.0 * tq.z)
    }
}

/// Linear blend + normalize of dual quaternions (the standard DQS blend):
/// `q̂ = Σ w_i q̂_i / |Σ w_i q̂_i|` with antipodal sign alignment to `q̂_0`.
///
/// Tier-1 `HotZeroHeap`.
pub fn dqs_blend(
    bones: &[DualQuaternion],
    weights: &[f64],
) -> Result<DualQuaternion, DualQuaternionError> {
    if bones.is_empty() || bones.len() != weights.len() {
        return Err(DualQuaternionError::DimensionMismatch);
    }
    let mut acc = DualQuaternion {
        re: Quaternion {
            w: 0.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
        du: Quaternion {
            w: 0.0,
            x: 0.0,
            y: 0.0,
            z: 0.0,
        },
    };
    let anchor = bones[0].re;
    for (dq, &w) in bones.iter().zip(weights) {
        let s = if q_dot(anchor, dq.re) < 0.0 { -w } else { w };
        acc.re = q_add(acc.re, q_scale(dq.re, s));
        acc.du = q_add(acc.du, q_scale(dq.du, s));
    }
    acc.normalized()
}

/// Skin `point` with weighted `bones` — returns the deformed position.
///
/// Tier-1 `HotZeroHeap`.
pub fn dqs_skin_vertex(
    point: Point3,
    bones: &[DualQuaternion],
    weights: &[f64],
) -> Result<Point3, DualQuaternionError> {
    Ok(dqs_blend(bones, weights)?.transform_point(point))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specialized_libs::computational_geometry::math_geometry::quaternion_normalize;

    fn rot_x(deg: f64) -> Quaternion {
        let h = deg.to_radians() * 0.5;
        quaternion_normalize(Quaternion {
            w: h.cos(),
            x: h.sin(),
            y: 0.0,
            z: 0.0,
        })
    }

    #[test]
    fn rigid_transform_preserves_distances() {
        let bone =
            DualQuaternion::from_rotation_translation(rot_x(90.0), Point3::new(1.0, 2.0, 3.0));
        let a = Point3::new(0.0, 0.0, 0.0);
        let b = Point3::new(0.0, 1.0, 0.0);
        let pa = bone.transform_point(a);
        let pb = bone.transform_point(b);
        let d = ((pa.x - pb.x).powi(2) + (pa.y - pb.y).powi(2) + (pa.z - pb.z).powi(2)).sqrt();
        assert!(
            (d - 1.0).abs() < 1e-9,
            "rigid transform broke distance: {d}"
        );
        assert!((pa.x - 1.0).abs() < 1e-9 && (pa.y - 2.0).abs() < 1e-9);
    }

    #[test]
    fn dqs_preserves_volume_under_twist() {
        // Classic candy-wrapper: 50/50 blend of identity and 180° twist.
        let identity = DualQuaternion::IDENTITY;
        let twist = DualQuaternion::from_rotation_translation(rot_x(180.0), Point3::default());
        let p = Point3::new(0.0, 1.0, 0.0);
        let out = dqs_skin_vertex(p, &[identity, twist], &[0.5, 0.5]).unwrap();
        // DQS rotates by ~90° — point keeps unit length; LBS would collapse
        // to ~0.
        let len = (out.x * out.x + out.y * out.y + out.z * out.z).sqrt();
        assert!((len - 1.0).abs() < 1e-6, "DQS lost volume: |p'|={len}");
    }

    #[test]
    fn sclerp_constant_angular_linear_velocity_and_unit_norm_under_120_deg_screw() {
        // 120 deg rotation around normalized axis (1, 2, 2)/3 + non-collinear translation.
        let axis = [1.0 / 3.0, 2.0 / 3.0, 2.0 / 3.0];
        let angle = 120.0_f64.to_radians();
        let half = 0.5 * angle;
        let q1_rot = quaternion_normalize(Quaternion {
            w: half.cos(),
            x: half.sin() * axis[0],
            y: half.sin() * axis[1],
            z: half.sin() * axis[2],
        });
        let q0 = DualQuaternion::from_rotation_translation(rot_x(20.0), Point3::new(1.0, -2.0, 0.5));
        let q1 = DualQuaternion::from_rotation_translation(
            q_mul(q1_rot, rot_x(20.0)),
            Point3::new(4.0, 2.5, -1.5),
        );

        let ts = [0.0, 0.25, 0.5, 0.75, 1.0];
        let mut samples = [DualQuaternion::IDENTITY; 5];
        for (i, &t) in ts.iter().enumerate() {
            let s = DualQuaternion::sclerp(q0, q1, t);
            let re_norm = q_norm(s.re);
            let rd_dot = q_dot(s.re, s.du);
            assert!(
                (re_norm - 1.0).abs() < 1e-11,
                "t={t} broke unit norm: {re_norm}"
            );
            assert!(
                rd_dot.abs() < 1e-11,
                "t={t} broke dual orthogonality: {rd_dot}"
            );
            samples[i] = s;
        }

        // Rigid preservation across samples.
        let p_a = Point3::new(0.5, -1.0, 2.0);
        let p_b = Point3::new(-1.5, 2.0, 0.5);
        let base_dist =
            ((p_a.x - p_b.x).powi(2) + (p_a.y - p_b.y).powi(2) + (p_a.z - p_b.z).powi(2)).sqrt();
        for (i, s) in samples.iter().enumerate() {
            let ta = s.transform_point(p_a);
            let tb = s.transform_point(p_b);
            let d = ((ta.x - tb.x).powi(2) + (ta.y - tb.y).powi(2) + (ta.z - tb.z).powi(2)).sqrt();
            assert!((d - base_dist).abs() < 1e-9, "sample {i} broke rigidity");
        }

        // Constant step screw (identical angular + axial/chord displacement per dt = 0.25).
        let mut step_angles = [0.0_f64; 4];
        let mut step_trans_norms = [0.0_f64; 4];
        for i in 0..4 {
            let inv = DualQuaternion {
                re: q_conj(samples[i].re),
                du: q_conj(samples[i].du),
            };
            let mut step = inv.mul(samples[i + 1]);
            if step.re.w < 0.0 {
                step.re = q_scale(step.re, -1.0);
                step.du = q_scale(step.du, -1.0);
            }
            let sin_h = (step.re.x * step.re.x + step.re.y * step.re.y + step.re.z * step.re.z)
                .sqrt();
            step_angles[i] = 2.0 * sin_h.atan2(step.re.w);
            let t_step = q_mul(step.du, q_conj(step.re));
            step_trans_norms[i] =
                2.0 * (t_step.x * t_step.x + t_step.y * t_step.y + t_step.z * t_step.z).sqrt();
        }
        let expected_step_angle = angle * 0.25;
        for i in 0..4 {
            assert!(
                (step_angles[i] - expected_step_angle).abs() < 1e-9,
                "step {i} angular velocity non-uniform: {} vs {expected_step_angle}",
                step_angles[i]
            );
            assert!(
                (step_trans_norms[i] - step_trans_norms[0]).abs() < 1e-9,
                "step {i} linear step non-uniform: {} vs {}",
                step_trans_norms[i],
                step_trans_norms[0]
            );
        }

        // Shortest-arc sign alignment: negating q1 yields identical rigid transform.
        let neg_q1 = DualQuaternion {
            re: q_scale(q1.re, -1.0),
            du: q_scale(q1.du, -1.0),
        };
        let mid_pos = DualQuaternion::sclerp(q0, q1, 0.5).transform_point(p_a);
        let mid_neg = DualQuaternion::sclerp(q0, neg_q1, 0.5).transform_point(p_a);
        assert!((mid_pos.x - mid_neg.x).abs() < 1e-9);
        assert!((mid_pos.y - mid_neg.y).abs() < 1e-9);
        assert!((mid_pos.z - mid_neg.z).abs() < 1e-9);
    }

    #[test]
    fn sclerp_taylor_fallback_handles_zero_and_tiny_angles() {
        let a = DualQuaternion::IDENTITY;
        let pure_t = DualQuaternion::from_rotation_translation(
            Quaternion {
                w: 1.0,
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            Point3::new(4.0, -8.0, 12.0),
        );
        let mid = DualQuaternion::sclerp(a, pure_t, 0.25);
        let origin = mid.transform_point(Point3::new(0.0, 0.0, 0.0));
        assert!((origin.x - 1.0).abs() < 1e-12);
        assert!((origin.y + 2.0).abs() < 1e-12);
        assert!((origin.z - 3.0).abs() < 1e-12);

        let tiny = DualQuaternion::from_rotation_translation(
            rot_x(1e-6),
            Point3::new(2.0, 4.0, -6.0),
        );
        let tiny_mid = DualQuaternion::sclerp(a, tiny, 0.5);
        assert!((q_norm(tiny_mid.re) - 1.0).abs() < 1e-12);
        assert!(q_dot(tiny_mid.re, tiny_mid.du).abs() < 1e-12);
        let p_tiny = tiny_mid.transform_point(Point3::new(0.0, 0.0, 0.0));
        assert!((p_tiny.x - 1.0).abs() < 1e-6);
        assert!((p_tiny.y - 2.0).abs() < 1e-6);
        assert!((p_tiny.z + 3.0).abs() < 1e-6);
    }
}
