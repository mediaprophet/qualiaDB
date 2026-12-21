# HMC Chronicle Container Format Standard (`.hmc` / `QBDL` v2.0)

- **Spec ID:** `WCTS-0020`
- **Version:** `2.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Specification`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** `QBDL` v1 64-byte header + CBOR footer (`bundle/format.rs`, `writer.rs`, `reader.rs`, `reader_limits.rs`, `stream/index/header.rs` admitting both `flags == 0` 64-byte and `flags == 0x0001` 4096-byte page alignment under bounded `parse_with_limits`); `CborLdManifest` & `CommonsObligation` (`bundle/cbor_ld_manifest.rs`, `entity_compiler.rs`, `entity_verifier.rs`); zero-heap `qhmc:OntologicalIndex` & arbitrary-Hz `WavebandCoverageDescriptor` capture (`etalon-sense-core/src/hmc_capture.rs`); `M0–M3` fail-closed SHACL validation (`modalities/logic/shacl/v19_validation.rs`); legacy ZIP reader/writer in `qualia-semantic-library/src/container/` (now formally deprecated for new emission).
  - **Proposed (Queued in `WP-SOTA-13B`):** Full `qhmc:OntologicalIndex` (`manifest/ontological_index.cborld`), `Tier-0..4` progressive chunk table, `meronymy_links`, `structural_cohorts`, `waveband_coverage`, `transduction_links`, `M0–M3` manifest fields, and `parcel_key` (`#[serde(alias = "payload_key")]`) wiring inside `qualia-core-db/src/bundle/cbor_ld_manifest.rs`; migrating `qualia-semantic-library/src/container/mod.rs` writer to delegate to `QBDL` v1.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qhmc:`, `qdb:`, `qfmt:`, `qrel:`, `qprod:`, `qstream:`)
- **Companion Specifications:** [`file-formats-overview.md`](file-formats-overview.md) (`WCTS-0010`), [`10d-container-standard.md`](10d-container-standard.md) (`WCTS-0014`), [`m64-matter-container.md`](m64-matter-container.md) (`WCTS-0016`), [`emf-container-format.md`](emf-container-format.md) (`WCTS-0017`), [`qac-acoustic-container.md`](qac-acoustic-container.md) (`WCTS-0018`), [`pc-paydown-licensing-standard.md`](pc-paydown-licensing-standard.md) (`WCTS-0031`), [`qprod-production-maturity-pipeline-standard.md`](qprod-production-maturity-pipeline-standard.md) (`WCTS-0033`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Sole Canonical `.hmc` Chronicle Format (`QBDL` v1) & Deprecation of Legacy ZIP `.hmc`

A `.hmc` (**Hypermedia Container / Chronicle**, `qdb:ChronicleContainer`) packages the coordinated multi-modal embodiments (`.10d`, `.m64`, `.emf`, `.qac`, `.q42`, `CborLdManifest`, `qhmc:OntologicalIndex`) of a **Characterized Form** (`STEM-E`), **Engineered Twin**, **Characterized Place** (`STEP`), or **Weave** (`CTH`).

| Profile | Physical Encoding | Status in v2.0 | Integrity |
|---|---|---|---|
| **Canonical Chronicle** | `QBDL` v1 (`BUNDLE_FLAG_PAGE_ALIGN_4096 = 0x0001` or 64 B) + `CborLdManifest` / `qhmc:OntologicalIndex` | **SOLE CANONICAL `.hmc` FORMAT** | Whole-file CRC-32C + full 32-byte SHA-256 per indexed entry + inner container CRCs/BLAKE3 |
| Legacy Document Archive | ZIP (`PK\x03\x04`) with JSON `manifest.json` (`qualia-semantic-library`) | **DEPRECATED (Read-Only Migration Only)** | Full 32-byte BLAKE3 per listed member |

- **Normative Rule:** All new `.hmc` Chronicle producers **MUST** emit **`QBDL` v1** (`BUNDLE_FLAG_PAGE_ALIGN_4096` recommended for `mmap` and HTTP byte-range progressive delivery) with `CborLdManifest`.
- **ZIP Deprecation:** The legacy ZIP `.hmc` writer in `crates/qualia-semantic-library/src/container/mod.rs` breaks zero-copy `mmap`, 4 KiB page alignment, and HTTP byte-range segment slicing. It is formally **deprecated**; consumers may retain read-only migration import for historical ZIP `.hmc` archives, and no new ZIP `.hmc` files may be emitted as conforming Chronicles.
- A `.hmc` filename extension alone is never a sufficient discriminator: readers **MUST** dispatch on actual file magic (`QBDL` vs legacy `PK\x03\x04`). Do not invent an `HMC1` writer.

---

## 2. `QBDL` v1 Binary Envelope (`bundle/format.rs`, `writer.rs`, `reader.rs`)

`QBDL` concatenates intact, uncompressed entry byte slices and appends a CBOR index footer. Inner files (`.10d`, `.m64`, `.emf`, `.qac`, `.q42`, `.p64`) are never recompressed or reframed: every entry slice is byte-identical to its standalone file, and all internal offsets remain relative to that entry's start offset.

### 2.1 Fixed Header (64 Bytes)

| Offset | Bytes | Type | Meaning |
|---:|---:|---|---|
| 0 | 4 | bytes | Magic `QBDL` |
| 4 | 2 | u16 | Version `1` |
| 6 | 2 | u16 | Flags (`0x0000` = 64-byte alignment; `0x0001` = `BUNDLE_FLAG_PAGE_ALIGN_4096`, 4096-byte page alignment; all other bits forbidden) |
| 8 | 4 | u32 | Entry count |
| 12 | 8 | u64 | Absolute CBOR index offset (`OFF_INDEX_OFFSET`) |
| 20 | 8 | u64 | Index byte length (`OFF_INDEX_LENGTH`) |
| 28 | 8 | u64 | Exact total file length |
| 36 | 4 | u32 | Whole-file CRC-32C (bytes `[36, 40)` treated as zero) |
| 40 | 24 | bytes | Reserved zero |

Numeric fields are little-endian; decode the unaligned `u64` fields at offsets `12`, `20`, and `28` explicitly from bytes. Writers zero all inter-entry alignment gaps and reserved header bytes. The CBOR index footer ends at exact EOF without trailing padding.

### 2.2 CBOR Index Footer

The footer encodes a definite-length CBOR array of entry maps:

| Key | Value | Contract |
|---|---|---|
| `key` | Text | Nonempty unique logical identifier (never treated directly as a safe filesystem path) |
| `kind` | Text | Nonempty format/role label (e.g. `"ontological_index"`, `"entity_manifest"`, `"10d"`, `"m64"`, `"emf"`, `"qac"`, `"q42"`) |
| `offset` | Unsigned int | Absolute aligned entry start offset |
| `length` | Unsigned int | Exact intact entry byte length |
| `sha256` | Byte sequence | Exactly 32 raw SHA-256 digest bytes covering `[offset, offset + length)` |
| `meta` | Optional byte sequence | Optional opaque metadata (conventionally nested CBOR); omitted when absent |

The current Ciborium/Serde `Vec<u8>` serializer writes `sha256`/`meta` as arrays of byte-valued integers; interoperable writers match this representation until a canonical byte-string profile is adopted. A `kind` label never substitutes for verifying inner file magic, version, and profile.

### 2.3 Bounded Reader Admission & Resolved `4096`-Byte Alignment Gate

**Defect Resolved (`bundle/stream/index/header.rs` & `bundle/reader.rs`):** Bounded parsing via `BundleReader::parse_with_limits` delegates header validation to `stream/index/header.rs::admit_header`, which **now admits both `flags == 0x0000` (64-byte alignment) and `flags == 0x0001` (`BUNDLE_FLAG_PAGE_ALIGN_4096`, 4096-byte alignment)** while rejecting any other flag bit (`probe.flags & !1 != 0`).

`parse_with_limits` preflights definite-length, untagged CBOR structures, known field keys (5 or 6 fields, no duplicates), unique logical keys, non-overlapping ranges, declared alignment (`64` or `4096`), whole-file CRC-32C, and every entry's 32-byte SHA-256 under explicit bounds (defaults: `128 MiB` file, `1 MiB` index, `4096` entries, `4096 B` key, `64 B` kind, `64 KiB` meta, `8 MiB` decoded reservation; large Chronicles select explicit caller budgets).

---

## 3. Header-Discoverable `qhmc:OntologicalIndex` (Zero Full-File RAM Load)

Because the fixed 64-byte `QBDL` header declares `(index_offset, index_length)`, a client reads **64 bytes + `index_length` bytes** via `pread` or HTTP `Range` to discover `"manifest/ontological_index.cborld"` (`kind = "ontological_index"`, 4 KiB-aligned under `BUNDLE_FLAG_PAGE_ALIGN_4096`), then fetches **only** that index block without loading `.10d`/`.m64`/`.emf`/`.qac` assets into RAM.

### 3.1 Frozen `qhmc:OntologicalIndex` CBOR-LD Schema
*(Implemented in `etalon-sense-core/src/hmc_capture.rs`, `modalities/logic/shacl/v19_validation.rs`, `bundle/ontological_index.rs`, `bundle/writer.rs`, `bundle/reader.rs`, `bundle/ontological_range.rs`, and `bundle/cbor_ld_manifest.rs` under `WP-SOTA-13B`.)*

| CBOR-LD Field | Type / Value | Normative Meaning |
|---|---|---|
| `"@context"` | `["https://ns.civics.au/qualiadb/hmc-index#", "https://ns.civics.au/qualiadb/core#"]` | Canonical v1.9 JSON-LD / CBOR-LD context |
| `"schema_version"` | `1u32` | Index schema revision |
| `"chronicle_did"` | `did:q42:...` | Content-addressed Chronicle anchor (`WCTS-0004`) |
| `"maturity_tier"` | `"M0" \| "M1" \| "M2" \| "M3"` | `CommonsMaturityTier` (`WCTS-0033`) |
| `"attested_solely_by_probabilistic_agent"` | `bool` | Input to fail-closed `M0–M3` gate (§4) |
| `"uses_legacy_hex_color_fallback"` | `bool` | Input to fail-closed `M0–M3` gate (§4) |
| `"entities"` | `Vec<{ uri, kind, scale_min_m, scale_max_m, cohort_ids }>` | `kind ∈ {"STEM-E", "STEP", "CTH", "EngineeredTwin"}` |
| `"meronymy_links"` | `Vec<{ parent_uri, child_uri, relation, scale_min_m, scale_max_m }>` | Multi-scale meronymy: `hasStructuralPart`, `hostsMicroOrganism` ($\le 10^{-2}\text{ m}$), `hasCellularSample` ($10^{-6}..10^{-9}\text{ m}$) driving smooth **Assistive Micro Lens** uplift |
| `"tier_chunk_table"` | `Vec<{ uri, tier: 0..=4, entry_key, byte_offset, byte_length, sha256_hex }>` | 5-tier progressive chunk map (`Tier-0` ReferenceMaster through `Tier-4` DistantHorizonProxy) to 4 KiB-aligned `QBDL` extents |
| `"structural_cohorts"` | `Vec<{ cohort_id, q42_uri, diameter_min_m, diameter_max_m, matter_id, semantic_instrument_uri }>` | `StructuralCohortSelector` table linking directly to `MSHL` v2 (`WP-SOTA-14`) and frozen 32-byte GPU `CohortDescriptor` (`WCTS-0014` §5.4) |
| `"waveband_coverage"` | `Vec<{ wave_domain, min_freq_hz, max_freq_hz, representation, provenance_uri }>` | Arbitrary-Hz `WavebandCoverageDescriptor` (`"electromagnetic-emf"` \| `"mechanical-acoustic-qac"`, `WCTS-0017b`); supersedes legacy 3-band `AcousticAnchors` (retained as optional compat alias) |
| `"transduction_links"` | `Vec<{ emf_uri, qac_uri, transducer_kind }>` | Explicit `qrel:transducesWaveBetween` cross-domain physical transducers |

### 3.2 Non-Weaponized `parcel_key` & Anti-Dissociative Manifest Aliases
- **Parcel Naming (`parcel_key`):** Canonical manifest/catalogue references use **`parcel_key`** with **`#[serde(alias = "payload_key")]`** (implemented in `bundle/cbor_ld_manifest.rs`) so legacy `.hmc` / `.q42` binaries serializing `payload_key` deserialize with zero wire breakage.
- **Characterized Form vs. Engineered Twin:** Canonical manifest entry path is `"manifest/entity_manifest.cborld"` (`characterized_family_manifest`, `CharacterizedForm10dVerification`). Legacy `"manifest/twin_manifest.cborld"` remains readable as a compatibility alias (living taxa are `CharacterizedForm` `STEM-E`; `EngineeredTwin` is strictly human-made artifacts).

