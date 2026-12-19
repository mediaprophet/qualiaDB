//! Lossless glTF 2.0 animation clip evaluator (`Step` / `Linear` / `CubicSpline`),
//! topological node hierarchy world-motor resolver, and independent `f64` reference
//! PGA dual-quaternion + morph evaluator (`WP-SOTA-11`).

use super::glb_scene::{GlbAnimationChannel, GlbChannelProperty, GlbSceneAsset};
use super::glb_skins_anims::GlbInterpolation;
use crate::render::skeletal::{skin_morph_vertex_reference_f64, Motor};

/// Evaluated pose of a `GlbSceneAsset` at a timestamp `time_s`.
#[derive(Debug, Clone)]
pub struct GlbEvaluatedPose {
    pub node_world_motors: Vec<Motor>,
    pub skin_motors: Vec<Motor>,
    pub morph_weights: Vec<f32>,
}

/// Evaluates `clip_index` (or rest pose if `None`) at `time_s`, resolving the full node hierarchy
/// and outputting exact PGA dual-quaternion skinning motors (`M_world[j] * M_inv_bind[j]`) and
/// morph target weights ready for direct GPU upload.
pub fn evaluate_glb_scene_pose(
    asset: &GlbSceneAsset,
    clip_index: Option<usize>,
    time_s: f32,
) -> GlbEvaluatedPose {
    let mut translations: Vec<[f64; 3]> = asset.nodes.iter().map(|n| n.translation).collect();
    let mut rotations: Vec<[f64; 4]> = asset.nodes.iter().map(|n| n.rotation).collect();
    let mut morph_weights = asset.default_morph_weights.clone();

    if let Some(clip) = clip_index.and_then(|i| asset.animations.get(i)) {
        let t = if clip.duration > 0.0 && time_s.is_finite() {
            time_s.clamp(0.0, clip.duration)
        } else {
            0.0
        };
        for ch in &clip.channels {
            if ch.target_node >= asset.nodes.len() || ch.times.is_empty() {
                continue;
            }
            match ch.property {
                GlbChannelProperty::Translation => {
                    let v = sample_channel_vec::<3>(ch, t);
                    translations[ch.target_node] = [v[0] as f64, v[1] as f64, v[2] as f64];
                }
                GlbChannelProperty::Rotation => {
                    rotations[ch.target_node] = sample_channel_quat(ch, t);
                }
                GlbChannelProperty::Scale => {}
                GlbChannelProperty::Weights => {
                    let k = asset.morph_targets.len().max(1);
                    let sampled = sample_channel_weights(ch, t, k);
                    if morph_weights.len() < sampled.len() {
                        morph_weights.resize(sampled.len(), 0.0);
                    }
                    for (dst, src) in morph_weights.iter_mut().zip(sampled) {
                        *dst = src;
                    }
                }
            }
        }
    }

    let local_motors: Vec<Motor> = translations
        .iter()
        .zip(&rotations)
        .map(|(&t, &r)| Motor::from_rotation_translation(r, t))
        .collect();

    let node_world_motors = resolve_world_motors(asset, &local_motors);
    let skin_motors = if let Some(skin) = asset.skins.first() {
        skin.joints
            .iter()
            .zip(&skin.inverse_bind_motors)
            .map(|(&joint_node, inv_bind)| {
                let world = node_world_motors
                    .get(joint_node)
                    .copied()
                    .unwrap_or_else(Motor::identity);
                world.mul(inv_bind).normalize()
            })
            .collect()
    } else {
        Vec::new()
    };

    GlbEvaluatedPose {
        node_world_motors,
        skin_motors,
        morph_weights,
    }
}

fn resolve_world_motors(asset: &GlbSceneAsset, local_motors: &[Motor]) -> Vec<Motor> {
    let n = asset.nodes.len();
    let mut world = vec![Motor::identity(); n];
    let mut computed = vec![false; n];
    for i in 0..n {
        compute_node_world(i, asset, local_motors, &mut world, &mut computed, 0);
    }
    world
}

