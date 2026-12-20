# Qualia Qapp Loopback Protocol (WebView Compatibility Binding)

- **Spec ID:** `WCTS-0058`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Candidate Specification *(Compatibility Profile — see §1 for canonical `.qap` + Aether native path)*
- **Code Alignment Baseline:** `qualiaDB@0.0.41.6`, `etalon@0.0.41.6`, `qap-compiler@main`, `Aether`
  - **Implemented (Loopback WebView Compatibility):** `crates/qualia-client-core/src/qapps_protocol.rs`, `crates/qualia-client-core/src/qapp_registry.rs`, `crates/qualia-client-core/src/api.rs` (`start_qualia_protocol`, `issue_qapp_session_token`, `inspect_installed_qapp_readiness`).
  - **Implemented (Canonical Native `.qap` Path):** `qap-compiler` (`QAP\0` v1, 64-byte aligned zero-copy `mmap` container, `manifest/qap.q42.yaml`, `manifest/qap_manifest.cborld`, `QECP-87` signatures, Sanctuary Staging Quarantine — specified in [`qap-qar-container-standard.md`](qap-qar-container-standard.md), `WCTS-0021`) and **Aether** native RSX + VibeScript GUI toolkit (`WCTS-0052`).
- **Canonical Namespaces:** `https://ns.civics.au/qualiadb/formats#` (`qfmt:`), `https://ns.civics.au/webizen/fiduciary#` (`webizen:`).
- **License:** Copyright (c) 2026 Timothy Charles Holborn — Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`) / `PC-PAYDOWN-1.0`.

---

## 1. Scope & Reconciliation with Canonical Native `.qap` Packaging

This specification defines the **localhost HTTP WebView compatibility binding** (`127.0.0.1:4567..4600`) used when legacy WebView-hosted or unpacked directory Qapps are served on desktop hosts without triggering `file://` CORS failures.

**Architectural Hierarchy (Normative Reconciliation):**

| Layer / Packaging Model | Status | Authoritative Spec | Runtime Host |
| :--- | :--- | :--- | :--- |
| **Canonical `.qap` (`QAP\0` v1) Container** | **Canonical Production Target** | [`qap-qar-container-standard.md`](qap-qar-container-standard.md) (`WCTS-0021`) | **Aether native RSX** (`packages/native`, `Etalon`, VibeScript — `WCTS-0052`), zero-copy `mmap` |
| **Sanctuary Staging Quarantine** | **Mandatory Security Gate** | `WCTS-0021` (`sanctuary://qap/staging/collected`) | Enforces `collect != activate` and `QECP-87` verification before any `.qap` executes |
| **Loopback Directory Server (`qapp.json`)** | **WebView Compatibility Profile** | **This document (`WCTS-0058`)** | Wry/WebView compatibility host only; does NOT establish native production readiness |

**Explicit Boundary:** A successful loopback WebView launch under `WCTS-0058` is strictly a compatibility mechanism and MUST NOT be reported as native Aether/Etalon/VibeScript readiness or as a substitute for `QAP\0` v1 signature and Sanctuary Quarantine verification.

---

## 2. Manifest Layer Separation

Three distinct manifest surfaces exist across the ecosystem and MUST NOT be conflated:

1. **`manifest/qap.q42.yaml` + `manifest/qap_manifest.cborld` (Canonical `.qap`):** `yaml-ld-q42` v2.1 + deterministic CBOR-LD manifest embedded inside 64-byte aligned `QAP\0` v1 containers (`WCTS-0021`, `WCTS-0013`), signed with `QECP-87` (`Ed25519 + ML-DSA-87`).
2. **`qapp.json` (Loopback Compatibility Manifest):** Unpacked directory descriptor read by `crates/qualia-client-core/src/qapp_registry.rs` for legacy WebView launches (`name`, `version`, `required_shapes`, `dev_port`, `x_qualia.{entrypoints, requires, required_ontologies, required_models, local_daemon, chat_integration, ui_surfaces}`).
3. **Standalone `yaml-ld-q42` Workspace Manifests:** Declarative Webizen/Poet workspace and layout graphs (`WCTS-0013`).

---

