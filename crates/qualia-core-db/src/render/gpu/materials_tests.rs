use super::*;

#[test]
fn uniform_abi_is_aligned_and_maps_core_material_factors() {
    assert_eq!(std::mem::size_of::<MaterialUniform>(), 512);
    assert_eq!(std::mem::align_of::<MaterialUniform>(), 256);
    let source = MaterialRecord {
        shading_model: ShadingModel::Stylized,
        base_color: [0.2, 0.4, 0.6, 0.8],
        metallic: 0.25,
        roughness: 0.75,
        multiply_vertex_color: false,
        ..MaterialRecord::legacy_default()
    };
    let uniform = MaterialUniform::from(&source);
    assert_eq!(uniform.base_color, source.base_color);
    assert_eq!(uniform.factors[..2], [0.25, 0.75]);
    assert_eq!(uniform.flags[..2], [1, 0]);
    assert_eq!(uniform.flags[2], 0);
    assert_eq!(uniform.flags[3], u32::from(source.receives_shadow));
    assert!(uniform._alignment.iter().all(|word| *word == 0));
}

#[test]
fn foliage_wind_flag_reaches_the_vertex_material_uniform() {
    let material = MaterialRecord {
        wind_animated: true,
        double_sided: true,
        ..MaterialRecord::legacy_default()
    };
    let uniform = MaterialUniform::from(&material);
    assert_eq!(uniform.flags[2] & 1, 1);
    assert_eq!((uniform.flags[2] >> 1) & 1, 1);
}

#[test]
fn sampler_uniform_preserves_nearest_minification_with_linear_magnification() {
    let mut material = MaterialRecord::legacy_default();
    material.texture_samplers[0].min_filter =
        crate::container_10d::TextureMinFilter::NearestMipmapNearest;
    let uniform = MaterialUniform::from(&material);
    assert_eq!(uniform.coverage[1] & 1, 1);
    assert_eq!(uniform.coverage[3] & 1, 0);
    assert_eq!(uniform.sampler_modes[0] & 0x7f, 2 | (2 << 3) | (2 << 5));

    material.texture_samplers[0].mag_filter = crate::container_10d::TextureFilterMode::Nearest;
    let uniform = MaterialUniform::from(&material);
    assert_eq!(uniform.coverage[1] & 1, 1);
    assert_eq!(uniform.coverage[3] & 1, 1);
}

#[test]
fn adjacent_equal_material_ranges_merge_into_one_draw() {
    let materials = [
        MaterialRecord {
            id: 11,
            ..MaterialRecord::legacy_default()
        },
        MaterialRecord {
            id: 22,
            ..MaterialRecord::legacy_default()
        },
    ];
    let ranges = [
        SubmeshRange {
            first_index: 0,
            index_count: 3,
            material_id: 11,
            semantic_id: 1,
        },
        SubmeshRange {
            first_index: 3,
            index_count: 6,
            material_id: 11,
            semantic_id: 2,
        },
        SubmeshRange {
            first_index: 9,
            index_count: 3,
            material_id: 22,
            semantic_id: 3,
        },
    ];
    let positions = [[0.0, 0.0, 0.0]; 4];
    let indices = [0, 1, 2, 0, 2, 3, 0, 1, 2, 0, 2, 3];
    let draws = build_material_draws(&materials, &ranges, &positions, &indices).unwrap();
    assert_eq!(draws.len(), 2);
    assert_eq!((draws[0].first_index, draws[0].index_count), (0, 9));
    assert_eq!(draws[0].material_offset, 0);
    assert_eq!(draws[0].bounds_min, [0.0; 3]);
    assert_eq!(draws[0].bounds_max, [0.0; 3]);
    assert_eq!((draws[1].first_index, draws[1].index_count), (9, 3));
    assert_eq!(draws[1].material_offset, 512);
}

