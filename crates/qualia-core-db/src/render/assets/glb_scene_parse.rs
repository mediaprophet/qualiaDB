//! Node hierarchy, skin/inverse-bind-matrix, animation channel, and binary accessor parsers
//! for `glb_scene::import_glb_scene` (`WP-SOTA-11`).

use serde_json::Value;

use super::glb_scene::{
    GlbAnimationChannel, GlbAnimationClip, GlbChannelProperty, GlbSceneNode, GlbSkin,
};
use super::glb_skins_anims::{matrix4_to_motor_and_scale, GlbInterpolation};
use super::{AssetError, CHUNK_BIN, CHUNK_JSON, GLB_MAGIC};
use crate::render::skeletal::Motor;

pub(super) fn parse_glb_chunks(bytes: &[u8]) -> Result<(Value, &[u8]), AssetError> {
    if bytes.len() < 12 {
        return Err(AssetError::Parse("GLB shorter than 12-byte header".into()));
    }
    if u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) != GLB_MAGIC {
        return Err(AssetError::UnknownFormat);
    }
    let (mut json, mut bin, mut off) = (None, None, 12usize);
    while off + 8 <= bytes.len() {
        let clen = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()) as usize;
        let ctype = u32::from_le_bytes(bytes[off + 4..off + 8].try_into().unwrap());
        let dstart = off + 8;
        let dend = dstart
            .checked_add(clen)
            .filter(|&e| e <= bytes.len())
            .ok_or_else(|| AssetError::Parse("GLB chunk exceeds file".into()))?;
        match ctype {
            CHUNK_JSON => json = Some(&bytes[dstart..dend]),
            CHUNK_BIN => bin = Some(&bytes[dstart..dend]),
            _ => {}
        }
        off = dend;
    }
    let json_bytes = json.ok_or_else(|| AssetError::Parse("GLB has no JSON chunk".into()))?;
    let gltf: Value = serde_json::from_slice(json_bytes)
        .map_err(|e| AssetError::Parse(format!("glTF JSON: {e}")))?;
    Ok((gltf, bin.unwrap_or(&[])))
}

pub(super) fn get_accessor<'a>(
    accessors: &'a [Value],
    idx: Option<u64>,
    label: &str,
) -> Result<&'a Value, AssetError> {
    let i = idx.ok_or_else(|| AssetError::Parse(format!("{label} accessor missing")))? as usize;
    accessors
        .get(i)
        .ok_or_else(|| AssetError::Parse(format!("{label} accessor index out of range")))
}

