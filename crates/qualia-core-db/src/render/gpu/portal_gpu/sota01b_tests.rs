// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Focused unit and offscreen GPU regression tests for `SOTA-01B` (`SHD-03`, `SHD-04`, `SHD-05`,
//! `SHD-06`, `SHD-09`, `SHD-10`, `REQ-RENDER-02`, `REQ-RENDER-05`, SVT async ring + compressed
//! BC7/ASTC tiles, GPU compute HZB + MDI, volumetric fog `apply_tier` + `plume_tex`, wind bindings).

use super::super::material_pipelines::resolve_material_pipeline_policy;
use super::render_frame::{low_power_sdr_feature_policy, should_execute_bloom};
use super::svt_atlas::resolve_native_svt_block_format;
use super::volumetric_fog_plume::{
    build_plume_volume_rgba8, plume_volume_dims_for_tier, tier_enables_volumetric_fog,
    FogPlumeSource,
};
use crate::container_10d::{MaterialRecord, OpacityMode, SubmeshRange};
use crate::render::gpu::PortalGpu;
use crate::render::svt_runtime::SvtTextureSource;
use crate::render::telemetry::SystemTelemetry;
use etalon_render::texture_codec::svt_pyramid::build_svt_ktx2_compressed_from_mips;
use etalon_render::texture_codec::{
    CompressedBlockFormat, Ktx2ColorSpace, SvtPyramidSpec, SVT_TILE_GUTTER,
};
use etalon_render::{AnvilRuntimeProfile, FroxelHardwareTier};

#[test]
fn shd10_bloom_gate_executes_even_when_temporal_recorded_is_true() {
    assert!(should_execute_bloom(true, false, false, false, true));
    assert!(should_execute_bloom(true, false, false, false, false));
    assert!(!should_execute_bloom(false, false, false, false, true));
    assert!(!should_execute_bloom(true, true, false, false, true));
    assert!(!should_execute_bloom(true, false, true, false, true));
    assert!(!should_execute_bloom(true, false, false, true, true));
}

#[test]
fn req_render_02_low_power_sdr_policy_never_guts_pbr_core_features() {
    let webgl2_linear = low_power_sdr_feature_policy(etalon::TextureFormat::Rgba8Unorm, true, false);
    assert!(webgl2_linear.shadows_enabled);
    assert_eq!(webgl2_linear.shadow_resolution, 1024);
    assert_eq!(webgl2_linear.shadow_cascades, 2);
    assert!(webgl2_linear.normal_maps_enabled);
    assert!(webgl2_linear.orm_maps_enabled);
    assert!(webgl2_linear.ibl_enabled);
    assert!(webgl2_linear.ibl_cpu_fallback);
    assert!(webgl2_linear.fog_haze_enabled);
    assert!(webgl2_linear.gpu_skinning_enabled);
    assert!(webgl2_linear.local_lights_enabled);
    assert!(webgl2_linear.srgb_encode_enabled);

    let srgb_target =
        low_power_sdr_feature_policy(etalon::TextureFormat::Bgra8UnormSrgb, false, true);
    assert!(!srgb_target.srgb_encode_enabled);
    assert!(!srgb_target.ibl_cpu_fallback);
    assert!(srgb_target.compute_passes_enabled);
}

