# Dimension 4: Cargo Workspace, Compile Time, Dependency Graph & Binary Size

**Audit Date:** 2026-12-31 · **Revision 4 (Wave 1–2 Committed & Git Pins Unified):** 2026-12-31  
**Dimension:** Release/`webizen-*` profiles, cross-repo git-rev split brain, `Cargo.lock` duplicate crates, monolith crate decomposition (`codegen-units = 16`), feature-flag pruning, and native/WASM binary size  
**Navigation:** [← Master Index](README.md) · [CPU & Zero-Heap](01-cpu-memory-zero-heap-hotpaths.md) · [GPU & Etalon](02-gpu-etalon-rendering-compute.md) · [Storage & I/O](03-storage-io-containers.md)

---

## 1. Cross-Repository Git Revision Split-Brain Matrix

Empirical `Cargo.lock` inspection (re-verified 2026-12-31 Rev 4 — **all `etalon`/`prism`, `hypermedia-production`, and `qualiaDB` pins unified and committed!**):

| Consumer Repo | `etalon` rev(s) in `Cargo.lock` | `hypermedia-production` rev(s) | `Aether` rev | `qualiaDB` rev | `anvil` rev |
|---|---|---|---|---|---|
| **`etalon`** (HEAD `25eabc9567dc`) | path | — | — | — | `821d20ff1488` (2) |
| **`qualiaDB`** (HEAD `50aa44d4671f`) | **`25eabc9567dc`** *(unified!)* | — | `d0fec304cbf9` *(optional bump)* | path | `821d20ff1488` (2) |
| **`vibe-script`** (HEAD `883dd09`) | **`25eabc9567dc`** *(unified!)* | — | — | — | `821d20ff1488` (2) |
| **`hypermedia-production`** (HEAD `bc2e813cf276`) | **`25eabc9567dc`** *(unified!)* | path | — | **`50aa44d4671f`** *(unified!)* | `821d20ff1488` (2) |
| **`synth`** (HEAD `05eadcf1`) | **`25eabc9567dc`** *(unified!)* | **`bc2e813cf276`** *(unified!)* | **`54813346013d`** *(unified!)* | **`50aa44d4671f`** *(unified!)* | `821d20ff1488` (2) |
| **`Aether`** (HEAD `54813346013d`) | **`25eabc9567dc`** *(unified!)* | **`bc2e813cf276`** *(unified!)* | path | — | — |
| **`qap-compiler`** (HEAD `1280bfe`) | — | — | — | — | — |

### OPT-BLD-01 — Unify Cross-Repo Git Revisions (`etalon`, `hypermedia-production`, `Aether`)
- **Status:** `✅ IMPLEMENTED (Committed 2026-12-31 Rev 4)` · **Severity:** `P0 Critical`
- **Verification Note (2026-12-31 Rev 4):** Unified and committed across all workspaces (`qualiaDB` `50aa44d46`, `etalon` `25eabc9567dc`, `hypermedia-production` `bc2e813cf276`, `synth` `05eadcf1`, `Aether` `54813346013d`, `vibe-script` `883dd09`). Zero duplicate `etalon`/`prism` or `hypermedia-production` revisions remain in any `Cargo.lock`.
  - `etalon`: `25eabc9567dc` across `qualiaDB`, `vibe-script`, `hypermedia-production`, `synth`, and `Aether`.
  - `hypermedia-production`: `bc2e813cf276` across `synth` and `Aether`.
  - `qualiaDB`: `50aa44d4671f` across `hypermedia-production` and `synth`.
  - `Aether`: `54813346013d` in `synth` (optional follow-up: bump `qualiaDB/Cargo.toml:L152` from `d0fec304cbf9` → `54813346013d`).

---

## 2. `Cargo.lock` Duplicate Dependency Scorecard

*(Rev 4 post-unification counts — `qualiaDB`: 1,540 pkgs / 235 dups; `etalon`: 530 / 36; `hypermedia-production`: 848 / 79; `synth`: 1,118 / 99; `Aether`: 1,474 / 148; `vibe-script`: 64 / 3; `qap-compiler`: 47 / 1 — baseline breakdown below kept for duplicate-crate diagnosis.)*

| Repo | Total Packages | Duplicate Names | Git-Sourced Crates | Worst Duplicates |
|---|---:|---:|---:|---|
| **`qualiaDB`** | 1,540 | **191** | 71 | `hashbrown` (6), `base64` (4), `digest` (4), `itertools` (4), `webpki-roots` (4), `windows-sys` (4), `sha2` (3), `syn` (3), `rand` (3) |
| **`Aether`** | 1,486 | **122** | 34 | `windows-sys` (5), `hashbrown` (4), `itertools` (4), `toml_edit` (4), `base64` (3), `bit-set` (3), `phf` (3), `syn` (3), `etalon*` (2) |
| **`synth`** | 1,132 | **99** | 178 | `windows-sys` (5), `bit-vec` (3), `getrandom` (3), `hashbrown` (3), `libloading` (3), `rand` (3), `syn` (3), `etalon*` (2), `hypermedia*` (2) |
| **`hypermedia-production`** | 861 | **83** | 57 | `windows-sys` (4), `bit-vec` (3), `getrandom` (3), `hashbrown` (3), `quick-xml` (3), `curve25519-dalek` (2), `etalon*` (2) |
| **`etalon`** | 530 | **32** | 3 | `getrandom` (3), `linux-raw-sys` (3), `redox_syscall` (3), `windows-sys` (3), `syn` (2), `thiserror` (2) |
| **`vibe-script`** | 64 | **3** | 8 | `cpufeatures` (2), `windows-link` (2), `windows-sys` (2) |
| **`qap-compiler`** | 47 | **1** | 0 | `syn` (2) |

