//! Cold mesh upload, validation, material admission and GPU buffer construction.

use super::*;
#[path = "mesh_upload_limits.rs"]
mod limits;
use crate::container_10d::{MaterialRecord, SubmeshRange};
use crate::render::gpu::materials::create_material_gpu_with_svt;
use crate::render::lighting::environment_lighting::{EnvironmentLightingGpu, EnvironmentProbeSet};

const IDENTITY_MAT4: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

impl PortalGpu {
    /// Update the active mesh's GPU environment contract from raw probe inputs.
    ///
    /// `None` is a supported resource state: the bound contract has zero usable probes and the
    /// shader returns the supplied fallback environment contribution. No CPU lighting evaluation
    /// is performed here.
    pub fn set_environment_probes(
        &mut self,
        probes: Option<&EnvironmentProbeSet>,
        fallback_radiance: [f32; 3],
    ) {
        let environment = EnvironmentLightingGpu::from_probe_set(probes, fallback_radiance);
        if let Some(mesh) = self.mesh.as_ref() {
            mesh.material_gpu
                .update_environment(&self.queue, &environment);
        }
    }

    /// Replace the shared mesh instance source stream. Camera-facing forward and AO passes are
    /// culled automatically from the active camera; the full source stream remains available to
    /// shadow cascades so off-camera casters are not dropped. Empty input restores the legacy
    /// single identity instance. Mixed opaque/mask and `OpacityMode::Blend` draws are admitted:
    /// opaque/mask submeshes render in the opaque pass and blended submeshes render in the
    /// transparent pass (`transparent_draw_order`).
    pub fn set_mesh_instances(
        &mut self,
        records: &[crate::render::instance_culling::GpuInstanceRecord],
    ) -> Result<(), MeshInstanceUploadError> {
        self.set_mesh_instances_packed(bytemuck::cast_slice(records))
    }

    /// Replace instances from the stable byte ABI without requiring caller-pointer alignment.
    pub fn set_mesh_instances_packed(
        &mut self,
        packed_records: &[u8],
    ) -> Result<(), MeshInstanceUploadError> {
        let record_size = std::mem::size_of::<crate::render::instance_culling::GpuInstanceRecord>();
        if packed_records.len() % record_size != 0 {
            return Err(MeshInstanceUploadError::InvalidTransform { index: 0 });
        }
        let parsed_records: Vec<crate::render::instance_culling::GpuInstanceRecord> =
            if packed_records.is_empty() {
                Vec::new()
            } else {
                packed_records
                    .chunks_exact(record_size)
                    .map(bytemuck::pod_read_unaligned)
                    .collect()
            };
        let shadow_filtered: Vec<crate::render::instance_culling::GpuInstanceRecord> =
            parsed_records
                .iter()
                .copied()
                .filter(super::instance_groups::instance_record_is_unstowed)
                .collect();
        let shadow_packed: &[u8] = if packed_records.is_empty() {
            &[]
        } else {
            bytemuck::cast_slice(&shadow_filtered)
        };
        self.visible_mesh_instances.replace_culled_packed(
            &self.device,
            &self.queue,
            &self.mesh_instance_layout,
            shadow_packed,
        )?;
        let shadow_upload_res = if packed_records.is_empty() {
            self.mesh_instances.replace_packed(
                &self.device,
                &self.queue,
                &self.mesh_instance_layout,
                &[],
            )
        } else {
            self.mesh_instances.replace_culled_packed(
                &self.device,
                &self.queue,
                &self.mesh_instance_layout,
                shadow_packed,
            )
        };
        if let Err(error) = shadow_upload_res {
            let previous = bytemuck::cast_slice(&self.mesh_instance_source);
            let _ = self.visible_mesh_instances.replace_culled_packed(
                &self.device,
                &self.queue,
                &self.mesh_instance_layout,
                previous,
            );
            return Err(error);
        }
        self.mesh_instance_source.clear();
        self.pick_group_metadata.clear();
        self.pick_group_iris.clear();
        if !self.mesh_instance_groups.is_empty() {
            if let Some(mesh) = self.mesh.as_ref() {
                if let Ok((min, max)) =
                    super::instance_groups::geometry_bounds(&mesh.cpu_positions, &mesh.cpu_indices)
                {
                    self.mesh_base_aabb = Some(crate::render::physics::Aabb { min, max });
                }
            }
        }
        self.mesh_instance_groups.clear();
        if packed_records.is_empty() {
            self.mesh_instance_source.push(
                crate::render::instance_culling::GpuInstanceRecord::new(IDENTITY_MAT4, 0),
            );
        } else {
            self.mesh_instance_source.extend_from_slice(&parsed_records);
        }
        self.last_visibility_key = None;
        self.mark_static_shadow_dirty();
        self.gi_ddgi.mark_bvh_dirty();
        if let Some(gi_refl) = self.gi_reflections.as_ref() {
            gi_refl.clear_surfel_cache(&self.queue);
        }
        self.pick_readback.invalidate(true);
        self.pick_semantic_result = None;
        self.source_motion.retire();
        Ok(())
    }

