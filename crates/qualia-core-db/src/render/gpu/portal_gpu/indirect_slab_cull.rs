//! 2-phase HZB depth pyramid rasterizer, GPU indirect culling dispatch, GPU counter readback,
//! and `PortalGpu` slab API (`WP-SOTA-10`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

#[cfg(not(target_arch = "wasm32"))]
use etalon_render::biome_scatter::SlabCullCountersGpu;
use etalon_render::biome_scatter::{
    BiomeWindUniformGpu, SlabCullInputGpu, SlabCullStats, SlabInstanceVertex, SlabShadingMode,
};
use etalon_render::indirect_cull::{
    build_hzb_mip_chain_zero_heap, cull_and_select_lod_indirect_with_viewport_zero_heap,
    CullUniformsGpu, DrawIndexedIndirectCommand, HzbPyramidView, InstanceCullDescriptor,
    RepresentationPolicy, DEFAULT_MIN_CULL_RADIUS_PX,
};
use etalon_render::instance_culling::extract_frustum_planes;
use etalon_render::mesh_slab::{
    MeshSlabArenaDescriptor, REP_KIND_OCTAHEDRAL_IMPOSTOR, REP_KIND_SGGX_CANOPY,
};

use super::super::{mesh_slab::MeshSlabArenaGpu, PortalGpu};
use super::indirect_slab::{
    IndirectSlabGpu, SlabAssetInput, SlabInstanceInput, HZB_BASE_DIM, MAX_SLAB_INSTANCES,
};
#[cfg(not(target_arch = "wasm32"))]
use super::indirect_slab_pipelines::readback_gpu_bytes;
use super::indirect_slab_pipelines::{rasterize_hzb_triangles, upload_slab_array_texture};