pub(super) fn parse_scene_nodes(gltf: &Value) -> Result<(Vec<GlbSceneNode>, Vec<usize>), AssetError> {
    let empty = Vec::new();
    let raw = gltf["nodes"].as_array().unwrap_or(&empty);
    let mut nodes = Vec::with_capacity(raw.len());
    for (index, n) in raw.iter().enumerate() {
        let (translation, rotation, scale) = if let Some(mat_arr) = n["matrix"].as_array() {
            if mat_arr.len() != 16 {
                return Err(AssetError::Parse("node.matrix must have 16 floats".into()));
            }
            let mut m = [0.0f32; 16];
            for (k, v) in mat_arr.iter().enumerate() {
                m[k] = v.as_f64().unwrap_or(0.0) as f32;
            }
            let (motor, sc) = matrix4_to_motor_and_scale(&m);
            let (rot, trans) = motor.to_rotation_translation();
            (trans, rot, [sc[0] as f64, sc[1] as f64, sc[2] as f64])
        } else {
            let t = read_json_vec3(&n["translation"], [0.0; 3]);
            let q = read_json_quat_xyzw(&n["rotation"]);
            let s = read_json_vec3(&n["scale"], [1.0; 3]);
            (t, q, s)
        };
        let children: Vec<usize> = n["children"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c.as_u64().map(|v| v as usize))
            .collect();
        let default_weights = n["weights"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|w| w.as_f64().map(|v| v as f32))
            .collect();
        nodes.push(GlbSceneNode {
            index,
            name: n["name"].as_str().map(String::from),
            parent: None,
            children,
            translation,
            rotation,
            scale,
            mesh: n["mesh"].as_u64().map(|v| v as usize),
            skin: n["skin"].as_u64().map(|v| v as usize),
            default_weights,
        });
    }
    for parent_idx in 0..nodes.len() {
        let ch = nodes[parent_idx].children.clone();
        for c in ch {
            if c >= nodes.len() {
                return Err(AssetError::Parse("node child index out of range".into()));
            }
            if nodes[c].parent.replace(parent_idx).is_some() {
                return Err(AssetError::Parse("node has multiple parents".into()));
            }
        }
    }
    let scene_idx = gltf["scene"].as_u64().unwrap_or(0) as usize;
    let scene_roots = gltf["scenes"]
        .as_array()
        .and_then(|s| s.get(scene_idx))
        .and_then(|s| s["nodes"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_u64().map(|u| u as usize))
        .collect();
    Ok((nodes, scene_roots))
}

fn read_json_vec3(v: &Value, default: [f64; 3]) -> [f64; 3] {
    v.as_array()
        .filter(|a| a.len() == 3)
        .map(|a| {
            [
                a[0].as_f64().unwrap_or(default[0]),
                a[1].as_f64().unwrap_or(default[1]),
                a[2].as_f64().unwrap_or(default[2]),
            ]
        })
        .unwrap_or(default)
}

fn read_json_quat_xyzw(v: &Value) -> [f64; 4] {
    let Some(a) = v.as_array().filter(|a| a.len() == 4) else {
        return [1.0, 0.0, 0.0, 0.0];
    };
    let (x, y, z, w) = (
        a[0].as_f64().unwrap_or(0.0),
        a[1].as_f64().unwrap_or(0.0),
        a[2].as_f64().unwrap_or(0.0),
        a[3].as_f64().unwrap_or(1.0),
    );
    let len = (w * w + x * x + y * y + z * z).sqrt().max(1e-12);
    [w / len, x / len, y / len, z / len]
}

pub(super) fn parse_scene_skins(
    gltf: &Value,
    node_count: usize,
    accessors: &[Value],
    bvs: &[Value],
    bin: &[u8],
) -> Result<Vec<GlbSkin>, AssetError> {
    let empty = Vec::new();
    let mut skins = Vec::new();
    for s in gltf["skins"].as_array().unwrap_or(&empty) {
        let joints: Vec<usize> = s["joints"]
            .as_array()
            .ok_or_else(|| AssetError::Parse("skin.joints missing".into()))?
            .iter()
            .map(|j| {
                let idx = j
                    .as_u64()
                    .ok_or_else(|| AssetError::Parse("skin joint invalid".into()))?
                    as usize;
                if idx >= node_count {
                    return Err(AssetError::Parse("skin joint node OOB".into()));
                }
                Ok(idx)
            })
            .collect::<Result<_, _>>()?;
        let mut inv_mats = vec![
            [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ];
            joints.len()
        ];
        let mut inv_motors = vec![Motor::identity(); joints.len()];
        if let Some(ibm_i) = s["inverseBindMatrices"].as_u64() {
            let acc = get_accessor(accessors, Some(ibm_i), "inverseBindMatrices")?;
            let mats = read_mat4_f32(acc, bvs, bin)?;
            if mats.len() < joints.len() {
                return Err(AssetError::Parse(
                    "inverseBindMatrices shorter than joints".into(),
                ));
            }
            for (k, m) in mats.iter().take(joints.len()).enumerate() {
                let mut m64 = [[0.0f64; 4]; 4];
                for col in 0..4 {
                    for row in 0..4 {
                        m64[col][row] = m[col * 4 + row] as f64;
                    }
                }
                inv_mats[k] = m64;
                inv_motors[k] = matrix4_to_motor_and_scale(m).0;
            }
        }
        skins.push(GlbSkin {
            name: s["name"].as_str().map(String::from),
            skeleton_root: s["skeleton"].as_u64().map(|v| v as usize),
            joints,
            inverse_bind_matrices: inv_mats,
            inverse_bind_motors: inv_motors,
        });
    }
    Ok(skins)
}

pub(super) fn parse_scene_animations(
    gltf: &Value,
    node_count: usize,
    accessors: &[Value],
    bvs: &[Value],
    bin: &[u8],
) -> Result<Vec<GlbAnimationClip>, AssetError> {
    let empty = Vec::new();
    let mut clips = Vec::new();
    for anim in gltf["animations"].as_array().unwrap_or(&empty) {
        let samplers = anim["samplers"].as_array().unwrap_or(&empty);
        let mut channels = Vec::new();
        let mut duration = 0.0f32;
        for ch in anim["channels"].as_array().unwrap_or(&empty) {
            let Some(target_node) = ch["target"]["node"].as_u64().map(|v| v as usize) else {
                continue;
            };
            if target_node >= node_count {
                return Err(AssetError::Parse("animation target node OOB".into()));
            }
            let property = match ch["target"]["path"].as_str() {
                Some("translation") => GlbChannelProperty::Translation,
                Some("rotation") => GlbChannelProperty::Rotation,
                Some("scale") => GlbChannelProperty::Scale,
                Some("weights") => GlbChannelProperty::Weights,
                _ => continue,
            };
            let samp_i = ch["sampler"]
                .as_u64()
                .ok_or_else(|| AssetError::Parse("channel.sampler missing".into()))?
                as usize;
            let samp = samplers
                .get(samp_i)
                .ok_or_else(|| AssetError::Parse("channel.sampler OOB".into()))?;
            let interpolation = match samp["interpolation"].as_str().unwrap_or("LINEAR") {
                "STEP" => GlbInterpolation::Step,
                "CUBICSPLINE" => GlbInterpolation::CubicSpline,
                _ => GlbInterpolation::Linear,
            };
            let times = read_float_accessor(
                get_accessor(accessors, samp["input"].as_u64(), "sampler.input")?,
                bvs,
                bin,
            )?;
            let values = read_float_accessor(
                get_accessor(accessors, samp["output"].as_u64(), "sampler.output")?,
                bvs,
                bin,
            )?;
            if let Some(&last_t) = times.last() {
                duration = duration.max(last_t);
            }
            channels.push(GlbAnimationChannel {
                target_node,
                property,
                interpolation,
                times,
                values,
            });
        }
        clips.push(GlbAnimationClip {
            name: anim["name"].as_str().map(String::from),
            duration,
            channels,
        });
    }
    Ok(clips)
}

pub(super) fn read_joints(
    acc: &Value,
    bvs: &[Value],
    bin: &[u8],
) -> Result<Vec<[u16; 4]>, AssetError> {
    if acc["type"].as_str() != Some("VEC4") {
        return Err(AssetError::Parse("JOINTS_0 must be VEC4".into()));
    }
    let comp = acc["componentType"].as_u64().unwrap_or(0);
    let elem = match comp {
        5121 => 4usize,
        5123 => 8usize,
        _ => {
            return Err(AssetError::Parse(
                "JOINTS_0 componentType must be u8 or u16".into(),
            ))
        }
    };
    let (start, stride, count) = accessor_layout(acc, bvs, bin, elem)?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let s = &bin[start + i * stride..start + i * stride + elem];
        out.push(if comp == 5121 {
            [s[0] as u16, s[1] as u16, s[2] as u16, s[3] as u16]
        } else {
            [
                u16::from_le_bytes([s[0], s[1]]),
                u16::from_le_bytes([s[2], s[3]]),
                u16::from_le_bytes([s[4], s[5]]),
                u16::from_le_bytes([s[6], s[7]]),
            ]
        });
    }
    Ok(out)
}

