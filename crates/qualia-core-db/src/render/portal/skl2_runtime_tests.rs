// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Unit tests for `skl2_runtime` verifying zero hash jitter, landmark-pinned rest poses
//! (including `normal_offset_m`), exact identity `skin_motors` at `dt_s == 0.0`, canonical
//! anatomical offsets, authored pivot rotation, and branching tree stepping.

use super::*;
use crate::container_10d::skeletal_section::{
    EpistemicProvenanceWord, SwingTwistConeLimits, TopologicalLandmarkRecord,
};

fn assert_motor_identity(m: &Motor, tol: f64) {
    let id = Motor::identity();
    for (got, exp) in [m.r_w, m.r_x, m.r_y, m.r_z, m.d_w, m.d_x, m.d_y, m.d_z]
        .into_iter()
        .zip([id.r_w, id.r_x, id.r_y, id.r_z, id.d_w, id.d_x, id.d_y, id.d_z])
    {
        assert!((got - exp).abs() < tol, "expected identity component {exp}, got {got}");
    }
}

#[test]
fn skl2_fallback_rest_positions_have_zero_hash_jitter() {
    let limits = SwingTwistConeLimits::default();
    let joints = vec![
        Skl2JointDescriptorV2::new(9001, SKL2_NONE_INDEX, limits, KinematicSolverRegime::ArticulatedRigidBodyDca, 250.0, 0.3, 0.5, 1.0, 0, 1, 220),
        Skl2JointDescriptorV2::new(9002, 0, limits, KinematicSolverRegime::ArticulatedRigidBodyDca, 250.0, 0.3, 0.4, 1.0, 0, 1, 220),
        Skl2JointDescriptorV2::new(9003, 1, limits, KinematicSolverRegime::ArticulatedRigidBodyDca, 250.0, 0.3, 0.3, 1.0, 0, 1, 220),
    ];
    let payload = SkeletalSectionPayload::new(joints);
    let pos = compute_rest_world_joint_positions(&payload, &[], &[]);
    assert_eq!(pos[0], [0.0, 0.5, 0.0]);
    assert!((pos[1][0]).abs() < 1e-12 && (pos[1][2]).abs() < 1e-12);
    assert!((pos[1][1] - 0.9).abs() < 1e-6);
    assert!((pos[2][0]).abs() < 1e-12 && (pos[2][2]).abs() < 1e-12);
    assert!((pos[2][1] - 1.2).abs() < 1e-6);
}

#[test]
fn skl2_landmark_pinned_rest_pose_applies_barycentric_and_normal_offset() {
    let limits = SwingTwistConeLimits::default();
    let mut payload = SkeletalSectionPayload::new(vec![
        Skl2JointDescriptorV2::new(crate::q_hash("pelvis_root"), SKL2_NONE_INDEX, limits, KinematicSolverRegime::ArticulatedRigidBodyDca, 260.0, 0.34, 0.3, 1.0, 0, 1, 230),
        Skl2JointDescriptorV2::new(crate::q_hash("shoulder_l"), 0, limits, KinematicSolverRegime::ArticulatedRigidBodyDca, 240.0, 0.3, 0.3, 0.8, 0, 1, 230),
    ]);
    let positions = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]];
    let triangles = [[0u32, 1, 2]];
    let mut lm = TopologicalLandmarkRecord {
        landmark_id: 42,
        face_index: 0,
        bary_u_q16: 32768,
        bary_v_q16: 16384,
        attached_joint: 1,
        landmark_kind: 0,
        flags: 0,
        normal_offset_m: 0.25,
        provenance: EpistemicProvenanceWord::default(),
        record_crc32c: 0,
    };
    lm.seal();
    payload.landmarks.push(lm);

    let rest = compute_rest_world_joint_positions(&payload, &positions, &triangles);
    assert!((rest[1][0] - 0.5).abs() < 1e-3);
    assert!((rest[1][1] - 0.25).abs() < 1e-3);
    assert!((rest[1][2] - (-0.25)).abs() < 1e-3);

    let actor = Skl2RuntimeActor::new_with_mesh(payload, 1, 0, 3, 0, &positions, &triangles).expect("actor");
    for sm in actor.skin_motors() {
        assert_motor_identity(sm, 1e-6);
    }
}

