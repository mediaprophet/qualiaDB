// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Resident GPU pipeline, attachment, and uniform resource initialization.

#[path = "init_helpers.rs"]
mod init_helpers;

use super::super::*;
use super::init_pipelines::{
    create_mesh_vertex_buffers, create_picking_and_staging, create_sdr_mesh_pipeline,
    create_shadow_pipeline_layout,
};
use super::init_resources::{create_core_resources, IDENTITY_MAT4};
use crate::gpu_context::global_vram_ledger;
use crate::render::telemetry::ParticleInstance;
use init_helpers::{build_hdr_pipeline_set, create_shadow_pipelines, init_aborted, wasm_yield_init};
use std::sync::Arc;

impl PortalGpu {
    /// Builds from `device`.
    pub(super) async fn from_device(
        device: Arc<etalon::Device>,
        queue: Arc<etalon::Queue>,
        width: u32,
        height: u32,
        format: etalon::TextureFormat,
        surface: Option<etalon::Surface<'static>>,
        config: Option<etalon::SurfaceConfiguration>,
        particle_cap: usize,
    ) -> Result<Self, String> {
        let is_wasm_emulated_gl = cfg!(target_arch = "wasm32")
            && device.limits().max_storage_buffer_binding_size == 0;
        let particle_bytes_per_instance = std::mem::size_of::<ParticleInstance>() as u64;
        let particle_device_limit = super::effective_readonly_storage_binding_size(&device)
            .min(device.limits().max_buffer_size);
        let device_particle_cap =
            usize::try_from(particle_device_limit / particle_bytes_per_instance)
                .unwrap_or(usize::MAX);
        if device_particle_cap == 0 {
            return Err("device cannot bind even one ambient particle instance".into());
        }
        let mut particle_count = particle_cap
            .clamp(256, MAX_AMBIENT_INSTANCES)
            .min(device_particle_cap);
        let mut config = config;
        let max_tex_dim = device.limits().max_texture_dimension_2d.max(1);
        let (clamped_w, clamped_h) = clamp_extent_preserving_aspect(width, height, max_tex_dim);
        let (width, height, frame_target_reservation, readback_staging_reservation) =
            reserve_view_resources(clamped_w, clamped_h, surface.is_none())?;
        if let (Some(surf), Some(cfg)) = (surface.as_ref(), config.as_mut()) {
            if (cfg.width, cfg.height) != (width, height) {
                cfg.width = width;
                cfg.height = height;
                surf.configure(&device, cfg);
            }
        }
        let fixed_buffer_bytes = portal_fixed_buffer_bytes()
            .ok_or_else(|| "portal fixed-buffer size overflow".to_string())?;
        let fixed_buffer_reservation = global_vram_ledger()
            .try_reserve_graphics(
                crate::gpu_context::VramResourceClass::FrameTarget,
                fixed_buffer_bytes,
            )
            .map_err(|e| format!("portal fixed-buffer admission failed: {e}"))?;

        let particle_reservation = loop {
            let bytes = (particle_count as u64)
                .checked_mul(std::mem::size_of::<ParticleInstance>() as u64)
                .ok_or_else(|| "particle field byte size overflow".to_string())?;
            match global_vram_ledger()
                .try_reserve_graphics(crate::gpu_context::VramResourceClass::FieldResidency, bytes)
            {
                Ok(reservation) => break reservation,
                Err(_) if particle_count > 1 => particle_count = particle_count.div_ceil(2),
                Err(error) => return Err(format!("particle field admission failed: {error}")),
            }
        };

        let error_scope = device.push_error_scope(etalon::ErrorFilter::Validation);
        let scene_depth = scene_depth::SceneDepthOwner::new(&device, width, height);
        let hdr_supported = !is_wasm_emulated_gl && probe_hdr_format(&device);
        let temporal_scene_format = if hdr_supported { HDR_FORMAT } else { format };
        let temporal_resolve = if is_wasm_emulated_gl {
            None
        } else {
            temporal_resolve_gpu::TemporalResolveGpu::try_new(
                &device, width, height, temporal_scene_format, format,
            )
        };
        let temporal_producers = temporal_resolve.as_ref().and_then(|_| {
            temporal_producers_gpu::TemporalProducersGpu::try_new(
                &device, scene_depth.view(), width, height,
            )
        });
        let shadow_target = shadows::ShadowTarget::try_new(&device);
        let local_shadow_atlas_target = shadows::LocalShadowAtlasTarget::try_new(&device);
        let (shadow_fallback_array_texture, shadow_fallback_array_view, shadow_fallback_d2_view) =
            shadows::create_fallback_csm_array_texture(&device);
        let (picking_texture, picking_view) = create_picking_texture(&device, width, height);
        let offscreen_texture = surface
            .is_none()
            .then(|| create_offscreen_texture(&device, format, width, height));
        let offscreen_view = offscreen_texture
            .as_ref()
            .map(|t| t.create_view(&etalon::TextureViewDescriptor::default()));
        let uniform_belt = uniform_belt::UniformBelt::new(&device, queue.clone(), 512, 16)?;
        let readback_bytes_per_row = checked_padded_bytes_per_row(width)
            .ok_or_else(|| format!("readback row pitch overflow for width {width}"))?;
        let readback_buf = surface
            .is_none()
            .then(|| create_readback_buffer(&device, readback_bytes_per_row, height));

        let core = create_core_resources(
            &device, &queue, width, height, format, particle_count,
            is_wasm_emulated_gl, shadow_target.as_ref(),
        )?;
        wasm_yield_init().await;
        if init_aborted() {
            let _ = error_scope.pop().await;
            return Err("aborted".into());
        }

        let (ao_view, ao_packed_surface_view) = core
            .ao_targets
            .as_ref()
            .map(|targets| (targets.ao_view(), targets.normal_view()))
            .unwrap_or((core.material_texture_defaults.view(3), core.material_texture_defaults.view(1)));
        let csm_array_view = shadow_target.as_ref().map(|t| &t.array_view).unwrap_or(&shadow_fallback_array_view);
        let local_shadow_atlas_view = local_shadow_atlas_target.as_ref().map(|t| &t.view).unwrap_or(&shadow_fallback_d2_view);
        let mesh_frame_bind = create_mesh_frame_bind(
            &device, &core.mesh_frame_layout, &core.camera_buf, &core.observer_buf,
            csm_array_view, local_shadow_atlas_view, &core.shadow_sampler, &core.shadow_uniform_buf,
            &core.local_shadow_atlas_uniform_buf, ao_view, ao_packed_surface_view, &core.ao_uniform_buf,
            &core.atmosphere_uniform_buf, &core.ibl_cubemap, &core.ibl_cubemap.brdf_lut_view,
            &core.cluster_lights, core.gi_ddgi.volume_buffer(),
            (!is_wasm_emulated_gl).then_some(&core.default_wind_grid_buf),
        );
        let active_mesh_material_layout = core.webgl2_material_layout.as_ref().unwrap_or(&core.mesh_material_layout);
        let mesh_pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-mesh-pipeline-layout"),
            bind_group_layouts: &[
                Some(&core.mesh_frame_layout),
                Some(&core.mesh_model_layout),
                Some(active_mesh_material_layout),
                Some(&core.mesh_instance_layout),
            ],
            immediate_size: 0,
        });
        let water = water::WaterGpu::new(
            &device, &core.mesh_frame_layout, &core.mesh_model_layout,
            format, hdr_supported, !is_wasm_emulated_gl,
        );
        wasm_yield_init().await;
        if init_aborted() {
            let _ = error_scope.pop().await;
            return Err("aborted".into());
        }

        let shadow_pipeline_layout = create_shadow_pipeline_layout(
            &device, "portal-sun-shadow-pipeline-layout", &core.shadow_matrix_layout,
            &core.mesh_model_layout, &core.mesh_material_layout, &core.mesh_instance_layout,
        );
        let local_shadow_pipeline_layout = create_shadow_pipeline_layout(
            &device, "portal-local-shadow-pipeline-layout", &core.local_shadow_matrix_layout,
            &core.mesh_model_layout, &core.mesh_material_layout, &core.mesh_instance_layout,
        );
        let (shadow_vertex_buffers, mesh_vertex_buffers) = create_mesh_vertex_buffers();
        let (shadow_pipelines, local_shadow_pipeline) = match create_shadow_pipelines(
            &device, &shadow_pipeline_layout, &local_shadow_pipeline_layout,
            &core.shadow_shader, &shadow_vertex_buffers, is_wasm_emulated_gl,
        ).await {
            Ok(p) => p,
            Err(e) => {
                let _ = error_scope.pop().await;
                return Err(e);
            }
        };
        wasm_yield_init().await;
        if init_aborted() {
            let _ = error_scope.pop().await;
            return Err("aborted".into());
        }

        let mesh_vb_vec: Vec<etalon::VertexBufferLayout<'static>> =
            mesh_vertex_buffers.iter().filter_map(|v| v.clone()).collect();
        let mesh_pipeline = create_sdr_mesh_pipeline(
            &device, &core.mesh_shader, &mesh_pipeline_layout, format,
            &core.depth_state, &mesh_vertex_buffers, &mesh_vb_vec, false, is_wasm_emulated_gl,
        );
        wasm_yield_init().await;
        if init_aborted() {
            let _ = error_scope.pop().await;
            return Err("aborted".into());
        }
        let mut transparent_depth_state = core.depth_state.clone();
        transparent_depth_state.depth_write_enabled = Some(false);
        transparent_depth_state.depth_compare = Some(etalon::CompareFunction::LessEqual);
        let mesh_pipeline_blend = create_sdr_mesh_pipeline(
            &device, &core.mesh_shader, &mesh_pipeline_layout, format,
            &transparent_depth_state, &mesh_vertex_buffers, &mesh_vb_vec, true, is_wasm_emulated_gl,
        );
        wasm_yield_init().await;
        if init_aborted() {
            let _ = error_scope.pop().await;
            return Err("aborted".into());
        }

        let (picking_pipeline, mesh_picking_pipeline, pick_staging_buf, pick_staging_reservation) =
            create_picking_and_staging(
                &device, &core.projector_pipeline_layout, &core.projector_shader,
                &mesh_pipeline_layout, &core.mesh_shader, &mesh_vertex_buffers, &core.depth_state,
            )?;
        let hdr_pipeline_wanted = hdr_supported;
        let bloom_wanted = portal_bloom_enabled() && hdr_pipeline_wanted;
        wasm_yield_init().await;
        if init_aborted() {
            let _ = error_scope.pop().await;
            return Err("aborted".into());
        }
        let (
            ambient_pipeline_hdr, projector_pipeline_hdr, sky_pipeline_hdr,
            mesh_pipeline_hdr, mesh_pipeline_hdr_blend, bloom,
        ) = match build_hdr_pipeline_set(
            &device, &core, &mesh_pipeline_layout, &mesh_vb_vec,
            &transparent_depth_state, width, height, format,
            hdr_pipeline_wanted, bloom_wanted,
        ).await {
            Ok(set) => set,
            Err(e) => {
                let _ = error_scope.pop().await;
                return Err(e);
            }
        };
        let hdr_scene = ambient_pipeline_hdr.is_some()
            && projector_pipeline_hdr.is_some()
            && sky_pipeline_hdr.is_some()
            && mesh_pipeline_hdr.is_some();
        let output_chain = bloom.is_none().then(|| {
            output_pass::OutputChain::try_new(
                &device, width, height, if hdr_scene { HDR_FORMAT } else { format }, format,
                crate::render::output::DEFAULT_HDR_EXPOSURE_EV, hdr_scene,
                crate::render::output::DEFAULT_WHITE_BALANCE_GAINS,
            )
        }).flatten();
        let emf_state = emf_pipeline::EmfState::new(&device, format)?;
        let identity_instance = crate::render::instance_culling::GpuInstanceRecord::new(IDENTITY_MAT4, 0);
        let mut mesh_instance_source = Vec::with_capacity(crate::render::instance_culling::MAX_GPU_MESH_INSTANCES);
        mesh_instance_source.push(identity_instance);
        let visible_instance_indices = vec![0; crate::render::instance_culling::MAX_GPU_MESH_INSTANCES];
        let visible_instance_scratch = vec![identity_instance; crate::render::instance_culling::MAX_GPU_MESH_INSTANCES];
        let pass_timings = gpu_timing::PassTimings::new(&device, &queue);
        wasm_yield_init().await;
        if init_aborted() {
            let _ = error_scope.pop().await;
            return Err("aborted".into());
        }
        let sota16 = super::sota16_bundle::Sota16PassesGpu::new(
            &device, &queue, width, height, format, hdr_supported.then_some(HDR_FORMAT),
        );
        if let Some(err) = error_scope.pop().await {
            return Err(format!("renderer pipeline/shader creation failed: {err}"));
        }
        Ok(Self {
            pass_timings, device, queue, device_lost: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            surface, config, offscreen_texture, offscreen_view, readback_buf, readback_bytes_per_row,
            _readback_staging_reservation: readback_staging_reservation, color_format: format, scene_depth,
            temporal_resolve, temporal_producers, temporal_reset_pending: true,
            previous_camera_view_projection: None, picking_texture, picking_view,
            _frame_target_reservation: frame_target_reservation, _fixed_buffer_reservation: fixed_buffer_reservation,
            picking_pipeline, mesh_picking_pipeline,
            pick_readback: etalon_render::picking_readback::PickingReadback::new(
                pick_staging_buf, pick_staging_reservation, crate::render::instance_culling::MAX_GPU_MESH_INSTANCES,
            ),
            pick_semantic_result: None, pick_group_metadata: Vec::new(), pick_group_iris: Default::default(),
            ambient_pipeline: core.ambient_pipeline, projector_pipeline: core.projector_pipeline,
            sky_pipeline: core.sky_pipeline, ambient_pipeline_hdr, projector_pipeline_hdr, sky_pipeline_hdr,
            mesh_pipeline, mesh_pipeline_blend, mesh_pipeline_hdr, mesh_pipeline_hdr_blend,
            mesh_material_layout: core.mesh_material_layout,
            webgl2_material_layout: core.webgl2_material_layout,
            webgl2_rgba8_cache: Default::default(),
            mesh_texture_layout: core.mesh_texture_layout,
            mesh_frame_layout: core.mesh_frame_layout, mesh_frame_bind,
            ao_prepass_camera_layout: core.ao_prepass_camera_layout, ao_prepass_camera_bind: core.ao_prepass_camera_bind,
            shadow_target, _shadow_fallback_array_texture: shadow_fallback_array_texture,
            shadow_fallback_array_view, shadow_fallback_d2_view, shadow_enabled: true, shadow_map_dirty: true,
            shadow_uniform_buf: core.shadow_uniform_buf, shadow_uniform_bind: core.shadow_uniform_bind,
            shadow_sampler: core.shadow_sampler, shadow_uniform_cpu: core.shadow_initial, shadow_pipelines,
            local_shadow_atlas_target, local_shadow_atlas_uniform_buf: core.local_shadow_atlas_uniform_buf,
            local_shadow_atlas_uniform_cpu: core.local_shadow_atlas_initial,
            local_shadow_pass_uniform_buf: core.local_shadow_pass_uniform_buf,
            local_shadow_pass_bind: core.local_shadow_pass_bind, local_shadow_pipeline,
            local_shadow_dirty: true, local_shadow_mesh_generation: 0,
            mesh_model_layout: core.mesh_model_layout, mesh_instance_layout: core.mesh_instance_layout,
            mesh_instances: core.mesh_instances, visible_mesh_instances: core.visible_mesh_instances,
            mesh_instance_source,
            mesh_instance_groups: Vec::with_capacity(super::super::instance_groups::MAX_INSTANCE_GROUPS),
            visible_instance_indices, visible_instance_scratch, last_visibility_key: None,
            ao_targets: core.ao_targets, ao_uniform_buf: core.ao_uniform_buf,
            atmosphere_uniform_buf: core.atmosphere_uniform_buf, ao_enabled: true, ao_radius: 0.45,
            ao_strength: 0.55, ao_bias: 0.025, ao_sample_count: 8, ao_frame_index: 0,
            ao_prev_view_projection: None, ao_history_valid: false, ao_mesh_generation: 0,
            material_texture_defaults: core.material_texture_defaults, mip_generator: core.mip_generator,
            resident_textures: Default::default(), mesh: None, mesh_generation: 0,
            source_motion: Default::default(), water, terrain: None, indirect_slab: None, biome_grass: None,
            model_buf: core.model_buf, mesh_model_bind: core.mesh_model_bind, skinning: core.skinning,
            svt: None, svt_tier: etalon_render::texture_codec::AnvilSvtTier::H3, slab_hzb_occluders: None,
            gi_ssr_enabled: true, gi_multi_display_seam_safe: false,
            meshlet_error_threshold_px: etalon_render::meshlet_error_threshold_px_for_tier(3),
            pending_cohort_forcing: None, pending_cohort_phase_lag: None, artefact_joint: None,
            artefact_t0: None, mesh_base_aabb: None, artefact_world: None, last_admitted: Motor::identity(),
            last_refused: false, bloom, output_chain, bloom_policy_snapshot: portal_bloom_enabled(),
            hdr_exposure_ev: crate::render::output::DEFAULT_HDR_EXPOSURE_EV,
            white_balance_gains: crate::render::output::DEFAULT_WHITE_BALANCE_GAINS,
            ambient_bind_group_layout: core.ambient_bind_group_layout,
            ambient_bind_group: core.ambient_bind_group, projector_tensor_layout: core.projector_tensor_layout,
            projector_camera_layout: core.projector_camera_layout,
            projector_camera_bind: core.projector_camera_bind, projector_tensor_bind: None, holographic: None,
            uniform_buf: core.uniform_buf, telemetry_buf: core.telemetry_buf, camera_buf: core.camera_buf,
            observer_buf: core.observer_buf, camera: core.camera, camera_ext: core.camera_ext,
            anim_shadow_tick_counter: 0, base_organ_index_end: 0, ground_cutaway_opacity: 1.0,
            observer: core.observer, particle_buf: core.particle_buf,
            _particle_reservation: particle_reservation, tensor_raw_buf: None, _tensor_field_reservation: None,
            tensor_node_count: 0, tensor_projection_enabled: true, particle_count: particle_count as u32,
            ambient_enabled: false, compute: compute::ComputeState::new(), emf: emf_state, uniform_belt,
            width, height, clear_color: [0.03, 0.05, 0.08, 1.0], sky_enabled: false,
            ibl_cubemap: core.ibl_cubemap, ibl_last_params: None, cluster_lights: core.cluster_lights,
            scene_lights: Vec::new(), cluster_lights_dirty: false, gi_ddgi: core.gi_ddgi,
            gi_reflections: None, thermal_emf: None, cohort_deform: None, meshlet_dag: None,
            default_wind_grid_buf: core.default_wind_grid_buf,
            mesh_frame_has_wind_grid: !is_wasm_emulated_gl,
            msaa_foliage_overlay: None,
            sota16,
            atmosphere_preset: core.atmosphere_profile,
            fallback_counters: super::super::RenderFallbackCounters::default(),
            last_pass_trace: super::super::RenderPassTrace::default(),
            aov_output_mode: super::super::AovOutputMode::Beauty,
        })
    }
}
