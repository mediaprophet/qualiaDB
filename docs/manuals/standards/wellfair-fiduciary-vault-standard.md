# WellFair Personal Informatics Fiduciary Vault, Belonging Continuum & Health SHACL Standard

- **Spec ID:** `WCTS-0007`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:**
  - **Implemented:** `wellfair/wellfare-core/src/fiduciary.rs` (`InformaticsFiduciaryVault`, `SensorySafetyMode`, `ViewLens`, `AssistiveMicroLens`, `ProductionStage`, `HumanBelongingContinuum`, `InteractionPosture`, `PurposeLimitationCharter`, `SupportiveInstrumentGuardrail`, `validate_belonging_entry`, `verify_fiduciary_conformance`), `wellfair/wellfare-core/src/shapes.rs` (6 clinical FHIR/SNOMED SPARQL ASK shapes + 6 fiduciary v1.9 SHACL-equivalent SPARQL ASK shapes), `wellfair/wellfare-core/src/rdf.rs` (RDF-Star `MODE_B_PRIVILEGED` Turtle serializers for weight, sleep, heart rate, steps, medications, diet, and biometrics), `wellfair/wellfare-core/src/models.rs` (`PrivacyMode`, `DiagnosticReport`, `PathologyObservation`).
  - **Proposed:** Full Stage B–F Differential Diagnostics Informatics Subsystem (`wellfair/shared-schemas/INFORMATICS_IMPLEMENTATION_PLAN.md`: SWI-Prolog WASM local abductive/Occam/Hickam reasoning engine, DOI/PDF expert rule compiler emitting `<study_id>.ttl` + `<study_id>.pl`, `biomarker-vocabulary.ttl` LOINC mapping, procedural Three.js mesh naming in `ui/tabs/anatomy_3d.py`, and NDIS/welfare ruleset packs).
