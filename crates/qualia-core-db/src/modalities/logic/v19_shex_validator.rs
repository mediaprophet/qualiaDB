//! Live ShEx `.hmc` Chronicle Instance Validator for QualiaDB v1.9.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//!
//! Validates live `.hmc` Chronicle RDF/N3 instance graphs against all 4 compact
//! container shapes defined in `core-ontologies/v19-containers.shex`:
//! - `<ChronicleHMCShape>`
//! - `<LivingPlaceSTEPShape>`
//! - `<LivingFormSTEMEShape>`
//! - `<WeaveCTHShape>`
//!
//! Enforces fail-closed rejection of `owl:Thing` and `owl:sameAs` anywhere in
//! the validated graph and returns structured per-shape diagnostics.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::modalities::logic::shacl::v19_validation::{
    verify_v19_shex_containers_schema, V19_CONTAINERS_SHEX,
};
use crate::modalities::logic::v19_n3_runtime::{parse_n3_facts, FactTriple};

/// Allowed `qprod:commonsMaturityTier` values from `v19-containers.shex`.
const ALLOWED_MATURITY_TIERS: [&str; 4] = [
    "qprod:M0_AgentSeededProvisionalSketch",
    "qprod:M1_StructurallyAndCohortParameterized",
    "qprod:M2_PhysicsAndPhenomenonCoupled",
    "qprod:M3_SpecialistAndCommunityAttestedBenchmark",
];

/// Allowed `qdb:epistemicAttestationLevel` literal values from `v19-containers.shex`.
const ALLOWED_ATTESTATION_LEVELS: [&str; 5] = [
    "primary-attested",
    "archival-corroborated",
    "physically-inferred",
    "ecological-baseline",
    "counterfactual-hypothesis",
];

/// Allowed `rdf:type` (`a`) classes for `<LivingFormSTEMEShape>`.
const ALLOWED_STEME_CLASSES: [&str; 3] = [
    "qdb:CharacterizedForm",
    "poiesis:BiosphereModelForm",
    "poiesis:EngineeredTwin",
];

/// The 4 normative ADR 0009 / Lexicon v1.9 §6.2 ShEx shapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum V19ShexShape {
    ChronicleHmc,
    LivingPlaceStep,
    LivingFormSteme,
    WeaveCth,
}

impl V19ShexShape {
    /// Exact shape identifier as declared in `core-ontologies/v19-containers.shex`.
    pub const fn shape_iri(self) -> &'static str {
        match self {
            Self::ChronicleHmc => "<ChronicleHMCShape>",
            Self::LivingPlaceStep => "<LivingPlaceSTEPShape>",
            Self::LivingFormSteme => "<LivingFormSTEMEShape>",
            Self::WeaveCth => "<WeaveCTHShape>",
        }
    }
}

/// Single constraint violation recorded while checking a node against a ShEx shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShexDiagnostic {
    pub predicate: String,
    pub message: String,
}

/// Per-node validation result against one [`V19ShexShape`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShapeCheckResult {
    pub node: String,
    pub shape: String,
    pub passed: bool,
    pub diagnostics: Vec<ShexDiagnostic>,
}

/// Aggregate validation report returned by [`validate_hmc_chronicle_n3`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShexValidationReport {
    pub conforms: bool,
    pub schema_shapes_verified: Vec<String>,
    pub rejected_forbidden_iris: Vec<String>,
    pub shape_results: Vec<ShapeCheckResult>,
    pub chronicles_checked: usize,
    pub places_checked: usize,
    pub forms_checked: usize,
    pub weaves_checked: usize,
    pub error_count: usize,
}

/// Validate an N3/Turtle `.hmc` Chronicle instance graph against all 4 shapes in
/// `core-ontologies/v19-containers.shex`.
pub fn validate_hmc_chronicle_n3(data_n3: &str) -> Result<ShexValidationReport, String> {
    let verified = verify_v19_shex_containers_schema(V19_CONTAINERS_SHEX)?;
    let facts = parse_n3_facts(data_n3)?;
    Ok(validate_hmc_chronicle_facts(&facts, verified))
}

