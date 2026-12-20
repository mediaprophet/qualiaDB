# `qprod:` Production Pipeline, `M0–M3` Maturity Claims, Synth Form Validation & Story Bible Standard

- **Spec ID:** `WCTS-0033`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:**
  - **Implemented:** `qualiaDB/core-ontologies/{v19-nomenclature-lexicon.n3,v19-shacl-shapes.n3,synth-story-bible.n3,synth-story-bible.shacl.n3}`, `synth/src/model_validation.rs` (`FORM_VALIDATION_SCHEMA = "synth.computational-form-validation/v1"`, `OUTPUT_VERIFICATION_SCHEMA = "synth.output-verification/v1"`, `PLENUM_ASSET_SCHEMA_V2 = "hmc-asset-schema/v2"`, `KinematicLodTier` `KLOD0..3`, `RadialLayerSample`, `ShExNodeSample`, `verify_shex_shapemap_and_cyclic_topology`, `synth_convert_3d`), `synth/AGENTS.md` (1,186 catalog morphisms across 84 categories / 3,558 `NQuin48` contract facts, `production16` quality profile), `wellfair/wellfare-core/src/fiduciary.rs::ProductionStage`, `mediaprophet/license/src/paydown_gate.py` (`HIGH_MATURITY_TIERS` fail-closed checks).
  - **Proposed:** Automated native CI/runtime enforcement of the full `ecopunk.model-completion-claims/v1` tri-target completion gate (`TOOL-12` / engine `G78`, currently instruction-level in `ecopunk/docs/planning/tech/assets/model-completion-claims.md`), and end-to-end consumer adoption of differential 3D codecs (`qualia-sim/src/differential_codec.rs`) and operator lossless tiles (`inference/operator_package/lossless_tile.rs`) documented in `hypermedia-production/docs/codec-boundaries.md`.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/production#` (`qprod:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/hmc-index#` (`qhmc:`), `https://ns.civics.au/qualiadb/adaptive-streaming#` (`qstream:`), `https://ns.civics.au/qualia-poiesis/biosphere-techne#` (`poiesis:`), plus Story Bible `https://ns.webcivics.net/synth-story#` (`story:`) and `https://ns.webcivics.net/sanctuary#` (`sanctuary:`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`

---

## 1. Scope & Production Authority Boundaries

This specification standardizes the end-to-end production lifecycle for **Characterized Forms (`STEM-E`)**, **Engineered Twins**, **Characterized Places (`STEP`)**, **Weaves (`CTH`)**, and **Chronicles (`.hmc`)** across Webizen AI Synth (`0.0.41.34`), Hypermedia-Production, Ecopunk, Poet, and QualiaDB:
- **Producer vs. Visitor Runtime Separation:** Webizen AI Synth is the development/production tool (produce, preview, compile, validate). QualiaPortal + the world host is the visitor runtime. Per-scene Rust files are prohibited; assets are authored as N3 ontologies + `.vibe` scripts + external `.10d`/`.m64`/`.emf`/`.qac`/`.q42`/`.hmc` files.
- **Repository Domain Split:** Made-world manufactured artifacts (`domain=made_world`) live under `qualia-poiesis`; biosphere taxa (`domain=biosphere`) live under `intenteco` and require an admitted evidence `.q42` before production when `fiction=false`.

---

## 2. Nine-Stage `qprod:` Production Lifecycle (**Implemented**)

Reference definitions: `qualiaDB/core-ontologies/v19-nomenclature-lexicon.n3`, `wellfair/wellfare-core/src/fiduciary.rs::ProductionStage`.

Every `qprod:SealReadyChronicleElement` MUST trace its provenance via `prov:wasGeneratedBy` to `qprod:ProductionStageActivity` (`qprod:SealReadyChronicleElementShape`) across nine ordered stages:

