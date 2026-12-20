# Webizen Identifier (`did:webizen`) DID Method Specification

- **Spec ID:** `WCTS-0005`
- **Version:** `0.2.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA — not submitted to a W3C Community Group and not registered in the W3C DID Specification Registries)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** Zero-heap `did:webizen:` parser, realm dispatch (`concept`, `ont`, `agreement`, `agent`), 60-bit `MSB = 0` Quin token folding, and legacy deterministic UUID derivation in `crates/qualia-core-db/src/identity/webizen_did.rs`; CNSA 2.0 `QECP` (`Ed25519 + ML-DSA-87`) and `COSE-PQ` signing primitives in `crates/qualia-core-db/src/crypto/network/{qecp.rs,cose/}`.
  - **Known Live Implementation Gap (Tracked):** `crates/qualia-core-db/src/identity/webizen_did.rs` currently computes concept UUIDs using **SHA-1 (RFC 4122 UUIDv5)** rather than the target **SHA-256 (RFC 9562 UUIDv8)** specified in §4.1 below. Both forms are documented explicitly so implementations do not misreport SHA-1 UUIDv5 as post-quantum UUIDv8.
  - **Proposed:** Migration of `webizen_did.rs` to UUIDv8 SHA-256 default (retaining UUIDv5 read-only compatibility), full multi-transport IPFS/WebTorrent/QResolve swarm resolver, and automated forward-chaining N3 delta compilation on ingest.
- **Canonical Namespaces:** `https://ns.civics.au/*` (`webizen:`, `qdb:`, `qrel:`, `qlex:`, `qinst:`); read-only compatibility bridge retained for legacy `https://ns.webizen.org/*`.
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Status and Scope

This specification defines the **Webizen Identifier (`did:webizen:`)** method — the domain-decoupled semantic concept, versioned ontology package, ratified agreement, and Web of Data agent layer for the **☉ Human-Centric Internet (HCInet)**.

It honors the foundational Linked Data vision while replacing fragile DNS-coupled HTTP URIs and `owl:Ontology`/`owl:sameAs` traps with:

1. **Domain Decoupling:** Concepts and ontology packages carry permanent, intrinsic identifiers independent of ICANN domain registrations or HTTP server lifecycles.
2. **RDFS + SHACL First (Zero `owl:Thing` / Zero `owl:sameAs` for Living Beings):** Semantic vocabularies under `https://ns.civics.au/*` use RDFS specialization (`rdfs:subClassOf` / `rdfs:subPropertyOf`), `skos:closeMatch`, SHACL, ShEx, and N3Logic.
3. **Multi-Transport Resolution:** Local zero-copy `.q42` v4 dictionary shards, QDNF `QResolve` (`WCTS-0055`), IPFS (`ipfs://`), WebTorrent (`magnet:`), and optional HTTPS Frontdoor gateways (`https://ns.civics.au/` with legacy read-only compatibility alias `https://ns.webizen.org/`).
4. **CNSA 2.0 Post-Quantum Attestation:** Ontology releases and ratified agreements are signed by authoring `did:qi:` instruments using **QECP (`Ed25519 + ML-DSA-87`)** and **PQ-COSE** (`WCTS-0030`).

The key words MUST, MUST NOT, SHOULD, SHOULD NOT, and MAY are to be interpreted as described in BCP 14 (RFC 2119, RFC 8174).

---

## 2. The Three-Layer Identifier Split

QualiaDB and Webizen enforce a strict, non-overlapping three-layer identifier separation (reconciled with `WCTS-0001`, `WCTS-0003`, and `WCTS-0004`):

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│ Layer 1: SEMANTIC CONCEPT, ONTOLOGY & AGENT LAYER — did:webizen:             │
│ • Realms: concept, ont (@semver), agreement, agent (Web of Data principal)   │
│ • 60-bit lexicon token (MSB = 0 in 48-byte NQuin)                            │
└──────────────────────────────────────┬───────────────────────────────────────┘
                                       │ attested & signed by (QECP Ed25519+ML-DSA-87)
┌──────────────────────────────────────▼───────────────────────────────────────┐
│ Layer 2: PAIRWISE RELATIONAL CONTROLLER LAYER — did:qi: (WCTS-0003)          │
│ • HCInet instrument DID inside a qdb:EnumeratedIdentityState (EIS)           │
│ • Self-certifying SHA-256 genesis digest, QIQECP CRUD, CSCP mailbox hints    │
└──────────────────────────────────────┬───────────────────────────────────────┘
                                       │ anchors non-person entities / Chronicles
