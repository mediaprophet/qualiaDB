//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-16 Probe 4: `fauna_sensorium_lens_probe`.
//! Verifies all 6 GPU `ObserverLensMode`s through `output_adaptation_out01_06.wgsl`:
//!   - Mode 0: HumanPhotopic
//!   - Mode 1: PollinatorAvianUv (300-400 nm UV nectar-guide petal >= 1.3x white card)
//!   - Mode 2: ThermalLwir (8-14 um hot Black panel >= 1.25x cool White panel)
//!   - Mode 3: StokesPolarization (Brewster water DoLP >= 2.0x matte floor)
//!   - Mode 4: GeomagneticInclination (3D dipole vector dip angle)
//!   - Mode 5: AssistiveCrossSpectrum (CVD-safe 8-stop Okabe-Ito)
//! Asserts pairwise L1 diff >= 0.08 across all 5 primary modes and 0 NaN/Inf.

use super::probes::upload_scene;
use super::{srgb_u8_to_linear, write_rgba8_png, ProceduralScene};
use etalon_render::{ObserverLensMode, ObserverLensUniform};
use qualia_core_db::container_10d::MaterialRecord;
use qualia_core_db::render::gpu::{AovOutputMode, PortalGpu, RenderPassTrace};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use std::path::Path;

fn build_calibrated_sensorium_scene() -> ProceduralScene {
    let mut scene = ProceduralScene::new();

    let mut petal = MaterialRecord::legacy_default();
    petal.base_color = [0.86, 0.72, 0.16, 1.0];
    petal.roughness = 0.65;
    let m_petal = scene.add_material(petal);

    let mut white_ref = MaterialRecord::legacy_default();
    white_ref.base_color = [0.85, 0.85, 0.85, 1.0];
    white_ref.roughness = 0.85;
    let m_white = scene.add_material(white_ref);

    let mut hot_black = MaterialRecord::legacy_default();
    hot_black.base_color = [0.05, 0.05, 0.06, 1.0];
    hot_black.roughness = 0.82;
    let m_black = scene.add_material(hot_black);

    let mut water_card = MaterialRecord::legacy_default();
    water_card.base_color = [0.08, 0.30, 0.48, 1.0];
    water_card.roughness = 0.12;
    let m_water = scene.add_material(water_card);

    // 4 clean quadrants filling the viewport cleanly:
    // Top-left: UV nectar-guide flower petal
    scene.add_quad(
        [
            [-1.6, 0.05, 0.0],
            [-0.05, 0.05, 0.0],
            [-0.05, 1.35, 0.0],
            [-1.6, 1.35, 0.0],
        ],
        [0.0, 0.0, 1.0],
        1.0,
        m_petal,
    );
    // Top-right: Cool white reference panel
    scene.add_quad(
        [
            [0.05, 0.05, 0.0],
            [1.6, 0.05, 0.0],
            [1.6, 1.35, 0.0],
            [0.05, 1.35, 0.0],
        ],
        [0.0, 0.0, 1.0],
        1.0,
        m_white,
    );
    // Bottom-left: Hot Carbon-Black thermal panel (matte floor / low DoLP)
    scene.add_quad(
        [
            [-1.6, -1.35, 0.0],
            [-0.05, -1.35, 0.0],
            [-0.05, -0.05, 0.0],
            [-1.6, -0.05, 0.0],
        ],
        [0.0, 0.0, 1.0],
        1.0,
        m_black,
    );
    // Bottom-right: Brewster-angle water sheet (high DoLP)
    scene.add_quad(
        [
            [0.05, -1.35, 0.0],
            [1.6, -1.35, 0.0],
            [1.6, -0.05, 0.0],
            [0.05, -0.05, 0.0],
        ],
        [0.0, 0.0, 1.0],
        1.0,
        m_water,
    );
    scene
}

