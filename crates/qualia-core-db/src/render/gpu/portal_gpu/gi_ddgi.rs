//! Real 3D Dynamic Diffuse Global Illumination (DDGI) + GPU SAH Scene Triangle BVH runtime
//! for `PortalGpu` (`WP-SOTA-15`).
//!
//! Packs octahedral irradiance (`8x8 + 1px`), Chebyshev visibility (`16x16 + 1px`), and the
//! `128x128` GGX split-sum BRDF LUT (Band 2) into a single ping-pong `Rgba16Float` 2D atlas
//! bound on `@group(0) @binding(12)` so `mesh.wgsl` stays strictly within `14/14` WebGL2 TUs.

use super::super::{motor_to_mat4_col, MeshGpu, PortalGpu};
use super::gi_ddgi_atlas::{
    clear_ddgi_atlas_bands01, create_ddgi_atlas, extract_mesh_bvh_tris, upload_brdf_lut_band2,
};
use super::gi_ddgi_pipelines::{
    build_blend_pipelines, build_ddgi_warmup_uniforms, build_trace_pipeline, create_ddgi_blend_bg,
    create_ddgi_trace_bg, DDGI_WARMUP_ITERS,
};
use bytemuck::Zeroable;
use etalon::util::DeviceExt;
use etalon_render::lighting::{
    build_scene_bvh, DdgiGridConfig, DdgiTraceParamsGpu, DdgiVolumeUniform, GiQualityTier,
    SceneBvhNodeGpu, SceneBvhTriGpu, DDGI_RAYS_PER_PROBE,
};

const WARMUP_ITERATIONS: usize = DDGI_WARMUP_ITERS;

/// Per-frame DDGI pass telemetry recorded into `RenderPassTrace`.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::render::gpu) struct DdgiPassSummary {
    pub trace_dispatches: u64,
    pub blend_dispatches: u64,
    pub probe_count: u32,
    pub bvh_triangles: u32,
    pub bvh_nodes: u32,
}

/// GPU owner for the 3D DDGI probe volume and flat SAH Scene Triangle BVH.
pub(in crate::render::gpu) struct DdgiRuntimeGpu {
    compute_supported: bool,
    tier: GiQualityTier,
    cfg: DdgiGridConfig,
    atlas_a: etalon::Texture,
    atlas_a_view: etalon::TextureView,
    atlas_b: etalon::Texture,
    atlas_b_view: etalon::TextureView,
    atlas_parity: usize,
    ddgi_volume_buf: etalon::Buffer,
    trace_params_buf: etalon::Buffer,
    warmup_vol_staging: etalon::Buffer,
    warmup_trace_staging: etalon::Buffer,
    bvh_nodes_buf: etalon::Buffer,
    bvh_tris_buf: etalon::Buffer,
    bvh_tris_cpu: Vec<SceneBvhTriGpu>,
    bvh_node_count: u32,
    bvh_tri_count: u32,
    bvh_generation: u64,
    bvh_dirty: bool,
    scene_min: [f32; 3],
    scene_max: [f32; 3],
    ray_results_buf: etalon::Buffer,
    trace_layout: Option<etalon::BindGroupLayout>,
    trace_pipeline: Option<etalon::ComputePipeline>,
    blend_layout: Option<etalon::BindGroupLayout>,
    blend_irr_pipeline: Option<etalon::ComputePipeline>,
    blend_vis_pipeline: Option<etalon::ComputePipeline>,
    frame_index: u32,
    probes_frozen: bool,
}

