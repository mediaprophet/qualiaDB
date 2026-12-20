//! Spec-compliant binary GLB 2.0 builder for the `WP-SOTA-11` articulated 3-bone + morph +
//! dual-UV (`TEXCOORD_0` + `TEXCOORD_1`) optical & numeric parity probe.

use serde_json::json;

fn append_aligned(bin: &mut Vec<u8>, bytes: &[u8]) -> (usize, usize) {
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let off = bin.len();
    bin.extend_from_slice(bytes);
    (off, bytes.len())
}

fn mat4_translation(tx: f32, ty: f32, tz: f32) -> [f32; 16] {
    [
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, tx, ty, tz, 1.0,
    ]
}

fn quat_from_axis_angle_xyzw(axis: [f32; 3], angle_rad: f32) -> [f32; 4] {
    let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2])
        .sqrt()
        .max(1e-6);
    let h = angle_rad * 0.5;
    let s = h.sin() / len;
    [axis[0] * s, axis[1] * s, axis[2] * s, h.cos()]
}

pub(super) fn build_articulated_limb_glb() -> Vec<u8> {
    // Submesh 0: Static studio floor quad (weights = [0,0,0,0], never deforms).
    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uv0: Vec<[f32; 2]> = Vec::new();
    let mut uv1: Vec<[f32; 2]> = Vec::new();
    let mut joints: Vec<[u16; 4]> = Vec::new();
    let mut weights: Vec<[f32; 4]> = Vec::new();
    let mut morph0_pos: Vec<[f32; 3]> = Vec::new();
    let mut morph0_norm: Vec<[f32; 3]> = Vec::new();
    let mut morph1_pos: Vec<[f32; 3]> = Vec::new();
    let mut morph1_norm: Vec<[f32; 3]> = Vec::new();
    let mut floor_indices: Vec<u32> = Vec::new();

    let floor_half = 3.2f32;
    for &(x, z, u, v) in &[
        (-floor_half, -floor_half, 0.0, 0.0),
        (floor_half, -floor_half, 4.0, 0.0),
        (floor_half, floor_half, 4.0, 4.0),
        (-floor_half, floor_half, 0.0, 4.0),
    ] {
        positions.push([x, 0.0, z]);
        normals.push([0.0, 1.0, 0.0]);
        uv0.push([u, v]);
        uv1.push([u * 0.25, v * 0.25]);
        joints.push([0, 0, 0, 0]);
        weights.push([0.0, 0.0, 0.0, 0.0]);
        morph0_pos.push([0.0; 3]);
        morph0_norm.push([0.0; 3]);
        morph1_pos.push([0.0; 3]);
        morph1_norm.push([0.0; 3]);
    }
    floor_indices.extend_from_slice(&[0, 2, 1, 0, 3, 2]);

    // Submesh 1: 3-bone articulated sculpted hero column / creature limb (y in [0.0, 2.35]).
    let mut fig_pos: Vec<[f32; 3]> = Vec::new();
    let mut fig_norm: Vec<[f32; 3]> = Vec::new();
    let mut fig_uv0: Vec<[f32; 2]> = Vec::new();
    let mut fig_uv1: Vec<[f32; 2]> = Vec::new();
    let mut fig_joints: Vec<[u16; 4]> = Vec::new();
    let mut fig_weights: Vec<[f32; 4]> = Vec::new();
    let mut fig_m0_p: Vec<[f32; 3]> = Vec::new();
    let mut fig_m0_n: Vec<[f32; 3]> = Vec::new();
    let mut fig_m1_p: Vec<[f32; 3]> = Vec::new();
    let mut fig_m1_n: Vec<[f32; 3]> = Vec::new();
    let mut fig_indices: Vec<u32> = Vec::new();

    let segs = 24usize;
    let rings = 30usize;
    let height = 2.35f32;
    for r in 0..=rings {
        let t = r as f32 / rings as f32;
        let y = t * height;
        let radius = if t > 0.92 {
            let cap_t = (t - 0.92) / 0.08;
            (0.24 * (1.0 - cap_t * cap_t).max(0.0).sqrt()).max(0.015)
        } else {
            0.34 - 0.11 * t + 0.035 * (t * std::f32::consts::TAU * 2.0).sin()
        };

        let (j_rec, w_rec) = if y <= 0.55 {
            ([0u16, 1, 0, 0], [1.0f32, 0.0, 0.0, 0.0])
        } else if y <= 1.05 {
            let f = (y - 0.55) / 0.50;
            let s = f * f * (3.0 - 2.0 * f);
            ([0, 1, 0, 0], [1.0 - s, s, 0.0, 0.0])
        } else if y <= 1.30 {
            ([1, 2, 0, 0], [1.0, 0.0, 0.0, 0.0])
        } else if y <= 1.85 {
            let f = (y - 1.30) / 0.55;
            let s = f * f * (3.0 - 2.0 * f);
            ([1, 2, 0, 0], [1.0 - s, s, 0.0, 0.0])
        } else {
            ([2, 1, 0, 0], [1.0, 0.0, 0.0, 0.0])
        };

        let bulge_bell = (-((y - 1.15) / 0.36).powi(2)).exp();
        let crest_bell = (-((y - 2.00) / 0.28).powi(2)).exp();

        for s in 0..=segs {
            let u = s as f32 / segs as f32;
            let theta = u * std::f32::consts::TAU;
            let (ct, st) = (theta.cos(), theta.sin());
            let ny = if t > 0.94 { (t - 0.94) / 0.06 } else { 0.0 };
            let nlen = (ct * ct + ny * ny + st * st).sqrt().max(1e-6);

            fig_pos.push([radius * ct, y, radius * st]);
            fig_norm.push([ct / nlen, ny / nlen, st / nlen]);
            fig_uv0.push([u * 2.0, t * 3.0]);
            fig_uv1.push([0.5 + 0.45 * ct, t]);
            fig_joints.push(j_rec);
            fig_weights.push(w_rec);

            let bulge_amp = 0.16 * bulge_bell;
            fig_m0_p.push([ct * bulge_amp, 0.02 * bulge_bell, st * bulge_amp]);
            fig_m0_n.push([
                ct * 0.25 * bulge_bell,
                0.12 * bulge_bell,
                st * 0.25 * bulge_bell,
            ]);

            let crest_amp = 0.14 * crest_bell * (0.5 + 0.5 * ct.abs());
            fig_m1_p.push([ct * crest_amp, 0.08 * crest_bell, st * crest_amp * 0.6]);
            fig_m1_n.push([
                ct * 0.18 * crest_bell,
                0.20 * crest_bell,
                st * 0.12 * crest_bell,
            ]);
        }
    }
    let stride = (segs + 1) as u32;
    for r in 0..rings as u32 {
        for s in 0..segs as u32 {
            let i0 = r * stride + s;
            let i1 = i0 + 1;
            let i2 = i0 + stride;
            let i3 = i2 + 1;
            fig_indices.extend_from_slice(&[i0, i2, i1, i1, i2, i3]);
        }
    }

    let mut bin: Vec<u8> = Vec::new();
    let mut bvs = Vec::new();
    let mut accs = Vec::new();
    let mut push_acc = |bytes: &[u8], comp_ty: u32, count: usize, ty: &str| -> usize {
        let (off, len) = append_aligned(&mut bin, bytes);
        let bv_i = bvs.len();
        bvs.push(json!({ "buffer": 0, "byteOffset": off, "byteLength": len }));
        let acc_i = accs.len();
        accs.push(json!({
            "bufferView": bv_i,
            "componentType": comp_ty,
            "count": count,
            "type": ty
        }));
        acc_i
    };

    let f_pos = push_acc(
        bytemuck::cast_slice(&positions),
        5126,
        positions.len(),
        "VEC3",
    );
    let f_nrm = push_acc(bytemuck::cast_slice(&normals), 5126, normals.len(), "VEC3");
    let f_uv0 = push_acc(bytemuck::cast_slice(&uv0), 5126, uv0.len(), "VEC2");
    let f_uv1 = push_acc(bytemuck::cast_slice(&uv1), 5126, uv1.len(), "VEC2");
    let f_jnt = push_acc(bytemuck::cast_slice(&joints), 5123, joints.len(), "VEC4");
    let f_wgt = push_acc(bytemuck::cast_slice(&weights), 5126, weights.len(), "VEC4");
    let f_m0p = push_acc(
        bytemuck::cast_slice(&morph0_pos),
        5126,
        morph0_pos.len(),
        "VEC3",
    );
    let f_m0n = push_acc(
        bytemuck::cast_slice(&morph0_norm),
        5126,
        morph0_norm.len(),
        "VEC3",
    );
    let f_m1p = push_acc(
        bytemuck::cast_slice(&morph1_pos),
        5126,
        morph1_pos.len(),
        "VEC3",
    );
    let f_m1n = push_acc(
        bytemuck::cast_slice(&morph1_norm),
        5126,
        morph1_norm.len(),
        "VEC3",
    );
    let f_idx = push_acc(
        bytemuck::cast_slice(&floor_indices),
        5125,
        floor_indices.len(),
        "SCALAR",
    );

    let s_pos = push_acc(bytemuck::cast_slice(&fig_pos), 5126, fig_pos.len(), "VEC3");
    let s_nrm = push_acc(
        bytemuck::cast_slice(&fig_norm),
        5126,
        fig_norm.len(),
        "VEC3",
    );
    let s_uv0 = push_acc(bytemuck::cast_slice(&fig_uv0), 5126, fig_uv0.len(), "VEC2");
    let s_uv1 = push_acc(bytemuck::cast_slice(&fig_uv1), 5126, fig_uv1.len(), "VEC2");
    let s_jnt = push_acc(
        bytemuck::cast_slice(&fig_joints),
        5123,
        fig_joints.len(),
        "VEC4",
    );
    let s_wgt = push_acc(
        bytemuck::cast_slice(&fig_weights),
        5126,
        fig_weights.len(),
        "VEC4",
    );
    let s_m0p = push_acc(
        bytemuck::cast_slice(&fig_m0_p),
        5126,
        fig_m0_p.len(),
        "VEC3",
    );
    let s_m0n = push_acc(
        bytemuck::cast_slice(&fig_m0_n),
        5126,
        fig_m0_n.len(),
        "VEC3",
    );
    let s_m1p = push_acc(
        bytemuck::cast_slice(&fig_m1_p),
        5126,
        fig_m1_p.len(),
        "VEC3",
    );
    let s_m1n = push_acc(
        bytemuck::cast_slice(&fig_m1_n),
        5126,
        fig_m1_n.len(),
        "VEC3",
    );
    let s_idx = push_acc(
        bytemuck::cast_slice(&fig_indices),
        5125,
        fig_indices.len(),
        "SCALAR",
    );

    let ibms = [
        mat4_translation(0.0, 0.0, 0.0),
        mat4_translation(0.0, -0.80, 0.0),
        mat4_translation(0.0, -1.55, 0.0),
    ];
    let ibm_acc = push_acc(bytemuck::cast_slice(&ibms), 5126, 3, "MAT4");

    let times = [0.0f32, 0.5, 1.0];
    let time_acc = push_acc(bytemuck::cast_slice(&times), 5126, 3, "SCALAR");

    let q_ident = [0.0f32, 0.0, 0.0, 1.0];
    let q_mid_bent = quat_from_axis_angle_xyzw([0.15, 0.32, 0.94], 0.78);
    let mid_rots = [q_ident, q_mid_bent, q_ident];
    let mid_rot_acc = push_acc(bytemuck::cast_slice(&mid_rots), 5126, 3, "VEC4");

    let q_tip_bent = quat_from_axis_angle_xyzw([-0.12, 0.20, 0.97], 0.82);
    let tip_rots = [q_ident, q_tip_bent, q_ident];
    let tip_rot_acc = push_acc(bytemuck::cast_slice(&tip_rots), 5126, 3, "VEC4");

    let tip_trans = [[0.0f32, 0.75, 0.0], [0.06, 0.79, 0.05], [0.0, 0.75, 0.0]];
    let tip_trans_acc = push_acc(bytemuck::cast_slice(&tip_trans), 5126, 3, "VEC3");

    let morph_w_keys = [0.0f32, 0.0, 1.0, 0.85, 0.0, 0.0];
    let morph_w_acc = push_acc(bytemuck::cast_slice(&morph_w_keys), 5126, 6, "SCALAR");

    while bin.len() % 4 != 0 {
        bin.push(0);
    }

    let gltf_json = json!({
        "asset": { "version": "2.0", "generator": "qualia-wp-sota-11-probe" },
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": bvs,
        "accessors": accs,
        "materials": [
            {
                "name": "StudioStoneFloor",
                "pbrMetallicRoughness": {
                    "baseColorFactor": [0.76, 0.74, 0.70, 1.0],
                    "metallicFactor": 0.0,
                    "roughnessFactor": 0.78
                }
            },
            {
                "name": "TerracottaBronzeRig",
                "pbrMetallicRoughness": {
                    "baseColorFactor": [0.78, 0.36, 0.22, 1.0],
                    "metallicFactor": 0.22,
                    "roughnessFactor": 0.36
                }
            }
        ],
        "meshes": [{
            "name": "ArticulatedHeroRig",
            "weights": [0.0, 0.0],
            "primitives": [
                {
                    "attributes": {
                        "POSITION": f_pos,
                        "NORMAL": f_nrm,
                        "TEXCOORD_0": f_uv0,
                        "TEXCOORD_1": f_uv1,
                        "JOINTS_0": f_jnt,
                        "WEIGHTS_0": f_wgt
                    },
                    "targets": [
                        { "POSITION": f_m0p, "NORMAL": f_m0n },
                        { "POSITION": f_m1p, "NORMAL": f_m1n }
                    ],
                    "indices": f_idx,
                    "material": 0
                },
                {
                    "attributes": {
                        "POSITION": s_pos,
                        "NORMAL": s_nrm,
                        "TEXCOORD_0": s_uv0,
                        "TEXCOORD_1": s_uv1,
                        "JOINTS_0": s_jnt,
                        "WEIGHTS_0": s_wgt
                    },
                    "targets": [
                        { "POSITION": s_m0p, "NORMAL": s_m0n },
                        { "POSITION": s_m1p, "NORMAL": s_m1n }
                    ],
                    "indices": s_idx,
                    "material": 1
                }
            ]
        }],
        "nodes": [
            { "name": "RootJoint", "children": [1], "translation": [0.0, 0.0, 0.0] },
            { "name": "MidJoint", "children": [2], "translation": [0.0, 0.80, 0.0] },
            { "name": "TipJoint", "translation": [0.0, 0.75, 0.0] },
            { "name": "SkinnedFigureNode", "mesh": 0, "skin": 0 }
        ],
        "scenes": [{ "nodes": [0, 3] }],
        "scene": 0,
        "skins": [{
            "name": "Hero3BoneRig",
            "skeleton": 0,
            "joints": [0, 1, 2],
            "inverseBindMatrices": ibm_acc
        }],
        "animations": [{
            "name": "FlexAndBend",
            "samplers": [
                { "input": time_acc, "output": mid_rot_acc, "interpolation": "LINEAR" },
                { "input": time_acc, "output": tip_rot_acc, "interpolation": "LINEAR" },
                { "input": time_acc, "output": tip_trans_acc, "interpolation": "LINEAR" },
                { "input": time_acc, "output": morph_w_acc, "interpolation": "LINEAR" }
            ],
            "channels": [
                { "sampler": 0, "target": { "node": 1, "path": "rotation" } },
                { "sampler": 1, "target": { "node": 2, "path": "rotation" } },
                { "sampler": 2, "target": { "node": 2, "path": "translation" } },
                { "sampler": 3, "target": { "node": 3, "path": "weights" } }
            ]
        }]
    });

    let mut json_bytes = serde_json::to_vec(&gltf_json).expect("serialize GLB JSON");
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }
    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut glb = Vec::with_capacity(total_len);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total_len as u32).to_le_bytes());
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(b"JSON");
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    glb.extend_from_slice(b"BIN\0");
    glb.extend_from_slice(&bin);
    glb
}
