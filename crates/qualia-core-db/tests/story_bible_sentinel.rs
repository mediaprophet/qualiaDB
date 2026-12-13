//! Zero-Heap 42 MiB Prolog Sentinel Integration Verification for `qualia_core_db::story_bible`.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use qualia_core_db::story_bible::{
    AudiencePresetKind, AudienceProportionalityClaim, CausalConceptNode, CharacterConsentClaim,
    EpistemicTrack, FLICKS_PER_SECOND, SYNTH_STORY_BIBLE_N3, SYNTH_STORY_BIBLE_SHACL_N3,
    ShotAuditRecord, StoryBibleAuditVerdict, StoryBibleViolation, StoryLicenseRegime,
    StoryProjectAuditInput, StoryViolationCode, StyleEmfClaim, audit_story_bible_zero_heap,
};
use qualia_core_db::{NQuin, q_hash};

struct CountingAlloc;

static TRACKING_ENABLED: AtomicBool = AtomicBool::new(false);
static ALLOC_CALLS: AtomicUsize = AtomicUsize::new(0);
static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);

// SAFETY: Delegates directly to `std::alloc::System` while atomically counting allocations
// during guarded hot-path windows.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if TRACKING_ENABLED.load(Ordering::Relaxed) {
            ALLOC_CALLS.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        // SAFETY: Forwarded to `System::alloc` with identical `Layout`.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: Forwarded to `System::dealloc` with matching pointer and `Layout`.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static GLOBAL_ALLOC: CountingAlloc = CountingAlloc;

fn assert_zero_heap_window<F: FnOnce()>(label: &str, f: F) {
    ALLOC_CALLS.store(0, Ordering::SeqCst);
    ALLOC_BYTES.store(0, Ordering::SeqCst);
    TRACKING_ENABLED.store(true, Ordering::SeqCst);
    f();
    TRACKING_ENABLED.store(false, Ordering::SeqCst);
    let calls = ALLOC_CALLS.load(Ordering::SeqCst);
    let bytes = ALLOC_BYTES.load(Ordering::SeqCst);
    assert_eq!(
        calls, 0,
        "{label}: expected 0 heap allocations inside 42 MiB Sentinel hot path, observed {calls} ({bytes} bytes)"
    );
}

fn sample_concepts() -> [CausalConceptNode; 4] {
    [
        CausalConceptNode {
            node_did_hash: q_hash("did:q42:Node_Alpha"),
            parent_mask_u64: 0,
            license: StoryLicenseRegime::QualiaAuthorMoralRightsCcByNcNd4,
            track: EpistemicTrack::Empirical,
            mandatory_core_causal: true,
            quantitative_claim: false,
            sanctuary_tainted_local_only: false,
            has_primary_citation: true,
        },
        CausalConceptNode {
            node_did_hash: q_hash("did:q42:Node_Beta_Quant"),
            parent_mask_u64: 1 << 0,
            license: StoryLicenseRegime::PermissiveCommonsPaydown1,
            track: EpistemicTrack::Empirical,
            mandatory_core_causal: true,
            quantitative_claim: true,
            sanctuary_tainted_local_only: false,
            has_primary_citation: true,
        },
        CausalConceptNode {
            node_did_hash: q_hash("did:q42:Node_Gamma_Quant2"),
            parent_mask_u64: 1 << 1,
            license: StoryLicenseRegime::UpstreamPermissiveOpen,
            track: EpistemicTrack::Empirical,
            mandatory_core_causal: false,
            quantitative_claim: true,
            sanctuary_tainted_local_only: false,
            has_primary_citation: true,
        },
        CausalConceptNode {
            node_did_hash: q_hash("did:q42:Node_Delta_Sanctuary"),
            parent_mask_u64: 1 << 0,
            license: StoryLicenseRegime::QualiaAuthorMoralRightsCcByNcNd4,
            track: EpistemicTrack::CulturalTradition,
            mandatory_core_causal: false,
            quantitative_claim: false,
            sanctuary_tainted_local_only: true,
            has_primary_citation: true,
        },
    ]
}

