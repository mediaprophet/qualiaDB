// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Compiles the unified `FrameGraph` schedule driving `PortalGpu` for the active
//! `Anvil H0..H6` tier, viewport extent, backend capabilities, and renderer toggles.

use super::super::{output_pass, PortalGpu};
use crate::render::frame_graph::{
    CompiledSchedule, FrameGraphBuilder, FrameGraphError, FrameGraphScheduleSummary,
    FrameResourceId, PassId, PassNode, QueueAffinity, ResolutionScale, ResourceDesc,
    ResourceFormat, MAX_ANVIL_TIER,
};

struct ActiveFlags {
    tier: u8,
    color_fmt: ResourceFormat,
    async_q: QueueAffinity,
    shadows: bool,
    cascades: u8,
    local_shadow: bool,
    ao: bool,
    svt: bool,
    wind: bool,
    cohort: bool,
    meshlet: bool,
    fog: bool,
    fog_composite: bool,
    msaa_foliage: bool,
    water_split: bool,
    gi_refl: bool,
    refraction: bool,
    bloom: bool,
    output_chain: bool,
    post_optics: bool,
}

impl PortalGpu {
    fn active_frame_graph_flags(
        &self,
        emulated_storage_backend: bool,
        compute_supported: bool,
        low_power_wasm_sdr: bool,
        aov_bypass: bool,
        use_hdr_scene: bool,
        use_bloom: bool,
        temporal_active: bool,
    ) -> ActiveFlags {
        let tier = self.sota16.anvil_knobs.map_or(MAX_ANVIL_TIER, |k| k.profile.as_u8().min(MAX_ANVIL_TIER));
        let shadows = self.shadows_enabled();
        let oa_replaces_bloom = !aov_bypass && !temporal_active && use_hdr_scene
            && self.bloom.is_some() && self.sota16.post_optics.output_adapt_active();
        let bloom = use_hdr_scene && use_bloom && !low_power_wasm_sdr && !aov_bypass && !oa_replaces_bloom;
        let fog = self.sota16.volumetric_fog.is_some() && tier >= 2;
        ActiveFlags {
            tier,
            color_fmt: if use_hdr_scene { ResourceFormat::Rgba16Float } else { ResourceFormat::Rgba8Unorm },
            async_q: if compute_supported { QueueAffinity::AsyncCompute } else { QueueAffinity::Graphics },
            shadows,
            cascades: self.shadow_cascade_count().min(4) as u8,
            local_shadow: shadows && self.local_shadow_atlas_target.is_some(),
            ao: self.ao_enabled && self.ao_targets.is_some() && !low_power_wasm_sdr && tier >= 1,
            svt: self.svt.as_ref().is_some_and(|s| s.has_registered_textures()) && self.mesh.is_some(),
            wind: compute_supported && self.sota16.wind_field.is_some(),
            cohort: compute_supported && self.cohort_deform.is_some(),
            meshlet: compute_supported && self.meshlet_dag.is_some(),
            fog,
            fog_composite: fog && !low_power_wasm_sdr && !aov_bypass,
            msaa_foliage: !emulated_storage_backend && !aov_bypass && self.mesh_has_mask_draws() && tier >= 1,
            water_split: !aov_bypass && self.water.has_geometry() && self.water.snapshot_supported(),
            gi_refl: use_hdr_scene && self.gi_reflections.is_some(),
            refraction: !low_power_wasm_sdr && !aov_bypass && self.sota16.refraction_glass.as_ref().is_some_and(|r| r.has_glass()),
            bloom,
            output_chain: !bloom && !temporal_active && !aov_bypass && !low_power_wasm_sdr && !oa_replaces_bloom && self.output_chain.is_some(),
            post_optics: !aov_bypass && !low_power_wasm_sdr,
        }
    }

