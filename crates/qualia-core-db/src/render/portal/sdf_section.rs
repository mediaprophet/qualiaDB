//! Browser entry points for immutable SDFB section sources.

use super::{MountedEmfTarget, QualiaPortal};
use crate::container_10d::{MaterialRecord, SubmeshRange};
use crate::render::anatomy::webgl2::AnatomyWebGl2;
use crate::render::portal_emf_binding::{BoundLeafEmfCompanion, EmfCompanionRegistration};
use crate::render::portal_emf_state::LoadedEmf;
use crate::render::portal_load_10d::{
    decode_hmc_leaf_cutaway_with_emf, decode_registered_cutaway, PickSurfaceRegion,
    SectionLeafOccurrence, SectionPlane, SemanticSurfacePick,
};
use js_sys::{Array, Object, Reflect};
use sha2::{Digest, Sha256};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl QualiaPortal {
    /// Queue the nearest visible pixel within a radius of 0 to 3 canvas pixels.
    /// Region codes are 0 for uncut surface, 1 for cut tissue, and 2 for lumen.
    /// Selection completes on a later tick and uses the existing pick accessors.
    pub fn select_section_at(
        &mut self,
        x: f32,
        y: f32,
        radius_px: u32,
        surface_region: u32,
    ) -> Result<(), JsValue> {
        let region = u8::try_from(surface_region)
            .ok()
            .and_then(PickSurfaceRegion::from_u8)
            .ok_or_else(|| JsValue::from_str("Invalid section surface region"))?;
        let radius_px = u8::try_from(radius_px)
            .map_err(|_| JsValue::from_str("Invalid section pick radius"))?;
        self.gpu
            .as_mut()
            .ok_or_else(|| JsValue::from_str("SDFB section picking requires active WebGPU"))?
            .queue_nearest_section_pick(x, y, radius_px, region)
            .map_err(|error| JsValue::from_str(&error))?;
        self.selected_node = None;
        self.selected_semantic_pick = None;
        self.pending_gpu_pick = true;
        Ok(())
    }

    /// Resolve a canonical RDF IRI for the exact currently resident section tuple.
    /// Returns an empty string if the tuple is outside the resident section.
    pub fn section_iri_for_pick(
        &self,
        instance_slot: u32,
        semantic_id_hex: &str,
        surface_region: u8,
    ) -> Result<String, JsValue> {
        if semantic_id_hex.len() != 16 {
            return Err(JsValue::from_str(
                "Section semantic ID requires 16 hexadecimal digits",
            ));
        }
        let semantic_id = u64::from_str_radix(semantic_id_hex, 16)
            .map_err(|_| JsValue::from_str("Invalid section semantic ID"))?;
        let surface_region = PickSurfaceRegion::from_u8(surface_region)
            .ok_or_else(|| JsValue::from_str("Invalid section surface region"))?;
        let pick = SemanticSurfacePick {
            instance_slot,
            semantic_id,
            surface_region,
        };
        Ok(self
            .gpu
            .as_ref()
            .and_then(|gpu| gpu.section_iri_for_pick(pick))
            .unwrap_or_default()
            .into())
    }

    /// Canonical RDF IRI of the latest admitted section pick.
    pub fn selected_section_pick_iri(&self) -> String {
        self.gpu
            .as_ref()
            .zip(self.selected_semantic_pick)
            .and_then(|(gpu, pick)| gpu.section_iri_for_pick(pick))
            .unwrap_or_default()
            .into()
    }

    /// Invert an admitted IRI to one or more stable section pick tuples.
    pub fn section_picks_for_iri(&self, iri: &str) -> Result<JsValue, JsValue> {
        let matches = Array::new();
        if let Some(gpu) = self.gpu.as_ref() {
            for pick in gpu.section_picks_for_iri(iri) {
                let address = Object::new();
                let hex = format!("{:016x}", pick.semantic_id);
                for (name, value) in [
                    (
                        "instance_slot",
                        JsValue::from_f64(f64::from(pick.instance_slot)),
                    ),
                    ("semantic_id_hex", JsValue::from_str(&hex)),
                    (
                        "surface_region",
                        JsValue::from_f64(f64::from(pick.surface_region as u8)),
                    ),
                ] {
                    Reflect::set(&address, &JsValue::from_str(name), &value)?;
                }
                matches.push(&address);
            }
        }
        Ok(matches.into())
    }

    /// Slice a verified HMC assembly in its authored metre frame. An empty
    /// mask selects all SDFB leaves. Slots use terminal occurrence order and
    /// the response includes their authored paths through the assembly.
    pub fn load_hmc_section_cutaway(
        &mut self,
        hmc: &[u8],
        assembly_key: &str,
        plane_abcd: &[f64],
        slab_thickness_m: f64,
        leaf_slots: &[u32],
    ) -> Result<JsValue, JsValue> {
        self.adopt_pending_gpu();
        let plane = parse_plane(plane_abcd, slab_thickness_m)?;
        let bundle = crate::bundle::BundleReader::parse(hmc)
            .map_err(|error| JsValue::from_str(&format!("HMC section: {error}")))?;
        let admitted_emf = self.last_emf.accepted();
        let (counts, occurrences, tier) = if let Some(gpu) = self.gpu.as_mut() {
            let prior_generation = gpu.mesh_generation();
            let result = gpu.set_hmc_section_plane_with_emf(
                &bundle,
                assembly_key,
                plane,
                leaf_slots,
                admitted_emf,
            );
            if result.is_ok() || gpu.mesh_generation() != prior_generation {
                self.hmc_mesh_residency.clear();
                self.semantic_motion = Default::default();
                self.selected_node = None;
                self.selected_semantic_pick = None;
                self.pending_gpu_pick = false;
            }
            let (counts, occurrences) = result.map_err(|error| JsValue::from_str(&error))?;
            (counts, occurrences, 2u8)
        } else if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            let (counts, occurrences) = upload_hmc_cutaway_to_webgl2(
                webgl2,
                &bundle,
                assembly_key,
                plane,
                leaf_slots,
                admitted_emf,
            )
            .map_err(|error| JsValue::from_str(&error))?;
            self.hmc_mesh_residency.clear();
            self.semantic_motion = Default::default();
            self.selected_node = None;
            self.selected_semantic_pick = None;
            self.pending_gpu_pick = false;
            (counts, occurrences, 1u8)
        } else {
            return Err(JsValue::from_str(
                "SDFB section requires active WebGPU or WebGL2",
            ));
        };
        self.mounted_emf_target = MountedEmfTarget::HmcCutaway {
            hmc_bytes: std::sync::Arc::from(hmc.to_vec().into_boxed_slice()),
            assembly_key: assembly_key.to_owned(),
            plane,
            leaf_slots: leaf_slots.to_vec(),
        };
        self.tier = tier;
        self.description = format!(
            "{} tissue cut triangles · {} lumen aperture triangles · T{}",
            counts[2], counts[3], tier
        );
        section_result(counts, &occurrences)
    }

    /// Cut a sealed SDFB .10d in authored metres. The first three values form
    /// the normal; the fourth is the offset. A zero slab retains the negative
    /// half-space, and a positive slab retains its centered finite thickness.
    #[wasm_bindgen(js_name = set_section_plane)]
    pub fn set_section_plane_for_display(
        &mut self,
        sdfb_10d: &[u8],
        plane_abcd: &[f64],
        slab_thickness_m: f64,
        authored_tissue: Option<bool>,
    ) -> Result<JsValue, JsValue> {
        self.adopt_pending_gpu();
        let plane = parse_plane(plane_abcd, slab_thickness_m)?;
        let leaf_digest: [u8; 32] = Sha256::digest(sdfb_10d).into();
        let prefer_authored_exterior = matches!(
            &self.mounted_emf_target,
            MountedEmfTarget::Standalone10d { leaf_digest: d, prefer_authored_exterior: true, .. }
            | MountedEmfTarget::StandaloneCutaway { leaf_digest: d, prefer_authored_exterior: true, .. }
            if *d == leaf_digest
        );
        let authored_tissue = authored_tissue.unwrap_or(false);
        if authored_tissue && !prefer_authored_exterior {
            return Err(JsValue::from_str("Registered tissue clipping requires the same mounted authored leaf"));
        }
        let registration = match &self.mounted_emf_target {
            MountedEmfTarget::HmcLeaf {
                leaf_digest: d,
                registration,
                ..
            }
            | MountedEmfTarget::Standalone10d {
                leaf_digest: d,
                registration,
                ..
            }
            | MountedEmfTarget::StandaloneCutaway {
                leaf_digest: d,
                registration,
                ..
            } if *d == leaf_digest => registration.clone(),
            _ => None,
        };
        let companion = self.last_emf.accepted().and_then(|field| {
            let mut reg = registration.clone().unwrap_or_else(|| {
                EmfCompanionRegistration::identity_metres("standalone.10d", "admitted.emf")
            });
            if reg.geometry_sha256.is_none() {
                reg.geometry_sha256 = Some(leaf_digest);
            }
            if reg.field_sha256.is_none() {
                reg.field_sha256 = Some(field.source_sha256());
            }
            BoundLeafEmfCompanion::bind(reg, leaf_digest, field, 0).ok()
        });
        let (counts, tier) = if let Some(gpu) = self.gpu.as_mut() {
            let prior_generation = gpu.mesh_generation();
            let result = gpu.set_registered_section_plane(sdfb_10d, plane, companion.as_ref(), authored_tissue);
            if result.is_ok() || gpu.mesh_generation() != prior_generation {
                self.hmc_mesh_residency.clear();
                self.semantic_motion = Default::default();
                self.selected_node = None;
                self.selected_semantic_pick = None;
                self.pending_gpu_pick = false;
            }
            (result.map_err(|error| JsValue::from_str(&error))?, 2u8)
        } else if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            let counts = upload_sdf_cutaway_to_webgl2(webgl2, sdfb_10d, plane, companion.as_ref(), authored_tissue)
                .map_err(|error| JsValue::from_str(&error))?;
            self.hmc_mesh_residency.clear();
            self.semantic_motion = Default::default();
            self.selected_node = None;
            self.selected_semantic_pick = None;
            self.pending_gpu_pick = false;
            (counts, 1u8)
        } else {
            return Err(JsValue::from_str(
                "SDFB section requires active WebGPU or WebGL2",
            ));
        };
        self.mounted_emf_target = MountedEmfTarget::StandaloneCutaway {
            leaf_bytes: std::sync::Arc::from(sdfb_10d.to_vec().into_boxed_slice()),
            leaf_digest,
            prefer_authored_exterior,
            authored_tissue,
            plane,
            registration,
        };
        self.tier = tier;
        self.description = format!(
            "{} tissue cut triangles · {} lumen aperture triangles · T{}",
            counts[2], counts[3], tier
        );
        section_result(counts, &[])
    }
}

