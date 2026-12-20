# Qualia Application Package (`.qap`) & Evidentiary Cold-Storage Archive (`.qar`) Container Standard

- **Spec ID:** `WCTS-0021`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:**
  - **Implemented:** `qap-compiler@main` (`crates/qap-format-core/src/{lib.rs,qecp.rs,qecp_envelope.rs,version_pinning_and_api_surface.rs}`, `crates/qap-compiler-engine/src/lib.rs`, `crates/qapc-cli`), `qualiaDB@0.0.41.6` (`crates/qualia-app-contract/src/qap_package.rs`, `crates/qualia-core-db/src/crypto/network/slh_dsa/archival.rs`).
  - **Proposed / Transitional:** Full deterministic binary CBOR-LD map encoding inside `manifest/qap_manifest.cborld` and TOC index blocks (current `qap-format-core` prefixes canonical UTF-8 JSON bytes with the W3C CBOR-LD self-describing tag `0xD9 0x05 0x01`, while `QecpSignatureEnvelope::to_cbor_ld_bytes` prefixes binary `QECP` wire bytes with `0xD9 0x05 0x01`); automated `SLH-DSA` (`WCTS-0030`) secondary archival root co-signing on `.qar` cold vaults (`QAR_COLD_STORAGE_256S`); native `.vibe` entrypoints replacing historical `index.html#*` placeholders in `qualia-app-contract::canonical_core_qaps()`.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qap:`, `qar:`, `qfmt:`, `qprod:`, `vibe:`, bridged to legacy `https://ns.webcivics.net/*` via RDFS / `skos:closeMatch` — never `owl:sameAs`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / PC-PAYDOWN-1.0 *(Attribution-NonCommercial-NoDerivatives 4.0 International, protecting moral and material interests of the author under UDHR Art. 27(2) and ICESCR Art. 15(1)(c), aligned with finite-recoupment commercial licensing free for natural persons).*

---

## 1. Scope & Architectural Purpose

This specification defines two sibling 64-byte page-aligned, zero-copy `mmap`-ready binary container formats for the QualiaDB / Webizen native ecosystem:

1. **`.qap` (`QAP\0` v1) — Qualia Application Package Container:** The canonical distribution, verification, Sanctuary quarantine staging, and live VibeScript execution package for native desktop, mobile, subsystem, IoT, and Webizen host applications (e.g., `poet.qap`, `wellfair.qap`, `cooperative-projects.qap`).
2. **`.qar` (`QAR\0` v1) — Fundamental Evidentiary & Bitemporal Cold-Storage Archive Container:** A tamper-evident, byte-preserving cold-storage archive that offloads superseded package and document versions from the 42 MiB Prolog Sentinel hot runtime while retaining a 48-byte `NQuin48` lineage stub, 4 bitemporal/filesystem timestamps, an unbroken cumulative SHA-256 chain-of-custody hash, and per-entry hybrid post-quantum `QECP` custody signatures aligned with Australian *Evidence Act* digital evidence informatics (ss 48, 69, 146, 147, 161).

Both containers share a cache-line-aligned 64-byte header, 64-byte entry alignment (`QAP_ENTRY_ALIGN = 64`), whole-body CRC-32C integrity, per-entry FIPS 180-4 SHA-256 digests, and fail-closed hybrid post-quantum `QECP` (`Ed25519 + ML-DSA-87` / `ML-DSA-65`) cryptographic authentication.

Normative keywords (`MUST`, `MUST NOT`, `SHOULD`, `MAY`) follow RFC 2119 / RFC 8174.

---

## 2. Common Wire Primitives & Encoding Policy

### 2.1 Endianness, Alignment & No-ASCII Policy

- All multi-byte integer fields in `.qap` and `.qar` binary headers and wire envelopes are **little-endian**.
- Every entry parcel and the trailing Table of Contents (TOC) index block **MUST** begin on an exact multiple of `QAP_ENTRY_ALIGN = 64` bytes from byte offset `0`. Zero-byte padding (`0x00`) **MUST** fill all inter-entry gaps and the final container tail so `total_length % 64 == 0`.
- **No-ASCII Policy (UTF-8 / UTF-16 + CBOR-LD):** Human-readable manifests (`qap.q42.yaml`) and VibeScript sources (`*.vibe`) **MUST** be valid UTF-8 (or UTF-16 where an external text bridge declares a BOM); binary index and descriptor sections **MUST** carry the W3C CBOR-LD self-describing tag `CBOR_LD_TAG = [0xD9, 0x05, 0x01]`.