impl IndirectSlabGpu {
    pub(in crate::render::gpu) fn set_hzb_occluders(
        &mut self,
        positions: &[[f32; 3]],
        indices: &[u32],
    ) {
        self.hzb_occluder_tris.clear();
        for tri in indices.chunks_exact(3) {
            let (Some(&a), Some(&b), Some(&c)) = (
                positions.get(tri[0] as usize),
                positions.get(tri[1] as usize),
                positions.get(tri[2] as usize),
            ) else {
                continue;
            };
            self.hzb_occluder_tris.push((a, b, c));
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::render::gpu) fn run_cull(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        view_proj: [[f32; 4]; 4],
        view_matrix: [[f32; 4]; 4],
        camera_pos: [f32; 3],
        viewport_w: u32,
        viewport_h: u32,
        tan_half_fov: f32,
        time: f32,
    ) -> Option<SlabCullStats> {
        let mut wind = self.wind_uniform;
        wind.time_and_params[0] = time;
        queue.write_buffer(&self.wind_buf, 0, bytemuck::bytes_of(&wind));
        if !self.has_geometry() {
            self.visible_opaque.clear();
            self.visible_alpha.clear();
            self.gpu_active_slots = 0;
            self.last_stats = SlabCullStats::default();
            return None;
        }
        let enable_hzb = !self.hzb_occluder_tris.is_empty();
        if enable_hzb {
            rasterize_hzb_triangles(
                &self.hzb_occluder_tris,
                &view_proj,
                HZB_BASE_DIM,
                &mut self.hzb_mip0,
            );
        } else {
            self.hzb_mip0.fill(1.0);
        }
        let (_written, mip_slices, mip_count) = build_hzb_mip_chain_zero_heap(
            &self.hzb_mip0,
            HZB_BASE_DIM,
            HZB_BASE_DIM,
            &mut self.hzb_pyramid,
        );
        let focal_px = (0.5 * viewport_h.max(1) as f32) / tan_half_fov.max(1e-4);
        let planes = extract_frustum_planes(&view_proj);
        let mut plane_vecs = [[0.0f32; 4]; 6];
        for i in 0..6 {
            plane_vecs[i] = [
                planes[i].normal[0],
                planes[i].normal[1],
                planes[i].normal[2],
                planes[i].d,
            ];
        }
        let total = self.instances.len().min(MAX_SLAB_INSTANCES);
        let uniforms = CullUniformsGpu {
            view_proj,
            view_matrix,
            frustum_planes: plane_vecs,
            camera_pos_and_focal_px: [camera_pos[0], camera_pos[1], camera_pos[2], focal_px],
            viewport_and_hzb_dims: [
                viewport_w.max(1) as f32,
                viewport_h.max(1) as f32,
                HZB_BASE_DIM as f32,
                HZB_BASE_DIM as f32,
            ],
            lod_thresholds_px: [
                self.lod_thresholds_px[0],
                self.lod_thresholds_px[1],
                self.lod_thresholds_px[2],
                DEFAULT_MIN_CULL_RADIUS_PX,
            ],
            counts_and_flags: [total as u32, mip_count as u32, u32::from(enable_hzb), 0],
        };

        let arena = self.arena.as_ref().expect("arena present");
        if let Some(cull) = self.cull_pipeline.as_ref() {
            // 100% GPU-driven compute cull -> compacted STORAGE|VERTEX + STORAGE|INDIRECT streams.
            // Zero CPU culling runs on compute-capable adapters.
            cull.upload_hzb_pyramid(queue, &self.hzb_pyramid, &mip_slices, mip_count);
            let dispatches = cull.dispatch_slab_cull(
                device,
                queue,
                encoder,
                &arena.asset_table_buffer,
                &uniforms,
                &self.cull_inputs[..total],
            );
            self.gpu_active_slots = total as u32;
            let stats = SlabCullStats {
                total_instances: total as u32,
                visible_instances: 0,
                frustum_culled: 0,
                hzb_occluded: 0,
                subpixel_culled: 0,
                visible_groups: 0,
                lod_counts: [0; 4],
                gpu_dispatches: dispatches,
                used_gpu_compute: true,
            };
            self.last_stats = stats;
            return Some(stats);
        }

        // Strict non-compute (WebGL2 H0) CPU culling fallback.
        let hzb_view = HzbPyramidView {
            base_width: HZB_BASE_DIM,
            base_height: HZB_BASE_DIM,
            mip_texels: &self.hzb_pyramid,
            mip_slices,
            mip_count,
        };
        let mut cmds = vec![DrawIndexedIndirectCommand::default(); total];
        let mut vis_mesh = vec![0u32; total];
        let mut vis_holo = vec![0u32; total];
        let mut vis_surfel = vec![0u32; total];
        let mut sel_lods = vec![0u8; total];
        let counts = cull_and_select_lod_indirect_with_viewport_zero_heap(
            &self.cull_descriptors[..total],
            &arena.assets[..arena.asset_count as usize],
            &view_proj,
            camera_pos,
            focal_px,
            viewport_h.max(1) as f32,
            self.lod_thresholds_px,
            enable_hzb.then_some(&hzb_view),
            &mut cmds,
            &mut vis_mesh,
            &mut vis_holo,
            &mut vis_surfel,
            Some(&mut sel_lods),
        );

        let mut lod_counts = [0u32; 4];
        let mut opaque_rows: Vec<(u32, u8, SlabInstanceVertex)> = Vec::new();
        let mut alpha_rows: Vec<(u32, u8, SlabInstanceVertex)> = Vec::new();
        let mut collect_visible = |inst_idx: usize, forced_lod: Option<u8>| {
            let inp = self.instances[inst_idx];
            let asset = &arena.assets[inp.asset_slot as usize];
            let mut lod = forced_lod.unwrap_or(sel_lods[inst_idx]).min(3);
            if asset.lod_slices[lod as usize].index_count == 0 {
                lod = 0;
            }
            lod_counts[lod as usize] = lod_counts[lod as usize].saturating_add(1);
            let mut v = inp.transform;
            v.tint_lod[3] = lod as f32;
            let rep = asset.lod_slices[lod as usize].rep_kind;
            let is_alpha = if rep == REP_KIND_OCTAHEDRAL_IMPOSTOR {
                v.extra[1] = SlabShadingMode::Band2Impostor.as_f32();
                true
            } else if rep == REP_KIND_SGGX_CANOPY {
                v.extra[1] = SlabShadingMode::Band3SggxCanopy.as_f32();
                false
            } else {
                inp.alpha_tested
            };
            if is_alpha {
                alpha_rows.push((inp.asset_slot, lod, v));
            } else {
                opaque_rows.push((inp.asset_slot, lod, v));
            }
        };
        for &idx in &vis_mesh[..counts.mesh_draw_count as usize] {
            collect_visible(idx as usize, None);
        }
        for &idx in &vis_surfel[..counts.surfel_impostor_count as usize] {
            let inp = self.instances[idx as usize];
            let forced = if inp.rep_policy == RepresentationPolicy::OctahedralImpostor {
                2
            } else {
                3
            };
            collect_visible(idx as usize, Some(forced));
        }

        opaque_rows.sort_by_key(|&(slot, lod, _)| (slot, lod));
        alpha_rows.sort_by_key(|&(slot, lod, _)| (slot, lod));
        self.visible_opaque.clear();
        self.visible_alpha.clear();
        let mut packed = Vec::with_capacity(opaque_rows.len() + alpha_rows.len());
        pack_batches(arena, &opaque_rows, &mut packed, &mut self.visible_opaque);
        pack_batches(arena, &alpha_rows, &mut packed, &mut self.visible_alpha);
        if !packed.is_empty() {
            queue.write_buffer(&self.instance_buf, 0, bytemuck::cast_slice(&packed));
        }
        let visible_instances = packed.len() as u32;
        let frustum_or_sub = (total as u32)
            .saturating_sub(visible_instances)
            .saturating_sub(counts.occluded_count);
        let stats = SlabCullStats {
            total_instances: total as u32,
            visible_instances,
            frustum_culled: frustum_or_sub,
            hzb_occluded: counts.occluded_count,
            subpixel_culled: 0,
            visible_groups: (self.visible_opaque.len() + self.visible_alpha.len()) as u32,
            lod_counts,
            gpu_dispatches: 0,
            used_gpu_compute: false,
        };
        self.last_stats = stats;
        Some(stats)
    }
}

use super::indirect_slab_record::pack_batches;

impl PortalGpu {
    /// Replaces the 2D-array albedo and normal textures sampled by `MeshSlabArenaGpu` assets.
    pub fn set_slab_textures(
        &mut self,
        albedo_layers: &[&[u8]],
        normal_layers: &[&[u8]],
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        let (albedo_tex, albedo_view) = upload_slab_array_texture(
            &self.device,
            &self.queue,
            albedo_layers,
            width,
            height,
            etalon::TextureFormat::Rgba8UnormSrgb,
            "portal-slab-albedo-array",
        )?;
        let (normal_tex, normal_view) = upload_slab_array_texture(
            &self.device,
            &self.queue,
            normal_layers,
            width,
            height,
            etalon::TextureFormat::Rgba8Unorm,
            "portal-slab-normal-array",
        )?;
        self.indirect_slab.material_bind =
            self.device.create_bind_group(&etalon::BindGroupDescriptor {
                label: Some("portal-slab-material-bind"),
                layout: &self.indirect_slab.material_layout,
                entries: &[
                    etalon::BindGroupEntry {
                        binding: 0,
                        resource: self.indirect_slab.wind_buf.as_entire_binding(),
                    },
                    etalon::BindGroupEntry {
                        binding: 1,
                        resource: etalon::BindingResource::TextureView(&albedo_view),
                    },
                    etalon::BindGroupEntry {
                        binding: 2,
                        resource: etalon::BindingResource::TextureView(&normal_view),
                    },
                    etalon::BindGroupEntry {
                        binding: 3,
                        resource: etalon::BindingResource::Sampler(&self.indirect_slab.sampler),
                    },
                ],
            });
        self.indirect_slab._albedo_tex = albedo_tex;
        self.indirect_slab._normal_tex = normal_tex;
        Ok(())
    }

