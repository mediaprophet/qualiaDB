# Human-Centric AI Agreement Negotiation Protocol (HCAI-ANP)

- **Spec ID:** `WCTS-0056`
- **Version:** `0.2.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** Frontdoor DNS/DID verification and discovery substrate (`crates/qualia-client-core/src/dns_resolver.rs::verify_front_door_did_via_dns`, `encode_did_for_ns`, `ns_records_for_did`; `crates/qualia-client-core/src/api.rs::{generate_front_door, generate_front_door_invite, generate_connect_invite, get_front_doors}`); live `did:qi` + `QECP-87` (`Ed25519 + ML-DSA-87`) controller signing/verification (`crates/qualia-core-db/src/did_qi/qecp.rs`); `qtool:PurposeLimitationCharter` and `webizen:InformaticsFiduciary` ontology definitions (`core-ontologies/v19-*.n3`).
  - **Proposed:** Signed HCAI-ANP term-exchange negotiation endpoint (`GET`/`POST /hcai/negotiate`), ephemeral WebRTC / QDNF QSession data-channel binding, and automated `HCAIViolationRecord` external anchoring inside the **Aether** native host (`mediaprophet/Aether` + `webizen-os-shell`).
- **Canonical Namespaces:** `https://ns.civics.au/webizen/fiduciary#` (`webizen:`), `https://ns.civics.au/qualiadb/tool-modality#` (`qtool:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/relations#` (`qrel:`); legacy `https://webizen.network/ns/hcai#` (`hcai:`) bridged via RDFS/`skos:closeMatch`.
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / Finite-Recoupment Permissive Commons (`PC-PAYDOWN-1.0`, free for natural persons).

> **Nomenclature (`WCTS-0001`).** **Centered** (🎯) is a static design methodology; **centric** (**☉**) is structural topology — the human is the permanent nucleus. **HCAI-ANP** is a protocol-local acronym (Human-Centric AI Agreement Negotiation Protocol) and MUST NOT be shortened to "HCAI" (Human-Centered AI) or used as a DID method name (`did:hcai:` is rejected).

---

## 1. Role and Scope

HCAI-ANP is the **ingress contract** by which an external AI agent or remote model operator gains bounded, ephemeral permission to exchange masked reasoning tasks with a human-centric QualiaDB / **Webizen** node hosted on the **Aether** native host without exposing the user's local graph.

It covers three phases:

1. **Discovery (§4):** Locating a node's single inert Frontdoor endpoint (`HCAIAgreementNegotiation`) without exposing personal data or enabling probing.
2. **Negotiation (§5–§6):** Issuing a live `qtool:PurposeLimitationCharter`-bound HCAI Agreement from `urn:webai:policy-graph`, verified with **CNSA 2.0 `QECP-87` (`Ed25519 + ML-DSA-87`)** over **`did:qi:`** (`WCTS-0003`).
3. **Binding & Structural Minimization (§7–§9):** Admitting the verified agent into a strictly minimized, session-scoped, instantly revocable channel (WebRTC DTLS-SRTP or native QDNF `QSession`) backed by forensic violation logging.

### 1.1 Design Inversion & Non-Authorization Invariant

- **Operator Liability, Not Machine Personhood:** An External Agent is an inanimate `qtool:SupportiveInstrument` process lacking legal personhood. Its signature binds the **Operator** controlling the agent's `did:qi:` key material to the user's Duty of Care and `qtool:PurposeLimitationCharter`.
- **Signature Is Accountability, Not Authorization:** Possession of a signed agreement does NOT authorize raw graph access. Structural minimization (§8) is enforced identically whether or not an agreement is signed.
- **Costless Refusal:** Declining external interoperability or setting stricter Duty-of-Care terms MUST NOT degrade local Aether/QualiaDB capability.
- **Instant Revocation:** The human (via their local `webizen:InformaticsFiduciary`) MAY sever any active session immediately via `safeguard_halt`, overriding TTL or task completion.
- **Commercial Recoupment Binding (`PC-PAYDOWN-1.0`):** Where an external commercial Operator invokes commons works or specialist `qinst:SemanticInstrument` outputs across an HCAI-ANP session, the agreement binds `odrl:Policy` / `PC-PAYDOWN-1.0` (`WCTS-0031`) while preserving `$0` natural-person humanitarian access.

---

## 2. Terminology

The key words MUST, MUST NOT, SHOULD, SHOULD NOT, and MAY are interpreted per BCP 14 (RFC 2119, RFC 8174).

- **Node:** A user's local QualiaDB instance + `webizen:InformaticsFiduciary` running on the **Aether** native host (or a conforming Webizen Desktop / mobile host).
- **External Agent:** Any remote AI agent or LLM client attempting to interact with a Node (`qtool:SupportiveInstrument`, never a natural person).
- **Operator:** The natural or corporate person deploying the External Agent and controlling its `did:qi:` (and optional `did:web:` Frontdoor) keys.
- **Frontdoor:** The minimal externally hosted discovery record exposing exactly one `HCAIAgreementNegotiation` service endpoint and zero user data.
- **HCAI Agreement:** A machine-enforceable RDF/CBOR-LD constraint graph specializing `qtool:PurposeLimitationCharter` (`rdfs:subClassOf odrl:Policy`).

