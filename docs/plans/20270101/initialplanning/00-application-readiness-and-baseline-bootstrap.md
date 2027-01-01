# `00` — Application Readiness & Phase 0 Baseline Bootstrap

**Copyright (c) 2026–2027 Timothy Charles Holborn.** Licensed under Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International (`CC BY-NC-ND 4.0`), transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Article 27(2) and ICESCR Article 15(1)(c)).

> **Governing Principle:** Before implementing *any* new complex requirement from v3.2 (`WP-AUTH-01..22`), **all existing substrates and applications must build, launch, and pass deterministic Posture P0 (`--no-ai-agents`) smoke tests coherently across Linux (and target OSes)**. Layering cryptographic Braid evaluation, modal authorisation, walletless ZKPs, or `HR01..HR12` cartridges onto drifted branches or broken cross-repo pins will guarantee deadlock and duplicate work.

---

## 1. Five Concrete Blockers Preventing Applications from Running Properly Today

Read-only inspection across `/home/antigravity/mediaprophet/` and GitHub remote refs (1 January 2027) identified **five root blockers**:

### 1.1 Blocker 1 — Single-Branch Default Mount Divergence (`main`/`master`/`stable` vs. Frontier Branches)

Every repository in this environment is cloned with a single-branch default refspec (`+refs/heads/<default>:refs/remotes/origin/<default>`). In **most** repositories, the native Aether/Etalon/QualiaDB v2.5/`.qap` overhaul lives on non-default frontier branches while the mounted default branch holds an older legacy prototype:

