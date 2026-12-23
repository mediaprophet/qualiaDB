//! Half-resolution, depth/normal screen-space ambient visibility.
//!
//! This portable baseline borrows CACAO's adaptive-resolution strategy but keeps a bounded
//! single-ring kernel suitable for WebGPU/WASM. It is an indirect-light approximation, never a
//! replacement for sun shadows. All targets are explicitly budgeted and optional.

use crate::gpu_context::{global_vram_ledger, VramReservation, VramResourceClass};

#[path = "ao_depth.rs"]
mod depth;
#[path = "ao_math.rs"]
mod math;
#[cfg(test)]
pub(super) use depth::{decode_depth, encode_depth};
pub(super) use etalon_render::ao::AoUniform;
#[allow(unused_imports)]
pub(super) use math::{make_uniform, make_uniform_with_fov_and_up};

pub(super) struct AoTargets(etalon_render::ao::AoTargets<VramReservation<'static>>);
impl std::ops::Deref for AoTargets {
    type Target = etalon_render::ao::AoTargets<VramReservation<'static>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl AoTargets {
    pub fn extent(&self) -> (u32, u32) {
        self.0.extent()
    }

    pub fn try_new(
        device: &etalon::Device,
        width: u32,
        height: u32,
        camera_layout: &etalon::BindGroupLayout,
        model_layout: &etalon::BindGroupLayout,
        instance_layout: &etalon::BindGroupLayout,
        material_layout: &etalon::BindGroupLayout,
        texture_layout: &etalon::BindGroupLayout,
        uniform_buf: &etalon::Buffer,
    ) -> Option<Self> {
        etalon_render::ao::AoTargets::try_new(
            device,
            width,
            height,
            camera_layout,
            model_layout,
            instance_layout,
            material_layout,
            texture_layout,
            uniform_buf,
            cfg!(all(test, not(target_arch = "wasm32"))),
            |bytes| {
                global_vram_ledger()
                    .try_reserve_graphics(VramResourceClass::FrameTarget, bytes)
                    .ok()
            },
        )
        .map(Self)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        encoder: &mut etalon::CommandEncoder,
        mesh: Option<&super::MeshGpu>,
        terrain: Option<&super::portal_gpu::terrain::TerrainGpu>,
        slab: Option<&super::portal_gpu::indirect_slab::IndirectSlabGpu>,
        camera_bind: &etalon::BindGroup,
        model_bind: &etalon::BindGroup,
        instance_bind: &etalon::BindGroup,
        instance_count: u32,
        instance_groups: &[super::instance_groups::MeshInstanceGroup],
    ) -> u64 {
        let mut prepass_draws = 0u64;
        self.0.record(encoder, |prepass| {
            if let Some(mesh) = mesh {
                prepass.set_bind_group(0, camera_bind, &[]);
                prepass.set_bind_group(1, model_bind, &[]);
                prepass.set_bind_group(3, instance_bind, &[]);
                prepass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
                prepass.set_vertex_buffer(1, mesh.normal_buf.slice(..));
                prepass.set_vertex_buffer(2, mesh.color_buf.slice(..));
                prepass.set_vertex_buffer(3, mesh.uv_buf.slice(..));
                prepass.set_vertex_buffer(4, mesh.skin_morph_buf.slice(..));
                prepass.set_index_buffer(mesh.index_buf.slice(..), etalon::IndexFormat::Uint32);
                for draw in &mesh.material_gpu.draws {
                    if draw.opacity_mode == crate::container_10d::OpacityMode::Blend {
                        continue;
                    }
                    prepass.set_bind_group(
                        2,
                        &mesh.material_gpu.material_bind_groups[draw.material_index],
                        &[draw.material_offset],
                    );
                    for (indices, instances) in super::instance_groups::draw_ranges(
                        instance_groups,
                        draw.first_index,
                        draw.index_count,
                        instance_count,
                        true,
                    ) {
                        prepass.draw_indexed(indices, 0, instances);
                        prepass_draws = prepass_draws.saturating_add(1);
                    }
                }
            }
            if let Some(terrain) = terrain {
                prepass_draws = prepass_draws.saturating_add(terrain.record_ao_prepass(
                    prepass,
                    camera_bind,
                    model_bind,
                ));
            }
            if let Some(slab) = slab {
                prepass_draws =
                    prepass_draws.saturating_add(slab.record_ao_prepass(prepass, camera_bind));
            }
        });
        prepass_draws
    }
}
