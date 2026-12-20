# Webizen Fiduciary Application Protocol

- **Spec ID:** `WCTS-0057`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `Aether`, `vibe-script@main`, `license@main`
  - **Implemented:** 48-byte `NQuin` substrate & 42 MiB Prolog Sentinel (`crates/qualia-core-db/`); `did:qi` + `QECP-87` (`Ed25519 + ML-DSA-87`, `did_qi/qecp.rs`); full PQC suite (`crypto/network/`, `WCTS-0030`); `EnumeratedIdentity` & SHACL validator (`qualia-client-core/src/directory_user_ontology.rs`, `qualia-mcp/src/tools/shacl.rs`); VibeScript 0.1 core runtime (`crates/vibe/`); `PC-PAYDOWN-1.0` Two-Pathway Gate (`mediaprophet/license/src/paydown_gate.py`) and `CommonsObligation` (`bundle/cbor_ld_manifest.rs`); v1.9 `webizen:InformaticsFiduciary` & `qctx:*` ontologies (`core-ontologies/v19-*.n3`).
  - **Proposed:** Complete Aether native `webizen-os-shell` fiduciary mediation UI, automated neurosymbolic inference steering hooks over governed Etalon inference sessions (`WCTS-0043`), and full QDNF `QSession` social-graph replication (`WCTS-0055`).