#[test]
fn animated_positions_refresh_bounds_for_every_draw_class() {
    let mut opaque = MaterialRecord::legacy_default();
    opaque.id = 1;
    let mut blend = MaterialRecord::legacy_default();
    blend.id = 2;
    blend.opacity_mode = OpacityMode::Blend;
    let ranges = [
        SubmeshRange {
            first_index: 0,
            index_count: 3,
            material_id: 1,
            semantic_id: 0,
        },
        SubmeshRange {
            first_index: 3,
            index_count: 3,
            material_id: 2,
            semantic_id: 0,
        },
    ];
    let indices = [0, 1, 2, 3, 4, 5];
    let mut positions = [
        [-1.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0],
        [-1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [1.0, 1.0, 0.0],
    ];
    let mut draws = build_material_draws(&[opaque, blend], &ranges, &positions, &indices)
        .expect("valid submesh bounds");
    positions[0][0] = 4.0;
    positions[1][0] = 5.0;
    positions[2][0] = 6.0;
    positions[3][1] = 7.0;
    update_draw_bounds(&mut draws, &positions, &indices);

    assert_eq!(draws[0].bounds_min, [4.0, 0.0, 0.0]);
    assert_eq!(draws[0].bounds_max, [6.0, 0.0, 0.0]);
    assert_eq!(draws[1].bounds_min, [-1.0, 1.0, 0.0]);
    assert_eq!(draws[1].bounds_max, [1.0, 7.0, 0.0]);
}

#[test]
fn uv_transform_uniform_packs_offset_scale_and_rotation_without_heap() {
    let mut material = MaterialRecord::legacy_default();
    material.texture_transforms[0] = crate::container_10d::TextureTransform {
        offset: [0.25, -0.5],
        scale: [2.0, 0.5],
        rotation: std::f32::consts::FRAC_PI_2,
        tex_coord: 0,
    };
    let uniform = MaterialUniform::from(&material);
    assert_eq!(uniform.uv_transform[0], [0.25, -0.5, 2.0, 0.5]);
    assert!(uniform.uv_transform[1][0].abs() < 1e-6);
    assert!((uniform.uv_transform[1][1] - 1.0).abs() < 1e-6);
    assert_eq!(
        uniform.uv_transform[2..],
        [
            [0.0, 0.0, 1.0, 1.0],
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 1.0],
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 1.0],
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 1.0],
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 1.0],
            [1.0, 0.0, 0.0, 0.0],
        ]
    );
}

#[test]
fn mat5_optical_fields_pack_into_512_byte_material_uniform() {
    assert_eq!(std::mem::size_of::<MaterialUniform>(), 512);
    assert_eq!(std::mem::align_of::<MaterialUniform>(), 256);
    let material = MaterialRecord {
        clearcoat_weight: 0.85,
        clearcoat_roughness: 0.06,
        clearcoat_ior: 1.55,
        subsurface_weight: 0.7,
        subsurface_radius_rgb: [1.1, 0.35, 0.12],
        subsurface_anisotropy: 0.4,
        sheen_color: [0.3, 0.4, 0.9],
        sheen_roughness: 0.35,
        anisotropy_strength: 0.8,
        anisotropy_rotation: std::f32::consts::FRAC_PI_2,
        transmission_weight: 0.9,
        ior: 1.52,
        attenuation_color: [0.15, 0.85, 0.45],
        attenuation_distance: 0.8,
        thin_walled: true,
        thin_film_nm: 380.0,
        height_scale: 0.05,
        detail_scale_m: 0.2,
        detail_normal_strength: 0.6,
        detail_roughness_strength: 0.25,
        normal_alpha_height: true,
        ..MaterialRecord::legacy_default()
    };
    let u = MaterialUniform::from(&material);
    assert_eq!(u.coat_params, [0.85, 0.06, 1.55, 3.0]);
    assert_eq!(u.subsurface_params, [1.1, 0.35, 0.12, 0.7]);
    assert_eq!(u.sheen_params, [0.3, 0.4, 0.9, 0.35]);
    assert!((u.anisotropy_params[0] - 0.8).abs() < 1e-6);
    assert!(u.anisotropy_params[1].abs() < 1e-6);
    assert!((u.anisotropy_params[2] - 1.0).abs() < 1e-6);
    assert!((u.anisotropy_params[3] - 0.4).abs() < 1e-6);
    assert_eq!(u.transmission_params, [0.9, 1.52, 0.8, 0.05]);
    assert_eq!(u.attenuation_color_film, [0.15, 0.85, 0.45, 380.0]);
    assert_eq!(u.detail_params, [0.2, 0.6, 0.25, 1.0]);
    assert!(u._alignment.iter().all(|w| *w == 0));
}
