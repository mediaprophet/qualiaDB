//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! WP-SOTA-16 GPU Unified `CorrelatedWindField` Compute Pass (`wind_field.wgsl`).
//! Dispatches `cs_update_wind_field` into a 3D velocity + pressure perturbation grid,
//! updates `AtmosphereWindExtensionGpu` for zero-binding-growth raster passes, and reads
//! compact diagnostic cells strictly through `ReadbackStagingPool`.

use super::super::PortalGpu;
use etalon::util::DeviceExt;
#[cfg(not(target_arch = "wasm32"))]
use etalon_render::ReadbackChannelKind;
use etalon_render::{
    validate_direction_envelopes, AtmosphereWindExtensionGpu, FluidPressureFieldGpu,
    InstructiveDirectionEnvelopeGpu, MAX_ACTIVE_WIND_ENVELOPES, WIND_FIELD_WGSL,
};

const WORKGROUP_SIZE_X: u32 = 64;

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct WindGridDispatchUniform {
    time_and_dt: [f32; 4],
    counts_and_flags: [u32; 4],
}

/// Pass telemetry recorded into `RenderPassTrace` for live `wind_field_pass` compute passes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindFieldPassSummary {
    pub dispatches: u64,
    pub cell_count: u32,
    pub active_envelopes: u32,
}

struct WindFieldBuffers {
    field_buf: etalon::Buffer,
    dispatch_buf: etalon::Buffer,
    _envelopes_buf: etalon::Buffer,
    buoyancy_buf: etalon::Buffer,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    wind_grid_buf: etalon::Buffer,
    bind_group: etalon::BindGroup,
    cell_count: u32,
    envelope_count: u32,
    buoyancy_count: u32,
}

pub(crate) struct WindFieldGpu {
    layout: Option<etalon::BindGroupLayout>,
    pipeline: Option<etalon::ComputePipeline>,
    field: FluidPressureFieldGpu,
    envelopes: Vec<InstructiveDirectionEnvelopeGpu>,
    macro_wind_m_s: [f32; 3],
    turbulence: f32,
    pressure_trough_pa: f32,
    plume_height_m: f32,
    buoyancy_scale: f32,
    buffers: Option<WindFieldBuffers>,
    last_summary: Option<WindFieldPassSummary>,
}

