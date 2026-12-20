//! Hardware `EXPERIMENTAL_RAY_QUERY` BLAS/TLAS & `RT_RAY_QUERY_GI_WGSL` dispatch runtime
//! for `H4`–`H5` ray-traced reflections, soft shadows, and surfel GI (`WP-SOTA-15`).

use super::gi_reflections_pipelines::GiScreenTargets;
use etalon::util::DeviceExt;
use etalon_render::lighting::{RtGiUniformGpu, SceneBvhTriGpu, RT_SURFEL_BUCKET_COUNT};
use etalon_render::shaders::RT_RAY_QUERY_GI_WGSL;

/// Hardware acceleration structure + `RT_RAY_QUERY_GI_WGSL` compute pipeline state.
/// Instantiated only when the GPU adapter exposes `Features::EXPERIMENTAL_RAY_QUERY`.
pub(super) struct HwRayQueryGpu {
    layout: etalon::BindGroupLayout,
    pipeline: etalon::ComputePipeline,
    _vertex_buf: Option<etalon::Buffer>,
    _blas: Option<etalon::Blas>,
    tlas: Option<etalon::Tlas>,
    bvh_generation: u64,
    tri_count: u32,
}

impl HwRayQueryGpu {
    pub(super) fn try_new(device: &etalon::Device) -> Option<Self> {
        if !device
            .features()
            .contains(etalon::Features::EXPERIMENTAL_RAY_QUERY)
        {
            return None;
        }
        let cs = etalon::ShaderStages::COMPUTE;
        let layout = device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
            label: Some("portal-rt-ray-query-gi-layout"),
            entries: &[
                buf_entry(0, cs, etalon::BufferBindingType::Uniform),
                tex_entry(1, cs, etalon::TextureViewDimension::D2, false),
                tex_entry(2, cs, etalon::TextureViewDimension::D2, false),
                tex_entry(3, cs, etalon::TextureViewDimension::D2, false),
                etalon::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: cs,
                    ty: etalon::BindingType::AccelerationStructure {
                        vertex_return: false,
                    },
                    count: None,
                },
                buf_entry(
                    5,
                    cs,
                    etalon::BufferBindingType::Storage { read_only: true },
                ),
                tex_entry(6, cs, etalon::TextureViewDimension::Cube, true),
                etalon::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: cs,
                    ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                    count: None,
                },
                buf_entry(8, cs, etalon::BufferBindingType::Uniform),
                buf_entry(
                    9,
                    cs,
                    etalon::BufferBindingType::Storage { read_only: false },
                ),
                etalon::BindGroupLayoutEntry {
                    binding: 10,
                    visibility: cs,
                    ty: etalon::BindingType::StorageTexture {
                        access: etalon::StorageTextureAccess::WriteOnly,
                        format: etalon::TextureFormat::Rgba16Float,
                        view_dimension: etalon::TextureViewDimension::D2,
                    },
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("portal-rt-ray-query-gi-shader"),
            source: etalon::ShaderSource::Wgsl(RT_RAY_QUERY_GI_WGSL.into()),
        });
        let pl = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("portal-rt-ray-query-gi-pl"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_compute_pipeline(&etalon::ComputePipelineDescriptor {
            label: Some("portal-rt-ray-query-gi-pipeline"),
            layout: Some(&pl),
            module: &module,
            entry_point: Some("cs_rt_ray_query_gi"),
            compilation_options: Default::default(),
            cache: None,
        });
        Some(Self {
            layout,
            pipeline,
            _vertex_buf: None,
            _blas: None,
            tlas: None,
            bvh_generation: u64::MAX,
            tri_count: 0,
        })
    }

    /// Rebuilds the hardware BLAS & TLAS whenever the scene triangle list changes so
    /// `RayIntersection.primitive_index` indexes `bvh_tris` 1-to-1.
    pub(super) fn sync_accel_structures(
        &mut self,
        device: &etalon::Device,
        encoder: &mut etalon::CommandEncoder,
        tris: &[SceneBvhTriGpu],
        bvh_generation: u64,
    ) -> bool {
        if tris.is_empty() {
            return false;
        }
        if self.bvh_generation == bvh_generation && self.tlas.is_some() {
            return true;
        }
        let mut verts: Vec<[f32; 3]> = Vec::with_capacity(tris.len() * 3);
        for tri in tris {
            let v0 = [tri.v0_metallic[0], tri.v0_metallic[1], tri.v0_metallic[2]];
            let v1 = [
                v0[0] + tri.e1_roughness[0],
                v0[1] + tri.e1_roughness[1],
                v0[2] + tri.e1_roughness[2],
            ];
            let v2 = [
                v0[0] + tri.e2_ior[0],
                v0[1] + tri.e2_ior[1],
                v0[2] + tri.e2_ior[2],
            ];
            verts.push(v0);
            verts.push(v1);
            verts.push(v2);
        }
        let vertex_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("portal-rt-blas-vertices"),
            contents: bytemuck::cast_slice(&verts),
            usage: etalon::BufferUsages::BLAS_INPUT,
        });
        let size_desc = etalon::BlasTriangleGeometrySizeDescriptor {
            vertex_format: etalon::VertexFormat::Float32x3,
            vertex_count: verts.len() as u32,
            index_format: None,
            index_count: None,
            flags: etalon::AccelerationStructureGeometryFlags::OPAQUE,
        };
        let blas = device.create_blas(
            &etalon::CreateBlasDescriptor {
                label: Some("portal-rt-scene-blas"),
                flags: etalon::AccelerationStructureFlags::PREFER_FAST_TRACE,
                update_mode: etalon::AccelerationStructureUpdateMode::Build,
            },
            etalon::BlasGeometrySizeDescriptors::Triangles {
                descriptors: vec![size_desc.clone()],
            },
        );
        let mut tlas = device.create_tlas(&etalon::CreateTlasDescriptor {
            label: Some("portal-rt-scene-tlas"),
            max_instances: 1,
            flags: etalon::AccelerationStructureFlags::PREFER_FAST_TRACE,
            update_mode: etalon::AccelerationStructureUpdateMode::Build,
        });
        let identity_3x4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        tlas[0] = Some(etalon::TlasInstance::new(&blas, identity_3x4, 0, 0xFF));
        let build_entry = etalon::BlasBuildEntry {
            blas: &blas,
            geometry: etalon::BlasGeometries::TriangleGeometries(vec![
                etalon::BlasTriangleGeometry {
                    size: &size_desc,
                    vertex_buffer: &vertex_buf,
                    first_vertex: 0,
                    vertex_stride: std::mem::size_of::<[f32; 3]>() as u64,
                    index_buffer: None,
                    first_index: None,
                    transform_buffer: None,
                    transform_buffer_offset: None,
                },
            ]),
        };
        encoder
            .build_acceleration_structures(std::iter::once(&build_entry), std::iter::once(&tlas));
        self._vertex_buf = Some(vertex_buf);
        self._blas = Some(blas);
        self.tlas = Some(tlas);
        self.bvh_generation = bvh_generation;
        self.tri_count = tris.len() as u32;
        true
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn dispatch(
        &self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        uniform_buf: &etalon::Buffer,
        surfel_buf: &etalon::Buffer,
        targets: &GiScreenTargets,
        hdr_texture: &etalon::Texture,
        bvh_tris_buf: &etalon::Buffer,
        ibl_specular_view: &etalon::TextureView,
        ibl_sampler: &etalon::Sampler,
        scene_lights_buf: &etalon::Buffer,
        scene_light_count: u32,
        view_proj: [[f32; 4]; 4],
        inv_view_proj: [[f32; 4]; 4],
        eye: [f32; 3],
        frame_index: u32,
        sun_dir: [f32; 3],
        sun_intensity: f32,
        ambient_intensity: f32,
        sky_enabled: bool,
        width: u32,
        height: u32,
    ) -> u64 {
        let Some(tlas) = self.tlas.as_ref() else {
            return 0;
        };
        let u = RtGiUniformGpu {
            view_proj,
            inv_view_proj,
            eye_and_frame: [eye[0], eye[1], eye[2], frame_index as f32],
            sun_dir_intensity: [sun_dir[0], sun_dir[1], sun_dir[2], sun_intensity],
            viewport_and_surfel: [width as f32, height as f32, 0.55, 0.25],
            counts: [0, self.tri_count, RT_SURFEL_BUCKET_COUNT, scene_light_count],
            weights: [1.0, 0.035, 0.70, if sky_enabled { 1.0 } else { 0.0 }],
            sky_and_ambient: [0.02, 0.025, 0.035, ambient_intensity],
        };
        queue.write_buffer(uniform_buf, 0, bytemuck::bytes_of(&u));
        let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("portal-rt-ray-query-gi-bg"),
            layout: &self.layout,
            entries: &[
                etalon::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 1,
                    resource: etalon::BindingResource::TextureView(&targets.scene_copy_view),
                },
                etalon::BindGroupEntry {
                    binding: 2,
                    resource: etalon::BindingResource::TextureView(&targets.gbuf_view),
                },
                etalon::BindGroupEntry {
                    binding: 3,
                    resource: etalon::BindingResource::TextureView(&targets.hzb_mip_views[0]),
                },
                etalon::BindGroupEntry {
                    binding: 4,
                    resource: tlas.as_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 5,
                    resource: bvh_tris_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 6,
                    resource: etalon::BindingResource::TextureView(ibl_specular_view),
                },
                etalon::BindGroupEntry {
                    binding: 7,
                    resource: etalon::BindingResource::Sampler(ibl_sampler),
                },
                etalon::BindGroupEntry {
                    binding: 8,
                    resource: scene_lights_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 9,
                    resource: surfel_buf.as_entire_binding(),
                },
                etalon::BindGroupEntry {
                    binding: 10,
                    resource: etalon::BindingResource::TextureView(&targets.hdr_out_view),
                },
            ],
        });
        {
            let mut cp = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
                label: Some("portal-rt-ray-query-gi"),
                timestamp_writes: None,
            });
            cp.set_pipeline(&self.pipeline);
            cp.set_bind_group(0, &bg, &[]);
            cp.dispatch_workgroups(width.div_ceil(8), height.div_ceil(8), 1);
        }
        encoder.copy_texture_to_texture(
            targets.hdr_out_tex.as_image_copy(),
            hdr_texture.as_image_copy(),
            etalon::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        1
    }
}

fn buf_entry(
    binding: u32,
    visibility: etalon::ShaderStages,
    ty: etalon::BufferBindingType,
) -> etalon::BindGroupLayoutEntry {
    etalon::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: etalon::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn tex_entry(
    binding: u32,
    visibility: etalon::ShaderStages,
    view_dimension: etalon::TextureViewDimension,
    filterable: bool,
) -> etalon::BindGroupLayoutEntry {
    etalon::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: etalon::BindingType::Texture {
            sample_type: etalon::TextureSampleType::Float { filterable },
            view_dimension,
            multisampled: false,
        },
        count: None,
    }
}
