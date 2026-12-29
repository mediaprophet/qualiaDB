// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Unit tests for `render_fx_sdk` descriptors, emissive/scope policy, and
//! backend-agnostic portable cartridge linting.

use crate::effects::TargetProfileMask;
use crate::render_fx_sdk::*;

#[test]
fn descriptors_cover_all_namespaces_iris_and_tri_target_mask() {
    assert!(VIBE_RENDER_FX_TARGETS.supports(TargetProfileMask::NATIVE_DESKTOP));
    assert!(VIBE_RENDER_FX_TARGETS.supports(TargetProfileMask::GPU_COMPUTE));
    assert!(VIBE_RENDER_FX_TARGETS.supports(TargetProfileMask::WEBGPU_WASM));
    assert!(VIBE_RENDER_FX_TARGETS.supports(TargetProfileMask::WEBGL2_WASM));

    assert_eq!(VIBE_RENDER_FX_NAMESPACES.len(), 5);
    assert_eq!(RENDER_FUNCS.len(), 2);
    assert_eq!(FX_FUNCS.len(), 5);
    assert_eq!(LOOK_FUNCS.len(), 8);
    assert_eq!(MATERIAL_FUNCS.len(), 3);
    assert_eq!(SURFACE_FX_FUNCS.len(), 1);

    let mut total = 0usize;
    for (idx, ns) in VIBE_RENDER_FX_NAMESPACES.iter().enumerate() {
        assert_eq!(ns.sub_id as usize, idx);
        for func in ns.functions {
            assert!(func.canonical_iri.is_valid());
            assert!(func.canonical_iri.iri.starts_with("https://ns.webizen.org/vibe/"));
            assert_eq!(func.stable_id.sub_namespace_id, ns.sub_id);
            total += 1;
        }
    }
    assert_eq!(total, 19);

    assert_eq!(MAT_EMISSIVE_QUDT_BOUNDS.len(), 4);
    assert_eq!(MAT_EMISSIVE_QUDT_BOUNDS[0].qudt_unit_iri, QUDT_UNIT_CD_PER_M2);
    assert_eq!(MAT_EMISSIVE_QUDT_BOUNDS[0].max_f64(), 1_000_000.0);
    assert_eq!(MAT_EMISSIVE_QUDT_BOUNDS[1].qudt_unit_iri, QUDT_UNIT_KELVIN);
    assert_eq!(MAT_EMISSIVE_QUDT_BOUNDS[1].max_f64(), 20_000.0);
    assert_eq!(MAT_EMISSIVE_QUDT_BOUNDS[2].qudt_unit_iri, QUDT_UNIT_M2);
    assert_eq!(MAT_EMISSIVE_QUDT_BOUNDS[3].qudt_unit_iri, QUDT_UNIT_HZ);
    assert_eq!(SURFACE_FX_FUNCS[0].name, "surface.wesl_graph");
}

#[test]
fn emissive_role_defaults_to_appearance_only() {
    assert_eq!(EmissiveRole::default(), EmissiveRole::AppearanceOnly);
    let input = EmissivePolicyInput::default();
    assert_eq!(input.requested_role, EmissiveRole::AppearanceOnly);

    let res = evaluate_emissive_policy(&input);
    assert_eq!(res.effective_role, EmissiveRole::AppearanceOnly);
    assert!(!res.demoted);
    assert_eq!(res.reason, EmissiveDemotionReason::DefaultAppearanceOnly);
}

