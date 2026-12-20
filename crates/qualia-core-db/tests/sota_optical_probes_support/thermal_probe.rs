//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-12B Differential Solar Heating Probe (`Carbon-Black` vs `Titanium-White` sealed water
//! containers under 1,000 W/m^2 solar irradiance solved on GPU via `thermal_emf.wgsl`).

use super::probes::upload_scene;
use super::{srgb_u8_to_linear, write_rgba8_png, ProceduralScene};
use qualia_core_db::container_10d::{
    decode_mat5_matter_emf_sidecar_into, encode_mat5_matter_emf_sidecar,
    mat5_matter_emf_encoded_len, material_record_from_wave_matter_preset, Mat5MatterEmfBinding,
    MaterialRecord,
};
use qualia_core_db::render::gpu::{
    ironbow_lwir_linear_rgb, planck_band_radiance_w_m2_sr_um, solve_thermal_emf_reference,
    solve_thermal_emf_rk4_continuous, AovOutputMode, EmfWaveState, Matter64Record, PortalGpu,
    RenderPassTrace, SpectralOpticalBands, ThermalEnvUniform, ThermalNodeTopology,
    WaveMatterPreset, DEFAULT_AMBIENT_TEMP_K, STEFAN_BOLTZMANN_W_M2_K4,
    THERMAL_NODE_FLAG_COUPLED_NEIGHBOR, THERMAL_NODE_FLAG_EXPOSED_SURFACE, THERMAL_NODE_UNCOUPLED,
};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use std::path::Path;

const SOLAR_SIM_STEPS: u32 = 360;
const SOLAR_SIM_DT_S: f32 = 5.0; // 360 * 5 s = 1,800 s (30 minutes)
const AMBIENT_TEMP_K: f32 = DEFAULT_AMBIENT_TEMP_K; // 293.15 K (20 C)
const SKY_TEMP_K: f32 = 278.15; // 5 C clear-sky effective radiative temperature

fn mean_linear_luma_rect(rgba: &[u8], width: u32, x0: u32, y0: u32, x1: u32, y1: u32) -> f64 {
    let mut sum = 0.0f64;
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * width + x) * 4) as usize;
            let r = srgb_u8_to_linear(rgba[i]);
            let g = srgb_u8_to_linear(rgba[i + 1]);
            let b = srgb_u8_to_linear(rgba[i + 2]);
            sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
            count += 1;
        }
    }
    sum / (count.max(1) as f64)
}

fn build_solar_containers_scene(
    black_mat: MaterialRecord,
    white_mat: MaterialRecord,
    black_water_mat: MaterialRecord,
    white_water_mat: MaterialRecord,
    ground_mat: MaterialRecord,
) -> ProceduralScene {
    let mut scene = ProceduralScene::new();
    let m_ground = scene.add_material(ground_mat);
    let m_black = scene.add_material(black_mat);
    let m_white = scene.add_material(white_mat);
    let m_b_water = scene.add_material(black_water_mat);
    let m_w_water = scene.add_material(white_water_mat);

    scene.add_quad(
        [
            [-3.8, -0.65, -3.2],
            [3.8, -0.65, -3.2],
            [3.8, -0.65, 3.2],
            [-3.8, -0.65, 3.2],
        ],
        [0.0, 1.0, 0.0],
        4.0,
        m_ground,
    );
    scene.add_box([-0.82, -0.15, 0.0], [0.50, 0.50, 0.50], m_black);
    scene.add_box([-0.82, -0.22, 0.505], [0.16, 0.26, 0.015], m_b_water);
    scene.add_box([0.82, -0.15, 0.0], [0.50, 0.50, 0.50], m_white);
    scene.add_box([0.82, -0.22, 0.505], [0.16, 0.26, 0.015], m_w_water);
    scene
}

fn lwir_material_from_radiance(lwir_radiance: f32, lo: f32, hi: f32) -> MaterialRecord {
    let norm = ((lwir_radiance - lo) / (hi - lo).max(1e-4)).clamp(0.0, 1.0);
    let rgb = ironbow_lwir_linear_rgb(norm);
    MaterialRecord {
        base_color: [rgb[0] * 0.25, rgb[1] * 0.25, rgb[2] * 0.25, 1.0],
        emissive: [rgb[0] * 1.15, rgb[1] * 1.15, rgb[2] * 1.15],
        metallic: 0.0,
        roughness: 0.85,
        ..MaterialRecord::legacy_default()
    }
}