    /// Registers a multi-LOD mesh asset into `MeshSlabArenaGpu` and returns its slab asset slot.
    pub fn upload_slab_mesh(&mut self, asset: &SlabAssetInput) -> Result<u32, String> {
        if self.indirect_slab.arena.is_none() {
            let desc = MeshSlabArenaDescriptor {
                max_vertices: 131_072,
                max_indices: 393_216,
                max_assets: 128,
                max_proc_headers: 64,
                max_indirect_commands: MAX_SLAB_INSTANCES as u32,
            };
            self.indirect_slab.arena = Some(Box::new(
                MeshSlabArenaGpu::try_new(&self.device, desc)
                    .ok_or_else(|| "VRAM budget refused MeshSlabArenaGpu allocation".to_string())?,
            ));
        }
        let arena = self.indirect_slab.arena.as_mut().expect("arena");
        let lod_refs: [&[u32]; 4] = [
            &asset.lod_indices[0],
            &asset.lod_indices[1],
            &asset.lod_indices[2],
            &asset.lod_indices[3],
        ];
        let slot = arena
            .register_mesh_lod_asset(
                &self.queue,
                asset.asset_id,
                &asset.vertices,
                None,
                lod_refs,
                asset.lod_rep_kinds,
                asset.bounding_sphere,
                0xFFFF,
                0xFFFF,
            )
            .ok_or_else(|| "MeshSlabArenaGpu capacity exhausted".to_string())?;
        self.indirect_slab.generation = self.indirect_slab.generation.wrapping_add(1);
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
        Ok(slot)
    }

