//! Live QualiaDB v1.9 Deterministic N3Logic Rule Evaluator.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//!
//! Loads `core-ontologies/v19-n3logic-rules.n3` via [`N3Parser`] and executes
//! deterministic, bounded forward-chaining evaluation over parsed N3 / triple
//! graphs for all 11 normative v1.9 rules (`v19_rule_1`, `v19_rule_2`,
//! `v19_rule_2a`, `v19_rule_2b`, and `v19_rule_3` through `v19_rule_9`).
//!
//! Zero `owl:Thing` / `owl:sameAs` assertions on living persons are ever emitted;
//! coercive platform capture and authoritarian agent misuse produce explicit
//! `qdb:ForensicHarmRecord` directives.

pub mod rules_eval;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::modalities::logic::n3_parser::{N3Event, N3Parser, Term};
use crate::modalities::logic::shacl::v19_validation::V19_N3LOGIC_RULES_N3;

/// Maximum fixpoint rounds per forward-chaining evaluation (anti-DoS bound).
pub const MAX_FIXPOINT_ROUNDS: usize = 8;

/// Maximum derived triples retained per evaluation (bounded memory envelope).
pub const MAX_DERIVED_TRIPLES: usize = 1024;

/// Maximum variable bindings per single rule match (stack-allocated, zero heap).
pub const MAX_BINDING_SLOTS: usize = 16;

/// Canonical identifiers of all 11 v1.9 N3Logic rules.
pub const ALL_V19_RULE_IDS: [&str; 11] = [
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
];

/// A single ground RDF/N3 fact triple with literal distinction preserved.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct FactTriple {
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub object_is_literal: bool,
}

impl FactTriple {
    /// Construct a URI/blank-node object triple.
    pub fn uri(
        subject: impl Into<String>,
        predicate: impl Into<String>,
        object: impl Into<String>,
    ) -> Self {
        Self {
            subject: subject.into(),
            predicate: normalize_predicate(predicate.into()),
            object: object.into(),
            object_is_literal: false,
        }
    }

    /// Construct a literal object triple.
    pub fn literal(
        subject: impl Into<String>,
        predicate: impl Into<String>,
        object: impl Into<String>,
    ) -> Self {
        Self {
            subject: subject.into(),
            predicate: normalize_predicate(predicate.into()),
            object: object.into(),
            object_is_literal: true,
        }
    }
}

/// Pattern atom inside a compiled N3Logic rule premise or conclusion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternTerm {
    Variable(String),
    BlankTemplate(String),
    Uri(String),
    Literal(String),
}

/// A triple pattern in a compiled v1.9 N3Logic rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternTriple {
    pub subject: PatternTerm,
    pub predicate: PatternTerm,
    pub object: PatternTerm,
}

/// A compiled v1.9 N3Logic rule parsed directly from `v19-n3logic-rules.n3`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledV19Rule {
    pub id: String,
    pub premise: Vec<PatternTriple>,
    pub conclusion: Vec<PatternTriple>,
}

/// Structured `qdb:ForensicHarmRecord` emitted by Rules 1, 2A, or 2B.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ForensicHarmDirective {
    pub harm_node: String,
    pub rule_id: String,
    pub classifications: Vec<String>,
    pub human_rights_references: Vec<String>,
    pub required_graph_correction: Option<String>,
    pub accountable_system_operator: Option<String>,
    pub primary_source: Option<String>,
}

/// Deterministic output report from [`V19N3Runtime::evaluate_n3`] or [`V19N3Runtime::evaluate_facts`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct N3EvalReport {
    pub rules_loaded: usize,
    pub rounds_executed: usize,
    pub fired_rules: Vec<String>,
    pub derived_triples: Vec<FactTriple>,
    pub forensic_harm_records: Vec<ForensicHarmDirective>,
    pub truncated: bool,
}

/// Live deterministic forward-chaining evaluator for all 11 v1.9 N3Logic rules.
#[derive(Debug, Clone)]
pub struct V19N3Runtime {
    rules: Vec<CompiledV19Rule>,
}

impl V19N3Runtime {
    /// Load and compile all 11 canonical v1.9 rules from `core-ontologies/v19-n3logic-rules.n3`.
    pub fn load_canonical() -> Result<Self, String> {
        Self::from_n3_rules(V19_N3LOGIC_RULES_N3)
    }

    /// Compile N3Logic rules from arbitrary N3 rule text.
    pub fn from_n3_rules(rules_n3: &str) -> Result<Self, String> {
        let mut rules = Vec::new();
        let mut parser = N3Parser::new(rules_n3);
        parser
            .parse_all(|ev| {
                if let N3Event::LogicRule(rule) = ev {
                    let id = rule
                        .id
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("rule_{}", rules.len() + 1));
                    let premise = rule
                        .premise
                        .triples
                        .iter()
                        .map(|t| PatternTriple {
                            subject: term_to_pattern(t.subject),
                            predicate: term_to_pattern(t.predicate),
                            object: term_to_pattern(t.object),
                        })
                        .collect();
                    let conclusion = rule
                        .conclusion
                        .triples
                        .iter()
                        .map(|t| PatternTriple {
                            subject: term_to_pattern(t.subject),
                            predicate: term_to_pattern(t.predicate),
                            object: term_to_pattern(t.object),
                        })
                        .collect();
                    rules.push(CompiledV19Rule {
                        id,
                        premise,
                        conclusion,
                    });
                }
                Ok(())
            })
            .map_err(|e| format!("failed to parse v1.9 N3Logic rules: {e}"))?;

