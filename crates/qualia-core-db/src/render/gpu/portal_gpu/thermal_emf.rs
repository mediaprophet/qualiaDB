//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! GPU Closed-Loop `.emf` <-> `.m64` Radiative-Thermal Compute Runtime (`WP-SOTA-12B`).
//! Dispatches `etalon_render::shaders::THERMAL_EMF_WGSL` using ping-pong `(matter, wave)` storage
//! buffers so coupled wall/interior nodes exchange Fourier heat without data races while
//! preserving optical `refractive_index_real`, `extinction_coeff`, and `phase_coherence`.

use super::super::PortalGpu;
use etalon::util::DeviceExt;
use etalon_render::shaders::THERMAL_EMF_WGSL;
use etalon_render::spectral::matter64_emf::{
    validate_thermal_emf_inputs, EmfWaveState, Matter64Record, SpectralOpticalBands,
    ThermalEnvUniform, ThermalNodeTopology,
};

#[cfg(not(target_arch = "wasm32"))]
const WORKGROUP_SIZE_X: u32 = 64;

/// Pass telemetry summary recorded into `RenderPassTrace` for live `thermal_emf_solve` passes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThermalEmfPassSummary {
    pub dispatches: u64,
    pub steps: u32,
    pub node_count: u32,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
struct ThermalEmfBuffers {
    env_buf: etalon::Buffer,
    matter_a: etalon::Buffer,
    matter_b: etalon::Buffer,
    _optical_buf: etalon::Buffer,
    _topology_buf: etalon::Buffer,
    wave_a: etalon::Buffer,
    wave_b: etalon::Buffer,
    bind_a_to_b: etalon::BindGroup,
    bind_b_to_a: etalon::BindGroup,
    node_count: u32,
    current_is_a: bool,
    env: ThermalEnvUniform,
}

/// Resident GPU pipeline and ping-pong buffers for `thermal_emf.wgsl`.
pub(crate) struct ThermalEmfGpu {
    layout: Option<etalon::BindGroupLayout>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pipeline: Option<etalon::ComputePipeline>,
    buffers: Option<ThermalEmfBuffers>,
    pending_trace: Option<ThermalEmfPassSummary>,
    last_summary: Option<ThermalEmfPassSummary>,
}

impl ThermalEmfGpu {
    pub(crate) fn new(device: &etalon::Device) -> Self {
        let compute_supported = device.limits().max_compute_workgroups_per_dimension > 0
            && device.limits().max_storage_buffers_per_shader_stage >= 6;
        if !compute_supported {
            return Self {
                layout: None,
                pipeline: None,
                buffers: None,
                pending_trace: None,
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
            label: Some("portal-thermal-emf-layout"),
            entries: &[
                buf_entry(0, etalon::BufferBindingType::Uniform),
                buf_entry(1, etalon::BufferBindingType::Storage { read_only: true }),
                buf_entry(2, etalon::BufferBindingType::Storage { read_only: false }),
                buf_entry(3, etalon::BufferBindingType::Storage { read_only: true }),
                buf_entry(4, etalon::BufferBindingType::Storage { read_only: true }),
                buf_entry(5, etalon::BufferBindingType::Storage { read_only: true }),
                buf_entry(6, etalon::BufferBindingType::Storage { read_only: false }),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-thermal-emf-pipeline-layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-thermal-emf-shader"),
            source: etalon::ShaderSource::Wgsl(THERMAL_EMF_WGSL.into()),
        });
        let pipeline = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
            label: Some("portal-thermal-emf-pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("cs_thermal_emf_step"),
            compilation_options: etalon::PipelineCompilationOptions::default(),
            cache: None,
        });

        Self {
            layout: Some(layout),
            pipeline: Some(pipeline),
            buffers: None,
            pending_trace: None,
            last_summary: None,
        }
    }