### 2.2 Integrity & Topological Hash Primitives

| Primitive | Specification | Implementation Reference |
| :--- | :--- | :--- |
| **Entry Digest** | FIPS 180-4 SHA-256 (`32` bytes, lowercase 64-char hex in JSON TOC) | `qap_format_core::compute_entry_digest32` |
| **Container CRC** | Castagnoli CRC-32C (polynomial `0x82F6_3B78`, initial `0xFFFF_FFFF`, final bitwise NOT) over `raw[64..total_length]` | `qap_format_core::compute_crc32c` |
| **Sentinel Slot Hash** | 64-bit FNV-1a (`offset = 0xcbf2_9ce4_8422_2325`, `prime = 0x0100_0000_01b3`) finalized with `h ^ (h >> 31)` | `qap_format_core::q_hash_u64` |
| **48-Byte `NQuin48` Receipt** | `#[repr(C)]` 6 × `u64` (`subject`, `predicate`, `object`, `graph_context`, `temporal_epoch`, `parity_and_flags`) | `qap_format_core::NQuin48` |

`NQuin48::parity_and_flags` is computed as:

```text
parity_and_flags = (subject
    ^ rol64(predicate, 13)
    ^ rol64(object, 27)
    ^ rol64(graph_context, 41)
    ^ rol64(temporal_epoch, 53))
    | 0x4200_0000_0000_0000
```

> **Cross-Spec Alignment Note (`WCTS-0012` / `WCTS-0041`):** `qap-format-core::NQuin48` uses rotated 5-field parity with the `0x42` sentinel tag for standalone compiler receipts, whereas `qualia-core-db::NQuin` and `etalon-nquin::NQuinWire` use straight 5-field XOR parity (`s ^ p ^ o ^ c ^ m`). Bridges ingesting compiler receipts into `SlgArena` **MUST** re-compute `NQuin::calculate_parity` upon import into `.q42` volumes.

---

## 3. `.qap` (`QAP\0` v1) Container Binary Format

### 3.1 Fixed 64-Byte Header (`QAP_HEADER_LEN = 64`)

| Offset | Size | Type | Field | Normative Contract |
| ---: | ---: | :--- | :--- | :--- |
| `0` | `4` | `[u8; 4]` | `magic` | Exact ASCII+NUL bytes `QAP\0` (`0x51 0x41 0x50 0x00`). |
| `4` | `2` | `u16` | `version` | Container format version (`QAP_VERSION = 1`). Readers **MUST** reject unknown versions fail-closed. |
| `6` | `2` | `u16` | `flags` | Bitmask of container capabilities (Section 3.2). |
| `8` | `4` | `u32` | `entry_count` | Exact number of `QapTocEntry` records in the TOC index. |
| `12` | `8` | `u64` | `index_offset` | Absolute byte offset of the TOC index block (`index_offset % 64 == 0`). |
| `20` | `8` | `u64` | `index_length` | Exact byte length of the TOC index block (`>= 3`). |
| `28` | `8` | `u64` | `total_length` | Exact total container byte length (`total_length == file_len`, `total_length % 64 == 0`). |
| `36` | `4` | `u32` | `crc32c` | CRC-32C computed over `raw[64..total_length]` (all entry parcels, alignment padding, and TOC index). |
| `40` | `24` | `[u8; 24]` | `first_manifest_digest_prefix` | Leading 24 bytes of the SHA-256 digest of TOC entry `0` (conventionally `manifest/qap.q42.yaml`). |

### 3.2 Header Feature Flags

| Bit | Constant | Mask | Meaning |
| ---: | :--- | :--- | :--- |
| `0` | `QAP_FLAG_SIGNED_QECP` | `0x0001` | Container carries a verified detached QECP signature in `signatures/qecp.sig`. If set, readers **MUST** verify the signature fail-closed during `parse()`. |
| `1` | `QAP_FLAG_CBOR_LD_MANIFEST` | `0x0002` | Container embeds `manifest/qap_manifest.cborld` prefixed with `0xD9 0x05 0x01`. |
| `2` | `QAP_FLAG_LIVE_VIBE_OVERLAY_READY` | `0x0004` | Container embeds live UTF-8 `.vibe` scripts supporting zero-Rust-recompile hot-reload overlays. |
| `3` | `QAP_FLAG_L0_L6_HIERARCHY_DECLARED` | `0x0008` | Manifest declares all 7 Multi-Scale Computational Layers (`L0`–`L6`, including `L6QuantumPhysics`). |
| `4..15` | *Reserved* | `0xFFF0` | **MUST** be zero in v1 writers. |

