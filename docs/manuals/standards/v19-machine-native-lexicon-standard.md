# QualiaDB v1.9 Machine-Native Lexicon, RDFS Bridge, SHACL/ShEx, N3Logic & 4-Way EIS Firewall Standard

- **Spec ID:** `WCTS-0002`
- **Version:** `1.9.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:**
  - **Implemented:** `qualiaDB/core-ontologies/v19-nomenclature-lexicon.n3` (677 lines, Layers 0–2 RDFS axioms), `qualiaDB/core-ontologies/v19-bridge.n3` (214 lines, zero-`owl:sameAs` legacy reconciliation), `qualiaDB/core-ontologies/v19-shacl-shapes.n3` (547 lines, 15 named SHACL node shapes: `0`, `1`, `2`, `2A`, `2B`, `3`, `4`, `4A`, `5`, `6`, `7`, `8`, `9`, `10`, `11`, `12`), `qualiaDB/core-ontologies/v19-n3logic-rules.n3` (202 lines, 11 deterministic rules `v19_rule_1..9` incl. `2a`, `2b`), `qualiaDB/core-ontologies/v19-containers.shex` (64 lines, ADR 0009 compact shapes), `qualiaDB/crates/qualia-core-db/src/modalities/logic/shacl_extensions/eis_firewall.rs` (zero-heap 4-way EIS firewall), `qualiaDB/crates/qualia-client-core/src/directory_user_ontology.rs::EnumeratedIdentity`, `qualiaDB/crates/qualia-mcp/src/tools/shacl.rs::validate_enumerated_identity_tool`.
  - **Proposed:** Full automated multilingual label coverage beyond current `en`/`fr`/`de`/`es` seed labels on `qlex:NomenclatureConstruct`, and automated N3Logic rule firing across remote federated QDNF streams beyond local `.q42` vault ingestion.
- **Canonical Namespaces:** All 17 `https://ns.civics.au/*` prefixes (`webizen:`, `qrel:`, `qctx:`, `qjur:`, `qlex:`, `qqualia:`, `qtool:`, `qdb:`, `poiesis:`, `vibe:`, `etalon:`, `anvil:`, `qfmt:`, `qinst:`, `qstream:`, `qhmc:`, `qprod:`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`

---

## 1. Scope & Humanitarian-Downward Layer Hierarchy

This specification defines the normative machine-readable lexicon, namespace registry, legacy reconciliation bridge, closed-world SHACL validation suite, ShEx compact container grammar, deterministic N3Logic inference rules, and zero-heap **4-Way Identity Firewall (`EIS` = `qdb:EnumeratedIdentityState`)** for QualiaDB v1.9 (`M¹⁰ × E¹⁰`).

In automated reasoning and synthesis engines, **ontological hierarchy governs inference**. All v1.9 vocabularies are strictly ordered downward from humanitarian premises:
- **Layer 0 (Human Dignity, Universal Belonging & Relational Agency):** `webizen:InformaticsFiduciary`, `qdb:NaturalPerson`, `qdb:InalienableHumanNature`, additive `qctx:HumanBelongingContinuum`, directional `qrel:*` boundary relations, 4-way `EIS` identity firewall, `qqualia:*` non-extractive relational qualia, and `qtool:*` supportive tool boundaries.
- **Layer 1 (Life-Affirming Linguistics, Infosphere Context & Harm Accountability):** `qlex:AntiDissociativeBoundaryAxiom`, `qlex:NomenclatureConstruct`, `qdb:ForensicHarmRecord` (`FHAR`), composable `qctx:InfosphereLayer` (`UtteranceContextFrame`, `ContextualLexicalSense`, `LexicalFossilization`), `qjur:JurisdictionalLayer`, `poiesis:HolisticPraxisConcept`, and `poiesis:CreativeWork`.
- **Layer 2 (Spatiotemporal & Epistemic Synthesis, Formats & Physics):** `qfmt:*` container classes, anti-dissociative nomenclature (`CharacterizedForm` `STEM-E`, `EngineeredTwin`, `CharacterizedPlace` `STEP`, `CausalTemporalWeave` `CTH`, `SpatialLens` `SPP`, `ChronicleContainer` `HMC`, `QualiaContinuumFramework` `QCF`), 9-stage `qprod:*` pipeline, `M0–M3` `CommonsMaturityTier`, `qstream:Tier0..4`, `qhmc:OntologicalIndex`, `qinst:SemanticInstrument`, full-spectrum `.emf`/`.qac` wave physics, and `qdb:CorrelatedWindField`.

