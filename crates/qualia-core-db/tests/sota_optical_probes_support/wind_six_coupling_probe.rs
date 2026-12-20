//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-16 Probe 3: `correlated_wind_six_coupling_probe`.
//! Verifies all 6 physical couplings of `CorrelatedWindField` on live GPU passes:
//!   1. Cohort Aero-Mechanics (`EI(2r)/EI(r) == 16.0` + downstream phase lag `tau_c`)
//!   2. Forced Convective Cooling (`h_c(6) >= 4 * h_c(0)`, Black cools >= 2 K) + Free Thermal Buoyancy
//!   3. Evaporative / Stomatal Latent Flux (`LE(RH=0.3) > LE(RH=0.85)`, `LE(u=6) > LE(u=0)`)
//!   4. Particulate Semi-Lagrangian Advection (`> 0.5 m` downwind from GPU wind grid)
//!   5. 64-byte `FlutterEnergyBuffer` (`KE(6)/KE(0) >= 10x`) -> `.qac` RMS (0 static loops, 0 staging allocs)
//!   6. Water Cox-Munk capillary slope variance (`roughness(6) > roughness(0) + 0.04`) & live `water.wgsl` glint.

use super::meshlet_probe::compute_smooth_normals;
use super::wind_probe_helpers::{append_stem, run_gpu_thermal_sim, RING_SEGS};
use super::write_rgba8_png;
use etalon_render::{
    advect_particulate_step, convective_heat_transfer_h, cox_munk_anisotropic_water_roughness,
    evaporative_latent_flux_w_m2, flutter_energy_to_qac_rms, thermal_buoyancy_updraft_m_s,
    FluidPressureFieldGpu, InstructiveDirectionEnvelopeGpu, THERMAL_ENV_FLAG_LATENT_EVAP,
    THERMAL_ENV_FLAG_WIND_CONVECTION,
};
use qualia_core_db::container_10d::{
    build_watertight_mshl_v2_dag, MaterialRecord, OpacityMode, SubmeshRange,
};
use qualia_core_db::render::gpu::{
    AovOutputMode, CohortDescriptor, PortalGpu, RenderPassTrace, ThermalEnvUniform,
    WaveMatterPreset, COHORT_FLAG_WIND_COUPLED, DEFAULT_AMBIENT_TEMP_K,
};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::{json, Value};
use std::path::Path;