    /// Uploads the instance set evaluated by `SlabIndirectCullGpu` on the GPU each frame.
    pub fn set_slab_instances(&mut self, instances: &[SlabInstanceInput]) {
        let count = instances.len().min(MAX_SLAB_INSTANCES);
        self.indirect_slab.instances.clear();
        self.indirect_slab
            .instances
            .extend_from_slice(&instances[..count]);
        self.indirect_slab.cull_descriptors.clear();
        self.indirect_slab.cull_inputs.clear();
        let mut min_p = [f32::INFINITY; 3];
        let mut max_p = [f32::NEG_INFINITY; 3];
        let mut shadow_rows: Vec<(u32, u8, SlabInstanceVertex)> = Vec::with_capacity(count);
        let mut has_alpha = false;
        let arena_ref = self.indirect_slab.arena.as_ref();
        for inp in &self.indirect_slab.instances {
            let pos = inp.transform.translation();
            let scale = inp.transform.scale();
            let r = (inp.local_bounding_radius * scale[0].max(scale[1]).max(scale[2])).max(0.05);
            for axis in 0..3 {
                min_p[axis] = min_p[axis].min(pos[axis] - r);
                max_p[axis] = max_p[axis].max(pos[axis] + r);
            }
            let mut desc =
                InstanceCullDescriptor::default().with_translation(pos, inp.local_bounding_radius);
            desc.scale_radius = [scale[0], scale[1], scale[2], inp.local_bounding_radius];
            desc.asset_id = inp.asset_slot;
            desc.rep_policy = inp.rep_policy as u16;
            desc.alpha_salience = inp.alpha_salience.clamp(0.05, 4.0);
            if inp.alpha_tested
                || inp.rep_policy == RepresentationPolicy::OctahedralImpostor
                || arena_ref.is_some_and(|a| {
                    a.assets
                        .get(inp.asset_slot as usize)
                        .is_some_and(|entry| {
                            entry
                                .lod_slices
                                .iter()
                                .any(|s| s.rep_kind == REP_KIND_OCTAHEDRAL_IMPOSTOR)
                        })
                })
            {
                has_alpha = true;
            }
            self.indirect_slab.cull_inputs.push(
                SlabCullInputGpu::from_desc_and_vertex(&desc, inp.transform, inp.alpha_tested),
            );
            self.indirect_slab.cull_descriptors.push(desc);
            shadow_rows.push((inp.asset_slot, 0, inp.transform));
        }
        self.indirect_slab.gpu_has_alpha_candidates = has_alpha;
        self.indirect_slab.bounds =
            (!self.indirect_slab.instances.is_empty()).then_some((min_p, max_p));
        self.indirect_slab.shadow_batches.clear();
        if let Some(arena) = self.indirect_slab.arena.as_ref() {
            shadow_rows.sort_by_key(|&(slot, lod, _)| (slot, lod));
            let mut packed = Vec::with_capacity(shadow_rows.len());
            pack_batches(
                arena,
                &shadow_rows,
                &mut packed,
                &mut self.indirect_slab.shadow_batches,
            );
            if !packed.is_empty() {
                self.queue.write_buffer(
                    &self.indirect_slab.shadow_instance_buf,
                    0,
                    bytemuck::cast_slice(&packed),
                );
                let cmds: Vec<DrawIndexedIndirectCommand> = self
                    .indirect_slab
                    .shadow_batches
                    .iter()
                    .map(|b| DrawIndexedIndirectCommand {
                        index_count: b.index_count,
                        instance_count: b.instance_count,
                        first_index: b.first_index,
                        base_vertex: b.base_vertex,
                        first_instance: b.first_instance,
                    })
                    .collect();
                self.queue.write_buffer(
                    &self.indirect_slab.shadow_draw_cmds_buf,
                    0,
                    bytemuck::cast_slice(&cmds),
                );
            }
        }
        self.indirect_slab.generation = self.indirect_slab.generation.wrapping_add(1);
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
    }

