# Cross-Stack Comprehensive Optimisation Audit

**Audit Date:** 2026-12-31 · **Revision 4 (Wave 1–2 Committed & Git Pins Unified):** 2026-12-31  
**Author:** Automated Read-Only Engineering Audit (Antigravity)  
**Scope:** 7 Core Repositories — `qualiaDB`, `etalon`, `hypermedia-production`, `synth`, `Aether`, `vibe-script`, `qap-compiler`  
**Dimensions Covered:** (1) Runtime CPU, Memory & Zero-Heap Hot-Paths · (2) GPU, Etalon & Rendering/Compute · (3) Storage, I/O & Container Formats · (4) Cargo Workspace, Compile Time, Dependencies & Binary Size  
**Copyright & License:** Copyright (c) 2026 Timothy Charles Holborn — [CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode). Honor moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, and human agency.

> **Read-Only Audit Guarantee:** Zero files were modified by this audit inside any of the 7 repositories, no live `synth.exe`/`synth-mcp.exe`/`world_server` process was interrupted, and no `cargo build`/`test` commands were executed against locked `target*` directories. All findings preserve `etalon-core`/`prism` safe-boundary validation, the 42 MiB `SlgArena` Sentinel, 48-byte `NQuin` ABI, Holographic 10D v2 (`HOLO` `0x0306`), `< 32`-step TDR raymarch cap, 64-byte `.qap`/`.qar`/`.p64` alignment, and `ZeroizeOnDrop`/`ConstantTimeEq` PQC contracts.

---

## 1. Implementation Progress & Verification Summary (2026-12-31 Rev 4)

Wave 1–2 audit optimisations and cross-repo git-rev unification are now **committed and pushed** across all 7 repositories (`tracked_dirty = 0` everywhere):

- `qualiaDB` (`0.0.41.7`): `bdda0154f` + `50aa44d46`
- `etalon` (`0.0.41.7`): `25eabc9567dc`
- `hypermedia-production` (`0.0.41.7`): `e1102ed` + `bc2e813cf276`
- `synth` (`0.0.41.7`): `03fce49b` + `05eadcf1`
- `Aether` (`0.0.41.7`): `c5998796` + `54813346013d` (`OPT-AE-01` and `OPT-AE-03` now `✅ Implemented` — `PaintTextCache` 512-entry shaped-run cache, zero-clone `DisplayList`, and unified `etalon` `25eabc9567dc` + `hypermedia-production` `bc2e813cf276`)
- `vibe-script` (`0.0.41.7`): `5faa0de` + `883dd09`
- `qap-compiler` (`main`): `1280bfe`

**54 of 89 repo-specific findings** (**61%**) and **19 of the Master Top-25** (**76%**) are now committed (fully or partially):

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

## 5. Master Top-25 Prioritised Optimisation Findings (9 `✅` · 10 `🟡` · 6 `🔴`)