- **Canonical Namespaces:** `https://ns.civics.au/webizen/fiduciary#` (`webizen:`), `https://ns.civics.au/qualiadb/infosphere-layers#` (`qctx:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/relations#` (`qrel:`), `https://ns.civics.au/qualiadb/relational-qualia#` (`qqualia:`), `https://ns.civics.au/qualiadb/tool-modality#` (`qtool:`), `https://ns.civics.au/qualiadb/production#` (`qprod:`), plus clinical/vault vocabularies `https://wellfare.social/ns/vault#` (`wf:`), `https://health.example.org/ns#` (`health:`), `http://hl7.org/fhir/` (`fhir:`), `http://snomed.info/id/` (`snomed:`), `https://loinc.org/rdf/` (`loinc:`), `http://purl.obolibrary.org/obo/UBERON_` (`uberon:`), `http://purl.org/ccf/` (`ccf:`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`

---

## 1. Scope & Humanitarian Informatics Premise

This specification defines the personal fiduciary vault boundary, sensory hospitality defaults, additive human belonging model, supportive-instrument anti-exploitation guardrails, RDF-Star clinical privacy modes, and FHIR/SNOMED/fiduciary SHACL validation shapes implemented in `wellfair/wellfare-core` and planned across the WellFair Differential Diagnostics Informatics Subsystem.

Two non-negotiable architectural invariants govern every WellFair vault:
1. **Local Fiduciary Custody:** Personal health, welfare, and legal records reside inside a local `webizen:InformaticsFiduciary` boundary controlled by the natural person (or their duly authorized supported-agency guardian under `WCTS-0032`). Reasoning runs locally with zero external inference disclosure.
2. **RDFS + SHACL Personhood (Zero OWL Class Capture):** Natural persons (`qdb:NaturalPerson`) are NEVER modeled as `owl:Thing` or `owl:Class` and NEVER linked via `owl:sameAs`. Conditions, biometrics, and belonging facets are asserted strictly as RDFS/SHACL/N3Logic facts and constraints.

---

## 2. `webizen:InformaticsFiduciary` Vault Boundary & Lens Controls (**Implemented**)

Reference implementation: `wellfair/wellfare-core/src/fiduciary.rs`.

### 2.1 `InformaticsFiduciaryVault` Structure & Mandatory Defaults

`InformaticsFiduciaryVault::new(fiduciary_did, steward_person_did)` validates both IRI tokens (rejecting whitespace and `< > " { } | ^ \`) and enforces hospitality-first defaults:

| Field | Type | Normative Default | Emitted Turtle Predicate |
| :--- | :--- | :--- | :--- |
| `fiduciary_did` | `String` | Required non-empty IRI/DID | Subject of `a webizen:InformaticsFiduciary` |
| `steward_person_did` | `String` | Required non-empty IRI/DID | `prov:actedOnBehalfOf` & `a qdb:NaturalPerson` |
| `sensory_safety_mode` | `SensorySafetyMode` | `SereneHospitalityDefault` (`"serene-hospitality-default"`) | `qdb:sensorySafetyMode` |
| `active_lens` | `ViewLens` | `PageLens` (`"PageLens"`) | `qdb:activeViewLens` |
| `assistive_micro_lens` | `AssistiveMicroLens` | `MacroConversational` (`"macro-conversational"`) | `qdb:assistiveMicroLensBand` |
| `user_controlled_time_scrubbing` | `bool` | `true` | `qdb:requireUserControlledTimeScrubbing` |
| `epistemic_provenance_overlay_toggle` | `bool` | `true` | `qdb:requireEpistemicProvenanceOverlayToggle` |
| `active_production_stage` | `ProductionStage` | `Stage1Discover` (`qprod:Stage1_Discover`) | `qprod:activeProductionStage`, `qprod:stageAcronym` |

### 2.2 Approved Sensory Safety Modes, One-Click View Lenses & Assistive Micro Lens Bands

- **`SensorySafetyMode` (4 approved tokens enforced by `qdb:spatial-lens-hospitality`):**
  - `SereneHospitalityDefault` (`"serene-hospitality-default"`) — mandatory default.
  - `GentleContemplative` (`"gentle-contemplative"`)
  - `IntergenerationalHighClarity` (`"intergenerational-high-clarity"`)
  - `ResearchFullTelemetry` (`"research-full-telemetry"`)
- **One-Click `ViewLens` Switching:** `PageLens`, `MapLens`, and `SpatialLens`. Every serialized `qdb:SpatialLens` MUST emit `qdb:providesFallbackLens "PageLens_and_MapLens"` so users always retain immediate one-click escape from 3D spatial projections.
- **`AssistiveMicroLens` Scale Bands (`scale_range_m()`):**
  - `MacroConversational`: `1.0 m` to `1,000.0 m` (`"macro-conversational"`)
  - `MesoscopicCloseInspection`: `1e-3 m` to `1.0 m` (`"mesoscopic-close-inspection"`)
  - `MicroscopicHistological`: `1e-9 m` to `1e-6 m` (`"microscopic-histological"`)
- **9-Stage `ProductionStage` Alignment:** `ProductionStage::ALL` tracks `Stage1Discover` (`STAGE-1:DISCOVER`) through `Stage9SealAndStream` (`STAGE-9:SEAL-STREAM`), aligning vault workflows directly with `WCTS-0033`.

---

## 3. Additive `qctx:HumanBelongingContinuum` Firewall (**Implemented**)

Reference implementation: `wellfair/wellfare-core/src/fiduciary.rs::HumanBelongingContinuum` & `validate_belonging_entry()`.

`HumanBelongingContinuum` replaces exclusionary single-box demographic schemas with **five strictly additive, non-exclusive facets** attached to `qdb:NaturalPerson` (attesting `qrel:attestsInalienableNature qdb:InalienableHumanNature`):

| Rust Field | Canonical RDF Predicate | Semantics |
| :--- | :--- | :--- |
| `ancestral_bioregional_lineages` | `qctx:ancestralBioregionalLineage` | Deep bioregional genetic/epigenetic ancestry independent of modern border restrictions. |
| `custodial_knowledge_stewardships` | `qctx:custodialKnowledgeStewardship` | Intergenerational place-rooted language, ecological praxis, and customary care. |
| `natal_and_lived_belongings` | `qctx:natalAndLivedBelonging` | Authentic home-ground dignity of a person born, raised, or making their life in a Characterized Place. |
| `kinship_of_love_and_nurture` | `qctx:kinshipOfLoveAndNurture` | Family bonds of love and mutual devotion transmitting undivided poly-ancestral heritage. |
| `developmental_nurture_weaves` | `qctx:developmentalNurtureWeave` | Dynamic lifelong Weave (`CTH`) of parental love, household nurture, language, and learning. |

### 3.1 Fail-Closed Entry Validation (`validate_belonging_entry`)

Every facet entry MUST fail closed before insertion or Turtle emission if it matches any of three prohibited categories:
1. **Prohibited OWL Personhood (`FiduciaryError::ProhibitedOwlAssertionOnPerson`):** Rejects `owl:thing`, `owl#thing`, `owl:sameas`, `owl#sameas`, `owl:class`, `owl#class`.
2. **Blood-Quantum Fractions (`FiduciaryError::BloodQuantumProhibited`):** Rejects terms (`blood-quantum`, `quarter-blood`, `half-blood`, `full-blood`, `half-caste`, `octaroon`, `quadroon`) AND any dyadic fraction token `num/den` where `den in 2..=64`, `den` is a power of two, and `0 < num < den`.
3. **Mutually-Exclusive Racial Checkboxes (`FiduciaryError::ExclusiveRacialCheckboxProhibited`):** Rejects `exclusive-racial-checkbox`, `single-box-race`, `one-race-only`, `tribal-caste-exclusion`, and variants.

---

## 4. Supportive Instrument Guardrails & `PurposeLimitationCharter` (**Implemented**)

Reference implementation: `wellfair/wellfare-core/src/fiduciary.rs::{InteractionPosture, PurposeLimitationCharter, SupportiveInstrumentGuardrail}`.

Any AI or software tool assisting a person inside WellFair MUST satisfy both `qtool:SupportiveToolSuitabilityShape` (v1.9 Shape 2A) and `qtool:ServiceCorrespondenceIntegrityShape` (v1.9 Shape 2B):

- **Allowed `InteractionPosture` Values:** `"supportive-proposal"`, `"transparent-verification"`, `"artisanal-instrument"`, `"fiduciary-stewardship"`.
- **`PurposeLimitationCharter` (`a qtool:PurposeLimitationCharter , odrl:Policy`) Mandatory Invariants:**
  - Non-empty `charter_id` (valid IRI) and `mandated_purpose_scope`.
  - `prohibits_secondary_intelligence_harvesting == true`
  - `prohibits_unauthorized_model_training == true`
  - `respects_author_copyright_and_moral_rights == true`
- **`SupportiveInstrumentGuardrail` Mandatory Invariants:**
  - `preserves_human_discretion == true` (else `HumanDiscretionRequired`)
  - `issues_unappealable_human_decree == false` (else `UnappealableDecreeProhibited`)
  - `extracts_behavioral_score_from_qualia == false` (else `BehavioralQualiaScoringProhibited`)
  - `disclosed_agent_involvement == true` (else `UndisclosedAgentInvolvement`)
  - `employs_adversarial_provocation_elicitation == false` (else `AdversarialProvocationProhibited`)
  - Non-empty `associated_actor_id` emitted as `prov:wasAssociatedWith`, and `odrl:hasPolicy` linking the `PurposeLimitationCharter`.

---

## 5. Clinical Models, RDF-Star Privacy Modes & FHIR/SNOMED Serialization (**Implemented**)

Reference implementations: `wellfair/wellfare-core/src/{models.rs,rdf.rs}`.

### 5.1 Three-Tier `PrivacyMode` & RDF-Star Statement Annotations

Every clinical record (`PathologyObservation`, `DiagnosticReport`, and exported biometric observations) carries a mandatory `PrivacyMode`:

| Enum Variant | Wire Token | Semantics |
| :--- | :--- | :--- |
| `PrivacyMode::ModeARestricted` | `"MODE_A_RESTRICTED"` | Highest restriction — strictly local fiduciary vault custody; zero automated external sharing. |
| `PrivacyMode::ModeBPrivileged` | `"MODE_B_PRIVILEGED"` | Privileged clinical/fiduciary scope (default RDF-Star annotation emitted by `weight_to_turtle`, `sleep_to_turtle`, `heart_rate_to_turtle`). |
| `PrivacyMode::ModeCPublic` | `"MODE_C_PUBLIC"` | Explicitly authorized public/anonymized contribution scope. |

Statement-level provenance and privacy metadata use **RDF-Star** quoted triples:
```turtle
<< <urn:health:heart_rate:...> fhir:Observation.valueQuantity 68 >>
    health:privacyMode "MODE_B_PRIVILEGED" ;
    prov:wasGeneratedBy <urn:wellfair:agent:health-to-solid> .
```

### 5.2 Supported Clinical Serializers (`rdf.rs`)

- **Biometric Imports:** `weight_to_turtle` (`snomed:27113001`, `loinc:29463-7`), `sleep_to_turtle` (`snomed:248263006`, ISO `xsd:duration`), `heart_rate_to_turtle` (`snomed:364075005`, `loinc:8867-4`), and step counts (`snomed:256235009`), typed as `fhir:Observation` with QUDT units (`qudt-unit:Pound_Lb`, `Kilogram`, `Percent`, `Minute`, `BeatsPerMinute`).
- **Vault IndexedDB Serializers:** `vault_meds_to_turtle` (`wf:MedicationRecord`), `vault_diet_to_turtle` (`wf:DietEntry`), and `vault_biometrics_to_turtle` (`wf:BiometricRecord , fhir:Observation`).
- **Pathology & Proxy Custody (`models.rs`):** `DiagnosticReport` tracks `DiagnosticReportStatus` (`preliminary` | `final` | `amended`), `pdf_attachment_uri`, `observations: Vec<PathologyObservation>`, `privacy_mode`, and optional `recorded_by_proxy_id` for supported-agency guardians.

---

## 6. SHACL-Equivalent SPARQL ASK Validation Suite (`shapes.rs`) (**Implemented**)

`validate_turtle()` executes 12 SPARQL ASK violation detectors (returning `true` on violation) across two suites:

### 6.1 Clinical Observation Shapes (`SHAPES` — 6 Checks)

| Shape ID | Constraint Enforced |
| :--- | :--- |
| `sleep:efficiency-range` | `health:sleepEfficiency` MUST be in `[0, 100]`. |
| `sleep:duration-positive` | `fhir:Observation.valueQuantity` on `fhir:Observation` MUST be `> 0`. |
| `heart-rate:physiological-range` | Resting heart rate (`snomed:364075005`) MUST be in `[20, 300]` BPM. |
| `weight:positive` | Body weight (`snomed:27113001`) MUST be `> 0`. |
| `weight:body-fat-range` | `health:bodyFatPercentage` MUST be in `[0, 100]`. |
| `steps:non-negative` | Step count (`snomed:256235009`) MUST be `>= 0`. |

### 6.2 Fiduciary & Belonging Shapes (`FIDUCIARY_SHAPES` — 6 Checks)

| Shape ID | Constraint Enforced |
| :--- | :--- |
| `qctx:human-belonging-no-blood-quantum` | Rejects `qctx:bloodQuantumFraction` on `qdb:NaturalPerson`. |
| `qctx:human-belonging-no-racial-checkbox` | Rejects `qctx:exclusiveRacialCheckbox` on `qdb:NaturalPerson`. |
| `qdb:natural-person-no-owl-thing-or-sameas` | Rejects `owl:Thing`, `owl:Class`, or inbound/outbound `owl:sameAs` on `qdb:NaturalPerson`. |
| `qtool:supportive-instrument-suitability` | Enforces `preservesHumanDiscretion true`, approved `interactionPosture`, zero unappealable decrees, zero `qqualia:extractsBehavioralScoreFromQualia`. |
| `qtool:service-correspondence-integrity` | Enforces `disclosedAgentInvolvement true`, `odrl:hasPolicy` to `PurposeLimitationCharter`, `prov:wasAssociatedWith`, and zero adversarial provocation elicitation. |
| `qdb:spatial-lens-hospitality` | Enforces `governedByFiduciary` (`webizen:InformaticsFiduciary`), approved `sensorySafetyMode`, and `providesFallbackLens "PageLens_and_MapLens"`. |

---

## 7. Differential Diagnostics Informatics Subsystem Architecture (**Proposed**)

Reference design: `wellfair/shared-schemas/INFORMATICS_IMPLEMENTATION_PLAN.md`.

The planned multi-stage informatics subsystem extends the local vault with privacy-preserving differential reasoning across health, welfare, and legal circumstances:
- **Three Reasoning Principles:** **Abductive reasoning** (parsimonious explanation from incomplete observations), **Occam's Razor** (avoiding gratuitous condition proliferation), and **Hickam's Dictum** (first-class multi-condition comorbidity accumulation without collapsing concurrent threads).
- **Strict Audience Separation:** Domain experts author and sign rulesets (`<study_id>.ttl` provenance + `<study_id>.pl` pure Prolog rules mapping `snomed:`, `loinc:`, `fma:`, `uberon:`, `hpo:`, and welfare `app:` URIs) independently of the local end-user runtime.
- **Zero-Term-Invention Rule:** Assisted literature extraction MUST resolve exclusively to approved standard URIs (`FMA`, `SNOMED-CT`, `HPO`, `LOINC`, `UBERON`, `SKOS`, `app:`) or emit `"unresolved"` for mandatory human expert review.
- **Anatomical Accessibility Layer:** `shared-schemas/anatomy-mappings.ttl` (Stage A1 complete) maps HuBMAP (`<Institution>_<Sex>_<Organ>[_<Laterality>]`) and procedural (`proc_*`) geometry IDs to FMA/UBERON URIs as an optional Spatial Lens accessibility aid alongside Page/Map Lenses.

---

## 8. Conformance Checklist

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `WF-CONF-01` | `InformaticsFiduciaryVault::new` defaults to `SereneHospitalityDefault`, `PageLens`, `MacroConversational`, and emits `PageLens_and_MapLens` fallback. | Implemented |
| `WF-CONF-02` | `HumanBelongingContinuum` rejects blood-quantum fractions, exclusive racial checkboxes, and `owl:Thing`/`owl:Class`/`owl:sameAs` assertions fail-closed. | Implemented |
| `WF-CONF-03` | `SupportiveInstrumentGuardrail` and `PurposeLimitationCharter` enforce human discretion, disclosed agent involvement, and anti-harvesting / anti-provocation bounds. | Implemented |
| `WF-CONF-04` | Clinical Turtle exports emit RDF-Star `health:privacyMode` annotations and pass all 6 clinical + 6 fiduciary `shapes.rs` SPARQL ASK checks. | Implemented |
| `WF-CONF-05` | Local SWI-Prolog WASM differential reasoning and signed expert ruleset compiler execute without external data egress. | Proposed |