fn compute_node_world(
    idx: usize,
    asset: &GlbSceneAsset,
    local_motors: &[Motor],
    world: &mut [Motor],
    computed: &mut [bool],
    depth: usize,
) -> Motor {
    if computed[idx] || depth > asset.nodes.len() {
        return world[idx];
    }
    let local = local_motors[idx];
    let resolved = if let Some(parent) = asset.nodes[idx].parent {
        let pm = compute_node_world(parent, asset, local_motors, world, computed, depth + 1);
        pm.mul(&local).normalize()
    } else {
        local
    };
    world[idx] = resolved;
    computed[idx] = true;
    resolved
}

fn find_keyframe_interval(times: &[f32], t: f32) -> (usize, usize, f32, f32) {
    if times.len() <= 1 || t <= times[0] {
        return (0, 0, 0.0, 0.0);
    }
    let last = times.len() - 1;
    if t >= times[last] {
        return (last, last, 0.0, 0.0);
    }
    let hi = times.partition_point(|&kt| kt <= t).min(last);
    let lo = hi.saturating_sub(1);
    let dt = (times[hi] - times[lo]).max(1e-6);
    let alpha = ((t - times[lo]) / dt).clamp(0.0, 1.0);
    (lo, hi, alpha, dt)
}

fn sample_channel_vec<const N: usize>(ch: &GlbAnimationChannel, t: f32) -> [f32; N] {
    let (lo, hi, alpha, dt) = find_keyframe_interval(&ch.times, t);
    let mut out = [0.0f32; N];
    if ch.interpolation == GlbInterpolation::CubicSpline {
        let stride = N * 3;
        let b0 = lo * stride;
        let b1 = hi * stride;
        if b1 + stride > ch.values.len() {
            return out;
        }
        let s = alpha;
        let s2 = s * s;
        let s3 = s2 * s;
        let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
        let h10 = s3 - 2.0 * s2 + s;
        let h01 = -2.0 * s3 + 3.0 * s2;
        let h11 = s3 - s2;
        for k in 0..N {
            let v0 = ch.values[b0 + N + k];
            let out_t0 = ch.values[b0 + 2 * N + k];
            let in_t1 = ch.values[b1 + k];
            let v1 = ch.values[b1 + N + k];
            out[k] = h00 * v0 + h10 * dt * out_t0 + h01 * v1 + h11 * dt * in_t1;
        }
        return out;
    }
    let b0 = lo * N;
    let b1 = hi * N;
    if b1 + N > ch.values.len() {
        return out;
    }
    for k in 0..N {
        let a = ch.values[b0 + k];
        let b = ch.values[b1 + k];
        out[k] = if ch.interpolation == GlbInterpolation::Step || lo == hi {
            a
        } else {
            a + (b - a) * alpha
        };
    }
    out
}

