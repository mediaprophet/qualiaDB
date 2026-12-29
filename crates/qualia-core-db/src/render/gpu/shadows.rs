// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Universe-admitted 4-cascade CSM sun shadow array, split static/dynamic cache, and local shadow atlas resources.
use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};
use crate::render::gpu::portal_gpu::lighting_passes::shadow_cache;
pub(super) use etalon_render::shadows::{
    compare_sampler, create_fallback_csm_array_texture, local_shadow_matrix_layout, matrix_layout,
    LOCAL_SHADOW_UNIFORM_STRIDE,
};
pub use etalon_render::shadows::{Csm4ShadowUniform, LocalShadowAtlasUniform};

pub(super) struct ShadowTarget {
    inner: etalon_render::shadows::ShadowTarget<VramReservation<'static>>,
    /// Cached static-caster 4-layer `Depth32Float` array (`RENDER_ATTACHMENT | COPY_SRC`).
    /// `None` on tight VRAM budgets or GLES/WebGL2 where `Depth32Float` t2t copy is unsupported
    /// (see `etalon-hal/src/gles/queue.rs:808`).
    pub(super) static_texture: Option<etalon::Texture>,
    pub(super) static_views: Option<[etalon::TextureView; CSM_4_CASCADE_COUNT]>,
    _static_reservation: Option<VramReservation<'static>>,
    pub(super) static_cache_copy_supported: bool,
    pub(super) split_cache: shadow_cache::SplitShadowCacheState,
    pub(super) index_cache: shadow_cache::CompactIndexSidecar,
}

impl std::ops::Deref for ShadowTarget {
    type Target = etalon_render::shadows::ShadowTarget<VramReservation<'static>>;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl ShadowTarget {
    pub fn set_active_cascades(&mut self, count: usize) {
        let max_c = self.inner.views.len().max(1);
        let next = count.clamp(1, max_c);
        if next != self.inner.active_cascades {
            self.inner.active_cascades = next;
            self.split_cache.mark_resolution_or_splits_changed();
        }
    }