### OPT-BLD-02 — Consolidate Duplicate PQC / Crypto & Core Utility Major Versions
- **Status:** `🔴 OPEN` · **Severity:** `P1 High`
- **Recommended Optimisation:** Feature-gate `fips205` (12 SLH-DSA sets), `ml-dsa-44`, and `ml-kem-512`; converge `qap-compiler` and `qualiaDB` onto one canonical PQC/crypto major set (`ed25519-dalek`, `sha2`, `zeroize`, `ciborium`). *(Note: `qap-compiler`'s `QecpKeypair` now zeroizes seeds on `Drop` via `write_volatile`.)*

---

## 3. Cargo Profile Audit Matrix (Updated 2026-12-31 Rev 2)

| Repo | `[profile.release]` | `[profile.webizen-host]` | `[profile.dev]` | Status / Remaining Defect |
|---|---|---|---|---|
| **`qualiaDB`** | `qualia-core-db`: `codegen-units = 16` | `opt=3`, `lto="thin"`, `cgu=1`, `strip="symbols"` (**overridden to `"s"`, `cgu=16` for `qualia-core-db`**) | default (`test`: `debug = 1`) | `🔴` Monolith still forces `cgu=16` + `"s"` |
| **`etalon`** | `lto = "thin"`, **`debug = "line-tables-only"`** *(fixed!)* | none | `nv-flip-sys`: `opt-level = 3` | `✅` Release debug bloat reduced |
| **`hypermedia-production`** | **`opt-level = 3`, `lto = "thin"`, `strip = "symbols"`** *(added!)* | missing | `debug = 0` *(removed `incremental = false`!)* | `🟡` Add `codegen-units = 1` + `[profile.webizen-*]` |
| **`synth`** | **`opt-level = 3`, `lto = "thin"`, `codegen-units = 4`, `strip = "symbols"`** *(fixed!)* | `opt=3`, `lto="thin"`, `cgu=1`, `strip="symbols"` | `debug = 0`, `incremental = false` | `🟡` Tighten `cgu = 1` + opt-in `cuda` |
| **`Aether`** | **`opt-level = 3`, `lto = "thin"`, `strip = "symbols"`, `incremental = false`** *(fixed!)* | `opt=3`, `lto="thin"`, `cgu=1`, `strip="symbols"` | `debug = "line-tables-only"` | `🟡` Gate unconditional `devtools`/`subsecond` |
| **`vibe-script`** | **`opt-level = 3`, `lto = "thin"`, `cgu = 1`, `strip = "symbols"`, `incremental = false`** *(added!)* | missing | default | `✅` Release profile fixed (`webizen-*` optional) |
| **`qap-compiler`** | **`opt-level = 3`, `lto = "thin"`, `cgu = 1`, `strip = "symbols"`, `incremental = false`** *(added!)* | `opt=3`, `lto="thin"`, `cgu=1`, `strip="symbols"` | `fips204`/`curve25519-dalek`: `opt-level = 2` | `✅` Release profile fixed |

### OPT-BLD-03 — Standardize `[profile.release]` Across All 7 Repositories
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)` · **Severity:** `P0 Critical`
- **Verification Note (2026-12-31 Rev 3):** Fixed/tuned across all 6 non-core repos (`qap-compiler`, `vibe-script`, `etalon`, `hypermedia-production`, `synth`, and `Aether`), plus `vibe-wasm` enabled `wasm-opt = ["-Oz", ...]` and dropped `serde-wasm-bindgen`. **Still open:** `synth` `codegen-units = 4 → 1` + opt-in `cuda`, and `hypermedia-production` `codegen-units = 1`.

---

## 4. `qualia-core-db` Monolith Decomposition Blueprint (OPT-BLD-04)
- **Status:** `🔴 OPEN` · **Severity:** `P0 Critical`
- `crates/qualia-core-db` holds **4,207 `.rs` files / 43.20 MiB of source**. Extract in 3 waves:
  1. **Wave 1:** `qualia-specialized-libs` (8.2 MB / 584 files), `qualia-render` (5.1 MB / 419 files).
  2. **Wave 2:** `qualia-poet-host` (3.7 MB), `qualia-net` (3.6 MB), `qualia-inference` (3.0 MB).
  3. **Wave 3:** `qualia-containers` (5.2 MB), `qualia-crypto` (1.1 MB), `qualia-media-audio` (2.7 MB).
  - Result: Lean `qualia-core-db` kernel fitting **`opt-level = 3`, `codegen-units = 1`, ThinLTO** inside 7 GB CI runners.

---

## 5. Observed On-Disk Binary Sizes (Baseline Snapshot)

| Artifact | Size | Note |
|---|---:|---|
| `qualiaDB/target-sidecar/debug/qualia-cli.exe` | **108.82 MiB** | Debug build with `debug = 1` + full monolith |
| `synth/target-prod/release/synth.exe` / `synth-mcp.exe` | **99.85 MiB** each | Unstripped, dual `etalon` + dual `hypermedia`, `cuda` default (+ 8 `.prev-*.exe` copies = ~780 MiB) |
| `synth/target-0417/release/synth.exe` | **94.56 MiB** | Duplicated `DirectML.dll` (17.67 MiB) + `dxcompiler.dll` (17.15 MiB) |
| `synth/target-prod/release/synth-audit.exe` | **19.61 MiB** | Grew from 11.97 MiB → 19.61 MiB |
| `vibe-script/docs/pkg/vibe/vibe_wasm_bg.wasm` | **1.42 MiB** | `wasm-opt = false` + unused `serde` / `serde-wasm-bindgen` |
