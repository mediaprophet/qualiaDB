// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for `ocs_geodesy` (`f64 -> f32` floating-origin precision and hierarchical OCS frames).

use super::*;

#[test]
fn ocs_floating_origin_50km_by_100km_travel_under_one_millimetre_error() {
    let mut origin = OcsFloatingOrigin64::new([0.0, 0.0, 480.0]);
    let identity = [
        [1.0_f32, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let fixed_landmark_world = [12.345_f64, 480.25, -7.89];
    let mut landmark_mat = identity;
    let mut active_mat = identity;
    let mut near_field_world = [18.75_f64, 5.5, 476.25];
    origin.rebase_instance_matrices_from_world_f64(
        &[fixed_landmark_world],
        core::slice::from_mut(&mut landmark_mat),
    );
    origin.rebase_instance_matrices_from_world_f64(
        &[near_field_world],
        core::slice::from_mut(&mut active_mat),
    );

    let steps = 400;
    for i in 1..=steps {
        let t = i as f64 / steps as f64;
        let cam_world = [50_000.0 * t, 100_000.0 * t, 480.0 + 1_200.0 * t];
        let next_near = [cam_world[0] + 18.75, cam_world[1] + 5.5, cam_world[2] - 3.75];
        active_mat[3][0] += (next_near[0] - near_field_world[0]) as f32;
        active_mat[3][1] += (next_near[1] - near_field_world[1]) as f32;
        active_mat[3][2] += (next_near[2] - near_field_world[2]) as f32;
        near_field_world = next_near;
        if let Some(delta) = origin.recenter_quantized_if_needed(cam_world) {
            origin.rebase_instance_matrices_from_world_f64(
                &[fixed_landmark_world],
                core::slice::from_mut(&mut landmark_mat),
            );
            OcsFloatingOrigin64::apply_rebase_to_instance_matrices(
                core::slice::from_mut(&mut active_mat),
                &delta,
            );
        }
        let cam_rel = origin.to_render_f32(cam_world);
        let rel_norm =
            (cam_rel[0] * cam_rel[0] + cam_rel[1] * cam_rel[1] + cam_rel[2] * cam_rel[2]).sqrt();
        assert!(rel_norm <= 512.0, "render offset {rel_norm} exceeded 512 m");
        let recovered = origin.from_render_f32(cam_rel);
        for axis in 0..3 {
            assert!((recovered[axis] - cam_world[axis]).abs() < 0.001);
        }
    }
    assert!(origin.rebase_count >= 150);
    // Active near-field matrix updated by exact f32 delta stays < 1 mm after 150+ rebases
    let active_rec = origin.from_render_f32([active_mat[3][0], active_mat[3][1], active_mat[3][2]]);
    for axis in 0..3 {
        assert!((active_rec[axis] - near_field_world[axis]).abs() < 0.001);
    }
    // Re-approaching landmark regenerates exact sub-mm offset from f64 pose
    origin.recenter_quantized_if_needed(fixed_landmark_world);
    origin.rebase_instance_matrices_from_world_f64(
        &[fixed_landmark_world],
        core::slice::from_mut(&mut landmark_mat),
    );
    let landmark_rec =
        origin.from_render_f32([landmark_mat[3][0], landmark_mat[3][1], landmark_mat[3][2]]);
    for axis in 0..3 {
        assert!((landmark_rec[axis] - fixed_landmark_world[axis]).abs() < 0.001);
    }
}

#[test]
fn ocs_enu_ecef_icrf_galactic_roundtrip_sub_millimetre() {
    let cotter = OcsDatumAnchor::from_gda2020_ahd(-35.3219, 148.9394, 468.5);
    let local_enu = [1_250.4, -3_420.8, 42.15];
    let (lat, lon, ahd) = cotter.enu_to_geodetic_ahd(local_enu);
    let enu_back = cotter.geodetic_ahd_to_enu_m(lat, lon, ahd);
    for axis in 0..3 {
        assert!((enu_back[axis] - local_enu[axis]).abs() < 1.0e-4);
    }
    let ecef = cotter.enu_to_ecef_m(local_enu);
    let earth_icrf = [1.471e11, 2.5e10, 1.08e10];
    let sun_gal = [-8.122e3 * 3.085_677_58e16, 0.0, 20.8 * 3.085_677_58e16];
    let t_unix = 1_766_827_200.0;
    // Flat 1 AU ECEF <-> ICRF round-trip stays < 1 mm (f64 ULP ~0.03 mm at 1 AU)
    let icrf_1au = ecef_to_heliocentric_icrf_m(ecef, t_unix, earth_icrf);
    let ecef_1au = heliocentric_icrf_to_ecef_m(icrf_1au, t_unix, earth_icrf);
    assert!((ecef_1au.x - ecef.x).abs() < 1.0e-3);
    assert!((ecef_1au.y - ecef.y).abs() < 1.0e-3);
    assert!((ecef_1au.z - ecef.z).abs() < 1.0e-3);
    // Hierarchical Galactic pose preserves < 1 mm precision at 8.122 kpc (2.5e20 m)
    let gal_pose = OcsGalacticPose64::from_ecef(ecef, t_unix, earth_icrf, sun_gal);
    let ecef_back = gal_pose.to_ecef();
    assert!((ecef_back.x - ecef.x).abs() < 1.0e-3);
    assert!((ecef_back.y - ecef.y).abs() < 1.0e-3);
    assert!((ecef_back.z - ecef.z).abs() < 1.0e-3);
    let inv = geodesic_inverse(-35.3219, 148.9394, -33.8688, 151.2093);
    assert!(inv.distance_m > 240_000.0 && inv.distance_m < 270_000.0);
    let dir = geodesic_direct(-35.3219, 148.9394, inv.initial_bearing_deg, inv.distance_m);
    assert!((dir.lat_deg - (-33.8688)).abs() < 1.0e-5);
    assert!((dir.lon_deg - 151.2093).abs() < 1.0e-5);
}