#[test]
fn story_bible_sentinel_end_to_end_zero_heap_and_shacl_guards() {
    assert!(SYNTH_STORY_BIBLE_N3.contains("story:flickRatePerSecond"));
    assert!(SYNTH_STORY_BIBLE_N3.contains("705600000"));
    assert!(SYNTH_STORY_BIBLE_SHACL_N3.contains("story:VoiceLikenessConsentShape"));
    assert!(SYNTH_STORY_BIBLE_SHACL_N3.contains("story:ForbiddenOwlThingGuard"));
    let forbidden_term = concat!("sov", "ereign");
    for doc in [SYNTH_STORY_BIBLE_N3, SYNTH_STORY_BIBLE_SHACL_N3] {
        assert!(!doc.to_ascii_lowercase().contains(forbidden_term));
    }

    // 1. Valid multi-audience Story Bible audit (0 heap allocations)
    let project_did = q_hash("did:q42:Project_Scene_0x55");
    let actor_did = q_hash("did:q42:Actor_001");
    let style_did = q_hash("did:q42:Style_Emf_0x55");
    let concepts = sample_concepts();

    let characters = [CharacterConsentClaim {
        character_did_hash: actor_did,
        consent_scope_project_did_hash: project_did,
        depicts_living_natural_person: true,
        typed_as_owl_thing_or_artifact: false,
        qecp_ed25519_verified: true,
        qecp_ml_dsa_87_verified: true,
        consent_revoked: false,
        _pad: [0; 3],
    }];

    let styles = [StyleEmfClaim {
        style_did_hash: style_did,
        emf_profile_uri_hash: q_hash("qualia://emf/eucalyptus-twilight-v4.emf"),
        key_illuminant_kelvin: 5778,
        uses_legacy_hex_color_truth: false,
        schema134_biophysical_valid: true,
        _pad: [0; 2],
    }];

    let audiences = [
        AudienceProportionalityClaim {
            preset: AudiencePresetKind::CitizenExplainer,
            _pad0: 0,
            pacing_wpm: 140,
            max_flash_millihz: 2200,
            _pad1: 0,
            retained_concept_mask_u64: 0b1011,
        },
        AudienceProportionalityClaim {
            preset: AudiencePresetKind::PractitionerTechnician,
            _pad0: 0,
            pacing_wpm: 165,
            max_flash_millihz: 2500,
            _pad1: 0,
            retained_concept_mask_u64: 0b0111,
        },
        AudienceProportionalityClaim {
            preset: AudiencePresetKind::TraumaSafe,
            _pad0: 0,
            pacing_wpm: 110,
            max_flash_millihz: 1400,
            _pad1: 0,
            retained_concept_mask_u64: 0b1011,
        },
    ];

    let shots = [
        ShotAuditRecord {
            shot_did_hash: q_hash("did:q42:Scene_0x55_Shot_01"),
            character_did_hash: actor_did,
            style_did_hash: style_did,
            start_flick: 0,
            duration_flicks: FLICKS_PER_SECOND * 2,
            concept_source_mask_u64: 0b0011,
            requests_external_cloud_burst: true,
            line_of_action_180_valid: true,
            direct_sanctuary_taint: false,
            _pad: [0; 5],
        },
        ShotAuditRecord {
            shot_did_hash: q_hash("did:q42:Scene_0x55_Shot_02_LocalSanctuary"),
            character_did_hash: actor_did,
            style_did_hash: style_did,
            start_flick: FLICKS_PER_SECOND * 2,
            duration_flicks: FLICKS_PER_SECOND * 3,
            concept_source_mask_u64: 0b1001,
            requests_external_cloud_burst: false,
            line_of_action_180_valid: true,
            direct_sanctuary_taint: false,
            _pad: [0; 5],
        },
    ];

    let input = StoryProjectAuditInput {
        project_did_hash: project_did,
        flick_rate_per_second: FLICKS_PER_SECOND,
        active_arena_bytes: 1024 * 1024,
        concepts: &concepts,
        characters: &characters,
        styles: &styles,
        audiences: &audiences,
        shots: &shots,
    };

    let mut violations = [StoryBibleViolation {
        code: StoryViolationCode::SentinelArenaBudgetExceeded,
        subject_did_hash: 0,
    }; 16];
    let mut quins = [NQuin::default(); 8];
    let mut verdict = StoryBibleAuditVerdict {
        admitted: false,
        violation_count: 0,
        tainted_shot_mask_u64: 0,
        total_duration_flicks: 0,
        emitted_quin_count: 0,
    };

    assert_zero_heap_window("audit_story_bible_zero_heap_valid", || {
        verdict = audit_story_bible_zero_heap(&input, &mut violations, &mut quins);
    });

    assert!(verdict.admitted);
    assert_eq!(verdict.violation_count, 0);
    assert_eq!(verdict.tainted_shot_mask_u64, 0b10);
    assert_eq!(verdict.total_duration_flicks, FLICKS_PER_SECOND * 5);
    assert_eq!(verdict.emitted_quin_count, 4);

    // 2. Fail-closed rejections (0 heap allocations)
    let mut bad_concepts = sample_concepts();
    bad_concepts[2].parent_mask_u64 = 1 << 3;
    bad_concepts[2].license = StoryLicenseRegime::IncompatibleCopyleftContamination;

    let bad_character = [CharacterConsentClaim {
        character_did_hash: actor_did,
        consent_scope_project_did_hash: project_did,
        depicts_living_natural_person: true,
        typed_as_owl_thing_or_artifact: true,
        qecp_ed25519_verified: true,
        qecp_ml_dsa_87_verified: false,
        consent_revoked: false,
        _pad: [0; 3],
    }];

    let bad_style = [StyleEmfClaim {
        style_did_hash: q_hash("did:q42:BadHexStyle"),
        emf_profile_uri_hash: 0,
        key_illuminant_kelvin: 5500,
        uses_legacy_hex_color_truth: true,
        schema134_biophysical_valid: false,
        _pad: [0; 2],
    }];

    let bad_audience = [AudienceProportionalityClaim {
        preset: AudiencePresetKind::EarlyChildhood,
        _pad0: 0,
        pacing_wpm: 110,
        max_flash_millihz: 3500,
        _pad1: 0,
        retained_concept_mask_u64: 0b0001,
    }];

    let bad_shot = [ShotAuditRecord {
        shot_did_hash: q_hash("did:q42:LeakingBurstShot"),
        character_did_hash: bad_character[0].character_did_hash,
        style_did_hash: bad_style[0].style_did_hash,
        start_flick: 0,
        duration_flicks: FLICKS_PER_SECOND,
        concept_source_mask_u64: 1 << 2,
        requests_external_cloud_burst: true,
        line_of_action_180_valid: false,
        direct_sanctuary_taint: false,
        _pad: [0; 5],
    }];

    let bad_input = StoryProjectAuditInput {
        project_did_hash: project_did,
        flick_rate_per_second: FLICKS_PER_SECOND,
        active_arena_bytes: 4096,
        concepts: &bad_concepts,
        characters: &bad_character,
        styles: &bad_style,
        audiences: &bad_audience,
        shots: &bad_shot,
    };

    assert_zero_heap_window("audit_story_bible_zero_heap_rejections", || {
        verdict = audit_story_bible_zero_heap(&bad_input, &mut violations, &mut quins);
    });

    assert!(!verdict.admitted);
    assert_eq!(verdict.emitted_quin_count, 0);
    let codes: Vec<StoryViolationCode> = violations[..verdict.violation_count]
        .iter()
        .map(|v| v.code)
        .collect();
    assert!(codes.contains(&StoryViolationCode::CopyleftOrUnattributedSourceRejected));
    assert!(codes.contains(&StoryViolationCode::LivingPersonTypedAsOwlThingOrArtifact));
    assert!(codes.contains(&StoryViolationCode::MissingOrSingleAlgoQecpVoiceConsent));
    assert!(codes.contains(&StoryViolationCode::LegacyHexColorTruthRejectedUseEmf));
    assert!(codes.contains(&StoryViolationCode::HardingFlashDutyOfCareExceeded3Hz));
    assert!(codes.contains(&StoryViolationCode::AudienceMissingMandatoryCausalNode));
    assert!(codes.contains(&StoryViolationCode::SanctuaryTaintedExternalBurstForbidden));
    assert!(codes.contains(&StoryViolationCode::LineOfAction180AxisViolation));
}