impl DdgiRuntimeGpu {
    pub(in crate::render::gpu) fn new(device: &etalon::Device, queue: &etalon::Queue) -> Self {
        let compute_supported = device.limits().max_compute_workgroups_per_dimension > 0;
        let cfg = DdgiGridConfig::default();
        let (atlas_a, atlas_a_view) =
            create_ddgi_atlas(device, &cfg, compute_supported, "portal-ddgi-atlas-a");
        let (atlas_b, atlas_b_view) =
            create_ddgi_atlas(device, &cfg, compute_supported, "portal-ddgi-atlas-b");
        clear_ddgi_atlas_bands01(queue, &cfg, &atlas_a);
        clear_ddgi_atlas_bands01(queue, &cfg, &atlas_b);
        upload_brdf_lut_band2(queue, &cfg, &atlas_a);
        upload_brdf_lut_band2(queue, &cfg, &atlas_b);

        let ddgi_volume_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-ddgi-volume-uniform"),
            contents: bytemuck::bytes_of(&DdgiVolumeUniform::disabled(cfg)),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let trace_params_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-ddgi-trace-params"),
            contents: bytemuck::bytes_of(&DdgiTraceParamsGpu::zeroed()),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let warmup_vol_staging = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-ddgi-warmup-vol-staging"),
            size: (std::mem::size_of::<DdgiVolumeUniform>() * WARMUP_ITERATIONS) as u64,
            usage: etalon::BufferUsages::COPY_SRC | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let warmup_trace_staging = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-ddgi-warmup-trace-staging"),
            size: (std::mem::size_of::<DdgiTraceParamsGpu>() * WARMUP_ITERATIONS) as u64,
            usage: etalon::BufferUsages::COPY_SRC | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let storage_or_copy = if compute_supported {
            etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST
        } else {
            etalon::BufferUsages::COPY_DST
        };
        let bvh_nodes_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-gi-bvh-nodes"),
            contents: bytemuck::bytes_of(&SceneBvhNodeGpu::zeroed()),
            usage: storage_or_copy,
        });
        let bvh_tris_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-gi-bvh-tris"),
            contents: bytemuck::bytes_of(&SceneBvhTriGpu::zeroed()),
            usage: storage_or_copy,
        });
        let ray_bytes = (cfg.total_probes() as u64) * (DDGI_RAYS_PER_PROBE as u64) * 16;
        let ray_results_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-ddgi-ray-results"),
            size: ray_bytes.max(64),
            usage: if compute_supported {
                etalon::BufferUsages::STORAGE
            } else {
                etalon::BufferUsages::COPY_DST
            },
            mapped_at_creation: false,
        });
        let (trace_layout, trace_pipeline, blend_layout, blend_irr_pipeline, blend_vis_pipeline) =
            if compute_supported {
                let (tl, tp) = build_trace_pipeline(device);
                let (bl, bip, bvp) = build_blend_pipelines(device);
                (Some(tl), Some(tp), Some(bl), Some(bip), Some(bvp))
            } else {
                (None, None, None, None, None)
            };

        Self {
            compute_supported,
            tier: GiQualityTier::H0H1IblOnly,
            cfg,
            atlas_a,
            atlas_a_view,
            atlas_b,
            atlas_b_view,
            atlas_parity: 0,
            ddgi_volume_buf,
            trace_params_buf,
            warmup_vol_staging,
            warmup_trace_staging,
            bvh_nodes_buf,
            bvh_tris_buf,
            bvh_tris_cpu: Vec::new(),
            bvh_node_count: 0,
            bvh_tri_count: 0,
            bvh_generation: 0,
            bvh_dirty: true,
            scene_min: [-2.0, -2.0, -2.0],
            scene_max: [2.0, 2.0, 2.0],
            ray_results_buf,
            trace_layout,
            trace_pipeline,
            blend_layout,
            blend_irr_pipeline,
            blend_vis_pipeline,
            frame_index: 0,
            probes_frozen: false,
        }
    }

    pub(in crate::render::gpu) fn tier(&self) -> GiQualityTier {
        self.tier
    }

    pub(in crate::render::gpu) fn set_tier(&mut self, queue: &etalon::Queue, tier: GiQualityTier) {
        if self.tier != tier {
            self.tier = tier;
            self.frame_index = 0;
            clear_ddgi_atlas_bands01(queue, &self.cfg, &self.atlas_a);
            clear_ddgi_atlas_bands01(queue, &self.cfg, &self.atlas_b);
            if !tier.uses_ddgi() {
                let off = DdgiVolumeUniform::disabled(self.cfg);
                queue.write_buffer(&self.ddgi_volume_buf, 0, bytemuck::bytes_of(&off));
            }
        }
    }

    pub(in crate::render::gpu) fn mark_bvh_dirty(&mut self) {
        self.bvh_dirty = true;
        self.frame_index = 0;
    }

    pub(in crate::render::gpu) fn volume_buffer(&self) -> &etalon::Buffer {
        &self.ddgi_volume_buf
    }

    pub(in crate::render::gpu) fn bvh_nodes_buffer(&self) -> &etalon::Buffer {
        &self.bvh_nodes_buf
    }

    pub(in crate::render::gpu) fn bvh_tris_buffer(&self) -> &etalon::Buffer {
        &self.bvh_tris_buf
    }

    pub(in crate::render::gpu) fn bvh_tris_cpu(&self) -> &[SceneBvhTriGpu] {
        &self.bvh_tris_cpu
    }

    pub(in crate::render::gpu) fn bvh_generation(&self) -> u64 {
        self.bvh_generation
    }

    pub(in crate::render::gpu) fn bvh_counts(&self) -> (u32, u32) {
        (self.bvh_node_count, self.bvh_tri_count)
    }

    pub(in crate::render::gpu) fn is_ddgi_active(&self) -> bool {
        self.compute_supported && self.tier.uses_ddgi() && self.bvh_tri_count > 0
    }

    /// Returns the packed DDGI+BRDF atlas view when DDGI is active, otherwise the standalone BRDF LUT.
    pub(in crate::render::gpu) fn active_brdf_or_ddgi_view<'a>(
        &'a self,
        ibl_brdf_lut_view: &'a etalon::TextureView,
    ) -> &'a etalon::TextureView {
        if self.is_ddgi_active() {
            if self.atlas_parity == 0 {
                &self.atlas_a_view
            } else {
                &self.atlas_b_view
            }
        } else {
            ibl_brdf_lut_view
        }
    }

    pub(in crate::render::gpu) fn ensure_bvh_updated(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        mesh: Option<&MeshGpu>,
        model_matrix: [[f32; 4]; 4],
        instances: &[crate::render::instance_culling::GpuInstanceRecord],
    ) {
        if !self.bvh_dirty {
            return;
        }
        self.bvh_dirty = false;
        clear_ddgi_atlas_bands01(queue, &self.cfg, &self.atlas_a);
        clear_ddgi_atlas_bands01(queue, &self.cfg, &self.atlas_b);
        let Some(mesh) = mesh else {
            self.bvh_node_count = 0;
            self.bvh_tri_count = 0;
            self.bvh_tris_cpu.clear();
            return;
        };
        let tris = extract_mesh_bvh_tris(mesh, model_matrix, instances);
        if tris.is_empty() {
            self.bvh_node_count = 0;
            self.bvh_tri_count = 0;
            self.bvh_tris_cpu.clear();
            return;
        }
        let bvh = build_scene_bvh(&tris);
        self.bvh_node_count = bvh.nodes.len() as u32;
        self.bvh_tri_count = bvh.tris.len() as u32;
        self.scene_min = bvh.scene_min;
        self.scene_max = bvh.scene_max;
        self.bvh_generation = self.bvh_generation.wrapping_add(1);
        self.bvh_nodes_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-gi-bvh-nodes"),
            contents: bytemuck::cast_slice(&bvh.nodes),
            usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
        });
        self.bvh_tris_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-gi-bvh-tris"),
            contents: bytemuck::cast_slice(&bvh.tris),
            usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
        });
        self.bvh_tris_cpu = bvh.tris;
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::render::gpu) fn record_ddgi_pass(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        ibl_irradiance_view: &etalon::TextureView,
        ibl_sampler: &etalon::Sampler,
        scene_lights_buf: &etalon::Buffer,
        scene_light_count: u32,
        sun_dir: [f32; 3],
        sun_intensity: f32,
        ambient_intensity: f32,
        sky_enabled: bool,
    ) -> Option<DdgiPassSummary> {
        if !self.is_ddgi_active() {
            return None;
        }
        if self.probes_frozen && self.frame_index > 0 {
            return Some(DdgiPassSummary {
                trace_dispatches: 0,
                blend_dispatches: 0,
                probe_count: self.cfg.total_probes(),
                bvh_triangles: self.bvh_tri_count,
                bvh_nodes: self.bvh_node_count,
            });
        }
        let (Some(tl), Some(tp), Some(bl), Some(bip), Some(bvp)) = (
            self.trace_layout.as_ref(),
            self.trace_pipeline.as_ref(),
            self.blend_layout.as_ref(),
            self.blend_irr_pipeline.as_ref(),
            self.blend_vis_pipeline.as_ref(),
        ) else {
            return None;
        };

        let (iters, vol_staged, trace_staged) = build_ddgi_warmup_uniforms(
            self.cfg,
            self.scene_min,
            self.scene_max,
            self.frame_index,
            self.bvh_node_count,
            self.bvh_tri_count,
            sun_dir,
            sun_intensity,
            ambient_intensity,
            sky_enabled,
            scene_light_count,
        );
        queue.write_buffer(
            &self.warmup_vol_staging,
            0,
            bytemuck::cast_slice(&vol_staged[..iters]),
        );
        queue.write_buffer(
            &self.warmup_trace_staging,
            0,
            bytemuck::cast_slice(&trace_staged[..iters]),
        );

        let probes = self.cfg.total_probes();
        let vol_sz = std::mem::size_of::<DdgiVolumeUniform>() as u64;
        let tr_sz = std::mem::size_of::<DdgiTraceParamsGpu>() as u64;
        let mut trace_dispatches = 0u64;
        let mut blend_dispatches = 0u64;

        for step in 0..iters {
            encoder.copy_buffer_to_buffer(
                &self.warmup_vol_staging,
                (step as u64) * vol_sz,
                &self.ddgi_volume_buf,
                0,
                vol_sz,
            );
            encoder.copy_buffer_to_buffer(
                &self.warmup_trace_staging,
                (step as u64) * tr_sz,
                &self.trace_params_buf,
                0,
                tr_sz,
            );
            let (prev_view, out_view) = if self.atlas_parity == 0 {
                (&self.atlas_a_view, &self.atlas_b_view)
            } else {
                (&self.atlas_b_view, &self.atlas_a_view)
            };
            let trace_bg = create_ddgi_trace_bg(
                device,
                tl,
                &self.ddgi_volume_buf,
                &self.trace_params_buf,
                &self.bvh_nodes_buf,
                &self.bvh_tris_buf,
                prev_view,
                ibl_irradiance_view,
                ibl_sampler,
                scene_lights_buf,
                &self.ray_results_buf,
            );
            {
                let mut cp = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                    label: Some("portal-ddgi-trace"),
                    timestamp_writes: None,
                });
                cp.set_pipeline(tp);
                cp.set_bind_group(0, &trace_bg, &[]);
                cp.dispatch_workgroups(probes, 1, 1);
                trace_dispatches += 1;
            }
            let blend_bg = create_ddgi_blend_bg(
                device,
                bl,
                &self.ddgi_volume_buf,
                &self.trace_params_buf,
                &self.ray_results_buf,
                prev_view,
                out_view,
            );
            {
                let mut cp = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                    label: Some("portal-ddgi-blend"),
                    timestamp_writes: None,
                });
                cp.set_pipeline(bip);
                cp.set_bind_group(0, &blend_bg, &[]);
                cp.dispatch_workgroups(probes, 1, 1);
                cp.set_pipeline(bvp);
                cp.set_bind_group(0, &blend_bg, &[]);
                cp.dispatch_workgroups(probes, 1, 1);
                blend_dispatches += 2;
            }
            self.atlas_parity ^= 1;
        }
        self.frame_index = self.frame_index.wrapping_add(iters as u32);
        Some(DdgiPassSummary {
            trace_dispatches,
            blend_dispatches,
            probe_count: probes,
            bvh_triangles: self.bvh_tri_count,
            bvh_nodes: self.bvh_node_count,
        })
    }
}

