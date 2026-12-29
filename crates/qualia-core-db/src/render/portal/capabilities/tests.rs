// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Unit tests for `RenderCapabilityRegistry` and `CapabilityResolutionReport` (`ENF-08`).

use etalon_render::anvil_runtime::AnvilRuntimeProfile;
use etalon_render::shader_contracts::{ShaderResourceIo, AUDITED_22_SHADERS};

use super::{
    RenderCapabilityRegistry, RenderCapabilitySpec, ResolutionOutcome,
    RuntimeHardwareCapabilities, FX_IRI_BASE,
};

#[test]
fn registry_contains_all_22_audited_shaders_and_valid_fallback_targets() {
    let reg = RenderCapabilityRegistry::default();
    assert!(!reg.is_empty());

    for shader in &AUDITED_22_SHADERS {
        let spec = reg
            .get(shader.capability_iri)
            .unwrap_or_else(|| panic!("missing audited shader IRI {}", shader.capability_iri));
        assert_eq!(spec.min_anvil_tier, shader.min_anvil_tier, "{}", shader.shader_file);
        assert_eq!(spec.requires_compute, shader.requires_compute, "{}", shader.shader_file);
        assert_eq!(
            spec.requires_storage_textures, shader.requires_storage_textures,
            "{}",
            shader.shader_file
        );
        assert_eq!(spec.requires_ray_query, shader.requires_ray_query, "{}", shader.shader_file);
        assert_eq!(spec.resource_io, shader.resource_io, "{}", shader.shader_file);
    }

    for spec in reg.iter() {
        assert!(spec.iri.starts_with(FX_IRI_BASE));
        if let Some(fb) = spec.fallback_iri {
            assert!(
                reg.get(fb).is_some(),
                "capability {} has dangling fallback {}",
                spec.iri,
                fb
            );
        }
    }
}

#[test]
fn h0_webgl2_resolves_falls_back_and_prunes_honestly() {
    let reg = RenderCapabilityRegistry::default();
    let req = [
        "https://ns.civics.au/render/fx#forward-pbr",
        "https://ns.civics.au/render/fx#volumetric-clouds-4d",
        "https://ns.civics.au/render/fx#emissive-megalights",
        "https://ns.civics.au/render/fx#planar-reflections",
        "https://ns.civics.au/render/fx#acoustic-voxel-cone",
        "https://ns.civics.au/render/fx#nonexistent",
    ];
    let report = reg.resolve(&req, &RuntimeHardwareCapabilities::webgl2_h0());
    assert_eq!(report.entries.len(), req.len());
    assert!(report.is_accounting_consistent());
    assert!(!report.all_satisfied());

    let forward = report.find(req[0]).unwrap();
    assert_eq!(forward.outcome, ResolutionOutcome::Resolved);
    assert_eq!(forward.fallback_depth, 0);

    let clouds = report.find(req[1]).unwrap();
    assert_eq!(clouds.outcome, ResolutionOutcome::Fallback);
    assert_eq!(
        clouds.resolved_iri.as_deref(),
        Some("https://ns.civics.au/render/fx#sky-2d-domain-clouds")
    );
    assert_eq!(clouds.fallback_depth, 1);

    // megalights (H4) -> direct-ltc (H1) -> appearance-only (H0)
    let mega = report.find(req[2]).unwrap();
    assert_eq!(mega.outcome, ResolutionOutcome::Fallback);
    assert_eq!(
        mega.resolved_iri.as_deref(),
        Some("https://ns.civics.au/render/fx#emissive-appearance-only")
    );
    assert_eq!(mega.fallback_depth, 2);

    // planar (H2) -> ssr-hiz (H1) -> ibl-cubemap (H0)
    let planar = report.find(req[3]).unwrap();
    assert_eq!(planar.outcome, ResolutionOutcome::Fallback);
    assert_eq!(
        planar.resolved_iri.as_deref(),
        Some("https://ns.civics.au/render/fx#ibl-cubemap")
    );
    assert_eq!(planar.fallback_depth, 2);

    let acoustic = report.find(req[4]).unwrap();
    assert_eq!(acoustic.outcome, ResolutionOutcome::Pruned);
    assert!(acoustic.resolved_iri.is_none());
    assert!(acoustic.reason.contains("no_fallback"));

    let missing = report.find(req[5]).unwrap();
    assert_eq!(missing.outcome, ResolutionOutcome::Pruned);
    assert_eq!(missing.reason, "unknown_capability_iri");
}

#[test]
fn h2_and_h5_tiers_promote_compute_and_ray_query_capabilities() {
    let reg = RenderCapabilityRegistry::default();
    let req = [
        "https://ns.civics.au/render/fx#volumetric-clouds-4d",
        "https://ns.civics.au/render/fx#emissive-megalights",
    ];
    let h2 = reg.resolve(&req, &RuntimeHardwareCapabilities::webgpu_h2());
    assert_eq!(h2.find(req[0]).unwrap().outcome, ResolutionOutcome::Resolved);
    assert_eq!(h2.find(req[1]).unwrap().outcome, ResolutionOutcome::Fallback);
    assert_eq!(
        h2.find(req[1]).unwrap().resolved_iri.as_deref(),
        Some("https://ns.civics.au/render/fx#emissive-direct-ltc")
    );

    let h5 = reg.resolve(&req, &RuntimeHardwareCapabilities::workstation_h5());
    assert!(h5.all_satisfied());
    assert_eq!(h5.resolved_count, 2);
    assert_eq!(h5.fallback_count, 0);
}

#[test]
fn fallback_cycle_fails_closed_as_pruned() {
    let mut reg = RenderCapabilityRegistry::new();
    reg.register(RenderCapabilitySpec {
        iri: "https://ns.civics.au/render/fx#a",
        min_anvil_tier: AnvilRuntimeProfile::H5,
        requires_compute: false,
        requires_storage_textures: false,
        requires_ray_query: false,
        fallback_iri: Some("https://ns.civics.au/render/fx#b"),
        resource_io: ShaderResourceIo::GraphicsReadOnly,
    });
    reg.register(RenderCapabilitySpec {
        iri: "https://ns.civics.au/render/fx#b",
        min_anvil_tier: AnvilRuntimeProfile::H5,
        requires_compute: false,
        requires_storage_textures: false,
        requires_ray_query: false,
        fallback_iri: Some("https://ns.civics.au/render/fx#a"),
        resource_io: ShaderResourceIo::GraphicsReadOnly,
    });
    let r = reg.resolve(
        &["https://ns.civics.au/render/fx#a"],
        &RuntimeHardwareCapabilities::webgl2_h0(),
    );
    assert_eq!(r.pruned_count, 1);
    assert!(r.entries[0].reason.contains("fallback_cycle_or_depth_limit"));
}
