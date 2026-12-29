// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! GPU PGA dual-quaternion skinning & morph owner for `PortalGpu` (`SOTA-01C`).
//! `@group(1)`: `0 = model`, `1 = SkinningPaletteUniform (4,176 B)`, `2 = SSBO | RGBA32F 256×32 tex`.

use super::super::PortalGpu;
use crate::container_10d::{MaterialRecord, SubmeshRange};
use crate::render::assets::{evaluate_glb_scene_pose, GlbEvaluatedPose, GlbSceneAsset};
use crate::render::skeletal::{
    GpuSkinMorphVertex, GpuSkinMotor32, Motor, SkinMorphParityGpu, SkinningPaletteUniform,
};
use etalon::util::DeviceExt;
use etalon_render::skeletal::{ExoHingeGpu, ExoParamsGpu, ExoskeletalCuticlePipelineGpu};

pub const MIN_REQUIRED_SKIN_PALETTE_JOINTS: usize = 2_048;
pub const MAX_GPU_SKIN_PALETTE_JOINTS: usize = 4_096;
pub const BONE_PALETTE_TEX_WIDTH: u32 = 256;
pub const BONE_PALETTE_TEX_HEIGHT: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinPaletteBackendKind {
    WebGpuStorageBuffer,
    WebGl2Rgba32fTexture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkinPalettePlan {
    pub joint_capacity: u32,
    pub backend: SkinPaletteBackendKind,
    pub byte_len: u64,
    pub tex_width: u32,
    pub tex_height: u32,
}

impl SkinPalettePlan {
    pub fn for_limits(
        requested_joints: usize,
        max_storage_buffer_binding_size: u64,
        max_texture_dimension_2d: u32,
    ) -> Result<Self, String> {
        let target = requested_joints.max(MIN_REQUIRED_SKIN_PALETTE_JOINTS);
        if target > MAX_GPU_SKIN_PALETTE_JOINTS {
            return Err(format!("requested {target} skinning joints exceeds cap {MAX_GPU_SKIN_PALETTE_JOINTS}"));
        }
        let motor_bytes = std::mem::size_of::<GpuSkinMotor32>() as u64;
        if max_storage_buffer_binding_size > 0 {
            let needed = (target as u64).saturating_mul(motor_bytes);
            if needed > max_storage_buffer_binding_size {
                return Err(format!(
                    "maxStorageBufferBindingSize ({max_storage_buffer_binding_size} B) < {needed} B for {target} joints; refusing silent CPU skinning fallback"
                ));
            }
            let cap = ((max_storage_buffer_binding_size / motor_bytes) as usize)
                .min(MAX_GPU_SKIN_PALETTE_JOINTS).max(target);
            let alloc = target.next_power_of_two().min(cap).max(target);
            return Ok(Self {
                joint_capacity: alloc as u32,
                backend: SkinPaletteBackendKind::WebGpuStorageBuffer,
                byte_len: (alloc as u64) * motor_bytes,
                tex_width: 0,
                tex_height: 0,
            });
        }
        if max_texture_dimension_2d < BONE_PALETTE_TEX_WIDTH {
            return Err(format!(
                "maxTextureDimension2D ({max_texture_dimension_2d}) < {BONE_PALETTE_TEX_WIDTH} for RGBA32F bone palette"
            ));
        }
        let cap = (BONE_PALETTE_TEX_WIDTH as usize * BONE_PALETTE_TEX_HEIGHT as usize) / 2;
        if target > cap {
            return Err(format!("requested {target} joints exceeds RGBA32F capacity {cap}"));
        }
        Ok(Self {
            joint_capacity: cap as u32,
            backend: SkinPaletteBackendKind::WebGl2Rgba32fTexture,
            byte_len: (BONE_PALETTE_TEX_WIDTH as u64) * (BONE_PALETTE_TEX_HEIGHT as u64) * 16,
            tex_width: BONE_PALETTE_TEX_WIDTH,
            tex_height: BONE_PALETTE_TEX_HEIGHT,
        })
    }
}

#[inline]
pub fn bone_palette_texel_coords(joint_index: u32, tex_width: u32) -> ([u32; 2], [u32; 2]) {
    let w = tex_width.max(1);
    let t0 = joint_index.saturating_mul(2);
    let t1 = t0.saturating_add(1);
    ([t0 % w, t0 / w], [t1 % w, t1 / w])
}

pub fn pack_motors_rgba32f_texels(
    motors: &[GpuSkinMotor32],
    tex_width: u32,
    tex_height: u32,
) -> Result<Vec<[f32; 4]>, String> {
    let total = (tex_width as usize).checked_mul(tex_height as usize)
        .ok_or_else(|| "bone palette texture size overflow".to_string())?;
    let max_j = total / 2;
    if motors.len() > max_j {
        return Err(format!("cannot pack {} joints into {tex_width}x{tex_height} RGBA32F (max {max_j})", motors.len()));
    }
    let mut out = vec![[0.0f32; 4]; total];
    for j in 0..max_j {
        let m = motors.get(j).copied().unwrap_or_else(GpuSkinMotor32::identity);
        let (c0, c1) = bone_palette_texel_coords(j as u32, tex_width);
        out[(c0[1] * tex_width + c0[0]) as usize] = m.r;
        out[(c1[1] * tex_width + c1[0]) as usize] = m.d;
    }
    Ok(out)
}

pub(in crate::render::gpu) struct MeshSkinningGpu {
    pub(super) skinning_buf: etalon::Buffer,
    pub(super) palette_storage_buf: Option<etalon::Buffer>,
    pub(super) palette_tex: Option<etalon::Texture>,
    pub(super) palette_tex_view: Option<etalon::TextureView>,
    pub(super) motors_cpu: Vec<GpuSkinMotor32>,
    pub(super) uniform_cpu: SkinningPaletteUniform,
    pub(super) plan: SkinPalettePlan,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    parity_gpu: Option<SkinMorphParityGpu>,
    pub(super) exoskeletal_cuticle_gpu: Option<ExoskeletalCuticlePipelineGpu>,
    pub(super) slot_buffers: super::slot_buffers::ResidentSlotTable,
    pub(super) last_error: Option<String>,
    palette_uploads: u64,
    palette_resizes: u64,
    vertex_buffer_reuploads: u64,
}

impl MeshSkinningGpu {
    pub(super) fn new(device: &etalon::Device) -> Self {
        let limits = device.limits();
        let plan = SkinPalettePlan::for_limits(
            MIN_REQUIRED_SKIN_PALETTE_JOINTS,
            u64::from(limits.max_storage_buffer_binding_size),
            limits.max_texture_dimension_2d,
        ).unwrap_or_else(|e| panic!("fatal bone palette initialization failure: {e}"));
        let mut uniform_cpu = SkinningPaletteUniform::identity();
        if plan.backend == SkinPaletteBackendKind::WebGl2Rgba32fTexture {
            uniform_cpu.counts_and_flags[3] = plan.tex_width;
        }
        let skinning_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-mesh-skinning-palette-ubo"),
            contents: bytemuck::bytes_of(&uniform_cpu),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let motors_cpu = vec![GpuSkinMotor32::identity(); plan.joint_capacity as usize];
        let (palette_storage_buf, palette_tex, palette_tex_view) = match plan.backend {
            SkinPaletteBackendKind::WebGpuStorageBuffer => (
                Some(device.create_buffer_init(&etalon::util::BufferInitDescriptor {
                    label: Some("portal-mesh-skinning-motors-ssbo"),
                    contents: bytemuck::cast_slice(&motors_cpu),
                    usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
                })),
                None, None,
            ),
            SkinPaletteBackendKind::WebGl2Rgba32fTexture => {
                let tex = device.create_texture(&etalon::TextureDescriptor {
                    label: Some("portal-mesh-bone-palette-rgba32f"),
                    size: etalon::Extent3d { width: plan.tex_width, height: plan.tex_height, depth_or_array_layers: 1 },
                    mip_level_count: 1, sample_count: 1, dimension: etalon::TextureDimension::D2,
                    format: etalon::TextureFormat::Rgba32Float,
                    usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                let view = tex.create_view(&etalon::TextureViewDescriptor::default());
                (None, Some(tex), Some(view))
            }
        };
        Self {
            skinning_buf, palette_storage_buf, palette_tex, palette_tex_view, motors_cpu, uniform_cpu, plan,
            parity_gpu: SkinMorphParityGpu::try_new(device),
            exoskeletal_cuticle_gpu: ExoskeletalCuticlePipelineGpu::try_new(device),
            slot_buffers: super::slot_buffers::ResidentSlotTable::default(),
            last_error: None, palette_uploads: 0, palette_resizes: 0, vertex_buffer_reuploads: 0,
        }
    }

    #[inline] pub(in crate::render::gpu) fn is_active(&self) -> bool {
        self.uniform_cpu.counts_and_flags[0] != 0 || self.uniform_cpu.counts_and_flags[2] > 0
    }
    #[inline] pub(in crate::render::gpu) fn joint_count(&self) -> u32 { self.uniform_cpu.counts_and_flags[1] }
    #[inline] pub(in crate::render::gpu) fn joint_capacity(&self) -> u32 { self.plan.joint_capacity }
    #[inline] pub(in crate::render::gpu) fn morph_count(&self) -> u32 { self.uniform_cpu.counts_and_flags[2] }
    #[inline] pub(in crate::render::gpu) fn record_vertex_buffer_reupload(&mut self) {
        self.vertex_buffer_reuploads = self.vertex_buffer_reuploads.saturating_add(1);
    }

    pub(super) fn create_bind_group(
        &self,
        device: &etalon::Device,
        layout: &etalon::BindGroupLayout,
        model_buf: &etalon::Buffer,
        svt_group1: super::super::material_textures::SvtGroup1Bindings<'_>,
    ) -> etalon::BindGroup {
        let binding2 = match self.plan.backend {
            SkinPaletteBackendKind::WebGpuStorageBuffer => etalon::BindGroupEntry {
                binding: 2,
                resource: self.palette_storage_buf.as_ref().expect("storage palette").as_entire_binding(),
            },
            SkinPaletteBackendKind::WebGl2Rgba32fTexture => etalon::BindGroupEntry {
                binding: 2,
                resource: etalon::BindingResource::TextureView(self.palette_tex_view.as_ref().expect("rgba32f palette")),
            },
        };
        device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-mesh-model-bind"),
            layout,
            entries: &[
                etalon::BindGroupEntry { binding: 0, resource: model_buf.as_entire_binding() },
                etalon::BindGroupEntry { binding: 1, resource: self.skinning_buf.as_entire_binding() },
                binding2,
                etalon::BindGroupEntry { binding: 3, resource: etalon::BindingResource::TextureView(svt_group1.indirection_view) },
                etalon::BindGroupEntry { binding: 4, resource: etalon::BindingResource::TextureView(svt_group1.physical_atlas_view) },
                etalon::BindGroupEntry { binding: 5, resource: etalon::BindingResource::Sampler(svt_group1.atlas_sampler) },
            ],
        })
    }

    fn ensure_joint_capacity(&mut self, device: &etalon::Device, needed: usize) -> Result<bool, String> {
        if needed <= self.plan.joint_capacity as usize { return Ok(false); }
        let limits = device.limits();
        let new_plan = SkinPalettePlan::for_limits(needed, u64::from(limits.max_storage_buffer_binding_size), limits.max_texture_dimension_2d)?;
        self.motors_cpu.resize(new_plan.joint_capacity as usize, GpuSkinMotor32::identity());
        if new_plan.backend == SkinPaletteBackendKind::WebGpuStorageBuffer {
            self.palette_storage_buf = Some(device.create_buffer_init(&etalon::util::BufferInitDescriptor {
                label: Some("portal-mesh-skinning-motors-ssbo"),
                contents: bytemuck::cast_slice(&self.motors_cpu),
                usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
            }));
            self.palette_resizes = self.palette_resizes.saturating_add(1);
            self.plan = new_plan;
            return Ok(true);
        }
        Err(format!("cannot expand WebGL2 RGBA32F bone palette beyond {}", self.plan.joint_capacity))
    }

    pub(in crate::render::gpu) fn reset(&mut self, queue: &etalon::Queue) {
        if self.is_active() {
            self.uniform_cpu = SkinningPaletteUniform::identity();
            if self.plan.backend == SkinPaletteBackendKind::WebGl2Rgba32fTexture {
                self.uniform_cpu.counts_and_flags[3] = self.plan.tex_width;
            }
            self.motors_cpu.fill(GpuSkinMotor32::identity());
            let _ = self.write_all(queue);
        }
        self.last_error = None;
        self.vertex_buffer_reuploads = 0;
    }

    pub(super) fn reset_counters(&mut self) { self.palette_uploads = 0; self.vertex_buffer_reuploads = 0; }

    pub(super) fn write_all(&mut self, queue: &etalon::Queue) -> Result<(), String> {
        let copy_n = self.motors_cpu.len().min(crate::render::skeletal::MAX_GPU_SKIN_UNIFORM_JOINTS);
        self.uniform_cpu.motors[..copy_n].copy_from_slice(&self.motors_cpu[..copy_n]);
        if self.plan.backend == SkinPaletteBackendKind::WebGl2Rgba32fTexture {
            self.uniform_cpu.counts_and_flags[3] = self.plan.tex_width;
        }
        queue.write_buffer(&self.skinning_buf, 0, bytemuck::bytes_of(&self.uniform_cpu));
        match self.plan.backend {
            SkinPaletteBackendKind::WebGpuStorageBuffer => {
                if let Some(buf) = self.palette_storage_buf.as_ref() {
                    queue.write_buffer(buf, 0, bytemuck::cast_slice(&self.motors_cpu));
                }
            }
            SkinPaletteBackendKind::WebGl2Rgba32fTexture => {
                let tex = self.palette_tex.as_ref().ok_or_else(|| "missing bone palette texture".to_string())?;
                let texels = pack_motors_rgba32f_texels(&self.motors_cpu, self.plan.tex_width, self.plan.tex_height)?;
                queue.write_texture(
                    etalon::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: etalon::Origin3d::ZERO, aspect: etalon::TextureAspect::All },
                    bytemuck::cast_slice(&texels),
                    etalon::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.plan.tex_width * 16), rows_per_image: Some(self.plan.tex_height) },
                    etalon::Extent3d { width: self.plan.tex_width, height: self.plan.tex_height, depth_or_array_layers: 1 },
                );
            }
        }
        self.palette_uploads = self.palette_uploads.saturating_add(1);
        Ok(())
    }
}

