# Cross-Stack Comprehensive Optimisation Audit

**Audit Date:** 2026-12-31 · **Revision 5 (Wave 1–4 Complete on `0.0.41.8` — All 11/11 Charter Packets `ACCEPT`):** 2026-12-31  
**Author:** Automated Engineering Audit & Autonomous Multi-Repo Execution (Antigravity)  
**Scope:** 7 Core Repositories — `qualiaDB`, `etalon`, `hypermedia-production`, `synth`, `Aether`, `vibe-script`, `qap-compiler`  
**Dimensions Covered:** (1) Runtime CPU, Memory & Zero-Heap Hot-Paths · (2) GPU, Etalon & Rendering/Compute · (3) Storage, I/O & Container Formats · (4) Cargo Workspace, Compile Time, Dependencies & Binary Size  
**Copyright & License:** Copyright (c) 2026 Timothy Charles Holborn — [CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode). Honor moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, and human agency.

> **Wave 1–4 Completion Notice (`0.0.41.8`):** All 11 charter packets (`OPT-P2-QDB-NQUIN`, `OPT-P2-QDB-ARENA-INDEX`, `OPT-P2-VIBE-VM`, `OPT-P2-RENDER-SYNTH-QAP`, `OPT-P3-CORE-SPLIT`, and `NS-WP1`–`NS-WP6`) passed independent fresh-context adversarial verification (`VERDICT: ACCEPT`) and are recorded with verified SHAs in [`task-registry.json`](task-registry.json). All cross-repo `Cargo.lock` git pins are unified to strictly one canonical revision per dependency across all 7 repositories.

---

## 1. Implementation Progress & Verification Summary (2026-12-31 Rev 5)

Wave 1–4 optimisation packets, Neuro-Symbolic Physical & Compute Synthesis (`v3.0`, `NS-WP1`–`NS-WP6`), and cross-repo git-rev unification are **committed and pushed** across all 7 repositories on branch `0.0.41.8`:

- **Wave 0 baseline** (`0.0.41.7` / `main`): `qualiaDB` `50aa44d46`, `etalon` `25eabc9567dc`, `hypermedia-production` `bc2e813cf276`, `synth` `05eadcf1`, `Aether` `54813346013d`, `vibe-script` `883dd09`, `qap-compiler` `1280bfe`
- **Wave 1–4 verified branch:** `0.0.41.8` (all 7 repos, including `qap-compiler` `dbb1ff55e49aa3b4beece7d11164ef5c198fc85e`; see [`task-registry.json`](task-registry.json) for per-packet verified SHAs and adversarial verdicts).

**Wave 0 baseline scorecard (prior to Wave 1–4 execution):** **54 of 89 repo-specific findings** (**61%**) and **19 of the Master Top-25** (**76%**) were landed in Wave 0; Wave 1–4 closed the remaining Phase 2/3 charter packets and `NS-WP1`–`NS-WP6` below:

| Repository | `✅ Implemented` | `🟡 Partial` | `🔴 Open` | Total IDs | Key Highlights Landed |
|---|---:|---:|---:|---:|---|
| **`synth`** | **7** | 3 | 5 | 15 | `CATALOG_SHA256`, 3-exe `FILE_SHA_CACHE`, `contracts` `OnceLock`, `haystack` cache, `web_server` cap/stack/scan, `auto_realism` stream hash, `is_pipeline_mcp_tool` (no `args.clone()`), `[profile.release]` `opt=3`/`thin`/`cgu=4`/`strip`, `package.rs` input digest cache, unified git pins (`05eadcf1`) |
| **`etalon`** | **5** | 5 | 10 | 20 | `weight_cache` `Arc<HugePageF32>` + pre-transpose, `256`-thread argmax, `max_steps = 31u`, `pow`/`Voronoi` guard + `spectral.wgsl`, **`8×8` `ddgi_blend.wgsl` + shared rays**, `trailing_zeros`, `sab_ring` mask, `debug = "line-tables-only"` (`25eabc9567dc`) |
| **`qap-compiler`** | **3** | 2 | 0 | 5 | HW/slicing-by-8 CRC-32C, `[profile.release]`, `O(n)` Vibe pre-parse, streaming 64 KiB SHA-256, `checked_add`, `QecpKeypair` `Drop` zeroize, **`qapc verify` single-pass `parse_with_trusted_key`** (`1280bfe`) |
| **`hypermedia-production`** | **2** | 3 | 3 | 8 | Shared `H0..H6` mip cook, zero-clone `consume_unwrap_uv01`, `O(1)` `resolve_morphism`, `categories_json` `OnceLock`, `[profile.release]` + dev incremental, unified `etalon` (`25eabc9567dc`) & `qualiaDB` (`50aa44d4671f`) pins (`bc2e813cf276`) |
| **`Aether`** | **3** | 3 | 3 | 9 | `style_dirty` guard (+ test), `O(1)` `lookup_radii`, `PaintTextCache` 512-entry shaped-run cache, zero-clone `DisplayList`, `RcStorageEntry` `Relaxed`/`Release`+`Acquire`, chunked `fetchAgainstHost`, **`[profile.release]` `opt=3`/`thin`/`strip`**, unified `etalon` (`25eabc9567dc`) & `hypermedia-production` (`bc2e813cf276`) pins (`c5998796`, `54813346013d`) |
| **`qualiaDB`** | **1** | 14 | 14 | 29 | `stream_state_fingerprint`, HW CRC-32C, `wal` batch commit, `read_range` seek, `sparql_planner` fix, `shacl` hoist, `f16`/`2bit`/`base-3` WGSL, **separable `hud_glass_blur`**, **`SuperBlockWriter` reuse**, **`vibe-wasm` `wasm-opt` + no dup JSON**, **`ExtensionRegistry::builtin_providers()`**, **`verify_qecp87` Ed25519-first**, `etalon` pinned to `25eabc9567dc` (`bdda0154f`, `50aa44d46`) |
| **`vibe-script`** | **0** | 3 | 0 | 3 | `etalon` lock pin synced to `25eabc9567dc` (`883dd09`)!, `[profile.release]`, `LineIndex` `O(log L)`, `DEFAULT_COMPLETIONS` `OnceLock`, **`vibe-lsp` unused `serde` removed**, `vibe-docs`/`vibe-play` fixes (`5faa0de`) |
| **Total (Repo IDs)** | **21** | **33** | **35** | **89** | — |