impl QualiaPortal {
    pub fn set_section_plane(&mut self, bytes: &[u8], plane: &[f64], thickness: f64) -> Result<JsValue, JsValue> {
        self.set_section_plane_for_display(bytes, plane, thickness, None)
    }

    pub(crate) fn refresh_mounted_target_with_emf(&mut self) -> Result<(), String> {
        use crate::render::portal_load_10d::{
            assembly_residency_digest, decode_hmc_leaf_assembly_with_emf, decode_load_10d_with_emf,
        };
        self.adopt_pending_gpu();
        let target = self.mounted_emf_target.clone();
        match target {
            MountedEmfTarget::None => Ok(()),
            MountedEmfTarget::HmcLeaf {
                asset_key,
                leaf_bytes,
                leaf_digest,
                registration,
            } => {
                let bound = match (self.last_emf.accepted(), registration.as_ref()) {
                    (Some(field), Some(reg))
                        if reg
                            .field_sha256
                            .is_none_or(|sha| sha == field.source_sha256()) =>
                    {
                        Some(BoundLeafEmfCompanion::bind(
                            reg.clone(),
                            leaf_digest,
                            field,
                            0,
                        )?)
                    }
                    (Some(field), None) => {
                        let mut reg =
                            EmfCompanionRegistration::identity_metres(&asset_key, "admitted.emf");
                        reg.geometry_sha256 = Some(leaf_digest);
                        reg.field_sha256 = Some(field.source_sha256());
                        BoundLeafEmfCompanion::bind(reg, leaf_digest, field, 0).ok()
                    }
                    _ => None,
                };
                let digest = if let Some(ref b) = bound {
                    super::combine_residency_digest_with_emf(leaf_digest, &[(0, b.binding_digest())])
                } else {
                    leaf_digest
                };
                if self.hmc_mesh_residency.resident(digest).is_some() {
                    return Ok(());
                }
                let decoded = decode_load_10d_with_emf(&leaf_bytes, true, bound.as_ref())?;
                if let Some(ref mut gpu) = self.gpu {
                    crate::render::portal_load_10d::upload_load_10d_to_gpu(gpu, &decoded)?;
                    self.tier = 2;
                } else if let Some(ref mut webgl2) = self.anatomy_webgl2 {
                    upload_decoded_10d_to_webgl2(webgl2, &decoded)?;
                    self.tier = 1;
                }
                self.hmc_mesh_residency.record_upload(
                    digest,
                    decoded.vertex_count,
                    decoded.triangle_count.saturating_mul(3),
                    decoded.triangle_count,
                );
                Ok(())
            }
            MountedEmfTarget::HmcAssembly {
                hmc_bytes,
                assembly_key,
            } => {
                let bundle = crate::bundle::BundleReader::parse(&hmc_bytes)
                    .map_err(|e| format!("HMC bundle: {e}"))?;
                let source = super::resolve_hmc_mesh_in_bundle(&bundle, &assembly_key)?;
                let base_digest =
                    assembly_residency_digest(&bundle, source.bytes, source.digest)?
                        .unwrap_or(source.digest);
                let digest = if let Some(field) = self.last_emf.accepted() {
                    super::combine_residency_digest_with_emf(
                        base_digest,
                        &[(0, field.source_sha256())],
                    )
                } else {
                    base_digest
                };
                if self.hmc_mesh_residency.resident(digest).is_some() {
                    return Ok(());
                }
                let assembly = decode_hmc_leaf_assembly_with_emf(
                    &bundle,
                    &assembly_key,
                    self.last_emf.accepted(),
                )?;
                if let Some(ref mut gpu) = self.gpu {
                    assembly.upload(gpu)?;
                    self.tier = 2;
                } else if let Some(ref mut webgl2) = self.anatomy_webgl2 {
                    upload_assembly_to_webgl2(webgl2, &assembly)?;
                    self.tier = 1;
                }
                self.hmc_mesh_residency.record_upload(
                    digest,
                    assembly.vertex_count,
                    assembly.triangle_count.saturating_mul(3),
                    assembly.triangle_count,
                );
                Ok(())
            }
            MountedEmfTarget::Standalone10d {
                leaf_bytes,
                leaf_digest,
                prefer_authored_exterior,
                registration,
            } => {
                let bound = self.last_emf.accepted().and_then(|field| {
                    let mut reg = registration.unwrap_or_else(|| {
                        EmfCompanionRegistration::identity_metres("standalone.10d", "admitted.emf")
                    });
                    if reg.geometry_sha256.is_none() {
                        reg.geometry_sha256 = Some(leaf_digest);
                    }
                    if reg.field_sha256.is_none() {
                        reg.field_sha256 = Some(field.source_sha256());
                    }
                    BoundLeafEmfCompanion::bind(reg, leaf_digest, field, 0).ok()
                });
                let decoded = crate::render::portal_load_10d::decode_load_10d_exterior(
                    &leaf_bytes, true, bound.as_ref(), prefer_authored_exterior,
                )?;
                if let Some(ref mut gpu) = self.gpu {
                    crate::render::portal_load_10d::upload_load_10d_to_gpu(gpu, &decoded)?;
                    self.tier = 2;
                } else if let Some(ref mut webgl2) = self.anatomy_webgl2 {
                    upload_decoded_10d_to_webgl2(webgl2, &decoded)?;
                    self.tier = 1;
                }
                Ok(())
            }
            MountedEmfTarget::StandaloneCutaway {
                leaf_bytes,
                leaf_digest,
                plane,
                registration,
                authored_tissue,
                ..
            } => {
                let bound = self.last_emf.accepted().and_then(|field| {
                    let mut reg = registration.unwrap_or_else(|| {
                        EmfCompanionRegistration::identity_metres("standalone.10d", "admitted.emf")
                    });
                    if reg.geometry_sha256.is_none() {
                        reg.geometry_sha256 = Some(leaf_digest);
                    }
                    if reg.field_sha256.is_none() {
                        reg.field_sha256 = Some(field.source_sha256());
                    }
                    BoundLeafEmfCompanion::bind(reg, leaf_digest, field, 0).ok()
                });
                if let Some(ref mut gpu) = self.gpu {
                    gpu.set_registered_section_plane(&leaf_bytes, plane, bound.as_ref(), authored_tissue)?;
                    self.tier = 2;
                } else if let Some(ref mut webgl2) = self.anatomy_webgl2 {
                    upload_sdf_cutaway_to_webgl2(webgl2, &leaf_bytes, plane, bound.as_ref(), authored_tissue)?;
                    self.tier = 1;
                }
                Ok(())
            }
            MountedEmfTarget::HmcCutaway {
                hmc_bytes,
                assembly_key,
                plane,
                leaf_slots,
            } => {
                let bundle = crate::bundle::BundleReader::parse(&hmc_bytes)
                    .map_err(|e| format!("HMC section: {e}"))?;
                let admitted_emf = self.last_emf.accepted();
                if let Some(ref mut gpu) = self.gpu {
                    gpu.set_hmc_section_plane_with_emf(
                        &bundle,
                        &assembly_key,
                        plane,
                        &leaf_slots,
                        admitted_emf,
                    )?;
                    self.tier = 2;
                } else if let Some(ref mut webgl2) = self.anatomy_webgl2 {
                    upload_hmc_cutaway_to_webgl2(
                        webgl2,
                        &bundle,
                        &assembly_key,
                        plane,
                        &leaf_slots,
                        admitted_emf,
                    )?;
                    self.tier = 1;
                }
                Ok(())
            }
        }
    }
}

