//! Multi-asset `.10d` scene assembly accumulator.
//!
//! Decomposed from `portal/mod.rs`: this module owns the cold Tier-2 accumulation lifecycle —
//! decode → CRC verify → governance gate → bounds → orbit normalisation —
//! for multi-asset 3D scenes (town layouts, environments, games, vehicles, props)
//! and human-centric models.
//!
//! Semantic nodes carried inside each asset's `Tensor10DNodes` section are
//! collected in the same authored (world) frame as the mesh vertices and
//! transformed by the identical normalise mapping, so the pick/projection
//! substrate stays spatially aligned with the drawn geometry.

use bytemuck::Zeroable;
use crate::container_10d;
use crate::container_10d::header::{Container10dHeader, FLAG_DEFAULT_DISPOSITION_REFUSE};
use crate::container_10d::{MaterialRecord, SubmeshRange};
use crate::render::body_fit::AnatomyBodyFit;
use crate::tensor::Tensor10D;
#[path = "scene_frames.rs"]
mod frames;

/// A scene upload is a single draw-list submission today. Keep its authored
/// material ranges below a practical streaming limit before allocating the
/// per-asset MAT1 buffers, even though the file container supports more.
const MAX_SCENE_MATERIAL_RANGES: usize = 4_096;

/// Accumulates decoded scene meshes for multi-asset 3D scenes.
/// Keeps decoding entirely in Rust so browsers never hold N asset copies in JS.
pub(crate) struct SceneMeshAccum {
    pub(crate) positions: Vec<[f32; 3]>,
    pub(crate) colors: Vec<[f32; 4]>,
    /// UV01 coordinates remain aligned with merged vertices. Legacy meshes
    /// use zero UVs; malformed authored streams refuse the asset atomically.
    pub(crate) uv0: Vec<[f32; 2]>,
    /// Authored source normals survive UV seam duplication and scene merging.
    pub(crate) normals: Vec<[f32; 3]>,
    /// Source or per-asset generated tangents, including handedness.
    pub(crate) tangents: Vec<[f32; 4]>,
    /// Per-vertex GPU PGA dual-quaternion skinning weights + palette-offset joint indices (`WP-43`).
    pub(crate) skin_morph: Vec<crate::render::skeletal::GpuSkinMorphVertex>,
    /// Remains `true` while vertices stay in authored space (neither orbit-normalised nor non-identity body-fitted).
    pub(crate) gpu_skin_eligible: bool,
    vertex_spans: Vec<(usize, usize)>,
    pub(crate) indices: Vec<u32>,
    /// Deduplicated material records from the source assets' MAT1 sections.
    pub(crate) materials: Vec<MaterialRecord>,
    /// Global index ranges binding merged triangles to those materials.
    pub(crate) material_ranges: Vec<SubmeshRange>,
    /// Semantic nodes embedded in the assets' `Tensor10DNodes` sections,
    /// accumulated in authored space and normalised alongside `positions`.
    pub(crate) nodes: Vec<Tensor10D>,
    pub(crate) assets_loaded: u32,
    pub(crate) assets_refused: u32,
    pub(crate) total_triangles: u32,
    /// Inclusive-exclusive ranges into `indices`, one per loaded asset.
    /// Proof decimation keeps a silhouette of each range instead of
    /// striding the whole soup into stray triangles.
    pub(crate) index_spans: Vec<(usize, usize)>,
    pub(crate) animation: super::scene_animation::SceneAnimation,
    gmin: [f32; 3],
    gmax: [f32; 3],
}

/// Backward compatibility alias for the anatomy model path.
pub(crate) type BodyMeshAccum = SceneMeshAccum;

