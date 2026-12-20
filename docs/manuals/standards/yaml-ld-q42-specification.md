# `yaml-ld-q42` v2.1 Specification — Unified Hypermedia Asset, HCF Document & Workspace Standard

- **Spec ID:** `WCTS-0013`
- **Version:** `2.1.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Specification`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `compile_yaml_ld_q42_auto` 3-shape dispatch (`asset`, `workspace`, `hcf`) in `crates/qualia-core-db/src/q42/yaml_ld_q42.rs`; `application/yaml-ld-q42` media type; studio runtime schema enums (`LayoutStrategy`, `PresentationMode`, `CoordinateSpace`, `UiMode`, `LayerBehavior`, `ThemeDefinition`, `ThemeBinding`) in `webizen-studio`; `M0–M3` SHACL enforcement in `modalities/logic/shacl/v19_validation.rs`.
  - **Known Live Code-Fix Debt (Tracked in `WCTS-0011`):** As of `qualiaDB@0.0.41.6`, `crates/qualia-core-db/src/q42/yaml_ld_q42.rs` still computes **4-field parity** (`subject ^ predicate ^ object ^ namespace`, omitting `metadata`, lines `170`, `250`, `268`) and still emits **`"owl:sameAs"`** for `did:` bindings (line `772`). Both are **normative defects** against this v2.1 specification and `.q42` v4 verification (`NQuin::verify_ecc_parity()`); fixing `yaml_ld_q42.rs` to emit 5-field parity (`s ^ p ^ o ^ c ^ metadata`) and directional `qrel:hasCanonicalAnchor` / `dct:identifier` (zero `owl:sameAs`) is mandatory tracked code debt. Likewise, `YamlStreamingLexer::next_token()` remains a placeholder backed by `serde_yaml::from_slice`, and rich studio fields are not yet all persisted into `NQuin`s.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qdb:`, `qfmt:`, `qrel:`, `qprod:`, `poiesis:`, `webizen:`, `hro:`, `vibe:`) — legacy `https://qualiadb.org/schema/q42#`, `https://ns.webcivics.net/*`, and `https://webizen.org/q42` retained solely as read-only compatibility aliases via `core-ontologies/v19-bridge.n3`
