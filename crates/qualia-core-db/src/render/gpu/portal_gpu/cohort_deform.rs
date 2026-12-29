//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! GPU Euler-Bernoulli Structural Cohort Compute Runtime (`WP-SOTA-14`).
//! Dispatches `etalon_render::shaders::COHORT_DEFORM_WGSL` against the frozen 32-byte
//! `CohortDescriptor` storage buffer and immutable rest-pose vertices, writing deformed
//! `Float32x3` positions and rotated normals directly into `mesh.vertex_buf` and
//! `mesh.normal_buf` with zero CPU vertex re-uploads.

use super::super::PortalGpu;
use etalon::util::DeviceExt;
use etalon_render::shaders::COHORT_DEFORM_WGSL;
use etalon_render::{CohortDeformUniform, CohortDescriptor, CohortRestVertexGpu};

const WORKGROUP_SIZE_X: u32 = 64;

/// Pass telemetry recorded into `RenderPassTrace` for live `cohort_deform` GPU compute passes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CohortDeformPassSummary {
    pub dispatches: u64,
    pub vertex_count: u32,
    pub cohort_count: u32,
    pub cpu_vertex_reuploads: u64,
}

struct CohortDeformBuffers {
    uniform_buf: etalon::Buffer,
    _cohorts_buf: etalon::Buffer,
    _rest_vertices_buf: etalon::Buffer,
    flutter_energy_buf: etalon::Buffer,
    bind_group: etalon::BindGroup,
    vertex_count: u32,
    cohort_count: u32,
    mesh_generation: u64,
}

/// Resident GPU pipeline and storage buffers for `cohort_deform.wgsl`.
pub(crate) struct CohortDeformGpu {
    layout: Option<etalon::BindGroupLayout>,
    pipeline: Option<etalon::ComputePipeline>,
    buffers: Option<CohortDeformBuffers>,
    uniform: CohortDeformUniform,
    deform_flags: u32,
    dt_s: f32,
    explicit_forcing: bool,
    cpu_vertex_reuploads: u64,
    deform_generation: u64,
    last_summary: Option<CohortDeformPassSummary>,
}