        if rules.is_empty() {
            return Err("no N3Logic rules found in input".into());
        }
        Ok(Self { rules })
    }

    /// Return all compiled rules in deterministic source order.
    pub fn rules(&self) -> &[CompiledV19Rule] {
        &self.rules
    }

    /// Parse `data_n3` and execute deterministic forward-chaining evaluation.
    ///
    /// When `include_legacy_uplift_lexicon` is `true`, built-in v1.9 `qlex:NomenclatureConstruct`
    /// uplift facts for deprecated legacy terms (`"3D asset"`, `"3D scene"`, `"Living Form"`,
    /// `"Trueform"`, etc.) are seeded as background knowledge so Rule 5 uplifts requests
    /// automatically.
    pub fn evaluate_n3(
        &self,
        data_n3: &str,
        include_legacy_uplift_lexicon: bool,
    ) -> Result<N3EvalReport, String> {
        let mut facts = parse_n3_facts(data_n3)?;
        if include_legacy_uplift_lexicon {
            facts.extend(default_legacy_uplift_facts());
        }
        Ok(self.evaluate_facts(&facts))
    }

    /// Execute deterministic forward-chaining evaluation over ground [`FactTriple`]s.
    pub fn evaluate_facts(&self, initial_facts: &[FactTriple]) -> N3EvalReport {
        rules_eval::run_forward_chaining(&self.rules, initial_facts)
    }
}

/// Normalize predicate spellings so `rdf:type` matches `a`, and Rule 1's
/// `qdb:assertsOwnershipOrSameAsOver` alias matches `qdb:assertsOwnershipOrEquivalenceOver`.
pub(crate) fn normalize_predicate(pred: String) -> String {
    match pred.as_str() {
        "rdf:type" | "<http://www.w3.org/1999/02/22-rdf-syntax-ns#type>" => "a".to_string(),
        "qdb:assertsOwnershipOrSameAsOver" => "qdb:assertsOwnershipOrEquivalenceOver".to_string(),
        _ => pred,
    }
}

fn term_to_pattern(term: Term<'_>) -> PatternTerm {
    match term {
        Term::Variable(v) => PatternTerm::Variable(v.to_string()),
        Term::Literal(l) => PatternTerm::Literal(l.to_string()),
        Term::Formula(f) => PatternTerm::Literal(f.to_string()),
        Term::Uri(u) => {
            if u.starts_with("_:") {
                PatternTerm::BlankTemplate(u.to_string())
            } else {
                PatternTerm::Uri(normalize_predicate(u.to_string()))
            }
        }
    }
}

/// Parse N3/Turtle static triples into ground [`FactTriple`]s, skipping `@prefix`
/// declarations and trailing language-tag/datatype suffix tokens (`@en`, `^^xsd:...`).
pub fn parse_n3_facts(n3: &str) -> Result<Vec<FactTriple>, String> {
    let mut facts = Vec::new();
    let mut parser = N3Parser::new(n3);
    parser
        .parse_all(|ev| {
            if let N3Event::StaticTriple(t) = ev {
                let (s, p, o, is_lit) = match (t.subject, t.predicate, t.object) {
                    (Term::Uri(s), Term::Uri(p), Term::Uri(o)) => (s, p, o, false),
                    (Term::Uri(s), Term::Uri(p), Term::Literal(o)) => (s, p, o, true),
                    (Term::Uri(s), Term::Uri(p), Term::Formula(o)) => (s, p, o, true),
                    _ => return Ok(()),
                };
                // Skip prefix directives or dangling @lang / ^^datatype tokens emitted by tokenizer.
                if s.starts_with('@') || p.starts_with('@') || o.starts_with('@') || o.starts_with("^^") {
                    return Ok(());
                }
                if s.is_empty() || p.is_empty() || o.is_empty() {
                    return Ok(());
                }
                facts.push(FactTriple {
                    subject: s.to_string(),
                    predicate: normalize_predicate(p.to_string()),
                    object: o.to_string(),
                    object_is_literal: is_lit,
                });
            }
            Ok(())
        })
        .map_err(|e| format!("failed to parse N3 facts: {e}"))?;
    Ok(facts)
}

/// Canonical background `qlex:NomenclatureConstruct` facts enabling Rule 5 uplift of
/// deprecated legacy terms into `STEM-E`, `STEP`, `CTH`, and `HMC`.
pub fn default_legacy_uplift_facts() -> Vec<FactTriple> {
    let entries: &[(&str, &str, &str, &[&str])] = &[
        (
            "qdb:CharacterizedForm",
            "STEM-E",
            "Characterized Form",
            &["3D asset", "3D model", "Living Form", "Trueform"],
        ),
        (
            "qdb:CharacterizedPlace",
            "STEP",
            "Characterized Place",
            &["3D scene", "3D world", "Living Place", "Living World"],
        ),
        (
            "qdb:CausalTemporalWeave",
            "CTH",
            "Weave",
            &["animation", "timeline", "scripted cutscene"],
        ),
        (
            "qdb:ChronicleContainer",
            "HMC",
            "Chronicle",
            &["3D package", "asset bundle", "scene archive"],
        ),
    ];

    let mut out = Vec::with_capacity(entries.len() * 6);
    for &(class_iri, acronym, popular, legacy_terms) in entries {
        out.push(FactTriple::uri(class_iri, "a", "qlex:NomenclatureConstruct"));
        out.push(FactTriple::literal(class_iri, "qlex:agentAcronym", acronym));
        out.push(FactTriple::literal(
            class_iri,
            "qlex:humanCentricName",
            popular,
        ));
        for &legacy in legacy_terms {
            out.push(FactTriple::literal(
                class_iri,
                "qlex:deprecatedLegacyTerm",
                legacy,
            ));
        }
    }
    out
}