┌──────────────────────────────────────▼───────────────────────────────────────┐
│ Layer 3: CONTENT-ADDRESSED ENTITY ANCHOR & QRC — did:q42: (WCTS-0004)        │
│ • Non-person STEM-E / STEP / CTH / SemanticInstrument / .hmc Chronicle URI   │
│ • Hot-path 60-bit FNV-1a QRC pointer (MSB = 1 in 48-byte NQuin)              │
└──────────────────────────────────────────────────────────────────────────────┘
```

| Identifier | Canonical Role | Hot-Path NQuin Bit 63 | Natural-Person Rule |
| :--- | :--- | :--- | :--- |
| **`did:qi:`** | Pairwise relational controller & network instrument (`WCTS-0003`) | N/A (verified by full 32 B digest + `QecpProof87`) | Revocable `qdb:IdentifierInstrument` inside an `EIS` (`qrel:identifiesViaInstrument`) |
| **`did:q42:`** | Content-addressed non-person entity, `STEM-E`, `STEP`, `CTH`, and `.hmc` Chronicle anchor (`WCTS-0004`) | `MSB = 1` (QRC pointer) | **NEVER** a natural-person human DID |
| **`did:webizen:`** | Semantic concepts, versioned ontologies, bilateral agreements, and Web of Data agents (this spec) | `MSB = 0` (lexicon token) | `did:webizen:agent:` is an instrument/profile handle, never `owl:sameAs` a living person |

---

## 3. Method Syntax & ABNF

```abnf
did-webizen          = "did:webizen:" realm ":" realm-specific-id
realm                = "concept" / "ont" / "agreement" / "agent"

realm-specific-id    = *( unreserved / pct-encoded / "@" / ":" / "_" / "-" )

; Realm 1: Semantic Concept (deterministic UUIDv8 SHA-256, legacy UUIDv5, or canonical slug)
concept-id           = uuid-str / 1*64( ALPHA / DIGIT / "-" / "_" )
uuid-str             = 8HEXDIG "-" 4HEXDIG "-" 4HEXDIG "-" 4HEXDIG "-" 12HEXDIG

; Realm 2: Ontology Package (name with SemVer tag)
ont-id               = 1*64( ALPHA / DIGIT / "-" / "_" ) "@" semver
semver               = 1*DIGIT "." 1*DIGIT "." 1*DIGIT [ "-" 1*32( ALPHA / DIGIT / "." / "-" ) ]

; Realm 3: Ratified Bilateral Agreement / Micro-Commons
agreement-id         = "z" 32*48BASE58BTC ; multibase SHA-256 or SHA-384 genesis agreement digest

; Realm 4: Web of Data Agent / Citizen Principal Instrument
agent-id             = "z" 32*48BASE58BTC ; multibase public-key or EIS-scoped instrument digest

