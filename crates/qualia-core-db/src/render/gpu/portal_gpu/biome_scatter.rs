//! GPU-driven terrain-grounded Bézier grass scatter compute + `draw_indexed_indirect` render
//! pipeline (`WP-SOTA-10`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use etalon::util::DeviceExt;
use etalon_render::biome_scatter::{
    build_grass_blade_geometry, cpu_scatter_grass_blades, BiomeGrassScatterGpu, BiomeGrassStats,
    BiomeWindUniformGpu, EcotopeGpuPatchGpu, GrassBladeInstance, GrassBladeSegmentVertex,
    GrassScatterConfig, GrassScatterUniformGpu,
};
#[cfg(not(target_arch = "wasm32"))]
use etalon_render::indirect_cull::DrawIndexedIndirectCommand;
use etalon_render::shaders::BIOME_GRASS_WGSL;

use super::super::{depth_stencil_state, PortalGpu, HDR_FORMAT};

const MAX_BIOME_GRASS_BLADES: usize = 65_536;
const MAX_TERRAIN_SCATTER_SAMPLES: u32 = 16_384;

fn grass_segment_layout() -> etalon::VertexBufferLayout<'static> {
    const ATTRS: [etalon::VertexAttribute; 2] = [
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x2,
            offset: 0,
            shader_location: 0,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x2,
            offset: 8,
            shader_location: 1,
        },
    ];
    etalon::VertexBufferLayout {
        array_stride: std::mem::size_of::<GrassBladeSegmentVertex>() as u64,
        step_mode: etalon::VertexStepMode::Vertex,
        attributes: &ATTRS,
    }
}

fn grass_instance_layout() -> etalon::VertexBufferLayout<'static> {
    const ATTRS: [etalon::VertexAttribute; 3] = [
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 0,
            shader_location: 2,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 16,
            shader_location: 3,
        },
        etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 32,
            shader_location: 4,
        },
    ];
    etalon::VertexBufferLayout {
        array_stride: std::mem::size_of::<GrassBladeInstance>() as u64,
        step_mode: etalon::VertexStepMode::Instance,
        attributes: &ATTRS,
    }
}