#[test]
fn ltc_cap_enforced_across_h0_to_h6_tiers() {
    assert_eq!(ltc_cap_per_asset(AnvilTier::H0), 2);
    assert_eq!(ltc_cap_per_asset(AnvilTier::H1), 3);
    assert_eq!(ltc_cap_per_asset(AnvilTier::H2), 4);
    assert_eq!(ltc_cap_per_asset(AnvilTier::H3), 8);
    assert_eq!(ltc_cap_per_asset(AnvilTier::H4), 16);
    assert_eq!(ltc_cap_per_asset(AnvilTier::H5), 32);
    assert_eq!(ltc_cap_per_asset(AnvilTier::H6), 32);

    // Within cap on H0: allowed.
    let ok = evaluate_emissive_role(
        EmissiveRole::DirectLtc,
        500.0,
        1.0,
        2.0,
        AnvilTier::H0,
        1,
        false,
        0.0,
        HARDING_MAX_HZ,
    );
    assert_eq!(ok.effective_role, EmissiveRole::DirectLtc);
    assert!(!ok.demoted);
    assert_eq!(ok.reason, EmissiveDemotionReason::None);

    // Overflow DirectLtc on H0 -> AppearanceOnly.
    let over_h0 = evaluate_emissive_role(
        EmissiveRole::DirectLtc,
        500.0,
        1.0,
        2.0,
        AnvilTier::H0,
        2,
        false,
        0.0,
        HARDING_MAX_HZ,
    );
    assert_eq!(over_h0.effective_role, EmissiveRole::AppearanceOnly);
    assert!(over_h0.demoted);
    assert_eq!(over_h0.reason, EmissiveDemotionReason::LtcCapExceeded);

    // Overflow FullCoupled on H1 -> AppearanceOnly.
    let over_h1 = evaluate_emissive_role(
        EmissiveRole::FullCoupled,
        500.0,
        1.0,
        2.0,
        AnvilTier::H1,
        3,
        false,
        0.0,
        HARDING_MAX_HZ,
    );
    assert_eq!(over_h1.effective_role, EmissiveRole::AppearanceOnly);
    assert!(over_h1.demoted);
    assert_eq!(over_h1.reason, EmissiveDemotionReason::LtcCapExceeded);

    // Overflow FullCoupled on H2+ -> GiOnly.
    let over_h2 = evaluate_emissive_role(
        EmissiveRole::FullCoupled,
        500.0,
        1.0,
        2.0,
        AnvilTier::H2,
        4,
        false,
        0.0,
        HARDING_MAX_HZ,
    );
    assert_eq!(over_h2.effective_role, EmissiveRole::GiOnly);
    assert!(over_h2.demoted);
    assert_eq!(over_h2.reason, EmissiveDemotionReason::LtcCapExceeded);

    // GiOnly does not consume LTC slots even when cap is full.
    let gi_ok = evaluate_emissive_role(
        EmissiveRole::GiOnly,
        500.0,
        1.0,
        2.0,
        AnvilTier::H0,
        2,
        false,
        0.0,
        HARDING_MAX_HZ,
    );
    assert_eq!(gi_ok.effective_role, EmissiveRole::GiOnly);
    assert!(!gi_ok.demoted);
}

#[test]
fn flux_and_non_finite_radiometry_demote_to_appearance_only() {
    // Low flux: 10 * 0.01 / (10^2) = 0.001 < 0.05 lux
    let dim = evaluate_emissive_role(
        EmissiveRole::DirectLtc,
        10.0,
        0.01,
        10.0,
        AnvilTier::H4,
        0,
        false,
        0.0,
        HARDING_MAX_HZ,
    );
    assert_eq!(dim.effective_role, EmissiveRole::AppearanceOnly);
    assert!(dim.demoted);
    assert_eq!(dim.reason, EmissiveDemotionReason::BelowFluxThreshold);
    assert!(dim.flux_lux < MIN_EMISSIVE_FLUX_LUX);

    for (lum, area, dist) in [
        (500.0, 1.0, 0.0),
        (500.0, 1.0, -3.0),
        (f64::NAN, 1.0, 2.0),
        (f64::INFINITY, 1.0, 2.0),
        (500.0, f64::NAN, 2.0),
        (500.0, 1.0, f64::INFINITY),
        (-10.0, 1.0, 2.0),
    ] {
        let res = evaluate_emissive_role(
            EmissiveRole::FullCoupled,
            lum,
            area,
            dist,
            AnvilTier::H6,
            0,
            false,
            0.0,
            HARDING_MAX_HZ,
        );
        assert_eq!(res.effective_role, EmissiveRole::AppearanceOnly);
        assert!(res.demoted);
        assert_eq!(res.reason, EmissiveDemotionReason::NonFiniteRadiometry);
        assert_eq!(res.flux_lux, 0.0);
    }
}