---

## 4. Mandatory `M0–M3` Fail-Closed Maturity Gate & `PC-PAYDOWN-1.0` `CommonsObligation`

### 4.1 `M0–M3` `CommonsMaturityTier` Gate
Every `STEM-E` Chronicle declares one of four maturity tiers (`WCTS-0033`):
- `M0`: `M0AgentSeededProvisionalSketch`
- `M1`: `M1StructurallyAndCohortParameterized`
- `M2`: `M2PhysicsAndPhenomenonCoupled`
- `M3`: `M3SpecialistAndCommunityAttestedBenchmark`

Both SHACL (`qprod:HumanAttestationAndMaturityShape`, **Implemented** in `modalities/logic/shacl/v19_validation.rs`) and `BundleVerifier` / `OntologicalIndex` (**Implemented** in `bundle/ontological_index.rs` under `WP-SOTA-13B`) **MUST fail closed** if:
1. `maturity_tier >= M2` AND `attested_solely_by_probabilistic_agent == true`, OR
2. `maturity_tier >= M2` AND `uses_legacy_hex_color_fallback == true`.

### 4.2 `PC-PAYDOWN-1.0` `CommonsObligation` (Implemented in `cbor_ld_manifest.rs`)
`CborLdManifest::credential_subject.commons_obligation` (`CommonsObligation` — **Implemented** in `bundle/cbor_ld_manifest.rs`, `entity_compiler.rs`, `entity_verifier.rs`) binds directly to the Two-Pathway `PC-PAYDOWN-1.0` Verification Gate (`WCTS-0031`):
- Fields: `licence_class`, `production_cost_cents`, `roi_cap_percent`, `accumulated_pool_cents`, `transaction_cost_per_mib_cents`, `perpetual_fees_prohibited`.
- **Natural Persons Free:** Personal and humanitarian non-commercial access incurs zero debt.
- **Finite Recoupment Sunset:** When audited commercial obligations satisfy `c_paid >= c_max`, `CommonsObligation::is_discharged()` transitions to offline `$0 PermissiveCommonsDischarged` with `perpetual_fees_prohibited = true`.