pub(super) fn create_mesh_model_resources(
    device: &etalon::Device,
    model_buf: &etalon::Buffer,
    svt_group1: super::super::material_textures::SvtGroup1Bindings<'_>,
) -> (etalon::BindGroupLayout, etalon::BindGroup, MeshSkinningGpu) {
    let skinning = MeshSkinningGpu::new(device);
    let binding2_ty = match skinning.plan.backend {
        SkinPaletteBackendKind::WebGpuStorageBuffer => etalon::BindingType::Buffer {
            ty: etalon::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false,
            min_binding_size: std::num::NonZeroU64::new(std::mem::size_of::<GpuSkinMotor32>() as u64),
        },
        SkinPaletteBackendKind::WebGl2Rgba32fTexture => etalon::BindingType::Texture {
            sample_type: etalon::TextureSampleType::Float { filterable: false },
            view_dimension: etalon::TextureViewDimension::D2, multisampled: false,
        },
    };
    let ubo = |binding, sz| etalon::BindGroupLayoutEntry {
        binding, visibility: etalon::ShaderStages::VERTEX, count: None,
        ty: etalon::BindingType::Buffer { ty: etalon::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: std::num::NonZeroU64::new(sz) },
    };
    let svt_entries = super::super::material_textures::svt_group1_layout_entries();
    let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-mesh-model-layout"),
        entries: &[
            ubo(0, 64),
            ubo(1, std::mem::size_of::<SkinningPaletteUniform>() as u64),
            etalon::BindGroupLayoutEntry { binding: 2, visibility: etalon::ShaderStages::VERTEX, ty: binding2_ty, count: None },
            svt_entries[0],
            svt_entries[1],
            svt_entries[2],
        ],
    });
    let bind = skinning.create_bind_group(device, &layout, model_buf, svt_group1);
    (layout, bind, skinning)
}

