// Copyright (c) 2026 Timothy Charles Holborn.
// SPDX-License-Identifier: CC-BY-NC-ND-4.0

//! Unified 5-band `etalon-render` `0.0.3` substrate bridge for `PortalGpu`.
//!
//! Exposes canonical multi-backend instance streaming, hemi-octahedral parallax
//! impostors, 64-byte horizon tiles, canopy shadow pyramids, biophysical EMF
//! queries, lazy `EmfObserverStandpoint` projection, and non-blocking frame-1
//! `AsyncPipelineWarmupDriver`.

pub use crate::gpu_context::NegotiatedRenderTier;
pub use etalon_render::geo_viewport::vegetation_effects::{
    query_emf_canopy_acoustic_rustle, query_emf_lidar_waveform_return,
    query_emf_rf_vegetation_attenuation_db, query_emf_swir_fire_ignition_coupling,
};
pub use etalon_render::instance_culling::horizon_tiles::{
    select_visible_horizon_tiles_zero_heap, HorizonTileDrawCmd, HorizonTileRecord64,
};
pub use etalon_render::instance_stream::{AsyncPipelineWarmupDriver, AsyncPipelineWarmupState};
pub use etalon_render::lighting::{
    evaluate_spectral_go_canopy, CanopyHeightShadowPyramid, SpectralCanopyGoParams,
};
pub use etalon_render::mesh_slab::{ResidentAssetEntryGpu, SubmeshSliceGpu};
pub use etalon_render::texture_codec::emf_standpoint::{
    validate_standpoint_epistemic_admission, DisplayGamut, EmfBandValidityMask,
    EmfEpistemicSourceClass, EmfObserverStandpoint,
};
pub use etalon_render::vegetation::impostor_parallax::{
    ImpostorInstanceGpu, ImpostorParallaxUniforms, BAND1_FOLIAGE_CARD_WGSL,
    IMPOSTOR_PARALLAX_BAND2_WGSL,
};

/// Unified `etalon` graphics backend mask spanning native Tier A, browser WebGPU Tier A/B,
/// and WebGL2 / GLES Tier C paths.
#[inline]
pub fn unified_etalon_backends() -> etalon::Backends {
    etalon::Backends::VULKAN
        | etalon::Backends::METAL
        | etalon::Backends::DX12
        | etalon::Backends::BROWSER_WEBGPU
        | etalon::Backends::GL
}

/// Negotiates the 5-band `PortalGpu` render tier for an adapter:
/// - Tier A (`NegotiatedRenderTier::DesktopVulkanHigh`): Vulkan, Metal, DX12, or WebGPU with
///   compute/indirect features;
/// - Tier B (`NegotiatedRenderTier::WebGpuStandard`): base WebGPU;
/// - Tier C (`NegotiatedRenderTier::WebGl2Downlevel`): WebGL2 / OpenGL fallback.
pub fn negotiate_portal_five_band_tier(
    adapter_info: &etalon::AdapterInfo,
    features: etalon::Features,
    limits: &etalon::Limits,
) -> NegotiatedRenderTier {
    if matches!(
        adapter_info.backend,
        etalon::Backend::Gl | etalon::Backend::Noop
    ) || limits.max_storage_buffers_per_shader_stage == 0
        || limits.max_compute_invocations_per_workgroup == 0
    {
        return NegotiatedRenderTier::WebGl2Downlevel;
    }

    let has_compute_indirect = limits.max_storage_buffers_per_shader_stage >= 4
        && limits.max_compute_invocations_per_workgroup >= 64
        && features.intersects(
            etalon::Features::MULTI_DRAW_INDIRECT_COUNT
                | etalon::Features::INDIRECT_FIRST_INSTANCE,
        );

    match adapter_info.backend {
        etalon::Backend::Vulkan | etalon::Backend::Metal | etalon::Backend::Dx12 => {
            NegotiatedRenderTier::DesktopVulkanHigh
        }
        etalon::Backend::BrowserWebGpu => {
            if has_compute_indirect
                || NegotiatedRenderTier::from_limits(limits)
                    == NegotiatedRenderTier::DesktopVulkanHigh
            {
                NegotiatedRenderTier::DesktopVulkanHigh
            } else {
                NegotiatedRenderTier::WebGpuStandard
            }
        }
        etalon::Backend::Gl | etalon::Backend::Noop => NegotiatedRenderTier::WebGl2Downlevel,
    }
}

