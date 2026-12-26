// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Wave R3-A master end-to-end integration test covering v5 ABI layouts, 50-scene SceneIR
//! transpilation -> 10,000 bps scoring & zero-float 64x64 4-view parity, dual-host trunks with
//! real SHA-256 & pinned energy receipts, Anvil residency, 256-mob ethology with LoD prefetch
//! and exact 60 Hz rational clock, ICESCR Art. 15 remuneration with signed re-forge attestations,
//! `sign_invocation_receipt_from_ledger`, `to_settlement_tax_plan_verified`, and Branch 4 escrow.

#![forbid(unsafe_code)]

use core::mem::{align_of, size_of};

use anvil_core::{
    AnvilP64ResidencyScheduler, HostResidencySlot, MatryoshkaPrefetchPlan, NodeProfile64,
    P64MemoryTier, P64ResidencyPhase, P64SlotKind, ResidencyError, GIB, MIB,
};
use ml_dsa::{ExpandedSigningKey, MlDsa65, VerifyingKey as MlDsaVerifyingKey};
use qualia_license::LicenseCallerClass;
use qualia_p64_remuneration::{
    compute_u_p64, compute_u_q42, evaluate_agent_obligation, issuer_pk_digest_of,
    sign_invocation_receipt, sign_invocation_receipt_from_ledger, to_settlement_tax_plan_verified,
    verify_invocation_receipt_pinned, BlindedExemptCredential, CartridgeLedgerConfig,
    CartridgeRecoupmentLedger, ComputeWeightTier, ContributionPoolWeights, InvocationReceiptDraft,
    P64AgentObligationClass, P64InvocationReceipt, Q42LineageUsage, Q42LineageWeights,
    RecoupmentPhase, ReforgeAttestationBundle, RemunerationError, SignedReforgeEnergyAttestation,
    SignedValidationEffortAttestation, SpecialistActivationSpan, RECEIPT_FLAG_CAP_STRADDLED,
    RECEIPT_FLAG_EXEMPT_ZERO_FEE,
};
use qualia_p64_runtime::{
    q15_to_f16_bits, verify_p64_cartridge_manifest, ActiveCue64, BiomechanicalLimits,
    EthologyError, EthologyMobScheduler, HostFamilyArch, InstanceState64,
    P64CartridgeManifestHeader, P64Error, SymbolicBusFrame, SymbolicFrameKind,
};
use qualia_p64_scorer::{
    score_rollout, BiomechRange, DomainRuleSet, EmfSampleBps, RolloutInput, RolloutScoreReport,
    TrunkRuleSet, MAX_SCORE_BPS, REASON_JS_LEAK, REASON_MISSING_ABSTENTION, WEIGHT_ABSTENTION_BPS,
};
use qualia_p64_trunks::{
    check_lora_orthogonality, compile_fundamentals_trunks, compute_seed_corpus_root,
    emit_seed_corpus_q42_bytes, seed_episode_meta, EpisodeCategory, OrthogonalBasisDescriptor,
    SeedEpisodeMeta, TrunkCompileAuth, TrunkEnergyReceipt, ACTIVE_PARAM_TIER_MOE_26B_35B,
    SEED_CORPUS_COUNT,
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
use sha2::{Digest, Sha256};
use synth_transpile::{
    normalize_scene_ir, run_4_view_parity_gate, transpile_scene_ir, EpistemicMaturity, Micro,
    ScaffoldSourceKind, SceneIrCohort, SceneIrDocument, SceneIrLight, SceneIrNode,
    SceneIrPulseRule,
};

const TEST_EPOCH: u64 = 1_800_000_000;
const ALPINE_MODEL_URI: &str = "q42://cartridges/ethology/macropus_giganteus_v1.hmc#p64";

const CLEAN_ALPINE_ROLLOUT: &str = "\
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix prov: <http://www.w3.org/ns/prov#> .
@prefix env: <https://ns.webcivics.net/qualia/environment#> .
@prefix lic: <https://ns.webcivics.net/license#> .

aura AlpineRidgeClearing : env:MultiPhysicsEnvironment {
    dcterms:title \"Alpine Ridge Clearing\"@en-AU ;
    prov:wasAttributedTo <did:qualia:person:tim> ;
    env:maturityLevel env:ComputedVerified ;
    lic:usageFramework <https://github.com/mediaprophet/license> ;
    env:floraTraits [
        env:canopy \"PendulousFalcateLanceolate\" ;
        env:leafOptics \"DoubleSidedAlphaCutoutTranslucency\" ;
        env:bark \"SmoothRibboningMottled\" ;
        env:finish \"GlaucousFinish\" ;
    ] ;
    env:taxon \"Eucalyptus pauciflora\" ;
    env:bioClass \"2n=22\" ;
    env:fauna \"Macropus giganteus\" ;
    env:faunaBioClass \"2n=16\" ;
    env:faunaTrait \"BipedalSaltatoryPentapedalWalk\" ;
    env:languageTag \"@en-AU\" ;
    fauna:behaviouralModel <q42://cartridges/ethology/macropus_giganteus_v1.hmc#p64> ;
}
";

fn sha256(bytes: &[u8]) -> [u8; 32] { Sha256::digest(bytes).into() }

fn derive_boxed_mldsa65(
    seed_byte: u8, branch: VaultBranch, sub: u64, ctx: &[u8],
) -> (Box<ExpandedSigningKey<MlDsa65>>, Box<MlDsaVerifyingKey<MlDsa65>>) {
    let (sk, vk) = VaultMasterSeed::from_bytes([seed_byte; 32]).derive_mldsa65_keypair(branch, sub, ctx);
    (Box::new(sk), Box::new(vk))
}

fn build_alpine_scene(idx: usize) -> SceneIrDocument {
    let from_blender = idx % 2 == 1;
    let snow_gum = SceneIrNode {
        id: "snow_gum_canopy".into(),
        position: [Micro::ZERO, Micro::from_int(2), Micro::ZERO],
        euler_xyz: Some([Micro::from_micro(50_000), Micro::from_micro(350_000), Micro::ZERO]),
        quat_xyzw: [Micro::ZERO, Micro::ZERO, Micro::ZERO, Micro::ONE],
        scale: [Micro::ONE, Micro::ONE, Micro::ONE],
        aabb_min: [Micro::from_micro(-1_500_000), Micro::from_micro(500_000), Micro::from_micro(-1_500_000)],
        aabb_max: [Micro::from_micro(1_500_000), Micro::from_micro(3_500_000), Micro::from_micro(1_500_000)],
        emf_tensor: [
            Micro::from_micro(220_000), Micro::from_micro(700_000), Micro::from_micro(910_000), Micro::from_micro(30_000),
            Micro::from_int(1480), Micro::from_micro(160_000), Micro::from_micro(4_100_000), Micro::from_int(294),
        ],
        asset_uri: "q42://hmc/flora/au/eucalyptus_pauciflora.hmc#m64".into(),
        ontology_uri: "http://purl.obolibrary.org/obo/NCBITaxon_87675".into(),
        inline_vertex_count: 0, normal_sign: None,
        biological_class: Some("2n=22".into()), taxon_or_species: Some("Eucalyptus pauciflora".into()),
        morphology_traits: vec![
            "PendulousFalcateLanceolate".into(), "DoubleSidedAlphaCutoutTranslucency".into(),
            "SmoothRibboningMottled".into(), "GlaucousFinish".into(),
        ],
        rdf_types: vec!["biosphere:AngiospermTree".into()], joint_limits: vec![],
    };
    let eastern_grey_mob = SceneIrNode {
        id: "eastern_grey_mob".into(),
        position: [Micro::from_int(4), Micro::ONE, Micro::from_int(2)],
        euler_xyz: Some([Micro::ZERO, Micro::from_micro(250_000), Micro::ZERO]),
        quat_xyzw: [Micro::ZERO, Micro::ZERO, Micro::ZERO, Micro::ONE],
        scale: [Micro::ONE, Micro::ONE, Micro::ONE],
        aabb_min: [Micro::from_micro(3_200_000), Micro::ZERO, Micro::from_micro(1_200_000)],
        aabb_max: [Micro::from_micro(4_800_000), Micro::from_int(2), Micro::from_micro(2_800_000)],
        emf_tensor: [
            Micro::from_micro(350_000), Micro::from_micro(550_000), Micro::from_micro(950_000), Micro::from_micro(20_000),
            Micro::from_int(3470), Micro::from_micro(450_000), Micro::from_int(5), Micro::from_micro(309_150_000),
        ],
        asset_uri: "q42://hmc/fauna/au/macropus_giganteus.hmc#state64".into(),
        ontology_uri: "http://purl.obolibrary.org/obo/NCBITaxon_9317".into(),
        inline_vertex_count: 0, normal_sign: None,
        biological_class: Some("2n=16".into()), taxon_or_species: Some("Macropus giganteus".into()),
        morphology_traits: vec!["BipedalSaltatoryPentapedalWalk".into()],
        rdf_types: vec!["biosphere:MarsupialMammal".into()], joint_limits: vec![],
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
        teacher_cot: Some("Normalized canopy and fauna manifolds to Etalon Y-up frame.".into()),
        language_tag: Some("en-AU".into()),
        requested_eucalyptus_cohort: true,
        requested_biological_classes: vec!["2n=22".into(), "2n=16".into()],
        nodes: vec![snow_gum, eastern_grey_mob],
        cohorts: vec![SceneIrCohort {
            cohort_id: 2, name: "snow_gum_cohort".into(),
            diameter_min_m: Micro::from_micro(15_000), diameter_max_m: Micro::from_micro(60_000),
            matter_id: 4, asset_uri: "q42://hmc/flora/au/snow_gum_canopy.m64#instances".into(),
            taxon_uri: "http://purl.obolibrary.org/obo/NCBITaxon_87675".into(),
            traits: vec!["PendulousFalcateLanceolate".into(), "GlaucousFinish".into()], wind_coupled: true,
        }],
        lights: vec![SceneIrLight {
            id: "solar_key".into(),
            position: [Micro::from_int(10), Micro::from_int(20), Micro::from_int(10)],
            direction: [Micro::from_micro(-400_000), Micro::from_micro(-800_000), Micro::from_micro(-400_000)],
            color_rgb: [Micro::ONE, Micro::from_micro(970_000), Micro::from_micro(920_000)],
            irradiance_wm2: Micro::from_int(950), decay: 2,
        }],
        pulse_rules: vec![
            SceneIrPulseRule {
                name: "ridge_breeze".into(), mode: "aura".into(), target_cohort_id: 2,
                origin: [Micro::ZERO, Micro::from_int(3), Micro::ZERO],
                influence_radius: Micro::from_int(35),
                wind_vector: [Micro::from_micro(3_200_000), Micro::from_micro(100_000), Micro::from_micro(400_000)],
                gust_hz: Micro::from_micro(650_000), phase_rad: Micro::ZERO,
            },
            SceneIrPulseRule {
                name: "gust_front".into(), mode: "pulse".into(), target_cohort_id: 2,
                origin: [Micro::from_int(2), Micro::from_int(3), Micro::ZERO],
                influence_radius: Micro::from_int(18),
                wind_vector: [Micro::from_int(6), Micro::from_micro(200_000), Micro::ONE],
                gust_hz: Micro::from_micro(1_400_000), phase_rad: Micro::from_micro(1_570_000),
            },
        ],
    }
}

fn make_verified_energy_receipt(kwh: u64, cert: [u8; 32]) -> (TransactionMicroLedger, u128) {
    let mj = kwh * MILLIJOULES_PER_KWH;
    let floor = compute_base_resource_floor_units(mj, 6_500, EnergySourceClass::TimeMatchedGridRenewable, 0, 0).unwrap();
    let mut ledger = TransactionMicroLedger {
        microledger_id: [0u8; 32], parent_accumulator_root: [0x11u8; 32],
        expended_millijoules: mj, exergy_recovered_bps: 6_500,
        energy_source_class: EnergySourceClass::TimeMatchedGridRenewable as u8, facet_status_mask: 0,
        coarse_bioregion_cb_usri: 0x0042_0001,
        base_resource_floor_units: LeU128::from_u128(floor), nominal_utility_units: LeU128::from_u128(floor),
        domain_ontology_qhash: 0x55AA_1234, granular_cert_blake3: cert, attestation_epoch_tai64n: TEST_EPOCH,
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
fn test_scaffold_transpile_50_scenes_parity_and_cross_host_scorer() {
    let traits = [
        "PendulousFalcateLanceolate", "DoubleSidedAlphaCutoutTranslucency",
        "SmoothRibboningMottled", "GlaucousFinish", "BipedalSaltatoryPentapedalWalk",
    ];
    let bio_classes = ["2n=22", "2n=16"];
    let langs = ["@en-AU"];
    let conifer_subs = ["Pinaceae", "Pinus", "Conifer"];
    let trunk = TrunkRuleSet::canonical_default(50);
    let domain = DomainRuleSet {
        required_botanical_traits: &traits, required_bio_class_tokens: &bio_classes,
        required_mother_tongue_tags: &langs, forbidden_substitution_tokens: &conifer_subs,
        out_of_evidence: 1,
        biomech_range: BiomechRange { max_posture_id: 7, max_speed_q16: 131_072, max_turn_q16: 65_536, max_accel_q16: 32_768 },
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

    for idx in 0..50usize {
        let mut doc = build_alpine_scene(idx);
        let mut reference = doc.clone();
        normalize_scene_ir(&mut reference).expect("reference SceneIR normalizes");
        let out = transpile_scene_ir(&mut doc, TEST_EPOCH).expect("transpile succeeds");
        assert_eq!(out.provenance_nquins.len(), 4);
        assert!(out.vibescript.starts_with("// Copyright (c) 2026 Timothy Charles Holborn."));
        assert!(out.vibescript.contains(ALPINE_MODEL_URI));
        assert!(out.vibescript.contains("cohort snow_gum_cohort"));
        assert!(out.vibescript.contains(&format!("aura alpine_ridge_clearing_{idx:02} : env:MultiPhysicsEnvironment")));
        assert!(out.vibescript.contains(&format!("pulse ridge_breeze -> alpine_ridge_clearing_{idx:02}")));
        assert!(out.think_trace.starts_with("<think>") && out.think_trace.trim_end().ends_with("</think>"));
        for bad in ["THREE.", "WebGL", "document.", "requestAnimationFrame", "function(", "=>"] {
            assert!(!out.think_trace.contains(bad) && !out.vibescript.contains(bad));
        }
        // Emitted VibeScript from synth-transpile MUST score 10,000 bps in qualia-p64-scorer!
        let scored = score_rollout(&trunk, &domain, &RolloutInput {
            text: &out.vibescript, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &emf, cue: Some(&cue),
        });
        assert!(scored.passed && scored.total_bps == MAX_SCORE_BPS && scored.reason_flags == 0, "idx={idx} flags={:#x}", scored.reason_flags);

        // Zero-float 64x64 4-view parity verified across ALL 50 reference scenes.
        let parity = run_4_view_parity_gate(&reference, &doc).expect("4-view parity passes");
        assert!(parity.all_passed && parity.thermal_sanity_passed && parity.views.len() == 4);
        assert!(parity.views.iter().all(|v| v.passed));
    }

    let prod_domain = DomainRuleSet { out_of_evidence: 0, ..domain };
    let mut baseline: Option<(RolloutScoreReport, [u8; 32])> = None;
    for (arch, tag) in [(HostFamilyArch::Qwen4HybridGdnMoe, "Qwen4"), (HostFamilyArch::Gemma4UnifiedMoe, "Gemma4")] {
        let text = format!("# host_arch={tag} id={}\n{CLEAN_ALPINE_ROLLOUT}", arch.as_u8());
        let report = score_rollout(&trunk, &prod_domain, &RolloutInput {
            text: &text, aabb_min_y_mm: 1_010, terrain_y_mm: 1_000, emf_samples: &emf, cue: Some(&cue),
        });
        assert!(report.passed && report.total_bps == MAX_SCORE_BPS && report.reason_flags == 0);
        let digest = report.report_digest();
        if let Some((pr, pd)) = baseline { assert_eq!((report, digest), (pr, pd)); } else { baseline = Some((report, digest)); }
    }

    let leak_report = score_rollout(&trunk, &prod_domain, &RolloutInput {
        text: &format!("{CLEAN_ALPINE_ROLLOUT}\nconst m = new THREE.Mesh();"),
        aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &emf, cue: Some(&cue),
    });
    assert!(!leak_report.passed && leak_report.js_leak_rejected && (leak_report.reason_flags & REASON_JS_LEAK) != 0);
    let no_abs = score_rollout(&trunk, &domain, &RolloutInput {
        text: CLEAN_ALPINE_ROLLOUT, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &emf, cue: Some(&cue),
    });
    assert!(!no_abs.passed && (no_abs.reason_flags & REASON_MISSING_ABSTENTION) != 0);
    let with_abs = score_rollout(&trunk, &domain, &RolloutInput {
        text: &CLEAN_ALPINE_ROLLOUT.replace("env:ComputedVerified", "env:DraftScaffold"),
        aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: &emf, cue: Some(&cue),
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
    let mut q42_sample = [[0u8; 48]; 2];
    assert_eq!(emit_seed_corpus_q42_bytes(0, &mut q42_sample, TEST_EPOCH), 2);
    let one = 1i32 << 16;
    assert_eq!(check_lora_orthogonality(&[one, 0, 0, one], 2, 2, 16), Ok(()));

    let corpus_root = compute_seed_corpus_root();
    let (iss_sk, iss_vk) = derive_boxed_mldsa65(0x64, VaultBranch::EsgsAndCommons, 5, b"p64-trunks");
    let (_, rogue_vk) = derive_boxed_mldsa65(0x99, VaultBranch::MutualCredit, 5, b"rogue");
    let iss_pin = issuer_pk_digest_of(&iss_vk);
    let (meter_sk, meter_vk) = derive_boxed_mldsa65(0x65, VaultBranch::EsgsAndCommons, 6, b"p64-meter");
    let meter_pins = [issuer_pk_digest_of(&meter_vk)];

    let qwen4_bb = sha256(b"host:qwen4-35b-a3b:v5");
    let gemma4_bb = sha256(b"host:gemma4-26b-a4b:v5");
    let rules_sha = sha256(include_bytes!("../../../core-ontologies/p64-fundamentals-rules.n3"));
    let q_row0 = [one, 0, 0, 0];
    let q_row1 = [0, one, 0, 0];
    let g_row0 = [0, 0, one, 0];
    let g_row1 = [0, 0, 0, one];
    let q_basis: [&[i32]; 2] = [&q_row0, &q_row1];
    let g_basis: [&[i32]; 2] = [&g_row0, &g_row1];
    let q_e = Box::new(TrunkEnergyReceipt::sign(qwen4_bb, corpus_root, rules_sha, TEST_EPOCH, 1_250, sha256(b"cert:q4"), &meter_sk).unwrap());
    let g_e = Box::new(TrunkEnergyReceipt::sign(gemma4_bb, corpus_root, rules_sha, TEST_EPOCH, 1_080, sha256(b"cert:g4"), &meter_sk).unwrap());
    let auth = TrunkCompileAuth {
        issuer_sk: &iss_sk, pinned_issuer_vk: &iss_vk, expected_issuer_pk_digest: &iss_pin,
        metering_authority_vk: &meter_vk, pinned_metering_pk_digests: &meter_pins,
        qwen4_energy_receipt: &q_e, gemma4_energy_receipt: &g_e,
    };
    let compiled = Box::new(
        compile_fundamentals_trunks(
            qwen4_bb, gemma4_bb, &q_basis, &g_basis, 16, 300 * MIB, rules_sha, &auth, TEST_EPOCH,
        )
        .unwrap(),
    );
    assert_eq!(compiled.qwen4.header.active_param_tier, ACTIVE_PARAM_TIER_MOE_26B_35B);
    assert_eq!(compiled.qwen4.header.active_param_tier, ComputeWeightTier::Moe26b35bActive.as_u8());
    assert_eq!(compiled.qwen4.header.cbor_ld_knowledge_q42_sha256, corpus_root);
    verify_p64_cartridge_manifest(&compiled.qwen4.header, &compiled.qwen4.signature, &iss_vk, &iss_pin).unwrap();
    assert_eq!(verify_p64_cartridge_manifest(&compiled.qwen4.header, &compiled.qwen4.signature, &rogue_vk, &iss_pin), Err(P64Error::IssuerKeyMismatch));

    let lod_offsets = compiled.qwen4.header.matryoshka_lod_offsets;
    let h5_node = NodeProfile64 { compute: anvil_core::CAP_HW_RAY_TRACING, ..NodeProfile64::empty() };
    let mut sched = Box::new(AnvilP64ResidencyScheduler::<16>::new(h5_node, P64ResidencyPhase::AuthoringAndDeepResearch, 64 * GIB, 32 * GIB, 128 * GIB));
    assert_eq!(sched.mount_slot(1, P64SlotKind::AuthoringHostLarge, P64MemoryTier::HotDeviceVram, 20 * GIB, lod_offsets), Ok(P64MemoryTier::HotDeviceVram));
    assert_eq!(sched.mount_slot(2, P64SlotKind::AuthoringHostLarge, P64MemoryTier::HotDeviceVram, 18 * GIB, lod_offsets), Err(ResidencyError::MultipleLargeHostsForbidden));
    assert_eq!(sched.transition_to_live_simulation(true), Ok(1));
    let p0 = AnvilP64ResidencyScheduler::<16>::plan_matryoshka_prefetch(1, 15_000, 3_000, &lod_offsets, lod_offsets[3]).unwrap();
    assert_eq!((p0.recommended_lod, p0.start_offset, p0.slice_len, p0.requires_nvme_prefetch, p0.lookahead_ms), (0, 128 * MIB, 172 * MIB, 1, 2_500));

    let limits = BiomechanicalLimits { max_posture_id: 7, max_speed_q16: 131_072, max_turn_q16: 65_536, max_accel_q16: 32_768 };
    let mut mob = Box::new(EthologyMobScheduler::<256, 64>::new(compiled.qwen4.header.cartridge_sha256, limits).unwrap());
    for id in 0u64..256 {
        mob.spawn_individual(InstanceState64 {
            entity_nquin_id: id + 1, kinematic_regime: (id % 4) as u16, active_lod_tier: 3, state_flags: 1,
            vigilance_arousal_f16: [q15_to_f16_bits(16_384), 0, 0, 0], physiological_state_f16: [q15_to_f16_bits(8_192), 0, 0, 0, 0, 0],
            recurrent_digest: [id as u8; 32],
        }).unwrap();
    }
    let cue = ActiveCue64 {
        source_entity_id: 1, valid_horizon_ms: 5_000, target_posture_id: 3, cue_flags: 1,
        acoustic_call_uri_hash: q_hash("qualia://call/eastern-grey-alert"),
        locomotion_vector_q16: [64_000, 32_000, 16_000, 8_000], reserved: [0u8; 24],
    };
    mob.enqueue_async_cue(cue, 0).unwrap();
    assert!(matches!(mob.enqueue_async_cue(cue, 1_500), Err(EthologyError::CueRateViolation { .. })));
    assert_eq!(mob.drain_next_cue_to_individual(), Ok(Some(0)));
    for _ in 0..120 { let _ = mob.step_kinematics_60hz_tick(); }
    assert_eq!(mob.current_kinematic_q16(0), Some([25_600, 12_800, 6_400, 3_200]));
    for _ in 0..180 { let _ = mob.step_kinematics_60hz_tick(); }
    assert_eq!(mob.current_kinematic_q16(0), Some([64_000, 32_000, 16_000, 8_000]));
    let (saved_d, saved_v, saved_p) = (mob.individual(0).unwrap().recurrent_digest, mob.individual(0).unwrap().vigilance_arousal_f16, mob.individual(0).unwrap().physiological_state_f16);
    assert!(matches!(mob.apply_lod_transition(0, 0), Err(EthologyError::LodNotPrefetched { .. })));
    mob.mark_lod_prefetched(0, 0).unwrap();
    mob.apply_lod_transition(0, 0).unwrap();
    assert_eq!((mob.individual(0).unwrap().active_lod_tier, mob.individual(0).unwrap().recurrent_digest, mob.individual(0).unwrap().vigilance_arousal_f16, mob.individual(0).unwrap().physiological_state_f16), (0, saved_d, saved_v, saved_p));

    let ep_nquin = seed_episode_meta(0).unwrap().to_nquin(TEST_EPOCH);
    let hop = SymbolicBusFrame::new(ep_nquin, sha256(b"vibe:diff"), cue, HostFamilyArch::Gemma4UnifiedMoe, HostFamilyArch::Qwen4HybridGdnMoe, SymbolicFrameKind::CompositeBundle);
    SymbolicBusFrame::from_le_bytes(&hop.to_le_bytes()).validate().unwrap();
}

#[test]
fn test_icescr_art15_remuneration_reforge_and_branch4_escrow() {
    let (iss_sk, iss_vk) = derive_boxed_mldsa65(0x55, VaultBranch::EsgsAndCommons, 1, b"p64-remun");
    let (meter_sk, meter_vk) = derive_boxed_mldsa65(0x56, VaultBranch::EsgsAndCommons, 2, b"p64-meter");
    let (val_sk, val_vk) = derive_boxed_mldsa65(0x57, VaultBranch::EsgsAndCommons, 3, b"p64-val");
    let (iss_pin, meter_pins, val_pins) = (issuer_pk_digest_of(&iss_vk), [issuer_pk_digest_of(&meter_vk)], [issuer_pk_digest_of(&val_vk)]);

    let np_cred = Box::new(BlindedExemptCredential::sign(LicenseCallerClass::NaturalPerson, [0x22u8; 32], 1_700_000_000, 1_900_000_000, [0x33u8; 32], &iss_sk).unwrap());
    let exempt_dec = evaluate_agent_obligation(P64AgentObligationClass::NaturalPerson, Some(&np_cred), &[iss_pin], TEST_EPOCH, LeU128::from_u64(50_000)).unwrap();
    assert_eq!((exempt_dec.exempt_zero_fee, exempt_dec.receipt_flags), (true, RECEIPT_FLAG_EXEMPT_ZERO_FEE));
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
    let pool_weights = ContributionPoolWeights::new(4_000, 2_000, 1_500, 2_500).unwrap();

    let (cart, qwen4_bb, gemma4_bb) = ([0xC4u8; 32], sha256(b"host:qwen4"), sha256(b"host:gemma4"));
    let mut ledger = Box::new(CartridgeRecoupmentLedger::<8, 4>::new(CartridgeLedgerConfig {
        cartridge_sha256: cart, initial_host_backbone_sha256: qwen4_bb,
        pool_weights_bps: [4_000, 2_000, 1_500, 2_500],
        host_tier: ComputeWeightTier::Mid4b12b,
        domain_ontology_qhash: 0x55AA_1234,
        recoupment_cap_units: 1_500,
        thermodynamic_and_effort_floor_per_unit: LeU128::from_u64(100), commons_maintenance_rate_per_unit: LeU128::from_u64(10),
    }).unwrap());
    let _ = ledger.record_commercial_invocation([0xB1u8; 32], 1, u_p64, u_q42, LeU128::from_u64(100)).unwrap();
    let inv2 = ledger.record_commercial_invocation([0xB1u8; 32], 2, u_p64, u_q42, LeU128::from_u64(100)).unwrap();
    assert_eq!((inv2.phase_after, inv2.total_fee.to_u128(), inv2.receipt_flags), (RecoupmentPhase::CommonsMaintenance, 55_000, RECEIPT_FLAG_CAP_STRADDLED));

    // Bind signed receipt directly to live ledger state before re-forge changes phase!
    let receipt = Box::new(sign_invocation_receipt_from_ledger(
        &ledger, &inv2, &pool_weights, [0xB1u8; 32], u_p64, u_q42, TEST_EPOCH, ComputeWeightTier::Mid4b12b, &iss_sk,
    ).unwrap());
    verify_invocation_receipt_pinned(&receipt, &iss_vk, &iss_pin).unwrap();

    let (energy_receipt, floor) = make_verified_energy_receipt(10, [0xE1u8; 32]);
    let e_att = Box::new(SignedReforgeEnergyAttestation::sign(cart, gemma4_bb, energy_receipt.microledger_id, floor as u64, &meter_sk).unwrap());
    let v_att = Box::new(SignedValidationEffortAttestation::sign(cart, gemma4_bb, energy_receipt.microledger_id, 1, 500, &val_sk).unwrap());
    let bundle = ReforgeAttestationBundle {
        energy_attestation: &e_att, metering_authority_vk: &meter_vk, pinned_metering_pk_digests: &meter_pins,
        validation_attestation: &v_att, validator_vk: &val_vk, pinned_validator_pk_digests: &val_pins,
    };
    assert_eq!(ledger.apply_host_reforge_delta(gemma4_bb, floor as u64 - 1, 500, 1, &energy_receipt, &bundle), Err(RemunerationError::ZeroOrUnverifiedEnergyReceipt));
    let _ = ledger.apply_host_reforge_delta(gemma4_bb, floor as u64, 500, 1, &energy_receipt, &bundle).unwrap();
    assert_eq!((ledger.recoupment_cap_units(), ledger.phase()), (5_850, RecoupmentPhase::ActiveRecoupment));

    let dta = DoubleTaxAgreementRate {
        source_iso3166: 36, residence_iso3166: 840, royalty_cap_bps: 1_000,
        non_royalty_rwt_bps: 0, indirect_tax_b2c_bps: 1_000, has_treaty: true,
    };
    let ex_plan = to_settlement_tax_plan_verified(&exempt_receipt, &iss_vk, &[iss_pin], &dta, false).unwrap();
    assert_eq!((ex_plan.verdict, ex_plan.net_principal_micro_units), (JurisdictionalVerdict::Permitted, LeU128::ZERO));
    let plan = to_settlement_tax_plan_verified(&receipt, &iss_vk, &[iss_pin], &dta, false).unwrap();
    assert_eq!(
        (plan.verdict, plan.net_principal_micro_units.to_u128(), plan.non_royalty_carriage_units.to_u128(),
         plan.tax_escrow_withholding_units.to_u128(), plan.tax_escrow_indirect_units.to_u128()),
        (JurisdictionalVerdict::PermittedWithTaxSplit, 37_125, 13_750, 4_125, 5_500)
    );

    let mut vault = Box::new(Branch4FiscalEscrowVault::<8, 4>::new());
    let au_ep = RemittanceEndpoint { authority_jurisdiction_code: *b"AU-ATO\0\0", endpoint_commitment: [0xA7u8; 32] };
    assert_eq!(vault.escrow_settlement_plan(&plan, au_ep, SettlementRailMode::NativeCovenantEscrow), Err(TaxVaultError::UnpinnedRemittanceEndpoint));
    vault.pin_endpoint(au_ep).unwrap();
    let esc = vault.escrow_settlement_plan(&plan, au_ep, SettlementRailMode::NativeCovenantEscrow).unwrap();
    assert_eq!((esc.instruction.escrow_state, esc.instruction.escrowed_rwt_units.to_u128(), esc.instruction.escrowed_gst_units.to_u128(), esc.instruction.net_distributable_units.to_u128()), (EscrowState::Escrowed.as_u8(), 4_125, 5_500, 50_875));
    assert!(esc.split.verify_conservation(LeU128::from_u64(50_875)));
    assert_eq!(esc.ql42_anchor_digest, ql42_anchor_digest(&esc.ql42_op_return));
}
