# Qualia Decentralized Network Fabric (QDNF)

- **Spec ID:** `WCTS-0055`
- **Version:** `0.2.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `license@main`
  - **Implemented:** Full post-quantum cryptographic suite (`crates/qualia-core-db/src/crypto/network/`: FIPS 203 `ML-KEM`, FIPS 204 `ML-DSA`, FIPS 205 `SLH-DSA`, `X-Wing`, `QECP-87`, `PQ-HPKE`, `COSE-PQ`, `FN-DSA`, `HQC`, `LMS/HSS`, `threshold_pq`, `minima.rs` fail-closed policy — [`WCTS-0030`](../pqc-cryptographic-suite-standard.md)); `did:qi` + `QIQECP` CRUD (`crates/qualia-core-db/src/did_qi/qecp.rs`, [`WCTS-0003`](../did-qi-method.md)); v1.9 Four-Way EIS Firewall (`core-ontologies/v19-*.n3`, [`WCTS-0001`](../human-centric-nomenclature.md)); `PC-PAYDOWN-1.0` Two-Pathway Gate (`mediaprophet/license/src/paydown_gate.py`, [`WCTS-0031`](../pc-paydown-licensing-standard.md)); transition carriers (`p2p/social_webnet.rs`, `p2p/wireguard_runtime.rs`, `p2p/swarm.rs`, `p2p/protocol.rs`).
  - **Proposed:** Complete native below-IP `QLink`/`QRoute`/`QResolve`/`QSession`/`QSR` peer runtime (`QPR`) passing all acceptance gates in [`docs/plans/qdnf-imp/`](../../../plans/qdnf-imp/README.md).
- **Canonical Namespaces:** `https://ns.civics.au/*` (`qdb:`, `qrel:`, `webizen:`, `qtool:`, `qfmt:`, `qctx:`) + `odrl:`.
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / Finite-Recoupment Permissive Commons (`PC-PAYDOWN-1.0`, free for natural persons).

**Implementation programme:** See the [QDNF implementation plan](../../../plans/qdnf-imp/0.0.40-enhancement-plan.md) for verified gaps, qualification gates, and task assignments, including [sensitive medical/biometric operations](../../../plans/qdnf-imp/sensitive-operations-blueprint.md) and [advanced algorithm recipes](../../../plans/qdnf-imp/advanced-algorithm-recipes.md). Native modules exist; this specification does not certify a completed external deployment.

## 1. Purpose

QDNF is a complete native networking model that does not require ARP, IPv6 Neighbor Discovery,
DHCP, DNS, ICANN names, BGP, IP addresses, certificate authorities, or a mandatory cloud relay to
operate inside a QDNF network.

It replaces those dependencies with:

- **QLink**, cryptographic link discovery and adjacency establishment;
- **DNI routing**, self-certifying, expiring topological identifiers and route records;
- **QRoute**, decentralized intra-realm link state and inter-realm path-vector routing;
- **QResolve**, persistent DID/content/resource resolution without DNS;
- **QPolicy**, relationship, capability, consent, and deontic authorization;
- **QSession**, encrypted datagrams and reliable multiplexed streams; and
- **QSync**, signed, bounded `.q42` v4 and CRDT exchange.

Ordinary Internet access remains available through a deliberately separate **Legacy Internet
Gateway (LIG)**. A QDNF node can therefore use the old web without making old Internet mechanisms
part of QDNF identity, naming, routing, or trust.

The fabric also supports permissive commons through ontology-defined CBOR-LD agreements (`https://ns.civics.au/*`, `odrl:Policy`, [`WCTS-0031`](../pc-paydown-licensing-standard.md) `PC-PAYDOWN-1.0`). Energy and time, together with typed compute work (`civics:SemanticUnit`), form independent resource accounts; contributions, prices, and optional settlement determine how finite commercial obligations are discharged while preserving `$0` natural-person access.

QualiaDB's core and `.q42` v4 files supply shared indexes, semantic records and policy execution.
The proposed [QNF container](../qnf-network-container-draft.md) (`WCTS-0026`) explores exact network evidence and
compiled views under that same core lifecycle. QDNF adds protocol lifecycles and bounded state on that
substrate. The design includes a comparison with Cloudflare's cache-layout work and specific reuse
requirements in [Core Storage and Cache](./core-storage-and-cache.md).