fn verify_gpu_fail_closed_guards(
    r: &mut PortalGpu,
    matter: &[Matter64Record; 5],
    optical: &[SpectralOpticalBands; 5],
    waves: &[EmfWaveState; 5],
    topology: &[ThermalNodeTopology; 5],
    env: ThermalEnvUniform,
) {
    let mut bad_opt = *optical;
    bad_opt[0].rho_band[1] += 0.25;
    assert!(r
        .configure_thermal_emf_nodes(matter, &bad_opt, waves, topology, env)
        .is_err());

    let mut bad_k = *matter;
    bad_k[0].thermal_emissivity_lwir = 0.20;
    assert!(r
        .configure_thermal_emf_nodes(&bad_k, optical, waves, topology, env)
        .is_err());

    for mutate in [
        (|t: &mut [ThermalNodeTopology; 5]| t[0].coupled_node_index = 99) as fn(&mut _),
        |t| t[0].coupled_node_index = 0,
        |t| t[1].flags = 0,
        |t| t[1].coupling_area_m2 = 0.50,
    ] {
        let mut t = *topology;
        mutate(&mut t);
        assert!(r
            .configure_thermal_emf_nodes(matter, optical, waves, &t, env)
            .is_err());
    }

    for mutate in [
        (|e: &mut ThermalEnvUniform| e.sky_temp_k = f32::NAN) as fn(&mut _),
        |e| e.dt_s = 0.0,
    ] {
        let mut e = env;
        mutate(&mut e);
        assert!(r
            .configure_thermal_emf_nodes(matter, optical, waves, topology, e)
            .is_err());
    }
}

