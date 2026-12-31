# Repository Optimisation Audit: `synth` (Production, MCP, Export & Audit)

**Audit Date:** 2026-12-31 · **Revision 5 (Wave 1–4 Complete on `0.0.41.8`):** 2026-12-31  
**Wave 1–4 Verified Packets:** `OPT-P2-RENDER-SYNTH-QAP` (`05c8cb51`), `NS-WP4` (`6ea66cf8`), `NS-WP6` (`889e890e`, `inverse_polish` + 5-Track `synth-audit neuro-symbolic` harness) — all `VERDICT: ACCEPT`.  
**Repository:** [`synth`](file:///C:/github/synth) (`0.0.41.8`)  
**Scope:** Root `Cargo.toml`, `src/production`, `src/mcp_full`, `src/agent_index`, `src/session_admission`, `src/auto_realism`, `src/h6_master_export`, `src/upgrade_assets`, `src/web_server`, `src/operator`, `crates/synth-audit`, `crates/synth-p64-forge`  
**Status Summary:** `7 ✅ Implemented` · `3 🟡 Partial` · `5 🔴 Open`  
**Navigation:** [← Master Index](README.md) · [CPU & Zero-Heap](01-cpu-memory-zero-heap-hotpaths.md) · [GPU & Etalon](02-gpu-etalon-rendering-compute.md) · [Storage & I/O](03-storage-io-containers.md) · [Cargo & Build](04-cargo-build-dependencies-binary-size.md)

> **Operational Guardrail:** Audit is strictly read-only. No live `synth.exe`, `synth-mcp.exe`, or `world_server` process was touched, and `target/` / `target-studio/` remain unmodified. Status badges reflect uncommitted working-tree diffs verified on 2026-12-31.
>
> **Neuro-Symbolic Synthesis Roadmap:** Synth's Dual-Phase Cascaded `.q42` decoding (10×–30× token compression, `NS-WP4`), Inverse Semantic Polish (`synth/src/inverse_polish/`, `NS-WP6`), and 5-Track `synth-audit` verification harness are detailed in [`10-neuro-symbolic-shader-synthesis-plan.md`](10-neuro-symbolic-shader-synthesis-plan.md).

---

## P0 — Critical CPU, Memory, IO & Build Bottlenecks

### OPT-SYN-01 — Uncached Full-Catalog JSON Build + Serialize + SHA-256 Per `synth_produce_present`
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · CPU / Memory
- **Location:** [mcp_full/production/mod.rs](file:///C:/github/synth/src/mcp_full/production/mod.rs#L276) (`L363-L368`)
- **Verification Note (2026-12-31 Rev 2):** Added `cached_catalog_sha256()` backed by `static CATALOG_SHA256: OnceLock<String>`, computing the 1,300-morphism catalog JSON digest once per process.

### OPT-SYN-02 — Three Full Executable SHA-256 Reads From Disk Per Identity/Status/Produce Call
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · IO / CPU
- **Location:** [session_admission/mod.rs](file:///C:/github/synth/src/session_admission/mod.rs#L77-L106) (`file_sha256`)
- **Verification Note (2026-12-31 Rev 2):** Added `FILE_SHA_CACHE` (`OnceLock<Mutex<HashMap<PathBuf, (u64, Option<SystemTime>, String)>>>`) keyed by `(len, modified)`. Avoids re-reading 150–450+ MiB of unchanged executables while still detecting live sidecar binary swaps.

### OPT-SYN-03 — Double Execution (`submit` + `reopen` Replay) & 3–4× Redundant Resource Hashing
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · CPU / Memory
- **Location:** [mcp_full/production/mod.rs](file:///C:/github/synth/src/mcp_full/production/mod.rs#L230-L231) (`L268`), [package.rs](file:///C:/github/synth/src/production/package.rs#L83-L160)
- **Verification Note (2026-12-31 Rev 3):** `build_envelope` now caches `input_digests: Vec<[u8; 32]>` and reuses them across manifest and semantic model assembly (no duplicate input SHA-256). **Remaining:** Reuse output digests, move `Resource.bytes` / use `Arc<[u8]>`, and gate full `registry.reopen` replay behind strict audit flag.

### OPT-SYN-04 — `O(N²)` Double Linear Scan + Full-Catalog JSON Clone in `synth_operation_contracts`
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · CPU / Memory
- **Location:** [mcp_full/catalog.rs](file:///C:/github/synth/src/mcp_full/catalog.rs#L215-L260) (`cached_morphism_index`, `cached_contracts_catalogue`, `contracts`)
- **Verification Note (2026-12-31 Rev 2):** Cached the contracts catalogue in `OnceLock<Value>`, indexed `MORPHISMS` in `OnceLock<HashMap<&'static str, &'static AgenticMorphismSpec>>`, and switched `filtered` to `Vec<&Value>`, eliminating both the full-catalog clone and `O(N²)` double linear scan.

### OPT-SYN-05 — Default `[profile.release]` Misconfigured (`lto = false`, `codegen-units = 16`, `opt-level = "s"`) & Default `cuda`
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Committed 03fce49b + 05eadcf1)`
- **Severity / ROI Tier:** `P0 Critical` · Build / Runtime Speed
- **Location:** [synth/Cargo.toml](file:///C:/github/synth/Cargo.toml#L58) (`default = ["preview", "cuda"]`), [synth/Cargo.toml](file:///C:/github/synth/Cargo.toml#L93-L99) (`[profile.release]`)
- **Verification Note (2026-12-31 Rev 4):** `[profile.release]` updated to **`opt-level = 3`, `lto = "thin"`, `codegen-units = 4`, `strip = "symbols"`** (`03fce49b`), and duplicate `etalon` (`25eabc9567dc`), `hypermedia-production` (`bc2e813cf276`), `qualiaDB` (`50aa44d4671f`), and `Aether` (`54813346013d`) pins are now unified in `Cargo.lock` (`05eadcf1`). **Remaining:** Tighten `codegen-units = 1` (if CI RAM permits) and make `cuda` opt-in.

---

## P1 — High-Impact Search, Export, Cooking & Server Findings

### OPT-SYN-06 — Uncached Haystack Allocation on Every `synth_find` / `q=` Query
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Location:** [agent_index/mod.rs](file:///C:/github/synth/src/agent_index/mod.rs#L70-L85) (`cached_morphism_haystack`)
- **Verification Note (2026-12-31 Rev 2):** Precomputes and caches all 1,300 lowercase haystacks in `static HAYSTACKS: OnceLock<HashMap<&'static str, String>>`, eliminating ~2,600 heap allocations per search query.

### OPT-SYN-07 — `h6_master_export`: Serial Tile Encode + Round-Trip Decode + Full-Frame RAM Retention
- **Status:** `🔴 OPEN`
- **Location:** [exr_cmaf.rs](file:///C:/github/synth/src/h6_master_export/exr_cmaf.rs#L195-L248), [h6_master_export/mod.rs](file:///C:/github/synth/src/h6_master_export/mod.rs#L84) (`L150`)
- **Recommended Optimisation:** Parallelize tiles via `std::thread::scope`; retain only 4 1-pixel boundary strips per tile for `< 1 LSB` seam checks; stream validated EXR tiles to temp files.

### OPT-SYN-08 — Serial 21-Pyramid SVT Cooking & `auto_realism` Double Hashing + Full `fs::read` Re-Hash
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Locations:** [svt_cook_slim.rs](file:///C:/github/synth/src/production/svt_cook_slim.rs#L111-L112), [auto_realism/enrich.rs](file:///C:/github/synth/src/auto_realism/enrich.rs#L408-L414) (`L475-L495`)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** `svt_cook_slim.rs` eliminated the redundant `master_sha_after` re-hash of immutable `&[u8]`. `auto_realism/enrich.rs` reuses the already-computed `digest` for `ktx_hex` (removing duplicate SHA-256 on `ktx2_bytes`) and replaced the up-to-128 MiB `fs::read` immutability re-hash with a 64 KiB `BufReader` streaming hash. (Underlying 7× redundant tier cooking fixed in `hypermedia-production` `OPT-HM-04`.)
  - **What remains open:** Parallelizing the 3 PBR channels in `svt_cook_slim.rs` via `std::thread::scope`.

### OPT-SYN-09 — Unbounded 16 MiB-Stack Threads, 256 KiB Buffers & `O(n²)` Header Scan in `web_server`
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Location:** [web_server/mod.rs](file:///C:/github/synth/src/web_server/mod.rs#L120-L202)
- **Verification Note (2026-12-31 Rev 2):** Added `MAX_CONCURRENT_HTTP = 16` atomic concurrency cap, reduced worker stack from `16 MiB` → `2 MiB`, switched read buffer from eager `256 KiB` allocation to `Vec::with_capacity(8192)` + 8 KiB chunk loop, and added incremental `scan_from = buf.len().saturating_sub(3)` (`O(N)` header scan).
- *(Minor note: falls back to handling inline on the accept thread when `>= 16` concurrent requests are in flight; a persistent worker-pool queue is optional if bursty traffic is expected.)*

---

## P2 & P3 — MCP Dispatch, Clones, Audit Parallelism & Logging

| ID | Status | Sev | Location | Verification Note / Remaining Issue |
|---|---|---|---|---|
| `OPT-SYN-10` | `🔴 OPEN` | `P2` | [mcp_full/mod.rs](file:///C:/github/synth/src/mcp_full/mod.rs#L51-L76) (`L171-L177`) | `registry.rs` diff only added `synth_audit_image_pack`/`synth_audit_probe_portal`; `dispatch_qualia_engine_tool` & `tools()` schema caching still open |
| `OPT-SYN-11` | `✅ IMPLEMENTED` | `P2` | [mcp_full/dispatch.rs](file:///C:/github/synth/src/mcp_full/dispatch.rs#L13-L18), [pipeline_bridges/mod.rs](file:///C:/github/synth/src/pipeline_bridges/mod.rs#L425-L445) | Added `is_pipeline_mcp_tool(name)` guard, eliminating unconditional `args.clone()` on every non-pipeline MCP call |
| `OPT-SYN-12` | `🔴 OPEN` | `P2` | [production/source.rs](file:///C:/github/synth/src/production/source.rs#L65-L72) (`L115`, `L158`) | Clones `self.sources().to_vec()` per submit; retains `bundle` + `outputs` simultaneously |
| `OPT-SYN-13` | `🔴 OPEN` | `P2` | [synth-audit/src/codebase/core/scan.rs](file:///C:/github/synth/crates/synth-audit/src/codebase/core/scan.rs#L124-L160), [upgrade_assets/mod.rs](file:///C:/github/synth/src/upgrade_assets/mod.rs#L260-L303) | Serial tree-sitter parsing + dir creation + timestamps; serial `.qar` full-file re-reads |
| `OPT-SYN-14` | `🔴 OPEN` | `P3` | [operator/mod.rs](file:///C:/github/synth/src/operator/mod.rs#L46-L93) | Appends `operator-events.jsonl` on read-only MCP calls; reads entire file in `recent_events()` |
| `OPT-SYN-15` | `✅ IMPLEMENTED` | `P3` | [auto_realism/enrich.rs](file:///C:/github/synth/src/auto_realism/enrich.rs#L507-L510) | Cached `technique_catalog().len()` in `static COUNT: OnceLock<usize>` (zero repeat allocation) |