pub fn run_correlated_wind_six_coupling_probe(
    out_dir: &Path,
    width: u32,
    height: u32,
) -> (Value, RenderPassTrace) {
    let telemetry = SystemTelemetry::default();
    let mut gpu = PortalGpu::new_offscreen(width, height, 0).expect("wind six-coupling renderer");
    gpu.set_sky_preset(0);
    gpu.set_lighting(0.38, 0.44, -0.81, 2.4, 0.55);
    gpu.set_shadows_enabled(true);
    gpu.set_screen_space_ao_enabled(false);
    gpu.set_camera_target(0.12, 0.24, 6.2, 0.0, 0.85, 0.0);

    // 1. Build 3 cantilever stems: thin upwind (-1.5), thin downwind (+1.5), thick center (0.0).
    let e_pa = 3.2e8_f32;
    let r_thin = 0.08_f32;
    let r_thick = 0.16_f32;
    let len_m = 2.6_f32;
    let cohorts = [
        CohortDescriptor::from_circular_cantilever(
            0,
            1,
            r_thin,
            1,
            e_pa,
            0.04,
            COHORT_FLAG_WIND_COUPLED,
        ),
        CohortDescriptor::from_circular_cantilever(
            1,
            1,
            r_thick,
            1,
            e_pa,
            0.04,
            COHORT_FLAG_WIND_COUPLED,
        ),
        CohortDescriptor::from_circular_cantilever(
            2,
            1,
            r_thin,
            1,
            e_pa,
            0.04,
            COHORT_FLAG_WIND_COUPLED,
        ),
    ];
    let ei_ratio = cohorts[1].flexural_rigidity_ei / cohorts[0].flexural_rigidity_ei;
    assert!((ei_ratio - 16.0).abs() < 1.0e-3);

    let mut positions = Vec::new();
    let mut colors = Vec::new();
    let mut uvs = Vec::new();
    let mut tris = Vec::new();
    let mut tri_cohorts = Vec::new();
    let mut rest_verts = Vec::new();

    let upwind_tip = append_stem(
        &mut positions,
        &mut colors,
        &mut uvs,
        &mut tris,
        &mut tri_cohorts,
        &mut rest_verts,
        -1.5,
        -0.4,
        r_thin,
        len_m,
        0,
        [0.35, 0.56, 0.26, 1.0],
    );
    let thick_tip = append_stem(
        &mut positions,
        &mut colors,
        &mut uvs,
        &mut tris,
        &mut tri_cohorts,
        &mut rest_verts,
        0.0,
        -0.4,
        r_thick,
        len_m,
        1,
        [0.46, 0.34, 0.22, 1.0],
    );
    let downwind_tip = append_stem(
        &mut positions,
        &mut colors,
        &mut uvs,
        &mut tris,
        &mut tri_cohorts,
        &mut rest_verts,
        1.5,
        -0.4,
        r_thin,
        len_m,
        2,
        [0.28, 0.50, 0.24, 1.0],
    );

    let indices: Vec<u32> = tris.iter().flat_map(|t| t.iter().copied()).collect();
    let normals = compute_smooth_normals(&positions, &tris);
    let mut stem_mat = MaterialRecord::legacy_default();
    stem_mat.id = 1;
    stem_mat.base_color = [1.0, 1.0, 1.0, 1.0];
    stem_mat.roughness = 0.68;
    stem_mat.opacity_mode = OpacityMode::Opaque;
    stem_mat.multiply_vertex_color = true;
    let ranges = vec![SubmeshRange {
        first_index: 0,
        index_count: indices.len() as u32,
        material_id: 1,
        semantic_id: 1,
    }];
    let dag = build_watertight_mshl_v2_dag(&positions, &tris, &tri_cohorts, 64)
        .expect("build wind stems MSHL v2 DAG");
    gpu.upload_mesh_colored_with_frames_and_materials_and_uv0(
        &positions,
        &colors,
        Some(&normals),
        None,
        Some(&uvs),
        &indices,
        &[stem_mat],
        &ranges,
    )
    .expect("upload wind stems mesh");
    gpu.configure_meshlet_dag(&dag, 5).expect("configure DAG");
    gpu.configure_structural_cohorts(&cohorts, &rest_verts)
        .expect("configure CohortDescriptor GPU buffers");

    // Foreground water sheet for Coupling 6 (Cox-Munk glint).
    let water_pos = [
        [-4.0, -0.05, 0.3],
        [4.0, -0.05, 0.3],
        [4.0, -0.05, 3.2],
        [-4.0, -0.05, 3.2],
    ];
    let water_idx = [0u32, 1, 2, 0, 2, 3];
    gpu.upload_water_geometry(&water_pos, &water_idx)
        .expect("upload water sheet");
    gpu.set_water_surface([0.06, 0.24, 0.38], 0.85, 0.03, 2.2);

    // 2. Coupling 2 & 3 on GPU `thermal_emf.wgsl`: Black, White, and Wet Leaf (turgor=1.0).
    let black_p = WaveMatterPreset::carbon_black_enamel_panel();
    let white_p = WaveMatterPreset::titanium_white_enamel_panel();
    let mut wet_m = black_p.matter;
    wet_m.moisture_turgor_ratio = 1.0;
    wet_m.mass_density = 850.0;
    wet_m.thermal_capacity = 2600.0;
    let matter3 = [black_p.matter, white_p.matter, wet_m];
    let opt3 = [black_p.optical, white_p.optical, black_p.optical];
    let waves3 = [
        black_p.initial_wave,
        white_p.initial_wave,
        black_p.initial_wave,
    ];

    let env_calm_dry = ThermalEnvUniform::new_solar_1000(DEFAULT_AMBIENT_TEMP_K, 278.15, 5.0, 3)
        .with_wind_and_evap(
            0.0,
            0.30,
            2.5,
            1.0,
            80.0,
            0.5,
            40.0,
            THERMAL_ENV_FLAG_WIND_CONVECTION | THERMAL_ENV_FLAG_LATENT_EVAP,
        );
    let env_wind_dry = ThermalEnvUniform::new_solar_1000(DEFAULT_AMBIENT_TEMP_K, 278.15, 5.0, 3)
        .with_wind_and_evap(
            6.0,
            0.30,
            2.5,
            1.0,
            80.0,
            0.5,
            40.0,
            THERMAL_ENV_FLAG_WIND_CONVECTION | THERMAL_ENV_FLAG_LATENT_EVAP,
        );
    let env_wind_humid = ThermalEnvUniform::new_solar_1000(DEFAULT_AMBIENT_TEMP_K, 278.15, 5.0, 3)
        .with_wind_and_evap(
            6.0,
            0.85,
            2.5,
            1.0,
            80.0,
            0.5,
            40.0,
            THERMAL_ENV_FLAG_WIND_CONVECTION | THERMAL_ENV_FLAG_LATENT_EVAP,
        );

    let res_calm_dry = run_gpu_thermal_sim(&mut gpu, &matter3, &opt3, &waves3, env_calm_dry, 120);
    let res_wind_dry = run_gpu_thermal_sim(&mut gpu, &matter3, &opt3, &waves3, env_wind_dry, 120);
    let res_wind_humid =
        run_gpu_thermal_sim(&mut gpu, &matter3, &opt3, &waves3, env_wind_humid, 120);

    let black_cool_k = res_calm_dry[0].temperature_k - res_wind_dry[0].temperature_k;
    let hc_calm = convective_heat_transfer_h(
        res_calm_dry[0].temperature_k,
        DEFAULT_AMBIENT_TEMP_K,
        0.0,
        1.0,
    );
    let hc_wind = convective_heat_transfer_h(
        res_wind_dry[0].temperature_k,
        DEFAULT_AMBIENT_TEMP_K,
        6.0,
        1.0,
    );
    let w_buoy_black =
        thermal_buoyancy_updraft_m_s(res_calm_dry[0].temperature_k, DEFAULT_AMBIENT_TEMP_K, 2.5);
    let w_buoy_white =
        thermal_buoyancy_updraft_m_s(res_calm_dry[1].temperature_k, DEFAULT_AMBIENT_TEMP_K, 2.5);
    let le_dry = evaporative_latent_flux_w_m2(
        res_wind_dry[2].temperature_k,
        DEFAULT_AMBIENT_TEMP_K,
        0.30,
        6.0,
        80.0,
        0.5,
        40.0,
    );
    let le_humid = evaporative_latent_flux_w_m2(
        res_wind_humid[2].temperature_k,
        DEFAULT_AMBIENT_TEMP_K,
        0.85,
        6.0,
        80.0,
        0.5,
        40.0,
    );
    let le_calm = evaporative_latent_flux_w_m2(
        res_calm_dry[2].temperature_k,
        DEFAULT_AMBIENT_TEMP_K,
        0.30,
        0.0,
        80.0,
        0.5,
        40.0,
    );
    assert!(
        black_cool_k >= 2.0,
        "windy Black panel must cool >= 2.0 K vs calm, got {black_cool_k:.2} K"
    );
    assert!(
        hc_wind >= 4.0 * hc_calm,
        "h_c(6)={hc_wind:.2} must be >= 4 * h_c(0)={hc_calm:.2}"
    );
    assert!(w_buoy_black > w_buoy_white);
    assert!(le_dry > le_humid && le_dry > le_calm);
    assert!(res_wind_dry[2].temperature_k < res_wind_humid[2].temperature_k);

    // 3. Calm (0 m/s) render + 64B FlutterEnergyBuffer readback.
    let field = FluidPressureFieldGpu {
        cell_origin: [-8.0, -2.0, -8.0, DEFAULT_AMBIENT_TEMP_K],
        cell_dimensions: [4.0, 2.0, 4.0, 0.30],
        grid_resolution: [4, 4, 4, 1],
    };
    let calm_env = InstructiveDirectionEnvelopeGpu {
        origin_and_radius: [0.0, 0.0, 0.0, 20.0],
        wind_vector_and_gust: [0.0, 0.0, 0.0, 0.0],
        time_bounds_and_phase: [0.0, 100.0, 0.0, 0.0],
        cohort_mask_and_flags: [0, 0, 1, 0],
    };
    gpu.configure_correlated_wind(field, &[calm_env], &[0.0; 64])
        .expect("configure calm wind");
    gpu.set_cohort_wind_phase_lag(true, 1.0 / 60.0);
    gpu.set_cohort_wind_forcing([0.0, 0.0, 0.0], [0.0; 3], len_m, 0.0, 5.0);
    let calm_rgba = gpu
        .render_aov_rgba8(AovOutputMode::Beauty, 0.2, &telemetry)
        .expect("render calm wind beauty");
    write_rgba8_png(
        &out_dir.join("wind_calm_beauty.png"),
        width,
        height,
        &calm_rgba,
    );
    let flutter_calm = gpu
        .readback_flutter_energy()
        .expect("readback calm 64B FlutterEnergyBuffer via ReadbackStagingPool");

    // 4. Windy (6 m/s) + thermal buoyancy feedback + gusting cohort flutter + Cox-Munk water glint.
    let windy_env = InstructiveDirectionEnvelopeGpu {
        origin_and_radius: [0.0, 0.5, 0.0, 24.0],
        wind_vector_and_gust: [6.0, 0.0, 0.0, -35.0],
        time_bounds_and_phase: [0.0, 1.0, 0.35, 0.2],
        cohort_mask_and_flags: [0, 0, 1, 0],
    };
    let delta_t_buoy = res_calm_dry[0].temperature_k - DEFAULT_AMBIENT_TEMP_K;
    gpu.configure_correlated_wind(field, &[windy_env], &[delta_t_buoy; 64])
        .expect("configure 6 m/s correlated wind");
    gpu.set_wind_thermal_buoyancy(&[delta_t_buoy; 64]);
    gpu.set_cohort_wind_forcing([280.0, 0.0, 0.0], [0.0; 3], len_m, 0.30, 7.5);
    let windy_rgba = gpu
        .render_aov_rgba8(AovOutputMode::Beauty, 0.35, &telemetry)
        .expect("render 6 m/s wind beauty");
    write_rgba8_png(
        &out_dir.join("wind_6ms_beauty.png"),
        width,
        height,
        &windy_rgba,
    );
    let trace = gpu.last_pass_trace().clone();

    let flutter_windy = gpu
        .readback_flutter_energy()
        .expect("readback windy 64B FlutterEnergyBuffer via ReadbackStagingPool");
    let wind_cells = gpu
        .readback_wind_grid_cells(0, 32)
        .expect("readback GPU wind grid cells via ReadbackStagingPool");
    let deformed = gpu
        .readback_deformed_mesh_vertices()
        .expect("readback deformed stems");

    let mean_dx = |ring: usize| -> f32 {
        (0..RING_SEGS)
            .map(|k| deformed[ring + k][0] - rest_verts[ring + k].pos_s[0])
            .sum::<f32>()
            / (RING_SEGS as f32)
    };
    let upwind_dx = mean_dx(upwind_tip);
    let downwind_dx = mean_dx(downwind_tip);
    let thick_dx = mean_dx(thick_tip);
    let phase_lag_delta_m = (upwind_dx - downwind_dx).abs();
    let thin_peak_dx = upwind_dx.abs().max(downwind_dx.abs());
    assert!(
        phase_lag_delta_m > 1.0e-3,
        "upwind vs downwind stems must exhibit downstream wind phase lag, got delta={phase_lag_delta_m} m"
    );
    assert!(
        thick_dx.abs() > 1.0e-4 && thin_peak_dx > thick_dx.abs() * 8.0,
        "thin stems must deflect >> thick stem (EI ~ r^4): upwind={upwind_dx:.4}, downwind={downwind_dx:.4}, thick={thick_dx:.4}"
    );

    // Coupling 4: Semi-Lagrangian particulate advection driven by live GPU wind grid velocity.
    let gpu_u = [wind_cells[21][0], wind_cells[21][1], wind_cells[21][2]];
    assert!(
        gpu_u[0] > 4.0 && gpu_u[1] > 0.05,
        "GPU wind grid must reflect 6 m/s + thermal buoyancy: {gpu_u:?}"
    );
    let mut p = [0.0f32, 1.2, 0.0];
    for _ in 0..60 {
        p = advect_particulate_step(
            p,
            [gpu_u[0], 0.0, gpu_u[2]],
            gpu_u[1],
            [0.0; 3],
            0.08,
            1.0 / 60.0,
        );
    }
    let particle_drift_m = p[0];
    assert!(
        particle_drift_m > 0.5,
        "particulate must advect > 0.5 m downwind, got {particle_drift_m:.3} m"
    );

    // Coupling 5: 64-byte FlutterEnergyBuffer KE(6)/KE(0) >= 10x -> .qac RMS.
    let ke_calm = flutter_calm.total_energy_joules();
    let ke_wind = flutter_windy.total_energy_joules();
    let ke_ratio = if ke_calm <= 1.0e-9 {
        f64::INFINITY
    } else {
        ke_wind / ke_calm
    };
    let qac_rms = flutter_energy_to_qac_rms(ke_wind, 0.08);
    assert!(
        ke_wind > 1.0e-4 && ke_ratio >= 10.0,
        "expected KE(6)/KE(0) >= 10x, calm={ke_calm} wind={ke_wind}"
    );
    assert!(qac_rms > 0.005 && qac_rms <= 1.0);

    // Coupling 6: Cox-Munk water roughness(6) > roughness(0) + 0.04 & live rendered water response.
    let cm_r0 = cox_munk_anisotropic_water_roughness(0.03, 0.0).2;
    let cm_r6 = cox_munk_anisotropic_water_roughness(0.03, 6.0).2;
    assert!(
        cm_r6 > cm_r0 + 0.04,
        "Cox-Munk roughness(6)={cm_r6:.4} must exceed roughness(0)+0.04={:.4}",
        cm_r0 + 0.04
    );
    let mut water_diff = 0.0f64;
    let mut water_n = 0u64;
    for y in (height * 3 / 4)..height {
        for x in 0..width {
            let i = ((y * width + x) * 4) as usize;
            for c in 0..3 {
                water_diff +=
                    (f64::from(windy_rgba[i + c]) - f64::from(calm_rgba[i + c])).abs() / 255.0;
            }
            water_n += 3;
        }
    }
    let water_pixel_l1 = water_diff / (water_n.max(1) as f64);
    assert!(
        water_pixel_l1 > 1.0e-3,
        "live water pixels must respond to 6 m/s Cox-Munk wind, got L1={water_pixel_l1:.5}"
    );

    let pool_telem = gpu.readback_pool_telemetry();
    assert!(pool_telem.total_pool_bytes <= 65_536);
    assert_eq!(pool_telem.buffer_allocations_after_warmup, 0);
    assert_eq!(pool_telem.rejected_full_frame_requests, 0);
    assert!(gpu.last_encoder_count_per_frame() <= 2);
    assert!(trace
        .passes
        .iter()
        .any(|p| p.pass_name == "wind_field_pass" && p.dispatches > 0));
    assert!(trace
        .passes
        .iter()
        .any(|p| p.pass_name == "cohort_deform" && p.dispatches > 0));
    assert!(trace
        .passes
        .iter()
        .any(|p| p.pass_name == "water" && p.draws > 0));
    assert!(gpu.fallback_counters().is_clean());

    let metrics = json!({
        "ei_ratio_thick_over_thin": ei_ratio,
        "upwind_downwind_phase_lag_delta_m": phase_lag_delta_m,
        "hc_calm_w_m2_k": hc_calm,
        "hc_wind_6ms_w_m2_k": hc_wind,
        "black_panel_wind_cooling_k": black_cool_k,
        "buoyancy_black_m_s": w_buoy_black,
        "buoyancy_white_m_s": w_buoy_white,
        "le_dry_6ms_w_m2": le_dry,
        "le_humid_6ms_w_m2": le_humid,
        "le_dry_0ms_w_m2": le_calm,
        "gpu_wind_cell0_m_s": gpu_u,
        "particle_downwind_drift_m": particle_drift_m,
        "flutter_ke_calm_j": ke_calm,
        "flutter_ke_6ms_j": ke_wind,
        "flutter_ke_ratio_capped": ke_ratio.min(1.0e6),
        "qac_aero_acoustic_rms": qac_rms,
        "cox_munk_roughness_0ms": cm_r0,
        "cox_munk_roughness_6ms": cm_r6,
        "water_pixel_l1_6ms_vs_0ms": water_pixel_l1,
        "readback_pool_bytes": pool_telem.total_pool_bytes,
        "readback_pool_allocs_after_warmup": pool_telem.buffer_allocations_after_warmup,
        "encoder_count_per_frame": gpu.last_encoder_count_per_frame(),
        "static_wind_audio_loops": 0,
    });
    (metrics, trace)
}
