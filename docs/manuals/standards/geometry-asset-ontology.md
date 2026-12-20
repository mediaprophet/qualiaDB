# Characterized Form (`STEM-E`) & Geometry Ontology Specification

- **Spec ID:** `WCTS-0034`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `synth@0.0.41.6`
  - **Implemented:** `.10d` v2 container sections (`crates/qualia-core-db/src/container_10d/`: `QuantizedMesh`, `Tensor10DNodes`, `Topology`, `SpatialIndex`, `FieldSidecar`, `CorrespondenceMap`, `HOLO` `0x0306`, `MAT5`, `MM64`, `SDFB`, `SKL1`/`SKL2`, `AREF`/`IOVR`/`INST` two-tier constituency, `L0–L6` hierarchy); live SHACL surface (`crates/qualia-core-db/shapes/geometry-asset.shacl.ttl` and `core-ontologies/v19-shacl-shapes.n3`); `urn:qualia:geometry:*` runtime constants (`crates/qualia-core-db/src/render/assets.rs`); Synth model validation (`synth_validate_model`) and 3D conversion (`synth_convert_3d`).
  - **Proposed:** Complete automated uplift of all legacy `urn:qualia:geometry:*` manifests into `https://ns.civics.au/*` `qdb:CharacterizedForm` / `qdb:EngineeredTwin` graphs with full `M2`/`M3` human specialist attestation.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/formats#` (`qfmt:`), `https://ns.civics.au/qualiadb/hmc-index#` (`qhmc:`), `https://ns.civics.au/qualiadb/production#` (`qprod:`), `https://ns.civics.au/qualiadb/relations#` (`qrel:`); bridged via RDFS/`skos:closeMatch` to existing runtime `urn:qualia:geometry:*` IRIs (never `owl:sameAs`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

*(Filename `geometry-asset-ontology.md` is retained verbatim for backward compatibility with existing Rust doc comments and SHACL citations.)*

---

## 1. Anti-Dissociative Ontological Split: `CharacterizedForm` (`STEM-E`) vs. `EngineeredTwin`

Under `WCTS-0001` §3.1, geometry and morphology manifests MUST strictly separate living biosphere entities from human-made artifacts:

| Canonical Class (`https://ns.civics.au/qualiadb/core#`) | Metamodel | Permitted Referents | Prohibited Referents |
| :--- | :--- | :--- | :--- |
| **`qdb:CharacterizedForm` (`STEM-E`)** | **SHACL-first** (`sh:not [ sh:class owl:Thing ]`) | Living organisms, anatomical structures, taxa, geological/ecological natural features | Never called `"digital twin"`, `"living form"`, `"trueform"`, or `"3D asset"` |
| **`qdb:EngineeredTwin`** | Artifact RDFS + SHACL | Human-made `ManufacturedProperty` (buildings, bridges, vessels, tools, instruments, vehicles) | **NEVER** applied to living persons, animals, plants, cells, or ecosystems |

Legacy `urn:qualia:geometry:Mesh` and `urn:qualia:geometry:CompiledContainer` artifacts describe the compiled `.10d` morphological geometry carrier attached to either a `qdb:CharacterizedForm` or a `qdb:EngineeredTwin` via `qfmt:hasGeometryContainer`.

---

## 2. Two-Layer Coupling: `.q42` Semantic Manifest & `.10d` v2 Compiled Container

Every compiled form consists of two coupled artifacts joined by content digest (`compiledDigest` / BLAKE3 / CRC-32C):

1. **Semantic Control Plane (`.q42` v4 NQuins / `yaml-ld-q42` v2.1 / CBOR-LD):** Identity (`did:q42:<multihash>` non-person anchor), provenance (`dcterms:`, `prov:`, `odrl:`), units and coordinate frame, `L0–L6` computational scale declaration (`L6 = L6QuantumPhysics`), `qprod:CommonsMaturityTier` (`M0–M3`), anatomical/taxonomic IRIs (FMA/SNOMED/BioPortal attached to component IDs — never overloading `Tensor10D` axes), meronymy, and `sensitivityClass`.
2. **Dense Binary Geometry Container (`.10d` v2, `WCTS-0014`):** 64-byte/page-aligned `mmap`-ready sections holding quantized morphology, holographic wavefields, physical material couplings, analysis correspondences, and two-tier instancing.

The manifest NEVER inlines dense vertex arrays; the `.10d` binary NEVER holds ambient policy rules.

---

## 3. Canonical Vocabulary Bridge (`urn:qualia:geometry:*` → `https://ns.civics.au/*`)

Existing runtime constants in `crates/qualia-core-db/src/render/assets.rs` (`urn:qualia:geometry:*`) remain supported via RDFS specialization in `core-ontologies/v19-bridge.n3`:

- `urn:qualia:geometry:CompiledContainer rdfs:subClassOf qfmt:Container10D .`
- `urn:qualia:geometry:Mesh rdfs:subClassOf qfmt:MorphologySection .`
- `urn:qualia:geometry:Field rdfs:subClassOf qfmt:FieldSidecar .`
- `urn:qualia:geometry:AnalysisMesh rdfs:subClassOf qfmt:AnalysisDomainMesh .`