impl PortalGpu {
    #[allow(clippy::too_many_arguments)]
    pub fn upload_skinned_mesh_with_materials(
        &mut self, positions: &[[f32; 3]], colors: &[[f32; 4]],
        authored_normals: Option<&[[f32; 3]]>, authored_tangents: Option<&[[f32; 4]]>,
        texture_coordinates_0: Option<&[[f32; 2]]>, skin_morph: &[GpuSkinMorphVertex],
        indices: &[u32], materials: &[MaterialRecord], ranges: &[SubmeshRange],
    ) -> Result<u32, String> {
        let tris = self.upload_mesh_internal(
            positions, colors, authored_normals, authored_tangents,
            texture_coordinates_0, Some(skin_morph), indices, materials, ranges,
        )?;
        self.skinning.reset_counters();
        Ok(tris)
    }

    pub fn upload_glb_scene_asset(
        &mut self, asset: &GlbSceneAsset, clip_index: Option<usize>, time_s: f32,
    ) -> Result<GlbEvaluatedPose, String> {
        let flat_indices: Vec<u32> = asset.mesh.triangles.iter().flat_map(|t| t.iter().copied()).collect();
        let skin_morph = asset.build_gpu_skin_morph_vertices();
        self.upload_skinned_mesh_with_materials(
            &asset.mesh.positions, &[], Some(&asset.normals), Some(&asset.tangents),
            asset.texcoords_0.as_deref(), &skin_morph, &flat_indices, &asset.materials, &asset.submeshes,
        )?;
        let pose = evaluate_glb_scene_pose(asset, clip_index, time_s);
        self.try_set_rig_motor_palette_f64(&pose.skin_motors)?;
        self.set_morph_weights(&pose.morph_weights);
        Ok(pose)
    }

