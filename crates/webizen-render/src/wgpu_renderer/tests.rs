//! Unit tests for `webizen_render::wgpu_renderer` residency, capability probe,
//! pixel receipts, and `etalon_render::webizen_core` re-export parity.

use super::renderer::vertex_buffer_residency_bytes;
use super::*;

#[test]
fn renderer_residency_sizes_are_checked_and_include_row_padding() {
    assert_eq!(vertex_buffer_residency_bytes(10_000), Some(520_000));
    assert_eq!(offscreen_rgba8_bytes(1920, 1080), Some(8_294_400));
    assert_eq!(
        readback_layout(1920, 1080),
        Some((7680, 7680, 8_294_400, 8_294_400))
    );
    assert_eq!(readback_layout(1, 1), Some((256, 4, 256, 4)));
    assert_eq!(readback_layout(u32::MAX, 1), None);
}

#[test]
fn capability_report_is_deterministic_when_no_adapter_exists() {
    let report = WebGpuCapabilityReport::unavailable();
    assert_eq!(report.status, WebGpuStatus::AdapterUnavailable);
    assert!(!report.adapter_available);
    assert!(!report.device_available);
    assert_eq!(report.offscreen_format, PixelFormat::Rgba8Unorm);
    assert_eq!(report.max_offscreen_dimension, MAX_OFFSCREEN_DIMENSION);
}

#[test]
fn offscreen_extent_is_bounded_and_readback_layout_refuses_oversize() {
    assert_eq!(bounded_offscreen_extent(0, 0), (1, 1));
    assert_eq!(bounded_offscreen_extent(u32::MAX, u32::MAX), (2048, 2048));
    assert_eq!(
        readback_layout(2048, 2048).unwrap().2,
        MAX_PIXEL_READBACK_BYTES
    );
    assert_eq!(readback_layout(4096, 4096), None);
    assert_eq!(readback_layout(MAX_OFFSCREEN_DIMENSION + 1, 1), None);
}

#[test]
fn pixel_receipts_are_bounded_and_deterministic() {
    let first = pixel_receipt_from_rgba8(1, 1, &[1, 2, 3, 255]);
    let second = pixel_receipt_from_rgba8(1, 1, &[1, 2, 3, 255]);
    assert_eq!(first, second);
    assert_eq!(first.status, PixelReceiptStatus::Observed);
    assert!(!first.adapter_backed);
    assert_eq!(first.byte_len, 4);
    assert_eq!(first.nonzero_bytes, 4);

    let invalid = pixel_receipt_from_rgba8(1, 1, &[1, 2, 3]);
    assert_eq!(invalid.status, PixelReceiptStatus::InvalidExtent);

    let encoded = serde_json::to_vec(&first).expect("receipt serializes");
    assert!(encoded.len() <= 512, "receipt grew beyond bounded evidence");
    assert!(!encoded
        .windows(b"pixels".len())
        .any(|window| window == b"pixels"));
}