    pub fn try_new(device: &etalon::Device) -> Option<Self> {
        let max_dim = device.limits().max_texture_dimension_2d;
        // GLES/WebGL2 backends (emulated storage) currently attach COLOR_ATTACHMENT0 in
        // `CopyTextureToTexture` (`etalon-hal/src/gles/queue.rs:808`), so enable hardware
        // static->active depth copy strictly on native/WebGPU adapters.
        let copy_supported = device.limits().max_storage_buffer_binding_size > 0;
        for resolution in etalon_render::shadow_math::CSM_4_RESOLUTION_CANDIDATES {
            if resolution > max_dim {
                continue;
            }
            let Some(bytes) = u64::from(resolution)
                .checked_mul(u64::from(resolution))
                .and_then(|px| px.checked_mul(4))
                .and_then(|b| b.checked_mul(CSM_4_CASCADE_COUNT as u64))
            else {
                continue;
            };
            let Ok(reservation) = global_vram_ledger()
                .try_reserve_graphics(VramResourceClass::FrameTarget, bytes)
            else {
                continue;
            };
            let active_tex = device.create_texture(&etalon::TextureDescriptor {
                label: Some("qualia-sun-shadow-csm4-depth-array"),
                size: etalon::Extent3d {
                    width: resolution,
                    height: resolution,
                    depth_or_array_layers: CSM_4_CASCADE_COUNT as u32,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: etalon::TextureDimension::D2,
                format: etalon::TextureFormat::Depth32Float,
                usage: etalon::TextureUsages::RENDER_ATTACHMENT
                    | etalon::TextureUsages::TEXTURE_BINDING
                    | etalon::TextureUsages::COPY_DST
                    | etalon::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let array_view = active_tex.create_view(&etalon::TextureViewDescriptor {
                label: Some("qualia-sun-shadow-csm4-array-view"),
                format: Some(etalon::TextureFormat::Depth32Float),
                dimension: Some(etalon::TextureViewDimension::D2Array),
                aspect: etalon::TextureAspect::DepthOnly,
                base_mip_level: 0,
                mip_level_count: Some(1),
                base_array_layer: 0,
                array_layer_count: Some(CSM_4_CASCADE_COUNT as u32),
                ..Default::default()
            });
            let views = create_layer_views(&active_tex, "qualia-sun-shadow-csm-layer-view");
            let active_cascades = if resolution >= 1024 {
                CSM_4_CASCADE_COUNT
            } else {
                etalon_render::shadows::SHADOW_CASCADE_COUNT
            };
            let (static_texture, static_views, static_reservation, static_cache_copy_supported) =
                if copy_supported {
                    if let Ok(sres) = global_vram_ledger()
                        .try_reserve_graphics(VramResourceClass::FrameTarget, bytes)
                    {
                        let stex = device.create_texture(&etalon::TextureDescriptor {
                            label: Some("qualia-sun-shadow-csm4-static-cache"),
                            size: etalon::Extent3d {
                                width: resolution,
                                height: resolution,
                                depth_or_array_layers: CSM_4_CASCADE_COUNT as u32,
                            },
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: etalon::TextureDimension::D2,
                            format: etalon::TextureFormat::Depth32Float,
                            usage: etalon::TextureUsages::RENDER_ATTACHMENT
                                | etalon::TextureUsages::COPY_SRC,
                            view_formats: &[],
                        });
                        let sviews =
                            create_layer_views(&stex, "qualia-sun-shadow-csm-static-layer-view");
                        (Some(stex), Some(sviews), Some(sres), true)
                    } else {
                        (None, None, None, false)
                    }
                } else {
                    (None, None, None, false)
                };
            return Some(Self {
                inner: etalon_render::shadows::ShadowTarget {
                    _texture: active_tex,
                    array_view,
                    views,
                    _reservation: reservation,
                    resolution,
                    active_cascades,
                },
                static_texture,
                static_views,
                _static_reservation: static_reservation,
                static_cache_copy_supported,
                split_cache: shadow_cache::SplitShadowCacheState::default(),
                index_cache: shadow_cache::CompactIndexSidecar::default(),
            });
        }
        None
    }

    /// Copies one cached static `Depth32Float` cascade layer into the active sampled CSM array.
    pub(super) fn copy_static_layer_to_active(
        &self,
        encoder: &mut etalon::CommandEncoder,
        cascade: usize,
    ) -> bool {
        let Some(static_tex) = self.static_texture.as_ref() else {
            return false;
        };
        if !self.static_cache_copy_supported || cascade >= CSM_4_CASCADE_COUNT {
            return false;
        }
        let origin = etalon::Origin3d {
            x: 0,
            y: 0,
            z: cascade as u32,
        };
        encoder.copy_texture_to_texture(
            etalon::TexelCopyTextureInfo {
                texture: static_tex,
                mip_level: 0,
                origin,
                aspect: etalon::TextureAspect::All,
            },
            etalon::TexelCopyTextureInfo {
                texture: &self.inner._texture,
                mip_level: 0,
                origin,
                aspect: etalon::TextureAspect::All,
            },
            etalon::Extent3d {
                width: self.inner.resolution,
                height: self.inner.resolution,
                depth_or_array_layers: 1,
            },
        );
        true
    }

    pub(super) fn cache_telemetry(&self) -> shadow_cache::ShadowCacheTelemetry {
        self.split_cache.telemetry(self.static_cache_copy_supported)
    }

    pub(super) fn index_telemetry(&self) -> shadow_cache::index_format::IndexFormatTelemetry {
        self.index_cache.telemetry()
    }
}

fn create_layer_views(
    texture: &etalon::Texture,
    label: &'static str,
) -> [etalon::TextureView; CSM_4_CASCADE_COUNT] {
    std::array::from_fn(|cascade| {
        texture.create_view(&etalon::TextureViewDescriptor {
            label: Some(label),
            format: Some(etalon::TextureFormat::Depth32Float),
            dimension: Some(etalon::TextureViewDimension::D2),
            aspect: etalon::TextureAspect::DepthOnly,
            base_mip_level: 0,
            mip_level_count: Some(1),
            base_array_layer: cascade as u32,
            array_layer_count: Some(1),
            ..Default::default()
        })
    })
}

pub(super) struct LocalShadowAtlasTarget(
    etalon_render::shadows::LocalShadowAtlasTarget<VramReservation<'static>>,
);
impl std::ops::Deref for LocalShadowAtlasTarget {
    type Target = etalon_render::shadows::LocalShadowAtlasTarget<VramReservation<'static>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl LocalShadowAtlasTarget {
    pub fn try_new(device: &etalon::Device) -> Option<Self> {
        etalon_render::shadows::LocalShadowAtlasTarget::try_new(device, |bytes| {
            global_vram_ledger()
                .try_reserve_graphics(VramResourceClass::FrameTarget, bytes)
                .ok()
        })
        .map(Self)
    }
}

/// Builds a depth-only shadow render pipeline using `sun_shadow.wgsl` and the given vertex entry point.
pub(super) fn create_depth_shadow_pipeline(
    device: &etalon::Device,
    label: &str,
    layout: &etalon::PipelineLayout,
    shader: &etalon::ShaderModule,
    vertex_entry: &str,
    vertex_buffers: &[Option<etalon::VertexBufferLayout<'_>>],
) -> etalon::RenderPipeline {
    device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: etalon::VertexState {
            module: shader,
            entry_point: Some(vertex_entry),
            compilation_options: Default::default(),
            buffers: vertex_buffers,
        },
        fragment: Some(etalon::FragmentState {
            module: shader,
            entry_point: Some("shadow_mask_fragment"),
            compilation_options: Default::default(),
            targets: &[],
        }),
        primitive: etalon::PrimitiveState {
            topology: etalon::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(etalon::DepthStencilState {
            format: etalon::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(etalon::CompareFunction::Less),
            stencil: etalon::StencilState::default(),
            bias: etalon::DepthBiasState {
                constant: 2,
                slope_scale: 1.5,
                clamp: 0.0,
            },
        }),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[path = "shadow_math.rs"]
mod shadow_math;
pub(super) use shadow_math::{
    aabb_outside_shadow_clip, point_light_face_view_projection, spot_light_view_projection,
    MAX_LOCAL_SHADOW_SLOTS,
};
#[allow(unused_imports)]
pub use shadow_math::{
    camera_csm_4_sun_view_projections, camera_csm_4_sun_view_projections_with_fov,
    cascade_texel_world_size, compute_csm_4_splits_zero_heap, csm_cascade_blend_factor,
    sun_angle_delta_rad, ShadowAtlasAllocator, SpotPointShadowAtlasSlot, CSM_4_CASCADE_COUNT,
};
