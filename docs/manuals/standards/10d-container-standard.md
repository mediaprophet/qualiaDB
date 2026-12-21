# 10D Container Standard (`.10d` v2.1)

- **Spec ID:** `WCTS-0014`
- **Version:** `2.1.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Specification`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `.10d` outer v1/v2 64-byte header, 24-byte section descriptors, `SectionType` `1..=24` (including `SignedDistanceBrick = 24`, `SDFB` v2/v3), `MAT1`–`MAT5` (576 B) material codec + `MM64` (256 B constitutive `Matter64Record` + `EmfWaveState` + `SpectralOpticalBands` sidecar), `MID2` built-in registry (`15` built-in kinds `0x0001..=0x0307` plus reserved `0x0308` `PARTICLE_SET`), `FIEL` v0, `NRM1`/`FRM1`, `MRP1`, `FEMC`, `GTOP`, `AREF`/`IOVR`/`INST`, `MSTR`, `CBLD`, `HOLO`, `SKL1`/`SKL2`/`SSM1`, `VOX0`, `CDAG`, opaque structural retention, and frozen 32-byte GPU `CohortDescriptor` ABI.
  - **Proposed:** `MSHL` v2 cohort-tagged meshlet codec wire format (queued in `WP-SOTA-14`, targeting the frozen 32-byte `CohortDescriptor` ABI); typed 3D particle-set payload codec for `FIELD_KIND_PARTICLE_SET` (`0x0308`) and expansion slots `0x0309–0x030A`.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`, `qhmc:`, `etalon:`)
- **Companion Specifications:** [`q42-10d-tensor-standard.md`](q42-10d-tensor-standard.md) (`WCTS-0015`), [`10d-container-format.md`](10d-container-format.md) (`WCTS-0014a`), [`10d-typed-field-payloads.md`](10d-typed-field-payloads.md) (`WCTS-0014b`), [`10d-skeletal-animation.md`](10d-skeletal-animation.md) (`WCTS-0014c`), [`10d-opaque-preservation.md`](10d-opaque-preservation.md) (`WCTS-0014d`), [`file-formats-overview.md`](file-formats-overview.md) (`WCTS-0010`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Scope & Computational Primacy

A `.10d` is a typed, sectioned binary container whose primary object is the **10D neuro-symbolic computational and epistemic manifold** (`MID2`, `Tensor10DNodes`, `FIEL`, `EONT`, `PROC`, `MSTR`, `CBLD`), with 3D/4D visual geometry (`QuantizedMesh`, `CDAG`, `SDFB`, `SKL2`/`SSM1`, `MAT4`/`MAT5`/`MM64`), volumetric analysis (`FEMC`, `VOX0`), and arbitrary-Hz spectral fields (`HyperspectralCube`, `MM64`) acting as **bidirectionally coupled secondary embodiments**. Writers emit version 2; readers also admit version 1 with its section restrictions. It is never merely a triangle file:

- **Profile 0 (`computational_only`):** Holds a pure computational, hypothesis-synthesis (`q`), or mixed-zone creative manifold (`MID2` + optional `Tensor10DNodes`, `FieldSidecar` `MSTR`/`CBLD`/`GTOP`, `EONT`, `PROC`) with no `QuantizedMesh` required.
- **Profile 1 / Geometry Mode A (`archetype_inline`):** Holds the primary computational identity plus inline canonical 3D/4D geometry, rigging (`SKL2`/`SSM1`), materials (`MAT4`/`MAT5` + `MM64`), sparse SDF bricks (`SDFB`), and LOD (`CDAG`, `IMPO`, `SURF`) sections for a **Characterized Form** (`STEM-E`) or **Engineered Twin**.
- **Profile 2 / Geometry Mode B (`archetype_instance`):** Holds an individual entity's or population's unique 10D coordinates (`MID2` / `Tensor10DNodes`), ontogenetic/wear state (`EONT`), procedural seed (`PROC`), and multi-scale strata (`MSTR`), while referencing a shared Mode-A Archetype `.10d` by its 256-bit digest via `FIELD_KIND_ARCHETYPE_REF = 0x0301` (`AREF`) and supplying per-instance overrides (`IOVR` `0x0302` / `INST` `0x0303`).

**Strict No-ASCII Policy:** No human-readable text, ontological label, or identifier in `.10d` uses ASCII text encoding. All human-readable terms, multilingual labels (including Indigenous and non-Latin scripts), and RDF IRIs use **UTF-8** (with lossless **UTF-16** bridge helpers), stored via in-envelope **CBOR / CBOR-LD (`FIELD_KIND_SYMBOLIC_RDF_CBOR_LD = 0x0305`, `CBLD`)** or `.q42` `Q42LEX` tables. Fixed 4-byte binary header tags are 32-bit little-endian numeric format discriminants (`u32`).

EMF electromagnetic cells remain in the sibling `.emf` (`Q42EMF64`) format (`WCTS-0017`), spatial/mechanical acoustics in `.qac` (`qac\0`, `WCTS-0018`), and physical matter/tissue tensors in `.m64` (`m64\0`, `WCTS-0016`). A `.10d` `MID2` field reference (`AREF` or `FIELD_KIND_ELECTROMAGNETIC`) and a `FIEL` or `MM64` declaration bind those sibling embodiments inside an `.hmc` (`QBDL`) Chronicle (`WCTS-0020`).

---

## 2. Fixed Header: 64 Bytes

| Offset | Bytes | Type | Meaning |
|---:|---:|---|---|
| 0 | 4 | bytes | `10d` plus NUL (`[0x31, 0x30, 0x64, 0x00]`) |
| 4 | 2 | u16 | Version: `2` current, `1` legacy readable |
| 6 | 2 | u16 | Flags; bit 0 default disposition Refuse |
| 8 | 10 | u8[10] | Axis roles |
| 18 | 2 | bytes | Zero padding |
| 20 | 32 | metric descriptor | Four 8-byte rows |
| 52 | 4 | u32 | Whole-container CRC-32C |
| 56 | 4 | u32 | Absolute section-table offset |
| 60 | 4 | u32 | Section count, maximum `1024` |

All numeric fields are little-endian. The CRC covers the **entire file with bytes `[52, 56)` treated as zero**, not only the header. Calling the header parser alone does not perform whole-file integrity verification. The table pointer/count must either both be zero or locate a bounded table after the header; a nonzero table has at most 1024 entries.

Axis order is `q, v, w, x, y, z, t, α, μ, σ`. Role tags (`container_10d/axis_role.rs`) are `0` undefined (rejected), `1` selector, `2` coordinate, `3` carrier, and `4` coordinate/carrier. The default roles are `[1, 1, 1, 2, 2, 2, 2, 2, 4, 2]`. These roles and the metric contract are checked against the runtime rather than treated as decorative metadata. Coordinate semantics are specified in the [Tensor10D standard](q42-10d-tensor-standard.md) (`WCTS-0015`).

Each metric row stores `v`-class `u8`, `metric_kind` `u8`, `axis_mask` `u16`, and reserved `u32`. Metric-kind tags are `0` undefined, `1` Euclidean, `2` cyclic/toroidal, `3` hyperbolic, `4` boundary clique, `5` spherical HEALPix, `6` Lorentzian spacetime, and `7` multiply-connected portal. Registry recognition alone does not expand the four serialized branch rows. The default describes Euclidean behavior over axes 3–9, cyclic/hyperbolic behavior over `x/y/z`, and a catch-all class 255 probing `v = 3` with no participating axes. This declaration is tied to the current `Tensor10D::full_distance` behavior.

---

## 3. Section Table: 24 Bytes per Descriptor

**The descriptor is 24 bytes, not 32.**

| Offset | Bytes | Type | Meaning |
|---:|---:|---|---|
| 0 | 1 | u8 | Section type |
| 1 | 1 | u8 | Alignment tier |
| 2 | 2 | u16 | Reserved, zero |
| 4 | 4 | u32 | Absolute parcel offset (`payload_offset` wire alias) |
| 8 | 4 | u32 | Parcel length (`payload_length` wire alias) |
| 12 | 4 | u32 | Element stride |
| 16 | 4 | u32 | Element count |
| 20 | 4 | u32 | CRC-32C over exactly the section bytes |

Alignment tiers `0`, `1`, `2`, and `3` mean `1`, `4`, `16`, and `64` bytes respectively. Writers order sections by ascending type, reject duplicate types, and insert zero inter-section padding. `stride × count` must equal section length under checked arithmetic; structured sections may use a byte-oriented descriptor while their inner codec supplies actual record counts. Offsets and lengths are `u32` and cannot be silently widened by embedding in a 64-bit outer container.

Strict parsing checks supported types, table/section ranges, overlap, declared alignment, reserved fields, size consistency, applicable version constraints, section CRCs, and padding between occupied ranges. Native borrowed table views additionally require suitably aligned backing memory. Trailing padding is not comprehensively validated by the current table parser; canonical writers zero their padding. Whole-file CRC verification remains a separate necessary check.

---

## 4. Allocated Section Types (`SectionType`, IDs `0..=24`)

| ID | Name | Parcel Contract | Status |
|---:|---|---|---|
| `0` | `Undefined` | Rejected fail-closed | Implemented |
| `1` | `QuantizedMesh` | 40-byte mini-header, `u16` quantized vertices, `u16`/`u32` triangle indices (`WCTS-0014a`) | Implemented |
| `2` | `Tensor10DNodes` | 40-byte epistemic nodes (`WCTS-0015`) | Implemented |
| `3` | `Reconstruction` | Reconstruction output; interpretation requires its consumer profile | Implemented |
| `4–6` | `SpecReserved*` | Governance (`4`), temporal index (`5`), manifold-head table (`6`); strict admission rejects | Reserved |
| `7` | `ProvenanceSidecar` | Source/licence/credential material; presence is not credential verification | Implemented |
| `8` | `FieldSidecar` | Versioned scientific or presentation field parcels; dispatch by `MID2` / inner codec | Implemented |
| `9` | `CorrespondenceMap` | `FEMC` volumetric finite-element-to-surface correspondence | Implemented |
| `10` | `Topology` | Half-edges, CSR adjacency, and connectivity summary | Implemented |
| `11` | `SpatialIndex` | BVH/kd-tree arrays | Implemented |
| `12` | `SurfaceReading` | Vertex-aligned RGBA8 reading, not a whole-part material | Implemented |
| `13` | `Materials` | Versioned material records (`MAT1`–`MAT5`, submesh ranges) and optional `MM64` constitutive bindings | Implemented |
| `14` | `TextureCoordinates` | `UV01` vertex-aligned `TEXCOORD_0` | Implemented |
| `15` | `ManifoldIdentityV2` | `MID2` stable identity and typed field references; outer v2 only | Implemented |
| `16` | `SkeletalAnimation` | `SKL1` / `SKL2` rig, skin influences, actuation pathways, `SSM1` PCA basis (`WCTS-0014c`) | Implemented |
| `17` | `EntityOntology` | `EONT` behavior, affordance, and developmental keyframe data | Implemented |
| `18` | `ProceduralSynthesis` | `PROC` procedural geometry/surface synthesis descriptors | Implemented |
| `19` | `ImpostorAtlas` | `IMPO` directional octahedral atlas (not morph targets) | Implemented |
| `20` | `HierarchicalSurfels` | `SURF` surfel/3D Gaussian primitives | Implemented |
| `21` | `HyperspectralCube` | Scientific multiband reflectance & emittance cube | Implemented |
| `22` | `VoxelLattice` | `VOX0` sparse voxel octree/DAG structure | Implemented |
| `23` | `ClusterDag` | `CDAG` hierarchical meshlet cluster DAG (cross-ref `MSHL` v2 / `CohortDescriptor`) | Implemented |
| `24` | `SignedDistanceBrick` | `SDFB` sparse narrow-band 8×8×8 signed-distance bricks (`SDFB` v2 `1152 B` / v3 OpenVDB-masked `1216 B`) | Implemented |
| `25–27` | Reserved | Reserved for future typed field sections (`SectionType::from_u8` returns `None`) | Reserved |

Recognition of a registry ID establishes the outer type only. Apply its inner codec/version, cardinality, reference, and resource checks before use. In particular, type `19` is **`ImpostorAtlas`**, not a morph-target section; morph parcels use `MID2` `FIELD_KIND_MORPH_TARGETS` (`0x0201`).

---

## 5. Geometry, Material & Rendering Parcel Profiles

### 5.1 Quantized Mesh (`SectionType::QuantizedMesh = 1`)
The 40-byte `MeshMiniHeader` stores `flags: u16` at 0 (bit 0 selects `u16` rather than `u32` triangle indices), zero `u16` at 2, `vertex_count: u32` at 4, `triangle_count: u32` at 8, `min: [f32; 3]` at 12, `max: [f32; 3]` at 24, and zero `u32` at 36. It is followed by three `u16` coordinates per vertex, then three indices per triangle. The decoder caps each count at `4,194,304` and checks bounds, indices, and byte length. Exact `f64` endpoint-preserving dequantization is specified in the [numeric companion](10d-container-format.md) (`WCTS-0014a`).

### 5.2 Extended Optical Materials (`MAT5`) & Constitutive Matter/EMF Sidecar (`MM64`)
- **`MAT5` (`crates/qualia-core-db/src/container_10d/material_mat5.rs` — Implemented):** Magic `b"MAT5"`, inner version `5`. Appends a deterministic **112-byte (`7 × 16 B`)** extended optical BSDF and world-scale micro-detail block onto each 464-byte `MAT4` record, yielding a **576-byte** 64-byte-aligned record (`MATERIAL_V5_RECORD_SIZE = 576`, `576 % 64 == 0`), preserving 100% lossless compatibility with `MAT1`–`MAT4`:
  - Block 0 (`0..16`): `clearcoat_weight`, `clearcoat_roughness`, `clearcoat_ior`, `flags` (`bit 0`: `THIN_WALLED`, `bit 1`: `NORMAL_ALPHA_HEIGHT`, `bit 2`: `OCCLUSION_RED_HEIGHT`; bits 1 & 2 mutually exclusive).
  - Block 1 (`16..32`): `subsurface_radius_rgb[3]`, `subsurface_weight` (dual-lobe BSSRDF).
  - Block 2 (`32..48`): `sheen_color[3]`, `sheen_roughness`.
  - Block 3 (`48..64`): `anisotropy_strength`, `anisotropy_rotation`, `subsurface_anisotropy`, `thin_film_nm` (`0..=3000 nm`).
  - Block 4 (`64..80`): `transmission_weight`, `ior` (`1.0..=3.0`), `attenuation_distance`, `height_scale` (POM, `<= 0.15`).
  - Block 5 (`80..96`): `attenuation_color[3]`, `reserved0 = 0`.
  - Block 6 (`96..112`): `detail_scale_m`, `detail_normal_strength`, `detail_roughness_strength`, `reserved1 = 0`.
  - All floats are validated fail-closed for finiteness and physical bounds; `-0.0` is canonicalized to `+0.0`.
- **`MM64` Constitutive Sidecar (`crates/qualia-core-db/src/container_10d/material_m64_emf.rs` — Implemented):** Magic `b"MM64"`, version `1`, 8-byte header + `N × 256 B` (`MAX_MAT5_MATTER_EMF_BINDINGS = 4096`) `Mat5MatterEmfBinding` records (little-endian offsets within each 256 B binding: `[0..8]` `material_id: u64`, `[8..12]` `flags: u32` with `bit 0 = MM64_FLAG_SOLAR_THERMAL_COUPLED`, `[12..16]` `waveband_profile_id: u32`, `[16..80]` 64-byte `Matter64Record`, `[80..160]` 80-byte `EmfWaveState`, `[160..256]` 96-byte `SpectralOpticalBands`) pairing a `MAT4`/`MAT5` material with:
  1. Frozen **64-byte `Matter64Record`** (`#[repr(C, align(64))]`, `WCTS-0016` §6),
  2. Frozen **80-byte `EmfWaveState`** (`#[repr(C, align(16))]`, `WCTS-0017` §7), and
  3. **96-byte `SpectralOpticalBands`** (8-band energy-conserving $\rho(\lambda) + \tau(\lambda) + \alpha(\lambda) = 1$).
  - Fail-closed validation enforces Stokes invariants, profile-ID parity, spectral energy conservation, and Kirchhoff LWIR emissivity parity (`|matter64.thermal_emissivity_lwir - optical_bands.lwir_emissivity()| <= 1e-4` and `|emf_wave_state.thermal_lwir_emissivity - optical_bands.lwir_emissivity()| <= 1e-4`).