impl PortalGpu {
    /// Selects the Anvil scalable GI & reflections tier (`H0H1IblOnly`, `H2H3DdgiSsr`,
    /// `H4H5RtSurfelBvh`, or `H4H5HardwareRayQuery`).
    pub fn set_gi_quality_tier(&mut self, tier: GiQualityTier) {
        self.gi_ddgi.set_tier(&self.queue, tier);
        self.gi_reflections.set_tier(tier);
        self.refresh_mesh_frame_bind_for_gi();
    }

    /// Returns the active GI & reflections tier.
    pub fn gi_quality_tier(&self) -> GiQualityTier {
        self.gi_ddgi.tier()
    }

    /// Enables or disables Hi-Z Screen-Space Reflections on `H2`–`H3` tiers.
    pub fn set_ssr_enabled(&mut self, enabled: bool) {
        self.gi_reflections.set_ssr_enabled(enabled);
    }

    /// Enables or disables `H6MultiDisplay` seam-safe mode (automatically disables screen-space SSR
    /// so multi-frustum tiled walls remain `< 1 LSB` seam-free).
    pub fn set_multi_display_seam_safe(&mut self, enabled: bool) {
        self.gi_reflections.set_multi_display_seam_safe(enabled);
    }

    /// Freezes converged DDGI probes across multi-display tile passes of the same frame so every
    /// frustum samples the exact same world-space irradiance snapshot (`WP-SOTA-21/22`).
    pub fn set_ddgi_probes_frozen(&mut self, frozen: bool) {
        self.gi_ddgi.probes_frozen = frozen;
    }

