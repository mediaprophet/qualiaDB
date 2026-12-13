//! Mechanical Verification of `QualiaPortal` Upgraded Online WESL/.emf Shaders,
//! Mobile WebGL2 `GLSL ES 3.00` Lowering, and `lush-woodland-water.hmc` `Q42EMF64` v4 Admission.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::path::PathBuf;

use qualia_core_db::bundle::BundleReader;
use qualia_core_db::render::portal_water_state::PortalWaterState;
use qualia_core_db::shaders::viewport;

#[test]
fn portal_viewport_shaders_carry_online_emf_prospect_d_cie_xyz_and_compile_to_webgl2_es300() {
    // 1. Confirm QualiaPortal's viewport shaders reflect the upgraded online Etalon shaders:
    assert!(
        viewport::MESH_WGSL.contains("prospect_tau4"),
        "MESH_WGSL must carry branchless 4-lane .emf PROSPECT-D foliar Beer-Lambert transmittance"
    );
    assert!(
        viewport::WATER_WGSL.contains("1.3247") || viewport::WATER_WGSL.contains("lambda"),
        "WATER_WGSL must carry 4-lane .emf Quan-Fry dispersion & Brewster Stokes wave-optics"
    );
    assert!(
        viewport::SKY_WGSL.contains("emf_planck4")
            && viewport::SKY_WGSL.contains("wyman_cie1931_xyz"),
        "SKY_WGSL must carry single-pass .emf Planck/Rayleigh/Mie/Chappuis + Wyman CIE 1931 XYZ wave-optics"
    );
    assert!(
        viewport::TEMPORAL_RESOLVE_WGSL.contains("linear_srgb_to_cie_xyz_tr")
            && viewport::TEMPORAL_RESOLVE_WGSL.contains("scene_is_cie_xyz"),
        "TEMPORAL_RESOLVE_WGSL must accumulate strictly in linear CIE 1931 XYZ"
    );
    assert!(
        viewport::OUTPUT_WGSL.contains("tonemap_agx_ot"),
        "OUTPUT_WGSL must carry AgX / wide-gamut display transform"
    );
    assert_eq!(
        viewport::BLOOM_WGSL
            .matches("scene_linear * exposure * white_balance_gains")
            .count(),
        1,
        "exposure and white balance belong to one shared output transform"
    );

    // 2. Verify every upgraded QualiaPortal shader compiles cleanly through prism WGSL AND
    //    etalon_render::prism_webgl2 (`#version 300 es` mobile WebGL2 with override lowering).
    let passes: &[(&str, &str, &str, prism::ShaderStage)] = &[
        ("MESH_WGSL(vs)", viewport::MESH_WGSL, "vertex_main", prism::ShaderStage::Vertex),
        ("MESH_WGSL(fs)", viewport::MESH_WGSL, "fragment_main", prism::ShaderStage::Fragment),
        ("WATER_WGSL(vs)", viewport::WATER_WGSL, "vertex_main", prism::ShaderStage::Vertex),
        ("WATER_WGSL(fs)", viewport::WATER_WGSL, "fragment_main", prism::ShaderStage::Fragment),
        ("SKY_WGSL(vs)", viewport::SKY_WGSL, "vertex_main", prism::ShaderStage::Vertex),
        ("SKY_WGSL(fs)", viewport::SKY_WGSL, "fragment_main", prism::ShaderStage::Fragment),
        (
            "TEMPORAL_RESOLVE_WGSL(fs)",
            viewport::TEMPORAL_RESOLVE_WGSL,
            "temporal_fs",
            prism::ShaderStage::Fragment,
        ),
        (
            "OUTPUT_WGSL(fs)",
            viewport::OUTPUT_WGSL,
            "output_fs",
            prism::ShaderStage::Fragment,
        ),
        (
            "EMF_VOLUMETRIC_WGSL(fs)",
            viewport::EMF_VOLUMETRIC_WGSL,
            "fragment_main",
            prism::ShaderStage::Fragment,
        ),
    ];

    for &(label, wgsl, ep, stage) in passes {
        let glsl = etalon_render::prism_webgl2::compile_wgsl_to_glsl_es300(wgsl, ep, stage)
            .unwrap_or_else(|e| panic!("{label} ({ep}) failed WebGL2 GLSL ES 3.00 lowering: {e:?}"));
        assert!(
            glsl.source.contains("#version 300 es"),
            "{label} missing #version 300 es header"
        );
    }
}

#[test]
fn cotter_bend_river_hmc_water_optics_emf_v4_admits_into_portal_water_state_and_rejects_tampering() {
    let candidates = [
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../eco-intent/cotter-bend-river/dist/variants/lush-woodland-water.hmc"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../intenteco/cotter-bend-river/dist/variants/lush-woodland-water.hmc"),
    ];
    let Some(hmc_path) = candidates.into_iter().find(|p| p.exists()) else {
        return;
    };
    let raw = std::fs::read(&hmc_path).expect("read lush-woodland-water.hmc");
    let bundle = BundleReader::parse(&raw).expect("valid QBDL .hmc");
    let emf = bundle
        .get("fields/water-optics.emf")
        .expect("fields/water-optics.emf present");

    let mut state = PortalWaterState::default();
    state.set_profile("eucalyptus_blackwater").expect("profile");
    let receipt = state
        .admit_emf_optics_envelope(emf)
        .expect("valid Q42EMF64 v4 water-optics.emf admits cleanly");
    assert_eq!(receipt.entry_count, 32);
    assert_eq!(receipt.total_records, 32 * 512);
    assert!((receipt.epsilon_relative - 78.4).abs() < 0.05);
    assert!((receipt.conductivity_s_per_m - 0.018).abs() < 1.0e-4);
    assert!(receipt.derived_temp_c > 20.0 && receipt.derived_temp_c < 30.0);

    let (_, env, _) = state.resolved_uniforms();
    assert!((env.thermo_env[0] - receipt.derived_temp_c).abs() < 1.0e-5);
    assert!((env.thermo_env[1] - receipt.derived_salinity_psu).abs() < 1.0e-5);

    // Corrupt a payload byte inside brick 1 and verify BLAKE3 fail-closed rejection:
    let mut tampered = emf.to_vec();
    let last = tampered.len() - 16;
    tampered[last] ^= 0xFF;
    // Also test corrupting brick 1 at offset 6600:
    tampered[6600] ^= 0xFF;
    assert!(state.admit_emf_optics_envelope(&tampered).is_err());
}