### 5.3 Related Geometry & Rendering Parcel Table

| Codec | Structural Anchor | Additional Obligations |
|---|---|---|
| `Topology` | 32-byte header; bounded half-edge and CSR arrays; max `2,097,152` half-edges | Validate vertex/face links and array relationships |
| `SpatialIndex` | 32-byte header; max `1,048,576` nodes | Validate node ranges and referenced geometry |
| `UV01` | 16-byte header and UV coordinates | Preserve vertex correspondence; seam splitting may change vertex count |
| `Materials` (`MAT1–MAT5` / `MM64`) | 24-byte header, 24-byte submesh rows; `MAT5` `576 B`, `MAT4` `464 B`, `MAT2/3` `448 B`, `MAT1` `256 B`; optional `MM64` `8 B + N × 256 B` sidecar | Select record size by inner version; validate submesh ranges, BSDF bounds, and `MM64` Kirchhoff/energy-conservation parity |
| `SurfaceReading` | Vertex-order RGBA8 samples | Do not substitute for UV textures, normals, or a complete BSDF / constitutive matter model |
| `EONT` | 40-byte header (`OntogeneticStateHeader`), 48-byte affordance rows (max `256`), plus optional 32-byte `DevelopmentalKeyframeRecord` rows (`age_days`, `stage`, allometric scales, `mesh_asset_hash`) | Interpret permissions/behavior through the application; no implicit execution |
| `PROC` | 64-byte header (`ProceduralSynthesisHeader`: 64-bit `seed`, cellular Voronoi, implicit SDF fillet, Huxley allometry $y = b \cdot x^k$, log-spiral ODE, PGA motor oscillation, stress-cleavage threshold) | Evaluated zero-heap on CPU/GPU hot paths |
| `SKL1` / `SKL2` / `SSM1` | `SectionType::SkeletalAnimation` (`16`): `SKL1` (`32 B` header, `144 B` `f64` motor joints) and `SKL2` (`32 B` header, v1 `32 B` / v2 `64 B` joints, 5 `KinematicSolverRegime`s, `LoopClosureConstraintRecord`, `ActuationPathwayRecord`, `SSM1` PCA basis) | See [skeletal companion](10d-skeletal-animation.md) (`WCTS-0014c`) |
| `IMPO` | 64-byte header | Validate atlas dimensions, orientation, and image references |
| `SURF` | 64-byte header, 32-byte records | Validate finite geometry and rendering parameters |
| `VOX0` | 64-byte header, 16-byte nodes | Bound graph traversal and resolve material LUT references |
| `CDAG` | 32-byte header, 64-byte node records; max `262,144` nodes | Meshlet limits `64` vertices and `124` triangles; validate hierarchy and ranges |
| `SDFB` | `SectionType::SignedDistanceBrick` (`24`): 64-byte header + `N` narrow-band 8×8×8 (`512` `u16` distance samples + `64 B` occupancy) bricks (`1152 B` v2; `1216 B` v3 with `64 B` `OpenVdbActiveMask`), CRC-32C verified | Paired with unique `MID2` `0x0307` declaration and local `CBLD` wall/lumen semantic IRIs distinct from the asset root |