> **Canonical Repo Location:** Moved to `qualiaDB/docs/plans/optimisation-audit-2026-12-31/` with a machine-readable [`task-registry.json`](task-registry.json) and discoverability index in `.agents/AGENTS.md` §6. Remaining priority items are Phase 2/3 `OPT-*` findings (`OPT-QDB-01`, `OPT-QDB-02`–`05`, `OPT-VIBE-01`/`02`, `OPT-WR-01`, `OPT-SYN-03`/`07`, `OPT-BLD-04`) and `NS-WP1`–`NS-WP6`.

---

## 2. Report Suite Index

| File | Scope |
|---|---|
| **[01-cpu-memory-zero-heap-hotpaths.md](01-cpu-memory-zero-heap-hotpaths.md)** | Dimension 1: 42 MiB Sentinel, `NQuin` layout/SIMD, VibeScript VM, `QueryExecutor`, Aether reactivity, locks & parallelism |
| **[02-gpu-etalon-rendering-compute.md](02-gpu-etalon-rendering-compute.md)** | Dimension 2: `etalon-core`/`prism` caching, staging rings, WGSL kernels, `< 32`-step `HOLO` raymarch, `PipelineCache`, device sharing |
| **[03-storage-io-containers.md](03-storage-io-containers.md)** | Dimension 3: `mmap` vs `fs::read`, WAL group commit, `.q42`/`.10d` v2/`.hmc`/`.p64`/`.qap`/`.qar`, HW CRC-32C, CBOR-LD |
| **[04-cargo-build-dependencies-binary-size.md](04-cargo-build-dependencies-binary-size.md)** | Dimension 4: Git-rev split brain, `Cargo.lock` duplicates, `[profile.*]` fixes, `qualia-core-db` 9-crate split, binary sizes |
| **[05-repo-qualiadb-and-vibescript.md](05-repo-qualiadb-and-vibescript.md)** | Repo-specific findings & Rev 2 status for `qualiaDB` and `vibe-script` |
| **[06-repo-etalon.md](06-repo-etalon.md)** | Repo-specific findings & Rev 2 status for `etalon` (+ paired QualiaDB WGSL kernels) |
| **[07-repo-hypermedia-production.md](07-repo-hypermedia-production.md)** | Repo-specific findings & Rev 2 status for `hypermedia-production` |
| **[08-repo-synth.md](08-repo-synth.md)** | Repo-specific findings & Rev 2 status for `synth` |
| **[09-repo-aether-and-qap-compiler.md](09-repo-aether-and-qap-compiler.md)** | Repo-specific findings & Rev 2 status for `Aether` and `qap-compiler` |
| **[10-neuro-symbolic-shader-synthesis-plan.md](10-neuro-symbolic-shader-synthesis-plan.md)** | **Implementation Plan (`NS-WP1`–`NS-WP6`):** Neuro-Symbolic Physical & Compute Synthesis v3.0 (from [research monograph](research/Semantic%20WGSL%20Generation%20&%20Neuro-Symbolic%20Shader%20Synthesis%20for%20QualiaDB%20&%20Etalon.md)) |
| **[11-wave3-scc-extraction-and-final-verification-report.md](11-wave3-scc-extraction-and-final-verification-report.md)** | **Wave 3 & Final Verification Report (`OPT-BLD-04`):** `SCC-W3A`–`SCC-W3H` extraction (`66 → 78` crates, `11.805 → 5.933 GiB` peak RSS), follow-up hardening, 7-repo unified lockfiles (`etalon` `f447757b`), and 5-track `synth-audit` results |
| **[task-registry.json](task-registry.json)** | **Machine-Readable Packet Registry:** Multi-agent swarm execution plan covering `OPT-WAVE0-BASELINE`, open `OPT-*` packets, and `NS-WP1`–`NS-WP6` with `wave`, `model_tier`, `depends_on`, `owned_files`, and `verify` |

