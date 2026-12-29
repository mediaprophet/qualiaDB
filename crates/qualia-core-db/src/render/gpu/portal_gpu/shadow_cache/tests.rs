// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Unit tests for `IndexFormat::Uint16` selection/packing and split shadow caching (`R1-C`).

use super::index_format::{
    index_stride_bytes, pack_compact_indices, select_index_format, CompactIndexSidecar,
    U16_MAX_INDEX, U16_MAX_VERTICES,
};
use super::{
    sun_direction_angle_rad, SplitShadowCacheConfig, SplitShadowCacheState, ShadowFrameInputs,
    CSM_4_CASCADE_COUNT,
};

fn base_inputs(sun_dir: [f32; 3], camera_anchor: [f32; 3], shift_x: f32) -> ShadowFrameInputs {
    let mut vp = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [shift_x, 0.0, 0.0, 1.0],
    ];
    let light_vps = std::array::from_fn(|c| {
        vp[3][0] = shift_x * (1.0 / (c + 1) as f32);
        vp
    });
    ShadowFrameInputs {
        sun_dir,
        resolution: 2048,
        active_cascades: CSM_4_CASCADE_COUNT,
        splits: [10.0, 30.0, 80.0, 200.0],
        camera_anchor,
        light_vps,
        static_copy_supported: true,
    }
}

fn rotate_sun_y(base: [f32; 3], angle_deg: f32) -> [f32; 3] {
    let rad = angle_deg.to_radians();
    let (s, c) = rad.sin_cos();
    [base[0] * c + base[2] * s, base[1], -base[0] * s + base[2] * c]
}

#[test]
fn u16_index_path_halves_byte_size_and_falls_back_cleanly() {
    // Even index count (2 triangles = 6 indices): exact 50% reduction and zero tail padding.
    let indices = [0u32, 1, 2, 2, 3, 0];
    let packed = pack_compact_indices(4, &indices).expect("valid u16 mesh");
    assert_eq!(packed.format, etalon::IndexFormat::Uint16);
    assert_eq!(packed.stride_bytes(), 2);
    assert_eq!(index_stride_bytes(etalon::IndexFormat::Uint16), 2);
    assert_eq!(packed.index_count, 6);
    assert_eq!(packed.unpadded_bytes, 12);
    assert_eq!(packed.baseline_u32_bytes, 24);
    assert_eq!(packed.saved_bytes, 12);
    assert_eq!(packed.bytes.len(), 12);

    // Odd triangle count (1 triangle = 3 indices): 6 logical bytes, 8-byte aligned GPU buffer.
    let odd = pack_compact_indices(3, &[0, 1, 2]).expect("valid odd u16 mesh");
    assert_eq!(odd.format, etalon::IndexFormat::Uint16);
    assert_eq!(odd.unpadded_bytes, 6);
    assert_eq!(odd.baseline_u32_bytes, 12);
    assert_eq!(odd.bytes.len(), 8);

    // Exact boundary: 65_536 vertices with max index 65_535 stays Uint16.
    let boundary = pack_compact_indices(U16_MAX_VERTICES, &[0, U16_MAX_INDEX, 1]).unwrap();
    assert_eq!(boundary.format, etalon::IndexFormat::Uint16);
    assert_eq!(boundary.unpadded_bytes * 2, boundary.baseline_u32_bytes);

    // Exceeding 65_536 vertices falls back to Uint32 automatically.
    let large = pack_compact_indices(U16_MAX_VERTICES + 1, &[0, 1, 2]).unwrap();
    assert_eq!(large.format, etalon::IndexFormat::Uint32);
    assert_eq!(large.stride_bytes(), 4);
    assert_eq!(large.saved_bytes, 0);
    assert_eq!(large.bytes.len(), 12);

    // Index > u16::MAX on a large mesh uses Uint32.
    assert_eq!(
        select_index_format(U16_MAX_VERTICES + 1, &[0, U16_MAX_INDEX + 1, 1]),
        etalon::IndexFormat::Uint32
    );

    // Out-of-bounds index fails closed.
    assert!(pack_compact_indices(4, &[0, 1, 4]).is_err());
    assert!(pack_compact_indices(U16_MAX_VERTICES, &[0, 1, U16_MAX_INDEX + 1]).is_err());
}

