// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! PortalGpu integration for TRUE GPU Sparse Virtual Texturing:
//! quarter-res GPU mip-feedback -> non-blocking 2-frame ring-buffered `map_async` readback ->
//! tier-scaled physical page atlases (RGBA8 + native compressed BC7/ASTC/BC/ETC2) ->
//! mipmapped `Rgba8Unorm` GPU indirection page table (ZERO dense CPU compositing).

use super::super::material_textures::{MaterialTextureDefaults, SvtGroup1Bindings};
use super::super::materials::SvtMaterialSlotOverride;
use super::svt_atlas::{
    compressed_atlas_key, create_atlas_sampler, create_compressed_physical_atlas,
    create_dual_physical_atlases, create_indirection_texture, resolve_native_svt_block_format,
    upload_indirection_levels, upload_tile_into_selected_atlas, write_material_svt_uniforms,
    SvtPhysicalAtlasGpu,
};
use super::svt_feedback::{
    create_feedback_pipeline, create_feedback_targets, submit_feedback_render_pass,
    FeedbackDrawItem, SvtFeedbackReadbackRing, SvtFeedbackUniformGpu,
};
use crate::render::svt_runtime::{SvtFramePassSummary, SvtTextureSource};
use etalon_render::texture_codec::{
    AnvilSvtTier, AnvilSvtTierBudget, Ktx2ColorSpace, SvtFeedbackRequest, SvtPhysicalPageCache,
    SvtStreamTelemetry, SvtTileAddress, SVT_TILE_GUTTER,
};
use std::collections::BTreeMap;

const DEFAULT_SVT_TILE_SIZE: u32 = 128;

struct RegisteredSvt {
    source: SvtTextureSource,
    indirection_tex: etalon::Texture,
    indirection_view: etalon::TextureView,
    indirection_max_mip: u8,
    native_compressed_key: Option<(u8, bool)>,
    tail_seeded: bool,
}

pub(crate) struct SvtRuntimeGpu {
    tier_budget: AnvilSvtTierBudget,
    slot_stride_px: u32,
    feedback_pipeline: etalon::RenderPipeline,
    feedback_camera_bind: etalon::BindGroup,
    feedback_model_bind: etalon::BindGroup,
    feedback_dyn_buf: etalon::Buffer,
    feedback_dyn_bind: etalon::BindGroup,
    feedback_color_tex: etalon::Texture,
    feedback_color_view: etalon::TextureView,
    feedback_depth_view: etalon::TextureView,
    feedback_ring: SvtFeedbackReadbackRing,
    feedback_extent: (u32, u32),
    feedback_bytes_per_row: u32,
    srgb_atlas: SvtPhysicalAtlasGpu,
    linear_atlas: SvtPhysicalAtlasGpu,
    compressed_atlases: BTreeMap<(u8, bool), SvtPhysicalAtlasGpu>,
    atlas_sampler: etalon::Sampler,
    page_cache: SvtPhysicalPageCache,
    next_vtex_id: u16,
    sources: BTreeMap<u16, RegisteredSvt>,
    digest_to_id: BTreeMap<[u8; 32], u16>,
    last_telemetry: SvtStreamTelemetry,
    last_feedback_requests: Vec<SvtFeedbackRequest>,
    tile_scratch: Vec<u8>,
    needs_material_rebind: bool,
}

