//! Composable `InfosphereLayer` Resolver for QualiaDB v1.9.
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0
//!
//! Deterministically resolves:
//! - `qctx:UtteranceContextFrame` -> `qctx:ContextualLexicalSense` with
//!   `qrel:conflationHazardWith` semantic firewalls.
//! - `qctx:LexicalFossilization` -> crystallized historical word sense.
//! - `qjur:JurisdictionalLayer` -> stratified `LegislativeEnactment` +
//!   `JudicialInterpretation` (`qjur:construesStatute`, `qjur:governedByPlaceHistory`).
//! - `poiesis:HolisticPraxisConcept` -> organism, anatomical part, `.m64` biochemical
//!   interaction, embodied `CTH` action weave, and `.q42` provenance.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::modalities::logic::shacl::v19_validation::V19_LEXICON_N3;
use crate::modalities::logic::v19_n3_runtime::{parse_n3_facts, FactTriple};

/// Query parameters for resolving an utterance token inside an active Infosphere layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UtteranceContextFrame {
    pub orthographic_token: String,
    pub language_tag: Option<String>,
    pub temporal_epoch: Option<String>,
    pub medium_class: Option<String>,
    pub geographic_locus: Option<String>,
    pub genealogical_vernacular: Option<String>,
}

/// Resolved `qctx:ContextualLexicalSense` with explicit `qrel:conflationHazardWith` firewall.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContextualLexicalSense {
    pub iri: String,
    pub orthographic_token: String,
    pub language_tags: Vec<String>,
    pub medium_classes: Vec<String>,
    pub temporal_validity_interval: Option<String>,
    pub resolves_matter_profile: Option<String>,
    pub definition: Option<String>,
    pub conflation_hazard_with: Vec<String>,
}

/// Resolved `qctx:LexicalFossilization` preserving an earlier word sense in an enduring artifact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LexicalFossilization {
    pub iri: String,
    pub artifact_iri: Option<String>,
    pub artifact_name: Option<String>,
    pub crystallized_epoch: Option<String>,
    pub geographic_locus: Option<String>,
    pub preserved_historical_sense: Option<ContextualLexicalSense>,
}

/// Stratified `qjur:JurisdictionalLayer` uniting a statute with construing judicial decisions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JurisdictionalResolution {
    pub statute_iri: String,
    pub statute_label: Option<String>,
    pub governed_by_place_history: Vec<String>,
    pub construing_judgments: Vec<JudicialInterpretationRecord>,
}

/// A `qjur:JudicialInterpretation` construing a `qjur:LegislativeEnactment`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JudicialInterpretationRecord {
    pub judgment_iri: String,
    pub label: Option<String>,
    pub construes_statute: String,
    pub governed_by_place_history: Vec<String>,
}

/// Resolved `.m64` biochemical interaction linked from a `poiesis:HolisticPraxisConcept`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatterInteractionSummary {
    pub iri: String,
    pub active_compounds: Option<String>,
    pub reagent_medium: Option<String>,
    pub emergent_physical_state: Option<String>,
}

/// Resolved `poiesis:HolisticPraxisConcept` uniting organism, anatomy, `.m64`, `CTH`, and `.q42`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HolisticPraxisConcept {
    pub iri: String,
    pub human_centric_name: Option<String>,
    pub recorded_custodial_lexemes: Vec<String>,
    pub living_organisms: Vec<String>,
    pub anatomical_part: Option<String>,
    pub biochemical_matter_interaction: Option<MatterInteractionSummary>,
    pub embodied_action_weave_iri: Option<String>,
    pub embodied_action_weave_definition: Option<String>,
    pub provenance_nquin: Option<String>,
}

/// Deterministic resolver over composable QualiaDB v1.9 Infosphere layers.
#[derive(Debug, Clone, Default)]
pub struct InfosphereResolver {
    facts: Vec<FactTriple>,
}

impl InfosphereResolver {
    /// Construct an empty resolver.
    pub fn new() -> Self {
        Self { facts: Vec::new() }
    }

    /// Construct a resolver pre-seeded with the canonical v1.9 lexicon (`v19-nomenclature-lexicon.n3`).
    pub fn with_v19_defaults() -> Result<Self, String> {
        let mut r = Self::new();
        r.ingest_n3(V19_LEXICON_N3)?;
        Ok(r)
    }

