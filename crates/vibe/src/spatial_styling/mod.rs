// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Ontological spatial styling cascade (`NS-WP5`), OpenPBR 1.1/1.2 layered slabs,
//! SHACL Shadow-Boundary Membranes, coupled `aura`/`pulse` lowering, relational
//! spatial indexing, cohort puppeteer selectors, and bounded stylistic lenses.
//!
//! Resolves multi-container `.hmc` composition deterministically under a root
//! `ACEScg` + `AgX` colorimetric contract with signed W3C PROV tie-breaking,
//! fail-closed validation on non-finite or energy-violating inputs, and zero
//! non-deterministic hash-map iteration.

pub mod aura_lowering;
pub mod cascade;
pub mod lenses;
pub mod openpbr_slabs;
pub mod puppeteer_selectors;
pub mod shadow_membrane;
pub mod spatial_index;

pub use aura_lowering::{
    lower_aura_directives, lower_moisture_coupling, lower_radiometric_lock, AuraDirective,
    AuraLoweringError, LoweredAuraOutput, LoweredSpeed1Uniforms, LoweredSpeed2Sealed,
    MoistureCouplingResult, PolishSpeed, RadiometricLockState, SolarSkyTensor,
};
pub use cascade::{
    resolve_cascade, CascadeError, CascadeNode, ColorimetricContract, DisplayTransform,
    HmcStyleScope, ProvSignatureAlgorithm, ProvSignatureVerifier, RejectAllProvVerifier,
    ResolvedCascade, ResolvedProperty, SignedProvTimestamp, SpecificityKey, StyleDeclaration,
    StyleProperty, StyleValue, WorkingColorSpace, MAX_CASCADE_DEPTH, MAX_PEAK_NITS,
};
pub use lenses::{
    apply_display_referred_lens, apply_post_radiometric_lens, apply_pre_scatter_lens,
    DisplayLensResult, DisplaySample, LensError, LensPipeline, PreScatterSample,
    RadiometricSample, StylisticLens, StylisticLensPhase,
};
pub use openpbr_slabs::{
    ConductorSlab, DielectricBaseSlab, DiffuseSlab, EnergyBudgetReport, FuzzSlab, OpenPbrError,
    OpenPbrSlabStack, RgbLinear, SpecularCoatSlab, SubsurfaceSlab, TransmissionSlab,
    VolumetricAbsorptionSlab,
};
pub use puppeteer_selectors::{
    contact_foam, evaluate_selector, smoothstep, subsurface_transmittance, wicking_gradient,
    wind_flutter, CohortSelector, CompareOp, SelectorError, SelectorMatch, SelectorPredicate,
    SpatialFunction,
};
pub use shadow_membrane::{
    compose_membranes, evaluate_crossing, filter_inherited_intensity, CrossingPayload,
    MembraneChannel, MembraneDecision, MembraneError, PortDirection, PortRule,
    ShadowMembranePortContract,
};
pub use spatial_index::{DistanceHit, SpatialEntity, SpatialIndex, SpatialQueryError, SurfacePlane};

