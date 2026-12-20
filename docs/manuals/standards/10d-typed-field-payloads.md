# `.10d` Typed Field Parcels & `MID2` SDK Companion

- **Spec ID:** `WCTS-0014b`
- **Version:** `2.1.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Companion`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `MID2` 112-byte header + up to 256 × 48-byte `TypedFieldRecord` entries, `15` built-in kinds (`0x0001..=0x0307`, including `SDFB` `0x0307`), `TypedPayloadResolver`, `FIEL` v0 + raster arrays, `NRM1`/`FRM1` bounded zero-heap decode SDK (`normal_section/frame_decode.rs`, `typed_payloads/frames.rs`), `MRP1`, `GTOP`, `AREF`/`IOVR`/`INST`, `MSTR`, `CBLD`, `HOLO`, and `SDFB`.
  - **Proposed:** Concrete typed 3D particle-set codec for reserved `FIELD_KIND_PARTICLE_SET = 0x0308` and expansion slots `0x0309–0x030A`.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`, `qhmc:`, `etalon:`)
- **Parent Specification:** [`10d-container-standard.md`](10d-container-standard.md) (`WCTS-0014`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Outer Container & Registration Model

- `.10d` outer header versions `1` and `2` are supported; current writers emit v2. `MID2` (`SectionType::ManifoldIdentityV2 = 15`) is valid only in outer v2 containers; encoders and parsers reject `MID2` under outer v1. Adding built-in `MID2` field-kind constants preserves the outer v2 version and the 112/48-byte `MID2` binary layout.
- When present, the outer section table permits at most one `FieldSidecar` entry (`SectionType::FieldSidecar = 8`) and one `ManifoldIdentityV2` entry (`15`). Canonical encoding sorts distinct section types, rejects duplicates, and validates ranges, alignment, and per-section CRC-32C.
- Typed field kinds (`0x0001..=0x0308`) are `MID2` `TypedFieldRecord.kind` values, distinct from outer `SectionType` tags (`0..=24`). Multiple typed parcels (`NRM1`/`FRM1`, `MRP1`, `FIEL`, `GTOP`, `AREF`, `IOVR`, `INST`, `MSTR`, `CBLD`, `HOLO`) may occupy non-overlapping byte slices inside the single `FieldSidecar` section, while `SDFB` (`0x0307`) binds `SectionType::SignedDistanceBrick` (`24`).

---

## 2. `MID2` Manifold Manifest (`ManifoldIdentityV2`)

The v2 manifest consists of a 112-byte header followed by `0..=256` fixed 48-byte `TypedFieldRecord` entries (`12,400` bytes maximum):
- **Header offsets:** `MID2` magic `[0..4]`; version `2` `[4..6]`; header size `112` `[6..8]`; total length `[8..12]`; field count `[12..14]`; coordinate count `10` `[14]`; flags `[15]` (`bit 0 = FLAG_HAS_EXTERNAL_DIGEST`); opaque `StableEntityId` `[16..32]`; `profile_id`, `domain_id`, and `coordinate_convention_id` `[32..56]`; ten `f32` coordinates in `[q, v, w, x, y, z, t, α, μ, σ]` order `[56..96]`; optional `IntegrityIndexDigest` hint `[96..112]` (zeroed when flag bit 0 is clear).
- **48-byte `TypedFieldRecord` offsets:** `field_id: u64` `[0..8]`; `kind: u16` `[8..10]`; `flags: u16` `[10..12]` (zero in v2); `unit_id: u64` `[12..20]`; `payload_section_id: u32` `[20..24]` *(wire-level field name retained for binary/struct compatibility)*; reserved zero `[24..28]`; `payload_offset: u64` `[28..36]`; `payload_length: u64` `[36..44]`; reserved zero `[44..48]`.
- `field_id` values must be nonzero, unique, and strictly ascending. Populated ranges must name a present outer section using checked `offset + length` arithmetic; empty declarations set section ID, offset, and length to zero. `StableEntityId` is an opaque continuity handle (not issuer proof); `IntegrityIndexDigest` is never treated as the entity identifier; `unit_id` is distinct from legacy `FIEL` `unit_hash`.

---

## 3. Registered `MID2` Typed Field Kinds (`BUILTIN_FIELD_KINDS`, 15 Built-In + Reserved `0x0308`)

| `MID2` Kind | Wire Parcel Format | Binding, Limits & Reader Behavior |
|---|---|---|
| `0x0001..=0x0004` (`SCALAR`, `VECTOR`, `TENSOR`, `SPECTRAL`), `0x0100` (`ELECTROMAGNETIC`) | `FIEL` v0 descriptors (`12 B` header + `32 B` descriptors) plus optional `16 B` raster grid metadata (`width`, `height`, `sample_count`, reserved) and little-endian `f32` samples. | Public codecs: `encode_field_section_with_rasters`, `decode_field_section`, `decode_field_raster_samples`. Preserve `name_hash`, `unit_hash`, and `MID2` `unit_id` separately without inferring equivalence. |
| `FIELD_KIND_SURFACE_FRAMES` (`0x0200`) | `NRM1` normals (`16 B` header + `4 B`/vertex oct16) or `FRM1` interleaved normals/tangents (`16 B` header + `4 B` normal and/or `8 B` tangent per vertex). | Unique kind; `payload_section_id = 8`, `unit_id = 0`. Reader validates declared vertex count. A generic `Vector` field is never guessed to be surface frames. |
| `FIELD_KIND_MORPH_TARGETS` (`0x0201`) | `MRP1`: `32 B` header + `16 B` quantized delta records (limits: `256` targets, `1,048,576` deltas). | Unique kind; `payload_section_id = 8`, `unit_id = 0`. Position deltas inherit mesh coordinates; normal/tangent deltas are dimensionless. Transactional preflight before writing output. |
| `FIELD_KIND_GEOMETRY_TOPOLOGY_COMPLEX` (`0x0300`) | `GTOP`: `64 B` `PoetGeometryHeader` (`0..3`-cell counts, Euler characteristic, complex/metric kind) + `M × 64 B` `HarbouredGraphHeader` + `16 B` `CellAnchor` / CSR tables. | Binds geometric complexes to harboured primal, dual, semantic, deontic, and causal graphs (`topology/header.rs`). |
| `FIELD_KIND_ARCHETYPE_REF` (`0x0301`) | `AREF`: `80 B` fixed POD [`ArchetypeRefRecord`](../../../crates/qualia-core-db/src/container_10d/archetype_ref_section.rs) (`u32` tag `AREF`, `version = 1`, `digest_alg`, `target_kind`, `override_flags`, `record_crc32c`, 256-bit `archetype_digest`, 128-bit `archetype_entity_id`, `taxon_or_class_iri_hash`, `subresource_key_hash`). | Mode-B archetype reference allowing an instance or population `.10d` to reference a shared Mode-A Archetype `.10d` (or sibling `.hmc`/`.emf`/`.qac`/`.m64`) without duplicating geometry. |
| `FIELD_KIND_INSTANCE_OVERRIDES` (`0x0302`) | `IOVR`: `48 B` [`InstanceOverrideHeader`](../../../crates/qualia-core-db/src/container_10d/archetype_ref_section.rs) (`age_days`, `uniform_scale`, `local_pga_motor: [f32; 8]`) + `K × 8 B` `SsmInstanceCoeff` `(mode_id: u32, sigma_weight: f32)`. | Supplies per-instance realized `SSM1` PCA shape coefficients and local PGA pose override for Mode-B instances. |
| `FIELD_KIND_INSTANCE_BATCH` (`0x0303`) | `INST`: `16 B` `InstanceBatchHeader` + `N × 64 B` cache-line [`InstanceBatchRecord`](../../../crates/qualia-core-db/src/container_10d/archetype_ref_section.rs) rows (`entity_id_hash`, `proc_seed`, `age_days`, `uniform_scale`, `stage`, `epistemic_flags`, `material_variant`, `energy/damage/hydration/wear_permill`, `ssm_weights_q11: [i16; 4]`, `pga_rotor: [f32; 4]`, `record_crc32c`). | Indexed 1:1 with `SectionType::Tensor10DNodes` (`N × 40 B`, Sec `2`) for zero-heap multi-instance populations. |
| `FIELD_KIND_MULTISCALE_STRATA` (`0x0304`) | `MSTR`: `32 B` `MultiscaleStrataHeader` + `M × 64 B` cache-line [`NestedStratumNodeRecord`](../../../crates/qualia-core-db/src/container_10d/multiscale_strata_section.rs) rows (`L0..=L6`, `CellAnchor`, `constituent_kind`, `interaction_regime`, `embodiment_state`, `quantum_basis_and_xc`, scale, IRI hashes, flux/Hartree energy, Belnap/spin flags, `record_crc32c`). | Encodes the 7-layer multi-scale computational hierarchy from `L0` macro holobiont/assembly down to `L6` **Quantum Physics** (open-system dynamics, coherence/entanglement, tunneling, spin/radical-pair, cavity QED, topological phases, and quantum chemistry HF/DFT/VQE). |
| `FIELD_KIND_SYMBOLIC_RDF_CBOR_LD` (`0x0305`) | `CBLD`: `16 B` header (`u32` tag `CBLD`, `version = 1`, `flags = 0`, `body_len`, `body_crc32c`) + deterministic CBOR-LD body ([`SymbolicRdfCborLdPayload`](../../../crates/qualia-core-db/src/container_10d/multiscale_strata_section.rs)). | Carries **UTF-8 / UTF-16** multilingual lexical mappings (`MultilingualLexicalTerm`, zero ASCII restrictions), embedded 48-byte RDF 1.2 `NQuin`s, N3Logic/SLG-VM bindings, and SHACL IRIs. |
| `FIELD_KIND_HOLOGRAPHIC_PHASE_SPACE` (`0x0306`) | `HOLO`: `64 B` [`HolographicPhaseHeader`](../../../crates/qualia-core-db/src/container_10d/holographic_phase_section.rs) (`max_raymarch_steps <= 32`, `active_harmonic_bands_k <= 12`, 12-triangle proxy lens AABB, `sdf_smooth_union_radius`, `record_crc32c`) + `N × 64 B` [`M64HoloRecord`](../../../crates/qualia-core-db/src/q42/m64_matter/holo_record.rs) (Mode `0x01`) + `W × 64 B` `EulerianWavefieldRecord` rows. | Encodes in-situ holographic phase-space tensors: 12 spherical/Bessel SDF harmonics, Hamiltonian stationary-action splines ($\delta S = 0$), hyperbolic $v = 2$ Möbius morphogenesis, scale-space harmonic LODs ($k = 0..K$), parameterized 6-band EMF reflectance coupled to arbitrary-Hz `WavebandCoverageDescriptor` / `EmfWaveState` (**not clamped to 380–780 nm**), and 12-triangle proxy lens raymarching (`< 32` steps). |
| `FIELD_KIND_SIGNED_DISTANCE_BRICK` (`0x0307`) | `SDFB`: `64 B` header + `N` narrow-band 8×8×8 (`512 × u16` distance + `64 B` occupancy) bricks (`1152 B` v2; `1216 B` v3 with `64 B` `OpenVdbActiveMask`), CRC-32C verified ([`sdf_brick_section.rs`](../../../crates/qualia-core-db/src/container_10d/sdf_brick_section.rs)). | Unique kind; `payload_section_id = 24` (`SectionType::SignedDistanceBrick`). Requires local `HOLO`, `MSTR`, and `CBLD` sections resolving distinct canonical wall and lumen RDF IRIs. |
| `FIELD_KIND_PARTICLE_SET` (`0x0308`) | **Reserved / Proposed** typed 3D particle-set parcel (`RESERVED_EXPANSION_FIELD_KINDS = [0x0309, 0x030A]`). | Defined constant in `manifold_identity_v2.rs`, not yet in `BUILTIN_FIELD_KINDS`; strict decoders fail closed unless explicitly allow-listed. |

---

## 4. Resolution, Legacy Paths & Refusal Behavior

`TypedPayloadResolver::new` parses the outer header and canonical section table, then validates the `MID2` manifest and byte ranges before modifying caller `out_fields`. Selection returns borrowed byte slices:
- `surface_frames()` and `morph_targets()` require a unique matching typed kind and valid section/unit binding. Generic fields are selected by `field_id`; unknown extension kinds fail closed unless explicitly allow-listed.
- When `MID2` is absent, legacy readers may recognize a whole-`FieldSidecar` `NRM1`/`FRM1` or `MRP1` parcel. When `MID2` is present, an absent registered kind means no such parcel exists; readers never guess from unrelated bytes.
- `read_container_morph_targets_into` checks the declared vertex count and preflights output capacity before mutating caller buffers.
- Older `MID2` readers lacking newer kind registrations reject those records as `UnsupportedFieldKind` rather than silently skipping or reinterpreting them.

---

## 5. Bounded Zero-Heap Mesh-Frame Decode API (`normal_section/frame_decode.rs`)

The `NRM1`/`FRM1` wire layout, accepted oct16 encodings, and `MID2`/legacy selection rules are unchanged, while header decoding reads little-endian bytes directly and accepts unaligned slices:
- **`MeshFrameDecodeLimits`:** Supplies independent ceilings for vertex count, encoded parcel bytes, and decoded stream bytes (`count * (12 if normals + 16 if tangents)`), bounded by global `MAX_NORMAL_COUNT` on both native and `wasm32`.
- **`inspect_mesh_frames(bytes, limits)`:** Performs zero-heap preflight validation of header, version, flags, reserved zeros, counts, lengths, limits, and every tangent direction/handedness before returning `MeshFrameLayout`. Zero-count active streams are valid; zero stream flags remain invalid.
- **`decode_mesh_frames_into(bytes, limits, out_normals, out_tangents)`:** Runs complete preflight and checks all active output buffer capacities before writing. Leaves all caller buffers unchanged on any refusal or error; performs zero heap allocation.
- **`decode_mesh_frames_with_limits`:** Explicitly cold convenience wrapper that completes full preflight before fallible exact reservation (`AllocationFailed`, `PayloadTooLarge`, `DecodedTooLarge`, `CountTooLarge`). Legacy entry points (`decode_mesh_frames`, `decode_normals`, `decode_tangents`, `read_container_mesh_frames`) delegate through `MeshFrameDecodeLimits::COMPATIBILITY` (`4,194,304` vertices, `50,331,664` encoded bytes, `117,440,512` decoded bytes).
- **Typed SDK Adapters (`typed_payloads/frames.rs`):** `inspect_container_mesh_frames`, `read_container_mesh_frames_into`, and `read_container_mesh_frames_with_limits` enforce expected-vertex-count checks and transactional non-mutation on absence or refusal.

---

## 6. Source Authority

- Outer table & version policy: [`crates/qualia-core-db/src/container_10d/header.rs`](../../../crates/qualia-core-db/src/container_10d/header.rs), [`section.rs`](../../../crates/qualia-core-db/src/container_10d/section.rs), [`table_validation.rs`](../../../crates/qualia-core-db/src/container_10d/section/table_validation.rs)
- `MID2` constants, layout & validation: [`crates/qualia-core-db/src/container_10d/manifold_identity_v2.rs`](../../../crates/qualia-core-db/src/container_10d/manifold_identity_v2.rs)
- Typed selection & bounded readers: [`crates/qualia-core-db/src/container_10d/typed_payloads/`](../../../crates/qualia-core-db/src/container_10d/typed_payloads/mod.rs), [`normal_section/frame_decode.rs`](../../../crates/qualia-core-db/src/container_10d/normal_section/frame_decode.rs)
- Parcel codecs: [`morph_section.rs`](../../../crates/qualia-core-db/src/container_10d/morph_section.rs), [`field_section.rs`](../../../crates/qualia-core-db/src/container_10d/field_section.rs), [`archetype_ref_section.rs`](../../../crates/qualia-core-db/src/container_10d/archetype_ref_section.rs), [`multiscale_strata_section.rs`](../../../crates/qualia-core-db/src/container_10d/multiscale_strata_section.rs), [`holographic_phase_section.rs`](../../../crates/qualia-core-db/src/container_10d/holographic_phase_section.rs), [`sdf_brick_section.rs`](../../../crates/qualia-core-db/src/container_10d/sdf_brick_section.rs), [`holo_record.rs`](../../../crates/qualia-core-db/src/q42/m64_matter/holo_record.rs)
- Tests: [`crates/qualia-core-db/tests/typed_field_payloads.rs`](../../../crates/qualia-core-db/tests/typed_field_payloads.rs), [`crates/qualia-core-db/tests/frame_decode_sdk.rs`](../../../crates/qualia-core-db/tests/frame_decode_sdk.rs)