use super::*;

#[test]
fn rig_admission_and_orbit_transform_preserve_native_motion() {
    use crate::container_10d::skeletal_section::*;
    use crate::render::skeletal::{Joint, Key, Motor, SkinWeight, Track};
    let mesh = crate::render::assets::Mesh {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        triangles: vec![[0, 1, 2]],
        min: [0.0; 3],
        max: [1.0, 1.0, 0.0],
    };
    let base = crate::render::compile_10d::compile_mesh_to_10d(&mesh).unwrap();
    let identity = Motor::identity();
    let joints = [Joint {
        parent: None,
        rest_local: identity,
        inverse_bind: identity,
    }];
    let ids = [crate::q_hash("urn:test:actor:root")];
    let skin = [SkinWeight {
        joints: [0; 4],
        weights: [1.0, 0.0, 0.0, 0.0],
    }; 3];
    let clips = [ClipRecord {
        id: crate::q_hash("urn:test:actor:move"),
        duration: 1.0,
        first_track: 0,
        track_count: 1,
        looping: false,
    }];
    let tracks = [Track {
        joint: 0,
        first_key: 0,
        key_count: 2,
    }];
    let keys = [
        Key {
            time: 0.0,
            local: identity,
        },
        Key {
            time: 1.0,
            local: Motor::from_translation(0.25, 0.0, 0.0),
        },
    ];
    let data = SkeletalData {
        joints: &joints,
        joint_ids: &ids,
        skin: &skin,
        clips: &clips,
        tracks: &tracks,
        keys: &keys,
    };
    let mut payload = [0; 432];
    encode_skeletal_section_into(&data, &mut payload).unwrap();
    let mut bytes = [0; 4096];
    let len = crate::container_10d::skeletal_container::attach_skeletal_section_into(
        &base, &payload, &mut bytes,
    )
    .unwrap();
    let mut scene = SceneMeshAccum::new();
    scene.append_asset_10d(&bytes[..len], [1.0; 4]);
    assert_eq!(scene.assets_loaded, 1);
    assert_eq!(scene.animation.actors.len(), 1);
    scene.normalise_to_orbit_frame().unwrap();
    let bind = scene.positions[0];
    let actor = &mut scene.animation.actors[0];
    actor.player.advance(1.0, false).unwrap();
    assert!((actor.player.positions()[0][0] - bind[0] - 0.425).abs() < 1e-5);
}

fn material_asset(id: u64, roughness: f32, offset: f32) -> Vec<u8> {
    let mesh = crate::render::assets::Mesh {
        positions: vec![
            [offset, 0.0, 0.0],
            [offset + 1.0, 0.0, 0.0],
            [offset, 1.0, 0.0],
        ],
        triangles: vec![[0, 1, 2]],
        min: [offset, 0.0, 0.0],
        max: [offset + 1.0, 1.0, 0.0],
    };
    let bytes = crate::render::compile_10d::compile_mesh_to_10d(&mesh).unwrap();
    let mut material = MaterialRecord::legacy_default();
    material.id = id;
    material.roughness = roughness;
    let ranges = [SubmeshRange {
        first_index: 0,
        index_count: 3,
        material_id: id,
        semantic_id: id,
    }];
    container_10d::attach_material_section(&bytes, &[material], &ranges, 3).unwrap()
}

#[test]
fn merged_scene_keeps_and_deduplicates_material_bindings() {
    let mut scene = SceneMeshAccum::new();
    scene.append_asset_10d(&material_asset(100, 0.34, 0.0), [0.8, 0.6, 0.3, 1.0]);
    scene.append_asset_10d(&material_asset(100, 0.34, 2.0), [0.3, 0.6, 0.8, 1.0]);
    scene.append_asset_10d(&material_asset(101, 0.86, 4.0), [0.3, 0.5, 0.2, 1.0]);

    assert_eq!(scene.assets_loaded, 3);
    assert_eq!(scene.assets_refused, 0);
    assert_eq!(scene.materials.len(), 2);
    assert_eq!(scene.material_ranges.len(), 3);
    assert_eq!(scene.material_ranges[0].first_index, 0);
    assert_eq!(scene.material_ranges[1].first_index, 3);
    assert_eq!(scene.material_ranges[2].first_index, 6);
    assert_eq!(scene.material_ranges[2].material_id, 101);
}