---

## 3. Empirical Cross-Stack Telemetry Scorecard (Baseline)

Total source footprint audited (git-tracked files): **12,018 `.rs` files (3,516,658 LOC)** + **703 `.wgsl` files (110,653 LOC)** · **313 `.rs` files ≥ 1,200 LOC** (230 ≥ 1,400 LOC).

| Repo | Branch / HEAD | `.rs` Files | `.rs` LOC | `.wgsl` Files | `>=1200` LOC | `.clone()` | `Mutex` / `RwLock` | `fs::read` / `mmap` | `Cargo.lock` Pkgs / Dups |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`qualiaDB`** | `0.0.41.7` / `b7bd0c44b4c5` | 6,451 | 1,726,692 | 44 | 120 | 7,234 | 275 / 27 | 404 / 193 | 1,540 / **191** |
| **`etalon`** | `0.0.41.7` / `b91fdf3052fd` | 2,265 | 759,859 | 579 | 107 | 1,825 | 151 / 41 | 52 / 18 | 530 / 32 |
| **`hypermedia-production`** | `0.0.41.7` / `001fb09871f4` | 1,651 | 565,213 | 40 | 42 | 2,236 | 16 / 4 | 29 / **0** | 861 / **83** |
| **`Aether`** | `0.0.41.7` / `7d159eae51d2` | 1,150 | 318,475 | 36 | 41 | 2,144 | 78 / 23 | 116 / **2** | 1,486 / **122** |
| **`synth`** | `0.0.41.7` / `0c239b1cf1cd` | 466 | 133,659 | 4 | 2 | 1,277 | 43 / 0 | 280 / **1** | 1,132 / **99** |
| **`vibe-script`** | `0.0.41.7` / `50c8b186443f` | 26 | 6,906 | 0 | 0 | 5 | 0 / 0 | 3 / 0 | 64 / 3 |
| **`qap-compiler`** | `main` / `eeb980c5b191` | 9 | 5,854 | 0 | 1 | 54 | 0 / 0 | 11 / **0** | 47 / 1 |
| **Total** | — | **12,018** | **3,516,658** | **703** | **313** | **14,775** | **563 / 95** | **895 / 214** | — |

---

## 4. Cross-Stack Dependency Graph (Rev 4 — Unified `etalon` & `hypermedia-production` Pins)

```mermaid
flowchart LR
    subgraph Unified["Unified Canonical Git Pins (Committed 2026-12-31)"]
        E1["etalon 25eabc9567dc (HEAD)"]
        H1["hypermedia-production bc2e813cf276"]
        Q1["qualiaDB 50aa44d4671f"]
        A1["Aether 54813346013d"]
    end

    QDB["qualiaDB (43.2 MiB core crate)"] --> E1
    QDB -. "optional bump (d0fec304)" .-> A1
    VS["vibe-script (883dd09)"] --> E1
    HMP["hypermedia-production (70 crates)"] --> E1
    HMP --> Q1
    SYN["synth (05eadcf1)"] --> E1
    SYN --> H1
    SYN --> Q1
    SYN --> A1
    AET["Aether (54813346)"] --> E1
    AET --> H1
    QAP["qap-compiler (1280bfe)"]
```

---

## 5. Master Top-25 Prioritised Optimisation Findings (21 `✅` · 4 `🟡` · 0 `🔴`)

