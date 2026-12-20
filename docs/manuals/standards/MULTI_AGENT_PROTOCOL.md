# Human-Centric Multi-Agent Supportive Coordination Protocol

- **Spec ID:** `WCTS-0060a`
- **Version:** `2.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Companion *(Companion to `WCTS-0060`)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`
  - **Implemented:** Coordination operand-stack VM (`0x70–0x72`, `OP_PUSH_U64 = 0x7F`), expiry gate, anti-usury 110% circuit breaker, fidelity/efficiency arithmetic, and `compute_priority` sliding-window weighting law in `crates/qualia-core-db/src/governance/coordination.rs`; `did:qi` + `QECP-87` verification (`did_qi/qecp.rs`); v1.9 `qtool:SupportiveToolSuitabilityShape` & `qtool:PurposeLimitationCharter` (`core-ontologies/v19-shacl-shapes.n3`).
  - **Proposed:** Host-side seam wiring connecting `verify_root_delegation` to the `QECP-87` key-provider enclave, live `SuspendedTransactionQueue` escrow yields, automatic performance-credential minting into `.q42` v4 volumes, and Etalon scheduler routing in `daemon_swarm.rs`.
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/tool-modality#` (`qtool:`), `https://ns.civics.au/qualiadb/relational-qualia#` (`qqualia:`), `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/webizen/fiduciary#` (`webizen:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Supportive Instrumentality & Fiduciary Agency (`did:qi` + `QECP-87`)

Multi-agent coordination in QualiaDB binds every synthetic agent strictly as a **`qtool:SupportiveInstrument`** validated by **`qtool:SupportiveToolSuitabilityShape`** (`WCTS-0001`, `WCTS-0002`):

- **Human Principal Authority:** The natural person (or authorized fiduciary/guardian charter) holds root controller keys inside their local `webizen:InformaticsFiduciary` vault (`qdb:EnumeratedIdentityState`).
- **Time-Bounded Agent Delegation (`did:qi:` + `QECP-87`):** Synthetic agents receive ephemeral, scope-limited **`did:qi:`** instruments signed via **`QECP-87` (`Ed25519 + ML-DSA-87`)** (`WCTS-0003`, `WCTS-0030`) bound to a `qtool:PurposeLimitationCharter` and explicit `qtool:disclosedAgentInvolvement`.
- **Asymmetry of Authority:** Synthetic agents propose inspectable options and diffs; they NEVER hold moral title, override human discretion, or harvest `qqualia:*` context into behavioral scores.
- **Identity Quin Projection (Hot Path):**
  - `Subject`: `q_hash(agent_did_qi)`
  - `Predicate`: `OP_AUTHORIZATION_GRANT` (`0x70`)
  - `Context`: `q_hash(delegating_fiduciary_did_qi)`
  - `Metadata`: Unix epoch delegation expiry

---

## 2. Semantic Shared Context Graph & Briefing Gate

Before mutating workspace or graph state, an agent MUST submit a `SemanticBriefing` intent against the current `.q42` v4 graph snapshot:
- **Append-Only State Transitions:** Destructive overwrites without authorization are forbidden; mutations submit signed transition **parcels**.
- **Paraconsistent Conflict Escrow:** Divergent `Object` digests for the same `(Subject, Predicate)` route both intents to `SuspendedTransactionQueue` for human review.

---

## 3. Transparent Resource Economics (Anti-Usury Layer on Etalon)

Runaway recursion and extractive token/compute expenditure are bounded via upfront **Resource Declarations** enforced before touching **Etalon** GPU/compute or WASM pipelines:

- **Resource Declaration Quin (`OP_RESOURCE_DECLARATION`, `0x71`):**
  - `Subject`: `q_hash(task_id)`
  - `Predicate`: `OP_RESOURCE_DECLARATION` (`0x71`)
  - `Object`: `expected_token_ceiling` (inline integer tag `0b001 << 60`)
  - `Metadata`: maximum logical compute cycles permitted
- **Hardware Circuit Breaker (110% Cap):** Exceeding 110% of `expected_token_ceiling` triggers `ERROR_USURY_LIMIT_EXCEEDED`, freezing the execution frame and yielding it to `SuspendedTransactionQueue`.

---

## 4. Proportional Performance Weighting (`governance::coordination::compute_priority`)

Post-execution performance credentials (`OP_PERFORMANCE_RATING`, `0x72`, privileged to Sentinel only) record **Fidelity**, **Efficiency**, and **Collaboration** without turning single honest errors into permanent lockouts:

- **Fidelity Faults (Proportional Decay with Redemption Floor):** `priority = PRIORITY_BASE * (1/2)^(faults_in_window)`, floored at `PRIORITY_FLOOR` so a single transient miss can recover.
- **Usury / Budget Over-Burn (Bright Line):** Deliberate or unchecked burn past declared ceilings triggers immediate hard quarantine (`priority = 0`) and `safeguard_halt`.
- **No Human Behavioral Scoring:** `OP_PERFORMANCE_RATING` applies strictly to synthetic `qtool:SupportiveInstrument` software processes — NEVER to natural persons or `qqualia:*` relational records.

---

## 5. Coordination Opcode VM Semantics (`0x70–0x7F`, Implemented Core)

Implemented and unit-tested in `crates/qualia-core-db/src/governance/coordination.rs` (zero-heap fixed-depth operand stack, collision-free from Sentinel deontic opcodes `0x50–0x53`):

- **`0x70` — `OP_AUTHORIZATION_GRANT`:** Stack `[Agent_DID_Hash, Fiduciary_Root_DID_Hash, Expiry_Epoch]`. Checks expiry (`ERR_GRANT_EXPIRED`) and verifies `QECP-87` delegation proof (`ERR_UNAUTHORIZED_ACTOR`).
- **`0x71` — `OP_RESOURCE_DECLARATION`:** Stack `[Task_ID_Hash, Token_Ceiling, Max_Clock_Cycles]`. Arms the 110% anti-usury and Etalon/WASM cycle circuit breakers; yields to `SuspendedTransactionQueue` on `ERR_INSUFFICIENT_GLOBAL_RESOURCES`.
- **`0x72` — `OP_PERFORMANCE_RATING` (Privileged):** Stack `[Agent_DID_Hash, Declared_Tokens, Actual_Tokens_Burned, Validation_Boolean]`. Computes fidelity/efficiency and mints the signed performance NQuin; rejects non-privileged callers.
- **`0x7F` — `OP_PUSH_U64`:** Pushes immediate `u64` operand onto the bounded stack.

---

## 6. References

- [`WCTS-0001` — `human-centric-nomenclature.md`](human-centric-nomenclature.md)
- [`WCTS-0060` — `AGENT_INTENT_LOGGING_SPEC.md`](AGENT_INTENT_LOGGING_SPEC.md)
- [`WCTS-0060b` — `SEMANTIC_HEADER_SCHEMA.md`](SEMANTIC_HEADER_SCHEMA.md)
- Code anchor: `crates/qualia-core-db/src/governance/coordination.rs`.
