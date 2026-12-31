// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Canonical anatomical rest-pose resolution (landmark barycentric + `normal_offset_m` +
//! `webizen-kinematics` / `fauna_rig` joint-name `q_hash` offsets) and 4-bone skin binding.

use crate::container_10d::skeletal_section::{SkeletalSectionPayload, SKL2_NONE_INDEX};
use crate::render::skeletal::GpuSkinMorphVertex;
use super::MAX_SKL2_GPU_PALETTE_JOINTS;

const CANONICAL_HUMANOID_STATURE_M: f64 = 1.70;

const CANONICAL_JOINT_OFFSETS: &[(&str, [f64; 3])] = &[
    // Humanoid 28-joint `webizen-kinematics` canonical names (`y = 0` ground datum).
    ("pelvis_root", [0.000, 0.920, 0.000]),
    ("spine_lumbar", [0.000, 1.050, -0.010]),
    ("spine_thoracic", [0.000, 1.270, -0.020]),
    ("spine_cervical", [0.000, 1.440, -0.015]),
    ("neck", [0.000, 1.515, -0.005]),
    ("head", [0.000, 1.590, 0.005]),
    ("jaw", [0.000, 1.565, 0.035]),
    ("ribcage_sternum", [0.000, 1.320, 0.085]),
    ("clavicle_l", [0.045, 1.430, 0.020]),
    ("shoulder_l", [0.220, 1.430, 0.000]),
    ("elbow_l", [0.485, 1.430, 0.000]),
    ("wrist_l", [0.710, 1.430, 0.000]),
    ("hand_l", [0.785, 1.430, 0.000]),
    ("thumb_l", [0.755, 1.410, 0.035]),
    ("clavicle_r", [-0.045, 1.430, 0.020]),
    ("shoulder_r", [-0.220, 1.430, 0.000]),
    ("elbow_r", [-0.485, 1.430, 0.000]),
    ("wrist_r", [-0.710, 1.430, 0.000]),
    ("hand_r", [-0.785, 1.430, 0.000]),
    ("thumb_r", [-0.755, 1.410, 0.035]),
    ("hip_l", [0.100, 0.920, 0.000]),
    ("knee_l", [0.100, 0.490, 0.010]),
    ("ankle_l", [0.100, 0.080, -0.010]),
    ("toe_l", [0.100, 0.025, 0.130]),
    ("hip_r", [-0.100, 0.920, 0.000]),
    ("knee_r", [-0.100, 0.490, 0.010]),
    ("ankle_r", [-0.100, 0.080, -0.010]),
    ("toe_r", [-0.100, 0.025, 0.130]),
    // `fauna_rig.rs` & common anatomical aliases (biped, quadruped, avian).
    ("pelvis", [0.000, 0.920, 0.000]),
    ("hips", [0.000, 0.920, 0.000]),
    ("spine", [0.000, 1.050, -0.010]),
    ("spine1", [0.000, 1.050, -0.010]),
    ("spine2", [0.000, 1.270, -0.020]),
    ("chest", [0.000, 1.270, -0.020]),
    ("mid_thoracic", [0.000, 1.270, -0.020]),
    ("thorax", [0.000, 1.270, -0.020]),
    ("jaw_mandible", [0.000, 1.565, 0.035]),
    ("skull", [0.000, 1.590, 0.005]),
    ("cranium", [0.000, 1.590, 0.005]),
    ("left_clavicle", [0.045, 1.430, 0.020]),
    ("clavicle_left", [0.045, 1.430, 0.020]),
    ("left_shoulder", [0.220, 1.430, 0.000]),
    ("shoulder_left", [0.220, 1.430, 0.000]),
    ("left_elbow", [0.485, 1.430, 0.000]),
    ("elbow_left", [0.485, 1.430, 0.000]),
    ("left_wrist_wing", [0.710, 1.430, 0.000]),
    ("wrist_left", [0.710, 1.430, 0.000]),
    ("left_hand", [0.785, 1.430, 0.000]),
    ("hand_left", [0.785, 1.430, 0.000]),
    ("right_clavicle", [-0.045, 1.430, 0.020]),
    ("clavicle_right", [-0.045, 1.430, 0.020]),
    ("right_shoulder", [-0.220, 1.430, 0.000]),
    ("shoulder_right", [-0.220, 1.430, 0.000]),
    ("right_elbow", [-0.485, 1.430, 0.000]),
    ("elbow_right", [-0.485, 1.430, 0.000]),
    ("right_wrist_wing", [-0.710, 1.430, 0.000]),
    ("wrist_right", [-0.710, 1.430, 0.000]),
    ("right_hand", [-0.785, 1.430, 0.000]),
    ("hand_right", [-0.785, 1.430, 0.000]),
    ("left_hip", [0.100, 0.920, 0.000]),
    ("hip_left", [0.100, 0.920, 0.000]),
    ("left_knee", [0.100, 0.490, 0.010]),
    ("knee_left", [0.100, 0.490, 0.010]),
    ("left_ankle", [0.100, 0.080, -0.010]),
    ("ankle_left", [0.100, 0.080, -0.010]),
    ("left_foot", [0.100, 0.025, 0.130]),
    ("foot_l", [0.100, 0.025, 0.130]),
    ("left_toe", [0.100, 0.025, 0.130]),
    ("toe_left", [0.100, 0.025, 0.130]),
    ("right_hip", [-0.100, 0.920, 0.000]),
    ("hip_right", [-0.100, 0.920, 0.000]),
    ("right_knee", [-0.100, 0.490, 0.010]),
    ("knee_right", [-0.100, 0.490, 0.010]),
    ("right_ankle", [-0.100, 0.080, -0.010]),
    ("ankle_right", [-0.100, 0.080, -0.010]),
    ("right_foot", [-0.100, 0.025, 0.130]),
    ("foot_r", [-0.100, 0.025, 0.130]),
    ("right_toe", [-0.100, 0.025, 0.130]),
    ("toe_right", [-0.100, 0.025, 0.130]),
    ("tail", [0.000, 0.880, -0.140]),
    ("tail_base", [0.000, 0.880, -0.140]),
    ("tail_mid", [0.000, 0.720, -0.360]),
    ("tail_tip", [0.000, 0.560, -0.580]),
    ("tail_distal_tip", [0.000, 0.420, -0.780]),
];

