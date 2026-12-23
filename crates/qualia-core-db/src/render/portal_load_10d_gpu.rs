//! GPU mesh and texture upload helpers for decoded `.10d` buffers.

use super::Load10dGpuBuffers;
use crate::container_10d::{MaterialRecord, SubmeshRange};

/// Upload the decoded `load_10d` buffers. Authored MAT3/MAT4 is used when present;
/// otherwise UV0 uses the legacy default material. Empty `colors` is the GPU grey default.
pub fn upload_load_10d_to_gpu(
    gpu: &mut crate::render::gpu::PortalGpu,
    decoded: &Load10dGpuBuffers,
) -> Result<u32, String> {
    upload_load_10d_to_gpu_with_textures(gpu, decoded, &[])
}

/// Upload mesh plus optional PNG/KTX2 albedo (or other MAT maps).
///
/// Under default (non-strict) mode, texture ingest/transcode/upload failures record a
/// `swallowed_gpu_errors` telemetry count and skip the failing map so the mesh still draws.
/// Under `ETALON_STRICT_NO_FALLBACK=1`, any texture ingest, transcode skip, or GPU upload
/// failure hard-fails with an explicit error instead of skipping.
pub fn upload_load_10d_to_gpu_with_textures(
    gpu: &mut crate::render::gpu::PortalGpu,
    decoded: &Load10dGpuBuffers,
    texture_bytes: &[&[u8]],
) -> Result<u32, String> {
    let use_legacy_colour =
        decoded.materials.is_empty() && decoded.uv0.is_none() && texture_bytes.is_empty();
    if use_legacy_colour {
        return Ok(gpu.upload_mesh_colored_with_frames(
            &decoded.positions,
            &decoded.colors,
            decoded.normals.as_deref(),
            decoded.tangents.as_deref(),
            &decoded.indices,
        ));
    }

    let (mut materials, ranges) = if decoded.materials.is_empty() {
        let material = MaterialRecord::legacy_default();
        let material_id = material.id;
        let index_count = u32::try_from(decoded.indices.len())
            .map_err(|_| "10d index count exceeds u32".to_string())?;
        (
            vec![material],
            vec![SubmeshRange {
                first_index: 0,
                index_count,
                material_id,
                semantic_id: 0,
            }],
        )
    } else {
        (decoded.materials.clone(), decoded.ranges.clone())
    };

    bind_and_upload_textures(gpu, &mut materials, texture_bytes)?;

    let triangles = gpu.upload_mesh_colored_with_frames_and_materials_and_uv0(
        &decoded.positions,
        &decoded.colors,
        decoded.normals.as_deref(),
        decoded.tangents.as_deref(),
        decoded.uv0.as_deref(),
        &decoded.indices,
        &materials,
        &ranges,
    )?;
    if decoded.field_representation == "SignedDistanceBrickSurface" {
        // Each indexed chunk owns one identity transform. The existing native
        // group pass picks the visible chunk's full 64-bit wall hash.
        use crate::render::instance_culling::GpuInstanceRecord;
        const IDENTITY: [[f32; 4]; 4] = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ];
        let mut groups = Vec::with_capacity(ranges.len() * 4);
        let mut instances = Vec::with_capacity(ranges.len());
        for (slot, range) in ranges.iter().enumerate() {
            groups.extend([range.first_index, range.index_count, slot as u32, 1]);
            instances.push(GpuInstanceRecord::new(IDENTITY, range.semantic_id));
        }
        gpu.set_mesh_instance_groups_packed(&groups, bytemuck::cast_slice(&instances))?;
    }
    Ok(triangles)
}

fn bind_and_upload_textures(
    gpu: &mut crate::render::gpu::PortalGpu,
    materials: &mut [MaterialRecord],
    texture_bytes: &[&[u8]],
) -> Result<(), String> {
    use crate::render::portal_load_textures::{
        ingest_portal_texture, material_references_digest, upload_portal_texture_rgba8,
        PortalTextureIngest,
    };
    let strict = crate::render::gpu::strict_no_fallback_enabled();
    for (idx, bytes) in texture_bytes.iter().enumerate() {
        let ingest = match ingest_portal_texture(None, bytes) {
            Ok(ing @ (PortalTextureIngest::Rgba8(_) | PortalTextureIngest::CompressedKtx2(_))) => {
                ing
            }
            Ok(PortalTextureIngest::SkippedTranscode) => {
                gpu.record_swallowed_gpu_error();
                if strict {
                    return Err(format!(
                        "ETALON_STRICT_NO_FALLBACK: texture[{idx}] transcode skipped"
                    ));
                }
                continue;
            }
            Err(error) => {
                gpu.record_swallowed_gpu_error();
                if strict {
                    return Err(format!(
                        "ETALON_STRICT_NO_FALLBACK: texture[{idx}] ingest failed: {error}"
                    ));
                }
                continue;
            }
        };
        let digest = match &ingest {
            PortalTextureIngest::Rgba8(t) => t.digest,
            PortalTextureIngest::CompressedKtx2(t) => t.digest,
            PortalTextureIngest::SkippedTranscode => unreachable!(),
        };
        if !materials
            .iter()
            .any(|material| material_references_digest(material, digest))
        {
            if let Some(material) = materials
                .iter_mut()
                .find(|material| material.base_color_texture == [0; 32])
            {
                material.base_color_texture = digest;
            }
        }
        let upload_res = match &ingest {
            PortalTextureIngest::Rgba8(tex) => upload_portal_texture_rgba8(gpu, materials, tex),
            PortalTextureIngest::CompressedKtx2(comp) => gpu
                .upload_resident_texture_compressed_ktx2(
                    crate::render::gpu::TextureColorSpace::Srgb,
                    crate::render::gpu::TextureMipSemantic::Color,
                    comp,
                )
                .map_err(|e| format!("portal compressed texture upload: {e}")),
            PortalTextureIngest::SkippedTranscode => unreachable!(),
        };
        if let Err(error) = upload_res {
            gpu.record_swallowed_gpu_error();
            if strict {
                return Err(format!(
                    "ETALON_STRICT_NO_FALLBACK: texture[{idx}] GPU upload failed: {error:?}"
                ));
            }
        }
    }
    Ok(())
}
