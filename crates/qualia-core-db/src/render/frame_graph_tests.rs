// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

use super::*;
use crate::render::quality_profiles::{QualityTier, RenderQualityProfile};
use crate::render::temporal_resolve::TemporalResolveConfig;

fn balanced_profile() -> RenderQualityProfile {
    RenderQualityProfile {
        tier: QualityTier::Balanced,
        render_scale_bps: 8_500,
        shadows_enabled: true,
        shadow_map_dimension: 1024,
        shadow_cascade_count: 2,
        ambient_occlusion_enabled: true,
        ao_scale_bps: 5_000,
        bloom_enabled: true,
        bloom_levels: 3,
        texture_residency_bytes: 512 * 1024 * 1024,
        hdr_enabled: true,
        volume_projection_enabled: false,
    }
}

fn conservative_profile() -> RenderQualityProfile {
    RenderQualityProfile {
        tier: QualityTier::Conservative,
        render_scale_bps: 5_000,
        shadows_enabled: false,
        shadow_map_dimension: 0,
        shadow_cascade_count: 0,
        ambient_occlusion_enabled: false,
        ao_scale_bps: 0,
        bloom_enabled: false,
        bloom_levels: 0,
        texture_residency_bytes: 64 * 1024 * 1024,
        hdr_enabled: false,
        volume_projection_enabled: false,
    }
}

#[test]
fn frame_graph_empty_compiles_cleanly() {
    let builder = FrameGraphBuilder::new();
    let schedule = builder.compile(None).expect("empty schedule");
    assert_eq!(schedule.pass_count, 0);
    assert_eq!(schedule.total_resource_bytes, 0);
    assert!(MAX_PASSES >= 64);
    assert!(MAX_RESOURCES >= 96);
}

#[test]
fn frame_graph_topological_order_is_deterministic() {
    let mut builder = FrameGraphBuilder::new();
    builder
        .add_pass(
            PassNode::new(PassId::ForwardLighting)
                .with_read(FrameResourceId::ShadowCascade(0))
                .with_write(FrameResourceId::SceneColor),
        )
        .unwrap();
    builder
        .add_pass(
            PassNode::new(PassId::ShadowCascade(0)).with_write(FrameResourceId::ShadowCascade(0)),
        )
        .unwrap();

    let schedule = builder.compile(None).expect("valid DAG");
    assert_eq!(schedule.pass_count, 2);
    assert_eq!(schedule.passes[0], Some(PassId::ShadowCascade(0)));
    assert_eq!(schedule.passes[1], Some(PassId::ForwardLighting));
}

#[test]
fn frame_graph_detects_cycles_and_missing_producers() {
    let mut cycle = FrameGraphBuilder::new();
    cycle
        .add_pass(
            PassNode::new(PassId::ShadowCascade(0))
                .with_read(FrameResourceId::SceneColor)
                .with_write(FrameResourceId::ShadowCascade(0)),
        )
        .unwrap();
    cycle
        .add_pass(
            PassNode::new(PassId::ForwardLighting)
                .with_read(FrameResourceId::ShadowCascade(0))
                .with_write(FrameResourceId::SceneColor),
        )
        .unwrap();
    assert_eq!(cycle.compile(None).err(), Some(FrameGraphError::CyclicDependency));

    let mut missing = FrameGraphBuilder::new();
    missing
        .add_resource(ResourceDesc::new(
            FrameResourceId::AoVisibility,
            ResourceFormat::R8Unorm,
            640,
            360,
            true,
        ))
        .unwrap();
    missing
        .add_pass(
            PassNode::new(PassId::ForwardLighting)
                .with_read(FrameResourceId::AoVisibility)
                .with_write(FrameResourceId::SceneColor),
        )
        .unwrap();
    assert_eq!(
        missing.compile(None).err(),
        Some(FrameGraphError::UnsatisfiedDependency)
    );
}

#[test]
fn frame_graph_prunes_disabled_passes() {
    let mut builder = FrameGraphBuilder::new();
    builder
        .add_pass(
            PassNode::new(PassId::AoCompute)
                .with_write(FrameResourceId::AoVisibility)
                .with_enabled(false),
        )
        .unwrap();
    builder
        .add_pass(PassNode::new(PassId::ForwardLighting).with_write(FrameResourceId::SceneColor))
        .unwrap();

    let schedule = builder.compile(None).expect("schedule");
    assert_eq!(schedule.pass_count, 1);
    assert_eq!(schedule.passes[0], Some(PassId::ForwardLighting));
    assert_eq!(
        schedule.prune_reason(PassId::AoCompute),
        Some(PruneReason::Disabled)
    );
}