### 5.4 `MSHL` v2 & Frozen `CohortDescriptor` (32 B) Cross-Reference
To support GPU-driven cohort actuation (e.g., wind-coupled Euler-Bernoulli $EI \propto r^4$ flexing across bark, branch, and foliage cohorts without per-frame CPU traversal), the ecosystem freezes the 32-byte `#[repr(C, align(16))]` **`CohortDescriptor`** storage-buffer ABI (`V1.9-V1.3-RECONCILIATION-BRIDGE.md` §6.3 — **ABI Frozen / Implemented** in renderer/physics contracts):
- Fields: `instance_offset: u32`, `instance_count: u32`, `diameter_min_m: f32`, `diameter_max_m: f32`, `matter_id: u32`, `flexural_rigidity_ei: f32`, `structural_damping: f32`, `flags: u32` (`bit 0 = wind_coupled`, `bit 1 = acoustic_emitter`, `bit 2 = thermal_active`).
- **`MSHL` v2 Wire Codec Status (Proposed / Queued in `WP-SOTA-14`):** Serializing per-meshlet cohort indices and `CohortDescriptor` tables directly inside `.10d` (`MSHL` v2 alongside `CDAG` / `QuantizedMesh`) is currently **Proposed / Queued** under `WP-SOTA-14` and linked from `qhmc:OntologicalIndex::structural_cohorts` (`WCTS-0020`). Existing `CDAG` and `QuantizedMesh` codecs remain byte-unchanged.

