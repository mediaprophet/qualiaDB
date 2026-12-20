# Chora Old-Web Engine MPL-2.0 Isolation, C-ABI, Custom Root PKI & Post-Quantum Keystore Boundary Standard

- **Spec ID:** `WCTS-0053`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:**
  - **Implemented:** `chora/AGENTS.md` (MPL-2.0 immovable boundary rules), `chora/ffi/capi/lib.rs` (Chora-branded C-ABI exports `chora_builder_create`, `chora_builder_set_preferences`, `chora_builder_set_options`, `chora_builder_set_event_loop_waker`, `chora_builder_build`, `chora_builder_free`, `chora_free`, `chora_spin_event_loop`, `chora_setup_logging`, plus `Chora`/`ChoraBuilder`/`ChoraOptions`/`ChoraPreferences`/`ChoraEventLoopWaker` type aliases), `chora/components/shared/embedder/keystore.rs` (`HostKeyHandle`, `EmbedderKeystoreProvider`, `set_embedder_keystore_provider`, `get_embedder_keystore_provider`), `chora/components/net/connector.rs` (`RootTrustPolicy`, `EmbedderCertVerifier`, `ResolvesClientCert`, `NamedGroup::X25519MLKEM768` TLS 1.3 priority), `chora/components/servo/Cargo.toml` (`embedded_library` feature profile).
  - **Proposed:** Complete GitHub repository rename from `WebCivics/chora` to `webizen-www-engine` to eliminate naming collision with QualiaDB's Ring B spatio-temporal Chora commons canvas; relocation of the `chora-worker` build artifact strictly into the MPL-2.0 engine tree (closing Aether E0 license leak); full transitive dependency & third-party license notice audit for release distributions (`CHORA-01`–`CHORA-05` in `ecopunk/docs/planning/tech/chora-engine-boundary.md`); and runtime qualification of sibling-worker IPC + WebGPU-on-Etalon interop.
- **Canonical Namespaces:** External MPL-2.0 boundary — zero `https://ns.civics.au/*` or `qualia-*` dependencies inside the engine tree; host integration occurs solely on the Ring B side of the wire (`WCTS-0052`).
- **License:** Specification text Copyright (c) 2026 Timothy Charles Holborn (`CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`); the **Chora engine codebase (`mediaprophet/chora`)** is strictly governed by **Mozilla Public License 2.0 (`MPL-2.0`)** with upstream Servo attribution preserved.

---

## 1. Scope & Nomenclature Disambiguation

This specification defines the normative licensing, architectural, FFI, PKI, and post-quantum cryptography boundary for the **Chora old-web engine** (`mediaprophet/chora`, Servo-derived, MPL-2.0) when employed by Ring B host applications (`Aether`, `Webizen Web Browser`, `Webizen Desktop`, `Poet`).

**Mandatory Disambiguation:**
1. **Chora Engine (`mediaprophet/chora`, MPL-2.0):** The embeddable Rust HTML/CSS/JS old-web engine (using SpiderMonkey / `mozjs` for traditional web compatibility). Its Cargo package name remains `servo` internally while exposing Chora-branded public surfaces. *(Note: the historical repository name `WebCivics/chora` is slated for rename to `webizen-www-engine`.)*
2. **QualiaDB Chora Canvas (Ring B, `CC BY-NC-ND 4.0` / `PC-PAYDOWN-1.0`):** QualiaDB's human-centric spatio-temporal commons canvas (`qualia://chora/universe`, `qualiaDB` `chora/` module). It is NOT an HTML engine and NOT MPL-2.0. Agents MUST NEVER conflate the two or redefine Chora commons as Servo updates.

---

## 2. Strict MPL-2.0 File-Level & Process Isolation Boundary (**Implemented Policy / E0 Relocation Proposed**)

Reference documents: `chora/AGENTS.md`, `Aether/AGENTS.md`, `ecopunk/docs/planning/tech/chora-engine-boundary.md` (`REQ-CHORA-001`–`006`).

### 2.1 Five Immovable Engine Boundary Rules