- **Canonical Namespaces:** `https://ns.civics.au/webizen/fiduciary#` (`webizen:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/relations#` (`qrel:`), `https://ns.civics.au/qualiadb/infosphere-layers#` (`qctx:`), `https://ns.civics.au/qualiadb/tool-modality#` (`qtool:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / Finite-Recoupment Permissive Commons (`PC-PAYDOWN-1.0`, free for natural persons).

> **Architectural Revision Note (v1.0.0):** This specification supersedes the pre-`0.0.41` vision draft. It **retires** the JavaScript browser extension (`window.webizen`) bridge, Lightning Network micropayment rails, and Proof-of-Work "Sleep-Cycle Assembly" compute bounties, grounding Webizen in **Aether native RSX + VibeScript**, **`webizen:InformaticsFiduciary`**, the **Four-Way EIS Identity Firewall**, **CNSA 2.0 `QECP` PQC**, and **`PC-PAYDOWN-1.0`**.

---

## 1. Role & Fiduciary Architecture

The **Webizen Protocol** is the Layer 1 human-centric relational and fiduciary protocol operating over the Layer 2 QualiaDB continuum substrate (`WCTS-0001` §1.1). While QualiaDB supplies the deterministic 48-byte `NQuin` engine, 42 MiB Prolog Sentinel, RDFS/SHACL/N3Logic verifiers, and `.hmc`/`.q42`/`.qap` containers, Webizen governs:

1. Local **`webizen:InformaticsFiduciary`** stewardship bound exclusively to the natural person (or consenting guardian/community charter);
2. Contextual identity projection under the **Four-Way EIS Firewall** (§2);
3. Native application scripting and capability mediation via **Aether** + **VibeScript** (§3);
4. Post-quantum peer trust and social-graph evaluation via **`did:qi`** + **`QECP-87`** (§4); and
5. Fair-terms commons governance under **`PC-PAYDOWN-1.0`** and **`odrl:Policy`** (§5).

---

## 2. Four-Way Identity Firewall (`EIS` = `EnumeratedIdentityState`)

Webizen rejects flat platform-owned "user accounts" and never collapses a living person into a keypair, DID, or login tag. All identity operations enforce the normative four-way decomposition (`WCTS-0001` §4):

1. **`qdb:InalienableHumanNature`:** Living personhood and human dignity (UDHR, ICCPR, ICESCR, CRC, CRPD). Never `owl:Thing`, never linked via `owl:sameAs` to accounts, devices, or DIDs.
2. **`qdb:CohortSamenessAttribute`:** Time-bounded qualitative affiliations or roles during $\Delta t$ (`qrel:sharesCohortAttribute`).
3. **`qdb:EnumeratedIdentityState` (`EIS`):** The sole valid technical state definition of identity:
   $$\text{EIS}(a, C, \Delta t) = \langle \{id_1, \dots, id_k\}_{\text{crypto}}, \{D_1, \dots, D_m\}_{\text{entity}}, J_{\text{fiduciary}} \rangle$$
   Enforced fail-closed by `qdb:EnumeratedIdentityStateShape`: $\ge 2$ cryptographic `qdb:IdentifierInstrument`s, $\ge 1$ entity-centric dataset, local `webizen:InformaticsFiduciary` stewardship, and zero `commercialPlatformOwner`.
4. **`qdb:IdentifierInstrument`:** Pairwise/contextual `did:qi:` instruments (`WCTS-0003`), hardware/biometric `BioSeal` anchors (`WCTS-0006`), or verifiable credentials linked strictly via directional `qrel:identifiesViaInstrument`.

### 2.1 The Cryptographic Address Book & Subjective/Objective Evaluation

The local Address Book is the human-curated trust boundary for social-graph inference:
- Adding a peer's pairwise `did:qi:` instrument authorizes the local Sentinel to include that peer's signed objective assertions within scoped `qctx:InfosphereLayer` frames.
- Removing or revoking a peer severs their assertions from active resolution without rewriting historical evidence logs.
- Contextual identity resolution is evaluated dynamically over `(subject, context_layer, time_interval)` rather than exposing a single static global identifier.

---

## 3. Native Host Surface: Aether + VibeScript (Retiring `window.webizen`)

Human-centric applications do **not** run through an injected JavaScript `window.webizen` DOM extension.

- **Native GUI & Host Mediation (`WCTS-0052`):** Host shells (`webizen-os-shell`, Poet, WellFair) render natively through **Aether** (`packages/native` + **Etalon** GPU) and mediate capabilities explicitly via the local `webizen:InformaticsFiduciary` runtime.
- **Application Scripting (`WCTS-0050`, `WCTS-0051`):** Application logic is authored in **VibeScript** (`.vibe`) with explicit `requires [ capability(...) ]` manifests, effect classes (`pure`/`hot`/`cold`/`async`/`effect`), bounded gas/memory limits, and zero ambient authority.
- **Old-Web Compatibility Isolation (`WCTS-0053`):** Traditional HTML/CSS/JS websites are viewed strictly inside the **Webizen Web Browser** Qap running the MPL-2.0-isolated **Chora** sibling worker (`aether-chora-bridge-protocol`). Old-web pages NEVER hold ambient access to personal vaults, `QECP` signing keys, or `/personhood` graphs; any privileged interaction requires an explicit host-authorized bridge prompt.
- **Sanctuary Mode:** When engaged, the native node severs external access to sensitive personal and `wf:` (WellFair) paths (`WCTS-0007`) and enforces local-only fiduciary custody.

---

## 4. Post-Quantum Custody & Network Transport

1. **CNSA 2.0 `QECP` Cryptography (`WCTS-0030`):**
   - Controller authentication and assertion signing use **`QECP-87` (`Ed25519 + ML-DSA-87`)** (`did_qi/qecp.rs`).
   - Session key establishment uses hybrid **`X-Wing` (`ML-KEM-768 + X25519`)** or CNSA 2.0 **`ML-KEM-1024 + X25519`** (`crypto/network/hybrid_kem/`).
   - Multi-recipient sealed objects use **RFC 9180 PQ-HPKE** (`crypto/network/hpke_pq/`) and **PQ-COSE** (`crypto/network/cose/`).
   - Secret keys never sit in untrusted browser memory; hardware/enclave custody (`key_provider`) and `ZeroizeOnDrop` are mandatory.
2. **Native Networking (`WCTS-0055`):**
   - Canonical peer sync and social networking target **QDNF** (`QLink` / `QRoute` / `QSession` / `QSync`, below-IP native fabric).
   - Legacy libp2p sync (`WCTS-0059`) and WebTorrent `.q42` v4 distribution remain strictly optional transition carriers gated by `FLAG_PERMISSIVE_COMMONS` and metered-bandwidth controls (Adaptive Network Harness: leech-only on metered links).

---

## 5. Fair-Terms Commons Governance (`PC-PAYDOWN-1.0` & ODRL)

This protocol retires Lightning micropayments and Proof-of-Work sleep-cycle mining bounties. Economic fairness and contributor compensation are governed by **`PC-PAYDOWN-1.0`** (`WCTS-0031`, implemented in `mediaprophet/license/src/paydown_gate.py` and `bundle/cbor_ld_manifest.rs::CommonsObligation`):

1. **Two-Pathway Gate:**
   - **Natural Persons & Qualifying Humanitarian Use:** `$0` personal access — no mandatory wallet, no automatic personal debt, no behavioral-data or advertising barter.
   - **Commercial / Incorporated Use:** Contributes toward a transparent, finite, audited production recoupment pool (`production_cost_cents`, `roi_cap_percent`, `accumulated_pool_cents`).
2. **Terminal Discharge (`perpetual_fees_prohibited = true`):** Once `accumulated_pool_cents >= target_cap`, `CommonsObligation::is_discharged()` sunsets commercial fees permanently to `$0 PermissiveCommonsDischarged`.
3. **ODRL Enforcement:** Rights, duties, and `qtool:PurposeLimitationCharter` clauses serialize as `odrl:Policy` graphs bound to `.hmc` Chronicles, `.qap` containers, and `qinst:SemanticInstrument` releases (`WCTS-0032`).
4. **No PoW Waste:** Compute participation in cooperative swarms uses typed, audited `civics:SemanticUnit` / joule-and-second resource accounting (`WCTS-0055` `finite-project-compensation.md`) — never artificial proof-of-work hashing.

---

## 6. Neurosymbolic Context Steering & WellFair (`wf:`) Tri-Party Access

### 6.1 Epistemic & Infosphere Context Grounding

When a local user invokes an AI assistant or governed Etalon inference session (`WCTS-0043`), the Webizen fiduciary supplies explicit `qctx:InfosphereLayer` frames (time epoch, geographical/cultural vernacular, jurisdictional layer, and `qtool:PurposeLimitationCharter` bounds) and verifies outputs via deterministic RDFS/SHACL/N3Logic checks (`verify-graph` / `Inference.verify_turn`) rather than trusting opaque probabilistic text as ground truth.

### 6.2 Bifurcated CRDT & WellFair (`wf:`) Fiduciary Access (`WCTS-0007`)

- **Commons Graphs (`qp:`):** May use deterministic Lamport-clock LWW merging (`foundation/crdt.rs`).
- **WellFair Sensitive Domains (`wf:` — health, disability, social work, legal, family):** Bypass automated multi-agent LWW merging entirely. Updates queue into `SuspendedTransactionQueue` and require explicit human/guardian authorization through the native Aether fiduciary prompt, with tiered disclosure and traceability (`WCTS-0007`, `WCTS-0022`).

---

## 7. Open Directives (Tracked for Post-1.0 Evolution)

1. **Epoch Compaction & Revocation Propagation:** Deterministic physical erasure and tombstone compaction when an author revokes a previously shared subjective inference across distributed QDNF cells.
2. **M-of-N Guardianship Recovery UX:** Native Aether recovery workflows over `crypto/network/threshold_pq/` for children, elders, and incapacitated persons.
3. **Cross-Node `PC-PAYDOWN-1.0` Ledger Reconciliation:** Multi-cell atomic pay-down receipts aligned with `WCTS-0055` `finite-project-compensation.md`.

---

## 8. References

- [`WCTS-0001` — `human-centric-nomenclature.md`](human-centric-nomenclature.md)
- [`WCTS-0003` — `did-qi-method.md`](did-qi-method.md)
- [`WCTS-0007` — `wellfair-fiduciary-vault-standard.md`](wellfair-fiduciary-vault-standard.md)
- [`WCTS-0030` — `pqc-cryptographic-suite-standard.md`](pqc-cryptographic-suite-standard.md)
- [`WCTS-0031` — `pc-paydown-licensing-standard.md`](pc-paydown-licensing-standard.md)
- [`WCTS-0050` — `vibescript-core.md`](vibescript-core.md)
- [`WCTS-0052` — `aether-native-ui-chora-bridge-standard.md`](aether-native-ui-chora-bridge-standard.md)
- [`WCTS-0055` — `qualia-decentralized-network-fabric/README.md`](qualia-decentralized-network-fabric/README.md)
