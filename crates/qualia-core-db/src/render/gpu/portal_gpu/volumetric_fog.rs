// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! WP-SOTA-16 Tier-Adaptive Froxel Volumetric Fog & Sky-Synced Aerial Perspective Runtime
//! (`froxel_volumetric_fog.wgsl`). Supports `160x90x64` (`H3-H6`), `64x36x24` (`H2`), and clean
//! bypass on `H0-H1`.

use etalon::util::DeviceExt;
#[cfg(not(target_arch = "wasm32"))]
use etalon_render::ReadbackChannelKind;
use etalon_render::{
    FroxelFogUniform, FroxelHardwareTier, FroxelSunShadowUniform, FROXEL_VOLUMETRIC_FOG_WGSL,
};

use super::volumetric_fog_composite::FroxelCompositeGpu;
pub use super::volumetric_fog_plume::{
    FogPlumeSource, FroxelLocalEmitterGpu, FroxelLocalEmitterUniformGpu, WindAdvectionSnapshot,
};
use super::volumetric_fog_plume::{
    create_froxel_fog_layout, plume_volume_dims_for_tier, tier_enables_volumetric_fog,
    upload_plume_volume_3d,
};

/// Pass telemetry recorded into `RenderPassTrace` for `volumetric_fog_pass`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VolumetricFogPassSummary {
    pub dispatches: u64,
    pub composite_draws: u64,
    pub dims: [u32; 3],
    pub tier_level: u8,
}

struct FroxelVolumeResources {
    tier: FroxelHardwareTier,
    dims: [u32; 3],
    uniform_buf: etalon::Buffer,
    sun_cascade_buf: etalon::Buffer,
    local_emitter_buf: etalon::Buffer,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    froxel_tex: etalon::Texture,
    froxel_storage_view: etalon::TextureView,
    froxel_sampled_view: etalon::TextureView,
    plume_tex: etalon::Texture,
    plume_dims: [u32; 3],
    plume_view: etalon::TextureView,
    plume_sampler: etalon::Sampler,
}

pub(crate) struct VolumetricFogGpu {
    layout: Option<etalon::BindGroupLayout>,
    pipeline: Option<etalon::ComputePipeline>,
    composite: Option<FroxelCompositeGpu>,
    resources: Option<FroxelVolumeResources>,
    enabled: bool,
    explicit_uniform: bool,
    plume_dirty: bool,
    plume_uploaded: bool,
    ambient_plume_density: f32,
    plume_sources: Vec<FogPlumeSource>,
    tier: FroxelHardwareTier,
    uniform: FroxelFogUniform,
    sun_cascade: FroxelSunShadowUniform,
    local_emitters: FroxelLocalEmitterUniformGpu,
    last_summary: Option<VolumetricFogPassSummary>,
}