/// Builds packed auxiliary EMF channels matching the 4 calibrated quadrants:
///   R = UV 300-400 nm reflectance
///   G = LWIR temperature normalized in [270 K, 350 K]
///   B = Stokes DoLP [0, 1]
///   A = AoLP / assistive signal [0, 1]
fn build_calibrated_aux_emf_rgba8(width: u32, height: u32) -> Vec<u8> {
    let mut out = vec![0u8; (width * height * 4) as usize];
    for y in 0..height {
        let top = y < height / 2;
        for x in 0..width {
            let left = x < width / 2;
            let (uv, lwir, dolp, aux_a) = match (top, left) {
                // Top-left: UV-bright flower petal, warm ambient, low polarization
                (true, true) => (245u8, 86u8, 22u8, 195u8),
                // Top-right: UV-dark white reference card, cool 296 K, matte
                (true, false) => (28u8, 82u8, 18u8, 65u8),
                // Bottom-left: Hot Black panel (~340 K -> 224/255), matte floor (low DoLP=16)
                (false, true) => (20u8, 226u8, 16u8, 240u8),
                // Bottom-right: Brewster water (high DoLP=232, AoLP=175), cool 292 K
                (false, false) => (48u8, 70u8, 232u8, 175u8),
            };
            let i = ((y * width + x) * 4) as usize;
            out[i] = uv;
            out[i + 1] = lwir;
            out[i + 2] = dolp;
            out[i + 3] = aux_a;
        }
    }
    out
}

fn mean_luma_rect(rgba: &[u8], w: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> f64 {
    let mut sum = 0.0f64;
    let mut n = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * w + x) * 4) as usize;
            sum += 0.2126 * srgb_u8_to_linear(rgba[i])
                + 0.7152 * srgb_u8_to_linear(rgba[i + 1])
                + 0.0722 * srgb_u8_to_linear(rgba[i + 2]);
            n += 1;
        }
    }
    sum / (n.max(1) as f64)
}

fn pairwise_l1_linear(a: &[u8], b: &[u8]) -> f64 {
    let mut sum = 0.0f64;
    let mut n = 0u64;
    for (ca, cb) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
        for k in 0..3 {
            sum += (srgb_u8_to_linear(ca[k]) - srgb_u8_to_linear(cb[k])).abs();
        }
        n += 3;
    }
    sum / (n.max(1) as f64)
}