#[test]
fn scene_materials_remain_sorted_when_assets_arrive_in_spatial_order() {
    let mut scene = SceneMeshAccum::new();
    for (id, x) in [(301, 0.0), (101, 2.0), (201, 4.0)] {
        scene.append_asset_10d(&material_asset(id, 0.6, x), [1.0; 4]);
    }
    assert_eq!(scene.assets_refused, 0);
    assert_eq!(
        scene.materials.iter().map(|m| m.id).collect::<Vec<_>>(),
        [101, 201, 301]
    );
    container_10d::validate_material_bindings(
        &scene.materials,
        &scene.material_ranges,
        scene.indices.len() as u32,
    )
    .unwrap();
}
#[test]
fn merged_uvs_preserve_source_coordinates_and_fill_only_legacy_vertices() {
    let bytes = material_asset(100, 0.34, 0.0);
    let uv = [[0.1, 0.2], [0.7, 0.2], [0.1, 0.9]];
    let textured = container_10d::attach_texture_coordinate_section(&bytes, &uv).unwrap();
    let mut scene = SceneMeshAccum::new();
    scene.append_asset_10d(&textured, [1.0; 4]);
    scene.append_asset_10d(&material_asset(101, 0.86, 2.0), [1.0; 4]);
    assert_eq!(scene.uv0, [uv.as_slice(), &[[0.0; 2]; 3]].concat());
    assert_eq!(scene.uv0.len(), scene.positions.len());
    scene.normalise_to_orbit_frame().unwrap();
    assert_eq!(&scene.uv0[..3], &uv);
}
#[test]
fn authored_normal_survives_merge_and_uniform_orbit_normalisation() {
    let bytes = material_asset(100, 0.34, 0.0);
    let mesh = crate::render::compile_10d::decode_10d_mesh(&bytes).unwrap();
    let bytes =
        crate::render::compile_10d::compile_mesh_to_10d_with_normals(&mesh, &[[0.6, 0.8, 0.0]; 3])
            .unwrap();
    let mut scene = SceneMeshAccum::new();
    scene.append_asset_10d(&bytes, [1.0; 4]);
    assert_eq!(scene.assets_loaded, 1);
    let original = scene.normals.clone();
    scene.normalise_to_orbit_frame().unwrap();
    assert_eq!(scene.normals, original);
    for normal in original {
        assert!((normal[0] - 0.6).abs() < 0.0001);
        assert!((normal[1] - 0.8).abs() < 0.0001);
    }
}

#[test]
fn authored_tangents_survive_merge_and_orbit_normalisation() {
    let base = material_asset(100, 0.34, 0.0);
    let mesh = crate::render::compile_10d::decode_10d_mesh(&base).unwrap();
    let bytes = crate::render::compile_10d::compile_mesh_to_10d_with_frames(
        &mesh,
        Some(&[[0., 0., 1.]; 3]),
        Some(&[[0., 1., 0., -1.]; 3]),
    )
    .unwrap();
    let mut scene = SceneMeshAccum::new();
    scene.append_asset_10d(&bytes, [1.; 4]);
    scene.append_asset_10d(&base, [1.; 4]);
    assert_eq!(scene.assets_loaded, 2);
    assert_eq!(scene.tangents.len(), scene.positions.len());
    let before = scene.tangents.clone();
    scene.normalise_to_orbit_frame().unwrap();
    assert_eq!(scene.tangents, before);
    for t in &scene.tangents[..3] {
        assert!(t[1] > 0.9999);
        assert_eq!(t[3], -1.);
    }
}
#[test]
fn nonuniform_body_fit_reframes_tangents_with_normals() {
    let mut scene = SceneMeshAccum::new();
    scene.append_asset_10d(&material_asset(100, 0.34, 0.), [1.; 4]);
    let fit = AnatomyBodyFit {
        arm_span_scale_x: 1.7,
        chest_radial: 1.3,
        identity: false,
        ..Default::default()
    };
    scene.apply_body_fit(&fit).unwrap();
    for (n, t) in scene.normals.iter().zip(&scene.tangents) {
        assert!((n[0] * t[0] + n[1] * t[1] + n[2] * t[2]).abs() < 1e-5);
        assert_eq!(t[3].abs(), 1.);
    }
}

#[test]
fn skl2_skeletal_section_v2_is_admitted_without_refusal() {
    use crate::render::skeletal::fauna_rig::{FaunaBiomechanicalArchetype, FaunaSkeletalRig10d};
    let base = material_asset(101, 0.42, 0.0);
    let rig = FaunaSkeletalRig10d::new(FaunaBiomechanicalArchetype::DasyuridPredator);
    let skl2_bytes = rig.to_skl2_payload().to_bytes_v2().expect("encode skl2 v2");
    let mut container = vec![0u8; base.len() + skl2_bytes.len() + 512];
    let len = crate::container_10d::skeletal_container::attach_skeletal_section_into(
        &base,
        &skl2_bytes,
        &mut container,
    )
    .expect("attach skl2 section");
    let mut scene = SceneMeshAccum::new();
    scene.append_asset_10d(&container[..len], [1.0; 4]);
    assert_eq!(scene.assets_loaded, 1);
    assert_eq!(scene.assets_refused, 0);
    assert_eq!(scene.total_triangles, 1);
}

