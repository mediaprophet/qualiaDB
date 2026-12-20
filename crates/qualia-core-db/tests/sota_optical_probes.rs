//! WP-SOTA-01 Headless Vulkan (llvmpipe) Verification Telemetry, Pass-Trace, AOV & Optical Probe Runner.

#![cfg(all(feature = "gpu-runtime", not(target_arch = "wasm32")))]

mod sota_optical_probes_support;

use qualia_core_db::container_10d::MaterialRecord;
use qualia_core_db::render::gpu::{AovOutputMode, PortalGpu, RenderPassTrace};
use qualia_core_db::render::telemetry::SystemTelemetry;
use serde_json::json;
use sota_optical_probes_support::cluster_light_probe::run_multi_light_cluster_probe;
use sota_optical_probes_support::gtao_probe::run_gtao_crevice_probe;
use sota_optical_probes_support::probes::{
    build_showcase_scene, run_cornell_gi_probe, run_mirror_sphere_ibl_probe, run_seam_2x2_probe,
    run_shadow_grounding_probe, upload_scene,
};
use sota_optical_probes_support::water_probe::run_water_reflection_ibl_probe;
use sota_optical_probes_support::{non_black_pixel_fraction, write_rgba8_png, ProceduralScene};
use std::path::{Path, PathBuf};

enum ProbeOutputDir {
    Explicit(PathBuf),
    Temporary(tempfile::TempDir),
}

impl ProbeOutputDir {
    fn resolve() -> Self {
        match std::env::var_os("ETALON_PROBE_OUTPUT_DIR") {
            Some(dir) if !dir.is_empty() => {
                let path = PathBuf::from(dir);
                std::fs::create_dir_all(&path).expect("create probe output directory");
                Self::Explicit(path)
            }
            _ => Self::Temporary(tempfile::tempdir().expect("create temporary probe directory")),
        }
    }

    fn path(&self) -> &Path {
        match self {
            Self::Explicit(path) => path.as_path(),
            Self::Temporary(temp) => temp.path(),
        }
    }
}

struct EnvGuard {
    key: &'static str,
    previous: Option<std::ffi::OsString>,
}

impl EnvGuard {
    fn set(key: &'static str, value: &str) -> Self {
        let previous = std::env::var_os(key);
        // SAFETY: All GPU tests in this module are serialized via `#[serial_test::serial(gpu)]`.
        unsafe { std::env::set_var(key, value) };
        Self { key, previous }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        // SAFETY: Serialized via `#[serial_test::serial(gpu)]`.
        unsafe {
            match &self.previous {
                Some(prev) => std::env::set_var(self.key, prev),
                None => std::env::remove_var(self.key),
            }
        }
    }
}

fn require_gpu() -> bool {
    match PortalGpu::new_offscreen(16, 16, 0) {
        Ok(_) => true,
        Err(err) => {
            assert!(
                std::env::var_os("QUALIA_REQUIRE_GPU_TESTS").is_none(),
                "QUALIA_REQUIRE_GPU_TESTS is set but no Vulkan/wgpu adapter initialized: {err}"
            );
            false
        }
    }
}