---

## 2. Canonical `https://ns.civics.au/*` Prefix Registry (**Implemented**)

Reference file: `qualiaDB/core-ontologies/v19-nomenclature-lexicon.n3`.

All 15 core domain prefixes plus `vibe:` and `qfmt:` (17 total `https://ns.civics.au/*` prefixes) are normative alongside RDFS-profiled open standards (`rdf:`, `rdfs:`, `xsd:`, `sh:`, `skos:`, `dcterms:`, `log:`, `prov:`, `odrl:`, `oa:`, `time:`, `geo:`, `crm:`, `lrm:`):

| Layer | Prefix | Canonical Namespace IRI | Role |
| :---: | :--- | :--- | :--- |
| L0 | `webizen:` | `https://ns.civics.au/webizen/fiduciary#` | Personal Informatics Fiduciary stewardship |
| L0 | `qrel:` | `https://ns.civics.au/qualiadb/relations#` | Asymmetric, non-transitive `DirectionalBoundaryRelation` algebra |
| L0/L1 | `qctx:` | `https://ns.civics.au/qualiadb/infosphere-layers#` | `HumanBelongingContinuum`, `InfosphereLayer`, lexical fossilization |
| L1 | `qjur:` | `https://ns.civics.au/qualiadb/jurisprudence#` | Legislative enactment & judicial interpretation layers |
| L0/L1 | `qlex:` | `https://ns.civics.au/qualiadb/lexicon#` | Polysemy firewalls, anti-dissociative axioms, `NomenclatureConstruct` |
| L0 | `qqualia:` | `https://ns.civics.au/qualiadb/relational-qualia#` | Individual & social relational qualia (non-scorable) |
| L0 | `qtool:` | `https://ns.civics.au/qualiadb/tool-modality#` | `SupportiveInstrument`, `PurposeLimitationCharter`, disclosure |
| L0–L2 | `qdb:` | `https://ns.civics.au/qualiadb/core#` | Core classes (`NaturalPerson`, `EIS`, `STEM-E`, `STEP`, `CTH`, `SPP`, `HMC`, physics) |
| L1/L2 | `poiesis:` | `https://ns.civics.au/qualia-poiesis/biosphere-techne#` | `BiosphereModelForm`, `EngineeredTwin`, `HolisticPraxisConcept`, `CreativeWork` |
| L2 | `vibe:` | `https://ns.civics.au/vibescript/runtime#` | `InstructiveDirectionEnvelope`, `pulse`/`aura` runtime handlers |
| L2 | `etalon:` | `https://ns.civics.au/etalon/compute#` | `ComputeKernelDescriptor` for Prism-validated WESL/WGSL |
| L2 | `anvil:` | `https://ns.civics.au/anvil/hardware#` | `HardwareCapabilityProfile` governing adaptive Tier-0..4 budgets |
| L2 | `qfmt:` | `https://ns.civics.au/qualiadb/formats#` | Native container formats (`.q42`, `.10d`, `.m64`, `.p64`, `.emf`, `.qac`, `.hmc`, `.vibe`) |
| L2 | `qinst:` | `https://ns.civics.au/qualiadb/semantic-instruments#` | Specialist `SemanticInstrument` capsules (`WCTS-0032`) |
| L2 | `qstream:` | `https://ns.civics.au/qualiadb/adaptive-streaming#` | `Tier0_ReferenceMaster` .. `Tier4_DistantHorizonProxy` |
| L2 | `qhmc:` | `https://ns.civics.au/qualiadb/hmc-index#` | `OntologicalIndex`, `StructuralCohortSelector`, `WavebandCoverageDescriptor` |
| L2 | `qprod:` | `https://ns.civics.au/qualiadb/production#` | `Stage1_Discover` .. `Stage9_SealAndStream`, `M0..M3` maturity tiers |

---

## 3. Zero-`owl:sameAs` Legacy Namespace Reconciliation Bridge (`v19-bridge.n3`) (**Implemented**)

Reference file: `qualiaDB/core-ontologies/v19-bridge.n3`.

To preserve zero-breakage interoperability with existing `0.0.41.6` `.q42` volumes while establishing `https://ns.civics.au/*` as canonical, **every cross-namespace mapping MUST use strictly `rdfs:subClassOf`, `rdfs:subPropertyOf`, `skos:closeMatch`, or directional `qrel:*` predicates — NEVER `owl:sameAs` and NEVER `owl:Thing`**:

| Legacy Prefix (`0.0.41.6`) | Canonical v1.9 Target | Bridge Relation(s) |
| :--- | :--- | :--- |
| `q42:`, `q42legacy:`, `qtop:` | `qdb:`, `qfmt:` | `qdb:CharacterizedForm rdfs:subClassOf qtop:Entity; skos:closeMatch q42:Entity`; `qdb:CharacterizedPlace rdfs:subClassOf qtop:PlaceOrEcosystemEntity`; `qdb:hasProvenanceNquin rdfs:subPropertyOf q42:hasProvenance`. |
| `values:`, `self:`, `sanctuary:` | `qdb:`, `webizen:`, `qrel:`, `qctx:`, `qqualia:` | `qdb:NaturalPerson skos:closeMatch values:NaturalPerson; rdfs:subClassOf values:Agent`; `qdb:InalienableHumanNature rdfs:subClassOf self:HumanBeing`; `webizen:InformaticsFiduciary rdfs:subClassOf sanctuary:FiduciaryBoundary`; `qrel:identifiesViaInstrument rdfs:subPropertyOf self:boundIdentifier`. |
| `jur:`, `cml:`, `policy:` | `qjur:`, `qtool:` | `qjur:JurisdictionalLayer rdfs:subClassOf qctx:InfosphereLayer; skos:closeMatch jur:Jurisdiction, cml:NormativeContext`; `qtool:PurposeLimitationCharter rdfs:subClassOf odrl:Policy, policy:Policy`. |
| `poiesis-legacy:` (`ns.webcivics.net/poiesis#`) | `poiesis:` (`ns.civics.au/qualia-poiesis/biosphere-techne#`) | `skos:closeMatch` across `BiosphereModelForm` (`DarwinianTaxon`), `EngineeredTwin` (`ManufacturedProperty`), `HolisticPraxisConcept`, `CreativeWork`. |
| `si:`, `cap:` | `qinst:` | `qinst:SemanticInstrument rdfs:subClassOf si:SemanticInstrument; skos:closeMatch cap:CapabilityInstrument`; `qinst:governsTraitOrPhenomenon rdfs:subPropertyOf si:appliesToDomain`. |
| `sense:`, `obs:` | `qdb:`, `qhmc:` | `qdb:FaunaSensoriumProfile rdfs:subClassOf obs:ObserverStandpoint`; `qdb:SpatialLens rdfs:subClassOf obs:ProjectionLens`; `qhmc:WavebandCoverageDescriptor skos:closeMatch sense:SpectralBand, sense:AcousticBand`. |
| `pc:`, `custody:`, `hro:` | `odrl:`, `qprod:` | `pc:PermissiveCommonsDischarged` & `pc:PermittedFreeCommons rdfs:subClassOf odrl:Policy`; `custody:PathwayAAcceptedContract rdfs:subClassOf hro:ContractAndIPLicence, odrl:Policy`; `qprod:CommonsMaturityTier skos:closeMatch hro:VerificationStatus`. |

---

## 4. Named-Resource SHACL Validation Suite (`v19-shacl-shapes.n3`) (**Implemented**)

Reference file: `qualiaDB/core-ontologies/v19-shacl-shapes.n3`.

**Named-Shape Streaming Convention:** Every `sh:PropertyShape` and `sh:NodeShape` negative guard (`sh:not`) MUST be declared as a named IRI resource (zero nested blank nodes) so `qualia-core-db`'s `turtle_shapes::shapes_from_turtle` compiles and evaluates every shape directly in streaming `.q42` ingestion. `owl:Thing` and `owl:sameAs` appear **strictly** inside negative guard shapes (`qdb:NotOwlThingShape`, `qdb:HasOwlSameAsGuardShape`) referenced via `sh:not`.