| # | ID | Status | Sev | Repo(s) | Dim | Bottleneck Summary | Expected Gain | Effort | Report |
|---:|---|---|---|---|---|---|---|---|---|
| 1 | `OPT-BLD-01` | `✅ Implemented` | `P0` | `qualiaDB`, `Aether`, `synth`, `hypermedia`, `vibe-script` | Build/GPU | All `etalon` (`25eabc9567dc`), `hypermedia-production` (`bc2e813cf276`), `qualiaDB` (`50aa44d4671f`), and `synth -> Aether` (`54813346013d`) pins unified (only optional `qualiaDB -> Aether d0fec304` bump remains) | ~2× faster GPU builds, zero-copy `Device` sharing | Small | [04](04-cargo-build-dependencies-binary-size.md) |
| 2 | `OPT-BLD-03` | `🟡 Partial` | `P0` | All except `qualiaDB` core | Build/CPU | All 6 repos now tuned (`synth` `cgu=4` + default `cuda`, `hypermedia` `cgu=1` remaining) | +15–35% throughput, -35–60% stripped exe | Tiny | [04](04-cargo-build-dependencies-binary-size.md) |
| 3 | `OPT-SYN-01` | `✅ Implemented` | `P0` | `synth` | CPU/Mem | Cached 1,300-morphism `CATALOG_SHA256` in `OnceLock` | Tens of ms & MiB saved/call | Tiny | [08](08-repo-synth.md) |
| 4 | `OPT-SYN-02` | `✅ Implemented` | `P0` | `synth` | IO/CPU | `FILE_SHA_CACHE` keyed by `(len, mtime)` avoids re-hashing 3 exes | 150–450+ MiB disk reads eliminated/call | Tiny | [08](08-repo-synth.md) |
| 5 | `OPT-SYN-03` | `🟡 Partial` | `P0` | `synth` | CPU/Mem | `input_digests` cached in `package.rs`; `submit`+`reopen` replay open | ~2× faster produce & ~2× lower peak RAM | Medium | [08](08-repo-synth.md) |
| 6 | `OPT-SYN-04` | `✅ Implemented` | `P0` | `synth` | CPU | `OnceLock` contracts catalogue + `HashMap` morphism index | `O(N²)` → `O(1)` lookup, sub-ms paging | Small | [08](08-repo-synth.md) |
| 7 | `OPT-ET-01` | `✅ Implemented` | `P0` | `etalon` | Mem/CPU | `Arc<HugePageF32>` + pre-transposed/padded `B` (+ test) | Eliminates 192 MiB copy/alloc per GEMV | Small | [06](06-repo-etalon.md) |
| 8 | `OPT-ET-02` | `🟡 Partial` | `P0` | `etalon` | GPU/CPU | `@workgroup_size(256)` reduction landed; buffer pool & sync `poll` open | ~100–1000× faster argmax | Medium | [06](06-repo-etalon.md) |
| 9 | `OPT-ET-03` | `🟡 Partial` | `P0` | `etalon` | GPU/TDR | Both `holographic*.wgsl` capped at `31u`; dedup still open | TDR safety restored, -31–35% worst-case steps | Small | [06](06-repo-etalon.md) |
| 10 | `OPT-ET-04` | `🟡 Partial` | `P0` | `qualiaDB` | GPU | Separable `hud_glass_blur_{horiz,vert}` + `disp==0` path landed; apron/callers open | ~25× fewer texture loads (`34` vs `867`) | Small | [06](06-repo-etalon.md) |
| 11 | `OPT-WR-01` | `🔴 Open` | `P0` | `qualiaDB` | GPU/CPU | `webizen-render::render_vertices` acquires/submits/presents per primitive | Eliminates N× swapchain/submit stalls | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 12 | `OPT-WR-02` | `✅ Implemented` | `P0` | `qualiaDB` | CPU/IO | `state_fingerprint` computed once at construction | Eliminates ~250–500 ms stall per update | Tiny | [05](05-repo-qualiadb-and-vibescript.md) |
| 13 | `OPT-QDB-01` | `🔴 Open` | `P0` | `qualiaDB` | Correctness | Legacy 4-field parity check silently drops canonical 5-field `NQuin`s | Prevents silent reasoning data loss | Small | [05](05-repo-qualiadb-and-vibescript.md) |
| 14 | `OPT-QDB-02` | `🔴 Open` | `P0` | `qualiaDB` | CPU/Mem | `SlgArena` `917_504` non-pow2 modulo + eager 42 MiB init + unpooled callers | Eliminates `%`, cache straddling & 10–40 ms init | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 15 | `OPT-QDB-03` | `🔴 Open` | `P0` | `qualiaDB` | CPU/Mem | `fire_guard_rules` 48+48 KiB stack + `O(N²)` dedup + per-op 12–24 KiB copies | Prevents stack overflow & exponential joins | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 16 | `OPT-QDB-04` | `🟡 Partial` | `P0` | `qualiaDB` | CPU/Bug | `SELECT *`+`GROUP BY` fixed (+ test); `QueryExecutor` indexing/RDF-Star open | Orders-of-magnitude faster SPARQL >10K quins | Large | [05](05-repo-qualiadb-and-vibescript.md) |
| 17 | `OPT-QDB-05` | `🔴 Open` | `P0` | `qualiaDB` | IO/CPU | `Q42RangeNestedLoopJoin` re-decompresses right volume per left row | `O(|L|·B_R)` → `O(B_L·B_R)` / hash join | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 18 | `OPT-QDB-06` | `🟡 Partial` | `P0` | `qualiaDB` | IO | `append_mutations_batch` added; 64 B header & `recover()` still open | ~100×+ higher batch WAL throughput | Small | [05](05-repo-qualiadb-and-vibescript.md) |
| 19 | `OPT-QDB-07` | `🟡 Partial` | `P0` | `qualiaDB` | IO/Mem | `read_range` fixed to `seek`+`read_exact`; `read()` zero-copy & FD cache open | Eliminates full-file copies on range reads | Small | [05](05-repo-qualiadb-and-vibescript.md) |
| 20 | `OPT-VIBE-01` | `🔴 Open` | `P0` | `qualiaDB` | Mem/CPU | VibeScript unboxed `Value` enum (~120 B/slot) | ~4–5× smaller VM stack, locals & lists | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 21 | `OPT-VIBE-02` | `🔴 Open` | `P0` | `qualiaDB` | CPU/Mem | Re-validates chunk per call, per-op `String` clones, recursive `call_user` | Major VM throughput & stack-safety gain | Medium | [05](05-repo-qualiadb-and-vibescript.md) |
| 22 | `OPT-AE-02` | `✅ Implemented` | `P0` | `Aether` | CPU/Mem | `resolve()` guarded by `style_dirty` (+ unit test) | Eliminates full cascade/layout on idle redraws | Tiny | [09](09-repo-aether-and-qap-compiler.md) |
| 23 | `OPT-AE-03` | `✅ Implemented` | `P0` | `Aether` | CPU/Mem | `O(1)` bucketed `lookup_radii`, `PaintTextCache` 512-entry `shaped_cache`, and zero-clone `DisplayList` committed in `c5998796` | Eliminates dominant per-frame native CPU cost | Medium | [09](09-repo-aether-and-qap-compiler.md) |
| 24 | `OPT-QAP-01` | `🟡 Partial` | `P0` | `qap-compiler` | CPU/IO/Mem | Streaming SHA-256 + `checked_add` landed; writer/QECP dedup open | `O(1)` master hash RAM; 2×–4× faster CLI left | Medium | [09](09-repo-aether-and-qap-compiler.md) |
| 25 | `OPT-QAP-02` | `✅ Implemented` | `P0` | `qap-compiler`, `qualiaDB` | CPU | HW SSE4.2 / ARMv8 CRC-32C + slicing-by-8 fallback in both repos | ~20–100× faster integrity checking | Small | [03](03-storage-io-containers.md) |