    pub fn try_set_rig_motor_palette_f64(&mut self, skin_motors: &[Motor]) -> Result<(), String> {
        let packed: Vec<GpuSkinMotor32> = skin_motors.iter().map(GpuSkinMotor32::from_motor).collect();
        self.try_set_rig_motor_palette_gpu(&packed)
    }

    pub fn try_set_rig_motor_palette_gpu(&mut self, motors: &[GpuSkinMotor32]) -> Result<(), String> {
        if self.skinning.ensure_joint_capacity(&self.device, motors.len())? {
            let svt_g1 = self.svt_group1_bindings();
            self.mesh_model_bind = self.skinning.create_bind_group(&self.device, &self.mesh_model_layout, &self.model_buf, svt_g1);
        }
        let n = motors.len();
        self.skinning.motors_cpu[..n].copy_from_slice(motors);
        self.skinning.motors_cpu[n..].fill(GpuSkinMotor32::identity());
        self.skinning.uniform_cpu.counts_and_flags[0] = u32::from(n > 0);
        self.skinning.uniform_cpu.counts_and_flags[1] = n as u32;
        self.skinning.write_all(&self.queue)?;
        self.skinning.last_error = None;
        self.mark_dynamic_shadow_dirty(); self.local_shadow_dirty = true; self.ao_history_valid = false;
        Ok(())
    }

