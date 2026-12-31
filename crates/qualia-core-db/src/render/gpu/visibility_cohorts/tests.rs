// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

use vibe::spatial_styling::{
    ColorimetricContract, DisplayTransform, OpenPbrSlabStack, RgbLinear, WorkingColorSpace,
    MAX_PEAK_NITS,
};

use crate::render::gpu::{CohortDescriptor, COHORT_FLAG_WIND_COUPLED};

use super::wgsl_abi::validate_wgsl_source;
use super::{
    bin_visibility_tile, match_cohort_descriptors, parse_locked_colorimetric_contract,
    validate_visibility_bin_wgsl, CohortDispatchBatch, CohortMaterialBinding,
    GeometryPsoRegistry, VertexFormatId, VisibilityBinConfig, VisibilityCohortError,
    VisibilityPayload, EMPTY_MATERIAL_ID, MAX_PACKED_INSTANCE_ID, MAX_PACKED_MATERIAL_ID,
    MAX_PACKED_PRIMITIVE_ID, VISIBILITY_BIN_WGSL,
};

#[test]
fn visibility_payload_abi_and_pack_roundtrip() {
    let p = VisibilityPayload::new(42_001, 1_234_567, 777);
    assert_eq!(
        *bytemuck::from_bytes::<VisibilityPayload>(bytemuck::bytes_of(&p)),
        p
    );
    assert_eq!(VisibilityPayload::unpack_u64(p.pack_u64().unwrap()), p);
    assert!(VisibilityPayload::EMPTY.is_empty());
    assert!(matches!(
        VisibilityPayload::EMPTY.pack_u64(),
        Err(VisibilityCohortError::PackOverflow {
            field: "material_id",
            value: EMPTY_MATERIAL_ID,
            max: MAX_PACKED_MATERIAL_ID,
        })
    ));
    assert!(matches!(
        VisibilityPayload::new(MAX_PACKED_INSTANCE_ID + 1, 0, 0).pack_u64(),
        Err(VisibilityCohortError::PackOverflow {
            field: "instance_id",
            ..
        })
    ));
    assert!(matches!(
        VisibilityPayload::new(0, MAX_PACKED_PRIMITIVE_ID + 1, 0).pack_u64(),
        Err(VisibilityCohortError::PackOverflow {
            field: "primitive_id",
            ..
        })
    ));
    assert!(matches!(
        VisibilityPayload::new(0, 0, MAX_PACKED_MATERIAL_ID + 1).pack_u64(),
        Err(VisibilityCohortError::PackOverflow {
            field: "material_id",
            ..
        })
    ));
}

#[test]
fn geometry_pso_registry_is_o_vertex_formats() {
    let mut reg = GeometryPsoRegistry::new();
    let formats = [VertexFormatId(1), VertexFormatId(2), VertexFormatId(3)];
    for material_id in 0..1_000u32 {
        let fmt = formats[(material_id as usize) % 3];
        let h = reg.register_draw(fmt, material_id).unwrap();
        assert_eq!(reg.handle_for(fmt), Some(h));
    }
    assert_eq!(
        (
            reg.unique_pso_count(),
            reg.distinct_material_count(),
            reg.total_draw_count()
        ),
        (3, 1_000, 1_000)
    );
    assert_eq!(
        reg.register_draw(formats[0], EMPTY_MATERIAL_ID),
        Err(VisibilityCohortError::EmptyMaterialDraw)
    );
}