#[test]
fn harding_out05_and_reduced_motion_clamp_strobe_hz() {
    // OUT-05 caps even generous caller hz_cap below 3.0 Hz.
    let harding = evaluate_emissive_role(
        EmissiveRole::AppearanceOnly,
        100.0,
        1.0,
        1.0,
        AnvilTier::H2,
        0,
        false,
        8.0,
        12.0,
    );
    assert_eq!(harding.clamped_hz, HARDING_MAX_HZ);
    assert!(harding.clamped_hz < 3.0);
    assert!(harding.hz_clamped);

    // reduced_motion clamps to <= 1.0 Hz.
    let reduced = evaluate_emissive_role(
        EmissiveRole::DirectLtc,
        500.0,
        1.0,
        1.0,
        AnvilTier::H2,
        0,
        true,
        2.5,
        HARDING_MAX_HZ,
    );
    assert_eq!(reduced.clamped_hz, REDUCED_MOTION_MAX_HZ);
    assert!(reduced.hz_clamped);

    // Lower caller hz_cap wins when stricter than Harding and reduced_motion.
    let custom = evaluate_emissive_role(
        EmissiveRole::AppearanceOnly,
        100.0,
        1.0,
        1.0,
        AnvilTier::H2,
        0,
        true,
        0.8,
        0.5,
    );
    assert_eq!(custom.clamped_hz, 0.5);
    assert!(custom.hz_clamped);

    // Non-finite strobe Hz fails closed to 0.0.
    let bad_hz = evaluate_emissive_role(
        EmissiveRole::AppearanceOnly,
        100.0,
        1.0,
        1.0,
        AnvilTier::H2,
        0,
        false,
        f64::NAN,
        HARDING_MAX_HZ,
    );
    assert_eq!(bad_hz.clamped_hz, 0.0);
    assert!(bad_hz.hz_clamped);
}

#[test]
fn strip_preview_rig_applies_only_in_realm_scope() {
    let entries = [
        EffectSheetEntry::new(EffectEntryKind::Bloom, 11, EffectScope::Asset),
        EffectSheetEntry::new(EffectEntryKind::PreviewRig, 22, EffectScope::Asset),
        EffectSheetEntry::new(EffectEntryKind::Tonemap, 33, EffectScope::Realm),
        EffectSheetEntry::new(
            EffectEntryKind::Preset,
            LOOK_PREVIEW_RIG_IRI_HASH,
            EffectScope::LocalZone,
        ),
    ];

    let mut out = [EffectSheetEntry::new(EffectEntryKind::Pass, 0, EffectScope::Asset); 4];

    // Asset scope preserves preview rigs.
    let (kept_asset, stripped_asset) =
        strip_preview_rig_for_scope(&entries, EffectScope::Asset, &mut out);
    assert_eq!(kept_asset, 4);
    assert_eq!(stripped_asset, 0);

    // LocalZone scope preserves preview rigs.
    let (kept_zone, stripped_zone) =
        strip_preview_rig_for_scope(&entries, EffectScope::LocalZone, &mut out);
    assert_eq!(kept_zone, 4);
    assert_eq!(stripped_zone, 0);

    // Realm scope strips both PreviewRig kind and canonical LOOK_PREVIEW_RIG_IRI_HASH.
    let (kept_realm, stripped_realm) =
        strip_preview_rig_for_scope(&entries, EffectScope::Realm, &mut out);
    assert_eq!(kept_realm, 2);
    assert_eq!(stripped_realm, 2);
    assert_eq!(out[0].iri_hash, 11);
    assert_eq!(out[1].iri_hash, 33);
}

#[test]
fn deprecate_raw_wgsl_fill_rejects_raw_wgsl() {
    assert_eq!(
        deprecate_raw_wgsl_fill(true),
        Err(FxPolicyError::RawWgslFillDeprecated)
    );
    assert_eq!(deprecate_raw_wgsl_fill(false), Ok(()));
}