## 3. Loopback Asset Server (`qapps_protocol.rs`)

### 3.1 Binding & Root

- **Bind Address:** `127.0.0.1` ONLY (never `0.0.0.0` or external interfaces).
- **Port Allocation:** First available port in `4567..4600`; started once per host process via `start_qualia_protocol()` and reused.
- **Directory Root:** `{storage_path}/Qapps/`, serving installed compatibility directories under `http://127.0.0.1:{port}/{qapp}/{asset}`.

### 3.2 Path Safety & Sanctuary Quarantine Coupling

- Leading `/` is stripped; `..` traversal and symlinks escaping `{storage_path}/Qapps/` MUST return `403 Forbidden`. Missing files return `404 Not Found`.
- **Quarantine Invariant (`WCTS-0021`):** Files residing in `sanctuary://qap/staging/collected` MUST NEVER be exposed under `{storage_path}/Qapps/` or served by the loopback server prior to explicit user activation and `QECP-87` verification.

### 3.3 Recognized Static MIME Types

`.html`, `.js` (compatibility web bundles only), `.css`, `.json`, `.png`, `.jpg`/`.jpeg`, `.svg`, `.wasm`, `.woff`/`.woff2`.

---

## 4. Launch Resolution & Context Parameters

When launching a compatibility Qapp from `{storage_path}/Qapps/{QappName}/qapp.json`:

1. Load `qapp.json` and resolve the requested entrypoint in `x_qualia.entrypoints`.
2. Preserve any `#fragment`.
3. Select base URL:
   - Dev server mode: `http://localhost:{dev_port}/{asset}`
   - Installed loopback mode: `http://127.0.0.1:{qualia_protocol_port}/{qapp}/{asset}`
   - Fallback (only when loopback server is inactive): `file:///...`
4. Append launch context query parameters:
   - `qualia_source`, `qualia_surface`, `qualia_parcel` *(legacy wire compatibility parameter name: `qualia_payload`)*, `qualia_token` (minted via `issue_qapp_session_token(qapp_name)` scoped to `required_shapes`), `qualia_daemon_port` (typically `4242` when local daemon is active), `qualia_qapp`.

---

## 5. Daemon Separation & Readiness Inspection

The loopback asset server is distinct from the main QualiaDB local daemon (`:4242`, `WCTS-0061`):
- The asset server serves static compatibility files and does NOT enforce graph query capabilities.
- The local daemon enforces capability tokens, SHACL shape gates, and fiduciary boundaries on `/health`, `/query`, and local bridge endpoints.
- Host pre-flight checks run `inspect_installed_qapp_readiness(qapp_name)` verifying declared capabilities, daemon liveness, required ontologies, and required models.

---

## 6. Trust Boundary & Security Considerations

1. **Loopback-Only Exposure:** Binding strictly to `127.0.0.1` prevents remote LAN/WAN access, but local browser processes on the same host share the loopback namespace; sensitive graph operations MUST require authenticated daemon tokens (`qualia_token`) and native `webizen:InformaticsFiduciary` consent gates.
2. **Migration Path to Native `.qap`:** New applications authored for the human-centric web SHOULD target `qap-compiler` `.qap` (`QAP\0` v1) packages with Aether native RSX and VibeScript (`WCTS-0021`, `WCTS-0050`, `WCTS-0052`), eliminating the localhost HTTP asset server entirely.
3. **URI Handler:** `qualia:` OS deep-link registration is currently implemented on Windows registry paths and is a no-op on other targets until Aether native host integration completes.

---

## 7. References

- [`WCTS-0021` — `qap-qar-container-standard.md`](qap-qar-container-standard.md) — Canonical `.qap` (`QAP\0` v1) & Sanctuary Staging Quarantine.
- [`WCTS-0052` — `aether-native-ui-chora-bridge-standard.md`](aether-native-ui-chora-bridge-standard.md) — Aether native RSX GUI toolkit.
- [`WCTS-0061` — `solid-qchk-local-bridge-profile.md`](solid-qchk-local-bridge-profile.md) — `:4242` local daemon bridge.
- Code anchors: `crates/qualia-client-core/src/{qapps_protocol.rs,qapp_registry.rs,api.rs}`.