| Stage | Canonical IRI | Agent Acronym | Normative Output & Gate |
| :---: | :--- | :--- | :--- |
| 1 | `qprod:Stage1_Discover` | `STAGE-1:DISCOVER` | Archival retrieval, multi-sensor field captures, scans, source provenance. |
| 2 | `qprod:Stage2_Specify` | `STAGE-2:SPECIFY` | Normalized `.q42` nquins, `qctx`/`qjur` layers, meronymic bounds, SHACL requirements. |
| 3 | `qprod:Stage3_Plan` | `STAGE-3:PLAN` | Bill-of-elements, part-whole hierarchies, clean-room attribution, Anvil budgets. |
| 4 | `qprod:Stage4_Craft` | `STAGE-4:CRAFT` | Tier-0 Reference Master `.10d` v2 (`HOLO` `0x0306` + `AREF`/`IOVR`/`INST`) tensors. |
| 5 | `qprod:Stage5_Substantiate` | `STAGE-5:SUBSTANTIATE` | Calibrated `.m64` matter/biochemical records, `.emf` spectral profiles, `.qac` acoustics. |
| 6 | `qprod:Stage6_Actuate` | `STAGE-6:ACTUATE` | `SKL2` biomechanical rigging, `.p64` weights, `.vibe` `pulse`/`aura` & `CTH` Weave accounts. |
| 7 | `qprod:Stage7_Accept` | `STAGE-7:ACCEPT` | Pass/fail audit vs Stage-2 requirements, SHACL/ShEx shapes, verify-graph equivalence. |
| 8 | `qprod:Stage8_Derive` | `STAGE-8:DERIVE` | Deterministic derivative tiers `Tier-1..4` (`prov:wasDerivedFrom` Tier-0 Reference Master). |
| 9 | `qprod:Stage9_SealAndStream` | `STAGE-9:SEAL-STREAM` | 4 KB page-aligned `QBDL` v1 `.hmc` Chronicle with header-discoverable `qhmc:OntologicalIndex`. |

---

## 3. `M0–M3` `CommonsMaturityTier` Fail-Closed Gate (**Implemented**)

Reference definitions: `v19-nomenclature-lexicon.n3`, `v19-shacl-shapes.n3` (Shape 8 `qprod:HumanAttestationAndMaturityShape`), `license/src/paydown_gate.py`.

| Tier | Canonical IRI | Semantic Qualification |
| :---: | :--- | :--- |
| `M0` | `qprod:M0_AgentSeededProvisionalSketch` | Initial agent-seeded sketch; MUST be honestly labelled provisional. |
| `M1` | `qprod:M1_StructurallyAndCohortParameterized` | Structural topology, cohorts, and dimensional parameterization established. |
| `M2` | `qprod:M2_PhysicsAndPhenomenonCoupled` | Coupled `.m64`/`.emf`/`.qac` physics & `qinst:SemanticInstrument` evaluation verified. |
| `M3` | `qprod:M3_SpecialistAndCommunityAttestedBenchmark` | Specialist domain review and community-attested reference benchmark. |

**Mandatory Fail-Closed Gate Invariants (Enforced in SHACL, `QBDL` BundleVerifier, and `paydown_gate.py`):**
1. **Zero AI Self-Attestation at `M2`/`M3`:** Any `CharacterizedForm` declaring `commonsMaturityTier` in `{M2, M3}` with `qprod:attestedSolelyByProbabilisticAgent = true` MUST fail closed (`qprod:AiSelfAttestedHighMaturityShape`).
2. **Zero Legacy HEX Fallback at `M2`/`M3`:** Any `CharacterizedForm` declaring `commonsMaturityTier` in `{M2, M3}` with `qdb:usesLegacyHexColorFallback = true` MUST fail closed (`qprod:LegacyHexHighMaturityShape`); calibrated `.emf` wave-matter profiles are required.

---

## 4. `ecopunk.model-completion-claims/v1` Tri-Target Dossier Obligations (**Proposed Native Gate / Normative Process**)

Reference specification: `ecopunk/docs/planning/tech/assets/model-completion-claims.md`.