---

## 5. Range Access, Embedded Alignment & Integrity Layers

- **Range Addressing:** An inner byte range maps to `entry.offset + inner.offset` under checked arithmetic. Transport bindings (HTTP Range or native QDNF `ProtectedSession`) MUST pin an immutable object digest across requests and reject mixed-version ranges.
- **Alignment:** `BUNDLE_FLAG_PAGE_ALIGN_4096` preserves 64-byte and 4096-byte alignment; embedding a 16 KiB-aligned `.p64` (`WCTS-0019`) requires checking actual `entry_base + inner_offset` or using a bounded aligned copy.
- **Integrity Layers:** `QBDL` hashes each entry with full 32-byte **SHA-256** and covers the file with CRC-32C; inner `.m64`/`.emf`/`.qac` entries retain their own BLAKE3 chunk commitments. Unkeyed hashes detect corruption only; publisher authenticity requires outer post-quantum signatures (`WCTS-0030`) over the manifest/index.
- **Streaming Loader Guard:** `bundle/streaming_loader.rs` is a separate streaming path whose probe does not verify whole-file CRC; security-sensitive consumers MUST require explicit expected entry digests and bounded admission.

---

## 6. Deprecated Legacy ZIP `.hmc` Profile (Read-Only Migration Reference)

Legacy archives produced by `qualia-semantic-library/src/container/mod.rs` use standard ZIP framing with a Stored `manifest.json` (`format = "hmc"`, `format_version = 1`, `doc_id` 64-hex BLAKE3, `source`, `created`, `pipeline`, `status`, `tags`, `assets[]` with full 32-byte BLAKE3 digests over uncompressed bytes).
- **Status:** Deprecated for new writes. Retained strictly for read-only migration into canonical `QBDL` v1 Chronicles.
- **Migration Caution:** Apply explicit compressed/uncompressed byte budgets, member-count ceilings, path-traversal checks, and full BLAKE3 verification before ingesting any historical ZIP `.hmc`, then repackage into `QBDL` v1 (`BUNDLE_FLAG_PAGE_ALIGN_4096`) with `CborLdManifest` and `qhmc:OntologicalIndex`.

