//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! GPU Hierarchical Meshlet Cluster DAG (`MSHL` v2) Screen-Space Error Cut & Indirect Draw
//! Runtime for `PortalGpu` (`WP-SOTA-14`).

use super::super::material_pipelines::MaterialPipelines;
use super::super::{MeshGpu, PortalGpu};
use crate::container_10d::MshlV2Dag;
use etalon::util::DeviceExt;
use etalon_render::instance_culling::GpuInstanceRecord;
use etalon_render::shaders::MESHLET_CUT_WGSL;
use etalon_render::{
    cpu_select_meshlet_cut, meshlet_error_threshold_px_for_tier, meshlet_projection_scale,
    pack_meshlet_lod_tag, validate_meshlet_clusters_monotonic, MeshletClusterGpu,
    MeshletCutCountersGpu, MeshletCutUniform,
};

const WORKGROUP_SIZE_X: u32 = 64;
const INDIRECT_CMD_BYTES: u64 = 20;

/// Pass telemetry recorded into `RenderPassTrace` for live `meshlet_dag_cut` passes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeshletCutPassSummary {
    pub dispatches: u64,
    pub total_clusters: u32,
    pub used_gpu_compute: bool,
    pub error_threshold_px_milli: u32,
}

struct MeshletDagBuffers {
    uniform_buf: etalon::Buffer,
    _clusters_buf: etalon::Buffer,
    meshlet_index_buf: etalon::Buffer,
    draw_cmds_buf: etalon::Buffer,
    counters_buf: etalon::Buffer,
    _instances_buf: etalon::Buffer,
    instances_bind: etalon::BindGroup,
    cut_bind: Option<etalon::BindGroup>,
    cpu_clusters: Vec<MeshletClusterGpu>,
    cpu_fallback_cmds: Vec<[u32; 5]>,
    cluster_count: u32,
    mesh_generation: u64,
}

/// Resident GPU pipeline and buffers for `meshlet_cut.wgsl` + indirect meshlet drawing.
pub(crate) struct MeshletDagGpu {
    layout: Option<etalon::BindGroupLayout>,
    pipeline: Option<etalon::ComputePipeline>,
    uses_first_instance: bool,
    buffers: Option<MeshletDagBuffers>,
    error_threshold_px: f32,
    last_summary: Option<MeshletCutPassSummary>,
}

impl MeshletDagGpu {
    pub(crate) fn new(device: &etalon::Device) -> Self {
        let uses_first_instance = device
            .features()
            .contains(etalon::Features::INDIRECT_FIRST_INSTANCE);
        let compute_ok = device.limits().max_compute_workgroups_per_dimension > 0
            && device.limits().max_storage_buffers_per_shader_stage >= 3;
        if !compute_ok {
            return Self {
                layout: None,
                pipeline: None,
                uses_first_instance,
                buffers: None,
                error_threshold_px: meshlet_error_threshold_px_for_tier(3),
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
            label: Some("portal-meshlet-cut-layout"),
            entries: &[
                entry(0, etalon::BufferBindingType::Uniform),
                entry(1, etalon::BufferBindingType::Storage { read_only: true }),
                entry(2, etalon::BufferBindingType::Storage { read_only: false }),
                entry(3, etalon::BufferBindingType::Storage { read_only: false }),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-meshlet-cut-pipeline-layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-meshlet-cut-shader"),
            source: etalon::ShaderSource::Wgsl(MESHLET_CUT_WGSL.into()),
        });
        let pipeline = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
            label: Some("portal-meshlet-cut-pipeline"),
            layout: Some(&pipeline_layout),
            module: &shader,
            entry_point: Some("cs_meshlet_dag_cut"),
            compilation_options: etalon::PipelineCompilationOptions::default(),
            cache: None,
        });
        Self {
            layout: Some(layout),
            pipeline: Some(pipeline),
            uses_first_instance,
            buffers: None,
            error_threshold_px: meshlet_error_threshold_px_for_tier(3),
            last_summary: None,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.buffers = None;
        self.last_summary = None;
    }

    pub(crate) fn is_active_for(&self, mesh_generation: u64) -> bool {
        self.buffers
            .as_ref()
            .is_some_and(|b| b.mesh_generation == mesh_generation && b.cluster_count > 0)
    }