/// Validate pre-parsed [`FactTriple`]s against all 4 shapes in `v19-containers.shex`.
pub fn validate_hmc_chronicle_facts(
    facts: &[FactTriple],
    verified_schema_shapes: Vec<&'static str>,
) -> ShexValidationReport {
    let rejected_forbidden_iris = detect_forbidden_owl_iris(facts);
    let mut visited: BTreeSet<(String, V19ShexShape)> = BTreeSet::new();
    let mut shape_results = Vec::new();

    // Discover all typed target nodes in deterministic order.
    let mut roots: Vec<(String, V19ShexShape)> = Vec::new();
    for f in facts {
        if f.predicate == "a" {
            let maybe_shape = match f.object.as_str() {
                "qdb:ChronicleContainer" => Some(V19ShexShape::ChronicleHmc),
                "qdb:CharacterizedPlace" => Some(V19ShexShape::LivingPlaceStep),
                "qdb:CharacterizedForm" | "poiesis:BiosphereModelForm" | "poiesis:EngineeredTwin" => {
                    Some(V19ShexShape::LivingFormSteme)
                }
                "qdb:CausalTemporalWeave" => Some(V19ShexShape::WeaveCth),
                _ => None,
            };
            if let Some(shape) = maybe_shape {
                let key = (f.subject.clone(), shape);
                if !roots.contains(&key) {
                    roots.push(key);
                }
            }
        }
    }
    roots.sort();

    for (node, shape) in roots {
        validate_recursive(facts, &node, shape, &mut visited, &mut shape_results);
    }

    let mut chronicles_checked = 0usize;
    let mut places_checked = 0usize;
    let mut forms_checked = 0usize;
    let mut weaves_checked = 0usize;
    let mut error_count = rejected_forbidden_iris.len();

    for res in &shape_results {
        match res.shape.as_str() {
            "<ChronicleHMCShape>" => chronicles_checked += 1,
            "<LivingPlaceSTEPShape>" => places_checked += 1,
            "<LivingFormSTEMEShape>" => forms_checked += 1,
            "<WeaveCTHShape>" => weaves_checked += 1,
            _ => {}
        }
        error_count += res.diagnostics.len();
    }

    let conforms = rejected_forbidden_iris.is_empty()
        && !shape_results.is_empty()
        && shape_results.iter().all(|r| r.passed);

    ShexValidationReport {
        conforms,
        schema_shapes_verified: verified_schema_shapes
            .into_iter()
            .map(str::to_string)
            .collect(),
        rejected_forbidden_iris,
        shape_results,
        chronicles_checked,
        places_checked,
        forms_checked,
        weaves_checked,
        error_count,
    }
}

/// Validate a single `node` against `shape` (including nested shape references).
pub fn validate_node_against_shape(
    facts: &[FactTriple],
    node: &str,
    shape: V19ShexShape,
) -> ShapeCheckResult {
    let mut visited = BTreeSet::new();
    let mut results = Vec::new();
    validate_recursive(facts, node, shape, &mut visited, &mut results);
    results
        .into_iter()
        .find(|r| r.node == node && r.shape == shape.shape_iri())
        .unwrap_or_else(|| ShapeCheckResult {
            node: node.to_string(),
            shape: shape.shape_iri().to_string(),
            passed: false,
            diagnostics: vec![ShexDiagnostic {
                predicate: "a".into(),
                message: "node could not be evaluated".into(),
            }],
        })
}

fn detect_forbidden_owl_iris(facts: &[FactTriple]) -> Vec<String> {
    let mut hits = BTreeSet::new();
    for f in facts {
        for tok in [&f.subject, &f.predicate, &f.object] {
            if is_forbidden_owl_iri(tok) {
                hits.insert(format!(
                    "forbidden OWL term '{}' in ({}, {}, {})",
                    tok, f.subject, f.predicate, f.object
                ));
            }
        }
    }
    hits.into_iter().collect()
}

