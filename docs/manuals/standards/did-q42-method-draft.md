# `did:q42` Canonical Anchor & Q42 Resource Coordinate Specification

- **Spec ID:** `WCTS-0004`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** Zero-heap 64-bit Q42 Resource Coordinate (`QRC`) parser `parse_did_q42` / `parse_did_q42_or_ptr` in `crates/qualia-core-db/src/identity/identifier.rs` (60-bit FNV-1a + `MSB = 1`), N-Triples compilation in `query/mini_parser.rs`, display formatting `did:q42:ptr/{hex}` in `query/resolver.rs`, bytecode dispatch in `governance/webizen_bytecode.rs`, and `.hmc` `chronicle_did` (`did:q42:...`) metadata anchor in `bundle/cbor_ld_manifest.rs`.
  - **Proposed:** Normative multibase/multihash verification on the external content-addressed URI anchor profile (`did:q42:<multihash>`) and cold-path resolution metadata binding to `.q42` v4 / `QBDL` Chronicle manifests.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/formats#` (`qfmt:`), `https://ns.civics.au/qualiadb/hmc-index#` (`qhmc:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Normative Role Lock (Ambiguity Resolved)

This specification resolves the historical role ambiguity around `did:q42:`:

1. **`did:q42:` is STRICTLY a non-person content/entity/Chronicle anchor and topological resource coordinate.** It anchors public or vault-resident:
   - ontological records inside `.q42` v4 NQuin volumes;
   - `qdb:CharacterizedForm` (`STEM-E`) and `qdb:EngineeredTwin` definitions;
   - `qdb:CharacterizedPlace` (`STEP`) domains and `qdb:CausalTemporalWeave` (`CTH`) graphs;
   - `qinst:SemanticInstrument` releases; and
   - `.hmc` (`QBDL` v1) **Chronicle** bundles (`chronicle_did`).
2. **`did:q42:` MUST NEVER be used as a natural-person human DID, login key, or network controller identity.**
   - Human relationships, peer custody, controller documents, and QDNF Who-Plane authentication belong exclusively to **`did:qi:`** (`WCTS-0003`) operating as a revocable `qdb:IdentifierInstrument` inside a **`qdb:EnumeratedIdentityState` (`EIS`)** (`WCTS-0001`).
   - Domain-decoupled semantic vocabulary concepts, versioned ontologies, and bilateral agreements belong to **`did:webizen:`** (`WCTS-0005`).
   - `did:qi` parsers (`crates/qualia-core-db/src/identity/did_qi.rs`) fail closed with `DidQiError::RejectedPrefix` if a `did:q42:` string is presented where a `did:qi:` controller is required.

### Three-Layer Identifier Separation

| Identifier | Layer / Plane | Canonical Role | Cryptographic Authority |
| :--- | :--- | :--- | :--- |
| **`did:qi:`** (`WCTS-0003`) | Network & Fiduciary Instrument (`Plane::Instrument`) | Pairwise/contextual controller DID inside an `EIS`; `QECP` (`Ed25519 + ML-DSA-87`) CRUD | Full SHA-256 genesis digest + `QecpProof87` |
| **`did:webizen:`** (`WCTS-0005`) | Semantic Concept & Ontology Package | Concepts, versioned ontologies (`@semver`), agreements, social Web of Data principals | Signed by authoring `did:qi:` via `QECP-87` / COSE-PQ |
| **`did:q42:`** (this spec) | Entity/Chronicle Anchor & Engine QRC (`Plane::Handle`) | Non-person content-addressed anchor (`did:q42:<multihash>`) + 60-bit FNV-1a MSB=1 hot-path QRC | Content digest verified at cold boundary; 60-bit QRC is a local index only |

---

## 2. Reconciling the Two Profiles of `did:q42:`

To bridge live `0.0.41.6` hot-path execution (`identifier.rs`) with v1.9 content-addressed Chronicle & ontology anchors (`V1.9-V1.3-RECONCILIATION-BRIDGE.md` §2.2), `did:q42:` defines two explicitly separated representations:

### 2.1 Profile A — Content-Addressed URI Anchor (`did:q42:<multihash>`) *(External / Cold Boundary)*

Used in `.hmc` (`QBDL` v1) `qhmc:OntologicalIndex` (`chronicle_did`), `yaml-ld-q42` v2.1 manifests, `.q42` v4 volume headers, and SHACL/RDF graphs to persistently name non-person entities and Chronicles:

```abnf
did-q42-anchor   = "did:q42:" multibase-mh
multibase-mh     = "z" 32*64BASE58BTC   ; multibase base58btc of BLAKE3-256 or SHA-256 multihash
```

- **Status:** **Proposed** for strict multihash grammar validation at ingestion; already used as canonical `chronicle_did` / entity URI strings in `qhmc:OntologicalIndex` (`WCTS-0020`).
- **Verification rule:** Cryptographic integrity and content equality MUST be verified against the full 256-bit (or 384-bit) digest in the `.q42` / `QBDL` manifest or `QECP-87` signature — never by comparing folded 60-bit QRC pointers.

### 2.2 Profile B — Zero-Heap Q42 Resource Coordinate (`QRC`) *(Internal / Hot Path — Implemented)*

Implemented in `crates/qualia-core-db/src/identity/identifier.rs`:

```rust
encoded_pointer = fnv1a(method_specific_id_bytes) | (1u64 << 63)
```