    pub(crate) fn configure(
        &mut self,
        device: &etalon::Device,
        mesh_instance_layout: &etalon::BindGroupLayout,
        dag: &MshlV2Dag,
        tier: u32,
        mesh_generation: u64,
    ) -> Result<(), String> {
        dag.validate()
            .map_err(|e| format!("invalid MSHL v2 DAG: {e:?}"))?;
        if dag.version != crate::container_10d::MSHL_VERSION_V2
            || dag.vertex_indices.is_empty()
            || dag.triangle_micro_indices.is_empty()
        {
            return Err(format!(
                "MSHL v{} DAG lacks v2 meshlet geometry streams",
                dag.version
            ));
        }
        let (indices, gpu_clusters) = dag.build_gpu_cluster_buffers();
        if indices.is_empty() || gpu_clusters.is_empty() {
            return Err("MSHL v2 DAG contains no drawable clusters".into());
        }
        validate_meshlet_clusters_monotonic(&gpu_clusters)
            .map_err(|e| format!("invalid GPU meshlet cluster monotonicity: {e:?}"))?;
        self.error_threshold_px = meshlet_error_threshold_px_for_tier(tier);

        let cluster_count = gpu_clusters.len() as u32;
        let uniform = MeshletCutUniform {
            camera_pos_and_proj_scale: [0.0, 0.0, 1.0, 500.0],
            error_params: [self.error_threshold_px, 0.0, 0.0, 0.0],
            counts: [cluster_count, u32::from(self.uses_first_instance), 0, 0],
            reserved: [0; 4],
        };
        let uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-meshlet-cut-uniform"),
            contents: bytemuck::bytes_of(&uniform),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
        let clusters_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-meshlet-clusters"),
            contents: bytemuck::cast_slice(&gpu_clusters),
            usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
        });
        let meshlet_index_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-meshlet-dag-indices"),
            contents: bytemuck::cast_slice(&indices),
            usage: etalon::BufferUsages::INDEX,
        });
        let draw_cmds_buf = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-meshlet-draw-indirect-cmds"),
            size: u64::from(cluster_count) * INDIRECT_CMD_BYTES,
            usage: etalon::BufferUsages::STORAGE
                | etalon::BufferUsages::INDIRECT
                | etalon::BufferUsages::COPY_DST
                | etalon::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let counters_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-meshlet-cut-counters"),
            contents: bytemuck::bytes_of(&MeshletCutCountersGpu::default()),
            usage: etalon::BufferUsages::STORAGE
                | etalon::BufferUsages::COPY_DST
                | etalon::BufferUsages::COPY_SRC,
        });

        let identity = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mut instances = Vec::with_capacity(gpu_clusters.len());
        for c in &gpu_clusters {
            let mut rec = GpuInstanceRecord::new(identity, u64::from(c.dag_meta[2]) + 1);
            rec._padding = pack_meshlet_lod_tag(c.draw_meta[2], c.dag_meta[2]);
            instances.push(rec);
        }
        let instances_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-meshlet-cluster-instances"),
            contents: bytemuck::cast_slice(&instances),
            usage: etalon::BufferUsages::STORAGE,
        });
        let instances_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-meshlet-cluster-instances-bind"),
            layout: mesh_instance_layout,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: instances_buf.as_entire_binding(),
            }],
        });

        let cut_bind = self.layout.as_ref().map(|layout| {
            fn bg(binding: u32, b: &etalon::Buffer) -> etalon::BindGroupEntry<'_> {
                etalon::BindGroupEntry {
                    binding,
                    resource: b.as_entire_binding(),
                }
            }
            device.create_bind_group(&etalon::BindGroupDescriptor {
                label: Some("portal-meshlet-cut-bind"),
                layout,
                entries: &[
                    bg(0, &uniform_buf),
                    bg(1, &clusters_buf),
                    bg(2, &draw_cmds_buf),
                    bg(3, &counters_buf),
                ],
            })
        });

        self.buffers = Some(MeshletDagBuffers {
            uniform_buf,
            _clusters_buf: clusters_buf,
            meshlet_index_buf,
            draw_cmds_buf,
            counters_buf,
            _instances_buf: instances_buf,
            instances_bind,
            cut_bind,
            cpu_clusters: gpu_clusters,
            cpu_fallback_cmds: Vec::new(),
            cluster_count,
            mesh_generation,
        });
        Ok(())
    }

    pub(crate) fn record_cut_pass(
        &mut self,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        camera_eye: [f32; 3],
        viewport_height: u32,
        current_mesh_generation: u64,
    ) -> Option<MeshletCutPassSummary> {
        let bufs = self.buffers.as_mut()?;
        if bufs.mesh_generation != current_mesh_generation || bufs.cluster_count == 0 {
            return None;
        }
        let proj_scale = meshlet_projection_scale(viewport_height as f32, super::PORTAL_FOV_Y_RAD);
        let uniform = MeshletCutUniform {
            camera_pos_and_proj_scale: [camera_eye[0], camera_eye[1], camera_eye[2], proj_scale],
            error_params: [self.error_threshold_px, 0.0, 0.0, 0.0],
            counts: [
                bufs.cluster_count,
                u32::from(self.uses_first_instance),
                0,
                0,
            ],
            reserved: [0; 4],
        };
        let threshold_milli = (self.error_threshold_px.max(0.0) * 1000.0).round() as u32;

        // Backends without INDIRECT_FIRST_INSTANCE use per-cluster draw_indexed so per-cluster
        // instance_index / meshlet_lod_tag never collapses to 0.
        if self.uses_first_instance {
            if let (Some(pipeline), Some(cut_bind)) =
                (self.pipeline.as_ref(), bufs.cut_bind.as_ref())
            {
                queue.write_buffer(&bufs.uniform_buf, 0, bytemuck::bytes_of(&uniform));
                let zero_counters = MeshletCutCountersGpu::default();
                queue.write_buffer(&bufs.counters_buf, 0, bytemuck::bytes_of(&zero_counters));
                let groups = bufs.cluster_count.div_ceil(WORKGROUP_SIZE_X);
                {
                    let mut cpass = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                        label: Some("portal-meshlet-dag-cut"),
                        timestamp_writes: None,
                    });
                    cpass.set_pipeline(pipeline);
                    cpass.set_bind_group(0, cut_bind, &[]);
                    cpass.dispatch_workgroups(groups, 1, 1);
                }
                let summary = MeshletCutPassSummary {
                    dispatches: u64::from(groups),
                    total_clusters: bufs.cluster_count,
                    used_gpu_compute: true,
                    error_threshold_px_milli: threshold_milli,
                };
                self.last_summary = Some(summary);
                return Some(summary);
            }
        }

        let (cmds, _) = cpu_select_meshlet_cut(&bufs.cpu_clusters, &uniform);
        bufs.cpu_fallback_cmds = cmds;
        let summary = MeshletCutPassSummary {
            dispatches: 0,
            total_clusters: bufs.cluster_count,
            used_gpu_compute: false,
            error_threshold_px_milli: threshold_milli,
        };
        self.last_summary = Some(summary);
        Some(summary)
    }

    pub(crate) fn record_draws<'a>(
        &'a self,
        pass: &mut etalon::RenderPass<'a>,
        frame_bind: &'a etalon::BindGroup,
        model_bind: &'a etalon::BindGroup,
        mesh: &'a MeshGpu,
        mesh_pipe: &'a MaterialPipelines,
        current_mesh_generation: u64,
    ) -> u64 {
        let Some(bufs) = self.buffers.as_ref() else {
            return 0;
        };
        if bufs.mesh_generation != current_mesh_generation
            || bufs.cluster_count == 0
            || mesh.material_gpu.draws.is_empty()
        {
            return 0;
        }
        pass.set_bind_group(0, frame_bind, &[]);
        pass.set_bind_group(1, model_bind, &[]);
        pass.set_bind_group(3, &bufs.instances_bind, &[]);
        pass.set_vertex_buffer(0, mesh.vertex_buf.slice(..));
        pass.set_vertex_buffer(1, mesh.color_buf.slice(..));
        pass.set_vertex_buffer(2, mesh.normal_buf.slice(..));
        pass.set_vertex_buffer(3, mesh.tangent_buf.slice(..));
        pass.set_vertex_buffer(4, mesh.uv_buf.slice(..));
        pass.set_vertex_buffer(5, mesh.skin_morph_buf.slice(..));
        pass.set_index_buffer(
            bufs.meshlet_index_buf.slice(..),
            etalon::IndexFormat::Uint32,
        );

        let mut bound_mat: Option<usize> = None;
        let mut bound_variant: Option<bool> = None;
        let mut bind_cluster_material = |pass: &mut etalon::RenderPass<'a>, mat_slot: u32| {
            let draw_idx = (mat_slot as usize).min(mesh.material_gpu.draws.len() - 1);
            if bound_mat != Some(draw_idx) {
                let draw = &mesh.material_gpu.draws[draw_idx];
                if bound_variant != Some(draw.missing_material_maps) {
                    pass.set_pipeline(mesh_pipe.select(draw.missing_material_maps));
                    bound_variant = Some(draw.missing_material_maps);
                }
                pass.set_bind_group(
                    2,
                    &mesh.material_gpu.material_bind_groups[draw.material_index],
                    &[draw.material_offset],
                );
                bound_mat = Some(draw_idx);
            }
        };

        if self.uses_first_instance && self.pipeline.is_some() {
            for (i, c) in bufs.cpu_clusters.iter().enumerate() {
                bind_cluster_material(pass, c.dag_meta[3]);
                pass.draw_indexed_indirect(&bufs.draw_cmds_buf, (i as u64) * INDIRECT_CMD_BYTES);
            }
            return u64::from(bufs.cluster_count);
        }

        let mut draws = 0u64;
        for (i, cmd) in bufs.cpu_fallback_cmds.iter().enumerate() {
            if cmd[1] > 0 && cmd[0] > 0 {
                bind_cluster_material(pass, bufs.cpu_clusters[i].dag_meta[3]);
                let first = cmd[2];
                let end = first + cmd[0];
                let inst = i as u32;
                pass.draw_indexed(first..end, 0, inst..inst + 1);
                draws += 1;
            }
        }
        draws
    }
}