pub(super) fn read_weights(
    acc: &Value,
    bvs: &[Value],
    bin: &[u8],
) -> Result<Vec<[f32; 4]>, AssetError> {
    if acc["type"].as_str() != Some("VEC4") {
        return Err(AssetError::Parse("WEIGHTS_0 must be VEC4".into()));
    }
    let comp = acc["componentType"].as_u64().unwrap_or(0);
    let elem = match comp {
        5121 => 4usize,
        5123 => 8usize,
        5126 => 16usize,
        _ => {
            return Err(AssetError::Parse(
                "WEIGHTS_0 componentType unsupported".into(),
            ))
        }
    };
    let (start, stride, count) = accessor_layout(acc, bvs, bin, elem)?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let s = &bin[start + i * stride..start + i * stride + elem];
        let w = match comp {
            5121 => [
                s[0] as f32 / 255.0,
                s[1] as f32 / 255.0,
                s[2] as f32 / 255.0,
                s[3] as f32 / 255.0,
            ],
            5123 => [
                u16::from_le_bytes([s[0], s[1]]) as f32 / 65535.0,
                u16::from_le_bytes([s[2], s[3]]) as f32 / 65535.0,
                u16::from_le_bytes([s[4], s[5]]) as f32 / 65535.0,
                u16::from_le_bytes([s[6], s[7]]) as f32 / 65535.0,
            ],
            _ => [
                f32::from_le_bytes(s[0..4].try_into().unwrap()),
                f32::from_le_bytes(s[4..8].try_into().unwrap()),
                f32::from_le_bytes(s[8..12].try_into().unwrap()),
                f32::from_le_bytes(s[12..16].try_into().unwrap()),
            ],
        };
        let sum: f32 = w.iter().sum();
        out.push(if sum > 1e-6 && sum.is_finite() {
            w.map(|v| v / sum)
        } else {
            [0.0; 4]
        });
    }
    Ok(out)
}