#[test]
fn svt_compressed_bc7_and_astc4x4_ktx2_tiles_slice_blocks_and_fallback_rgba8() {
    for fmt in [CompressedBlockFormat::Bc7Rgba, CompressedBlockFormat::Astc4x4] {
        let spec = SvtPyramidSpec::new(256, 256, 128, 1, 1, Ktx2ColorSpace::Srgb).unwrap();
        let mut mips = Vec::new();
        for mip in 0..spec.mip_count {
            let (mw, mh) = spec.mip_dimensions(mip);
            let bx = mw.div_ceil(4) as usize;
            let by = mh.div_ceil(4) as usize;
            let mut data = vec![0u8; bx * by * fmt.bytes_per_block()];
            for (i, byte) in data.iter_mut().enumerate() {
                *byte = ((i as u32).wrapping_mul(37).wrapping_add(u32::from(mip))) as u8;
            }
            mips.push(data);
        }
        let mip_slices: Vec<&[u8]> = mips.iter().map(Vec::as_slice).collect();
        let ktx2 = build_svt_ktx2_compressed_from_mips(&spec, fmt, &mip_slices).unwrap();
        let source = SvtTextureSource::from_ktx2([0x42u8; 32], ktx2).unwrap();
        assert_eq!(source.block_format(), Some(fmt));

        let padded = spec.tile_size + SVT_TILE_GUTTER * 2;
        let blocks_needed = ((padded / 4) * (padded / 4)) as usize * fmt.bytes_per_block();
        let mut out_blocks = vec![0u8; blocks_needed];
        let (got_fmt, vw, vh, written) = source
            .fetch_tile_with_gutter_blocks(0, 0, 0, SVT_TILE_GUTTER, &mut out_blocks)
            .unwrap()
            .expect("compressed block tile");
        assert_eq!(got_fmt, fmt);
        assert_eq!((vw, vh), (128, 128));
        assert_eq!(written, blocks_needed);

        let mut out_rgba = vec![0u8; (padded * padded * 4) as usize];
        let (rw, rh) = source
            .fetch_tile_with_gutter(0, 0, 0, SVT_TILE_GUTTER, &mut out_rgba)
            .unwrap();
        assert_eq!((rw, rh), (128, 128));
    }

    assert_eq!(
        resolve_native_svt_block_format(
            etalon::Features::TEXTURE_COMPRESSION_BC,
            CompressedBlockFormat::Bc7Rgba,
            Ktx2ColorSpace::Srgb,
        ),
        Some(etalon::TextureFormat::Bc7RgbaUnormSrgb)
    );
    assert_eq!(
        resolve_native_svt_block_format(
            etalon::Features::TEXTURE_COMPRESSION_ASTC,
            CompressedBlockFormat::Astc4x4,
            Ktx2ColorSpace::Linear,
        ),
        Some(etalon::TextureFormat::Astc {
            block: etalon::AstcBlock::B4x4,
            channel: etalon::AstcChannel::Unorm,
        })
    );
    assert_eq!(
        resolve_native_svt_block_format(
            etalon::Features::empty(),
            CompressedBlockFormat::Bc7Rgba,
            Ktx2ColorSpace::Srgb,
        ),
        None
    );
}

#[test]
fn gpu_water_split_pass_attaches_real_scene_copy_and_sets_viewport_flag() {
    let Ok(mut gpu) = PortalGpu::new_offscreen(64, 64, 0) else {
        return;
    };
    let positions = [[-2.0, 0.0, -2.0], [2.0, 0.0, -2.0], [2.0, 0.0, 2.0], [-2.0, 0.0, 2.0]];
    let indices = [0u32, 1, 2, 0, 2, 3];
    gpu.upload_water_geometry(&positions, &indices)
        .expect("upload water geometry");
    assert!(!gpu.water.has_real_scene_copy());

    gpu.render(0.1, &SystemTelemetry::default())
        .expect("render water split pass");
    assert!(
        gpu.water.has_real_scene_copy(),
        "water pass must bind real (>1x1) post-opaque scene color + depth copies"
    );
    assert_eq!(gpu.water.scene_copy_extent(), (64, 64));
    assert_eq!(gpu.water.refraction_viewport_flag(), 1.0);
}

#[test]
fn gpu_ibl_cubemap_cpu_fallback_populates_once_per_sky_change_on_emulated_storage() {
    let Ok(mut gpu) = PortalGpu::new_offscreen(32, 32, 0) else {
        return;
    };
    let mut enc = gpu
        .device
        .create_command_encoder(&etalon::CommandEncoderDescriptor {
            label: Some("test-ibl-emulated-storage"),
        });
    let first = gpu.record_ibl_cubemap_pass(&mut enc, true);
    assert_eq!(first, Some(0), "emulated storage must run CPU fallback once");
    assert!(gpu.ibl_last_params.is_some());
    let second = gpu.record_ibl_cubemap_pass(&mut enc, true);
    assert_eq!(second, None, "unchanged sun/sky must not re-upload IBL");
}

