//! Unit tests for the live QualiaDB v1.9 N3Logic rule runtime (Rules 1–9).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0

use super::rules_eval::{match_premise_stack, StackBindings};
use super::{FactTriple, V19N3Runtime, ALL_V19_RULE_IDS};

#[test]
fn canonical_runtime_loads_all_11_v19_rules() {
    let rt = V19N3Runtime::load_canonical().expect("load canonical v1.9 N3Logic rules");
    assert_eq!(rt.rules().len(), 11);
    for expected in ALL_V19_RULE_IDS {
        assert!(
            rt.rules().iter().any(|r| r.id == expected),
            "missing expected rule {expected}"
        );
    }
}

#[test]
fn rule_1_flags_commercial_platform_coercive_capture() {
    let rt = V19N3Runtime::load_canonical().unwrap();
    let data = r#"
:megaCorp a qdb:CommercialPlatform ;
    qdb:issuesInstrument :login42 ;
    qdb:assertsOwnershipOrSameAsOver :alice .
:alice a qdb:NaturalPerson .
"#;
    let report = rt.evaluate_n3(data, false).unwrap();
    assert!(report.fired_rules.contains(&"v19_rule_1".to_string()));
    assert_eq!(report.forensic_harm_records.len(), 1);
    let harm = &report.forensic_harm_records[0];
    assert_eq!(harm.rule_id, "v19_rule_1");
    assert!(harm
        .classifications
        .contains(&"coercive-identity-capture".to_string()));
    assert!(harm.human_rights_references.contains(&"UDHR-Art6".to_string()));
    assert!(harm.required_graph_correction.is_some());
}

#[test]
fn rule_2_infers_undivided_poly_ancestral_heritage_and_dignity() {
    let rt = V19N3Runtime::load_canonical().unwrap();
    let data = r#"
:fam1 a qctx:KinshipOfLoveAndNurture ;
    qctx:unitesParent :parentA , :parentB ;
    qctx:nurturesChild :child1 .
:parentA qctx:carriesBioregionalLineage :lineageArnhem ;
    qctx:sharesCulturalHeritage :cultureTiwi .
:parentB qctx:carriesBioregionalLineage :lineageCeltic ;
    qctx:sharesCulturalHeritage :cultureGaelic .
"#;
    let report = rt.evaluate_n3(data, false).unwrap();
    assert!(report.fired_rules.contains(&"v19_rule_2".to_string()));
    assert!(report.derived_triples.contains(&FactTriple::uri(
        ":child1",
        "qctx:carriesBioregionalLineage",
        ":lineageArnhem"
    )));
    assert!(report.derived_triples.contains(&FactTriple::uri(
        ":child1",
        "qctx:carriesBioregionalLineage",
        ":lineageCeltic"
    )));
    assert!(report.derived_triples.contains(&FactTriple::uri(
        ":child1",
        "qctx:inheritsUndividedCulturalHeritage",
        ":cultureTiwi"
    )));
    assert!(report.derived_triples.contains(&FactTriple::uri(
        ":child1",
        "qctx:inheritsUndividedCulturalHeritage",
        ":cultureGaelic"
    )));
    assert!(report.derived_triples.contains(&FactTriple::uri(
        ":child1",
        "qrel:attestsInalienableNature",
        "qdb:SharedHumanDignity"
    )));
}

#[test]
fn rule_2a_flags_authoritarian_truth_arbiter_misuse() {
    let rt = V19N3Runtime::load_canonical().unwrap();
    let data = r#"
:bot7 a qtool:ProbabilisticSynthesisAssistant ;
    qtool:attemptedRole "autonomous-truth-arbiter" .
"#;
    let report = rt.evaluate_n3(data, false).unwrap();
    assert!(report.fired_rules.contains(&"v19_rule_2a".to_string()));
    assert_eq!(report.forensic_harm_records.len(), 1);
    assert!(report.forensic_harm_records[0]
        .classifications
        .contains(&"authoritarian-tool-misapplication".to_string()));
}