---

## 6. Phased Execution Roadmap (Updated Rev 4)

### Phase 1 — Quick Wins (Committed 2026-12-31)
- [x] `OnceLock` caches for `CATALOG_SHA256`, `FILE_SHA_CACHE`, `synth_operation_contracts`, `morphism_haystack`, `resolve_morphism`, `categories_json`, `LocaleRegistry`, `DEFAULT_COMPLETIONS`, `technique_catalog().len()`.
- [x] `Aether` `style_dirty` guard (+ test), `O(1)` `lookup_radii`, `PaintTextCache` 512-entry shaped-run cache, zero-clone `DisplayList`, `RcStorageEntry` ordering, `fetchAgainstHost` chunking, `[profile.release]` (`c5998796`).
- [x] `etalon` `weight_cache` `Arc<HugePageF32>`, `holographic*.wgsl` `max_steps = 31u`, `trailing_zeros`, `sab_ring` mask, `StatelessTracker` ptr dedup, `debug = "line-tables-only"` (`25eabc9567dc`).
- [x] `qap-compiler` HW/slicing-by-8 CRC-32C, `[profile.release]`, `O(n)` Vibe pre-parse, streaming SHA-256, `checked_add`, `QecpKeypair` `Drop` zeroize (`1280bfe`).
- [x] `vibe-script` `etalon` pin synced to `25eabc9567dc`, `[profile.release]`, `LineIndex`, `vibe-docs`/`vibe-play` fixes, `vibe-wasm` `wasm-opt` (`5faa0de`, `883dd09`).
- [x] `qualiaDB` HW/slicing-by-8 CRC-32C, `stream_state_fingerprint` cache, `wal` batch commit, `MmapDriver::read_range`, `sparql_planner` fix, `shacl` deontic hoist, `zns` LBA fix, `f16_gemv` & `ternary_gemm_2bit`, `etalon` pinned to `25eabc9567dc` (`bdda0154f`, `50aa44d46`).
- [x] Cross-repo git-rev unification (`OPT-BLD-01`) across `qualiaDB`, `etalon`, `hypermedia-production`, `synth`, `Aether`, and `vibe-script` (`50aa44d46`, `25eabc9567dc`, `bc2e813cf276`, `05eadcf1`, `54813346013d`, `883dd09`).
- [ ] **Minor Phase 1 follow-ups:** Tighten `synth` `codegen-units = 4 → 1` + opt-in `cuda` (`OPT-BLD-03`), add `codegen-units = 1` in `hypermedia-production`, and optionally bump `qualiaDB -> Aether` (`d0fec304` → `54813346`).

