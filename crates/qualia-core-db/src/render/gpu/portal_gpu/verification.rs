//! Strict no-fallback telemetry, AOV capture helpers, and live pass-trace accessors for PortalGpu.

use super::super::{
    AovOutputMode, PassTraceEntry, PortalGpu, RenderFallbackCounters, RenderPassTrace,
};
#[cfg(not(target_arch = "wasm32"))]
use crate::render::telemetry::SystemTelemetry;

impl PortalGpu {
    /// Returns the cumulative silent-fallback and error counters observed on this renderer.
    pub fn fallback_counters(&self) -> &RenderFallbackCounters {
        &self.fallback_counters
    }

    /// Resets the cumulative fallback counters to zero.
    pub fn reset_fallback_counters(&mut self) {
        self.fallback_counters.reset();
    }

    /// Records a swallowed GPU error in verification telemetry.
    pub fn record_swallowed_gpu_error(&mut self) {
        self.fallback_counters.record_swallowed_gpu_error();
    }

    /// Records dropped materials in verification telemetry.
    pub fn record_dropped_material(&mut self, count: u64) {
        self.fallback_counters.record_dropped_material(count);
    }

    /// Records strided mesh decimation events in verification telemetry.
    pub fn record_strided_decimation(&mut self, count: u64) {
        self.fallback_counters.record_strided_decimation(count);
    }

    /// Returns the live-graph pass trace recorded by the most recent submitted frame.
    pub fn last_pass_trace(&self) -> &RenderPassTrace {
        &self.last_pass_trace
    }

    /// Returns the active AOV output visualization mode.
    pub fn aov_output_mode(&self) -> AovOutputMode {
        self.aov_output_mode
    }

    /// Selects the active AOV output mode (`Beauty` for production rendering, or diagnostic AOVs).
    pub fn set_aov_output_mode(&mut self, mode: AovOutputMode) {
        self.aov_output_mode = mode;
    }