    /// Build and compile the unified `FrameGraph` schedule driving `PortalGpu`.
    #[allow(clippy::too_many_arguments)]
    pub fn compile_active_frame_graph(
        &self,
        emulated_storage_backend: bool,
        compute_supported: bool,
        low_power_wasm_sdr: bool,
        aov_bypass: bool,
        use_hdr_scene: bool,
        use_bloom: bool,
        temporal_active: bool,
    ) -> Result<CompiledSchedule, FrameGraphError> {
        let w = self.width.max(1);
        let h = self.height.max(1);
        let f = self.active_frame_graph_flags(
            emulated_storage_backend, compute_supported, low_power_wasm_sdr,
            aov_bypass, use_hdr_scene, use_bloom, temporal_active,
        );
        let mut fg = FrameGraphBuilder::new();
        fg.set_active_tier(f.tier)?;
        fg.add_resource(ResourceDesc::new(FrameResourceId::SceneColor, f.color_fmt, w, h, false))?;
        fg.add_resource(ResourceDesc::new(FrameResourceId::LinearDepth, ResourceFormat::Depth32Float, w, h, true))?;
        fg.add_resource(ResourceDesc::new(FrameResourceId::OutputSurface, ResourceFormat::Rgba8Srgb, w, h, false))?;
        fg.add_resource(ResourceDesc::new(FrameResourceId::IblCubemap, ResourceFormat::Rgba16Float, 128, 128, false))?;
        fg.add_resource(ResourceDesc::new(FrameResourceId::ClusterLightMasks, ResourceFormat::R32Uint, 64, 36, true))?;
        fg.add_resource(ResourceDesc::new(FrameResourceId::PickingBuffer, ResourceFormat::R32Uint, w, h, false))?;
        fg.add_resource(ResourceDesc::new(FrameResourceId::HzbPyramid, ResourceFormat::R32Float, w, h, true).with_resolution_scale(ResolutionScale::Half))?;
        fg.add_resource(ResourceDesc::new(FrameResourceId::BiomeGrassIndirect, ResourceFormat::R32Uint, 64, 1, true))?;

        if f.svt {
            fg.add_resource(ResourceDesc::new(FrameResourceId::SvtFeedback, ResourceFormat::Rgba8Unorm, w, h, true).with_resolution_scale(ResolutionScale::Quarter))?;
            fg.add_pass(PassNode::new(PassId::SvtFeedback).try_with_write(FrameResourceId::SvtFeedback)?)?;
        }
        if f.wind {
            fg.add_resource(ResourceDesc::new(FrameResourceId::WindField, ResourceFormat::Rgba16Float, 16, 16, true))?;
            fg.add_pass(PassNode::new(PassId::WindField).with_queue_affinity(f.async_q).try_with_write(FrameResourceId::WindField)?)?;
        }
        if f.cohort {
            fg.add_resource(ResourceDesc::new(FrameResourceId::CohortVertices, ResourceFormat::Rgba16Float, 64, 16, true))?;
            let mut cohort = PassNode::new(PassId::CohortDeform).with_queue_affinity(f.async_q).try_with_write(FrameResourceId::CohortVertices)?;
            if f.wind { cohort = cohort.try_with_read(FrameResourceId::WindField)?; }
            fg.add_pass(cohort)?;
        }
        if f.meshlet {
            fg.add_resource(ResourceDesc::new(FrameResourceId::MeshletIndirect, ResourceFormat::R32Uint, 64, 1, true))?;
            fg.add_pass(PassNode::new(PassId::MeshletCut).with_queue_affinity(f.async_q).try_with_write(FrameResourceId::MeshletIndirect)?)?;
        }
        fg.add_pass(PassNode::new(PassId::IblConvolve).with_queue_affinity(f.async_q).try_with_write(FrameResourceId::IblCubemap)?)?;
        fg.add_pass(PassNode::new(PassId::ClusterLightCull).with_queue_affinity(f.async_q).try_with_write(FrameResourceId::ClusterLightMasks)?)?;
        if compute_supported {
            fg.add_resource(ResourceDesc::new(FrameResourceId::DdgiIrradiance, ResourceFormat::Rgba16Float, 128, 64, true))?;
            fg.add_pass(PassNode::new(PassId::DdgiTrace).with_group(10).with_required(false).with_tier_range(2, MAX_ANVIL_TIER).with_queue_affinity(QueueAffinity::AsyncCompute).try_with_write(FrameResourceId::DdgiIrradiance)?)?;
        }
        fg.add_pass(PassNode::new(PassId::HzbIndirectCull).with_queue_affinity(f.async_q).try_with_write(FrameResourceId::HzbPyramid)?)?;
        fg.add_pass(PassNode::new(PassId::BiomeGrassCompute).with_queue_affinity(f.async_q).try_with_write(FrameResourceId::BiomeGrassIndirect)?)?;

        if f.shadows && f.cascades > 0 {
            let dim = self.shadow_resolution().unwrap_or(1024).max(1);
            for c in 0..f.cascades {
                fg.add_resource(ResourceDesc::new(FrameResourceId::ShadowCascade(c), ResourceFormat::Depth32Float, dim, dim, true))?;
                fg.add_pass(PassNode::new(PassId::ShadowCascade(c)).try_with_write(FrameResourceId::ShadowCascade(c))?)?;
            }
        }
        if f.local_shadow {
            let dim = self.local_shadow_atlas_resolution().unwrap_or(512).max(1);
            fg.add_resource(ResourceDesc::new(FrameResourceId::LocalShadowAtlas, ResourceFormat::Depth32Float, dim, dim, true))?;
            fg.add_pass(PassNode::new(PassId::LocalShadowAtlas).try_with_write(FrameResourceId::LocalShadowAtlas)?)?;
        }
        if f.fog {
            fg.add_resource(ResourceDesc::new(FrameResourceId::FroxelVolume, ResourceFormat::Rgba16Float, 160, 90, true))?;
            let mut fog = PassNode::new(PassId::VolumetricFogCompute).with_tier_range(2, MAX_ANVIL_TIER).with_queue_affinity(f.async_q).try_with_write(FrameResourceId::FroxelVolume)?;
            if f.shadows && f.cascades > 0 { fog = fog.try_with_read(FrameResourceId::ShadowCascade(0))?; }
            fg.add_pass(fog)?;
        }
        if f.ao {
            fg.add_resource(ResourceDesc::new(FrameResourceId::Normals, ResourceFormat::Rgba8Unorm, w, h, true).with_resolution_scale(ResolutionScale::Half))?;
            fg.add_resource(ResourceDesc::new(FrameResourceId::AoVisibility, ResourceFormat::R8Unorm, w, h, true).with_resolution_scale(ResolutionScale::Half))?;
            fg.add_pass(PassNode::new(PassId::DepthPrepass).with_tier_range(1, MAX_ANVIL_TIER).try_with_write(FrameResourceId::Normals)?.try_with_write(FrameResourceId::LinearDepth)?)?;
            fg.add_pass(PassNode::new(PassId::AoCompute).with_tier_range(1, MAX_ANVIL_TIER).with_queue_affinity(f.async_q).try_with_read(FrameResourceId::Normals)?.try_with_write(FrameResourceId::AoVisibility)?)?;
        }
        fg.add_pass(PassNode::new(PassId::SemanticPicking).try_with_write(FrameResourceId::PickingBuffer)?)?;

        let mut opaque = PassNode::new(PassId::OpaqueScenePass)
            .try_with_read(FrameResourceId::IblCubemap)?
            .try_with_read(FrameResourceId::ClusterLightMasks)?
            .try_with_write(FrameResourceId::SceneColor)?
            .try_with_write(FrameResourceId::LinearDepth)?;
        if f.ao { opaque = opaque.try_with_read(FrameResourceId::AoVisibility)?; }
        if f.shadows && f.cascades > 0 { opaque = opaque.try_with_read(FrameResourceId::ShadowCascade(0))?; }
        fg.add_pass(opaque)?;

        if f.msaa_foliage {
            fg.add_resource(ResourceDesc::new(FrameResourceId::Custom(1), f.color_fmt, w, h, true))?;
            fg.add_pass(PassNode::new(PassId::MsaaFoliageMask).with_tier_range(1, MAX_ANVIL_TIER).try_with_read(FrameResourceId::LinearDepth)?.try_with_write(FrameResourceId::Custom(1))?)?;
        }
        if f.water_split {
            fg.add_resource(ResourceDesc::new(FrameResourceId::WaterOpaqueSnapshot, f.color_fmt, w, h, true))?;
            fg.add_pass(PassNode::new(PassId::WaterSnapshot).try_with_read(FrameResourceId::SceneColor)?.try_with_read(FrameResourceId::LinearDepth)?.try_with_write(FrameResourceId::WaterOpaqueSnapshot)?)?;
        }
        fg.add_resource(ResourceDesc::new(FrameResourceId::Custom(2), f.color_fmt, w, h, true))?;
        let mut post_opaque = PassNode::new(PassId::PostOpaqueScenePass).try_with_read(FrameResourceId::LinearDepth)?.try_with_write(FrameResourceId::Custom(2))?;
        if f.water_split { post_opaque = post_opaque.try_with_read(FrameResourceId::WaterOpaqueSnapshot)?; }
        fg.add_pass(post_opaque)?;

        if f.gi_refl {
            fg.add_resource(ResourceDesc::new(FrameResourceId::GiGBuffer, ResourceFormat::Rgba16Float, w, h, true))?;
            fg.add_resource(ResourceDesc::new(FrameResourceId::SsrReflections, ResourceFormat::Rgba16Float, w, h, true).with_resolution_scale(ResolutionScale::Half))?;
            fg.add_resource(ResourceDesc::new(FrameResourceId::Custom(3), ResourceFormat::R32Float, w, h, true).with_resolution_scale(ResolutionScale::Half))?;
            fg.add_pass(PassNode::new(PassId::GiGBuffer).try_with_read(FrameResourceId::LinearDepth)?.try_with_write(FrameResourceId::GiGBuffer)?)?;
            fg.add_pass(PassNode::new(PassId::HzbDepthPyramid).with_queue_affinity(f.async_q).try_with_read(FrameResourceId::LinearDepth)?.try_with_write(FrameResourceId::Custom(3))?)?;
            fg.add_pass(PassNode::new(PassId::SsrHiZ).with_queue_affinity(f.async_q).try_with_read(FrameResourceId::GiGBuffer)?.try_with_write(FrameResourceId::SsrReflections)?)?;
        }
        if f.refraction {
            fg.add_resource(ResourceDesc::new(FrameResourceId::RefractionColor, f.color_fmt, w, h, true).with_resolution_scale(ResolutionScale::Half))?;
            fg.add_pass(PassNode::new(PassId::RefractionGlass).try_with_read(FrameResourceId::SceneColor)?.try_with_read(FrameResourceId::LinearDepth)?.try_with_write(FrameResourceId::RefractionColor)?)?;
        }
        if f.fog_composite {
            fg.add_resource(ResourceDesc::new(FrameResourceId::Custom(4), f.color_fmt, w, h, true))?;
            fg.add_pass(PassNode::new(PassId::VolumetricFogComposite).try_with_read(FrameResourceId::FroxelVolume)?.try_with_read(FrameResourceId::LinearDepth)?.try_with_write(FrameResourceId::Custom(4))?)?;
        }
        if temporal_active {
            fg.add_resource(ResourceDesc::new(FrameResourceId::TemporalLinearDepth, ResourceFormat::Rgba16Float, w, h, false))?;
            fg.add_resource(ResourceDesc::new(FrameResourceId::MotionVectors, ResourceFormat::Rg16Float, w, h, true))?;
            fg.add_resource(ResourceDesc::new(FrameResourceId::ReactiveMask, ResourceFormat::R8Unorm, w, h, true))?;
            fg.add_resource(ResourceDesc::new(FrameResourceId::TemporalColor, f.color_fmt, w, h, true))?;
            fg.add_resource(ResourceDesc::new(FrameResourceId::HistoryColor, f.color_fmt, w, h, false))?;
            fg.add_pass(PassNode::new(PassId::TemporalProducers).try_with_read(FrameResourceId::LinearDepth)?.try_with_write(FrameResourceId::MotionVectors)?.try_with_write(FrameResourceId::ReactiveMask)?)?;
            fg.add_pass(PassNode::new(PassId::TemporalLinearDepth).try_with_read(FrameResourceId::LinearDepth)?.try_with_write(FrameResourceId::TemporalLinearDepth)?)?;
            fg.add_pass(PassNode::new(PassId::TemporalResolve).try_with_read(FrameResourceId::SceneColor)?.try_with_read(FrameResourceId::TemporalLinearDepth)?.try_with_read(FrameResourceId::MotionVectors)?.try_with_read(FrameResourceId::ReactiveMask)?.try_with_write(FrameResourceId::TemporalColor)?)?;
            fg.add_pass(PassNode::new(PassId::HistoryPublication).try_with_read(FrameResourceId::TemporalColor)?.try_with_write(FrameResourceId::HistoryColor)?)?;
        }
        let output_src = if temporal_active { FrameResourceId::TemporalColor } else { FrameResourceId::SceneColor };
        if f.bloom {
            fg.add_resource(ResourceDesc::new(FrameResourceId::BloomIntermediate(0), ResourceFormat::Rgba16Float, w, h, true).with_resolution_scale(ResolutionScale::Half))?;
            fg.add_pass(PassNode::new(PassId::BloomExtract).try_with_read(output_src)?.try_with_write(FrameResourceId::BloomIntermediate(0))?)?;
            fg.add_pass(PassNode::new(PassId::BloomComposite).try_with_read(output_src)?.try_with_read(FrameResourceId::BloomIntermediate(0))?.try_with_write(FrameResourceId::OutputSurface)?)?;
        } else if f.output_chain {
            fg.add_pass(PassNode::new(PassId::OutputChainComposite).try_with_read(output_src)?.try_with_write(FrameResourceId::OutputSurface)?)?;
        } else {
            fg.add_pass(PassNode::new(PassId::SdrOutputComposite).try_with_read(output_src)?.try_with_write(FrameResourceId::OutputSurface)?)?;
        }
        if f.post_optics {
            fg.add_resource(ResourceDesc::new(FrameResourceId::AutoExposureStats, ResourceFormat::R32Float, 64, 1, true))?;
            fg.add_resource(ResourceDesc::new(FrameResourceId::Custom(5), f.color_fmt, w, h, true))?;
            fg.add_pass(PassNode::new(PassId::AutoExposureHistogram).with_queue_affinity(f.async_q).try_with_read(FrameResourceId::SceneColor)?.try_with_write(FrameResourceId::AutoExposureStats)?)?;
            fg.add_pass(PassNode::new(PassId::PostOptics).try_with_read(FrameResourceId::AutoExposureStats)?.try_with_write(FrameResourceId::Custom(5))?)?;
        }
        fg.compile_for_tier(f.tier, None)
    }

    /// Return a deterministic `FrameGraphScheduleSummary` for the renderer's current state.
    pub fn frame_graph_schedule_summary(&self) -> Result<FrameGraphScheduleSummary, FrameGraphError> {
        let emulated = self.device.limits().max_storage_buffer_binding_size == 0;
        let compute = self.device.limits().max_compute_workgroups_per_dimension > 0;
        let low_power = emulated || (cfg!(target_arch = "wasm32") && self.sota16.anvil_knobs.is_some_and(|k| k.profile.as_u8() == 0));
        let aov_bypass = self.aov_output_mode != super::super::AovOutputMode::Beauty;
        let use_bloom = !aov_bypass && !low_power && self.hdr_exposure_available();
        let use_hdr = !aov_bypass && !low_power && (use_bloom || self.output_chain.as_ref().is_some_and(output_pass::OutputChain::uses_hdr_scene));
        let temporal = !aov_bypass && !low_power && compute && self.temporal_producers.is_some() && self.temporal_resolve.is_some();
        Ok(self.compile_active_frame_graph(emulated, compute, low_power, aov_bypass, use_hdr, use_bloom, temporal)?.summary())
    }
}