Detailed binary implementations are linked in §9. These profile versions are independent of the outer 10D header version. A future parcel revision requires its own discriminator and readers; enlarging a struct without a revision is not compatible evolution.

---

## 6. Typed Scientific Fields, Multi-Scale Strata (`L0`–`L6`) and `MID2`

`MID2` has a 112-byte header and 48-byte binding rows, with at most `256` bindings (`12,400` bytes max). Its built-in kind registry (`BUILTIN_FIELD_KINDS` in `manifold_identity_v2.rs`, **15 built-in kinds**, plus reserved `0x0308` and expansion slots `0x0309–0x030A`) comprises:

- `0x0001` (`FIELD_KIND_SCALAR`), `0x0002` (`FIELD_KIND_VECTOR`), `0x0003` (`FIELD_KIND_TENSOR`), `0x0004` (`FIELD_KIND_SPECTRAL`)
- `0x0100` (`FIELD_KIND_ELECTROMAGNETIC`)
- `0x0200` (`FIELD_KIND_SURFACE_FRAMES`: `NRM1`/`FRM1`), `0x0201` (`FIELD_KIND_MORPH_TARGETS`: `MRP1`)
- `0x0300` (`FIELD_KIND_GEOMETRY_TOPOLOGY_COMPLEX`: `GTOP` — `PoetGeometryHeader` + `M` `HarbouredGraphHeader`s)
- `0x0301` (`FIELD_KIND_ARCHETYPE_REF`: `AREF` — 80-byte content-addressed reference to a Mode-A Archetype `.10d` or sibling `.hmc`/`.emf`/`.qac`/`.m64` resource via 256-bit `BLAKE3`/`SHA-256` digest + `StableEntityId`)
- `0x0302` (`FIELD_KIND_INSTANCE_OVERRIDES`: `IOVR` — 48-byte header + `K × 8 B` realized `SSM1` PCA shape coefficients, `age_days`, `uniform_scale`, and local PGA motor `[f32; 8]`)
- `0x0303` (`FIELD_KIND_INSTANCE_BATCH`: `INST` — 16-byte header + `N × 64 B` cache-line per-instance computational state records indexed 1:1 with `Tensor10DNodes`)
- `0x0304` (`FIELD_KIND_MULTISCALE_STRATA`: `MSTR` — 32-byte header + `M × 64 B` cache-line `NestedStratumNodeRecord` rows encoding the 7-layer multi-scale computational hierarchy from `L0` macro holobiont/assembly down to `L6` **Quantum Physics**)
- `0x0305` (`FIELD_KIND_SYMBOLIC_RDF_CBOR_LD`: `CBLD` — 16-byte header + CRC-32C verified CBOR-LD parcel carrying UTF-8/UTF-16 multilingual lexical maps, 48-byte Symbolic-AI / RDF 1.2 `NQuin`s, N3Logic/SLG-VM rule bindings, and SHACL shapes)
- `0x0306` (`FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE`: `HOLO` — 64-byte `HolographicPhaseHeader` + `N × 64 B` `M64HoloRecord` Mode `0x01` records + `W × 64 B` `EulerianWavefieldRecord` rows for Hamiltonian stationary-action splines $\delta S = 0$, hyperbolic $v = 2$ Möbius morphogenesis, scale-space harmonic LODs $k = 0..K$, parameterized 6-band EMF reflectance coupled with arbitrary-Hz `WavebandCoverageDescriptor` / `EmfWaveState` — **not clamped to 380–780 nm** — and 12-triangle proxy lens raymarching in `< 32` steps)
- `0x0307` (`FIELD_KIND_SIGNED_DISTANCE_BRICK`: `SDFB` — typed reference binding `SectionType::SignedDistanceBrick = 24` narrow-band 8×8×8 signed-distance bricks and local `CBLD` wall/lumen IRIs)
- `0x0308` (`FIELD_KIND_PARTICLE_SET` — **Reserved / Proposed** slot for typed 3D particle sets; rejected by strict built-in decoders unless explicitly allow-listed; `RESERVED_EXPANSION_FIELD_KINDS = [0x0309, 0x030A]`)

