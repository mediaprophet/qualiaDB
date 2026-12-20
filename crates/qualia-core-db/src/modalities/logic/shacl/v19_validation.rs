//! Canonical v1.9 Lexicon, Bridge, SHACL, N3Logic & ShEx Validation Harness.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//!
//! Loads the normative `core-ontologies/v19-*.{n3,shex}` artifacts directly and
//! verifies compilation, parsing, positive conformance, and fail-closed rejection
//! of anti-capture, maturity self-attestation, and spectral-fallback violations.

use super::shacl_types::ValidationReport;
use super::turtle_shapes::validate_turtle_shapes;

/// Canonical v1.9 RDFS nomenclature lexicon (`core-ontologies/v19-nomenclature-lexicon.n3`).
pub const V19_LEXICON_N3: &str =
    include_str!("../../../../../../core-ontologies/v19-nomenclature-lexicon.n3");

/// Canonical v1.9 <-> 0.0.41.6 namespace reconciliation bridge (`core-ontologies/v19-bridge.n3`).
pub const V19_BRIDGE_N3: &str =
    include_str!("../../../../../../core-ontologies/v19-bridge.n3");

/// Canonical v1.9 SHACL validation shapes (`core-ontologies/v19-shacl-shapes.n3`).
pub const V19_SHACL_SHAPES_N3: &str =
    include_str!("../../../../../../core-ontologies/v19-shacl-shapes.n3");

/// Canonical v1.9 deterministic N3Logic rules (`core-ontologies/v19-n3logic-rules.n3`).
pub const V19_N3LOGIC_RULES_N3: &str =
    include_str!("../../../../../../core-ontologies/v19-n3logic-rules.n3");

/// Canonical v1.9 ShEx compact container schema (`core-ontologies/v19-containers.shex`).
pub const V19_CONTAINERS_SHEX: &str =
    include_str!("../../../../../../core-ontologies/v19-containers.shex");

/// Validate an N3 data graph against all canonical v1.9 SHACL shapes.
pub fn validate_v19_graph(data_n3: &str) -> Result<ValidationReport, String> {
    validate_turtle_shapes(data_n3, V19_SHACL_SHAPES_N3)
}