impl SvtRuntimeGpu {
    pub fn new(
        device: &etalon::Device,
        camera_buf: &etalon::Buffer,
        model_buf: &etalon::Buffer,
        mesh_instance_layout: &etalon::BindGroupLayout,
        width: u32,
        height: u32,
    ) -> Self {
        let tier_budget = AnvilSvtTier::H3.budget();
        let (cols, rows) = tier_budget.atlas_grid();
        let slot_stride_px = DEFAULT_SVT_TILE_SIZE + SVT_TILE_GUTTER * 2;
        let bundle = create_feedback_pipeline(device, camera_buf, model_buf, mesh_instance_layout);
        let (fb_tex, fb_view, fb_depth, fb_ring, fb_ext, fb_bpr) = create_feedback_targets(device, width, height);
        let (srgb_atlas, linear_atlas) = create_dual_physical_atlases(device, cols, rows, slot_stride_px);
        let max_padded = 256 + SVT_TILE_GUTTER * 2;
        Self {
            tier_budget, slot_stride_px,
            feedback_pipeline: bundle.pipeline, feedback_camera_bind: bundle.camera_bind,
            feedback_model_bind: bundle.model_bind, feedback_dyn_buf: bundle.dynamic_uniform_buf,
            feedback_dyn_bind: bundle.dynamic_uniform_bind,
            feedback_color_tex: fb_tex, feedback_color_view: fb_view,
            feedback_depth_view: fb_depth, feedback_ring: fb_ring,
            feedback_extent: fb_ext, feedback_bytes_per_row: fb_bpr,
            srgb_atlas, linear_atlas, compressed_atlases: BTreeMap::new(),
            atlas_sampler: create_atlas_sampler(device),
            page_cache: SvtPhysicalPageCache::new(cols, rows),
            next_vtex_id: 1, sources: BTreeMap::new(), digest_to_id: BTreeMap::new(),
            last_telemetry: SvtStreamTelemetry::default(), last_feedback_requests: Vec::new(),
            tile_scratch: vec![0u8; (max_padded * max_padded * 4) as usize],
            needs_material_rebind: false,
        }
    }

    pub fn has_registered_textures(&self) -> bool {
        !self.sources.is_empty()
    }

    pub(super) fn last_telemetry(&self) -> SvtStreamTelemetry {
        self.last_telemetry
    }

    pub(super) fn last_feedback_requests(&self) -> &[SvtFeedbackRequest] {
        &self.last_feedback_requests
    }

    pub(super) fn take_needs_material_rebind(&mut self) -> bool {
        std::mem::replace(&mut self.needs_material_rebind, false)
    }

    fn atlas_for_reg(&self, reg: &RegisteredSvt) -> &SvtPhysicalAtlasGpu {
        if let Some(key) = reg.native_compressed_key {
            if let Some(atlas) = self.compressed_atlases.get(&key) {
                return atlas;
            }
        }
        match reg.source.spec().color_space {
            Ktx2ColorSpace::Srgb => &self.srgb_atlas,
            Ktx2ColorSpace::Linear | Ktx2ColorSpace::Unknown => &self.linear_atlas,
        }
    }