#[test]
fn story_bible_qecp87_vault_and_binary_q42_volumes_end_to_end() {
    use qualia_core_db::bundle::semantic_model::SemanticModelBuilder;
    use qualia_core_db::crypto::network::qecp::QecpSecretKey87;
    use qualia_core_db::story_bible::{
        CONSENT_SCOPE_LIKENESS_RENDER, CONSENT_SCOPE_VOICE_SYNTHESIS, ConceptDagCompilerNode,
        SIGNED_VOICE_CONSENT_WIRE_LEN, STORY_BRANCH_A_GRAPH, STORY_BRANCH_B_GRAPH,
        SignedVoiceConsentVaultEntry, StoryBibleCharacterEntry, StoryBibleLocationEntry,
        StoryBibleShotEntry, StoryBibleStyleEntry, StoryBibleVolumeSpec, VoiceConsentGrant,
        compile_concept_dag_to_q42_volume, compile_story_bible_to_q42_volume,
        verify_story_q42_volume,
    };

    let (sk, pk) = QecpSecretKey87::derive_from_master_seed(&[0x5A; 32], b"sentinel-voice-vault");
    let project_did = q_hash("did:q42:Project_Cotter_0x55");
    let actor_did = q_hash("did:q42:Actor_Miriam");
    let grant = VoiceConsentGrant {
        principal_did_hash: actor_did,
        character_did_hash: actor_did,
        project_did_hash: project_did,
        issued_at_unix: 1_760_000_000,
        expires_at_unix: 1_950_000_000,
        scope_flags: CONSENT_SCOPE_VOICE_SYNTHESIS | CONSENT_SCOPE_LIKENESS_RENDER,
        depicts_living_natural_person: true,
        typed_as_owl_thing_or_artifact: false,
        revoked: false,
        _pad: 0,
    };
    let signed = SignedVoiceConsentVaultEntry::sign_deterministic(&sk, grant).unwrap();
    let mut wire = [0u8; SIGNED_VOICE_CONSENT_WIRE_LEN];
    signed.encode_into(&mut wire);
    let decoded = SignedVoiceConsentVaultEntry::decode_slice(&wire).unwrap();
    let fp = pk.fingerprint32();

    let mut claim = CharacterConsentClaim {
        character_did_hash: 0,
        consent_scope_project_did_hash: 0,
        depicts_living_natural_person: false,
        typed_as_owl_thing_or_artifact: false,
        qecp_ed25519_verified: false,
        qecp_ml_dsa_87_verified: false,
        consent_revoked: true,
        _pad: [0; 3],
    };
    assert_zero_heap_window("qecp87_verify_to_consent_claim_zero_heap", || {
        claim = decoded.verify_to_consent_claim_zero_heap(
            1_800_000_000,
            CONSENT_SCOPE_VOICE_SYNTHESIS,
            Some(&fp),
        );
    });
    assert!(claim.qecp_ed25519_verified && claim.qecp_ml_dsa_87_verified && !claim.consent_revoked);

    let mut forged = decoded;
    forged.proof.mldsa87_sig[11] ^= 0x55;
    let forged_claim = forged.verify_to_consent_claim_zero_heap(
        1_800_000_000,
        CONSENT_SCOPE_VOICE_SYNTHESIS,
        Some(&fp),
    );
    assert!(forged_claim.qecp_ed25519_verified && !forged_claim.qecp_ml_dsa_87_verified);

    let concepts = vec![
        ConceptDagCompilerNode {
            concept_iri: "urn:qualia:story:concept:alpha".into(),
            parent_iris: vec![],
            citation_iri: Some("https://doi.org/10.1000/cotter-2026".into()),
            qudt_unit_iri: Some("http://qudt.org/vocab/unit/K".into()),
            branch_graph_iri: Some(STORY_BRANCH_A_GRAPH.into()),
            license: StoryLicenseRegime::PermissiveCommonsPaydown1,
            track: EpistemicTrack::Empirical,
            mandatory_core_causal: true,
            sanctuary_tainted: false,
        },
        ConceptDagCompilerNode {
            concept_iri: "urn:qualia:story:concept:beta".into(),
            parent_iris: vec!["urn:qualia:story:concept:alpha".into()],
            citation_iri: Some("https://doi.org/10.1000/cotter-2026".into()),
            qudt_unit_iri: Some("http://qudt.org/vocab/unit/K".into()),
            branch_graph_iri: Some(STORY_BRANCH_B_GRAPH.into()),
            license: StoryLicenseRegime::PermissiveCommonsPaydown1,
            track: EpistemicTrack::Empirical,
            mandatory_core_causal: false,
            sanctuary_tainted: false,
        },
    ];
    let (dag_q42, dag_rcpt) =
        compile_concept_dag_to_q42_volume("urn:qualia:story:project:cotter", &concepts, false)
            .unwrap();
    assert!(dag_rcpt.is_unified_volume && dag_rcpt.quin_count >= 9);

    let spec = StoryBibleVolumeSpec {
        project_iri: "urn:qualia:story:project:cotter".into(),
        sanctuary_restricted: false,
        concepts,
        characters: vec![StoryBibleCharacterEntry {
            character_iri: "urn:qualia:story:character:miriam".into(),
            depicts_living_natural_person: true,
            consent_grant_iri: Some("urn:qualia:consent:miriam".into()),
        }],
        styles: vec![StoryBibleStyleEntry {
            style_iri: "urn:qualia:story:style:twilight".into(),
            emf_profile_iri: "qualia://emf/twilight-v4.emf".into(),
            key_illuminant_kelvin: 5600,
        }],
        locations: vec![StoryBibleLocationEntry {
            location_iri: "urn:qualia:story:location:cotter".into(),
            crs_iri: "urn:ogc:def:crs:EPSG::7844".into(),
            aqua_profile_iri: Some("qualia://aqua/eucalyptus-blackwater".into()),
        }],
        shots: vec![StoryBibleShotEntry {
            shot_iri: "urn:qualia:story:shot:001".into(),
            character_iri: "urn:qualia:story:character:miriam".into(),
            style_iri: "urn:qualia:story:style:twilight".into(),
            location_iri: Some("urn:qualia:story:location:cotter".into()),
            start_flick: 0,
            duration_flicks: FLICKS_PER_SECOND * 2,
            concept_iris: vec!["urn:qualia:story:concept:alpha".into()],
        }],
    };
    let (bible_q42, bible_rcpt) = compile_story_bible_to_q42_volume(&spec).unwrap();
    let merged = SemanticModelBuilder::new(8 * 1024 * 1024)
        .identify_package("urn:qualia:story:package:cotter-hmc")
        .unwrap()
        .merge_q42(&dag_q42)
        .unwrap()
        .merge_q42(&bible_q42)
        .unwrap()
        .finish()
        .unwrap();
    assert!(verify_story_q42_volume(&merged, None).unwrap().quin_count >= bible_rcpt.quin_count);
}
