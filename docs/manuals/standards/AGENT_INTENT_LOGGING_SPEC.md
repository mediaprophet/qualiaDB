# Agent Intent Semantic Logging Specification

- **Spec ID:** `WCTS-0060`
- **Version:** `2.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** 48-byte `NQuin` substrate & `.q42` v4 volumes (`crates/qualia-core-db/src/q42/volume/`); `did:qi` + `QECP-87` (`Ed25519 + ML-DSA-87`, `did_qi/qecp.rs`); logic engines (`modalities/logic/{n3logic,temporal_ltl,epistemic_logic,defeasible_logic,deontic_logic,paraconsistent}.rs`, `modalities/spatio_temporal.rs`); coordination ISA `0x70–0x72` (`governance/coordination.rs`); v1.9 `qtool:*` and `qqualia:*` vocabularies (`core-ontologies/v19-*.n3`).
  - **Proposed:** Automated native Rust intent-log ingestion daemon (retiring ad-hoc PowerShell scripts), persistent sub-graph lock lease manager (`OP_INTENT_LOCK` / `OP_NAMESPACE_LOCK`), and live `SuspendedTransactionQueue` escrow routing across multi-agent swarms.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/tool-modality#` (`qtool:`), `https://ns.civics.au/qualiadb/relational-qualia#` (`qqualia:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/relations#` (`qrel:`), `https://ns.civics.au/webizen/fiduciary#` (`webizen:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Architectural Purpose & Supportive Tool Modality

To guarantee that multi-agent tool actions, code edits, and reasoning proposals remain transparent, auditable, and subordinate to human judgment, QualiaDB requires agent session logs to be semantically ingestible into 48-byte **NQuin** `.q42` v4 volumes.

Every participating software agent is classified strictly as a **`qtool:SupportiveInstrument`** (`WCTS-0001` §6.2) bound by:
- **`qtool:PurposeLimitationCharter`** (`rdfs:subClassOf odrl:Policy`) declaring `qtool:mandatedPurposeScope`;
- **`qtool:disclosedAgentInvolvement`** (`prov:actedOnBehalfOf`) forbidding undeclared shadow coaching or provocation-based extraction; and
- **`qqualia:*` non-extractive boundaries** prohibiting behavioral surveillance or coercion over human contributors.

---

## 2. Portable Ingestion Pipeline

Intent ingestion operates relative to the workspace or vault root (`<workspace>/agent-intents/` — never hardcoded OS-specific paths or shell scripts):

1. **Phase 1 — Raw Sieve (`agent-intents/raw-logs/`):** Session transcripts exported as UTF-8 JSONL named `YYYYMMDD_HHMM_agent_<did_qi_short>_session.jsonl`.
2. **Phase 2 — Semantic Annotation:** Prepend a normative N3/Turtle **Semantic Header** ([`SEMANTIC_HEADER_SCHEMA.md`](SEMANTIC_HEADER_SCHEMA.md), `WCTS-0060b`) declaring the **Six Vectors of Transparency**, `qtool:PurposeLimitationCharter`, `qtool:disclosedAgentInvolvement`, and `logic_bindings`.
3. **Phase 3 — Native Compilation (`agent-intents/compiled/`):** Native QualiaDB ingestion tooling validates the header via RDFS/SHACL/N3Logic, verifies the **`QECP-87`** signature against the agent's **`did:qi:`** instrument, and emits a `.q42` v4 volume (plus optional `.qar` cold-archive copy for evidentiary retention, `WCTS-0021`).

---

## 3. The Six Vectors of Transparency

Every Semantic Header MUST declare six vectors (exact N3 syntax in `WCTS-0060b`):

1. **Vector 1 — Who (Fiduciary Identity Resolution):**
   - Agent instrument: ephemeral/delegated **`did:qi:`** (`qdb:IdentifierInstrument`) signed with **`QECP-87` (`Ed25519 + ML-DSA-87`)**, linked via `qrel:identifiesViaInstrument` and `prov:actedOnBehalfOf` to the authorizing human principal's **`qdb:EnumeratedIdentityState` (`EIS`)** (retiring legacy `did:q42:root` + Ed25519-only).
   - Explicitly asserts `qtool:disclosedAgentInvolvement true` and binds a `qtool:PurposeLimitationCharter`.
2. **Vector 2 — When (Temporal Origin):** ISO-8601 UTC timestamp / Unix epoch mapped through `modalities/spatio_temporal.rs` (Allen interval algebra).
3. **Vector 3 — Why (Task Provenance & Resource Bid):** Unique Task URI linked to `OP_RESOURCE_DECLARATION` (`0x71`) and `qtool:mandatedPurposeScope`.
4. **Vector 4 — What (Action Parcel Digest):** Cryptographic digest (`SHA-256` / `SHA-384`) of the state transition **parcel** (diff, assertion set, or output manifest).
5. **Vector 5 — Where (Graph State Dependency):** `T-0` Lamport clock or `.q42` v4 volume root digest at execution start.
6. **Vector 6 — Cost (Resource Expenditure):** Actual tokens, API calls, joules, and **Etalon** GPU/CPU compute cycles expended, compared against Vector 3.

---

## 4. Conflict Resolution & Fiduciary Escrow Statuses

- `STATUS_COMPLETED` — Verified execution committed cleanly.
- `STATUS_LOCKED` — Intent NQuin holds an active time-bounded sub-graph lease.
- `STATUS_ABORTED_COST_OVERRUN` — Telemetry exceeded 110% of Vector 3 bid; NQuins quarantined in `SuspendedTransactionQueue`.
- `STATUS_ABORTED_TIMEOUT` — Temporal lease expired before final execution NQuin arrived.
- `STATUS_CONTESTED` — Divergent agent transitions quarantined via paraconsistent isolation for human review.

---

## 5. Multi-Modal Logic Dispatcher & Hardware Gating

Before emitting `.q42` v4 blocks, the dispatcher evaluates declared `logic_bindings`:
- **N3Logic (`n3logic.rs`):** Rule-based routing and implication checks.
- **Temporal LTL (`temporal_ltl.rs`):** Lease windows and causal `T-0` ordering.
- **Epistemic (`epistemic_logic.rs`):** Verifies required briefing context was read prior to mutation.
- **Defeasible (`defeasible_logic.rs`):** Evaluates verifiable external exceptions (e.g., documented outage) for human review.
- **Deontic (`deontic_logic.rs`):** Enforces human-rights alignment, ensuring synthetic `qtool:SupportiveInstrument` processes never supersede natural persons or breach `qqualia:*` dignity guardrails.
- **Paraconsistent (`paraconsistent.rs`):** Isolates contradictory claims without logical explosion.
- **Hardware Gating:** GPU compute offloads route exclusively through **Etalon** (`etalon` / `anvil` capability profile, `WCTS-0040`, `WCTS-0041`). Absent hardware (such as an offline QPU) fails closed with `HardwareUnavailable`.

---

## 6. Semantic Sub-Graph Locking (Pessimistic Concurrency)

- **Granular (`OP_INTENT_LOCK`)** and **Namespace (`OP_NAMESPACE_LOCK`)** Intent NQuins reserve disjoint edit ownership before mutation, backed by finite TTL leases (`temporal_ltl.rs`) and append-only audit history.
- Active locks return `ERROR_NODE_LOCKED` on colliding write attempts while preserving read-only visibility.

---

## 7. References

- [`WCTS-0001` — `human-centric-nomenclature.md`](human-centric-nomenclature.md)
- [`WCTS-0003` — `did-qi-method.md`](did-qi-method.md)
- [`WCTS-0030` — `pqc-cryptographic-suite-standard.md`](pqc-cryptographic-suite-standard.md)
- [`WCTS-0060a` — `MULTI_AGENT_PROTOCOL.md`](MULTI_AGENT_PROTOCOL.md)
- [`WCTS-0060b` — `SEMANTIC_HEADER_SCHEMA.md`](SEMANTIC_HEADER_SCHEMA.md)