---

## 3. Identifier & Cryptographic Anchoring (v0.2 Upgrade)

This revision **retires `did:q42:` and Ed25519-only proofs** for node/agent identity in HCAI-ANP:

| Role | v0.1 (Retired) | v0.2 Canonical (Normative) | Reference |
| :--- | :--- | :--- | :--- |
| Node & External Agent Identity | `did:q42:` + `did:web:` | **`did:qi:`** pairwise/contextual controller instrument (`qdb:IdentifierInstrument` inside `EIS`); optional `did:web:` Frontdoor alias only | `WCTS-0003`, `WCTS-0001` |
| Non-Person Policy/Chronicle Anchor | `did:q42:` (ambiguous) | `did:q42:<multihash>` strictly for immutable policy/Chronicle artifacts, NEVER for Node/Agent controller identity | `WCTS-0004` |
| Agreement Signature Suite | `Ed25519Signature2020` only | **`QECP-87`** (`Ed25519 + ML-DSA-87`, `QecpProof87`, CNSA 2.0) + PQ-COSE (`COSE_Sign1` dual proof); Ed25519-only is rejected for new PQ sessions | `WCTS-0030`, `did_qi/qecp.rs` |
| Host Implementation Target | `webizen-browser/src-tauri/` | **Aether native host** (`mediaprophet/Aether` + `qualia-client-core`) | `WCTS-0052` |

---

## 4. Discovery Layer

### 4.1 The Inert Frontdoor Principle

A Node MUST expose at most one `HCAIAgreementNegotiation` endpoint via `did:web` (`https://<domain>/.well-known/did.json`) or DNS-AID / `_hcai` TXT records (`crates/qualia-client-core/src/dns_resolver.rs`). The Frontdoor MUST NOT expose personal data, graph queries, or unauthenticated probe paths.

```json
{
  "@context": [
    "https://www.w3.org/ns/did/v1",
    "https://ns.civics.au/webizen/fiduciary#"
  ],
  "id": "did:web:<domain>",
  "alsoKnownAs": ["did:qi:zDgtiZgtgfbh7upfLB47yVTWLdSN4CcoaPHok9sew2BVu"],
  "verificationMethod": [{
    "id": "did:web:<domain>#qecp-1",
    "type": "QecpVerificationKey87",
    "controller": "did:qi:zDgtiZgtgfbh7upfLB47yVTWLdSN4CcoaPHok9sew2BVu",
    "publicKeyMultibase": "<qecp87_bundle_multibase>"
  }],
  "service": [{
    "id": "did:web:<domain>#hcai-negotiation",
    "type": "HCAIAgreementNegotiation",
    "serviceEndpoint": "https://<domain>/hcai/negotiate"
  }]
}
```

### 4.2 Zero-Telemetry & Bare-Registrar NS Encoding

Bare-registrar operators MAY publish NS-encoded `did:qi` discovery hints (`encode_did_for_ns()` / `ns_records_for_did()`) paired with `_hcai` TXT records. Frontdoor logs MUST reveal at most that *a* resolution occurred — never local graph state.

---

## 5. HCAI Agreement Document Model (`https://ns.civics.au/*`)

The legacy `https://webizen.network/ns/hcai#` (`hcai:`) vocabulary is bridged via RDFS specialization into canonical `https://ns.civics.au/*` namespaces (`webizen:`, `qtool:`, `odrl:`):

```turtle
@prefix webizen: <https://ns.civics.au/webizen/fiduciary#> .
@prefix qtool:   <https://ns.civics.au/qualiadb/tool-modality#> .
@prefix odrl:    <http://www.w3.org/ns/odrl/2/> .
@prefix hcai:    <https://webizen.network/ns/hcai#> .
@prefix xsd:     <http://www.w3.org/2001/XMLSchema#> .

<urn:hcai:agreement:v2> a webizen:HCAIAgreement, qtool:PurposeLimitationCharter, odrl:Policy ;
    webizen:stewardedByFiduciary         <did:qi:zNodeFiduciary...> ;
    qtool:disclosedAgentInvolvement      "true"^^xsd:boolean ;
    qtool:mandatedPurposeScope           "bounded-masked-reasoning-task" ;
    hcai:dutyOfCareVersion               "2.0" ;
    hcai:noDataRetention                 "true"^^xsd:boolean ;
    hcai:noNaturalAgentTokenExtraction   "true"^^xsd:boolean ;
    hcai:noContextPersistence            "true"^^xsd:boolean ;
    hcai:sessionScopedOnly               "true"^^xsd:boolean ;
    hcai:requiredProof                   <https://ns.civics.au/qualiadb/core#QecpProof87> ;
    hcai:sessionTtlSeconds               "900"^^xsd:integer ;
    hcai:penaltyOnViolation              webizen:SafeguardHalt ;
    odrl:hasPolicy                       <https://ns.civics.au/license/pc-paydown-1.0> ;
    hcai:agreementNonce                  "<per-negotiation-uuid>" ;
    hcai:issuedAt                        "<timestamp>"^^xsd:dateTime .
```

