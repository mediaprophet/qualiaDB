# Repository Optimisation Audit: `etalon` (GPU, Shaders & Inference)

**Audit Date:** 2026-12-31 · **Revision 5 (Wave 1–4 Complete on `0.0.41.8`):** 2026-12-31  
**Wave 1–4 Verified Packets:** `NS-WP1` (`ea1aa120`), `NS-WP2` (`5c77ca21`), `NS-WP3` (`cd8f281c`), `NS-WP4` (`6369dc44` + `OPT-ET-09` `f3469750`), `NS-WP5` (`10f54b07`), `NS-WP6` (`e085861f`) — all `VERDICT: ACCEPT`, zero `prism/` edits.  
**Repository:** [`etalon`](file:///C:/github/etalon) (`0.0.41.8`)  
**Scope:** `etalon`, `etalon-core`, `etalon-hal`, `etalon-sync`, `prism`, `etalon-prism-bridge`, `etalon-render`, `etalon-tensor`, `etalon-inference*`, `etalon-wgsl-forge`, `etalon-sim`, `etalon-wasm`, plus cross-checked QualiaDB WGSL shaders (`hud_glass_blur.wgsl`, `gemm_substrate.wgsl`, `ternary_gemm*.wgsl`, `f16_gemv.wgsl`, `indirect_slab_*.rs`)  
**Status Summary:** `5 ✅ Implemented` · `5 🟡 Partial` · `10 🔴 Open`  
**Navigation:** [← Master Index](README.md) · [CPU & Zero-Heap](01-cpu-memory-zero-heap-hotpaths.md) · [GPU & Etalon](02-gpu-etalon-rendering-compute.md) · [Storage & I/O](03-storage-io-containers.md) · [Cargo & Build](04-cargo-build-dependencies-binary-size.md)

> **Safety Boundary Invariant:** No finding below recommends bypassing `etalon-core` or `prism` validation for untrusted WebGPU/shader input. Every caching, pooling, and tracker optimisation preserves exact safe-boundary guarantees and `< 32`-step TDR raymarch limits. Status badges reflect uncommitted working-tree diffs verified on 2026-12-31.
>
> **Neuro-Symbolic Synthesis Roadmap:** Open shader, caching, `PipelineCache`, staging, and inference findings (`OPT-ET-03`–`OPT-ET-12`, `OPT-ET-16`) map directly onto `NS-WP1`–`NS-WP6` in [`10-neuro-symbolic-shader-synthesis-plan.md`](10-neuro-symbolic-shader-synthesis-plan.md) (extending `etalon-wgsl-forge`'s `layout_verifier`, `wesl_linker`, `production_ir`, `semantic_capsules`, and `visbuffer_autodiff`).

---

## P0 — Critical GPU & Memory Findings

### OPT-ET-01 — `weight_cache.rs` Deep-Clones Up to 192 MiB `HugePageF32` Per Cache Hit & Re-Transposes Every Call
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · Memory / CPU
- **Location:** [weight_cache.rs](file:///C:/github/etalon/crates/etalon-inference/src/backends/cuda/weight_cache.rs#L80-L87) (`L125-L197`, `L204-L378`)
- **Verification Note (2026-12-31 Rev 2):** Removed `HugePageF32::clone()` completely, switched `WeightEntry::data_t` to `Arc<HugePageF32>`, pre-transposes and pads `B[pad16(n_in) × pad16(n_out)]` **once** at insertion (`transpose_pad16_into_huge_page`), runs `try_cuda_batch_gemv_pretransposed` on cache hits with zero deep copy and zero per-call transpose, and adds unit test `transpose_pad16_layout_is_exact`.
- *(Minor follow-up: reuse thread-local `a` scratch buffer in `try_cuda_batch_gemv_pretransposed`, and replace temporary `row_major` `Vec<f32>` in `cache_dense_weight_direct` with direct streaming/block transpose if peak insertion RAM matters.)*

### OPT-ET-02 — `@workgroup_size(1)` Serial Argmax + Per-Token Buffer/Bind-Group Churn + Blocking `poll`
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · GPU / CPU / Memory
- **Location:** [metal_lane/gpu.rs](file:///C:/github/etalon/crates/etalon-inference/src/backends/metal_lane/gpu.rs#L17-L56) (`try_gpu_single_fence_argmax`)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** Shader rewritten from `@workgroup_size(1)` serial scan to `@workgroup_size(256)` parallel tree reduction using `var<workgroup> s_val / s_idx` (preserving lowest-index tie-break semantics).
  - **What remains open:** Per-token allocation of 3 GPU buffers (`logits_buf`, `out_buf`, `read_buf`) and `BindGroup`, `cache: None`, and synchronous `PollType::wait_indefinitely()`.

### OPT-ET-03 — `holographic.wgsl` Exceeds `< 32`-Step TDR Cap (`42u`) & Duplicates `holographic_standalone.wgsl`
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · GPU / TDR Invariant
- **Location:** [holographic.wgsl](file:///C:/github/etalon/crates/etalon-render/src/shaders/holographic.wgsl#L349) (`let max_steps = 31u;`), [holographic_standalone.wgsl](file:///C:/github/etalon/crates/etalon-render/src/shaders/holographic_standalone.wgsl#L475) (`let max_steps = 31u;`)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** Both shaders now strictly enforce `let max_steps = 31u;` (`< 32u` TDR guardrail restored!).
  - **What remains open:** Consolidating the two duplicated ~300-line shader files into one parameterized module.

### OPT-ET-04 — Non-Separable 2D Chromatic Blur in `hud_glass_blur.wgsl` (`867` Loads/Pixel)
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Severity / ROI Tier:** `P0 Critical` · GPU (QualiaDB shader paired with Etalon)
- **Location:** [hud_glass_blur.wgsl](file:///C:/github/qualiaDB/crates/qualia-core-db/src/shaders/hud_glass_blur.wgsl#L28-L153) (`hud_glass_blur_main`, `hud_glass_blur_horiz`, `hud_glass_blur_vert`), [shaders/mod.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/shaders/mod.rs#L293-L294)
- **Verification Note (2026-12-31 Rev 3):** Added separable 1D `@workgroup_size(16, 16)` `hud_glass_blur_horiz` + `hud_glass_blur_vert`, `disp == 0` single-sample fast path, `radius` clamp (`0..=16`), and Prism parse tests. **Remaining:** Wire callers to `horiz`+`vert`, add `var<workgroup>` tile aprons, and precompute Gaussian weights into uniforms (scheduled in `NS-WP1`).

---

## P1 — High-Impact Validation, Staging, Shader & Inference Findings

### OPT-ET-05 — Zero `prism::Module` Parse/Validation Cache & Transient HAL Shader Destruction
- **Status:** `🔴 OPEN`
- **Location:** [device/resource.rs](file:///C:/github/etalon/etalon-core/src/device/resource.rs#L2658-L2777) (`create_shader_module_inner`), [stage_compiler.rs](file:///C:/github/etalon/etalon-core/src/device/stage_compiler.rs#L124-L182) (`StageCompiler::compile`, `GeneratedModule::drop`)
- **Recommended Optimisation (validation-preserving):** Device-scoped LRU cache keyed by `(blake3(source_bytes), input_kind, prism_capabilities, validation_flags, runtime_checks)` storing `Arc<ValidatedPrismModule>`, plus cached HAL modules keyed by `(module_id, entry_point, override_hash)`.

### OPT-ET-06 — Unpooled Per-Call `StagingBuffer::new` on Every `Queue::write_buffer` / `write_texture`
- **Status:** `🔴 OPEN`
- **Location:** [resource.rs](file:///C:/github/etalon/etalon-core/src/resource.rs#L1452-L1473) (`StagingBuffer::new`), [queue.rs](file:///C:/github/etalon/etalon-core/src/device/queue.rs#L892-L913) (`L1032-L1051`, `L1252`, `L1268`)
- **Recommended Optimisation:** Add a fence-tracked bump-allocated staging ring (4–16 MiB chunks) in `PendingWrites` (dedicated fallback for oversized writes). Move `validate_write_buffer_impl` *before* `device.trackers.lock()`.

### OPT-ET-07 — Zero `PipelineCache` (`ETALPLCH`) Wired Across Crates
- **Status:** `🔴 OPEN`
- **Location:** [pipeline_cache.rs](file:///C:/github/etalon/etalon-core/src/pipeline_cache.rs#L1-L150)
- **Recommended Optimisation:** Thread `Option<&etalon::PipelineCache>` into pipeline builders backed by an adapter/version-keyed disk blob.

### OPT-ET-08 — `holographic*.wgsl`: Unconditional 27-Cell Voronoi, 7× `pow(d, 2.0)` & Early-Z Defeat
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Location:** [holographic_standalone.wgsl](file:///C:/github/etalon/crates/etalon-render/src/shaders/holographic_standalone.wgsl#L97-L111) (`L517-L522`), [holographic.wgsl](file:///C:/github/etalon/crates/etalon-render/src/shaders/holographic.wgsl#L154-L198)
- **Verification Note (2026-12-31 Rev 2):**
  - **What was fixed:** In `holographic_standalone.wgsl`, all 7× `pow(d, 2.0)` calls were replaced with `d * d` using precomputed inverse sigmas, and `proc_voronoi_f1_3d` is now guarded behind `if (cw > 0.001)`.
  - **What remains open:** Applying the same `pow`/Voronoi cleanup in `holographic.wgsl`, hoisting `prim_type`/`r` to `@interpolate(flat)` vertex outputs, and front-to-back proxy sorting for Early-Z.

### OPT-ET-09 — QualiaDB Compute Kernels: Uncoalesced GEMM, Inner-Loop Unpack & Software `f16_to_f32`
- **Status:** `🟡 PARTIALLY IMPLEMENTED (Working Tree)`
- **Locations & Verification Note (2026-12-31 Rev 2):**
  - **Fixed:** [f16_gemv.wgsl](file:///C:/github/qualiaDB/crates/qualia-core-db/src/shaders/f16_gemv.wgsl#L28-L31) replaced software `exp2` `f16_to_f32` with hardware `unpack2x16float(weights[k >> 1u])`.
  - **Fixed:** [ternary_gemm_2bit.wgsl](file:///C:/github/qualiaDB/crates/qualia-core-db/src/shaders/ternary_gemm_2bit.wgsl#L61-L78) added an aligned fast path loading each packed `u32` word once per 16 trits.
  - **Fixed:** [ternary_gemm.wgsl](file:///C:/github/qualiaDB/crates/qualia-core-db/src/shaders/ternary_gemm.wgsl#L66-L100) added aligned byte-level unpack (5 trits/byte) instead of per-trit `/5`/`/3`.
  - **Open:** [gemm_substrate.wgsl](file:///C:/github/qualiaDB/crates/qualia-core-db/src/shaders/gemm_substrate.wgsl#L20-L31) (`row = gid.x; col = gid.y;` uncoalesced access + 16×16 tiling) and `var<workgroup>` cooperative caching of `activations` across all kernels.

### OPT-ET-10 — Per-Frame `create_bind_group` Churn & Sync Readback Stalls
- **Status:** `🔴 OPEN`
- **Locations:** [temporal/execute.rs](file:///C:/github/etalon/crates/etalon-render/src/temporal/execute.rs#L84) (`L193`, `L234`, `L401`), [indirect_slab_hzb.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/render/gpu/portal_gpu/indirect_slab_hzb.rs#L379) (`L403`, `L438`), [etalon-wgsl-forge readback.rs](file:///C:/github/etalon/crates/etalon-wgsl-forge/src/numerical/execute/wgpu/readback.rs#L14-L103), [pipeline.rs](file:///C:/github/etalon/crates/etalon-wgsl-forge/src/numerical/execute/wgpu/pipeline.rs#L79-L208), [picking_readback.rs](file:///C:/github/etalon/crates/etalon-render/src/picking_readback.rs#L307), [compute_readback.rs](file:///C:/github/etalon/crates/etalon-render/src/compute_readback.rs#L29), [indirect_slab_pipelines.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/render/gpu/portal_gpu/indirect_slab_pipelines.rs#L337-L374)
- **Recommended Optimisation:** Pre-create HZB mip bind groups per resize; cache `temporal/execute.rs` bind groups by generation; double-buffered `PollType::Poll`, pooled `MAP_READ` buckets, and batched `CommandEncoder` submission.

### OPT-ET-11 — `ddgi_blend.wgsl` Non-Multiple-of-32 Workgroups & 100× Redundant Ray Loads
- **Status:** `✅ IMPLEMENTED (Working Tree)`
- **Location:** [ddgi_blend.wgsl](file:///C:/github/etalon/crates/etalon-render/src/shaders/ddgi_blend.wgsl#L82-L326) (`cs_blend_irradiance`, `cs_blend_visibility`)
- **Verification Note (2026-12-31 Rev 3):** Rewrote both entry points to `@workgroup_size(8, 8, 1)` with cooperative `var<workgroup>` tiling (`wg_rays`, `wg_dirs`, `wg_irr_tile`, `wg_vis_tile`), eliminating wasted SIMD lanes and ~100× redundant ray loads/Fibonacci decodes, copying 1-texel octahedral borders after reduction. *(Note: `spectral.wgsl` also replaced 7× `pow(d, 2.0)` with `d * d`.)*

### OPT-ET-12 — `etalon-inference` Dequantize-Then-Dot & Oversized `ParallelScratch`
- **Status:** `🔴 OPEN`
- **Location:** [weights/parallel.rs](file:///C:/github/etalon/crates/etalon-inference/src/weights/parallel.rs#L4-L142), [weights/gemv.rs](file:///C:/github/etalon/crates/etalon-inference/src/weights/gemv.rs#L5-L68), [qwen/p64_runtime.rs](file:///C:/github/etalon/crates/etalon-inference/src/qwen/p64_runtime.rs#L47-L62)
- **Recommended Optimisation:** Fuse quantized-row dot products directly over mmap slices; size `ParallelScratch` to model `max_row_width`; add `MADV_SEQUENTIAL`/`MADV_WILLNEED` hints; avoid map-then-drop-and-reopen in `Streamed` mode.

---

## P2 & P3 — Tracker, `etalon-wasm`, Workgroup & Build Hygiene

| ID | Status | Sev | Location | Issue / Verification Note (2026-12-31 Rev 2) |
|---|---|---|---|---|
| `OPT-ET-13` | `✅ IMPLEMENTED` | `P2` | [track/metadata.rs](file:///C:/github/etalon/etalon-core/src/track/metadata.rs#L188-L218) | Rewrote `iterate_bitvec_indices` with `trailing_zeros()` + `word &= word - 1` + tail-block mask (`O(set bits)`) |
| `OPT-ET-14` | `🔴 OPEN` | `P2` | [track/buffer.rs](file:///C:/github/etalon/etalon-core/src/track/buffer.rs#L97-L105), [queue.rs](file:///C:/github/etalon/etalon-core/src/device/queue.rs#L1640) | `clear()` resets len to 0 → full-device `None` memset per pass; unpooled `used_surface_textures` |
| `OPT-ET-15` | `🔴 OPEN` | `P2` | [device/resource.rs](file:///C:/github/etalon/etalon-core/src/device/resource.rs#L3916-L3932) (`L4150-L4159`), [bind.rs](file:///C:/github/etalon/etalon-core/src/command/bind.rs#L312-L320) | Heap `Vec`/`FastHashMap` per bind group + duplicate `bind_groups.lock()` |
| `OPT-ET-16` | `🔴 OPEN` | `P2` | [qmsh_v2_unpack.wgsl](file:///C:/github/etalon/crates/etalon-render/src/shaders/qmsh_v2_unpack.wgsl#L219) | `@workgroup_size(16, 1, 1)` leaves 50–75% of warp/wavefront idle |
| `OPT-ET-17` | `✅ IMPLEMENTED` | `P2` | [sab_ring.rs](file:///C:/github/etalon/crates/etalon-wasm/src/sab_ring.rs#L69-L71) (`L103`, `L126`) | Enforced power-of-two capacity check in constructor and replaced `% self.header.capacity` with `& self.header.mask()` |
| `OPT-ET-18` | `✅ IMPLEMENTED` | `P2` | [stateless.rs](file:///C:/github/etalon/etalon-core/src/track/stateless.rs#L24-L28) | Added `Arc::ptr_eq(last, &resource)` fast skip in `insert_single` |
| `OPT-ET-19` | `🔴 OPEN` | `P3` | [etalon-wgsl-forge/Cargo.toml](file:///C:/github/etalon/crates/etalon-wgsl-forge/Cargo.toml#L43) (`L53`), [etalon-inference/Cargo.toml](file:///C:/github/etalon/crates/etalon-inference/Cargo.toml#L50) | Residual `wgpu = { package = "etalon" }` aliases |
| `OPT-ET-20` | `🟡 PARTIAL` | `P3` | [etalon/Cargo.toml](file:///C:/github/etalon/Cargo.toml#L450), [readback.rs](file:///C:/github/etalon/crates/etalon-wasm/src/readback.rs#L26-L90), [track/mod.rs](file:///C:/github/etalon/etalon-core/src/track/mod.rs#L195-L218) | **Fixed:** `[profile.release]` `debug = "line-tables-only"`. **Open:** `PendingMap` atomic fast path & `AtomicU32` high-water mark |

> **Other Working-Tree Shader Diffs (Not Audit Items):** `biome_grass.wgsl`, `bloom.wgsl`, `froxel_volumetric_fog.wgsl`, `ssr_hiz.wgsl`, `temporal_resolve.wgsl`, and `terrain_surface_grad.wgsl` also contain small uncommitted diffs (33 insertions / 17 deletions total) unrelated to the specific hotspots listed above.
