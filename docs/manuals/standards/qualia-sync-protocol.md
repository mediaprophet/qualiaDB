# Qualia Sync Protocol (Legacy libp2p Compatibility Boundary)

- **Spec ID:** `WCTS-0059`
- **Version:** `2.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA — NOT submitted to IETF, W3C, or OASIS)*
- **Maturity Status:** Working Draft *(Legacy Transition Carrier — canonical native transport is QDNF `QSession`/`QStream` in `WCTS-0055`)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented (Legacy Compatibility Carrier):** libp2p TCP + Noise + Yamux swarm (`crates/qualia-core-db/src/p2p/swarm.rs`), `/qualia/crdt-sync/1.0.0` request-response framing and lossless Q42-lexicon CBOR-LD codec (`crates/qualia-core-db/src/p2p/protocol.rs::qcborld`), routing helpers (`p2p/routing.rs`), local LWW CRDT resolver (`foundation/crdt.rs`), and daemon handler (`daemon.rs`).
  - **Known Live Implementation Gaps (Honest Audit):**
    1. `qcborld` is lossless and unit-tested, but currently allocates a transient `ciborium::Value` map per frame (NOT yet zero-allocation).
    2. `SyncAck::blocks_sent` still contains a placeholder constant (`42`) in the legacy daemon handler rather than real `.q42` v4 block accounting.
    3. `foundation/crdt.rs` delegated-access verification and `p2p/protocol.rs` credential extraction remain incomplete for production trust enforcement.
    4. `Handshake` carries classical Ed25519 signatures over TCP/Noise and does **NOT** satisfy CNSA 2.0 post-quantum conformance (`WCTS-0030`).
  - **Canonical Replacement (Proposed / In Progress):** Native below-IP **QDNF `QSession` / `QStream` / `QSync`** over hybrid PQ key establishment (`WCTS-0055`, `WCTS-0030`).
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/formats#` (`qfmt:`), `https://ns.civics.au/webizen/fiduciary#` (`webizen:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

> **Revision Note (v2.0.0):** This revision formally **retracts** the premature v1 statements claiming *"All Proposed Directions Implemented"* and *"Ready for submission to IETF, W3C, and OASIS."* Those claims contradicted the actual daemon code and conflated a legacy libp2p transition carrier with the canonical QDNF architecture.

---

## 1. Architectural Boundary: Legacy libp2p Sync vs. Canonical QDNF `QSession`/`QStream`

QualiaDB maintains a clear boundary between its legacy transition sync carrier and its canonical native networking architecture:

| Aspect | Legacy Sync Compatibility (This Spec, `WCTS-0059`) | Canonical Native Fabric (`QDNF`, `WCTS-0055`) |
| :--- | :--- | :--- |
| **Transport** | libp2p over TCP + Noise + Yamux (`mDNS` + Kademlia) | Below-IP `QLink` + `QRoute` + `QSession`/`QStream` (`QSR` lookup) |
| **Peer Identity** | Transition `did:qi` peer binding (legacy frames carried `did:q42` / Ed25519) | **`did:qi:`** (`WCTS-0003`) + **`QECP-87`** (`Ed25519 + ML-DSA-87`) |
| **Cryptographic Profile** | Classical Noise + Ed25519 (excluded from PQ claims) | `qpr-pq-1` (`X-Wing` / `ML-KEM-768 + X25519`, `QECP-87`, `minima.rs` fail-closed) |
| **Storage Target** | Unified `.q42` v4 volumes (`WCTS-0012`) | Unified `.q42` v4 volumes + `.hmc` (`QBDL` v1, `WCTS-0020`) + candidate `.qnf` |
| **Role** | Local development & legacy IP/libp2p compatibility adapter | Target production peer runtime (`QPR`) |

Implementations MUST NOT advertise legacy `/qualia/crdt-sync/1.0.0` sessions as post-quantum conformant or as native below-IP QDNF conformance.

---

## 2. Protocol Identifier & Wire Framing (Implemented)

- **Stream Protocol ID:** `/qualia/crdt-sync/1.0.0`
- **Framing:** `4-byte big-endian unsigned length || encoded_parcel`
- **Codec (`p2p/protocol.rs::qcborld`):**
  - Emits self-identifying, magic-tagged, lossless **Q42-lexicon-compacted CBOR-LD** when a lexicon is active, falling back to plain `ciborium` CBOR only when decoding legacy non-CBOR-LD frames.
  - **Allocation note:** Current implementation builds an intermediate `ciborium::Value` map per frame (transient heap allocation); streaming zero-allocation CBOR-LD encoding remains a tracked engineering item.

---

## 3. Message Grammar (Implemented Surface)

```text
QualiaRequest =
    Handshake { credentials: bytes }
  | Sync { hop_count: u8, gatekeeper_token: Option<string>, target_shapes: string[] }

QualiaResponse =
    HandshakeAck { success: bool }
  | SyncAck { success: bool, message: string, blocks_sent: u64 }
```

### 3.1 `Handshake` & Peer Identity Transition

- **Live Legacy Layout:** 112-byte slices (`48-byte NQuin || 64-byte Ed25519 signature`) evaluated against the local trusted-group routing table.
- **Target v2 Peer Identity Rule:** Peer authentication MUST bind to a verified **`did:qi:`** controller instrument (`WCTS-0003`) inside a `qdb:EnumeratedIdentityState` (`EIS`), NEVER a `did:q42:` resource coordinate (`WCTS-0004` is strictly non-person entity/Chronicle addressing).

### 3.2 `Sync` & Shape Scoping

- Enforces the two-hop trust horizon (`hop_count <= 2`), checks `gatekeeper_token` capability presence, and scopes requests to `target_shapes` (mapping from `qapp.json` / `.qap` `required_shapes` and canonical `https://ns.civics.au/*` SHACL shapes).
- **Known Placeholder:** Current `daemon.rs` returns `blocks_sent: 42` as a stub counter; real `.q42` v4 block-range transfer and signed operation delivery belong to `p2p/sync_ops.rs` + QDNF `QSync` (`WCTS-0055`).

### 3.3 Canonical Semantic Parcel Context (`https://ns.civics.au/*`)

New semantic CBOR-LD sync metadata binds to canonical `https://ns.civics.au/*` contexts (replacing retired `https://webizen.org/ld/context/v1` and `did_q42` peer tags):

```json
{
  "@context": [
    "https://ns.civics.au/qualiadb/core#",
    "https://ns.civics.au/qualiadb/formats#"
  ],
  "@type": "qdb:SyncEnvelope",
  "peerInstrumentDid": "did:qi:zDgtiZgtgfbh7upfLB47yVTWLdSN4CcoaPHok9sew2BVu",
  "volumeFormat": "q42-v4",
  "targetShapes": ["https://ns.civics.au/qualiadb/core#EnumeratedIdentityStateShape"],
  "hopCount": 1
}
```

---

## 4. Relationship to `.q42` v4 & CRDT Semantics

- **Storage Format:** Synchronized graph blocks target unified **`.q42` v4** volumes with embedded `Q42LEX`, `BIDX`, and 5-field NQuin ECC (`WCTS-0012`). Legacy `.c.q42` volumes remain read-only decode-only; new seeds are unified `.q42` v4 only.
- **CRDT Semantics (`foundation/crdt.rs`):** Local Lamport-clock LWW resolution applies to commons graphs (`qp:`); sensitive/fiduciary WellFair domains (`wf:`, `WCTS-0007`) bypass automated LWW merging and require explicit human/fiduciary approval via `SuspendedTransactionQueue`.
- **Unfinished Replication Grammar:** `/qualia/crdt-sync/1.0.0` is CRDT-aware and shape-gated, not a complete replicated-operation log protocol. Full anti-entropy, causal deletion, and PQ-authenticated sync live in QDNF `QSync` (`WCTS-0055`).

---

## 5. Conformance & Security Boundaries

1. **No PQ Claim on Classical libp2p:** Noise + Ed25519 over TCP does NOT meet `WCTS-0030` or `minima.rs` PQ minima. Production confidential or fiduciary sync MUST migrate to QDNF `QSession` (`qpr-pq-1`).
2. **Fail-Closed Gatekeeping:** Malformed frames, `hop_count > 2`, or unverified credentials MUST terminate or reject the sync request without exposing local graph blocks.
3. **Zero External SDO Submission:** This working draft documents an internal compatibility carrier and is NOT queued for external IETF/W3C/OASIS submission.

---

## 6. References

- [`WCTS-0003` — `did-qi-method.md`](did-qi-method.md)
- [`WCTS-0012` — `q42-format-internal-draft.md`](q42-format-internal-draft.md)
- [`WCTS-0030` — `pqc-cryptographic-suite-standard.md`](pqc-cryptographic-suite-standard.md)
- [`WCTS-0055` — `qualia-decentralized-network-fabric/README.md`](qualia-decentralized-network-fabric/README.md)
- Code anchors: `crates/qualia-core-db/src/p2p/{swarm.rs,protocol.rs,routing.rs,sync_ops.rs}`, `foundation/crdt.rs`, `daemon.rs`.
