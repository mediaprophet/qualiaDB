//! GPU PGA dual-quaternion skinning & morph target uniform owner for `PortalGpu` (`WP-SOTA-11`).
//!
//! Keeps `SkinningPaletteUniform` (`4,176 B <= 16 KiB` WebGL2 UBO) bound at `@group(1) @binding(1)`
//! across `mesh.wgsl`, `sun_shadow.wgsl`, and `ao_prepass.wgsl`. Per-frame pose updates write only
//! the compact uniform buffer with zero mesh vertex buffer re-uploads.

use super::super::PortalGpu;
use crate::container_10d::{MaterialRecord, SubmeshRange};
use crate::render::assets::{evaluate_glb_scene_pose, GlbEvaluatedPose, GlbSceneAsset};
use crate::render::skeletal::{
    GpuSkinMorphVertex, GpuSkinMotor32, Motor, SkinMorphParityGpu, SkinningPaletteUniform,
};
use etalon::util::DeviceExt;

pub(in crate::render::gpu) struct MeshSkinningGpu {
    pub(super) skinning_buf: etalon::Buffer,
    pub(super) uniform_cpu: SkinningPaletteUniform,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    parity_gpu: Option<SkinMorphParityGpu>,
    palette_uploads: u64,
    vertex_buffer_reuploads: u64,
}

impl MeshSkinningGpu {
    pub(super) fn new(device: &etalon::Device) -> Self {
        let uniform_cpu = SkinningPaletteUniform::identity();
        let skinning_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-mesh-skinning-palette"),
            contents: bytemuck::bytes_of(&uniform_cpu),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let parity_gpu = SkinMorphParityGpu::try_new(device);
        Self {
            skinning_buf,
            uniform_cpu,
            parity_gpu,
            palette_uploads: 0,
            vertex_buffer_reuploads: 0,
        }
    }

    #[inline]
    pub(in crate::render::gpu) fn is_active(&self) -> bool {
        self.uniform_cpu.counts_and_flags[0] != 0 || self.uniform_cpu.counts_and_flags[2] > 0
    }

    #[inline]
    pub(in crate::render::gpu) fn joint_count(&self) -> u32 {
        self.uniform_cpu.counts_and_flags[1]
    }

    #[inline]
    pub(in crate::render::gpu) fn morph_count(&self) -> u32 {
        self.uniform_cpu.counts_and_flags[2]
    }

    #[inline]
    pub(in crate::render::gpu) fn record_vertex_buffer_reupload(&mut self) {
        self.vertex_buffer_reuploads = self.vertex_buffer_reuploads.saturating_add(1);
    }

    pub(in crate::render::gpu) fn reset(&mut self, queue: &etalon::Queue) {
        if self.is_active() {
            self.uniform_cpu = SkinningPaletteUniform::identity();
            queue.write_buffer(&self.skinning_buf, 0, bytemuck::bytes_of(&self.uniform_cpu));
        }
        self.vertex_buffer_reuploads = 0;
    }

    pub(super) fn reset_counters(&mut self) {
        self.palette_uploads = 0;
        self.vertex_buffer_reuploads = 0;
    }

    pub(super) fn write_uniform(&mut self, queue: &etalon::Queue) {
        queue.write_buffer(&self.skinning_buf, 0, bytemuck::bytes_of(&self.uniform_cpu));
        self.palette_uploads = self.palette_uploads.saturating_add(1);
    }
}