| # | Shape IRI | Target Class | Normative Constraints |
| :---: | :--- | :--- | :--- |
| `0` | `qdb:NaturalPersonAntiCaptureShape` | `qdb:NaturalPerson` | `sh:not owl:Thing`, `sh:not owl:sameAs`. |
| `1` | `qctx:HumanBelongingDignityShape` | `qdb:NaturalPerson` | `sh:not bloodQuantumFraction`, `sh:not exclusiveRacialCheckbox`, `maxCount 1` `webizen:InformaticsFiduciary`. |
| `2` | `qdb:EnumeratedIdentityStateShape` | `qdb:EnumeratedIdentityState` | `>= 2` `qrel:supportedByCryptoIdentifier`, `>= 1` `qrel:bindsEntityCentricDataset`, `>= 1` `webizen:InformaticsFiduciary`, `sh:not commercialPlatformOwner`, `sh:not owl:sameAs`. |
| `2A` | `qtool:SupportiveToolSuitabilityShape` | `qtool:SupportiveInstrument` | `interactionPosture` in 4 supportive values, `preservesHumanDiscretion true`, `sh:not issuesUnappealableHumanDecree`, `sh:not extractsBehavioralScoreFromQualia`. |
| `2B` | `qtool:ServiceCorrespondenceIntegrityShape` | `qtool:PurposeBoundedServiceActivity` | `disclosedAgentInvolvement true`, `odrl:hasPolicy` (`PurposeLimitationCharter`), `prov:wasAssociatedWith`, `sh:not employsAdversarialProvocationElicitation`. |
| `3` | `qdb:SpatialLensAccessibilityShape` | `qdb:SpatialLens` | `governedByFiduciary`, `sensorySafetyMode` in 4 serene modes, `providesFallbackLens "PageLens_and_MapLens"`. |
| `4` | `poiesis:HolisticPraxisShape` | `poiesis:HolisticPraxisConcept` | Requires living organism, anatomical part, `.m64` matter interaction, action Weave, and provenance nquin. |
| `4A` | `poiesis:CreativeWorkFootingShape` | `poiesis:CreativeWork` | Requires `dcterms:title`, `prov:wasAttributedTo`, `qdb:epistemicModality`, `dcterms:license`. |
| `5` | `qdb:CharacterizedFormShape` | `qdb:CharacterizedForm` | Requires `.10d` tensor, `.m64` record, `.q42` provenance, `epistemicAttestationLevel` (5 values), `temporalBounds`, `sh:not owl:Thing`. |
| `6` | `qprod:SealReadyChronicleElementShape` | `qprod:SealReadyChronicleElement` | Requires all 5 strata (`.10d`, `.m64`, temporal, `.q42`, license) + `prov:wasGeneratedBy qprod:ProductionStageActivity`. |
| `7` | `qhmc:ChronicleOntologicalIndexShape` | `qdb:ChronicleContainer` | Requires `qhmc:hasOntologicalIndex`, `indexesScaleStrata`, `includesTier0Master`, `includesProgressiveDerivatives`, `chunkStreamOffsetTable`. |
| `8` | `qprod:HumanAttestationAndMaturityShape` | `qdb:CharacterizedForm` | Requires `commonsMaturityTier`; `sh:not` (`M2|M3` AND `attestedSolelyByProbabilisticAgent true`); `sh:not` (`M2|M3` AND `usesLegacyHexColorFallback true`). |
| `9` | `qinst:SemanticInstrumentShape` | `qinst:SemanticInstrument` | Requires `prov:wasAttributedTo`, `qinst:governsTraitOrPhenomenon`, `odrl:hasPolicy`. |
| `10` | `qfmt:WavePhysicsDomainIntegrityShape` | `qhmc:WavebandCoverageDescriptor` | Requires `waveDomain` in `{"electromagnetic-emf", "mechanical-acoustic-qac"}`, `minFrequencyHz`, `maxFrequencyHz`, `prov:wasGeneratedBy`. |
| `11` | `qdb:WaveMatterEnergyBalanceShape` | `qdb:WaveMatterInteractionProfile` | Requires complex refractive index, `solarBandAbsorptance`, `thermalLwIrEmissivity`, `qrel:couplesAbsorbedEmfToMatterState`. |
| `12` | `qdb:CorrelatedWindFieldShape` | `qdb:CorrelatedWindField` | Requires `vibe:InstructiveDirectionEnvelope`, `couplesWindConvectionAndLatentFluxTo`, `drivesAeroAcousticQacState true`. |

---

## 5. Eleven Deterministic N3Logic Guardrail & Uplift Rules (`v19-n3logic-rules.n3`) (**Implemented**)

Reference file: `qualiaDB/core-ontologies/v19-n3logic-rules.n3`. Uses flat blank-node handles (`_:harm`, `_:policy`, `_:dispatch`, `_:balance`, `_:kernels`) for native `N3Parser` compatibility:

| Rule ID | Layer | Trigger → Consequent |
| :--- | :---: | :--- |
| `v19_rule_1` | L0 | Commercial platform asserting ownership/equivalence over `NaturalPerson` → emits `qdb:ForensicHarmRecord` (`coercive-identity-capture`, `UDHR-Art6`, `ICCPR-Art16/17`), mandates `qrel:identifiesViaInstrument`. |
| `v19_rule_2` | L0 | `KinshipOfLoveAndNurture` uniting two parents → propagates undivided poly-ancestral bioregional lineages and cultural heritages to child with `qdb:SharedHumanDignity`. |
| `v19_rule_2a` | L0 | `ProbabilisticSynthesisAssistant` attempting `"autonomous-truth-arbiter"` → emits `ForensicHarmRecord` (`authoritarian-tool-misapplication`), downgrades to `supportive-proposal`. |
| `v19_rule_2b` | L0/L1 | Hidden coaching AI engaging in `"provocative-or-derogatory-elicitation"` → emits `ForensicHarmRecord` (`undeclared-agent-proxy-elicitation`, `provocation-based-token-maxing`, `mandate-purpose-creep`), attributes orchestration to system operator rather than scapegoating frontline worker. |
| `v19_rule_3` | L1 | Utterance token + `UtteranceContextFrame` (`languageTag`, `temporalEpoch`) matching `ContextualLexicalSense` → binds `qrel:contextualSenseInLayer`. |
| `v19_rule_4` | L1 | Every `qdb:SpatialLens` → mandates `"serene-hospitality-default"`, user-controlled time scrubbing, provenance overlay toggle, and one-click escape to `PageLens`/`MapLens`. |
| `v19_rule_5` | L2 | `synth:SynthesisRequest` with `deprecatedLegacyTerm` → resolves canonical `NomenclatureConstruct` acronym/human name and prohibits raw `model/gltf-binary` / `model/obj` output. |
| `v19_rule_6` | L2 | `SpatialLens` viewing `CharacterizedPlace` at scale band → binds `qstream:adaptiveStreamingPolicy` over `qhmc:chunkStreamOffsetTable` and assistive lens scale. |
| `v19_rule_7` | L2 | `AtmosphericPressureTroughField` + `StructuralCohortSelector` (`branchDiameterBand`) + `qinst:SemanticInstrument` → dispatches `GPU_ComputeShader_SIMD_WGSL` over `.m64`/`.10d`, prohibiting baked vertex animation textures. |
| `v19_rule_8` | L2 | `CharacterizedForm` with `.m64` + `WaveMatterInteractionProfile` under `hasSolarIrradianceField` → enforces $\rho(\lambda) + \tau(\lambda) + \alpha(\lambda) = 1$, Kirchhoff LWIR re-emission, and interior heat conduction. |
| `v19_rule_9` | L2 | `vibe:InstructiveDirectionEnvelope` commanding `CorrelatedWindField` → evaluates reduced-order GPU kernels coupling aero-elastic cohorts, convection/buoyancy, evaporative latent flux, aerosols, `.qac` aero-acoustics, and water capillary Fresnel glint. |

---

## 6. ShEx Compact Container Schema (`v19-containers.shex`, ADR 0009) (**Implemented**)

Reference file: `qualiaDB/core-ontologies/v19-containers.shex`. Preserves exact ADR 0009 shape identifiers bound to canonical v1.9 IRIs:
- **`<ChronicleHMCShape>`:** `a [ qdb:ChronicleContainer ]`, `qdb:containerFormat [ qfmt:HMC_HypermediaContainer ]`, `verifyGraphDigest`, `qhmc:hasOntologicalIndex`, `infosphereContextLayers+`, `primaryArchivalAssets+`, `encapsulatesPlace @<LivingPlaceSTEPShape>+`, `encapsulatesWeave @<WeaveCTHShape>+`.
- **`<LivingPlaceSTEPShape>`:** `a [ qdb:CharacterizedPlace ]`, `temporalHorizon+`, `epistemicFrames+`, `containsEntity @<LivingFormSTEMEShape>+`, `hasEnvironmentalField+`.
- **`<LivingFormSTEMEShape>`:** `a [ qdb:CharacterizedForm poiesis:BiosphereModelForm poiesis:EngineeredTwin ]`, `.10d` tensor, `.m64` profile, `.emf`/`.qac` wave profiles (`*`), provenance nquin (`+`), `qprod:commonsMaturityTier` (`M0..M3`), `epistemicAttestationLevel` (5 values).
- **`<WeaveCTHShape>`:** `a [ qdb:CausalTemporalWeave ]`, `nquinHypergraph+`, optional `vibe:hasPulseHandler*` / `vibe:hasAuraHandler*`.

---

## 7. Four-Way Identity Firewall (`EIS` = `qdb:EnumeratedIdentityState`) (**Implemented**)