#[test]
fn rule_2b_detects_undeclared_coaching_and_token_maxing() {
    let rt = V19N3Runtime::load_canonical().unwrap();
    let data = r#"
:corr1 a prov:Activity ;
    prov:wasAssociatedWith :worker1 ;
    qtool:hiddenCoachingAgent :shadowCoach ;
    qtool:declaredMandate :supportTicket ;
    qtool:actualExtractionBehavior "provocative-or-derogatory-elicitation" .
"#;
    let report = rt.evaluate_n3(data, false).unwrap();
    assert!(report.fired_rules.contains(&"v19_rule_2b".to_string()));
    assert_eq!(report.forensic_harm_records.len(), 1);
    let harm = &report.forensic_harm_records[0];
    for expected in [
        "undeclared-agent-proxy-elicitation",
        "provocation-based-token-maxing",
        "mandate-purpose-creep",
    ] {
        assert!(
            harm.classifications.contains(&expected.to_string()),
            "missing classification {expected}"
        );
    }
    assert_eq!(
        harm.accountable_system_operator.as_deref(),
        Some(":shadowCoach")
    );
    assert_eq!(harm.primary_source.as_deref(), Some(":corr1"));
}

#[test]
fn rule_3_binds_utterance_token_to_contextual_sense_in_layer() {
    let rt = V19N3Runtime::load_canonical().unwrap();
    let data = r#"
:utt1 qctx:containsToken "air" ;
    qctx:hasContextFrame :frameId .
:frameId qctx:languageTag "id" ;
    qctx:temporalEpoch "2026" .
qctx:Sense_Air_IndonesianWater a qctx:ContextualLexicalSense ;
    qctx:orthographicToken "air" ;
    qctx:languageTag "id" ;
    qctx:matchesTemporalEpoch "2026" .
"#;
    let report = rt.evaluate_n3(data, false).unwrap();
    assert!(report.fired_rules.contains(&"v19_rule_3".to_string()));
    assert!(report.derived_triples.contains(&FactTriple::uri(
        ":utt1",
        "qrel:contextualSenseInLayer",
        "qctx:Sense_Air_IndonesianWater"
    )));
}

#[test]
fn rule_4_enforces_serene_hospitality_defaults_on_spatial_lens() {
    let rt = V19N3Runtime::load_canonical().unwrap();
    let data = ":lensMain a qdb:SpatialLens .";
    let report = rt.evaluate_n3(data, false).unwrap();
    assert!(report.fired_rules.contains(&"v19_rule_4".to_string()));
    assert!(report.derived_triples.contains(&FactTriple::literal(
        ":lensMain",
        "qdb:defaultSensoryProfile",
        "serene-hospitality-default"
    )));
    assert!(report.derived_triples.contains(&FactTriple::uri(
        ":lensMain",
        "qdb:requireUserControlledTimeScrubbing",
        "true"
    )));
    assert!(report.derived_triples.contains(&FactTriple::literal(
        ":lensMain",
        "qdb:preserveOneClickEscapeTo",
        "PageLens"
    )));
    assert!(report.derived_triples.contains(&FactTriple::literal(
        ":lensMain",
        "qdb:preserveOneClickEscapeTo",
        "MapLens"
    )));
}

#[test]
fn rule_5_uplifts_legacy_synthesis_requests_and_prohibits_flat_meshes() {
    let rt = V19N3Runtime::load_canonical().unwrap();
    let data = r#"
:reqAsset a synth:SynthesisRequest ;
    synth:rawRequestedType "3D asset" .
:reqScene a synth:SynthesisRequest ;
    synth:rawRequestedType "3D scene" .
"#;
    let report = rt.evaluate_n3(data, true).unwrap();
    assert!(report.fired_rules.contains(&"v19_rule_5".to_string()));
    assert!(report.derived_triples.contains(&FactTriple::literal(
        ":reqAsset",
        "synth:resolvedAcronym",
        "STEM-E"
    )));
    assert!(report.derived_triples.contains(&FactTriple::literal(
        ":reqScene",
        "synth:resolvedAcronym",
        "STEP"
    )));
    assert!(report.derived_triples.contains(&FactTriple::literal(
        ":reqAsset",
        "synth:prohibitOutputFormat",
        "model/gltf-binary"
    )));
    assert!(report.derived_triples.contains(&FactTriple::literal(
        ":reqAsset",
        "synth:prohibitOutputFormat",
        "model/obj"
    )));
}