pub(crate) fn resolve_webgl2_vertex_colors(
    vertex_count: usize,
    colors: &[[f32; 4]],
    materials: &[MaterialRecord],
    ranges: &[SubmeshRange],
    indices: &[u32],
) -> Vec<[f32; 4]> {
    if colors.len() == vertex_count && vertex_count > 0 {
        return colors.to_vec();
    }
    let default_rgba = materials
        .first()
        .map(|m| m.base_color)
        .unwrap_or([0.78, 0.80, 0.84, 1.0]);
    let mut out = vec![default_rgba; vertex_count];
    if !materials.is_empty() && !ranges.is_empty() {
        for range in ranges {
            let Some(mat) = materials.iter().find(|m| m.id == range.material_id) else {
                continue;
            };
            let start = range.first_index as usize;
            let end = start.saturating_add(range.index_count as usize).min(indices.len());
            for &idx in &indices[start..end] {
                if let Some(slot) = out.get_mut(idx as usize) {
                    *slot = mat.base_color;
                }
            }
        }
    }
    out
}

pub(crate) fn upload_decoded_10d_to_webgl2(
    webgl2: &mut AnatomyWebGl2,
    decoded: &crate::render::portal_load_10d::Load10dGpuBuffers,
) -> Result<(), String> {
    if decoded.positions.is_empty() || decoded.indices.is_empty() {
        webgl2.clear_mesh();
        return Ok(());
    }
    let colors = resolve_webgl2_vertex_colors(
        decoded.positions.len(),
        &decoded.colors,
        &decoded.materials,
        &decoded.ranges,
        &decoded.indices,
    );
    webgl2
        .upload_native_mesh(&decoded.positions, &colors, &decoded.indices,
            decoded.normals.as_deref(), &decoded.materials, &decoded.ranges)
        .map_err(|e| format!("webgl2 10d upload: {e:?}"))
}

