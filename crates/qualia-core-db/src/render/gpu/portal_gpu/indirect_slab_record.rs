//! GPU-driven `draw_indexed_indirect` pass recorders for `IndirectSlabGpu` (`WP-SOTA-10`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon_render::biome_scatter::SlabInstanceVertex;
use etalon_render::indirect_cull::DrawIndexedIndirectCommand;

use super::indirect_slab::{IndirectSlabGpu, SlabDrawBatch};

impl IndirectSlabGpu {
    pub(in crate::render::gpu) fn record(
        &self,
        pass: &mut etalon::RenderPass<'_>,
        frame_bind: &etalon::BindGroup,
        hdr: bool,
    ) -> (u64, u64) {
        let Some(arena) = self.arena.as_ref() else {
            return (0, 0);
        };
        if let Some(cull) = self.cull_pipeline.as_ref() {
            if self.gpu_active_slots == 0 {
                return (0, 0);
            }
            let op_pipe = if hdr {
                self.opaque_hdr.as_ref().unwrap_or(&self.opaque_sdr)
            } else {
                &self.opaque_sdr
            };
            pass.set_pipeline(op_pipe);
            pass.set_bind_group(0, frame_bind, &[]);
            pass.set_bind_group(1, &self.material_bind, &[]);
            pass.set_vertex_buffer(0, arena.vertex_buffer.slice(..));
            pass.set_index_buffer(arena.index_buffer.slice(..), etalon::IndexFormat::Uint32);
            let opaque_draws = record_indirect_slots(
                pass,
                &cull.out_instances_buf,
                &cull.opaque_draw_cmds_buf,
                self.gpu_active_slots,
                cull.uses_indirect_first_instance,
            );
            let mut alpha_draws = 0u64;
            if self.gpu_has_alpha_candidates {
                let al_pipe = if hdr {
                    self.alpha_hdr.as_ref().unwrap_or(&self.alpha_sdr)
                } else {
                    &self.alpha_sdr
                };
                pass.set_pipeline(al_pipe);
                pass.set_bind_group(0, frame_bind, &[]);
                pass.set_bind_group(1, &self.material_bind, &[]);
                pass.set_vertex_buffer(0, arena.vertex_buffer.slice(..));
                pass.set_index_buffer(arena.index_buffer.slice(..), etalon::IndexFormat::Uint32);
                alpha_draws = record_indirect_slots(
                    pass,
                    &cull.out_instances_buf,
                    &cull.alpha_draw_cmds_buf,
                    self.gpu_active_slots,
                    cull.uses_indirect_first_instance,
                );
            }
            return (opaque_draws, alpha_draws);
        }

        // Non-compute (H0 WebGL2) CPU-culled fallback.
        let mut opaque_draws = 0u64;
        let mut alpha_draws = 0u64;
        if !self.visible_opaque.is_empty() {
            let pipe = if hdr {
                self.opaque_hdr.as_ref().unwrap_or(&self.opaque_sdr)
            } else {
                &self.opaque_sdr
            };
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, frame_bind, &[]);
            pass.set_bind_group(1, &self.material_bind, &[]);
            pass.set_vertex_buffer(0, arena.vertex_buffer.slice(..));
            pass.set_vertex_buffer(1, self.instance_buf.slice(..));
            pass.set_index_buffer(arena.index_buffer.slice(..), etalon::IndexFormat::Uint32);
            opaque_draws = draw_batches(pass, &self.visible_opaque);
        }
        if !self.visible_alpha.is_empty() {
            let pipe = if hdr {
                self.alpha_hdr.as_ref().unwrap_or(&self.alpha_sdr)
            } else {
                &self.alpha_sdr
            };
            pass.set_pipeline(pipe);
            pass.set_bind_group(0, frame_bind, &[]);
            pass.set_bind_group(1, &self.material_bind, &[]);
            pass.set_vertex_buffer(0, arena.vertex_buffer.slice(..));
            pass.set_vertex_buffer(1, self.instance_buf.slice(..));
            pass.set_index_buffer(arena.index_buffer.slice(..), etalon::IndexFormat::Uint32);
            alpha_draws = draw_batches(pass, &self.visible_alpha);
        }
        (opaque_draws, alpha_draws)
    }

    pub(in crate::render::gpu) fn record_shadow_cascade(
        &self,
        cascade: usize,
        pass: &mut etalon::RenderPass<'_>,
        shadow_uniform_bind: &etalon::BindGroup,
    ) -> u64 {
        let Some(arena) = self.arena.as_ref() else {
            return 0;
        };
        if self.shadow_batches.is_empty() || cascade >= self.shadow_pipelines.len() {
            return 0;
        }
        pass.set_pipeline(&self.shadow_pipelines[cascade]);
        pass.set_bind_group(0, shadow_uniform_bind, &[]);
        pass.set_bind_group(1, &self.material_bind, &[]);
        pass.set_vertex_buffer(0, arena.vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, self.shadow_instance_buf.slice(..));
        pass.set_index_buffer(arena.index_buffer.slice(..), etalon::IndexFormat::Uint32);
        self.draw_shadow_indirect_or_direct(pass)
    }

    pub(in crate::render::gpu) fn record_local_shadow(
        &self,
        pass: &mut etalon::RenderPass<'_>,
        local_shadow_bind: &etalon::BindGroup,
        dyn_offset: u32,
    ) -> u64 {
        let Some(arena) = self.arena.as_ref() else {
            return 0;
        };
        if self.shadow_batches.is_empty() {
            return 0;
        }
        pass.set_pipeline(&self.local_shadow_pipeline);
        pass.set_bind_group(0, local_shadow_bind, &[dyn_offset]);
        pass.set_bind_group(1, &self.material_bind, &[]);
        pass.set_vertex_buffer(0, arena.vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, self.shadow_instance_buf.slice(..));
        pass.set_index_buffer(arena.index_buffer.slice(..), etalon::IndexFormat::Uint32);
        self.draw_shadow_indirect_or_direct(pass)
    }

    pub(in crate::render::gpu) fn record_ao_prepass(
        &self,
        pass: &mut etalon::RenderPass<'_>,
        camera_bind: &etalon::BindGroup,
    ) -> u64 {
        let Some(arena) = self.arena.as_ref() else {
            return 0;
        };
        if let Some(cull) = self.cull_pipeline.as_ref() {
            if self.gpu_active_slots == 0 {
                return 0;
            }
            pass.set_pipeline(&self.ao_prepass_pipeline);
            pass.set_bind_group(0, camera_bind, &[]);
            pass.set_bind_group(1, &self.material_bind, &[]);
            pass.set_vertex_buffer(0, arena.vertex_buffer.slice(..));
            pass.set_index_buffer(arena.index_buffer.slice(..), etalon::IndexFormat::Uint32);
            let mut draws = record_indirect_slots(
                pass,
                &cull.out_instances_buf,
                &cull.opaque_draw_cmds_buf,
                self.gpu_active_slots,
                cull.uses_indirect_first_instance,
            );
            if self.gpu_has_alpha_candidates {
                draws = draws.saturating_add(record_indirect_slots(
                    pass,
                    &cull.out_instances_buf,
                    &cull.alpha_draw_cmds_buf,
                    self.gpu_active_slots,
                    cull.uses_indirect_first_instance,
                ));
            }
            return draws;
        }
        if self.shadow_batches.is_empty() {
            return 0;
        }
        pass.set_pipeline(&self.ao_prepass_pipeline);
        pass.set_bind_group(0, camera_bind, &[]);
        pass.set_bind_group(1, &self.material_bind, &[]);
        pass.set_vertex_buffer(0, arena.vertex_buffer.slice(..));
        pass.set_vertex_buffer(1, self.shadow_instance_buf.slice(..));
        pass.set_index_buffer(arena.index_buffer.slice(..), etalon::IndexFormat::Uint32);
        draw_batches(pass, &self.shadow_batches)
    }

    fn draw_shadow_indirect_or_direct(&self, pass: &mut etalon::RenderPass<'_>) -> u64 {
        let uses_indirect = self
            .cull_pipeline
            .as_ref()
            .is_some_and(|c| c.uses_indirect_first_instance);
        if uses_indirect {
            let cmd_stride = std::mem::size_of::<DrawIndexedIndirectCommand>() as u64;
            for i in 0..self.shadow_batches.len() {
                pass.draw_indexed_indirect(&self.shadow_draw_cmds_buf, (i as u64) * cmd_stride);
            }
            self.shadow_batches.len() as u64
        } else {
            draw_batches(pass, &self.shadow_batches)
        }
    }
}

