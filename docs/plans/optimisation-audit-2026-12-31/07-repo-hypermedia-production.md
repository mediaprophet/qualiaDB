# Repository Optimisation Audit: `hypermedia-production`

**Audit Date:** 2026-12-31 · **Revision 5 (Wave 1–4 Complete on `0.0.41.8`):** 2026-12-31  
**Wave 1–4 Verified Packets:** `OPT-P2-RENDER-SYNTH-QAP` (`fc91479d`, `VERDICT: ACCEPT`) + unified Wave 1–4 `etalon` and `qualiaDB` pins.  
**Repository:** [`hypermedia-production`](file:///C:/github/hypermedia-production) (`0.0.41.8`)  
**Scope:** Root `Cargo.toml`, `crates/asset-production-vibe` (1,300-morphism catalog, 3,900 `NQuin48` contracts, dispatch, QUDT bounds, SVT cooking, `mesh_opt_cook`), `gpu-device-context`, `vector-compute-renderer`, `vector-compute-shaders`, `vector-hybrid-renderer`  
**Status Summary:** `2 ✅ Implemented` · `3 🟡 Partial` · `3 🔴 Open`  
**Navigation:** [← Master Index](README.md) · [CPU & Zero-Heap](01-cpu-memory-zero-heap-hotpaths.md) · [GPU & Etalon](02-gpu-etalon-rendering-compute.md) · [Storage & I/O](03-storage-io-containers.md) · [Cargo & Build](04-cargo-build-dependencies-binary-size.md)

> **Scope Note:** `compile_10d`, `compile_10d_pbr`, `convert_3d_asset_or_scene_with_license`, and `upgrade_legacy_10d_to_holographic_v2` live inside external git dependency `qualia_core_db::render::compile_10d` (covered in [05-repo-qualiadb-and-vibescript.md](05-repo-qualiadb-and-vibescript.md)). Status badges reflect uncommitted working-tree diffs verified on 2026-12-31.

---

## P0 — Critical Build & Catalog Findings

### OPT-HM-01 — Internal Split `etalon` Git Revisions + Missing Release Profiles + `incremental = false`
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Committed e1102ed + bc2e813cf276)`
- **Severity / ROI Tier:** `P0 Critical` · Build Time / Type Safety / Runtime Speed
- **Location:** [hypermedia-production/Cargo.toml](file:///C:/github/hypermedia-production/Cargo.toml#L22-L31), [asset-production-vibe/Cargo.toml](file:///C:/github/hypermedia-production/crates/asset-production-vibe/Cargo.toml#L91) (`L94`), plus 9 sibling crates (`gpu-command-profiler`, `gpu-device-context`, `pixel-buffer-output`, `vector-compute-renderer`, `vector-compute-shaders`, `vector-gpu-render-adapter`, `vector-hybrid-render-adapter`, `vector-hybrid-renderer`, `vector-hybrid-shaders`)
- **Verification Note (2026-12-31 Rev 4):**
  - **What was fixed & committed:** Unified all `etalon` (`25eabc9567dc`) and `qualiaDB` (`50aa44d4671f`) pins across the workspace (`bc2e813cf276` — zero duplicate `etalon`/`prism` revisions); removed `incremental = false` from `[profile.dev]` and `[profile.test]`; added `[profile.release]` (`opt-level = 3`, `lto = "thin"`, `strip = "symbols"`) in `e1102ed`.
  - **What remains open:** Adding `codegen-units = 1` and canonical `[profile.webizen-*]` profiles; feature-gating 50+ unconditional domain crates in `asset-production-vibe`; evaluating `video-h264-codec/threads`, `audio-aac-codec/rayon`, and `raster-selection-morphology/parallel` on non-WASM targets.

---

## P1 — High-Impact Dispatch, Const-Eval & SVT Cooking Findings

### OPT-HM-02 — `O(N)` Linear String Scans on Every Morphism Lookup, Dispatch, QUDT Check & `catalogue()`
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P1 High` · CPU
- **Locations:** [ontology/mod.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/mod.rs#L318-L338), [json_views.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/json_views.rs#L42-L82), [invoke_dispatch/mod.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/invoke_dispatch/mod.rs#L16-L30), [vibe_descriptors/mod.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/vibe_descriptors/mod.rs#L71-L83), [qudt_bounds_base/mod.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/qudt_bounds_base/mod.rs#L16-L26)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** `resolve_morphism` (`ontology/mod.rs:318-338`) now uses `OnceLock<HashMap<&'static str, &'static AgenticMorphismSpec>>` (`O(1)` lookup across canonical IDs and aliases). `categories_json()` (`json_views.rs:53-82`) caches its result in `OnceLock<Value>` with a single-pass `HashMap` category count, and `hex_bytes` switched to a 16-byte static LUT.
  - **What remains open:** `invoke_dispatch/part_01..08.rs` sequential `if canonical_id == "..."` chains (replace with `[HandlerFn; N]`), `HypermediaOntologyProvider::call` indexing by `sub_namespace_id`, and `qudt_bounds_base` lookup table.

### OPT-HM-03 — Triple Static-Table Duplication & 218,400 Const-Eval Loop Iterations
- **Status:** `🔴 OPEN`
- **Severity / ROI Tier:** `P1 High` · Build Time / Compile RAM
- **Locations:** [ontology/mod.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/mod.rs#L152-L311), [operations_catalog.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/operations_catalog.rs#L309-L324), [vibe_descriptors/mod.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/vibe_descriptors/mod.rs#L16-L43), [sub_namespaces.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/ontology/vibe_descriptors/sub_namespaces.rs#L7-L429)
- **Recommended Optimisation:** Emit a single sorted table and zero-copy slice ranges via `build.rs`; derive `OPERATIONS` views directly from `MORPHISMS`.

### OPT-HM-04 — Redundant Procedural Baking Across `H0..H6` in `cook_svt_ktx2_tier_pyramid_set`
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P1 High` · CPU / IO
- **Location:** [svt_pyramid_cook.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/surface_procedural_and_bake/svt_pyramid_cook.rs#L82-L212) (`L274-L289`)
- **Verification Note (2026-12-31 Rev 2):** Factored `build_svt_mip_levels` and `encode_svt_tier_from_mips` so `cook_svt_ktx2_tier_pyramid_set` cooks the base mip pyramid and `dag_sha256` **once** per `(channel, base_res)` and encodes every tier from the shared mip slices (~7× redundant procedural tile baking eliminated).

---

## P2 & P3 — Memory Clones, Feature Aliases & Micro-Optimisations

| ID | Status | Sev | Location | Verification Note / Remaining Issue |
|---|---|---|---|---|
| `OPT-HM-05` | `✅ IMPLEMENTED` | `P2` | [lib.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/lib.rs#L341-L366) | Removed both `.bytes.clone()` calls in `consume_unwrap_uv01`, borrowing `.bytes.as_slice()` directly (eliminates up to 2× 128 MiB clones) |
| `OPT-HM-06` | `🔴 OPEN` | `P2` | [vector-compute-renderer/Cargo.toml](file:///C:/github/hypermedia-production/crates/vector-compute-renderer/Cargo.toml#L44-L62), [vector-hybrid-renderer/Cargo.toml](file:///C:/github/hypermedia-production/crates/vector-hybrid-renderer/Cargo.toml#L44-L76), [vector-compute-shaders/Cargo.toml](file:///C:/github/hypermedia-production/crates/vector-compute-shaders/Cargo.toml#L92-L97) | Default `etalon/default` pulls unneeded backends; residual `wgpu = ["etalon"]` aliases; `prism` build-dep rev drift |
| `OPT-HM-07` | `🔴 OPEN` | `P3` | [svt_dag_cook.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/surface_procedural_and_bake/svt_dag_cook.rs#L73), [material_dag.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/surface_procedural_and_bake/material_dag.rs#L72-L116) | String-keyed `BTreeMap` lookups on every DAG evaluation node |
| `OPT-HM-08` | `🟡 PARTIAL` | `P3` | [mesh_opt_cook.rs](file:///C:/github/hypermedia-production/crates/asset-production-vibe/src/mesh_opt_cook.rs#L49) (`L117-L129`) | **Fixed:** Added stack-allocated `[u32; 32]` fast path in `count_fifo_misses` for `cache_size <= 32`. **Open:** `FxHashMap` for `deduplicate_vertices` |
