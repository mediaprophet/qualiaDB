//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
//!
//! WP-SOTA-21 & WP-SOTA-22 Headless Optical & Multi-GPU/Cluster Sync Verification Suite:
//! - `seam_2x2`: Real GPU 2x2 co-planar off-axis frustums (`H6MultiDisplay`, `OUT-07`, `< 1 LSB`)
//! - `seam_4x4_multidisplay`: Real GPU 4x4 (16-frustum) grid across `beauty`/`indirect`/`shadow`
//!   with `K=4, G=4` QECP `FrameSyncPacket` (`134 B`) + 2-stage Kahan exposure lock
//! - `multi_gpu_residency_and_strategy`
//! - `multi_gpu_and_networked_topology_scaling`

#![cfg(feature = "gpu-runtime")]

#[allow(dead_code)]
mod sota_optical_probes_support;

use qualia_core_db::render::gpu::strict_no_fallback_enabled;
use serde_json::json;
use sota_optical_probes_support::multi_gpu_topology_probe::{
    run_multi_gpu_and_networked_topology_scaling_probe, run_multi_gpu_residency_and_strategy_probe,
};
use sota_optical_probes_support::seam_multidisplay_probe::{
    run_seam_2x2_probe, run_seam_4x4_multidisplay_probe,
};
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
    let tmp = tempfile::tempdir().expect("create RAII temp dir for WP-SOTA-21/22 probes");
    let path = tmp.path().to_path_buf();
    (path, Some(tmp))
}

#[test]
fn wp_sota_21_22_multi_display_seam_and_cluster_sync_suite() {
    let (out_dir, _temp_guard) = resolve_probe_output_dir();

    let (seam_2x2_metrics, seam_2x2_trace) = run_seam_2x2_probe(&out_dir);
    let (seam_4x4_metrics, seam_4x4_trace) = run_seam_4x4_multidisplay_probe(&out_dir);
    let multi_gpu_metrics = run_multi_gpu_residency_and_strategy_probe();
    let topology_metrics = run_multi_gpu_and_networked_topology_scaling_probe();

    let metrics_doc = json!({
        "wp": "WP-SOTA-21+22",
        "strict_no_fallback": strict_no_fallback_enabled(),
        "probes": {
            "seam_2x2": seam_2x2_metrics,
            "seam_4x4_multidisplay": seam_4x4_metrics,
            "multi_gpu_residency_and_strategy": multi_gpu_metrics,
            "multi_gpu_and_networked_topology_scaling": topology_metrics,
        }
    });
    std::fs::write(
        out_dir.join("probe_metrics.json"),
        serde_json::to_string_pretty(&metrics_doc).expect("serialize WP-SOTA-21/22 metrics"),
    )
    .expect("write probe_metrics.json");

    let trace_doc = json!({
        "seam_2x2": seam_2x2_trace,
        "seam_4x4_multidisplay": seam_4x4_trace,
    });
    assert!(
        trace_doc["seam_4x4_multidisplay"]["cluster_sync"].is_object(),
        "render_pass_trace.json must mirror ClusterSyncTelemetry under `cluster_sync`"
    );
    std::fs::write(
        out_dir.join("render_pass_trace.json"),
        serde_json::to_string_pretty(&trace_doc).expect("serialize WP-SOTA-21/22 pass traces"),
    )
    .expect("write render_pass_trace.json");

    for artifact in [
        "seam_2x2_stitched.png",
        "seam_4x4_beauty.png",
        "seam_4x4_indirect.png",
        "seam_4x4_shadow.png",
        "probe_metrics.json",
        "render_pass_trace.json",
    ] {
        let p = out_dir.join(artifact);
        assert!(
            p.exists() && std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0) > 0,
            "missing or empty WP-SOTA-21/22 artifact: {}",
            p.display()
        );
    }
}