| Repository | Mounted Default Branch (`HEAD`) | Remote Frontier Branch(es) | What Breaks / Is Missing on Default Mount Today |
| :--- | :--- | :--- | :--- |
| **`qualiaDB`** | `main` (`51d1521`, 31 active crates, `0.0.41`) | `0.0.41.7` (`8777d2e`, 58 crates)<br>`0.0.41.8` (`5a4f10a`, **78 crates**)<br>`feat/v25-bio-pouw-guilds` (`573ccaa`) | Missing extracted QualiaDB v2.5 & `.p64` v5.0 crates (`qualia-authority`, `qualia-vault`, `qualia-juris`, `qualia-license`, `qualia-qdnf`, `qualia-pouw`, `qualia-pouw-guilds`, `qualia-bio-pouw`, `qualia-snow`, `qualia-utxo`, `qualia-currency`, `qualia-broker`, `qualia-tax`, `qualia-tax-vault`, `qualia-fx-bridge`, `qualia-carriage`, `qualia-esg`, `qualia-compliance`, `hmc-kit`, `qualia-p64-runtime`, `qualia-p64-remuneration`, `qualia-p64-scorer`, `qualia-p64-trunks`, `qualia-token-media`, `etalon-token-crest`, etc.). Also lacks `ml-dsa-87` and `Plonky3 0.8.0`. |
| **`etalon`** | `stable` (`6ace6cc` = `0.0.41`) | `0.0.41.7` (`25eabc9`)<br>`0.0.41.8` (`f447757`) | Still names shader crates **`naga*`** instead of **`prism*`** (`../etalon/prism`), immediately breaking `[patch]` tables in `Aether/packages/chora-worker`, `webizen-website`, `poet`, `wellfair`, `cooperative-projects`, and `webizen-browser`. |
| **`Aether`** | `main` (`1b22fce`, `0.8.0-alpha.3`, `rust 1.99.0`) | `0.0.41.7` (`5481334`)<br>`0.0.41.8` (`733c0f4`)<br>`wp5-aether-chrome-polish` (`7d159ea`) | Default `main` has clean-room `vendor/chora` and input/resize fixes; `0.0.41.7`/`0.0.41.8` unify `etalon`/`hypermedia-production` pins and add look-dev/Harding guard components and `PaintTextCache` LRU. |
| **`poet`** | `main` (`49f9c40`) | `0.0.41.7` (`0844565`)<br>`feat/v25-bio-pouw-guilds` (`ca85ee4`) | **No root `Cargo.toml`, no `qap.q42.yaml`, no `poet-aether-ui`.** Only legacy `qualia-ui` (`v0.0.34` browser WASM `web-sys`) + HTML/JS mockups. Frontier `0.0.41.7` is a full 6-member Rust workspace (`poet-aether-ui`, `geometry`, `spatial-authoring`, `native` [`poet-cli`], `wasm`, `mobile-wasm`, `qap.q42.yaml`, `vibe/*.vibe`). |
| **`wellfair`** | `master` (`b4bb5f1`) | `0.0.41.7` (`d663b41`)<br>`feat/v25-bio-pouw-guilds` (`65f03da`) | **No root `Cargo.toml`, no `wellfair-aether-ui`, no `qap.q42.yaml`.** Only Python/Streamlit (`ui/app.py`) + standalone `oxigraph` WASM `wellfare-core`. Frontier `0.0.41.7` is a 3-member Rust workspace (`wellfair-core-q42`, `wellfair-aether-ui`, `native` [`wellfair-native`], `qap.q42.yaml`, `vibe/`). |
| **`cooperative-projects`** | `main` (`135d1b0` = `0.0.40.8.1`) | `0.0.41.7` (`e099221`)<br>`0.0.41-cooperative-projects-overhaul` (`63416b2`) | Only 6 `serde`-only headless domain crates (license still says `"MIT OR Apache-2.0"`, **no GUI binary, no `qap.q42.yaml`**). Frontier `0.0.41.7` adds `coop-wallet-directory-chat`, `coop-aether-ui`, `native` [`coop-projects-native`], `qap.q42.yaml`, `vibe/`, and corrects license to `"CC-BY-NC-ND-4.0"`. |
| **`webizen-browser`** | `main` (`c96b439`, June 2026) | `dual-stack-native-v1` (`22d190a`, `v0.1.0-dev`) | Legacy Tauri 1.5 + **prohibited upstream `wgpu 0.19.4`** + **upstream `dioxus 0.7.9`**. Frontier `dual-stack-native-v1` is the complete 11-crate + 1-worker Aether Native Dual-Stack 2D/3D Browser (`webizen-browser-app` + `workers/chora-2d-worker`, zero Tauri/Wry/MPL-2.0). |
| **`chora`** | `main` (`f42e01c68`) | `clean-room-main` (`0f8f434`)<br>`wp1-chora-engine-parity` (`6c02a82`) | Default `main` is the Servo MPL-2.0 tree (`components/servo`). `Aether/packages/chora-worker` and `webizen-browser/workers/chora-2d-worker` path-depend on **clean-room zero-MPL `chora/crates/*`** from `clean-room-main`/`wp1-chora-engine-parity`. Separate MPL-2.0 Servo tree lives on `mediaprophet/chora-engine` / `WebCivics/chora` (pushed `2026-12-30`). |
| **`hypermedia-production`** | `main` (`5c13120`) | `0.0.41.7` (`bc2e813`)<br>`0.0.41.8` (`33851d0`) | `0.0.41.7`+ carries the `1,300`-morphism catalog (`3,900` `NQuin48` triples), `locus-geospatial-codecs`, and HDR vector shaders pinned by `Aether`, `poet`, and `synth`. |
| **`synth`** | `main` (`1601d60` = `v0.0.41.34`) | `0.0.41.7` (`05eadcf` = `v0.0.41.35`)<br>`0.0.41.8` (`42d12b6`) | `0.0.41.7`+ aligns onto `1,300` morphisms & `.p64` v5.0 (`synth-p64-forge`). |
| **`vibe-script`** | `main` (`5b36140`) | `0.0.41.7` (`883dd09`)<br>`0.0.41.8` (`b8903e6`) | `tools/ci/engine-source.json` pins `qualiaDB` commit `a60fa5b18`, out of sync with mounted `qualiaDB` `main` (`51d1521`). |
| **`anvil`** | `main` (`0334faa`, standalone) | `0.0.41.7` (`821d20f`)<br>`feat/v25-bio-pouw-guilds` (`5bb060a`) | Standalone `main` compiles immediately with `prism` naming; `0.0.41.7` adds `AnvilP64ResidencyScheduler`, `VecDotI32M31`, and Linux `RAPL`/`hwmon` telemetry. |
| **`qap-compiler`** | `main` (`1280bfe`, standalone) | `0.0.41.8` (`dbb1ff5`) | Standalone `main` compiles immediately; `0.0.41.8` adds CBOR `size_hint` clamping & `Zeroizing` seed buffers. |
| **`license`** | `main` (`91f0061`, Python `>=3.11`) | `0.0.41.7` (`f77bd0f`) | Standalone zero-pip-dep Python suite; `0.0.41.7` adds `HealthCommonsOpenMedicinePolicy` and `P64SpecialistRemunerationPolicy`. |
| **`webizen-website`** | `main` (`016cfad`) | `0.0.41.7` (`11e751d`) | `native/world-host` & `native/data-pack-builder` require `etalon` `prism` + `qualiaDB` `0.0.41.7`+ (plus path fix below). |