    pub fn set_rig_motor_palette_f64(&mut self, skin_motors: &[Motor]) {
        if let Err(err) = self.try_set_rig_motor_palette_f64(skin_motors) {
            self.skinning.last_error = Some(err.clone());
            panic!("GPU skinning palette upload failed: {err}");
        }
    }

    pub fn set_rig_motor_palette_gpu(&mut self, motors: &[GpuSkinMotor32]) {
        if let Err(err) = self.try_set_rig_motor_palette_gpu(motors) {
            self.skinning.last_error = Some(err.clone());
            panic!("GPU skinning palette upload failed: {err}");
        }
    }

    pub fn try_stage_rig_motor_palette_slice_f64(
        &mut self, joint_offset: usize, total_scene_joints: usize, skin_motors: &[Motor],
    ) -> Result<(), String> {
        if skin_motors.is_empty() { return Ok(()); }
        let end = joint_offset.checked_add(skin_motors.len()).ok_or_else(|| "joint palette offset overflow".to_string())?;
        let needed = total_scene_joints.max(end);
        if self.skinning.ensure_joint_capacity(&self.device, needed)? {
            let svt_g1 = self.svt_group1_bindings();
            self.mesh_model_bind = self.skinning.create_bind_group(&self.device, &self.mesh_model_layout, &self.model_buf, svt_g1);
        }
        for (dst, motor) in self.skinning.motors_cpu[joint_offset..end].iter_mut().zip(skin_motors.iter()) {
            *dst = GpuSkinMotor32::from_motor(motor);
        }
        self.skinning.uniform_cpu.counts_and_flags[0] = 1;
        self.skinning.uniform_cpu.counts_and_flags[1] = self.skinning.uniform_cpu.counts_and_flags[1].max(needed as u32);
        Ok(())
    }