#[test]
fn gpu_volumetric_fog_apply_tier_enables_on_h2_to_h6_and_uploads_plume_tex() {
    let Ok(mut gpu) = PortalGpu::new_offscreen(64, 64, 0) else {
        return;
    };
    assert!(tier_enables_volumetric_fog(FroxelHardwareTier::H2));
    assert!(tier_enables_volumetric_fog(FroxelHardwareTier::H3));
    assert!(!tier_enables_volumetric_fog(FroxelHardwareTier::H0));

    let dims = plume_volume_dims_for_tier(FroxelHardwareTier::H3);
    let bytes = build_plume_volume_rgba8(
        dims,
        0.2,
        None,
        &[FogPlumeSource {
            position_m: [0.0, 2.0, 0.0],
            radius_m: 8.0,
            density: 0.6,
            buoyancy_m_s: 0.4,
        }],
    );
    assert!(bytes.chunks_exact(4).any(|px| px[3] > 32));

    let _ = gpu.apply_anvil_profile(AnvilRuntimeProfile::H3);
    if gpu.device.limits().max_compute_workgroups_per_dimension > 0 {
        assert!(
            gpu.volumetric_fog_enabled(),
            "apply_tier(H3) must activate volumetric fog directly"
        );
        gpu.render(0.25, &SystemTelemetry::default())
            .expect("render with H3 volumetric fog");
        assert!(
            gpu.sota16
                .volumetric_fog
                .as_ref()
                .is_some_and(|vf| vf.plume_uploaded()),
            "plume_tex must be populated on first volumetric fog dispatch"
        );
    }
    let _ = gpu.apply_anvil_profile(AnvilRuntimeProfile::H0);
    assert!(!gpu.volumetric_fog_enabled());
}

#[test]
fn gpu_shd09_backface_cull_and_msaa4_a2c_foliage_render_cleanly() {
    let policy_closed = resolve_material_pipeline_policy(OpacityMode::Opaque, false, true);
    assert_eq!(policy_closed.cull_mode, Some(etalon::Face::Back));
    let policy_mask = resolve_material_pipeline_policy(OpacityMode::Mask, true, true);
    assert_eq!(policy_mask.cull_mode, None);
    assert_eq!(policy_mask.sample_count, 4);
    assert!(policy_mask.alpha_to_coverage_enabled);

    let Ok(mut gpu) = PortalGpu::new_offscreen(64, 64, 0) else {
        return;
    };
    let positions = [
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [0.0, 1.0, 0.0],
        [-0.5, -0.5, 0.2],
        [0.5, -0.5, 0.2],
        [0.0, 0.8, 0.2],
    ];
    let colors = [[0.3, 0.5, 0.2, 1.0]; 6];
    let uvs = [[0.0, 0.0], [1.0, 0.0], [0.5, 1.0], [0.0, 0.0], [1.0, 0.0], [0.5, 1.0]];
    let indices = [0u32, 1, 2, 3, 4, 5];
    let mut opaque_mat = MaterialRecord::legacy_default();
    opaque_mat.id = 1;
    opaque_mat.opacity_mode = OpacityMode::Opaque;
    opaque_mat.double_sided = false;
    let mut mask_mat = MaterialRecord::legacy_default();
    mask_mat.id = 2;
    mask_mat.opacity_mode = OpacityMode::Mask;
    mask_mat.double_sided = true;
    let ranges = [
        SubmeshRange {
            first_index: 0,
            index_count: 3,
            material_id: 1,
            semantic_id: 1,
        },
        SubmeshRange {
            first_index: 3,
            index_count: 3,
            material_id: 2,
            semantic_id: 2,
        },
    ];
    gpu.upload_mesh_colored_with_frames_and_materials_and_uv0(
        &positions,
        &colors,
        None,
        None,
        Some(&uvs),
        &indices,
        &[opaque_mat, mask_mat],
        &ranges,
    )
    .expect("upload opaque + mask foliage mesh");
    gpu.render(0.0, &SystemTelemetry::default())
        .expect("render opaque backface-culled + 4x MSAA A2C foliage");
    if gpu.device.limits().max_storage_buffer_binding_size > 0 {
        assert!(gpu.msaa_foliage_overlay.is_some());
    }
}

