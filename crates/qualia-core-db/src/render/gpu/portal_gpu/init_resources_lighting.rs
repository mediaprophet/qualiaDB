// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Shadow, AO, atmosphere, material layout, IBL, clustered light, and DDGI initialization helpers.

use super::super::super::*;
use super::IDENTITY_MAT4;
use crate::render::atmosphere::AtmospherePreset;
use etalon::util::DeviceExt;

pub(super) struct InitLightingResources {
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
    pub(super) webgl2_material_layout: Option<etalon::BindGroupLayout>,
    pub(super) mesh_texture_layout: etalon::BindGroupLayout,
    pub(super) ao_prepass_camera_layout: etalon::BindGroupLayout,
    pub(super) ao_prepass_camera_bind: etalon::BindGroup,
    pub(super) mip_generator: texture_mips::MipGenerator,
    pub(super) ao_targets: Option<ao::AoTargets>,
    pub(super) mesh_frame_layout: etalon::BindGroupLayout,
    pub(super) default_wind_grid_buf: etalon::Buffer,
    pub(super) ibl_cubemap: super::super::super::IblCubemapGenerator,
    pub(super) cluster_lights: super::super::super::ClusterLightPipelineGpu,
    pub(super) gi_ddgi: super::super::gi_ddgi::DdgiRuntimeGpu,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn create_lighting_and_frame_resources(
    device: &etalon::Device,
    queue: &etalon::Queue,
    width: u32,
    height: u32,
    is_wasm_emulated_gl: bool,
    shadow_target: Option<&shadows::ShadowTarget>,
    camera_uniform: &crate::render::telemetry::CameraUniform,
    camera_buf: &etalon::Buffer,
    observer_buf: &etalon::Buffer,
    mesh_model_layout: &etalon::BindGroupLayout,
    mesh_instance_layout: &etalon::BindGroupLayout,
) -> InitLightingResources {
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
    let webgl2_material_layout = is_wasm_emulated_gl.then(|| {
        material_textures::create_webgl2_array_layout(
            device,
            crate::render::lighting::environment_lighting::ENVIRONMENT_LIGHTING_GPU_SIZE as u64,
        )
    });
    let mesh_texture_layout = material_textures::create_layout(device);
    let ao_prepass_camera_layout = create_ao_prepass_camera_layout(device);
    let ao_prepass_camera_bind = create_ao_prepass_camera_bind(
        device,
        &ao_prepass_camera_layout,
        camera_buf,
        observer_buf,
        &ao_uniform_buf,
    );
    let mip_generator = texture_mips::MipGenerator::new(device);
    let ao_targets = if is_wasm_emulated_gl {
        None
    } else {
        ao::AoTargets::try_new(
            device,
            width,
            height,
            &ao_prepass_camera_layout,
            mesh_model_layout,
            mesh_instance_layout,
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
    let ibl_cubemap = super::super::super::IblCubemapGenerator::new(device);
    ibl_cubemap.populate_brdf_lut(queue);
    let cluster_lights = super::super::super::ClusterLightPipelineGpu::new(
        device,
        super::super::super::MAX_SCENE_LIGHTS as u32,
    );
    let gi_ddgi = super::super::gi_ddgi::DdgiRuntimeGpu::new(device, queue);

    InitLightingResources {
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
        webgl2_material_layout,
        mesh_texture_layout,
        ao_prepass_camera_layout,
        ao_prepass_camera_bind,
        mip_generator,
        ao_targets,
        mesh_frame_layout,
        default_wind_grid_buf,
        ibl_cubemap,
        cluster_lights,
        gi_ddgi,
    }
}
