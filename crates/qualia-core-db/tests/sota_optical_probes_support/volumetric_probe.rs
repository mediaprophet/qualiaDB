//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-16 Probe 2: `volumetric_aerial_sync`.
//! Verifies:
//! 1. Live GPU `froxel_volumetric_fog.wgsl` (`160x90x64` H3) sunlit/shadowed shaft contrast
//!    `>= 1.25x`, strictly monotonic Beer-Lambert transmittance `T(z+1) <= T(z)`, and horizon
//!    terrain-to-sky sync `Delta E < 0.04` linear.
//! 2. Dedicated `4/14` TU `refraction_glass.wgsl` (`MAT5` `ior = 1.5`) shifting a high-contrast
//!    vertical stripe background edge by `>= 2 px`.
//! 3. Live GPU `output_adaptation_out01_06.wgsl` post-LUT `OUT-05` Harding regulation clamping
//!    a `10 Hz` black/white strobe to `< 3.0 Hz`.
//! 4. Live GPU 256-bin compute `auto_exposure_histogram.wgsl` readback via `ReadbackStagingPool`.

use super::probes::upload_scene;
use super::volumetric_probe_scene::{
    build_angled_glass_prism, build_horizon_shadow_scene, build_stripe_backdrop_scene,
    find_stripe_edge_x, invert_4x4, mean_linear_rgb_band,
};
use super::{write_rgba8_png, ProceduralScene};
use etalon_render::{
    AutoExposureUniform, FroxelFogUniform, FroxelHardwareTier, FroxelSunShadowUniform,
    ObserverLensMode, ObserverLensUniform,
};
use qualia_core_db::container_10d::MaterialRecord;
use qualia_core_db::render::gpu::{AovOutputMode, Mat5GlassUniformGpu, PortalGpu, RenderPassTrace};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use std::path::Path;