Core predicates preserved and bridged: `vertexCount`, `triangleCount`, `sourceFormat`, `bboxMin{X,Y,Z}`, `bboxMax{X,Y,Z}`, `centroid{X,Y,Z}`, `sourceDigest`, `compiledDigest`, `unit`, `handedness`, `upAxis`, `coordinateFrame`, `hasPrimitive`, `hasMaterial`, `hasLod` (`lodLevel`, `lodError`), `hasAttribute`, `hasTopologyFeature`, `renderMeshOf` / `analysisMeshOf` / `correspondenceMap`, `hasField`, `sensitivityClass`, `qprod:maturityTier` (`M0–M3`), `fidelityTier` (`F0–F4`), `assuranceClass` (`A0–A4`).

---

## 4. `.10d` v2 Section Mapping (`crates/qualia-core-db/src/container_10d/`)

| Ontology / Synthesis Role | `.10d` v2 Section / Tag | Status (`0.0.41.6`) |
| :--- | :--- | :--- |
| Dense quantized mesh + `MSHL` v2 cohorts | `QuantizedMesh` (Sec 1) & `MSHL` v2 (`WCTS-0014a`) | **Implemented** |
| 10D manifold projection atoms | `Tensor10DNodes` (40 B AoS/SoA) | **Implemented** |
| Half-edge / adjacency / manifold topology | `Topology` section | **Implemented** |
| Scan-free picking BVH / spatial index | `SpatialIndex` section (`mmap`-loadable) | **Implemented** |
| Holographic 10D v2 wavefield & harmonic LODs | `HOLO` (`MID2` `0x0306`, `M64HoloRecord` + `EulerianWavefieldRecord`, `WCTS-0014b`) | **Implemented** |
| Continuous signed distance / anatomical cavity SDF | `SDFB` (`WCTS-0014`, `WCTS-0014b`) | **Implemented** |
| Material & closed-loop `.m64`/`.emf` bindings | `MAT5` / `MM64` sections (`Matter64Record` 64 B, `WCTS-0014`, `WCTS-0016`) | **Implemented** |
| Multi-regime biomechanics & PCA shape basis | `SKL1` / `SKL2` / `SSM1` (`WCTS-0014c`) | **Implemented** |
| Dense scalar/vector/tensor analysis fields | `FieldSidecar` (`WCTS-0014`) | **Implemented** |
| Render ↔ analysis vertex/cell correspondence | `CorrespondenceMap` (`WCTS-0014`) | **Implemented** |
| Two-tier constituency & instancing | `AREF` / `IOVR` / `INST` (`WCTS-0014`) | **Implemented** |
| Multi-scale computational hierarchy (`L0–L6`) | `yaml-ld-q42` v2.1 + `.10d` v2 scale bands (`L6 = L6QuantumPhysics`) | **Implemented** |
| Whole-file integrity envelope | `.10d` v2 header + 24 B descriptors + CRC-32C / BLAKE3 (`WCTS-0014`) | **Implemented** |

---

## 5. SHACL Validation Surface (`shapes/geometry-asset.shacl.ttl`)

`crates/qualia-core-db/shapes/geometry-asset.shacl.ttl` (compiled through `modalities/logic/shacl_extensions` alongside `core-ontologies/v19-shacl-shapes.n3` and `synth_validate_model`) enforces fail-closed invariants:

1. **Finite Geometry & Bounded Counts:** Finite coordinates, indices in `[0, vertexCount)`, `triangleCount * 3` entries, and malicious-size caps (`<= MAX_VERTEX_COUNT / MAX_TRIANGLE_COUNT`).
2. **Valid NQuin 5-Field Parity:** Every emitted manifest NQuin MUST carry valid parity (`WCTS-0012`); zero-parity rows fail closed.
3. **Digest Integrity:** `compiledDigest` MUST match the `.10d` container's digest.
4. **Mandatory Units & Frame:** Unit-less geometry MUST NOT enter physical solvers.
5. **Honest Diagnostics & Maturity (`M0–M3`):** Manifold/watertight diagnostics are recorded explicitly; `tier >= M2` fails closed if attested solely by a probabilistic agent or using legacy HEX color fallbacks (`WCTS-0033`).
6. **Health & Rights Sensitivity Inheritance:** Derived forms inherit the most-restrictive `sensitivityClass` of their inputs; clinical/anatomical forms default to health sensitivity and require explicit `wellfair-core` fiduciary gating (`WCTS-0007`).

---

## 6. Deterministic Ingestion & Compilation Contract

Source conversions (`.glb` / `.obj` / `.stl` via `synth_convert_3d` or `render/assets.rs`) MUST:
1. Validate source licensing against `source-asset-licensing.n3` and record `sourceDigest` + `odrl:Policy`.
2. Honour real glTF accessor strides/offsets/component types (`POSITION`, `NORMAL`, `TANGENT`, `TEXCOORD`, indices, transforms).
3. Emit a deterministic, page-aligned `.10d` v2 container + valid-parity `.q42` v4 manifest passing `geometry-asset.shacl.ttl` and `v19-shacl-shapes.n3`.
4. Render directly from `.10d` v2 sections via **Etalon** without reparsing source meshes.

---

## 7. References

- [`WCTS-0001` — `human-centric-nomenclature.md`](human-centric-nomenclature.md)
- [`WCTS-0013` — `yaml-ld-q42-specification.md`](yaml-ld-q42-specification.md)
- [`WCTS-0014` — `10d-container-standard.md`](10d-container-standard.md) & Companions (`WCTS-0014a..d`)
- [`WCTS-0033` — `qprod-production-maturity-pipeline-standard.md`](qprod-production-maturity-pipeline-standard.md)
- Live SHACL: `crates/qualia-core-db/shapes/geometry-asset.shacl.ttl`, `core-ontologies/v19-shacl-shapes.n3`.