fn is_forbidden_owl_iri(tok: &str) -> bool {
    matches!(
        tok,
        "owl:Thing"
            | "<http://www.w3.org/2002/07/owl#Thing>"
            | "http://www.w3.org/2002/07/owl#Thing"
            | "owl:sameAs"
            | "<http://www.w3.org/2002/07/owl#sameAs>"
            | "http://www.w3.org/2002/07/owl#sameAs"
    )
}

fn objects_for<'a>(facts: &'a [FactTriple], subject: &str, predicate: &str) -> Vec<&'a FactTriple> {
    facts
        .iter()
        .filter(|f| f.subject == subject && f.predicate == predicate)
        .collect()
}

fn validate_recursive(
    facts: &[FactTriple],
    node: &str,
    shape: V19ShexShape,
    visited: &mut BTreeSet<(String, V19ShexShape)>,
    out: &mut Vec<ShapeCheckResult>,
) -> bool {
    let key = (node.to_string(), shape);
    if !visited.insert(key) {
        return out
            .iter()
            .find(|r| r.node == node && r.shape == shape.shape_iri())
            .map(|r| r.passed)
            .unwrap_or(true);
    }

    let mut diags = Vec::new();
    match shape {
        V19ShexShape::ChronicleHmc => check_chronicle_hmc(facts, node, visited, out, &mut diags),
        V19ShexShape::LivingPlaceStep => check_place_step(facts, node, visited, out, &mut diags),
        V19ShexShape::LivingFormSteme => check_form_steme(facts, node, &mut diags),
        V19ShexShape::WeaveCth => check_weave_cth(facts, node, &mut diags),
    }
    let passed = diags.is_empty();
    out.push(ShapeCheckResult {
        node: node.to_string(),
        shape: shape.shape_iri().to_string(),
        passed,
        diagnostics: diags,
    });
    passed
}

fn diag(pred: &str, msg: impl Into<String>) -> ShexDiagnostic {
    ShexDiagnostic { predicate: pred.into(), message: msg.into() }
}

fn check_cardinality_and_kind(
    facts: &[FactTriple],
    node: &str,
    pred: &str,
    min: usize,
    max: Option<usize>,
    expect_literal: bool,
    diags: &mut Vec<ShexDiagnostic>,
) -> Vec<String> {
    let vals = objects_for(facts, node, pred);
    if vals.len() < min {
        diags.push(diag(pred, format!("expected at least {min} value(s) for {pred}, found {}", vals.len())));
    }
    if let Some(m) = max {
        if vals.len() > m {
            diags.push(diag(pred, format!("expected at most {m} value(s) for {pred}, found {}", vals.len())));
        }
    }
    let mut objects = Vec::with_capacity(vals.len());
    for v in vals {
        if expect_literal && !v.object_is_literal {
            diags.push(diag(pred, format!("expected xsd:string literal for {pred}, got IRI '{}'", v.object)));
        } else if !expect_literal && v.object_is_literal {
            diags.push(diag(pred, format!("expected IRI for {pred}, got literal '{}'", v.object)));
        }
        objects.push(v.object.clone());
    }
    objects
}

fn check_value_set(
    facts: &[FactTriple],
    node: &str,
    pred: &str,
    allowed: &[&str],
    expect_literal: bool,
    diags: &mut Vec<ShexDiagnostic>,
) {
    for v in check_cardinality_and_kind(facts, node, pred, 1, Some(1), expect_literal, diags) {
        if !allowed.contains(&v.as_str()) {
            diags.push(diag(pred, format!("value '{v}' for {pred} is not in allowed set {:?}", allowed)));
        }
    }
}