impl CohortDeformGpu {
    pub(crate) fn new(device: &etalon::Device) -> Self {
        let compute_ok = device.limits().max_compute_workgroups_per_dimension > 0
            && device.limits().max_storage_buffers_per_shader_stage >= 5;
        if !compute_ok {
            return Self {
                layout: None,
                pipeline: None,
                buffers: None,
                uniform: CohortDeformUniform::default(),
                deform_flags: 0,
                dt_s: 1.0 / 60.0,
                explicit_forcing: false,
                cpu_vertex_reuploads: 0,
                deform_generation: 0,
                last_summary: None,
            };
        }
        let cs = etalon::ShaderStages::COMPUTE;
        let buf_entry = |binding, ty| etalon::BindGroupLayoutEntry {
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
            label: Some("portal-cohort-deform-layout"),
            entries: &[
                buf_entry(0, etalon::BufferBindingType::Uniform),
                buf_entry(1, etalon::BufferBindingType::Storage { read_only: true }),
                buf_entry(2, etalon::BufferBindingType::Storage { read_only: true }),
                buf_entry(3, etalon::BufferBindingType::Storage { read_only: false }),
                buf_entry(4, etalon::BufferBindingType::Storage { read_only: false }),
                buf_entry(5, etalon::BufferBindingType::Storage { read_only: false }),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-cohort-deform-pipeline-layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-cohort-deform-shader"),
            source: etalon::ShaderSource::Wgsl(COHORT_DEFORM_WGSL.into()),
        });
        let pipeline = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
            label: Some("portal-cohort-deform-pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("cs_cohort_euler_bernoulli"),
            compilation_options: etalon::PipelineCompilationOptions::default(),
            cache: None,
        });
        Self {
            layout: Some(layout),
            pipeline: Some(pipeline),
            buffers: None,
            uniform: CohortDeformUniform::default(),
            deform_flags: 0,
            dt_s: 1.0 / 60.0,
            explicit_forcing: false,
            cpu_vertex_reuploads: 0,
            deform_generation: 0,
            last_summary: None,
        }
    }

    pub(crate) fn is_active(&self) -> bool { self.buffers.is_some() }
    pub(crate) fn deform_generation(&self) -> u64 { self.deform_generation }

    pub(crate) fn clear(&mut self) {
        self.buffers = None;
        self.last_summary = None;
    }

    pub(crate) fn configure(
        &mut self,
        device: &etalon::Device,
        cohorts: &[CohortDescriptor],
        rest_vertices: &[CohortRestVertexGpu],
        mesh_vertex_buf: &etalon::Buffer,
        mesh_normal_buf: &etalon::Buffer,
        mesh_vertex_count: u32,
        mesh_generation: u64,
    ) -> Result<(), String> {
        let Some(layout) = self.layout.as_ref() else {
            return Err("cohort_deform compute pipeline unavailable on this adapter".into());
        };
        if cohorts.is_empty() || rest_vertices.is_empty() {
            return Err("cohort_deform requires non-empty cohorts and rest_vertices".into());
        }
        if rest_vertices.len() != mesh_vertex_count as usize {
            return Err(format!(
                "cohort_deform rest_vertices ({}) must match uploaded mesh vertex_count ({mesh_vertex_count})",
                rest_vertices.len()
            ));
        }
        for (idx, c) in cohorts.iter().enumerate() {
            c.validate()
                .map_err(|e| format!("invalid CohortDescriptor[{idx}]: {e:?}"))?;
        }
        let cohort_count = cohorts.len() as u32;
        for (vi, rv) in rest_vertices.iter().enumerate() {
            if rv.ids[0] >= cohort_count {
                return Err(format!(
                    "rest_vertices[{vi}] cohort_id {} exceeds cohort_count {cohort_count}",
                    rv.ids[0]
                ));
            }
        }

        self.uniform.counts = [mesh_vertex_count, cohort_count, self.deform_flags, 0];
        let uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-cohort-deform-uniform"),
            contents: bytemuck::bytes_of(&self.uniform),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let cohorts_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-cohort-descriptors"),
            contents: bytemuck::cast_slice(cohorts),
            usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
        });
        let rest_vertices_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-cohort-rest-vertices"),
            contents: bytemuck::cast_slice(rest_vertices),
            usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
        });
        let flutter_energy_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-cohort-flutter-energy-64b"),
            contents: bytemuck::bytes_of(&etalon_render::FlutterEnergyReadbackGpu::default()),
            usage: etalon::BufferUsages::STORAGE
                | etalon::BufferUsages::COPY_DST
                | etalon::BufferUsages::COPY_SRC,
        });
        fn bg(binding: u32, b: &etalon::Buffer) -> etalon::BindGroupEntry<'_> {
            etalon::BindGroupEntry {
                binding,
                resource: b.as_entire_binding(),
            }
        }
        let bind_group = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-cohort-deform-bind"),
            layout,
            entries: &[
                bg(0, &uniform_buf),
                bg(1, &cohorts_buf),
                bg(2, &rest_vertices_buf),
                bg(3, mesh_vertex_buf),
                bg(4, mesh_normal_buf),
                bg(5, &flutter_energy_buf),
            ],
        });
        self.cpu_vertex_reuploads = 0;
        self.buffers = Some(CohortDeformBuffers {
            uniform_buf,
            _cohorts_buf: cohorts_buf,
            _rest_vertices_buf: rest_vertices_buf,
            flutter_energy_buf,
            bind_group,
            vertex_count: mesh_vertex_count,
            cohort_count,
            mesh_generation,
        });
        Ok(())
    }

    pub(crate) fn set_forcing(
        &mut self,
        wind_load_n_per_m: [f32; 3],
        tip_load_n: [f32; 3],
        beam_length_m: f32,
        gust_amp: f32,
        gust_omega: f32,
    ) {
        self.explicit_forcing = true;
        self.uniform.wind_load_and_length = [
            wind_load_n_per_m[0],
            wind_load_n_per_m[1],
            wind_load_n_per_m[2],
            beam_length_m.max(1.0e-4),
        ];
        self.uniform.tip_load_and_time[0] = tip_load_n[0];
        self.uniform.tip_load_and_time[1] = tip_load_n[1];
        self.uniform.tip_load_and_time[2] = tip_load_n[2];
        self.uniform.dynamics = [gust_amp, gust_omega, 1.25, self.dt_s];
    }

    pub(crate) fn sync_from_wind_snapshot(
        &mut self,
        snapshot: super::volumetric_fog_plume::WindAdvectionSnapshot,
    ) {
        if self.explicit_forcing || !snapshot.active {
            return;
        }
        let [ux, uy, uz] = snapshot.velocity_m_s;
        let speed = (ux * ux + uy * uy + uz * uz).sqrt();
        if speed > 1.0e-4 {
            // Aerodynamic drag force per unit length q = 0.5 * rho * C_d * D_ref * |u| * u.
            let k = 0.5 * 1.225 * 1.15 * 0.08 * speed;
            self.uniform.wind_load_and_length[0] = ux * k;
            self.uniform.wind_load_and_length[1] = uy * k;
            self.uniform.wind_load_and_length[2] = uz * k;
            if self.uniform.wind_load_and_length[3] <= 1.0e-4 {
                self.uniform.wind_load_and_length[3] = 1.0;
            }
            self.uniform.dynamics[0] = snapshot.turbulence.clamp(0.05, 1.5);
            if self.uniform.dynamics[1] <= 1.0e-4 {
                self.uniform.dynamics[1] = 2.4;
            }
            if self.uniform.dynamics[2] <= 1.0e-4 {
                self.uniform.dynamics[2] = 1.25;
            }
        }
    }

    pub(crate) fn set_wind_phase_lag(&mut self, enabled: bool, dt_s: f32) {
        self.deform_flags = u32::from(enabled);
        self.dt_s = dt_s.max(1.0e-4);
        self.uniform.dynamics[3] = self.dt_s;
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn flutter_energy_buffer(&self) -> Option<&etalon::Buffer> {
        self.buffers.as_ref().map(|b| &b.flutter_energy_buf)
    }

    pub(crate) fn record_pass(
        &mut self,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        time_s: f32,
        wind_speed_m_s: f32,
        current_mesh_generation: u64,
    ) -> Option<CohortDeformPassSummary> {
        let pipeline = self.pipeline.as_ref()?;
        let bufs = self.buffers.as_ref()?;
        if bufs.mesh_generation != current_mesh_generation || bufs.vertex_count == 0 {
            return None;
        }
        let wind_mm_s = if wind_speed_m_s.is_finite() && wind_speed_m_s > 0.0 {
            (wind_speed_m_s * 1000.0).clamp(0.0, 200_000.0).round() as u32
        } else {
            0
        };
        self.uniform.tip_load_and_time[3] = time_s;
        self.uniform.dynamics[3] = self.dt_s;
        self.uniform.counts = [
            bufs.vertex_count,
            bufs.cohort_count,
            self.deform_flags,
            wind_mm_s,
        ];
        queue.write_buffer(&bufs.uniform_buf, 0, bytemuck::bytes_of(&self.uniform));
        let zero_flutter = etalon_render::FlutterEnergyReadbackGpu::default();
        queue.write_buffer(
            &bufs.flutter_energy_buf,
            0,
            bytemuck::bytes_of(&zero_flutter),
        );

        let groups = bufs.vertex_count.div_ceil(WORKGROUP_SIZE_X);
        {
            let mut cpass = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                label: Some("portal-cohort-euler-bernoulli-deform"),
                timestamp_writes: None,
            });
            cpass.set_pipeline(pipeline);
            cpass.set_bind_group(0, &bufs.bind_group, &[]);
            cpass.dispatch_workgroups(groups, 1, 1);
        }
        let summary = CohortDeformPassSummary {
            dispatches: u64::from(groups),
            vertex_count: bufs.vertex_count,
            cohort_count: bufs.cohort_count,
            cpu_vertex_reuploads: self.cpu_vertex_reuploads,
        };
        self.deform_generation = self.deform_generation.wrapping_add(1);
        self.last_summary = Some(summary);
        Some(summary)
    }

    pub(crate) fn cpu_vertex_reuploads(&self) -> u64 {
        self.cpu_vertex_reuploads
    }

    pub(crate) fn last_summary(&self) -> Option<CohortDeformPassSummary> {
        self.last_summary
    }
}

