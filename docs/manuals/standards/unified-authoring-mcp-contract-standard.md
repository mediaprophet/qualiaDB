# Unified Authoring Contract (`qualia-app-contract`), Poet Workbench & `qualia-mcp` Authoring JSON-RPC Standard

- **Spec ID:** `WCTS-0054`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification
- **Code Alignment Baseline:**
  - **Implemented:** `qualiaDB/crates/qualia-app-contract/src/lib.rs` (portable command, catalog, delegation, descriptor, effects, gesture, finite-f64 ID, request/receipt, target/selection, and `.qap` package contracts with deterministic JSON + CBOR codecs), `qualiaDB/crates/qualia-mcp/src/protocol.rs` (general MCP JSON-RPC 2.0 handler, `MCP_PROTOCOL_VERSION = "2024-11-05"`, multi-version handshake negotiation, `enforce_fiduciary_tool_dispatch`, `QAPP_SURFACE_SCHEMA_URI`), `qualiaDB/crates/qualia-mcp/src/authoring/{protocol.rs,types.rs}` (`AuthoringServer<B>`, `AuthoringBackend`, `AuthoringTool`, `ProtocolLimits`, `Lifecycle`, `ToolError`, `AUTHORING_PROTOCOL_VERSION = "2025-11-25"`), `poet/qualia-db-standards/{poet-ui-concepts.md,poet-mindware-workbench-ui.md}` (Manifold/Container/Tool-Chest ontology and 5-axis presentation negotiation).
  - **Proposed:** Complete wiring of all missing Poet content container types (`graph`, `latex`, `triad`, `pulse`, `finance`, `slide`, `anatomy`, `listen`, `vision`, `webview`/`webrtc`/`portal`), full native consolidation of Craft authoring engines into Poet without separate apps (`poet-craft-consolidation.md`), and end-to-end native human usability qualification across both people and agents sharing the same authoritative operations (`IP-03` C1–C8).
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/qualiadb/tool-modality#` (`qtool:`), `https://ns.civics.au/webizen/fiduciary#` (`webizen:`), plus Poet container/presentation ontologies (`qualia-ui/ontologies/{container,presentation,provenance}.n3` compiled to CBOR-LD)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`

---

## 1. Scope & Shared Authoritative Operation Principle

This specification unifies three tightly coupled layers of the QualiaDB/Webizen authoring stack:
1. **`qualia-app-contract`:** Portable command, surface, gesture, delegation, effect, and `.qap` package contracts shared across Poet, Storytold applications, and Webizen OS.
2. **Poet Unified Authoring Architecture:** Manifold / Container / Tool-Chest / Presentation-Negotiation UI model and multi-lens hospitality (`PageLens`, `MapLens`, `SpatialLens`, `AssistiveMicroLens`).
3. **`qualia-mcp` Protocols:** Both the general fiduciary-mediated MCP server (`protocol.rs`) and the strict schema-enforced Authoring JSON-RPC 2.0 server (`authoring/protocol.rs`).

**Shared Authority Invariant:** Human authors and software agents invoke the **exact same authoritative domain operations** with separately checked roles, authority, and budgets. Headless API or CLI presence NEVER substitutes for qualified human native authoring usability.

---

## 2. `qualia-app-contract`: Portable Application & Authoring Contract (**Implemented**)

Reference implementation: `qualiaDB/crates/qualia-app-contract/src/lib.rs`.

All contract structs serialize deterministically to both JSON (`to_json_string` / `from_json_str`) and canonical CBOR (`to_cbor_bytes` / `from_cbor_slice` via `ciborium`) and enforce finite floating-point and safe-integer hygiene (`validate_finite_f64`, `DecimalU64`, `JS_MAX_SAFE_INTEGER`).

| Module | Exported Core Types | Responsibility |
| :--- | :--- | :--- |
| `adapter` | `AppAdapter` | Portable host-to-app command execution adapter trait. |
| `catalog` | `CommandCatalog` | Discoverable registry of implemented commands (zero unimplemented stubs). |
| `descriptor` | `CommandDescriptor`, `TargetKind`, `Availability` | Declares typed command preconditions, targets, and honest availability state. |
| `effects` | `CommandEffect`, `EffectSet`, `InteractionKind`, `UndoPolicy` | Declares side effects, interaction class, and deterministic undo/redo boundaries. |
| `delegation` | `TaskDelegation`, `DelegationMode`, `DelegationLifecycle`, `ResourceBudgets` | Scoped, budget-bounded delegation between human principals and supportive agents. |
| `gesture` | `GestureSession`, `GestureUpdate`, `GestureCommit`, `GestureCancel` | Atomic interactive gesture lifecycle (prevents partial uncommitted edits). |
| `id` | `AppId`, `CommandId`, `DecimalU64`, `validate_finite_f64` | Stable typed identifiers and NaN/Inf-free numeric invariants. |
| `request` | `AppSessionDescriptor`, `SurfaceDescriptor`, `CommandRequest`, `CommandReceipt`, `CommandStatus`, `JobDescriptor`, `JobState` | Session/surface binding, command execution receipts, and asynchronous job state tracking. |
| `target` | `CommandTarget`, `InteractionContext`, `PointerHit`, `SelectionKind` | Spatial/document hit-testing and typed selection targets. |
| `qap_package` | `.qap` package descriptor & contract types | Binds authoring applications to `QAP\0` v1 package invariants (`WCTS-0021`). |
| `error` | `ContractError` | Structured contract & serialization error surface. |

