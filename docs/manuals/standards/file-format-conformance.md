# File-Format Conformance, Migration & Defect Register

- **Spec ID:** `WCTS-0011`
- **Version:** `2.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Specification`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `qap-compiler@main`
  - **Implemented & Verified in Source:** Full BLAKE3 trailers (`.m64`/`.e64` Codec `3`, `.emf` v2/v3), unified 128 B `field_envelope` (`Q42EMF64` v4 & `.qac` v1), `.qac` domain profiles (`haptic.rs`, `elastic.rs`, Schema 200), `.10d` `MAT5`/`MM64` & `SDFB` (Sec `24` / `0x0307`), `.m64` Mode `0x05` `BioTissue` (`M64BioTissueRecord`) & frozen `Matter64Record`/`EmfWaveState`, `QBDL` bounded 4096-aligned header admission (`bundle/stream/index/header.rs`), `.q42` v4 `PCAT` (`FLAG_PAYLOAD_CATALOGUE = 0x0080`) + `GTOP` v1/v2 + `FrameLayout` 5-field parity, `etalon-sense-core` `qhmc:OntologicalIndex` & `WavebandCoverageDescriptor`, and `v19_validation.rs` `M0–M3` fail-closed SHACL gate.
  - **Open Tracked Code Debt / Queued Work:** `q42/yaml_ld_q42.rs` 4-field parity (lines `170`, `250`, `268`) and `"owl:sameAs"` emission (line `772`); `bundle/cbor_ld_manifest.rs` `qhmc:OntologicalIndex` / `parcel_key` / `WavebandCoverageDescriptor` / `M0–M3` wiring (`WP-SOTA-13B`); `MSHL` v2 cohort meshlet codec (`WP-SOTA-14`); deprecating/migrating `qualia-semantic-library` ZIP `.hmc` writer onto `QBDL` v1; `bundle/streaming_loader.rs` optional-digest hardening.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`, `qhmc:`, `qprod:`)
- **Companion Specification:** [`file-formats-overview.md`](file-formats-overview.md) (`WCTS-0010`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Executed Verification Baseline

This register distinguishes **source inspection** from **executed test evidence** across the `0.0.41.6` ecosystem:

| Check | Recorded Result & Scope |
|---|---|
| Focused production-source container harness (`tools/container-format-conformance`) | **61 passed** — exercises live shared CRC-32C, full BLAKE3 trailer, `.emf` v2, and `.m64`/`.e64` production modules |
| Etalon `.p64` v4 library tests (`etalon-model`) | **21 passed** (within **33 passed** default-feature suite incl. GGUF/tokenizer) — layout, alignment, integrity modes, schedules, overflow refusal, streaming writes |
| Hypermedia electromagnetics & geodesy producer tests | **7 passed** (`electromagnetics_ops`) and **5 passed** (`geodesy_ops`) |
| `0.0.41.6` source-verified codec modules (unit suites in-tree; run selectively per crate) | `q42/field_envelope`, `q42/emf_profiles`, `q42/emf_operators`, `q42/material_coupling`, `audio/qac/profiles/{haptic,elastic,...}`, `container_10d/{material_mat5,material_m64_emf,sdf_brick_section,section/opaque_preservation}`, `q42/m64_matter/bio_tissue_record`, `q42/volume/payload_catalogue`, `bundle/stream/index/header`, `foundation/frame_layout`, `modalities/logic/shacl/v19_validation`, `etalon-sense-core/src/hmc_capture` |

Portable reproduction commands (run from the respective repository root):

```bash
# QualiaDB focused container conformance harness
cargo test --manifest-path tools/container-format-conformance/Cargo.toml --offline

# QualiaDB core v4 / QAC / 10D / M64 / QBDL / SHACL unit suites
cargo test -p qualia-core-db --lib field_envelope emf_profiles material_coupling audio::qac container_10d m64_matter payload_catalogue frame_layout v19_validation

# Etalon P64 & sensing HMC capture suites
cargo test -p etalon-model --lib --offline
cargo test -p etalon-sense-core --lib --offline