### Phase 2 — High-ROI Memory, I/O, Dispatch & Shader Wins (Next Priority)
- [ ] Unify `qualiaDB` 5-field `NQuin` parity checking (`OPT-QDB-01`).
- [ ] Convert `hud_glass_blur.wgsl` to separable H+V (`OPT-ET-04`), fix `gemm_substrate.wgsl` coalescing & `ternary_gemm.wgsl` unpack (`OPT-ET-09`), fix `ddgi_blend.wgsl` (`OPT-ET-11`), pool `metal_lane/gpu.rs` argmax buffers (`OPT-ET-02`).
- [ ] Batch `webizen-render::render_vertices` (`OPT-WR-01`), wire `ETALPLCH` `PipelineCache` (`OPT-ET-07`), add `prism::Module` validated cache (`OPT-ET-05`), and add `etalon-core` staging ring + non-blocking readback (`OPT-ET-06`, `OPT-ET-10`).
- [ ] Eliminate `synth` double `submit`/`reopen` & redundant resource hashing (`OPT-SYN-03`); remove `args.clone()` (`OPT-SYN-11`); eliminate `qap-compiler` 2×–4× redundant QECP verification (`OPT-QAP-01`).
- [ ] Box heavy VibeScript `Value` variants (`OPT-VIBE-01`), flatten `call_user` & cache `VerifiedChunk` (`OPT-VIBE-02`), cache `ExtensionRegistry` (`OPT-VIBE-03`).
- [ ] Replace `invoke_dispatch/part_01..08.rs` `if`-chains with `[HandlerFn; N]` (`OPT-HM-02`); pad WAL header to 64 B / 4 KiB (`OPT-QDB-06`).

### Phase 3 — Structural Crate, GPU Pipeline & Index Architecture
- [x] Execute Wave 1 acyclic extraction of `qualia-core-db` (8 crates: `qualia-core-types`, `qualia-storage-primitives`, `qualia-hypermedia-authoring`, `qualia-research`, `qualia-domain-licence`, `qualia-acoustic-ble-mesh`, `qualia-science-validation`, `qualia-specialized-libs`; `-129+` files, `-55K+` LOC) and restore `opt-level = 3`, `codegen-units = 1`, ThinLTO (`OPT-BLD-04`, `ACCEPT` R1 `02f19c73`; Wave 2–3 SCC extraction tracked for `<= 7 GiB` CI runners).
- [x] Convert `SlgArena` to power-of-two cache-line-aligned slots + SoA SIMD slabs (`OPT-QDB-02`, `OPT-QDB-09`, `ACCEPT` R2 `1d48c6c8`).
- [x] Replace `QuinIndex` with CSR + FxHash and wire into `QueryExecutor` (`OPT-QDB-04`, `OPT-QDB-05`, `ACCEPT` R2 `1d48c6c8`).
- [ ] Add Aether `PaintTextCache` shaped-run LRU + direct `gpu-cpu-fallback` painter + `refract` fast path (`OPT-AE-03`, `OPT-AE-04`, `OPT-AE-05`).
- [ ] Converge `qap-compiler` crypto deps & true deterministic CBOR-LD (`OPT-QAP-03`).
- [ ] Parallelize `h6_master_export` tiles (`OPT-SYN-07`), `svt_cook_slim` channels (`OPT-SYN-08`), `synth-audit` tree-sitter scans (`OPT-SYN-13`), and `qualiaDB` `specialized_libs` (`OPT-QDB-10j`).