---

## 3. Poet Unified Authoring Model & Multi-Axis Presentation

Reference documents: `poet/qualia-db-standards/{poet-ui-concepts.md,poet-mindware-workbench-ui.md}`.

### 3.1 Five Ontological Workbench Primitives (`qualia-ui/ontologies/container.n3` → CBOR-LD)

| Primitive | Role | Key Subtypes / Rules |
| :--- | :--- | :--- |
| **Manifold** (`manifold:Manifold`) | Switchable work surface (virtual desktop / nestable sub-manifold). | Seed manifolds: `research`, `media`, `social`, `settings`, `vibe`. Distinct from HTML/GPU `<canvas>`. |
| **Container** (`container:Container`) | Typed occupant placed on a manifold, discriminated by `ContainerKind`. | `content` (media: `doc`, `sheet`, `code`, `map`, `media`, `social`, `health`, `ontology`, …), `panel` (dockable/floating observers: `inspector`, `property-sheet`, `outline`, `tool-palette`, `aura-tray`, `pulse-panel`, `graph-panel`), `widget` (lightweight status: `mini-map`, `status-bar`, `breadcrumb`, `progress-indicator`, `capability-badge`). |
| **Tool Chest** | Single dockable furniture rack holding toolboxes. | Docks left/right/top/bottom; tools place containers or invoke Vibe (never `alert()`). |
| **Toolbox** | Themed drawer inside the chest. | `Vibe`, `Documents`, `Sheets`, `Spatial`, `Social`, `Rights`, `Health`, `Epistemic`. |
| **Tool** | Single actionable operation carrying honest wiring labels (`Live` / `Partial` / `Missing`). | VibeScript (`code` container) is the human door into Qualia; NLP is a `doc` tool, not a Vibe keyword. |

Manifolds and containers represent two states of a single **`WorkArtifact`**: *open* (editable manifold composed of sub-parts) and *flat* (published self-contained derivative container).

### 3.2 Five-Axis Presentation Negotiation & Lens Hospitality (`presentation.n3`)

Containers negotiate a `PresentationContext` against machine capability and human needs across five axes: **Display modality** (`4D`, `3D`, `2D`, `AR`, `VR`, `audio-only`, `tactile`, `agent-readable`), **Form factor**, **Accessibility** (`screen-reader`, `high-contrast`, `reduced-motion`, `seizure-safe`, `agent-accessible`, …), **Internationalisation** (BCP 47, LTR/RTL/TTB), and **Hardware capacity**.

- **Modality Degradation Floor:** `4D → 3D → 2D → audio-only → agent-readable` (`VR/AR → 3D`). Every container degrades cleanly to **`agent-readable` CBOR-LD** — no container is ever unrenderable, and software agents consume the identical wire format as HCF/Pulse without a separate API projection.
- **Lenses & Hospitality Alignment (`WCTS-0002`, `WCTS-0007`):** Poet surfaces integrate one-click switching across **Page Lens**, **Map Lens**, **Spatial Lens**, and **Assistive Micro Lens** (`Macro` / `Mesoscopic` / `Microscopic`) under `SereneHospitalityDefault`.
- **Zero-Node Prototype Constraint (`poet-mindware-workbench-ui.md`):** Web/WASM workbench shells require zero Node.js/npm/Webpack toolchains, isolating any legacy HTML/CSS/JS inside sandboxed `www/` partitions behind capability-gated `<q-web-frame>` bridges while progressively compiling symbolic NLP and VibeScript execution into Rust/WASM and native Aether/Etalon surfaces.

---

## 4. `qualia-mcp` Fiduciary & Authoring JSON-RPC 2.0 Protocols (**Implemented**)

### 4.1 General Fiduciary MCP Server (`qualia-mcp/src/protocol.rs`)