    /// Returns `true` when the active GPU device exposes hardware `EXPERIMENTAL_RAY_QUERY`.
    pub fn hardware_ray_query_supported(&self) -> bool {
        self.gi_reflections.hardware_ray_query_supported()
    }

    /// Returns the number of world-space scene triangles indexed in the GPU GI SAH BVH.
    pub fn gi_bvh_triangle_count(&self) -> usize {
        self.gi_ddgi.bvh_counts().1 as usize
    }

    pub(super) fn record_ddgi_gi_pass(
        &mut self,
        encoder: &mut etalon::CommandEncoder,
    ) -> Option<DdgiPassSummary> {
        let tier = self.gi_ddgi.tier();
        if !tier.uses_ddgi() && !tier.uses_rt_gi() {
            return None;
        }
        let model = motor_to_mat4_col(self.last_admitted);
        self.gi_ddgi.ensure_bvh_updated(
            &self.device,
            &self.queue,
            self.mesh.as_ref(),
            model,
            &self.mesh_instance_source,
        );
        let summary = self.gi_ddgi.record_ddgi_pass(
            &self.device,
            &self.queue,
            encoder,
            &self.ibl_cubemap.irradiance_cubemap_view,
            &self.ibl_cubemap.sampler,
            &self.cluster_lights.scene_lights_buf,
            self.scene_lights.len() as u32,
            self.camera.sun_dir,
            self.camera.sun_intensity,
            self.camera.ambient_intensity,
            self.sky_enabled,
        );
        if summary.is_some() {
            self.refresh_mesh_frame_bind_for_gi();
        }
        summary
    }
}