    /// Construct a resolver from arbitrary N3 text.
    pub fn from_n3(n3: &str) -> Result<Self, String> {
        let mut r = Self::new();
        r.ingest_n3(n3)?;
        Ok(r)
    }

    /// Ingest additional N3 statements into the resolver's fact base.
    pub fn ingest_n3(&mut self, n3: &str) -> Result<usize, String> {
        let parsed = parse_n3_facts(n3)?;
        let n = parsed.len();
        self.facts.extend(parsed);
        Ok(n)
    }

    /// Resolve matching `qctx:ContextualLexicalSense`s for an [`UtteranceContextFrame`].
    pub fn resolve_utterance(&self, frame: &UtteranceContextFrame) -> Vec<ContextualLexicalSense> {
        let target_tok = frame.orthographic_token.trim().to_ascii_lowercase();
        let mut matches = Vec::new();

        for iri in self.subjects_of_type("qctx:ContextualLexicalSense") {
            let sense = self.build_sense(&iri);
            if sense.orthographic_token.to_ascii_lowercase() != target_tok {
                continue;
            }
            if let Some(ref lang) = frame.language_tag {
                let lang_l = lang.trim().to_ascii_lowercase();
                if !sense.language_tags.is_empty()
                    && !sense
                        .language_tags
                        .iter()
                        .any(|t| t.to_ascii_lowercase() == lang_l)
                {
                    continue;
                }
            }
            if let Some(ref medium) = frame.medium_class {
                let med_l = medium.trim().to_ascii_lowercase();
                if !sense.medium_classes.is_empty()
                    && !sense
                        .medium_classes
                        .iter()
                        .any(|m| m.to_ascii_lowercase() == med_l)
                {
                    continue;
                }
            }
            if let (Some(ref epoch), Some(ref interval)) =
                (&frame.temporal_epoch, &sense.temporal_validity_interval)
            {
                if !epoch_within_interval(epoch, interval) {
                    continue;
                }
            }
            matches.push(sense);
        }
        matches
    }

    /// Resolve a `qctx:LexicalFossilization` by fossilization IRI, artifact IRI, or name substring.
    pub fn resolve_fossilization(&self, query: &str) -> Vec<LexicalFossilization> {
        let q = query.trim().to_ascii_lowercase();
        let mut out = Vec::new();

        for foss_iri in self.subjects_of_type("qctx:LexicalFossilization") {
            let crystallized_epoch = self.first_object(&foss_iri, "qctx:crystallizedEpoch");
            let geographic_locus = self.first_object(&foss_iri, "qctx:geographicLocus");
            let preserved_sense = self
                .first_object(&foss_iri, "qctx:preservedHistoricalSense")
                .map(|s_iri| self.build_sense(&s_iri));

            let artifact_iri = self
                .facts
                .iter()
                .find(|f| {
                    f.predicate == "qctx:exhibitsLexicalFossilization" && f.object == foss_iri
                })
                .map(|f| f.subject.clone());
            let artifact_name = artifact_iri
                .as_deref()
                .and_then(|a| self.first_object(a, "qlex:humanCentricName"));

            let hit = foss_iri.to_ascii_lowercase().contains(&q)
                || artifact_iri
                    .as_deref()
                    .is_some_and(|a| a.to_ascii_lowercase().contains(&q))
                || artifact_name
                    .as_deref()
                    .is_some_and(|n| n.to_ascii_lowercase().contains(&q))
                || preserved_sense
                    .as_ref()
                    .is_some_and(|s| s.orthographic_token.to_ascii_lowercase() == q);

            if q.is_empty() || hit {
                out.push(LexicalFossilization {
                    iri: foss_iri,
                    artifact_iri,
                    artifact_name,
                    crystallized_epoch,
                    geographic_locus,
                    preserved_historical_sense: preserved_sense,
                });
            }
        }
        out
    }