### Phases 4–6 — Neuro-Symbolic Physical & Compute Synthesis v3.0 ([Full Plan](10-neuro-symbolic-shader-synthesis-plan.md))
- [x] **`NS-WP1` (Single-Source ABI & Modular `.wesl`):** `AbiStructSchema` generator over `layout_verifier` + consolidated `holographic`, separable `hud_glass_blur` (`OPT-ET-04`), `ddgi_blend` (`OPT-ET-11`), and `qmsh_v2_unpack` (`OPT-ET-16`) — `ACCEPT` R3 on `0.0.41.8` (`etalon` `ea1aa120`, `qualiaDB` `8afb5e85`, `vibe-script` `e86b61e2`).
- [x] **`NS-WP2` (Arena Linker & Native Fast Paths):** Uniformity Lattice auto-lower, barrier-interval SLM aliasing, `@location` packing, zero-parse IR→SPIR-V/MSL/DXIL/PTX, BLAKE3 canonical cache, `ETALPLCH` `PipelineCache` (`OPT-ET-05`/`06`/`07`/`10`), and 4-Tier Specialization Matrix — `ACCEPT` R5 on `0.0.41.8` (`etalon` `5c77ca21`).
- [x] **`NS-WP3` (`.q42` SHACL Verifier & E-Graph):** SI unit/frame/membrane SHACL checks, N3Logic narrowband folding, `#![no_std]` `AnvilCapabilityProfile`, and bounded `EGraphArena` over `production_ir::rewrites` (`<= 1.5 MiB` WASM compactor) — `ACCEPT` R3 on `0.0.41.8` (`qualiaDB` `292ec8ff`, `etalon` `cd8f281c`).
- [x] **`NS-WP4` (Bidirectional LLM & 4-Rung RLVR):** Cascaded `.q42` decode (`11.06×–13.36×` full / `38.72×–40.90×` delta token compression), microsecond 4-Rung RLVR/GRPO Reward Ladder (`OPT-QDB-10g`, `818 ns` median), and Anvil-fused INT4/INT8/FP8/O-LoRA `.p64` kernels (`OPT-ET-09`/`12`) — `ACCEPT` on `0.0.41.8` (`etalon` `6369dc44` + `f3469750`, `qualiaDB` `dbf32d16` + `60bf0ba8`, `synth` `6ea66cf8`).
- [x] **`NS-WP5` (`.hmc` Spatial Styling Cascade & Poet Loop):** SHACL Shadow-Boundary Membrane, coupled `aura`/`pulse` lowering, cohort puppeteer selectors, Bounded Stylistic Lenses, visibility cohorts, and Poet Two-Speed Live Polish (`60–120 Hz`, zero PSO hitches) — `ACCEPT` on `0.0.41.8` (`etalon` `10f54b07`, `Aether` `c15b1bbf`, `qualiaDB` `d008ce1c` + `14f095e8`).
- [ ] **`NS-WP6` (Adjoint IR, Inverse Polish & Sandbox):** Register-checkpointed JVP/VJP arena autodiff, natural-language Inverse Semantic Polish (`∂Loss/∂aura`), and compile-time `.hmc` VibeScript quotas + W3C PROV headers.