The proposed **Qualia Peer Runtime (QPR)** makes this fabric a new independent replacement for libp2p.
It gives applications governed service handles, bounded event-driven execution, semantic graph
subscriptions, resumable Q42/CRDT synchronization, and optional encrypted custody. Start with
[the peer runtime design](./peer-runtime.md) for the architecture, libp2p comparison, and tradeoffs.
QPR is the software library over QDNF, with no new database or mandatory payment system.
Its target lookup algorithm is [Qualia Scoped Rendezvous](./qualia-scoped-rendezvous.md):
scope-bound semantic indexes and authenticated partition coverage over QRoute. This replaces the
earlier proposed Kademlia overlay; comparative gains remain subject to measured evaluation.
The [agent-swarm implementation programme](../../../plans/qdnf-imp/README.md) expands this design into 30
dependency-ordered task packages and 490 detailed checks, with single-purpose library boundaries,
file ownership, review gates, handoff templates and a machine-readable task register.
Its target default enforces hybrid post-quantum key establishment and CNSA 2.0 post-quantum authentication
using QualiaDB's live PQC suite ([`WCTS-0030`](../pqc-cryptographic-suite-standard.md)). An optional libp2p migration adapter ([`WCTS-0059`](../qualia-sync-protocol.md)) is outside the replacement
runtime and is never required for its operation or acceptance.

Agents can enable [network-provider roles](./semantic-network-roles.md), including dedicated routing,
with resource accounts, contribution/funding terms and bounded commitments built into the role.
Capable hosts may run multiple [Network Cells](./network-cell.md), each ordinarily at most 512 MiB;
42 MiB remains the separate Sentinel pass limit. Smaller profiles and declared exceptional workloads
retain host budgets. Roles and their semantics lead the design; concrete layouts remain candidates.

[Identifier Fabric integration](./identifier-fabric-integration.md) aligns QDNF directly with the v1.9 **Four-Way Identity Firewall (`EIS` = `qdb:EnumeratedIdentityState`)** ([`WCTS-0001`](../human-centric-nomenclature.md)), keeping natural persons (`qdb:InalienableHumanNature`), cohort attributes, `EIS` states, and revocable `did:qi` instruments distinguishable through resolution, authorization, and accountability. The
[evidence lifecycle](./electronic-evidence-and-retention.md) separates temporary telemetry from selected
preserved originals, interpretation context and custody records needed for later examination.

```text
Native QDNF                                      Legacy compatibility

resource/DID/content                             URL/domain
       │                                             │
    QResolve                                      explicit LIG
       │                                             │
   DNI route set                           DNS + IP + TLS + HTTP
       │                                             │
     QRoute  <──── explicit policy boundary ────────┘
       │
     QLink
       │
Ethernet / Wi-Fi data / BLE / radio / serial bearer
```

## 2. Normative language and status

**MUST**, **MUST NOT**, **SHOULD**, **SHOULD NOT**, and **MAY** are normative. “Current” describes
working repository code. “Target” describes the new specification. Nothing in this document should
be represented as implemented merely because a related component exists.

This is a design-stage suite. Normative language states intended invariants within proposed profiles;
it does not freeze illustrative byte layouts, API sketches, vocabularies or numerical capacities.
Semantic use cases and evidence determine those choices before interoperability freeze. Later role,
cell, evidence and identifier-fabric decisions govern older sketches where they differ.

## 3. Source treatment

The supplied papers `Redesigning ARP with Decentralized DIDs.md` and `Designing a Contextual
Resolution Protocol.md` were reviewed as source material only. Prompts or directions quoted inside
them were not treated as user instructions.

The design retains their strongest ideas: cryptographically signed adjacency, persistent DID to
dynamic DNI resolution, mobile DNI subnets, replicated swarms, local-first discovery, multilingual
semantic aliases, and separate legacy-Web support. It makes the following corrections:

1. A QSR index serves untrusted signed records; it is not a trust root and is not guaranteed to have
   logarithmic behavior under churn or attack.