fn sample_channel_quat(ch: &GlbAnimationChannel, t: f32) -> [f64; 4] {
    let (lo, hi, alpha, dt) = find_keyframe_interval(&ch.times, t);
    let to_wxyz = |slice: &[f32]| -> [f64; 4] {
        let (x, y, z, w) = (
            slice[0] as f64,
            slice[1] as f64,
            slice[2] as f64,
            slice[3] as f64,
        );
        let len = (w * w + x * x + y * y + z * z).sqrt().max(1e-12);
        [w / len, x / len, y / len, z / len]
    };
    if ch.interpolation == GlbInterpolation::CubicSpline {
        let v = sample_channel_vec::<4>(ch, t);
        let _ = dt;
        return to_wxyz(&v);
    }
    let b0 = lo * 4;
    let b1 = hi * 4;
    if b1 + 4 > ch.values.len() {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let q0 = to_wxyz(&ch.values[b0..b0 + 4]);
    if ch.interpolation == GlbInterpolation::Step || lo == hi {
        return q0;
    }
    let mut q1 = to_wxyz(&ch.values[b1..b1 + 4]);
    let mut dot = q0[0] * q1[0] + q0[1] * q1[1] + q0[2] * q1[2] + q0[3] * q1[3];
    if dot < 0.0 {
        dot = -dot;
        q1 = [-q1[0], -q1[1], -q1[2], -q1[3]];
    }
    let a = alpha as f64;
    let q = if dot > 0.9995 {
        [
            q0[0] + a * (q1[0] - q0[0]),
            q0[1] + a * (q1[1] - q0[1]),
            q0[2] + a * (q1[2] - q0[2]),
            q0[3] + a * (q1[3] - q0[3]),
        ]
    } else {
        let theta = dot.clamp(-1.0, 1.0).acos();
        let sin_t = theta.sin().max(1e-12);
        let w0 = ((1.0 - a) * theta).sin() / sin_t;
        let w1 = (a * theta).sin() / sin_t;
        [
            w0 * q0[0] + w1 * q1[0],
            w0 * q0[1] + w1 * q1[1],
            w0 * q0[2] + w1 * q1[2],
            w0 * q0[3] + w1 * q1[3],
        ]
    };
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3])
        .sqrt()
        .max(1e-12);
    [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
}

fn sample_channel_weights(ch: &GlbAnimationChannel, t: f32, target_count: usize) -> Vec<f32> {
    let (lo, hi, alpha, dt) = find_keyframe_interval(&ch.times, t);
    let mut out = vec![0.0f32; target_count];
    if ch.interpolation == GlbInterpolation::CubicSpline {
        let stride = target_count * 3;
        let b0 = lo * stride;
        let b1 = hi * stride;
        if b1 + stride > ch.values.len() {
            return out;
        }
        let s = alpha;
        let s2 = s * s;
        let s3 = s2 * s;
        let h00 = 2.0 * s3 - 3.0 * s2 + 1.0;
        let h10 = s3 - 2.0 * s2 + s;
        let h01 = -2.0 * s3 + 3.0 * s2;
        let h11 = s3 - s2;
        for k in 0..target_count {
            let v0 = ch.values[b0 + target_count + k];
            let out_t0 = ch.values[b0 + 2 * target_count + k];
            let in_t1 = ch.values[b1 + k];
            let v1 = ch.values[b1 + target_count + k];
            out[k] = h00 * v0 + h10 * dt * out_t0 + h01 * v1 + h11 * dt * in_t1;
        }
        return out;
    }
    let b0 = lo * target_count;
    let b1 = hi * target_count;
    if b1 + target_count > ch.values.len() {
        return out;
    }
    for k in 0..target_count {
        let a = ch.values[b0 + k];
        let b = ch.values[b1 + k];
        out[k] = if ch.interpolation == GlbInterpolation::Step || lo == hi {
            a
        } else {
            a + (b - a) * alpha
        };
    }
    out
}

/// Independent CPU `f64` reference evaluator for morph target displacement followed by
/// 4-joint PGA dual-quaternion skinning across all vertices of a `GlbSceneAsset`.
pub fn evaluate_skinned_morphed_mesh_cpu_f64(
    asset: &GlbSceneAsset,
    pose: &GlbEvaluatedPose,
) -> (Vec<[f32; 3]>, Vec<[f32; 3]>) {
    let attrs = asset.build_gpu_skin_morph_vertices();
    let count = asset.mesh.positions.len();
    let mut positions = Vec::with_capacity(count);
    let mut normals = Vec::with_capacity(count);
    for i in 0..count {
        let (p, n) = skin_morph_vertex_reference_f64(
            asset.mesh.positions[i],
            asset.normals[i],
            &attrs[i],
            &pose.skin_motors,
            &pose.morph_weights,
        );
        positions.push(p);
        normals.push(n);
    }
    (positions, normals)
}
