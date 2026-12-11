//! Adapter-backed GPU pixel qualification for water surface and shoreline foam.

use super::*;
use crate::render::gpu::water::{
    WATER_QUALITY_BALANCED, WATER_QUALITY_CINEMATIC, WATER_QUALITY_LOWER,
};

#[test]
#[serial_test::serial(gpu)]
fn native_water_surface_renders_with_depth_blending() {
    if !crate::wgsl_forge::test_gpu_available() {
        return;
    }

    let mut renderer = PortalGpu::new_offscreen(64, 64, 0).expect("native offscreen renderer");
    renderer.set_clear_color(0.0, 0.0, 0.0, 1.0);

    // Deep water color: [0.05, 0.25, 0.65], alpha 0.8
    renderer.set_water_surface([0.05, 0.25, 0.65], 0.8, 0.05, 2.0);
    renderer.set_water_quality(WATER_QUALITY_BALANCED);

    // Camera-facing water quad
    let positions = [
        [-5.0, 0.0, -5.0],
        [5.0, 0.0, -5.0],
        [5.0, 0.0, 5.0],
        [-5.0, 0.0, 5.0],
    ];
    let indices = [0, 1, 2, 0, 2, 3];

    renderer
        .upload_water_geometry(&positions, &indices)
        .expect("upload water geometry");

    renderer
        .render(0.0, &SystemTelemetry::default())
        .expect("render water frame");

    let mut rgba = vec![0u8; renderer.required_rgba8_bytes()];
    renderer.read_rgba8_into(&mut rgba).expect("readback");

    let center_idx = (32 * 64 + 32) * 4;
    let r = rgba[center_idx];
    let g = rgba[center_idx + 1];
    let b = rgba[center_idx + 2];
    let a = rgba[center_idx + 3];

    assert_eq!(a, 255);
    assert!(
        b > 30,
        "water surface must produce visible blue radiance, got b={b}"
    );
    assert!(
        b > r,
        "blue channel must dominate over red on water surface, got r={r}, b={b}"
    );
    assert!(
        g > r,
        "green channel must reflect water tint, got r={r}, g={g}"
    );
}

#[test]
#[serial_test::serial(gpu)]
fn native_water_shoreline_foam_and_quality_tiers() {
    if !crate::wgsl_forge::test_gpu_available() {
        return;
    }

    let mut renderer = PortalGpu::new_offscreen(64, 64, 0).expect("native offscreen renderer");
    renderer.set_clear_color(0.0, 0.0, 0.0, 1.0);

    let positions = [
        [-5.0, 0.0, -5.0],
        [5.0, 0.0, -5.0],
        [5.0, 0.0, 5.0],
        [-5.0, 0.0, 5.0],
    ];
    let indices = [0, 1, 2, 0, 2, 3];

    renderer
        .upload_water_geometry(&positions, &indices)
        .expect("upload water geometry");

    // Pass 1: Lower quality (zero reflection, low foam)
    renderer.set_water_surface([0.1, 0.2, 0.5], 0.7, 0.0, 0.0);
    renderer.set_water_quality(WATER_QUALITY_LOWER);
    renderer
        .render(0.0, &SystemTelemetry::default())
        .expect("render lower quality");

    let mut rgba_lower = vec![0u8; renderer.required_rgba8_bytes()];
    renderer
        .read_rgba8_into(&mut rgba_lower)
        .expect("readback lower");

    // Pass 2: Cinematic quality (high reflection, high shoreline foam response)
    renderer.set_water_quality(WATER_QUALITY_CINEMATIC);
    renderer
        .render(0.0, &SystemTelemetry::default())
        .expect("render cinematic quality");

    let mut rgba_cinematic = vec![0u8; renderer.required_rgba8_bytes()];
    renderer
        .read_rgba8_into(&mut rgba_cinematic)
        .expect("readback cinematic");

    let center_idx = (32 * 64 + 32) * 4;
    let b_lower = rgba_lower[center_idx + 2];
    let b_cinematic = rgba_cinematic[center_idx + 2];

    assert!(
        b_lower > 10 && b_cinematic > 10,
        "both quality tiers must produce valid rendered pixels, got lower={b_lower}, cinematic={b_cinematic}"
    );
}

#[test]
#[serial_test::serial(gpu)]
fn native_water_obstacles_wakes_weather_and_emf_bands_render() {
    use crate::render::water_surface::{
        AquaEnvironmentUniform, AquaObstacle, AquaRegime, AquaWake, EmfSpectrumBand,
    };

    if !crate::wgsl_forge::test_gpu_available() {
        return;
    }

    let mut renderer = PortalGpu::new_offscreen(64, 64, 0).expect("native offscreen renderer");
    renderer.set_clear_color(0.0, 0.0, 0.0, 1.0);

    let positions = [
        [-6.0, 0.0, -6.0],
        [6.0, 0.0, -6.0],
        [6.0, 0.0, 6.0],
        [-6.0, 0.0, 6.0],
    ];
    let indices = [0, 1, 2, 0, 2, 3];
    renderer
        .upload_water_geometry(&positions, &indices)
        .expect("upload water geometry");

    renderer.set_water_regime(AquaRegime::RushingWater, Some(0.25));
    let pier = AquaObstacle::bridge_pier([0.0, 0.0], 2.0, 0.5, 1.8, [1.0, 0.25]).unwrap();
    let rock = AquaObstacle::boulder([2.0, -1.0], -0.2, 0.85).unwrap();
    renderer.set_water_obstacles(&[pier, rock]);
    let splash = AquaWake::radial_splash([-1.5, 1.0], 0.1, 0.5, 0.06).unwrap();
    let vessel = AquaWake::kelvin_wake([1.0, 1.5], [2.2, 0.4], 0.45, 0.07, 0.5).unwrap();
    renderer.set_water_wakes(&[splash, vessel]);
    renderer.set_water_weather(0.65, 9.0, 0.55, 0.4).unwrap();
    renderer.set_water_cascade(1.2, -1.5, 3.0).unwrap();

    renderer
        .render(0.45, &SystemTelemetry::default())
        .expect("render rushing water with bridge pier and rock");
    let mut rgba_vis = vec![0u8; renderer.required_rgba8_bytes()];
    renderer
        .read_rgba8_into(&mut rgba_vis)
        .expect("readback visible");

    renderer.set_water_environment(AquaEnvironmentUniform::eucalyptus_blackwater());
    renderer
        .set_water_emf_band(EmfSpectrumBand::ThermalInfrared, 0.5, 0.0)
        .expect("set thermal IR EMF band");
    renderer
        .render(0.6, &SystemTelemetry::default())
        .expect("render thermal IR EMF band");
    let mut rgba_ir = vec![0u8; renderer.required_rgba8_bytes()];
    renderer
        .read_rgba8_into(&mut rgba_ir)
        .expect("readback thermal IR");

    let center_idx = (32 * 64 + 32) * 4;
    assert_eq!(rgba_vis[center_idx + 3], 255);
    assert_eq!(rgba_ir[center_idx + 3], 255);
    assert!(
        rgba_vis[center_idx + 1] > 10 || rgba_vis[center_idx + 2] > 10,
        "visible obstacle/wake frame must emit non-black radiance"
    );
    assert_ne!(
        &rgba_vis[center_idx..center_idx + 3],
        &rgba_ir[center_idx..center_idx + 3],
        "Thermal IR EMF lens must shift spectral response relative to Photopic Visible"
    );
}
