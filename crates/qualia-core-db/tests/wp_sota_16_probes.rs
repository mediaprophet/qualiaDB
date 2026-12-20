//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-16 Headless Vulkan (`llvmpipe`) Verification Suite:
//!   1. `taa_subpixel_convergence`
//!   2. `volumetric_aerial_sync`
//!   3. `correlated_wind_six_coupling_probe`
//!   4. `fauna_sensorium_lens_probe`
//! Defaults to RAII `tempfile::tempdir()` when `ETALON_PROBE_OUTPUT_DIR` is unset.

#![cfg(all(feature = "gpu-runtime", not(target_arch = "wasm32")))]

#[allow(dead_code)]
mod sota_optical_probes_support;

use qualia_core_db::render::gpu::PortalGpu;
use serde_json::json;
use sota_optical_probes_support::observer_lens_probe::run_fauna_sensorium_lens_probe;
use sota_optical_probes_support::taa_probe::run_taa_subpixel_convergence_probe;
use sota_optical_probes_support::volumetric_probe::run_volumetric_aerial_sync_probe;
use sota_optical_probes_support::wind_six_coupling_probe::run_correlated_wind_six_coupling_probe;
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
        // SAFETY: Serialized via `#[serial_test::serial(gpu)]`.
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
fn wp_sota_16_full_probe_suite() {
    if !require_gpu() {
        return;
    }
    let out_guard = ProbeOutputDir::resolve();
    let out_dir = out_guard.path();
    let _strict = EnvGuard::set("ETALON_STRICT_NO_FALLBACK", "1");

    let (taa_metrics, taa_trace) = run_taa_subpixel_convergence_probe(out_dir, 160, 120);
    let (volumetric_metrics, volumetric_trace) =
        run_volumetric_aerial_sync_probe(out_dir, 240, 180);
    let (wind_metrics, wind_trace) = run_correlated_wind_six_coupling_probe(out_dir, 256, 192);
    let (lens_metrics, lens_trace) = run_fauna_sensorium_lens_probe(out_dir, 224, 168);

    // Emit unified render_pass_trace.json containing all 4 live probe pass traces.
    let trace_bundle = json!({
        "taa_subpixel_convergence": taa_trace,
        "volumetric_aerial_sync": volumetric_trace,
        "correlated_wind_six_coupling": wind_trace,
        "fauna_sensorium_lens": lens_trace,
    });
    std::fs::write(
        out_dir.join("render_pass_trace.json"),
        serde_json::to_string_pretty(&trace_bundle).expect("serialize render_pass_trace.json"),
    )
    .expect("write render_pass_trace.json");

    let metrics_report = json!({
        "wp": "WP-SOTA-16",
        "strict_no_fallback": true,
        "probes": {
            "taa_subpixel_convergence": taa_metrics,
            "volumetric_aerial_sync": volumetric_metrics,
            "correlated_wind_six_coupling": wind_metrics,
            "fauna_sensorium_lens": lens_metrics,
        }
    });
    std::fs::write(
        out_dir.join("probe_metrics.json"),
        serde_json::to_string_pretty(&metrics_report).expect("serialize probe_metrics.json"),
    )
    .expect("write probe_metrics.json");

    for required in [
        "taa_before.png",
        "taa_converged.png",
        "taa_cas_sharpened.png",
        "taa_disocclusion.png",
        "volumetric_aerial_beauty.png",
        "refraction_glass_beauty.png",
        "refraction_no_glass_ref.png",
        "wind_calm_beauty.png",
        "wind_6ms_beauty.png",
        "lens_photopic.png",
        "lens_uv_pollinator.png",
        "lens_thermal_lwir.png",
        "lens_stokes_polarization.png",
        "lens_geomagnetic.png",
        "lens_assistive_okabe_ito.png",
        "render_pass_trace.json",
        "probe_metrics.json",
    ] {
        let p = out_dir.join(required);
        let meta = std::fs::metadata(&p)
            .unwrap_or_else(|e| panic!("expected output `{}` missing: {e}", p.display()));
        assert!(meta.len() > 0, "expected output `{}` is empty", p.display());
    }
}