#[test]
fn webizen_core_camera_and_pixel_receipt_reexports_have_exact_parity() {
    let mut cam_local = Camera::default();
    let mut cam_core = etalon_render::webizen_core::Camera::default();
    cam_local.orbit(0.25, -0.15);
    cam_core.orbit(0.25, -0.15);
    cam_local.zoom(1.2);
    cam_core.zoom(1.2);
    cam_local.pan(4.0, -3.0);
    cam_core.pan(4.0, -3.0);

    let pt_local = cam_local
        .project_point(
            Vec3 {
                x: 0.2,
                y: -0.1,
                z: 10.0,
            },
            (800.0, 600.0),
        )
        .expect("projects in front of camera");
    let pt_core = cam_core
        .project_point(
            etalon_render::webizen_core::Vec3 {
                x: 0.2,
                y: -0.1,
                z: 10.0,
            },
            (800.0, 600.0),
        )
        .expect("projects in front of camera");
    assert_eq!(pt_local.x.to_bits(), pt_core.x.to_bits());
    assert_eq!(pt_local.y.to_bits(), pt_core.y.to_bits());

    let receipt_local: PixelReceipt = pixel_receipt_from_rgba8(2, 1, &[10, 20, 30, 255, 0, 0, 0, 255]);
    let receipt_core: etalon_render::webizen_core::PixelReceipt =
        etalon_render::webizen_core::pixel_receipt_from_rgba8(
            2,
            1,
            &[10, 20, 30, 255, 0, 0, 0, 255],
        );
    assert_eq!(receipt_local, receipt_core);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn capability_probe_reports_adapter_absence_without_failing_the_test() {
    let report = pollster::block_on(probe_webgpu_capabilities());
    assert_eq!(report.adapter_available, report.adapter.is_some());
    if !report.adapter_available {
        assert_eq!(report.status, WebGpuStatus::AdapterUnavailable);
    }
    eprintln!(
        "webizen-render capability probe: status={:?} adapter_available={} device_available={}",
        report.status, report.adapter_available, report.device_available
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn adapter_backed_pixel_acceptance_is_optional_and_reported() {
    let renderer = match pollster::block_on(WgpuRenderer::new_offscreen(8, 8)) {
        Ok(renderer) => renderer,
        Err(error) => {
            eprintln!(
                "webizen-render acceptance: adapter-backed pixels not observed ({error})"
            );
            return;
        }
    };

    renderer.clear("#123456");
    assert!(renderer.capabilities().adapter_available);
    assert!(renderer.capabilities().device_available);
    let readback = renderer.read_pixels_with_receipt();
    assert!(readback.pixels.is_some());
    assert_eq!(readback.receipt.status, PixelReceiptStatus::Observed);
    assert!(readback.receipt.adapter_backed);
    assert!(readback.receipt.observed);
    assert_eq!(readback.receipt.width, 8);
    assert_eq!(readback.receipt.height, 8);
    eprintln!(
        "webizen-render acceptance: adapter-backed pixels observed hash={:016x}",
        readback.receipt.content_hash
    );
}

#[test]
fn ring_alloc_offset_advances_and_wraps_cleanly() {
    assert_eq!(WgpuRenderer::ring_alloc_offset(0, 12, 100), (0, 12));
    assert_eq!(WgpuRenderer::ring_alloc_offset(12, 48, 100), (12, 60));
    assert_eq!(WgpuRenderer::ring_alloc_offset(60, 48, 100), (0, 48));
    assert_eq!(WgpuRenderer::ring_alloc_offset(48, 52, 100), (48, 100));
    assert_eq!(WgpuRenderer::ring_alloc_offset(100, 6, 100), (0, 6));
    assert_eq!(WgpuRenderer::ring_alloc_offset(10, 0, 100), (0, 10));
    assert_eq!(WgpuRenderer::ring_alloc_offset(10, 100, 100), (0, 0));
}

#[test]
fn batched_primitives_emit_triangle_list_vertices_and_guard_degenerate_lines() {
    let mut verts = Vec::new();
    let vp = (100.0, 100.0);
    let rgba = [1.0, 0.0, 0.0, 1.0];

    // Degenerate zero-length line must emit nothing (no NaN).
    WgpuRenderer::push_line_triangles(
        &mut verts,
        vp,
        ScreenPoint { x: 10.0, y: 10.0 },
        ScreenPoint { x: 10.0, y: 10.0 },
        rgba,
        2.0,
    );
    assert!(verts.is_empty());

    // Valid line emits 2 triangles (6 vertices).
    WgpuRenderer::push_line_triangles(
        &mut verts,
        vp,
        ScreenPoint { x: 10.0, y: 10.0 },
        ScreenPoint { x: 90.0, y: 10.0 },
        rgba,
        2.0,
    );
    assert_eq!(verts.len(), 6);

    // Disc emits 16 triangles (48 vertices).
    WgpuRenderer::push_disc_triangles(&mut verts, vp, ScreenPoint { x: 50.0, y: 50.0 }, 8.0, rgba);
    assert_eq!(verts.len(), 54);

    // Quad polygon emits 2 fan triangles (6 vertices).
    WgpuRenderer::push_polygon_triangles(
        &mut verts,
        vp,
        &[
            ScreenPoint { x: 10.0, y: 10.0 },
            ScreenPoint { x: 40.0, y: 10.0 },
            ScreenPoint { x: 40.0, y: 40.0 },
            ScreenPoint { x: 10.0, y: 40.0 },
        ],
        rgba,
    );
    assert_eq!(verts.len(), 60);
    assert_eq!(verts.len() % 3, 0);
    assert!(verts
        .iter()
        .all(|v| v.position[0].is_finite() && v.position[1].is_finite()));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn explicit_batch_and_double_buffered_readback_roundtrip_if_gpu_present() {
    let renderer = match pollster::block_on(WgpuRenderer::new_offscreen(32, 32)) {
        Ok(renderer) => renderer,
        Err(error) => {
            eprintln!("skipping batched offscreen test: no GPU adapter ({error})");
            return;
        }
    };
    renderer.begin_batch();
    renderer.clear("#101820");
    renderer.line(
        ScreenPoint { x: 2.0, y: 2.0 },
        ScreenPoint { x: 30.0, y: 30.0 },
        "#67e8f9",
        1.0,
        2.0,
    );
    renderer.point(ScreenPoint { x: 16.0, y: 16.0 }, 6.0, "#ff0000", 1.0);
    assert_eq!(renderer.pending_vertex_count(), 54);
    renderer.end_frame().expect("single batched end_frame succeeds");
    assert_eq!(renderer.pending_vertex_count(), 0);
    let slot = renderer.submit_readback().expect("enqueue readback");
    let mut result = None;
    for _ in 0..1000 {
        if let Some(r) = renderer.try_collect_readback(slot) {
            result = Some(r);
            break;
        }
        std::thread::yield_now();
    }
    let readback = result.unwrap_or_else(|| renderer.read_pixels_with_receipt());
    assert!(readback.pixels.is_some());
    assert_eq!(readback.receipt.status, PixelReceiptStatus::Observed);
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn readback_slots_do_not_alias_or_drop_dimensions_across_resize() {
    let mut renderer = match pollster::block_on(WgpuRenderer::new_offscreen(16, 16)) {
        Ok(renderer) => renderer,
        Err(error) => {
            eprintln!("skipping resize readback aliasing test: no GPU adapter ({error})");
            return;
        }
    };
    renderer.clear("#112233");
    let slot0 = renderer.submit_readback().expect("submit slot 0 (16x16)");
    assert_eq!(slot0, 0);
    let gen0 = renderer.readback.lock().unwrap().slots[slot0]
        .as_ref()
        .unwrap()
        .generation;
    assert!(gen0 >= 1);

    let (rw, rh) = renderer.try_resize(48, 48).expect("resize to 48x48");
    assert_eq!((rw, rh), (48, 48));
    renderer.clear("#445566");
    let slot1 = renderer.submit_readback().expect("submit slot 1 (48x48)");
    assert_ne!(slot0, slot1);
    let gen1 = renderer.readback.lock().unwrap().slots[slot1]
        .as_ref()
        .unwrap()
        .generation;
    assert!(gen1 > gen0, "generation must advance monotonically");

    // 3rd submit while both slots remain uncollected MUST fail closed without retiring slot 0.
    let err = renderer
        .submit_readback()
        .expect_err("3rd submit must fail closed while slots 0 and 1 are in flight");
    assert!(err.contains("readback ring full"), "unexpected error: {err}");
    assert!(renderer.readback.lock().unwrap().slots[slot0]
        .as_ref()
        .is_some_and(|s| s.pending_rx.is_some() && s.width == 16 && s.height == 16 && s.generation == gen0));

    let collect_slot = |idx: usize| {
        for _ in 0..2000 {
            if let Some(r) = renderer.try_collect_readback(idx) {
                return r;
            }
            let _ = renderer.device.poll(etalon::PollType::wait_indefinitely());
        }
        panic!("timed out collecting readback slot {idx}");
    };
    let rb0 = collect_slot(slot0);
    assert_eq!((rb0.receipt.width, rb0.receipt.height), (16, 16));
    assert_eq!(rb0.pixels.as_ref().map(|p| p.len()), Some(16 * 16 * 4));
    let rb1 = collect_slot(slot1);
    assert_eq!((rb1.receipt.width, rb1.receipt.height), (48, 48));
    assert_eq!(rb1.pixels.as_ref().map(|p| p.len()), Some(48 * 48 * 4));

    // Once collected, slot 0 can be reused cleanly with a strictly newer generation.
    let slot0_again = renderer.submit_readback().expect("reuse slot 0 after collect");
    assert_eq!(slot0_again, 0);
    let gen2 = renderer.readback.lock().unwrap().slots[slot0_again]
        .as_ref()
        .unwrap()
        .generation;
    assert!(gen2 > gen1);
    let rb0_again = collect_slot(slot0_again);
    assert_eq!((rb0_again.receipt.width, rb0_again.receipt.height), (48, 48));
}