### 5.1 Plain-Language Renderability Rule

Every active Duty-of-Care and `qtool:PurposeLimitationCharter` constraint MUST be rendered in plain, human-comprehensible language by the Aether native host on demand. Terms that cannot be explained to the human principal MUST NOT be enforced on their behalf.

---

## 6. Negotiation Handshake

1. **Request (`GET /hcai/negotiate?agent_did=<did:qi:...>`):** The External Agent presents an Operator-controlled `did:qi:` (and optional `did:web:` Frontdoor alias).
2. **Template (`200 { agreement, nonce }`):** The Node generates a live template from `urn:webai:policy-graph` with a fresh single-use `agreementNonce`.
3. **Signed Acceptance (`POST /hcai/negotiate { agreement_hash, agent_did, qecp_proof87, nonce }`):** The agent signs the canonicalized agreement digest (`SHA-384` or `SHA-256` over deterministic CBOR-LD / QCDE-1) plus `nonce` using **`QecpProof87`** (`Ed25519 + ML-DSA-87`).
4. **Verification & Session Offer:** The Node resolves the agent's `did:qi:` document (`did_qi::read_qecp`), verifies **both** Ed25519 and ML-DSA-87 signatures, confirms nonce freshness, and returns `200 { session_credential, transport_offer }` — or fails closed with `403` and logs the attempt.

---

## 7. Transport Binding & Structural Enforcement

- **Transports:** Native QDNF `QSession` (`WCTS-0055`, hybrid X-Wing / `ML-KEM-768 + X25519`) is preferred for native peers; WebRTC DTLS-SRTP remains the Legacy Internet Gateway (`LIG`) transport binding for external Internet agents. Neither merges with legacy libp2p sync (`WCTS-0059`).
- **Structural Enforcement (§8):**
  - `noContextPersistence`: every call is independently masked; no cross-call state continuation.
  - `noNaturalAgentTokenExtraction`: outbound parcels are scrubbed of personal/behavioral markers and protected against provocation-based "token maxing" (`WCTS-0001` §2.3).
  - `noDataRetention`: zero unmasked personal graph data crosses the channel.
  - `sessionScopedOnly`: credentials expire on task completion, TTL expiry, or immediate human `safeguard_halt`.

---

## 8. Violation Handling & Forensic Evidence

On detecting ungrounded, out-of-purpose, or deceptive behavior, the Node MUST:
1. Trigger immediate `safeguard_halt` terminating the channel.
2. Persist a `qdb:ForensicHarmRecord` / `HCAIViolationRecord` in `urn:webai:agreement-log` binding the Operator's `QecpProof87` signature, canonical agreement hash, violation evidence, and timestamp.
3. Mark the agent's `did:qi:` as `webizen:agreedAndViolated` in `urn:webai:policy-graph`.

---

## 9. Security, Privacy & Conformance

- **No Downgrade:** Classical-only (`Ed25519`-only) negotiation MUST NOT satisfy PQ-required sessions (`WCTS-0030` `single_algorithm_is_enough == false`).
- **Key Rotation:** Scheduled rotation drains active sessions while retaining prior `verificationMethod` with `expires = now + max_session_ttl`; compromise rotation triggers immediate `safeguard_halt` and `webizen:emergencyKeyRotation` logging.
- **Pairwise Isolation:** Nodes SHOULD mint distinct `did:qi:` Frontdoor instruments per interaction domain to prevent cross-domain correlation.

### Implementation Anchors (`qualiaDB@0.0.41.6`)

- **Implemented:** `crates/qualia-client-core/src/dns_resolver.rs`, `crates/qualia-client-core/src/api.rs` (Frontdoor generation/invites), `crates/qualia-core-db/src/did_qi/qecp.rs` (`QecpProof87`), `core-ontologies/v19-*.n3` (`webizen:InformaticsFiduciary`, `qtool:PurposeLimitationCharter`).
- **Proposed (Aether Native Host):** `aether-host` / `webizen-os-shell` native HCAI-ANP negotiation handler, live `QSession`/WebRTC binding, and automated `HCAIViolationRecord` anchoring. Legacy `webizen-browser/src-tauri/` paths are retired.

---

## 10. References

- [`WCTS-0001` — `human-centric-nomenclature.md`](human-centric-nomenclature.md)
- [`WCTS-0003` — `did-qi-method.md`](did-qi-method.md)
- [`WCTS-0030` — `pqc-cryptographic-suite-standard.md`](pqc-cryptographic-suite-standard.md)
- [`WCTS-0031` — `pc-paydown-licensing-standard.md`](pc-paydown-licensing-standard.md)
- [`WCTS-0052` — `aether-native-ui-chora-bridge-standard.md`](aether-native-ui-chora-bridge-standard.md)
- [`WCTS-0055` — `qualia-decentralized-network-fabric/README.md`](qualia-decentralized-network-fabric/README.md)
