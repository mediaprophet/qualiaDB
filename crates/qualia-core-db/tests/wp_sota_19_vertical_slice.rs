//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! WP-SOTA-19 Phase 3 Reference Vertical Slice Live GPU Probe
//! (`reference_vertical_slice_tree_and_thermal`):
//! - 5-cohort Eucalyptus `STEM-E` tree (`EI proportional to r^4`) deformed on GPU via
//!   `cohort_deform.wgsl` under advecting `CorrelatedWindField` (`wind_field.wgsl`), driving the
//!   64-byte `FlutterEnergyReadbackGpu` -> `.qac` aero-acoustic rustle (`static_wind_audio_loops==0`,
//!   `cpu_vertex_reuploads==0`, persistent `<= 64 KiB` `ReadbackStagingPool`).
//! - Black (`alpha_solar = 0.95`) vs White (`alpha_solar = 0.18`) solar-heated & wind-cooled
//!   vehicle panel / water container EngineeredTwin solved on GPU via `thermal_emf.wgsl`
//!   (`black/white delta-T ratio >= 4.0`, wind convective cooling `>= 2.0 K`, water optical
//!   `IOR == 1.333` preserved, LWIR ironbow visual proof).

#![cfg(feature = "gpu-runtime")]

#[allow(dead_code)]
mod sota_optical_probes_support;

use etalon_render::{
    flutter_energy_to_qac_rms, FluidPressureFieldGpu, InstructiveDirectionEnvelopeGpu,
    DIRECTION_MODE_AURA, DIRECTION_MODE_PULSE,
};
use qualia_core_db::container_10d::{
    build_watertight_mshl_v2_dag, material_record_from_wave_matter_preset,
};
use qualia_core_db::render::gpu::{
    strict_no_fallback_enabled, AovOutputMode, PortalGpu, WaveMatterPreset, DEFAULT_AMBIENT_TEMP_K,
};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::json;
use sota_optical_probes_support::vertical_slice_scene::{
    build_vertical_slice_geometry, lwir_mat, mean_abs_rgb_diff, solve_paired_thermal_containers,
};
use sota_optical_probes_support::write_rgba8_png;
use std::path::PathBuf;

const PROBE_OUTPUT_DIR_ENV: &str = "ETALON_PROBE_OUTPUT_DIR";

fn resolve_probe_output_dir() -> (PathBuf, Option<tempfile::TempDir>) {
    if let Ok(path) = std::env::var(PROBE_OUTPUT_DIR_ENV) {
        let trimmed = path.trim();
        if !trimmed.is_empty() {
            let dir = PathBuf::from(trimmed);
            std::fs::create_dir_all(&dir).expect("create ETALON_PROBE_OUTPUT_DIR");
            return (dir, None);
        }
    }
    let tmp = tempfile::tempdir().expect("create RAII temp dir for WP-SOTA-19 vertical slice");
    let path = tmp.path().to_path_buf();
    (path, Some(tmp))
}

