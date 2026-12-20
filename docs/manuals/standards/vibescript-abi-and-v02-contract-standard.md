# VibeScript `#![no_std]` Extension ABI (`vibescript-abi`), Tooling Manifest & VibeScript 0.2 REPL/Host Contract Standard

- **Spec ID:** `WCTS-0051`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:**
  - **Implemented:** `qualiaDB/crates/vibescript-abi/src/{lib.rs,sdk.rs,descriptor.rs,effects.rs,lifecycle.rs,memory.rs,qudt_units.rs,ui_vec_sdk.rs,identity.rs,version.rs}` (`#![no_std]`, zero-heap extension ABI, compile-time `SHA-256` `OntologicalContract::canonical_digest`, 6-stage `SentinelPolicyGate` lifecycle, 48 B `NQuin48`, 24 B `ResourceHandle`, allocation-free QUDT 3.5.3 `QUDT_UNITS`), `vibe-script/docs/extensions/tooling-manifest.md` (`vibescript-tooling-descriptor/1` deterministic JSON export, LSP `vibe/extensionManifest`, HTTP `GET /api/extensions`), pinned `vibe-0.1` / `vibe-host-0.1` runtime (`qualiaDB/crates/vibe`).
  - **Proposed:** **VibeScript 0.2** language dialect (`vibe-core-0.2`, `vibe-authoring-0.2`, `vibe-wasm-local-0.2`, `vibe-wasm-assisted-0.2`) and persistent REPL / live-edit / multi-submission host contract (`ecopunk/docs/planning/tech/{vibescript-0.2-specification.md,vibescript-0.2-repl-and-host-contract.md}`), plus fixing the upstream duplicate-`StableFuncId` registration probe noted in `tooling-manifest.md`.
- **Canonical Namespaces:** `https://ns.civics.au/vibescript/runtime#` (`vibe:`), plus ABI ontology predicates `https://qualiadb.org/schema/vibe#{hasPrecondition,hasPostcondition,preservesInvariant}`, `https://qualiadb.org/context/public`, and QUDT 3.5.3 `http://qudt.org/vocab/{unit,dimensionvector}/`
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`

---

## 1. Scope & Ownership Split

This specification defines:
1. The normative **`#![no_std]` zero-heap `vibescript-abi`** extension contract implemented in `qualiaDB/crates/vibescript-abi`.
2. The deterministic discovery-only **`vibescript-tooling-descriptor/1`** JSON export & LSP manifest (`mediaprophet/vibe-script`).
3. The **Proposed VibeScript 0.2** source-evaluated application, persistent REPL, and live-edit host contract (explicitly separated from pinned `vibe-0.1`).

**Canonical Ownership Boundary:** QualiaDB owns the language engine (`crates/vibe`) and extension ABI (`crates/vibescript-abi`). The sibling `vibe-script` repository supplies tooling (`vibe-tooling`, LSP, playground) importing `vibescript-abi` types directly — it defines NO alternate evaluator, provider algorithm, or authority engine.

---

## 2. `#![no_std]` `vibescript-abi` Extension Architecture (**Implemented**)

Reference crate: `qualiaDB/crates/vibescript-abi` (`#![no_std]`, zero heap allocations).

### 2.1 Self-Describing Descriptors & Compile-Time `OntologicalContract::canonical_digest` (`descriptor.rs`, `sdk.rs`)

- **`ProviderDescriptor::const_new(...)`:** Binds a `CanonicalIri` (UTF-8 IRI + verified FNV-1a 64-bit `q_hash`), `short_alias`, `ContractVersionAxes` (five independent `SemVer64` axes), `TargetProfileMask`, `&'static [SubNamespaceDescriptor]`, and `max_ontology_quins: u32`.
- **`FuncDescriptor::const_new(...)` / `const_new_with_async(...)`:** Declares `name`, `CanonicalIri`, `StableFuncId { sub_namespace_id, func_id }`, `&'static [ParamSpec]`, `output_kind: PrimitiveKind`, `required_output_elems: u32`, `EffectSet`, `DeterminismGuarantee`, `ReversibilityKind`, `ResourceEnvelope`, and `OntologicalContract`.
- **Compile-Time 32-Byte SHA-256 `OntologicalContract::canonical_digest`:** Pure `#![no_std] const fn` SHA-256 over an exact **82-byte little-endian domain-separated buffer** prefixed with `b"VS03CNTR"` covering `func_iri_hash`, packed `stable_id`, `schema_hash`, `effects`, `determinism`, `reversibility`, all `ResourceEnvelope` fields, and `(pre_span, post_span, inv_span)`.
- **Ontology `NQuin48` Helpers (`sdk.rs`):** `NQuin48::precondition`, `postcondition`, and `invariant` emit 5-field parity-sealed 48-byte quins over `VIBE_HAS_PRECONDITION_IRI`, `VIBE_HAS_POSTCONDITION_IRI`, and `VIBE_PRESERVES_INVARIANT_IRI` in `VIBE_PUBLIC_CONTEXT_IRI`.