### 3.3 Section Classification (`QapEntrySectionKind`)

Every entry stored in a `.qap` container is tagged with a canonical section kind and 1-byte wire tag bound into the QECP signing parcel:

| Wire Tag | `QapEntrySectionKind` | Canonical Path Convention | Role |
| ---: | :--- | :--- | :--- |
| `1` | `YamlLdQ42Manifest` | `manifest/qap.q42.yaml` | Human-readable `yaml-ld-q42/v2` package descriptor. |
| `2` | `CborLdBinaryManifest` | `manifest/qap_manifest.cborld` | Compiled descriptor prefixed with W3C CBOR-LD tag `0xD9 0x05 0x01`. |
| `3` | `VibeScriptModule` | `vibe/*.vibe`, `*.pcon.vibe`, `*.pman.vibe` | Live hot-reloadable VibeScript modules (`crates/vibe` compatible). |
| `4` | `Q42OntologyVault` | `ontologies/<qap_id>.q42`, `*.n3` | Sealed 48-byte `NQuin48` ontology/rule vault (`Q42\0` header + quads). |
| `5` | `Holographic10dV2Asset` | `assets/*.10d` | Sealed Holographic 10D v2 (`HOLO` `0x0306`, `WCTS-0014`) assets. |
| `6` | `AetherCompiledModule` | `bin/*` | Optional compiled native Aether or WASM module descriptor. |
| `7` | `QecpDetachedSignature` | `signatures/qecp.sig` | Hybrid post-quantum `QecpSignatureEnvelope` (Section 5). |
| `8` | `EvidentiaryProvenanceLog` | `evidence/build_provenance.json` | *Evidence Act* ss 48/146/147 build provenance and 4-timestamp envelope. |
| `9` | `EnvironmentCompatibilityMatrix` | `manifest/compatibility_matrix.json` | Pinned component versions, minor/patch ranges, and capability API surface contracts (Section 6). |

### 3.4 Table of Contents (`QapTocEntry`) & Zero-Copy Parsing Rules

The TOC block at `[index_offset .. index_offset + index_length)` **MUST** begin with `CBOR_LD_TAG` (`[0xD9, 0x05, 0x01]`) followed by the serialized array of `QapTocEntry` objects:

```json
{
  "path": "manifest/qap.q42.yaml",
  "section_kind": "YamlLdQ42Manifest",
  "offset": 64,
  "length": 412,
  "digest_hex": "<64 lowercase hex chars of SHA-256>"
}
```

**Implemented Reader Verification Sequence (`QapContainerReader::parse`):**
1. Reject if `raw.len() < 64`, `magic != QAP\0`, `version != 1`, or `total_length != raw.len()`.
2. Compute CRC-32C over `raw[64..]` and reject on mismatch.
3. Validate `index_offset + index_length <= raw.len()`, `index_length >= 3`, leading `CBOR_LD_TAG`, and `entries.len() == entry_count`.
4. For every entry, verify `entry.offset % 64 == 0`, `entry.offset + entry.length <= index_offset` (no overlap with TOC), and `sha256(raw[offset..offset+length]) == entry.digest_hex`.
5. If `(flags & QAP_FLAG_SIGNED_QECP) != 0`, invoke fail-closed QECP verification over all non-signature entries (Section 5). An unsigned container asserting `QAP_FLAG_SIGNED_QECP` **MUST** fail closed.

Zero-copy slice access (`entry_slice(path)`) returns a direct `&'a [u8]` slice into the backing `mmap` buffer without copying parcel bytes.

---

## 4. `yaml-ld-q42` v2 Descriptor, `L0–L6` Hierarchy & VibeScript `E300` Gate

### 4.1 Mandatory `qap.q42.yaml` Invariants (`QapYamlLdQ42Descriptor`)

Every `.qap` package **MUST** contain `manifest/qap.q42.yaml` and `manifest/qap_manifest.cborld` validating against:

1. **Schema Format:** `schema_format` **MUST** contain `yaml-ld-q42` (canonical value: `yaml-ld-q42/v2`, aligned with `WCTS-0013`).
2. **7-Layer Multi-Scale Computational Hierarchy (`MultiScaleLayer`):** Every descriptor **MUST** declare the 7-layer hierarchy and **MUST** include `L6QuantumPhysics`:
   - `L0Continuum`
   - `L1RigidArticulatedPgaXpbd`
   - `L2SoftBodyFluid`
   - `L3MolecularChemical`
   - `L4CellularBiological`
   - `L5EcologicalGeomorphic`
   - `L6QuantumPhysics` *(quantum dynamics, quantum physics, and quantum chemistry)*
3. **Prolog Sentinel Arena Cap:** `prolog_sentinel_arena_limit_mib` **MUST** be `<= 42` MiB.
4. **Non-Empty Entrypoint:** `entrypoint_vibe` **MUST** be non-empty (default `vibe/main.vibe`).
5. **Sanctuary Staging URI:** `sanctuary_staging_uri` defaults to `sanctuary://qap/staging/collected`.
6. **Human-Rights & Values Anchors:** Descriptors carry canonical anchors `urn:udhr:article:27:2`, `urn:icescr:article:15:1:c`, and `urn:qualia:license:PermissiveCommons-1.0`.
7. **Target Profiles:** Default target lists include `aether-native-desktop`, `aether-native-mobile`, `webizen-host-qap`, `wasm-portal`, plus all six Debian-native Webizen profiles (`webizen-native-host-debian`, `webizen-native-desktop-debian`, `webizen-native-subsystem-debian`, `webizen-native-mobile-debian`, `webizen-native-iot-headless-debian`, `webizen-native-iot-display-debian`).

### 4.2 VibeScript `E300` Capability-Gate & Live Zero-Compile Overlays

During workspace compilation (`compile_workspace_to_qap_with_keypair`) and live hot-reload (`apply_live_vibe_overlay_and_eval`), every executable `.vibe` module (excluding declarative `.pcon.vibe` / `.pman.vibe` descriptors) **MUST** pass `parse_and_validate_vibe_program`:

- Balanced brace structure and at least one `fn` or `effect fn` entrypoint.
- **Diagnostic `E300` (Fail-Closed Capability Gate):** Any function body containing `capability.invoke("Domain.op", ...)` **MUST**:
  1. Be declared as `effect fn` (never pure `fn`),
  2. Declare `capability("capability.invoke")` inside the module's `requires [ ... ];` header, and
  3. Explicitly declare `capability("Domain.op")` inside `requires [ ... ];`.
- **Live Hot-Reload Overlays:** Once activated, an updated `.vibe` source can be syntax/E300-validated and bound into `CompiledQapPackage::live_vibe_overlays` without Rust recompilation or container re-linking.

---

## 5. Hybrid Post-Quantum `QECP` Detached Signature Envelope

### 5.1 Supported Suites & Canonical Lengths (`qap-format-core/src/qecp.rs`)

| Wire Tag | Suite Enum | Canonical String | Ed25519 PK / Sig | ML-DSA PK / Sig | Policy Role |
| :--- | :--- | :--- | ---: | ---: | :--- |
| `0x01` | `QecpAlgorithm::Ed25519MlDsa87` *(default)* | `Ed25519+ML-DSA-87` | `32` B / `64` B | `2,592` B / `4,627` B | CNSA 2.0 NIST Level-5 hybrid baseline |
| `0x02` | `QecpAlgorithm::Ed25519MlDsa65` | `Ed25519+ML-DSA-65` | `32` B / `64` B | `1,952` B / `3,309` B | NIST Level-3 crypto-agility profile |

- **Public Key Wire Format (`QPK1`):** `b"QPK1"` (`4` B) || `alg_tag` (`1` B) || `ed25519_pk` (`32` B) || `mldsa_pk` (`2,592` or `1,952` B). Fingerprint: `SHA-256("QECP-PK-FP-V1" || alg_tag || ed25519_pk || mldsa_pk)`.
- **Weak Key Rejection:** Verifiers **MUST** reject small-order/weak Ed25519 public keys (`VerifyingKey::is_weak()`) and malformed ML-DSA keys fail-closed.

### 5.2 Canonical `.qap` Signing Parcel & Dual Verification

