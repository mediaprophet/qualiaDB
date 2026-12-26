//! Universe-admitted 4-cascade CSM sun shadow array and local shadow atlas resources.
use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};
pub(super) use etalon_render::shadows::{
    compare_sampler, create_fallback_csm_array_texture, local_shadow_matrix_layout, matrix_layout,
    LOCAL_SHADOW_UNIFORM_STRIDE,
};
pub use etalon_render::shadows::{Csm4ShadowUniform, LocalShadowAtlasUniform};

pub(super) struct ShadowTarget(etalon_render::shadows::ShadowTarget<VramReservation<'static>>);
impl std::ops::Deref for ShadowTarget {
    type Target = etalon_render::shadows::ShadowTarget<VramReservation<'static>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl ShadowTarget {
    pub fn set_active_cascades(&mut self, count: usize) {
        let max_c = self.0.views.len().max(1);
        self.0.active_cascades = count.clamp(1, max_c);
    }

    pub fn try_new(device: &etalon::Device) -> Option<Self> {
        etalon_render::shadows::ShadowTarget::try_new(device, |bytes| {
            global_vram_ledger()
                .try_reserve_graphics(VramResourceClass::FrameTarget, bytes)
                .ok()
        })
        .map(Self)
    }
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
pub use shadow_math::{
    camera_csm_4_sun_view_projections, camera_csm_4_sun_view_projections_with_fov,
    compute_csm_4_splits_zero_heap, csm_cascade_blend_factor, ShadowAtlasAllocator,
    SpotPointShadowAtlasSlot, CSM_4_CASCADE_COUNT,
};