#[test]
fn living_scene_wind_and_skinning_never_invalidate_static_shadow_cache() {
    let mut cache = SplitShadowCacheState::default();
    let sun = [0.4, 0.8, 0.45];
    let cam = [0.0, 2.0, 5.0];

    // Frame 0: initial build populates all 4 static layers.
    let input = base_inputs(sun, cam, 0.0);
    let plan0 = cache.plan_frame(&input);
    assert!(plan0.forced_refresh);
    assert!(plan0.cascades.iter().all(|c| c.rebuild_static));
    cache.commit_plan(&plan0);

    // Frames 1..32: wind cohort + skeletal skinning mutate every frame while camera & sun stay steady.
    for _ in 1..32 {
        cache.mark_dynamic_dirty();
        let plan = cache.plan_frame(&input);
        assert!(
            !plan.any_static_rebuild(),
            "dynamic updates must never rebuild static shadow cache"
        );
        assert!(plan.cascades.iter().all(|c| c.composite_static_copy));
        assert!(plan.cascades.iter().all(|c| c.render_dynamic));
        cache.commit_plan(&plan);
    }

    let t = cache.telemetry(true);
    assert_eq!(t.static_cache_misses, 4);
    assert_eq!(t.static_cache_hits, 31 * 4);
    assert_eq!(t.dynamic_updates, 31);
    assert!(t.hit_rate() > 0.96);
}

#[test]
fn sun_hysteresis_preserves_cache_below_threshold_and_accumulates_drift() {
    let mut cache = SplitShadowCacheState::default();
    let base_sun = [0.0, 0.5, 1.0];
    let cam = [0.0, 2.0, 5.0];

    // Frame 0: initial build.
    let p0 = cache.plan_frame(&base_inputs(base_sun, cam, 0.0));
    cache.commit_plan(&p0);

    // Two 0.10° steps (0.10° then 0.20° total): both strictly below 0.25° hysteresis.
    for deg in [0.10_f32, 0.20_f32] {
        let p = cache.plan_frame(&base_inputs(rotate_sun_y(base_sun, deg), cam, 0.0));
        assert!(!p.sun_invalidated_static);
        assert!(!p.any_static_rebuild());
        cache.commit_plan(&p);
    }

    // Third step reaches 0.30° (> 0.25°): hysteresis crossed, static cache invalidated.
    // Advance until frame 8 so all staggered cascades rebuild cleanly (C0=1, C1=2, C2=4, C3=8).
    let p_cross = cache.plan_frame(&base_inputs(rotate_sun_y(base_sun, 0.30), cam, 0.0));
    assert!(p_cross.sun_invalidated_static);
    assert!(!p_cross.forced_refresh);
    assert!(p_cross.any_static_rebuild());
    cache.commit_plan(&p_cross);

    // Sun jump > 2.0° forces immediate full refresh across all 4 cascades regardless of stagger.
    let p_jump = cache.plan_frame(&base_inputs(rotate_sun_y(base_sun, 5.0), cam, 0.0));
    assert!(p_jump.forced_refresh);
    assert!(p_jump.cascades.iter().all(|c| c.rebuild_static));
}

#[test]
fn cascade_stagger_cadence_is_exact_over_sixteen_frames() {
    let mut cache = SplitShadowCacheState::new(SplitShadowCacheConfig {
        sun_angle_hysteresis_rad: 0.004_363_323,
        sun_jump_force_rad: 0.034_906_585,
        teleport_distance_m: 100.0,
        cascade_cadence: [1, 2, 4, 8],
    });
    let sun = [0.4, 0.8, 0.45];

    let mut counts = [0usize; CSM_4_CASCADE_COUNT];
    for frame in 0..16u32 {
        // Steady-state camera motion: shifts anchor & texel-snapped VP every frame without teleporting.
        let cam = [frame as f32 * 0.5, 2.0, 5.0];
        let input = base_inputs(sun, cam, (frame + 1) as f32 * 0.05);
        let plan = cache.plan_frame(&input);
        for c in 0..CSM_4_CASCADE_COUNT {
            if plan.cascades[c].rebuild_static {
                counts[c] += 1;
            }
        }
        cache.commit_plan(&plan);
    }
    assert_eq!(counts, [16, 8, 4, 2]);
    let t = cache.telemetry(true);
    assert_eq!(t.cascades_skipped_stagger, 0 + 8 + 12 + 14);
}

