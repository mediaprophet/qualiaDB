# Solid-Webizen Zero-Allocation Bridge, `QCHK` Capability Profile & Native `:4242` Local Boot Profile

- **Spec ID:** `WCTS-0061`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Working Draft
- **Code Alignment Baseline:**
  - **Implemented:** `qualiaDB/crates/qualia-solid-bridge/src/lib.rs` (`PodStore`, `consumer::{fetch_resource, fetch_to_quin_buffer, post_to_container, put_resource, turtle_to_quins}`, `ldp_translator`, `oidc_micro_idp`, `solid_proxy::{run_bridge, start_proxy_daemon, start_proxy_daemon_with, BridgeConfig}`), `qualiaDB/docs/manuals/adr/006-zero-allocation-solid-bridge.md` (Allocation Firewall ADR 006), `qualiaDB/crates/qualia-cli/src/ingest/detect.rs` & `handlers/governance_and_shacl.rs` (`QCHK` binary profile compilation, inspection, and magic-byte `.chk` disambiguation).
  - **Proposed:** Replacing remaining placeholder `tokio::time::sleep` tasks on `127.0.0.1:4242` in `qualiaDB/crates/qualia-core-db/src/services/daemon.rs` with full always-on live `QDNF` + 5-meter `ResourceAccount` + `PermissiveRoutingLane` boot, and full platform-neutral `webizen-website/native/world-host` `:4242` native-first / WASM-fallback cutover (`WIP/docs/NATIVE-PRODUCT-ONTOLOGY-COMMONS-AND-DIRECTORY-SPEC.md` §4.1–4.2).
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/core#` (`qdb:`), `https://ns.civics.au/webizen/fiduciary#` (`webizen:`), `https://ns.civics.au/anvil/hardware#` (`anvil:`), plus W3C Solid LDP / OIDC interoperability vocabularies quarantined at the bridge boundary.
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`

---

## 1. Scope & Interoperability Boundary

This profile defines three interoperability and runtime-bootstrap surfaces linking QualiaDB's zero-heap native core to external W3C Solid ecosystems, binary session capability profiles (`QCHK`), and local desktop/web hybrid discovery on `127.0.0.1:4242`:
1. **Solid-Webizen Zero-Allocation Bridge (`qualia-solid-bridge`, ADR 006):** Quarantines HTTP/REST, Turtle/JSON-LD strings, and `tokio` async I/O outside the core engine.
2. **`QCHK` Binary Capability Profile (`.qchk` / legacy `.chk`):** Declares allowed `SlgOpcode`s and ontology namespaces per session, resolving the `.chk` extension collision with CogAI text files.
3. **Native `:4242` Local QDNF Boot & WASM Fallback Contract:** Ensures native GPU execution (`Vulkan`/`CUDA`/`Metal`/`DX12` via Anvil + Etalon) whenever a local runtime is reachable on `:4242`, falling back to browser WASM (`WebGPU`/`WebGL2`) strictly when no native daemon is present.

---

## 2. Solid-Webizen Zero-Allocation Bridge Profile (**Implemented**)

Reference sources: `qualiaDB/crates/qualia-solid-bridge/src/lib.rs`, `qualiaDB/docs/manuals/adr/006-zero-allocation-solid-bridge.md`.

### 2.1 Allocation Firewall Contract (ADR 006)

W3C Solid apps rely on HTTP REST APIs, LDP BasicContainers, and string-heavy Turtle/JSON-LD documents, whereas `qualia-core-db`'s Tier-1 `SlgArena` strictly prohibits heap string allocations and non-deterministic event loops:
1. **Async Runtime Containment:** `tokio` and `warp` remain strictly isolated inside `qualia-solid-bridge` at the network boundary and MUST NOT leak into `qualia-core-db` hot paths.
2. **Ingress Translation (`ldp_translator` / `turtle_to_quins`):** Incoming HTTP string parcels are hashed into fixed 48-byte `NQuin` records (`fetch_to_quin_buffer`) **before** crossing into the Webizen VM / core database.
3. **Heap Bleed Verification:** Zero bytes of heap allocation may bleed across the bridge boundary into `SlgArena` (audited via `dhat-rs`).
4. **Legacy Vocabulary Quarantine:** Legacy FOAF 0.1 / Solid predicates map loss-aware at the bridge boundary (`skos:closeMatch`, never `owl:sameAs` collapse on living persons).

### 2.2 Operational Roles (`qualia-solid-bridge`)

| Role | Public API Surface | Boundary Rule |
| :--- | :--- | :--- |
| **Personal Pod Server** | `PodStore`, `run_bridge`, `start_proxy_daemon`, `start_proxy_daemon_with`, `BridgeConfig` | Serves LDP BasicContainer over a bounded local filesystem root (`solid serve`). |
| **Consumer Agent** | `fetch_resource`, `fetch_to_quin_buffer`, `put_resource`, `post_to_container`, `FetchResult`, `ConsumerError` | Fetches/puts remote Solid resources (`solid fetch` / `solid put`) and translates Turtle into `NQuin` buffers. |
| **Demo OIDC Micro-IdP** | `oidc_micro_idp` (`QUALIA_SOLID_DEMO_OIDC=1` or `BridgeConfig.demo_oidc`) | **Strictly local smoke-test fixture**; MUST NOT be deployed as production authentication (per `NON_GOALS.md`). |

---

## 3. `QCHK` Binary Capability Profile & `.chk` Extension Disambiguation (**Implemented**)

Reference implementations: `qualiaDB/crates/qualia-cli/src/ingest/detect.rs`, `qualiaDB/crates/qualia-cli/src/handlers/governance_and_shacl.rs`, `qualiaDB/docs/api-explorer/catalog.js`.

### 3.1 Binary Wire Layout (16-Byte Header + UTF-8 JSON-LD Parcel)

| Byte Offset | Size | Field | Encoding / Normative Value |
| :---: | :---: | :--- | :--- |
| `0..4` | `4 B` | `magic` | Exact ASCII bytes `b"QCHK"` (`0x51 0x43 0x48 0x4B`). |
| `4..12` | `8 B` | `profile_id` | Little-endian `u64` equal to `qualia_core_db::q_hash("profile:<name>")`. |
| `12..16` | `4 B` | `payload_len` *(wire field name)* | Little-endian `u32` byte length of the following UTF-8 JSON-LD capability parcel. |
| `16..16+N` | `N B` | JSON-LD parcel | UTF-8 JSON-LD declaring allowed `SlgOpcode`s and ontology namespaces for the session. |

- **Six Standard Named Profiles:** `general`, `health`, `chemistry`, `research`, `legal`, `financial` (compiled via `qualia-cli profile compile <name>.jsonld --out <name>.qchk` and inspected via `qualia-cli profile inspect`).

### 3.2 Mandatory `.qchk` vs. Legacy `.chk` Disambiguation Rule

Canonical extension for new binary capability profiles is **`.qchk`**. Because the legacy `.chk` extension is shared between **QCHK binary capability profiles** and **CogAI ACT-R plain-text chunk files**, every reader/detector (`detect.rs`) MUST disambiguate strictly by inspecting offset `0..4`:
- Offset `0..4 == [0x51, 0x43, 0x48, 0x4B]` (`"QCHK"`) AND length `>= 16` → **QCHK Binary Capability Profile**.
- Otherwise (plain UTF-8 text without `"QCHK"` magic) → **CogAI ACT-R text chunk file** (never treated as a binary profile; `profile inspect` fails closed).

---

## 4. Native `:4242` Local QDNF Boot & Browser WASM Fallback Contract (**Proposed Full Cutover**)

Reference specification: `WIP/docs/NATIVE-PRODUCT-ONTOLOGY-COMMONS-AND-DIRECTORY-SPEC.md` §1 & §4.1–4.2.

### 4.1 Native-First Execution & `:4242` Discovery

1. **Always-On Native Daemon (`127.0.0.1:4242`):** Replacing placeholder `tokio::time::sleep` tasks in `services/daemon.rs`, the local daemon boots:
   - Live **QDNF Peer & Session Runtime** (`net/qdnf/*`, `p2p/social_qdnf.rs` over userspace WireGuard `SocialWebNet`, $O(1)$ `NQuin` split-horizon `QPolicy` DNS, Nym mixnet bearer, `Q-CDN` byte-range seeding);
   - Live **5-Meter Resource Accounting Pipeline** (`net/qdnf/economics/meters.rs`);
   - Live **Permissive Commons Policy & Lane Gate** (`PermissiveRoutingLane` `0b00..0b11` + 42 MiB `SlgArena` `WebizenSentinel`).
2. **Anvil-Routed Native Backend Selection:** Whenever `webizen-os-shell` or a paired `127.0.0.1:4242` daemon is reachable, execution MUST run natively (never in WASM), using **Anvil** (`NodeProfile64`, `anvil_bind.rs`) and **Etalon** (`etalon-wgsl-forge` roofline/bandit selector) to pick the fastest available native backend: **`Vulkan`**, **`CUDA`** (`cuda_lane`), **`Metal`**, **`DX12`**, or **`NPU`**.
3. **Browser WASM Fallback:** Browser WASM + `WebGPU`/`WebGL2` (`etalon-wasm` + `QualiaPortal`) activates **solely** when `http://127.0.0.1:4242/health` is unreachable or unpaired, ensuring zero-install visitors on `webizen.au` still receive a working environment.

### 4.2 Day-1 Orthogonal Resource Metering (`meters.rs`)

Native sessions record bounded local/peer usage into `.q42j` `ResourceAccount` ledgers across **five orthogonal meters**: `EnergyJoules`, `TimeSeconds`, `TypedCompute`, `ByteTime`, and `NetBytes`. Every reading carries `ObservationQuality::{Measured, Estimated, Unknown}`. **`Unknown` MUST NEVER be encoded or billed as zero**, and recording usage evidence NEVER automatically creates a personal debt.

---

## 5. Conformance Checklist

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `BRDG-CONF-01` | `qualia-solid-bridge` translates HTTP/Turtle ingress into `NQuin` buffers before crossing into `qualia-core-db` with zero `tokio`/heap bleed into `SlgArena`. | Implemented |
| `BRDG-CONF-02` | `QCHK` files carry exact `b"QCHK"` magic, LE `profile_id` (`q_hash`), LE `payload_len`, and UTF-8 JSON-LD parcel; `.chk` files disambiguate strictly by offset `0..4`. | Implemented |
| `BRDG-CONF-03` | `127.0.0.1:4242` boots live QDNF, 5-meter `ResourceAccount` pipeline, and `PermissiveRoutingLane` with Anvil native-first routing and WASM fallback only when `:4242` is unreachable. | Proposed (full daemon cutover) |