    /// Resolve stratified `qjur:JurisdictionalLayer` entries (`LegislativeEnactment` +
    /// construing `JudicialInterpretation`s). Pass `statute_filter = None` to list all.
    pub fn resolve_jurisdictional_layers(
        &self,
        statute_filter: Option<&str>,
    ) -> Vec<JurisdictionalResolution> {
        let filter_l = statute_filter.map(|s| s.trim().to_ascii_lowercase());
        let statutes = self.subjects_of_type("qjur:LegislativeEnactment");
        let judgments = self.subjects_of_type("qjur:JudicialInterpretation");

        let mut by_statute: BTreeMap<String, Vec<JudicialInterpretationRecord>> = BTreeMap::new();
        for j_iri in judgments {
            for statute in self.all_objects(&j_iri, "qjur:construesStatute") {
                by_statute
                    .entry(statute.clone())
                    .or_default()
                    .push(JudicialInterpretationRecord {
                        judgment_iri: j_iri.clone(),
                        label: self
                            .first_object(&j_iri, "rdfs:label")
                            .or_else(|| self.first_object(&j_iri, "dcterms:title")),
                        construes_statute: statute,
                        governed_by_place_history: self
                            .all_objects(&j_iri, "qjur:governedByPlaceHistory"),
                    });
            }
        }

        let mut out = Vec::new();
        for s_iri in statutes {
            let label = self
                .first_object(&s_iri, "rdfs:label")
                .or_else(|| self.first_object(&s_iri, "dcterms:title"));
            let place_hist = self.all_objects(&s_iri, "qjur:governedByPlaceHistory");
            if let Some(ref fl) = filter_l {
                let matched = s_iri.to_ascii_lowercase().contains(fl)
                    || label
                        .as_deref()
                        .is_some_and(|l| l.to_ascii_lowercase().contains(fl))
                    || place_hist
                        .iter()
                        .any(|p| p.to_ascii_lowercase().contains(fl));
                if !matched {
                    continue;
                }
            }
            out.push(JurisdictionalResolution {
                statute_iri: s_iri.clone(),
                statute_label: label,
                governed_by_place_history: place_hist,
                construing_judgments: by_statute.remove(&s_iri).unwrap_or_default(),
            });
        }
        out
    }

    /// Resolve `poiesis:HolisticPraxisConcept` by custodial lexeme, organism IRI, or name.
    pub fn resolve_holistic_praxis(&self, query: &str) -> Vec<HolisticPraxisConcept> {
        let q = query.trim().to_ascii_lowercase();
        let mut out = Vec::new();

        for iri in self.subjects_of_type("poiesis:HolisticPraxisConcept") {
            let name = self.first_object(&iri, "qlex:humanCentricName");
            let lexemes = self.all_objects(&iri, "poiesis:recordedCustodialLexemes");
            let organisms = self.all_objects(&iri, "poiesis:involvesLivingOrganism");
            let part = self.first_object(&iri, "poiesis:utilizesAnatomicalPart");
            let matter_iri = self.first_object(&iri, "poiesis:biochemicalMatterInteraction");
            let matter = matter_iri.map(|m_iri| MatterInteractionSummary {
                active_compounds: self.first_object(&m_iri, "qdb:activeCompounds"),
                reagent_medium: self.first_object(&m_iri, "qdb:reagentMedium"),
                emergent_physical_state: self.first_object(&m_iri, "qdb:emergentPhysicalState"),
                iri: m_iri,
            });
            let weave_iri = self.first_object(&iri, "poiesis:embodiedActionWeave");
            let weave_def = weave_iri
                .as_deref()
                .and_then(|w| self.first_object(w, "skos:definition"));
            let prov = self.first_object(&iri, "qdb:hasProvenanceNquin");

            let hit = q.is_empty()
                || iri.to_ascii_lowercase().contains(&q)
                || name
                    .as_deref()
                    .is_some_and(|n| n.to_ascii_lowercase().contains(&q))
                || lexemes.iter().any(|l| l.to_ascii_lowercase().contains(&q))
                || organisms
                    .iter()
                    .any(|o| o.to_ascii_lowercase().contains(&q));

            if hit {
                out.push(HolisticPraxisConcept {
                    iri,
                    human_centric_name: name,
                    recorded_custodial_lexemes: lexemes,
                    living_organisms: organisms,
                    anatomical_part: part,
                    biochemical_matter_interaction: matter,
                    embodied_action_weave_iri: weave_iri,
                    embodied_action_weave_definition: weave_def,
                    provenance_nquin: prov,
                });
            }
        }
        out
    }