| # | ID | Status | Sev | Repo(s) | Dim | Bottleneck Summary | Expected Gain | Effort | Report |
|---:|---|---|---|---|---|---|---|---|---|
| 1 | `OPT-BLD-01` | `✅ Implemented` | `P0` | `qualiaDB`, `Aether`, `synth`, `hypermedia`, `vibe-script` | Build/GPU | All `etalon`, `hypermedia-production`, `qualiaDB`, and `Aether` pins unified to one canonical revision per dependency across all 7 repos on `0.0.41.8` | ~2× faster GPU builds, zero-copy `Device` sharing | Small | [04](04-cargo-build-dependencies-binary-size.md) |
| 2 | `OPT-BLD-03` | `🟡 Partial` | `P0` | All except `qualiaDB` core | Build/CPU | All 6 repos tuned (`synth` `cgu=4` + default `cuda`, `hypermedia` `cgu=1` follow-up) | +15–35% throughput, -35–60% stripped exe | Tiny | [04](04-cargo-build-dependencies-binary-size.md) |
| 3 | `OPT-SYN-01` | `✅ Implemented` | `P0` | `synth` | CPU/Mem | Cached 1,300-morphism `CATALOG_SHA256` in `OnceLock` | Tens of ms & MiB saved/call | Tiny | [08](08-repo-synth.md) |
| 4 | `OPT-SYN-02` | `✅ Implemented` | `P0` | `synth` | IO/CPU | `FILE_SHA_CACHE` keyed by `(len, mtime)` avoids re-hashing 3 exes | 150–450+ MiB disk reads eliminated/call | Tiny | [08](08-repo-synth.md) |
| 5 | `OPT-SYN-03` | `✅ Implemented` | `P0` | `synth` | CPU/Mem | `input_digests` cached & single-pass produce (`OPT-P2-RENDER-SYNTH-QAP`, `05c8cb51`) | ~2× faster produce & ~2× lower peak RAM | Medium | [08](08-repo-synth.md) |
| 6 | `OPT-SYN-04` | `✅ Implemented` | `P0` | `synth` | CPU | `OnceLock` contracts catalogue + `HashMap` morphism index | `O(N²)` → `O(1)` lookup, sub-ms paging | Small | [08](08-repo-synth.md) |
| 7 | `OPT-ET-01` | `✅ Implemented` | `P0` | `etalon` | Mem/CPU | `Arc<HugePageF32>` + pre-transposed/padded `B` (+ test) | Eliminates 192 MiB copy/alloc per GEMV | Small | [06](06-repo-etalon.md) |
| 8 | `OPT-ET-02` | `✅ Implemented` | `P0` | `etalon` | GPU/CPU | `@workgroup_size(256)` reduction + pooled `metal_lane` argmax buffers (`NS-WP4`, `6369dc44`) | ~100–1000× faster argmax | Medium | [06](06-repo-etalon.md) |
| 9 | `OPT-ET-03` | `✅ Implemented` | `P0` | `etalon` | GPU/TDR | Both `holographic*.wgsl` capped at `31u` + consolidated `.wesl` leaf (`NS-WP1`, `ea1aa120`) | TDR safety restored, -31–35% worst-case steps | Small | [06](06-repo-etalon.md) |
| 10 | `OPT-ET-04` | `✅ Implemented` | `P0` | `qualiaDB`, `etalon` | GPU | Separable `hud_glass_blur_{horiz,vert}` `.wesl` leaf + `disp==0` path (`NS-WP1`, `ea1aa120` / `8afb5e85`) | ~25× fewer texture loads (`34` vs `867`) | Small | [06](06-repo-etalon.md) |
| 11 | `OPT-WR-01` | `✅ Implemented` | `P0` | `qualiaDB` | GPU/CPU | Batched `webizen-render::render_vertices` (`OPT-P2-RENDER-SYNTH-QAP`, `3780b147`) | Eliminates N× swapchain/submit stalls | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 12 | `OPT-WR-02` | `✅ Implemented` | `P0` | `qualiaDB` | CPU/IO | `state_fingerprint` computed once at construction | Eliminates ~250–500 ms stall per update | Tiny | [05](05-repo-qualiadb-and-vibescript.md) |
| 13 | `OPT-QDB-01` | `✅ Implemented` | `P0` | `qualiaDB` | Correctness | Unified 5-field `NQuin` XOR parity verification (`OPT-P2-QDB-NQUIN`, `18397372`) | Prevents silent reasoning data loss | Small | [05](05-repo-qualiadb-and-vibescript.md) |
| 14 | `OPT-QDB-02` | `✅ Implemented` | `P0` | `qualiaDB` | CPU/Mem | Power-of-two `SlgArena` slots + SoA SIMD slabs (`OPT-P2-QDB-ARENA-INDEX`, `1d48c6c8`) | Eliminates `%`, cache straddling & 10–40 ms init | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 15 | `OPT-QDB-03` | `✅ Implemented` | `P0` | `qualiaDB` | CPU/Mem | Zero-stack-spike `fire_guard_rules` (`OPT-P2-QDB-ARENA-INDEX`, `1d48c6c8`) | Prevents stack overflow & exponential joins | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 16 | `OPT-QDB-04` | `✅ Implemented` | `P0` | `qualiaDB` | CPU/Bug | `SELECT *`+`GROUP BY` fix + CSR `QuinIndex` wired into `QueryExecutor` (`1d48c6c8`) | Orders-of-magnitude faster SPARQL >10K quins | Large | [05](05-repo-qualiadb-and-vibescript.md) |
| 17 | `OPT-QDB-05` | `✅ Implemented` | `P0` | `qualiaDB` | IO/CPU | Block/hash Q42 join replacing nested-loop decompression (`1d48c6c8`) | `O(|L|·B_R)` → `O(B_L·B_R)` / hash join | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 18 | `OPT-QDB-06` | `🟡 Partial` | `P0` | `qualiaDB` | IO | `append_mutations_batch` added; 64 B header & `recover()` follow-up | ~100×+ higher batch WAL throughput | Small | [05](05-repo-qualiadb-and-vibescript.md) |
| 19 | `OPT-QDB-07` | `🟡 Partial` | `P0` | `qualiaDB` | IO/Mem | `read_range` fixed to `seek`+`read_exact`; `read()` zero-copy & FD cache follow-up | Eliminates full-file copies on range reads | Small | [05](05-repo-qualiadb-and-vibescript.md) |
| 20 | `OPT-VIBE-01` | `✅ Implemented` | `P0` | `qualiaDB` | Mem/CPU | Boxed compact VibeScript `Value` (`104 B → 32 B`, `OPT-P2-VIBE-VM`, `51c7911e`) | ~3.25× smaller VM stack, locals & lists | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 21 | `OPT-VIBE-02` | `✅ Implemented` | `P0` | `qualiaDB` | CPU/Mem | Iterative `call_user` frame stack & `VerifiedChunk` cache (`51c7911e`) | Major VM throughput & stack-safety gain | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 22 | `OPT-AE-02` | `✅ Implemented` | `P0` | `Aether` | CPU/Mem | `resolve()` guarded by `style_dirty` (+ unit test) | Eliminates full cascade/layout on idle redraws | Tiny | [09](09-repo-aether-and-qap-compiler.md) |
| 23 | `OPT-AE-03` | `✅ Implemented` | `P0` | `Aether` | CPU/Mem | `O(1)` bucketed `lookup_radii`, `PaintTextCache` 512-entry `shaped_cache`, and zero-clone `DisplayList` committed in `c5998796` | Eliminates dominant per-frame native CPU cost | Medium | [09](09-repo-aether-and-qap-compiler.md) |
| 24 | `OPT-QAP-01` | `✅ Implemented` | `P0` | `qap-compiler` | CPU/IO/Mem | Streaming writers, deterministic CBOR-LD, zeroized fixed-array QECP, QAR pubkey dedup (`dbb1ff55`) | `O(1)` master hash RAM; zeroized seeds | Medium | [09](09-repo-aether-and-qap-compiler.md) |
| 25 | `OPT-QAP-02` | `✅ Implemented` | `P0` | `qap-compiler`, `qualiaDB` | CPU | HW SSE4.2 / ARMv8 CRC-32C + slicing-by-8 fallback in both repos | ~20–100× faster integrity checking | Small | [03](03-storage-io-containers.md) |