> **Target Convergence Branch (`0.0.41.9`):** `qualiaDB` is now branched to **`0.0.41.9`** from `origin/0.0.41.8` (`95ed2982`, incorporating the Wave 3 SCC extraction to **78 crates**, `0` non-trivial crate SCCs, and `-49.7%` peak compile RSS to `5.933 GiB` — see [`../../optimisation-audit-2026-12-31/11-wave3-scc-extraction-and-final-verification-report.md`](../../optimisation-audit-2026-12-31/11-wave3-scc-extraction-and-final-verification-report.md)). When exiting docs-only mode into Phase 0 `Tier B0-0`, cut matching `0.0.41.9` branches across the sibling repositories from their latest verified frontier heads (`0.0.41.8` / `0.0.41.7` / `dual-stack-native-v1` / `clean-room-main`).

---

### 1.2 Blocker 2 — Unmounted Required Host, Shell & Ontology Repositories on GitHub

Several repositories named as core runtime prerequisites in v3.2 are **not currently mounted** in `/home/antigravity/mediaprophet/`:

| GitHub Repository | Last Push | Role | Integration Notes |
| :--- | :--- | :--- | :--- |
| **`mediaprophet/webizen-os-shell`** | `2026-12-11` | Primary Aether Native + Etalon `vello` spatial OS shell & `webizen-hostd` daemon (`v0.0.41`, replaces legacy Tauri `webizen-desktop`) | Its `Cargo.toml` uses `../../Aether/...` expecting 2-level nesting (`<root>/webizenai/webizen-os-shell`) — either mount at that depth or normalize `../../` → `../`. |
| **`mediaprophet/webizen-host`** | `2026-12-07` | 9-crate + `webizen-host-attestation` Linux VPS, QDNF, Q-CDN, DNS, sandbox, stewardship, economics & `AnchorDataboxBridge` host (`v0.0.40`/`v0.0.41.1`) | Path-depends on `../qualiaDB/crates/vibe` and patches `vibescript-abi`. |
| **`mediaprophet/chora-engine`** / **`WebCivics/chora`** | `2026-12-30` | Separate MPL-2.0 Servo/SpiderMonkey old-web engine sibling worker | Keep completely separate from clean-room `mediaprophet/chora` (`clean-room-main`) and Ring B QualiaDB crates (`DEC-07`). |
| **`WebCivics/WebCivics-Databox`** *(and/or `mediaprophet/Solid-CSS-Databox`)* | `2026-09-27` | Refactored Community Solid Server personal/family/organisational Databox off-ramp | Paired with `qualia-solid-bridge` and `webizen-host`'s `AnchorDataboxBridge` (`/public/shards/{000..fff}.q42`, LDN inbox). |
| **`WebCivics/ns`** | `2026-11-05` | Canonical CML, WellFair, Care, HR & Poiesis ontology source repository | Needed by `APP-PIPE-01` (`hr-core-seed-v1.q42` compiler). |
| **`mediaprophet/webizen-desktop`** | `2026-11-26` | Legacy Tauri v2 behavioral reference harness | **Explicitly NOT the native production shell**; retain read-only for feature parity checks only. |

---

### 1.3 Blocker 3 — Hardcoded Windows `C:/github/...` Paths & Launcher Scripts on Linux

Three concrete cross-platform portability defects exist right now on disk:

1. **`/home/antigravity/mediaprophet/webizen-website/native/data-pack-builder/Cargo.toml` (lines 20, 29–65):** Contains **34 hardcoded `C:/github/qualiaDB/...` and `C:/github/etalon/...`** path/patch entries. Must be normalized to relative paths (`../../../qualiaDB/...`, `../../../etalon/...`).
2. **`/home/antigravity/mediaprophet/qap-compiler/crates/qapc-cli/src/main.rs` (lines 460–462):** `qapc build-all` hardcodes `"C:/github/poet"`, `"C:/github/wellfair"`, and `"C:/github/cooperative-projects"`. Must be updated to check relative paths (`../poet`, `../wellfair`, `../cooperative-projects`) or accept `--workspace-root` / env override. *(Workaround until fixed: invoke `qapc build ../poet`, `qapc build ../wellfair`, `qapc build ../cooperative-projects` individually.)*
3. **`/home/antigravity/mediaprophet/license/`:** Root launcher scripts (`license-generator.cmd`/`.ps1`) are Windows-only. Document/add POSIX `python3 -m unittest discover -s tests` and `python3 src/license_generator.py` entrypoints.