- **Status:** **Implemented** (`parse_did_q42`, `parse_did_q42_or_ptr`, `query/mini_parser.rs`, `query/resolver.rs`, `governance/webizen_bytecode.rs`).
- **Accepted input (current parser):** Any byte slice starting with `b"did:q42:"` with a non-empty suffix, plus display round-trip form `did:q42:ptr/<hex>` via `parse_did_q42_or_ptr`.
- **MSB Flag Convention:** Bit 63 (`1 << 63`) is set to `1`, distinguishing a QRC topological coordinate from ordinary `q_hash` lexicon dictionary tokens (`MSB = 0`, including `did:webizen:concept:` tokens).
- **Display Convention:** When `query/resolver.rs` formats an MSB-marked `u64` that has no lexicon hit, it renders `<did:q42:ptr/{hex}>`. This display form is strictly a local rendering convenience and NEVER grants raw memory dereference or cryptographic authority.

### 2.3 Projection Law (Profile A → Profile B)

Every Profile A anchor `did:q42:<multihash>` projects deterministically and without heap allocation into a Profile B 64-bit QRC when loaded into a 48-byte `NQuin` slot:

$$\text{QRC}(\text{uri}) = \text{FNV1a}_{60}(\text{strip\_prefix}(\text{uri}, \text{"did:q42:"})) \;\lor\; 2^{63}$$

- **One-way acceleration only:** `QRC` is a fast dispatch handle inside the 42 MiB Sentinel hot path.
- **Collision safety:** Because 60-bit FNV-1a is non-cryptographic, security boundaries, authorization gates, and cross-node synchronization MUST dereference the full Profile A anchor and verify the full content digest or `did:qi` `QECP-87` proof.

---

## 3. Quin & Resolution Semantics

1. **Subject / Predicate / Object Compilation:** `mini_parser.rs` routes `did:q42:` tokens through `parse_did_q42`, preserving `MSB = 1` in any Quin field.
2. **Cold Resolution:** Resolving a Profile A `did:q42:<multihash>` locates the corresponding record in mounted `.q42` v4 volumes or `QBDL` v1 `.hmc` `qhmc:OntologicalIndex` tables (via HTTP byte-range or `mmap`), verifies the content digest against the manifest, and returns the RDF/CBOR-LD description of the `STEM-E`, `STEP`, `CTH`, `EngineeredTwin`, `SemanticInstrument`, or `Chronicle`.
3. **No W3C DID Document CRUD for Persons:** `did:q42:` does not implement mutable controller CRUD (`Create/Update/Deactivate`); mutable controller documents with generation counters, mailbox hints, and key rotation belong exclusively to `did:qi:` (`WCTS-0003`).

---

## 4. Conformance Targets

### 4.1 Hot-Path QRC Parser (`crates/qualia-core-db/src/identity/identifier.rs`) — Implemented
- MUST accept `did:q42:` with non-empty suffix and reject missing prefix (`InvalidPrefix`) or empty suffix (`MalformedHash`).
- MUST operate with zero heap allocation (`no_std`-compatible `&[u8]` slice input).
- MUST deterministically set bit 63 (`MSB = 1`).
- MUST NOT interpret `did:q42:ptr/{hex}` as a raw memory address or authorization grant.

### 4.2 Cold-Path Anchor & Boundary Discipline — Candidate
- MUST reject `did:q42:` wherever a natural-person controller DID (`did:qi:`) is required (enforced by `DidQiError::RejectedPrefix`).
- MUST verify full multihash/BLAKE3/SHA-256 digests when admitting external `STEM-E`, `STEP`, `CTH`, or `.hmc` Chronicle anchors; MUST NOT rely on 60-bit FNV-1a equality for cryptographic checks.
- MUST NOT assert `owl:sameAs` between a `did:q42:` anchor and any `qdb:InalienableHumanNature` or `qdb:NaturalPerson` node.

---

## 5. Security & Privacy Considerations

1. **Non-cryptographic FNV-1a:** 60-bit FNV-1a is susceptible to deliberate collisions. It MUST remain confined to local hot-path indexing after cold-boundary verification.
2. **No personhood collapse:** Locking `did:q42:` strictly to non-person entities and Chronicles prevents storage pointers or content hashes from becoming global person-tracking keys.
3. **Immutable content addressing:** Profile A anchors identify immutable content snapshots or versioned entity records; mutating content produces a new digest rather than silently altering an existing anchor.

---

## 6. References

- [`human-centric-nomenclature.md`](human-centric-nomenclature.md) (`WCTS-0001`) — 4-way EIS firewall & `STEM-E`/`STEP`/`CTH`/`HMC` definitions.
- [`did-qi-method.md`](did-qi-method.md) (`WCTS-0003`) — Pairwise relational controller DID method (`did:qi`).
- [`did-webizen-method.md`](did-webizen-method.md) (`WCTS-0005`) — Semantic concept & ontology package DID method (`did:webizen`).
- [`hmc-container-format.md`](hmc-container-format.md) (`WCTS-0020`) — `.hmc` `QBDL` v1 Chronicle & `qhmc:OntologicalIndex`.
- Code anchors: `crates/qualia-core-db/src/identity/identifier.rs`, `query/mini_parser.rs`, `query/resolver.rs`, `governance/webizen_bytecode.rs`.