fn create_grass_pipeline(
    device: &etalon::Device,
    layout: &etalon::PipelineLayout,
    module: &etalon::ShaderModule,
    format: etalon::TextureFormat,
    label: &str,
    reverse_z: bool,
) -> etalon::RenderPipeline {
    let mut ds = depth_stencil_state(etalon::TextureFormat::Depth32Float);
    if reverse_z {
        ds.depth_compare = Some(etalon::CompareFunction::GreaterEqual);
    }
    device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: etalon::VertexState {
            module,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[Some(grass_segment_layout()), Some(grass_instance_layout())],
        },
        fragment: Some(etalon::FragmentState {
            module,
            entry_point: Some("fragment_main"),
            compilation_options: Default::default(),
            targets: &[Some(etalon::ColorTargetState {
                format,
                blend: None,
                write_mask: etalon::ColorWrites::ALL,
            })],
        }),
        primitive: etalon::PrimitiveState {
            topology: etalon::PrimitiveTopology::TriangleList,
            front_face: etalon::FrontFace::Ccw,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(ds),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub(in crate::render::gpu) struct BiomeGrassGpu {
    gpu_scatter: Option<BiomeGrassScatterGpu>,
    scatter_uniform: Option<GrassScatterUniformGpu>,
    gpu_scatter_active: bool,
    pipeline_sdr: etalon::RenderPipeline,
    pipeline_hdr: Option<etalon::RenderPipeline>,
    pipeline_sdr_rev_z: etalon::RenderPipeline,
    pipeline_hdr_rev_z: Option<etalon::RenderPipeline>,
    wind_buf: etalon::Buffer,
    wind_bind: etalon::BindGroup,
    blade_vertex_buf: etalon::Buffer,
    blade_index_buf: etalon::Buffer,
    blade_index_count: u32,
    cpu_instance_buf: Option<etalon::Buffer>,
    cpu_blade_count: u32,
    wind_uniform: BiomeWindUniformGpu,
    stats: BiomeGrassStats,
}

impl BiomeGrassGpu {
    pub(in crate::render::gpu) fn new(
        device: &etalon::Device,
        color_format: etalon::TextureFormat,
        hdr_enabled: bool,
        mesh_frame_layout: &etalon::BindGroupLayout,
        has_wind_grid: bool,
    ) -> Self {
        let gpu_scatter = BiomeGrassScatterGpu::try_new(
            device, MAX_BIOME_GRASS_BLADES as u32, MAX_TERRAIN_SCATTER_SAMPLES,
        );
        let wind_layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-biome-grass-wind-layout"),
            entries: &[etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::VERTEX_FRAGMENT,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: etalon::BufferSize::new(std::mem::size_of::<BiomeWindUniformGpu>() as u64),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-biome-grass-pipeline-layout"),
            bind_group_layouts: &[Some(mesh_frame_layout), Some(&wind_layout)],
            immediate_size: 0,
        });
        let grass_wgsl: std::borrow::Cow<'_, str> = if has_wind_grid {
            BIOME_GRASS_WGSL.into()
        } else {
            let normalized = BIOME_GRASS_WGSL.replace("\r\n", "\n");
            let stripped = normalized
                .replace("@group(0) @binding(18) var<storage, read> wind_grid_buf: array<vec4<f32>>;", "")
                .replace(
                    "if (arrayLength(&wind_grid_buf) < 2048u) {\n        return atmosphere.wind_vel_gust.xyz;\n    }",
                    "return atmosphere.wind_vel_gust.xyz;",
                )
                .replace("return wind_grid_buf[idx].xyz;", "return atmosphere.wind_vel_gust.xyz;");
            debug_assert!(
                !stripped.contains("arrayLength(&wind_grid_buf)")
                    && !stripped.contains("wind_grid_buf[")
                    && !stripped.contains("var<storage, read> wind_grid_buf"),
                "biome_grass.wgsl still references wind_grid_buf when has_wind_grid=false"
            );
            stripped.into()
        };
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-biome-grass-wgsl"),
            source: etalon::ShaderSource::Wgsl(grass_wgsl),
        });
        let pipeline_sdr = create_grass_pipeline(device, &pipeline_layout, &shader, color_format, "portal-biome-grass-sdr", false);
        let pipeline_hdr = hdr_enabled.then(|| create_grass_pipeline(device, &pipeline_layout, &shader, HDR_FORMAT, "portal-biome-grass-hdr", false));
        let pipeline_sdr_rev_z = create_grass_pipeline(device, &pipeline_layout, &shader, color_format, "portal-biome-grass-sdr-rev-z", true);
        let pipeline_hdr_rev_z = hdr_enabled.then(|| create_grass_pipeline(device, &pipeline_layout, &shader, HDR_FORMAT, "portal-biome-grass-hdr-rev-z", true));
        let wind_uniform = BiomeWindUniformGpu::default();
        let wind_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-biome-grass-wind-buf"),
            contents: bytemuck::bytes_of(&wind_uniform),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let wind_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-biome-grass-wind-bind"),
            layout: &wind_layout,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: wind_buf.as_entire_binding(),
            }],
        });
        let (verts, indices) = build_grass_blade_geometry();
        let blade_vertex_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-biome-grass-blade-vb"),
            contents: bytemuck::cast_slice(&verts),
            usage: etalon::BufferUsages::VERTEX,
        });
        let blade_index_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-biome-grass-blade-ib"),
            contents: bytemuck::cast_slice(&indices),
            usage: etalon::BufferUsages::INDEX,
        });
        Self {
            gpu_scatter,
            scatter_uniform: None,
            gpu_scatter_active: false,
            pipeline_sdr,
            pipeline_hdr,
            pipeline_sdr_rev_z,
            pipeline_hdr_rev_z,
            wind_buf,
            wind_bind,
            blade_vertex_buf,
            blade_index_buf,
            blade_index_count: indices.len() as u32,
            cpu_instance_buf: None,
            cpu_blade_count: 0,
            wind_uniform,
            stats: BiomeGrassStats::default(),
        }
    }

    pub(in crate::render::gpu) fn has_geometry(&self) -> bool {
        (self.gpu_scatter_active && self.gpu_scatter.is_some() && self.scatter_uniform.is_some())
            || (self.cpu_blade_count > 0 && self.cpu_instance_buf.is_some())
    }

    pub(in crate::render::gpu) fn stats(&self) -> BiomeGrassStats {
        self.stats
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::render::gpu) fn dispatch_compute(
        &mut self,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        _eye: [f32; 3],
        _view_proj: [[f32; 4]; 4],
        (_width, _height): (u32, u32),
        time: f32,
        wind_snapshot: Option<super::volumetric_fog_plume::WindAdvectionSnapshot>,
    ) -> Option<BiomeGrassStats> {
        if !self.has_geometry() {
            return None;
        }
        let mut wind = self.wind_uniform;
        if let Some(w) = wind_snapshot.filter(|w| w.active) {
            let [ux, uy, uz] = w.velocity_m_s;
            let spd = (ux * ux + uy * uy + uz * uz).sqrt();
            if spd > 1.0e-4 {
                wind.wind_dir_speed = [ux / spd, uy / spd, uz / spd, spd];
                wind.time_and_params[1] = w.turbulence.clamp(0.0, 2.0);
            }
        }
        wind.time_and_params[0] = time;
        queue.write_buffer(&self.wind_buf, 0, bytemuck::bytes_of(&wind));

        if self.gpu_scatter_active {
            if let (Some(scatter), Some(uniform)) =
                (self.gpu_scatter.as_ref(), self.scatter_uniform.as_ref())
            {
                let d = scatter.dispatch_scatter(queue, encoder, uniform);
                let cells = uniform.counts_and_seed[0].saturating_mul(uniform.counts_and_seed[1]);
                self.stats = BiomeGrassStats {
                    patch_count: cells,
                    blade_count: self.stats.blade_count,
                    gpu_dispatches: d,
                    used_gpu_compute: true,
                };
                return Some(self.stats);
            }
        }

        // Strict non-compute fallback or explicit CPU-uploaded blade buffer.
        self.stats = BiomeGrassStats {
            patch_count: self.stats.patch_count,
            blade_count: self.cpu_blade_count,
            gpu_dispatches: 0,
            used_gpu_compute: false,
        };
        Some(self.stats)
    }

    pub(in crate::render::gpu) fn record(
        &self,
        pass: &mut etalon::RenderPass<'_>,
        frame_bind: &etalon::BindGroup,
        hdr: bool,
        reverse_z: bool,
    ) -> u64 {
        let pipeline = match (hdr, reverse_z) {
            (true, true) => self.pipeline_hdr_rev_z.as_ref().unwrap_or(&self.pipeline_sdr_rev_z),
            (false, true) => &self.pipeline_sdr_rev_z,
            (true, false) => self.pipeline_hdr.as_ref().unwrap_or(&self.pipeline_sdr),
            (false, false) => &self.pipeline_sdr,
        };
        if self.gpu_scatter_active {
            let Some(scatter) = self.gpu_scatter.as_ref() else {
                return 0;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, frame_bind, &[]);
            pass.set_bind_group(1, &self.wind_bind, &[]);
            pass.set_vertex_buffer(0, self.blade_vertex_buf.slice(..));
            pass.set_vertex_buffer(1, scatter.blade_instances_buf.slice(..));
            pass.set_index_buffer(self.blade_index_buf.slice(..), etalon::IndexFormat::Uint16);
            pass.draw_indexed_indirect(&scatter.draw_indirect_buf, 0);
            return 1;
        }
        let Some(inst_buf) = self.cpu_instance_buf.as_ref() else {
            return 0;
        };
        if self.cpu_blade_count == 0 {
            return 0;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, frame_bind, &[]);
        pass.set_bind_group(1, &self.wind_bind, &[]);
        pass.set_vertex_buffer(0, self.blade_vertex_buf.slice(..));
        pass.set_vertex_buffer(1, inst_buf.slice(..));
        pass.set_index_buffer(self.blade_index_buf.slice(..), etalon::IndexFormat::Uint16);
        pass.draw_indexed(0..self.blade_index_count, 0, 0..self.cpu_blade_count);
        1
    }

    pub(in crate::render::gpu) fn configure_scatter(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        terrain_samples: &[[f32; 4]],
        grid_dim: (u32, u32),
        min_xz: [f32; 2],
        max_xz: [f32; 2],
        config: GrassScatterConfig,
        wind: BiomeWindUniformGpu,
    ) -> Result<(), String> {
        let expected = (grid_dim.0 as usize).saturating_mul(grid_dim.1 as usize);
        if expected == 0 || terrain_samples.len() < expected {
            return Err(format!(
                "terrain_samples len {} < expected {} ({}x{})",
                terrain_samples.len(),
                expected,
                grid_dim.0,
                grid_dim.1
            ));
        }
        self.wind_uniform = wind;
        if let Some(scatter) = self.gpu_scatter.as_ref() {
            if expected > scatter.max_terrain_samples as usize {
                return Err(format!(
                    "terrain scatter grid {expected} exceeds GPU capacity {}",
                    scatter.max_terrain_samples
                ));
            }
            scatter.upload_terrain_samples(queue, &terrain_samples[..expected]);
            let uniform = config.to_uniform(min_xz, max_xz, grid_dim, scatter.max_blades);
            let cells = uniform.counts_and_seed[0].saturating_mul(uniform.counts_and_seed[1]);
            self.scatter_uniform = Some(uniform);
            self.gpu_scatter_active = true;
            self.cpu_instance_buf = None;
            self.cpu_blade_count = 0;
            self.stats = BiomeGrassStats {
                patch_count: cells,
                blade_count: 0,
                gpu_dispatches: 0,
                used_gpu_compute: true,
            };
            return Ok(());
        }

        // Strict non-compute WebGL2 (H0) CPU scatter fallback.
        let uniform = config.to_uniform(min_xz, max_xz, grid_dim, MAX_BIOME_GRASS_BLADES as u32);
        let blades = cpu_scatter_grass_blades(&terrain_samples[..expected], &uniform);
        self.upload_cpu_blades(device, &blades, wind)
    }

    pub(in crate::render::gpu) fn upload_cpu_blades(
        &mut self,
        device: &etalon::Device,
        blades: &[GrassBladeInstance],
        wind: BiomeWindUniformGpu,
    ) -> Result<(), String> {
        if blades.len() > MAX_BIOME_GRASS_BLADES {
            return Err(format!(
                "biome grass blade count {} exceeds limit {MAX_BIOME_GRASS_BLADES}",
                blades.len()
            ));
        }
        self.wind_uniform = wind;
        self.gpu_scatter_active = false;
        self.scatter_uniform = None;
        if blades.is_empty() {
            self.cpu_instance_buf = None;
            self.cpu_blade_count = 0;
            self.stats = BiomeGrassStats::default();
            return Ok(());
        }
        self.cpu_instance_buf = Some(
            device.create_buffer_init(&etalon::util::BufferInitDescriptor {
                label: Some("portal-biome-grass-cpu-instances"),
                contents: bytemuck::cast_slice(blades),
                usage: etalon::BufferUsages::VERTEX,
            }),
        );
        self.cpu_blade_count = blades.len() as u32;
        self.stats = BiomeGrassStats {
            patch_count: 0,
            blade_count: self.cpu_blade_count,
            gpu_dispatches: 0,
            used_gpu_compute: false,
        };
        Ok(())
    }

    pub(in crate::render::gpu) fn clear(&mut self) {
        self.gpu_scatter_active = false;
        self.scatter_uniform = None;
        self.cpu_instance_buf = None;
        self.cpu_blade_count = 0;
        self.stats = BiomeGrassStats::default();
    }
}