/// Paired 5-band render tier negotiation and non-blocking frame-1 proxy-hull warmup state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortalFiveBandBinding {
    pub tier: NegotiatedRenderTier,
    pub warmup: AsyncPipelineWarmupDriver,
}

impl PortalFiveBandBinding {
    /// Negotiates the render tier and initializes a cold [`AsyncPipelineWarmupDriver`].
    #[inline]
    pub fn from_adapter(
        adapter_info: &etalon::AdapterInfo,
        features: etalon::Features,
        limits: &etalon::Limits,
    ) -> Self {
        Self {
            tier: negotiate_portal_five_band_tier(adapter_info, features, limits),
            warmup: AsyncPipelineWarmupDriver::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_band_record_sizes_match_gpu_abi() {
        assert_eq!(std::mem::size_of::<ResidentAssetEntryGpu>(), 256);
        assert_eq!(std::mem::size_of::<SubmeshSliceGpu>(), 48);
        assert_eq!(std::mem::size_of::<HorizonTileRecord64>(), 64);
        assert_eq!(std::mem::size_of::<ImpostorParallaxUniforms>(), 256);
        assert_eq!(std::mem::size_of::<ImpostorInstanceGpu>(), 64);
        assert!(!IMPOSTOR_PARALLAX_BAND2_WGSL.is_empty());
        assert!(!BAND1_FOLIAGE_CARD_WGSL.is_empty());
    }

    #[test]
    fn unified_backends_and_five_band_tier_negotiation() {
        let backends = unified_etalon_backends();
        assert!(backends.contains(etalon::Backends::VULKAN));
        assert!(backends.contains(etalon::Backends::METAL));
        assert!(backends.contains(etalon::Backends::DX12));
        assert!(backends.contains(etalon::Backends::BROWSER_WEBGPU));
        assert!(backends.contains(etalon::Backends::GL));

        let default_limits = etalon::Limits::default();
        let vulkan = etalon::AdapterInfo::new(
            etalon::DeviceType::DiscreteGpu,
            etalon::Backend::Vulkan,
        );
        assert_eq!(
            negotiate_portal_five_band_tier(&vulkan, etalon::Features::empty(), &default_limits),
            NegotiatedRenderTier::DesktopVulkanHigh
        );

        let webgpu = etalon::AdapterInfo::new(
            etalon::DeviceType::IntegratedGpu,
            etalon::Backend::BrowserWebGpu,
        );
        assert_eq!(
            negotiate_portal_five_band_tier(&webgpu, etalon::Features::empty(), &default_limits),
            NegotiatedRenderTier::WebGpuStandard
        );
        assert_eq!(
            negotiate_portal_five_band_tier(
                &webgpu,
                etalon::Features::MULTI_DRAW_INDIRECT_COUNT
                    | etalon::Features::INDIRECT_FIRST_INSTANCE,
                &default_limits,
            ),
            NegotiatedRenderTier::DesktopVulkanHigh
        );

        let gl = etalon::AdapterInfo::new(etalon::DeviceType::Other, etalon::Backend::Gl);
        let mut binding = PortalFiveBandBinding::from_adapter(
            &gl,
            etalon::Features::empty(),
            &etalon::Limits::downlevel_webgl2_defaults(),
        );
        assert_eq!(binding.tier, NegotiatedRenderTier::WebGl2Downlevel);
        assert!(binding.warmup.state.uses_proxy_hull());
        assert_eq!(
            binding.warmup.step_frame(true, false),
            AsyncPipelineWarmupState::CompilingRayMarch
        );
        assert_eq!(
            binding.warmup.step_frame(true, true),
            AsyncPipelineWarmupState::ReadyFullPipeline
        );
        assert!(binding.warmup.state.allows_full_ray_march());
    }
}