/// Deterministic 64-bit FNV-1a hash matching QualiaDB's `q_hash` digest convention.
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Constant-time byte-slice equality helper for digest and attestation checks.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    core::hint::black_box(diff) == 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::value::TimeScale;

    struct TestSigner(u8);

    impl ProvSignatureVerifier for TestSigner {
        fn verify(&self, _: ProvSignatureAlgorithm, pk: &[u8], msg: &[u8; 32], sig: &[u8]) -> bool {
            let expected: Vec<u8> = (0..64).map(|i| msg[i % 32] ^ pk[i % pk.len()] ^ self.0).collect();
            constant_time_eq(sig, &expected)
        }
    }

    fn unsigned_spec(id: u32, cohort: u32, cascade: u32) -> SpecificityKey {
        SpecificityKey {
            explicit_id: id,
            cohort_class: cohort,
            inherited_cascade: cascade,
            prov_timestamp: SignedProvTimestamp {
                secs: 0,
                nanos: 0,
                scale: TimeScale::Unix,
                signer_did: String::new(),
                algorithm: ProvSignatureAlgorithm::Ed25519,
                public_key: vec![],
                statement_digest: [0u8; 32],
                signature: vec![],
            },
        }
    }

    fn sign_decl(decl: &mut StyleDeclaration, secs: i64, nanos: u32, key_byte: u8) {
        let pk = vec![key_byte; 32];
        let digest = decl.statement_digest();
        decl.specificity.prov_timestamp = SignedProvTimestamp {
            secs,
            nanos,
            scale: TimeScale::Unix,
            signer_did: "did:q42:author".into(),
            algorithm: ProvSignatureAlgorithm::Ed25519,
            public_key: pk.clone(),
            statement_digest: digest,
            signature: vec![0u8; 64],
        };
        let msg = decl.specificity.prov_timestamp.message_digest();
        decl.specificity.prov_timestamp.signature =
            (0..64).map(|i| msg[i % 32] ^ pk[i % pk.len()] ^ 0xA5).collect();
    }

    #[test]
    fn museum_two_hop_blocks_rain_and_inherits_acoustics_in_cascade() {
        let contract = ColorimetricContract::new(1000.0).unwrap();
        let mut alcove_membrane = ShadowMembranePortContract::new("obj:alcove");
        alcove_membrane
            .declare_port(PortDirection::Inbound, MembraneChannel::AmbientAcoustics, PortRule::Attenuate { factor: 0.5 })
            .unwrap();
        alcove_membrane
            .declare_port(PortDirection::Inbound, MembraneChannel::Precipitation, PortRule::Allow { max_gain: 1.0 })
            .unwrap();

        let root = CascadeNode {
            id: "world:biome".into(),
            scope: HmcStyleScope::RootWorld,
            contract_override: None,
            membrane: Some(ShadowMembranePortContract::open_biome("world:biome")),
            declarations: vec![
                StyleDeclaration {
                    property: StyleProperty { target_entity: "env".into(), name: "rain".into(), channel: Some(MembraneChannel::Precipitation) },
                    value: StyleValue::Scalar(1.0),
                    specificity: unsigned_spec(0, 0, 0),
                    is_outbound_export: false,
                },
                StyleDeclaration {
                    property: StyleProperty { target_entity: "env".into(), name: "acoustics".into(), channel: Some(MembraneChannel::AmbientAcoustics) },
                    value: StyleValue::Scalar(1.0),
                    specificity: unsigned_spec(0, 0, 0),
                    is_outbound_export: false,
                },
            ],
            children: vec![CascadeNode {
                id: "room:museum".into(),
                scope: HmcStyleScope::RegionRoom,
                contract_override: Some(ColorimetricContract::new(1000.0).unwrap()),
                membrane: Some(ShadowMembranePortContract::indoor_museum("room:museum", 0.4).unwrap()),
                declarations: vec![],
                children: vec![CascadeNode {
                    id: "obj:alcove".into(),
                    scope: HmcStyleScope::NestedObject,
                    contract_override: None,
                    membrane: Some(alcove_membrane),
                    declarations: vec![StyleDeclaration {
                        property: StyleProperty { target_entity: "alcove".into(), name: "local_rain".into(), channel: Some(MembraneChannel::Precipitation) },
                        value: StyleValue::Scalar(0.9),
                        specificity: unsigned_spec(1, 0, 2),
                        is_outbound_export: false,
                    }],
                    children: vec![],
                }],
            }],
        };

        let resolved = resolve_cascade(&root, &contract, &RejectAllProvVerifier).unwrap();
        assert!((resolved.scope_environment["room:museum"][&MembraneChannel::AmbientAcoustics] - 0.4).abs() < 1e-5);
        assert!(!resolved.scope_environment["room:museum"].contains_key(&MembraneChannel::Precipitation));
        assert!(resolved.blocked_inherited_channels["room:museum"].contains(&MembraneChannel::Precipitation));
        assert!((resolved.scope_environment["obj:alcove"][&MembraneChannel::AmbientAcoustics] - 0.2).abs() < 1e-5);
        assert!(!resolved.scope_environment["obj:alcove"].contains_key(&MembraneChannel::Precipitation));
        assert!(!resolved.properties.contains_key(&("alcove".into(), "local_rain".into())));
    }

    #[test]
    fn rogue_contract_scope_escalation_and_depth_escape_fail_closed() {
        let contract = ColorimetricContract::new(1000.0).unwrap();
        let peak_rogue = CascadeNode {
            id: "world".into(), scope: HmcStyleScope::RootWorld, contract_override: None, membrane: None, declarations: vec![],
            children: vec![CascadeNode {
                id: "rogue".into(), scope: HmcStyleScope::NestedObject,
                contract_override: Some(ColorimetricContract::new(1500.0).unwrap()),
                membrane: None, declarations: vec![], children: vec![],
            }],
        };
        assert!(matches!(resolve_cascade(&peak_rogue, &contract, &RejectAllProvVerifier), Err(CascadeError::PeakNitsExceeded { .. })));

        let cs_rogue = CascadeNode {
            id: "world".into(), scope: HmcStyleScope::RootWorld, contract_override: None, membrane: None, declarations: vec![],
            children: vec![CascadeNode {
                id: "rogue".into(), scope: HmcStyleScope::RegionRoom, contract_override: None, membrane: None,
                declarations: vec![StyleDeclaration {
                    property: StyleProperty { target_entity: "scene".into(), name: "colorimetric.working_space".into(), channel: None },
                    value: StyleValue::Token("sRGB".into()), specificity: unsigned_spec(1, 0, 1), is_outbound_export: false,
                }],
                children: vec![],
            }],
        };
        assert!(matches!(resolve_cascade(&cs_rogue, &contract, &RejectAllProvVerifier), Err(CascadeError::ColorimetricOverrideRejected { .. })));

        let depth_rogue = CascadeNode {
            id: "world".into(), scope: HmcStyleScope::RootWorld, contract_override: None, membrane: None,
            declarations: vec![StyleDeclaration {
                property: StyleProperty { target_entity: "scene".into(), name: "depth_tap".into(), channel: Some(MembraneChannel::DepthBuffer) },
                value: StyleValue::Scalar(1.0), specificity: unsigned_spec(0, 0, 0), is_outbound_export: true,
            }],
            children: vec![],
        };
        assert!(matches!(resolve_cascade(&depth_rogue, &contract, &RejectAllProvVerifier), Err(CascadeError::MembraneViolation(MembraneError::ForbiddenSecurityChannel(_)))));

        let escalate = CascadeNode {
            id: "world".into(), scope: HmcStyleScope::RootWorld, contract_override: None, membrane: None, declarations: vec![],
            children: vec![CascadeNode {
                id: "room".into(), scope: HmcStyleScope::RegionRoom, contract_override: None, membrane: None, declarations: vec![],
                children: vec![CascadeNode {
                    id: "bad_root".into(), scope: HmcStyleScope::RootWorld, contract_override: None, membrane: None, declarations: vec![], children: vec![],
                }],
            }],
        };
        assert!(matches!(resolve_cascade(&escalate, &contract, &RejectAllProvVerifier), Err(CascadeError::InvalidScopeTransition { .. })));
    }

    #[test]
    fn specificity_ladder_and_signed_prov_tiebreak_fail_closed() {
        let contract = ColorimetricContract::new(1000.0).unwrap();
        let verifier = TestSigner(0xA5);
        // Element ID (1,0,0) beats cohort class (0,5,5).
        let id_decl = StyleDeclaration {
            property: StyleProperty { target_entity: "leaf".into(), name: "roughness".into(), channel: None },
            value: StyleValue::Scalar(0.3), specificity: unsigned_spec(1, 0, 0), is_outbound_export: false,
        };
        let cohort_decl = StyleDeclaration {
            value: StyleValue::Scalar(0.9), specificity: unsigned_spec(0, 5, 5), ..id_decl.clone()
        };
        let ladder = CascadeNode {
            id: "w".into(), scope: HmcStyleScope::RootWorld, contract_override: None,
            membrane: None, declarations: vec![cohort_decl, id_decl], children: vec![],
        };
        assert_eq!(resolve_cascade(&ladder, &contract, &verifier).unwrap().properties[&("leaf".into(), "roughness".into())].value, StyleValue::Scalar(0.3));

        // Signed PROV tie-break selects newer timestamp.
        let mut a = StyleDeclaration {
            property: StyleProperty { target_entity: "wall".into(), name: "albedo".into(), channel: None },
            value: StyleValue::Scalar(0.2), specificity: unsigned_spec(0, 1, 1), is_outbound_export: false,
        };
        let mut b = StyleDeclaration { value: StyleValue::Scalar(0.7), ..a.clone() };
        sign_decl(&mut a, 100, 5, 0x11);
        sign_decl(&mut b, 101, 0, 0x22);
        let tied = CascadeNode { declarations: vec![a.clone(), b.clone()], ..ladder.clone() };
        assert_eq!(resolve_cascade(&tied, &contract, &verifier).unwrap().properties[&("wall".into(), "albedo".into())].value, StyleValue::Scalar(0.7));

        // Equal timestamp collision fails closed.
        sign_decl(&mut b, 100, 5, 0x22);
        assert_eq!(resolve_cascade(&CascadeNode { declarations: vec![a.clone(), b.clone()], ..ladder.clone() }, &contract, &verifier), Err(CascadeError::TimestampTieCollision));

        // Tampered declaration digest fails closed (prevents signature replay).
        let mut replayed = b;
        replayed.value = StyleValue::Scalar(0.99);
        assert_eq!(resolve_cascade(&CascadeNode { declarations: vec![a, replayed], ..ladder.clone() }, &contract, &verifier), Err(CascadeError::ProvDigestMismatch));

        // Unsigned tie-break fails closed.
        let u1 = StyleDeclaration {
            property: StyleProperty { target_entity: "wall".into(), name: "albedo".into(), channel: None },
            value: StyleValue::Scalar(0.2), specificity: unsigned_spec(0, 1, 1), is_outbound_export: false,
        };
        let u2 = StyleDeclaration { value: StyleValue::Scalar(0.5), ..u1.clone() };
        assert!(resolve_cascade(&CascadeNode { declarations: vec![u1, u2], ..ladder }, &contract, &verifier).is_err());
    }

    #[test]
    fn deterministic_fuzz_slab_moisture_and_lens_ceilings() {
        let mut seed: u64 = 0x51A5_F00D_2026_0041;
        let mut next_u01 = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            ((seed >> 40) as f32) / ((1u32 << 24) as f32)
        };
        let contract = ColorimetricContract::new(1000.0).unwrap();
        let base = OpenPbrSlabStack::matte_stone();
        for _ in 0..128 {
            let moisture = next_u01();
            let porosity = next_u01();
            let rh = next_u01();
            let res = lower_moisture_coupling(&base, moisture, porosity, rh, 840.0).unwrap();
            let report = res.updated_slab.validate_energy_conservation().unwrap();
            assert!(report.max_directional_albedo <= 1.0 + 1e-5);
            let inc = 0.01 + next_u01() * 5.0;
            let rogue_scale = 1.05 + next_u01() * 2.0;
            let lens = StylisticLens::post_radiometric("fuzz_rogue", [rogue_scale, 1.0, 1.0]);
            assert!(apply_post_radiometric_lens(
                &lens,
                RadiometricSample { incident_flux: [inc; 3], outgoing_flux: [inc; 3] }
            )
            .is_err());
            let bloom_bomb = StylisticLens::display_referred("bloom_fuzz", 1.0, 1001.0 + next_u01() * 5000.0);
            assert!(apply_display_referred_lens(
                &bloom_bomb,
                &contract,
                DisplaySample { exposure_ev: 0.0, agx_rgb_nits: [10.0; 3] }
            )
            .is_err());
        }
    }

    #[test]
    fn cascade_contract_and_channel_bypass_regressions() {
        let contract = ColorimetricContract::new(1000.0).unwrap();
        let node = |scope, ov, mem, decls, children| CascadeNode {
            id: "n".into(), scope, contract_override: ov, membrane: mem, declarations: decls, children,
        };
        let decl = |name: &str, ch, value, out| StyleDeclaration {
            property: StyleProperty { target_entity: "e".into(), name: name.into(), channel: ch },
            value, specificity: unsigned_spec(1, 0, 0), is_outbound_export: out,
        };

        // Non-Scalar peak_nits must fail closed.
        let ns = node(HmcStyleScope::RootWorld, None, None, vec![decl("colorimetric.peak_nits", None, StyleValue::Token("5000".into()), false)], vec![]);
        assert!(matches!(resolve_cascade(&ns, &contract, &RejectAllProvVerifier), Err(CascadeError::ColorimetricOverrideRejected { .. })));

        // Root colorimetric tokens must strictly equal ACEScg / AgX.
        let bad_root = node(HmcStyleScope::RootWorld, None, None, vec![decl("colorimetric.working_space", None, StyleValue::Token("sRGB".into()), false)], vec![]);
        assert!(matches!(resolve_cascade(&bad_root, &contract, &RejectAllProvVerifier), Err(CascadeError::ColorimetricOverrideRejected { .. })));
        let good_root = node(HmcStyleScope::RootWorld, None, None, vec![
            decl("colorimetric.working_space", None, StyleValue::Token("ACEScg".into()), false),
            decl("colorimetric.display_transform", None, StyleValue::Token("AgX".into()), false),
        ], vec![]);
        assert!(resolve_cascade(&good_root, &contract, &RejectAllProvVerifier).is_ok());

        // Child RootWorld disallowed even directly beneath RootWorld.
        let nested_root = node(HmcStyleScope::RootWorld, None, None, vec![], vec![node(HmcStyleScope::RootWorld, None, None, vec![], vec![])]);
        assert!(matches!(resolve_cascade(&nested_root, &contract, &RejectAllProvVerifier), Err(CascadeError::InvalidScopeTransition { .. })));

        // Monotonic nested peak_nits: NestedObject cannot raise above RegionRoom's 500 nits.
        let non_mono = node(HmcStyleScope::RootWorld, None, None, vec![], vec![
            node(HmcStyleScope::RegionRoom, Some(ColorimetricContract::new(500.0).unwrap()), None, vec![], vec![
                node(HmcStyleScope::NestedObject, Some(ColorimetricContract::new(800.0).unwrap()), None, vec![], vec![]),
            ]),
        ]);
        assert!(matches!(resolve_cascade(&non_mono, &contract, &RejectAllProvVerifier), Err(CascadeError::PeakNitsExceeded { ceiling: 500.0, .. })));

        // Token rejected on numeric channel; Vec3 scaled across all 3 components.
        let tok_ch = node(HmcStyleScope::RootWorld, None, None, vec![decl("bloom", Some(MembraneChannel::PostBloom), StyleValue::Token("max".into()), true)], vec![]);
        assert!(matches!(resolve_cascade(&tok_ch, &contract, &RejectAllProvVerifier), Err(CascadeError::InvalidChannelValue { .. })));

        let mut m = ShadowMembranePortContract::new("room");
        m.declare_port(PortDirection::Inbound, MembraneChannel::AmbientAcoustics, PortRule::Attenuate { factor: 0.5 }).unwrap();
        let vec_ch = node(HmcStyleScope::RootWorld, None, Some(m), vec![decl("eq", Some(MembraneChannel::AmbientAcoustics), StyleValue::Vec3([0.8, 0.4, 0.2]), false)], vec![]);
        let res = resolve_cascade(&vec_ch, &contract, &RejectAllProvVerifier).unwrap();
        match &res.properties[&("e".into(), "eq".into())].value {
            StyleValue::Vec3(v) => assert!((v[0] - 0.4).abs() < 1e-5 && (v[1] - 0.2).abs() < 1e-5 && (v[2] - 0.1).abs() < 1e-5),
            other => panic!("expected scaled Vec3, got {other:?}"),
        }

        let mut rogue = ShadowMembranePortContract::new("rogue");
        assert!(matches!(rogue.declare_port(PortDirection::Outbound, MembraneChannel::DepthBuffer, PortRule::Allow { max_gain: 1.0 }), Err(MembraneError::ForbiddenSecurityChannel(MembraneChannel::DepthBuffer))));
        assert!(matches!(rogue.declare_port(PortDirection::Outbound, MembraneChannel::ForeignBufferRead, PortRule::Attenuate { factor: 0.5 }), Err(MembraneError::ForbiddenSecurityChannel(MembraneChannel::ForeignBufferRead))));
        assert!(matches!(rogue.declare_port(PortDirection::Outbound, MembraneChannel::PostBloom, PortRule::Allow { max_gain: 4.5 }), Err(MembraneError::UnboundedBloomRejected { .. })));
        assert!(matches!(evaluate_crossing(&rogue, &CrossingPayload { channel: MembraneChannel::WindField, direction: PortDirection::Inbound, intensity: 1.0 }), Err(MembraneError::UndeclaredPort { .. })));
    }

    #[test]
    fn prov_signature_replay_malleability_regressions() {
        let contract = ColorimetricContract::new(1000.0).unwrap();
        let verifier = TestSigner(0xA5);
        let mut base = StyleDeclaration {
            property: StyleProperty { target_entity: "wall".into(), name: "gain".into(), channel: Some(MembraneChannel::AmbientAcoustics) },
            value: StyleValue::Scalar(0.5),
            specificity: unsigned_spec(0, 1, 1),
            is_outbound_export: false,
        };
        sign_decl(&mut base, 200, 10, 0x11);
        assert!(base.specificity.prov_timestamp.verify(&verifier, &base.statement_digest()).is_ok());

        let mut mod_spec = base.clone();
        mod_spec.specificity.explicit_id = 9;
        assert_eq!(mod_spec.specificity.prov_timestamp.verify(&verifier, &mod_spec.statement_digest()), Err(CascadeError::ProvDigestMismatch));

        let mut mod_ch = base.clone();
        mod_ch.property.channel = Some(MembraneChannel::SolarRadiance);
        assert_eq!(mod_ch.specificity.prov_timestamp.verify(&verifier, &mod_ch.statement_digest()), Err(CascadeError::ProvDigestMismatch));

        let mut mod_out = base.clone();
        mod_out.is_outbound_export = true;
        assert_eq!(mod_out.specificity.prov_timestamp.verify(&verifier, &mod_out.statement_digest()), Err(CascadeError::ProvDigestMismatch));

        let mut mod_pk = base.clone();
        mod_pk.specificity.prov_timestamp.public_key[0] ^= 0xFF;
        assert_eq!(mod_pk.specificity.prov_timestamp.verify(&verifier, &mod_pk.statement_digest()), Err(CascadeError::UnsignedOrInvalidProvSignature));

        let _ = resolve_cascade(
            &CascadeNode { id: "w".into(), scope: HmcStyleScope::RootWorld, contract_override: None, membrane: None, declarations: vec![base], children: vec![] },
            &contract,
            &verifier,
        )
        .unwrap();
    }

    #[test]
    fn round3_f32_overflow_regressions() {
        let mut s = OpenPbrSlabStack::matte_stone();
        s.dielectric_base.roughness = 1.0;
        assert!(matches!(s.eval_symmetric_lobe(f32::MAX, 0.5), Err(OpenPbrError::UnitParamOutOfRange { field: "n_dot_i", .. })));
        assert!(matches!(s.eval_symmetric_lobe(1e20, 0.5), Err(OpenPbrError::UnitParamOutOfRange { field: "n_dot_i", .. })));
        assert!(matches!(s.eval_symmetric_lobe(0.5, 1.5), Err(OpenPbrError::UnitParamOutOfRange { field: "n_dot_o", .. })));

        let max_rayleigh = SolarSkyTensor {
            sun_elevation_rad: 0.0, sun_azimuth_rad: 0.0, rayleigh_optical_depth: f32::MAX,
            mie_turbidity: 1.0, wind_speed_m_s: 2.0, cloud_fraction: 1.0, peak_nits_ceiling: 1000.0,
        };
        let locked = lower_radiometric_lock(&max_rayleigh).unwrap();
        assert!(locked.sky_zenith_radiance.iter().all(|v| v.is_finite()));
        assert!(locked.solar_direct_irradiance.iter().all(|v| v.is_finite()));
        let max_rayleigh_day = SolarSkyTensor { sun_elevation_rad: 1.0, cloud_fraction: 0.0, ..max_rayleigh };
        let locked_day = lower_radiometric_lock(&max_rayleigh_day).unwrap();
        assert!(locked_day.sky_zenith_radiance.iter().all(|v| v.is_finite()));
        assert!(locked_day.solar_direct_irradiance.iter().all(|v| v.is_finite()));

        assert!(matches!(wind_flutter(1e20, 1e20, 0, 1.0), Err(SelectorError::NonFiniteParameter("wind_flutter"))));
        assert!(matches!(wind_flutter(1e20, -1e20, 0, 1.0), Err(SelectorError::NonFiniteParameter("wind_flutter"))));
        assert!(matches!(wind_flutter(f32::MAX, -1.0, 0, 1.0), Err(SelectorError::NonFiniteParameter("wind_flutter"))));
        assert!(matches!(wind_flutter(1e18, 1.0, 0, 1.0), Err(SelectorError::NonFiniteParameter("wind_flutter"))));
        s.dielectric_base.ior = 0.5;
        assert!(matches!(s.eval_symmetric_lobe(0.5, 0.5), Err(OpenPbrError::InvalidIor { .. })));
        s.dielectric_base.ior = 1.5;
        s.dielectric_base.roughness = 1.5;
        assert!(matches!(s.eval_symmetric_lobe(0.5, 0.5), Err(OpenPbrError::UnitParamOutOfRange { field: "dielectric_base.roughness", .. })));

        let mut idx = SpatialIndex::new();
        idx.register_surface(SurfacePlane::normalized("far", [-f32::MAX, 0.0, 0.0], [1.0, 0.0, 0.0]).unwrap()).unwrap();
        idx.insert_entity(SpatialEntity {
            id: 1, label: "e".into(), class_tags: Default::default(), position: [f32::MAX, 0.0, 0.0],
            branch_diameter_m: None, cavity_factor: 0.0, thickness_m: 0.0, scalar_attrs: Default::default(),
        }).unwrap();
        assert!(matches!(idx.signed_distance_to_surface(1, "far"), Err(SpatialQueryError::NonFiniteCoordinate)));
        assert!(matches!(idx.distance_to_surface(1, "far"), Err(SpatialQueryError::NonFiniteCoordinate)));
    }
}
