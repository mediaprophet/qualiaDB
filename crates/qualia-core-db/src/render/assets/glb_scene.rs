//! Full lossless GLB 2.0 scene hierarchy, skeleton, animation clip, morph target, and
//! multi-UV (`TEXCOORD_0` + `TEXCOORD_1`) importer (`WP-SOTA-11`).
//!
//! Preserves every node, skin, inverse-bind matrix, animation channel (`Step` / `Linear` /
//! `CubicSpline`), unquantized float morph target delta, and `TEXCOORD_1` stream—keeping
//! per-vertex skin weights, morph deltas, and secondary UVs aligned across MikkTSpace corner
//! splits for direct GPU PGA dual-quaternion skinning in `PortalGpu`.

use serde_json::Value;

use super::glb::{read_indices, read_texcoords_0, read_vec3, read_vec4};
use super::glb_materials::{gltf_default_material, parse_gltf_materials};
use super::glb_scene_parse::{
    get_accessor, parse_glb_chunks, parse_scene_animations, parse_scene_nodes, parse_scene_skins,
    read_joints, read_weights,
};
use super::glb_skins_anims::GlbInterpolation;
use super::tangents::{
    default_tangent_for_normal, generate_import_normals, generate_mikktspace_tangents,
    normalize_imported_normal, orthogonalize_imported_tangent,
};
use super::{AssetError, ImportedMesh, Mesh, TextureDependency};
use crate::container_10d::{MaterialRecord, SubmeshRange};
use crate::render::skeletal::{GpuSkinMorphVertex, Motor};

#[derive(Debug, Clone, PartialEq)]
pub struct GlbSceneNode {
    pub index: usize,
    pub name: Option<String>,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    pub translation: [f64; 3],
    /// Unit rotation quaternion in `[w, x, y, z]` order.
    pub rotation: [f64; 4],
    pub scale: [f64; 3],
    pub mesh: Option<usize>,
    pub skin: Option<usize>,
    pub default_weights: Vec<f32>,
}