impl PortalGpu {
    /// Configures frozen 32-byte `CohortDescriptor` and rest-pose vertex streams on GPU (zero CPU re-uploads).
    pub fn configure_structural_cohorts(
        &mut self,
        cohorts: &[CohortDescriptor],
        rest_vertices: &[CohortRestVertexGpu],
    ) -> Result<(), String> {
        if self.mesh.is_none() {
            return Err("upload a mesh before configuring structural cohorts".to_string());
        }
        self.ensure_cohort_deform();
        let mesh = self.mesh.as_ref().expect("mesh checked");
        let res = self.cohort_deform.as_mut().expect("cohort_deform initialized").configure(
            &self.device, cohorts, rest_vertices, &mesh.vertex_buf, &mesh.normal_buf,
            mesh.vertex_count, self.mesh_generation,
        );
        if res.is_ok() { self.mark_dynamic_shadow_dirty(); }
        res
    }

    /// Updates wind/tip forcing uniform for `cohort_deform.wgsl` (zero CPU vertex re-uploads).
    pub fn set_cohort_wind_forcing(
        &mut self,
        wind_load_n_per_m: [f32; 3],
        tip_load_n: [f32; 3],
        beam_length_m: f32,
        gust_amp: f32,
        gust_omega: f32,
    ) {
        self.pending_cohort_forcing = Some((
            wind_load_n_per_m,
            tip_load_n,
            beam_length_m,
            gust_amp,
            gust_omega,
        ));
        if let Some(cd) = self.cohort_deform.as_mut() {
            cd.set_forcing(
                wind_load_n_per_m,
                tip_load_n,
                beam_length_m,
                gust_amp,
                gust_omega,
            );
        }
    }

