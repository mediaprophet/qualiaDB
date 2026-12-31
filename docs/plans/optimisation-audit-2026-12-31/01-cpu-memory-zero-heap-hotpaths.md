# Dimension 1: Runtime CPU, Memory & Zero-Heap Hot-Paths

**Audit Date:** 2026-12-31 · **Revision 2 (Post-Implementation Verification):** 2026-12-31  
**Dimension:** Runtime CPU, memory footprint, allocator churn, Tier-1 zero-heap compliance, cache locality, lock contention, SIMD & parallelism  
**Navigation:** [← Master Index](README.md) · [GPU & Etalon](02-gpu-etalon-rendering-compute.md) · [Storage & I/O](03-storage-io-containers.md) · [Cargo & Build](04-cargo-build-dependencies-binary-size.md)

> **Revision 2 Note:** Status badges reflect verified uncommitted working-tree changes as of 2026-12-31.

---

## 1. Systemic Cross-Stack Patterns

Across the 7 audited repositories, **five recurring runtime bottlenecks** dominate CPU latency and heap churn (items crossed off or marked partial have working-tree fixes already applied):

1. **Un-cached immutable static/identity work on hot paths:** ~~`CATALOG_SHA256` & 1,300-morphism contracts JSON~~, ~~3-exe SHA-256 disk reads~~, ~~`LocaleRegistry` per ident~~, ~~`DEFAULT_COMPLETIONS` in `vibe-lsp`~~, ~~`resolve_morphism` & `categories_json`~~, ~~`morphism_haystack`~~ — **mostly fixed!** Remaining: `ExtensionRegistry::with_builtin_providers()` rebuilt per VM/Engine & hover.
2. **AoS cache-line straddling & unindexed `O(N)`/`O(N²)` scans:** `NQuin` 48-byte AoS straddling; `SlgArena` `917_504` non-power-of-two slot count; `QueryExecutor` ignoring `QuinIndex`; `O(N²)` RDF-Star (~~`SELECT *` + `GROUP BY` planner bug fixed~~); ~~`synth_operation_contracts` `O(N²)` fixed~~; ~~Aether `lookup_radii` bucketed `O(1)`~~; remaining `invoke_dispatch` `if`-chains.
3. **Oversized inline value representations & repeated cloning:** VibeScript `Value` at ~120 B/slot; ~~`weight_cache.rs` 192 MiB `HugePageF32` clone fixed via `Arc`~~; Aether still clones full `DisplayList` + `<input>` strings; `mcp_full/dispatch.rs` still clones `args`; `qualia-core-db` `vm.rs` still copies 12–24 KiB active quins per opcode.
4. **Avoidable lock contention & cryptographic hash defaults:** `std::collections::HashMap`/`HashSet` (SipHash-1-3) on pre-hashed `u64` keys in `QuinIndex`, `template_roots`, `mesh_opt_cook`, and `signals`; global `SYNC_RUNTIME` `Mutex` in `generational-box`; ~~`RcStorageEntry` `SeqCst` relaxed to `Relaxed`/`Release`+`Acquire`~~.
5. **Under-utilized SIMD & multi-core parallelism:** Dead `v128_load`s in `execute_program_simd`; zero `rayon`/`par_iter` uses across 8.2 MB of `specialized_libs/`; serial tile baking/encoding in `h6_master_export`, `svt_cook_slim` (~~7× redundant tier cooking fixed in `svt_pyramid_cook.rs`~~), `auto_realism`, and `synth-audit` codebase scanning.

---

## 2. Prioritised Findings Matrix

