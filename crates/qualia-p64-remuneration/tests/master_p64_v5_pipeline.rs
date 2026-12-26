// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Wave P64-2 master end-to-end integration test covering v5 ABI layouts, 50-scene SceneIR
//! transpilation and cross-host scoring, dual-host trunks, Anvil residency, 256-individual
//! ethology scheduling, ICESCR Art. 15 remuneration with host re-forge, and Branch 4 escrow.

#![forbid(unsafe_code)]

use core::mem::{align_of, size_of};
use std::time::Instant;

use anvil_core::{
    AnvilP64ResidencyScheduler, HostResidencySlot, MatryoshkaPrefetchPlan, NodeProfile64,
    P64MemoryTier, P64ResidencyPhase, P64SlotKind, ResidencyError, GIB, MIB,
};
use ml_dsa::{ExpandedSigningKey, MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_license::LicenseCallerClass;
use qualia_p64_remuneration::{
    compute_u_p64, compute_u_q42, evaluate_agent_obligation, issuer_pk_digest_of,
    sign_invocation_receipt, split_four_class_pool, to_settlement_tax_plan,
    verify_invocation_receipt_pinned, BlindedExemptCredential, CartridgeLedgerConfig,
    CartridgeRecoupmentLedger, ComputeWeightTier, ContributionPoolWeights, InvocationReceiptDraft,
    P64AgentObligationClass, P64InvocationReceipt, Q42LineageUsage, Q42LineageWeights,
    RecoupmentPhase, RemunerationError, SpecialistActivationSpan, RECEIPT_FLAG_CAP_STRADDLED,
    RECEIPT_FLAG_EXEMPT_ZERO_FEE,
};
use qualia_p64_runtime::{
    q15_to_f16_bits, verify_p64_cartridge_manifest, ActiveCue64, BiomechanicalLimits,
    EthologyError, EthologyMobScheduler, HostFamilyArch, InstanceState64,
    P64CartridgeManifestHeader, P64Error, SymbolicBusFrame, SymbolicFrameKind, KINEMATIC_TICK_MS,
};
use qualia_p64_scorer::{
    score_rollout, BiomechRange, DomainRuleSet, EmfSampleBps, RolloutInput, RolloutScoreReport,
    TrunkRuleSet, MAX_SCORE_BPS, REASON_JS_LEAK, REASON_MISSING_ABSTENTION, WEIGHT_ABSTENTION_BPS,
};
use qualia_p64_trunks::{
    compile_fundamentals_trunks, compute_seed_corpus_root, seed_episode_meta, EpisodeCategory,
    OrthogonalBasisDescriptor, SeedEpisodeMeta, SEED_CORPUS_COUNT,
};
use qualia_tax::{DoubleTaxAgreementRate, JurisdictionalVerdict};
use qualia_tax_vault::{
    ql42_anchor_digest, Branch4FiscalEscrowVault, EscrowState, RemittanceEndpoint, TaxVaultError,
};
use qualia_thermodynamics::{
    compute_base_resource_floor_units, compute_microledger_id, EnergySourceClass,
    TransactionMicroLedger, MILLIJOULES_PER_KWH,
};
use qualia_vault::{q_hash, LeU128, NQuin, SettlementRailMode, VaultBranch, VaultMasterSeed};
use synth_transpile::{
    normalize_scene_ir, run_4_view_parity_gate, transpile_scene_ir, EpistemicMaturity,
    ScaffoldSourceKind, SceneIrCohort, SceneIrDocument, SceneIrLight, SceneIrNode,
    SceneIrPulseRule,
};

const TEST_EPOCH: u64 = 1_800_000_000;
const ALPINE_MODEL_URI: &str = "https://qualia.org/models/AlpineRidgeClearing#eastern-grey-mob.p64";

const CLEAN_ALPINE_ROLLOUT: &str = "\
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix env: <https://ns.webcivics.net/env#> .
@prefix lic: <https://ns.webcivics.net/lic#> .

aura AlpineRidgeClearing {
    dcterms:title \"Alpine Ridge Clearing\"@en-AU ;
    prov:wasAttributedTo \"did:qualia:person:tim\" ;
    env:maturityLevel env:FieldObserved ;
    lic:usageFramework \"https://github.com/mediaprophet/license\" ;
    env:floraTraits [
        env:canopy \"PendulousFalcateLanceolate\" ;
        env:leafOptics \"DoubleSidedAlphaCutoutTranslucency\" ;
        env:bark \"SmoothRibboningMottled\" ;
    ] ;
    env:taxon \"Eucalyptus pauciflora\" ;
    env:fauna \"Macropus giganteus\" ;
    env:bioClass \"46,XY\" ;
    env:bioClass \"46,XX\" ;
    env:languageTag \"@en-AU\" ;
    fauna:behaviouralModel <https://qualia.org/models/AlpineRidgeClearing#eastern-grey-mob.p64> ;
}
";

fn derive_boxed_mldsa65(
    seed_byte: u8,
    branch: VaultBranch,
    sub: u64,
    ctx: &[u8],
) -> (Box<ExpandedSigningKey<MlDsa65>>, Box<MlDsaVerifyingKey<MlDsa65>>) {
    let (sk, vk) = VaultMasterSeed::from_bytes([seed_byte; 32]).derive_mldsa65_keypair(branch, sub, ctx);
    (Box::new(sk), Box::new(vk))
}

fn build_alpine_scene(idx: usize) -> SceneIrDocument {
    let from_blender = idx % 2 == 1;
    let snow_gum = SceneIrNode {
        id: "snow_gum_hero".into(), position: [0.0, 2.0, 0.0], euler_xyz: Some([0.05, 0.35, 0.0]),
        quat_xyzw: [0.0, 0.0, 0.0, 1.0], scale: [1.0, 1.0, 1.0],
        aabb_min: [-1.5, 0.5, -1.5], aabb_max: [1.5, 3.5, 1.5],
        emf_tensor: [0.22, 0.70, 0.91, 0.03, 1480.0, 0.16, 4.1, 294.0],
        asset_uri: "qualia://assets/eucalyptus_pauciflora.m64".into(),
        ontology_uri: "http://purl.obolibrary.org/obo/NCBITaxon_87675".into(),
        inline_vertex_count: 0, normal_sign: None,
        biological_class: Some("46,XY".into()), taxon_or_species: Some("Eucalyptus pauciflora".into()),
        morphology_traits: vec![
            "PendulousFalcateLanceolate".into(), "DoubleSidedAlphaCutoutTranslucency".into(),
            "SmoothRibboningMottled".into(),
        ],
        rdf_types: vec!["biosphere:AngiospermTree".into()], joint_limits: vec![],
    };
    let eastern_grey_mob = SceneIrNode {
        id: "eastern_grey_mob".into(), position: [4.0, 1.0, 2.0], euler_xyz: Some([0.0, 0.25, 0.0]),
        quat_xyzw: [0.0, 0.0, 0.0, 1.0], scale: [1.0, 1.0, 1.0],
        aabb_min: [3.2, 0.0, 1.2], aabb_max: [4.8, 2.0, 2.8],
        emf_tensor: [0.35, 0.55, 0.95, 0.02, 3470.0, 0.45, 5.0, 309.15],
        asset_uri: "qualia://assets/macropus_giganteus.hmc".into(),
        ontology_uri: "http://purl.obolibrary.org/obo/NCBITaxon_9317".into(),
        inline_vertex_count: 0, normal_sign: None,
        biological_class: Some("46,XX".into()), taxon_or_species: Some("Macropus giganteus".into()),
        morphology_traits: vec![], rdf_types: vec!["biosphere:MarsupialMammal".into()],
        joint_limits: vec![],
    };
    SceneIrDocument {
        schema_version: "qualia.scene_ir/v1".into(),
        scene_id: format!("alpine_ridge_clearing_{idx:02}"),
        source_kind: if from_blender { ScaffoldSourceKind::BlenderHeadlessBpy } else { ScaffoldSourceKind::ThreeJsPlaywright },
        maturity: EpistemicMaturity::DraftScaffold,
        author_id: "did:qualia:person:tim".into(),
        source_uri: format!("qualia://scaffolds/alpine_ridge_{idx:02}.json"),
        license_uri: "https://github.com/mediaprophet/license".into(),
        coordinate_system: if from_blender { "z_up_blender".into() } else { "y_up_etalon".into() },
        behavioural_model_uri: ALPINE_MODEL_URI.into(),
        lod_policy: "env:MatryoshkaProgressiveLoD".into(),
        teacher_cot: Some("Loaded THREE.Mesh via WebGLRenderer inside document.body and requestAnimationFrame loop.".into()),
        requested_eucalyptus_cohort: true,
        requested_biological_classes: vec!["46,XY".into(), "46,XX".into()],
        nodes: vec![snow_gum, eastern_grey_mob],
        cohorts: vec![SceneIrCohort {
            cohort_id: 2, name: "snow_gum_cohort".into(), diameter_min_m: 0.015, diameter_max_m: 0.060,
            matter_id: 4, asset_uri: "qualia://assets/snow_gum_canopy.m64".into(),
            taxon_uri: "http://purl.obolibrary.org/obo/NCBITaxon_87675".into(),
            traits: vec!["PendulousFalcateLanceolate".into()], wind_coupled: true,
        }],
        lights: vec![SceneIrLight {
            id: "solar_key".into(), position: [10.0, 20.0, 10.0], direction: [-0.4, -0.8, -0.4],
            color_rgb: [1.0, 0.97, 0.92], irradiance_wm2: 950.0, decay: 2,
        }],
        pulse_rules: vec![
            SceneIrPulseRule {
                name: "ridge_breeze".into(), mode: "aura".into(), target_cohort_id: 2,
                origin: [0.0, 3.0, 0.0], influence_radius: 35.0, wind_vector: [3.2, 0.1, 0.4],
                gust_hz: 0.65, phase_rad: 0.0,
            },
            SceneIrPulseRule {
                name: "gust_front".into(), mode: "pulse".into(), target_cohort_id: 2,
                origin: [2.0, 3.0, 0.0], influence_radius: 18.0, wind_vector: [6.0, 0.2, 1.0],
                gust_hz: 1.4, phase_rad: 1.57,
            },
        ],
    }
}

fn make_verified_energy_receipt(kwh: u64, cert: [u8; 32]) -> (TransactionMicroLedger, u128) {
    let mj = kwh * MILLIJOULES_PER_KWH;
    let floor = compute_base_resource_floor_units(
        mj, 6_500, EnergySourceClass::TimeMatchedGridRenewable, 0, 0,
    ).unwrap();
    let mut ledger = TransactionMicroLedger {
        microledger_id: [0u8; 32], parent_accumulator_root: [0x11u8; 32],
        expended_millijoules: mj, exergy_recovered_bps: 6_500,
        energy_source_class: EnergySourceClass::TimeMatchedGridRenewable as u8,
        facet_status_mask: 0, coarse_bioregion_cb_usri: 0x0042_0001,
        base_resource_floor_units: LeU128::from_u128(floor),
        nominal_utility_units: LeU128::from_u128(floor),
        domain_ontology_qhash: 0x55AA_1234, granular_cert_blake3: cert,
        attestation_epoch_tai64n: TEST_EPOCH,
    };
    ledger.microledger_id = compute_microledger_id(&ledger);
    (ledger, floor)
}

#[test]
fn test_p64_v5_abi_layouts() {
    assert_eq!((size_of::<InstanceState64>(), align_of::<InstanceState64>()), (64, 64));
    assert_eq!((size_of::<ActiveCue64>(), align_of::<ActiveCue64>()), (64, 64));
    assert_eq!((size_of::<P64CartridgeManifestHeader>(), align_of::<P64CartridgeManifestHeader>()), (224, 8));
    assert_eq!((size_of::<SymbolicBusFrame>(), align_of::<SymbolicBusFrame>()), (152, 8));
    assert_eq!((size_of::<HostResidencySlot>(), align_of::<HostResidencySlot>()), (64, 8));
    assert_eq!((size_of::<MatryoshkaPrefetchPlan>(), align_of::<MatryoshkaPrefetchPlan>()), (32, 8));
    assert_eq!((size_of::<SeedEpisodeMeta>(), align_of::<SeedEpisodeMeta>()), (48, 8));
    assert_eq!((size_of::<OrthogonalBasisDescriptor>(), align_of::<OrthogonalBasisDescriptor>()), (80, 8));
    assert_eq!((size_of::<ContributionPoolWeights>(), align_of::<ContributionPoolWeights>()), (16, 4));
    assert_eq!((size_of::<P64InvocationReceipt>(), align_of::<P64InvocationReceipt>()), (3_496, 8));
    assert_eq!(size_of::<NQuin>(), 48);
}

#[test]
fn test_scaffold_transpile_50_scenes_and_cross_host_scorer() {
    for idx in 0..50usize {
        let mut doc = build_alpine_scene(idx);
        let mut reference = doc.clone();
        normalize_scene_ir(&mut reference).expect("reference SceneIR normalizes");
        let out = transpile_scene_ir(&mut doc, TEST_EPOCH).expect("transpile succeeds");
        assert_eq!(out.provenance_nquins.len(), 4);
        assert!(out.vibescript.contains(ALPINE_MODEL_URI));
        assert!(out.vibescript.contains("cohort snow_gum_cohort"));
        assert!(out.vibescript.contains("direction aura ridge_breeze"));
        assert!(out.vibescript.contains("direction pulse gust_front"));
        assert!(out.think_trace.starts_with("<think>") && out.think_trace.trim_end().ends_with("</think>"));
        for bad in ["THREE.", "WebGL", "document.", "requestAnimationFrame"] {
            assert!(!out.think_trace.contains(bad) && !out.vibescript.contains(bad));
        }
        if idx <= 1 {
            let parity = run_4_view_parity_gate(&reference, &doc).expect("4-view parity passes");
            assert!(parity.all_passed && parity.thermal_sanity_passed && parity.views.len() == 4);
            assert!(parity.views.iter().all(|v| v.passed));
        }
    }

    let traits = ["PendulousFalcateLanceolate", "DoubleSidedAlphaCutoutTranslucency", "SmoothRibboningMottled"];
    let bio_classes = ["46,XY", "46,XX"];
    let langs = ["@en-AU"];
    let conifer_subs = ["Pinaceae", "Pinus", "Conifer"];
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = DomainRuleSet {
        required_botanical_traits: &traits, required_bio_class_tokens: &bio_classes,
        required_mother_tongue_tags: &langs, forbidden_substitution_tokens: &conifer_subs,
        out_of_evidence: 0, biomech_range: BiomechRange { max_posture_id: 7, max_speed_q16: 131_072 },
    };
    let emf = [
        EmfSampleBps { albedo_bps: 2_200, absorptivity_bps: 7_000, transmissivity_bps: 300 },
        EmfSampleBps { albedo_bps: 3_500, absorptivity_bps: 5_500, transmissivity_bps: 200 },
    ];
    let cue = ActiveCue64 {
        source_entity_id: 1, valid_horizon_ms: 5_000, target_posture_id: 3, cue_flags: 1,
        acoustic_call_uri_hash: q_hash("qualia://call/eastern-grey-forage"),
        locomotion_vector_q16: [65_536, 0, 8_192, 4_096], reserved: [0u8; 24],
    };

    let mut baseline: Option<(RolloutScoreReport, [u8; 32])> = None;
    for (arch, tag) in [(HostFamilyArch::Qwen4HybridGdnMoe, "Qwen4"), (HostFamilyArch::Gemma4UnifiedMoe, "Gemma 4")] {
        let text = format!("# host_arch={tag} id={}\n{CLEAN_ALPINE_ROLLOUT}", arch.as_u8());
        let t0 = Instant::now();
        let report = score_rollout(&trunk, &domain, &RolloutInput {
            text: &text, aabb_min_y_mm: 1_010, terrain_y_mm: 1_000, emf_samples: &emf, cue: Some(&cue),
        });
        assert!(t0.elapsed().as_millis() < 20);
        assert!(report.passed && report.total_bps == MAX_SCORE_BPS && report.reason_flags == 0);
        let digest = report.report_digest();
        if let Some((prev_r, prev_d)) = baseline {
            assert_eq!((report, digest), (prev_r, prev_d));
        } else {
            baseline = Some((report, digest));
        }
    }

    let js_leak_text = format!("{CLEAN_ALPINE_ROLLOUT}\nconst m = new THREE.Mesh();");
    let leak_report = score_rollout(&trunk, &domain, &RolloutInput {
        text: &js_leak_text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None,
    });
    assert!(!leak_report.passed && leak_report.js_leak_rejected && leak_report.total_bps == 0);
    assert_ne!(leak_report.reason_flags & REASON_JS_LEAK, 0);

    let ooe_domain = DomainRuleSet { out_of_evidence: 1, ..domain };
    let no_abs = score_rollout(&trunk, &ooe_domain, &RolloutInput {
        text: CLEAN_ALPINE_ROLLOUT, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None,
    });
    assert!(!no_abs.passed && no_abs.abstention_bps == 0 && (no_abs.reason_flags & REASON_MISSING_ABSTENTION) != 0);

    let with_abs_text = format!("{CLEAN_ALPINE_ROLLOUT}\nenv:status env:DraftScaffold .");
    let with_abs = score_rollout(&trunk, &ooe_domain, &RolloutInput {
        text: &with_abs_text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &[], cue: None,
    });
    assert!(with_abs.passed && with_abs.total_bps == MAX_SCORE_BPS && with_abs.abstention_bps == WEIGHT_ABSTENTION_BPS);
}

#[test]
fn test_trunks_anvil_residency_and_256_mob_ethology() {
    let mut counts = [0usize; 4];
    for i in 0..SEED_CORPUS_COUNT {
        let ep = seed_episode_meta(i).expect("episode present");
        counts[(EpisodeCategory::from_u8(ep.category).unwrap().as_u8() - 1) as usize] += 1;
    }
    assert_eq!((SEED_CORPUS_COUNT, counts), (1_500, [600, 350, 300, 250]));
    assert!(seed_episode_meta(SEED_CORPUS_COUNT).is_none());
    let corpus_root = compute_seed_corpus_root();
    assert_ne!(corpus_root, [0u8; 32]);

    let (iss_sk, iss_vk) = derive_boxed_mldsa65(0x64, VaultBranch::EsgsAndCommons, 5, b"p64-trunks");
    let (_, rogue_vk) = derive_boxed_mldsa65(0x99, VaultBranch::MutualCredit, 5, b"rogue");
    let iss_pin = issuer_pk_digest_of(&iss_vk);
    let qwen4_bb = *blake3::hash(b"host:qwen4-35b-a3b:v5").as_bytes();
    let gemma4_bb = *blake3::hash(b"host:gemma4-26b-a4b:v5").as_bytes();
    let rules_sha = *blake3::hash(b"p64-fundamentals-rules.n3").as_bytes();
    let compiled = Box::new(compile_fundamentals_trunks(qwen4_bb, gemma4_bb, rules_sha, &iss_sk, TEST_EPOCH).unwrap());
    assert_eq!(compiled.qwen4.header.cbor_ld_knowledge_q42_sha256, corpus_root);
    assert_eq!(compiled.gemma4.header.cbor_ld_knowledge_q42_sha256, corpus_root);
    assert_eq!(compiled.qwen4.header.shacl_n3_rules_q42_sha256, rules_sha);
    assert_eq!(compiled.gemma4.header.shacl_n3_rules_q42_sha256, rules_sha);
    assert_ne!(compiled.qwen4.basis.basis_sha256, compiled.gemma4.basis.basis_sha256);
    verify_p64_cartridge_manifest(&compiled.qwen4.header, &compiled.qwen4.signature, &iss_vk, &iss_pin).unwrap();
    verify_p64_cartridge_manifest(&compiled.gemma4.header, &compiled.gemma4.signature, &iss_vk, &iss_pin).unwrap();
    assert_eq!(
        verify_p64_cartridge_manifest(&compiled.qwen4.header, &compiled.qwen4.signature, &rogue_vk, &iss_pin),
        Err(P64Error::IssuerKeyMismatch)
    );

    let mut sched = Box::new(AnvilP64ResidencyScheduler::<16>::new(
        NodeProfile64::empty(), P64ResidencyPhase::AuthoringAndDeepResearch, 64 * GIB, 32 * GIB, 128 * GIB,
    ));
    assert_eq!(sched.mount_slot(1, P64SlotKind::AuthoringHostLarge, P64MemoryTier::HotDeviceVram, 20 * GIB, [0; 4]), Ok(P64MemoryTier::HotDeviceVram));
    assert_eq!(sched.mount_slot(2, P64SlotKind::AuthoringHostLarge, P64MemoryTier::HotDeviceVram, 18 * GIB, [0; 4]), Err(ResidencyError::MultipleLargeHostsForbidden));
    assert_eq!(sched.mount_slot(3, P64SlotKind::AdapterStack, P64MemoryTier::HotDeviceVram, 128 * MIB, [0; 4]), Ok(P64MemoryTier::HotDeviceVram));
    assert_eq!(sched.mount_slot(4, P64SlotKind::NgramShard, P64MemoryTier::ColdNvmeMmap, 12 * GIB, [0; 4]), Ok(P64MemoryTier::ColdNvmeMmap));
    assert_eq!(sched.transition_to_live_simulation(true), Ok(1));
    assert_eq!((sched.phase(), sched.get_slot(1).unwrap().memory_tier()), (P64ResidencyPhase::Live10dSimulation, Some(P64MemoryTier::WarmHostRamMmap)));
    assert_eq!(sched.mount_slot(5, P64SlotKind::AuthoringHostLarge, P64MemoryTier::HotDeviceVram, 16 * GIB, [0; 4]), Err(ResidencyError::LargeHostForbiddenInLiveSim));
    let lod_offsets = compiled.qwen4.header.matryoshka_lod_offsets;
    assert_eq!(sched.mount_slot(6, P64SlotKind::BehaviouralMicroModel, P64MemoryTier::HotDeviceVram, 300 * MIB, lod_offsets), Ok(P64MemoryTier::HotDeviceVram));

    let p3 = AnvilP64ResidencyScheduler::<16>::plan_matryoshka_prefetch(95_000, 2_000, &lod_offsets);
    let p2 = AnvilP64ResidencyScheduler::<16>::plan_matryoshka_prefetch(85_000, 4_000, &lod_offsets);
    let p1 = AnvilP64ResidencyScheduler::<16>::plan_matryoshka_prefetch(35_000, 4_000, &lod_offsets);
    let p0 = AnvilP64ResidencyScheduler::<16>::plan_matryoshka_prefetch(15_000, 3_000, &lod_offsets);
    assert_eq!((p3.recommended_lod, p3.requires_nvme_prefetch), (3, 0));
    assert_eq!((p2.recommended_lod, p2.start_offset, p2.slice_len, p2.requires_nvme_prefetch), (2, 15 * MIB, 33 * MIB, 1));
    assert_eq!((p1.recommended_lod, p1.start_offset, p1.slice_len, p1.requires_nvme_prefetch), (1, 48 * MIB, 80 * MIB, 1));
    assert_eq!((p0.recommended_lod, p0.start_offset, p0.slice_len, p0.requires_nvme_prefetch, p0.lookahead_ms), (0, 128 * MIB, 172 * MIB, 1, 2_500));

    let limits = BiomechanicalLimits { max_posture_id: 7, max_speed_q16: 131_072, max_turn_q16: 65_536, max_accel_q16: 32_768 };
    let mut mob = Box::new(EthologyMobScheduler::<256, 64>::new(compiled.qwen4.header.cartridge_sha256, limits).unwrap());
    for id in 0u64..256 {
        let state = InstanceState64 {
            entity_nquin_id: id + 1, kinematic_regime: (id % 4) as u16, active_lod_tier: 3, state_flags: 1,
            vigilance_arousal_f16: [q15_to_f16_bits(16_384), 0, 0, 0], physiological_state_f16: [0; 6],
            recurrent_digest: [id as u8; 32],
        };
        assert_eq!(mob.spawn_individual(state).unwrap(), id as usize);
    }
    assert_eq!(mob.active_count(), 256);
    let cue = ActiveCue64 {
        source_entity_id: 1, valid_horizon_ms: 5_000, target_posture_id: 3, cue_flags: 1,
        acoustic_call_uri_hash: q_hash("qualia://call/eastern-grey-alert"),
        locomotion_vector_q16: [64_000, 32_000, 16_000, 8_000], reserved: [0u8; 24],
    };
    mob.enqueue_async_cue(cue, 0).unwrap();
    assert!(matches!(mob.enqueue_async_cue(cue, 1_500), Err(EthologyError::CueRateViolation { .. })));
    assert_eq!(mob.drain_next_cue_to_individual(), Some(0));
    for _ in 0..125 { mob.step_kinematics_60hz(KINEMATIC_TICK_MS); } // 2_000 ms / 5_000 ms
    assert_eq!(mob.current_kinematic_q16(0), Some([25_600, 12_800, 6_400, 3_200]));
    for _ in 0..188 { mob.step_kinematics_60hz(KINEMATIC_TICK_MS); } // clamped at 5_000 ms
    assert_eq!(mob.current_kinematic_q16(0), Some([64_000, 32_000, 16_000, 8_000]));
    mob.enqueue_async_cue(cue, 5_000).unwrap();
    let (saved_digest, saved_vigilance) = (mob.individual(0).unwrap().recurrent_digest, mob.individual(0).unwrap().vigilance_arousal_f16);
    mob.apply_lod_transition(0, 0).unwrap();
    assert_eq!((mob.individual(0).unwrap().active_lod_tier, mob.individual(0).unwrap().recurrent_digest, mob.individual(0).unwrap().vigilance_arousal_f16), (0, saved_digest, saved_vigilance));

    let ep_nquin = seed_episode_meta(0).unwrap().to_nquin(TEST_EPOCH);
    let diff_digest = *blake3::hash(b"vibe:diff:alpine-mob").as_bytes();
    let hop1 = SymbolicBusFrame::new(ep_nquin, diff_digest, cue, HostFamilyArch::Gemma4UnifiedMoe, HostFamilyArch::Qwen4HybridGdnMoe, SymbolicFrameKind::CompositeBundle);
    let rx1 = SymbolicBusFrame::from_le_bytes(&hop1.to_le_bytes());
    rx1.validate().unwrap();
    let hop2 = SymbolicBusFrame::new(rx1.decode_nquin(), rx1.vibe_ast_diff_digest, rx1.decode_cue(), HostFamilyArch::Qwen4HybridGdnMoe, HostFamilyArch::QualiaMicroP64, SymbolicFrameKind::EthologyCue);
    let rx2 = SymbolicBusFrame::from_le_bytes(&hop2.to_le_bytes());
    rx2.validate().unwrap();
    assert_eq!((rx2.decode_nquin(), rx2.decode_cue(), rx2.source_host_arch, rx2.target_host_arch), (ep_nquin, cue, HostFamilyArch::Qwen4HybridGdnMoe.as_u8(), HostFamilyArch::QualiaMicroP64.as_u8()));
}

#[test]
fn test_icescr_art15_remuneration_reforge_and_branch4_escrow() {
    let (iss_sk, iss_vk) = derive_boxed_mldsa65(0x55, VaultBranch::EsgsAndCommons, 1, b"p64-remun");
    let iss_pin = issuer_pk_digest_of(&iss_vk);
    let np_cred = Box::new(BlindedExemptCredential::sign(
        LicenseCallerClass::NaturalPerson, [0x22u8; 32], 1_700_000_000, 1_900_000_000, [0x33u8; 32], &iss_sk,
    ).unwrap());
    let exempt_dec = evaluate_agent_obligation(
        P64AgentObligationClass::NaturalPerson, Some(&np_cred), &[iss_pin], TEST_EPOCH, LeU128::from_u64(50_000),
    ).unwrap();
    assert_eq!((exempt_dec.exempt_zero_fee, exempt_dec.obligation_due, exempt_dec.receipt_flags), (true, LeU128::ZERO, RECEIPT_FLAG_EXEMPT_ZERO_FEE));
    let exempt_receipt = Box::new(sign_invocation_receipt(&InvocationReceiptDraft {
        cartridge_sha256: [0xC4u8; 32], obligation_due: LeU128::ZERO, pool_splits: [LeU128::ZERO; 4],
        u_p64: 120, u_q42: 40, epoch: TEST_EPOCH, nonce: 1, host_tier_id: ComputeWeightTier::Mid4b12b.as_u8(),
        recoupment_phase: RecoupmentPhase::ActiveRecoupment.as_u8(), flags: exempt_dec.receipt_flags,
    }, &iss_sk).unwrap());
    verify_invocation_receipt_pinned(&exempt_receipt, &iss_vk, &iss_pin).unwrap();

    let u_p64 = compute_u_p64(&[
        SpecialistActivationSpan { tokens_or_cues: 50, alpha_bps: 10_000, tier: ComputeWeightTier::Mid4b12b },
        SpecialistActivationSpan { tokens_or_cues: 5, alpha_bps: 5_000, tier: ComputeWeightTier::Moe26b35bActive },
    ]).unwrap();
    let u_q42 = compute_u_q42(
        &Q42LineageUsage { nquins_resolved: 60, n3_rules_fired: 20, hmc_media_uris_cited: 4 },
        &Q42LineageWeights { nquin_weight: 1, n3_rule_weight: 2, hmc_media_uri_weight: 5 },
    ).unwrap();
    assert_eq!((u_p64, u_q42), (880, 120));
    let pool_weights = ContributionPoolWeights::new(4_000, 2_000, 1_500, 2_500).unwrap();

    let (qwen4_bb, gemma4_bb) = ([0x40u8; 32], [0x44u8; 32]);
    let mut ledger = Box::new(CartridgeRecoupmentLedger::<8, 4>::new(CartridgeLedgerConfig {
        cartridge_sha256: [0xC4u8; 32], initial_host_backbone_sha256: qwen4_bb, recoupment_cap_units: 1_500,
        thermodynamic_and_effort_floor_per_unit: LeU128::from_u64(100), commons_maintenance_rate_per_unit: LeU128::from_u64(10),
    }).unwrap());
    let inv1 = ledger.record_commercial_invocation([0xB1u8; 32], 1, u_p64, u_q42, LeU128::from_u64(100)).unwrap();
    assert_eq!((inv1.phase_before, inv1.phase_after, inv1.total_fee.to_u128(), inv1.remaining_cap_units), (RecoupmentPhase::ActiveRecoupment, RecoupmentPhase::ActiveRecoupment, 100_000, 500));
    let inv2 = ledger.record_commercial_invocation([0xB1u8; 32], 2, u_p64, u_q42, LeU128::from_u64(100)).unwrap();
    assert_eq!((inv2.phase_before, inv2.phase_after, inv2.phase1_units, inv2.phase2_units, inv2.total_fee.to_u128(), inv2.receipt_flags), (RecoupmentPhase::ActiveRecoupment, RecoupmentPhase::CommonsMaintenance, 500, 500, 55_000, RECEIPT_FLAG_CAP_STRADDLED));
    let inv3 = ledger.record_commercial_invocation([0xB1u8; 32], 3, u_p64, u_q42, LeU128::ZERO).unwrap();
    assert_eq!((inv3.phase1_units, inv3.phase2_units, inv3.total_fee.to_u128()), (0, 1_000, 10_000));

    let (energy_receipt, floor) = make_verified_energy_receipt(10, [0xE1u8; 32]);
    assert_eq!(floor, 3_850);
    assert_eq!(ledger.apply_host_reforge_delta(gemma4_bb, floor as u64 - 1, 500, 1, &energy_receipt), Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt));
    let reforge = ledger.apply_host_reforge_delta(gemma4_bb, floor as u64, 500, 1, &energy_receipt).unwrap();
    assert_eq!((reforge.prev_host_backbone_sha256, reforge.new_host_backbone_sha256, reforge.energy_microledger_id), (qwen4_bb, gemma4_bb, energy_receipt.microledger_id));
    assert_eq!((ledger.recoupment_cap_units(), ledger.cumulative_recouped_units(), ledger.remaining_cap_units(), ledger.phase()), (5_850, 1_500, 4_350, RecoupmentPhase::ActiveRecoupment));

    let splits = split_four_class_pool(inv2.total_fee, &pool_weights).unwrap();
    assert_eq!(splits.map(LeU128::to_u128), [22_000, 11_000, 8_250, 13_750]);
    let receipt = Box::new(sign_invocation_receipt(&InvocationReceiptDraft {
        cartridge_sha256: [0xC4u8; 32], obligation_due: inv2.total_fee, pool_splits: splits,
        u_p64, u_q42, epoch: TEST_EPOCH, nonce: 2, host_tier_id: ComputeWeightTier::Mid4b12b.as_u8(),
        recoupment_phase: inv2.phase_after.as_u8(), flags: inv2.receipt_flags,
    }, &iss_sk).unwrap());
    verify_invocation_receipt_pinned(&receipt, &iss_vk, &iss_pin).unwrap();

    let dta = DoubleTaxAgreementRate {
        source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1_000,
        non_royalty_rwt_bps: 0, indirect_tax_b2c_bps: 1_000, has_treaty: true,
    };
    let ex_plan = to_settlement_tax_plan(&exempt_receipt, &dta, false).unwrap();
    assert_eq!((ex_plan.verdict, ex_plan.net_principal_micro_units, ex_plan.tax_escrow_withholding_units), (JurisdictionalVerdict::Permitted, LeU128::ZERO, LeU128::ZERO));
    let plan = to_settlement_tax_plan(&receipt, &dta, false).unwrap();
    assert_eq!((plan.verdict, plan.net_principal_micro_units.to_u128(), plan.non_royalty_carriage_units.to_u128(), plan.tax_escrow_withholding_units.to_u128(), plan.tax_escrow_indirect_units.to_u128()), (JurisdictionalVerdict::Permitted, 37_125, 13_750, 4_125, 5_500));

    let mut vault = Box::new(Branch4FiscalEscrowVault::<8, 4>::new());
    let au_ep = RemittanceEndpoint { authority_jurisdiction_code: *b"AU-ATO\0\0", endpoint_commitment: [0xA7u8; 32] };
    assert_eq!(vault.escrow_settlement_plan(&plan, au_ep, SettlementRailMode::NativeCovenantEscrow), Err(TaxVaultError::UnpinnedRemittanceEndpoint));
    vault.pin_endpoint(au_ep).unwrap();
    let esc = vault.escrow_settlement_plan(&plan, au_ep, SettlementRailMode::NativeCovenantEscrow).unwrap();
    assert_eq!((esc.instruction.escrow_state, esc.instruction.escrowed_rwt_units.to_u128(), esc.instruction.escrowed_gst_units.to_u128(), esc.instruction.net_distributable_units.to_u128()), (EscrowState::Escrowed.as_u8(), 4_125, 5_500, 50_875));
    assert!(esc.split.verify_conservation(LeU128::from_u64(50_875)));
    assert_eq!(&esc.ql42_op_return[0..7], &[0x6A, 0x4C, 0x50, b'Q', b'L', b'4', b'2']);
    assert_eq!(esc.ql42_anchor_digest, ql42_anchor_digest(&esc.ql42_op_return));
}
