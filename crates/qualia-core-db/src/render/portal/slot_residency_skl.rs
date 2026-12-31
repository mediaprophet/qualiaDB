// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Skeletal (`SKL1` / `SKL2`) decoding and GPU palette evaluation helpers for `slot_residency`.
//! Preserves authored `SKL1` `Joint { parent, rest_local, inverse_bind }` hierarchies and
//! multi-keyframe `Clip` / `Track` / `Key` tracks so they evaluate cleanly into GPU skinning palettes.

use crate::container_10d::skeletal_section::{SkeletalSection, SkeletalSectionPayload, SKL2_MAGIC};
use crate::render::skeletal::{
    compose_palette_into, sample_pose_into, Clip, GpuSkinMorphVertex, Joint, Key, Motor,
    SkeletalError, Track,
};

use super::{skl2_runtime, PortalError};
use crate::container_10d::{
    self, header::Container10dHeader, MaterialContainerError, MaterialRecord, OpacityMode,
    SubmeshRange, TextureCoordinateContainerError,
};
use crate::render::portal_load_10d;
use super::SlotMeshData;
const MAX_SLOT_MATERIAL_RANGES: usize = 4_096;

/// Owned `SKL1` clip metadata preserved from `.10d` `SectionType::SkeletalAnimation`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skl1ClipRecord {
    pub id: u64,
    pub duration: f64,
    pub first_track: u32,
    pub track_count: u32,
    pub looping: bool,
}

/// Owned `SKL1` rig retaining full joint hierarchy, inverse-bind motors, and animation clips.
#[derive(Debug, Clone)]
pub struct Skl1DecodedRig {
    pub joints: Vec<Joint>,
    pub joint_ids: Vec<u64>,
    pub clips: Vec<Skl1ClipRecord>,
    pub tracks: Vec<Track>,
    pub keys: Vec<Key>,
    pub gpu_joint_offset: u16,
}

impl Skl1DecodedRig {
    /// Copies validated `SKL1` joints, ids, clips, tracks, and keys from a zero-copy section view.
    pub fn from_section(skl1: &SkeletalSection<'_>) -> Result<Self, PortalError> {
        let c = skl1.counts();
        let mut joints = Vec::with_capacity(c.joints);
        let mut joint_ids = Vec::with_capacity(c.joints);
        for i in 0..c.joints {
            let j = skl1
                .joint(i)
                .ok_or_else(|| PortalError::DecodeFailed("10d skl1 missing joint".into()))?;
            let id = skl1
                .joint_id(i)
                .ok_or_else(|| PortalError::DecodeFailed("10d skl1 missing joint id".into()))?;
            joints.push(j);
            joint_ids.push(id);
        }
        let mut clips = Vec::with_capacity(c.clips);
        for i in 0..c.clips {
            let cl = skl1
                .clip(i)
                .ok_or_else(|| PortalError::DecodeFailed("10d skl1 missing clip".into()))?;
            clips.push(Skl1ClipRecord {
                id: cl.id,
                duration: cl.duration,
                first_track: cl.first_track,
                track_count: cl.track_count,
                looping: cl.looping,
            });
        }
        let mut tracks = Vec::with_capacity(c.tracks);
        for i in 0..c.tracks {
            tracks.push(
                skl1.track(i)
                    .ok_or_else(|| PortalError::DecodeFailed("10d skl1 missing track".into()))?,
            );
        }
        let mut keys = Vec::with_capacity(c.keys);
        for i in 0..c.keys {
            keys.push(
                skl1.key(i)
                    .ok_or_else(|| PortalError::DecodeFailed("10d skl1 missing key".into()))?,
            );
        }
        Ok(Self {
            joints,
            joint_ids,
            clips,
            tracks,
            keys,
            gpu_joint_offset: 0,
        })
    }

    #[inline]
    pub fn joint_count(&self) -> usize {
        self.joints.len()
    }

    /// Evaluates `clip_index` at `time_s` into a GPU skinning palette (`world * inverse_bind`).
    pub fn evaluate_skin_palette(&self, clip_index: usize, time_s: f64) -> Result<Vec<Motor>, SkeletalError> {
        let n = self.joints.len();
        if n == 0 || !time_s.is_finite() || time_s < 0.0 {
            return Err(SkeletalError::InvalidInput);
        }
        let mut locals = vec![Motor::identity(); n];
        if let Some(rec) = self.clips.get(clip_index) {
            let end = (rec.first_track as usize)
                .checked_add(rec.track_count as usize)
                .ok_or(SkeletalError::InvalidInput)?;
            let clip_tracks = self
                .tracks
                .get(rec.first_track as usize..end)
                .ok_or(SkeletalError::InvalidInput)?;
            let clip = Clip {
                duration: rec.duration,
                looping: rec.looping,
                tracks: clip_tracks,
                keys: &self.keys,
            };
            sample_pose_into(&self.joints, clip, time_s, None, 0.0, &mut locals)?;
        } else {
            for (dst, j) in locals.iter_mut().zip(&self.joints) {
                *dst = j.rest_local;
            }
        }
        let mut world = vec![Motor::identity(); n];
        let mut palette = vec![Motor::identity(); n];
        compose_palette_into(&self.joints, &locals, Motor::identity(), &mut world, &mut palette)?;
        Ok(palette)
    }
}