---

### 1.4 Blocker 4 — Internal Data-Integrity & Cross-Platform Defects to Fix Before Building Auth/Braid Layers

Auditing `qualiaDB` (`main` @ `51d1521`) and `qap-compiler` (`main` @ `1280bfe`) uncovered **four concrete defects** that directly affect Braid, `.qap`, Vault, and VibeScript correctness:

| Defect | Exact File & Line(s) | Symptom & Risk | Required Phase 0 Fix |
| :--- | :--- | :--- | :--- |
| **`NQuin` 4-field vs. 5-field XOR parity mismatch** | `qualia-core-db`: `modalities/logic/deontic.rs:301,400`, `governance/webizen/arena.rs:110`, `governance/webizen/vm.rs:25`, `governance/consent_contract.rs:178`; `q_turtle!` (`lib.rs:1665–1674`), `agreement.rs:67`, `query/temporal_graph.rs:104`; `qualia-cooperative-core/src/record.rs:22–43` (8B align + 4-field XOR); `qap-format-core/src/lib.rs:64–108` (`0x4200_0000_0000_0000` rotated tag) | `NQuin::verify_ecc_parity()` (`lib.rs:1297`) and `vibescript_abi::NQuin48::verify_parity()` expect **5-field XOR** (`s ^ p ^ o ^ c ^ m`). Records written with 4-field XOR (omitting non-zero `metadata`) or `parity: 0` silently fail parity checks! | Standardize every `qualiaDB` / `cooperative-core` writer onto `NQuin::calculate_parity` (5-field XOR, `align(16)`); reconcile `qap-format-core`'s distinct `NQuin48` tag or document explicit wire conversion at the `.qap` boundary. |
| **`q_hash` 60-bit vs. 64-bit divergence** | `crates/qualia-core-db/src/lib.rs:1648–1659` (masks to `& 0x0FFF_FFFF_FFFF_FFFF`) vs. `crates/vibescript-abi/src/identity.rs:12–21` (unmasked 64-bit FNV-1a) | Cross-ABI hashes computed inside VibeScript providers diverge from `qualia-core-db` hashes whenever bits `60..63` are non-zero, breaking `NQuin` lookups and colliding with inline datatype/MSB flags. | Unify `vibescript_abi::identity::q_hash` to match the 60-bit mask (`& 0x0FFF_FFFF_FFFF_FFFF`) with a cross-crate regression test (or add explicit `q_hash_raw64` for non-`NQuin` digests). |
| **Non-Windows `KeyVault::open_native_secure` unimplemented** | `crates/qualia-core-db/src/identity/key_vault.rs:194–196` | Returns `"not qualified on this target"` on Linux/macOS (only Windows binds `windows_native_keyring_store::Store`). Blocks native Linux `webizen-os-shell`, `webizen-host`, `poet`, and `wellfair` from using OS-secured vaults! | Implement Linux backend (`mlock` + Secret Service / Linux kernel `keyctl` or Argon2id-sealed Sanctuary `.q42` keystore outside cloud-sync paths) plus macOS Keychain backend before Stage B1. |
| **Cascaded pin / toolchain drift** | `qualiaDB` (`main` `etalon @ 057545fc`, `aether @ d5ccce3b`), `Aether` (`etalon @ c91ad731`, `rust-version = "1.99.0"`), `webizen-browser` (`rust-version = "1.99.0"`), `qualiaDB` CI (`1.96.1`) | Duplicate crates, `naga`/`prism` mismatch, and MSRV failures when compiling workspaces together. | Lock a single Rust toolchain (`>= 1.99.0`, devbox has `1.100.0`) and single coherent commit set for `etalon` → `qualiaDB` → `hypermedia-production` → `Aether` → apps. |

*(Also verify `crates/qualia-core-db/src/modalities/` opcode allocations above `0x4F`: `calculus`, `defeasible`, `qubo`, `hydrology`, `botany`, `socioeconomics`, `dns`, and `mini_parser` share `0x50–0x5C`; `holographic_scene` and `spatiotemporal_predicates` share `0x70–0x7F` — confirm every dispatch path checks `quin_type` per `frame_layout.rs`.)*