impl PortalGpu {
    /// Configures an `MSHL` v2 watertight Meshlet Cluster DAG on GPU for screen-space error
    /// cutting (`meshlet_cut.wgsl`) and indirect meshlet rendering.
    pub fn configure_meshlet_dag(&mut self, dag: &MshlV2Dag, tier: u32) -> Result<(), String> {
        if self.mesh.is_none() {
            return Err("upload the Master mesh before configuring its MSHL v2 DAG".into());
        }
        self.meshlet_dag.configure(
            &self.device,
            &self.mesh_instance_layout,
            dag,
            tier,
            self.mesh_generation,
        )
    }

    /// Sets the Anvil hardware tier screen-space geometric error threshold (`H0/H1=4px`, `H3=1px`, `H5=0.5px`).
    pub fn set_meshlet_error_tier(&mut self, tier: u32) {
        self.meshlet_dag.error_threshold_px = meshlet_error_threshold_px_for_tier(tier);
    }

    /// Sets an explicit screen-space geometric error threshold in pixels.
    pub fn set_meshlet_error_threshold_px(&mut self, px: f32) {
        self.meshlet_dag.error_threshold_px = px.max(0.0);
    }

    /// Clears resident meshlet DAG GPU buffers, restoring flat mesh drawing.
    pub fn clear_meshlet_dag(&mut self) {
        self.meshlet_dag.clear();
    }