---

## 6. Phased Execution Roadmap (Updated Rev 5 — Wave 1–4 Complete on `0.0.41.8`)

### Phase 1 — Quick Wins (Committed 2026-12-31)
- [x] `OnceLock` caches for `CATALOG_SHA256`, `FILE_SHA_CACHE`, `synth_operation_contracts`, `morphism_haystack`, `resolve_morphism`, `categories_json`, `LocaleRegistry`, `DEFAULT_COMPLETIONS`, `technique_catalog().len()`.
- [x] `Aether` `style_dirty` guard (+ test), `O(1)` `lookup_radii`, `PaintTextCache` 512-entry shaped-run cache, zero-clone `DisplayList`, `RcStorageEntry` ordering, `fetchAgainstHost` chunking, `[profile.release]` (`c5998796`).
- [x] `etalon` `weight_cache` `Arc<HugePageF32>`, `holographic*.wgsl` `max_steps = 31u`, `trailing_zeros`, `sab_ring` mask, `StatelessTracker` ptr dedup, `debug = "line-tables-only"` (`25eabc9567dc`).
- [x] `qap-compiler` HW/slicing-by-8 CRC-32C, `[profile.release]`, `O(n)` Vibe pre-parse, streaming SHA-256, `checked_add`, `QecpKeypair` `Drop` zeroize (`1280bfe`).
- [x] `vibe-script` `etalon` pin synced, `[profile.release]`, `LineIndex`, `vibe-docs`/`vibe-play` fixes, `vibe-wasm` `wasm-opt` (`5faa0de`, `883dd09`).
- [x] `qualiaDB` HW/slicing-by-8 CRC-32C, `stream_state_fingerprint` cache, `wal` batch commit, `MmapDriver::read_range`, `sparql_planner` fix, `shacl` deontic hoist, `zns` LBA fix, `f16_gemv` & `ternary_gemm_2bit` (`bdda0154f`, `50aa44d46`).
- [x] Cross-repo git-rev unification (`OPT-BLD-01`) across all 7 repos on `0.0.41.8` (strictly 1 unique rev per git dependency).
- [ ] **Minor Phase 1 follow-ups:** Tighten `synth` `codegen-units = 4 → 1` + opt-in `cuda` (`OPT-BLD-03`), add `codegen-units = 1` in `hypermedia-production`, and optionally bump `qualiaDB -> Aether` (`d0fec304` → `0.0.41.8` HEAD).

### Phase 2 — High-ROI Memory, I/O, Dispatch & Shader Wins (Completed on `0.0.41.8`)
- [x] Unify `qualiaDB` 5-field `NQuin` parity checking (`OPT-QDB-01`, `ACCEPT` R2 `18397372`).
- [x] Convert `hud_glass_blur.wgsl` to separable H+V (`OPT-ET-04`), fix `gemm_substrate.wgsl` coalescing (`OPT-ET-09`, `f3469750`), fix `ddgi_blend.wgsl` (`OPT-ET-11`), pool `metal_lane/gpu.rs` argmax buffers (`OPT-ET-02`, `6369dc44`).
- [x] Batch `webizen-render::render_vertices` (`OPT-WR-01`, `3780b147`), wire `ETALPLCH` `PipelineCache` (`OPT-ET-07`, `5c77ca21`), add `prism::Module` validated cache (`OPT-ET-05`), and add `etalon-core` staging ring + non-blocking readback (`OPT-ET-06`, `OPT-ET-10`).
- [x] Eliminate `synth` double `submit`/`reopen` & redundant resource hashing (`OPT-SYN-03`, `05c8cb51`); eliminate `qap-compiler` redundant QECP verification & streaming/zeroize hardening (`OPT-QAP-01`, `dbb1ff55`).
- [x] Box heavy VibeScript `Value` variants (`104 B → 32 B`, `OPT-VIBE-01`), flatten `call_user` & cache `VerifiedChunk` (`OPT-VIBE-02`, `ACCEPT` R1 `51c7911e`).
- [x] Replace `invoke_dispatch/part_01..08.rs` `if`-chains with `[HandlerFn; N]` (`OPT-HM-02`, `fc91479d`).