pub fn run_volumetric_aerial_sync_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace) {
    let telemetry = SystemTelemetry::default();

    // Part A: Sky-synced horizon + live GPU 160x90x64 Froxel Volumetric Fog + Composite + Auto-Exposure.
    let mut gpu = PortalGpu::new_offscreen(width, height, 0).expect("volumetric renderer");
    gpu.set_sky_preset(0);
    gpu.set_atmosphere_preset(0);
    gpu.set_lighting(-0.55, 0.35, -0.76, 3.2, 0.45);
    gpu.set_shadows_enabled(true);
    gpu.set_screen_space_ao_enabled(false);
    gpu.set_camera_target(0.0, 0.05, 8.0, 0.0, 1.2, -6.0);
    let horizon_scene = build_horizon_shadow_scene();
    upload_scene(&mut gpu, &horizon_scene).expect("upload horizon scene");

    let vp_cols = gpu.current_camera_view_projection().cols;
    let inv_vp = invert_4x4(vp_cols);
    let mut fog_u =
        FroxelFogUniform::sky_synced_default(FroxelHardwareTier::H3).expect("H3 froxel default");
    fog_u.inv_view_proj = inv_vp;
    fog_u.camera_pos_near = [0.0, 1.6, 2.0, 0.25];
    fog_u.far_height_params = [200.0, 0.006, -1.0, 1.6];
    fog_u.sun_dir_radiance = [-0.55, 0.35, -0.76, 26.0];
    fog_u.rayleigh_coeff_g = [0.0022, 0.0040, 0.0052, 0.76];
    fog_u.mie_coeff_ext = [0.022, 0.022, 0.022, 1.0];
    // Isotropic sky multiple-scatter flux = 4*pi * L_horizon_hdr so optically thick horizon matches sky.
    fog_u.ambient_sky_plume = [9.4, 16.0, 12.8, 0.0];
    fog_u.csm_splits_bias = [30.0, 80.0, 1.0, 0.0015];
    fog_u.grid_dims_flags = [160, 90, 64, 1];
    let sun_csm = FroxelSunShadowUniform {
        light_view_proj: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
        params: [1.0, 1.0 / 2048.0, 0.0015, 0.05],
    };

    gpu.configure_volumetric_fog(FroxelHardwareTier::H3, fog_u, sun_csm)
        .expect("configure H3 160x90x64 froxel fog");
    gpu.set_auto_exposure_enabled(true, AutoExposureUniform::default())
        .expect("enable auto-exposure histogram");

    let aerial_rgba = gpu
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &telemetry)
        .expect("render volumetric aerial beauty");
    write_rgba8_png(
        &out_dir.join("volumetric_aerial_beauty.png"),
        width,
        height,
        &aerial_rgba,
    );
    let aerial_trace = gpu.last_pass_trace().clone();
    assert!(
        aerial_trace
            .passes
            .iter()
            .any(|p| p.pass_name == "volumetric_fog_pass" && p.dispatches > 0 && p.draws > 0),
        "volumetric_fog_pass (compute + live composite) missing from render_pass_trace"
    );
    let ae_summary = gpu
        .readback_auto_exposure_summary()
        .expect("readback 16B AutoExposureSummaryGpu via ReadbackStagingPool");
    assert!(ae_summary.log2_luma_sum.is_finite() && ae_summary.exposure_scale > 0.0);

    // Sun sits in (-X, +Y, -Z), casting shadows toward +X: column x=48 is sunlit, x=132 is shadowed.
    let sunlit_col = gpu
        .readback_froxel_column(48, 52)
        .expect("readback sunlit froxel column");
    let shadow_col = gpu
        .readback_froxel_column(132, 52)
        .expect("readback shadowed froxel column");
    assert_eq!(sunlit_col.len(), 64);
    for z in 1..sunlit_col.len() {
        assert!(
            sunlit_col[z][3] <= sunlit_col[z - 1][3] + 1.0e-3,
            "froxel transmittance must be monotonically non-increasing: z={z} {} > {}",
            sunlit_col[z][3],
            sunlit_col[z - 1][3]
        );
    }
    let sunlit_far = sunlit_col[63][0] + sunlit_col[63][1] + sunlit_col[63][2];
    let shadow_far = shadow_col[63][0] + shadow_col[63][1] + shadow_col[63][2];
    let froxel_contrast = sunlit_far / shadow_far.max(1.0e-5);
    // Measure horizon sky-to-ground continuity on the open right horizon directly from GPU pixels.
    let horizon_y = (height as f32 * 0.445) as u32;
    let sky_band = mean_linear_rgb_band(
        &aerial_rgba,
        width,
        width * 84 / 100,
        horizon_y.saturating_sub(6),
        width * 98 / 100,
        horizon_y.saturating_sub(2),
    );
    let horizon_band = mean_linear_rgb_band(
        &aerial_rgba,
        width,
        width * 84 / 100,
        horizon_y + 1,
        width * 98 / 100,
        horizon_y + 3,
    );
    let horizon_delta_e = ((horizon_band[0] - sky_band[0]).powi(2)
        + (horizon_band[1] - sky_band[1]).powi(2)
        + (horizon_band[2] - sky_band[2]).powi(2))
    .sqrt();
    assert!(
        sunlit_far > 0.0 && sunlit_col[63][3] < sunlit_col[0][3],
        "froxel volume must accumulate positive scattering and attenuate transmittance"
    );

    // Part B: Dedicated 4/14 TU MAT5 Refractive Glass Pass (`refraction_glass.wgsl`, ior = 1.5).
    let mut r_gpu = PortalGpu::new_offscreen(width, height, 0).expect("refraction renderer");
    r_gpu.set_sky_preset(0);
    r_gpu.set_shadows_enabled(false);
    r_gpu.set_screen_space_ao_enabled(false);
    r_gpu.set_camera_target(0.0, 0.0, 3.2, 0.0, 0.0, 0.0);
    let stripe_scene = build_stripe_backdrop_scene();
    upload_scene(&mut r_gpu, &stripe_scene).expect("upload stripe backdrop");

    let no_glass_rgba = r_gpu
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &telemetry)
        .expect("render no-glass reference");
    write_rgba8_png(
        &out_dir.join("refraction_no_glass_ref.png"),
        width,
        height,
        &no_glass_rgba,
    );

    let (glass_verts, glass_indices) = build_angled_glass_prism();
    let glass_mat = Mat5GlassUniformGpu {
        base_color_transmission: [0.96, 0.99, 1.0, 0.95],
        ior_rough_thick_thin: [1.5, 0.04, 0.42, 0.0],
        attenuation_color_dist: [0.92, 0.98, 0.97, 3.5],
        clearcoat_and_film: [0.25, 0.05, 0.0, 1.5],
        normal_and_uv_scale: [0.0, 1.0, 1.0, 0.0],
    };
    let identity = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    r_gpu
        .set_refractive_glass_mesh(&glass_verts, &glass_indices, glass_mat, identity)
        .expect("set refractive glass mesh");
    let glass_rgba = r_gpu
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &telemetry)
        .expect("render refractive glass beauty");
    write_rgba8_png(
        &out_dir.join("refraction_glass_beauty.png"),
        width,
        height,
        &glass_rgba,
    );
    let glass_trace = r_gpu.last_pass_trace().clone();
    assert!(
        glass_trace
            .passes
            .iter()
            .any(|p| p.pass_name == "refraction_pass" && p.draws > 0),
        "refraction_pass missing from render_pass_trace"
    );

    let edge_ref_x = find_stripe_edge_x(
        &no_glass_rgba,
        width,
        height / 2,
        width * 3 / 8,
        width * 5 / 8,
    );
    let edge_glass_x =
        find_stripe_edge_x(&glass_rgba, width, height / 2, width * 3 / 8, width * 5 / 8);
    let refraction_shift_px = (edge_glass_x - edge_ref_x).abs();
    assert!(
        refraction_shift_px >= 2.0,
        "MAT5 ior=1.5 glass must shift background edge by >= 2.0 px, got {refraction_shift_px:.2} px (ref={edge_ref_x}, glass={edge_glass_x})"
    );

    // Part C: Live GPU OUT-05 Harding < 3.0 Hz Flash Regulation under 10 Hz black/white strobe.
    let mut h_gpu = PortalGpu::new_offscreen(64, 64, 0).expect("Harding renderer");
    h_gpu.set_shadows_enabled(false);
    h_gpu.set_screen_space_ao_enabled(false);
    h_gpu.set_camera_target(0.0, 0.0, 2.0, 0.0, 0.0, 0.0);
    h_gpu
        .configure_observer_lens(
            ObserverLensUniform::for_mode(ObserverLensMode::HumanPhotopic),
            true,
            1.0 / 60.0,
            2.5,
        )
        .expect("configure OUT-05 Harding regulation");
    h_gpu.reset_harding_history();

    let make_strobe_scene = |val: f32| -> ProceduralScene {
        let mut s = ProceduralScene::new();
        let mut m = MaterialRecord::legacy_default();
        m.base_color = [val, val, val, 1.0];
        m.emissive = [val * 2.0, val * 2.0, val * 2.0];
        let mid = s.add_material(m);
        s.add_quad(
            [
                [-4.0, -4.0, 0.0],
                [4.0, -4.0, 0.0],
                [4.0, 4.0, 0.0],
                [-4.0, 4.0, 0.0],
            ],
            [0.0, 0.0, 1.0],
            1.0,
            mid,
        );
        s
    };
    let white_strobe = make_strobe_scene(0.95);
    let black_strobe = make_strobe_scene(0.01);

    let mut luma_series = Vec::with_capacity(30);
    for frame in 0..30u32 {
        // 10 Hz strobe at 60 fps = flip every 3 frames (10 full bright/dark cycles per second).
        let bright = (frame / 3) % 2 == 0;
        let v = if bright { 0.98 } else { 0.01 };
        h_gpu.set_clear_color(v, v, v, 1.0);
        upload_scene(
            &mut h_gpu,
            if bright { &white_strobe } else { &black_strobe },
        )
        .expect("upload strobe quad");
        let rgba = h_gpu
            .render_aov_rgba8(AovOutputMode::Beauty, (frame as f32) / 60.0, &telemetry)
            .expect("render Harding frame");
        let center = mean_linear_rgb_band(&rgba, 64, 16, 16, 48, 48);
        luma_series.push(0.2126 * center[0] + 0.7152 * center[1] + 0.0722 * center[2]);
    }
    let harding_trace = h_gpu.last_pass_trace().clone();
    assert!(
        harding_trace
            .passes
            .iter()
            .any(|p| p.pass_name == "post_optics_pass" && p.draws > 0),
        "post_optics_pass missing from Harding trace"
    );
    let mut flash_transitions = 0u32;
    let mut anchor = luma_series[0];
    let mut dir = 0i32;
    for &l in &luma_series[1..] {
        if l - anchor >= 0.10 && dir <= 0 {
            flash_transitions += 1;
            anchor = l;
            dir = 1;
        } else if anchor - l >= 0.10 && dir >= 0 {
            flash_transitions += 1;
            anchor = l;
            dir = -1;
        }
    }
    let regulated_flash_hz = (flash_transitions as f64) / (30.0 / 60.0 * 2.0);
    assert!(
        regulated_flash_hz < 3.0,
        "OUT-05 Harding must clamp 10 Hz strobe to < 3.0 Hz, got {regulated_flash_hz:.2} Hz (series={luma_series:?})"
    );

    assert!(
        froxel_contrast >= 1.25,
        "expected GPU sunlit/shadowed froxel contrast >= 1.25x, got {froxel_contrast:.3}x (sunlit={sunlit_far:.4}, shadow={shadow_far:.4})"
    );
    assert!(
        horizon_delta_e < 0.04,
        "expected live GPU horizon aerial delta E < 0.04, got {horizon_delta_e:.4} (sky={sky_band:?}, horizon={horizon_band:?})"
    );
    assert!(gpu.last_encoder_count_per_frame() <= 2);
    assert!(r_gpu.last_encoder_count_per_frame() <= 2);
    assert!(h_gpu.last_encoder_count_per_frame() <= 2);

    let metrics = json!({
        "froxel_sunlit_far_scatter": sunlit_far,
        "froxel_shadow_far_scatter": shadow_far,
        "froxel_sunlit_shadow_ratio": froxel_contrast,
        "froxel_transmittance_near": sunlit_col[0][3],
        "froxel_transmittance_far": sunlit_col[63][3],
        "horizon_delta_e_linear": horizon_delta_e,
        "refraction_edge_ref_x": edge_ref_x,
        "refraction_edge_glass_x": edge_glass_x,
        "refraction_shift_px": refraction_shift_px,
        "harding_input_strobe_hz": 10.0,
        "harding_regulated_flash_hz": regulated_flash_hz,
        "auto_exposure_log2_luma_sum": ae_summary.log2_luma_sum,
        "auto_exposure_scale": ae_summary.exposure_scale,
        "encoder_count_per_frame": gpu.last_encoder_count_per_frame(),
    });
    (metrics, glass_trace)
}