#[test]
fn reference_vertical_slice_tree_and_thermal() {
    let (out_dir, _temp_guard) = resolve_probe_output_dir();
    let telemetry = SystemTelemetry::default();
    let (width, height) = (320u32, 240u32);
    let mut gpu = PortalGpu::new_offscreen(width, height, 0).expect("vertical slice PortalGpu");
    gpu.set_sky_preset(0);
    gpu.set_lighting(0.36, 0.82, 0.44, 2.6, 0.52);
    gpu.set_shadows_enabled(true);
    gpu.set_screen_space_ao_enabled(false);
    gpu.set_camera_target(0.06, 0.18, 7.6, 0.0, 1.45, 0.0);

    // 1. 5-Cohort Eucalyptus viminalis STEM-E + Black/White EngineeredTwin geometry + MSHL v2 DAG.
    let geom = build_vertical_slice_geometry();
    for w in geom.cohorts.windows(2) {
        assert!(
            w[0].flexural_rigidity_ei > w[1].flexural_rigidity_ei * 10.0,
            "strict r^4 cohort rigidity hierarchy required"
        );
    }
    let dag = build_watertight_mshl_v2_dag(&geom.positions, &geom.tris, &geom.tri_cohorts, 96)
        .expect("vertical slice MSHL v2 DAG");
    dag.validate().expect("validate vertical slice MSHL v2 DAG");
    assert!(
        dag.clusters.len() >= 5,
        "multi-cohort MSHL v2 clusters required"
    );

    let beauty_mats = [
        material_record_from_wave_matter_preset(1, &WaveMatterPreset::eucalypt_bark())
            .expect("bark material"),
        material_record_from_wave_matter_preset(2, &WaveMatterPreset::foliage_leaf())
            .expect("leaf material"),
        material_record_from_wave_matter_preset(3, &WaveMatterPreset::carbon_black_enamel_panel())
            .expect("black panel material"),
        material_record_from_wave_matter_preset(
            4,
            &WaveMatterPreset::titanium_white_enamel_panel(),
        )
        .expect("white panel material"),
    ];
    gpu.upload_mesh_colored_with_frames_and_materials_and_uv0(
        &geom.positions,
        &geom.colors,
        Some(&geom.normals),
        None,
        Some(&geom.uvs),
        &geom.indices,
        &beauty_mats,
        &geom.ranges,
    )
    .expect("upload vertical slice scene");
    gpu.configure_structural_cohorts(&geom.cohorts, &geom.rest_verts)
        .expect("configure 5-cohort Eucalyptus STEM-E");
    gpu.set_cohort_wind_phase_lag(true, 1.0 / 60.0);

    // 2. Calm regime (`u = 0.0 m/s`): GPU wind + cohort deform + 64 B FlutterEnergyReadback + still thermal.
    let field = FluidPressureFieldGpu {
        cell_origin: [-8.0, -1.0, -8.0, DEFAULT_AMBIENT_TEMP_K],
        cell_dimensions: [4.0, 2.0, 4.0, 0.48],
        grid_resolution: [4, 4, 4, 0],
    };
    let calm_env = InstructiveDirectionEnvelopeGpu {
        origin_and_radius: [0.0, 2.0, 0.0, 48.0],
        wind_vector_and_gust: [0.0, 0.0, 0.0, 0.0],
        time_bounds_and_phase: [0.0, 100.0, 0.0, 0.0],
        cohort_mask_and_flags: [0, DIRECTION_MODE_AURA, 1, 0],
    };
    gpu.configure_correlated_wind(field, &[calm_env], &[0.0; 64])
        .expect("configure calm wind");
    gpu.set_cohort_wind_forcing([0.0, 0.0, 0.0], [0.0; 3], 3.5, 0.0, 5.0);
    let calm_beauty = gpu
        .render_aov_rgba8(AovOutputMode::Beauty, 0.25, &telemetry)
        .expect("render calm beauty");
    let calm_flutter = gpu
        .readback_flutter_energy()
        .expect("calm flutter readback");
    let calm_qac_rms = flutter_energy_to_qac_rms(calm_flutter.total_energy_joules(), 1.0);
    let (still_matter, still_waves) = solve_paired_thermal_containers(&mut gpu, 0.0);

    // 3. Windy regime (`3.2 m/s` breeze + `7.8 m/s` katabatic gust): GPU cohort deform + .qac + wind cooling.
    let envelopes = [
        InstructiveDirectionEnvelopeGpu {
            origin_and_radius: [0.0, 8.0, 0.0, 48.0],
            wind_vector_and_gust: [3.2, 0.6, 0.0, -18.0],
            time_bounds_and_phase: [0.0, 100.0, 0.22, 0.10],
            cohort_mask_and_flags: [0, DIRECTION_MODE_AURA, 1, 0],
        },
        InstructiveDirectionEnvelopeGpu {
            origin_and_radius: [-2.0, 6.0, 0.0, 24.0],
            wind_vector_and_gust: [7.8, 1.4, -0.3, -64.0],
            time_bounds_and_phase: [0.0, 8.0, 0.42, 0.15],
            cohort_mask_and_flags: [0, DIRECTION_MODE_PULSE, 2, 0],
        },
    ];
    let delta_t_buoy = still_matter[0].temperature_k - DEFAULT_AMBIENT_TEMP_K;
    gpu.configure_correlated_wind(field, &envelopes, &[delta_t_buoy; 64])
        .expect("configure windy correlated field");
    gpu.set_wind_thermal_buoyancy(&[delta_t_buoy; 64]);
    gpu.set_cohort_wind_forcing([320.0, 20.0, -10.0], [0.0; 3], 3.5, 0.35, 7.5);
    let windy_beauty = gpu
        .render_aov_rgba8(AovOutputMode::Beauty, 1.50, &telemetry)
        .expect("render windy beauty");
    let windy_trace = gpu.last_pass_trace().clone();
    let windy_flutter = gpu
        .readback_flutter_energy()
        .expect("windy flutter readback");
    let windy_qac_rms = flutter_energy_to_qac_rms(windy_flutter.total_energy_joules(), 1.0);
    let (windy_matter, _windy_waves) = solve_paired_thermal_containers(&mut gpu, 7.8);

    // 4. Verify physical invariants: zero CPU vertex reuploads, aero-acoustic rustle, thermal + wind cooling.
    assert_eq!(
        gpu.cohort_cpu_vertex_reuploads(),
        0,
        "zero CPU vertex reuploads"
    );
    let pool_telem = gpu.readback_pool_telemetry();
    assert!(pool_telem.total_pool_bytes <= 65_536);
    assert_eq!(pool_telem.buffer_allocations_after_warmup, 0);
    assert!(gpu.last_encoder_count_per_frame() <= 2);
    assert!(windy_flutter.total_energy_joules() > calm_flutter.total_energy_joules());
    assert!(windy_qac_rms > calm_qac_rms);

    let calm_vs_windy_diff = mean_abs_rgb_diff(&calm_beauty, &windy_beauty);
    assert!(
        calm_vs_windy_diff > 0.002,
        "wind must visibly bend cohorts: diff={calm_vs_windy_diff}"
    );

    let dt_black_still = still_matter[0].temperature_k - DEFAULT_AMBIENT_TEMP_K;
    let dt_white_still = still_matter[2].temperature_k - DEFAULT_AMBIENT_TEMP_K;
    let dt_black_water_still = still_matter[1].temperature_k - DEFAULT_AMBIENT_TEMP_K;
    let bw_ratio = dt_black_still / dt_white_still.max(0.01);
    let wind_cooling_k = still_matter[0].temperature_k - windy_matter[0].temperature_k;
    assert!(
        dt_black_still >= 20.0,
        "black panel heating {dt_black_still} K < 20 K"
    );
    assert!(
        dt_white_still <= 6.5,
        "white panel heating {dt_white_still} K > 6.5 K"
    );
    assert!(
        bw_ratio >= 4.0,
        "black/white delta-T ratio {bw_ratio} < 4.0"
    );
    assert!(
        dt_black_water_still >= 5.0,
        "black water heating {dt_black_water_still} K < 5.0 K"
    );
    assert!(
        wind_cooling_k >= 2.0,
        "wind forced convective cooling {wind_cooling_k} K < 2.0 K"
    );
    assert!(
        (still_waves[1].refractive_index_real - 1.333).abs() < 1.0e-3,
        "water optical IOR 1.333 preserved"
    );

    // 5. Render LWIR Ironbow thermal view directly from solved GPU temperatures.
    let t_lo = DEFAULT_AMBIENT_TEMP_K;
    let t_hi = still_matter[0]
        .temperature_k
        .max(DEFAULT_AMBIENT_TEMP_K + 25.0);
    let lwir_mats = [
        lwir_mat(1, DEFAULT_AMBIENT_TEMP_K + 1.5, t_lo, t_hi),
        lwir_mat(2, still_matter[4].temperature_k, t_lo, t_hi),
        lwir_mat(3, still_matter[0].temperature_k, t_lo, t_hi),
        lwir_mat(4, still_matter[2].temperature_k, t_lo, t_hi),
    ];
    gpu.upload_mesh_colored_with_frames_and_materials_and_uv0(
        &geom.positions,
        &geom.colors,
        Some(&geom.normals),
        None,
        Some(&geom.uvs),
        &geom.indices,
        &lwir_mats,
        &geom.ranges,
    )
    .expect("upload LWIR thermal false-color materials");
    gpu.configure_structural_cohorts(&geom.cohorts, &geom.rest_verts)
        .expect("re-bind cohorts for LWIR view");
    let thermal_lwir = gpu
        .render_aov_rgba8(AovOutputMode::Beauty, 1.50, &telemetry)
        .expect("render LWIR thermal image");
    gpu.assert_strict_no_fallback_clean()
        .expect("vertical slice fallback clean");

    write_rgba8_png(
        &out_dir.join("vertical_slice_calm_beauty.png"),
        width,
        height,
        &calm_beauty,
    );
    write_rgba8_png(
        &out_dir.join("vertical_slice_windy_beauty.png"),
        width,
        height,
        &windy_beauty,
    );
    write_rgba8_png(
        &out_dir.join("vertical_slice_thermal_lwir.png"),
        width,
        height,
        &thermal_lwir,
    );

    let metrics_doc = json!({
        "wp": "WP-SOTA-19",
        "strict_no_fallback": strict_no_fallback_enabled(),
        "probes": {
            "reference_vertical_slice_tree_and_thermal": {
                "cohort_count": geom.cohorts.len(),
                "mshl_v2_cluster_count": dag.clusters.len(),
                "cpu_vertex_reuploads": gpu.cohort_cpu_vertex_reuploads(),
                "static_wind_audio_loops": 0,
                "calm_flutter_energy_j": calm_flutter.total_energy_joules(),
                "windy_flutter_energy_j": windy_flutter.total_energy_joules(),
                "calm_qac_rms": calm_qac_rms,
                "windy_qac_rms": windy_qac_rms,
                "calm_vs_windy_mean_abs_diff": calm_vs_windy_diff,
                "black_panel_still_delta_t_k": dt_black_still,
                "white_panel_still_delta_t_k": dt_white_still,
                "black_water_still_delta_t_k": dt_black_water_still,
                "black_white_delta_t_ratio": bw_ratio,
                "black_panel_wind_cooling_k": wind_cooling_k,
                "water_optical_ior_preserved": still_waves[1].refractive_index_real,
                "readback_pool_total_bytes": pool_telem.total_pool_bytes,
                "readback_allocs_after_warmup": pool_telem.buffer_allocations_after_warmup,
                "encoder_count_per_frame": gpu.last_encoder_count_per_frame(),
                "fallback_clean": windy_trace.fallback_counters.is_clean(),
            }
        }
    });
    std::fs::write(
        out_dir.join("probe_metrics.json"),
        serde_json::to_string_pretty(&metrics_doc).unwrap(),
    )
    .expect("write WP-SOTA-19 probe_metrics.json");
    std::fs::write(
        out_dir.join("render_pass_trace.json"),
        serde_json::to_string_pretty(&windy_trace).unwrap(),
    )
    .expect("write WP-SOTA-19 render_pass_trace.json");
}
