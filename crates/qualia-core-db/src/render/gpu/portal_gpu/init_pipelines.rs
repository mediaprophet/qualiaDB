//! Pipeline and vertex layout builders used by `PortalGpu::from_device`.

use super::super::*;

pub(super) const SHADOW_SPECS: [(&str, &str); 4] = [
    ("portal-sun-shadow-csm-0", "shadow_vertex_near"),
    ("portal-sun-shadow-csm-1", "shadow_vertex_far"),
    ("portal-sun-shadow-csm-2", "shadow_vertex_cascade_2"),
    ("portal-sun-shadow-csm-3", "shadow_vertex_cascade_3"),
];

pub(super) fn create_shadow_pipeline_layout(
    device: &etalon::Device,
    label: &str,
    matrix_layout: &etalon::BindGroupLayout,
    mesh_model_layout: &etalon::BindGroupLayout,
    mesh_material_layout: &etalon::BindGroupLayout,
    mesh_instance_layout: &etalon::BindGroupLayout,
) -> etalon::PipelineLayout {
    device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[
            Some(matrix_layout),
            Some(mesh_model_layout),
            Some(mesh_material_layout),
            Some(mesh_instance_layout),
        ],
        immediate_size: 0,
    })
}

pub(super) fn create_mesh_vertex_buffers() -> (
    [Option<etalon::VertexBufferLayout<'static>>; 4],
    [Option<etalon::VertexBufferLayout<'static>>; 6],
) {
    let mesh_vertex_layout = etalon::VertexBufferLayout {
        array_stride: 12,
        step_mode: etalon::VertexStepMode::Vertex,
        attributes: &[etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x3,
            offset: 0,
            shader_location: 0,
        }],
    };
    let shadow_color_layout = etalon::VertexBufferLayout {
        array_stride: 16,
        step_mode: etalon::VertexStepMode::Vertex,
        attributes: &[etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 0,
            shader_location: 1,
        }],
    };
    let shadow_uv_layout = etalon::VertexBufferLayout {
        array_stride: 8,
        step_mode: etalon::VertexStepMode::Vertex,
        attributes: &[etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x2,
            offset: 0,
            shader_location: 2,
        }],
    };
    let mesh_skin_morph_layout =
        crate::render::skeletal::GpuSkinMorphVertex::vertex_buffer_layout();
    let shadow_skin_morph_layout =
        crate::render::skeletal::GpuSkinMorphVertex::shadow_vertex_buffer_layout();
    let shadow_vertex_buffers = [
        Some(mesh_vertex_layout.clone()),
        Some(shadow_color_layout),
        Some(shadow_uv_layout),
        Some(shadow_skin_morph_layout),
    ];
    let mesh_color_layout = etalon::VertexBufferLayout {
        array_stride: 16,
        step_mode: etalon::VertexStepMode::Vertex,
        attributes: &[etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 0,
            shader_location: 1,
        }],
    };
    let mesh_normal_layout = etalon::VertexBufferLayout {
        array_stride: 12,
        step_mode: etalon::VertexStepMode::Vertex,
        attributes: &[etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x3,
            offset: 0,
            shader_location: 2,
        }],
    };
    let mesh_tangent_layout = etalon::VertexBufferLayout {
        array_stride: 16,
        step_mode: etalon::VertexStepMode::Vertex,
        attributes: &[etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x4,
            offset: 0,
            shader_location: 3,
        }],
    };
    let mesh_uv_layout = etalon::VertexBufferLayout {
        array_stride: 8,
        step_mode: etalon::VertexStepMode::Vertex,
        attributes: &[etalon::VertexAttribute {
            format: etalon::VertexFormat::Float32x2,
            offset: 0,
            shader_location: 4,
        }],
    };
    let mesh_vertex_buffers = [
        Some(mesh_vertex_layout),
        Some(mesh_color_layout),
        Some(mesh_normal_layout),
        Some(mesh_tangent_layout),
        Some(mesh_uv_layout),
        Some(mesh_skin_morph_layout),
    ];
    (shadow_vertex_buffers, mesh_vertex_buffers)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn create_sdr_mesh_pipeline(
    device: &etalon::Device,
    mesh_shader: &etalon::ShaderModule,
    mesh_pipeline_layout: &etalon::PipelineLayout,
    format: etalon::TextureFormat,
    depth_state: &etalon::DepthStencilState,
    mesh_vertex_buffers: &[Option<etalon::VertexBufferLayout<'static>>],
    mesh_vb_vec: &[etalon::VertexBufferLayout<'static>],
    transparent: bool,
    is_wasm_emulated_gl: bool,
) -> material_pipelines::MaterialPipelines {
    if is_wasm_emulated_gl {
        let label = if transparent {
            "portal-mesh-transparent-pipeline-webgl2"
        } else {
            "portal-mesh-pipeline-webgl2"
        };
        let blend = transparent.then(|| color_target_state(format).blend).flatten();
        material_pipelines::MaterialPipelines::new_lazy(
            device.clone(),
            mesh_shader.clone(),
            mesh_pipeline_layout.clone(),
            label.to_string(),
            format,
            Some(depth_state.clone()),
            None,
            mesh_vb_vec.to_vec(),
            blend,
            true,
        )
    } else {
        let (label, target) = if transparent {
            ("portal-mesh-transparent-pipeline", color_target_state(format))
        } else {
            (
                "portal-mesh-pipeline",
                etalon_render::targets::opaque_color_target_state(format),
            )
        };
        material_pipelines::MaterialPipelines::new(
            device,
            &etalon::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(mesh_pipeline_layout),
                vertex: etalon::VertexState {
                    module: mesh_shader,
                    entry_point: Some("vertex_main"),
                    compilation_options: Default::default(),
                    buffers: mesh_vertex_buffers,
                },
                fragment: Some(etalon::FragmentState {
                    module: mesh_shader,
                    entry_point: Some("fragment_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(target)],
                }),
                primitive: etalon::PrimitiveState {
                    topology: etalon::PrimitiveTopology::TriangleList,
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(depth_state.clone()),
                multisample: etalon::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            },
        )
    }
}

pub(super) fn create_picking_and_staging(
    device: &etalon::Device,
    projector_pipeline_layout: &etalon::PipelineLayout,
    projector_shader: &etalon::ShaderModule,
    mesh_pipeline_layout: &etalon::PipelineLayout,
    mesh_shader: &etalon::ShaderModule,
    mesh_vertex_buffers: &[Option<etalon::VertexBufferLayout<'static>>],
    depth_state: &etalon::DepthStencilState,
) -> Result<
    (
        etalon::RenderPipeline,
        etalon::RenderPipeline,
        etalon::Buffer,
        crate::gpu_context::VramReservation<'static>,
    ),
    String,
> {
    let picking_pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("portal-picking-pipeline"),
        layout: Some(projector_pipeline_layout),
        vertex: etalon::VertexState {
            module: projector_shader,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(etalon::FragmentState {
            module: projector_shader,
            entry_point: Some("picking_fragment_main"),
            compilation_options: Default::default(),
            targets: &[Some(picking_color_target_state())],
        }),
        primitive: etalon::PrimitiveState {
            topology: etalon::PrimitiveTopology::TriangleList,
            ..Default::default()
        },
        depth_stencil: Some(depth_state.clone()),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    let mesh_picking_pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("portal-mesh-semantic-picking-pipeline"),
        layout: Some(mesh_pipeline_layout),
        vertex: etalon::VertexState {
            module: mesh_shader,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: mesh_vertex_buffers,
        },
        fragment: Some(etalon::FragmentState {
            module: mesh_shader,
            entry_point: Some("picking_fragment_main"),
            compilation_options: Default::default(),
            targets: &[Some(picking_color_target_state())],
        }),
        primitive: etalon::PrimitiveState {
            topology: etalon::PrimitiveTopology::TriangleList,
            cull_mode: None,
            ..Default::default()
        },
        depth_stencil: Some(depth_state.clone()),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let pick_staging_size = etalon_render::picking_readback::MESH_REGION_PICK_STAGING_BYTES;
    let pick_staging_reservation = crate::gpu_context::global_vram_ledger()
        .try_reserve_graphics(
            crate::gpu_context::VramResourceClass::UploadStaging,
            pick_staging_size,
        )
        .map_err(|error| format!("pick staging reservation failed: {error}"))?;
    let pick_staging_buf = device.create_buffer(&etalon::BufferDescriptor {
        label: Some("portal-pick-staging"),
        size: pick_staging_size,
        usage: etalon::BufferUsages::MAP_READ | etalon::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    Ok((
        picking_pipeline,
        mesh_picking_pipeline,
        pick_staging_buf,
        pick_staging_reservation,
    ))
}

pub(super) fn create_hdr_base_pipelines(
    device: &etalon::Device,
    projector_camera_layout: &etalon::BindGroupLayout,
    ambient_pipeline_layout: &etalon::PipelineLayout,
    ambient_shader: &etalon::ShaderModule,
    projector_pipeline_layout: &etalon::PipelineLayout,
    projector_shader: &etalon::ShaderModule,
    depth_state: &etalon::DepthStencilState,
) -> (
    etalon::RenderPipeline,
    etalon::RenderPipeline,
    etalon::RenderPipeline,
) {
    let sky_hdr = sky::create_pipeline(device, projector_camera_layout, HDR_FORMAT);
    let ambient_hdr = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("portal-ambient-hdr"),
        layout: Some(ambient_pipeline_layout),
        vertex: etalon::VertexState {
            module: ambient_shader,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(etalon::FragmentState {
            module: ambient_shader,
            entry_point: Some("fragment_main"),
            compilation_options: Default::default(),
            targets: &[Some(hdr_color_target_state())],
        }),
        primitive: etalon::PrimitiveState {
            topology: etalon::PrimitiveTopology::TriangleList,
            ..Default::default()
        },
        depth_stencil: Some(depth_stencil_state_read_only()),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    let projector_hdr = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("portal-projector-hdr"),
        layout: Some(projector_pipeline_layout),
        vertex: etalon::VertexState {
            module: projector_shader,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(etalon::FragmentState {
            module: projector_shader,
            entry_point: Some("fragment_main"),
            compilation_options: Default::default(),
            targets: &[Some(hdr_color_target_state())],
        }),
        primitive: etalon::PrimitiveState {
            topology: etalon::PrimitiveTopology::TriangleList,
            ..Default::default()
        },
        depth_stencil: Some(depth_state.clone()),
        multisample: etalon::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    (ambient_hdr, projector_hdr, sky_hdr)
}

pub(super) fn create_hdr_mesh_pipeline(
    device: &etalon::Device,
    label: &str,
    mesh_pipeline_layout: &etalon::PipelineLayout,
    mesh_shader: &etalon::ShaderModule,
    mesh_vertex_buffers: &[Option<etalon::VertexBufferLayout<'static>>],
    depth_state: &etalon::DepthStencilState,
) -> material_pipelines::MaterialPipelines {
    material_pipelines::MaterialPipelines::new(
        device,
        &etalon::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(mesh_pipeline_layout),
            vertex: etalon::VertexState {
                module: mesh_shader,
                entry_point: Some("vertex_main"),
                compilation_options: Default::default(),
                buffers: mesh_vertex_buffers,
            },
            fragment: Some(etalon::FragmentState {
                module: mesh_shader,
                entry_point: Some("fragment_main"),
                compilation_options: Default::default(),
                targets: &[Some(color_target_state(HDR_FORMAT))],
            }),
            primitive: etalon::PrimitiveState {
                topology: etalon::PrimitiveTopology::TriangleList,
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(depth_state.clone()),
            multisample: etalon::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        },
    )
}