pub(crate) fn upload_assembly_to_webgl2(
    webgl2: &mut AnatomyWebGl2,
    assembly: &crate::render::portal_load_10d::LoadAssemblyGpuBuffers,
) -> Result<(), String> {
    if assembly.positions.is_empty() || assembly.indices.is_empty() {
        webgl2.clear_mesh();
        return Ok(());
    }
    let colors = resolve_webgl2_vertex_colors(
        assembly.positions.len(),
        &assembly.colors,
        &assembly.materials,
        &assembly.ranges,
        &assembly.indices,
    );
    webgl2
        .upload_native_mesh(&assembly.positions, &colors, &assembly.indices,
            Some(&assembly.normals), &assembly.materials, &assembly.ranges)
        .map_err(|e| format!("webgl2 assembly upload: {e:?}"))
}

fn upload_sdf_cutaway_to_webgl2(
    webgl2: &mut AnatomyWebGl2,
    sdfb_10d: &[u8],
    plane: SectionPlane,
    companion: Option<&BoundLeafEmfCompanion<'_>>,
    authored_tissue: bool,
) -> Result<[u32; 4], String> {
    let cut = decode_registered_cutaway(sdfb_10d, plane, companion, authored_tissue)?;
    if cut.mesh.triangles.is_empty() {
        webgl2.clear_mesh();
        return Ok([0; 4]);
    }
    let scale = 1.6 / cut.source_span_m;
    let positions: Vec<[f32; 3]> = cut
        .mesh
        .positions
        .iter()
        .map(|point| std::array::from_fn(|axis| (point[axis] - cut.source_center_m[axis]) * scale))
        .collect();
    let indices: Vec<u32> = cut.mesh.triangles.iter().flatten().copied().collect();
    let (mut wall_triangles, mut lumen_triangles) = (0u32, 0u32);
    for (range, region) in cut.ranges.iter().zip(&cut.regions) {
        match region {
            PickSurfaceRegion::UncutSurface => {}
            PickSurfaceRegion::CutTissueWall => wall_triangles += range.index_count / 3,
            PickSurfaceRegion::InternalCavityLumen => lumen_triangles += range.index_count / 3,
        }
    }
    let colors = resolve_webgl2_vertex_colors(
        positions.len(),
        &cut.colors,
        &cut.materials,
        &cut.ranges,
        &indices,
    );
    webgl2
        .upload_native_mesh(&positions, &colors, &indices, cut.normals.as_deref(), &cut.materials, &cut.ranges)
        .map_err(|e| format!("webgl2 section upload: {e:?}"))?;
    Ok([
        positions.len() as u32,
        (indices.len() / 3) as u32,
        wall_triangles,
        lumen_triangles,
    ])
}

