//! G-buffer, Hierarchical-Z (HZB) min-depth pyramid, Hi-Z Screen-Space Reflections (`H2`–`H3`),
//! and BVH / hardware `RAY_QUERY` RT Reflections, RT Soft Shadows & RT Surfel GI (`H4`–`H5`)
//! runtime for `PortalGpu` (`WP-SOTA-15`).

use super::super::PortalGpu;
use super::gi_ray_query::HwRayQueryGpu;
use super::gi_reflections_dispatch::{dispatch_rt_bvh_gi, dispatch_ssr_hiz};
use super::gi_reflections_pipelines::{
    build_gbuf_pipeline, build_hzb_pipelines, build_rt_bvh_pipeline, build_ssr_pipeline,
    invert_mat4, GiScreenTargets,
};
use crate::container_10d::OpacityMode;
use bytemuck::Zeroable;
use etalon::util::DeviceExt;
use etalon_render::lighting::{
    GiQualityTier, RtGiUniformGpu, RtSurfelBucketGpu, SsrUniformGpu, RT_SURFEL_BUCKET_COUNT,
};

/// Per-frame reflections & RT GI pass telemetry recorded into `RenderPassTrace`.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::render::gpu) struct GiReflectionsSummary {
    pub gbuf_draws: u64,
    pub hzb_dispatches: u64,
    pub hzb_mips: u32,
    pub ssr_dispatches: u64,
    pub rt_dispatches: u64,
    pub used_hardware_ray_query: bool,
    pub seam_safe_ssr_suppressed: bool,
}

/// GPU owner for opaque G-buffer, HZB pyramid, Hi-Z SSR, and RT Reflections/Soft Shadows/Surfel GI.
pub(in crate::render::gpu) struct GiReflectionsGpu {
    compute_supported: bool,
    hw_ray_query_supported: bool,
    tier: GiQualityTier,
    ssr_enabled: bool,
    multi_display_seam_safe: bool,
    frame_index: u32,
    targets: Option<GiScreenTargets>,
    gbuf_pipeline: Option<etalon::RenderPipeline>,
    hzb_copy_layout: Option<etalon::BindGroupLayout>,
    hzb_copy_pipeline: Option<etalon::ComputePipeline>,
    hzb_down_layout: Option<etalon::BindGroupLayout>,
    hzb_down_pipeline: Option<etalon::ComputePipeline>,
    ssr_layout: Option<etalon::BindGroupLayout>,
    ssr_pipeline: Option<etalon::ComputePipeline>,
    ssr_uniform_buf: etalon::Buffer,
    rt_layout: Option<etalon::BindGroupLayout>,
    rt_pipeline: Option<etalon::ComputePipeline>,
    hw_ray_query: Option<HwRayQueryGpu>,
    rt_uniform_buf: etalon::Buffer,
    surfel_buf: etalon::Buffer,
}