impl PortalGpu {
    /// Configures GPU-driven terrain-grounded Bézier grass scatter (`foliage_lod.wgsl` ->
    /// `STORAGE|VERTEX` + `STORAGE|INDIRECT` -> `pass.draw_indexed_indirect`), falling back to CPU
    /// scatter strictly on non-compute (`H0`) adapters.
    #[allow(clippy::too_many_arguments)]
    pub fn set_biome_grass_scatter(
        &mut self,
        terrain_samples: &[[f32; 4]],
        grid_dim: (u32, u32),
        min_xz: [f32; 2],
        max_xz: [f32; 2],
        config: GrassScatterConfig,
        wind: BiomeWindUniformGpu,
    ) -> Result<(), String> {
        self.ensure_biome_grass();
        self.biome_grass.as_mut().expect("biome_grass initialized").configure_scatter(
            &self.device, &self.queue, terrain_samples, grid_dim, min_xz, max_xz, config, wind,
        )
    }

    /// Uploads explicit pre-built CPU grass blade instances (draws via `draw_indexed` with
    /// `used_gpu_compute = false`).
    pub fn set_biome_grass(
        &mut self,
        blades: &[GrassBladeInstance],
        _patches: &[EcotopeGpuPatchGpu],
        wind: BiomeWindUniformGpu,
    ) -> Result<(), String> {
        if blades.is_empty() && self.biome_grass.is_none() { return Ok(()); }
        self.ensure_biome_grass();
        self.biome_grass.as_mut().expect("biome_grass initialized").upload_cpu_blades(&self.device, blades, wind)
    }