No complete species/thing embodiment may be declared done without a pinned per-model dossier (`claims.json`, inventories, editable sources, evidence index, reviews, external HMC receipt):
- **Three Mandatory Deliverable Profiles (Non-Waivable):** **Film**, **Open-World Game**, and **Cartoon** representations are required for every complete package. Film and game specify delivery/quality targets; cartoon specifies a visual language that MUST also declare film/realtime delivery. Agents MUST NOT self-waive any of the three profiles via N/A.
- **Exhaustive Expansion (`repeat_by`):** Base catalogue rows (pinned to `deliverables.json` version/digest; 193 base rows + subject-specific extensions) expand across every compatible inventory dimension (profile × clip × variant, transitions, behaviours, execution modes). One walk cycle or screenshot NEVER satisfies an entire catalogue.
- **Disposition & Review Separation:** Every row/case records explicit applicability (`unassessed`, `required`, `not_applicable_proposed`, `not_applicable_authorized`), claim status (`unassessed`, `missing`, `partial`, `blocked`, `failed`, `satisfied`), and required independent review domains (`technical`, `visual`/`human_visual`, `domain`, `rights`, `accessibility`, `audio`/`human_audio`). Producer/agent claims NEVER substitute for required human judgement.
- **External Final-Hash Receipt:** To avoid self-referential hashing, embedded manifests bind source/content digests while the final whole-HMC digest and validation verdict live in an external release receipt.
- **Execution Honesty:** Native no-JS/V8 qualification and WASM/browser projections are separate axes; a WASM screenshot cannot satisfy native evidence, and vice versa.

---

## 5. Synth 1,186-Morphism Catalog & `synth.computational-form-validation/v1` (**Implemented**)

Reference implementations: `synth/AGENTS.md`, `synth/src/model_validation.rs`.

### 5.1 Catalog, Quality Profiles & Holographic 10D v2 Primacy

- **Catalog Count:** **1,186 live morphisms** (`150` legacy seed + `1,036` expansion across `84` categories and `3,558` `NQuin48` contract facts).
- **Determinism & Create-Only Safety:** Repeated `synth produce` runs on identical source MUST yield matching SHA-256 HMC digests; unknown argument keys fail closed; output paths are strictly create-only.
- **Quality Profiles & Memory Separation:** Default `production16` / `authoring` allows `128 MiB` per `.10d` ring, `2 GiB` aggregate resources, `2,304 MiB` package budget (`2e9` work units; mesh caps 200k verts / 400k tris) — strictly separate from the **42 MiB Prolog Sentinel** (`.q42` symbolic hot-path) and the `.p64` VRAM ledger (6 GiB default).
- **Holographic Primacy & 7-Layer Hierarchy (`L0`–`L6`):** Every sealed `.10d` v2 MUST include `HOLO` (`0x0306`), `AREF`/`IOVR`/`INST` two-tier constituency for assemblies, `CBLD` CBOR-LD (`0x0305`), `PRV1` provenance, and `L0`–`L6` (`L6 = L6QuantumPhysics`) strata declarations.

### 5.2 `KinematicLodTier` (`KLOD0`..`KLOD3`) & Required Subject-Class Parameters

| Tier | Max Active Joints | Runtime Profile |
| :---: | :---: | :--- |
| `KLOD0` | `256` | Hero / Cinema / Local GPU (`SKL2` + VBD soft-tissue + Cosserat rods + `PROC1`). |
| `KLOD1` | `128` | Interactive Native & Desktop WebGPU (DQS + 8-channel morphs + reduced Cosserat). |
| `KLOD2` | `24` | Constrained WASM / WebGL2 / Mid-distance (24–32 cardinal joints + `PROC1`). |
| `KLOD3` | `1` | Distant Horizon / Crowd proxy (root transform + harmonic `PROC1` or `IMPO` impostor). |

Every `ComputationalParameterField` carries `value`, `qudt_unit`, `claim_basis` (`Measured` | `Described` | `Derived` | `StatisticallyCalibrated` | `PhylogeneticallyBracketed` | `ModelAssumption` | `ArtisticChoice` | `Unknown`), `epistemic_tier`, and `ReferenceBinding` (`q42_assertion` | `bookmark_iri` | `doi` | `standard`). `required_fields_for_subject_class()` enforces mandatory parameter sets for `VascularPlant`/`Flora`, `VertebrateFauna`/`HumanAnatomy`, and `MechanicalVehicle`/`MadeArtefact`.