    pub(crate) fn configure(
        &mut self,
        device: &etalon::Device,
        matter: &[Matter64Record],
        optical: &[SpectralOpticalBands],
        waves_init: &[EmfWaveState],
        topology: &[ThermalNodeTopology],
        mut env: ThermalEnvUniform,
    ) -> Result<(), String> {
        let layout = self.layout.as_ref().ok_or_else(|| {
            "thermal_emf compute pipeline unavailable on this adapter".to_string()
        })?;
        validate_thermal_emf_inputs(matter, optical, waves_init, topology, &env)
            .map_err(|e| format!("thermal_emf validation failed: {e:?}"))?;
        env.node_count = matter.len() as u32;

        let env_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-thermal-emf-env"),
            contents: bytemuck::bytes_of(&env),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let matter_bytes = bytemuck::cast_slice(matter);
        let matter_a = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-thermal-emf-matter-a"),
            contents: matter_bytes,
            usage: etalon::BufferUsages::STORAGE
                | etalon::BufferUsages::COPY_DST
                | etalon::BufferUsages::COPY_SRC,
        });
        let matter_b = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-thermal-emf-matter-b"),
            contents: matter_bytes,
            usage: etalon::BufferUsages::STORAGE
                | etalon::BufferUsages::COPY_DST
                | etalon::BufferUsages::COPY_SRC,
        });
        let optical_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-thermal-emf-optical"),
            contents: bytemuck::cast_slice(optical),
            usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
        });
        let topology_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-thermal-emf-topology"),
            contents: bytemuck::cast_slice(topology),
            usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
        });
        let wave_bytes = bytemuck::cast_slice(waves_init);
        let wave_a = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-thermal-emf-wave-a"),
            contents: wave_bytes,
            usage: etalon::BufferUsages::STORAGE
                | etalon::BufferUsages::COPY_DST
                | etalon::BufferUsages::COPY_SRC,
        });
        let wave_b = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-thermal-emf-wave-b"),
            contents: wave_bytes,
            usage: etalon::BufferUsages::STORAGE
                | etalon::BufferUsages::COPY_DST
                | etalon::BufferUsages::COPY_SRC,
        });

        let make_bind = |label,
                         m_in: &etalon::Buffer,
                         m_out: &etalon::Buffer,
                         w_in: &etalon::Buffer,
                         w_out: &etalon::Buffer| {
            device.create_bind_group(&etalon::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries: &[
                    etalon::BindGroupEntry {
                        binding: 0,
                        resource: env_buf.as_entire_binding(),
                    },
                    etalon::BindGroupEntry {
                        binding: 1,
                        resource: m_in.as_entire_binding(),
                    },
                    etalon::BindGroupEntry {
                        binding: 2,
                        resource: m_out.as_entire_binding(),
                    },
                    etalon::BindGroupEntry {
                        binding: 3,
                        resource: optical_buf.as_entire_binding(),
                    },
                    etalon::BindGroupEntry {
                        binding: 4,
                        resource: topology_buf.as_entire_binding(),
                    },
                    etalon::BindGroupEntry {
                        binding: 5,
                        resource: w_in.as_entire_binding(),
                    },
                    etalon::BindGroupEntry {
                        binding: 6,
                        resource: w_out.as_entire_binding(),
                    },
                ],
            })
        };
        let bind_a_to_b = make_bind(
            "portal-thermal-emf-bind-a-to-b",
            &matter_a,
            &matter_b,
            &wave_a,
            &wave_b,
        );
        let bind_b_to_a = make_bind(
            "portal-thermal-emf-bind-b-to-a",
            &matter_b,
            &matter_a,
            &wave_b,
            &wave_a,
        );

        self.buffers = Some(ThermalEmfBuffers {
            env_buf,
            matter_a,
            matter_b,
            _optical_buf: optical_buf,
            _topology_buf: topology_buf,
            wave_a,
            wave_b,
            bind_a_to_b,
            bind_b_to_a,
            node_count: matter.len() as u32,
            current_is_a: true,
            env,
        });
        self.pending_trace = None;
        self.last_summary = None;
        Ok(())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn record_steps(
        &mut self,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        steps: u32,
        dt_s: f32,
    ) -> Result<ThermalEmfPassSummary, String> {
        let pipeline = self.pipeline.as_ref().ok_or_else(|| {
            "thermal_emf compute pipeline unavailable on this adapter".to_string()
        })?;
        let bufs = self
            .buffers
            .as_mut()
            .ok_or_else(|| "thermal_emf nodes not configured".to_string())?;
        if steps == 0 || !dt_s.is_finite() || dt_s <= 0.0 {
            return Err("thermal_emf requires steps > 0 and finite dt_s > 0".into());
        }
        bufs.env.dt_s = dt_s;
        bufs.env
            .validate()
            .map_err(|e| format!("invalid thermal_emf environment: {e:?}"))?;
        queue.write_buffer(&bufs.env_buf, 0, bytemuck::bytes_of(&bufs.env));

        let wg_x = bufs.node_count.div_ceil(WORKGROUP_SIZE_X);
        for _ in 0..steps {
            let mut pass = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                label: Some("portal-thermal-emf-step"),
                timestamp_writes: None,
            });
            pass.set_pipeline(pipeline);
            if bufs.current_is_a {
                pass.set_bind_group(0, &bufs.bind_a_to_b, &[]);
            } else {
                pass.set_bind_group(0, &bufs.bind_b_to_a, &[]);
            }
            pass.dispatch_workgroups(wg_x, 1, 1);
            bufs.current_is_a = !bufs.current_is_a;
        }

        let summary = ThermalEmfPassSummary {
            dispatches: u64::from(steps),
            steps,
            node_count: bufs.node_count,
        };
        self.last_summary = Some(summary);
        self.pending_trace = Some(match self.pending_trace {
            Some(prev) => ThermalEmfPassSummary {
                dispatches: prev.dispatches + summary.dispatches,
                steps: prev.steps.saturating_add(summary.steps),
                node_count: summary.node_count,
            },
            None => summary,
        });
        Ok(summary)
    }

    pub(crate) fn take_pending_trace(&mut self) -> Option<ThermalEmfPassSummary> {
        self.pending_trace.take()
    }

    pub(crate) fn node_count(&self) -> u32 {
        self.buffers.as_ref().map_or(0, |b| b.node_count)
    }

    pub(crate) fn last_summary(&self) -> Option<ThermalEmfPassSummary> {
        self.last_summary
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn step_and_readback(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        steps: u32,
        dt_s: f32,
    ) -> Result<(Vec<Matter64Record>, Vec<EmfWaveState>), String> {
        let mut encoder = device.create_command_encoder(&etalon::CommandEncoderDescriptor {
            label: Some("portal-thermal-emf-encoder"),
        });
        self.record_steps(queue, &mut encoder, steps, dt_s)?;
        let bufs = self
            .buffers
            .as_ref()
            .ok_or_else(|| "thermal_emf nodes not configured".to_string())?;
        let n = bufs.node_count as usize;
        let matter_size = (n * core::mem::size_of::<Matter64Record>()) as u64;
        let wave_size = (n * core::mem::size_of::<EmfWaveState>()) as u64;

        let matter_staging = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-thermal-emf-matter-readback"),
            size: matter_size,
            usage: etalon::BufferUsages::MAP_READ | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let wave_staging = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-thermal-emf-wave-readback"),
            size: wave_size,
            usage: etalon::BufferUsages::MAP_READ | etalon::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (active_matter, active_wave) = if bufs.current_is_a {
            (&bufs.matter_a, &bufs.wave_a)
        } else {
            (&bufs.matter_b, &bufs.wave_b)
        };
        encoder.copy_buffer_to_buffer(active_matter, 0, &matter_staging, 0, matter_size);
        encoder.copy_buffer_to_buffer(active_wave, 0, &wave_staging, 0, wave_size);
        queue.submit(Some(encoder.finish()));

        let matter_bytes = map_readback_bytes(device, &matter_staging)?;
        let wave_bytes = map_readback_bytes(device, &wave_staging)?;
        let matter_out: Vec<Matter64Record> = matter_bytes
            .chunks_exact(core::mem::size_of::<Matter64Record>())
            .map(bytemuck::pod_read_unaligned)
            .collect();
        let wave_out: Vec<EmfWaveState> = wave_bytes
            .chunks_exact(core::mem::size_of::<EmfWaveState>())
            .map(bytemuck::pod_read_unaligned)
            .collect();
        Ok((matter_out, wave_out))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn map_readback_bytes(device: &etalon::Device, buf: &etalon::Buffer) -> Result<Vec<u8>, String> {
    let slice = buf.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(etalon::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = device.poll(etalon::PollType::wait_indefinitely());
    rx.recv()
        .map_err(|e| format!("thermal_emf readback channel closed: {e}"))?
        .map_err(|e| format!("thermal_emf readback map error: {e:?}"))?;
    let bytes = {
        let view = slice
            .get_mapped_range()
            .map_err(|e| format!("thermal_emf readback range error: {e:?}"))?;
        view.to_vec()
    };
    buf.unmap();
    Ok(bytes)
}

impl PortalGpu {
    /// Upload validated `.m64` matter records, 8-band spectral optical coefficients, initial
    /// `.emf` wave states, and reciprocal node topology to the GPU `thermal_emf.wgsl` solver.
    pub fn configure_thermal_emf_nodes(
        &mut self,
        matter: &[Matter64Record],
        optical: &[SpectralOpticalBands],
        waves_init: &[EmfWaveState],
        topology: &[ThermalNodeTopology],
        env: ThermalEnvUniform,
    ) -> Result<(), String> {
        self.ensure_thermal_emf();
        self.thermal_emf
            .as_mut()
            .expect("thermal_emf initialized")
            .configure(&self.device, matter, optical, waves_init, topology, env)
    }

    /// Execute `steps` GPU ping-pong radiative-thermal integration steps of duration `dt_s` (s)
    /// and read back the converged GPU `Matter64Record` and `EmfWaveState` arrays.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn step_thermal_emf_gpu(
        &mut self,
        steps: u32,
        dt_s: f32,
    ) -> Result<(Vec<Matter64Record>, Vec<EmfWaveState>), String> {
        self.thermal_emf
            .as_mut()
            .ok_or_else(|| "thermal_emf nodes not configured".to_string())?
            .step_and_readback(&self.device, &self.queue, steps, dt_s)
    }

    /// Returns the number of configured thermal-EMF nodes currently resident on GPU.
    pub fn thermal_emf_node_count(&self) -> u32 {
        self.thermal_emf.as_ref().map_or(0, |t| t.node_count())
    }

    /// Returns the pass summary from the most recent GPU `thermal_emf_solve` dispatch.
    pub fn last_thermal_emf_summary(&self) -> Option<ThermalEmfPassSummary> {
        self.thermal_emf.as_ref().and_then(|t| t.last_summary())
    }
}