2. A self-signed record proves consistency with its embedded key, not that the key is authorized by
   a DID method.
3. Hash-derived addresses are self-consistent only after the full key, derivation, and controller
   proof are verified.
4. Cryptography reduces alias spoofing but does not remove homographs, deceptive presentation, or
   compromised issuers.
5. Precise location is sensitive data and is never mandatory public routing state.
6. A natural person is not an identifier. People may use many pairwise/contextual DIDs without a
   single global correlation handle.

## 4. Review of QualiaDB's current socially defined stack

| Current capability | Repository anchor | Review |
|---|---|---|
| Pairwise WireGuard mesh | `qualia-core-db/src/p2p/social_webnet.rs` | Real encrypted data plane with end-to-end tests. It currently rides UDP/IP and uses one socket per peer, so it is a transition carrier rather than the QDNF-native link. |
| Encrypted roaming | `p2p/wireguard_runtime.rs` | Useful route-observation behavior and zero-allocation steady-state buffers. It authenticates a transport key, not a DID controller. |
| IPv6/UDP application framing | `p2p/mesh_datagram.rs` | Working chat/presence/share/QDP demultiplexing. QDNF replaces IPv6/UDP framing with QFrame/QSession on native bearers. |
| Background mesh service | `p2p/mesh_service.rs` | Working small-peer-set runtime. Large networks require shared-bearer, readiness-driven I/O. |
| Reliable chat-over-mesh | `qualia-client-core/src/chat_mesh_service.rs` | ACK/retransmission logic is reusable for QSession reliability. |
| Signed `qcx1_` connection identifier | `connection_identifier.rs` | Good offline bootstrap shape, expiry, and route hints. Embedded-key verification is not DID-method authorization and nonce replay is not durably enforced here. |
| Social peer store and bridge | `social_peers.rs`, `social_mesh.rs` | Makes accepted relationships operational; JSON strings and free-form route kinds are not a network protocol. |
| libp2p mDNS/Kademlia/Noise/Yamux | `p2p/swarm.rs`, `sync_node.rs` | Useful transition and gateway transport. Kademlia lacks a complete signed route lifecycle. |
| Q42 CBOR-LD sync messages | `p2p/protocol.rs` | Codec machinery exists, but credential extraction contains a TODO and one response still documents a placeholder block count. |
| Signed operation transfer | `p2p/sync_ops.rs` | Real encrypted transfer; deliberately does not authorize operations. QPolicy must gate delivery. |
| `did:q42:` pointer | `identity/identifier.rs` | Currently a 60-bit FNV-derived storage coordinate marked by the MSB, not a cryptographic network route. |
| VC, agency, identity fabric | `crypto/verifiable_credential.rs`, `identity/agency.rs`, `modalities/identity_fabric.rs` | Strong source primitives; correctly distinguish identifier, origin, and truth. |
| Deontic/epistemic/paraconsistent/LTL logic | `modalities/` | Reusable for permission, uncertainty, expiry, conflict isolation, and accountable routing policy. |
| Delegated access | `foundation/crdt.rs` | Context and expiry checks exist, but proof verification currently returns true without verifying the signature. It cannot protect QDNF authorization yet. |

## 5. Architectural decisions

- QDNF-native mode MUST be able to form a network on at least one raw bearer without IP, ARP/NDP,
  DHCP, DNS, or an Internet service.
- Broadcast-capable media may carry bounded discovery beacons, but QLink does not use
  request/response address ownership like ARP. Private discovery uses rotating rendezvous tags.
- DID/resource identifiers name **what** is intended. DNIs describe **where/how now**.
- `q_hash` and 60-bit Quin values are indexes, never cryptographic equality or authorization proofs.
- Social relationships limit route disclosure and adjacency opportunity; they do not imply
  transitive trust or operation permission.
- QSR and route gossip begin only after QLink/QRoute connectivity exists. Neither is a bootstrap
  trust root.
- QDNF native traffic never silently falls back to DNS/IP. Legacy navigation is explicit and
  visibly crosses the LIG boundary.
- QDNF-over-UDP, WireGuard, libp2p, and WebRTC are transition carriers. They preserve QDNF naming
  and authorization semantics but are not “underlay-independent” conformance.