### 5.3 Anatomical Containment, 3-Stage `ShEx → N3Logic → SHACL` & 4-Regime Pathology (`model_validation.rs`)

1. **Cavity SDF Containment & Radial Tissue Depth ($d \in [0, 1]$):**
   - Visceral organs (`internal_organ`) MUST declare `parent_cavity_id`, compliant serous/fascial `suspended_by_id`, and signed distance $\phi_{\text{parent}}(\mathbf{p}) \le -\epsilon$.
   - Limb/body-wall layers map strictly along radial depth $d$: `periosteum_capsule` `[0.00, 0.08]`, `ligament_deep_tendon` `[0.05, 0.20]`, `musculature` `[0.15, 0.75]` ($\det(\mathbf{F}) \in [0.85, 1.15]$), `subcutis_fascia` `[0.75, 0.92]`, `dermis_epidermis` `[0.92, 1.00]`.
   - Botanical cross-sections map along `pith_heartwood` `[0.00, 0.45]`, `sapwood_xylem` `[0.45, 0.82]`, `cambium_phloem` `[0.82, 0.92]`, `periderm_bark_cuticle` `[0.92, 1.00]`.
   - Muscles/ligaments require $\ge 2$ distinct `enthesis_bindings` (`max_enthesis_uv_drift_m <= 1e-4` m), optional `diaphyseal_growth_s_range` $s \in [0, 1]$, and `retinaculum_or_compartment_id` pulleys across polyaxial joints.
2. **3-Stage Semantic Validation (`ShEx → N3Logic → SHACL`):**
   - **ShEx (`verify_shex_shapemap_and_cyclic_topology`):** Rejects `owl:Thing`/`owl:Nothing`/`NamedIndividual` scaffolding; validates stratified cyclic links (`articulatesWith`, `anastomosesWith`, `branchOf`); enforces streaming `.hmc` union states: `LoadedHmcPayload` (wire token in `model_validation.rs` requiring `sdf_buffer_offset` + `ten_d_vector_ref`) OR `WireframeStub` (requiring `bounding_sphere_radius > 0` + `chunk_endpoint`).
   - **N3Logic:** Transitive spatial closures (`fma:contained_in*`, `fma:deep_to*`), adipose spillover, systemic `IgE_Histamine_Surge` pulses.
   - **SHACL:** Closed-world biomechanical bounds and pathology exception gating.
3. **4-Regime Dynamic Pathology & Exception Guard (`has_verified_invasion_authorization`):**
   - `adipose_hypertrophy_hyperplasia`: Tracks $V_{\text{cell}}$ (pL), $\rho_{\text{cell}}$ ($\text{cells/mm}^3$), `retinacula_cutis_septa_tethers > 0`, and visceral spillover to `UBERON:0014454`.
   - `encapsulated_cyst_benign`: `is_encapsulated = true`, `boundary_behavior = "displace_only"`; cross-layer penetration forbidden unless `authorized_exception = "qualia:CystRupture"` with verified pathology provenance.
   - `malignant_invasive_neoplasm`: `tumor_to_host_stiffness_ratio > 1.0`, kinetics (`gompertzian`|`logistic`|`bertalanffy`), cross-layer invasion permitted ONLY with verified `DOID`/`HP`/`MP`/`IDO`/`NCBITaxon`/`MONDO` provenance and `authorized_exception` in `{"qualia:TissueInvasion", "qualia:Ulceration", "qualia:FollicularPortal", "qualia:CystRupture"}`.
   - `cutaneous_pathogen_rash`: `reaction_diffusion_pde_active = true` (2D manifold bistable PDE) and `independent_rash_mesh_count = 0` (zero standalone rash meshes).

---

