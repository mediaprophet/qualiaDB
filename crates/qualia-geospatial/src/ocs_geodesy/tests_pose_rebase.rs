// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Wave 4 (`F-06`) tests verifying 6-regime thresholds (`1.0e16 m`), split-precision
//! [`OcsGalacticPose64`] round-trips from `1 cm` to `30 kpc`, and atomic full-XYZ rebasing.

use super::*;

fn identity_mat() -> [[f32; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

fn make_split_anchor(distance_m: f64, axis_residual_m: [f64; 3]) -> OcsGalacticPose64 {
    let cells = (distance_m / DEFAULT_POSE_CELL_SIZE_M).round() as i64;
    OcsGalacticPose64::from_split([cells, 0, 0], axis_residual_m, 1_794_787_200.0)
}

#[test]
fn six_regime_thresholds_and_hysteresis_cover_surface_to_milky_way() {
    assert_eq!(OCS_HELIOCENTRIC_TO_GALACTIC_ALT_M, 1.0e16);
    assert_eq!(
        OcsCosmicRegime::from_distance_m(0.01),
        OcsCosmicRegime::LocalEnu
    );
    assert_eq!(
        OcsCosmicRegime::from_distance_m(8_000.0),
        OcsCosmicRegime::LocalEnu
    );
    assert_eq!(
        OcsCosmicRegime::from_distance_m(38_200.0),
        OcsCosmicRegime::PlanetaryOrbit
    );
    assert_eq!(
        OcsCosmicRegime::from_distance_m(400_000.0),
        OcsCosmicRegime::PlanetaryOrbit
    );
    assert_eq!(
        OcsCosmicRegime::from_distance_m(384_400_000.0),
        OcsCosmicRegime::CisLunar
    );
    assert_eq!(
        OcsCosmicRegime::from_distance_m(AU_M),
        OcsCosmicRegime::Heliocentric
    );
    // Old premature threshold (1.0e12 m = 6.68 AU) MUST remain Heliocentric!
    assert_eq!(
        OcsCosmicRegime::from_distance_m(1.0e12),
        OcsCosmicRegime::Heliocentric
    );
    assert_eq!(
        OcsCosmicRegime::from_distance_m(2.0e12),
        OcsCosmicRegime::Heliocentric
    );
    // Alpha Centauri (1.34 pc) is Interstellar
    assert_eq!(
        OcsCosmicRegime::from_distance_m(1.34 * PARSEC_M),
        OcsCosmicRegime::Interstellar
    );
    // Sgr A* (8.178 kpc) is GalacticMilkyWay
    assert_eq!(
        OcsCosmicRegime::from_distance_m(8.178 * KILOPARSEC_M),
        OcsCosmicRegime::GalacticMilkyWay
    );
    // Hysteresis prevents chatter across 1.0e16 m seam
    assert_eq!(
        OcsCosmicRegime::Heliocentric.update_with_hysteresis(1.08e16, 0.15),
        OcsCosmicRegime::Heliocentric
    );
    assert_eq!(
        OcsCosmicRegime::Heliocentric.update_with_hysteresis(1.16e16, 0.15),
        OcsCosmicRegime::Interstellar
    );
    assert_eq!(
        OcsCosmicRegime::Interstellar.update_with_hysteresis(0.90e16, 0.15),
        OcsCosmicRegime::Interstellar
    );
    assert_eq!(
        OcsCosmicRegime::Interstellar.update_with_hysteresis(0.84e16, 0.15),
        OcsCosmicRegime::Heliocentric
    );
    // Legacy 4-regime threshold is also 1.0e16 m
    assert_eq!(
        OcsScaleRegime::HeliocentricIcrf.update_with_hysteresis(1.0e12, 0.15),
        OcsScaleRegime::HeliocentricIcrf
    );
    assert_eq!(
        OcsScaleRegime::HeliocentricIcrf.update_with_hysteresis(1.2e16, 0.15),
        OcsScaleRegime::GalacticCosmos
    );
}

#[test]
fn galactic_pose_split_roundtrip_sub_mm_from_1cm_to_sgr_a_and_30kpc() {
    let scales = [
        ("1 cm", 0.01),
        ("38.2 km", 38_200.0),
        ("1 AU", AU_M),
        ("Alpha Centauri 1.34 pc", 1.34 * PARSEC_M),
        ("Sgr A* 8.178 kpc", 8.178 * KILOPARSEC_M),
        ("Outer Milky Way 30 kpc", 30.0 * KILOPARSEC_M),
    ];
    let local_step = [12.345_678, -480.123_456, 0.012_345];
    for (label, dist_m) in scales {
        let base = make_split_anchor(dist_m, [0.01, -0.02, 0.03]);
        let moved = base.translate_m(local_step);
        let recovered_rel = moved.relative_to_m(&base);
        let gpu_rel = moved.relative_to_f32(&base);
        for axis in 0..3 {
            let err_f64 = (recovered_rel[axis] - local_step[axis]).abs();
            let err_f32 = (gpu_rel[axis] as f64 - local_step[axis]).abs();
            assert!(err_f64 < 1.0e-6, "{label} axis {axis} f64 err = {err_f64}");
            assert!(err_f32 < 1.0e-3, "{label} axis {axis} f32 err = {err_f32}");
        }
        // Reverse translation returns exact split pose (< 1e-6 m)
        let back = moved.translate_m([-local_step[0], -local_step[1], -local_step[2]]);
        assert!(back.distance_to_m(&base) < 1.0e-6, "{label} reverse err");
    }
}

#[test]
fn galactic_pose_lerp_split_and_60kpc_delta_never_overflow() {
    let west = OcsGalacticPose64::from_split([-29_000_000_000_000_000, 0, 0], [0.25, 0.5, -0.75], 0.0);
    let east = OcsGalacticPose64::from_split([29_000_000_000_000_000, 0, 0], [0.25, 0.5, -0.75], 100.0);
    let (dc, dr) = east.delta_from(&west).expect("60 kpc delta fits i64 cells");
    assert_eq!(dc[0], 58_000_000_000_000_000);
    assert!(dr.iter().all(|v| v.abs() < 1.0e-9));

    // Exact midpoint at 8.178 kpc odd cell index (tests high/low limb splitting)
    let odd_end = OcsGalacticPose64::from_split([246_432_000_000_000_001, 3, -5], [0.0, 0.0, 0.0], 10.0);
    let origin = OcsGalacticPose64::zero();
    let mid = origin.lerp_split(&odd_end, 0.5);
    let expected_mid = OcsGalacticPose64::from_split([123_216_000_000_000_000, 1, -2], [512.0, 512.0, -512.0], 5.0);
    assert!(mid.distance_to_m(&expected_mid) < 1.0e-6, "mid err = {}", mid.distance_to_m(&expected_mid));
    assert_eq!(mid.lerp_split(&odd_end, 0.0).coarse_cell, mid.coarse_cell);
    assert_eq!(origin.lerp_split(&odd_end, 1.0), odd_end);
}

#[test]
fn atomic_xyz_rebase_shifts_altitude_y_tiles_instances_and_colliders() {
    let mut origin = make_split_anchor(8.178 * KILOPARSEC_M, [0.0, 0.0, 0.0]);
    let observer_start = origin.translate_m([12.0, 250.0, -8.0]);
    let tile_pose = origin.translate_m([25.0, 38_200.0, -14.0]);
    let collider_pose = origin.translate_m([25.0, 38_200.0, -14.0]);
    let inst_pose = origin.translate_m([-5.5, 38_200.25, 19.75]);

    let mut tiles = [tile_pose.relative_to_f32(&origin)];
    let mut colliders = [collider_pose.relative_to_f32(&origin)];
    let mut extras = [observer_start.relative_to_f32(&origin)];
    let mut mats = [identity_mat()];
    let inst_rel = inst_pose.relative_to_f32(&origin);
    mats[0][3][0] = inst_rel[0];
    mats[0][3][1] = inst_rel[1];
    mats[0][3][2] = inst_rel[2];

    // Pure vertical Y climb (38.2 km) MUST trigger Y-axis rebases
    let mut observer = observer_start;
    let mut y_rebases = 0usize;
    let steps = 40;
    for _s in 1..=steps {
        let dy = 38_200.0 / steps as f64;
        observer = observer.translate_m([0.0, dy, 0.0]);
        let world_poses = [inst_pose];
        if let Some(delta) = rebase_floating_origin_xyz(
            &mut origin,
            &observer,
            DEFAULT_OCS_REBASE_THRESHOLD_M,
            OcsXyzRebaseTargets {
                gpu_tile_origins_f32: &mut tiles,
                instance_matrices_f32: &mut mats,
                instance_world_poses: Some(&world_poses),
                physics_collider_origins_f32: &mut colliders,
                extra_positions_f32: &mut extras,
            },
        ) {
            if delta.delta_cell[1] != 0 {
                y_rebases += 1;
            }
            assert_eq!(delta.regime, OcsCosmicRegime::GalacticMilkyWay);
        }
    }
    assert!(y_rebases >= 20, "expected >= 20 Y-axis rebases, got {y_rebases}");
    // All four target buffers remain synchronized within < 1 mm of authoritative poses
    let exp_tile = tile_pose.relative_to_f32(&origin);
    let exp_inst = inst_pose.relative_to_f32(&origin);
    for axis in 0..3 {
        assert!((tiles[0][axis] - exp_tile[axis]).abs() < 1.0e-3);
        assert!((colliders[0][axis] - exp_tile[axis]).abs() < 1.0e-3);
        assert!((mats[0][3][axis] - exp_inst[axis]).abs() < 1.0e-3);
    }
}

#[test]
fn atomic_xyz_rebase_guards_subthreshold_and_non_finite_inputs() {
    let mut origin = OcsGalacticPose64::zero();
    let mut tiles = [[1.0_f32, 2.0, 3.0]];
    let mut colliders = [[4.0_f32, 5.0, 6.0]];
    let mut extras = [[7.0_f32, 8.0, 9.0]];
    let mut mats = [identity_mat()];

    let near = OcsGalacticPose64::from_local_enu_m([100.0, 100.0, 100.0], 0.0);
    assert!(rebase_floating_origin_xyz(
        &mut origin,
        &near,
        512.0,
        OcsXyzRebaseTargets {
            gpu_tile_origins_f32: &mut tiles,
            instance_matrices_f32: &mut mats,
            instance_world_poses: None,
            physics_collider_origins_f32: &mut colliders,
            extra_positions_f32: &mut extras,
        },
    )
    .is_none());

    let mut bad = near;
    bad.local_residual_m[1] = f64::NAN;
    assert!(rebase_floating_origin_xyz(
        &mut origin,
        &bad,
        10.0,
        OcsXyzRebaseTargets {
            gpu_tile_origins_f32: &mut tiles,
            instance_matrices_f32: &mut mats,
            instance_world_poses: None,
            physics_collider_origins_f32: &mut colliders,
            extra_positions_f32: &mut extras,
        },
    )
    .is_none());
    assert_eq!(origin, OcsGalacticPose64::zero());
    assert_eq!(tiles[0], [1.0, 2.0, 3.0]);
    assert_eq!(colliders[0], [4.0, 5.0, 6.0]);
    assert_eq!(extras[0], [7.0, 8.0, 9.0]);
}

#[test]
fn from_ecef_with_split_origin_preserves_sub_mm_roundtrip_at_sgr_a() {
    let cotter = OcsDatumAnchor::from_gda2020_ahd(-35.325045, 148.951647, 480.12);
    let ecef = cotter.enu_to_ecef_m([100.0, -200.0, 12.5]);
    let sgr_cell = [-246_432_000_000_000_000_i64, 0, 625];
    let pose = OcsGalacticPose64::from_ecef_with_split_origin(
        ecef,
        1_794_787_200.0,
        [88_500_030_005.59, 108_798_923_991.08, 47_161_666_865.26],
        sgr_cell,
        [0.125, -0.25, 0.5],
    );
    let back = pose.to_ecef();
    assert!((back.x - ecef.x).abs() < 1.0e-3);
    assert!((back.y - ecef.y).abs() < 1.0e-3);
    assert!((back.z - ecef.z).abs() < 1.0e-3);
    assert_eq!(pose.regime(), OcsCosmicRegime::GalacticMilkyWay);
}