#[test]
fn frame_graph_capacity_64_passes_96_resources_and_aliasing() {
    let mut builder = FrameGraphBuilder::new();
    for r in 0..MAX_RESOURCES {
        builder
            .add_resource(ResourceDesc::new(
                FrameResourceId::Custom(r as u64),
                ResourceFormat::Rgba16Float,
                512,
                512,
                true,
            ))
            .unwrap();
    }
    assert_eq!(
        builder.add_resource(ResourceDesc::new(
            FrameResourceId::Custom(MAX_RESOURCES as u64),
            ResourceFormat::Rgba16Float,
            512,
            512,
            true,
        )),
        Err(FrameGraphError::ResourceLimitExceeded)
    );

    for p in 0..MAX_PASSES {
        let mut pass = PassNode::new(PassId::Custom(p as u64));
        if p > 0 {
            pass = pass.with_read(FrameResourceId::Custom((p - 1) as u64));
        }
        pass = pass.with_write(FrameResourceId::Custom(p as u64));
        builder.add_pass(pass).unwrap();
    }
    assert_eq!(
        builder.add_pass(PassNode::new(PassId::Custom(MAX_PASSES as u64))),
        Err(FrameGraphError::PassLimitExceeded)
    );

    let schedule = builder.compile(None).expect("64x96 graph");
    assert_eq!(schedule.pass_count, MAX_PASSES);
    assert!(schedule.aliased_transient_bytes < schedule.unaliased_transient_bytes);
    assert_eq!(schedule.peak_transient_bytes, schedule.aliased_transient_bytes);
}

#[test]
fn frame_graph_resolution_scale_half_and_quarter_sizing() {
    let full = ResourceDesc::new(
        FrameResourceId::SceneColor,
        ResourceFormat::Rgba16Float,
        1920,
        1080,
        true,
    );
    let half = full.with_resolution_scale(ResolutionScale::Half);
    let quarter = full.with_resolution_scale(ResolutionScale::Quarter);
    assert_eq!(full.byte_size(), Some(1920u64 * 1080 * 8));
    assert_eq!(half.byte_size(), Some(960u64 * 540 * 8));
    assert_eq!(quarter.byte_size(), Some(480u64 * 270 * 8));
}

#[test]
fn frame_graph_group_fallback_and_tier_pruning() {
    let mut builder = FrameGraphBuilder::new();
    builder
        .add_resource(ResourceDesc::new(
            FrameResourceId::DdgiIrradiance,
            ResourceFormat::Rgba16Float,
            256,
            256,
            true,
        ))
        .unwrap();
    builder
        .add_pass(
            PassNode::new(PassId::DdgiTrace)
                .with_group(1)
                .with_tier_range(2, 6)
                .with_queue_affinity(QueueAffinity::AsyncCompute)
                .with_gpu_affinity(MultiGpuAffinity::SecondaryCompute)
                .with_write(FrameResourceId::DdgiIrradiance),
        )
        .unwrap();
    builder
        .add_pass(
            PassNode::new(PassId::DdgiBlend)
                .with_group(1)
                .with_tier_range(3, 6)
                .with_read(FrameResourceId::DdgiIrradiance)
                .with_write(FrameResourceId::SceneColor),
        )
        .unwrap();
    builder
        .add_pass(
            PassNode::new(PassId::IblConvolve)
                .with_group(2)
                .with_fallback_of(1)
                .with_write(FrameResourceId::SceneColor),
        )
        .unwrap();

    // Tier H2 admits DdgiTrace but prunes DdgiBlend -> atomic swap to fallback group 2.
    let h2 = builder.compile_for_tier(2, None).expect("H2 fallback");
    assert!(!h2.contains(PassId::DdgiTrace));
    assert!(!h2.contains(PassId::DdgiBlend));
    assert!(h2.contains(PassId::IblConvolve));
    assert_eq!(h2.summary().group_fallback_count, 1);

    // Tier H3 admits the full primary group 1.
    let h3 = builder.compile_for_tier(3, None).expect("H3 primary");
    assert!(h3.contains(PassId::DdgiTrace));
    assert!(h3.contains(PassId::DdgiBlend));
    assert!(!h3.contains(PassId::IblConvolve));
    let t_idx = h3.pass_index(PassId::DdgiTrace).unwrap();
    assert_eq!(h3.pass_queues[t_idx], QueueAffinity::AsyncCompute);
    assert_eq!(
        h3.pass_gpu_affinity[t_idx],
        MultiGpuAffinity::SecondaryCompute
    );
}