fn canonical_joint_offset(joint_id: u64) -> Option<[f64; 3]> {
    CANONICAL_JOINT_OFFSETS
        .iter()
        .find(|(name, _)| crate::q_hash(name) == joint_id)
        .map(|(_, pos)| *pos)
}

fn mesh_bbox_frame(positions: &[[f32; 3]]) -> Option<([f64; 3], f64)> {
    let first = positions.first()?;
    let (mut min_v, mut max_v) = (
        [f64::from(first[0]), f64::from(first[1]), f64::from(first[2])],
        [f64::from(first[0]), f64::from(first[1]), f64::from(first[2])],
    );
    for p in positions.iter().skip(1) {
        for a in 0..3 {
            let v = f64::from(p[a]);
            if v.is_finite() {
                min_v[a] = min_v[a].min(v);
                max_v[a] = max_v[a].max(v);
            }
        }
    }
    let height = (max_v[1] - min_v[1]).max(0.0);
    if !height.is_finite() || height <= 1e-3 {
        return None;
    }
    let anchor = [
        0.5 * (min_v[0] + max_v[0]),
        min_v[1],
        0.5 * (min_v[2] + max_v[2]),
    ];
    Some((anchor, height / CANONICAL_HUMANOID_STATURE_M))
}

/// Computes deterministic rest-pose joint world positions from authored `SKL2` landmarks
/// (barycentric coordinates + `normal_offset_m` along triangle normal), canonical anatomical
/// joint-name `q_hash` offsets scaled to mesh height, and clean parent-relative fallback
/// (`[p.x, p.y + bone_length_m, p.z]`, zero hash jitter).
pub fn compute_rest_world_joint_positions(
    skl2: &SkeletalSectionPayload,
    positions: &[[f32; 3]],
    triangles: &[[u32; 3]],
) -> Vec<[f64; 3]> {
    let n = skl2.joints.len();
    let mut landmark_pos: Vec<Option<[f64; 3]>> = vec![None; n];
    for lm in &skl2.landmarks {
        let (j_idx, f_idx) = (usize::from(lm.attached_joint), lm.face_index as usize);
        if j_idx >= n || f_idx >= triangles.len() {
            continue;
        }
        let tri = triangles[f_idx];
        let (Some(p0), Some(p1), Some(p2)) = (
            positions.get(tri[0] as usize),
            positions.get(tri[1] as usize),
            positions.get(tri[2] as usize),
        ) else {
            continue;
        };
        let (u, v) = (
            f64::from(lm.bary_u_q16) / 65535.0,
            f64::from(lm.bary_v_q16) / 65535.0,
        );
        let w = (1.0 - u - v).max(0.0);
        let inv = 1.0 / (u + v + w).max(1e-9);
        let (bu, bv, bw) = (u * inv, v * inv, w * inv);
        let mut pt = [0, 1, 2].map(|a| {
            bw * f64::from(p0[a]) + bu * f64::from(p1[a]) + bv * f64::from(p2[a])
        });
        let n_off = f64::from(lm.normal_offset_m);
        if n_off.is_finite() && n_off.abs() > 0.0 {
            let e1 = [0, 1, 2].map(|a| f64::from(p1[a]) - f64::from(p0[a]));
            let e2 = [0, 1, 2].map(|a| f64::from(p2[a]) - f64::from(p0[a]));
            let cr = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let len = (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
            if len > 1e-12 && len.is_finite() {
                for a in 0..3 {
                    pt[a] += n_off * (cr[a] / len);
                }
            }
        }
        landmark_pos[j_idx] = Some(pt);
    }

    let bbox = mesh_bbox_frame(positions);
    let mut world = vec![[0.0f64; 3]; n];
    for (idx, j) in skl2.joints.iter().enumerate() {
        if let Some(lp) = landmark_pos[idx] {
            world[idx] = lp;
        } else if let Some(cp) = canonical_joint_offset(j.joint_id) {
            world[idx] = match bbox {
                Some((anchor, scale)) => [
                    anchor[0] + cp[0] * scale,
                    anchor[1] + cp[1] * scale,
                    anchor[2] + cp[2] * scale,
                ],
                None => cp,
            };
        } else {
            let len_m = f64::from(j.bone_length_m.max(0.05));
            let p = if j.parent_index != SKL2_NONE_INDEX && usize::from(j.parent_index) < idx {
                world[usize::from(j.parent_index)]
            } else {
                [0.0; 3]
            };
            world[idx] = [p[0], p[1] + len_m, p[2]];
        }
    }
    world
}

/// Builds deterministic 4-bone `GpuSkinMorphVertex` skin weights offset by `gpu_joint_offset` (`<= 4,096`).
pub fn build_skl2_skin_morph_vertices(
    skl2: &SkeletalSectionPayload,
    positions: &[[f32; 3]],
    triangles: &[[u32; 3]],
    gpu_joint_offset: u16,
) -> Vec<GpuSkinMorphVertex> {
    let n_joints = skl2.joints.len();
    if n_joints == 0 || positions.is_empty() {
        return vec![GpuSkinMorphVertex::static_neutral(); positions.len()];
    }
    let max_p = (MAX_SKL2_GPU_PALETTE_JOINTS - 1) as u16;
    if n_joints == 1 {
        let j0 = gpu_joint_offset.min(max_p);
        return vec![GpuSkinMorphVertex { joints: [j0; 4], weights: [1.0, 0.0, 0.0, 0.0], ..GpuSkinMorphVertex::static_neutral() }; positions.len()];
    }
    let joint_pos = compute_rest_world_joint_positions(skl2, positions, triangles);
    let mut pinned = vec![SKL2_NONE_INDEX; positions.len()];
    for lm in &skl2.landmarks {
        if usize::from(lm.attached_joint) < n_joints {
            if let Some(tri) = triangles.get(lm.face_index as usize) {
                for &vi in tri {
                    if let Some(s) = pinned.get_mut(vi as usize) {
                        *s = lm.attached_joint;
                    }
                }
            }
        }
    }
    positions.iter().enumerate().map(|(vi, p)| {
        let mut best: [(usize, f64); 4] = [(0, f64::INFINITY); 4];
        for (ji, jp) in joint_pos.iter().enumerate() {
            let (dx, dy, dz) = (f64::from(p[0]) - jp[0], f64::from(p[1]) - jp[1], f64::from(p[2]) - jp[2]);
            let d2 = (dx * dx + dy * dy + dz * dz) * if pinned[vi] == ji as u16 { 0.05 } else { 1.0 };
            if d2 < best[3].1 {
                best[3] = (ji, d2);
                let mut k = 3;
                while k > 0 && best[k].1 < best[k - 1].1 { best.swap(k, k - 1); k -= 1; }
            }
        }
        let (mut raw_w, mut w_sum) = ([0.0f64; 4], 0.0f64);
        for (slot, &(ji, d2)) in best.iter().enumerate() {
            if d2.is_finite() && ji < n_joints { raw_w[slot] = 1.0 / (d2 + 1e-4); w_sum += raw_w[slot]; }
        }
        let (mut joints, mut weights) = ([gpu_joint_offset.min(max_p); 4], [0.0f32; 4]);
        if w_sum > 0.0 {
            let mut fsum = 0.0f32;
            for s in 0..4 {
                if raw_w[s] > 0.0 {
                    joints[s] = gpu_joint_offset.saturating_add(best[s].0 as u16).min(max_p);
                    weights[s] = (raw_w[s] / w_sum) as f32;
                    fsum += weights[s];
                }
            }
            if fsum > 0.0 { for w in &mut weights { *w /= fsum; } } else { weights = [1.0, 0.0, 0.0, 0.0]; }
        } else { weights = [1.0, 0.0, 0.0, 0.0]; }
        GpuSkinMorphVertex { joints, weights, ..GpuSkinMorphVertex::static_neutral() }
    }).collect()
}