    /// Reads back GPU-computed cut counters and exact selected cluster indices from the last
    /// `meshlet_cut.wgsl` dispatch.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn readback_meshlet_cut_results(
        &self,
    ) -> Result<(MeshletCutCountersGpu, Vec<usize>), String> {
        let bufs = self
            .meshlet_dag
            .buffers
            .as_ref()
            .ok_or_else(|| "meshlet DAG is not configured".to_string())?;
        let cnt_bytes = std::mem::size_of::<MeshletCutCountersGpu>() as u64;
        let cmd_bytes = u64::from(bufs.cluster_count) * INDIRECT_CMD_BYTES;
        let cnt_stage = self.device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-meshlet-cnt-readback"),
            size: cnt_bytes,
            usage: etalon::BufferUsages::COPY_DST | etalon::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let cmd_stage = self.device.create_buffer(&etalon::BufferDescriptor {
            label: Some("portal-meshlet-cmd-readback"),
            size: cmd_bytes,
            usage: etalon::BufferUsages::COPY_DST | etalon::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&etalon::CommandEncoderDescriptor {
                label: Some("portal-meshlet-readback-copy"),
            });
        encoder.copy_buffer_to_buffer(&bufs.counters_buf, 0, &cnt_stage, 0, cnt_bytes);
        encoder.copy_buffer_to_buffer(&bufs.draw_cmds_buf, 0, &cmd_stage, 0, cmd_bytes);
        self.queue.submit(Some(encoder.finish()));

        let read_buf = |buf: &etalon::Buffer| -> Result<Vec<u8>, String> {
            let s = buf.slice(..);
            let (tx, rx) = std::sync::mpsc::channel();
            s.map_async(etalon::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });
            let _ = self.device.poll(etalon::PollType::wait_indefinitely());
            rx.recv()
                .map_err(|e| format!("meshlet readback channel closed: {e}"))?
                .map_err(|e| format!("meshlet readback map error: {e:?}"))?;
            let view = s
                .get_mapped_range()
                .map_err(|e| format!("meshlet readback range error: {e:?}"))?;
            let bytes = view.to_vec();
            drop(view);
            buf.unmap();
            Ok(bytes)
        };
        let cnt_raw = read_buf(&cnt_stage)?;
        let cmd_raw = read_buf(&cmd_stage)?;
        let counters: MeshletCutCountersGpu = bytemuck::pod_read_unaligned(&cnt_raw);
        let selected: Vec<usize> = cmd_raw
            .chunks_exact(INDIRECT_CMD_BYTES as usize)
            .enumerate()
            .filter_map(|(idx, chunk)| {
                let instance_count = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
                (instance_count > 0).then_some(idx)
            })
            .collect();
        Ok((counters, selected))
    }
}