    /// Renders a single offscreen frame in the requested AOV mode and reads back tightly packed RGBA8 bytes.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn render_aov_rgba8(
        &mut self,
        mode: AovOutputMode,
        time: f32,
        telemetry: &SystemTelemetry,
    ) -> Result<Vec<u8>, String> {
        let previous = self.aov_output_mode;
        self.aov_output_mode = mode;
        let render_result = self.render(time, telemetry);
        self.aov_output_mode = previous;
        render_result?;
        let mut rgba = vec![0u8; self.required_rgba8_bytes()];
        self.read_rgba8_into(&mut rgba)?;
        Ok(rgba)
    }

    pub(super) fn active_tonemap_label(
        use_hdr_scene: bool,
        use_bloom: bool,
        bloom_curve: Option<&'static str>,
        has_output_chain: bool,
        temporal_recorded: bool,
        aov_mode: AovOutputMode,
    ) -> &'static str {
        if aov_mode != AovOutputMode::Beauty {
            return "aov_linear_passthrough";
        }
        if temporal_recorded {
            "temporal_output_v1"
        } else if use_hdr_scene && use_bloom {
            bloom_curve.unwrap_or("agx")
        } else if has_output_chain {
            "agx"
        } else {
            "none_direct_sdr"
        }
    }

    pub(super) fn make_trace_entry(
        pass_name: &str,
        pipeline: &str,
        draws: u64,
        dispatches: u64,
        bound_resources: Vec<String>,
        active_tonemap: &str,
        hdr_active: bool,
        ibl_cubemap_bound: bool,
    ) -> PassTraceEntry {
        PassTraceEntry {
            pass_name: pass_name.to_string(),
            pipeline: pipeline.to_string(),
            draws,
            dispatches,
            bound_resources,
            active_tonemap: active_tonemap.to_string(),
            hdr_active,
            ibl_cubemap_bound,
        }
    }

    pub(super) fn commit_pass_trace(&mut self, counts: FramePassCounts) -> Result<(), String> {
        let strict = super::super::strict_no_fallback_enabled();
        let ibl_cubemap_bound = true;
        let bloom_curve = self
            .bloom
            .as_ref()
            .map(|bloom| bloom.active_tonemap_label());
        let tonemap = Self::active_tonemap_label(
            counts.hdr_active,
            counts.bloom_executed,
            bloom_curve,
            counts.output_chain_executed,
            counts.temporal_recorded,
            counts.aov_mode,
        );
        self.last_pass_trace.begin_frame(
            [self.width, self.height],
            counts.aov_mode,
            counts.hdr_active,
            tonemap,
            ibl_cubemap_bound,
            strict,
            self.fallback_counters.clone(),
        );
        let push = |trace: &mut RenderPassTrace,
                    name: &str,
                    pipeline: &str,
                    draws: u64,
                    dispatches: u64,
                    resources: Vec<String>| {
            trace.record_pass(Self::make_trace_entry(
                name,
                pipeline,
                draws,
                dispatches,
                resources,
                tonemap,
                counts.hdr_active,
                ibl_cubemap_bound,
            ));
        };
        if let Some(svt) = counts.svt_feedback_pass {
            if svt.draws > 0 {
                let t = svt.telemetry;
                push(
                    &mut self.last_pass_trace,
                    "svt_mip_feedback",
                    "svt-mip-feedback-pipeline",
                    svt.draws,
                    0,
                    vec![
                        "svt_feedback_rgba16u".into(),
                        "svt_physical_atlas_guttered".into(),
                        "svt_gpu_indirection_page_table".into(),
                        format!("svt_tier:{}", svt.tier_label),
                        format!("svt_tier_max_dim:{}", t.svt_tier_max_dim),
                        format!("atlas_slots:{}", t.svt_atlas_capacity_slots),
                        format!("requested_tiles:{}", t.svt_requested_tiles),
                        format!(
                            "resident_tiles:{}/{}",
                            t.svt_resident_tiles, t.svt_total_virtual_tiles
                        ),
                        format!("bytes_streamed:{}", t.svt_bytes_streamed),
                        format!("mip_range:{}..={}", t.svt_min_mip, t.svt_max_mip),
                    ],
                );
            }
        }
        if let Some(dispatches) = counts.ibl_convolve_dispatches {
            push(
                &mut self.last_pass_trace,
                "ibl_cubemap_convolve",
                if dispatches > 0 {
                    "qualia_ibl_cubemap_pipeline"
                } else {
                    "qualia_ibl_cubemap_cpu_fallback"
                },
                0,
                dispatches,
                vec![
                    "ibl_cubemap_uniforms".into(),
                    "ibl_irradiance_cubemap".into(),
                    "ibl_specular_cubemap".into(),
                    "ibl_brdf_lut".into(),
                ],
            );
        }
        if let Some((dispatches, light_count)) = counts.cluster_light_pass {
            push(
                &mut self.last_pass_trace,
                "cluster_light_cull",
                if dispatches > 0 {
                    "qualia_cluster_light_wgsl"
                } else {
                    "qualia_cluster_light_cpu_fallback"
                },
                0,
                dispatches,
                vec![
                    "cluster_params_buf".into(),
                    "cluster_aabbs_buf".into(),
                    "scene_lights_uniform".into(),
                    "cluster_masks_buf".into(),
                    format!("scene_lights:{light_count}"),
                ],
            );
        }
        if let Some(thermal) = counts.thermal_emf_pass {
            push(
                &mut self.last_pass_trace,
                "thermal_emf_solve",
                "portal-thermal-emf-pipeline",
                0,
                thermal.dispatches,
                vec![
                    "matter64_storage".into(),
                    "emf_wave_state_storage".into(),
                    "spectral_optical_bands_storage".into(),
                    format!("nodes:{}", thermal.node_count),
                    format!("steps:{}", thermal.steps),
                ],
            );
        }
        if let Some(cohort) = counts.cohort_deform_pass {
            push(
                &mut self.last_pass_trace,
                "cohort_deform",
                "portal-cohort-deform-pipeline",
                0,
                cohort.dispatches,
                vec![
                    "cohort_descriptors_32b".into(),
                    "cohort_rest_vertices".into(),
                    "mesh_vertex_buf_rw".into(),
                    "mesh_normal_buf_rw".into(),
                    format!("vertices:{}", cohort.vertex_count),
                    format!("cohorts:{}", cohort.cohort_count),
                    format!("cpu_vertex_reuploads:{}", cohort.cpu_vertex_reuploads),
                ],
            );
        }
        if let Some(mcut) = counts.meshlet_cut_pass {
            push(
                &mut self.last_pass_trace,
                "meshlet_dag_cut",
                if mcut.used_gpu_compute {
                    "portal-meshlet-cut-pipeline"
                } else {
                    "portal-meshlet-cut-cpu-fallback"
                },
                0,
                mcut.dispatches,
                vec![
                    "meshlet_clusters_gpu".into(),
                    "meshlet_draw_indirect_cmds".into(),
                    "meshlet_cut_counters".into(),
                    format!("total_clusters:{}", mcut.total_clusters),
                    format!("threshold_px_milli:{}", mcut.error_threshold_px_milli),
                ],
            );
        }
        if let Some(ddgi) = counts.ddgi_gi_pass {
            push(
                &mut self.last_pass_trace,
                "ddgi_trace",
                "portal-ddgi-trace-pipeline",
                0,
                ddgi.trace_dispatches,
                vec![
                    "ddgi_volume_uniform".into(),
                    "scene_bvh_nodes".into(),
                    "scene_bvh_tris".into(),
                    "ddgi_ray_results".into(),
                    format!("probes:{}", ddgi.probe_count),
                    format!("bvh_tris:{}", ddgi.bvh_triangles),
                    format!("bvh_nodes:{}", ddgi.bvh_nodes),
                ],
            );
            push(
                &mut self.last_pass_trace,
                "ddgi_blend",
                "portal-ddgi-blend-pipeline",
                0,
                ddgi.blend_dispatches,
                vec![
                    "ddgi_ray_results".into(),
                    "ddgi_atlas_rgba16f".into(),
                    "ddgi_chebyshev_visibility".into(),
                    format!("probes:{}", ddgi.probe_count),
                ],
            );
        }
        if let Some(cull) = counts.hzb_cull_stats {
            let mut res = vec![
                "hzb_depth_pyramid".into(),
                "mesh_slab_asset_table".into(),
                "opaque_draw_indirect_commands".into(),
                "alpha_draw_indirect_commands".into(),
                "compacted_slab_instances".into(),
                "slab_cull_counters_gpu".into(),
                format!("instances_in:{}", cull.total_instances),
            ];
            if !cull.used_gpu_compute {
                res.push(format!("visible_instances:{}", cull.visible_instances));
                res.push(format!("visible_groups:{}", cull.visible_groups));
                res.push(format!("frustum_culled:{}", cull.frustum_culled));
                res.push(format!("hzb_occluded:{}", cull.hzb_occluded));
            }
            push(
                &mut self.last_pass_trace,
                "hzb_indirect_cull",
                if cull.used_gpu_compute {
                    "qualia_slab_cull_indirect_wgsl"
                } else {
                    "qualia_instance_cull_cpu_fallback"
                },
                0,
                cull.gpu_dispatches,
                res,
            );
        }
        if let Some(prepass_draws) = counts.ao_prepass_draws {
            let mut ao_res = vec![
                "ao_prepass_camera_bind".into(),
                "mesh_model_bind".into(),
                "visible_mesh_instances".into(),
                "ao_normal_log1p_ba16_half".into(),
                "ao_depth_half".into(),
            ];
            if self.skinning.is_active() {
                ao_res.push("gpu_pga_skinning".into());
                ao_res.push(format!("skin_joints:{}", self.skinning.joint_count()));
                ao_res.push(format!("morph_targets:{}", self.skinning.morph_count()));
            }
            push(
                &mut self.last_pass_trace,
                "ao_prepass",
                "qualia-ao-depth-normal-prepass",
                prepass_draws,
                0,
                ao_res,
            );
            push(
                &mut self.last_pass_trace,
                "ao_generate",
                "qualia-gtao-evaluate-half-resolution",
                1,
                0,
                vec![
                    "ao_generate_bind".into(),
                    "gtao_raw_rgba8_half".into(),
                    "packed_gtao_bent_normal_contact_shadow".into(),
                ],
            );
            push(
                &mut self.last_pass_trace,
                "ao_temporal_denoise",
                "qualia-gtao-temporal-denoise-half-resolution",
                1,
                0,
                vec![
                    "ao_temporal_denoise_bind".into(),
                    "gtao_denoised_rgba8_half".into(),
                    "gtao_history_rgba8_half".into(),
                ],
            );
        }
        if let Some((shadow_draws, cascades, resolution)) = counts.sun_shadow_pass {
            let mut shadow_res = vec![
                "shadow_uniform_bind".into(),
                "mesh_model_bind".into(),
                "mesh_instances".into(),
                "sun_shadow_csm_array".into(),
                format!("cascades:{cascades}"),
                format!("resolution:{resolution}"),
            ];
            if self.skinning.is_active() {
                shadow_res.push("gpu_pga_skinning".into());
                shadow_res.push(format!("skin_joints:{}", self.skinning.joint_count()));
                shadow_res.push(format!("morph_targets:{}", self.skinning.morph_count()));
            }
            push(
                &mut self.last_pass_trace,
                "sun_shadow_csm4",
                "portal-sun-shadow-csm4",
                shadow_draws,
                0,
                shadow_res,
            );
        }
        if let Some((atlas_draws, slots, resolution)) = counts.local_shadow_atlas_pass {
            push(
                &mut self.last_pass_trace,
                "local_shadow_atlas",
                "portal-local-shadow-atlas",
                atlas_draws,
                0,
                vec![
                    "local_shadow_pass_bind".into(),
                    "local_shadow_atlas_depth".into(),
                    format!("slots:{slots}"),
                    format!("resolution:{resolution}"),
                ],
            );
        }
        if let Some(pick_draws) = counts.picking_draws {
            push(
                &mut self.last_pass_trace,
                "picking",
                "portal-picking",
                pick_draws,
                0,
                vec!["picking_view".into(), "scene_depth".into()],
            );
        }
        if counts.sky_drew {
            push(
                &mut self.last_pass_trace,
                "sky",
                if counts.hdr_active {
                    "portal-sky-hdr"
                } else {
                    "portal-sky-sdr"
                },
                1,
                0,
                vec!["projector_camera_bind".into()],
            );
        }
        let mut mesh_resources = vec![
            "mesh_frame_bind".into(),
            "mesh_model_bind".into(),
            "visible_mesh_instances".into(),
            "material_bind_groups".into(),
            "ibl_irradiance_cubemap".into(),
            "ibl_specular_cubemap".into(),
            "ibl_brdf_lut".into(),
            format!("resident_textures:{}", self.resident_textures.len()),
        ];
        if self.skinning.is_active() {
            mesh_resources.push("gpu_pga_skinning".into());
            mesh_resources.push(format!("skin_joints:{}", self.skinning.joint_count()));
            mesh_resources.push(format!("morph_targets:{}", self.skinning.morph_count()));
        }
        if self.shadow_enabled && self.shadow_target.is_some() {
            mesh_resources.push("sun_shadow_csm_array".into());
        }
        if self.shadow_enabled
            && self.local_shadow_atlas_target.is_some()
            && self.local_shadow_atlas_uniform_cpu.atlas_params[0] > 0.5
        {
            mesh_resources.push("local_shadow_atlas".into());
        }
        if self.ao_enabled && self.ao_targets.is_some() {
            mesh_resources.push("dynamic_ao_map".into());
        }
        if !self.scene_lights.is_empty() {
            mesh_resources.push("scene_lights_uniform".into());
            mesh_resources.push("cluster_masks_buf".into());
        }
        if counts.mesh_opaque_draws > 0 {
            push(
                &mut self.last_pass_trace,
                "mesh_opaque",
                if counts.hdr_active {
                    "portal-mesh-hdr"
                } else {
                    "portal-mesh-sdr"
                },
                counts.mesh_opaque_draws,
                0,
                mesh_resources.clone(),
            );
        }
        if counts.mesh_blend_draws > 0 {
            push(
                &mut self.last_pass_trace,
                "mesh_blend",
                if counts.hdr_active {
                    "portal-mesh-hdr-transparent"
                } else {
                    "portal-mesh-sdr-transparent"
                },
                counts.mesh_blend_draws,
                0,
                mesh_resources,
            );
        }
        if counts.terrain_draws > 0 {
            push(
                &mut self.last_pass_trace,
                "terrain_splat",
                if counts.hdr_active {
                    "portal-terrain-hdr"
                } else {
                    "portal-terrain-sdr"
                },
                counts.terrain_draws,
                0,
                vec![
                    "mesh_frame_bind".into(),
                    "mesh_model_bind".into(),
                    "terrain_albedo_array".into(),
                    "terrain_normal_array".into(),
                    "terrain_orm_array".into(),
                    "terrain_splat_map".into(),
                    format!("decals:{}", self.terrain.as_ref().map_or(0, |t| t.decal_count())),
                ],
            );
        }
        if counts.slab_opaque_draws > 0 {
            push(
                &mut self.last_pass_trace,
                "slab_mesh_opaque",
                if counts.hdr_active {
                    "portal-slab-opaque-hdr"
                } else {
                    "portal-slab-opaque-sdr"
                },
                counts.slab_opaque_draws,
                0,
                vec![
                    "mesh_frame_bind".into(),
                    "mesh_slab_vertex_buffer".into(),
                    "mesh_slab_index_buffer".into(),
                    "slab_albedo_array".into(),
                    "slab_normal_array".into(),
                ],
            );
        }
        if counts.slab_alpha_draws > 0 {
            push(
                &mut self.last_pass_trace,
                "slab_mesh_alpha_mask",
                if counts.hdr_active {
                    "portal-slab-alpha-hdr"
                } else {
                    "portal-slab-alpha-sdr"
                },
                counts.slab_alpha_draws,
                0,
                vec![
                    "mesh_frame_bind".into(),
                    "mesh_slab_vertex_buffer".into(),
                    "mesh_slab_index_buffer".into(),
                    "slab_albedo_array".into(),
                    "slab_normal_array".into(),
                ],
            );
        }
        if counts.biome_grass_draws > 0 || counts.biome_grass_stats.is_some() {
            let grass = counts.biome_grass_stats.unwrap_or_default();
            let pipe = match (grass.used_gpu_compute, counts.hdr_active) {
                (true, true) => "portal-biome-grass-indirect-hdr",
                (true, false) => "portal-biome-grass-indirect-sdr",
                (false, true) => "portal-biome-grass-cpu-fallback-hdr",
                (false, false) => "portal-biome-grass-cpu-fallback-sdr",
            };
            push(
                &mut self.last_pass_trace,
                "biome_foliage_grass",
                pipe,
                counts.biome_grass_draws,
                grass.gpu_dispatches,
                vec![
                    "mesh_frame_bind".into(),
                    "foliage_lod_biome_grass_scatter_indirect".into(),
                    "biome_grass_gpu_blade_instances".into(),
                    "biome_grass_draw_indirect".into(),
                    format!("scatter_cells:{}", grass.patch_count),
                ],
            );
        }
        if counts.water_drew {
            push(
                &mut self.last_pass_trace,
                "water",
                if counts.hdr_active {
                    "portal-water-hdr"
                } else {
                    "portal-water-sdr"
                },
                1,
                0,
                vec![
                    "mesh_frame_bind".into(),
                    "mesh_model_bind".into(),
                    "water_uniform_bind".into(),
                    "ibl_specular_cubemap".into(),
                ],
            );
        }
        if counts.holographic_drew {
            push(
                &mut self.last_pass_trace,
                "holographic",
                if counts.hdr_active {
                    "qualia-rdf-cinema-hdr"
                } else {
                    "qualia-rdf-cinema-sdr"
                },
                1,
                0,
                vec![
                    "projector_camera_bind".into(),
                    "rdf_holograph_nodes_bind".into(),
                ],
            );
        }
        if counts.tensor_projector_draws > 0 {
            push(
                &mut self.last_pass_trace,
                "tensor_projector",
                if counts.hdr_active {
                    "portal-projector-hdr"
                } else {
                    "portal-projector-sdr"
                },
                counts.tensor_projector_draws,
                0,
                vec![
                    "projector_camera_bind".into(),
                    "projector_tensor_bind".into(),
                ],
            );
        }
        if counts.ambient_particle_draws > 0 {
            push(
                &mut self.last_pass_trace,
                "ambient_particles",
                if counts.hdr_active {
                    "portal-ambient-hdr"
                } else {
                    "portal-ambient-sdr"
                },
                counts.ambient_particle_draws,
                0,
                vec!["ambient_bind_group".into()],
            );
        }
        if let Some(refl) = counts.gi_reflections_pass {
            if refl.gbuf_draws > 0 {
                push(
                    &mut self.last_pass_trace,
                    "gi_gbuf",
                    "portal-gi-gbuf-pipeline",
                    refl.gbuf_draws,
                    0,
                    vec!["gi_gbuf_rgba16f".into(), "scene_depth".into()],
                );
            }
            if refl.hzb_dispatches > 0 {
                push(
                    &mut self.last_pass_trace,
                    "hzb_depth_pyramid",
                    "portal-hzb-depth-pipeline",
                    0,
                    refl.hzb_dispatches,
                    vec![
                        "scene_depth".into(),
                        "hzb_pyramid_r32f".into(),
                        format!("mips:{}", refl.hzb_mips),
                    ],
                );
            }
            if refl.ssr_dispatches > 0 {
                push(
                    &mut self.last_pass_trace,
                    "ssr_hiz",
                    "portal-ssr-hiz-pipeline",
                    0,
                    refl.ssr_dispatches,
                    vec![
                        "hdr_scene_color".into(),
                        "gi_gbuf_rgba16f".into(),
                        "hzb_pyramid_r32f".into(),
                        "ibl_specular_cubemap".into(),
                    ],
                );
            } else if refl.seam_safe_ssr_suppressed {
                push(
                    &mut self.last_pass_trace,
                    "ssr_hiz_suppressed_seam_safe",
                    "portal-ssr-hiz-seam-safe-override",
                    0,
                    0,
                    vec!["multi_display_seam_safe:true".into()],
                );
            }
            if refl.rt_dispatches > 0 {
                let (pass_name, pipe, mode) = if refl.used_hardware_ray_query {
                    (
                        "rt_ray_query_gi",
                        "portal-rt-ray-query-gi-pipeline",
                        "hw_ray_query:true",
                    )
                } else {
                    (
                        "rt_bvh_gi",
                        "portal-rt-bvh-gi-pipeline",
                        "hw_ray_query_fallback:rt_bvh_gi",
                    )
                };
                push(
                    &mut self.last_pass_trace,
                    pass_name,
                    pipe,
                    0,
                    refl.rt_dispatches,
                    vec![
                        "hdr_scene_color".into(),
                        "gi_gbuf_rgba16f".into(),
                        "scene_bvh_nodes".into(),
                        "scene_bvh_tris".into(),
                        "rt_surfel_hash_cache".into(),
                        mode.into(),
                    ],
                );
            }
        }
        if let Some(wf) = counts.wind_field_pass {
            push(
                &mut self.last_pass_trace,
                "wind_field_pass",
                "portal-wind-field-pipeline",
                0,
                wf.dispatches,
                vec![
                    "wind_fluid_field".into(),
                    format!("cells:{}", wf.cell_count),
                    format!("envelopes:{}", wf.active_envelopes),
                ],
            );
        }
        if let Some(vf) = counts.volumetric_fog_pass {
            push(
                &mut self.last_pass_trace,
                "volumetric_fog_pass",
                "portal-froxel-fog-pipeline",
                vf.composite_draws,
                vf.dispatches,
                vec![
                    "sun_shadow_csm".into(),
                    "froxel_volume_3d".into(),
                    "froxel_composite_blend".into(),
                    format!("dims:{}x{}x{}", vf.dims[0], vf.dims[1], vf.dims[2]),
                    format!("tier:H{}", vf.tier_level),
                ],
            );
        }
        if let Some(rf) = counts.refraction_pass {
            push(
                &mut self.last_pass_trace,
                "refraction_pass",
                "portal-refraction-glass-pipeline",
                rf.draws,
                0,
                vec![
                    "opaque_scene_copy".into(),
                    "scene_depth".into(),
                    format!("mips:{}", rf.mip_levels),
                ],
            );
        }
        if counts.temporal_recorded {
            push(
                &mut self.last_pass_trace,
                "taa_resolve_pass",
                "temporal-resolve-catmull-rom-cas",
                1,
                0,
                vec![
                    "temporal_scene_color".into(),
                    "temporal_linear_depth".into(),
                    "temporal_motion_vectors".into(),
                    "temporal_reactive_mask".into(),
                    "history_catmull_rom_sampler".into(),
                ],
            );
        }
        if counts.bloom_executed {
            push(
                &mut self.last_pass_trace,
                "bloom",
                "portal-bloom-kawase-composite",
                6,
                0,
                vec![
                    "bloom_hdr_view".into(),
                    "bloom_blur_a_view".into(),
                    "bloom_blur_b_view".into(),
                    "bloom_uniform_buf".into(),
                ],
            );
        }
        if counts.output_chain_executed {
            push(
                &mut self.last_pass_trace,
                "output_chain",
                "qualia-sdr-output-pipeline",
                1,
                0,
                vec!["output_scene_view".into(), "output_params_buf".into()],
            );
        }
        if let Some(po) = counts.post_optics_pass {
            push(
                &mut self.last_pass_trace,
                "post_optics_pass",
                "portal-output-adaptation-out01-06",
                po.draws,
                po.auto_exposure_dispatches,
                vec![
                    format!("observer_lens_mode:{}", po.observer_lens_mode),
                    format!("harding_active:{}", po.harding_active),
                    format!("encoder_count_per_frame:{}", counts.encoder_count_per_frame),
                ],
            );
        } else {
            push(
                &mut self.last_pass_trace,
                "frame_encoder_budget",
                "portal-encoder-budget-guard",
                0,
                0,
                vec![format!(
                    "encoder_count_per_frame:{}",
                    counts.encoder_count_per_frame
                )],
            );
        }
        self.last_pass_trace
            .set_anvil_summary(self.sota16.anvil_summary.clone());
        self.last_pass_trace
            .set_cluster_sync(self.sota16.cluster_sync_telemetry.clone());
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.last_pass_trace.dump_if_env_configured()?;
        }
        Ok(())
    }
}

