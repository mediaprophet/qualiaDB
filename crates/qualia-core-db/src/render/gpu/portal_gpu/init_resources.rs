//! Core buffer, uniform, shader, and base pipeline initialization for `PortalGpu::from_device`.

use super::super::*;
use crate::render::atmosphere::AtmospherePreset;
use crate::render::camera::CameraState;
use crate::render::standpoint::spectator_default;
use crate::render::telemetry::ParticleInstance;
use crate::shaders::viewport::{AMBIENT_WGSL, MESH_WGSL, PROJECTOR_WGSL};
use etalon::util::DeviceExt;

pub(super) const IDENTITY_MAT4: [[f32; 4]; 4] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

pub(super) struct InitCoreResources {
    pub(super) particle_buf: etalon::Buffer,
    pub(super) uniform_buf: etalon::Buffer,
    pub(super) telemetry_buf: etalon::Buffer,
    pub(super) camera: CameraState,
    pub(super) camera_ext: crate::render::portal_camera_ext::ExtendedCameraSettings,
    pub(super) camera_buf: etalon::Buffer,
    pub(super) observer: ObserverStandpoint,
    pub(super) observer_buf: etalon::Buffer,
    pub(super) ambient_shader: etalon::ShaderModule,
    pub(super) projector_shader: etalon::ShaderModule,
    pub(super) mesh_shader: etalon::ShaderModule,
    pub(super) shadow_shader: etalon::ShaderModule,
    pub(super) ambient_bind_group_layout: etalon::BindGroupLayout,
    pub(super) ambient_bind_group: etalon::BindGroup,
    pub(super) projector_camera_layout: etalon::BindGroupLayout,
    pub(super) sky_pipeline: etalon::RenderPipeline,
    pub(super) projector_tensor_layout: etalon::BindGroupLayout,
    pub(super) projector_camera_bind: etalon::BindGroup,
    pub(super) depth_state: etalon::DepthStencilState,
    pub(super) ambient_pipeline_layout: etalon::PipelineLayout,
    pub(super) projector_pipeline_layout: etalon::PipelineLayout,
    pub(super) ambient_pipeline: etalon::RenderPipeline,
    pub(super) projector_pipeline: etalon::RenderPipeline,
    pub(super) model_buf: etalon::Buffer,
    pub(super) mesh_model_layout: etalon::BindGroupLayout,
    pub(super) mesh_model_bind: etalon::BindGroup,
    pub(super) skinning: super::skinning::MeshSkinningGpu,
    pub(super) mesh_instance_layout: etalon::BindGroupLayout,
    pub(super) mesh_instances: instance_stream::GpuInstanceStream,
    pub(super) visible_mesh_instances: instance_stream::GpuInstanceStream,
    pub(super) shadow_sampler: etalon::Sampler,
    pub(super) shadow_matrix_layout: etalon::BindGroupLayout,
    pub(super) local_shadow_matrix_layout: etalon::BindGroupLayout,
    pub(super) shadow_initial: shadows::Csm4ShadowUniform,
    pub(super) shadow_uniform_buf: etalon::Buffer,
    pub(super) shadow_uniform_bind: etalon::BindGroup,
    pub(super) local_shadow_atlas_initial: shadows::LocalShadowAtlasUniform,
    pub(super) local_shadow_atlas_uniform_buf: etalon::Buffer,
    pub(super) local_shadow_pass_uniform_buf: etalon::Buffer,
    pub(super) local_shadow_pass_bind: etalon::BindGroup,
    pub(super) ao_uniform_buf: etalon::Buffer,
    pub(super) atmosphere_profile: AtmospherePreset,
    pub(super) atmosphere_uniform_buf: etalon::Buffer,
    pub(super) mesh_material_layout: etalon::BindGroupLayout,
    pub(super) mesh_texture_layout: etalon::BindGroupLayout,
    pub(super) ao_prepass_camera_layout: etalon::BindGroupLayout,
    pub(super) ao_prepass_camera_bind: etalon::BindGroup,
    pub(super) material_texture_defaults: material_textures::MaterialTextureDefaults,
    pub(super) mip_generator: texture_mips::MipGenerator,
    pub(super) ao_targets: Option<ao::AoTargets>,
    pub(super) mesh_frame_layout: etalon::BindGroupLayout,
    pub(super) default_wind_grid_buf: etalon::Buffer,
    pub(super) ibl_cubemap: super::super::IblCubemapGenerator,
    pub(super) cluster_lights: super::super::ClusterLightPipelineGpu,
    pub(super) gi_ddgi: super::gi_ddgi::DdgiRuntimeGpu,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn create_core_resources(
    device: &etalon::Device,
    queue: &etalon::Queue,
    width: u32,
    height: u32,
    format: etalon::TextureFormat,
    particle_count: usize,
    is_wasm_emulated_gl: bool,
    shadow_target: Option<&shadows::ShadowTarget>,
) -> Result<InitCoreResources, String> {
    let particles: Vec<ParticleInstance> = generate_particles(particle_count);
    let particle_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
        label: Some("portal-particles"),
        contents: bytemuck::cast_slice(&particles),
        usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
    });

    let uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
        label: Some("portal-ambient-uniforms"),
        contents: bytemuck::bytes_of(&AmbientUniforms {
            time: 0.0,
            view_width: width as f32,
            view_height: height as f32,
            _padding: 0.0,
        }),
        usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
    });

    let telemetry_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
        label: Some("portal-telemetry"),
        contents: bytemuck::bytes_of(&SystemTelemetry::default()),
        usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
    });

    let camera = CameraState::default();
    let camera_ext = crate::render::portal_camera_ext::ExtendedCameraSettings::default();
    let aspect = width as f32 / height.max(1) as f32;
    let camera_uniform = crate::render::portal_camera_ext::effective_camera_uniform(
        &camera,
        &camera_ext,
        aspect,
        false,
    );
    let camera_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
        label: Some("portal-camera"),
        contents: bytemuck::bytes_of(&camera_uniform),
        usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
    });

    let session_nonce = crate::render::standpoint::generate_session_nonce();
    let observer = spectator_default(session_nonce);
    let observer_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
        label: Some("portal-observer"),
        contents: bytemuck::bytes_of(&observer),
        usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
    });

    let ambient_shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("portal-ambient"),
        source: etalon::ShaderSource::Wgsl(AMBIENT_WGSL.into()),
    });

    let projector_shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("portal-projector"),
        source: etalon::ShaderSource::Wgsl(PROJECTOR_WGSL.into()),
    });

    let mesh_shader_src = if is_wasm_emulated_gl {
        etalon_render::shaders::MESH_WEBGL2_FAST_WGSL
    } else {
        MESH_WGSL
    };
    let mesh_shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some(if is_wasm_emulated_gl {
            "portal-mesh-webgl2-fast"
        } else {
            "portal-mesh"
        }),
        source: etalon::ShaderSource::Wgsl(mesh_shader_src.into()),
    });
    let shadow_shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
        label: Some("portal-sun-shadow"),
        source: etalon::ShaderSource::Wgsl(crate::shaders::viewport::SUN_SHADOW_WGSL.into()),
    });

    let ambient_bind_group_layout =
        device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-ambient-layout"),
            entries: &ambient_bind_entries(),
        });

    let ambient_bind_group = make_ambient_bind_group(
        device,
        &ambient_bind_group_layout,
        &uniform_buf,
        &telemetry_buf,
        &camera_buf,
        &observer_buf,
        &particle_buf,
    );

    let projector_camera_layout =
        device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-projector-camera-layout"),
            entries: &[
                uniform_128_bind_entry(0, etalon::ShaderStages::VERTEX_FRAGMENT),
                uniform_128_bind_entry(1, etalon::ShaderStages::VERTEX_FRAGMENT),
            ],
        });

    let sky_pipeline = sky::create_pipeline(device, &projector_camera_layout, format);

    let projector_tensor_layout =
        device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-projector-tensor-layout"),
            entries: &[tensor_storage_bind_entry()],
        });

    let projector_camera_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("portal-projector-camera-bind"),
        layout: &projector_camera_layout,
        entries: &[
            etalon::BindGroupEntry {
                binding: 0,
                resource: camera_buf.as_entire_binding(),
            },
            etalon::BindGroupEntry {
                binding: 1,
                resource: observer_buf.as_entire_binding(),
            },
        ],
    });

    let depth_state = depth_stencil_state(etalon::TextureFormat::Depth32Float);

    let ambient_pipeline_layout =
        device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-ambient-pipeline-layout"),
            bind_group_layouts: &[Some(&ambient_bind_group_layout)],
            immediate_size: 0,
        });

    let projector_pipeline_layout =
        device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-projector-pipeline-layout"),
            bind_group_layouts: &[
                Some(&projector_camera_layout),
                Some(&projector_tensor_layout),
            ],
            immediate_size: 0,
        });

    let ambient_pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("portal-ambient-pipeline"),
        layout: Some(&ambient_pipeline_layout),
        vertex: etalon::VertexState {
            module: &ambient_shader,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(etalon::FragmentState {
            module: &ambient_shader,
            entry_point: Some("fragment_main"),
            compilation_options: Default::default(),
            targets: &[Some(color_target_state(format))],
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

    let projector_pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
        label: Some("portal-projector-pipeline"),
        layout: Some(&projector_pipeline_layout),
        vertex: etalon::VertexState {
            module: &projector_shader,
            entry_point: Some("vertex_main"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(etalon::FragmentState {
            module: &projector_shader,
            entry_point: Some("fragment_main"),
            compilation_options: Default::default(),
            targets: &[Some(color_target_state(format))],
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

    // Per-artefact model transform (Phase 2 kinematic joint), group 1 of the mesh pipeline.
    let model_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
        label: Some("portal-mesh-model"),
        contents: bytemuck::cast_slice(&IDENTITY_MAT4),
        usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
    });
    let (mesh_model_layout, mesh_model_bind, skinning) =
        super::skinning::create_mesh_model_resources(device, &model_buf);
    let mesh_instance_layout =
        device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-mesh-instance-layout"),
            entries: &[etalon::BindGroupLayoutEntry {
                binding: 0,
                visibility: etalon::ShaderStages::VERTEX,
                ty: etalon::BindingType::Buffer {
                    ty: etalon::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: std::num::NonZeroU64::new(std::mem::size_of::<
                        crate::render::instance_culling::GpuInstanceRecord,
                    >()
                        as u64),
                },
                count: None,
            }],
        });
    let mesh_instances = instance_stream::GpuInstanceStream::new(device, &mesh_instance_layout)
        .map_err(|error| format!("mesh instance stream initialization failed: {error:?}"))?;
    let visible_mesh_instances =
        instance_stream::GpuInstanceStream::new(device, &mesh_instance_layout).map_err(
            |error| format!("visible mesh instance stream initialization failed: {error:?}"),
        )?;

    let shadow_sampler = shadows::compare_sampler(device);
    let shadow_matrix_layout = shadows::matrix_layout(device);
    let local_shadow_matrix_layout = shadows::local_shadow_matrix_layout(device);
    let shadow_initial = shadows::Csm4ShadowUniform {
        light_view_projection: [IDENTITY_MAT4; shadows::CSM_4_CASCADE_COUNT],
        cascade_splits: [8.0, 24.0, 64.0, 200.0],
        params: [0.0, 1.0, 0.0015, 0.12],
    };
    let shadow_uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
        label: Some("portal-sun-shadow-csm4-uniform"),
        contents: bytemuck::bytes_of(&shadow_initial),
        usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
    });
    let shadow_uniform_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("portal-sun-shadow-matrix-bind"),
        layout: &shadow_matrix_layout,
        entries: &[etalon::BindGroupEntry {
            binding: 0,
            resource: shadow_uniform_buf.as_entire_binding(),
        }],
    });
    let local_shadow_atlas_initial = shadows::LocalShadowAtlasUniform {
        atlas_params: [0.0, 1.0, 1.75, 0.015],
        sun_extra: [
            shadow_target.map_or(2.0, |t| t.active_cascades as f32),
            1.0,
            0.05,
            1.0,
        ],
        slots: [bytemuck::Zeroable::zeroed(); shadows::MAX_LOCAL_SHADOW_SLOTS],
    };
    let local_shadow_atlas_uniform_buf =
        device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-local-shadow-atlas-uniform"),
            contents: bytemuck::bytes_of(&local_shadow_atlas_initial),
            usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        });
    let local_shadow_pass_uniform_buf = device.create_buffer(&etalon::BufferDescriptor {
        label: Some("portal-local-shadow-pass-uniform"),
        size: shadows::LOCAL_SHADOW_UNIFORM_STRIDE * (shadows::MAX_LOCAL_SHADOW_SLOTS as u64),
        usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let local_shadow_pass_bind = device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("portal-local-shadow-pass-bind"),
        layout: &local_shadow_matrix_layout,
        entries: &[etalon::BindGroupEntry {
            binding: 0,
            resource: etalon::BindingResource::Buffer(etalon::BufferBinding {
                buffer: &local_shadow_pass_uniform_buf,
                offset: 0,
                size: std::num::NonZeroU64::new(
                    std::mem::size_of::<shadows::Csm4ShadowUniform>() as u64,
                ),
            }),
        }],
    });
    let ao_uniform_initial = ao::make_uniform(
        width,
        height,
        [
            camera_uniform._padding[1],
            camera_uniform._padding[2],
            camera_uniform._padding[3],
        ],
        crate::render::camera::orbit_forward(camera_uniform.yaw, camera_uniform.pitch),
        0.45,
        0.55,
        0.025,
        8,
        false,
    );
    let ao_uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
        label: Some("portal-screen-space-ao-uniform"),
        contents: bytemuck::bytes_of(&ao_uniform_initial),
        usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
    });
    let atmosphere_profile = AtmospherePreset::from_id(0);
    let atmosphere_uniform = atmosphere::AtmosphereUniform::from_profile(atmosphere_profile);
    let atmosphere_uniform_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
        label: Some("portal-atmosphere-uniform"),
        contents: bytemuck::bytes_of(&atmosphere_uniform),
        usage: etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
    });
    let mesh_material_layout = materials::create_layout(device);
    let mesh_texture_layout = material_textures::create_layout(device);
    let ao_prepass_camera_layout = create_ao_prepass_camera_layout(device);
    let ao_prepass_camera_bind = create_ao_prepass_camera_bind(
        device,
        &ao_prepass_camera_layout,
        &camera_buf,
        &observer_buf,
        &ao_uniform_buf,
    );
    let material_texture_defaults = material_textures::create_defaults(device, queue)?;
    let mip_generator = texture_mips::MipGenerator::new(device);
    let ao_targets = if is_wasm_emulated_gl {
        None
    } else {
        ao::AoTargets::try_new(
            device,
            width,
            height,
            &ao_prepass_camera_layout,
            &mesh_model_layout,
            &mesh_instance_layout,
            &mesh_material_layout,
            &mesh_texture_layout,
            &ao_uniform_buf,
        )
    };
    let mesh_frame_layout = create_mesh_frame_layout(device, !is_wasm_emulated_gl);
    let default_wind_grid_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
        label: Some("portal-default-wind-grid-buf"),
        contents: bytemuck::cast_slice(&[0.0f32; 4]),
        usage: etalon::BufferUsages::STORAGE | etalon::BufferUsages::COPY_DST,
    });
    let ibl_cubemap = super::super::IblCubemapGenerator::new(device);
    ibl_cubemap.populate_brdf_lut(queue);
    let cluster_lights =
        super::super::ClusterLightPipelineGpu::new(device, super::super::MAX_SCENE_LIGHTS as u32);
    let gi_ddgi = super::gi_ddgi::DdgiRuntimeGpu::new(device, queue);

    Ok(InitCoreResources {
        particle_buf,
        uniform_buf,
        telemetry_buf,
        camera,
        camera_ext,
        camera_buf,
        observer,
        observer_buf,
        ambient_shader,
        projector_shader,
        mesh_shader,
        shadow_shader,
        ambient_bind_group_layout,
        ambient_bind_group,
        projector_camera_layout,
        sky_pipeline,
        projector_tensor_layout,
        projector_camera_bind,
        depth_state,
        ambient_pipeline_layout,
        projector_pipeline_layout,
        ambient_pipeline,
        projector_pipeline,
        model_buf,
        mesh_model_layout,
        mesh_model_bind,
        skinning,
        mesh_instance_layout,
        mesh_instances,
        visible_mesh_instances,
        shadow_sampler,
        shadow_matrix_layout,
        local_shadow_matrix_layout,
        shadow_initial,
        shadow_uniform_buf,
        shadow_uniform_bind,
        local_shadow_atlas_initial,
        local_shadow_atlas_uniform_buf,
        local_shadow_pass_uniform_buf,
        local_shadow_pass_bind,
        ao_uniform_buf,
        atmosphere_profile,
        atmosphere_uniform_buf,
        mesh_material_layout,
        mesh_texture_layout,
        ao_prepass_camera_layout,
        ao_prepass_camera_bind,
        material_texture_defaults,
        mip_generator,
        ao_targets,
        mesh_frame_layout,
        default_wind_grid_buf,
        ibl_cubemap,
        cluster_lights,
        gi_ddgi,
    })
}