impl GiReflectionsGpu {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::render::gpu) fn new(
        device: &etalon::Device,
        width: u32,
        height: u32,
        mesh_frame_layout: &etalon::BindGroupLayout,
        mesh_model_layout: &etalon::BindGroupLayout,
        mesh_material_layout: &etalon::BindGroupLayout,
        mesh_instance_layout: &etalon::BindGroupLayout,
    ) -> Self {
        let compute_supported = device.limits().max_compute_workgroups_per_dimension > 0;
        let hw_ray_query = if compute_supported {
            HwRayQueryGpu::try_new(device)
        } else {
            None
        };
        let hw_ray_query_supported = hw_ray_query.is_some();
        let ssr_uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-ssr-hiz-uniform"),
            contents: bytemuck::bytes_of(&SsrUniformGpu::zeroed()),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let rt_uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-rt-gi-uniform"),
            contents: bytemuck::bytes_of(&RtGiUniformGpu::zeroed()),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let surfel_bytes =
            ((RT_SURFEL_BUCKET_COUNT as usize) * std::mem::size_of::<RtSurfelBucketGpu>()) as u64;
        let surfel_usage = if compute_supported {
            etalon::BufferUsages::STORAGE
                | etalon::BufferUsages::COPY_DST
                | etalon::BufferUsages::COPY_SRC
        } else {
            etalon::BufferUsages::COPY_DST | etalon::BufferUsages::COPY_SRC
        };
        let surfel_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-rt-surfel-cache"),
            size: surfel_bytes,
            usage: surfel_usage,
            mapped_at_creation: false,
        });

        let (targets, gbuf_pipeline, hzb, ssr, rt) = if compute_supported {
            let tg = GiScreenTargets::new(device, width, height);
            let gp = build_gbuf_pipeline(
                device,
                mesh_frame_layout,
                mesh_model_layout,
                mesh_material_layout,
                mesh_instance_layout,
            );
            (
                Some(tg),
                Some(gp),
                Some(build_hzb_pipelines(device)),
                Some(build_ssr_pipeline(device)),
                Some(build_rt_bvh_pipeline(device)),
            )
        } else {
            (None, None, None, None, None)
        };
        let (hzb_copy_layout, hzb_copy_pipeline, hzb_down_layout, hzb_down_pipeline) = match hzb {
            Some((a, b, c, d)) => (Some(a), Some(b), Some(c), Some(d)),
            None => (None, None, None, None),
        };
        let (ssr_layout, ssr_pipeline) = match ssr {
            Some((a, b)) => (Some(a), Some(b)),
            None => (None, None),
        };
        let (rt_layout, rt_pipeline) = match rt {
            Some((a, b)) => (Some(a), Some(b)),
            None => (None, None),
        };

        Self {
            compute_supported,
            hw_ray_query_supported,
            tier: GiQualityTier::H0H1IblOnly,
            ssr_enabled: true,
            multi_display_seam_safe: false,
            frame_index: 0,
            targets,
            gbuf_pipeline,
            hzb_copy_layout,
            hzb_copy_pipeline,
            hzb_down_layout,
            hzb_down_pipeline,
            ssr_layout,
            ssr_pipeline,
            ssr_uniform_buf,
            rt_layout,
            rt_pipeline,
            hw_ray_query,
            rt_uniform_buf,
            surfel_buf,
        }
    }

    pub(in crate::render::gpu) fn resize(
        &mut self,
        device: &etalon::Device,
        width: u32,
        height: u32,
    ) {
        if self.compute_supported {
            self.targets = Some(GiScreenTargets::new(device, width, height));
        }
    }

    pub(in crate::render::gpu) fn set_tier(&mut self, tier: GiQualityTier) {
        self.tier = tier;
    }

    pub(in crate::render::gpu) fn set_ssr_enabled(&mut self, enabled: bool) {
        self.ssr_enabled = enabled;
    }

    pub(in crate::render::gpu) fn set_multi_display_seam_safe(&mut self, enabled: bool) {
        self.multi_display_seam_safe = enabled;
    }

    pub(in crate::render::gpu) fn is_multi_display_seam_safe(&self) -> bool {
        self.multi_display_seam_safe
    }

    pub(in crate::render::gpu) fn hardware_ray_query_supported(&self) -> bool {
        self.hw_ray_query_supported
    }

    pub(in crate::render::gpu) fn clear_surfel_cache(&self, queue: &etalon::Queue) {
        if self.compute_supported {
            let zeros = vec![
                0u8;
                (RT_SURFEL_BUCKET_COUNT as usize)
                    * std::mem::size_of::<RtSurfelBucketGpu>()
            ];
            queue.write_buffer(&self.surfel_buf, 0, &zeros);
        }
    }
}