/// Creates `@group(1)` layout (`binding 0 = model mat4`, `binding 1 = SkinningPaletteUniform`)
/// and bind group shared by `mesh.wgsl`, `sun_shadow.wgsl`, `ao_prepass.wgsl`, and `terrain.wgsl`.
pub(super) fn create_mesh_model_resources(
    device: &etalon::Device,
    model_buf: &etalon::Buffer,
) -> (etalon::BindGroupLayout, etalon::BindGroup, MeshSkinningGpu) {
    let skinning = MeshSkinningGpu::new(device);
    let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-mesh-model-layout"),
        entries: &[
            etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::VERTEX,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(64),
                },
                count: None,
            },
            etalon::BindGroupLayoutEntry {
                binding: 1,
                visibility: etalon::ShaderStages::VERTEX,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(
                        std::mem::size_of::<SkinningPaletteUniform>() as u64,
                    ),
                },
                count: None,
            },
        ],
    });
    let bind = device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("portal-mesh-model-bind"),
        layout: &layout,
        entries: &[
            etalon::BindGroupEntry {
                binding: 0,
                resource: model_buf.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 1,
                resource: skinning.skinning_buf.as_entire_binding(),
            },
        ],
    });
    (layout, bind, skinning)
}

impl PortalGpu {
    /// Upload a mesh once with per-vertex GPU PGA dual-quaternion skinning & morph target
    /// attributes (`GpuSkinMorphVertex`). Subsequent pose frames update only the `4,176 B` UBO.
    #[allow(clippy::too_many_arguments)]
    pub fn upload_skinned_mesh_with_materials(
        &mut self,
        positions: &[[f32; 3]],
        colors: &[[f32; 4]],
        authored_normals: Option<&[[f32; 3]]>,
        authored_tangents: Option<&[[f32; 4]]>,
        texture_coordinates_0: Option<&[[f32; 2]]>,
        skin_morph: &[GpuSkinMorphVertex],
        indices: &[u32],
        materials: &[MaterialRecord],
        ranges: &[SubmeshRange],
    ) -> Result<u32, String> {
        let tris = self.upload_mesh_internal(
            positions,
            colors,
            authored_normals,
            authored_tangents,
            texture_coordinates_0,
            Some(skin_morph),
            indices,
            materials,
            ranges,
        )?;
        self.skinning.reset_counters();
        Ok(tris)
    }

    /// Uploads a lossless `GlbSceneAsset` (mesh, normals, tangents, UV0, skin weights, morph
    /// deltas, and materials) once to GPU and applies the initial evaluated pose at `time_s`.
    pub fn upload_glb_scene_asset(
        &mut self,
        asset: &GlbSceneAsset,
        clip_index: Option<usize>,
        time_s: f32,
    ) -> Result<GlbEvaluatedPose, String> {
        let flat_indices: Vec<u32> = asset
            .mesh
            .triangles
            .iter()
            .flat_map(|t| t.iter().copied())
            .collect();
        let skin_morph = asset.build_gpu_skin_morph_vertices();
        self.upload_skinned_mesh_with_materials(
            &asset.mesh.positions,
            &[],
            Some(&asset.normals),
            Some(&asset.tangents),
            asset.texcoords_0.as_deref(),
            &skin_morph,
            &flat_indices,
            &asset.materials,
            &asset.submeshes,
        )?;
        let pose = evaluate_glb_scene_pose(asset, clip_index, time_s);
        self.set_rig_motor_palette_f64(&pose.skin_motors);
        self.set_morph_weights(&pose.morph_weights);
        Ok(pose)
    }

    /// Updates ONLY the GPU PGA dual-quaternion joint motor UBO (`<= 128` joints, zero vertex
    /// buffer re-upload) and marks shadow/AO passes dirty so CSM4 & GTAO follow the animated pose.
    pub fn set_rig_motor_palette_f64(&mut self, skin_motors: &[Motor]) {
        self.skinning.uniform_cpu.set_motors_f64(skin_motors);
        self.skinning.write_uniform(&self.queue);
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
        self.ao_history_valid = false;
    }

    /// Updates ONLY the GPU PGA dual-quaternion joint motor UBO from pre-packed `GpuSkinMotor32`
    /// records (zero vertex buffer re-upload).
    pub fn set_rig_motor_palette_gpu(&mut self, motors: &[GpuSkinMotor32]) {
        self.skinning.uniform_cpu.set_motors_gpu(motors);
        self.skinning.write_uniform(&self.queue);
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
        self.ao_history_valid = false;
    }