# Synth producer checks
cargo test -p asset-production-vibe --lib electromagnetics_ops --offline
cargo test -p asset-production-vibe --lib geodesy_ops --offline
```

---

## 2. Full BLAKE3 Repair & Common 128-Byte Envelope Verification

- **`.m64` / `.e64` Codec `3` & `.emf` v2/v3 (`q42/chunk_integrity/mod.rs`):** 64-byte trailer (`32 B` full BLAKE3 + `32 B` zero padding). Regressions verify mutation detection across all 64 trailer bytes, exact exclusion from exposed records, deterministic emission, and fail-closed rejection of legacy prefix flags without fallback.
- **`Q42EMF64` v4 & `.qac` v1 (`q42/field_envelope/`):** 128-byte header & directory rows with CRC-32C (`[124..128)` zeroed), whole-index `BLAKE3("QUALIA-FIELD-INDEX-v1\0" || ...)`, full 32-byte per-chunk BLAKE3, and adversarial test vectors (`field_envelope/adversarial_vectors/`).

---

## 3. Compatibility & Migration Matrix

| Input | Current Default Behavior (`0.0.41.6`) | Required Action |
|---|---|---|
| `.emf` v4 (`Q42EMF64` v4) | Admitted via `field_envelope` + `emf_profiles` / `material_coupling` | Canonical target for new scientific EMF |
| `.emf` v2 / v3 (`Q42EMFX3`) | Admitted via `emf_container` with mandatory 64 B BLAKE3 trailers | Retained compatibility; migrate to v4 for Schema 133 / Yee / full profiles |
| `.emf` v1 prefix encoding | Rejected by default (`LegacyIntegrityRequiresOptIn`) | Explicit `parse_legacy_with_limits` migration to v2 or v4 |
| `.qac` v1 (`qac\0\0\0\0\0`) | Admitted via `field_envelope` + `audio::qac::{signal, profiles}` | Canonical acoustic/elastic/haptic/ultrasound target |
| `.m64` / `.e64` v1/v2 Codec `3` (Modes `0–5`) | Admitted (incl. Mode `0x05` `M64BioTissueRecord`) | Canonical; prefer `m64\0` magic for new writes |
| `.m64` / `.e64` Codec `2` or nonzero legacy prefix | Rejected by default | Explicit `parse_legacy_with_limits` rewrite to Codec `3` |
| `.m64` `GRM3` v3 raw strata | Admitted under opt-in v3 profile | Preserve raw Codec `0` constraint |
| `.10d` v1 / v2 (`Sec 1..=24`, `MAT5`/`MM64`) | Admitted under CRC-32C + inner codec gates | Use `QBDL` Chronicle / outer PQC signatures for adversarial transport |
| `.p64` v3 | Rejected by `P64View` (requires v4) | Version-aware rebuild to v4 (`etalon-model`) |
| `.q42` v2 | Hard-rejected by `verify_version()` (requires v3 or v4) | Run `migrate_v2_to_v3()` or re-ingest to v4 |
| `.hmc` `QBDL` v1 (`0x0000` / `0x0001` 4096 B) | **Sole canonical `.hmc` Chronicle**; bounded reader admits both `0` and `0x0001` | Rehash entries on inner mutation; adopt `WP-SOTA-13B` `qhmc:OntologicalIndex` |
| `.hmc` legacy ZIP (`qualia-semantic-library`) | **Deprecated** (read-only migration only) | Repackage into `QBDL` v1 with `CborLdManifest` |

---

## 4. Resolved Defects & Open Tracked Limitations

### 4.1 Resolved in `0.0.41.6`
| Item | Resolution Evidence |
|---|---|
| `QBDL` bounded reader rejected `flags == 0x0001` (4096 B alignment) | **Resolved:** `bundle/stream/index/header.rs::admit_header` (`probe.flags & !1 != 0`, `alignment() == 4096`) is invoked by `BundleReader::parse_with_limits` |
| `.q42` `PCAT` prose/descriptor catalogue | **Resolved:** Implemented in `q42/volume/payload_catalogue.rs` (`FLAG_PAYLOAD_CATALOGUE = 0x0080`, `PCAT` v1 CRC-32C + `GTOP` v1/v2, ADR 0014 media guard) |
| `FrameLayout` 4-field vs 5-field `NQuin` parity mismatch | **Resolved:** `foundation/frame_layout.rs::parity` now computes 5-field `s ^ p ^ o ^ c ^ metadata` (`parity_enforces_canonical_five_field_xor`) |
| Historical `.emf`/`.m64` truncated 16/12-byte prefix hashes | **Resolved:** Repaired to full 32-byte BLAKE3 + 32-byte zero trailers; legacy prefixes restricted to explicit migration APIs |
| `.10d` `AxisRole` documentation inversion (`Selector`/`Coordinate`) | **Resolved:** `WCTS-0015` v2.1.0 aligned to `container_10d/axis_role.rs` (`Selector = 1`, `Coordinate = 2`) |
| `EMF v4`, `QAC v1` (`haptic.rs`, `elastic.rs`, Schema 200), `MAT5`/`MM64`, `SDFB` (`Sec 24`/`0x0307`), `M64_MODE_BIO_TISSUE` (`0x05`), `M0–M3` SHACL (`v19_validation.rs`), `qhmc:OntologicalIndex` (`etalon-sense-core`) | **Implemented in `0.0.41.6` source** and documented across `WCTS-0010..0020` |

### 4.2 Open Limitations & Tracked Code Debt
| Area | Observed Limitation / Code Debt | Required Remediation / Guardrail |
|---|---|---|
| **`q42/yaml_ld_q42.rs` parity & `owl:sameAs` debt** | Lines `170`, `250`, `268` still emit 4-field parity (omitting `metadata`), and line `772` still emits `"owl:sameAs"` for `did:` bindings | Tracked mandatory code fix: switch to 5-field `NQuin::calculate_parity` and directional `qrel:hasCanonicalAnchor` / `dct:identifier` (`WCTS-0013`) |
| **`bundle/cbor_ld_manifest.rs` `WP-SOTA-13B` debt** | Still emits `payload_key` and legacy `AcousticAnchors`; `qhmc:OntologicalIndex`, `Tier-0..4`, `WavebandCoverageDescriptor`, `transduction_links`, and `M0–M3` fields are live in `etalon-sense-core`/`v19_validation.rs` but queued in `cbor_ld_manifest.rs` | Wire `WP-SOTA-13B` with `parcel_key` (`#[serde(alias = "payload_key")]`) and fail-closed `M0–M3` gate in `BundleVerifier` (`WCTS-0020`) |
| **`MSHL` v2 cohort meshlet codec (`WP-SOTA-14`)** | 32 B `CohortDescriptor` GPU ABI is frozen, but `.10d` `MSHL` v2 serialization is not yet implemented | Implement in `WP-SOTA-14` without altering existing `QuantizedMesh`/`CDAG` codecs (`WCTS-0014`) |
| `QBDL` `streaming_loader.rs` | Probe skips whole-file CRC and missing/malformed optional digest may degrade to length check | Security-sensitive consumers MUST enforce explicit expected digests and bounded admission |
| `QBDL` embedding `.p64` | 64/4096 B outer alignment does not guarantee `.p64` 16 KiB absolute page alignment | Check `entry_base + inner_offset` or perform bounded aligned copy |
| Deprecated ZIP `.hmc` (`qualia-semantic-library`) | Writer still emits ZIP `.hmc`; convenience reader lacks hostile-archive budgets | Migrate writer to `QBDL` v1; enforce strict budgets on read-only migration imports |
| `.10d` `FIEL` LE magic spelling | Integer `0x4649454c` serializes as bytes `4c 45 49 46` | Document actual wire bytes; any change requires versioned migration |
| `.p64` alternate precision & `Q42T` compat parser | No independent alternate blob length/CRC; `Q42T` compat reader is permissive | Validate alternate blobs and strict v2 tokenizers independently |
| `.m64` raw Codec `0` / `GRM3` & legacy header CRC | Raw chunks lack BLAKE3; legacy header CRC excluded flags | State assurance scope explicitly; new writers cover flags |
| `.emf` v2 Hilbert order inference | v2 does not serialize Hilbert order (resolved in v3/v4) | Use explicit `hilbert_order` (v3) or v4 envelope |