    fn build_sense(&self, iri: &str) -> ContextualLexicalSense {
        // Symmetric lookup for `qrel:conflationHazardWith` so either side surfaces the firewall.
        let mut hazards = BTreeSet::new();
        for f in &self.facts {
            if f.predicate == "qrel:conflationHazardWith" {
                if f.subject == iri {
                    hazards.insert(f.object.clone());
                } else if f.object == iri {
                    hazards.insert(f.subject.clone());
                }
            }
        }
        ContextualLexicalSense {
            iri: iri.to_string(),
            orthographic_token: self
                .first_object(iri, "qctx:orthographicToken")
                .unwrap_or_default(),
            language_tags: self.all_objects(iri, "qctx:languageTag"),
            medium_classes: self.all_objects(iri, "qctx:mediumClass"),
            temporal_validity_interval: self.first_object(iri, "qctx:temporalValidityInterval"),
            resolves_matter_profile: self.first_object(iri, "qctx:resolvesMatterProfile"),
            definition: self.first_object(iri, "skos:definition"),
            conflation_hazard_with: hazards.into_iter().collect(),
        }
    }

    fn subjects_of_type(&self, class_iri: &str) -> Vec<String> {
        let mut set = BTreeSet::new();
        for f in &self.facts {
            if f.predicate == "a" && f.object == class_iri {
                set.insert(f.subject.clone());
            }
        }
        set.into_iter().collect()
    }

    fn first_object(&self, subject: &str, predicate: &str) -> Option<String> {
        self.facts
            .iter()
            .find(|f| f.subject == subject && f.predicate == predicate)
            .map(|f| f.object.clone())
    }

    fn all_objects(&self, subject: &str, predicate: &str) -> Vec<String> {
        let mut out = Vec::new();
        for f in &self.facts {
            if f.subject == subject && f.predicate == predicate && !out.contains(&f.object) {
                out.push(f.object.clone());
            }
        }
        out
    }
}

