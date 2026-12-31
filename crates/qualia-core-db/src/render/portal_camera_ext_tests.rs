//! Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0.
//!
//! Unit tests for `portal_camera_ext`.

use super::*;

#[test]
fn hor_plus_preserves_52_deg_horizontal_fov_on_portrait_mobile() {
    let aspect_portrait = 360.0_f32 / 800.0;
    let tan_y = compute_hor_plus_tan_half_fov_y(45.0, 52.0, aspect_portrait);
    let horiz_fov_deg = 2.0 * (tan_y * aspect_portrait).atan().to_degrees();
    assert!(
        (horiz_fov_deg - 52.0).abs() < 0.05,
        "expected >= 52 deg portrait horizontal FOV, got {horiz_fov_deg}"
    );

    let aspect_desktop = 16.0_f32 / 9.0;
    let tan_y_desktop = compute_hor_plus_tan_half_fov_y(45.0, 52.0, aspect_desktop);
    assert!((tan_y_desktop - (22.5_f32.to_radians()).tan()).abs() < 1.0e-5);
}

#[test]
fn pose_6dof_camera_pose_vectors_near_plane_and_screen_ray_align() {
    let cam = CameraState::default();
    let mut ext = ExtendedCameraSettings::default();
    let half_roll = 0.5 * 30.0_f32.to_radians();
    let q = [0.0, 0.0, half_roll.sin(), half_roll.cos()];
    ext.set_pose_6dof([10.0, 2.0, -4.0], q, 60.0)
        .expect("valid unit quaternion");
    assert_eq!(ext.set_near_plane_m(25_000.0, 0.01), Some(25_000.0));
    assert!((ext.effective_near_plane(&cam) - 25_000.0).abs() < 1.0e-3);

    let vecs = camera_pose_vectors(&cam, &ext);
    assert_eq!(&vecs[0..3], &[10.0, 2.0, -4.0]);
    assert!((vecs[5] + 1.0).abs() < 1.0e-5);
    assert!(
        (vecs[6] + 0.5).abs() < 1.0e-4,
        "30 deg roll tilts +Y up toward -X: {vecs:?}"
    );

    let vp = effective_view_projection(&cam, &ext, 360.0 / 800.0);
    let (eye, fwd, _up, _tgt) = effective_eye_forward_up_target(&cam, &ext);
    let ray = unproject_screen_ray_from_vp(vp, eye, fwd, 180.0, 400.0, 360, 800);
    assert!((ray[3]).abs() < 1.0e-4);
    assert!((ray[4]).abs() < 1.0e-4);
    assert!(
        (ray[5] + 1.0).abs() < 1.0e-4,
        "center ray must point down -Z: {ray:?}"
    );
}

#[test]
fn set_far_plane_accepts_positive_infinity_and_rejects_neg_inf_and_nan() {
    let mut ext = ExtendedCameraSettings::default();
    assert!(ext.set_far_plane(f32::INFINITY));
    assert_eq!(ext.far_plane, 1.0e9);

    ext.far_plane = 500.0;
    assert!(!ext.set_far_plane(f32::NEG_INFINITY));
    assert_eq!(ext.far_plane, 500.0);
    assert!(!ext.set_far_plane(f32::NAN));
    assert_eq!(ext.far_plane, 500.0);
}

#[test]
fn reverse_z_infinite_maps_near_to_one_lunar_positive_and_unprojects_ray() {
    let cam = CameraState::default();
    let mut ext = ExtendedCameraSettings::default();
    ext.set_pose_6dof([0.0, 0.0, 0.0], [0.0, 0.0, 0.0, 1.0], 60.0)
        .expect("identity quat");
    ext.set_near_plane_m(0.1, 0.01);
    ext.reverse_z_infinite = true;

    let vp = effective_view_projection(&cam, &ext, 16.0 / 9.0);
    let clip_z_near = vp[2][2] * (-0.1) + vp[3][2];
    let clip_w_near = vp[2][3] * (-0.1) + vp[3][3];
    assert!((clip_z_near / clip_w_near - 1.0).abs() < 1e-6);

    let clip_z_moon = vp[2][2] * (-3.844e8_f32) + vp[3][2];
    let clip_w_moon = vp[2][3] * (-3.844e8_f32) + vp[3][3];
    assert!(clip_z_moon / clip_w_moon > 0.0);

    let ray = unproject_screen_ray_from_vp_with_reverse_z(
        vp,
        [0.0, 0.0, 0.0],
        [0.0, 0.0, -1.0],
        640.0,
        360.0,
        1280,
        720,
        true,
    );
    assert!(ray[3].abs() < 1e-4 && ray[4].abs() < 1e-4 && (ray[5] + 1.0).abs() < 1e-4);
}