---

### 1.5 Blocker 5 — Unclosed Aether Native Production Runtime Gates

Per `Aether/notes/architecture/13-NATIVE-PRODUCTION.md` and `14-IMPLEMENTATION-TRACKER.md`, **compilation alone does not establish native application readiness**. The following runtime gates remain open and must be closed during Phase 0 `Tier B0-3` / `B0-4`:

- **Real pixel presentation & fallback:** Verify `vello` full-GPU compute and `vello-cpu-softbuffer` fallback on Linux (Wayland / Xvfb + Lavapipe/Vulkan), plus GPU device-loss recovery and suspend/resume.
- **Multi-window lifecycle & input:** First window + auxiliary windows (`MainStage`, `OrbOverlay`, `UrgentAlertModal`, `AuxiliaryToolPalette`), focus, IME surrounding-delete, clipboard, resize/scale changes, zero reachable `panic!` paths.
- **Canonical host integration (`aether-qualia-host`):** Real `.q42` graph read, bounded subscription update + auto-clear on revocation, authorized VibeScript `use_vibe_action` execution via `SentinelPolicyGate`, cancellation/teardown on window close.
- **Sibling-process web isolation (`chora-2d-worker` & MPL `chora-engine`):** Verified copied-frame pixel delivery, route-stamped input/focus/IME forwarding, navigation cancellation, and OS process containment.
- **Packaging & installed launch:** Clean `.deb` / `.tar.gz` / `.dmg` / `.exe` launch without `libwebkit2gtk` where Debian native profiles forbid it (`qap-compiler` `verify-debian-binary.sh`).

---

## 2. Ordered Phase 0 Bootstrap Sequence (`Tier B0-0` → `Tier B0-5`)

No `WP-AUTH-*` work packet begins implementation until its prerequisite tier below is green on a single coherent commit matrix (recorded in a reproducible lock manifest).

### `Tier B0-0` — Workspace Topology, Branch Convergence (`0.0.41.9`) & Path Hygiene
1. **Cut matching `0.0.41.9` branches across all sibling repos** (do **not** mix `main`/`master`/`stable` with `0.0.41.x`):
   - **Already branched:** `qualiaDB` → **`0.0.41.9`** (from `origin/0.0.41.8` @ `95ed2982`).
   - **Cut `0.0.41.9` from `0.0.41.8`:** `etalon` (`f447757b`), `hypermedia-production` (`33851d0a`), `Aether` (`733c0f4e`), `synth` (`42d12b68`), `vibe-script` (`b8903e6c`), `qap-compiler` (`dbb1ff55`).
   - **Cut `0.0.41.9` from `0.0.41.7`:** `anvil` (`821d20ff`), `license` (`f77bd0fe`), `poet` (`08445654`), `wellfair` (`d663b419`), `cooperative-projects` (`e099221e`), `webizen-website` (`11e751d5`).
   - **Cut `0.0.41.9` from `dual-stack-native-v1`:** `webizen-browser` (`22d190a5`).
   - **Clean-room `chora`:** `clean-room-main` / `wp1-chora-engine-parity` (keeping MPL-2.0 `mediaprophet/chora-engine` / `WebCivics/chora` in a **separate directory** outside the Ring B workspace).
2. **Attach/clone missing companion repos** (`webizen-os-shell`, `webizen-host`, `WebCivics/WebCivics-Databox`, `WebCivics/ns`) into the sibling workspace layout with verified relative paths.
3. **Fix hardcoded Windows paths:** `webizen-website/native/data-pack-builder/Cargo.toml` and `qap-compiler/crates/qapc-cli/src/main.rs`.
4. **Verify toolchain:** `rustc --version` (`>= 1.99.0`), system GTK/Wayland/Vulkan/Lavapipe dev libs, Python `>= 3.11`.

**Exit Gate `B0-0`:** Clean path resolution (`cargo metadata --no-deps` succeeds in every workspace with zero missing sibling paths or `C:/` strings).