These are **not** the same numeric namespace as `FIEL` type tags. Resolve references under their specific unit, domain, identity, and support conventions.

The `FIEL` v0 schema uses a 12-byte header: `u32` magic at 0, `u16` version `0` at 4, `u16` field count at 6, zero `u32` at 8. Its implemented magic integer is `0x4649454c`; little-endian serialization produces bytes `4c 45 49 46`. Each 32-byte `FIEL` descriptor contains `name_hash: u64` at 0, `unit_hash: u64` at 8, `type: u8` at 16, `support: u8` at 17, `representation: u8` at 18, zero `u8` at 19, zero `u32` at 20, and `sample_offset: u64` at 24. Type tags `0–3` mean scalar/vector/tensor/spectral; support `0–3` means region/point/continuant/stream; representation `0–4` means grid/mesh/particles/analytic/sampled. A zero sample offset denotes a declaration without a raster parcel. Raster-bearing v0 parcels add 16-byte grid metadata and little-endian `f32` samples at section-relative offsets.

`NRM1` and `FRM1` supply normals/tangent frames. `MRP1` morphs use a 32-byte header and 16-byte delta records, bounded to `256` targets and `1,048,576` deltas. `FEMC` uses a 16-byte header and 16-byte bindings, capped at `1,048,576` bindings. Their typed resolution and coexistence rules are defined in the [typed field companion](10d-typed-field-payloads.md) (`WCTS-0014b`). `SKL1`/`SKL2`/`SSM1` have their own [skeletal companion](10d-skeletal-animation.md) (`WCTS-0014c`). Unknown field semantics must be preserved or refused, never guessed from the outer section alone.