#[test]
fn bin_visibility_tile_groups_and_rejects_invalid() {
    let cfg = VisibilityBinConfig {
        tile_width: 4,
        tile_height: 4,
        max_material_id: 100,
        max_pixels_per_tile: 64,
        threads_per_workgroup: 2,
    };
    let pixels = vec![
        VisibilityPayload::new(1, 10, 7),
        VisibilityPayload::EMPTY,
        VisibilityPayload::new(2, 11, 3),
        VisibilityPayload::new(3, 12, 7),
        VisibilityPayload::new(4, 13, 7),
    ];
    let res = bin_visibility_tile(2, 5, &pixels, &cfg).unwrap();
    assert_eq!((res.active_pixel_count, res.skipped_empty_pixels), (4, 1));
    assert_eq!(
        res.batches,
        vec![
            CohortDispatchBatch {
                material_id: 3,
                pixel_count: 1,
                workgroups_x: 1,
                pixel_offset: 0,
            },
            CohortDispatchBatch {
                material_id: 7,
                pixel_count: 3,
                workgroups_x: 2,
                pixel_offset: 1,
            },
        ]
    );
    assert!(matches!(
        bin_visibility_tile(0, 0, &[VisibilityPayload::new(0, 0, 101)], &cfg),
        Err(VisibilityCohortError::InvalidMaterialId {
            material_id: 101,
            max_material_id: 100,
        })
    ));
    assert!(matches!(
        bin_visibility_tile(0, 0, &vec![VisibilityPayload::EMPTY; 17], &cfg),
        Err(VisibilityCohortError::TilePixelOverflow {
            actual: 17,
            max: 16,
        })
    ));
    let mut zero_wg = cfg;
    zero_wg.threads_per_workgroup = 0;
    assert!(matches!(
        bin_visibility_tile(0, 0, &pixels, &zero_wg),
        Err(VisibilityCohortError::InvalidConfig { .. })
    ));
}

#[test]
fn visibility_bin_wgsl_validates_abi_and_rejects_bad_cohorts_or_structs() {
    validate_visibility_bin_wgsl().unwrap();
    assert!(matches!(
        validate_wgsl_source("@compute @workgroup_size(1) fn noop() {}"),
        Err(VisibilityCohortError::MissingShaderStruct { .. })
    ));
    let bad_offset = "struct VisibilityPixel { instance_id: u32, primitive_id: u32, @align(16) material_id: u32 } struct CohortDispatchBatch { material_id: u32, pixel_count: u32, workgroups_x: u32, pixel_offset: u32 } struct VisibilityBinParams { image_width: u32, image_height: u32, max_materials: u32, threads_per_workgroup: u32 } @compute @workgroup_size(1) fn noop() {}";
    assert!(matches!(
        validate_wgsl_source(bad_offset),
        Err(VisibilityCohortError::LayoutMismatch {
            struct_name: "VisibilityPixel",
            ..
        })
    ));
    #[cfg(not(target_arch = "wasm32"))]
    {
        let module = prism::front::wgsl::parse_str(VISIBILITY_BIN_WGSL).unwrap();
        let info = prism::valid::Validator::new(
            prism::valid::ValidationFlags::all(),
            prism::valid::Capabilities::default(),
        )
        .validate(&module)
        .unwrap();
        assert!(
            !prism::back::spv::write_vec(&module, &info, &prism::back::spv::Options::default(), None)
                .unwrap()
                .is_empty()
        );
    }

    let batch = CohortDispatchBatch {
        material_id: 7,
        pixel_count: 3,
        workgroups_x: 1,
        pixel_offset: 0,
    };
    let c1 = CohortDescriptor::from_circular_cantilever(
        0,
        16,
        0.005,
        7,
        1.0e9,
        0.1,
        COHORT_FLAG_WIND_COUPLED,
    );
    let c_empty = CohortDescriptor::from_circular_cantilever(
        0,
        16,
        0.005,
        EMPTY_MATERIAL_ID,
        1.0e9,
        0.1,
        COHORT_FLAG_WIND_COUPLED,
    );
    assert_eq!(
        match_cohort_descriptors(&[batch], &[c1]).unwrap()[0].1.matter_id,
        7
    );
    assert!(matches!(
        match_cohort_descriptors(&[batch], &[]),
        Err(VisibilityCohortError::MissingCohortDescriptor { material_id: 7 })
    ));
    assert!(matches!(
        match_cohort_descriptors(&[batch], &[c1, c1]),
        Err(VisibilityCohortError::DuplicateCohortMaterial { material_id: 7 })
    ));
    assert!(matches!(
        match_cohort_descriptors(&[], &[c_empty]),
        Err(VisibilityCohortError::InvalidCohortDescriptor {
            material_id: EMPTY_MATERIAL_ID,
        })
    ));
}