impl SceneMeshAccum {
    /// Creates `SceneMeshAccum` with the given state.
    pub(crate) fn new() -> Self {
        Self {
            positions: Vec::new(),
            colors: Vec::new(),
            uv0: Vec::new(),
            normals: Vec::new(),
            tangents: Vec::new(),
            skin_morph: Vec::new(),
            gpu_skin_eligible: true,
            vertex_spans: Vec::new(),
            indices: Vec::new(),
            materials: Vec::new(),
            material_ranges: Vec::new(),
            nodes: Vec::new(),
            assets_loaded: 0,
            assets_refused: 0,
            total_triangles: 0,
            index_spans: Vec::new(),
            animation: super::scene_animation::SceneAnimation::default(),
            gmin: [f32::INFINITY; 3],
            gmax: [f32::NEG_INFINITY; 3],
        }
    }

    /// Number of loaded assets / organs (backward compatibility field).
    #[inline]
    pub(crate) fn organs_loaded(&self) -> u32 {
        self.assets_loaded
    }

    /// Number of refused assets / organs (backward compatibility field).
    #[inline]
    pub(crate) fn organs_refused(&self) -> u32 {
        self.assets_refused
    }

    /// Backward-compatibility alias accepting an optional asset/organ identifier for `organ_id_hash`.
    pub(crate) fn append_organ_10d_with_id(
        &mut self,
        organ_bytes: &[u8],
        rgba: [f32; 4],
        organ_id: Option<&str>,
    ) {
        self.append_asset_10d_with_id(organ_bytes, rgba, organ_id);
    }

    /// Decode one sealed `.10d` scene asset. One owned buffer for CRC verify only —
    /// no JS heap intermediate, no second clone after `to_vec`.
    #[allow(dead_code)]
    pub(crate) fn append_asset_10d(&mut self, asset_bytes: &[u8], rgba: [f32; 4]) {
        self.append_asset_10d_with_id(asset_bytes, rgba, None);
    }