### `Tier B0-1` — Standalone Zero-External-Dep Foundations
Build and test strictly in parallel/independent order (zero dependency on `qualiaDB` or `Aether`):
1. `anvil`: `cargo test --workspace` + `anvil-scraper probe` produces a valid 64-byte `.np64` (`NodeProfile64`) on Linux.
2. `qap-compiler`: `cargo test --workspace` + compile the 3 built-in example `.qap`s (`reference-qap`, `iot-robotics-headless-qap`, `iot-shop-signage-display-qap`).
3. `license`: `python3 -m unittest discover -s tests` (verifies `26/26` on `0.0.41.7`, including `PC-PAYDOWN-1.0` `paydown_gate.py` and `qlic:P64SpecialistRemunerationPolicy`).

**Exit Gate `B0-1`:** All 3 standalone test suites green; live Linux `.np64` generated.

### `Tier B0-2` — Core Substrates (`etalon`, `qualiaDB`, `vibe-script`, `hypermedia-production`)
Strict dependency order:
1. **`etalon`** (`0.0.41.7`/`0.0.41.8`, `prism` crate layout): `cargo check --workspace` (excluding proprietary vendor adapters), verify `prism`, `etalon-nquin`, `etalon-inference-kernel`, `etalon-sim`, `etalon-render`.
2. **`qualiaDB`** (`0.0.41.7`/`0.0.41.8`):
   - Apply the **Phase 0 fixes** (`NQuin` 5-field XOR parity unification, `vibescript_abi::identity::q_hash` 60-bit mask fix, Linux `KeyVault::open_native_secure` implementation, and `qualia-core-db` `etalon` pin alignment).
   - Run `cargo test -p qualia-vault -p qualia-authority -p qualia-juris -p qualia-license -p qualia-qdnf -p qualia-pouw -p qualia-snow -p qualia-utxo -p qualia-currency -p qualia-broker -p qualia-tax -p hmc-kit -p qualia-p64-runtime`.
   - Build `qualia-cli` and start the `:4242` local daemon smoke test (QDNF session init + 5 usage meters + zero-alloc `SlgArena` health check).
3. **`vibe-script`**: Update `tools/ci/engine-source.json` to match `qualiaDB`, run `cargo test --workspace` (`vibe-lsp`, `vibe-play`, `vibe-docs`, `vibe-tooling`).
4. **`hypermedia-production`**: Verify `1,300`-morphism catalog & `3,900` `NQuin48` contract triples + `locus-geospatial-codecs` (`42/42`).

**Exit Gate `B0-2`:** All 4 substrate repos green against identical `etalon` and `qualiaDB` revisions; `:4242` `qualia-cli` daemon answers health/query probes; parity + `q_hash` + Linux `KeyVault` unit tests pass.

### `Tier B0-3` — Native UI Toolkit & Isolated Web Engine Worker (`chora`, `Aether`)
1. **`chora`** (`clean-room-main`/`wp1-chora-engine-parity`): verify clean-room `chora/crates/*` compile against `../etalon/prism`. *(Keep MPL-2.0 `chora-engine` build separate if qualifying legacy SpiderMonkey sites.)*
2. **`Aether`** (`0.0.41.7`/`0.0.41.8`):
   - Verify root workspace (`aether-native-dom`, `aether-native` under `vello` + `vello-hybrid` + `vello-cpu-softbuffer`, `refract`).
   - Verify excluded sub-workspaces: `packages/qualia-host`, `packages/chora-bridge-protocol`, `packages/chora-client`, `packages/chora-worker`.
   - Run **real windowed/Xvfb pixel smoke probe** (single window, auxiliary window open/close, keyboard/IME/clipboard, resize, `EtalonSurfaceWidget` + `EtalonVectorWidget` draw, `qualia-host` `.q42` subscription + VibeScript eval + teardown, `chora-worker` copied-frame round-trip).

**Exit Gate `B0-3`:** Zero `wgpu` package leaks in `Aether` metadata; all 4 excluded sub-workspaces pass tests; visual screenshot/pixel probe captured on Linux.

### `Tier B0-4` — All 8 Application Surfaces Running in Posture P0 (`--no-ai-agents`)
**Build order is strictly constrained by cross-app Rust dependencies** (notably **`poet` MUST build before `wellfair`** because `wellfair-core-q42` and `wellfair-aether-ui` depend on `../poet/crates/poet-aether-ui`!):