#[test]
fn gpu_wind_field_binds_mesh_frame_storage_and_drives_snapshot() {
    let Ok(mut gpu) = PortalGpu::new_offscreen(64, 64, 0) else {
        return;
    };
    let field = etalon_render::FluidPressureFieldGpu {
        cell_origin: [-32.0, 0.0, -32.0, 293.15],
        cell_dimensions: [4.0, 4.0, 4.0, 0.55],
        grid_resolution: [16, 8, 16, 0],
    };
    let envelope = etalon_render::InstructiveDirectionEnvelopeGpu {
        origin_and_radius: [0.0, 4.0, 0.0, 40.0],
        wind_vector_and_gust: [4.5, 0.0, 1.5, -12.0],
        time_bounds_and_phase: [0.0, 60.0, 0.35, 0.0],
        cohort_mask_and_flags: [0, 0, 1, 0],
    };
    gpu.configure_correlated_wind(field, &[envelope], &[])
        .expect("configure correlated wind");
    let wf = gpu.sota16.wind_field.as_ref().expect("wind field present");
    let snap = wf.active_advection_snapshot(1.25);
    assert!(snap.active);
    assert!((snap.velocity_m_s[0] - 4.5).abs() < 1e-3);
    assert!(wf.wind_grid_buffer().is_some());
    gpu.render(1.25, &SystemTelemetry::default())
        .expect("render frame with live wind_grid_buf bound at @group(0) @binding(18)");
}

#[test]
fn med1_bloom_owns_six_dedicated_stage_buffers_and_preserves_temporal_look_profile() {
    use super::render_frame::resolve_temporal_bloom_tonemap;
    use etalon_render::output_adaptation::OutputTonemapCurve;

    assert_eq!(
        resolve_temporal_bloom_tonemap(0.0, OutputTonemapCurve::Agx),
        Some(OutputTonemapCurve::Agx)
    );
    assert_eq!(
        resolve_temporal_bloom_tonemap(0.35, OutputTonemapCurve::Agx),
        Some(OutputTonemapCurve::PbrNeutral)
    );
    assert_eq!(
        resolve_temporal_bloom_tonemap(1.0, OutputTonemapCurve::Agx),
        None
    );

    let Ok(gpu) = PortalGpu::new_offscreen(64, 64, 0) else {
        return;
    };
    if let Some(bloom) = gpu.bloom.as_ref() {
        let stages = bloom.stage_uniform_buffers();
        assert_eq!(stages.len(), etalon_render::bloom::BLOOM_STAGE_UNIFORM_COUNT);
        // Verify all 6 per-stage uniform buffers are distinct allocations (no single-buffer overwrite).
        for i in 0..stages.len() {
            for j in (i + 1)..stages.len() {
                assert!(
                    !std::ptr::eq(stages[i], stages[j]),
                    "bloom stage uniform buffers {i} and {j} must be distinct allocations"
                );
            }
        }
    }
}

#[test]
fn med5_low_power_sdr_policy_methods_enforce_core_pbr_contract_and_srgb_encode() {
    let webgl2_linear = low_power_sdr_feature_policy(etalon::TextureFormat::Rgba8Unorm, true, false);
    assert!(webgl2_linear.core_pbr_contract_intact());
    assert!(webgl2_linear.requires_explicit_srgb_encode());
    assert!(!webgl2_linear.allows_compute_passes());

    let webgpu_srgb =
        low_power_sdr_feature_policy(etalon::TextureFormat::Bgra8UnormSrgb, false, true);
    assert!(webgpu_srgb.core_pbr_contract_intact());
    assert!(!webgpu_srgb.requires_explicit_srgb_encode());
    assert!(webgpu_srgb.allows_compute_passes());
}

