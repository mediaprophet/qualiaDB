//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! WP-SOTA-17 Headless Optical Probe Suite (`wp_sota_17_probes`):
//!   1. `multi_tier_h0_h1_h3_h5_parity` — Single unmodified `.hmc` Master rendered across
//!      `H0`, `H1`, `H3`, `H5` (+ `H6MultiDisplay` seam-safety) via `PortalGpu::apply_anvil_profile`.
//!   2. `zero_fallback_enforcement` — Fail-closed typed `Err` enforcement under
//!      `ETALON_STRICT_NO_FALLBACK=1` across all failure classes + positive control.
//!
//! Uses RAII `tempfile::tempdir()` by default when `ETALON_PROBE_OUTPUT_DIR` is unset.

#![cfg(all(feature = "gpu-runtime", not(target_arch = "wasm32")))]

#[allow(dead_code)]
mod sota_optical_probes_support;

use serde_json::json;
use sota_optical_probes_support::anvil_parity_probe::run_multi_tier_h0_h1_h3_h5_parity;
use sota_optical_probes_support::anvil_zero_fallback_probe::run_zero_fallback_enforcement_probe;
use std::path::PathBuf;

enum OutputDirGuard {
    Persistent(PathBuf),
    Temp(tempfile::TempDir),
}

impl OutputDirGuard {
    fn from_env() -> Self {
        if let Ok(val) = std::env::var("ETALON_PROBE_OUTPUT_DIR") {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                std::fs::create_dir_all(&p).expect("create ETALON_PROBE_OUTPUT_DIR");
                return Self::Persistent(p);
            }
        }
        Self::Temp(tempfile::tempdir().expect("create RAII tempdir for wp_sota_17_probes"))
    }

    fn path(&self) -> &std::path::Path {
        match self {
            Self::Persistent(p) => p.as_path(),
            Self::Temp(t) => t.path(),
        }
    }
}

#[test]
fn wp_sota_17_multi_tier_parity_and_zero_fallback_suite() {
    let out_guard = OutputDirGuard::from_env();
    let out_dir = out_guard.path();

    let (parity_metrics, parity_traces) = run_multi_tier_h0_h1_h3_h5_parity(out_dir, 256, 192);
    let zero_fallback_metrics = run_zero_fallback_enforcement_probe(128, 96);

    let metrics_doc = json!({
        "wp": "WP-SOTA-17",
        "strict_no_fallback": qualia_core_db::render::gpu::strict_no_fallback_enabled(),
        "probes": {
            "multi_tier_h0_h1_h3_h5_parity": parity_metrics,
            "zero_fallback_enforcement": zero_fallback_metrics,
        }
    });
    std::fs::write(
        out_dir.join("probe_metrics.json"),
        serde_json::to_string_pretty(&metrics_doc)
            .expect("serialize wp_sota_17 probe_metrics.json"),
    )
    .expect("write wp_sota_17 probe_metrics.json");

    std::fs::write(
        out_dir.join("render_pass_trace.json"),
        serde_json::to_string_pretty(&parity_traces)
            .expect("serialize wp_sota_17 render_pass_trace.json"),
    )
    .expect("write wp_sota_17 render_pass_trace.json");

    for expected in [
        "parity_h0_beauty.png",
        "parity_h0_lod_heatmap.png",
        "parity_h0_indirect.png",
        "parity_h1_beauty.png",
        "parity_h1_lod_heatmap.png",
        "parity_h1_indirect.png",
        "parity_h3_beauty.png",
        "parity_h3_lod_heatmap.png",
        "parity_h3_indirect.png",
        "parity_h5_beauty.png",
        "parity_h5_lod_heatmap.png",
        "parity_h5_indirect.png",
        "parity_h0_h1_h3_h5_strip.png",
        "probe_metrics.json",
        "render_pass_trace.json",
    ] {
        assert!(
            out_dir.join(expected).is_file(),
            "expected WP-SOTA-17 artifact `{expected}` missing"
        );
    }
}
