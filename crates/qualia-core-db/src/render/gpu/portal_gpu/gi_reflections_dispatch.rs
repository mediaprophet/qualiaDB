//! Compute pass dispatchers for Hi-Z SSR (`H2`–`H3`) and BVH/RT GI (`H4`–`H5`) (`WP-SOTA-15`).

use super::gi_reflections_pipelines::GiScreenTargets;
use etalon_render::lighting::{RtGiUniformGpu, SsrUniformGpu, RT_SURFEL_BUCKET_COUNT};

#[allow(clippy::too_many_arguments)]
pub(super) fn dispatch_ssr_hiz(
    device: &etalon::Device,
    queue: &etalon::Queue,
    encoder: &mut etalon::CommandEncoder,
    layout: &etalon::BindGroupLayout,
    pipeline: &etalon::ComputePipeline,
    uniform_buf: &etalon::Buffer,
    targets: &GiScreenTargets,
    hdr_texture: &etalon::Texture,
    ibl_specular_view: &etalon::TextureView,
    ibl_brdf_lut_view: &etalon::TextureView,
    ibl_sampler: &etalon::Sampler,
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    eye: [f32; 3],
    ibl_spec_gain: f32,
    hzb_mips: u32,
    width: u32,
    height: u32,
) -> u64 {
    let u = SsrUniformGpu {
        view_proj,
        inv_view_proj,
        eye_and_mip: [eye[0], eye[1], eye[2], hzb_mips.saturating_sub(1) as f32],
        viewport_and_params: [width as f32, height as f32, 0.52, 0.06],
        march_params: [64.0, ibl_spec_gain.clamp(0.0, 1.0), 1.0, 1.0],
    };
    queue.write_buffer(uniform_buf, 0, bytemuck::bytes_of(&u));
    let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("portal-ssr-hiz-bg"),
        layout,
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
                resource: etalon::BindingResource::TextureView(&targets.hzb_full_view),
            },
            etalon::BindGroupEntry {
                binding: 4,
                resource: etalon::BindingResource::TextureView(ibl_specular_view),
            },
            etalon::BindGroupEntry {
                binding: 5,
                resource: etalon::BindingResource::TextureView(ibl_brdf_lut_view),
            },
            etalon::BindGroupEntry {
                binding: 6,
                resource: etalon::BindingResource::Sampler(ibl_sampler),
            },
            etalon::BindGroupEntry {
                binding: 7,
                resource: etalon::BindingResource::TextureView(&targets.hdr_out_view),
            },
        ],
    });
    {
        let mut cp = encoder.begin_compute_pass(&etalon::ComputePassDescriptor {
            label: Some("portal-ssr-hiz"),
            timestamp_writes: None,
        });
        cp.set_pipeline(pipeline);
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

#[allow(clippy::too_many_arguments)]
pub(super) fn dispatch_rt_bvh_gi(
    device: &etalon::Device,
    queue: &etalon::Queue,
    encoder: &mut etalon::CommandEncoder,
    layout: &etalon::BindGroupLayout,
    pipeline: &etalon::ComputePipeline,
    uniform_buf: &etalon::Buffer,
    surfel_buf: &etalon::Buffer,
    targets: &GiScreenTargets,
    hdr_texture: &etalon::Texture,
    bvh_nodes_buf: &etalon::Buffer,
    bvh_tris_buf: &etalon::Buffer,
    bvh_counts: (u32, u32),
    ibl_specular_view: &etalon::TextureView,
    ibl_sampler: &etalon::Sampler,
    scene_lights_buf: &etalon::Buffer,
    scene_light_count: u32,
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    eye: [f32; 3],
    frame_index: u32,
    seam_safe: bool,
    sun_dir: [f32; 3],
    sun_intensity: f32,
    ambient_intensity: f32,
    sky_enabled: bool,
    width: u32,
    height: u32,
) -> u64 {
    let (nodes, tris) = bvh_counts;
    let u = RtGiUniformGpu {
        view_proj,
        inv_view_proj,
        eye_and_frame: [
            eye[0],
            eye[1],
            eye[2],
            if seam_safe { -1.0 } else { frame_index as f32 },
        ],
        sun_dir_intensity: [sun_dir[0], sun_dir[1], sun_dir[2], sun_intensity],
        viewport_and_surfel: [width as f32, height as f32, 0.55, 0.25],
        counts: [nodes, tris, RT_SURFEL_BUCKET_COUNT, scene_light_count],
        weights: [1.0, 0.035, 0.70, if sky_enabled { 1.0 } else { 0.0 }],
        sky_and_ambient: [0.02, 0.025, 0.035, ambient_intensity],
    };
    queue.write_buffer(uniform_buf, 0, bytemuck::bytes_of(&u));
    let bg = device.create_bind_group(&etalon::BindGroupDescriptor {
        label: Some("portal-rt-bvh-gi-bg"),
        layout,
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
                resource: bvh_nodes_buf.as_entire_binding(),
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
            label: Some("portal-rt-bvh-gi"),
            timestamp_writes: None,
        });
        cp.set_pipeline(pipeline);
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

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn readback_occupied_surfel_buckets(
    device: &etalon::Device,
    queue: &etalon::Queue,
    surfel_buf: &etalon::Buffer,
) -> Result<usize, String> {
    use etalon_render::lighting::RtSurfelBucketGpu;
    let byte_len =
        ((RT_SURFEL_BUCKET_COUNT as usize) * std::mem::size_of::<RtSurfelBucketGpu>()) as u64;
    let staging = device.create_buffer(&etalon::BufferDescriptor {
        label: Some("portal-rt-surfel-readback"),
        size: byte_len,
        usage: etalon::BufferUsages::COPY_DST | etalon::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut enc = device.create_command_encoder(&etalon::CommandEncoderDescriptor {
        label: Some("portal-rt-surfel-readback-enc"),
    });
    enc.copy_buffer_to_buffer(surfel_buf, 0, &staging, 0, byte_len);
    queue.submit(Some(enc.finish()));
    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(etalon::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    let _ = device.poll(etalon::PollType::wait_indefinitely());
    rx.recv()
        .map_err(|e| format!("surfel readback channel closed: {e}"))?
        .map_err(|e| format!("surfel readback map failed: {e:?}"))?;
    let data = slice
        .get_mapped_range()
        .map_err(|e| format!("surfel readback range failed: {e:?}"))?;
    let buckets: &[RtSurfelBucketGpu] = bytemuck::cast_slice(&data);
    let occupied = buckets
        .iter()
        .filter(|b| b.tag_frame[0] != 0 && b.irradiance_fp_count[3] > 0)
        .count();
    drop(data);
    staging.unmap();
    Ok(occupied)
}