    /// Clears all GPU/CPU biome grass scatter state.
    pub fn clear_biome_grass(&mut self) {
        if let Some(bg) = self.biome_grass.as_mut() { bg.clear(); }
    }

    /// Returns telemetry from the most recent biome grass compute/render pass.
    pub fn last_biome_grass_stats(&self) -> BiomeGrassStats {
        self.biome_grass.as_ref().map(|bg| bg.stats()).unwrap_or_default()
    }

    /// Reads back the real GPU-written `DrawIndexedIndirectCommand::instance_count` and every
    /// emitted `GrassBladeInstance` directly from GPU storage buffers after a submitted frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn readback_biome_grass_instances(
        &mut self,
    ) -> Result<(u32, Vec<GrassBladeInstance>), String> {
        let Some(bg) = self.biome_grass.as_mut() else {
            return Err("GPU grass scatter pipeline is unavailable on this adapter".to_string());
        };
        let Some(scatter) = bg.gpu_scatter.as_ref() else {
            return Err("GPU grass scatter pipeline is unavailable on this adapter".to_string());
        };
        if !bg.gpu_scatter_active {
            return Ok((0, Vec::new()));
        }
        let cmd_bytes = std::mem::size_of::<DrawIndexedIndirectCommand>() as u64;
        let cmd_raw = super::indirect_slab_pipelines::readback_gpu_bytes(
            &self.device,
            &self.queue,
            &scatter.draw_indirect_buf,
            cmd_bytes,
            "portal-biome-grass-cmd-readback",
        )?;
        let cmd: DrawIndexedIndirectCommand = *bytemuck::from_bytes(&cmd_raw);
        let count = cmd.instance_count.min(scatter.max_blades);
        bg.stats.blade_count = count;
        if count == 0 {
            return Ok((0, Vec::new()));
        }
        let blade_bytes = u64::from(count) * std::mem::size_of::<GrassBladeInstance>() as u64;
        let blade_raw = super::indirect_slab_pipelines::readback_gpu_bytes(
            &self.device,
            &self.queue,
            &scatter.blade_instances_buf,
            blade_bytes,
            "portal-biome-grass-blades-readback",
        )?;
        let blades: Vec<GrassBladeInstance> = bytemuck::cast_slice(&blade_raw).to_vec();
        Ok((count, blades))
    }
}