impl PortalGpu {
    /// Reads back the GPU RT spatial-hash surfel cache and returns the number of distinct
    /// populated world-space surfel buckets (`tag != 0 && sample_count > 0`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn readback_rt_surfel_occupied_buckets(&self) -> Result<usize, String> {
        super::gi_reflections_dispatch::readback_occupied_surfel_buckets(
            &self.device,
            &self.queue,
            &self.gi_reflections.surfel_buf,
        )
    }
    /// Executes opaque G-buffer, HZB depth pyramid, and Hi-Z SSR (`H2`–`H3`) or BVH/RT GI (`H4`–`H5`)
    /// directly on the HDR scene texture right before bloom/tonemapping.
    pub(super) fn record_gi_reflections_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
    ) -> Option<GiReflectionsSummary> {
        let tier = self.gi_reflections.tier;
        if !self.gi_reflections.compute_supported || (!tier.uses_ssr() && !tier.uses_rt_gi()) {
            return None;
        }
        let run_ssr = tier.uses_ssr()
            && self.gi_reflections.ssr_enabled
            && !self.gi_reflections.multi_display_seam_safe;
        let run_rt = tier.uses_rt_gi() && self.gi_ddgi.bvh_counts().1 > 0;
        let seam_suppressed = tier.uses_ssr()
            && self.gi_reflections.ssr_enabled
            && self.gi_reflections.multi_display_seam_safe;
        if !run_ssr && !run_rt {
            return seam_suppressed.then_some(GiReflectionsSummary {
                seam_safe_ssr_suppressed: true,
                ..Default::default()
            });
        }
        let bloom = self.bloom.as_ref()?;
        let mesh = self.mesh.as_ref()?;
        let targets = self.gi_reflections.targets.as_ref()?;
        if targets.width != self.width || targets.height != self.height {
            return None;
        }

        let mut gbuf_draws = 0u64;
        if let Some(gp) = self.gi_reflections.gbuf_pipeline.as_ref() {
            let mut pass = encoder.begin_render_pass(&etalon::RenderPassDescriptor {
                label: Some("portal-gi-gbuf-pass"),
                color_attachments: &[Some(etalon::RenderPassColorAttachment {
                    view: &targets.gbuf_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: etalon::Operations {
                        load: etalon::LoadOp::Clear(etalon::Color::TRANSPARENT),
                        store: etalon::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(etalon::RenderPassDepthStencilAttachment {
                    view: self.scene_depth.view(),
                    depth_ops: Some(etalon::Operations {
                        load: etalon::LoadOp::Load,
                        store: etalon::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                multiview_mask: None,
                timestamp_writes: None,
            });
            pass.set_pipeline(gp);
            pass.set_bind_group(0, &self.mesh_frame_bind, &[]);
            pass.set_bind_group(1, &self.mesh_model_bind, &[]);
            pass.set_bind_group(3, self.visible_mesh_instances.bind_group(), &[]);
            pass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
            pass.set_vertex_buffer(1, mesh.normal_buf.slice(..));
            pass.set_vertex_buffer(2, mesh.uv_buf.slice(..));
            pass.set_vertex_buffer(3, mesh.skin_morph_buf.slice(..));
            pass.set_index_buffer(mesh.index_buf.slice(..), etalon::IndexFormat::Uint32);
            for draw in &mesh.material_gpu.draws {
                if draw.opacity_mode == OpacityMode::Blend {
                    continue;
                }
                pass.set_bind_group(
                    2,
                    &mesh.material_gpu.material_bind_groups[draw.material_index],
                    &[draw.material_offset],
                );
                for (indices, instances) in super::super::instance_groups::draw_ranges(
                    &self.mesh_instance_groups,
                    draw.first_index,
                    draw.index_count,
                    self.visible_mesh_instances.count(),
                    true,
                ) {
                    pass.draw_indexed(indices, 0, instances);
                    gbuf_draws = gbuf_draws.saturating_add(1);
                }
            }
        }

        let mut hzb_dispatches = 0u64;
        let hzb_mips = targets.hzb_mip_views.len() as u32;
        if let (Some(hcl), Some(hcp), Some(hdl), Some(hdp)) = (
            self.gi_reflections.hzb_copy_layout.as_ref(),
            self.gi_reflections.hzb_copy_pipeline.as_ref(),
            self.gi_reflections.hzb_down_layout.as_ref(),
            self.gi_reflections.hzb_down_pipeline.as_ref(),
        ) {
            let copy_bg = self.device.create_bind_group(&etalon::BindGroupDescriptor {
                label: Some("portal-hzb-copy-bg"),
                layout: hcl,
                entries: &[
                    etalon::BindGroupEntry {
                        binding: 0,
                        resource: etalon::BindingResource::TextureView(self.scene_depth.view()),
                    },
                    etalon::BindGroupEntry {
                        binding: 1,
                        resource: etalon::BindingResource::TextureView(&targets.hzb_mip_views[0]),
                    },
                ],
            });
            {
                let mut cp = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                    label: Some("portal-hzb-copy"),
                    timestamp_writes: None,
                });
                cp.set_pipeline(hcp);
                cp.set_bind_group(0, &copy_bg, &[]);
                cp.dispatch_workgroups(self.width.div_ceil(8), self.height.div_ceil(8), 1);
                hzb_dispatches += 1;
            }
            for mip in 1..targets.hzb_mip_views.len() {
                let mw = (self.width >> mip).max(1);
                let mh = (self.height >> mip).max(1);
                let down_bg = self.device.create_bind_group(&etalon::BindGroupDescriptor {
                    label: Some("portal-hzb-down-bg"),
                    layout: hdl,
                    entries: &[
                        etalon::BindGroupEntry {
                            binding: 1,
                            resource: etalon::BindingResource::TextureView(
                                &targets.hzb_mip_views[mip],
                            ),
                        },
                        etalon::BindGroupEntry {
                            binding: 2,
                            resource: etalon::BindingResource::TextureView(
                                &targets.hzb_mip_views[mip - 1],
                            ),
                        },
                    ],
                });
                let mut cp = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                    label: Some("portal-hzb-downsample"),
                    timestamp_writes: None,
                });
                cp.set_pipeline(hdp);
                cp.set_bind_group(0, &down_bg, &[]);
                cp.dispatch_workgroups(mw.div_ceil(8), mh.div_ceil(8), 1);
                hzb_dispatches += 1;
            }
        }

        let copy_extent = etalon::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        };
        encoder.copy_texture_to_texture(
            bloom.hdr_texture.as_image_copy(),
            targets.scene_copy_tex.as_image_copy(),
            copy_extent,
        );

        let cam_u = self.active_camera_uniform(false);
        let (eye, _fwd, _up, _tgt) =
            crate::render::portal_camera_ext::effective_eye_forward_up_target(
                &self.camera,
                &self.camera_ext,
            );
        let inv_vp = invert_mat4(cam_u.view_projection);
        let mut ssr_dispatches = 0u64;
        let mut rt_dispatches = 0u64;
        let mut used_hardware_ray_query = false;

        if run_ssr {
            if let (Some(sl), Some(sp)) = (
                self.gi_reflections.ssr_layout.as_ref(),
                self.gi_reflections.ssr_pipeline.as_ref(),
            ) {
                let ibl_spec_gain = (self.camera.ambient_intensity.max(0.0) * 2.5
                    + self.camera.sun_intensity.max(0.0) * 0.25)
                    .clamp(0.0, 1.0);
                ssr_dispatches = dispatch_ssr_hiz(
                    &self.device,
                    &self.queue,
                    encoder,
                    sl,
                    sp,
                    &self.gi_reflections.ssr_uniform_buf,
                    targets,
                    &bloom.hdr_texture,
                    &self.ibl_cubemap.specular_cubemap_view,
                    &self.ibl_cubemap.brdf_lut_view,
                    &self.ibl_cubemap.sampler,
                    cam_u.view_projection,
                    inv_vp,
                    eye,
                    ibl_spec_gain,
                    hzb_mips,
                    self.width,
                    self.height,
                );
            }
        } else if run_rt {
            let try_hw = tier == GiQualityTier::H4H5HardwareRayQuery
                && self.gi_reflections.hw_ray_query.is_some();
            if try_hw {
                let bvh_tris = self.gi_ddgi.bvh_tris_cpu();
                let bvh_gen = self.gi_ddgi.bvh_generation();
                if let Some(hw) = self.gi_reflections.hw_ray_query.as_mut() {
                    if hw.sync_accel_structures(&self.device, encoder, bvh_tris, bvh_gen) {
                        rt_dispatches = hw.dispatch(
                            &self.device,
                            &self.queue,
                            encoder,
                            &self.gi_reflections.rt_uniform_buf,
                            &self.gi_reflections.surfel_buf,
                            targets,
                            &bloom.hdr_texture,
                            self.gi_ddgi.bvh_tris_buffer(),
                            &self.ibl_cubemap.specular_cubemap_view,
                            &self.ibl_cubemap.sampler,
                            &self.cluster_lights.scene_lights_buf,
                            self.scene_lights.len() as u32,
                            cam_u.view_projection,
                            inv_vp,
                            eye,
                            self.gi_reflections.frame_index,
                            self.camera.sun_dir,
                            self.camera.sun_intensity,
                            self.camera.ambient_intensity,
                            self.sky_enabled,
                            self.width,
                            self.height,
                        );
                        used_hardware_ray_query = rt_dispatches > 0;
                    }
                }
            }
            if !used_hardware_ray_query {
                if let (Some(rl), Some(rp)) = (
                    self.gi_reflections.rt_layout.as_ref(),
                    self.gi_reflections.rt_pipeline.as_ref(),
                ) {
                    rt_dispatches = dispatch_rt_bvh_gi(
                        &self.device,
                        &self.queue,
                        encoder,
                        rl,
                        rp,
                        &self.gi_reflections.rt_uniform_buf,
                        &self.gi_reflections.surfel_buf,
                        targets,
                        &bloom.hdr_texture,
                        self.gi_ddgi.bvh_nodes_buffer(),
                        self.gi_ddgi.bvh_tris_buffer(),
                        self.gi_ddgi.bvh_counts(),
                        &self.ibl_cubemap.specular_cubemap_view,
                        &self.ibl_cubemap.sampler,
                        &self.cluster_lights.scene_lights_buf,
                        self.scene_lights.len() as u32,
                        cam_u.view_projection,
                        inv_vp,
                        eye,
                        self.gi_reflections.frame_index,
                        self.gi_reflections.multi_display_seam_safe,
                        self.camera.sun_dir,
                        self.camera.sun_intensity,
                        self.camera.ambient_intensity,
                        self.sky_enabled,
                        self.width,
                        self.height,
                    );
                }
            }
        }
        self.gi_reflections.frame_index = self.gi_reflections.frame_index.wrapping_add(1);
        Some(GiReflectionsSummary {
            gbuf_draws,
            hzb_dispatches,
            hzb_mips,
            ssr_dispatches,
            rt_dispatches,
            used_hardware_ray_query,
            seam_safe_ssr_suppressed: seam_suppressed,
        })
    }
}
