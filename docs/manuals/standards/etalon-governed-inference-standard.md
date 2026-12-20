# Etalon Governed Inference, Retained Model Byte Leases, Delta Codecs & Tentative Transactions Standard

- **Spec ID:** `WCTS-0043`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:**
  - **Implemented:** `etalon/crates/etalon-inference-contract` (`artifact::{DeveloperArtifactSession, GovernedArtifactSession, AcceptedArtifact}`), `etalon/crates/etalon-model-io` (`lease::ModelLease`, `LeaseLimits`, `snapshot::Snapshot`, `bundle_digest`, `ModelPart` — 49 tests verified on Windows NTFS), `etalon/crates/etalon-model` (dependency-free `#![no_std]` container metadata + `ggml` feature 13-format row codecs — 73 tests), `etalon/crates/etalon-inference-kernel` (dense CPU transformer `dense_cpu`, Q4_K, paged GQA scalar attention, `moe::routing`, `moe::nvfp4`, `recurrent::gated_deltanet` — 59 tests), `etalon/crates/etalon-inference` (`runtime::{budget, kv::paged, kv::prefix, dense_transaction::propose_dense}` `PendingDense` — 36 tests), `qualiaDB` `inference/operator_package/{lossless_tile.rs,delta_dist.rs}` (`Raw`, `SharedRef`, `XorDelta`, `SplitFloat16`).
  - **Proposed:** Non-Windows OS writer-excluding lease backends (currently returns `UnsupportedPlatform` on non-Windows), GPU/SSM/recurrent/physical-paged-KV transactional rollback beyond full-workspace dense CPU undo, full live QualiaDB host verifier cutover and replacement-output delivery qualification, and dtype `158` CPU row decoding.