    /// Decode one sealed `.10d` scene asset with an optional string identifier hashed via `q_hash`
    /// into `organ_id_hash` so `select_scene_animation_clip` matches either root joint or asset ID.
    pub(crate) fn append_asset_10d_with_id(
        &mut self,
        asset_bytes: &[u8],
        rgba: [f32; 4],
        asset_id: Option<&str>,
    ) {
        let organ_id_hash = asset_id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(crate::q_hash)
            .unwrap_or(0);
        let mut bytes = asset_bytes.to_vec();
        let header = match Container10dHeader::parse(&bytes) {
            Ok(h) => h,
            Err(_) => return,
        };
        if container_10d::verify_whole_file_crc32c(&mut bytes).is_err() {
            return;
        }
        if crate::render::portal_load_10d::validate_bound_instance_overrides(&bytes).is_err() {
            self.assets_refused += 1;
            return;
        }
        let sdf = match crate::render::portal_load_10d::decode_sdfb_mesh(&bytes) {
            Ok(surface) => surface,
            Err(_) => {
                self.assets_refused += 1;
                return;
            }
        };
        let has_sdf = sdf.is_some();
        let descs = match container_10d::parse_section_table(&bytes, &header) {
            Ok(d) => d,
            Err(_) => return,
        };

        let mut mesh = None;
        let mut nodes = Vec::new();
        let mut has_attestation = false;
        let mut has_holographic_or_computational = false;
        let mut proxy_min = [-0.5f32, -0.5, -0.5];
        let mut proxy_max = [0.5f32, 0.5, -0.5];
        proxy_max[2] = 0.5;
        let mut decoded_holo_segments: Vec<crate::q42::m64_matter::M64HoloRecord> = Vec::new();
        let mut holo_max_harmonic_order: u8 = 12;
        for desc in descs.iter() {
            let st = match container_10d::SectionType::from_u8(desc.section_type) {
                Some(st) => st,
                None => continue,
            };
            let off = desc.byte_offset as usize;
            let len = desc.byte_length as usize;
            if off.saturating_add(len) > bytes.len() {
                continue;
            }
            let payload = &bytes[off..off + len];
            match st {
                container_10d::SectionType::QuantizedMesh => {
                    if !has_sdf {
                        if let Ok(m) = container_10d::decode_mesh_section(payload) {
                            mesh = Some(m);
                        }
                    }
                }
                container_10d::SectionType::Tensor10DNodes => {
                    has_holographic_or_computational = true;
                    let mut i = 0usize;
                    while let Ok(n) = container_10d::read_node(payload, i) {
                        nodes.push(n);
                        i += 1;
                    }
                }
                container_10d::SectionType::ManifoldIdentityV2 => {
                    has_holographic_or_computational = true;
                    let mut fields = [container_10d::TypedFieldRecord::default(); 32];
                    if let Ok((_id, count)) =
                        container_10d::decode_manifold_identity_v2(payload, &[], &mut fields)
                    {
                        for f in &fields[..count] {
                            if f.kind == container_10d::FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE
                                && f.payload_section_id
                                    == container_10d::SectionType::FieldSidecar as u32
                            {
                                if let Some(sidecar_desc) = descs.iter().find(|d| {
                                    container_10d::SectionType::from_u8(d.section_type)
                                        == Some(container_10d::SectionType::FieldSidecar)
                                }) {
                                    let s_off = sidecar_desc.byte_offset as usize
                                        + (f.payload_offset as usize);
                                    let s_len = f.payload_length as usize;
                                    if s_off + s_len <= bytes.len()
                                        && s_len >= container_10d::HOLOGRAPHIC_PHASE_HEADER_SIZE
                                    {
                                        let holo_slice = &bytes[s_off..s_off + s_len];
                                        let hdr: container_10d::HolographicPhaseHeader =
                                            bytemuck::pod_read_unaligned(
                                                &holo_slice
                                                    [..container_10d::HOLOGRAPHIC_PHASE_HEADER_SIZE],
                                            );
                                        if hdr.magic == container_10d::HOLOGRAPHIC_PHASE_TAG {
                                            proxy_min = hdr.proxy_aabb_min;
                                            proxy_max = hdr.proxy_aabb_max;
                                            holo_max_harmonic_order = hdr.max_harmonic_order;
                                            let mut seg_buf = [crate::q42::m64_matter::M64HoloRecord::default();
                                                container_10d::MAX_FITTED_HOLO_SEGMENTS];
                                            let mut wf_buf =
                                                [container_10d::EulerianWavefieldRecord::zeroed(); 4];
                                            if let Ok((_, sc, _)) =
                                                container_10d::decode_holographic_phase_section_into(
                                                    holo_slice,
                                                    &mut seg_buf,
                                                    &mut wf_buf,
                                                )
                                            {
                                                decoded_holo_segments
                                                    .extend_from_slice(&seg_buf[..sc]);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                container_10d::SectionType::ProceduralSynthesis
                | container_10d::SectionType::EntityOntology => {
                    has_holographic_or_computational = true;
                }
                container_10d::SectionType::ProvenanceSidecar => {
                    if let Ok(view) =
                        container_10d::provenance_section::decode_provenance_section(payload)
                    {
                        if container_10d::provenance_section::validate_provenance(&view).is_ok() {
                            has_attestation = true;
                        }
                    }
                }
                _ => {}
            }
        }

        let had_explicit_mesh = mesh.is_some();
        let (mesh, sdf_ranges) = if let Some(surface) = sdf {
            (surface.mesh, Some(surface.ranges))
        } else {
            let mesh = match mesh {
            Some(m) => m,
            None if !decoded_holo_segments.is_empty() => {
                crate::render::portal_load_10d::synthesize_holographic_segments_mesh(
                    &decoded_holo_segments,
                    proxy_min,
                    proxy_max,
                    holo_max_harmonic_order.max(1),
                )
            }
            None if has_holographic_or_computational => {
                crate::render::portal_load_10d::synthesize_holographic_proxy_box_mesh(
                    proxy_min, proxy_max,
                )
            }
            None => return,
            };
            (mesh, None)
        };
        // An optional rig must be valid and vertex-aligned even before runtime
        // playback is armed. Never silently admit malformed animation content.
        // Parse optional `SectionType::SkeletalAnimation` once:
        // - `SKL2` payloads are self-describing biomechanical descriptors; validate & retain
        //   without refusing the asset (even on SDFB / HOLO containers or non-zero stride headers).
        // - `SKL1` payloads attach a live `SkeletalPlayer` onto `self.animation.actors`.
        let mut parsed_skl1 = None;
        let mut parsed_skl2 = None;
        if let Some(skel_sec) = descs
            .iter()
            .find(|s| s.typ() == Some(container_10d::SectionType::SkeletalAnimation))
        {
            let skel_slice = &bytes[skel_sec.byte_offset as usize
                ..(skel_sec.byte_offset + skel_sec.byte_length) as usize];
            if skel_slice.starts_with(&container_10d::skeletal_section::SKL2_MAGIC) {
                match container_10d::skeletal_section::SkeletalSectionPayload::from_bytes(
                    skel_slice,
                ) {
                    Ok(skl2) => parsed_skl2 = Some(skl2),
                    Err(_) => {
                        self.assets_refused += 1;
                        return;
                    }
                }
            } else if had_explicit_mesh {
                if skel_sec.stride != 0 || skel_sec.element_count != 0 {
                    self.assets_refused += 1;
                    return;
                }
                match container_10d::skeletal_section::SkeletalSection::parse(
                    skel_slice,
                    mesh.positions.len(),
                ) {
                    Ok(skl1) => parsed_skl1 = Some(skl1),
                    Err(_) => {
                        self.assets_refused += 1;
                        return;
                    }
                }
            }
        }
        let mut local_uv0 = vec![[0.0; 2]; mesh.positions.len()];
        if had_explicit_mesh {
            match container_10d::read_texture_coordinate_section_into(
                &bytes,
                mesh.positions.len(),
                &mut local_uv0,
            ) {
                Ok(_) | Err(container_10d::TextureCoordinateContainerError::Missing) => {}
                Err(_) => {
                    self.assets_refused += 1;
                    return;
                }
            }
        }
        let (local_normals, local_tangents) = if had_explicit_mesh {
            match frames::decode_asset_frames(&bytes, &mesh, &local_uv0) {
                Ok(frames) => frames,
                Err(_) => {
                    self.assets_refused += 1;
                    return;
                }
            }
        } else {
            let mut n = vec![[0.0f32; 3]; mesh.positions.len()];
            let _ = crate::render::mesh_surface_frames::vertex_normals_into(
                &mesh.positions,
                &mesh.triangles,
                &mut n,
            );
            let t = vec![[1.0f32, 0.0, 0.0, 1.0]; mesh.positions.len()];
            (n, t)
        };
        let governance_refused =
            (header.flags & FLAG_DEFAULT_DISPOSITION_REFUSE) != 0 && !has_attestation;
        if governance_refused {
            self.assets_refused += 1;
            return;
        }

        // Preserve authored MAT1 PBR values and submesh bindings while the
        // scene is merged. Legacy assets without MAT1 receive the same safe
        // default used by the renderer's older coloured-mesh API.
        let index_count = match u32::try_from(mesh.triangles.len().saturating_mul(3)) {
            Ok(count) if count > 0 => count,
            _ => {
                self.assets_refused += 1;
                return;
            }
        };
        let (mut local_materials, mut local_ranges) = if let Some(ranges) = sdf_ranges {
            (vec![MaterialRecord::legacy_default()], ranges)
        } else if !had_explicit_mesh {
            (
                vec![MaterialRecord::legacy_default()],
                vec![SubmeshRange {
                    first_index: 0,
                    index_count,
                    material_id: MaterialRecord::legacy_default().id,
                    semantic_id: 0,
                }],
            )
        } else {
            match container_10d::material_container_counts(&bytes) {
                Ok((material_count, range_count)) => {
                    if material_count == 0
                        || range_count == 0
                        || range_count > MAX_SCENE_MATERIAL_RANGES
                    {
                        self.assets_refused += 1;
                        return;
                    }
                    let mut materials = vec![MaterialRecord::legacy_default(); material_count];
                    let mut ranges = vec![
                        SubmeshRange {
                            first_index: 0,
                            index_count: 0,
                            material_id: 0,
                            semantic_id: 0,
                        };
                        range_count
                    ];
                    match container_10d::read_material_section_into(
                        &bytes,
                        index_count,
                        &mut materials,
                        &mut ranges,
                    ) {
                        Ok((read_materials, read_ranges))
                            if read_materials == material_count && read_ranges == range_count =>
                        {
                            (materials, ranges)
                        }
                        _ => {
                            self.assets_refused += 1;
                            return;
                        }
                    }
                }
                Err(container_10d::MaterialContainerError::Missing) => (
                    vec![MaterialRecord::legacy_default()],
                    vec![SubmeshRange {
                        first_index: 0,
                        index_count,
                        material_id: MaterialRecord::legacy_default().id,
                        semantic_id: 0,
                    }],
                ),
                Err(_) => {
                    self.assets_refused += 1;
                    return;
                }
            }
        };
        // Mixer / scene-composer translucency (P2): when an organ or outer
        // anatomical layer (such as integumentary skin) is requested with
        // alpha < 1.0, promote its submesh materials to `OpacityMode::Blend`
        // so both WebGPU (`mesh_pipeline_blend`) and WebGL2 render it in the
        // depth-tested transparent pass after all opaque internal organs.
        let requested_alpha = rgba[3].clamp(0.0, 1.0);
        if requested_alpha < 0.999 {
            for material in &mut local_materials {
                material.opacity_mode = container_10d::OpacityMode::Blend;
                if !material.multiply_vertex_color {
                    material.base_color[3] = (material.base_color[3] * requested_alpha).clamp(0.0, 1.0);
                }
            }
        }
        // Independently produced .10d files (measured GIS plus authored
        // woodland) reuse small producer material ids. Share identical
        // records; remap a local id that would collide with a different
        // MAT1 so mixed-origin first-paint can merge.
        let existing_ids: Vec<u64> = self.materials.iter().map(|material| material.id).collect();
        let mut taken = existing_ids.clone();
        taken.extend(local_materials.iter().map(|material| material.id));
        let mut next_id = existing_ids.iter().copied().max().unwrap_or(0).saturating_add(1);
        let mut rewrite: Vec<(u64, u64)> = Vec::new();
        for material in &mut local_materials {
            let old = material.id;
            let share = self
                .materials
                .iter()
                .any(|present| present.id == old && present == material);
            let free = !existing_ids.contains(&old);
            if share || free {
                continue;
            }
            while taken.contains(&next_id) {
                next_id = next_id.saturating_add(1);
            }
            rewrite.push((old, next_id));
            material.id = next_id;
            taken.push(next_id);
            next_id = next_id.saturating_add(1);
        }
        for range in &mut local_ranges {
            if let Some((_, new_id)) = rewrite
                .iter()
                .find(|(old, _)| *old == range.material_id)
            {
                range.material_id = *new_id;
            }
        }
        let index_start = match u32::try_from(self.indices.len()) {
            Ok(start) => start,
            Err(_) => {
                self.assets_refused += 1;
                return;
            }
        };
        if local_ranges.iter().any(|range| {
            range.first_index.checked_add(index_start).is_none()
                || !local_materials
                    .iter()
                    .any(|material| material.id == range.material_id)
        }) {
            self.assets_refused += 1;
            return;
        }
        let new_material_count = local_materials
            .iter()
            .filter(|material| {
                !self
                    .materials
                    .iter()
                    .any(|present| present.id == material.id)
            })
            .count();
        if self.materials.len().saturating_add(new_material_count) > container_10d::MAX_MATERIALS {
            self.assets_refused += 1;
            return;
        }
        if self
            .material_ranges
            .len()
            .saturating_add(local_ranges.len())
            > MAX_SCENE_MATERIAL_RANGES
        {
            self.assets_refused += 1;
            return;
        }

        let start_vertex = self.positions.len() as u32;
        let first_index_u32 = self.indices.len() as u32;
        let end_index_u32 = first_index_u32.saturating_add((mesh.triangles.len() * 3) as u32);
        let mut local_skin_morph: Option<Vec<crate::render::skeletal::GpuSkinMorphVertex>> = None;
        let actor = if let Some(section) = parsed_skl1 {
            if self.animation.actors.len() >= 256 {
                self.assets_refused += 1;
                return;
            }
            let root_joint_hash = (0..section.counts().joints)
                .find(|&i| section.joint(i).is_some_and(|j| j.parent.is_none()))
                .and_then(|i| section.joint_id(i))
                .or_else(|| section.joint_id(0))
                .unwrap_or(0);
            let budget = (42usize * 1024 * 1024).saturating_sub(self.animation.resident_bytes);
            let indices: Vec<u32> = mesh.triangles.iter().flatten().copied().collect();
            match crate::render::skeletal::SkeletalPlayer::from_section_with_budget(
                &section,
                &mesh.positions,
                &local_normals,
                &local_uv0,
                &indices,
                budget,
            ) {
                Ok(player) => {
                    let joint_count = player.skinning_palette().len();
                    let next_used =
                        (self.animation.gpu_palette_joints_used as usize).saturating_add(joint_count);
                    const MAX_SCENE_GPU_PALETTE_JOINTS: usize = 4_096;
                    if joint_count > 0 && next_used > MAX_SCENE_GPU_PALETTE_JOINTS {
                        self.assets_refused += 1;
                        return;
                    }
                    let gpu_joint_offset = if joint_count > 0 {
                        let offset = self.animation.gpu_palette_joints_used;
                        self.animation.gpu_palette_joints_used = next_used as u16;
                        let mut verts = Vec::with_capacity(mesh.positions.len());
                        for vi in 0..mesh.positions.len() {
                            if let Some(sw) = section.skin(vi) {
                                let max_local = (joint_count.saturating_sub(1)) as u16;
                                verts.push(crate::render::skeletal::GpuSkinMorphVertex {
                                    joints: [
                                        offset.saturating_add(sw.joints[0].min(max_local)),
                                        offset.saturating_add(sw.joints[1].min(max_local)),
                                        offset.saturating_add(sw.joints[2].min(max_local)),
                                        offset.saturating_add(sw.joints[3].min(max_local)),
                                    ],
                                    weights: sw.weights,
                                    ..crate::render::skeletal::GpuSkinMorphVertex::static_neutral()
                                });
                            } else {
                                verts.push(
                                    crate::render::skeletal::GpuSkinMorphVertex::static_neutral(),
                                );
                            }
                        }
                        local_skin_morph = Some(verts);
                        Some(offset)
                    } else {
                        None
                    };
                    Some(super::scene_animation::SceneActor {
                        start: start_vertex,
                        index_range: first_index_u32..end_index_u32,
                        organ_id_hash,
                        root_joint_hash,
                        group_index: None,
                        gpu_joint_offset,
                        player,
                    })
                }
                Err(_) => {
                    self.assets_refused += 1;
                    return;
                }
            }
        } else {
            None
        };
        if let Some(actor) = actor {
            self.animation.resident_bytes += actor.player.allocated_bytes();
            self.animation.actors.push(actor);
        }
        if let Some(skl2) = parsed_skl2 {
            let skl2_joints = skl2.joints.len();
            let offset = self.animation.gpu_palette_joints_used;
            let next_used = (offset as usize).saturating_add(skl2_joints);
            if skl2_joints > 0 && next_used > super::skl2_runtime::MAX_SKL2_GPU_PALETTE_JOINTS {
                self.assets_refused += 1;
                return;
            }
            if skl2_joints > 0 {
                let verts = super::skl2_runtime::build_skl2_skin_morph_vertices(
                    &skl2,
                    &mesh.positions,
                    &mesh.triangles,
                    offset,
                );
                match super::skl2_runtime::Skl2RuntimeActor::new(
                    skl2,
                    organ_id_hash,
                    start_vertex,
                    mesh.positions.len() as u32,
                    offset,
                ) {
                    Ok(skl2_actor) => {
                        self.animation.gpu_palette_joints_used = next_used as u16;
                        local_skin_morph = Some(verts);
                        self.animation.skl2_actors.push(skl2_actor);
                    }
                    Err(_) => {
                        self.assets_refused += 1;
                        return;
                    }
                }
            }
        }
        for k in 0..3 {
            if mesh.min[k] < self.gmin[k] {
                self.gmin[k] = mesh.min[k];
            }
            if mesh.max[k] > self.gmax[k] {
                self.gmax[k] = mesh.max[k];
            }
        }
        let base = self.positions.len() as u32;
        let index_start_usize = self.indices.len();
        let [r, g, b, _a] = rgba;
        let mut surface = None;
        for desc in descs.iter() {
            if container_10d::SectionType::from_u8(desc.section_type)
                != Some(container_10d::SectionType::SurfaceReading)
            {
                continue;
            }
            let off = desc.byte_offset as usize;
            let len = desc.byte_length as usize;
            if off.saturating_add(len) > bytes.len() {
                continue;
            }
            surface =
                container_10d::surface_reading::decode_surface_reading(&bytes[off..off + len]);
        }
        let use_reading = surface
            .as_ref()
            .map(|s| s.len() == mesh.positions.len())
            .unwrap_or(false);
        if let Some(skinned_verts) = local_skin_morph {
            self.skin_morph.extend(skinned_verts);
        } else {
            self.skin_morph.resize(
                self.skin_morph.len().saturating_add(mesh.positions.len()),
                crate::render::skeletal::GpuSkinMorphVertex::static_neutral(),
            );
        }
        for (i, p) in mesh.positions.iter().enumerate() {
            self.positions.push([p[0], p[1], p[2]]);
            self.uv0.push(local_uv0[i]);
            self.normals.push(local_normals[i]);
            self.tangents.push(local_tangents[i]);
            if use_reading {
                let mut c = surface.as_ref().unwrap()[i];
                c[3] = (c[3] * requested_alpha).clamp(0.0, 1.0);
                self.colors.push(c);
            } else {
                self.colors.push([r, g, b, requested_alpha]);
            }
        }
        for t in mesh.triangles.iter() {
            self.indices.push(base + t[0]);
            self.indices.push(base + t[1]);
            self.indices.push(base + t[2]);
        }
        self.index_spans
            .push((index_start_usize, self.indices.len()));
        self.vertex_spans
            .push((base as usize, self.positions.len()));
        // MAT1 and the GPU material lookup require ascending unique IDs.
        // Assets arrive in scene order, which has no relationship to ID order.
        for material in local_materials.drain(..) {
            if let Err(index) = self
                .materials
                .binary_search_by_key(&material.id, |present| present.id)
            {
                self.materials.insert(index, material);
            }
        }
        self.material_ranges
            .extend(local_ranges.into_iter().map(|mut range| {
                range.first_index += index_start;
                range
            }));
        self.nodes.extend(nodes);
        self.total_triangles += mesh.triangles.len() as u32;
        self.assets_loaded += 1;
    }

    /// Compatibility alias for anatomy model path.
    #[allow(dead_code)]
    pub(crate) fn append_organ_10d(&mut self, organ_bytes: &[u8], rgba: [f32; 4]) {
        self.append_asset_10d(organ_bytes, rgba);
    }

    /// Apply a person-authored fit, then recompute bounds so orbit framing stays honest.
    /// Semantic nodes are transformed by the same fit so they stay on their meshes.
    pub(crate) fn apply_body_fit(&mut self, fit: &AnatomyBodyFit) -> Result<(), &'static str> {
        if fit.identity || self.positions.is_empty() {
            return Ok(());
        }
        self.gpu_skin_eligible = false;
        let fit_bytes = fit
            .hidden_keys
            .len()
            .checked_mul(std::mem::size_of::<String>())
            .and_then(|n| n.checked_add(fit.hidden_keys.iter().map(|s| s.len()).sum::<usize>()))
            .ok_or("animated fit budget exceeded")?;
        if fit_bytes
            .saturating_mul(self.animation.actors.len())
            .saturating_add(self.animation.resident_bytes)
            > crate::container_10d::GRAPHICS_ASSET_RING_BYTES
        {
            return Err("animated fit budget exceeded");
        }
        for actor in &mut self.animation.actors {
            actor
                .player
                .set_body_fit(fit, self.gmin, self.gmax)
                .map_err(|_| "invalid animated body fit")?;
        }
        self.animation.resident_bytes = self
            .animation
            .actors
            .iter()
            .map(|actor| actor.player.allocated_bytes())
            .sum();
        fit.apply_in_place(&mut self.positions, self.gmin, self.gmax);
        // A nonuniform anatomical fit changes the geometric frame. Recompute
        // once after the cold fit; ordinary uniform orbit normalisation keeps
        // the authored frame intact.
        frames::reframe_fitted_assets(
            &self.positions,
            &self.uv0,
            &self.indices,
            &self.vertex_spans,
            &self.index_spans,
            &mut self.normals,
            &mut self.tangents,
        )?;
        if !self.nodes.is_empty() {
            let mut pts: Vec<[f32; 3]> = self.nodes.iter().map(|n| [n.x, n.y, n.z]).collect();
            fit.apply_in_place(&mut pts, self.gmin, self.gmax);
            for (n, p) in self.nodes.iter_mut().zip(pts.iter()) {
                n.x = p[0];
                n.y = p[1];
                n.z = p[2];
            }
        }
        let mut gmin = [f32::INFINITY; 3];
        let mut gmax = [f32::NEG_INFINITY; 3];
        for p in &self.positions {
            for k in 0..3 {
                if p[k] < gmin[k] {
                    gmin[k] = p[k];
                }
                if p[k] > gmax[k] {
                    gmax[k] = p[k];
                }
            }
        }
        self.gmin = gmin;
        self.gmax = gmax;
        Ok(())
    }

    /// One global centre + scale so the scene fits ~1.7 of the orbit frame.
    /// Nodes ride the same transform so pick hits land on the drawn geometry.
    pub(crate) fn normalise_to_orbit_frame(&mut self) -> Result<(), &'static str> {
        if self.assets_loaded == 0 {
            return Ok(());
        }
        self.gpu_skin_eligible = false;
        let gc = [
            (self.gmin[0] + self.gmax[0]) * 0.5,
            (self.gmin[1] + self.gmax[1]) * 0.5,
            (self.gmin[2] + self.gmax[2]) * 0.5,
        ];
        let gspan = (self.gmax[0] - self.gmin[0])
            .max(self.gmax[1] - self.gmin[1])
            .max(self.gmax[2] - self.gmin[2])
            .max(1e-6);
        let s = 1.7 / gspan;
        for actor in &mut self.animation.actors {
            // The scene bounds come from validated finite geometry. Preserve
            // the original rig frame; map its output like the static mesh.
            actor
                .player
                .set_output_frame(gc, s)
                .map_err(|_| "invalid animated orbit frame")?;
        }
        for p in self.positions.iter_mut() {
            p[0] = (p[0] - gc[0]) * s;
            p[1] = (p[1] - gc[1]) * s;
            p[2] = (p[2] - gc[2]) * s;
        }
        for n in self.nodes.iter_mut() {
            n.x = (n.x - gc[0]) * s;
            n.y = (n.y - gc[1]) * s;
            n.z = (n.z - gc[2]) * s;
        }
        Ok(())
    }
}

#[cfg(test)]
use super::skl2_runtime::evaluate_skl2_rig_palette;

#[cfg(test)]
#[path = "scene_mesh_tests.rs"]
mod tests;