## 6. Story Bible Ontology, Flick Timebase & Duty-of-Care SHACL (**Implemented**)

Reference ontologies: `qualiaDB/core-ontologies/{synth-story-bible.n3,synth-story-bible.shacl.n3}`.

| Shape / Rule | Normative Constraint |
| :--- | :--- |
| `story:StoryProjectShape` | Exact integer `story:flickRatePerSecond = 705600000` ($1\text{ flick} = 1 / 705{,}600{,}000\text{ s}$) and `story:computationalStrataMask` in `1..=127` (`L0..L6`). |
| `story:ShotSpecShape` | `story:startFlick >= 0` and `story:durationFlicks >= 1`. |
| `story:EpistemicTrack` | 5 explicit claim tracks: `EmpiricalTrack`, `AllegoricalTrack`, `CulturalTraditionTrack`, `FictionalTrack`, `PromotionalTrack`. |
| `story:CharacterSpecShape` & `story:VoiceLikenessConsentShape` | `sh:not owl:Thing`, `sh:not poiesis:PhysicalArtifact`. Living-person likeness/voice requires non-revoked (`consentRevoked = false`), project-scoped (`scopeProjectDid`) QECP dual verification (`qecpEd25519Verified = true` AND `qecpMlDsa87Verified = true`). |
| `story:StyleBibleSpecShape` | Mandatory `story:emfSurfaceProfileUri`, `emfKeyIlluminantKelvin` in `[1500.0, 25000.0]` K, and `story:usesLegacyHexColorTruth = false`. |
| `story:AudienceAdaptationProfileShape` | Photosensitive safety: `story:maxFlashHz` in `[0.5, 2.95]` Hz (strictly `< 3.0 Hz`, ITU-R BT.1702 / Harding); `pacingWordsPerMinute` in `[60, 230]`; `quantitativeDensityPermille` in `[0, 1000]`. |
| Sanctuary Taint N3Logic | `{ ?node sanctuary:TaintedLocalOnly true } => { ?node story:sanctuaryTainted true }` and `{ ?shot story:sanctuaryTainted true } => { ?shot story:externalBurstPermitted false }` (blocks external Colab/cloud burst on Sanctuary-tainted shots). |

---

## 7. Codec & Differential-Update Reuse Boundaries (`hypermedia-production/docs/codec-boundaries.md`)

- **No Duplicate Codecs:** Differential 3D prediction (`qualia-sim/src/differential_codec.rs`) and lossless base/XOR/SplitFloat16 tiles (`inference/operator_package/{lossless_tile.rs,delta_dist.rs}`) are owned by their respective crates; authoring libraries return typed values/buffers without inventing parallel container formats.
- **Delta Verification:** Every delta MUST bind its exact base revision and interpretation context, verify reconstructed digests, and preserve the previous admitted resource on failure. Target lossy profiles MUST NOT overwrite Tier-0 scientific masters.

---

## 8. Conformance Checklist

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `QPROD-CONF-01` | All 9 `qprod:Stage1_Discover..Stage9_SealAndStream` stages and `SealReadyChronicleElementShape` validate cleanly. | Implemented |
| `QPROD-CONF-02` | `M2`/`M3` fail closed on AI self-attestation or legacy HEX fallback in SHACL, `QBDL`, and `paydown_gate.py`. | Implemented |
| `QPROD-CONF-03` | `synth_validate_model` enforces `KLOD0..3`, cavity SDF containment, radial tissue depth, `ShEx → N3Logic → SHACL`, and 4-regime pathology exception guards. | Implemented |
| `QPROD-CONF-04` | Story Bible SHACL enforces `705,600,000` flicks/s, `< 3.0 Hz` (`<= 2.95 Hz`) Harding flash limit, QECP living-person consent, `.emf` style truth, and Sanctuary burst taint. | Implemented |
| `QPROD-CONF-05` | Native CI/runtime enforcement of `ecopunk.model-completion-claims/v1` tri-target (`film`/`open_world_game`/`cartoon`) completion gate. | Proposed (`TOOL-12` / `G78`) |