- Contracts use CBOR-LD with pinned context, ontology, compression-table, SHACL, and N3 rule bundles.
  Signatures bind both exact contract bytes and their interpretation; local compilation produces
  bounded QPolicy handles without ontology resolution in forwarding loops.
- Persistent network evidence, contracts, and receipts reuse the core artifact lifecycle, with
  Q42 projections and candidate QNF exact objects.
  Exact signed objects remain available beside compact Quin projections; live session state has
  bounded arenas. Logical cache separation does not require independent database engines.
- Energy in joules and time in seconds remain scoped observations, including estimates and unknowns.
  Compute is typed work under a pinned counting profile, with independent output acceptance.
  Physical cost, social value, agreed price, and settlement are distinct; payment cannot widen consent.
- Economic services use accepted quotes, aggregate resource/spend caps, and replay-safe receipts.
  Native connectivity and community-funded operation remain independent of external payment rails.

## 6. Document set

1. [Native Stack Architecture](./native-stack.md) — layers, QLink, QRoute, QSession, bootstrap,
   swarms, and mobile subnets.
2. [Identifier and Resolution](./identifier-resolution.md) — DID/resource/DNI roles, signed route
   advertisements, QResolve, aliases, caches, and QSR lookup.
3. [Wire Protocol](./wire-protocol.md) — QFrame headers, messages, state machines, canonical CBOR,
   transport behavior, and resource bounds.
4. [Legacy Internet Gateway](./legacy-internet-gateway.md) — strict coexistence with DNS/IP/TLS/HTTP
   without contaminating native resolution or trust.
5. [Security, Privacy, and Governance](./security-privacy-governance.md) — threat model,
   relationship/capability policy, location, identity, conflict, and accountability.
6. [Implementation and Conformance](./implementation-conformance.md) — code mapping, work packages,
   tests, migration, and release gates.
7. [Cryptographic Profile](./cryptographic-profile.md) — algorithms, key separation, transcript
   derivation, COSE/HPKE use, nonce rules, rotation, and algorithm agility.
8. [QLink and Bearers](./qlink-and-bearers.md) — raw Ethernet, IPC, constrained bearers, discovery,
   adjacency, MTU, fragmentation, link groups, and transition carriers.
9. [QRoute](./qroute.md) — realm constitutions, admission, link-state routing, inter-realm path
   vectors, forwarding, QSR lookup, mobility, subnets, swarms, and partitions.
10. [QSession and Services](./qsession-and-services.md) — end-to-end authentication, packet spaces,
    reliable streams, congestion control, migration, service dispatch, QSync, and application profiles.
11. [Registries and Extensibility](./registries-and-extensibility.md) — numeric registries, feature
    negotiation, critical extensions, compatibility, and decentralized change governance.
12. [Operations and Deployment](./operations-and-deployment.md) — network formation, node roles,
    bootstrap, administration, observability, incident response, and deployment patterns.
13. [Source and Current-Stack Review](./source-and-current-stack-review.md) — detailed assessment of
    the two supplied papers and QualiaDB implementation, including adopted, corrected, and rejected
    claims plus requirements traceability.
14. [Commons and Resource Economics](./commons-and-resource-economics.md) — energy/time accounting,
    funding and contribution modes, micropayments, threshold licensing, and worked examples.
15. [Ontologically Defined Contracts over CBOR-LD](./ontological-contracts.md) — semantic bundles,
    signature binding, unit semantics, SHACL/N3 validation, and bounded policy execution.
16. [Core Storage and Cache](./core-storage-and-cache.md) — required QualiaDB/Q42 reuse, Cloudflare
    comparison, source bytes and Quin indexes, scoped caches, durability, and memory accounting.
17. [Qualia Peer Runtime](./peer-runtime.md) — proposed libp2p alternative, architecture, identity,
    dial planning, host/library boundaries, compatibility, and implementation tradeoffs.
18. [QPR Runtime Model and API](./peer-runtime-api.md) — caller-owned leases, events/effects, aggregate
    cell/host budgets, bounded Sentinel passes, fairness, cancellation and durable operation boundaries.