Reference implementations:
- Core zero-heap engine: `qualiaDB/crates/qualia-core-db/src/modalities/logic/shacl_extensions/eis_firewall.rs`
- Client directory model: `qualiaDB/crates/qualia-client-core/src/directory_user_ontology.rs::EnumeratedIdentity`
- MCP verification surface: `qualiaDB/crates/qualia-mcp/src/tools/shacl.rs::validate_enumerated_identity_tool`

### 7.1 Canonical `EIS` Definition & Four Disjoint Facets (`IdentityFacetKind`)

The retired phrase *"Entity Identity System"* is superseded by **`EIS` = `Enumerated Identity State`** (`qdb:EnumeratedIdentityState`). Four facets are strictly separated:
1. `IdentityFacetKind::InalienableHumanNature` (`qdb:InalienableHumanNature`) — non-capturable living personhood.
2. `IdentityFacetKind::CohortSamenessAttribute` (`qdb:CohortSamenessAttribute`) — time-bounded role/affiliation.
3. `IdentityFacetKind::EnumeratedIdentityState` (`qdb:EnumeratedIdentityState`) — sole valid technical state definition:
   $$\text{EIS}(a, C, \Delta t) = \langle \{id_1, \dots, id_k\}_{\text{crypto}}, \{D_1, \dots, D_m\}_{\text{entity}}, J_{\text{fiduciary}} \rangle$$
4. `IdentityFacetKind::IdentifierInstrument` (`qdb:IdentifierInstrument`) — revocable cryptographic handle / `did:qi` / `did:q42` bound solely via `qrel:identifiesViaInstrument`.

### 7.2 Zero-Heap Evaluation Order & Verdicts (`validate_enumerated_identity_firewall`)

`validate_enumerated_identity_firewall(input: &EisFirewallInput, min_distinct, min_attested)` runs with **zero heap allocations** (Tier-1 42 MiB Prolog Sentinel compliant) and checks 7 fail-closed invariants in exact order:

| Check Order | Failure Condition | `EisFirewallVerdict` | MCP Verdict Code |
| :---: | :--- | :--- | :--- |
| 1 | `asserts_owl_same_as_person == true` | `OwlSameAsPersonCapture` | `"owl_same_as_person_capture"` |
| 2 | `has_commercial_platform_owner == true` | `CommercialPlatformCapture` | `"commercial_platform_capture"` |
| 3 | `uses_identifies_via_instrument == false` | `InvalidInstrumentRelation` | `"invalid_instrument_relation"` |
| 4 | `fiduciary_id` is `None` or `Some(0)` | `MissingFiduciary` | `"missing_fiduciary"` |
| 5 | `entity_dataset_count == 0` | `MissingEntityDataset` | `"missing_entity_dataset"` |
| 6 | `< max(min_distinct, 2)` distinct or `< max(min_attested, 2)` distinct crypto-attested `IdentifierBinding`s (deduplicating repeated `identifier` hashes against spoofing and excluding `CryptoScheme::Unknown`) | `Underdetermined { distinct, attested }` | `"underdetermined"` |
| 7 | Any binding asserts certainty (`confidence >= 1.0` or non-finite — KD-20 noisy-OR guard) | `DefinitiveCollapse` | `"definitive_collapse"` |

Only when all 7 invariants pass does the validator return `EisFirewallVerdict::Valid { distinct, attested, entity_datasets, fiduciary_id, aggregate_confidence }` with `aggregate_confidence < 1.0`.

---

## 8. Conformance Checklist

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `LEX-CONF-01` | All 17 `https://ns.civics.au/*` prefixes resolve identically across `v19-nomenclature-lexicon.n3`, `v19-bridge.n3`, `v19-shacl-shapes.n3`, `v19-n3logic-rules.n3`, and `v19-containers.shex`. | Implemented |
| `LEX-CONF-02` | `v19-bridge.n3` contains zero `owl:sameAs` and zero `owl:Thing` assertions. | Implemented |
| `LEX-CONF-03` | All 15 named SHACL node shapes in `v19-shacl-shapes.n3` use zero nested blank nodes and pass streaming compilation. | Implemented |
| `LEX-CONF-04` | All 11 `v19_rule_*` N3Logic rules parse cleanly under native `N3Parser`. | Implemented |
| `LEX-CONF-05` | `validate_enumerated_identity_firewall` enforces all 7 fail-closed EIS checks with zero heap allocations across `qualia-core-db`, `qualia-client-core`, and `qualia-mcp`. | Implemented |