fn upload_hmc_cutaway_to_webgl2(
    webgl2: &mut AnatomyWebGl2,
    bundle: &crate::bundle::BundleReader<'_>,
    assembly_key: &str,
    plane: SectionPlane,
    leaf_slots: &[u32],
    admitted_emf: Option<&LoadedEmf>,
) -> Result<([u32; 4], Vec<SectionLeafOccurrence>), String> {
    let section =
        decode_hmc_leaf_cutaway_with_emf(bundle, assembly_key, plane, leaf_slots, admitted_emf)?;
    if section.draw.indices.is_empty() {
        webgl2.clear_mesh();
        return Ok(([0; 4], section.leaf_occurrences));
    }
    upload_assembly_to_webgl2(webgl2, &section.draw)?;
    Ok((
        [
            section.draw.vertex_count,
            section.draw.triangle_count,
            section.cut_wall_triangles,
            section.lumen_triangles,
        ],
        section.leaf_occurrences,
    ))
}

fn parse_plane(plane: &[f64], slab_thickness_m: f64) -> Result<SectionPlane, JsValue> {
    let plane = <[f64; 4]>::try_from(plane)
        .map_err(|_| JsValue::from_str("Section plane requires [a, b, c, d]"))?;
    SectionPlane::new(plane, slab_thickness_m).map_err(|error| JsValue::from_str(&error))
}