1. **Signing Parcel (`compute_qap_signing_payload`):** Requires at least one manifest entry (`YamlLdQ42Manifest` or `CborLdBinaryManifest`) and encodes all non-signature entries in TOC order:
   ```text
   b"QAP-SIGNING-PAYLOAD-V1\0"
   || u16_le(QAP_VERSION)
   || u16_le(flags)
   || u32_le(non_sig_entry_count)
   || repeat( u32_le(path.len()) || path_utf8 || u8(section_kind_wire_tag) || u64_le(parcel.len()) || sha256(parcel) )
   ```
2. **QECP Transcript (`build_qecp_transcript`):**
   ```text
   b"QECP-TRANSCRIPT-V1\0"
   || u8(alg.wire_tag())
   || u32_le(domain_label.len()) || domain_label_utf8
   || u32_le(signer_did.len())   || signer_did_utf8
   || sha256(signing_parcel)
   ```
   Domain labels are `QAP_SIGNING_DOMAIN = "QAP-CONTAINER-V1"` for `.qap` containers and `QAR_CUSTODY_SIGNING_DOMAIN = "QAR-CUSTODY-V1"` for `.qar` custody entries. ML-DSA signing passes FIPS 204 context `QECP_CONTEXT = b"QECP-V1"`.
3. **Detached Signature Wire Envelope (`QecpSignatureEnvelope` inside `signatures/qecp.sig`):**
   Prefixed with `CBOR_LD_TAG` (`0xD9 0x05 0x01`) followed by binary `QECP` wire framing:
   `b"QECP"` (`4` B) || `u16_le(version = 1)` || `u8(alg_tag)` || `u16_le(did_len)` || `signer_did_utf8` || `signed_digest_sha256` (`32` B) || `ed25519_pk` (`32` B) || `mldsa_pk` || `ed25519_sig` (`64` B) || `mldsa_sig`.
4. **Fail-Closed Dual Verification:** Verifiers **MUST** validate constant-time SHA-256 digest match, `ed25519_dalek::VerifyingKey::verify_strict`, AND FIPS 204 `ml_dsa_{87,65}::PublicKey::verify` with `QECP_CONTEXT`. A single-bit flip in either signature half **MUST** reject the entire container. When `verify_qecp_with_trusted_key` is called, embedded public keys **MUST** match the pinned `QecpPublicKey` exactly.

---

## 6. Version Pinning, Minor-Update Tolerance & API Surface Contracts

Every `.qap` embeds `manifest/compatibility_matrix.json` (`QapEnvironmentCompatibilityMatrix`, `qap-format-core/src/version_pinning_and_api_surface.rs`) to guarantee deterministic diagnostics across host updates:

1. **4-Segment Ecosystem Versions (`EcosystemVersion`):** `major.minor.patch.build` (e.g., `0.0.41`, `0.0.41.20`).
2. **Component Version Pins (`ComponentVersionPin`):** Default pins cover `qualiadb-core` (`NQuin48-Q42-v2`), `vibescript-engine` (`VibeScript-0.1-0.2-Compatible-ABI`), `etalon-gpu` (`HOLO-0x0306-10D-v2`), `aether-ui` (`Aether-RSX-Native-B1a`), and `webizen-synth-morphisms`. Each pin declares `pinned_designed_version`, inclusive `[min_compatible_version ..= max_compatible_version]`, `abi_or_wire_epoch`, and migration guidance.
3. **Capability API Surface Contracts (`CapabilitySurfaceContract`):** For each required `capability.invoke` target, records `owning_component_id`, `introduced_in_version`, `expected_input_fields`, `expected_output_fields`, and a deterministic surface digest:
   `SHA-256("QAP_CAP_SURFACE_V1|id=<id>|in=<csv>|out=<csv>")`.
4. **Four-State Evaluation Verdict (`CompatibilityStatus`):**
   - `ExactPinnedMatch` — compiles and activates (`can_compile_and_run == true`).
   - `CompatibleMinorOrPatchDrift` — host version lies within `[min..=max]`, ABI epoch matches, and all capability input/output fields are satisfied (`can_compile_and_run == true`).
   - `IncompatibleVersionOrAbiEpoch` — host component missing, ABI epoch changed, or version outside `[min..=max]` (fail-closed).
   - `IncompatibleApiSurfaceChange` — required capability removed or input/output fields missing on target host profile (fail-closed, e.g., rejecting `WgslForge.generate` or `IoTSignage.present_verified_hmc` on `DebianNativeIotHeadless`).