---

## 5. Source Ownership

| Owner | Format Responsibility |
|---|---|
| QualiaDB Core `q42/field_envelope`, `emf_profiles`, `emf_operators`, `material_coupling` | Canonical `Q42EMF64` v4, Schema 133/200 coupling, transduction |
| QualiaDB Core `q42/emf_container` | Retained `.emf` v2 / `Q42EMFX3` v3 compatibility |
| QualiaDB Core `audio/qac` & `audio/audio_spectral_sheet_v3` | Canonical `.qac` v1 (signal + profiles) & `Q4AU` v3 |
| QualiaDB Core `q42/m64_matter` & `q42/chunk_integrity` | `.m64`/`.e64` Modes `0–5`, `LRM3`, `GRM3`, shared BLAKE3 trailer |
| QualiaDB Core `container_10d` | `.10d` v1/v2 envelope, Sec `1..=24` (`SDFB`), `MAT1`–`MAT5`/`MM64`, `MID2`, opaque retention |
| QualiaDB Core `q42/volume`, `q42/yaml_ld_q42` & `foundation/frame_layout` | `.q42` v4 (`Q42LEX`, `PCAT`, `GTOP`, `Q42VOL`, `Q42KSH01`, `Q42AST`), `yaml-ld-q42` v2.1 |
| QualiaDB Core `bundle` & `modalities/logic/shacl/v19_validation` | Canonical `QBDL` v1 `.hmc` Chronicle, `CborLdManifest`, `CommonsObligation`, `M0–M3` SHACL |
| Etalon `etalon-model`, `etalon-render`, `etalon-sense-core` | Canonical `.p64` v4, frozen `Matter64Record`/`EmfWaveState`, `qhmc:OntologicalIndex` capture |
| `qap-compiler` (`qapc`) | Canonical `.qap` (`QAP\0` v1) & `.qar` (`QAR\0` v1) |
| Qualia Semantic Library `container` | Deprecated legacy ZIP `.hmc` (read-only migration target) |