### Phase 3 — Structural Crate, GPU Pipeline & Index Architecture
- [x] Execute Wave 1 acyclic extraction of `qualia-core-db` (8 crates: `qualia-core-types`, `qualia-storage-primitives`, `qualia-hypermedia-authoring`, `qualia-research`, `qualia-domain-licence`, `qualia-acoustic-ble-mesh`, `qualia-science-validation`, `qualia-specialized-libs`; `-150` renamed `.rs`, `-58,105` LOC) and restore `opt-level = 3`, `codegen-units = 1`, ThinLTO (`OPT-BLD-04`, `ACCEPT` R1 `02f19c73`; Wave 2–3 SCC extraction tracked for `<= 7 GiB` CI runners).
- [x] Convert `SlgArena` to power-of-two cache-line-aligned slots + SoA SIMD slabs (`OPT-QDB-02`, `OPT-QDB-09`, `ACCEPT` R2 `1d48c6c8`).
- [x] Replace `QuinIndex` with CSR + FxHash and wire into `QueryExecutor` (`OPT-QDB-04`, `OPT-QDB-05`, `ACCEPT` R2 `1d48c6c8`).
- [x] Add Aether `PaintTextCache` shaped-run LRU + zero-clone `DisplayList` (`OPT-AE-03`, `c5998796`).
- [ ] **Remaining Phase 3 follow-ups:** Converge `qap-compiler` crypto major versions (`OPT-QAP-03`), `OPT-BLD-02` PQC feature gates, and parallel `h6_master_export`/`svt_cook_slim` (`OPT-SYN-07`/`08` remaining tiles/channels).

### Phases 4–6 — Neuro-Symbolic Physical & Compute Synthesis v3.0 ([Full Plan](10-neuro-symbolic-shader-synthesis-plan.md))
- [x] **`NS-WP1` (Single-Source ABI & Modular `.wesl`):** `AbiStructSchema` generator over `layout_verifier` + consolidated `holographic`, separable `hud_glass_blur` (`OPT-ET-04`), `ddgi_blend` (`OPT-ET-11`), and `qmsh_v2_unpack` (`OPT-ET-16`) — `ACCEPT` R3 on `0.0.41.8` (`etalon` `ea1aa120`, `qualiaDB` `8afb5e85`, `vibe-script` `e86b61e2`).
- [x] **`NS-WP2` (Arena Linker & Native Fast Paths):** Uniformity Lattice auto-lower, barrier-interval SLM aliasing, `@location` packing, zero-parse IR→SPIR-V/MSL/DXIL/PTX, BLAKE3 canonical cache, `ETALPLCH` `PipelineCache` (`OPT-ET-05`/`06`/`07`/`10`), and 4-Tier Specialization Matrix — `ACCEPT` R5 on `0.0.41.8` (`etalon` `5c77ca21`).
- [x] **`NS-WP3` (`.q42` SHACL Verifier & E-Graph):** SI unit/frame/membrane SHACL checks, N3Logic narrowband folding, `#![no_std]` `AnvilCapabilityProfile`, and bounded `EGraphArena` over `production_ir::rewrites` (`<= 1.5 MiB` WASM compactor) — `ACCEPT` R3 on `0.0.41.8` (`qualiaDB` `292ec8ff`, `etalon` `cd8f281c`).
- [x] **`NS-WP4` (Bidirectional LLM & 4-Rung RLVR):** Cascaded `.q42` decode (`11.06×–13.36×` full / `38.72×–40.90×` delta token compression), microsecond 4-Rung RLVR/GRPO Reward Ladder (`OPT-QDB-10g`, `818 ns` median), and Anvil-fused INT4/INT8/FP8/O-LoRA `.p64` kernels (`OPT-ET-09`/`12`) — `ACCEPT` on `0.0.41.8` (`etalon` `6369dc44` + `f3469750`, `qualiaDB` `dbf32d16` + `60bf0ba8`, `synth` `6ea66cf8`).
- [x] **`NS-WP5` (`.hmc` Spatial Styling Cascade & Poet Loop):** SHACL Shadow-Boundary Membrane, coupled `aura`/`pulse` lowering, cohort puppeteer selectors, Bounded Stylistic Lenses, visibility cohorts, and Poet Two-Speed Live Polish (`60–120 Hz`, zero PSO hitches) — `ACCEPT` on `0.0.41.8` (`etalon` `10f54b07`, `Aether` `c15b1bbf`, `qualiaDB` `d008ce1c` + `14f095e8`).
- [x] **`NS-WP6` (Adjoint IR, Inverse Polish & Sandbox):** Register-checkpointed JVP/VJP arena autodiff (`120 → 37` VGPRs, `2 → 6` waves/SIMD), natural-language Inverse Semantic Polish (`∂Loss/∂aura`), compile-time `.hmc` VibeScript quotas + W3C PROV headers, and 5-Track `synth-audit neuro-symbolic` suite — `ACCEPT` on `0.0.41.8` (`etalon` `e085861f`, `qualiaDB` `420b8f93`, `synth` `889e890e`).