fn section_result(
    counts: [u32; 4],
    occurrences: &[SectionLeafOccurrence],
) -> Result<JsValue, JsValue> {
    let result = Object::new();
    for (key, value) in [
        "vertex_count",
        "triangle_count",
        "cut_wall_triangles",
        "lumen_triangles",
    ]
    .into_iter()
    .zip(counts)
    {
        Reflect::set(
            &result,
            &JsValue::from_str(key),
            &JsValue::from_f64(f64::from(value)),
        )?;
    }
    if !occurrences.is_empty() {
        let leaves = Array::new();
        for occurrence in occurrences {
            let leaf = Object::new();
            let slots = Array::new();
            for &slot in &occurrence.authored_slots {
                slots.push(&JsValue::from_f64(f64::from(slot)));
            }
            for (name, value) in [
                ("instance_slot", JsValue::from_f64(f64::from(occurrence.instance_slot))),
                ("entry_key", JsValue::from_str(&occurrence.entry_key)),
                ("authored_slots", slots.into()),
            ] {
                Reflect::set(&leaf, &JsValue::from_str(name), &value)?;
            }
            leaves.push(&leaf);
        }
        Reflect::set(&result, &JsValue::from_str("leaf_occurrences"), &leaves)?;
    }
    Ok(result.into())
}