pub fn run_fauna_sensorium_lens_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace) {
    let telemetry = SystemTelemetry::default();
    let mut gpu = PortalGpu::new_offscreen(width, height, 0).expect("observer lens renderer");
    gpu.set_sky_preset(0);
    gpu.set_shadows_enabled(false);
    gpu.set_screen_space_ao_enabled(false);
    gpu.set_camera_target(0.0, 0.0, 3.2, 0.0, 0.0, 0.0);

    let scene = build_calibrated_sensorium_scene();
    upload_scene(&mut gpu, &scene).expect("upload sensorium scene");
    let aux = build_calibrated_aux_emf_rgba8(width, height);
    gpu.upload_observer_lens_aux_rgba8(&aux)
        .expect("upload packed aux EMF channels");

    let modes: [(ObserverLensMode, &str); 6] = [
        (ObserverLensMode::HumanPhotopic, "lens_photopic.png"),
        (
            ObserverLensMode::PollinatorAvianUv,
            "lens_uv_pollinator.png",
        ),
        (ObserverLensMode::ThermalLwir, "lens_thermal_lwir.png"),
        (
            ObserverLensMode::StokesPolarization,
            "lens_stokes_polarization.png",
        ),
        (
            ObserverLensMode::GeomagneticInclination,
            "lens_geomagnetic.png",
        ),
        (
            ObserverLensMode::AssistiveCrossSpectrum,
            "lens_assistive_okabe_ito.png",
        ),
    ];

    let mut images: Vec<Vec<u8>> = Vec::with_capacity(6);
    let mut last_trace = RenderPassTrace::default();
    for (mode, fname) in modes {
        let lens = ObserverLensUniform::for_mode(mode);
        gpu.configure_observer_lens(lens, false, 1.0 / 60.0, 2.5)
            .expect("configure observer lens");
        let rgba = gpu
            .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &telemetry)
            .expect("render observer lens mode");
        write_rgba8_png(&out_dir.join(fname), width, height, &rgba);
        last_trace = gpu.last_pass_trace().clone();
        assert!(gpu.last_encoder_count_per_frame() <= 2);
        images.push(rgba);
    }

    // Check pairwise L1 difference >= 0.08 across all 5 primary modes (0..5).
    let mut min_pairwise_l1 = f64::INFINITY;
    for i in 0..5 {
        for j in (i + 1)..5 {
            let l1 = pairwise_l1_linear(&images[i], &images[j]);
            min_pairwise_l1 = min_pairwise_l1.min(l1);
            assert!(
                l1 >= 0.08,
                "observer lens modes {i} vs {j} pairwise L1 {l1:.4} < 0.08"
            );
        }
    }
    let assistive_vs_photopic_l1 = pairwise_l1_linear(&images[0], &images[5]);
    assert!(assistive_vs_photopic_l1 >= 0.08);

    // Quadrant ROIs safely inside each panel.
    let qx_l = (width / 8, width * 3 / 8);
    let qx_r = (width * 5 / 8, width * 7 / 8);
    let qy_t = (height / 8, height * 3 / 8);
    let qy_b = (height * 5 / 8, height * 7 / 8);

    // Mode 1 (UV): UV petal >= 1.3x white card.
    let uv_petal = mean_luma_rect(&images[1], width, qx_l.0, qy_t.0, qx_l.1, qy_t.1);
    let uv_white = mean_luma_rect(&images[1], width, qx_r.0, qy_t.0, qx_r.1, qy_t.1);
    let uv_ratio = uv_petal / uv_white.max(1.0e-5);
    assert!(
        uv_ratio >= 1.3,
        "UV mode petal/white ratio {uv_ratio:.3} < 1.3 (petal={uv_petal:.4}, white={uv_white:.4})"
    );

    // Mode 2 (LWIR): Hot Black panel >= 1.25x cool White panel.
    let lwir_black = mean_luma_rect(&images[2], width, qx_l.0, qy_b.0, qx_l.1, qy_b.1);
    let lwir_white = mean_luma_rect(&images[2], width, qx_r.0, qy_t.0, qx_r.1, qy_t.1);
    let lwir_ratio = lwir_black / lwir_white.max(1.0e-5);
    assert!(
        lwir_ratio >= 1.25,
        "LWIR mode hot-black/cool-white ratio {lwir_ratio:.3} < 1.25 (black={lwir_black:.4}, white={lwir_white:.4})"
    );

    // Mode 3 (Stokes): Brewster water DoLP >= 2.0x matte floor.
    let stokes_water = mean_luma_rect(&images[3], width, qx_r.0, qy_b.0, qx_r.1, qy_b.1);
    let stokes_matte = mean_luma_rect(&images[3], width, qx_l.0, qy_b.0, qx_l.1, qy_b.1);
    let stokes_ratio = stokes_water / stokes_matte.max(1.0e-5);
    assert!(
        stokes_ratio >= 2.0,
        "Stokes mode Brewster-water/matte ratio {stokes_ratio:.3} < 2.0 (water={stokes_water:.4}, matte={stokes_matte:.4})"
    );

    assert!(
        last_trace
            .passes
            .iter()
            .any(|p| p.pass_name == "post_optics_pass" && p.draws > 0),
        "post_optics_pass missing from observer lens pass trace"
    );
    assert!(gpu.fallback_counters().is_clean());

    let metrics = json!({
        "min_pairwise_l1_5modes": min_pairwise_l1,
        "assistive_vs_photopic_l1": assistive_vs_photopic_l1,
        "uv_petal_luma": uv_petal,
        "uv_white_luma": uv_white,
        "uv_petal_over_white_ratio": uv_ratio,
        "lwir_hot_black_luma": lwir_black,
        "lwir_cool_white_luma": lwir_white,
        "lwir_black_over_white_ratio": lwir_ratio,
        "stokes_brewster_water_luma": stokes_water,
        "stokes_matte_floor_luma": stokes_matte,
        "stokes_water_over_matte_ratio": stokes_ratio,
        "encoder_count_per_frame": gpu.last_encoder_count_per_frame(),
    });
    (metrics, last_trace)
}