- **Protocol Version Negotiation:** Default `MCP_PROTOCOL_VERSION = "2024-11-05"`; echoes supported client versions `{"2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"}` and falls back to `"2024-11-05"` otherwise.
- **JSON-RPC 2.0 Notification Invariant:** Requests lacking `id` (or with `id: null`) are notifications and MUST NEVER emit a response.
- **Fiduciary Tool Mediation:** Every `tools/call` wraps `(tool_name, arguments_raw)` into `RawToolPayload` *(wire struct name in `types.rs`)* and executes strictly through `enforce_fiduciary_tool_dispatch(parcel, intent_frame)` bound to `McpIntentFrame`.
- **Supported Methods:** `initialize`, `ping`, `prompts/list`, `tools/list`, `tools/call`, `resources/list`, and `resources/read` (serving `QAPP_SURFACE_SCHEMA_URI` JSON schema).

### 4.2 Strict Authoring MCP Server (`qualia-mcp/src/authoring/{protocol.rs,types.rs}`)

`AuthoringServer<B: AuthoringBackend>` implements a hardened, bounded JSON-RPC 2.0 server (`AUTHORING_PROTOCOL_VERSION = "2025-11-25"`, server name `"qualia-mcp-authoring"`) for native authoring hosts:

1. **Bounded `ProtocolLimits`:**
   - Defaults: `max_message_bytes = 1 MiB` (`1,048,576`), `max_tools = 128`, `max_id_bytes = 256`.
   - `validate()` fails closed (`ProtocolError::InvalidLimits`) if `max_message_bytes < 512`, `max_id_bytes == 0`, or `max_id_bytes > max_message_bytes / 16`.
2. **Startup Catalog Validation (`AuthoringServer::new`):**
   - Rejects (`InvalidCatalog`) if `tools.len() > limits.max_tools`, catalog JSON exceeds `max_message_bytes / 2`, duplicate tool names exist, description is empty, name violates `1..=128` ASCII `[A-Za-z0-9_.-]`, or `inputSchema.type != "object"`.
3. **Strict 3-State Lifecycle (`Lifecycle`):**
   - `Uninitialized` → `initialize` (requiring non-empty `protocolVersion`, object `capabilities`, and `clientInfo.{name, version}`) → `AwaitingInitialized` → notification `notifications/initialized` (metadata-only `_meta` params, no `id`) → `Ready`.
   - Any `tools/list` or `tools/call` before `Ready` MUST fail with JSON-RPC error `-32002` (`"Server not initialized"`).
   - Valid notifications NEVER dispatch backend tools and NEVER emit responses.
4. **Closed-Schema Dispatch & Error Hygiene:**
   - Rejects `task` execution params (`-32602`), unknown tools (`-32602`), and non-object `arguments` (`-32602`).
   - Enforces top-level `additionalProperties: false` before invoking `backend.call(name, args)`, returning structured `isError: true` (`invalid_arguments`) on unknown keys.
   - `ToolError` codes (`1..=128` bytes) and messages (`1..=4096` bytes) MUST be sanitized (zero source code, credentials, private paths, or raw debug dumps); oversized or malformed backend errors collapse to `{"code":"backend_error","message":"Operation failed"}`.
   - **Oversized Response Honesty:** If a serialized response exceeds `limits.max_message_bytes`, returns `-32603` (`"Response exceeds configured limit; inspect operation state"`) — never truncating output, never substituting a synthetic success receipt, and never falsely claiming rollback.
   - **Stdio Framing:** Transport enforces UTF-8, terminating newlines, and closes on oversized/invalid/unterminated frames (`FrameTooLarge`, `InvalidUtf8`, `UnterminatedFrame`), while `AuthoringBackend` MUST NOT print to `stdout` and MUST enforce authorization inside the shared native gateway on **every** call.

---

## 5. Conformance Checklist

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `AUTH-CONF-01` | `qualia-app-contract` round-trips commands, receipts, gestures, delegations, effects, and `.qap` descriptors losslessly across JSON and CBOR with finite-f64 checks. | Implemented |
| `AUTH-CONF-02` | `qualia-mcp` routes every general `tools/call` through `enforce_fiduciary_tool_dispatch` and never replies to JSON-RPC notifications. | Implemented |
| `AUTH-CONF-03` | `AuthoringServer` enforces `ProtocolLimits`, catalog validity, 3-state `Uninitialized → AwaitingInitialized → Ready` handshake, `additionalProperties: false`, sanitized `ToolError`, and oversized-response honesty. | Implemented |
| `AUTH-CONF-04` | Poet presentation negotiation degrades cleanly across 5 axes to `agent-readable` CBOR-LD and preserves `PageLens`/`MapLens`/`SpatialLens`/`AssistiveMicroLens`. | Core Ontology Implemented / Full Container Suite Proposed |