    /// Enables/disables CorrelatedWindField downstream phase lag `tau_c` and sets `dt_s` for
    /// foliar flutter kinetic energy reduction into the 64-byte `FlutterEnergyBuffer`.
    pub fn set_cohort_wind_phase_lag(&mut self, enabled: bool, dt_s: f32) {
        self.pending_cohort_phase_lag = Some((enabled, dt_s));
        if let Some(cd) = self.cohort_deform.as_mut() {
            cd.set_wind_phase_lag(enabled, dt_s);
        }
    }

    /// Reads back the 64-byte per-cohort foliar flutter kinetic energy reduction (`uJ`) strictly
    /// through the persistent 3-slot `ReadbackStagingPool` (zero per-frame `create_buffer`).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn readback_flutter_energy(
        &mut self,
    ) -> Result<etalon_render::FlutterEnergyReadbackGpu, String> {
        let Some(src_buf) = self
            .cohort_deform
            .as_ref()
            .and_then(|cd| cd.flutter_energy_buffer())
        else {
            return Err("structural cohorts are not configured".into());
        };
        let bytes = self.sota16.readback_compact_blocking(
            &self.device,
            &self.queue,
            src_buf,
            0,
            etalon_render::FLUTTER_ENERGY_READBACK_BYTES,
            etalon_render::ReadbackChannelKind::FlutterEnergy,
        )?;
        Ok(bytemuck::pod_read_unaligned(&bytes))
    }

    /// Clears resident structural cohort deformation state.
    pub fn clear_structural_cohorts(&mut self) {
        if let Some(cd) = self.cohort_deform.as_mut() { cd.clear(); }
        self.mark_dynamic_shadow_dirty();
    }

    /// Returns cumulative CPU vertex re-uploads performed since cohort configuration (always 0).
    pub fn cohort_cpu_vertex_reuploads(&self) -> u64 {
        self.cohort_deform
            .as_ref()
            .map_or(0, |cd| cd.cpu_vertex_reuploads())
    }

    /// Returns the most recent GPU `cohort_deform` pass summary.
    pub fn last_cohort_deform_summary(&self) -> Option<CohortDeformPassSummary> {
        self.cohort_deform.as_ref().and_then(|cd| cd.last_summary())
    }

    /// Reads back live GPU-deformed `Float32x3` positions directly from `mesh.vertex_buf`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn readback_deformed_mesh_vertices(&self) -> Result<Vec<[f32; 3]>, String> {
        let mesh = self
            .mesh
            .as_ref()
            .ok_or_else(|| "no resident mesh for deformed vertex readback".to_string())?;
        let byte_len = u64::from(mesh.vertex_count) * 12;
        if byte_len == 0 {
            return Ok(Vec::new());
        }
        let staging = self.device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-cohort-vertex-readback"),
            size: byte_len,
            usage: etalon::BufferUsages::COPY_DST | etalon::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&etalon::CommandEncoderDescriptor {
                label: Some("portal-cohort-vertex-readback-copy"),
            });
        encoder.copy_buffer_to_buffer(&mesh.vertex_buf, 0, &staging, 0, byte_len);
        self.queue.submit(Some(encoder.finish()));

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(etalon::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = self.device.poll(etalon::PollType::wait_indefinitely());
        rx.recv()
            .map_err(|e| format!("cohort vertex readback channel closed: {e}"))?
            .map_err(|e| format!("cohort vertex readback map error: {e:?}"))?;
        let data = slice
            .get_mapped_range()
            .map_err(|e| format!("cohort vertex readback range error: {e:?}"))?;
        let out: Vec<[f32; 3]> = data
            .chunks_exact(12)
            .map(bytemuck::pod_read_unaligned::<[f32; 3]>)
            .collect();
        drop(data);
        staging.unmap();
        Ok(out)
    }
}