#[test]
fn translucent_layer_promotes_material_to_blend_while_keeping_organs_opaque() {
    use crate::container_10d::OpacityMode;
    let mut scene = SceneMeshAccum::new();
    // Both skin and heart share material ID 100 in their source containers,
    // but skin is requested at 25% opacity while heart stays 100% opaque.
    scene.append_asset_10d(&material_asset(100, 0.55, 0.0), [0.85, 0.22, 0.25, 1.0]);
    scene.append_asset_10d(&material_asset(100, 0.55, 0.1), [0.92, 0.78, 0.68, 0.25]);

    assert_eq!(scene.assets_loaded, 2);
    assert_eq!(scene.assets_refused, 0);
    assert_eq!(scene.materials.len(), 2);
    assert_eq!(scene.material_ranges.len(), 2);

    let organ_mat = scene
        .materials
        .iter()
        .find(|m| m.id == scene.material_ranges[0].material_id)
        .expect("organ material");
    let skin_mat = scene
        .materials
        .iter()
        .find(|m| m.id == scene.material_ranges[1].material_id)
        .expect("skin material");

    assert_eq!(organ_mat.opacity_mode, OpacityMode::Opaque);
    assert_eq!(skin_mat.opacity_mode, OpacityMode::Blend);
    assert!((scene.colors[0][3] - 1.0).abs() < 1e-6);
    assert!((scene.colors[3][3] - 0.25).abs() < 1e-6);
}

#[test]
fn skl2_live_evaluation_wires_all_regimes_and_admits_2048_joints() {
    use crate::container_10d::skeletal_section::{
        KinematicSolverRegime, SkeletalSectionPayload, Skl2JointDescriptorV2,
        SwingTwistConeLimits, SKL2_NONE_INDEX,
    };
    let limits = SwingTwistConeLimits::default();
    let regimes = [
        KinematicSolverRegime::ArticulatedRigidBodyDca,
        KinematicSolverRegime::CosseratRodContinuum,
        KinematicSolverRegime::ExoskeletalCuticleShell,
        KinematicSolverRegime::HydrostaticMuscularContinuum,
    ];
    let mut joints = Vec::new();
    for (i, regime) in regimes.iter().enumerate() {
        let parent = if i == 0 { SKL2_NONE_INDEX } else { (i - 1) as u16 };
        joints.push(Skl2JointDescriptorV2::new(
            (i + 1) as u64, parent, limits, *regime,
            240.0, 0.30, 0.35, 1.2, 0, 1, 220,
        ));
    }
    let payload = SkeletalSectionPayload::new(joints);
    let eval = evaluate_skl2_rig_palette(&payload, 1.0 / 60.0).expect("evaluate skl2");
    assert_eq!(eval.motors.len(), 4);
    assert_eq!(eval.gpu_motors.len(), 4);
    assert_eq!(eval.risk_summary.joint_count, 4);
    assert!(eval.risk_summary.stability.eigenfrequency_rad_s > 0.0);
    for m in &eval.motors {
        assert!(crate::render::skeletal::valid_motor(m));
    }

    // Admit 8 rigs × 256 SKL2 joints = 2,048 joints total (far above legacy 128-joint UBO cap).
    let base = material_asset(102, 0.5, 0.0);
    let big_joints: Vec<Skl2JointDescriptorV2> = (0..256u16)
        .map(|i| {
            let parent = if i == 0 { SKL2_NONE_INDEX } else { i - 1 };
            Skl2JointDescriptorV2::new(
                (i as u64) + 100, parent, limits,
                KinematicSolverRegime::ArticulatedRigidBodyDca,
                220.0, 0.28, 0.1, 0.5, 0, 1, 200,
            )
        })
        .collect();
    let big_skl2 = SkeletalSectionPayload::new(big_joints).to_bytes_v2().unwrap();
    let mut container = vec![0u8; base.len() + big_skl2.len() + 512];
    let len = crate::container_10d::skeletal_container::attach_skeletal_section_into(
        &base, &big_skl2, &mut container,
    )
    .unwrap();
    let mut scene = SceneMeshAccum::new();
    for _ in 0..8 {
        scene.append_asset_10d(&container[..len], [1.0; 4]);
    }
    assert_eq!(scene.assets_loaded, 8);
    assert_eq!(scene.assets_refused, 0);
    assert_eq!(scene.animation.gpu_palette_joints_used, 2_048);
    assert_eq!(scene.animation.skl2_actors.len(), 8);
    assert_eq!(scene.skin_morph.len(), scene.positions.len());
    assert!(scene.skin_morph.last().unwrap().joints[0] >= 1_792);
}