/// Decodes either an `SKL2` biomechanical section or an `SKL1` keyframe skeletal section while
/// preserving full `SKL1` joint/clip/track/key data for GPU skinning palette evaluation.
pub fn decode_slot_skeletal_section(
    sl: &[u8],
    had_explicit_mesh: bool,
    stride: u16,
    elem_count: u32,
    positions: &[[f32; 3]],
    triangles: &[[u32; 3]],
) -> Result<(Vec<GpuSkinMorphVertex>, Option<SkeletalSectionPayload>, Option<Skl1DecodedRig>), PortalError> {
    let vlen = positions.len();
    let mut skin_morph = vec![GpuSkinMorphVertex::static_neutral(); vlen];
    if sl.starts_with(&SKL2_MAGIC) {
        let skl2 = SkeletalSectionPayload::from_bytes(sl)
            .map_err(|e| PortalError::DecodeFailed(format!("10d skl2: {e:?}")))?;
        skin_morph = skl2_runtime::build_skl2_skin_morph_vertices(&skl2, positions, triangles, 0);
        return Ok((skin_morph, Some(skl2), None));
    }
    if had_explicit_mesh && stride == 0 && elem_count == 0 {
        let skl1 = SkeletalSection::parse(sl, vlen)
            .map_err(|e| PortalError::DecodeFailed(format!("10d skl1: {e:?}")))?;
        let ml = skl1.counts().joints.saturating_sub(1) as u16;
        for (vi, dst) in skin_morph.iter_mut().enumerate() {
            if let Some(sw) = skl1.skin(vi) {
                *dst = GpuSkinMorphVertex {
                    joints: sw.joints.map(|j| j.min(ml)),
                    weights: sw.weights,
                    ..GpuSkinMorphVertex::static_neutral()
                };
            }
        }
        let decoded = Skl1DecodedRig::from_section(&skl1)?;
        return Ok((skin_morph, None, Some(decoded)));
    }
    Ok((skin_morph, None, None))
}

fn orthonormal_tangent(n: [f32; 3]) -> [f32; 4] {
    let a = if n[0].abs() < 0.8 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let c = [n[1] * a[2] - n[2] * a[1], n[2] * a[0] - n[0] * a[2], n[0] * a[1] - n[1] * a[0]];
    let len = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt();
    if len > f32::EPSILON && len.is_finite() { [c[0] / len, c[1] / len, c[2] / len, 1.0] } else { [1.0, 0.0, 0.0, 1.0] }
}