impl WindFieldGpu {
    pub(crate) fn new(device: &etalon::Device) -> Self {
        let field = FluidPressureFieldGpu {
            cell_origin: [-32.0, 0.0, -32.0, 293.15],
            cell_dimensions: [4.0, 4.0, 4.0, 0.45],
            grid_resolution: [16, 8, 16, 0],
        };
        let compute_ok = device.limits().max_compute_workgroups_per_dimension > 0
            && device.limits().max_storage_buffers_per_shader_stage >= 3;
        if !compute_ok {
            return Self {
                layout: None,
                pipeline: None,
                field,
                envelopes: Vec::new(),
                macro_wind_m_s: [0.0; 3],
                turbulence: 0.0,
                pressure_trough_pa: 0.0,
                plume_height_m: 2.0,
                buoyancy_scale: 1.0,
                buffers: None,
                last_summary: None,
            };
        }
        let cs = etalon::ShaderStages::COMPUTE;
        let entry = |binding, ty| etalon::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty: etalon::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-wind-field-layout"),
            entries: &[
                entry(0, etalon::BufferBindingType::Uniform),
                entry(1, etalon::BufferBindingType::Uniform),
                entry(2, etalon::BufferBindingType::Storage { read_only: true }),
                entry(3, etalon::BufferBindingType::Storage { read_only: true }),
                entry(4, etalon::BufferBindingType::Storage { read_only: false }),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-wind-field-pipeline-layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-wind-field-shader"),
            source: etalon::ShaderSource::Wgsl(WIND_FIELD_WGSL.into()),
        });
        let pipeline = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
            label: Some("portal-wind-field-pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("cs_update_wind_field"),
            compilation_options: etalon::PipelineCompilationOptions::default(),
            cache: None,
        });
        Self {
            layout: Some(layout),
            pipeline: Some(pipeline),
            field,
            envelopes: Vec::new(),
            macro_wind_m_s: [0.0; 3],
            turbulence: 0.0,
            pressure_trough_pa: 0.0,
            plume_height_m: 2.0,
            buoyancy_scale: 1.0,
            buffers: None,
            last_summary: None,
        }
    }

    pub(crate) fn configure(
        &mut self,
        device: &etalon::Device,
        field: FluidPressureFieldGpu,
        envelopes: &[InstructiveDirectionEnvelopeGpu],
        buoyancy_delta_t: &[f32],
    ) -> Result<(), String> {
        field.validate()?;
        validate_direction_envelopes(envelopes)?;
        let cell_count = field.cell_count()? as u32;
        self.field = field;
        self.envelopes = envelopes.to_vec();
        if let Some(first) = envelopes.first() {
            self.macro_wind_m_s = [
                first.wind_vector_and_gust[0],
                first.wind_vector_and_gust[1],
                first.wind_vector_and_gust[2],
            ];
            self.pressure_trough_pa = first.wind_vector_and_gust[3];
            self.turbulence = first.time_bounds_and_phase[2];
        } else {
            self.macro_wind_m_s = [0.0; 3];
            self.pressure_trough_pa = 0.0;
            self.turbulence = 0.0;
        }

        let Some(layout) = self.layout.as_ref() else {
            return Ok(());
        };
        let mut env_padded =
            [InstructiveDirectionEnvelopeGpu::default(); MAX_ACTIVE_WIND_ENVELOPES];
        for (dst, src) in env_padded.iter_mut().zip(envelopes.iter()) {
            *dst = *src;
        }
        let buoy_vec: Vec<f32> = if buoyancy_delta_t.is_empty() {
            vec![0.0; cell_count.max(1) as usize]
        } else {
            buoyancy_delta_t.to_vec()
        };
        let dispatch_u = WindGridDispatchUniform {
            time_and_dt: [0.0, 1.0 / 60.0, self.plume_height_m, 101_325.0],
            counts_and_flags: [envelopes.len() as u32, buoy_vec.len() as u32, 0, 0],
        };
        let field_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-wind-fluid-field"),
            contents: bytemuck::bytes_of(&field),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let dispatch_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-wind-dispatch-uniform"),
            contents: bytemuck::bytes_of(&dispatch_u),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let envelopes_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-wind-envelopes"),
            contents: bytemuck::cast_slice(&env_padded),
            usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
        });
        let buoyancy_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-wind-thermal-buoyancy"),
            contents: bytemuck::cast_slice(&buoy_vec),
            usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
        });
        let wind_grid_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-wind-grid-out"),
            size: u64::from(cell_count.max(1)) * 16,
            usage: etalon::BufferUsages::STORAGE
                | etalon::BufferUsages::COPY_SRC
                | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        fn bg(binding: u32, buf: &etalon::Buffer) -> etalon::BindGroupEntry<'_> {
            etalon::BindGroupEntry {
                binding,
                resource: buf.as_entire_binding(),
            }
        }
        let bind_group = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-wind-field-bind"),
            layout,
            entries: &[
                bg(0, &field_buf),
                bg(1, &dispatch_buf),
                bg(2, &envelopes_buf),
                bg(3, &buoyancy_buf),
                bg(4, &wind_grid_buf),
            ],
        });
        self.buffers = Some(WindFieldBuffers {
            field_buf,
            dispatch_buf,
            _envelopes_buf: envelopes_buf,
            buoyancy_buf,
            wind_grid_buf,
            bind_group,
            cell_count,
            envelope_count: envelopes.len() as u32,
            buoyancy_count: buoy_vec.len() as u32,
        });
        Ok(())
    }

    pub(crate) fn wind_speed_m_s(&self) -> f32 {
        let [x, y, z] = self.macro_wind_m_s;
        (x * x + y * y + z * z).sqrt()
    }

    pub(crate) fn atmosphere_extension(&self, sim_time_s: f32) -> AtmosphereWindExtensionGpu {
        AtmosphereWindExtensionGpu::from_field(
            &self.field,
            self.macro_wind_m_s,
            self.turbulence,
            sim_time_s.max(0.0),
            self.pressure_trough_pa,
            self.buoyancy_scale,
        )
        .unwrap_or_default()
    }

    pub(crate) fn record_pass(
        &mut self,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        time_s: f32,
    ) -> Option<WindFieldPassSummary> {
        let pipeline = self.pipeline.as_ref()?;
        let bufs = self.buffers.as_ref()?;
        let dispatch_u = WindGridDispatchUniform {
            time_and_dt: [time_s.max(0.0), 1.0 / 60.0, self.plume_height_m, 101_325.0],
            counts_and_flags: [bufs.envelope_count, bufs.buoyancy_count, 0, 0],
        };
        queue.write_buffer(&bufs.field_buf, 0, bytemuck::bytes_of(&self.field));
        queue.write_buffer(&bufs.dispatch_buf, 0, bytemuck::bytes_of(&dispatch_u));
        let groups = bufs.cell_count.div_ceil(WORKGROUP_SIZE_X).max(1);
        {
            let mut cpass = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                label: Some("portal-wind-field-pass"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(pipeline);
            cpass.set_bind_group(0, &bufs.bind_group, &[]);
            cpass.dispatch_workgroups(groups, 1, 1);
        }
        let summary = WindFieldPassSummary {
            dispatches: u64::from(groups),
            cell_count: bufs.cell_count,
            active_envelopes: bufs.envelope_count,
        };
        self.last_summary = Some(summary);
        Some(summary)
    }

    pub(crate) fn update_buoyancy_delta_t(&self, queue: &etalon::Queue, delta_t: &[f32]) {
        if let Some(bufs) = self.buffers.as_ref() {
            let n = delta_t.len().min(bufs.buoyancy_count as usize);
            if n > 0 {
                queue.write_buffer(&bufs.buoyancy_buf, 0, bytemuck::cast_slice(&delta_t[..n]));
            }
        }
    }

    pub(crate) fn wind_grid_buffer(&self) -> Option<&etalon::Buffer> {
        self.buffers.as_ref().map(|b| &b.wind_grid_buf)
    }

    pub(crate) fn active_advection_snapshot(
        &self,
        sim_time_s: f32,
    ) -> super::volumetric_fog_plume::WindAdvectionSnapshot {
        let active = self.buffers.is_some() || !self.envelopes.is_empty();
        let extent_m = [
            self.field.cell_dimensions[0] * (self.field.grid_resolution[0].max(1) as f32),
            self.field.cell_dimensions[1] * (self.field.grid_resolution[1].max(1) as f32),
            self.field.cell_dimensions[2] * (self.field.grid_resolution[2].max(1) as f32),
        ];
        super::volumetric_fog_plume::WindAdvectionSnapshot {
            velocity_m_s: self.macro_wind_m_s,
            origin_m: [
                self.field.cell_origin[0],
                self.field.cell_origin[1],
                self.field.cell_origin[2],
            ],
            extent_m,
            turbulence: self.turbulence,
            time_s: sim_time_s.max(0.0),
            active,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.envelopes.clear();
        self.macro_wind_m_s = [0.0; 3];
        self.turbulence = 0.0;
        self.pressure_trough_pa = 0.0;
        self.buffers = None;
        self.last_summary = None;
    }
}

impl PortalGpu {
    /// Configures the unified `CorrelatedWindField` 3D compute grid & Puppeteer envelopes.
    pub fn configure_correlated_wind(
        &mut self,
        field: FluidPressureFieldGpu,
        envelopes: &[InstructiveDirectionEnvelopeGpu],
        buoyancy_delta_t: &[f32],
    ) -> Result<(), String> {
        let wf = self.sota16.ensure_wind_field(&self.device);
        wf.configure(&self.device, field, envelopes, buoyancy_delta_t)?;
        self.sync_atmosphere_wind(0.0);
        self.rebind_mesh_frame_bind();
        Ok(())
    }

    /// Updates thermal buoyancy `T_s - T_a` (K) cell feedback into the active wind grid.
    pub fn set_wind_thermal_buoyancy(&mut self, delta_t: &[f32]) {
        if let Some(wf) = self.sota16.wind_field.as_ref() {
            wf.update_buoyancy_delta_t(&self.queue, delta_t);
        }
    }

    /// Clears the active `CorrelatedWindField` back to calm defaults.
    pub fn clear_correlated_wind(&mut self) {
        if let Some(wf) = self.sota16.wind_field.as_mut() {
            wf.clear();
        }
        self.sync_atmosphere_wind(0.0);
        self.rebind_mesh_frame_bind();
    }

    /// Reads back up to `count` cells (`vec4<f32>` = `[ux, uy, uz, delta_P]`) via the bounded
    /// persistent 3-slot `ReadbackStagingPool` (zero per-frame `create_buffer`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn readback_wind_grid_cells(
        &mut self,
        start_cell: u32,
        count: u32,
    ) -> Result<Vec<[f32; 4]>, String> {
        let byte_len = u64::from(count) * 16;
        let src_offset = u64::from(start_cell) * 16;
        let Some(src_buf) = self
            .sota16
            .wind_field
            .as_ref()
            .and_then(|wf| wf.wind_grid_buffer())
        else {
            return Err("wind_field is not configured".into());
        };
        let bytes = super::sota16_bundle::readback_compact_via_pool(
            &mut self.sota16.readback_pool,
            self.sota16.frame_index,
            &self.device,
            &self.queue,
            src_buf,
            src_offset,
            byte_len,
            ReadbackChannelKind::CompactReduction,
        )?;
        Ok(bytemuck::cast_slice::<u8, [f32; 4]>(&bytes).to_vec())
    }
}