    /// Stages one actor's joint motor palette into `[joint_offset .. joint_offset + len]` inside
    /// `SkinningPaletteUniform` (`<= 128` total scene joints) without writing the GPU UBO yet so
    /// multi-actor frames issue a single `4,176 B` uniform upload via [`Self::flush_rig_motor_palette`].
    pub fn stage_rig_motor_palette_slice_f64(
        &mut self,
        joint_offset: usize,
        total_scene_joints: usize,
        skin_motors: &[Motor],
    ) -> bool {
        let cap = crate::render::skeletal::MAX_GPU_SKIN_UNIFORM_JOINTS;
        if joint_offset >= cap || skin_motors.is_empty() {
            return false;
        }
        let end = joint_offset.saturating_add(skin_motors.len()).min(cap);
        for (dst, motor) in self.skinning.uniform_cpu.motors[joint_offset..end]
            .iter_mut()
            .zip(skin_motors.iter())
        {
            *dst = GpuSkinMotor32::from_motor(motor);
        }
        let total = total_scene_joints.max(end).min(cap) as u32;
        self.skinning.uniform_cpu.counts_and_flags[0] = u32::from(total > 0);
        self.skinning.uniform_cpu.counts_and_flags[1] =
            self.skinning.uniform_cpu.counts_and_flags[1].max(total);
        true
    }

    /// Commits all staged multi-actor `SkinningPaletteUniform` slices in one `4,176 B` UBO write.
    pub fn flush_rig_motor_palette(&mut self) {
        self.skinning.write_uniform(&self.queue);
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
        self.ao_history_valid = false;
    }

    /// Updates ONLY the GPU morph target weights inside `SkinningPaletteUniform` (zero vertex
    /// buffer re-upload).
    pub fn set_morph_weights(&mut self, weights: &[f32]) {
        self.skinning.uniform_cpu.set_morph_weights(weights);
        self.skinning.write_uniform(&self.queue);
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
        self.ao_history_valid = false;
    }

    /// Disables GPU skinning and morph target displacement, restoring neutral static identity.
    pub fn clear_skinning(&mut self) {
        self.skinning.reset(&self.queue);
        self.shadow_map_dirty = true;
        self.local_shadow_dirty = true;
    }

    /// Whether GPU PGA dual-quaternion skinning or morph targets are currently active.
    pub fn gpu_skinning_active(&self) -> bool {
        self.skinning.is_active()
    }

    /// Returns `(gpu_skin_active, joint_count, morph_target_count, palette_uploads, vertex_buffer_reuploads)`.
    pub fn skinning_telemetry(&self) -> (bool, u32, u32, u64, u64) {
        (
            self.skinning.is_active(),
            self.skinning.joint_count(),
            self.skinning.morph_count(),
            self.skinning.palette_uploads,
            self.skinning.vertex_buffer_reuploads,
        )
    }

    /// Runs the GPU WGSL compute parity kernel (`skin_morph_parity.wgsl`) over the EXACT resident
    /// `vertex_buf`, `normal_buf`, `skin_morph_buf`, and active `SkinningPaletteUniform` and reads
    /// back GPU-computed `(positions, normals)` for `< 1e-3` numeric parity verification.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn verify_gpu_skinning_parity(&self) -> Result<(Vec<[f32; 3]>, Vec<[f32; 3]>), String> {
        let mesh = self
            .mesh
            .as_ref()
            .ok_or_else(|| "no resident mesh for GPU skinning parity".to_string())?;
        let parity = self
            .skinning
            .parity_gpu
            .as_ref()
            .ok_or_else(|| "compute shaders unavailable for GPU skinning parity".to_string())?;
        parity.evaluate_on_gpu(
            &self.device,
            &self.queue,
            &self.skinning.uniform_cpu,
            &mesh.vertex_buf,
            &mesh.normal_buf,
            &mesh.skin_morph_buf,
            mesh.vertex_count,
        )
    }
}