/// Decodes a `.10d` container into a `SlotMeshData` plus any preserved `SKL1` rig/clip data.
pub fn decode_10d_to_slot_mesh_with_skl1(
    bytes: &mut [u8],
    rgba: [f32; 4],
    lod_level: u8,
) -> Result<(SlotMeshData, Option<Skl1DecodedRig>), PortalError> {
    if bytes.is_empty() { return Err(PortalError::EmptyPayload); }
    let header = Container10dHeader::parse(bytes).map_err(|e| PortalError::DecodeFailed(format!("10d header: {e:?}")))?;
    container_10d::verify_whole_file_crc32c(bytes).map_err(|e| PortalError::DecodeFailed(format!("10d crc32c: {e:?}")))?;
    let sdf = portal_load_10d::decode_sdfb_mesh(bytes).map_err(|e| PortalError::DecodeFailed(format!("10d sdfb: {e:?}")))?;
    let descs = container_10d::parse_section_table(bytes, &header).map_err(|e| PortalError::DecodeFailed(format!("10d sections: {e:?}")))?;
    let (mut mesh_opt, mut has_holo, mut surface_colors, mut skel_range) = (None, false, None, None);
    for desc in descs.iter() {
        let Some(st) = container_10d::SectionType::from_u8(desc.section_type) else { continue; };
        let (off, len) = (desc.byte_offset as usize, desc.byte_length as usize);
        if off.saturating_add(len) > bytes.len() { continue; }
        match st {
            container_10d::SectionType::QuantizedMesh if sdf.is_none() => mesh_opt = container_10d::decode_mesh_section(&bytes[off..off + len]).ok(),
            container_10d::SectionType::SurfaceReading => surface_colors = container_10d::surface_reading::decode_surface_reading(&bytes[off..off + len]),
            container_10d::SectionType::SkeletalAnimation => skel_range = Some((off, len, desc.stride, desc.element_count)),
            container_10d::SectionType::ManifoldIdentityV2 | container_10d::SectionType::ProceduralSynthesis | container_10d::SectionType::EntityOntology => has_holo = true,
            _ => {}
        }
    }
    let had_explicit = mesh_opt.is_some();
    let (mesh, sdf_ranges) = if let Some(s) = sdf { (s.mesh, Some(s.ranges)) } else {
        match mesh_opt {
            Some(m) => (m, None),
            None if has_holo => (portal_load_10d::synthesize_holographic_proxy_box_mesh([-0.5; 3], [0.5; 3]), None),
            None => return Err(PortalError::DecodeFailed("missing mesh section".into())),
        }
    };
    let vlen = mesh.positions.len();
    let indices: Vec<u32> = mesh.triangles.iter().flatten().copied().collect();
    let index_count = u32::try_from(indices.len()).map_err(|_| PortalError::DecodeFailed("index count overflow".into()))?;
    if vlen == 0 || index_count == 0 { return Err(PortalError::EmptyPayload); }

    let mut uvs = vec![[0.0f32; 2]; vlen];
    if had_explicit {
        match container_10d::read_texture_coordinate_section_into(bytes, vlen, &mut uvs) {
            Ok(_) | Err(TextureCoordinateContainerError::Missing) => {}
            Err(e) => return Err(PortalError::DecodeFailed(format!("10d uv0: {e:?}"))),
        }
    }
    let (authored_n, authored_t) = if had_explicit {
        container_10d::read_container_mesh_frames_with_limits(
            bytes, vlen, container_10d::MeshFrameDecodeLimits { max_vertices: container_10d::MAX_NORMAL_COUNT, max_payload_bytes: 64 << 20, max_decoded_bytes: 256 << 20 },
        ).map_err(|e| PortalError::DecodeFailed(format!("10d frames: {e:?}")))?.map(|f| (f.normals, f.tangents)).unwrap_or_default()
    } else { (None, None) };
    let mut normals = match authored_n {
        Some(n) if n.len() == vlen => n,
        _ => { let mut n = vec![[0.0f32; 3]; vlen]; let _ = crate::render::mesh_surface_frames::vertex_normals_into(&mesh.positions, &mesh.triangles, &mut n); n }
    };
    for n in &mut normals {
        let l2 = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
        if !l2.is_finite() || l2 <= f32::EPSILON { *n = [0.0, 1.0, 0.0]; }
    }
    let tangents = match authored_t {
        Some(t) if t.len() == vlen => t,
        _ => {
            let (mut frames, mut scratch) = (vec![[0.0f32; 4]; vlen], vec![[0.0f32; 6]; vlen]);
            if vlen <= 1_048_576 && crate::render::mesh_tangent_frames::tangents_from_uvs_into(&mesh.positions, &uvs, &normals, &indices, &mut frames, &mut scratch).is_ok() {
                for (t, &n) in frames.iter_mut().zip(&normals) {
                    let l2 = t[0] * t[0] + t[1] * t[1] + t[2] * t[2];
                    if !l2.is_finite() || l2 <= f32::EPSILON || (t[3].abs() - 1.0).abs() > 1e-3 { *t = orthonormal_tangent(n); }
                }
                frames
            } else { normals.iter().copied().map(orthonormal_tangent).collect() }
        }
    };
    let req_alpha = rgba[3].clamp(0.0, 1.0);
    let colors = match surface_colors {
        Some(mut sc) if sc.len() == vlen => { for c in &mut sc { c[3] = (c[3] * req_alpha).clamp(0.0, 1.0); } sc }
        _ => vec![[rgba[0], rgba[1], rgba[2], req_alpha]; vlen],
    };
    let def = MaterialRecord::legacy_default();
    let default_mats = || (vec![def], vec![SubmeshRange { first_index: 0, index_count, material_id: def.id, semantic_id: 0 }]);
    let (mut materials, submesh_ranges) = if let Some(ranges) = sdf_ranges { (vec![def], ranges) }
    else if !had_explicit { default_mats() }
    else {
        match container_10d::material_container_counts(bytes) {
            Ok((mc, rc)) if mc > 0 && rc > 0 && rc <= MAX_SLOT_MATERIAL_RANGES => {
                let mut mats = vec![def; mc];
                let mut rngs = vec![SubmeshRange { first_index: 0, index_count: 0, material_id: 0, semantic_id: 0 }; rc];
                container_10d::read_material_section_into(bytes, index_count, &mut mats, &mut rngs)
                    .map_err(|e| PortalError::DecodeFailed(format!("10d mat: {e:?}")))?;
                mats.sort_by_key(|m| m.id);
                (mats, rngs)
            }
            Err(MaterialContainerError::Missing) => default_mats(),
            _ => return Err(PortalError::DecodeFailed("invalid 10d material section".into())),
        }
    };
    if req_alpha < 0.999 {
        for m in &mut materials {
            m.opacity_mode = OpacityMode::Blend;
            if !m.multiply_vertex_color { m.base_color[3] = (m.base_color[3] * req_alpha).clamp(0.0, 1.0); }
        }
    }
    let material_ids: Vec<u64> = materials.iter().map(|m| m.id).collect();
    let (skin_morph, skl2_payload, skl1_rig) = match skel_range {
        Some((off, len, stride, elem_count)) => decode_slot_skeletal_section(
            &bytes[off..off + len], had_explicit, u16::try_from(stride).unwrap_or(u16::MAX), elem_count, &mesh.positions, &mesh.triangles,
        )?,
        None => (vec![GpuSkinMorphVertex::static_neutral(); vlen], None, None),
    };
    let data = SlotMeshData { positions: mesh.positions, colors, normals, tangents, uvs, indices, material_ids, materials, submesh_ranges, skin_morph, skl2_payload, lod_level };
    data.validate()?;
    Ok((data, skl1_rig))
}

