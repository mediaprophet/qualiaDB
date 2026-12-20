# Poet Ontology Join Contract

- **Spec ID:** `WCTS-0054c`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Companion *(Companion to [`unified-authoring-mcp-contract-standard.md`](unified-authoring-mcp-contract-standard.md), `WCTS-0054`)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `poet@0.0.41.6`, `synth@0.0.41.6`
  - **Implemented:** `core-ontologies/v19-{nomenclature-lexicon,shacl-shapes,n3logic-rules,bridge}.n3`, `core-ontologies/v19-containers.shex`, `crates/qualia-core-db/shapes/{qualia-agency,poet-surface,geometry-asset}.shacl.ttl`, and the live **1,262-ID** `vibe:InvokeId` catalog in `poet_host/invoke/ids/mod.rs` (paired with `vibe::catalog::ALL_INVOKE_IDS`).
  - **Proposed:** Complete Aether native surface join coverage for remaining gated capabilities.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qdb:`, `qrel:`, `qctx:`, `qtool:`, `qprod:`, `qinst:`, `qfmt:`, `qhmc:`, `qlex:`, `vibe:`, `webizen:`); bridged via RDFS/`skos:closeMatch` to legacy `q42:`/`values:`/`self:`/`si:` in `core-ontologies/v19-bridge.n3`.
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Normative Join Rule

Every Poet authoring control or Aether native surface that claims a capability MUST cite a live, registered **`vibe:InvokeId`** from `poet_host/invoke/ids/mod.rs` (**1,262** live invoke IDs) paired with `vibe::catalog::ALL_INVOKE_IDS`. Aspirational dotted IRIs (`qualia.*`) are NOT valid joins; any missing bind MUST render as explicitly gated chrome (`WCTS-0054b`).

---

## 2. Canonical Ontology & Shape Index (Reuse Before Invent)

| Pack | Repository Path | Role |
| :--- | :--- | :--- |
| **v1.9 Core Lexicon & Bridge** | `core-ontologies/v19-{nomenclature-lexicon,bridge}.n3` | 15 canonical `https://ns.civics.au/*` vocabularies + RDFS/`skos:closeMatch` bridge |
| **v1.9 SHACL / N3 / ShEx** | `core-ontologies/v19-{shacl-shapes,n3logic-rules}.n3`, `v19-containers.shex` | 4-way EIS firewall, `M0–M3` maturity gate, supportive tool suitability, container ShEx |
| **Agency / Principal** | `crates/qualia-core-db/shapes/qualia-agency.shacl.ttl` | Natural persons SHACL-first; `sh:not [ sh:class owl:Thing ]` |
| **Values / Jural / CML** | `core-ontologies/{agency,values,jural,selfhood,cml}.n3` | Human-rights, guardianship, and CML context foundations |
| **Geometry / `STEM-E`** | `crates/qualia-core-db/shapes/geometry-asset.shacl.ttl` | `.10d` v2 `CharacterizedForm` / `EngineeredTwin` validation (`WCTS-0034`) |
| **Surface Shapes** | `crates/qualia-core-db/shapes/poet-surface.shacl.ttl` | `Container`, `Manifold`, `Link`, and aspects (`WCTS-0054a`) |
| **Volume Shape** | [`q42-volume-shape-G-B-001.md`](q42-volume-shape-G-B-001.md) (`WCTS-0054f`) | `.q42` v4 volume open/commit contract |
| **Bundled Seed** | `bundled/ontologies/shacl.ttl` | Offline startup SHACL seed |

---

## 3. Metamodel Split: SHACL-First vs. Artifact-OWL

| Kind | Metamodel | Scope |
| :--- | :--- | :--- |
| **SHACL-first** | RDFS + SHACL + ShEx + N3Logic; **NEVER `owl:Thing`** | Natural persons (`qdb:InalienableHumanNature`), kinship, `CharacterizedForm` (`STEM-E`), living organisms, Country, ecosystems |
| **Artifact-OWL** | Technical software/data artifacts only | `.q42` Volume, `vibe:InvokeId`, `Container` chrome, CRS (`WCTS-0054d`), `Layout`/`Stage`/`Timeline` aspects |

External OWL ontologies (BioPortal, GO/OBO, FMA, RadLex) are accepted as **input formats** and uplifted into SHACL-first shapes for living referents without `owl:Thing` washing.

---

## 4. Authoritative Surface Join Table

| Authoring Surface / Lens | Ontology Class | Live `vibe:InvokeId` (`poet_host/invoke/ids/mod.rs`) |
| :--- | :--- | :--- |
| Graph Explorer | `q42:Container` (`qdb:AuthoringContainer`) | `GraphDatabase.sparql` |
| Sanctuary Volume Save | `q42:Volume` (`qfmt:VolumeQ42V4`) | `GraphDatabase.volume_open` / `GraphDatabase.volume_commit` |
| Inference / Grounding Trail | `prov:Entity` / `qtool:SupportiveInstrument` | `Inference.grounding` · `Inference.verify_turn` |
| Spatial Lens Preview Dock | `qdb:SpatialLens` (`SPP` / Etalon) | `Render.scene` · `Render.gpu_*` · `Render.animation_*` |
| SHACL Validation Panel | `sh:ValidationReport` | `SHACL.validate` |
| N3Logic Rules Evaluator | `qlex:RuleModule` | `N3Logic.evaluate` |
| Lexicon Manifest Inspector | `vibe:LexiconPack` (`qlex:LexiconPack`) | `GraphDatabase.lexicon_manifest` |