#[test]
fn lint_catches_banned_tokens_and_invalid_roles_while_ignoring_comments() {
    let clean_src = r#"
        // vulkan dx12 webgpu surface.shader_fill are fine inside comments
        /* nested /* metal cuda */ spirv wgsl_raw */
        let mat = mat.emissive(120.0, 5600.0, 0.25, "d65.emf", "appearance_only", 0.0);
        let pbr = { metal_roughness: 0.4, metallic: 1.0, emissive_role: "direct_ltc" };
        let g = surface.wesl_graph(nodes, bindings);
        let role2 = "gi_only";
        let role3 = "full_coupled";
    "#;
    let mut violations = [LintViolation {
        kind: LintViolationKind::BannedBackendToken,
        byte_offset: 0,
        line: 0,
        column: 0,
        len: 0,
        matched_rule: "",
        token_hash: 0,
    }; 32];

    let clean_count = lint_vibe_cartridge_source(clean_src, &mut violations);
    assert_eq!(clean_count, 0);

    let bad_src = r#"
        let a = "Vulkan";
        let b = backend.dx12;
        let c = "target=webgl2-wasm";
        let d = "use D3D12 or DirectX12 or SPIRV or CUDA or Metal or WebGPU";
        let e = surface.shader_fill("raw", {});
        let f = wgsl_raw;
        let g = { emissive_role: "bright_magic" };
        let h = { "emissive_role": "AppearanceOnly" };
        let i = "// vulkan inside string must still fail";
    "#;
    let count = lint_vibe_cartridge_source(bad_src, &mut violations);
    // Vulkan, dx12, webgl2, D3D12, DirectX12, SPIRV, CUDA, Metal, WebGPU,
    // surface.shader_fill, wgsl_raw, bright_magic, AppearanceOnly, vulkan(in str) = 14
    assert_eq!(count, 14);
    assert_eq!(violations[0].kind, LintViolationKind::BannedBackendToken);
    assert_eq!(violations[0].matched_rule, "vulkan");
    assert_eq!(violations[0].slice(bad_src), Some("Vulkan"));
    assert_eq!(
        violations[9].kind,
        LintViolationKind::DeprecatedSurfaceShaderFill
    );
    assert_eq!(violations[9].matched_rule, "surface.shader_fill");
    assert_eq!(violations[10].kind, LintViolationKind::BannedRawWgsl);
    assert_eq!(violations[11].kind, LintViolationKind::InvalidEmissiveRole);
    assert_eq!(violations[11].slice(bad_src), Some("bright_magic"));
    assert_eq!(violations[12].kind, LintViolationKind::InvalidEmissiveRole);
    assert_eq!(violations[12].slice(bad_src), Some("AppearanceOnly"));
    assert_eq!(violations[13].matched_rule, "vulkan");
}

#[test]
fn strip_preview_rig_checked_reports_buffer_overflow_without_mutating_out() {
    let entries = [
        EffectSheetEntry::new(EffectEntryKind::Bloom, 11, EffectScope::Asset),
        EffectSheetEntry::new(EffectEntryKind::PreviewRig, 22, EffectScope::Asset),
        EffectSheetEntry::new(EffectEntryKind::Tonemap, 33, EffectScope::Realm),
    ];
    let sentinel = EffectSheetEntry::new(EffectEntryKind::Pass, 999, EffectScope::Asset);
    let mut small = [sentinel; 1];
    assert_eq!(
        strip_preview_rig_for_scope_checked(&entries, EffectScope::Realm, &mut small),
        Err(FxPolicyError::OutputBufferTooSmall)
    );
    assert_eq!(small[0].iri_hash, 999);

    let mut exact = [sentinel; 2];
    assert_eq!(
        strip_preview_rig_for_scope_checked(&entries, EffectScope::Realm, &mut exact),
        Ok((2, 1))
    );
    assert_eq!(exact[0].iri_hash, 11);
    assert_eq!(exact[1].iri_hash, 33);
}

fn empty_violations() -> [LintViolation; 16] {
    [LintViolation {
        kind: LintViolationKind::BannedBackendToken,
        byte_offset: 0,
        line: 0,
        column: 0,
        len: 0,
        matched_rule: "",
        token_hash: 0,
    }; 16]
}