#[test]
fn frame_graph_configures_from_balanced_profile() {
    let mut builder = FrameGraphBuilder::new();
    builder
        .configure_from_profile(&balanced_profile(), 1920, 1080)
        .expect("configure profile");

    let schedule = builder.compile(None).expect("compiled schedule");
    assert!(schedule.pass_count >= 5);
    let forward_idx = schedule.pass_index(PassId::ForwardLighting).unwrap();
    let depth_idx = schedule.pass_index(PassId::DepthPrepass).unwrap();
    let bloom_idx = schedule.pass_index(PassId::BloomComposite).unwrap();
    assert!(depth_idx < forward_idx && forward_idx < bloom_idx);
}

#[test]
fn frame_graph_configures_conservative_no_ao_no_hdr_fallback() {
    let mut builder = FrameGraphBuilder::new();
    builder
        .configure_from_profile(&conservative_profile(), 1280, 720)
        .expect("configure conservative");

    let schedule = builder.compile(None).expect("conservative schedule");
    assert_eq!(schedule.passes[0], Some(PassId::ForwardLighting));
    assert_eq!(schedule.passes[1], Some(PassId::SdrOutputComposite));
    assert_eq!(schedule.pass_count, 2);
}

#[test]
fn frame_graph_budget_refusal_fails_closed() {
    let mut builder = FrameGraphBuilder::new();
    builder
        .add_resource(ResourceDesc::new(
            FrameResourceId::SceneColor,
            ResourceFormat::Rgba16Float,
            3840,
            2160,
            false,
        ))
        .unwrap();

    let bytes = 3840u64 * 2160 * 8;
    let budget_too_small = bytes / 2;
    let err = builder
        .compile(Some(budget_too_small))
        .expect_err("must refuse over-budget");
    assert_eq!(
        err,
        FrameGraphError::BudgetExceeded {
            required: bytes,
            budget: budget_too_small,
        }
    );
}

#[test]
fn temporal_output_schedule_resolves_before_history_and_final_transform() {
    let mut builder = FrameGraphBuilder::new();
    let mut profile = balanced_profile();
    profile.render_scale_bps = 10_000;
    profile.shadows_enabled = false;
    profile.ambient_occlusion_enabled = false;
    profile.bloom_enabled = false;
    profile.hdr_enabled = false;
    let temporal = TemporalResolveConfig {
        enabled: true,
        motion_vectors_available: true,
        reactive_mask_available: true,
        history_valid: true,
        reset_history: false,
    };

    builder
        .configure_from_profile_with_temporal(&profile, 1280, 720, temporal)
        .expect("configure temporal output");
    let schedule = builder.compile(None).expect("compile temporal output");
    let temporal_idx = schedule.pass_index(PassId::TemporalResolve).unwrap();
    let history_idx = schedule.pass_index(PassId::HistoryPublication).unwrap();
    let linear_depth_idx = schedule.pass_index(PassId::TemporalLinearDepth).unwrap();
    let output_idx = schedule.pass_index(PassId::SdrOutputComposite).unwrap();
    assert!(
        linear_depth_idx < temporal_idx && temporal_idx < history_idx && history_idx < output_idx
    );
    assert!(!schedule.temporal.reset_history);
    assert!(schedule.temporal.is_complete());
    assert!(schedule.temporal_order_is_valid());
}

#[test]
fn temporal_schedule_falls_back_without_reactive_or_motion_inputs() {
    let mut builder = FrameGraphBuilder::new();
    builder
        .configure_from_profile_with_temporal(
            &conservative_profile(),
            640,
            360,
            TemporalResolveConfig {
                enabled: true,
                motion_vectors_available: false,
                reactive_mask_available: false,
                history_valid: true,
                reset_history: false,
            },
        )
        .expect("configure fallback");
    let schedule = builder.compile(None).expect("compile fallback");
    assert!(!schedule.contains(PassId::TemporalResolve));
    assert_eq!(schedule.passes[0], Some(PassId::ForwardLighting));
    assert_eq!(schedule.passes[1], Some(PassId::SdrOutputComposite));
    assert_eq!(schedule.temporal, TemporalOutputSchedule::disabled());
    assert!(schedule.temporal_order_is_valid());
}

#[test]
fn temporal_schedule_rejects_reset_and_history_read_together() {
    let schedule = TemporalOutputSchedule {
        enabled: true,
        reset_history: true,
        reads_history: true,
        publish_history: true,
        final_output: true,
    };
    assert!(!schedule.is_valid());
    assert!(!schedule.is_complete());
    assert!(!schedule.with_reset_history().reads_history);
}