---

## 7. Source Authority

- `QBDL` v1 canonical core: [`bundle/format.rs`](../../../crates/qualia-core-db/src/bundle/format.rs), [`writer.rs`](../../../crates/qualia-core-db/src/bundle/writer.rs), [`reader.rs`](../../../crates/qualia-core-db/src/bundle/reader.rs), [`reader_limits.rs`](../../../crates/qualia-core-db/src/bundle/reader_limits.rs), [`stream/index/header.rs`](../../../crates/qualia-core-db/src/bundle/stream/index/header.rs), [`cbor_ld_manifest.rs`](../../../crates/qualia-core-db/src/bundle/cbor_ld_manifest.rs), [`entity_compiler.rs`](../../../crates/qualia-core-db/src/bundle/entity_compiler.rs), [`entity_verifier.rs`](../../../crates/qualia-core-db/src/bundle/entity_verifier.rs)
- Live `qhmc:OntologicalIndex` & `M0–M3` validation: [`etalon-sense-core/src/hmc_capture.rs`](../../../../etalon/crates/etalon-sense-core/src/hmc_capture.rs), [`modalities/logic/shacl/v19_validation.rs`](../../../crates/qualia-core-db/src/modalities/logic/shacl/v19_validation.rs)
- Deprecated ZIP migration reader: [`qualia-semantic-library/src/container/mod.rs`](../../../crates/qualia-semantic-library/src/container/mod.rs)
- Conformance register: [`file-format-conformance.md`](file-format-conformance.md) (`WCTS-0011`)