did-webizen-url      = did-webizen [ "/" path-abempty ] [ "?" query ] [ "#" fragment ]
```

### Canonical Normalization Rules

- Scheme `did:`, method `webizen:`, and realm labels (`concept`, `ont`, `agreement`, `agent`) MUST be lowercase.
- `parse_did_webizen` MUST reject foreign methods (`did:q42:`, `did:qi:`, `did:hcai:`, `did:hcinet:`, `did:qualia:`) with `WebizenDidError::RejectedMethod`.
- UUIDs in `concept` MUST use lowercase hexadecimal characters.

---

## 4. Method Realms

### 4.1 Concept Realm (`did:webizen:concept:`)

Identifies an individual semantic concept, RDFS class, or predicate.

- **Target Post-Quantum Deterministic Concept UUID (RFC 9562 UUIDv8 — SHA-256):**
  $$\text{UUIDv8}(\text{WEBIZEN\_ONTOLOGY\_NAMESPACE}, \text{"canonicalTermName"})$$
  Deriving the 122 custom/version/variant bits from `SHA-256(namespace || utf8(term))` provides 128-bit quantum collision resistance under Grover's algorithm.
- **Current Implementation Gap (`crates/qualia-core-db/src/identity/webizen_did.rs`):** The live `0.0.41.6` Rust module currently derives concept UUIDs using **SHA-1 (RFC 4122 UUIDv5)** over `WEBIZEN_ONTOLOGY_NAMESPACE` (`7f18b320-9dad-11d1-80b4-00c04fd430c8`). Implementers MUST treat live UUIDv5 derivation as a classical compatibility profile until `webizen_did.rs` upgrades to SHA-256 UUIDv8 (retaining UUIDv5 as a read-only legacy decoder).
- **Canonical URN Alias:** `did:webizen:concept:<uuid>` maps 1-to-1 with `urn:uuid:<uuid>`.

### 4.2 Ontology Package Realm (`did:webizen:ont:`)

Identifies a published, versioned bundle of RDFS vocabularies, SHACL constraints, ShEx schemas, and N3Logic rules (e.g., `did:webizen:ont:v19-nomenclature@1.9.0`). Released version tags MUST NOT be reassigned; upgrades increment SemVer and carry explicit migration deltas (§7).

### 4.3 Agreement Realm (`did:webizen:agreement:`)

Identifies a ratified bilateral or multi-party micro-commons contract graph (governance covenant, guardianship charter, `PC-PAYDOWN-1.0` commercial recoupment agreement, or `qtool:PurposeLimitationCharter`). Anchored by the multibase cryptographic digest of the ratified canonical terms.

### 4.4 Agent Realm (`did:webizen:agent:`)

Identifies a human-facing Web of Data profile handle, cooperative custodian, or autonomous agent principal in the social/knowledge layer.

- **EIS Firewall Rule:** A `did:webizen:agent:` handle is a `qdb:IdentifierInstrument` linked via `qrel:identifiesViaInstrument` inside a `qdb:EnumeratedIdentityState` (`EIS`), NEVER `owl:sameAs` a `qdb:InalienableHumanNature` living person.
- **Separation from `did:qi`:** Pairwise controller lifecycle, key rotation, and CSCP/QDNF transport proofs live on `did:qi:` (`WCTS-0003`); `did:webizen:agent:` anchors higher-level social/ontology profiles and MUST use pairwise or context-scoped derivations in sensitive (clinical/legal/financial) domains.

---

## 5. Multi-Transport Resolution Contract

1. **Tier 0 (Local `.q42` v4 Shard — Implemented):** Memory-mapped local `.q42` dictionary shards and workspace caches; zero network access, zero heap allocation in hot lookup.
2. **Tier 1 (QDNF `QResolve` / `QSync` — Proposed):** Native below-IP resolution over `WCTS-0055`.
3. **Tier 2 (Content-Addressed IPFS / WebTorrent — Proposed):** Retrieval by CIDv1 (`ipfs://`) or Info-Hash (`magnet:`) verified against the publisher's `QECP-87` manifest digest before mounting.
4. **Tier 3 (HTTPS Frontdoor Gateway — Legacy Compatibility):** Optional read-only resolution at `https://ns.civics.au/did/webizen/<realm>/<id>` (with legacy read-only alias `https://ns.webizen.org/did/webizen/<realm>/<id>`). Marked `legacy-dependent` in evidence.

---

## 6. Manifest & Distribution Descriptor Schema (RDFS + SHACL)

Published ontology packs distribute an RDFS + SHACL manifest (Turtle / N3 / CBOR-LD) using canonical `https://ns.civics.au/*` prefixes (retiring `owl:Ontology` and `https://ns.webizen.org/vocab/#`):

```turtle
@prefix webizen: <https://ns.civics.au/webizen/fiduciary#> .
@prefix qlex:    <https://ns.civics.au/qualiadb/lexicon#> .
@prefix qdb:     <https://ns.civics.au/qualiadb/core#> .
@prefix dcterms: <http://purl.org/dc/terms/> .
@prefix dcat:    <http://www.w3.org/ns/dcat#> .
@prefix rdfs:    <http://www.w3.org/2000/01/rdf-schema#> .
@prefix sh:      <http://www.w3.org/ns/shacl#> .

<did:webizen:ont:v19-nomenclature@1.9.0> a dcat:Dataset, qlex:OntologyPackage ;
    dcterms:identifier "urn:uuid:8f14e45f-cbf0-8f56-9a2d-3d231908b981" ;
    dcterms:title "QualiaDB v1.9 Spatiotemporal & Epistemic Nomenclature"@en ;
    qlex:versionInfo "1.9.0" ;
    dcterms:publisher <did:qi:zDgtiZgtgfbh7upfLB47yVTWLdSN4CcoaPHok9sew2BVu> ;
    sh:shapesGraph <https://ns.civics.au/qualiadb/core#Shapes> ;
    dcat:distribution [
        a dcat:Distribution ;
        dcat:mediaType "application/x-q42" ;
        qlex:transport "q42-local" ;
        dcat:accessURL <ipfs://bafybeic7.../v19-nomenclature-1.9.0.q42>
    ] , [
        a dcat:Distribution ;
        dcat:mediaType "text/n3" ;
        qlex:transport "https-frontdoor" ;
        dcat:accessURL <https://ns.civics.au/qualiadb/core.n3>
    ] .
```

---

## 7. Version Evolution, Deprecation & Migration Mappings