    pub fn set_slab_wind(&mut self, wind: BiomeWindUniformGpu) {
        self.indirect_slab.wind_uniform = wind;
    }

    pub fn set_slab_lod_thresholds_px(&mut self, thresholds: [f32; 3]) {
        self.indirect_slab.lod_thresholds_px = thresholds;
    }

    pub fn set_slab_hzb_occluder_triangles(&mut self, positions: &[[f32; 3]], indices: &[u32]) {
        self.indirect_slab.set_hzb_occluders(positions, indices);
    }

    pub fn clear_slab(&mut self) {
        self.indirect_slab.arena = None;
        self.indirect_slab.instances.clear();
        self.indirect_slab.cull_inputs.clear();
        self.indirect_slab.cull_descriptors.clear();
        self.indirect_slab.visible_opaque.clear();
        self.indirect_slab.visible_alpha.clear();
        self.indirect_slab.shadow_batches.clear();
        self.indirect_slab.gpu_active_slots = 0;
        self.indirect_slab.gpu_has_alpha_candidates = false;
        self.indirect_slab.bounds = None;
        self.indirect_slab.last_stats = SlabCullStats::default();
        self.indirect_slab.generation = self.indirect_slab.generation.wrapping_add(1);
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
    }

    /// Returns telemetry counters from the most recent HZB & frustum indirect cull pass.
    pub fn last_slab_cull_stats(&self) -> SlabCullStats {
        self.indirect_slab.last_stats()
    }

    /// Reads back the real GPU-written `SlabCullCountersGpu` buffer from the last submitted frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn readback_slab_cull_stats(&mut self) -> Result<SlabCullStats, String> {
        let Some(cull) = self.indirect_slab.cull_pipeline.as_ref() else {
            return Ok(self.indirect_slab.last_stats());
        };
        let byte_len = std::mem::size_of::<SlabCullCountersGpu>() as u64;
        let bytes = readback_gpu_bytes(
            &self.device,
            &self.queue,
            &cull.counters_buf,
            byte_len,
            "portal-slab-cull-counters-readback",
        )?;
        let counters: SlabCullCountersGpu = *bytemuck::from_bytes(&bytes);
        let stats = counters.to_stats(
            self.indirect_slab.gpu_active_slots,
            self.indirect_slab.last_stats.gpu_dispatches,
        );
        self.indirect_slab.last_stats = stats;
        Ok(stats)
    }
}