    pub fn stage_rig_motor_palette_slice_f64(
        &mut self, joint_offset: usize, total_scene_joints: usize, skin_motors: &[Motor],
    ) -> bool {
        self.try_stage_rig_motor_palette_slice_f64(joint_offset, total_scene_joints, skin_motors)
            .map_err(|err| { self.skinning.last_error = Some(err); }).is_ok()
    }

    pub fn try_flush_rig_motor_palette(&mut self) -> Result<(), String> {
        self.skinning.write_all(&self.queue)?;
        self.mark_dynamic_shadow_dirty(); self.local_shadow_dirty = true; self.ao_history_valid = false;
        Ok(())
    }

    pub fn flush_rig_motor_palette(&mut self) {
        if let Err(err) = self.try_flush_rig_motor_palette() {
            self.skinning.last_error = Some(err.clone());
            panic!("GPU skinning palette flush failed: {err}");
        }
    }

    pub fn set_morph_weights(&mut self, weights: &[f32]) {
        self.skinning.uniform_cpu.set_morph_weights(weights);
        let _ = self.skinning.write_all(&self.queue);
        self.mark_dynamic_shadow_dirty(); self.local_shadow_dirty = true; self.ao_history_valid = false;
    }

    pub fn clear_skinning(&mut self) {
        self.skinning.reset(&self.queue);
        self.mark_dynamic_shadow_dirty(); self.local_shadow_dirty = true;
    }

    pub fn gpu_skinning_active(&self) -> bool { self.skinning.is_active() }
    pub fn gpu_skin_motors(&self) -> &[GpuSkinMotor32] { &self.skinning.motors_cpu }
    pub fn exoskeletal_cuticle_compute_available(&self) -> bool { self.skinning.exoskeletal_cuticle_gpu.is_some() }
    pub fn skinning_last_error(&self) -> Option<&str> { self.skinning.last_error.as_deref() }
    pub fn skinning_joint_capacity(&self) -> u32 { self.skinning.joint_capacity() }
    pub fn skinning_backend_kind(&self) -> SkinPaletteBackendKind { self.skinning.plan.backend }
    pub fn skinning_telemetry(&self) -> (bool, u32, u32, u64, u64) {
        (self.skinning.is_active(), self.skinning.joint_count(), self.skinning.morph_count(),
         self.skinning.palette_uploads, self.skinning.vertex_buffer_reuploads)
    }

    /// Returns `(active, backend_str, palette_tex_dims, joint_count, cpu_fallback)` reflecting actual GPU uploads.
    pub fn skl2_skinning_telemetry_summary(&self) -> (bool, &'static str, [u32; 2], usize, bool) {
        let joint_count = self.skinning.joint_count() as usize;
        let active =
            self.skinning.is_active() && self.skinning.palette_uploads > 0 && joint_count > 0;
        let (backend, tex_dims) = match self.skinning.plan.backend {
            SkinPaletteBackendKind::WebGpuStorageBuffer => ("webgpu_ssbo", [0, 0]),
            SkinPaletteBackendKind::WebGl2Rgba32fTexture => (
                "webgl2_rgba32f_texture",
                [self.skinning.plan.tex_width, self.skinning.plan.tex_height],
            ),
        };
        let cpu_fallback = !active && self.skinning.vertex_buffer_reuploads > 0;
        (active, backend, tex_dims, joint_count, cpu_fallback)
    }