---

## 7. Admission, Preservation & Integrity

A complete admission pipeline validates the header and metric/axis contract, whole-file CRC-32C, section table and each section CRC-32C, then the inner codec and all cross-section references needed for the requested operation. Apply explicit byte/count/scratch budgets before allocation. Geometry validity, scientific units, provenance credentials, `M0–M3` maturity gates, and governance authorization are additional checks.

Strict readers reject unknown and reserved section IDs. The separate [opaque preservation contract](10d-opaque-preservation.md) (`WCTS-0014d`) permits bounded copying and specified replacement without interpreting unknown bytes. Preservation does not admit execution or guarantee a future reader's meaning.

The full BLAKE3 repair to `.emf`/`.m64` does **not** add a `.10d` hash field or trailer. Current `.10d` integrity is CRC-32C. Adversarial delivery requires a trusted outer commitment, such as a verified `QBDL` `.hmc` Chronicle entry (`WCTS-0020`) bound to an authenticated manifest. CRC success, provenance text, and an untrusted digest are not signatures.

---

## 8. Determinism & Illustrative Placement

Canonical ordering makes the same admitted section set encode identically even when supplied in a different order. Byte identity additionally depends on stable section bytes, versions, and header values. For a single 64-byte section with alignment tier 3: header `[0, 64)`, descriptor `[64, 88)`, zero padding `[88, 128)`, parcel `[128, 192)`. The descriptor points to `128` and carries its CRC-32C; the final whole-container CRC-32C is written at offset `52` after all bytes are settled.