#[test]
fn lint_blocks_unclosed_comments_strings_and_escape_bypasses() {
    let mut v = empty_violations();

    let unclosed_comment = "let x = 1; /* outer /* inner */ still open";
    let n = lint_vibe_cartridge_source(unclosed_comment, &mut v);
    assert_eq!(n, 1);
    assert_eq!(v[0].kind, LintViolationKind::UnclosedComment);
    assert_eq!(v[0].slice(unclosed_comment), Some("/*"));

    let unclosed_str = "let s = \"unterminated";
    let n = lint_vibe_cartridge_source(unclosed_str, &mut v);
    assert_eq!(n, 1);
    assert_eq!(v[0].kind, LintViolationKind::UnclosedString);

    for src in [
        "let a = \"vul\\x6ban\";",
        "let b = \"surf\\x61ce.shader_fill\";",
        "let c = { \"emissive_\\x72ole\": \"appearance_only\" };",
    ] {
        let count = lint_vibe_cartridge_source(src, &mut v);
        assert!(count >= 1, "expected violation for {src}");
        assert_eq!(v[0].kind, LintViolationKind::DisallowedEscapeSequence);
    }

    let esc_role = "let c = { emissive_role: \"appe\\x61rance_only\" };";
    let count = lint_vibe_cartridge_source(esc_role, &mut v);
    assert_eq!(count, 2);
    assert_eq!(v[0].kind, LintViolationKind::DisallowedEscapeSequence);
    assert_eq!(v[1].kind, LintViolationKind::InvalidEmissiveRole);
}

#[test]
fn lint_blocks_split_surface_fill_member_unicode_ws_concat_and_positional_arg5() {
    let mut v = empty_violations();

    for split in [
        "let a = surface . shader_fill(\"x\", {});",
        "let b = surface/*x*/.shader_fill(\"x\", {});",
        "let c = surface /*a*/ . /*b*/ shader_fill(\"x\", {});",
        "let d = \"surface . shader_fill\";",
    ] {
        let n = lint_vibe_cartridge_source(split, &mut v);
        assert_eq!(n, 1, "expected 1 violation for {split}");
        assert_eq!(v[0].kind, LintViolationKind::DeprecatedSurfaceShaderFill);
        assert_eq!(v[0].matched_rule, "surface.shader_fill");
    }

    let member = "let m = { obj.emissive_role: \"bad_role\" };";
    let n = lint_vibe_cartridge_source(member, &mut v);
    assert_eq!(n, 1);
    assert_eq!(v[0].kind, LintViolationKind::InvalidEmissiveRole);
    assert_eq!(v[0].slice(member), Some("bad_role"));

    let nbsp = "let u = { emissive_role\u{00A0}:\u{2003}\"bad_nbsp\" };";
    let n = lint_vibe_cartridge_source(nbsp, &mut v);
    assert_eq!(n, 1);
    assert_eq!(v[0].kind, LintViolationKind::InvalidEmissiveRole);
    assert_eq!(v[0].slice(nbsp), Some("bad_nbsp"));

    let concat = "let k = { emissive_role: \"appearance_only\" + \"x\" };";
    let n = lint_vibe_cartridge_source(concat, &mut v);
    assert_eq!(n, 1);
    assert_eq!(v[0].kind, LintViolationKind::InvalidEmissiveRole);

    let pos_bad = "let e = mat.emissive(120.0, 5600.0, 0.25, \"d65.emf\", \"bad_pos\", 0.0);";
    let n = lint_vibe_cartridge_source(pos_bad, &mut v);
    assert_eq!(n, 1);
    assert_eq!(v[0].kind, LintViolationKind::InvalidEmissiveRole);
    assert_eq!(v[0].slice(pos_bad), Some("bad_pos"));

    let pos_concat = "let e = mat.emissive(foo(1, 2), 5600.0, 0.25, \"d65.emf\", \"appearance_only\" + \"x\", 0.0);";
    let n = lint_vibe_cartridge_source(pos_concat, &mut v);
    assert_eq!(n, 1);
    assert_eq!(v[0].kind, LintViolationKind::InvalidEmissiveRole);

    let pos_ok = "let e = mat.emissive(foo(1, 2), 5600.0, 0.25, \"d65.emf\", \"direct_ltc\", 0.0);";
    assert_eq!(lint_vibe_cartridge_source(pos_ok, &mut v), 0);
}