#[test]
#[serial_test::serial(gpu)]
fn pass_trace_reachability() {
    if !require_gpu() {
        return;
    }
    let out_guard = ProbeOutputDir::resolve();
    let out_dir = out_guard.path();
    let trace_path = out_dir.join("pass_trace_reachability_check.json");
    let _strict = EnvGuard::set("ETALON_STRICT_NO_FALLBACK", "1");
    let _trace_env = EnvGuard::set("ETALON_PASS_TRACE_PATH", trace_path.to_str().unwrap());

    let mut renderer = PortalGpu::new_offscreen(160, 160, 0).expect("headless offscreen renderer");
    renderer.set_sky_preset(0);
    renderer.set_shadows_enabled(true);
    renderer.set_screen_space_ao_enabled(true);
    renderer.set_camera_target(0.35, 0.35, 3.8, 0.0, -0.2, 0.0);

    let scene = build_showcase_scene(&mut renderer);
    upload_scene(&mut renderer, &scene).expect("upload showcase scene under strict mode");
    renderer
        .render(0.0, &SystemTelemetry::default())
        .expect("headless render must succeed");

    let trace = renderer.last_pass_trace();
    assert!(trace.strict_no_fallback);
    assert!(trace.fallback_counters.is_clean());
    assert!(
        trace.ibl_cubemap_bound,
        "cubemap IBL must be bound in frame group 0"
    );
    assert_eq!(
        trace.active_tonemap, "agx",
        "HDR bloom/output path must preserve AgX tonemapping"
    );
    assert!(
        trace
            .find_pass("ibl_cubemap_convolve")
            .is_some_and(|p| p.dispatches > 0),
        "ibl_cubemap_convolve pass must execute with dispatches > 0 on initial lighting setup"
    );
    assert!(trace.total_draws() > 0, "pass trace must record live draws");
    assert!(
        trace.find_pass("mesh_opaque").is_some_and(|p| p.draws > 0),
        "mesh_opaque pass must be reachable with draws > 0"
    );
    assert!(
        trace.find_pass("sky").is_some_and(|p| p.draws > 0),
        "sky pass must be reachable with draws > 0"
    );
    assert!(
        trace.find_pass("sun_shadow_csm4").is_some_and(|p| {
            p.draws > 0 && p.bound_resources.iter().any(|r| r == "cascades:4")
        }),
        "sun_shadow_csm4 pass must be reachable with 4 cascades and draws > 0"
    );
    assert!(
        trace.find_pass("ao_prepass").is_some_and(|p| p.draws > 0)
            && trace.find_pass("ao_generate").is_some_and(|p| p.draws > 0)
            && trace
                .find_pass("ao_temporal_denoise")
                .is_some_and(|p| p.draws > 0),
        "AO prepass, GTAO generate, and temporal denoise passes must be reachable with draws > 0"
    );
    assert!(
        trace.find_pass("bloom").is_some() || trace.find_pass("output_chain").is_some(),
        "post-processing output pass (bloom or output_chain) must execute"
    );

    let raw_json = std::fs::read_to_string(&trace_path).expect("read dumped pass trace JSON");
    let parsed: RenderPassTrace = serde_json::from_str(&raw_json).expect("parse pass trace JSON");
    assert_eq!(parsed, *trace);
    let _ = std::fs::remove_file(&trace_path);
}

#[test]
#[serial_test::serial(gpu)]
fn zero_fallback_enforcement() {
    if !require_gpu() {
        return;
    }

    let missing_digest = [0xABu8; 32];
    let missing_hex = etalon_render::verification_telemetry::hex_digest(&missing_digest);

    let mut missing_mat = MaterialRecord::legacy_default();
    missing_mat.base_color_texture = missing_digest;
    let mut missing_scene = ProceduralScene::new();
    let mat_id = missing_scene.add_material(missing_mat);
    missing_scene.add_quad(
        [
            [-1.0, -1.0, 0.0],
            [1.0, -1.0, 0.0],
            [1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0],
        ],
        [0.0, 0.0, 1.0],
        1.0,
        mat_id,
    );

    // 1. Strict mode MUST hard-fail with exact material index, slot name, and missing SHA-256 hex.
    {
        let _strict = EnvGuard::set("ETALON_STRICT_NO_FALLBACK", "1");
        let mut renderer = PortalGpu::new_offscreen(64, 64, 0).expect("offscreen renderer");
        let err = upload_scene(&mut renderer, &missing_scene)
            .expect_err("ETALON_STRICT_NO_FALLBACK=1 must reject missing texture digest");
        assert!(
            err.contains("material[0]"),
            "missing material index in: {err}"
        );
        assert!(err.contains("base colour"), "missing slot name in: {err}");
        assert!(err.contains(&missing_hex), "missing hex digest in: {err}");
        assert_eq!(renderer.fallback_counters().neutral_texture_fallbacks, 1);
        assert_eq!(
            renderer.fallback_counters().missing_sha256_digests,
            vec![missing_hex.clone()]
        );
        let render_err = renderer
            .render(0.0, &SystemTelemetry::default())
            .expect_err(
                "render must fail closed while fallback counters are non-zero under strict mode",
            );
        assert!(render_err.contains("ETALON_STRICT_NO_FALLBACK"));
    }

    // 2. Non-strict mode preserves fallback while accurately recording telemetry.
    {
        let _non_strict = EnvGuard::set("ETALON_STRICT_NO_FALLBACK", "0");
        let mut renderer = PortalGpu::new_offscreen(64, 64, 0).expect("offscreen renderer");
        upload_scene(&mut renderer, &missing_scene)
            .expect("non-strict mode should permit neutral fallback");
        assert_eq!(renderer.fallback_counters().neutral_texture_fallbacks, 1);
        assert_eq!(
            renderer.fallback_counters().missing_sha256_digests,
            vec![missing_hex]
        );
        renderer
            .render(0.0, &SystemTelemetry::default())
            .expect("non-strict render should succeed");
    }

    // 3. When all referenced textures are resident, strict mode passes cleanly with 0 fallbacks.
    {
        let _strict = EnvGuard::set("ETALON_STRICT_NO_FALLBACK", "1");
        let mut renderer = PortalGpu::new_offscreen(64, 64, 0).expect("offscreen renderer");
        let scene = build_showcase_scene(&mut renderer);
        upload_scene(&mut renderer, &scene).expect("resident textures must pass strict mode");
        renderer
            .render(0.0, &SystemTelemetry::default())
            .expect("render with resident textures must pass strict mode");
        assert!(renderer.fallback_counters().is_clean());
    }
}