    /// Upload an imported triangle mesh (Phase 1.2). `positions` are model-space `f32x3` (the caller
    /// centres + scales them to the orbit frame); `indices` is a flat triangle list (`tris * 3`).
    /// Returns the triangle count; clears any prior mesh when empty.
    pub fn upload_mesh(&mut self, positions: &[[f32; 3]], indices: &[u32]) -> u32 {
        self.upload_mesh_colored(positions, &[], indices)
    }

    /// Upload a triangle mesh with per-vertex linear RGBA colours. When `colors` is empty the
    /// engine's neutral blue-grey material is used; any non-empty slice must match `positions`.
    pub fn upload_mesh_colored(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        indices: &[u32],
    ) -> u32 {
        self.upload_mesh_colored_with_normals(positions, colors, None, indices)
    }

    /// Upload a mesh while preserving a valid authored normal stream when supplied. The generated
    /// workspace remains resident for later deformation updates, where normals are recomputed from
    /// the changed geometry.
    pub fn upload_mesh_colored_with_normals(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        authored_normals: Option<&[[f32; 3]]>,
        indices: &[u32],
    ) -> u32 {
        self.upload_mesh_colored_with_frames(positions, colors, authored_normals, None, indices)
    }

    /// Upload a mesh with optional authored normal and tangent frame streams.
    pub fn upload_mesh_colored_with_frames(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        authored_normals: Option<&[[f32; 3]]>,
        authored_tangents: Option<&[[f32; 4]]>,
        indices: &[u32],
    ) -> u32 {
        let Ok(index_count) = u32::try_from(indices.len()) else {
            return 0;
        };
        let material = MaterialRecord::legacy_default();
        let range = SubmeshRange {
            first_index: 0,
            index_count,
            material_id: material.id,
            semantic_id: 0,
        };
        self.upload_mesh_colored_with_frames_and_materials(
            positions,
            colors,
            authored_normals,
            authored_tangents,
            indices,
            &[material],
            &[range],
        )
        .unwrap_or(0)
    }

    /// Upload a triangle mesh with per-submesh MAT1 shading and validated alpha coverage.
    pub fn upload_mesh_colored_with_frames_and_materials(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        authored_normals: Option<&[[f32; 3]]>,
        authored_tangents: Option<&[[f32; 4]]>,
        indices: &[u32],
        materials: &[MaterialRecord],
        ranges: &[SubmeshRange],
    ) -> Result<u32, String> {
        self.upload_mesh_colored_with_frames_and_materials_and_uv0(
            positions,
            colors,
            authored_normals,
            authored_tangents,
            None,
            indices,
            materials,
            ranges,
        )
    }