impl VolumetricFogGpu {
    pub(crate) fn new(
        device: &etalon::Device,
        sdr_format: etalon::TextureFormat,
        hdr_format: Option<etalon::TextureFormat>,
    ) -> Self {
        let compute_ok = device.limits().max_compute_workgroups_per_dimension > 0;
        let uniform = FroxelFogUniform::sky_synced_default(FroxelHardwareTier::H3)
            .expect("H3 default froxel uniform");
        let sun_cascade = FroxelSunShadowUniform {
            light_view_proj: [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
            params: [0.0, 1.0 / 2048.0, 0.002, 0.08],
        };
        if !compute_ok {
            return Self {
                layout: None,
                pipeline: None,
                composite: None,
                resources: None,
                enabled: false,
                explicit_uniform: false,
                plume_dirty: true,
                plume_uploaded: false,
                ambient_plume_density: 0.18,
                plume_sources: Vec::new(),
                tier: FroxelHardwareTier::H3,
                uniform,
                sun_cascade,
                local_emitters: FroxelLocalEmitterUniformGpu::default(),
                last_summary: None,
            };
        }
        let composite = Some(FroxelCompositeGpu::new(device, sdr_format, hdr_format));
        let layout = create_froxel_fog_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-froxel-fog-pipeline-layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-froxel-fog-shader"),
            source: etalon::ShaderSource::Wgsl(FROXEL_VOLUMETRIC_FOG_WGSL.into()),
        });
        let pipeline = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
            label: Some("portal-froxel-fog-pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("integrate_froxel_volume"),
            compilation_options: etalon::PipelineCompilationOptions::default(),
            cache: None,
        });
        Self {
            layout: Some(layout),
            pipeline: Some(pipeline),
            composite,
            resources: None,
            enabled: false,
            explicit_uniform: false,
            plume_dirty: true,
            plume_uploaded: false,
            ambient_plume_density: 0.18,
            plume_sources: Vec::new(),
            tier: FroxelHardwareTier::H3,
            uniform,
            sun_cascade,
            local_emitters: FroxelLocalEmitterUniformGpu::default(),
            last_summary: None,
        }
    }

    pub(crate) fn is_enabled(&self) -> bool {
        self.enabled
    }

    #[allow(dead_code)]
    pub(crate) fn plume_uploaded(&self) -> bool {
        self.plume_uploaded
    }

    pub(crate) fn set_plume_sources(&mut self, sources: &[FogPlumeSource]) {
        self.plume_sources = sources.to_vec();
        self.plume_dirty = true;
    }

    pub(crate) fn sync_camera(&mut self, inv_view_proj: [[f32; 4]; 4], eye: [f32; 3], near_m: f32) {
        self.uniform.inv_view_proj = inv_view_proj;
        self.uniform.camera_pos_near = [eye[0], eye[1], eye[2], near_m.max(0.01)];
    }

    pub(crate) fn set_local_emitters(&mut self, emitters: &[FroxelLocalEmitterGpu]) {
        self.local_emitters = FroxelLocalEmitterUniformGpu::from_slice(emitters);
        if self.local_emitters.counts_and_pad[0] > 0 {
            self.uniform.grid_dims_flags[3] |= 0b100;
        } else {
            self.uniform.grid_dims_flags[3] &= !0b100;
        }
    }

    fn ensure_resources(&mut self, device: &etalon::Device, tier: FroxelHardwareTier) -> bool {
        let Some(dims) = tier.froxel_dimensions() else {
            self.resources = None;
            return false;
        };
        if self
            .resources
            .as_ref()
            .is_some_and(|r| r.tier == tier && r.dims == dims)
        {
            return true;
        }
        let uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-froxel-fog-uniform"),
            contents: bytemuck::bytes_of(&self.uniform),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let sun_cascade_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-froxel-sun-cascade"),
            contents: bytemuck::bytes_of(&self.sun_cascade),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let local_emitter_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-froxel-local-emitters"),
            contents: bytemuck::bytes_of(&self.local_emitters),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let froxel_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-froxel-volume-3d"),
            size: etalon::Extent3d {
                width: dims[0],
                height: dims[1],
                depth_or_array_layers: dims[2],
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D3,
            format: etalon::TextureFormat::Rgba16Float,
            usage: etalon::TextureUsages::STORAGE_BINDING
                | etalon::TextureUsages::TEXTURE_BINDING
                | etalon::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let froxel_storage_view = froxel_tex.create_view(&etalon::TextureViewDescriptor::default());
        let froxel_sampled_view = froxel_tex.create_view(&etalon::TextureViewDescriptor::default());
        let plume_dims = plume_volume_dims_for_tier(tier);
        let plume_tex = device.create_texture(&etalon::TextureDescriptor {
            label: Some("portal-froxel-wind-plume-3d"),
            size: etalon::Extent3d {
                width: plume_dims[0],
                height: plume_dims[1],
                depth_or_array_layers: plume_dims[2],
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: etalon::TextureDimension::D3,
            format: etalon::TextureFormat::Rgba8Unorm,
            usage: etalon::TextureUsages::TEXTURE_BINDING | etalon::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let plume_view = plume_tex.create_view(&etalon::TextureViewDescriptor::default());
        let plume_sampler = device.create_sampler(&etalon::SamplerDescriptor {
            label: Some("portal-froxel-plume-sampler"),
            address_mode_u: etalon::AddressMode::ClampToEdge,
            address_mode_v: etalon::AddressMode::ClampToEdge,
            address_mode_w: etalon::AddressMode::ClampToEdge,
            mag_filter: etalon::FilterMode::Linear,
            min_filter: etalon::FilterMode::Linear,
            mipmap_filter: etalon::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        self.plume_dirty = true;
        self.plume_uploaded = false;
        self.resources = Some(FroxelVolumeResources {
            tier,
            dims,
            uniform_buf,
            sun_cascade_buf,
            local_emitter_buf,
            froxel_tex,
            froxel_storage_view,
            froxel_sampled_view,
            plume_tex,
            plume_dims,
            plume_view,
            plume_sampler,
        });
        true
    }

    pub(crate) fn configure(
        &mut self,
        device: &etalon::Device,
        tier: FroxelHardwareTier,
        mut uniform: FroxelFogUniform,
        sun_cascade: FroxelSunShadowUniform,
    ) -> Result<(), String> {
        self.tier = tier;
        let Some(dims) = tier.froxel_dimensions() else {
            self.enabled = false;
            self.explicit_uniform = false;
            self.resources = None;
            return Ok(());
        };
        uniform.grid_dims_flags[..3].copy_from_slice(&dims);
        uniform
            .validate()
            .map_err(|e| format!("invalid FroxelFogUniform: {e:?}"))?;
        self.uniform = uniform;
        self.sun_cascade = sun_cascade;
        self.explicit_uniform = true;
        self.enabled = self.pipeline.is_some() && self.ensure_resources(device, tier);
        Ok(())
    }

    /// Applies `tier` directly: enables froxel volumetric fog on `H2`–`H6` (allocating tier-sized
    /// 3D froxel + plume volumes) and disables cleanly on `H0`–`H1`.
    pub(crate) fn apply_tier(&mut self, device: &etalon::Device, tier: FroxelHardwareTier) {
        self.tier = tier;
        let enable_volumetric_fog = tier_enables_volumetric_fog(tier);
        let Some(dims) = tier.froxel_dimensions() else {
            self.enabled = false;
            self.resources = None;
            return;
        };
        if !self.explicit_uniform {
            if let Some(mut default_u) = FroxelFogUniform::sky_synced_default(tier) {
                default_u.grid_dims_flags[3] |= 0b11;
                if default_u.ambient_sky_plume[3] <= 0.0 {
                    default_u.ambient_sky_plume[3] = self.ambient_plume_density;
                }
                self.uniform = default_u;
            }
        }
        self.uniform.grid_dims_flags[..3].copy_from_slice(&dims);
        self.enabled =
            enable_volumetric_fog && self.pipeline.is_some() && self.ensure_resources(device, tier);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn record_pass(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        shadow_view: &etalon::TextureView,
        shadow_sampler: &etalon::Sampler,
        live_csm0_view_proj: Option<[[f32; 4]; 4]>,
        wind_snapshot: Option<WindAdvectionSnapshot>,
    ) -> Option<VolumetricFogPassSummary> {
        if !self.enabled {
            return None;
        }
        let pipeline = self.pipeline.as_ref()?;
        let layout = self.layout.as_ref()?;
        let res = self.resources.as_ref()?;
        let [wg_x, wg_y, wg_z] = res.tier.dispatch_workgroups()?;
        if let Some(csm0) = live_csm0_view_proj {
            self.sun_cascade.light_view_proj = csm0;
            self.sun_cascade.params[0] = 1.0;
        }
        if let Some(w) = wind_snapshot.filter(|w| w.active) {
            self.uniform.wind_vel_time =
                [w.velocity_m_s[0], w.velocity_m_s[1], w.velocity_m_s[2], w.time_s];
            let max_ext = w.extent_m[0].max(w.extent_m[1]).max(w.extent_m[2]).max(1.0);
            self.uniform.wind_origin_inv = [w.origin_m[0], w.origin_m[1], w.origin_m[2], 1.0 / max_ext];
            if !self.explicit_uniform {
                self.uniform.grid_dims_flags[3] |= 0b10;
            }
            self.plume_dirty = true;
        }
        if self.plume_dirty || !self.plume_uploaded {
            upload_plume_volume_3d(
                queue,
                &res.plume_tex,
                res.plume_dims,
                self.ambient_plume_density,
                wind_snapshot,
                &self.plume_sources,
            );
            self.plume_dirty = false;
            self.plume_uploaded = true;
        }
        queue.write_buffer(&res.uniform_buf, 0, bytemuck::bytes_of(&self.uniform));
        queue.write_buffer(
            &res.sun_cascade_buf,
            0,
            bytemuck::bytes_of(&self.sun_cascade),
        );
        queue.write_buffer(
            &res.local_emitter_buf,
            0,
            bytemuck::bytes_of(&self.local_emitters),
        );
        let bind_group = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-froxel-fog-bind"),
            layout,
            entries: &[
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: res.uniform_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: res.sun_cascade_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 2,
                    resource: etalon::BindingResource::TextureView(shadow_view),
                },
                etalon::BindGroupEntry {
                    binding: 3,
                    resource: etalon::BindingResource::Sampler(shadow_sampler),
                },
                etalon::BindGroupEntry {
                    binding: 4,
                    resource: etalon::BindingResource::TextureView(&res.plume_view),
                },
                etalon::BindGroupEntry {
                    binding: 5,
                    resource: etalon::BindingResource::Sampler(&res.plume_sampler),
                },
                etalon::BindGroupEntry {
                    binding: 6,
                    resource: etalon::BindingResource::TextureView(&res.froxel_storage_view),
                },
                etalon::BindGroupEntry {
                    binding: 7,
                    resource: res.local_emitter_buf.as_entire_binding(),
                },
            ],
        });
        {
            let mut cpass = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                label: Some("portal-froxel-volumetric-fog"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(pipeline);
            cpass.set_bind_group(0, &bind_group, &[]);
            cpass.dispatch_workgroups(wg_x, wg_y, wg_z);
        }
        let summary = VolumetricFogPassSummary {
            dispatches: u64::from(wg_x) * u64::from(wg_y) * u64::from(wg_z),
            composite_draws: 0,
            dims: res.dims,
            tier_level: res.tier as u8,
        };
        self.last_summary = Some(summary);
        Some(summary)
    }

    pub(crate) fn record_composite(
        &mut self,
        device: &etalon::Device,
        encoder: &mut etalon::CommandEncoder,
        scene_depth_view: &etalon::TextureView,
        target_view: &etalon::TextureView,
        use_hdr_target: bool,
    ) -> u64 {
        if !self.enabled {
            return 0;
        }
        let Some(res) = self.resources.as_ref() else {
            return 0;
        };
        let Some(composite) = self.composite.as_ref() else {
            return 0;
        };
        let draws = composite.record(
            device,
            encoder,
            &res.uniform_buf,
            &res.froxel_sampled_view,
            &res.plume_sampler,
            scene_depth_view,
            target_view,
            use_hdr_target,
        );
        if let Some(s) = self.last_summary.as_mut() {
            s.composite_draws = draws;
        }
        draws
    }

    /// Reads one `(x, y)` column `(0..nz)` of `Rgba16Float` froxels cleanly for probe verification.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn readback_column(
        &self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        pool: &mut etalon_render::ReadbackStagingPool,
        frame_index: u64,
        x: u32,
        y: u32,
    ) -> Result<Vec<[f32; 4]>, String> {
        let res = self.resources.as_ref().ok_or_else(|| "froxel volumetric fog not allocated".to_string())?;
        let [nx, ny, nz] = res.dims;
        if x >= nx || y >= ny {
            return Err(format!("froxel column ({x},{y}) out of ({nx},{ny})"));
        }
        // Copy one 1x1xnz column (nz * 256 bytes padded rows -> <= 16 KiB <= 21 KiB slot limit).
        let bytes_per_row = 256u32;
        let total_bytes = u64::from(bytes_per_row) * u64::from(nz);
        let slot = pool
            .ring_mut()
            .acquire_write_slot(frame_index, total_bytes, ReadbackChannelKind::CompactReduction)
            .map_err(|e| format!("froxel readback slot error: {e:?}"))?;
        let dst = pool.slot_buffer(slot).map_err(|e| format!("froxel slot buffer error: {e:?}"))?;
        let mut enc = device.create_command_encoder(&etalon::CommandEncoderDescriptor { label: Some("portal-froxel-col-readback") });
        enc.copy_texture_to_buffer(
            etalon::TexelCopyTextureInfo { texture: &res.froxel_tex, mip_level: 0, origin: etalon::Origin3d { x, y, z: 0 }, aspect: etalon::TextureAspect::All },
            etalon::TexelCopyBufferInfo { buffer: dst, layout: etalon::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bytes_per_row), rows_per_image: Some(1) } },
            etalon::Extent3d { width: 1, height: 1, depth_or_array_layers: nz },
        );
        queue.submit(Some(enc.finish()));
        let raw = super::sota16_bundle::finish_pool_slot_blocking(device, pool, slot, total_bytes)?;
        let mut out = Vec::with_capacity(nz as usize);
        for z in 0..nz as usize {
            let off = z * (bytes_per_row as usize);
            let h = |k: usize| {
                half::f16::from_le_bytes([raw[off + k * 2], raw[off + k * 2 + 1]]).to_f32()
            };
            out.push([h(0), h(1), h(2), h(3)]);
        }
        Ok(out)
    }
}