#[test]
#[serial_test::serial(gpu)]
fn optical_probe_suite_and_aov_bundle() {
    if !require_gpu() {
        return;
    }

    let out_guard = ProbeOutputDir::resolve();
    let out_dir = out_guard.path();
    let trace_path = out_dir.join("render_pass_trace.json");
    let _strict = EnvGuard::set("ETALON_STRICT_NO_FALLBACK", "1");

    const W: u32 = 256;
    const H: u32 = 256;
    let mut renderer = PortalGpu::new_offscreen(W, H, 0).expect("headless offscreen renderer");
    renderer.set_sky_preset(0);
    renderer.set_lighting(0.55, 0.85, 0.45, 2.2, 0.35);
    renderer.set_shadows_enabled(true);
    renderer.set_screen_space_ao_enabled(true);
    renderer.set_screen_space_ao(0.85, 0.90, 0.02);
    renderer.set_camera_target(0.32, 0.34, 3.6, 0.0, -0.22, 0.0);

    let showcase = build_showcase_scene(&mut renderer);
    upload_scene(&mut renderer, &showcase).expect("upload showcase scene");

    let beauty_trace = {
        let _trace_guard = EnvGuard::set("ETALON_PASS_TRACE_PATH", trace_path.to_str().unwrap());
        let beauty_rgba = renderer
            .render_aov_rgba8(AovOutputMode::Beauty, 0.0, &SystemTelemetry::default())
            .expect("render beauty");
        write_rgba8_png(&out_dir.join("beauty.png"), W, H, &beauty_rgba);
        assert!(non_black_pixel_fraction(&beauty_rgba) > 0.25);
        renderer.last_pass_trace().clone()
    };

    let mut aov_coverage = serde_json::Map::new();
    for mode in AovOutputMode::ALL {
        if mode == AovOutputMode::Beauty {
            continue;
        }
        let rgba = renderer
            .render_aov_rgba8(mode, 0.0, &SystemTelemetry::default())
            .unwrap_or_else(|e| panic!("render AOV {mode:?}: {e}"));
        let stem = mode.filename_stem();
        write_rgba8_png(&out_dir.join(format!("{stem}.png")), W, H, &rgba);
        let frac = non_black_pixel_fraction(&rgba);
        assert!(
            frac > 0.05,
            "AOV `{stem}` unexpectedly blank (fraction={frac})"
        );
        aov_coverage.insert(stem.to_string(), json!(frac));
    }

    let mirror_metrics = run_mirror_sphere_ibl_probe(&out_dir, W, H);
    let water_metrics = run_water_reflection_ibl_probe(&out_dir, W, H);
    let shadow_metrics = run_shadow_grounding_probe(&out_dir, W, H);
    let cornell_metrics = run_cornell_gi_probe(&out_dir, W, H);
    let seam_metrics = run_seam_2x2_probe(&out_dir, 128);
    let gtao_metrics = run_gtao_crevice_probe(&out_dir, 320, 256);
    let (cluster_metrics, cluster_trace) = run_multi_light_cluster_probe(&out_dir, 384, 256);
    let (terrain_metrics, terrain_trace) =
        sota_optical_probes_support::terrain_probe::run_terrain_triplanar_probe(&out_dir, 384, 256);
    let (biome_metrics, biome_trace) =
        sota_optical_probes_support::biome_probe::run_biome_scatter_hzb_probe(&out_dir, 512, 320);
    let (skinning_metrics, skinning_trace) =
        sota_optical_probes_support::skinning_probe::run_gpu_skinning_parity_probe(
            &out_dir, 384, 320,
        );
    let (mat5_metrics, mat5_trace) =
        sota_optical_probes_support::mat5_probe::run_mat5_optical_layers_probe(&out_dir, 680, 400);
    let (svt_metrics, svt_trace) =
        sota_optical_probes_support::svt_probe::run_svt_mip_feedback_probe(&out_dir, 512, 320);
    let (gi_ladder_metrics, gi_h3_trace, gi_h5_trace) =
        sota_optical_probes_support::gi_probe::run_gi_reflections_ladder_probe(&out_dir, 384, 256);
    let (thermal_emf_metrics, thermal_emf_trace) =
        sota_optical_probes_support::thermal_probe::run_differential_solar_heating_probe(
            &out_dir, 384, 256,
        );
    let (meshlet_watertight_metrics, meshlet_cut_trace) =
        sota_optical_probes_support::meshlet_probe::run_meshlet_watertight_and_lod0_probe(
            &out_dir, 512, 320,
        );
    let (cohort_compute_metrics, cohort_compute_trace) =
        sota_optical_probes_support::cohort_probe::run_cohort_euler_bernoulli_probe(
            &out_dir, 512, 320,
        );

    // Emit the live WP-SOTA-14 cohort_deform + meshlet_dag_cut pass trace as render_pass_trace.json.
    std::fs::write(
        &trace_path,
        serde_json::to_string_pretty(&cohort_compute_trace)
            .expect("serialize cohort_compute render_pass_trace"),
    )
    .expect("write render_pass_trace.json");

    let report = json!({
        "work_packet": "WP-SOTA-14",
        "output_dir": out_dir.display().to_string(),
        "viewport": [W, H],
        "strict_no_fallback": true,
        "fallback_counters": cohort_compute_trace.fallback_counters,
        "pass_trace_summary": {
            "pass_count": cohort_compute_trace.passes.len(),
            "total_draws": cohort_compute_trace.total_draws(),
            "total_dispatches": cohort_compute_trace.total_dispatches(),
            "active_tonemap": cohort_compute_trace.active_tonemap,
            "hdr_active": cohort_compute_trace.hdr_active,
            "ibl_cubemap_bound": cohort_compute_trace.ibl_cubemap_bound,
            "passes": cohort_compute_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "meshlet_cut_pass_trace_summary": {
            "pass_count": meshlet_cut_trace.passes.len(),
            "total_draws": meshlet_cut_trace.total_draws(),
            "total_dispatches": meshlet_cut_trace.total_dispatches(),
            "passes": meshlet_cut_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "thermal_emf_pass_trace_summary": {
            "pass_count": thermal_emf_trace.passes.len(),
            "total_draws": thermal_emf_trace.total_draws(),
            "total_dispatches": thermal_emf_trace.total_dispatches(),
            "passes": thermal_emf_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "gi_h3_pass_trace_summary": {
            "pass_count": gi_h3_trace.passes.len(),
            "total_draws": gi_h3_trace.total_draws(),
            "total_dispatches": gi_h3_trace.total_dispatches(),
            "passes": gi_h3_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "gi_h5_pass_trace_summary": {
            "pass_count": gi_h5_trace.passes.len(),
            "total_draws": gi_h5_trace.total_draws(),
            "total_dispatches": gi_h5_trace.total_dispatches(),
            "passes": gi_h5_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "svt_pass_trace_summary": {
            "pass_count": svt_trace.passes.len(),
            "total_draws": svt_trace.total_draws(),
            "total_dispatches": svt_trace.total_dispatches(),
            "passes": svt_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "mat5_pass_trace_summary": {
            "pass_count": mat5_trace.passes.len(),
            "total_draws": mat5_trace.total_draws(),
            "total_dispatches": mat5_trace.total_dispatches(),
            "passes": mat5_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "skinning_pass_trace_summary": {
            "pass_count": skinning_trace.passes.len(),
            "total_draws": skinning_trace.total_draws(),
            "total_dispatches": skinning_trace.total_dispatches(),
            "passes": skinning_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "biome_pass_trace_summary": {
            "pass_count": biome_trace.passes.len(),
            "total_draws": biome_trace.total_draws(),
            "total_dispatches": biome_trace.total_dispatches(),
            "passes": biome_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "terrain_pass_trace_summary": {
            "pass_count": terrain_trace.passes.len(),
            "total_draws": terrain_trace.total_draws(),
            "total_dispatches": terrain_trace.total_dispatches(),
            "passes": terrain_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "cluster_pass_trace_summary": {
            "pass_count": cluster_trace.passes.len(),
            "total_draws": cluster_trace.total_draws(),
            "total_dispatches": cluster_trace.total_dispatches(),
            "passes": cluster_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "beauty_pass_trace_summary": {
            "pass_count": beauty_trace.passes.len(),
            "total_draws": beauty_trace.total_draws(),
            "total_dispatches": beauty_trace.total_dispatches(),
            "passes": beauty_trace.passes.iter().map(|p| p.pass_name.as_str()).collect::<Vec<_>>(),
        },
        "aov_non_black_coverage": aov_coverage,
        "probes": {
            "mirror_sphere_ibl": mirror_metrics,
            "water_reflection_ibl": water_metrics,
            "shadow_grounding": shadow_metrics,
            "cornell_gi": cornell_metrics,
            "gi_reflections_ladder": gi_ladder_metrics,
            "differential_solar_heating_black_vs_white": thermal_emf_metrics,
            "meshlet_watertight_and_lod0_integrity": meshlet_watertight_metrics,
            "cohort_euler_bernoulli_compute": cohort_compute_metrics,
            "seam_2x2": seam_metrics,
            "gtao_crevice": gtao_metrics,
            "multi_light_cluster": cluster_metrics,
            "terrain_triplanar": terrain_metrics,
            "biome_scatter_hzb": biome_metrics,
            "gpu_skinning_parity": skinning_metrics,
            "mat5_optical_layers": mat5_metrics,
            "svt_mip_feedback": svt_metrics,
        }
    });
    std::fs::write(
        out_dir.join("probe_metrics.json"),
        serde_json::to_string_pretty(&report).expect("serialize probe_metrics.json"),
    )
    .expect("write probe_metrics.json");

    for required in [
        "beauty.png",
        "albedo.png",
        "normal.png",
        "orm.png",
        "ao.png",
        "shadow.png",
        "indirect.png",
        "lod_heatmap.png",
        "meshlet_lod_beauty.png",
        "meshlet_lod_heatmap.png",
        "cohort_euler_bernoulli_beauty.png",
        "mirror_sphere_ibl.png",
        "water_reflection_ibl.png",
        "shadow_grounding.png",
        "cornell_gi.png",
        "cornell_gi_indirect.png",
        "gi_h3_ddgi_ssr_beauty.png",
        "gi_h5_rt_surfel_beauty.png",
        "solar_heating_black_vs_white_beauty.png",
        "solar_heating_black_vs_white_lwir.png",
        "seam_2x2.png",
        "gtao_crevice.png",
        "gtao_crevice_ao.png",
        "multi_light_cluster.png",
        "terrain_triplanar.png",
        "terrain_triplanar_albedo.png",
        "terrain_triplanar_normal.png",
        "terrain_triplanar_orm.png",
        "biome_scatter_beauty.png",
        "biome_scatter_lod_heatmap.png",
        "biome_scatter_shadow.png",
        "skinning_rest_beauty.png",
        "skinning_posed_beauty.png",
        "skinning_posed_normal.png",
        "skinning_posed_shadow.png",
        "mat5_optical_gallery.png",
        "mat5_optical_albedo.png",
        "mat5_optical_normal.png",
        "mat5_optical_orm.png",
        "svt_beauty.png",
        "svt_albedo.png",
        "svt_lod_heatmap.png",
        "render_pass_trace.json",
        "probe_metrics.json",
    ] {
        let p = out_dir.join(required);
        let meta = std::fs::metadata(&p)
            .unwrap_or_else(|e| panic!("expected output `{}` missing: {e}", p.display()));
        assert!(meta.len() > 0, "expected output `{}` is empty", p.display());
    }
}