    pub(crate) fn slot_override_for_digest(
        &self, digest: &[u8; 32],
    ) -> Option<SvtMaterialSlotOverride<'_>> {
        let &vtex_id = self.digest_to_id.get(digest)?;
        let reg = self.sources.get(&vtex_id)?;
        let atlas = self.atlas_for_reg(reg);
        Some(SvtMaterialSlotOverride {
            physical_atlas_view: &atlas.view,
            indirection_view: &reg.indirection_view,
            atlas_sampler: &self.atlas_sampler,
        })
    }

    /// Pass-level `@group(1) @binding(3..=5)` SVT bindings for `digest`, keeping `@group(2)` intact.
    #[allow(dead_code)]
    pub(crate) fn group1_bindings_for_digest<'a>(
        &'a self, digest: &[u8; 32],
    ) -> Option<SvtGroup1Bindings<'a>> {
        let reg = self.sources.get(self.digest_to_id.get(digest)?)?;
        Some(SvtGroup1Bindings {
            indirection_view: &reg.indirection_view,
            physical_atlas_view: &self.atlas_for_reg(reg).view,
            atlas_sampler: &self.atlas_sampler,
        })
    }

    /// Active `@group(1)` SVT bindings, or uniform 1x1 fallback when no SVT source is registered.
    #[allow(dead_code)]
    pub(crate) fn active_group1_bindings<'a>(
        &'a self, defaults: &'a MaterialTextureDefaults,
    ) -> SvtGroup1Bindings<'a> {
        self.sources.values().next().map_or_else(
            || defaults.svt_default_group1_bindings(),
            |reg| SvtGroup1Bindings {
                indirection_view: &reg.indirection_view,
                physical_atlas_view: &self.atlas_for_reg(reg).view,
                atlas_sampler: &self.atlas_sampler,
            },
        )
    }

    fn rebuild_physical_atlases(&mut self, device: &etalon::Device) {
        let (cols, rows) = self.tier_budget.atlas_grid();
        let (srgb, linear) = create_dual_physical_atlases(device, cols, rows, self.slot_stride_px);
        self.srgb_atlas = srgb;
        self.linear_atlas = linear;
        self.compressed_atlases.clear();
        let features = device.features();
        for reg in self.sources.values_mut() {
            reg.tail_seeded = false;
            let spec = reg.source.spec();
            reg.native_compressed_key = reg.source.block_format().and_then(|bf| {
                let gpu_fmt = resolve_native_svt_block_format(features, bf, spec.color_space)?;
                let key = compressed_atlas_key(bf, spec.color_space);
                self.compressed_atlases.entry(key).or_insert_with(|| {
                    create_compressed_physical_atlas(
                        device,
                        cols,
                        rows,
                        self.slot_stride_px,
                        bf,
                        gpu_fmt,
                        "svt-physical-page-atlas-compressed",
                    )
                });
                Some(key)
            });
        }
        self.page_cache = SvtPhysicalPageCache::new(cols, rows);
        self.last_feedback_requests.clear();
        self.needs_material_rebind = true;
    }

    pub fn set_tier(&mut self, device: &etalon::Device, tier: AnvilSvtTier) {
        self.tier_budget = tier.budget();
        self.rebuild_physical_atlases(device);
    }

    pub fn clear(&mut self, device: &etalon::Device) {
        self.sources.clear();
        self.digest_to_id.clear();
        self.compressed_atlases.clear();
        self.next_vtex_id = 1;
        self.last_telemetry = SvtStreamTelemetry::default();
        self.rebuild_physical_atlases(device);
    }

    pub fn resize(&mut self, device: &etalon::Device, width: u32, height: u32) {
        let want = ((width / 4).max(16), (height / 4).max(16));
        if want == self.feedback_extent {
            return;
        }
        let (t, v, d, ring, ext, bpr) = create_feedback_targets(device, width, height);
        self.feedback_color_tex = t;
        self.feedback_color_view = v;
        self.feedback_depth_view = d;
        self.feedback_ring = ring;
        self.feedback_extent = ext;
        self.feedback_bytes_per_row = bpr;
    }

    pub(super) fn register_source(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        source: SvtTextureSource,
    ) -> Result<u16, String> {
        let (digest, spec) = (source.digest(), source.spec());
        let needed_stride = spec.tile_size.saturating_add(SVT_TILE_GUTTER * 2);
        if needed_stride > self.slot_stride_px {
            self.slot_stride_px = needed_stride;
            self.rebuild_physical_atlases(device);
        }
        let vtex_id = if let Some(&existing_id) = self.digest_to_id.get(&digest) {
            self.page_cache.evict_virtual_texture(existing_id);
            existing_id
        } else {
            let id = self.next_vtex_id;
            self.next_vtex_id = self.next_vtex_id.saturating_add(1);
            id
        };
        let (indirection_tex, indirection_view, indirection_max_mip) =
            create_indirection_texture(device, &spec);

        let (cols, rows) = self.tier_budget.atlas_grid();
        let native_compressed_key = source.block_format().and_then(|bf| {
            let gpu_fmt = resolve_native_svt_block_format(device.features(), bf, spec.color_space)?;
            let key = compressed_atlas_key(bf, spec.color_space);
            self.compressed_atlases.entry(key).or_insert_with(|| {
                create_compressed_physical_atlas(
                    device, cols, rows, self.slot_stride_px, bf, gpu_fmt,
                    "svt-physical-page-atlas-compressed",
                )
            });
            Some(key)
        });

        let tail_mip = spec.coarse_tail_mip();
        let tail_addr = SvtTileAddress {
            virtual_tex_id: vtex_id, udim_tile: 0, mip: tail_mip, tile_x: 0, tile_y: 0,
        };
        let mut tail_seeded = false;
        if let Some((slot, _)) = self.page_cache.touch_or_admit(tail_addr, true) {
            let _ = upload_tile_into_selected_atlas(
                queue, &self.srgb_atlas, &self.linear_atlas, &self.compressed_atlases,
                &source, native_compressed_key, slot, tail_mip, 0, 0, &mut self.tile_scratch,
            )?;
            let levels = self.page_cache.page_table.bake_gpu_indirection(vtex_id, &spec);
            upload_indirection_levels(queue, &indirection_tex, &levels);
            tail_seeded = true;
        }
        self.sources.insert(
            vtex_id,
            RegisteredSvt {
                source, indirection_tex, indirection_view, indirection_max_mip,
                native_compressed_key, tail_seeded,
            },
        );
        self.digest_to_id.insert(digest, vtex_id);
        self.needs_material_rebind = true;
        Ok(vtex_id)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn execute_feedback_and_stream(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        viewport_w: u32,
        viewport_h: u32,
        vertex_buf: &etalon::Buffer,
        uv_buf: &etalon::Buffer,
        index_buf: &etalon::Buffer,
        index_format: etalon::IndexFormat,
        instances_bind: &etalon::BindGroup,
        instance_count: u32,
        material_gpu: &super::super::materials::MaterialGpu,
        material_bindings: &[([u8; 32], [f32; 4], [f32; 2])],
    ) -> Result<SvtFramePassSummary, String> {
        self.resize(device, viewport_w, viewport_h);
        let (fb_w, fb_h) = self.feedback_extent;
        let inv_scale =
            (fb_w as f32 / viewport_w.max(1) as f32).min(fb_h as f32 / viewport_h.max(1) as f32);

        let mut requests = self.feedback_ring.poll_and_drain_ready(device)?.unwrap_or_default();
        let mut items: Vec<FeedbackDrawItem> = Vec::with_capacity(material_gpu.draws.len());
        for draw in &material_gpu.draws {
            let Some(&(digest, uv_os, uv_rot)) = material_bindings.get(draw.material_index) else { continue; };
            let Some(&vtex_id) = self.digest_to_id.get(&digest) else { continue; };
            let Some(reg) = self.sources.get(&vtex_id) else { continue; };
            items.push(FeedbackDrawItem {
                uniform: SvtFeedbackUniformGpu::from_spec(
                    &reg.source.spec(), vtex_id, inv_scale, uv_os, [uv_rot[0], uv_rot[1], 0.0, 0.0],
                ),
                first_index: draw.first_index,
                index_count: draw.index_count,
            });
        }
        let mut draws = 0u64;
        if let Some(slot_idx) = self.feedback_ring.acquire_idle_slot() {
            let slot_buf = self.feedback_ring.slot_buffer(slot_idx);
            draws = submit_feedback_render_pass(
                device,
                queue,
                &self.feedback_pipeline,
                &self.feedback_camera_bind,
                &self.feedback_model_bind,
                &self.feedback_dyn_buf,
                &self.feedback_dyn_bind,
                instances_bind,
                instance_count,
                &self.feedback_color_tex,
                &self.feedback_color_view,
                &self.feedback_depth_view,
                slot_buf,
                self.feedback_extent,
                self.feedback_bytes_per_row,
                vertex_buf,
                uv_buf,
                index_buf,
                index_format,
                &items,
            );
            if draws > 0 {
                self.feedback_ring.arm_async_map(slot_idx);
                // Non-blocking poll once so fast native adapters can immediately drain if ready.
                if let Some(fresh) = self.feedback_ring.poll_and_drain_ready(device)? {
                    requests = fresh;
                }
            }
        }
        if draws == 0 && requests.is_empty() {
            return Ok(SvtFramePassSummary {
                draws: 0,
                tier_label: self.tier_budget.tier.label(),
                telemetry: self.last_telemetry,
            });
        }
        if !requests.is_empty() {
            self.last_feedback_requests = requests.clone();
        }

        self.page_cache.begin_frame();
        let mut bytes_streamed = 0u64;
        let mut min_mip_seen = u8::MAX;
        let mut max_mip_seen = 0u8;
        let mut coarse_tail_fallbacks = 0u64;
        let mut dirty_indirection: Vec<u16> = Vec::new();
        let srgb_atlas = &self.srgb_atlas;
        let linear_atlas = &self.linear_atlas;
        let compressed_atlases = &self.compressed_atlases;

        let ids: Vec<u16> = self.sources.keys().copied().collect();
        for vtex_id in ids {
            let Some(reg) = self.sources.get_mut(&vtex_id) else {
                continue;
            };
            let tail_mip = reg.source.spec().coarse_tail_mip();
            let tail_addr = SvtTileAddress {
                virtual_tex_id: vtex_id, udim_tile: 0, mip: tail_mip, tile_x: 0, tile_y: 0,
            };
            if let Some((slot, admitted)) = self.page_cache.touch_or_admit(tail_addr, true) {
                if admitted || !reg.tail_seeded {
                    bytes_streamed += upload_tile_into_selected_atlas(
                        queue, srgb_atlas, linear_atlas, compressed_atlases,
                        &reg.source, reg.native_compressed_key, slot, tail_mip, 0, 0,
                        &mut self.tile_scratch,
                    )?;
                    if !dirty_indirection.contains(&vtex_id) {
                        dirty_indirection.push(vtex_id);
                    }
                    reg.tail_seeded = true;
                }
            }
        }

        for req in &requests {
            let Some(reg) = self.sources.get(&req.virtual_tex_id) else {
                continue;
            };
            let spec = reg.source.spec();
            let min_allowed = self.tier_budget.min_allowed_mip(&spec);
            let clamped_mip = req.requested_mip.max(min_allowed).min(spec.mip_count - 1);
            let mip_delta = clamped_mip.saturating_sub(req.requested_mip);
            let (tiles_x, tiles_y) = spec.tiles_at_mip(clamped_mip);
            let tx = (u32::from(req.tile_x) >> u32::from(mip_delta)).min(tiles_x - 1);
            let ty = (u32::from(req.tile_y) >> u32::from(mip_delta)).min(tiles_y - 1);
            min_mip_seen = min_mip_seen.min(clamped_mip);
            max_mip_seen = max_mip_seen.max(clamped_mip);

            let p_mip = (clamped_mip + 1).min(spec.mip_count - 1);
            let (ptx, pty) = spec.tiles_at_mip(p_mip);
            for (lvl, lx, ly) in [
                (clamped_mip, tx, ty),
                (p_mip, (tx >> 1).min(ptx - 1), (ty >> 1).min(pty - 1)),
            ] {
                let addr = SvtTileAddress {
                    virtual_tex_id: req.virtual_tex_id, udim_tile: 0, mip: lvl,
                    tile_x: lx as u16, tile_y: ly as u16,
                };
                match self.page_cache.touch_or_admit(addr, false) {
                    Some((slot, true)) => {
                        bytes_streamed += upload_tile_into_selected_atlas(
                            queue, srgb_atlas, linear_atlas, compressed_atlases,
                            &reg.source, reg.native_compressed_key, slot, lvl, lx, ly,
                            &mut self.tile_scratch,
                        )?;
                        if !dirty_indirection.contains(&req.virtual_tex_id) {
                            dirty_indirection.push(req.virtual_tex_id);
                        }
                    }
                    Some((_, false)) => {}
                    None => coarse_tail_fallbacks += 1,
                }
            }
        }

        for vtex_id in dirty_indirection {
            if let Some(reg) = self.sources.get(&vtex_id) {
                let levels = self.page_cache.page_table.bake_gpu_indirection(vtex_id, &reg.source.spec());
                upload_indirection_levels(queue, &reg.indirection_tex, &levels);
            }
        }

        for (mat_idx, &(digest, _, _)) in material_bindings.iter().enumerate() {
            if let Some(reg) = self.digest_to_id.get(&digest).and_then(|id| self.sources.get(id)) {
                let spec = reg.source.spec();
                write_material_svt_uniforms(
                    queue, material_gpu, mat_idx, &spec, self.atlas_for_reg(reg),
                    self.tier_budget.min_allowed_mip(&spec), reg.indirection_max_mip,
                );
            }
        }

        let total_virtual_tiles: u64 = self
            .sources
            .values()
            .map(|r| r.source.spec().total_virtual_tiles())
            .sum();
        let telemetry = SvtStreamTelemetry {
            svt_requested_tiles: requests.len() as u64,
            svt_resident_tiles: self.page_cache.resident_count() as u64,
            svt_total_virtual_tiles: total_virtual_tiles,
            svt_bytes_streamed: bytes_streamed,
            svt_tier_max_dim: self.tier_budget.max_virtual_dim,
            svt_atlas_capacity_slots: self.page_cache.capacity() as u64,
            svt_min_mip: if min_mip_seen == u8::MAX {
                0
            } else {
                min_mip_seen
            },
            svt_max_mip: max_mip_seen,
            svt_evictions: self.page_cache.total_evictions,
            svt_coarse_tail_fallbacks: coarse_tail_fallbacks,
        };
        self.last_telemetry = telemetry;
        Ok(SvtFramePassSummary {
            draws,
            tier_label: self.tier_budget.tier.label(),
            telemetry,
        })
    }
}