Changes to section bytes require recalculating their section CRC-32C, whole-file CRC-32C, and any enclosing digest/signature.

---

## 9. Implementation & Companions

Source authority: [header](../../../crates/qualia-core-db/src/container_10d/header.rs), [axis_role](../../../crates/qualia-core-db/src/container_10d/axis_role.rs), [section registry/writer](../../../crates/qualia-core-db/src/container_10d/section.rs), [table checks](../../../crates/qualia-core-db/src/container_10d/section/table_validation.rs), [integrity](../../../crates/qualia-core-db/src/container_10d/integrity.rs), [module and parcel codecs](../../../crates/qualia-core-db/src/container_10d/mod.rs), [MID2](../../../crates/qualia-core-db/src/container_10d/manifold_identity_v2.rs), [FIEL](../../../crates/qualia-core-db/src/container_10d/field_section.rs), [MAT5](../../../crates/qualia-core-db/src/container_10d/material_mat5.rs), [MM64](../../../crates/qualia-core-db/src/container_10d/material_m64_emf.rs), [SDFB](../../../crates/qualia-core-db/src/container_10d/sdf_brick_section.rs), [VOX0](../../../crates/qualia-core-db/src/container_10d/voxel_section.rs), and [CDAG](../../../crates/qualia-core-db/src/container_10d/cluster_dag_section.rs). Refer to [conformance](file-format-conformance.md) (`WCTS-0011`) for evidence and tracked gaps.