fn read_mat4_f32(acc: &Value, bvs: &[Value], bin: &[u8]) -> Result<Vec<[f32; 16]>, AssetError> {
    if acc["type"].as_str() != Some("MAT4") || acc["componentType"].as_u64() != Some(5126) {
        return Err(AssetError::Parse(
            "inverseBindMatrices must be FLOAT MAT4".into(),
        ));
    }
    let (start, stride, count) = accessor_layout(acc, bvs, bin, 64)?;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let s = &bin[start + i * stride..start + i * stride + 64];
        let mut m = [0.0f32; 16];
        for k in 0..16 {
            m[k] = f32::from_le_bytes(s[k * 4..k * 4 + 4].try_into().unwrap());
        }
        out.push(m);
    }
    Ok(out)
}

fn read_float_accessor(acc: &Value, bvs: &[Value], bin: &[u8]) -> Result<Vec<f32>, AssetError> {
    if acc["componentType"].as_u64() != Some(5126) {
        return Err(AssetError::Parse("animation accessor must be FLOAT".into()));
    }
    let comps = match acc["type"].as_str() {
        Some("SCALAR") => 1usize,
        Some("VEC2") => 2,
        Some("VEC3") => 3,
        Some("VEC4") => 4,
        _ => {
            return Err(AssetError::Parse(
                "unsupported animation accessor type".into(),
            ))
        }
    };
    let (start, stride, count) = accessor_layout(acc, bvs, bin, comps * 4)?;
    let mut out = Vec::with_capacity(count * comps);
    for i in 0..count {
        let base = start + i * stride;
        for c in 0..comps {
            let o = base + c * 4;
            out.push(f32::from_le_bytes(bin[o..o + 4].try_into().unwrap()));
        }
    }
    Ok(out)
}

fn accessor_layout(
    acc: &Value,
    bvs: &[Value],
    bin: &[u8],
    elem_bytes: usize,
) -> Result<(usize, usize, usize), AssetError> {
    let count = acc["count"]
        .as_u64()
        .ok_or_else(|| AssetError::Parse("accessor.count missing".into()))? as usize;
    let bv_i = acc["bufferView"]
        .as_u64()
        .ok_or_else(|| AssetError::Parse("accessor.bufferView missing".into()))?
        as usize;
    let bv = bvs
        .get(bv_i)
        .ok_or_else(|| AssetError::Parse("bufferView OOB".into()))?;
    let bv_off = bv["byteOffset"].as_u64().unwrap_or(0) as usize;
    let bv_len = bv["byteLength"]
        .as_u64()
        .ok_or_else(|| AssetError::Parse("bufferView.byteLength missing".into()))?
        as usize;
    let acc_off = acc["byteOffset"].as_u64().unwrap_or(0) as usize;
    let stride = bv["byteStride"]
        .as_u64()
        .map(|s| s as usize)
        .filter(|&s| s > 0)
        .unwrap_or(elem_bytes);
    if stride < elem_bytes {
        return Err(AssetError::Parse(
            "accessor stride smaller than element".into(),
        ));
    }
    let start = bv_off
        .checked_add(acc_off)
        .ok_or_else(|| AssetError::Parse("accessor offset overflow".into()))?;
    let bv_end = bv_off
        .checked_add(bv_len)
        .filter(|&e| e <= bin.len())
        .ok_or_else(|| AssetError::Parse("bufferView exceeds BIN".into()))?;
    if count > 0 {
        let last = (count - 1)
            .checked_mul(stride)
            .and_then(|n| start.checked_add(n))
            .and_then(|n| n.checked_add(elem_bytes))
            .ok_or_else(|| AssetError::Parse("accessor range overflow".into()))?;
        if last > bv_end {
            return Err(AssetError::Parse("accessor exceeds bufferView".into()));
        }
    }
    Ok((start, stride, count))
}