### 2.2 Effects, Determinism, Reversibility, Envelopes & Target Profiles (`effects.rs`)

| Type | Normative Values / Fields |
| :--- | :--- |
| `EffectSet(u32)` | `PURE_COMPUTE` (`0`), `GRAPH_READ` (`1<<0`), `GRAPH_MUTATE` (`1<<1`), `HARDWARE_IO` (`1<<2`), `EXTERNAL_NET` (`1<<3`), `CRYPTO_VAULT` (`1<<4`), `TASK_SPAWN` (`1<<5`). |
| `DeterminismGuarantee` (`#[repr(u8)]`) | `DeterministicExact = 0`, `DeterministicTolerance = 1`, `NonDeterministicExternal = 2`. |
| `ReversibilityKind` (`#[repr(u8)]`) | `PureNoState = 0`, `StagedReversible = 1`, `CompensatingAction = 2`, `IrreversibleExternal = 3`. |
| `AsyncExecutionClass` (`#[repr(u8)]`) | `SynchronousBounded = 0`, `AsyncBoundedTask = 1` (encoded in `ResourceEnvelope::flags` bit `0`). |
| `ResourceEnvelope` (`#[repr(C)]`) | `{ max_ticks: u64, max_scratch_bytes: u32, max_vram_bytes: u32, max_output_bytes: u32, max_spawned_tasks: u16, flags: u16 }`. Tier-1 helper: `hot_zero_heap(max_ticks, max_output_bytes)`. |
| `TargetProfileMask(u16)` | `NATIVE_DESKTOP` (`1<<0`), `WASM_SANDBOX` (`1<<1`), `EDGE_EMBEDDED` (`1<<2`), `GPU_COMPUTE` (`1<<3`), `WEBGPU_WASM` (`1<<4`), `WEBGL2_WASM` (`1<<5`), `ALL_CPU`, `ALL_TRI_TARGET_3D`. |
| `ExecutionMode` (`#[repr(u8)]`) | `GovernedApplication = 0` (live Sentinel required, fail-closed `SentinelUnavailable`), `StandaloneDeveloper = 1`, `SimulatedGovernanceTest = 2` (`simulated = true`), `IntegratedGovernanceTest = 3`. |

### 2.3 Six-Stage Governed Execution Lifecycle & Deterministic Traps (`lifecycle.rs`)

Every extension call traverses six ordered stages (`FailureStage` `1..6`):
**`Register (1)` → `Prepare (2)` → `Admit (3)` → `Execute (4)` → `Validate (5)` → `CommitReceipt (6)`**.

- **Deterministic Zero-Alloc `VibeTrap` (`#[repr(u16)]`):**
  - `100..199` (`Register`): `RegistryCapacityExceeded`, `InvalidCanonicalIri`, `HashMismatch`, `DuplicateNamespaceIri`, `DuplicateShortAlias`, `DuplicateFunctionIri`, `DuplicateStableFuncId`, `HashCollisionDetected`, `IncompatibleVersionAxes`, `OntologyBudgetExceeded`, `InvalidOntologySpan`, `InvalidQuinParity`.
  - `200..299` (`Prepare`): `NamespaceNotFound`, `FunctionNotFound`, `VersionRequirementUnsatisfied`, `TargetProfileUnsupported`, `StaleRegistryGeneration`, `ContractDigestMismatch`.
  - `300..399` (`Admit`): `SentinelUnavailable`, `PolicyDenied`, `ExplicitDenyRule`, `AuthorityExpired`, `DelegationScopeMismatch`, `RevokedPolicyGeneration`, `EffectNotPermittedInMode`, `ResourceEnvelopeExceeded`, `PreconditionFailed`.
  - `400..499` (`Execute`): `ArityMismatch`, `TypeMismatch`, `SliceBoundsOverflow`, `SliceLengthMismatch`, `OutputBufferTooSmall`, `InvalidResourceHandleOwner`, `StaleResourceHandleGeneration`, `TickBudgetExhausted`, `NumericalDomainError`.
  - `500..599` (`Validate`/`CommitReceipt`): `PostconditionFailed`, `MidExecutionPolicyRevoked`, `ReceiptPersistenceFailed`, `StagingAbortRequired`.