| Order | Application | Repo & Target Command (Post-Branch Convergence) | Minimum Runnable Gate (MRG — Deterministic `P0`) |
| :---: | :--- | :--- | :--- |
| **1** | **Poet** | `poet`: `cargo run -p poet-cli --features native-graphical` | Native Aether window launches; opens `.q42` Ontology Studio, 10D Thoughtware Galaxy, Story Studio, evaluates a `.vibe` cell live without Cargo rebuild. |
| **2** | **WellFair** *(depends on Poet!)* | `wellfair`: `cargo run -p wellfair-native --features native-graphical` | Native Aether window launches; initializes `SanctuaryVault` on Linux, switches Decoy vs. Real PIN, opens health/dietary/HRA views without cloud connectivity. |
| **3** | **Cooperative Projects** | `cooperative-projects`: `cargo run -p coop-projects-native` | Native Aether window launches; loads `coop-ledger` double-entry + `coop-plan` CPM/EVM + `coop-qapp` assertions + `coop-wallet-directory-chat` cleanly. |
| **4** | **Webizen Browser** | `webizen-browser`: build `workers/chora-2d-worker` + `cargo run -p webizen-browser-app` | Dual-stack window opens: local `.10d` 3D Etalon viewport AND OS-isolated Chora 2D web worker frame render with route-stamped input & `<canvas id="native-world">` handshake. |
| **5** | **Webizen OS Shell** | `webizen-os-shell`: `webizen-hostd` + `webizen-os-shell` | Unified spatial OS shell connects to `:4242` `qualia-cli` / `webizen-hostd`, mounts User-Organised Directory, projects Poet/WellFair/Co-op entries. |
| **6** | **Webizen Host + Databox** | `webizen-host` + `WebCivics-Databox` / `Solid-CSS-Databox` | Localhost QDNF + Solid LDP + `/public/shards/{000..fff}.q42` endpoint responds; `qualia-solid-bridge` syncs a test `.q42` snapshot cleanly. |
| **7** | **Webizen Website / World Host** | `webizen-website`: build `native/world-host` + `native/data-pack-builder`, serve `tooling/world_server.py --port 8800` | WebGL2/WebGPU WASM world loads with `.q42.yaml` boot + `:4242` bridge handshake (`verify_dual_backend` smoke). |
| **8** | **Webizen AI Synth** *(Authoring Tool)* | `synth` (`v0.0.41.35`): build CLI + MCP server | `synth find`, `synth validate_model`, `1,300`-morphism catalog query succeed against synced `hypermedia-production` & `qualiaDB`. |

*(Legacy note: `wellfair`'s Python/Streamlit UI and `webizen-browser` `main`'s Tauri 1.5 shell are **not** acceptance targets for native readiness — retain only as historical behavioral references.)*

### `Tier B0-5` — End-to-End `.qap` Packaging, Quarantine & `.qar` Cold-Archive Gate
1. Compile `poet.qap`, `wellfair.qap`, `cooperative-projects.qap`, `reference-qap.qap`, `iot-robotics-headless.qap`, and `iot-shop-signage-display.qap` directly from source via `qapc` (replacing stale pre-built `dist/*.qap` files).
2. Verify `QAP\0` 64B alignment, `L0–L6` `yaml-ld-q42/v2` schema, `compatibility_matrix.json`, and QECP signature verification (`qapc verify`).
3. Verify Sanctuary Staging Quarantine: newly collected `.qap` enters `sanctuary://qap/staging/collected`, `evaluate_vibe_module` fails closed, and `activate_by_natural_person` succeeds only after explicit human consent + trusted key check.
4. Verify `.qar` cold-storage lineage archive chain (`ecosystem-qap-lineage.qar`) preserves all 4 bitemporal timestamps and unbroken SHA-256 chain links.
5. Verify Debian native profiles (`verify-debian-binary.sh`): zero `libwebkit2gtk` leakage in `host`, `desktop`, `subsystem`, `mobile`, `iot-headless`, and `iot-display` builds.

---

## 3. Handoff to `Stage B0` (v3.2 Implementation)

Only once **`Tier B0-0` through `Tier B0-5`** record executable pass receipts on a pinned multi-repo commit matrix do we unlock the v3.2 architecture work packets in [`08-requirements-traceability-and-staged-roadmap.md`](./08-requirements-traceability-and-staged-roadmap.md) (`WP-AUTH-01..22`).

For the exact codebase alignment decisions governing *how* those work packets map onto existing crates without rewrites or ABI breaks, proceed to [`01-codebase-alignment-and-divergence-ledger.md`](./01-codebase-alignment-and-divergence-ledger.md).