5. **Debian 12 (`bookworm`, `glibc <= 2.36`) Profile Guards:**
   - `DebianNativeSubsystem` requires `SubsystemGuard.verify_ext4_sanctuary_isolation` (Sanctuary Keep vaults **MUST** reside on native Linux `ext4` virtual disks, never on WSL `/mnt/c`, `9p`, `drvfs`, or `virtiofs` host mounts).
   - `DebianNativeIotHeadless` and `DebianNativeIotDisplay` require local steward pairing (`IoTInstrument.pair_with_steward_host`); instruments are governed instruments of a natural person, never independent legal peers.

### 6.1 Multi-Repo Host Lifecycle Contract (`qualia-app-contract/src/qap_package.rs`)

At the host OS-shell layer, `QapPackageSpec` binds each `.qap` to a `QapDistributionMode` (`BundledCore`, `SeparateRepoDownloadable`, `LocalDevTree`), upstream `QapRepoSource` (`repo_url`, `did_git`, `release_channel`, `signer_identifier_did`), `required_ontologies`, and explicit `QapSharedServiceDep` dependencies (`Scheduler`, `Networking`, `PermissiveCommons`, `CommunicationsBus`, `IdentifiersAndConsequence`).

---

## 7. Sanctuary Staging Quarantine Invariant (`collect != activate`)

Downloading, compiling, syncing, or storing a `.qap` package **MUST NEVER** implicitly activate its code or grant ambient capabilities:

1. **Staging Quarantine:** Newly compiled or received `.qap` packages enter state `QapStagingState::CollectedUnactivated` inside `QAP_COLLECTED_STAGING_URI = "sanctuary://qap/staging/collected"`. While in `CollectedUnactivated`, `evaluate_vibe_module` **MUST** fail closed.
2. **Explicit Natural-Person Activation:** Transition to `QapStagingState::ActivatedInSentinel` occurs exclusively via `activate_by_natural_person(principal_did)` (or `activate_by_natural_person_with_trusted_key`), which **MUST**:
   - Reject empty `principal_did`;
   - Re-parse the `.qap` container, verify CRC-32C, verify `QAP_FLAG_SIGNED_QECP` and the detached QECP signature (and pinned key when supplied), confirm both `manifest/qap.q42.yaml` and `manifest/qap_manifest.cborld` exist, and verify the whole-package SHA-256 matches `package_digest_hex`;
   - Mint a parity-valid 48-byte `NQuin48` activation receipt (`qap:activatedByNaturalPerson`);
   - Only then evaluate the entrypoint `.vibe` module (`on_qap_activate`).

---

## 8. `.qar` (`QAR\0` v1) Evidentiary & Bitemporal Cold-Storage Archive

### 8.1 Fixed 64-Byte Header (`QAR_MAGIC = b"QAR\0"`, `QAR_VERSION = 1`)

`.qar` mirrors `.qap`'s 64-byte cache-line-aligned header and 64-byte entry alignment (`QAP_ENTRY_ALIGN = 64`), with cold-storage semantics:

| Offset | Size | Type | Field | Normative Contract |
| ---: | ---: | :--- | :--- | :--- |
| `0` | `4` | `[u8; 4]` | `magic` | Exact bytes `QAR\0` (`0x51 0x41 0x52 0x00`). |
| `4` | `2` | `u16` | `version` | `QAR_VERSION = 1`. |
| `6` | `2` | `u16` | `flags` | `QAP_FLAG_SIGNED_QECP` (`0x0001`). |
| `8` | `4` | `u32` | `entry_count` | Number of archived `QarVersionEntry` items. |
| `12` | `8` | `u64` | `index_offset` | 64-byte-aligned offset of CBOR-LD-tagged `Vec<QarVersionEntry>` TOC. |
| `20` | `8` | `u64` | `index_length` | Byte length of TOC (`>= 3`, starts with `0xD9 0x05 0x01`). |
| `28` | `8` | `u64` | `total_length` | Exact container byte length (`total_length % 64 == 0`). |
| `36` | `4` | `u32` | `crc32c` | CRC-32C over `raw[64..total_length]`. |
| `40` | `24` | `[u8; 24]` | `head_chain_digest_prefix` | First 24 bytes of `SHA-256(last_cumulative_custody_chain_hash_hex)` (or `SHA-256("GENESIS")` if empty). |