fn check_chronicle_hmc(
    facts: &[FactTriple],
    node: &str,
    visited: &mut BTreeSet<(String, V19ShexShape)>,
    out: &mut Vec<ShapeCheckResult>,
    diags: &mut Vec<ShexDiagnostic>,
) {
    if !objects_for(facts, node, "a").iter().any(|t| t.object == "qdb:ChronicleContainer") {
        diags.push(diag("a", "expected rdf:type qdb:ChronicleContainer"));
    }
    check_value_set(facts, node, "qdb:containerFormat", &["qfmt:HMC_HypermediaContainer"], false, diags);
    check_cardinality_and_kind(facts, node, "qdb:verifyGraphDigest", 1, Some(1), true, diags);
    check_cardinality_and_kind(facts, node, "qhmc:hasOntologicalIndex", 1, Some(1), false, diags);
    check_cardinality_and_kind(facts, node, "qdb:infosphereContextLayers", 1, None, false, diags);
    check_cardinality_and_kind(facts, node, "qdb:primaryArchivalAssets", 1, None, false, diags);

    for place in check_cardinality_and_kind(facts, node, "qdb:encapsulatesPlace", 1, None, false, diags) {
        if !validate_recursive(facts, &place, V19ShexShape::LivingPlaceStep, visited, out) {
            diags.push(diag("qdb:encapsulatesPlace", format!("referenced place '{place}' failed <LivingPlaceSTEPShape>")));
        }
    }
    for weave in check_cardinality_and_kind(facts, node, "qdb:encapsulatesWeave", 1, None, false, diags) {
        if !validate_recursive(facts, &weave, V19ShexShape::WeaveCth, visited, out) {
            diags.push(diag("qdb:encapsulatesWeave", format!("referenced weave '{weave}' failed <WeaveCTHShape>")));
        }
    }
}

fn check_place_step(
    facts: &[FactTriple],
    node: &str,
    visited: &mut BTreeSet<(String, V19ShexShape)>,
    out: &mut Vec<ShapeCheckResult>,
    diags: &mut Vec<ShexDiagnostic>,
) {
    if !objects_for(facts, node, "a").iter().any(|t| t.object == "qdb:CharacterizedPlace") {
        diags.push(diag("a", "expected rdf:type qdb:CharacterizedPlace"));
    }
    check_cardinality_and_kind(facts, node, "qdb:temporalHorizon", 1, None, true, diags);
    check_cardinality_and_kind(facts, node, "qdb:epistemicFrames", 1, None, false, diags);
    check_cardinality_and_kind(facts, node, "qdb:hasEnvironmentalField", 1, None, false, diags);
    for ent in check_cardinality_and_kind(facts, node, "qdb:containsEntity", 1, None, false, diags) {
        if !validate_recursive(facts, &ent, V19ShexShape::LivingFormSteme, visited, out) {
            diags.push(diag("qdb:containsEntity", format!("referenced form '{ent}' failed <LivingFormSTEMEShape>")));
        }
    }
}

fn check_form_steme(facts: &[FactTriple], node: &str, diags: &mut Vec<ShexDiagnostic>) {
    if !objects_for(facts, node, "a").iter().any(|t| ALLOWED_STEME_CLASSES.contains(&t.object.as_str())) {
        diags.push(diag("a", format!("expected rdf:type in {:?}", ALLOWED_STEME_CLASSES)));
    }
    check_cardinality_and_kind(facts, node, "qdb:hasSpatialTensor", 1, Some(1), false, diags);
    check_cardinality_and_kind(facts, node, "qdb:hasMatterProfile", 1, Some(1), false, diags);
    check_cardinality_and_kind(facts, node, "qdb:hasWaveProfiles", 0, None, false, diags);
    check_cardinality_and_kind(facts, node, "qdb:hasProvenanceNquin", 1, None, false, diags);
    check_value_set(facts, node, "qprod:commonsMaturityTier", &ALLOWED_MATURITY_TIERS, false, diags);
    check_value_set(facts, node, "qdb:epistemicAttestationLevel", &ALLOWED_ATTESTATION_LEVELS, true, diags);
}