1. **Separate Source & Workspace:** Every source file inside `mediaprophet/chora` MUST preserve its `MPL-2.0` header (`https://mozilla.org/MPL/2.0/`). Engine source MUST NOT be copied into `Aether`, `qualiaDB`, `poet`, `ecopunk`, or `craft`.
2. **Zero Ecosystem Dependencies Inside Chora:** `chora` MUST NEVER add any direct or transitive dependency on `qualia-*` or `webizen-*` crates, nor copy QualiaDB/Webizen implementation code or private domain structs into `chora`. All host integration crosses generic engine traits (`EmbedderCertVerifier`, `EmbedderKeystoreProvider`, `ProtocolHandler`, `WebViewDelegate`) or the C-ABI (`ffi/capi`).
3. **Sibling-Worker Process Composition:** Because Aether's native Blitz/Stylo/ICU requirements conflict with Chora's SpiderMonkey/Stylo stack AND Ring B licensing must remain cleanly separable from MPL-2.0 Covered Software, host integration MUST run the engine as a **sibling worker process** built **from the MPL-2.0 engine tree**, communicating over `aether-chora-bridge-protocol` (`WCTS-0052`). *(Known open gap E0: `Aether/packages/chora-worker` currently path-depends on `servo` under CC-BY-NC-ND and MUST be relocated to the engine tree before release.)*
4. **License-Clean `embedded_library` Feature Profile:** Embedded library builds (`components/servo/Cargo.toml`) MUST omit `media-gstreamer` (avoiding LGPL/GPL GStreamer plugins) and MUST elect the BSD-style FreeType License (`FTL`) when `bundled_freetype` is enabled. Full transitive closure and notice inventory MUST be verified per release artifact (`REQ-CHORA-004` — a feature flag name alone is not an audit).
5. **Vocabulary & Branding Hygiene:** Public library types (`Chora`, `ChoraBuilder`, `ChoraDelegate`, `ChoraError`, `ChoraUrl`), C-API exports (`chora_*`), User-Agent strings, and privileged DOM surfaces (`navigator.chora`) carry Chora branding (retaining internal `servo` aliases strictly where required for transitional compatibility). Human-rights, fiduciary, guardianship, and human-agency vocabulary applies exclusively (zero prohibited terminology).

### 2.2 Dual-Web Execution Honesty

- `embedded_library` retains `mozjs` (`js_jit`) for traditional HTML/CSS/JS web compatibility.
- Chora's SpiderMonkey evaluator MUST NEVER silently serve as a VibeScript runtime; human-centric works execute via QualiaDB's `crates/vibe` and `crates/vibescript-abi` (`WCTS-0050`, `WCTS-0051`) on the host side.
- Web pages hosted inside Chora receive zero ambient authority over QualiaDB vaults; any cross-boundary service call requires explicit parent-side authorization (`WCTS-0052` §5).

---

## 3. C-ABI Surface (`ffi/capi/lib.rs`, `chora_capi`) (**Implemented**)

Reference implementation: `chora/ffi/capi/lib.rs`.

The C-ABI `cdylib` exposes Chora-branded opaque handles (`Chora`, `ChoraBuilder`, `ChoraOptions`, `ChoraPreferences`) and `#[repr(C)] ChoraEventLoopWaker { pub wake_callback: extern "C" fn() }`:

| Exported Symbol (`#[unsafe(no_mangle)] extern "C"`) | Ownership & Thread-Safety Contract |
| :--- | :--- |
| `chora_builder_create() -> *mut ChoraBuilder` | Allocates builder; caller owns handle until freed or consumed by `chora_builder_build`. |
| `chora_builder_set_preferences(builder, prefs)` | Transfers ownership of `prefs` to builder; frees prior preferences if set. |
| `chora_builder_set_options(builder, opts)` | Transfers ownership of `opts` to builder; frees prior options if set. |
| `chora_builder_set_event_loop_waker(builder, waker)` | Copies `waker` by value; `wake_callback` MUST NOT unwind and MUST be thread-safe. |
| `chora_builder_build(builder) -> *mut Chora` | Consumes `builder`; binds resulting `Chora` handle strictly to the creating thread. |
| `chora_builder_free(builder)` | Frees an unconsumed `ChoraBuilder`. |
| `chora_spin_event_loop(chora)` | Pumps incoming messages and rendering updates on the creating thread. |
| `chora_setup_logging(chora)` | Initializes engine logging for the instance. |
| `chora_free(chora)` | Destroys `Chora` instance on its creating thread. |

Legacy `servo_*` wrappers remain alongside `chora_*` for transitional compatibility; embedders targeting Webizen/Aether MUST bind to `chora_*` symbols and treat the C-ABI as a versioned integration seam (`REQ-CHORA-003`), not automatic license clearance.