- **`SentinelPolicyGate` Trait:** Enforces `is_controller_alive()`, `current_policy_generation()`, `admit_call(&AdmissionRequest) -> Result<AdmissionTicket, VibeTrap>`, `validate_post_execution(...)`, and `commit_receipt(&ExecutionReceiptHeader) -> Result<[NQuin48; 2], VibeTrap>`. **Fail-Closed Rule:** If `commit_receipt` returns `ReceiptPersistenceFailed`, the caller MUST abort all staged state mutations and withhold publication.
- **`ExecutionReceiptHeader::to_audit_nquins()`:** Seals the receipt header deterministically into two 5-field parity-valid `NQuin48` records.

### 2.4 Zero-Heap Memory Views, Handles & QUDT 3.5.3 Unit Normalization (`memory.rs`, `qudt_units.rs`)

- **`NQuin48([u64; 6])` (`#[repr(C, align(16))]`, 48 bytes):** Exact 5-field XOR parity `parity == subject ^ predicate ^ object ^ context ^ metadata`.
- **`ResourceHandle` (`#[repr(C)]`, 24 bytes, align 8):** Generational, provider-scoped opaque handle (`owner_provider_hash`, `kind`, `flags`, `generation`, `slot`, `reserved`); `validate()` rejects owner/kind mismatch (`InvalidResourceHandleOwner`) or zero/stale generation (`StaleResourceHandleGeneration`).
- **`BorrowedSliceView` & `CallerOutputSlice`:** Typed over 11 `PrimitiveKind` variants (`U8`, `I32`, `U32`, `I64`, `U64`, `F32`, `F64`, `Bool`, `NQuin48`, `ResourceHandle`, `Utf8Bytes`), enforcing finite-float checks (`read_finite_f64`/`f32` → `NumericalDomainError`) and bounds checks (`SliceBoundsOverflow`, `OutputBufferTooSmall`).
- **Allocation-Free QUDT 3.5.3 Normalization (`qudt_units.rs`):** Static `QUDT_UNITS: &[QudtUnit]` table mapping SI and engineering unit codes (`M`, `PA`, `HZ`, `N-M`, `MilliM`, `NanoM`, `KiloGM`, `K`, `DEG_C`, `EV`, `J`, `M-PER-SEC`, `MebiBYTE`, …) to canonical QUDT IRIs, dimension vectors (`A0E0L1...`), and bit-exact `f64` conversion multipliers.

---

## 3. Deterministic Tooling Descriptor Export (`vibescript-tooling-descriptor/1`) (**Implemented**)

Reference specification: `vibe-script/docs/extensions/tooling-manifest.md`.

- **Surfaces:** CLI `cargo run -p vibe-tooling --locked`, LSP custom request `vibe/extensionManifest` (advertised in `capabilities.experimental`), and HTTP `GET /api/extensions`.
- **Discovery-Only Boundary:** Emits `discovery_only: true`, `authorization: not_assessed`, and `digest_verification: unverified_provider_declaration`. Never registers providers, grants authority, or proves runtime target availability. Unknown schema versions MUST NOT be interpreted as v1.
- **Canonical Serialization & SHA-256 Digest:** Compact UTF-8 JSON (no BOM, no whitespace, no trailing newline) with object keys sorted recursively by UTF-8 byte order; sub-namespaces sorted ascending by `sub_id`; functions sorted ascending by packed `StableFuncId`; parameters and `NQuin48` records preserve declared order; zero floating-point values; 64-bit quantities formatted as 16-digit lowercase hex; 32-byte digests as 64 lowercase hex digits. `tooling_manifest_sha256` hashes strictly `manifest` (excluding envelope and CLI newline).
- **Bounded Cold Limits:** Max `16,384` combined records, `8,192` UTF-8 bytes per text field, `1,048,576` combined declared text bytes, `16` nesting levels, `16,384` container entries, `8,388,608` emitted bytes. Any failure discards partial buffers (`ExportError`).
- **Known Open Gap:** Independent duplicate-`StableFuncId` probe currently reproduces an upstream registration failure in QualiaDB (distinct names/IRIs sharing a `StableFuncId`) — tracked for upstream repair.