fn check_weave_cth(facts: &[FactTriple], node: &str, diags: &mut Vec<ShexDiagnostic>) {
    if !objects_for(facts, node, "a").iter().any(|t| t.object == "qdb:CausalTemporalWeave") {
        diags.push(diag("a", "expected rdf:type qdb:CausalTemporalWeave"));
    }
    check_cardinality_and_kind(facts, node, "qdb:nquinHypergraph", 1, None, false, diags);
    check_cardinality_and_kind(facts, node, "vibe:hasPulseHandler", 0, None, false, diags);
    check_cardinality_and_kind(facts, node, "vibe:hasAuraHandler", 0, None, false, diags);
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_CHRONICLE_N3: &str = r#"
:chron1 a qdb:ChronicleContainer ;
    qdb:containerFormat qfmt:HMC_HypermediaContainer ;
    qdb:verifyGraphDigest "blake3:a1b2c3d4" ;
    qhmc:hasOntologicalIndex :idx1 ;
    qdb:infosphereContextLayers :layer1 ;
    qdb:primaryArchivalAssets :archive1 ;
    qdb:encapsulatesPlace :place1 ;
    qdb:encapsulatesWeave :weave1 .

:place1 a qdb:CharacterizedPlace ;
    qdb:temporalHorizon "1959/2026" ;
    qdb:epistemicFrames :frame1 ;
    qdb:containsEntity :form1 ;
    qdb:hasEnvironmentalField :windField1 .

:form1 a poiesis:BiosphereModelForm ;
    qdb:hasSpatialTensor :tenD1 ;
    qdb:hasMatterProfile :m64_1 ;
    qdb:hasWaveProfiles :emf1 , :qac1 ;
    qdb:hasProvenanceNquin :q42_1 ;
    qprod:commonsMaturityTier qprod:M3_SpecialistAndCommunityAttestedBenchmark ;
    qdb:epistemicAttestationLevel "primary-attested" .

:weave1 a qdb:CausalTemporalWeave ;
    qdb:nquinHypergraph :q42_weave ;
    vibe:hasPulseHandler :pulse1 ;
    vibe:hasAuraHandler :aura1 .
"#;

    #[test]
    fn valid_chronicle_passes_all_four_shex_shapes() {
        let report = validate_hmc_chronicle_n3(VALID_CHRONICLE_N3).expect("validate");
        assert!(
            report.conforms,
            "valid Chronicle must conform; results={:?}",
            report.shape_results
        );
        assert_eq!(report.chronicles_checked, 1);
        assert_eq!(report.places_checked, 1);
        assert_eq!(report.forms_checked, 1);
        assert_eq!(report.weaves_checked, 1);
        assert_eq!(report.error_count, 0);
        assert_eq!(report.schema_shapes_verified.len(), 4);
    }

    #[test]
    fn rejects_owl_thing_and_owl_same_as_fail_closed() {
        let bad = format!("{VALID_CHRONICLE_N3}\n:form1 a owl:Thing ; owl:sameAs :other .");
        let report = validate_hmc_chronicle_n3(&bad).expect("validate");
        assert!(!report.conforms);
        assert_eq!(report.rejected_forbidden_iris.len(), 2);
    }

    #[test]
    fn nested_form_failure_propagates_to_place_and_chronicle() {
        let bad = VALID_CHRONICLE_N3
            .replace(
                "qprod:M3_SpecialistAndCommunityAttestedBenchmark",
                "qprod:InvalidTier",
            )
            .replace("\"primary-attested\"", "\"unverified-guess\"");
        let report = validate_hmc_chronicle_n3(&bad).expect("validate");
        assert!(!report.conforms);
        assert!(report.shape_results.iter().any(|r| {
            r.shape == "<LivingFormSTEMEShape>" && !r.passed && r.diagnostics.len() >= 2
        }));
        assert!(report
            .shape_results
            .iter()
            .any(|r| r.shape == "<ChronicleHMCShape>" && !r.passed));
    }

    #[test]
    fn detects_missing_required_chronicle_and_weave_fields() {
        let broken = r#"
:chronBad a qdb:ChronicleContainer ;
    qdb:containerFormat qfmt:HMC_HypermediaContainer .
:weaveBad a qdb:CausalTemporalWeave .
"#;
        let report = validate_hmc_chronicle_n3(broken).expect("validate");
        assert!(!report.conforms);
        assert!(report.error_count >= 5);
    }
}