---

## 7. Revision 6 — Residual Follow-Ups, Website Overhaul, `WCTS-0001` Alignment, Menu/Layout & Benchmarks (`0.0.41.8`)

All post-Wave-4 follow-up code packets and documentation/benchmark upgrades passed independent fresh-context adversarial verification (`VERDICT: ACCEPT`) and merged onto `0.0.41.8`:

- **Code Follow-Ups:**
  - `FOLLOWUP-SYNTH` (`synth` `bf0ae1ad`, R2 `ACCEPT`): Hardened `track3_rlvr` / `track3_units.rs` unit & selector parsing and `q42_cascaded_bridge` duplicate `@nquin` / empty & duplicate `@set` key rejection (`5/5 PASS` in `synth-audit neuro-symbolic --json`).
  - `FOLLOWUP-ETALON` (`etalon` `f447757b`, R5 `ACCEPT`): Sound `uniformity_lattice` across nested/exitless loops, inter-procedural `fn_kill` propagation, `ImageQuery::Size { level }` + `ImageSample` `level`/`offset` uniformity, and `ImageSample.offset` IR handle remapping in `map_expr_handles` (`237/237` `etalon-wgsl-forge` lib tests, `2/2` `stage4_gpu_oracles`, `1/1` `etalon-forge`, `0` clippy warnings, zero `prism/` edits).
  - `FOLLOWUP-QDB-CODE` (`qualiaDB` `f4fcb1ef`, R2 `ACCEPT`): `OPT-BLD-02` PQC feature-gate isolation (`pqc-slh-dsa`, `pqc-ml-dsa-44`, `pqc-ml-kem-512`, `pqc-full` in `default`, `NO_FIPS205` under `--no-default-features`, `29/29` disabled-feature PQC tests, `91/91` default tests, `3/3` `anchor_pqc_bindings::tests`), Wave 2 acyclic `chemistry_modeling` extraction into `qualia-specialized-libs` (`730/730` lib tests, `66` workspace crates preserved), `visibility_cohorts` deduplicated via `etalon-render::visibility_cohorts`, `draft_parse.rs` duplicate `@nquin`/empty & duplicate `@set` key hardening, `Aether` pin bumped to `183d0acc`, and `docs/tests/anatomy-mobile-fallback.test.mjs` fixed.
- **Website Overhaul & `WCTS-0001` v1.9.0 Nomenclature Alignment (`qualiaDB/docs/`):**
  - `DOCS-NEURO-SYMBOLIC` (`5339233b`, R3 `ACCEPT`), `DOCS-LIVING-WORLD` (`ab6f0eef`, R5 `ACCEPT`), and `DOCS-HUBS-NAV` (`595f7805`, R5 `ACCEPT`) added `neuro-symbolic-synthesis.html`, `characterized-place-synthesis.html`, and `capabilities.html`, overhauled `data-formats.html` (`Hmc1Header` v1.1 exact 1:1 parity + `HOLO v1`/`MID2`), `audio-showcase.html`, `vision-showcase.html`, `modalities-showcase.html`, and hub pages, enforcing normative `WCTS-0001` v1.9.0 nomenclature (`Characterized Place (STEP)`, `Characterized Form (STEM-E)`, `Engineered Twin`, zero retired terms).
  - Post-merge integration & browser fixes (`1f81b943`, `9e4d179d`, `ff38dd49`): `release-version-consistency.test.mjs` updated `58 → 66` crates + fixed `\Z` regex, repointed broken `q42-implementation-divergence.md` links in `integrity.html` to `file-formats-overview.md` and removed all legacy exclusions from `site-integrity.test.mjs`, fixed `forge-showcase.html` missing `lg:col-span-5/7` grid collapse + raw LaTeX, added `docs/favicon.ico`, widened `site-nav.css` badge-hide breakpoint to `1399px`, and cache-busted nav assets (`?v=0.0.41.8`).