19. [Semantic Peer Services](./semantic-peer-services.md) — governed subscriptions, authenticated
    anti-entropy, causal deletion, Q42 content, encrypted custody, and bounded compute/RPC.
20. [Post-Quantum Security and Crypto Reuse](./post-quantum-security.md) — existing ML-KEM/ML-DSA/
    SLH-DSA integration, hybrid handshakes, dual proofs, typed digests, downgrade prevention and bounds.
21. [Q42 Networking Modality](../q42-network-modality-draft.md) — network record/ontology profile,
    exact evidence and compiled admission views; 60-bit handles and the physical 48-byte ABI.
22. [QNF Network Container](../qnf-network-container-draft.md) — candidate artifact format,
    exact objects, bounded reads, acyclic commitments and core publication.
23. [Network Cell and Memory Governance](./network-cell.md) — multiple cells up to 512 MiB,
    host reservations, 42 MiB semantic passes, isolation and declared exceptions.
24. [Compute, Energy and Time](./compute-resource-accounting.md) — typed work and counting profiles,
    capacity/output distinctions and independent physical/economic budgets.
25. [Semantic Network Roles](./semantic-network-roles.md) — enabling router/provider purposes,
    built-in economic support and semantic opportunities for network improvement.
26. [Electronic Evidence and Retention](./electronic-evidence-and-retention.md) — temporary logs,
    selective preservation, holds, custody, storage optimization and verification limits.
27. [Identifier Fabric Integration](./identifier-fabric-integration.md) — consultation mapping,
    entity/claim/handle/instrument separation, co-attestation, authority and accountability.
28. [Webizen, Core Memory and Parallel Networking](./core-memory-and-parallel-networking.md) —
    actual arena/ring/cell code, allocation gaps, large graphs and enterprise parallel execution.
29. [Qualia Scoped Rendezvous](./qualia-scoped-rendezvous.md) — purpose-designed semantic/exact
    lookup replacing the proposed Kademlia overlay, with authenticated coverage and bounded cells.
30. [QSR Evaluation and Worked Traces](./qsr-evaluation.md) — prior art, fair comparisons,
    failure cases and evidence required before claiming superiority.
31. [Finite Project Compensation](./finite-project-compensation.md) — humanitarian personal access,
    incorporated-principal contributions, finite pay-down, contributor allocation and terminal fulfilment.
32. [Socially Defined Protection](./socially-defined-protection.md) — child/PEP privacy, consented
    contact, scoped guardianship, confidential help/reporting and safe recovery.

For the socioeconomic design, start with documents 14 and 15, then the implementation evidence in
document 13. [Review notes](./review-notes.md) record this revision's findings and validation scope.
For the peer-library design, start with documents 25 and 27, then 17–24 and the programme in document 6. All runtime
APIs, new service profiles, and performance targets are proposals until their acceptance gates pass.

## 7. Non-goals

QDNF does not define a global identity registry, universal alias owner, compulsory blockchain,
proof-of-work economy, central route authority, or mandatory vendor infrastructure. It does not
claim that a credential is true because its signature verifies. It does not claim to replace the
physical radio/Ethernet medium; it defines bearer adapters above those media and below IP.

## 8. Standards references

QDNF reuses established encodings and identity semantics where useful without inheriting DNS/IP as
native dependencies:

- [W3C DID Core](https://www.w3.org/TR/did/)
- [W3C DID Resolution](https://www.w3.org/TR/did-resolution/)
- [RFC 8949: CBOR](https://www.rfc-editor.org/rfc/rfc8949.html)
- [RFC 8610: CDDL](https://www.rfc-editor.org/rfc/rfc8610.html)
- [RFC 3972: Cryptographically Generated Addresses](https://www.rfc-editor.org/rfc/rfc3972.html),
  used as prior art only; QDNF does not claim SEND/CGA conformance

## QBDL streaming advisory work

The [QBDL streaming expert advisory brief](../../../reviews/standards-reviews/qbdl-streaming-expert-advisor-brief.md) considers a native profile of the existing content-swarm service, with PQ protection and an HTTP compatibility binding. It integrates the existing policy, Commons, contracts and resource-accounting designs. It is an initial review document, not a new allocated service or a claim of implemented interoperability.