#[test]
fn skl2_canonical_humanoid_offsets_scale_to_mesh_and_rotate_around_authored_pivot() {
    let limits = SwingTwistConeLimits::default();
    let joints = vec![
        Skl2JointDescriptorV2::new(crate::q_hash("pelvis_root"), SKL2_NONE_INDEX, limits, KinematicSolverRegime::ArticulatedRigidBodyDca, 260.0, 0.34, 0.3, 12.0, 0, 1, 230),
        Skl2JointDescriptorV2::new(crate::q_hash("shoulder_l"), 0, limits, KinematicSolverRegime::ArticulatedRigidBodyDca, 240.0, 0.3, 0.3, 3.0, 0, 1, 230),
        Skl2JointDescriptorV2::new(crate::q_hash("shoulder_r"), 0, limits, KinematicSolverRegime::ArticulatedRigidBodyDca, 240.0, 0.3, 0.3, 3.0, 0, 1, 230),
    ];
    let payload = SkeletalSectionPayload::new(joints);
    let positions = [[0.0f32, 0.0, 0.0], [0.0, 3.4, 0.0], [0.5, 1.0, 0.0]];
    let triangles = [[0u32, 1, 2]];
    let mut actor = Skl2RuntimeActor::new_with_mesh(payload, 2, 0, 3, 0, &positions, &triangles).expect("actor");

    // 3.4m mesh height = 2x canonical 1.70m stature -> shoulder_l at +0.44m X vs shoulder_r at -0.44m X.
    let l_off = actor.rest_local_offsets()[1];
    let r_off = actor.rest_local_offsets()[2];
    assert!((l_off[0] - 0.44).abs() < 1e-6);
    assert!((r_off[0] + 0.44).abs() < 1e-6);
    for sm in actor.skin_motors() {
        assert_motor_identity(sm, 1e-6);
    }

    // Rotate joint 1 around its true authored pivot and verify the pivot point remains invariant.
    let pivot = [actor.rest_local_offsets()[0][0] + l_off[0], actor.rest_local_offsets()[0][1] + l_off[1], actor.rest_local_offsets()[0][2] + l_off[2]];
    actor.dca_nodes[1].q = 0.5;
    actor.step(0.0).expect("zero-dt re-evaluation");
    let moved_pivot = actor.skin_motors()[1].transform_point(pivot);
    for a in 0..3 {
        assert!((moved_pivot[a] - pivot[a]).abs() < 1e-6, "axis {a}: pivot drifted");
    }
    let distal = [pivot[0] + 1.0, pivot[1], pivot[2]];
    let moved_distal = actor.skin_motors()[1].transform_point(distal);
    assert!((moved_distal[1] - (pivot[1] + 0.5_f64.sin())).abs() < 1e-5);
}

#[test]
fn skl2_runtime_actor_parameterizes_all_regimes_and_advances_gpu_motors() {
    let limits = SwingTwistConeLimits::default();
    let regimes = [
        KinematicSolverRegime::ArticulatedRigidBodyDca,
        KinematicSolverRegime::CosseratRodContinuum,
        KinematicSolverRegime::ExoskeletalCuticleShell,
        KinematicSolverRegime::HydrostaticMuscularContinuum,
    ];
    let joints: Vec<_> = regimes.iter().enumerate().map(|(i, &reg)| {
        Skl2JointDescriptorV2::new((i + 1) as u64, if i == 0 { SKL2_NONE_INDEX } else { (i - 1) as u16 }, limits, reg, 260.0, 0.34, 0.30, 1.1, 0, 1, 230)
    }).collect();
    let payload = SkeletalSectionPayload::new(joints);
    let positions = [[0.0, 0.1, 0.0], [0.0, 0.45, 0.0], [0.0, 0.8, 0.0], [0.0, 1.15, 0.0]];
    let skin = build_skl2_skin_morph_vertices(&payload, &positions, &[[0, 1, 2], [1, 2, 3]], 16);
    assert_eq!(skin.len(), 4);
    for v in &skin {
        assert!(v.joints[0] >= 16 && v.joints[0] < 20);
        assert!((v.weights.iter().sum::<f32>() - 1.0).abs() < 1e-4);
    }
    let mut actor = Skl2RuntimeActor::new_with_mesh(payload, 7, 0, 4, 16, &positions, &[[0, 1, 2], [1, 2, 3]]).expect("actor");
    assert_eq!(actor.risk_summary().joint_count, 4);
    assert_eq!(actor.build_exo_hinges_gpu().len(), 1);
    for sm in actor.skin_motors() {
        assert_motor_identity(sm, 1e-6);
    }
    let t0 = actor.gpu_motors().to_vec();
    for _ in 0..8 { actor.step(1.0 / 60.0).expect("step"); }
    assert!(t0.iter().zip(actor.gpu_motors().iter()).any(|(a, b)| a.r != b.r || a.d != b.d));
}

#[test]
fn skl2_runtime_actor_steps_branching_tree_without_invalid_input() {
    let limits = SwingTwistConeLimits::default();
    let joints = vec![
        Skl2JointDescriptorV2::new(1, SKL2_NONE_INDEX, limits, KinematicSolverRegime::ArticulatedRigidBodyDca, 260.0, 0.34, 0.30, 1.2, 0, 1, 230),
        Skl2JointDescriptorV2::new(2, 0, limits, KinematicSolverRegime::ArticulatedRigidBodyDca, 240.0, 0.32, 0.28, 0.9, 0, 1, 220),
        Skl2JointDescriptorV2::new(3, 0, limits, KinematicSolverRegime::ArticulatedRigidBodyDca, 240.0, 0.32, 0.28, 0.9, 0, 1, 220),
    ];
    let payload = SkeletalSectionPayload::new(joints);
    let mut actor = Skl2RuntimeActor::new(payload, 9, 0, 0, 0).expect("branching actor");
    for _ in 0..4 {
        actor.step(0.016).expect("branching SKL2 step must succeed via ABA");
    }
}