- **Menu & Layout Upgrade (`DOCS-MENU-LAYOUT`, `20757fbc`, R3 `ACCEPT`):** Reorganized all 88 navigation items (0 dropped) into 6 balanced 2-column mega-menu pillars (`Overview`, `Engine & Data`, `Graphics & Studio`, `VibeScript & AI`, `Trust & Network`, `Labs & Bench`), self-contained `.qnav-*`/`.qcmd-*` styling, edge-clamped scrollable panels, `⌘K` / `Ctrl+K` / `/` Command Palette, searchable mobile drawer, XSS-hardened `resolveHref()`, W3C APG disclosure ARIA, and redesigned `docs/index.html` with filterable 33-card Showcase Directory & semantic 4-column footer. Verified **10/10 pages PASS** at `1280×800` and `390×844` in live browser.
- **Comprehensive Benchmarks (`DOCS-BENCHMARKS`, `c5c79fd4`, R4 `ACCEPT`):** Added genuine `synth-audit neuro-symbolic --json` capture (`docs/neuro_symbolic_benchmark_results.json`), zero-dependency offline Canvas 2D `chart-fallback.js`, XSS/overflow-hardened `neuro-symbolic-bench-view.js`, **Run All Live Browser Probes** + JSON export on `benchmark.html`, 4th `?view=neurosymbolic` tab on `comparative_benchmarks.html`, and unified 6-pillar nav + `CC BY-NC-ND 4.0` footers across `wasm-bench-compare.html`, `playground/benchmark.html`, `geometry-10d-showcase.html`, and `benchmarks.html`. **14/14 `qualiaDB/docs` tests PASS (`20/20` `node --test`).**

---

## 8. Revision 7 — Wave 3 `qualia-core-db` Tarjan SCC Extraction (`OPT-BLD-04`, `0.0.41.8`)

All 8 Wave 3 SCC extraction packets (`SCC-W3A`–`SCC-W3H`) passed independent fresh-context adversarial verification (`VERDICT: ACCEPT`, 0 blocking findings) and are committed and pushed on `0.0.41.8`, bringing the workspace from `66` to **`78` crates** with **0 non-trivial normal-dependency SCCs (pure DAG)**.

| Packet ID | Commit SHA | Crates Extracted / Key Changes | Files / LOC Moved | Adversarial Gate |
|---|---|---|---|---|
| `SCC-W3A-SHIMS` | `ceb56d56` | 76 files, 302 1:1 external-crate shim rewrites (6 directed top-level edges cut) | 76 files modified | R1 `ACCEPT` |
| `SCC-W3B-NLP-TENSOR` | `6a1cd002` | `qualia-nlp` (0 deps) + `qualia-tensor` (`generate_60bit_token` -> `qualia-core-types`) | `28` (5.3k) + `16` (3.9k) | R1 `ACCEPT` |
| `SCC-W3C-CV-GEOM` | `d53d2d27` | `qualia-computer-vision` + `qualia-geometry` (881/881 re-exports preserved) | `102` (11.1k) + `168` (100.3k) | R1 `ACCEPT` |
| `SCC-W3D-SOLVERS-MEDICAL` | `c627e194` | `qualia-solvers` + `qualia-medical` (`paraconsistent.rs` -> `qualia-core-types`, device-policy & WAL callbacks) | `170` (34.9k) + `92` (20.8k) | R1 `ACCEPT` |
| `SCC-W3E-CRYPTO-QDNF` | `22c22239` | `#![no_std]` `qualia-qdnf-types` + `qualia-crypto` (severed `crypto <-> net`) | 2 crates extracted | R2 `ACCEPT` |
| `SCC-W3F-SPEC-LIBS-WAL` | `40064566` | `qualia-crypto-library` + `qualia-sci-libs` + `wal_intent.rs` -> `qualia-crypto` | `44` (11.3k) + `79` (37.4k) | R2 `ACCEPT` |
| `SCC-W3G-AUDIO-DSP` | `413d5907` | `qualia-audio-dsp` (severed `audio <-> render::acoustic`) | `40` (7.7k) | R1 `ACCEPT` |
| `SCC-W3H-POET-HOST` | `2f811a03` | `qualia-poet-host` (`cdylib`+`rlib`, `device-harness` WASM, `TheatreLocalHost` fallback for `portal` WASM, native-only `qualia-crypto-library` dep, `vibescript-abi` & `vibe-host-full` shed from `qualia-core-db`) | `347` `.rs` (`87,428` LOC total; `331` / `83,709` in `src/`) | R2 `ACCEPT` |

### Measured Deltas (Wave 1 Baseline vs. Wave 3 `2f811a03`)
- **`crates/qualia-core-db/src/`:** `4,063` files / `1,109,241` LOC -> **`2,864` `.rs` files / `759,449` LOC** (**`-1,199` files / `-29.5%`, `-349,792` LOC / `-31.5%`**; `70` top-level modules).
- **Top-level module Tarjan SCC (production refs):** `43` -> **`32`** (`-11` modules / `-25.6%`; single remaining SCC).
- **Workspace crates & graph:** `66` -> **`78` crates**, **0 non-trivial normal-dependency SCCs** (pure DAG).
- **`webizen-host` release peak RSS (`qualia-core-db --lib`, `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=2`):** `11.805 GiB` -> **`5.933 GiB`** (`VmHWM`, **`-5.872 GiB` / `-49.7%`**, clearing the `<= 7 GiB` CI runner target; produced `270M` `libqualia_core_db.rlib`).
- **Protected cores preserved untouched:** `crates/qualia-core-db/src/governance/webizen/` (42 MiB Prolog Sentinel / Webizen core), `crates/qualia-core-db/src/wal.rs` (`WriteAheadLog`), `crates/qualia-audio/`, and `prism/` were 100% untouched across all Wave 3 packets.