fn record_indirect_slots(
    pass: &mut etalon::RenderPass<'_>,
    out_instances_buf: &etalon::Buffer,
    cmd_buf: &etalon::Buffer,
    slot_count: u32,
    uses_first_instance: bool,
) -> u64 {
    let inst_stride = std::mem::size_of::<SlabInstanceVertex>() as u64;
    let cmd_stride = std::mem::size_of::<DrawIndexedIndirectCommand>() as u64;
    if uses_first_instance {
        pass.set_vertex_buffer(1, out_instances_buf.slice(..));
        for slot in 0..slot_count {
            pass.draw_indexed_indirect(cmd_buf, u64::from(slot) * cmd_stride);
        }
    } else {
        for slot in 0..slot_count {
            let start = u64::from(slot) * inst_stride;
            pass.set_vertex_buffer(1, out_instances_buf.slice(start..start + inst_stride));
            pass.draw_indexed_indirect(cmd_buf, u64::from(slot) * cmd_stride);
        }
    }
    u64::from(slot_count)
}

fn draw_batches(pass: &mut etalon::RenderPass<'_>, batches: &[SlabDrawBatch]) -> u64 {
    let mut draws = 0u64;
    for b in batches {
        pass.draw_indexed(
            b.first_index..b.first_index + b.index_count,
            b.base_vertex,
            b.first_instance..b.first_instance + b.instance_count,
        );
        draws = draws.saturating_add(1);
    }
    draws
}

pub(super) fn pack_batches(
    arena: &super::super::mesh_slab::MeshSlabArenaGpu,
    rows: &[(u32, u8, SlabInstanceVertex)],
    out_instances: &mut Vec<SlabInstanceVertex>,
    out_batches: &mut Vec<SlabDrawBatch>,
) {
    let mut i = 0usize;
    while i < rows.len() {
        let (slot, lod, _) = rows[i];
        let start = out_instances.len() as u32;
        while i < rows.len() && rows[i].0 == slot && rows[i].1 == lod {
            out_instances.push(rows[i].2);
            i += 1;
        }
        let slice = arena.assets[slot as usize].lod_slices[lod as usize];
        if slice.index_count > 0 {
            out_batches.push(SlabDrawBatch {
                first_index: slice.first_index,
                index_count: slice.index_count,
                base_vertex: slice.base_vertex,
                first_instance: start,
                instance_count: (out_instances.len() as u32) - start,
            });
        }
    }
}