    /// Upload a mesh with optional vertex-aligned glTF TEXCOORD_0 values.
    #[allow(clippy::too_many_arguments)]
    pub fn upload_mesh_colored_with_frames_and_materials_and_uv0(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        authored_normals: Option<&[[f32; 3]]>,
        authored_tangents: Option<&[[f32; 4]]>,
        texture_coordinates_0: Option<&[[f32; 2]]>,
        indices: &[u32],
        materials: &[MaterialRecord],
        ranges: &[SubmeshRange],
    ) -> Result<u32, String> {
        self.skinning.reset(&self.queue);
        self.upload_mesh_internal(
            positions,
            colors,
            authored_normals,
            authored_tangents,
            texture_coordinates_0,
            None,
            indices,
            materials,
            ranges,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn upload_mesh_internal(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        authored_normals: Option<&[[f32; 3]]>,
        authored_tangents: Option<&[[f32; 4]]>,
        texture_coordinates_0: Option<&[[f32; 2]]>,
        skin_morph: Option<&[crate::render::skeletal::GpuSkinMorphVertex]>,
        indices: &[u32],
        materials: &[MaterialRecord],
        ranges: &[SubmeshRange],
    ) -> Result<u32, String> {
        self.last_visibility_key = None;
        if positions.is_empty() || indices.len() < 3 {
            if !self.mesh_instance_groups.is_empty() {
                self.set_mesh_instances_packed(&[])
                    .map_err(|e| format!("instance reset: {e:?}"))?;
            }
            let generation = self
                .mesh_generation
                .checked_add(1)
                .ok_or_else(|| "mesh generation exhausted".to_string())?;
            self.pick_readback.invalidate(false);
            self.pick_semantic_result = None;
            self.mesh = None;
            if let Some(target) = self.shadow_target.as_mut() {
                target.index_cache.clear_for_generation(generation);
            }
            self.mark_static_shadow_dirty();
            self.gi_ddgi.mark_bvh_dirty();
            if let Some(gi_refl) = self.gi_reflections.as_ref() {
                gi_refl.clear_surfel_cache(&self.queue);
            }
            self.mesh_generation = generation;
            self.source_motion = Default::default();
            return Ok(0);
        }
        if positions.len() > u32::MAX as usize || indices.len() > u32::MAX as usize {
            return Err("mesh vertex or index count exceeds u32".to_string());
        }
        if !colors.is_empty() && colors.len() != positions.len() {
            return Err("mesh colour count does not match vertex count".to_string());
        }
        if materials.len() > crate::container_10d::MAX_MATERIALS
            || ranges.len() > materials::MAX_MATERIAL_DRAWS
        {
            return Err("mesh material or draw count exceeds renderer limits".to_string());
        }
        if authored_normals.is_some_and(|normals| {
            normals.len() != positions.len()
                || normals.iter().flatten().any(|value| !value.is_finite())
                || normals.iter().any(|n| {
                    let length2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
                    !length2.is_finite() || length2 <= f32::EPSILON
                })
        }) {
            return Err("mesh authored normal stream is invalid".to_string());
        }
        if authored_tangents.is_some_and(|tangents| {
            tangents.len() != positions.len()
                || tangents.iter().flatten().any(|value| !value.is_finite())
                || tangents.iter().any(|t| {
                    let direction2 = t[0] * t[0] + t[1] * t[1] + t[2] * t[2];
                    !direction2.is_finite()
                        || direction2 <= f32::EPSILON
                        || (t[3].abs() - 1.0).abs() > 1e-3
                })
        }) {
            return Err("mesh authored tangent stream is invalid".to_string());
        }
        if texture_coordinates_0.is_some_and(|coordinates| {
            coordinates.len() != positions.len()
                || coordinates
                    .iter()
                    .flatten()
                    .any(|value| !value.is_finite() || value.abs() > 1_000_000.0)
        }) {
            return Err("mesh TEXCOORD_0 stream is invalid".to_string());
        }
        limits::check(
            positions.len(),
            indices.len(),
            0,
            self.device.limits().max_buffer_size,
        )
        .map_err(str::to_string)?;
        let normal_workspace = mesh_normals::MeshNormalWorkspace::new(positions, indices)
            .map_err(|error| error.to_string())?;
        let index_count =
            u32::try_from(indices.len()).map_err(|_| "mesh index count exceeds u32".to_string())?;
        crate::container_10d::validate_material_bindings(materials, ranges, index_count)
            .map_err(|error| format!("material ranges are invalid: {error}"))?;
        let material_bytes = (materials.len() as u64)
            .checked_mul(materials::MATERIAL_UNIFORM_STRIDE)
            .and_then(|bytes| {
                bytes.checked_add(
                    crate::render::lighting::environment_lighting::ENVIRONMENT_LIGHTING_GPU_SIZE
                        as u64,
                )
            })
            .ok_or_else(|| "mesh material-uniform size overflow".to_string())?;
        limits::check(
            positions.len(),
            indices.len(),
            material_bytes,
            self.device.limits().max_buffer_size,
        )
        .map_err(str::to_string)?;
        let position_bytes = (positions.len() as u64).checked_mul(12);
        let normal_bytes = (positions.len() as u64).checked_mul(12);
        let tangent_bytes = (positions.len() as u64).checked_mul(16);
        let color_bytes = (positions.len() as u64).checked_mul(16);
        let uv_bytes = (positions.len() as u64).checked_mul(8);
        let skin_morph_bytes = (positions.len() as u64).checked_mul(
            std::mem::size_of::<crate::render::skeletal::GpuSkinMorphVertex>() as u64,
        );
        let index_bytes = (indices.len() as u64).checked_mul(4);
        let Some(mesh_bytes) = position_bytes
            .zip(normal_bytes)
            .zip(tangent_bytes)
            .zip(color_bytes)
            .zip(index_bytes)
            .zip(uv_bytes)
            .zip(skin_morph_bytes)
            .and_then(
                |((((((positions, normals), tangents), colors), indices), uvs), sm)| {
                    positions
                        .checked_add(normals)?
                        .checked_add(tangents)?
                        .checked_add(colors)?
                        .checked_add(indices)?
                        .checked_add(material_bytes)?
                        .checked_add(uvs)?
                        .checked_add(sm)
                },
            )
        else {
            return Err("mesh GPU byte size overflow".to_string());
        };
        // Reserve the peak before allocating GPU buffers. The old mesh remains
        // alive until the replacement has been constructed and installed.
        let Ok(mesh_reservation) = global_vram_ledger()
            .try_reserve_graphics(crate::gpu_context::VramResourceClass::Geometry, mesh_bytes)
        else {
            return Err("mesh GPU geometry reservation refused".to_string());
        };
        let svt_overrides: Vec<_> = materials
            .iter()
            .map(|m| {
                self.svt
                    .as_ref()
                    .and_then(|s| s.slot_override_for_digest(&m.base_color_texture))
            })
            .collect();
        let material_gpu = create_material_gpu_with_svt(
            &self.device,
            &self.mesh_material_layout,
            &self.mesh_texture_layout,
            &self.material_texture_defaults,
            &self.resident_textures,
            materials,
            ranges,
            positions,
            indices,
            index_count,
            &svt_overrides,
            &mut self.fallback_counters,
        )?;
        let shadow_draws = material_gpu
            .draws
            .iter()
            .copied()
            .filter(|draw| {
                materials[draw.material_index].casts_shadow
                    && draw.opacity_mode != crate::container_10d::OpacityMode::Blend
            })
            .collect();
        let receives_shadows = materials.iter().any(|material| material.receives_shadow);
        let default_colors;
        let colors = if colors.is_empty() {
            default_colors = vec![[0.50, 0.60, 0.82, 1.0]; positions.len()];
            default_colors.as_slice()
        } else {
            colors
        };

        let normal_data = authored_normals.unwrap_or_else(|| normal_workspace.normals());

        let generated_tangents;
        let tangent_data = if let Some(tangents) = authored_tangents {
            tangents
        } else if let Some(uv) = texture_coordinates_0 {
            // UV-aligned normal maps require a real tangent basis rather than
            // an arbitrary axis derived only from the geometric normal.
            if positions.len() > 1_048_576 {
                return Err("tangent authoring scratch exceeds bounded mesh budget".into());
            }
            generated_tangents = {
                let mut frames = vec![[0.0; 4]; positions.len()];
                let mut scratch = vec![[0.0; 6]; positions.len()];
                crate::render::mesh_tangent_frames::tangents_from_uvs_into(
                    positions,
                    uv,
                    normal_data,
                    indices,
                    &mut frames,
                    &mut scratch,
                )
                .map_err(|e| format!("mesh tangent frames: {e:?}"))?;
                frames
            };
            generated_tangents.as_slice()
        } else {
            generated_tangents = normal_data
                .iter()
                .copied()
                .map(default_gpu_tangent)
                .collect::<Vec<_>>();
            generated_tangents.as_slice()
        };

        let default_uvs;
        let texture_coordinates_0 = if let Some(coordinates) = texture_coordinates_0 {
            coordinates
        } else {
            default_uvs = vec![[0.0, 0.0]; positions.len()];
            default_uvs.as_slice()
        };

        let index_count = indices.len() as u32;
        let generation = self
            .mesh_generation
            .checked_add(1)
            .ok_or_else(|| "mesh generation exhausted".to_string())?;
        let buffers = if let Some(skin_morph_stream) = skin_morph {
            etalon_render::mesh::MeshBuffers::upload_with_skin_morph(
                &self.device,
                positions,
                colors,
                normal_data,
                tangent_data,
                texture_coordinates_0,
                skin_morph_stream,
                indices,
                mesh_reservation,
            )?
        } else {
            etalon_render::mesh::MeshBuffers::upload(
                &self.device,
                positions,
                colors,
                normal_data,
                tangent_data,
                texture_coordinates_0,
                indices,
                mesh_reservation,
            )?
        };
        if !self.mesh_instance_groups.is_empty() {
            self.set_mesh_instances_packed(&[])
                .map_err(|e| format!("instance reset: {e:?}"))?;
        }
        self.pick_readback.invalidate(false);
        self.pick_semantic_result = None;
        let material_svt_bindings = materials
            .iter()
            .map(|m| {
                let t = m.texture_transforms[0];
                (
                    m.base_color_texture,
                    [t.offset[0], t.offset[1], t.scale[0], t.scale[1]],
                    [t.rotation.cos(), t.rotation.sin()],
                )
            })
            .collect();
        let webgl2_material_bgs = if let Some(gl_layout) = self.webgl2_material_layout.as_ref() {
            Some(super::material_webgl2::build_webgl2_material_set_checked(
                &self.device,
                &self.queue,
                gl_layout,
                &self.material_texture_defaults,
                &self.resident_textures,
                &self.webgl2_rgba8_cache,
                materials,
                &material_gpu,
                &mut self.fallback_counters,
            )?)
        } else {
            None
        };
        let static_bounds = Aabb::from_points(positions);
        self.mesh = Some(MeshGpu {
            buffers,
            material_gpu,
            webgl2_material_bgs,
            material_records: materials.to_vec(),
            material_svt_bindings,
            shadow_draws,
            receives_shadows,
            cpu_positions: positions.to_vec(),
            cpu_indices: indices.to_vec(),
            static_bounds,
            normal_workspace,
        });
        self.mesh_base_aabb = static_bounds; // for Phase 2 admission
        if self.ground_cutaway_opacity < 0.99 {
            self.apply_ground_cutaway_to_resident_mesh();
        }
        self.last_visibility_key = None;
        if let Some(target) = self.shadow_target.as_mut() {
            target
                .index_cache
                .record_for_mesh(generation, positions.len(), indices)
                .map_err(str::to_string)?;
        }
        self.mark_static_shadow_dirty();
        self.gi_ddgi.mark_bvh_dirty();
        if let Some(gi_refl) = self.gi_reflections.as_ref() {
            gi_refl.clear_surfel_cache(&self.queue);
        }
        self.last_admitted = Motor::identity();
        self.last_refused = false;
        self.mesh_generation = generation;
        self.source_motion = Default::default();
        Ok(index_count / 3)
    }

    /// Replace a span of mesh positions. The buffer is `COPY_DST`. Used so a
    /// part can change over time without uploading the whole scene again.
    pub fn write_mesh_vertices(&mut self, start: u32, positions: &[[f32; 3]]) {
        let Some(mesh) = self.mesh.as_mut() else {
            return;
        };
        let start_us = start as usize;
        let Some(end) = start_us.checked_add(positions.len()) else {
            return;
        };
        if positions.is_empty()
            || end > mesh.vertex_count as usize
            || positions.iter().flatten().any(|value| !value.is_finite())
        {
            return;
        }
        if mesh
            .normal_workspace
            .validate_position_span(mesh.cpu_positions.len(), start_us, end)
            .is_err()
        {
            return;
        }
        mesh.cpu_positions[start_us..end].copy_from_slice(positions);
        materials::update_draw_bounds(
            &mut mesh.material_gpu.draws,
            &mesh.cpu_positions,
            &mesh.cpu_indices,
        );
        materials::update_draw_bounds(
            &mut mesh.shadow_draws,
            &mesh.cpu_positions,
            &mesh.cpu_indices,
        );
        self.mesh_base_aabb = Aabb::from_points(&mesh.cpu_positions);
        self.last_visibility_key = None;
        let mesh_is_dynamic = self.skinning.is_active()
            || self.cohort_deform.as_ref().is_some_and(|cd| cd.is_active())
            || self.artefact_joint.is_some();
        if mesh_is_dynamic {
            self.shadow_map_dirty = true;
            self.local_shadow_dirty = true;
            if let Some(target) = self.shadow_target.as_mut() {
                target.split_cache.mark_dynamic_dirty();
            }
        } else {
            self.shadow_map_dirty = true;
            self.local_shadow_dirty = true;
            if let Some(target) = self.shadow_target.as_mut() {
                target.split_cache.mark_static_scene_changed();
            }
        }
        self.gi_ddgi.mark_bvh_dirty();
        if let Some(gi_refl) = self.gi_reflections.as_ref() {
            gi_refl.clear_surfel_cache(&self.queue);
        }
        mesh.normal_workspace
            .update_positions_prevalidated(&mesh.cpu_positions, start_us, end);
        self.pick_readback.invalidate(true);
        self.pick_semantic_result = None;
        self.source_motion.retire();
        self.queue.write_buffer(
            &mesh.vertex_buf,
            (start_us * 12) as u64,
            bytemuck::cast_slice(positions),
        );
        let (dirty, normals) = mesh.normal_workspace.sorted_dirty_vertices_and_normals();
        if let Some(&first) = dirty.first() {
            let mut run_start = first as usize;
            let mut run_end = run_start + 1;
            for &vertex in &dirty[1..] {
                let vertex = vertex as usize;
                if vertex == run_end {
                    run_end += 1;
                    continue;
                }
                self.queue.write_buffer(
                    &mesh.buffers.normal_buf,
                    (run_start * 12) as u64,
                    bytemuck::cast_slice(&normals[run_start..run_end]),
                );
                run_start = vertex;
                run_end = vertex + 1;
            }
            self.queue.write_buffer(
                &mesh.buffers.normal_buf,
                (run_start * 12) as u64,
                bytemuck::cast_slice(&normals[run_start..run_end]),
            );
        }
        self.refresh_instance_group_bounds();
    }

    /// Whether a mesh surface is resident.
    pub fn has_mesh(&self) -> bool {
        self.mesh.is_some()
    }

    /// Active native GPU index format selected for the resident mesh shadow path (`Uint16` for
    /// `<= 65_536` vertices with all indices `<= u16::MAX`, `Uint32` fallback otherwise).
    pub fn mesh_index_format(&self) -> etalon::IndexFormat {
        self.shadow_target
            .as_ref()
            .map_or(etalon::IndexFormat::Uint32, |t| t.index_cache.format)
    }

    /// Byte stride of the resident mesh index format (`2` for `Uint16`, `4` for `Uint32`).
    pub fn mesh_index_stride_bytes(&self) -> u64 {
        self.shadow_target
            .as_ref()
            .map_or(4, |t| t.index_cache.index_stride_bytes())
    }

    /// Cumulative logical index bandwidth bytes saved by native `IndexFormat::Uint16` packing.
    pub fn index_bandwidth_saved_bytes(&self) -> u64 {
        self.shadow_target
            .as_ref()
            .map_or(0, |t| t.index_telemetry().index_bandwidth_saved_bytes)
    }

    /// Total uploaded meshes that qualified for native `IndexFormat::Uint16` packing.
    pub fn u16_index_meshes_count(&self) -> u64 {
        self.shadow_target
            .as_ref()
            .map_or(0, |t| t.index_telemetry().u16_index_meshes_count)
    }

    /// Returns `(static_cache_hits, static_cache_misses, dynamic_updates, cascades_skipped_stagger)`.
    pub fn shadow_cache_stats(&self) -> (u64, u64, u64, u64) {
        self.shadow_target.as_ref().map_or((0, 0, 0, 0), |t| {
            let s = t.cache_telemetry();
            (
                s.static_cache_hits,
                s.static_cache_misses,
                s.dynamic_updates,
                s.cascades_skipped_stagger,
            )
        })
    }

    #[cfg(all(target_arch = "wasm32", feature = "portal"))]
    pub(crate) fn mesh_generation(&self) -> u64 {
        self.mesh_generation
    }
}