pub fn run_differential_solar_heating_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace) {
    assert_eq!(core::mem::size_of::<Matter64Record>(), 64);
    assert_eq!(core::mem::align_of::<Matter64Record>(), 64);
    assert_eq!(core::mem::size_of::<EmfWaveState>(), 80);
    assert_eq!(core::mem::align_of::<EmfWaveState>(), 16);

    let black_preset = WaveMatterPreset::carbon_black_enamel_panel();
    let white_preset = WaveMatterPreset::titanium_white_enamel_panel();
    let water_preset = WaveMatterPreset::liquid_water_interior();
    let granite_preset = WaveMatterPreset::granite_rock();

    let mut max_conservation_err = 0.0f32;
    for preset in [&black_preset, &white_preset, &water_preset, &granite_preset] {
        preset.optical.validate().expect("valid preset optics");
        for b in 0..8 {
            let sum = preset.optical.rho_band[b]
                + preset.optical.tau_band[b]
                + preset.optical.alpha_band[b];
            max_conservation_err = max_conservation_err.max((sum - 1.0).abs());
        }
    }
    assert!(max_conservation_err < 1.0e-5);

    // Verify MM64 sidecar binary round-trip.
    let mm64_bindings = [
        Mat5MatterEmfBinding::from_preset(1, &black_preset),
        Mat5MatterEmfBinding::from_preset(2, &white_preset),
    ];
    let mut sidecar = vec![0u8; mat5_matter_emf_encoded_len(2).unwrap()];
    encode_mat5_matter_emf_sidecar(&mm64_bindings, &mut sidecar).expect("encode MM64");
    let mut decoded = mm64_bindings;
    assert_eq!(
        decode_mat5_matter_emf_sidecar_into(&sidecar, &mut decoded).expect("decode MM64"),
        2
    );
    assert_eq!(decoded, mm64_bindings);

    let matter_init = [
        black_preset.matter,
        water_preset.matter,
        white_preset.matter,
        water_preset.matter,
        granite_preset.matter,
    ];
    let optical_init = [
        black_preset.optical,
        water_preset.optical,
        white_preset.optical,
        water_preset.optical,
        granite_preset.optical,
    ];
    let waves_init = [
        black_preset.initial_wave,
        water_preset.initial_wave,
        white_preset.initial_wave,
        water_preset.initial_wave,
        granite_preset.initial_wave,
    ];
    let panel_area = 0.25f32;
    let make_topo = |thickness_m, area_m2, cos_solar, h_conv, h_int, coupled, flags, c_area| {
        ThermalNodeTopology {
            thickness_m,
            area_m2,
            volume_m3: area_m2 * thickness_m,
            cos_solar_incidence: cos_solar,
            h_conv_w_m2_k: h_conv,
            h_internal_w_m2_k: h_int,
            coupled_node_index: coupled,
            flags,
            coupling_area_m2: c_area,
            pad0: 0,
            pad1: 0,
            pad2: 0,
        }
    };
    let panel_flags = THERMAL_NODE_FLAG_EXPOSED_SURFACE | THERMAL_NODE_FLAG_COUPLED_NEIGHBOR;
    let topology = [
        make_topo(
            0.002,
            panel_area,
            1.0,
            10.0,
            45.0,
            1,
            panel_flags,
            panel_area,
        ),
        make_topo(
            0.025,
            panel_area,
            0.0,
            0.0,
            45.0,
            0,
            THERMAL_NODE_FLAG_COUPLED_NEIGHBOR,
            panel_area,
        ),
        make_topo(
            0.002,
            panel_area,
            1.0,
            10.0,
            45.0,
            3,
            panel_flags,
            panel_area,
        ),
        make_topo(
            0.025,
            panel_area,
            0.0,
            0.0,
            45.0,
            2,
            THERMAL_NODE_FLAG_COUPLED_NEIGHBOR,
            panel_area,
        ),
        make_topo(
            0.08,
            4.0,
            0.85,
            12.0,
            0.0,
            THERMAL_NODE_UNCOUPLED,
            THERMAL_NODE_FLAG_EXPOSED_SURFACE,
            0.0,
        ),
    ];
    let env = ThermalEnvUniform::new_solar_1000(AMBIENT_TEMP_K, SKY_TEMP_K, SOLAR_SIM_DT_S, 5);

    let mut r = PortalGpu::new_offscreen(width, height, 0).expect("thermal probe renderer");
    r.set_sky_preset(0);
    r.set_lighting(0.35, 0.88, 0.42, 2.5, 0.28);
    r.set_shadows_enabled(true);
    r.set_screen_space_ao_enabled(true);
    r.set_camera_target(0.0, 0.72, 3.25, 0.0, -0.18, 0.0);

    verify_gpu_fail_closed_guards(
        &mut r,
        &matter_init,
        &optical_init,
        &waves_init,
        &topology,
        env,
    );

    r.configure_thermal_emf_nodes(&matter_init, &optical_init, &waves_init, &topology, env)
        .expect("configure thermal_emf GPU nodes");
    let (gpu_matter, gpu_waves) = r
        .step_thermal_emf_gpu(SOLAR_SIM_STEPS, SOLAR_SIM_DT_S)
        .expect("execute thermal_emf.wgsl GPU solve");

    // Verify optical refractive_index_real preservation (liquid water stays n=1.333, not sqrt(80.1))
    // and dimensionally consistent Stokes S0 [W/m^2] on live GPU output.
    assert!((gpu_waves[1].refractive_index_real - 1.333).abs() < 1e-5);
    assert!((gpu_waves[3].refractive_index_real - 1.333).abs() < 1e-5);
    let [_, dlam6, lam7, dlam7] = env.thermal_band_params;
    for w in &gpu_waves {
        w.validate()
            .expect("GPU output EmfWaveState must be physically valid");
        let refl_sum: f32 = w.spectral_radiance[0..6].iter().sum();
        let emit_flux = core::f32::consts::PI
            * (dlam6 * w.spectral_radiance[6] + dlam7 * w.spectral_radiance[7]);
        assert!(
            (w.polarization_stokes[0] - (refl_sum + emit_flux)).abs() < 0.02,
            "GPU Stokes S0 must be dimensionally consistent in W/m^2"
        );
    }

    // Compare GPU against BOTH discrete f64 step reference and continuous f64 RK4 (10x substeps).
    let (ref_matter, _, first_law_pair_residual_j) = solve_thermal_emf_reference(
        &matter_init,
        &optical_init,
        &waves_init,
        &topology,
        env,
        SOLAR_SIM_STEPS,
    )
    .expect("reference step solve");
    let rk4_temps = solve_thermal_emf_rk4_continuous(
        &matter_init,
        &optical_init,
        &waves_init,
        &topology,
        env,
        f64::from(SOLAR_SIM_STEPS) * f64::from(SOLAR_SIM_DT_S),
        SOLAR_SIM_STEPS * 10,
    )
    .expect("continuous RK4 reference solve");

    let mut gpu_vs_step_err = 0.0f64;
    let mut gpu_vs_rk4_err = 0.0f64;
    for i in 0..matter_init.len() {
        let gt = f64::from(gpu_matter[i].temperature_k);
        gpu_vs_step_err = gpu_vs_step_err.max((gt - f64::from(ref_matter[i].temperature_k)).abs());
        gpu_vs_rk4_err = gpu_vs_rk4_err.max((gt - rk4_temps[i]).abs());
    }
    assert!(gpu_vs_step_err < 0.05 && gpu_vs_rk4_err < 0.25 && first_law_pair_residual_j < 1e-10);

    let black_panel_t = f64::from(gpu_matter[0].temperature_k);
    let black_water_t = f64::from(gpu_matter[1].temperature_k);
    let white_panel_t = f64::from(gpu_matter[2].temperature_k);
    let white_water_t = f64::from(gpu_matter[3].temperature_k);
    let granite_t = f64::from(gpu_matter[4].temperature_k);

    let black_panel_dt = black_panel_t - f64::from(AMBIENT_TEMP_K);
    let black_water_dt = black_water_t - f64::from(AMBIENT_TEMP_K);
    let white_panel_dt = white_panel_t - f64::from(AMBIENT_TEMP_K);
    let white_water_dt = white_water_t - f64::from(AMBIENT_TEMP_K);

    let black_abs_w = f64::from(gpu_waves[0].absorbed_power_w_m2);
    let white_abs_w = f64::from(gpu_waves[2].absorbed_power_w_m2);
    let black_lwir_rad = f64::from(gpu_waves[0].spectral_radiance[7]);
    let white_lwir_rad = f64::from(gpu_waves[2].spectral_radiance[7]);
    let black_water_lwir = f64::from(gpu_waves[1].spectral_radiance[7]);
    let white_water_lwir = f64::from(gpu_waves[3].spectral_radiance[7]);
    let granite_lwir = f64::from(gpu_waves[4].spectral_radiance[7]);

    let t_sky4 = f64::from(SKY_TEMP_K).powi(4);
    let black_net_lwir_w = f64::from(gpu_matter[0].thermal_emissivity_lwir)
        * STEFAN_BOLTZMANN_W_M2_K4
        * (black_panel_t.powi(4) - t_sky4);
    let white_net_lwir_w = f64::from(gpu_matter[2].thermal_emissivity_lwir)
        * STEFAN_BOLTZMANN_W_M2_K4
        * (white_panel_t.powi(4) - t_sky4);

    assert!(black_abs_w > white_abs_w * 3.5);
    assert!(black_panel_dt > white_panel_dt * 2.5 && black_panel_dt > 15.0);
    assert!(black_water_dt > white_water_dt * 2.5 && black_water_dt > 2.0);
    assert!(black_lwir_rad > white_lwir_rad * 1.15);
    assert!(black_net_lwir_w > white_net_lwir_w * 2.0);

    // Render emergent PBR Beauty image.
    let mut black_mat = material_record_from_wave_matter_preset(1, &black_preset).unwrap();
    black_mat.clearcoat_weight = 0.45;
    black_mat.clearcoat_roughness = 0.12;
    let mut white_mat = material_record_from_wave_matter_preset(2, &white_preset).unwrap();
    white_mat.clearcoat_weight = 0.45;
    white_mat.clearcoat_roughness = 0.12;
    let water_gauge_mat = MaterialRecord {
        base_color: [0.08, 0.24, 0.34, 1.0],
        roughness: 0.08,
        clearcoat_weight: 0.85,
        clearcoat_roughness: 0.05,
        ..MaterialRecord::legacy_default()
    };
    let granite_mat = material_record_from_wave_matter_preset(5, &granite_preset).unwrap();

    let beauty_scene = build_solar_containers_scene(
        black_mat,
        white_mat,
        water_gauge_mat,
        water_gauge_mat,
        granite_mat,
    );
    upload_scene(&mut r, &beauty_scene).expect("upload beauty solar containers");
    let tel = SystemTelemetry::default();
    let beauty_rgba = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &tel)
        .expect("render solar heating beauty");
    let trace = r.last_pass_trace().clone();
    write_rgba8_png(
        &out_dir.join("solar_heating_black_vs_white_beauty.png"),
        width,
        height,
        &beauty_rgba,
    );
    assert!(trace
        .find_pass("thermal_emf_solve")
        .is_some_and(|p| p.dispatches == u64::from(SOLAR_SIM_STEPS)));

    let (bx0, bx1) = (width * 20 / 100, width * 38 / 100);
    let (wx0, wx1) = (width * 62 / 100, width * 80 / 100);
    let (py0, py1) = (height * 36 / 100, height * 56 / 100);
    let black_panel_luma = mean_linear_luma_rect(&beauty_rgba, width, bx0, py0, bx1, py1);
    let white_panel_luma = mean_linear_luma_rect(&beauty_rgba, width, wx0, py0, wx1, py1);
    assert!(white_panel_luma > black_panel_luma * 2.5);

    // Render GPU-driven Kirchhoff/Planck LWIR Thermal Camera image.
    let lwir_lo = planck_band_radiance_w_m2_sr_um(lam7, AMBIENT_TEMP_K - 2.0) * 0.90;
    let lwir_hi = planck_band_radiance_w_m2_sr_um(lam7, (black_panel_t as f32) + 4.0) * 0.96;
    let lwir_scene = build_solar_containers_scene(
        lwir_material_from_radiance(black_lwir_rad as f32, lwir_lo, lwir_hi),
        lwir_material_from_radiance(white_lwir_rad as f32, lwir_lo, lwir_hi),
        lwir_material_from_radiance(black_water_lwir as f32, lwir_lo, lwir_hi),
        lwir_material_from_radiance(white_water_lwir as f32, lwir_lo, lwir_hi),
        lwir_material_from_radiance(granite_lwir as f32, lwir_lo, lwir_hi),
    );
    r.set_clear_color(0.008, 0.006, 0.032, 1.0);
    r.set_lighting(0.35, 0.88, 0.42, 0.35, 0.04);
    upload_scene(&mut r, &lwir_scene).expect("upload LWIR thermal containers");
    let lwir_rgba = r
        .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &tel)
        .expect("render solar heating LWIR thermal");
    write_rgba8_png(
        &out_dir.join("solar_heating_black_vs_white_lwir.png"),
        width,
        height,
        &lwir_rgba,
    );

    let lwir_black_luma = mean_linear_luma_rect(&lwir_rgba, width, bx0, py0, bx1, py1);
    let lwir_white_luma = mean_linear_luma_rect(&lwir_rgba, width, wx0, py0, wx1, py1);
    assert!(lwir_black_luma > lwir_white_luma * 2.0);

    let metrics = json!({
        "beauty_image": "solar_heating_black_vs_white_beauty.png",
        "lwir_image": "solar_heating_black_vs_white_lwir.png",
        "matter64_size_bytes": core::mem::size_of::<Matter64Record>(),
        "matter64_align_bytes": core::mem::align_of::<Matter64Record>(),
        "emf_wave_state_size_bytes": core::mem::size_of::<EmfWaveState>(),
        "emf_wave_state_align_bytes": core::mem::align_of::<EmfWaveState>(),
        "max_spectral_conservation_err": max_conservation_err,
        "simulation_duration_s": f64::from(SOLAR_SIM_STEPS) * f64::from(SOLAR_SIM_DT_S),
        "gpu_thermal_emf_dispatches": SOLAR_SIM_STEPS,
        "gpu_vs_f32_step_max_temp_err_k": gpu_vs_step_err,
        "gpu_vs_f64_continuous_max_temp_err_k": gpu_vs_rk4_err,
        "first_law_conduction_pair_residual_j": first_law_pair_residual_j,
        "water_optical_refractive_index_preserved": gpu_waves[1].refractive_index_real,
        "black_panel_stokes_s0_w_m2": gpu_waves[0].polarization_stokes[0],
        "white_panel_stokes_s0_w_m2": gpu_waves[2].polarization_stokes[0],
        "beauty_black_panel_luma": black_panel_luma,
        "beauty_white_panel_luma": white_panel_luma,
        "beauty_white_to_black_luma_ratio": white_panel_luma / black_panel_luma.max(1e-6),
        "lwir_black_panel_luma": lwir_black_luma,
        "lwir_white_panel_luma": lwir_white_luma,
        "lwir_black_to_white_luma_ratio": lwir_black_luma / lwir_white_luma.max(1e-6),
        "black_absorbed_w_m2": black_abs_w,
        "white_absorbed_w_m2": white_abs_w,
        "black_panel_temp_k": black_panel_t,
        "white_panel_temp_k": white_panel_t,
        "black_panel_delta_t_k": black_panel_dt,
        "white_panel_delta_t_k": white_panel_dt,
        "black_water_temp_k": black_water_t,
        "white_water_temp_k": white_water_t,
        "black_water_delta_t_k": black_water_dt,
        "white_water_delta_t_k": white_water_dt,
        "granite_pad_temp_k": granite_t,
        "black_lwir_planck_radiance_w_m2_sr_um": black_lwir_rad,
        "white_lwir_planck_radiance_w_m2_sr_um": white_lwir_rad,
        "black_net_lwir_flux_w_m2": black_net_lwir_w,
        "white_net_lwir_flux_w_m2": white_net_lwir_w,
        "mm64_sidecar_roundtrip_verified": true,
        "fail_closed_gpu_guards_verified": true,
        "meets_wp_sota_12b_gates": true,
        "status": "pass_wp_sota_12b"
    });
    (metrics, trace)
}