---

## 4. Post-Quantum TLS 1.3 & Custom Root PKI Interfaces (**Implemented**)

Reference implementation: `chora/components/net/connector.rs` & `chora/components/shared/net/lib.rs`.

### 4.1 Post-Quantum Hybrid Key Exchange

- TLS 1.3 connections prioritize post-quantum hybrid key exchange **`NamedGroup::X25519MLKEM768`** (hybrid X25519 + FIPS 203 ML-KEM-768, aligned with `WCTS-0030`).

### 4.2 `RootTrustPolicy`, Mutual TLS & `EmbedderCertVerifier`

Embedders configure root trust and custom verification without hardcoding ecosystem PKI inside Chora:
- **`RootTrustPolicy`:**
  - `RootTrustPolicy::EmbedderRootsOnly` — trusts exclusively embedder-supplied root CAs (`CACertificates::EmbedderRootsOnly(roots)`).
  - `RootTrustPolicy::EmbedderAndWebPki` — combines embedder roots with WebPKI roots.
  - `RootTrustPolicy::EmbedderAndPlatform` — combines embedder roots with OS platform trust store.
  - `RootTrustPolicy::Default` — standard default trust store.
- **Live Root Reload & Mutual TLS:** Supports runtime root-store updates and mutual TLS client authentication via `Option<Arc<dyn rustls::client::ResolvesClientCert>>`.
- **`EmbedderCertVerifier` (`Send + Sync + Debug`):** Generic host verification hook enabling Australian (AU) / community root CAs and post-quantum (`ML-DSA`) X.509 certificate verification outside the MPL-2.0 engine tree.

---

## 5. Non-Extractable Host Keystore Delegation (`EmbedderKeystoreProvider`) (**Implemented**)

Reference implementation: `chora/components/shared/embedder/keystore.rs`.

To ensure secret cryptographic keys NEVER enter SpiderMonkey heap memory, WebCrypto delegates non-extractable key operations (`ML-DSA`, `ML-KEM`, `X-Wing`, `Ed25519`, `X25519`) to the host enclave via `HostKeyHandle { key_id: String, algorithm: String }` and `EmbedderKeystoreProvider`:

```rust
pub trait EmbedderKeystoreProvider: Send + Sync + Debug {
    fn sign(&self, key_id: &str, algorithm: &str, data: &[u8]) -> Result<Vec<u8>, String>;
    fn verify(&self, key_id: &str, algorithm: &str, data: &[u8], signature: &[u8]) -> Result<bool, String>;
    fn encapsulate(&self, key_id: &str, algorithm: &str) -> Result<(Vec<u8>, Vec<u8>), String>;
    fn decapsulate(&self, key_id: &str, algorithm: &str, ciphertext: &[u8]) -> Result<Vec<u8>, String>;
}
```

Hosts register their provider once at startup via `set_embedder_keystore_provider(Arc<dyn EmbedderKeystoreProvider>)` (backed by a process-wide `OnceLock<RwLock<Option<Arc<dyn EmbedderKeystoreProvider>>>>`) and retrieve it via `get_embedder_keystore_provider()`. Secret key material remains strictly inside the host hardware/enclave boundary.

---

## 6. Conformance Checklist

| Conformance ID | Requirement | Status |
| :--- | :--- | :--- |
| `CHORA-CONF-01` | Zero `qualia-*` or `webizen-*` dependencies inside `mediaprophet/chora`; MPL-2.0 headers preserved on all engine source files. | Implemented |
| `CHORA-CONF-02` | `ffi/capi` exports `chora_*` builder/lifecycle/waker symbols with single-thread instance safety contracts. | Implemented |
| `CHORA-CONF-03` | TLS 1.3 prioritizes `X25519MLKEM768` and supports `RootTrustPolicy`, `ResolvesClientCert`, and `EmbedderCertVerifier`. | Implemented |
| `CHORA-CONF-04` | WebCrypto delegates non-extractable PQ/classical key ops (`ML-DSA`, `ML-KEM`, `X-Wing`, `Ed25519`, `X25519`) via `EmbedderKeystoreProvider` without exposing secrets to SpiderMonkey. | Implemented |
| `CHORA-CONF-05` | Sibling worker built strictly from MPL-2.0 engine tree (E0 closure), repo renamed to `webizen-www-engine`, and transitive distribution notices audited (`CHORA-01`–`05`). | Proposed |