pub fn decode_10d_to_slot_mesh(bytes: &mut [u8], rgba: [f32; 4], lod_level: u8) -> Result<SlotMeshData, PortalError> {
    decode_10d_to_slot_mesh_with_skl1(bytes, rgba, lod_level).map(|(mesh, _)| mesh)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::container_10d::skeletal_section::{encode_skeletal_section_into, ClipRecord, SkeletalData};
    use crate::render::skeletal::SkinWeight;

    #[test]
    fn skl1_decode_preserves_joints_and_clips_for_palette_evaluation() {
        let rest_root = Motor::from_translation(0.0, 1.0, 0.0);
        let rest_child = Motor::from_translation(0.0, 0.5, 0.0);
        let bind_child = rest_root.mul(&rest_child).normalize();
        let joints = [
            Joint { parent: None, rest_local: rest_root, inverse_bind: rest_root.conjugate().normalize() },
            Joint { parent: Some(0), rest_local: rest_child, inverse_bind: bind_child.conjugate().normalize() },
        ];
        let joint_ids = [10u64, 20u64];
        let skin = [
            SkinWeight { joints: [0, 0, 0, 0], weights: [1.0, 0.0, 0.0, 0.0] },
            SkinWeight { joints: [1, 0, 0, 0], weights: [1.0, 0.0, 0.0, 0.0] },
        ];
        let (s, c) = (0.5_f64 * 0.6).sin_cos();
        let keys = [
            Key { time: 0.0, local: rest_child },
            Key { time: 1.0, local: Motor::from_rotation_translation([c, 0.0, 0.0, s], [0.0, 0.5, 0.0]) },
        ];
        let tracks = [Track { joint: 1, first_key: 0, key_count: 2 }];
        let clips = [ClipRecord { id: 99, duration: 1.0, first_track: 0, track_count: 1, looping: true }];
        let mut buf = vec![0u8; 4096];
        let n = encode_skeletal_section_into(
            &SkeletalData { joints: &joints, joint_ids: &joint_ids, skin: &skin, clips: &clips, tracks: &tracks, keys: &keys },
            &mut buf,
        ).expect("encode skl1");
        let positions = [[0.0f32, 1.0, 0.0], [0.0, 1.5, 0.0]];
        let (_, skl2_opt, skl1_opt) = decode_slot_skeletal_section(&buf[..n], true, 0, 0, &positions, &[]).expect("decode skl1");
        assert!(skl2_opt.is_none());
        let rig = skl1_opt.expect("SKL1 rig must be preserved");
        assert_eq!(rig.joints.len(), 2);
        assert_eq!(rig.clips.len(), 1);
        assert_eq!(rig.tracks.len(), 1);
        assert_eq!(rig.keys.len(), 2);
        let p0 = rig.evaluate_skin_palette(0, 0.0).expect("t=0 palette");
        assert!((p0[1].r_w - 1.0).abs() < 1e-6);
        let p1 = rig.evaluate_skin_palette(0, 1.0).expect("t=1 palette");
        assert!((p1[1].r_z - s).abs() < 1e-5);
    }
}