#[test]
fn cohort_material_binding_enforces_colorimetric_and_openpbr_invariants() {
    let root = ColorimetricContract {
        working_space: WorkingColorSpace::ACEScg,
        display_transform: DisplayTransform::AgX,
        peak_nits: 1000.0,
    };
    assert!(matches!(
        CohortMaterialBinding::new(ColorimetricContract {
            peak_nits: MAX_PEAK_NITS + 1.0,
            ..root
        }),
        Err(VisibilityCohortError::ColorimetricContractViolation { .. })
    ));
    assert!(matches!(
        parse_locked_colorimetric_contract(&root, "room:rogue", "sRGB", "AgX", 800.0),
        Err(VisibilityCohortError::ColorimetricContractViolation { .. })
    ));
    assert!(matches!(
        parse_locked_colorimetric_contract(&root, "room:rogue", "ACEScg", "Reinhard", 800.0),
        Err(VisibilityCohortError::ColorimetricContractViolation { .. })
    ));
    let sub_contract =
        parse_locked_colorimetric_contract(&root, "room:gallery", "ACEScg", "AgX", 600.0).unwrap();

    let mut binding = CohortMaterialBinding::new(root).unwrap();
    let stone = OpenPbrSlabStack::matte_stone();
    let entry = binding
        .register_material(7, "room:gallery", Some(sub_contract), stone)
        .unwrap();
    assert_eq!(entry.colorimetric.peak_nits, 600.0);
    assert!(entry.energy_report.max_directional_albedo <= 1.0 + 1e-5);
    assert_eq!(binding.len(), 1);

    assert!(matches!(
        binding.register_material(EMPTY_MATERIAL_ID, "empty", None, stone),
        Err(VisibilityCohortError::EmptyMaterialDraw)
    ));
    assert!(matches!(
        binding.register_material(MAX_PACKED_MATERIAL_ID + 1, "oob", None, stone),
        Err(VisibilityCohortError::InvalidMaterialId { .. })
    ));
    assert!(matches!(
        binding.register_material(7, "dup", None, stone),
        Err(VisibilityCohortError::DuplicateCohortMaterial { material_id: 7 })
    ));
    assert!(matches!(
        binding.register_material(8, "   ", None, stone),
        Err(VisibilityCohortError::InvalidConfig { .. })
    ));

    let rogue_nits = ColorimetricContract::new(1500.0).unwrap();
    assert!(matches!(
        binding.register_material(9, "rogue:hdr", Some(rogue_nits), stone),
        Err(VisibilityCohortError::ColorimetricContractViolation {
            material_id: Some(9),
            ..
        })
    ));

    let mut energy_bad = stone;
    energy_bad.diffuse.weight = 1.0;
    energy_bad.diffuse.color = RgbLinear::WHITE;
    energy_bad.conductor.weight = 1.0;
    energy_bad.conductor.f0 = RgbLinear::WHITE;
    assert!(matches!(
        binding.register_material(10, "rogue:energy", None, energy_bad),
        Err(VisibilityCohortError::OpenPbrValidation {
            material_id: 10,
            ..
        })
    ));

    let batch = CohortDispatchBatch {
        material_id: 7,
        pixel_count: 3,
        workgroups_x: 1,
        pixel_offset: 0,
    };
    let c7 = CohortDescriptor::from_circular_cantilever(
        0,
        16,
        0.005,
        7,
        1.0e9,
        0.1,
        COHORT_FLAG_WIND_COUPLED,
    );
    let cohorts = [c7];
    let bound = binding.bind_batches(&[batch], &cohorts).unwrap();
    assert_eq!(bound.len(), 1);
    assert_eq!(bound[0].material.material_id, 7);
    assert_eq!(bound[0].descriptor.matter_id, 7);

    let unbound_batch = CohortDispatchBatch {
        material_id: 42,
        pixel_count: 1,
        workgroups_x: 1,
        pixel_offset: 0,
    };
    let c42 = CohortDescriptor::from_circular_cantilever(
        16,
        8,
        0.005,
        42,
        1.0e9,
        0.1,
        COHORT_FLAG_WIND_COUPLED,
    );
    assert!(matches!(
        binding.bind_batches(&[unbound_batch], &[c42]),
        Err(VisibilityCohortError::MissingMaterialBinding { material_id: 42 })
    ));
}