#[test]
fn teleport_static_scene_change_and_nan_inputs_force_full_refresh() {
    let mut cache = SplitShadowCacheState::default();
    let sun = [0.4, 0.8, 0.45];
    let p0 = cache.plan_frame(&base_inputs(sun, [0.0, 0.0, 0.0], 0.0));
    cache.commit_plan(&p0);

    // Teleport > 25m forces immediate full refresh.
    let p_tp = cache.plan_frame(&base_inputs(sun, [50.0, 0.0, 0.0], 1.0));
    assert!(p_tp.forced_refresh);
    assert!(p_tp.cascades.iter().all(|c| c.rebuild_static));
    cache.commit_plan(&p_tp);

    // Static scene generation change forces immediate full refresh.
    cache.mark_static_scene_changed();
    let p_scene = cache.plan_frame(&base_inputs(sun, [50.0, 0.0, 0.0], 1.0));
    assert!(p_scene.forced_refresh);
    assert!(p_scene.cascades.iter().all(|c| c.rebuild_static));
    cache.commit_plan(&p_scene);

    // Non-finite inputs fail closed without panicking.
    let mut bad = base_inputs([f32::NAN, 1.0, 0.0], [50.0, 0.0, 0.0], 1.0);
    bad.static_copy_supported = false;
    let p_bad = cache.plan_frame(&bad);
    assert!(p_bad.forced_refresh);
    assert!(p_bad.cascades.iter().all(|c| !c.composite_static_copy));
}

#[test]
fn sun_direction_angle_rad_handles_edge_cases() {
    assert!(sun_direction_angle_rad([0.0, 1.0, 0.0], [0.0, 5.0, 0.0]) < 1.0e-5);
    assert!((sun_direction_angle_rad([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]) - core::f32::consts::FRAC_PI_2).abs() < 1.0e-5);
    assert!((sun_direction_angle_rad([1.0, 0.0, 0.0], [-1.0, 0.0, 0.0]) - core::f32::consts::PI).abs() < 1.0e-5);
    assert!((sun_direction_angle_rad([0.0, 0.0, 0.0], [0.0, 1.0, 0.0]) - core::f32::consts::PI).abs() < 1.0e-5);
    assert!((sun_direction_angle_rad([f32::INFINITY, 0.0, 0.0], [0.0, 1.0, 0.0]) - core::f32::consts::PI).abs() < 1.0e-5);
}

#[test]
fn dynamic_active_transition_invalidates_static_once_to_avoid_ghost_shadow() {
    let mut cache = SplitShadowCacheState::default();
    let sun = [0.4, 0.8, 0.45];
    let cam = [0.0, 1.0, 4.0];

    let p0 = cache.plan_frame(&base_inputs(sun, cam, 0.0));
    cache.commit_plan(&p0);

    // Entering dynamic mode invalidates static once to remove rest-pose silhouette.
    cache.set_dynamic_casters_active(true);
    let p_enter = cache.plan_frame(&base_inputs(sun, cam, 0.0));
    assert!(p_enter.cascades.iter().all(|c| c.rebuild_static));
    cache.commit_plan(&p_enter);

    // Staying dynamic keeps hitting the static cache.
    cache.set_dynamic_casters_active(true);
    let p_stay = cache.plan_frame(&base_inputs(sun, cam, 0.0));
    assert!(!p_stay.any_static_rebuild());
    assert!(p_stay.cascades.iter().all(|c| c.composite_static_copy && c.render_dynamic));
    cache.commit_plan(&p_stay);

    // Leaving dynamic mode bakes the static mesh back into static once.
    cache.set_dynamic_casters_active(false);
    let p_exit = cache.plan_frame(&base_inputs(sun, cam, 0.0));
    assert!(p_exit.cascades.iter().all(|c| c.rebuild_static));
}