- **Canonical Namespaces:** `https://ns.civics.au/etalon/compute#` (`etalon:`), `https://ns.civics.au/qualiadb/formats#` (`qfmt:`), `https://ns.civics.au/webizen/fiduciary#` (`webizen:`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`

---

## 1. Scope & Governance Separation

This specification defines the normative contracts across the **Etalon governed inference stack** (`etalon-inference-contract`, `etalon-model-io`, `etalon-model`, `etalon-inference-kernel`, `etalon-inference`) and its lossless delta codec boundaries (`inference/operator_package`).

**Foundational Separation Invariant:** Numerical kernels, row codecs, memory planners, and OS file leases **NEVER** grant policy permission to execute models or publish tokens/artifacts. Normal Qualia/Webizen execution MUST bind every proposed token or rendered artifact to an authenticated host/Sentinel decision before committing state or delivering output. Standalone developer/debug/lab paths are opt-in and explicitly separated from governed sessions; enabling tracing or debug flags on a governed session MUST NOT downgrade governance.

---

## 2. Governed Artifact & Session Acceptance Contract (**Implemented**)

Reference specification: `etalon/docs/inference-artifacts.md` (`etalon_inference_contract::artifact`).

- **Two Disjoint Session Modes:**
  1. `DeveloperArtifactSession` — explicit standalone lab/debug path requiring no controller or policy gate.
  2. `GovernedArtifactSession` — requires an integrated host verifier for admission, per-artifact decisions, and continued authority.
- **Single-Use `AcceptedArtifact` Token:**
  - Artifact events (rendered text, HTML, binary parcels) do NOT consume token counts; keys bind session, execution mode, sequence, media type, origin, byte length, content/provenance digests, observations, and optional parent-event metadata.
  - An `Allow` decision yields a non-cloneable `AcceptedArtifact` with private fields. Pending decisions, copied keys, or parent digests are NOT delivery permissions.
  - `AcceptedArtifact::into_key()` returns reporting metadata only — never reusable authorization.
  - **Fail-Closed Halt Conditions:** Expired approval, lost authority, denial, steering, clock regression, full output slot, or verifier panic MUST halt the session. Event and byte limits are checked prior to acceptance; empty output requires explicit allowance; all-zero digests are reserved strictly for missing evidence.
- **Host Authority Lock Boundary:** The host MUST hash immutable bytes, authenticate acting subject and controller, validate parent lineage, revalidate current authority and enqueue `AcceptedArtifact` under the same lock boundary, then consume it for delivery outside the lock.

---

## 3. Writer-Excluding OS Byte Leases & Verified Snapshots (`etalon-model-io`) (**Implemented Windows / Proposed Other OS**)

Reference specification: `etalon/docs/model-io.md`.

### 3.1 `lease::ModelLease::open`

Retains immutable model bytes without copying the full parcel into heap scratch:
- Accepts `(path, expected_full_sha256, LeaseLimits, cancel_flag)`.
- **Windows Local NTFS Guarantee:** Opens a retained read handle **without write or delete sharing**, validates local disk NTFS from that opened handle (rejecting remote/redirected devices, unknown filesystems, or ambiguous queries), admits byte length against `LeaseLimits` (capping source length, mapped address range, and checked sum), maps the same OS object, and verifies full-file SHA-256 across all pages.
- **Lifetime Encapsulation:** `bytes()` borrows the lease; neither the raw file handle nor an independently owned mmap can escape. `Arc<ModelLease>` preserves complete lifetime exclusion; mapping drops before the exclusion handle.
- **Non-Windows Honesty:** Non-Windows platforms return `UnsupportedPlatform` fail-closed (zero silent remote fallback or unverified emulation).

### 3.2 Opt-In Verified Snapshots (`snapshot::Snapshot::copy_from`) & `bundle_digest`

- Copies from a caller-owned `Read` into a unique owned temporary directory via a fixed `64 KiB` buffer, validating local NTFS backing before writing, rejecting length/digest mismatches and budget overflows (`L + 1` source bytes + `L` copied + `L` mapped + `64 KiB`), closing the writer, and opening a verified `ModelLease` over the copied bytes.
- Explicit `close()` returns `CleanupPending` on OS removal refusal so the owner may retry; direct lease failure NEVER silently falls back to snapshotting.
- **`bundle_digest`:** Binds ordered `ModelPart` entries (`role`, `format_version`, `ordinal`, `byte_length`, full content digest) keeping base model, shards, tokenizer, configuration, helper metadata, LoRA, and draft model roles distinct. Digest equality proves content identity only — never provenance or policy authorization.

---

## 4. Portable Row Codecs (`etalon-model`) & Lossless Operator Delta Codecs

Reference specifications: `etalon/docs/model-codecs.md`, `hypermedia-production/docs/codec-boundaries.md`.

### 4.1 Portable GGML Row Codecs (`etalon-model --features ggml`) (**Implemented**)

- Base `etalon-model` remains `#![no_std]` and dependency-free. Enabling `ggml` requires `std` (native + `wasm32-unknown-unknown`) and provides caller-buffered row decoders for **13 formats**: `F32`, `F16`, `BF16`, `Q4_0`, `Q5_0`, `Q8_0`, `Q4_K` (`144 B` per 256 weights), `Q5_K`, `Q6_K` (requires 2-byte alignment), `IQ4_NL`, `IQ4_XS`, `FP8 E4M3` (preserving original exponent-15/mantissa-7 → `+0.0` mapping), and `Q4_K_SOA` (`160 B` per 256 weights) plus 144→160 conversion.
- Dtype `158` has no CPU row decoder here (**Proposed** / separate execution path).

### 4.2 Lossless Base/Anchor & Delta Tile Codecs (`inference/operator_package`) (**Implemented Core / Proposed General Adoption**)

- `inference/operator_package/lossless_tile.rs` provides `Raw`, `SharedRef`, `XorDelta`, and `SplitFloat16` tiles (`encode_tile_xor`, `decode_tile_into`).
- `inference/operator_package/delta_dist.rs` defines base-plus-delta distribution for model/operator anchors, specialist deltas, and KV replay/rollback.
- **Reuse & Verification Boundary:** Deltas MUST bind the exact required base revision and interpretation context, verify reconstructed digests, and preserve the previous admitted resource on failure. `u64` digest-shaped fields do NOT independently authenticate a package. Authoring/terrain libraries MUST reuse this owner rather than inventing duplicate tile codecs.

---

## 5. Numerical Inference Kernel, Storage Bookkeeping & Tentative Transactions

Reference specifications: `etalon/docs/{inference-kernel.md,inference-storage.md,inference-transactions.md}`.

### 5.1 Dependency-Free Numerical Kernel (`etalon-inference-kernel`) (**Implemented**)

- Compiles on native and `wasm32-unknown-unknown` with zero external dependencies.
- Supplies dense `f32` matrix-vector apply, `Q4_K` reconstruction, paged GQA scalar attention, segmented/tiled CUDA source templates, `dense_cpu` transformer forward (`DensePlan`, `TensorKernels`, `ingest_token`, `run_token` across 13 caller-supplied buffers), `moe::routing` (`MoeRoutingConfig::qwen3_6_35b` 256-expert/top-8 profile, stack capacity 16), `moe::nvfp4`, and `recurrent::gated_deltanet` (4-tap channel-major convolution).

### 5.2 Joint Memory Budget & Paged/Prefix KV Bookkeeping (`etalon-inference::runtime`) (**Implemented**)

- `budget`: `ModelMemoryProfile`, `BlockGeometry`, `MemoryPoolBudget`, `RequestReservation`, `BudgetError`.
- `kv::paged`: Page free-list, refcounts, `CopyOnWrite::Copy` action descriptors (caller executes physical copy), and sequence page tables.
- `kv::prefix`: Fixed-capacity prefix registries and iterative radix lookup keyed by `#[repr(C)] PrefixIdentity([u64; 4])` (opaque caller identity — equality is NOT authentication or authorization).

### 5.3 Tentative Dense Numerical Transactions (`propose_dense` / `PendingDense`) (**Implemented CPU / Proposed GPU & SSM**)

- `etalon-inference::runtime::dense_transaction::propose_dense` executes one dense CPU step while saving a full undo snapshot in caller-owned undo storage, returning a non-cloneable `PendingDense` that holds exclusive borrows over all 13 workspace buffers until resolved.
- **Atomic Resolution Semantics:**
  - `commit()` retains updated state and returns the step (normal Qualia paths MUST gate `commit()` behind a live Webizen/Sentinel acceptance decision).
  - `abort()`, `Drop`, callback failure, or Rust unwind restores every complete buffer bit-for-bit (including spare tails, NaN bit patterns, and signed zeros).
  - Admission checks position, all 13 capacities, undo capacity, and full slice-length byte budget before touching any snapshot or callback.
- **Explicit Scope Limits:** Does not roll back callback-private state, sampler RNG, host token position, GPU/SSM/recurrent state, or already-published output; those belong to the enclosing host acceptance transaction (**Proposed** full integration).

---

## 6. Conformance Checklist

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `INF-CONF-01` | `GovernedArtifactSession` produces non-cloneable `AcceptedArtifact` only on verified `Allow` and halts on lost authority/expiry/panic. | Implemented |
| `INF-CONF-02` | `ModelLease::open` enforces Windows local NTFS write/delete exclusion, full-file SHA-256 verification, and non-escaping borrowed bytes; returns `UnsupportedPlatform` elsewhere. | Implemented (Windows) / Proposed (Other OS) |
| `INF-CONF-03` | `etalon-model` (`ggml`) matches bit-exact output across all 13 row formats and 256 FP8 encodings with zero hot allocations. | Implemented |
| `INF-CONF-04` | `propose_dense` / `PendingDense` restores all 13 buffers bit-for-bit on `abort`, `Drop`, callback failure, or unwind with zero hot allocations. | Implemented (Dense CPU) / Proposed (GPU/SSM) |
| `INF-CONF-05` | Lossless `Raw`/`SharedRef`/`XorDelta`/`SplitFloat16` delta codecs verify base identity and preserve prior admitted resource on failure. | Core Implemented / General Adoption Proposed |