    /// Dispatches `etalon_render::skeletal::ExoskeletalCuticlePipelineGpu` over live hinges.
    pub fn dispatch_exoskeletal_cuticle_hinges(&mut self, hinges: &[ExoHingeGpu], dt_s: f32) -> Result<u32, String> {
        if hinges.is_empty() || !dt_s.is_finite() || dt_s <= 0.0 { return Ok(0); }
        let Some(exo) = self.skinning.exoskeletal_cuticle_gpu.as_ref() else {
            return Err("exoskeletal cuticle compute pipeline unavailable".into());
        };
        let params = ExoParamsGpu { hinge_count: hinges.len() as u32, dt: dt_s, _pad0: 0, _pad1: 0 };
        let ubo = self.device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("exo-cuticle-params"), contents: bytemuck::bytes_of(&params), usage: etalon::BufferUsages::UNIFORM,
        });
        let ssbo = self.device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("exo-cuticle-hinges"), contents: bytemuck::cast_slice(hinges), usage: etalon::BufferUsages::STORAGE,
        });
        let bg = self.device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("exo-cuticle-bg"), layout: &exo.bind_group_layout,
            entries: &[etalon::BindGroupEntry { binding: 0, resource: ubo.as_entire_binding() }, etalon::BindGroupEntry { binding: 1, resource: ssbo.as_entire_binding() }],
        });
        let mut enc = self.device.create_command_encoder(&etalon::CommandEncoderDescriptor { label: Some("exo-cuticle-enc") });
        exo.dispatch(&mut enc, &bg, params.hinge_count);
        self.queue.submit(Some(enc.finish()));
        Ok(params.hinge_count)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn verify_gpu_skinning_parity(&self) -> Result<(Vec<[f32; 3]>, Vec<[f32; 3]>), String> {
        let mesh = self.mesh.as_ref().ok_or_else(|| "no resident mesh for GPU skinning parity".to_string())?;
        let parity = self.skinning.parity_gpu.as_ref().ok_or_else(|| "compute shaders unavailable for GPU skinning parity".to_string())?;
        parity.evaluate_on_gpu(&self.device, &self.queue, &self.skinning.uniform_cpu,
            &mesh.vertex_buf, &mesh.normal_buf, &mesh.skin_morph_buf, mesh.vertex_count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_2048_joints_packs_and_indexes_rgba32f_without_truncation() {
        let plan = SkinPalettePlan::for_limits(2_048, 0, 2_048).unwrap();
        assert_eq!(plan.backend, SkinPaletteBackendKind::WebGl2Rgba32fTexture);
        assert_eq!((plan.tex_width, plan.tex_height), (256, 32));
        let motors: Vec<GpuSkinMotor32> = (0..2_048u32)
            .map(|i| GpuSkinMotor32 { r: [1.0, i as f32, (i * 2) as f32, 0.5], d: [0.0, -(i as f32), 0.25, (i + 7) as f32] })
            .collect();
        let texels = pack_motors_rgba32f_texels(&motors, plan.tex_width, plan.tex_height).unwrap();
        for idx in [0u32, 127, 128, 1_024, 2_047] {
            let (c0, c1) = bone_palette_texel_coords(idx, plan.tex_width);
            assert_eq!(texels[(c0[1] * plan.tex_width + c0[0]) as usize], motors[idx as usize].r);
            assert_eq!(texels[(c1[1] * plan.tex_width + c1[0]) as usize], motors[idx as usize].d);
        }
    }

    #[test]
    fn palette_fails_loudly_when_adapter_cannot_allocate_or_exceeds_max() {
        assert!(SkinPalettePlan::for_limits(2_048, 4_096, 2_048).unwrap_err().contains("refusing silent CPU skinning fallback"));
        assert!(SkinPalettePlan::for_limits(2_048, 0, 128).unwrap_err().contains("maxTextureDimension2D"));
        assert!(SkinPalettePlan::for_limits(4_097, 1 << 24, 4_096).is_err());
    }
}