---

## 4. VibeScript 0.2 Persistent REPL & Native Host Contract (**Proposed**)

Reference specifications: `ecopunk/docs/planning/tech/{vibescript-0.2-specification.md,vibescript-0.2-repl-and-host-contract.md}`.

> **Maturity Boundary:** VibeScript 0.2 is a **proposed candidate dialect**, NOT yet released. Pinned `vibe-0.1` / `vibe-host-0.1` packages retain their existing semantics and MUST NOT silently acquire 0.2 behavior.

### 4.1 Core 0.2 Candidate Profiles & Source-Evaluated Model

- **Zero Per-Script Build Step:** Editing or running `.vibe` source MUST execute via **source → parse → resolve/type/effect/budget check → checked AST → evaluate** without compiling Rust, invoking Cargo, generating WASM, or using Node/V8/JS translation. Bytecode is an optional optimization preserving AST semantics (never retrying partially-executed effectful code across engines).
- **Four Candidate Profiles:** `vibe-core-0.2`, `vibe-authoring-0.2` (required for native Poet production-readiness claims), `vibe-wasm-local-0.2`, and `vibe-wasm-assisted-0.2`.
- **0.2 Type & Lexical Refinements:** Strict UTF-8 NFC identifiers (`XID_Start`/`XID_Continue`, `<= 255` scalars, rejecting BiDi controls), explicit `bool` conditions (retiring 0.1 truthiness), `Option<T>`/`Result<T, E>` distinct from `null`, `Quantity` dimensional unit safety (never summing minutes and currency), ordered effect hierarchy `Pure < Hot < Cold < Async < External`, and typed opaque handles (`Quin`, `SpeciesRef`, `AssetRef`, `TensorRef`, `GeometryRef`, `FieldRef`, `MaterialRef`, `Future<T>`, `Stream<T>`, unforgeable `Receipt`).

### 4.2 Persistent Multi-Submission REPL, Live Edits & Recovery

- **Three Explicit Submission Modes:** `expression` (`= expr` or parser-inferred bare expression), `program`, and `module`. Parser returns `Complete`, `Incomplete` (retains multiline buffer), or `Invalid` with spans.
- **Persistent Revisioned Sessions:** Bindings, named functions, enums, imports, cells, and hooks survive subsequent submissions. Explicit replacement produces a versioned migration; incompatible replacements fail cleanly while preserving prior accepted source. On failed checks/transactions, tentative local changes are discarded while any already-committed external effect retains its receipt (never silently rerun).
- **Proposed Host REPL Commands:** `:help`, `:type`, `:env`, `:capabilities`, `:jobs`, `:cancel`, `:history`, `:load`, `:save`, `:checkpoint`, `:reset`, `:quit` (host UI commands, not language keywords).
- **Live-Edit Safety & Multi-Contributor Checkpoints:** Candidate edits parse/check off the active event path and swap atomically at a safe activation boundary without resetting artist selection, camera, or pending reviews; concurrent edits reconcile via expected revisions without silent latest-wins overwrite.

---

## 5. Conformance Checklist

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `VABI-CONF-01` | `#![no_std]` `vibescript-abi` passes 48 B `NQuin48` 5-field parity, 24 B `ResourceHandle` generational checks, compile-time `VS03CNTR` SHA-256 `canonical_digest`, and finite-float slice guards. | Implemented |
| `VABI-CONF-02` | `SentinelPolicyGate` enforces fail-closed 6-stage lifecycle (`Register..CommitReceipt`), rolling back staged mutations on `ReceiptPersistenceFailed`. | Implemented |
| `VABI-CONF-03` | `vibe-tooling` emits canonical `vibescript-tooling-descriptor/1` JSON + SHA-256 with `discovery_only: true` and bounded cold limits. | Implemented (upstream duplicate-`StableFuncId` fix open) |
| `VABI-CONF-04` | VibeScript 0.2 persistent REPL, live-edit migration, and `vibe-authoring-0.2` native Poet operational demonstration. | Proposed |