### OPT-CPU-01 — `weight_cache.rs` Deep-Clones Up to 192 MiB `HugePageF32` on Every Cache Hit
- **Status:** `✅ IMPLEMENTED (Working Tree)` · **Severity:** `P0 Critical` · `etalon`
- **Location:** [weight_cache.rs](file:///C:/github/etalon/crates/etalon-inference/src/backends/cuda/weight_cache.rs#L80-L87) (`L125-L378`)
- **Verification Note (2026-12-31 Rev 2):** Switched `WeightEntry::data_t` to `Arc<HugePageF32>`, pre-transposes/pads `B` once at insertion, and added unit test `transpose_pad16_layout_is_exact`. *(Minor follow-up: reuse thread-local `a` scratch.)*

### OPT-CPU-02 — VibeScript `Value` Enum Bloated to ~120 B & Per-Op `Vm::exec_op` Churn
- **Status:** `🔴 OPEN` · **Severity:** `P0 Critical` · `qualiaDB` (`crates/vibe`)
- **Locations:** [value.rs](file:///C:/github/qualiaDB/crates/vibe/src/value.rs#L27-L38) (`L75-L81`, `L327-L332`, `L373-L449`), [vm.rs](file:///C:/github/qualiaDB/crates/vibe/src/bytecode/vm.rs#L151) (`L193`, `L611-L617`, `L851-L955`), [task_admission.rs](file:///C:/github/qualiaDB/crates/vibe/src/bytecode/task_admission.rs#L56-L117)
- **Recommended Optimisation:** Box rare/heavy `Value` variants down to 24–32 B; validate chunks once into `VerifiedChunk<'a>`; return `&'a str` from `get_string_const_ref`; flatten `call_user` to an iterative frame stack using `base_sp` offsets.

### OPT-CPU-03 — `SlgArena` Non-Power-of-Two Modulo Layout, 42 MiB Eager Init & `fire_guard_rules` `O(N²)`
- **Status:** `🔴 OPEN` · **Severity:** `P0 Critical` · `qualiaDB` (`qualia-core-db`)
- **Locations:** [webizen/mod.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/mod.rs#L34-L37), [arena.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/arena.rs#L64-L135) (`L160-L175`, `L348-L451`), [vm.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/vm.rs#L41-L195)
- **Recommended Optimisation:** Move to power-of-two capacity inside the 42 MiB Sentinel (`524_288 × 64 B = 32 MiB`), init with `zeroed_vec`, lease via `ArenaAdmit`, hoist `collect_active_quins`, and build a small stack hash index for `has_quin`/joins.

### OPT-CPU-04 — Unindexed `QueryExecutor`, `O(N²)` RDF-Star & `QuinIndex` SipHash Bloat
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)` · **Severity:** `P0 Critical` · `qualiaDB` (`qualia-core-db`)
- **Locations:** [sparql_planner.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/sparql_library/sparql_planner.rs#L254-L256), [sparql_executor.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/sparql_library/sparql_executor.rs#L804-L1655), [indexing.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/query/indexing.rs#L11-L100)
- **Verification Note (2026-12-31 Rev 2):** Fixed `SELECT *` + `GROUP BY` drop bug in `sparql_planner.rs:256` (+ unit test). `QueryExecutor`, RDF-Star `O(N²)`, and `QuinIndex` CSR refactor remain open.

### OPT-CPU-05 — Aether `BaseDocument::resolve()` Ignores `style_dirty` & `paint_bridge.rs` Has Zero Glyph Cache
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)` · **Severity:** `P0 Critical` · `Aether`
- **Locations:** [clean_room_doc.rs](file:///C:/github/Aether/packages/native-dom/src/clean_room_doc.rs#L900-L903), [paint_bridge.rs](file:///C:/github/Aether/packages/native/src/paint_bridge.rs#L64-L89) (`L189`, `L201-L213`)
- **Verification Note (2026-12-31 Rev 2):** **Fixed:** `style_dirty` short-circuit + mutation dirty markers (+ unit test); `O(1)` spatial-bucket `lookup_radii`. **Open:** `dl.clone()`, LRU Parley glyph cache, `<input>` `String` clones.

### OPT-CPU-06 — Uncached Immutable Catalog, `O(N²)` Contracts & Double Execution in `synth`
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)` · **Severity:** `P0 Critical` · `synth` & `hypermedia-production`
- **Locations:** [mcp_full/production/mod.rs](file:///C:/github/synth/src/mcp_full/production/mod.rs#L276) (`L363-L368`), [mcp_full/catalog.rs](file:///C:/github/synth/src/mcp_full/catalog.rs#L215-L260), [ontology/mod.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/mod.rs#L318-L338)
- **Verification Note (2026-12-31 Rev 2):** **Fixed:** `CATALOG_SHA256`, `synth_operation_contracts` `OnceLock` + `HashMap`, `resolve_morphism` `O(1)`, `categories_json` `OnceLock`, `cached_morphism_haystack`. **Open:** Double `submit` + `reopen` replay (`OPT-SYN-03`) and `[HandlerFn; N]` dispatch (`invoke_dispatch/part_01..08.rs`).

### OPT-CPU-07 — `qualia-p64-scorer` 368 Lex Passes & `vibe` `LocaleRegistry` / `ExtensionRegistry` Rebuilds
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)` · **Severity:** `P1 High` · `qualiaDB` & `vibe-script`
- **Locations:** [qualia-p64-scorer/src/lib.rs](file:///C:/github/qualiaDB/crates/qualia-p64-scorer/src/lib.rs#L98-L103), [lex.rs](file:///C:/github/qualiaDB/crates/vibe/src/lex.rs#L702-L709), [eval_router.rs](file:///C:/github/qualiaDB/crates/vibe/src/extension_registry/eval_router.rs#L71-L97), [vibe-lsp/src/server.rs](file:///C:/github/vibe-script/crates/vibe-lsp/src/server.rs#L48-L155), [catalog_intel.rs](file:///C:/github/vibe-script/crates/vibe-lsp/src/catalog_intel.rs#L84-L132)
- **Verification Note (2026-12-31 Rev 2):** **Fixed:** `canonical_default` duplicate token list removed (`368 → 184`), `LocaleRegistry` cached in `OnceLock`, `vibe-lsp` `LineIndex` (`O(log L)`) & `DEFAULT_COMPLETIONS` `OnceLock`. **Open:** `#![no_std]` Aho-Corasick, `ExtensionRegistry` `OnceLock` in `vibe`, incremental LSP sync (`textDocumentSync: 2`).

### OPT-CPU-08 — 48 B `NQuin` Cache-Line Straddling, Dead SIMD Loads & `specialized_libs` Parallelism
- **Status:** `🔴 OPEN` · **Severity:** `P1–P2` · `qualiaDB`
- **Locations:** [lib.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/lib.rs#L1131-L1161), [webizen_bytecode.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen_bytecode.rs#L94-L248), `crates/qualia-core-db/src/specialized_libs/`

### OPT-CPU-09 — `Aether` Reactivity Lock Contention (`generational-box` / `signals` vs `refract`)
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)` · **Severity:** `P1 High` · `Aether`
- **Locations:** [entry.rs](file:///C:/github/Aether/packages/generational-box/src/entry.rs#L23-L35), [sync.rs](file:///C:/github/Aether/packages/generational-box/src/sync.rs#L148-L279), [signal.rs](file:///C:/github/Aether/packages/signals/src/signal.rs#L24-L421), [reactive_context.rs](file:///C:/github/Aether/packages/core/src/reactive_context.rs#L100-L318)
- **Verification Note (2026-12-31 Rev 2):** **Fixed:** `RcStorageEntry` relaxed from `SeqCst` → `Relaxed`/`Release`+`Acquire`. **Open:** `SYNC_RUNTIME` sharding, `parking_lot::Mutex` + `SmallVec`/`FxHashSet`, `refract` fast path.

### OPT-CPU-10 — `synth` `web_server` Thread Stack & `shacl_compiler` Per-Match Contract Re-Evaluation
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)` · **Severity:** `P1 High` · `synth` & `qualiaDB`
- **Locations:** [web_server/mod.rs](file:///C:/github/synth/src/web_server/mod.rs#L120-L202), [shacl_compiler.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/query/shacl_compiler.rs#L74-L150)
- **Verification Note (2026-12-31 Rev 2):** **Fixed:** `web_server` concurrency cap (16), 2 MiB stack, 8 KiB incremental read buffer, `O(N)` `\r\n\r\n` scan; `shacl_compiler` hoisted `SystemTime::now()` + `evaluate_deontic_contract`. **Open:** Epistemic path hoist in `shacl_compiler` (if applicable).