impl GlbSceneNode {
    #[inline]
    pub fn local_motor(&self) -> Motor {
        Motor::from_rotation_translation(self.rotation, self.translation)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlbSkin {
    pub name: Option<String>,
    pub skeleton_root: Option<usize>,
    pub joints: Vec<usize>,
    pub inverse_bind_matrices: Vec<[[f64; 4]; 4]>,
    pub inverse_bind_motors: Vec<Motor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlbMorphTarget {
    pub position_deltas: Vec<[f32; 3]>,
    pub normal_deltas: Vec<[f32; 3]>,
    pub tangent_deltas: Vec<[f32; 3]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlbChannelProperty {
    Translation,
    Rotation,
    Scale,
    Weights,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlbAnimationChannel {
    pub target_node: usize,
    pub property: GlbChannelProperty,
    pub interpolation: GlbInterpolation,
    pub times: Vec<f32>,
    /// Flat float stream: 3/key for T/S, 4/key (`[x,y,z,w]` glTF order) for R, `K`/key for Weights
    /// (3× values per key when `interpolation == GlbInterpolation::CubicSpline`).
    pub values: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlbAnimationClip {
    pub name: Option<String>,
    pub duration: f32,
    pub channels: Vec<GlbAnimationChannel>,
}

#[derive(Debug, Clone)]
pub struct GlbSceneAsset {
    pub mesh: Mesh,
    pub normals: Vec<[f32; 3]>,
    pub tangents: Vec<[f32; 4]>,
    pub texcoords_0: Option<Vec<[f32; 2]>>,
    pub texcoords_1: Option<Vec<[f32; 2]>>,
    pub joints_0: Option<Vec<[u16; 4]>>,
    pub weights_0: Option<Vec<[f32; 4]>>,
    pub morph_targets: Vec<GlbMorphTarget>,
    pub default_morph_weights: Vec<f32>,
    pub materials: Vec<MaterialRecord>,
    pub texture_dependencies: Vec<TextureDependency>,
    pub submeshes: Vec<SubmeshRange>,
    pub scene_roots: Vec<usize>,
    pub nodes: Vec<GlbSceneNode>,
    pub skins: Vec<GlbSkin>,
    pub animations: Vec<GlbAnimationClip>,
}

impl GlbSceneAsset {
    pub fn into_imported_mesh(&self) -> ImportedMesh {
        ImportedMesh {
            mesh: self.mesh.clone(),
            normals: Some(self.normals.clone()),
            tangents: Some(self.tangents.clone()),
            texture_coordinates_0: self.texcoords_0.clone(),
            materials: self.materials.clone(),
            texture_dependencies: self.texture_dependencies.clone(),
            submeshes: self.submeshes.clone(),
        }
    }

    pub fn build_gpu_skin_morph_vertices(&self) -> Vec<GpuSkinMorphVertex> {
        let count = self.mesh.positions.len();
        let mut out = Vec::with_capacity(count);
        let m0 = self.morph_targets.first();
        let m1 = self.morph_targets.get(1);
        for i in 0..count {
            let joints = self
                .joints_0
                .as_ref()
                .and_then(|v| v.get(i).copied())
                .unwrap_or([0; 4]);
            let weights = self
                .weights_0
                .as_ref()
                .and_then(|v| v.get(i).copied())
                .unwrap_or([0.0; 4]);
            let morph0_pos = m0
                .and_then(|m| m.position_deltas.get(i).copied())
                .unwrap_or([0.0; 3]);
            let morph0_norm = m0
                .and_then(|m| m.normal_deltas.get(i).copied())
                .unwrap_or([0.0; 3]);
            let morph1_pos = m1
                .and_then(|m| m.position_deltas.get(i).copied())
                .unwrap_or([0.0; 3]);
            let morph1_norm = m1
                .and_then(|m| m.normal_deltas.get(i).copied())
                .unwrap_or([0.0; 3]);
            out.push(GpuSkinMorphVertex {
                joints,
                weights,
                morph0_pos,
                morph0_norm,
                morph1_pos,
                morph1_norm,
            });
        }
        out
    }
}

pub fn import_glb_scene(bytes: &[u8]) -> Result<GlbSceneAsset, AssetError> {
    let (gltf, bin) = parse_glb_chunks(bytes)?;
    let empty: Vec<Value> = Vec::new();
    let accessors = gltf["accessors"].as_array().unwrap_or(&empty);
    let bvs = gltf["bufferViews"].as_array().unwrap_or(&empty);
    let raw_meshes = gltf["meshes"].as_array().unwrap_or(&empty);
    let (mut materials, texture_dependencies) = parse_gltf_materials(&gltf, bvs, bin)?;
    let implicit_default_id = materials.len() as u64 + 1;
    let mut uses_implicit_default = false;

    let (nodes, scene_roots) = parse_scene_nodes(&gltf)?;
    let skins = parse_scene_skins(&gltf, nodes.len(), accessors, bvs, bin)?;
    let animations = parse_scene_animations(&gltf, nodes.len(), accessors, bvs, bin)?;

    let mut positions = Vec::new();
    let mut triangles = Vec::new();
    let mut normals = Vec::new();
    let mut tangents = Vec::new();
    let mut uv0_all = Vec::new();
    let mut uv1_all = Vec::new();
    let mut joints_all = Vec::new();
    let mut weights_all = Vec::new();
    let (mut saw_uv0, mut saw_uv1, mut saw_skin) = (false, false, false);
    let mut submeshes = Vec::new();
    let mut default_morph_weights = Vec::new();

    let mut max_targets = 0usize;
    for mesh in raw_meshes {
        if default_morph_weights.is_empty() {
            if let Some(ws) = mesh["weights"].as_array() {
                default_morph_weights = ws
                    .iter()
                    .map(|v| v.as_f64().unwrap_or(0.0) as f32)
                    .collect();
            }
        }
        for prim in mesh["primitives"].as_array().into_iter().flatten() {
            if let Some(targets) = prim["targets"].as_array() {
                max_targets = max_targets.max(targets.len());
            }
        }
    }
    let mut morph_targets: Vec<GlbMorphTarget> = (0..max_targets)
        .map(|_| GlbMorphTarget {
            position_deltas: Vec::new(),
            normal_deltas: Vec::new(),
            tangent_deltas: Vec::new(),
        })
        .collect();

    for mesh in raw_meshes {
        for prim in mesh["primitives"].as_array().into_iter().flatten() {
            if prim["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let pos_acc =
                get_accessor(accessors, prim["attributes"]["POSITION"].as_u64(), "POSITION")?;
            let mut prim_pos = read_vec3(pos_acc, bvs, bin, "POSITION")?;
            let vcount = prim_pos.len();
            let mut prim_indices = match prim["indices"].as_u64() {
                Some(i) => read_indices(get_accessor(accessors, Some(i), "indices")?, bvs, bin)?,
                None => (0..vcount as u32).collect(),
            };
            if prim_indices.len() % 3 != 0 {
                return Err(AssetError::Parse(
                    "triangle index count not divisible by 3".into(),
                ));
            }
            if prim_indices.iter().any(|&idx| idx as usize >= vcount) {
                return Err(AssetError::Parse("primitive index out of range".into()));
            }
            let material_id = match prim["material"].as_u64() {
                Some(i) if (i as usize) < materials.len() => i + 1,
                Some(_) => return Err(AssetError::Parse("primitive material OOB".into())),
                None => {
                    uses_implicit_default = true;
                    implicit_default_id
                }
            };
            let mut prim_normals = match prim["attributes"]["NORMAL"].as_u64() {
                Some(i) => {
                    let mut ns =
                        read_vec3(get_accessor(accessors, Some(i), "NORMAL")?, bvs, bin, "NORMAL")?;
                    if ns.len() != vcount {
                        return Err(AssetError::Parse("NORMAL count mismatch".into()));
                    }
                    for n in &mut ns {
                        *n = normalize_imported_normal(*n)?;
                    }
                    ns
                }
                None => generate_import_normals(&prim_pos, &prim_indices)?,
            };
            let mut prim_uv0 = match prim["attributes"]["TEXCOORD_0"].as_u64() {
                Some(i) => {
                    let v = read_texcoords_0(
                        get_accessor(accessors, Some(i), "TEXCOORD_0")?,
                        bvs,
                        bin,
                    )?;
                    if v.len() != vcount {
                        return Err(AssetError::Parse("TEXCOORD_0 count mismatch".into()));
                    }
                    saw_uv0 = true;
                    v
                }
                None => vec![[0.0; 2]; vcount],
            };
            let mut prim_uv1 = match prim["attributes"]["TEXCOORD_1"].as_u64() {
                Some(i) => {
                    let v = read_texcoords_0(
                        get_accessor(accessors, Some(i), "TEXCOORD_1")?,
                        bvs,
                        bin,
                    )?;
                    if v.len() != vcount {
                        return Err(AssetError::Parse("TEXCOORD_1 count mismatch".into()));
                    }
                    saw_uv1 = true;
                    v
                }
                None => vec![[0.0; 2]; vcount],
            };
            let (mut prim_joints, mut prim_weights) = match (
                prim["attributes"]["JOINTS_0"].as_u64(),
                prim["attributes"]["WEIGHTS_0"].as_u64(),
            ) {
                (Some(ji), Some(wi)) => {
                    let js =
                        read_joints(get_accessor(accessors, Some(ji), "JOINTS_0")?, bvs, bin)?;
                    let ws =
                        read_weights(get_accessor(accessors, Some(wi), "WEIGHTS_0")?, bvs, bin)?;
                    if js.len() != vcount || ws.len() != vcount {
                        return Err(AssetError::Parse(
                            "JOINTS_0/WEIGHTS_0 count mismatch".into(),
                        ));
                    }
                    saw_skin = true;
                    (js, ws)
                }
                (None, None) => (vec![[0u16; 4]; vcount], vec![[0.0f32; 4]; vcount]),
                _ => {
                    return Err(AssetError::Parse(
                        "JOINTS_0 and WEIGHTS_0 must be paired".into(),
                    ))
                }
            };
            let mut prim_targets: Vec<GlbMorphTarget> = Vec::with_capacity(max_targets);
            let raw_targets = prim["targets"].as_array();
            for t_idx in 0..max_targets {
                let target = raw_targets.and_then(|arr| arr.get(t_idx));
                let pd = match target.and_then(|t| t["POSITION"].as_u64()) {
                    Some(i) => read_vec3(
                        get_accessor(accessors, Some(i), "morph.POSITION")?,
                        bvs,
                        bin,
                        "morph.POSITION",
                    )?,
                    None => vec![[0.0; 3]; vcount],
                };
                let nd = match target.and_then(|t| t["NORMAL"].as_u64()) {
                    Some(i) => read_vec3(
                        get_accessor(accessors, Some(i), "morph.NORMAL")?,
                        bvs,
                        bin,
                        "morph.NORMAL",
                    )?,
                    None => vec![[0.0; 3]; vcount],
                };
                let td = match target.and_then(|t| t["TANGENT"].as_u64()) {
                    Some(i) => read_vec3(
                        get_accessor(accessors, Some(i), "morph.TANGENT")?,
                        bvs,
                        bin,
                        "morph.TANGENT",
                    )?,
                    None => vec![[0.0; 3]; vcount],
                };
                if pd.len() != vcount || nd.len() != vcount || td.len() != vcount {
                    return Err(AssetError::Parse("morph target delta count mismatch".into()));
                }
                prim_targets.push(GlbMorphTarget {
                    position_deltas: pd,
                    normal_deltas: nd,
                    tangent_deltas: td,
                });
            }

            let prim_tangents = match prim["attributes"]["TANGENT"].as_u64() {
                Some(i) => {
                    let ts = read_vec4(
                        get_accessor(accessors, Some(i), "TANGENT")?,
                        bvs,
                        bin,
                        "TANGENT",
                    )?;
                    if ts.len() != vcount {
                        return Err(AssetError::Parse("TANGENT count mismatch".into()));
                    }
                    ts.into_iter()
                        .zip(&prim_normals)
                        .map(|(t, n)| orthogonalize_imported_tangent(t, *n))
                        .collect::<Result<Vec<_>, _>>()?
                }
                None if prim["attributes"]["TEXCOORD_0"].as_u64().is_some() => {
                    let split = generate_mikktspace_tangents(
                        &prim_pos,
                        &prim_normals,
                        &prim_uv0,
                        &prim_indices,
                    )?;
                    let remap = &split.source_vertices;
                    prim_pos = remap.iter().map(|&s| prim_pos[s as usize]).collect();
                    prim_normals = remap.iter().map(|&s| prim_normals[s as usize]).collect();
                    prim_uv0 = remap.iter().map(|&s| prim_uv0[s as usize]).collect();
                    prim_uv1 = remap.iter().map(|&s| prim_uv1[s as usize]).collect();
                    prim_joints = remap.iter().map(|&s| prim_joints[s as usize]).collect();
                    prim_weights = remap.iter().map(|&s| prim_weights[s as usize]).collect();
                    for mt in &mut prim_targets {
                        mt.position_deltas =
                            remap.iter().map(|&s| mt.position_deltas[s as usize]).collect();
                        mt.normal_deltas =
                            remap.iter().map(|&s| mt.normal_deltas[s as usize]).collect();
                        mt.tangent_deltas =
                            remap.iter().map(|&s| mt.tangent_deltas[s as usize]).collect();
                    }
                    prim_indices = split.indices;
                    split.tangents
                }
                None => prim_normals
                    .iter()
                    .copied()
                    .map(default_tangent_for_normal)
                    .collect(),
            };

            let base = u32::try_from(positions.len())
                .map_err(|_| AssetError::Parse("GLB vertex count exceeds u32".into()))?;
            let first_index = u32::try_from(triangles.len() * 3)
                .map_err(|_| AssetError::Parse("GLB index count exceeds u32".into()))?;
            positions.extend_from_slice(&prim_pos);
            normals.extend_from_slice(&prim_normals);
            tangents.extend_from_slice(&prim_tangents);
            uv0_all.extend_from_slice(&prim_uv0);
            uv1_all.extend_from_slice(&prim_uv1);
            joints_all.extend_from_slice(&prim_joints);
            weights_all.extend_from_slice(&prim_weights);
            for (dst, src) in morph_targets.iter_mut().zip(prim_targets) {
                dst.position_deltas.extend_from_slice(&src.position_deltas);
                dst.normal_deltas.extend_from_slice(&src.normal_deltas);
                dst.tangent_deltas.extend_from_slice(&src.tangent_deltas);
            }
            for c in prim_indices.chunks_exact(3) {
                triangles.push([base + c[0], base + c[1], base + c[2]]);
            }
            if !prim_indices.is_empty() {
                submeshes.push(SubmeshRange {
                    first_index,
                    index_count: prim_indices.len() as u32,
                    material_id,
                    semantic_id: 0,
                });
            }
        }
    }

    if uses_implicit_default {
        let mut default_material = gltf_default_material();
        default_material.id = implicit_default_id;
        materials.push(default_material);
    }
    if default_morph_weights.len() < morph_targets.len() {
        default_morph_weights.resize(morph_targets.len(), 0.0);
    }
    let mesh = Mesh::build(positions, triangles)?;
    Ok(GlbSceneAsset {
        mesh,
        normals,
        tangents,
        texcoords_0: saw_uv0.then_some(uv0_all),
        texcoords_1: saw_uv1.then_some(uv1_all),
        joints_0: saw_skin.then_some(joints_all),
        weights_0: saw_skin.then_some(weights_all),
        morph_targets,
        default_morph_weights,
        materials,
        texture_dependencies,
        submeshes,
        scene_roots,
        nodes,
        skins,
        animations,
    })
}