Ontology upgrades MUST carry declarative delta mappings using directional RDFS or `skos:closeMatch` relations (never `owl:sameAs` on living concepts):

```json
{
  "ontologyId": "did:webizen:ont:perception@2.0.0",
  "priorVersion": "did:webizen:ont:perception@1.2.0",
  "delta": [
    {
      "from": "did:webizen:concept:legacyBoundingBox",
      "to": "did:webizen:concept:hasBoundingBox",
      "relation": "supersededBy",
      "mappingRule": "rdfs:subPropertyOf"
    },
    {
      "from": "did:webizen:concept:oldSoundClass",
      "to": "did:webizen:concept:proposesSoundClass",
      "relation": "closeMatch",
      "mappingRule": "skos:closeMatch"
    }
  ]
}
```

### Fail-Closed Gate: Held / Not Yet (`E300`)

Ingestion MUST fail closed (`E300`) if a version transition:
1. Deletes a concept without a declared migration target, OR
2. Reclassifies a **living-SHACL** sense (personhood, human rights, kinship, biosphere organism) into an artifact or `owl:Thing` class.

---

## 8. CNSA 2.0 Post-Quantum Publisher Attestation (`QECP-87` & `COSE-PQ`)

To align with [`pqc-cryptographic-suite-standard.md`](pqc-cryptographic-suite-standard.md) (`WCTS-0030`) and CNSA 2.0 (NIST Security Category 5), published `did:webizen:` ontology manifests and ratified agreements use:

1. **Canonical Hybrid Signature (`QECP-87`):**
   - **ML-DSA-87** (NIST FIPS 204, Category 5; `PK_LEN = 2592 B`, `SIG_LEN = 4627 B`) bound jointly with
   - **Ed25519** (RFC 8032; `PK_LEN = 32 B`, `SIG_LEN = 64 B`) via `crates/qualia-core-db/src/crypto/network/qecp.rs` (`QecpProof87`).
   - **Fail-Closed Dual Rule:** **Both** signatures MUST verify over the identical canonical digest (`SHA-384` or `SHA-256`) with explicit domain-separation context (`<= 255` bytes). Accepting only one valid signature is forbidden (`single_algorithm_is_enough == false`).
2. **PQ-COSE Envelope (`crates/qualia-core-db/src/crypto/network/cose/`):**
   - Stored manifests use deterministic CBOR-LD wrapped in `COSE_Sign1` / dual-signature PQ-COSE envelopes carrying registered ML-DSA COSE algorithm identifiers (`ML-DSA-87`: `-50`; legacy `ML-DSA-65`: `-49` accepted only for read-only verification of historical v0.1 manifests).
3. **Long-Term Archival Diversity:**
   - Archival ontology releases stored in `.qar` cold archives MAY additionally carry **SLH-DSA** (FIPS 205, `crypto/network/slh_dsa/`) counter-signatures.
4. **Verification Flow:**
   - Resolvers verify the publisher's `QecpPublicKey87` against their `did:qi:` controller document (`WCTS-0003` §9.5). Corrupted or missing PQ proofs fail closed with `invalid_pq_proof`.

---

## 9. Binary Wire Encoding & Zero-Heap Engine Representation

- **60-bit Lexicon Folding (`MSB = 0`):** `quin_token = fnv1a(did_bytes) & 0x0FFF_FFFF_FFFF_FFFF`, with bit 63 cleared (`0`) to distinguish dictionary/concept terms from `did:q42:` QRC coordinates (`MSB = 1`).
- **CBOR Tag 37:** In binary CBOR-LD, UUID concepts serialize as 16-octet byte strings with CBOR Tag 37 (RFC 8949).

---

## 10. Security & Privacy Considerations

1. **Semantic Immutability:** Mutating concept meaning under an existing UUID without a SemVer bump is forbidden.
2. **Swarm Verification:** Artifacts retrieved via IPFS or WebTorrent MUST verify their full cryptographic digest and `QECP-87` publisher proof prior to mounting.
3. **Pairwise Agent Privacy:** `did:webizen:agent:` handles in clinical, legal, or financial contexts MUST be pairwise/contextual inside an `EIS` and MUST NEVER serve as a universal person join key.

---

## 11. References

- [`WCTS-0001` — `human-centric-nomenclature.md`](human-centric-nomenclature.md)
- [`WCTS-0003` — `did-qi-method.md`](did-qi-method.md)
- [`WCTS-0004` — `did-q42-method-draft.md`](did-q42-method-draft.md)
- [`WCTS-0030` — `pqc-cryptographic-suite-standard.md`](pqc-cryptographic-suite-standard.md)
- Code anchor: `crates/qualia-core-db/src/identity/webizen_did.rs`
