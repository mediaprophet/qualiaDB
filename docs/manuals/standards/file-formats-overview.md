# QualiaDB Binary File-Format Standards Overview

- **Spec ID:** `WCTS-0010`
- **Version:** `2.1.0` (29 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** `Normative Specification`
- **Code Alignment Baseline:** `qualiaDB@0.0.41.7`, `etalon@0.0.41.7`, `hypermedia-production@0.0.41.7`, `synth@v0.0.41.35`, `qap-compiler@main`
  - **Implemented:** `.q42` v4 (incl. `PCAT`/`GTOP` v1/v2, `Q42VOL` v2, `Q42KSH01`, `Q42AST`), `yaml-ld-q42` v2.1 compiler (with tracked parity/`owl:sameAs` debt in `WCTS-0011`), `.10d` v2 (Sec `1..=24` `SDFB`, `MAT5`/`MM64`, `MID2` `15` built-in kinds `0x0001..=0x0307` + reserved `0x0308`), `.m64` v2 Modes `0–5` (incl. `BioTissue` `M64BioTissueRecord`) + frozen 64 B `Matter64Record` + `.e64` compat + `GRM3` v3, `.emf` `Q42EMF64` v4 (128 B common envelope, Mode `0x0100..=0x0107`, Schema 133 coupling, frozen 80 B `EmfWaveState`, v2/v3 compat), `.qac` v1 (128 B common envelope, PCM/STFT/Elastic/Haptic/HOA/HRIR/Modal/Perceptual/Ultrasound profiles, Schema 200 coupling), `.p64` v4 (`etalon-model`), `.hmc` `QBDL` v1 (bounded 4096-aligned reader, `CborLdManifest`, `CommonsObligation`; `qhmc:OntologicalIndex` live in `etalon-sense-core`, `M0–M3` live in `v19_validation.rs`), `.qap` v1 (`QAP\0`) & `.qar` v1 (`QAR\0`).
  - **Proposed:** `WP-SOTA-13B` `qhmc:OntologicalIndex` / `parcel_key` wiring inside `bundle/cbor_ld_manifest.rs`; `WP-SOTA-14` `MSHL` v2 cohort-tagged meshlet codec; `.qnf` networking container (`WCTS-0026`); QDNF streaming range proofs.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qfmt:`, `qdb:`, `qhmc:`, `qrel:`, `qprod:`, `etalon:`)
- **Governance Index:** [`WCTS-REGISTRY.md`](WCTS-REGISTRY.md) | [`file-format-conformance.md`](file-format-conformance.md) (`WCTS-0011`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`

---

## 1. Master Binary Format & Manifest Family

| Format | Spec ID & Document | Canonical Identity, Profile & Integrity |
|---|---|---|
| **`.q42` v4** | `WCTS-0012` [Q42 volume](q42-format-internal-draft.md) | `Q42\0`, v4 (v3 readable); 48 B `NQuin` with 5-field XOR parity, 40,960 B LZ4 `QualiaSuperBlock`s, v4 namespaced `Q42LEX`, `BIDX`/`FIDX`/`PIDX`, `PCAT` (`0x0080`) + `GTOP` v1/v2, `Q42VOL` v2, `Q42KSH01`, `Q42AST`, SHA-256 Merkle root |
| **`yaml-ld-q42` v2.1** | `WCTS-0013` [yaml-ld-q42](yaml-ld-q42-specification.md) | `application/yaml-ld-q42` declarative YAML-LD (asset / workspace / HCF) compiling into 48 B `NQuin`s (5-field parity, zero `owl:sameAs`, `https://ns.civics.au/*`, `M0–M3`, `PC-PAYDOWN-1.0`); CBOR-LD (`0xD9 0x05 0x01`) wire projection |
| **`.10d` v2** | `WCTS-0014` [10D container](10d-container-standard.md) & `WCTS-0015` [Tensor10D](q42-10d-tensor-standard.md) | `10d\0`, v2 (v1 readable); 64 B header, 24 B descriptors, Sec `1..=24` (incl. `SDFB` `24`), `MAT1`–`MAT5` (`576 B`) + `MM64` (`256 B` constitutive sidecar), `MID2` `15` built-in kinds (`0x0001..=0x0307` incl. `HOLO`/`SDFB`, plus reserved `0x0308` `PARTICLE_SET`), whole-file & per-section CRC-32C |
| **`.m64` v2 / v3** | `WCTS-0016` [M64 matter](m64-matter-container.md) | `m64\0`, default v2; Modes `0–5` (Point, Holo, Strata, Phase Junction, Shell, **`BioTissue` `0x05` `M64BioTissueRecord`**), Codec `3` full 32 B BLAKE3 + 32 B zero trailer, frozen 64 B GPU/WESL `Matter64Record`, opt-in `GRM3` v3 (`WCTS-0016b`) |
| **`.e64` compat** | `WCTS-0016a` [E64 compat](e64-compatibility-format.md) | `e64\0`; M64 v1/v2 wire compatibility alias across Modes `0–5` and Codec `3` full BLAKE3 (not `.emf`, not `GRM3` v3) |
| **`.emf` v4** | `WCTS-0017` [EMF container](emf-container-format.md) | `Q42EMF64`, canonical **v4** 128 B common `field_envelope` (`QUALIA-FIELD-INDEX-v1\0`, per-chunk BLAKE3, modes `0x0100..=0x0107`, 128 B Mode 0/Mode 2 Yee FDTD, Schema 133 coupling), frozen 80 B `EmfWaveState` (arbitrary Hz + closed-loop thermal), retained v2/v3 (`Q42EMFX3`) compat |
| **`.qac` v1** | `WCTS-0018` [QAC acoustic](qac-acoustic-container.md) | `qac\0\0\0\0\0`, **v1** 128 B common `field_envelope` (`QUALIA-FIELD-INDEX-v1\0`, per-chunk BLAKE3); implemented PCM (`0x0100`), STFT (`0x0101`), Pressure-Velocity (`0x0000`), Elastic (`0x0001` `CauchyStress6`), Ray (`0x0003`), HOA (`0x0102`), HRIR (`0x0103`), Modal (`0x0104`), Perceptual (`0x0105`), Haptic (`0x0106` `HapticRecord`), Ultrasound (`0x0107`) & Schema 200 acoustic coupling |
| **`.p64` v4** | `WCTS-0019` [P64 weight](p64-weight-container-standard.md) | `p64\0`, v4; canonical ownership in Etalon `etalon-model`, 16 KiB default pages, MoE roles, `ETLMDTA` / `ETLIMD1` (`736 B`) / `ETLMOE2` (`784 B`), metadata & primary-tensor CRC-32C |
| **`.hmc` v2.0** | `WCTS-0020` [HMC Chronicle](hmc-container-format.md) | **Sole canonical format:** `QBDL` v1 (`BUNDLE_FLAG_PAGE_ALIGN_4096 = 0x0001`, whole-file CRC-32C + SHA-256 entries) + `CborLdManifest` / `qhmc:OntologicalIndex` (`Tier-0..4`, `M0–M3`, `WavebandCoverageDescriptor`, `PC-PAYDOWN-1.0`). Legacy ZIP `.hmc` formally **deprecated** (read-only migration) |
| **`.qap` v1** | `WCTS-0021` [QAP / QAR standard](qap-qar-container-standard.md) | `QAP\0` v1 Qualia Application Package (`qap-compiler`); 64-byte page-aligned `mmap`-ready container carrying `manifest/qap.q42.yaml`, CBOR-LD manifest, live `.vibe` scripts, `.q42`/`.10d` assets, QECP (`Ed25519 + ML-DSA-87`) signatures, Sanctuary Staging Quarantine (`collect != activate`) |
| **`.qar` v1** | `WCTS-0021` [QAP / QAR standard](qap-qar-container-standard.md) | `QAR\0` v1 Fundamental Evidentiary & Bitemporal Cold-Storage Archive (`qap-compiler`); 64-byte aligned historical retention, 4 bitemporal timestamps, cumulative chain-of-custody hash link |

Names and filename extensions NEVER override magic, version, and profile checks. `.e64` is not `.emf`. `Epistemic10D` manifold records in `.p64` are distinct from 40-byte `Tensor10D` nodes in `.10d`. A byte-valid container does not establish scientific truth, provenance authority, `M0–M3` human specialist attestation, execution permission, or commercial rights discharge.

---

## 2. Reading & Implementation Conventions

- Offsets are decimal, zero-based byte positions; ranges use half-open `[start, end)`. Integers are unsigned unless stated; `f32`/`f64` are IEEE 754 binary32/binary64. Binary wire fields are little-endian. Counts, products, additions, alignments, and host-width conversions require checked arithmetic before slicing or allocation.
- `MUST` / `MUST NOT` express normative conformance requirements. Each specification explicitly distinguishes **Implemented** vs. **Proposed** behavior, writer obligations, reader checks, and tracked code debt.
- **No-ASCII Human Text Policy:** All human-readable labels, multilingual terms, and RDF IRIs use **UTF-8** (or lossless UTF-16 at platform boundaries) encoded in `Q42LEX` or CBOR-LD; fixed 4/8-byte binary header tags are numeric format discriminants.
- **CRC-32C:** Reflected Castagnoli polynomial `0x82f63b78`, initial `0xffffffff`, final complement (check value for `123456789`: `0xe3069283`). Exact byte coverage varies per format — consult each format's table. CRCs detect accidental corruption only; adversarial assurance requires authenticated outer commitments and post-quantum signatures (`WCTS-0030`).

---

## 3. Full BLAKE3 Chunk Integrity & Common 128-Byte Field Envelope

1. **Repaired `.m64`/`.e64` Codec `3` & `.emf` v2/v3 Trailers:** Replaced historical defective 12/16-byte prefix checks with a 64-byte trailer (`[32 B full BLAKE3 of exact record bytes | 32 B zero padding]`), excluded from record counts and iteration. Default readers reject defective legacy prefix encodings; explicit `parse_legacy_with_limits` APIs serve migration only and never act as fallback after a digest failure.
2. **Unified 128-Byte Common Envelope (`Q42EMF64` v4 & `.qac` v1):** `q42/field_envelope` commits the whole header/directory/metadata index under `BLAKE3("QUALIA-FIELD-INDEX-v1\0" || ...)` plus a full 32-byte BLAKE3 digest per chunk row and 128-byte CRC-32C headers/rows.
3. **Scope Boundary:** These BLAKE3 rules do not alter `.10d` CRC-32C, `.p64` CRC-32C, or `QBDL` v1's SHA-256 entry hashes.

---

## 4. QDNF Streaming Boundary & Reference Proposals

The advisory brief and [supplied proposal](references/qbdl-streaming-advisor-proposal-2026-11-12.md) (SHA-256 `39b472f2d62630155693cea6b57ca9ee504962c5508147b8938fef47c5686561`) remain archival design inputs and do not amend container wire bytes:

| Proposal Topic | Current `0.0.41.7` Standard Boundary |
|---|---|
| `.10d` section-table stride | Implemented descriptor size is **24 bytes** (`WCTS-0014`), not 32 |
| `QBDL` alignment flags & reserved bytes | Current flags are `0` (64 B) or `0x0001` (4096 B, now admitted by bounded reader); bytes `40..64` stay zero |
| `.p64` default 16 KiB pages | Confirmed; check actual `entry_base + inner_offset` when embedded in 64/4096-aligned `QBDL` |
| `ETLIMD1` & `ETLMOE2` | Confirmed: `736 B` `ETLIMD1` and `784 B` `ETLMOE2` via `ETLMDTA` locator in header bytes `44..64` |
| `QASD`, SHA-384 trees, segment AEAD, `QBD2` | Proposed network profiles (`WCTS-0055`), not current container wire bytes |

---

## 5. Conformance & Maintenance

Consult [`file-format-conformance.md`](file-format-conformance.md) (`WCTS-0011`) for verified test counts, migration rules, resolved defects, and open code debt.

---

## 6. `0.0.41.7` Format Additions (`29 December 2026`)

- **`QMSH v2` (`.10d` meshlet arena):** Bit-level delta-encoded + Zstd-compressed meshlet streaming arena with WGSL compute unpack.
- **`MAT6` (`.10d` material contract):** 6-layer spectral/thermal material extension over `MAT5`.
- **`HMC1` Merkle Range & `VibeCrestMetaBlock` (`.hmc` v1.1):** Merkle-authenticated HTTP 206 Range failover + tamper rejection and stream `0x20`/`0x21` `CREST_BRANCH_MATTED_RELIEF` (`Anchor128`).
- **`.p64` v5.0 Specialist Runtime:** Multi-host `HostResidencySlot` (64 B), `MatryoshkaPrefetchPlan` (32 B), O-LoRA + vocab-pruned Matryoshka slices, and pinned `ML-DSA-65` energy/effort attestations.
- **UTF-8 / UTF-16 Geospatial Raster Codecs:** Pure-Rust TIFF, BigTIFF, Cloud-Optimized GeoTIFF (`OGC 19-008r4`), and JPEG2000/GeoJP2/GMLJP2 supporting `TiffFieldType::Utf8Text = 2`, UTF-16LE/BE BOM, `GEO_TEXT_PARAMS`, and `GeoKeyValue::Text` (No-ASCII internationalization policy).
- **`QL42` Anchor / `QdnfCarriageMicroTick` / `HDC1` / `HDCW`:** Canonical 83 B `QL42` anchor, 128 B `QdnfCarriageMicroTick`, 64 B Zero-PHI `HDC1` Bio-PoUW header, and dual-2027 CARF/DCRR `HDCW`.