/// Parse `YYYY` year prefix from an epoch or ISO interval `START/END` and check inclusion.
fn epoch_within_interval(epoch: &str, interval: &str) -> bool {
    let parse_year = |s: &str| -> Option<i32> {
        let digits: String = s
            .trim()
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '-')
            .collect();
        digits.split('-').next().and_then(|y| y.parse::<i32>().ok())
    };
    let Some(y) = parse_year(epoch) else {
        return true;
    };
    let mut parts = interval.split('/');
    let start = parts.next().and_then(parse_year);
    let end = parts.next().and_then(parse_year);
    match (start, end) {
        (Some(s), Some(e)) => y >= s && y <= e,
        (Some(s), None) => y >= s,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(token: &str, lang: Option<&str>, epoch: Option<&str>, medium: Option<&str>) -> UtteranceContextFrame {
        UtteranceContextFrame {
            orthographic_token: token.into(),
            language_tag: lang.map(str::to_string),
            temporal_epoch: epoch.map(str::to_string),
            medium_class: medium.map(str::to_string),
            geographic_locus: None,
            genealogical_vernacular: None,
        }
    }

    #[test]
    fn worked_example_1_cross_linguistic_homograph_air_with_conflation_firewall() {
        let resolver = InfosphereResolver::with_v19_defaults().unwrap();

        let id_senses = resolver.resolve_utterance(&frame("air", Some("id"), None, None));
        assert_eq!(id_senses.len(), 1);
        assert_eq!(id_senses[0].iri, "qctx:Sense_Air_IndonesianWater");
        assert_eq!(id_senses[0].resolves_matter_profile.as_deref(), Some("<urn:qualiadb:m64:H2O_LiquidWater>"));
        assert!(id_senses[0].conflation_hazard_with.contains(&"qctx:Sense_Air_EnglishAtmosphere".to_string()));

        let en_senses = resolver.resolve_utterance(&frame("air", Some("en"), None, None));
        assert_eq!(en_senses.len(), 1);
        assert_eq!(en_senses[0].iri, "qctx:Sense_Air_EnglishAtmosphere");
        assert_eq!(en_senses[0].resolves_matter_profile.as_deref(), Some("<urn:qualiadb:m64:TerrestrialAtmosphereGas>"));
        assert!(en_senses[0].conflation_hazard_with.contains(&"qctx:Sense_Air_IndonesianWater".to_string()));
    }

    #[test]
    fn worked_example_2_diachronic_gay_1910_print_and_1959_streets_gaytime_fossilization() {
        let resolver = InfosphereResolver::with_v19_defaults().unwrap();

        let archival_1910 = resolver.resolve_utterance(&frame("gay", None, Some("1910"), Some("ArchivalNewspaperArticle")));
        assert_eq!(archival_1910.len(), 1);
        assert_eq!(archival_1910[0].iri, "qctx:Sense_Gay_Early20thCenturyPrint");

        let modern_2026 = resolver.resolve_utterance(&frame("gay", None, Some("2026"), Some("ArchivalNewspaperArticle")));
        assert!(modern_2026.is_empty());

        let foss = resolver.resolve_fossilization("Gaytime");
        assert_eq!(foss.len(), 1);
        assert_eq!(foss[0].iri, "poiesis:StreetsGaytimeFossilization");
        assert_eq!(foss[0].crystallized_epoch.as_deref(), Some("1959"));
        assert_eq!(foss[0].geographic_locus.as_deref(), Some("Australia"));
        assert_eq!(foss[0].preserved_historical_sense.as_ref().map(|s| s.iri.as_str()), Some("qctx:Sense_Gay_Early20thCenturyPrint"));
    }

    #[test]
    fn worked_example_3_jurisdictional_stratification_statute_and_judgment() {
        let mut resolver = InfosphereResolver::with_v19_defaults().unwrap();
        let legal_n3 = r#"
:act1993 a qjur:LegislativeEnactment ;
    rdfs:label "Native Title Act 1993 (Cth)" ;
    qjur:governedByPlaceHistory :placeAustralia .
:mabo1992 a qjur:JudicialInterpretation ;
    rdfs:label "Mabo v Queensland (No 2) [1992] HCA 23" ;
    qjur:construesStatute :act1993 ;
    qjur:governedByPlaceHistory :placeMurrayIslands .
"#;
        resolver.ingest_n3(legal_n3).unwrap();

        let layers = resolver.resolve_jurisdictional_layers(Some("Native Title"));
        assert_eq!(layers.len(), 1);
        assert_eq!(layers[0].statute_iri, ":act1993");
        assert_eq!(layers[0].governed_by_place_history, vec![":placeAustralia"]);
        assert_eq!(layers[0].construing_judgments.len(), 1);
        assert_eq!(layers[0].construing_judgments[0].judgment_iri, ":mabo1992");
        assert_eq!(layers[0].construing_judgments[0].construes_statute, ":act1993");
    }

    #[test]
    fn worked_example_4_australian_soap_tree_jikiringi_saponin_praxis() {
        let resolver = InfosphereResolver::with_v19_defaults().unwrap();

        let by_lexeme = resolver.resolve_holistic_praxis("jikiringi");
        assert_eq!(by_lexeme.len(), 1);
        let p = &by_lexeme[0];
        assert_eq!(p.iri, "poiesis:Praxis_AustralianSoapTreeCleanser");
        assert!(p.living_organisms.contains(&"<urn:qualiadb:steme:Alphitonia_excelsa>".to_string()));
        let matter = p.biochemical_matter_interaction.as_ref().expect(".m64 matter interaction");
        assert!(matter.active_compounds.as_deref().unwrap_or("").contains("saponins"));
        assert_eq!(p.embodied_action_weave_iri.as_deref(), Some("poiesis:SoapTreeEmbodiedWeave"));
        assert_eq!(p.provenance_nquin.as_deref(), Some("<urn:qualiadb:q42:CustodialEthnobotanyProvenance>"));

        let by_taxon = resolver.resolve_holistic_praxis("Alphitonia_excelsa");
        assert_eq!(by_taxon.len(), 1);
        assert_eq!(by_taxon[0].iri, p.iri);
    }
}