### 8.2 Four-Axis Evidentiary Timestamps & Chronology Invariants

Every archived version carries `PreservedEvidentiaryTimestamps` (all non-zero UNIX epoch seconds) aligned to Australian *Evidence Act* digital evidence provisions (ss 48, 69, 146, 147, 161):

1. `original_created_at_unix` — source artifact creation timestamp.
2. `original_modified_at_unix` — source artifact modification timestamp (**MUST** satisfy `original_modified_at_unix >= original_created_at_unix`).
3. `sanctuary_ingested_at_unix` — timestamp when the artifact entered Sanctuary custody.
4. `archived_superseded_at_unix` — timestamp when superseded bytes were archived to cold storage (**MUST** satisfy `archived_superseded_at_unix >= sanctuary_ingested_at_unix`).

### 8.3 Cumulative Chain-of-Custody Hash & Per-Entry QECP Custody Signatures

Each `QarVersionEntry` computes a cumulative SHA-256 chain hash linking it to its predecessor (`"GENESIS"` for entry `0`):

```text
chain_hash_hex = hex(SHA-256(
    "QAR_CHAIN_V1|prev={prev_or_GENESIS}|uri={logical_artifact_uri}|seq={version_sequence}"
    "|digest={parcel_digest_hex}|c={created}|m={modified}|i={ingested}|a={archived}"
    "|custodian={custodian_natural_person_did}"
))
```

Each entry **MUST** store:
- `custodian_qecp_public_key_hex` (`QPK1` hex-encoded hybrid public key),
- `qecp_custody_signature_hex` (`QecpSignatureEnvelope` signed over `chain_hash_hex.as_bytes()` under domain `QAR-CUSTODY-V1` with `signer_did == custodian_natural_person_did`),
- `statutory_preservation_basis` (e.g., `"Evidence Act ss 48, 69, 146, 147, 161"`), and optional `governing_agreement_id`.

### 8.4 Hot-Runtime Pruning & Evidentiary Recall (`QarRecalledVersionCertificate`)

- When a superseded version is archived into `sanctuary://archive/cold-storage/<container_id>.qar`, `QarContainerWriter::archive_superseded_version_and_prune_runtime` frees the superseded parcel bytes from the 42 MiB Prolog Sentinel hot arena while retaining a `RuntimeArchivedLineageStub` backed by a parity-valid 48-byte `NQuin48` tombstone (`qar:archivedSupersededVersionToColdVault`).
- `QarContainerReader::parse` validates the header, CRC-32C, 64-byte alignment, timestamp chronology, every entry's SHA-256 parcel digest, the unbroken cumulative chain-of-custody hash across all entries, and every entry's hybrid QECP signature fail-closed.
- `recall_version_with_trusted_key` re-verifies parcel digest, chronology, and QECP signature (optionally against a pinned custodian key) before returning a `QarRecalledVersionCertificate`.
- **Proposed Archival Co-Seal (`WCTS-0030`):** Multi-decade `.qar` cold vaults **SHOULD** additionally attach a FIPS 205 `SLH-DSA` archival root seal (`ArchivalRootProfile::QAR_COLD_STORAGE_256S`, context `qualia:qar:cold-storage:v1`) via `qualia_core_db::crypto::network::slh_dsa::archival`.

---

## 9. Conformance Requirements

A conformant `.qap` / `.qar` implementation **MUST** pass:
1. 64-byte header and 64-byte parcel/TOC alignment validation; rejection of unaligned offsets or overlapping ranges.
2. Whole-body CRC-32C and per-entry FIPS 180-4 SHA-256 verification.
3. Fail-closed QECP (`Ed25519 + ML-DSA-87`/`65`) dual verification rejecting 1-bit flips in either signature half, weak small-order Ed25519 keys, domain mismatches, and unsigned containers claiming `QAP_FLAG_SIGNED_QECP`.
4. `qap.q42.yaml` validation requiring `L6QuantumPhysics` and `prolog_sentinel_arena_limit_mib <= 42`, plus VibeScript `E300` capability checking.
5. `collect != activate` quarantine rejection for unactivated `.qap` packages in `sanctuary://qap/staging/collected`.
6. `.qar` 4-timestamp chronology enforcement, unbroken cumulative chain-of-custody verification, per-entry QECP custody verification, and 48-byte `NQuin48` tombstone parity checks.