#[test]
fn staggered_cascades_skip_dynamic_composite_when_vp_shifted_until_static_rebuild() {
    let mut cache = SplitShadowCacheState::new(SplitShadowCacheConfig {
        sun_angle_hysteresis_rad: 0.004_363_323,
        sun_jump_force_rad: 0.034_906_585,
        teleport_distance_m: 100.0,
        cascade_cadence: [1, 2, 4, 8],
    });
    let sun = [0.4, 0.8, 0.45];

    // Frame 0: initial full build with active dynamic casters.
    cache.set_dynamic_casters_active(true);
    let p0 = cache.plan_frame(&base_inputs(sun, [0.0, 2.0, 5.0], 0.0));
    assert!(p0.cascades.iter().all(|c| c.rebuild_static && c.render_dynamic));
    cache.commit_plan(&p0);

    // Frame 1: camera anchor moves and light VPs shift. C0 is on cadence; C1..C3 are staggered.
    // C1..C3 must NEVER composite stale static depth or render dynamic casters under the new VP.
    cache.mark_dynamic_dirty();
    let p1 = cache.plan_frame(&base_inputs(sun, [0.5, 2.0, 5.0], 0.1));
    assert!(p1.cascades[0].rebuild_static);
    assert!(p1.cascades[0].composite_static_copy);
    assert!(p1.cascades[0].render_dynamic);
    for c in 1..CSM_4_CASCADE_COUNT {
        assert!(!p1.cascades[c].rebuild_static, "C{c} should stay staggered on frame 1");
        assert!(
            !p1.cascades[c].composite_static_copy,
            "C{c} must not composite stale static layer after VP shift"
        );
        assert!(
            !p1.cascades[c].render_dynamic,
            "C{c} must not render dynamic casters onto stale static layer after VP shift"
        );
        assert!(p1.cascades[c].skipped_stagger);
    }
    cache.commit_plan(&p1);

    // Frame 2: non-translation VP change (e.g. projection tweak) with unchanged anchor.
    // C0 and C1 are on cadence and rebuild static + dynamic; C2 and C3 must stay skipped.
    let mut vp_tweak = base_inputs(sun, [0.5, 2.0, 5.0], 0.1);
    for vp in &mut vp_tweak.light_vps {
        vp[0][0] = 1.05;
    }
    cache.mark_dynamic_dirty();
    let p2 = cache.plan_frame(&vp_tweak);
    assert!(p2.cascades[0].rebuild_static && p2.cascades[0].render_dynamic);
    assert!(p2.cascades[1].rebuild_static && p2.cascades[1].render_dynamic);
    for c in 2..CSM_4_CASCADE_COUNT {
        assert!(!p2.cascades[c].rebuild_static);
        assert!(!p2.cascades[c].composite_static_copy);
        assert!(!p2.cascades[c].render_dynamic);
        assert!(p2.cascades[c].skipped_stagger);
    }
}

#[test]
fn compact_index_sidecar_records_pure_telemetry_without_gpu_buffer() {
    let mut sidecar = CompactIndexSidecar::default();
    let fmt = sidecar
        .record_for_mesh(1, 4, &[0, 1, 2, 2, 3, 0])
        .expect("u16 telemetry");
    assert_eq!(fmt, etalon::IndexFormat::Uint16);
    assert_eq!(sidecar.mesh_generation, 1);
    assert_eq!(sidecar.index_count, 6);
    assert_eq!(sidecar.unpadded_bytes, 12);
    assert_eq!(sidecar.baseline_u32_bytes, 24);
    assert_eq!(sidecar.saved_bytes, 12);
    let t = sidecar.telemetry();
    assert!(t.active_format_is_u16);
    assert_eq!(t.active_stride_bytes, 2);
    assert_eq!(t.u16_index_meshes_count, 1);
    assert_eq!(t.u32_index_meshes_count, 0);
    assert_eq!(t.index_bandwidth_saved_bytes, 12);

    // Out-of-bounds index fails closed without mutating counters.
    assert!(sidecar.record_for_mesh(2, 3, &[0, 1, 3]).is_err());
    assert_eq!(sidecar.mesh_generation, 1);
    assert_eq!(sidecar.telemetry().u16_index_meshes_count, 1);

    // Uint32 fallback keeps cumulative savings and increments u32 count.
    let fmt32 = sidecar
        .record_for_mesh(3, U16_MAX_VERTICES + 1, &[0, 1, 2])
        .expect("u32 telemetry");
    assert_eq!(fmt32, etalon::IndexFormat::Uint32);
    let t32 = sidecar.telemetry();
    assert!(!t32.active_format_is_u16);
    assert_eq!(t32.active_stride_bytes, 4);
    assert_eq!(t32.u16_index_meshes_count, 1);
    assert_eq!(t32.u32_index_meshes_count, 1);
    assert_eq!(t32.index_bandwidth_saved_bytes, 12);

    sidecar.clear_for_generation(4);
    assert_eq!(sidecar.mesh_generation, 4);
    assert_eq!(sidecar.index_count, 0);
    assert_eq!(sidecar.format, etalon::IndexFormat::Uint32);
}