/// Structurally validate the v1.9 ShEx compact container schema.
///
/// Confirms balanced braces, required prefixes, canonical anti-dissociative IRIs,
/// and presence of all 4 ADR 0009 container shapes.
pub fn verify_v19_shex_containers_schema(shex: &str) -> Result<Vec<&'static str>, String> {
    let mut depth: i32 = 0;
    for line in shex.lines() {
        let stripped = line.split('#').next().unwrap_or("");
        for ch in stripped.chars() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth < 0 {
                        return Err("unbalanced '}' in ShEx container schema".into());
                    }
                }
                _ => {}
            }
        }
    }
    if depth != 0 {
        return Err("unbalanced '{' in ShEx container schema".into());
    }

    let required_shapes = [
        "<ChronicleHMCShape>",
        "<LivingPlaceSTEPShape>",
        "<LivingFormSTEMEShape>",
        "<WeaveCTHShape>",
    ];
    let mut found = Vec::with_capacity(required_shapes.len());
    for shape in required_shapes {
        if !shex.contains(shape) {
            return Err(format!("missing required ShEx shape {shape}"));
        }
        found.push(shape);
    }

    for iri in [
        "qdb:ChronicleContainer",
        "qdb:CharacterizedPlace",
        "qdb:CharacterizedForm",
        "poiesis:BiosphereModelForm",
        "poiesis:EngineeredTwin",
        "qdb:CausalTemporalWeave",
        "qhmc:hasOntologicalIndex",
        "qprod:commonsMaturityTier",
    ] {
        if !shex.contains(iri) {
            return Err(format!("missing canonical v1.9 IRI {iri} in ShEx schema"));
        }
    }

    if shex.contains("owl:sameAs") || shex.contains("owl:Thing") {
        return Err("ShEx container schema must not reference owl:sameAs or owl:Thing".into());
    }

    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modalities::logic::n3_parser::{N3Event, N3Parser, Term};
    use crate::modalities::logic::shacl::turtle_shapes::shapes_from_turtle;

    #[test]
    fn v19_shacl_shapes_compile_cleanly() {
        let compiled = shapes_from_turtle(V19_SHACL_SHAPES_N3)
            .expect("v19-shacl-shapes.n3 must compile without errors");
        assert!(
            compiled.len() >= 40,
            "expected >= 40 compiled property/node constraints across all 15+ v1.9 shapes, got {}",
            compiled.len()
        );
        // Verify owl:Thing is only inside the dedicated sh:not target shape (ignoring sh:message prose).
        for line in V19_SHACL_SHAPES_N3.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('#')
                || trimmed.starts_with("@prefix")
                || trimmed.starts_with("sh:message")
            {
                continue;
            }
            if trimmed.contains("owl:Thing") {
                assert_eq!(
                    trimmed, "sh:class owl:Thing .",
                    "owl:Thing may appear strictly inside qdb:NotOwlThingShape: {trimmed}"
                );
            }
        }
    }

    #[test]
    fn v19_lexicon_bridge_and_n3logic_rules_parse_cleanly() {
        // 1. Lexicon parses cleanly with zero owl:sameAs or owl:Thing.
        let mut lex_triples = 0usize;
        let mut lex_parser = N3Parser::new(V19_LEXICON_N3);
        lex_parser
            .parse_all(|ev| {
                if let N3Event::StaticTriple(_) = ev {
                    lex_triples += 1;
                }
                Ok(())
            })
            .expect("v19-nomenclature-lexicon.n3 must parse cleanly");
        assert!(lex_triples > 100, "expected >100 triples in lexicon");
        assert!(!V19_LEXICON_N3.contains("owl:sameAs"));
        assert!(!V19_LEXICON_N3.contains("owl:Thing"));

        // 2. Bridge parses cleanly and declares qinst:SemanticInstrument rdfs:subClassOf si:SemanticInstrument.
        let mut found_si_bridge = false;
        let mut bridge_parser = N3Parser::new(V19_BRIDGE_N3);
        bridge_parser
            .parse_all(|ev| {
                if let N3Event::StaticTriple(t) = ev {
                    if matches!(
                        (t.subject, t.predicate, t.object),
                        (
                            Term::Uri("qinst:SemanticInstrument"),
                            Term::Uri("rdfs:subClassOf"),
                            Term::Uri("si:SemanticInstrument")
                        )
                    ) {
                        found_si_bridge = true;
                    }
                }
                Ok(())
            })
            .expect("v19-bridge.n3 must parse cleanly");
        assert!(
            found_si_bridge,
            "v19-bridge.n3 must bind qinst:SemanticInstrument rdfs:subClassOf si:SemanticInstrument"
        );
        assert!(!V19_BRIDGE_N3.contains("owl:sameAs"));
        assert!(!V19_BRIDGE_N3.contains("owl:Thing"));

        // 3. All 11 deterministic N3Logic rules (1, 2, 2a, 2b, 3..9) parse cleanly.
        let mut rule_ids = Vec::new();
        let mut rules_parser = N3Parser::new(V19_N3LOGIC_RULES_N3);
        rules_parser
            .parse_all(|ev| {
                if let N3Event::LogicRule(r) = ev {
                    assert!(!r.premise.triples.is_empty(), "empty premise in {:?}", r.id);
                    assert!(
                        !r.conclusion.triples.is_empty(),
                        "empty conclusion in {:?}",
                        r.id
                    );
                    if let Some(id) = r.id {
                        rule_ids.push(id.to_string());
                    }
                }
                Ok(())
            })
            .expect("v19-n3logic-rules.n3 must parse cleanly");
        assert_eq!(rule_ids.len(), 11, "expected 11 v1.9 N3Logic rules");
        for expected in [
            "v19_rule_1",
            "v19_rule_2",
            "v19_rule_2a",
            "v19_rule_2b",
            "v19_rule_3",
            "v19_rule_4",
            "v19_rule_5",
            "v19_rule_6",
            "v19_rule_7",
            "v19_rule_8",
            "v19_rule_9",
        ] {
            assert!(
                rule_ids.iter().any(|r| r == expected),
                "missing N3Logic rule {expected}"
            );
        }
    }

    #[test]
    fn v19_shex_containers_schema_validates() {
        let shapes = verify_v19_shex_containers_schema(V19_CONTAINERS_SHEX)
            .expect("v19-containers.shex must be structurally valid");
        assert_eq!(shapes.len(), 4);
    }

    #[test]
    fn negative_owl_same_as_person_capture_rejected() {
        let bad = r#"
:alice a qdb:NaturalPerson ;
    owl:sameAs :corpLoginAccount .
"#;
        let report = validate_v19_graph(bad).expect("validate");
        assert!(
            !report.conforms,
            "owl:sameAs on qdb:NaturalPerson MUST be rejected"
        );
    }

    #[test]
    fn negative_owl_thing_on_natural_person_and_characterized_form_rejected() {
        let bad_person = r#"
:alice a qdb:NaturalPerson ;
    a owl:Thing .
"#;
        assert!(
            !validate_v19_graph(bad_person).expect("validate").conforms,
            "owl:Thing on qdb:NaturalPerson MUST be rejected"
        );

        let bad_form = r#"
:tree1 a qdb:CharacterizedForm ;
    a owl:Thing ;
    qdb:hasSpatialTensor :t1 ;
    qdb:hasMatterProfile :m1 ;
    qdb:hasProvenanceNquin :q1 ;
    qdb:epistemicAttestationLevel "primary-attested" ;
    qdb:temporalBounds "2026-01-01/2026-12-31" ;
    qprod:commonsMaturityTier qprod:M0_AgentSeededProvisionalSketch .
:t1 a qfmt:TenD_SpatialTensor .
:m1 a qfmt:M64_MatterRecord .
:q1 a qfmt:Q42_NquinGraph .
qprod:M0_AgentSeededProvisionalSketch a qprod:CommonsMaturityTier .
"#;
        assert!(
            !validate_v19_graph(bad_form).expect("validate").conforms,
            "owl:Thing on qdb:CharacterizedForm MUST be rejected"
        );
    }

    #[test]
    fn negative_probabilistic_ai_self_attestation_of_m2_m3_rejected() {
        for tier in [
            "qprod:M2_PhysicsAndPhenomenonCoupled",
            "qprod:M3_SpecialistAndCommunityAttestedBenchmark",
        ] {
            let bad = format!(
                r#"
:form1 a qdb:CharacterizedForm ;
    qdb:hasSpatialTensor :t1 ;
    qdb:hasMatterProfile :m1 ;
    qdb:hasProvenanceNquin :q1 ;
    qdb:epistemicAttestationLevel "primary-attested" ;
    qdb:temporalBounds "2026" ;
    qprod:commonsMaturityTier {tier} ;
    qprod:attestedSolelyByProbabilisticAgent true .
:t1 a qfmt:TenD_SpatialTensor .
:m1 a qfmt:M64_MatterRecord .
:q1 a qfmt:Q42_NquinGraph .
{tier} a qprod:CommonsMaturityTier .
"#
            );
            let report = validate_v19_graph(&bad).expect("validate");
            assert!(
                !report.conforms,
                "probabilistic AI self-attestation of {tier} MUST be rejected"
            );
        }
    }

    #[test]
    fn negative_m2_m3_legacy_hex_color_fallback_rejected() {
        let bad = r#"
:formHex a qdb:CharacterizedForm ;
    qdb:hasSpatialTensor :t1 ;
    qdb:hasMatterProfile :m1 ;
    qdb:hasProvenanceNquin :q1 ;
    qdb:epistemicAttestationLevel "physically-inferred" ;
    qdb:temporalBounds "2026" ;
    qprod:commonsMaturityTier qprod:M2_PhysicsAndPhenomenonCoupled ;
    qdb:usesLegacyHexColorFallback true .
:t1 a qfmt:TenD_SpatialTensor .
:m1 a qfmt:M64_MatterRecord .
:q1 a qfmt:Q42_NquinGraph .
qprod:M2_PhysicsAndPhenomenonCoupled a qprod:CommonsMaturityTier .
"#;
        let report = validate_v19_graph(bad).expect("validate");
        assert!(
            !report.conforms,
            "M2/M3 with usesLegacyHexColorFallback=true MUST be rejected"
        );
    }

    #[test]
    fn negative_eis_missing_crypto_fiduciary_or_commercial_owner_rejected() {
        let single_id = r#"
:eis1 a qdb:EnumeratedIdentityState ;
    qrel:supportedByCryptoIdentifier :id1 ;
    qrel:bindsEntityCentricDataset :ds1 ;
    qdb:stewardedByFiduciary :fid1 .
:id1 a qdb:IdentifierInstrument .
:fid1 a webizen:InformaticsFiduciary .
"#;
        assert!(!validate_v19_graph(single_id).expect("validate").conforms);

        let missing_fiduciary = r#"
:eis2 a qdb:EnumeratedIdentityState ;
    qrel:supportedByCryptoIdentifier :id1 , :id2 ;
    qrel:bindsEntityCentricDataset :ds1 .
:id1 a qdb:IdentifierInstrument .
:id2 a qdb:IdentifierInstrument .
"#;
        assert!(
            !validate_v19_graph(missing_fiduciary)
                .expect("validate")
                .conforms
        );

        let commercial_owner = r#"
:eis3 a qdb:EnumeratedIdentityState ;
    qrel:supportedByCryptoIdentifier :id1 , :id2 ;
    qrel:bindsEntityCentricDataset :ds1 ;
    qdb:stewardedByFiduciary :fid1 ;
    qdb:commercialPlatformOwner :megaCorp .
:id1 a qdb:IdentifierInstrument .
:id2 a qdb:IdentifierInstrument .
:fid1 a webizen:InformaticsFiduciary .
"#;
        assert!(
            !validate_v19_graph(commercial_owner)
                .expect("validate")
                .conforms
        );
    }

    #[test]
    fn positive_m2_m3_characterized_form_m0_sketch_and_four_way_eis_pass() {
        let valid_graph = r#"
:alice a qdb:NaturalPerson ;
    qdb:stewardedByFiduciary :fid1 .
:fid1 a webizen:InformaticsFiduciary .

:eisValid a qdb:EnumeratedIdentityState ;
    qrel:supportedByCryptoIdentifier :id1 , :id2 ;
    qrel:bindsEntityCentricDataset :ds1 ;
    qdb:stewardedByFiduciary :fid1 .
:id1 a qdb:IdentifierInstrument .
:id2 a qdb:IdentifierInstrument .

:eucalyptusM3 a qdb:CharacterizedForm ;
    qdb:hasSpatialTensor :t1 ;
    qdb:hasMatterProfile :m1 ;
    qdb:hasProvenanceNquin :q1 ;
    qdb:epistemicAttestationLevel "primary-attested" ;
    qdb:temporalBounds "2026-01-01/2026-12-31" ;
    qprod:commonsMaturityTier qprod:M3_SpecialistAndCommunityAttestedBenchmark ;
    qprod:attestedSolelyByProbabilisticAgent false ;
    qdb:usesLegacyHexColorFallback false .

:draftM0 a qdb:CharacterizedForm ;
    qdb:hasSpatialTensor :t1 ;
    qdb:hasMatterProfile :m1 ;
    qdb:hasProvenanceNquin :q1 ;
    qdb:epistemicAttestationLevel "counterfactual-hypothesis" ;
    qdb:temporalBounds "2026" ;
    qprod:commonsMaturityTier qprod:M0_AgentSeededProvisionalSketch ;
    qprod:attestedSolelyByProbabilisticAgent true ;
    qdb:usesLegacyHexColorFallback true .

:t1 a qfmt:TenD_SpatialTensor .
:m1 a qfmt:M64_MatterRecord .
:q1 a qfmt:Q42_NquinGraph .
qprod:M0_AgentSeededProvisionalSketch a qprod:CommonsMaturityTier .
qprod:M3_SpecialistAndCommunityAttestedBenchmark a qprod:CommonsMaturityTier .

:wmp1 a qdb:WaveMatterInteractionProfile ;
    qdb:complexRefractiveIndexProfile :nk1 ;
    qdb:solarBandAbsorptance 0.85 ;
    qdb:thermalLwIrEmissivity 0.92 ;
    qrel:couplesAbsorbedEmfToMatterState :m1 .

:inst1 a qinst:SemanticInstrument ;
    prov:wasAttributedTo :botanist1 ;
    qinst:governsTraitOrPhenomenon :windSway ;
    odrl:hasPolicy :pcPaydownPolicy .

:wind1 a qdb:CorrelatedWindField ;
    qdb:steerableByDirectionEnvelope :env1 ;
    qrel:couplesWindConvectionAndLatentFluxTo :m1 ;
    qdb:drivesAeroAcousticQacState true .
:env1 a vibe:InstructiveDirectionEnvelope .
"#;
        let report = validate_v19_graph(valid_graph).expect("validate");
        assert!(
            report.conforms,
            "valid M3 form, M0 sketch, 4-way EIS, WaveMatterProfile, SemanticInstrument, and CorrelatedWindField must pass; violations: {:?}",
            report.results
        );
    }
}