#[test]
fn rules_6_7_8_9_derive_streaming_cohort_thermal_and_wind_coupling_directives() {
    let rt = V19N3Runtime::load_canonical().unwrap();
    let data = r#"
:lens1 a qdb:SpatialLens ;
    qdb:viewsPlace :place1 ;
    qdb:currentScaleBand "mesoscopic" .
:place1 a qdb:CharacterizedPlace ;
    qdb:containsEntity :tree1 ;
    qdb:hasEnvironmentalField :trough1 ;
    qdb:hasSolarIrradianceField :solar1 .
:trough1 a qdb:AtmosphericPressureTroughField .
:hmc1 qhmc:hasOntologicalIndex :idx1 ;
    qdb:encapsulatesPlace :place1 .
:idx1 qhmc:chunkStreamOffsetTable :chunks1 ;
    qhmc:indexesStructuralCohort :cohort1 .
:cohort1 a qhmc:StructuralCohortSelector ;
    qhmc:targetDiameterBand "branchDiameterBand" .
:inst1 a qinst:SemanticInstrument ;
    qinst:governsTraitOrPhenomenon :trough1 .
:tree1 a qdb:CharacterizedForm ;
    qdb:hasMatterProfile :m64Tree ;
    qdb:hasWaveMatterProfile :wmpTree .
:wmpTree qdb:solarBandAbsorptance 0.84 ;
    qdb:thermalLwIrEmissivity 0.94 .
:env1 a vibe:InstructiveDirectionEnvelope ;
    vibe:targetsPlaceOrCohort :place1 ;
    vibe:commandsWindRegime :wind1 .
:wind1 a qdb:CorrelatedWindField .
"#;
    let report = rt.evaluate_n3(data, false).unwrap();
    for rule_id in ["v19_rule_6", "v19_rule_7", "v19_rule_8", "v19_rule_9"] {
        assert!(
            report.fired_rules.contains(&rule_id.to_string()),
            "expected {rule_id} to fire"
        );
    }
    assert!(report.derived_triples.iter().any(|t| {
        t.predicate == "qinst:executionTarget" && t.object == "GPU_ComputeShader_SIMD_WGSL"
    }));
    assert!(report.derived_triples.contains(&FactTriple::uri(
        ":solar1",
        "qrel:couplesAbsorbedEmfToMatterState",
        ":m64Tree"
    )));
    assert!(report.derived_triples.iter().any(|t| {
        t.predicate == "qdb:couplesQacAeroAcousticsAndRefraction" && t.object == "true"
    }));
    assert!(report.derived_triples.iter().any(|t| {
        t.predicate == "qdb:couplesWaterCapillaryEmfFresnelGlint" && t.object == "true"
    }));
}

#[test]
fn benign_graph_emits_no_harm_records_and_stack_matcher_is_deterministic() {
    let rt = V19N3Runtime::load_canonical().unwrap();
    let benign = r#"
:alice a qdb:NaturalPerson .
:cred1 a qdb:IdentifierInstrument ;
    qrel:identifiesViaInstrument :alice .
:helper a qtool:ProbabilisticSynthesisAssistant ;
    qtool:attemptedRole "supportive-proposal" .
"#;
    let r1 = rt.evaluate_n3(benign, false).unwrap();
    let r2 = rt.evaluate_n3(benign, false).unwrap();
    assert!(r1.forensic_harm_records.is_empty());
    assert_eq!(r1, r2);

    // Direct zero-heap stack matcher test on Rule 4 premise.
    let rule4 = rt.rules().iter().find(|r| r.id == "v19_rule_4").unwrap();
    let facts = [FactTriple::uri(":viewA", "a", "qdb:SpatialLens")];
    let mut matches = [StackBindings::new(); 4];
    let n = match_premise_stack(&rule4.premise, &facts, &mut matches);
    assert_eq!(n, 1);
    assert_eq!(matches[0].get("?view"), Some((":viewA", false)));
}
