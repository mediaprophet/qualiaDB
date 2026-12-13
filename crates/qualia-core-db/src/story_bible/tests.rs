use crate::specialized_libs::computational_geometry::allocation_counter::assert_zero_alloc;
use crate::{q_hash, NQuin};

use super::*;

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
fn story_bible_ontologies_embed_cleanly_without_prohibited_vocabulary() {
    assert!(SYNTH_STORY_BIBLE_N3.contains("story:flickRatePerSecond"));
    assert!(SYNTH_STORY_BIBLE_N3.contains("705600000"));
    assert!(SYNTH_STORY_BIBLE_SHACL_N3.contains("story:VoiceLikenessConsentShape"));
    assert!(SYNTH_STORY_BIBLE_SHACL_N3.contains("story:ForbiddenOwlThingGuard"));

    let forbidden_term = concat!("sov", "ereign");
    for doc in [SYNTH_STORY_BIBLE_N3, SYNTH_STORY_BIBLE_SHACL_N3] {
        let lower = doc.to_ascii_lowercase();
        assert!(
            !lower.contains(forbidden_term),
            "human-rights vocabulary policy forbids prohibited terminology"
        );
    }
}

#[test]
fn valid_multi_audience_story_bible_audits_and_emits_quins_with_zero_heap_alloc() {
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

    // CitizenExplainer (1/3 = 333 permille quant), PractitionerTechnician (2/3 = 666 permille quant), TraumaSafe (1/4 = 250 permille quant)
    let audiences = [
        AudienceProportionalityClaim {
            preset: AudiencePresetKind::CitizenExplainer,
            _pad0: 0,
            pacing_wpm: 140,
            max_flash_millihz: 2200,
            _pad1: 0,
            retained_concept_mask_u64: 0b1011, // Nodes 0, 1 (quant), 3 -> 1/3 = 333 permille in [100, 480]
        },
        AudienceProportionalityClaim {
            preset: AudiencePresetKind::PractitionerTechnician,
            _pad0: 0,
            pacing_wpm: 165,
            max_flash_millihz: 2500,
            _pad1: 0,
            retained_concept_mask_u64: 0b0111, // Nodes 0, 1 (quant), 2 (quant) -> 2/3 = 666 permille in [450, 950]
        },
        AudienceProportionalityClaim {
            preset: AudiencePresetKind::TraumaSafe,
            _pad0: 0,
            pacing_wpm: 110,
            max_flash_millihz: 1400,
            _pad1: 0,
            retained_concept_mask_u64: 0b1011, // 1/3 = 333 permille in [50, 420]
        },
    ];

    // 24 fps = 29,400,000 flicks/frame; 2-second shot = 1,411,200,000 flicks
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
            concept_source_mask_u64: 0b1001, // References Node_Delta_Sanctuary (tainted) but stays local!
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
    assert_zero_alloc("audit_story_bible_zero_heap_valid", || {
        verdict = audit_story_bible_zero_heap(&input, &mut violations, &mut quins);
    });

    assert!(verdict.admitted);
    assert_eq!(verdict.violation_count, 0);
    assert_eq!(verdict.tainted_shot_mask_u64, 0b10);
    assert_eq!(verdict.total_duration_flicks, FLICKS_PER_SECOND * 5);
    assert_eq!(verdict.emitted_quin_count, 4);
}

#[test]
fn fail_closed_rejects_missing_mldsa87_consent_sanctuary_burst_hex_rgb_and_copyleft() {
    let project_did = q_hash("did:q42:Project_Scene_0xAA");
    let mut concepts = sample_concepts();
    // Make concept 2 depend on tainted concept 3 to test transitive Sanctuary taint closure, and taint license with copyleft
    concepts[2].parent_mask_u64 = 1 << 3;
    concepts[2].license = StoryLicenseRegime::IncompatibleCopyleftContamination;

    let bad_character = [CharacterConsentClaim {
        character_did_hash: q_hash("did:q42:Actor_001"),
        consent_scope_project_did_hash: project_did,
        depicts_living_natural_person: true,
        typed_as_owl_thing_or_artifact: true,
        qecp_ed25519_verified: true,
        qecp_ml_dsa_87_verified: false, // Single-algo classical signature is NOT enough!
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
        max_flash_millihz: 3500, // >= 3.0 Hz violates Harding duty-of-care!
        _pad1: 0,
        retained_concept_mask_u64: 0b0001, // Dropped mandatory causal Node 1!
    }];

    let bad_shot = [ShotAuditRecord {
        shot_did_hash: q_hash("did:q42:LeakingBurstShot"),
        character_did_hash: bad_character[0].character_did_hash,
        style_did_hash: bad_style[0].style_did_hash,
        start_flick: 0,
        duration_flicks: FLICKS_PER_SECOND,
        concept_source_mask_u64: 1 << 2, // Transitively tainted via concept 3!
        requests_external_cloud_burst: true,
        line_of_action_180_valid: false,
        direct_sanctuary_taint: false,
        _pad: [0; 5],
    }];

    let input = StoryProjectAuditInput {
        project_did_hash: project_did,
        flick_rate_per_second: FLICKS_PER_SECOND,
        active_arena_bytes: 4096,
        concepts: &concepts,
        characters: &bad_character,
        styles: &bad_style,
        audiences: &bad_audience,
        shots: &bad_shot,
    };

    let mut violations = [StoryBibleViolation {
        code: StoryViolationCode::SentinelArenaBudgetExceeded,
        subject_did_hash: 0,
    }; 16];
    let mut quins = [NQuin::default(); 4];

    let mut verdict = StoryBibleAuditVerdict {
        admitted: true,
        violation_count: 0,
        tainted_shot_mask_u64: 0,
        total_duration_flicks: 0,
        emitted_quin_count: 0,
    };
    assert_zero_alloc("audit_story_bible_zero_heap_rejections", || {
        verdict = audit_story_bible_zero_heap(&input, &mut violations, &mut quins);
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