- **Companion Specifications:** [`q42-format-internal-draft.md`](q42-format-internal-draft.md) (`WCTS-0012`), [`hmc-container-format.md`](hmc-container-format.md) (`WCTS-0020`), [`pc-paydown-licensing-standard.md`](pc-paydown-licensing-standard.md) (`WCTS-0031`), [`qprod-production-maturity-pipeline-standard.md`](qprod-production-maturity-pipeline-standard.md) (`WCTS-0033`), [`file-format-conformance.md`](file-format-conformance.md) (`WCTS-0011`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Overview, Media Type & Transport

**`yaml-ld-q42`** (`.q42.yaml`, `.hcf.yaml`, `.qapp.yaml`) is QualiaDB's human-authored declarative YAML-LD format that compiles deterministically into **48-byte `NQuin` records** and **`Q42LEX` UTF-8 lexicon entries** inside unified `.q42` v4 volumes (`WCTS-0012`), while **CBOR-LD 1.0** (`0xD9 0x05 0x01`) serves as its compact machine/wire projection inside `.hmc` (`QBDL`), `.qap`, and `.10d` `CBLD` parcels.

- **Canonical Internal Media Type:** `application/yaml-ld-q42` (used across studio, Poet, Synth, and host manifest paths; JSON-LD may be projected as an interoperability view for external tools but is not the native Qualia wire format).
- **Three Canonical Shapes (`compile_yaml_ld_q42_auto`):**
  1. **`yaml-ld-q42/asset` (`@type: HypermediaAssetManifest`):** Unified asset, Synth project, DCAT distribution, BOM/organ structure, `InstanceState64`, 3-profile (`film`, `open_world_game`, `cartoon`), LOD ladder, `M0–M3` maturity claim, and `PC-PAYDOWN-1.0` policy manifest for **`qualia-poiesis`** (**Engineered Twins** — human-made artifacts) and **`intenteco`** (**Characterized Forms** `STEM-E` — living biosphere taxa and natural features).
  2. **`yaml-ld-q42/workspace` (`@type: WebizenWorkspace`):** Declarative Aether/Webizen native application layouts, pane placements, studio runtime enums (§5), semantic `data_bindings`, scoped `ThemeBinding`s, and manifold **`SpatialLens`** / `Pane2D` views.
  3. **`yaml-ld-q42/hcf` (`@type: HypermediaDocument`):** Hypermedia Content Format (HCF) structured documents, specifications, publications, and creative works with sections, typed blocks, `hcf:text`/`hcf:markdown`, `PC-PAYDOWN-1.0` licence bindings, and `hcf:depictsAsset` references.

---

## 2. Deterministic `NQuin` & `Q42LEX` Compilation Rules (NORMATIVE)

Every `yaml-ld-q42` compiler invocation takes `(yaml_bytes: &[u8], namespace: u64, lamport_clock: u64)` and produces `(Vec<NQuin>, HashMap<u64, String>, &'static str)`:

1. **Surface Hashing & UTF-8 Lexicon (`Q42LEX`):** Every subject IRI/DID, predicate IRI, and object surface string is hashed with `qualia_core_db::q_hash(surface)` and inserted into `lexicon` so `.q42` v4 volumes retain lossless UTF-8 reverse-lookup (zero ASCII restriction).
2. **48-Byte `NQuin` Layout & 5-Field XOR Parity Invariant (NORMATIVE):**
   - `subject: u64` = `q_hash(subject_surface)`
   - `predicate: u64` = `q_hash(predicate_iri)`
   - `object: u64` = `q_hash(object_surface)`
   - `context: u64` = caller-supplied `namespace`
   - `metadata: u64` = `(lamport_clock << 32) | lower_32_bits` (for 2D pane placements: `(x << 24) | (y << 16) | (w << 8) | h`)
   - **`parity: u64` = `subject ^ predicate ^ object ^ context ^ metadata`** (`NQuin::calculate_parity`, 5-field fold).
   - *Live Code Debt Note:* A 4-field fold omitting `metadata` fails `NQuin::verify_ecc_parity()` whenever `metadata != 0` (including every non-zero Lamport clock or pane bounding box). Current `crates/qualia-core-db/src/q42/yaml_ld_q42.rs` lines `170`, `250`, and `268` must be updated from 4-field to 5-field parity to achieve full v2.1 conformance.
3. **Zero `owl:sameAs` & Zero `owl:Thing` Invariant (NORMATIVE):**
   - **Prohibited:** Emitting `owl:sameAs` (for DID anchors, aliases, or identity links) or `owl:Thing` on living persons/organisms is strictly forbidden (`WCTS-0001`, `WCTS-0002`).
   - **Canonical Replacement:** Anchor `did:` fields using directional **`qrel:hasCanonicalAnchor`** and **`dct:identifier`** (`did:q42:...` for assets/records; `did:qi:...` linked via `qrel:identifiesViaInstrument` for personal/fiduciary contexts).
   - *Live Code Debt Note:* Current `crates/qualia-core-db/src/q42/yaml_ld_q42.rs` line `772` still emits `"owl:sameAs"` and is tracked in [`file-format-conformance.md`](file-format-conformance.md) for remediation.
4. **Auto-Dispatch Order (`compile_yaml_ld_q42_auto`):**
   - Rule 1 (`asset`): `@type` includes `HypermediaAssetManifest`, `CharacterizedForm`, `EngineeredTwin`, `PoiesisArtefact`, `SpeciesEmbodiment`, `dcat:Dataset`, `made:Artefact`, or `bio:DarwinianTaxon`, or top-level `distributions:`, `lods:`, `components:`, or `project:` is present.
   - Rule 2 (`workspace`): `@type` includes `WebizenWorkspace` or non-empty `pages:`.
   - Rule 3 (`hcf`): `@type` includes `HypermediaDocument` or non-empty `content:`.
   - Unknown or empty shapes fail closed.

---

## 3. Shape 1: `yaml-ld-q42/asset` (`@type: HypermediaAssetManifest`)

A single `manifest.q42.yaml` at the root of an asset repository (`<workspace>/poiesis/<thing-slug>/manifest.q42.yaml` for `EngineeredTwin` artifacts or `<workspace>/eco-intent/<species-slug>/manifest.q42.yaml` for `CharacterizedForm` `STEM-E` taxa) serves as the Synth project descriptor, DCAT package index, `M0–M3` maturity claim, `PC-PAYDOWN-1.0` policy declaration, and LOD/component/stratum manifest.

### 3.1 Normative Example (`EngineeredTwin` — Made-World Artifact)

```yaml
---
"@context":
  "@vocab": "https://ns.civics.au/qualiadb/core#"
  qfmt: "https://ns.civics.au/qualiadb/formats#"
  qrel: "https://ns.civics.au/qualiadb/relations#"
  qprod: "https://ns.civics.au/qualiadb/production#"
  poiesis: "https://ns.civics.au/qualia-poiesis/biosphere-techne#"
  hro: "https://ns.civics.au/human-rights-odrl#"
  dct: "http://purl.org/dc/terms/"
  dcat: "http://www.w3.org/ns/dcat#"
  prov: "http://www.w3.org/ns/prov#"
  odrl: "http://www.w3.org/ns/odrl/2/"
  qudt: "http://qudt.org/schema/qudt/"
"@id": "urn:qualia:design:rover-field-utility-4wd:rev1"
"@type":
  - "HypermediaAssetManifest"
  - "EngineeredTwin"
  - "dcat:Dataset"

name: "rover-field-utility-4wd"
title: "NPWS 4WD Field Utility & Ecological Survey Rover"
brief: "Made-World Chronicle (.hmc) Engineered Twin — 1:1 SI metric articulated 4WD utility vehicle"
did: "did:q42:design:rover_field_utility_4wd"
domain: "made_world"
fiction: false
maturity_tier: "M2"
attested_solely_by_probabilistic_agent: false
uses_legacy_hex_color_fallback: false
quality_profile: "production16"
landing_page: "https://github.com/qualia-poiesis/rover-field-utility-4wd"
licence_policy: "PC-PAYDOWN-1.0"

project:
  working: "ontology"
  delivered: "dist"
  sources:
    - "manifest.q42.yaml"
    - "ontology/artefact.ttl"
    - "ontology/shapes.shacl.ttl"
    - "source/rover-field-utility-4wd.vibe"
    - "source/actuation.vibe"

dimensions_si:
  length_m: 4.92
  width_m: 1.88
  height_m: 1.96
  wheelbase_m: 2.85
  curb_mass_kg: 2280.0

profiles:
  - id: "film"
    target: "linear_render"
    resource: "dist/rover-field-utility-4wd-pbr.10d"
  - id: "open_world_game"
    target: "realtime_streaming"
    resource: "dist/lods/rover-field-utility-4wd-lod0.10d"
  - id: "cartoon"
    target: "stylized_realtime"
    shading_model: "Stylized"
    resource: "dist/rover-field-utility-4wd.10d"

components:
  - id: "chassis-frame"
    did: "did:q42:design:rover_field_utility_4wd#part-chassis-frame"
    class: "poiesis:StructuralFrame"
    label: "Ladder-frame high-tensile steel chassis"

ports:
  - id: "aux-dc-bus-24v"
    did: "did:q42:design:rover_field_utility_4wd#port-aux-dc-bus-24v"
    medium: "electrical_dc"
    direction: "bidirectional"
    unit: "qudt:Watt"
    rated_capacity: 2400.0

distributions:
  - id: "hmc-chronicle"
    title: "Hypermedia Chronicle (rover-field-utility-4wd.hmc)"
    format: "application/vnd.qualia.hmc"
    path: "dist/rover-field-utility-4wd.hmc"
    derived_from: "source/rover-field-utility-4wd.vibe"
```

*(For living biosphere organisms under `intenteco`, replace `"EngineeredTwin"` with **`"CharacterizedForm"`** (`STEM-E`) and NEVER use `"Digital Twin"`.)*

### 3.2 Emitted `NQuin` Predicates (`https://ns.civics.au/*` Canonical; Legacy Aliases Bridged)

| Section / Field | Subject | Canonical Predicate (v2.1) | Legacy Compat Alias |
| :--- | :--- | :--- | :--- |
| `@type` | `<@id>` | `rdf:type` (`CharacterizedForm` / `EngineeredTwin` / `HypermediaAssetManifest` / `dcat:Dataset`) | — |
| `did` | `<@id>` | **`qrel:hasCanonicalAnchor`**, **`dct:identifier`** *(NEVER `owl:sameAs`)* | *(debt: `yaml_ld_q42.rs:772`)* |
| `name` / `title` / `brief` | `<@id>` | `qdb:slug`, `dct:title`, `dct:description` | `q42:slug` |
| `maturity_tier` / attestation flags | `<@id>` | `qprod:hasMaturityTier` (`M0..M3`), `qprod:attestedSolelyByProbabilisticAgent`, `qprod:usesLegacyHexColorFallback` | — |
| `licence_policy` | `<@id>` | `odrl:hasPolicy` (`PC-PAYDOWN-1.0` / `hro:*`) | `PermissiveCommons` |
| `project.{working,delivered,sources}` | `<@id>` | `qprod:workingDir`, `qprod:deliveredDir`, `qprod:hasSource` | `synth:*` |
| `dimensions_si.<metric>` | `<@id>` | `qdb:dimension:<metric>` | `q42:dimension:<metric>` |
| `profiles[]` / `lods[]` / `distributions[]` | `<@id>` → node | `qfmt:hasDeliveryProfile`, `qfmt:hasLodLevel`, `dcat:distribution`, `prov:wasDerivedFrom`, `qfmt:sha256` | `q42:*` |
| `components[]` / `organs[]` / `ports[]` | `<@id>` → node | `dct:hasPart`, `poiesis:hasComponent`, `poiesis:hasPort`, `qudt:unit` | `made:*` |
| `coordinates_10d` / `archetype_ref` / `computational_strata[]` | `<@id>` → node | `qfmt:coord10d:*`, `qfmt:hasArchetypeRef`, `qfmt:hasComputationalStratum` (`L0..=L6`, `MSTR` `0x0304`) | `q42:*`, `q42quantum:*`, `q42chem:*` |
| `labels.<lang>` | `<@id>` | `rdfs:label` (`"<utf8_label>@<lang>"` in `Q42LEX`, zero ASCII restriction) | — |

---

## 4. Shape 2: `yaml-ld-q42/workspace` (`@type: WebizenWorkspace`)

Compiles Aether/Webizen native application layouts and manifold views (`SpatialLens` / `Pane2D`) into `NQuin`s and runtime workspace trees:

```yaml
---
"@context": "https://ns.civics.au/qualiadb/core#"
"@id": "did:q42:app:poiesis-inspector"
"@type": "WebizenWorkspace"

theme_tokens:
  qualia-bg: "#0d1117"
  qualia-accent: "#58a6ff"

environment_theme:
  class_name: "theme-root"

app_theme:
  theme_id: "fiduciary-dark"

pages:
  - name: "Engineered Twin Inspector"
    url_path: "/inspect"
    layout_strategy:
      PointGrid:
        width_points: 96
        height_points: 64
        snap_step: 2
        gutter: 2
    presentation_mode: GridBound
    coordinate_space: GlobalCartesian
    pan_and_zoom: true
    panes:
      - component_id: "bom-tree-pane"
        x: 1
        y: 1
        w: 4
        h: 8
        data_bindings:
          - "did:q42:design:rover_field_utility_4wd#bom"
        ui_mode: NativeAether
        layer: Docked
        supported_presentations:
          - GridBound
          - NodeRelational
    views:
      - manifold: "did:q42:design:rover_field_utility_4wd"
        kind: "SpatialLens"
        sensitivity: "Public"
      - manifold: "did:q42:design:rover_field_utility_4wd"
        kind: "Pane2D"
        sensitivity: "RightsBounded"
        requires_attestation: true
```

*(Note: `"SpatialLens"` is the canonical v2.1 anti-dissociative view kind; legacy `"Scene3D"` remains deserializable as a read-only compatibility alias.)*

---

## 5. Studio Runtime Schema & Enumerated Values (`webizen-studio`)

The full runtime workspace model distinguishes between the currently persisted minimal compiler subset (`pages`, `panes` with packed `x/y/w/h` in `metadata[0..31]`, `views`) and the richer runtime studio schema (supported at runtime; persistence into `NQuin`s is tracked follow-up):

- **`LayoutStrategy`:** `PointGrid { width_points: u16, height_points: u16, snap_step: u16, gutter: u16 }` | `CssGrid { cols: u8, rows: u8, gap: u8 }` | `FlexBox` | `Masonry`
- **`PresentationMode`:** `GridBound` | `NodeRelational` | `Spatial`
- **`CoordinateSpace`:** `GlobalCartesian` | `RelativeAnchored`
- **`UiMode`:** `NativeAether` | `IFrameSandbox` *(old-web Chora/sandbox boundary only)*
- **`LayerBehavior`:** `Docked` | `FloatingOverlay` | `ModalOverlay` | `FullManifold`
- **`ThemeBinding` & `ThemeDefinition`:** Scoped across four levels (`environment`, `app`, `page`, `module`) carrying `theme_id`, `token_overrides`, optional stylesheet references, and optional class names (`crates/webizen-studio/THEMING.md`).
- **Additional `PanePlacement` Runtime Fields:** `binds_rpc: Option<String>`, `requires_capability: Vec<String>`, `anchor: Option<String>`, `min_w_points: u16`, `min_h_points: u16`, `supported_presentations: Vec<PresentationMode>`, `theme: ThemeBinding`.

---

## 6. Shape 3: `yaml-ld-q42/hcf` (`@type: HypermediaDocument`)

```yaml
---
"@context":
  "@vocab": "https://ns.civics.au/qualiadb/hcf#"
"@id": "doc:poiesis_design_manual"
"@type": "HypermediaDocument"
title: "Poiesis Engineering Design Manual"
author: "Timothy Charles Holborn"
date: "2026-12-20"
licence: "PC-PAYDOWN-1.0"
summary: "Engineering and physical substrate manual for made-world Engineered Twins."
depicts:
  - "did:q42:design:rover_field_utility_4wd"
tags:
  - "poiesis"
  - "yaml-ld-q42"
content:
  - "@type": "Section"
    heading: "1. Structural Chassis Frame"
    blocks:
      - "@type": "Paragraph"
        text: "The ladder-frame chassis is authored in 1:1 SI metres."
        markdown: "The **ladder-frame chassis** is authored in `1:1` SI metres."
```

---

## 7. Parser Status & Conformance Rules

- **Parser Status:** `YamlStreamingLexer` / `YamlToken` remain planned zero-allocation streaming primitives; current production compilation parses via `serde_yaml::from_slice`.
- **Mandatory `M0–M3` & `PC-PAYDOWN-1.0` Validation:** Any asset manifest claiming `maturity_tier >= M2` MUST fail closed under `qprod:HumanAttestationAndMaturityShape` (`v19_validation.rs`) if `attested_solely_by_probabilistic_agent == true` or `uses_legacy_hex_color_fallback == true`. Commercial use of `PC-PAYDOWN-1.0` works binds to finite recoupment with natural persons free (`WCTS-0031`).
- **Source Authority:** [`crates/qualia-core-db/src/q42/yaml_ld_q42.rs`](../../../crates/qualia-core-db/src/q42/yaml_ld_q42.rs), [`crates/qualia-core-db/src/modalities/logic/shacl/v19_validation.rs`](../../../crates/qualia-core-db/src/modalities/logic/shacl/v19_validation.rs), [`file-format-conformance.md`](file-format-conformance.md) (`WCTS-0011`).