#[derive(Default)]
pub(super) struct FramePassCounts {
    pub aov_mode: AovOutputMode,
    pub hdr_active: bool,
    pub svt_feedback_pass: Option<crate::render::svt_runtime::SvtFramePassSummary>,
    pub wind_field_pass: Option<super::wind_field::WindFieldPassSummary>,
    pub ibl_convolve_dispatches: Option<u64>,
    pub cluster_light_pass: Option<(u64, usize)>,
    pub ddgi_gi_pass: Option<super::gi_ddgi::DdgiPassSummary>,
    pub thermal_emf_pass: Option<super::thermal_emf::ThermalEmfPassSummary>,
    pub cohort_deform_pass: Option<super::cohort_deform::CohortDeformPassSummary>,
    pub meshlet_cut_pass: Option<super::meshlet_dag_gpu::MeshletCutPassSummary>,
    pub hzb_cull_stats: Option<super::super::SlabCullStats>,
    pub biome_grass_stats: Option<super::super::BiomeGrassStats>,
    pub ao_prepass_draws: Option<u64>,
    pub sun_shadow_pass: Option<(u64, usize, u32)>,
    pub local_shadow_atlas_pass: Option<(u64, usize, u32)>,
    pub volumetric_fog_pass: Option<super::volumetric_fog::VolumetricFogPassSummary>,
    pub picking_draws: Option<u64>,
    pub sky_drew: bool,
    pub mesh_opaque_draws: u64,
    pub mesh_blend_draws: u64,
    pub terrain_draws: u64,
    pub slab_opaque_draws: u64,
    pub slab_alpha_draws: u64,
    pub biome_grass_draws: u64,
    pub water_drew: bool,
    pub holographic_drew: bool,
    pub tensor_projector_draws: u64,
    pub ambient_particle_draws: u64,
    pub gi_reflections_pass: Option<super::gi_reflections::GiReflectionsSummary>,
    pub refraction_pass: Option<super::refraction_glass::RefractionPassSummary>,
    pub temporal_recorded: bool,
    pub bloom_executed: bool,
    pub output_chain_executed: bool,
    pub post_optics_pass: Option<super::post_optics::PostOpticsPassSummary>,
    pub encoder_count_per_frame: u32,
}
