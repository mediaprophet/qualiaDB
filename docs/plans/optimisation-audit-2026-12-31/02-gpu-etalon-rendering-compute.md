# Dimension 2: GPU, Etalon & Rendering/Compute Pipelines

**Audit Date:** 2026-12-31 · **Revision 2 (Post-Implementation Verification):** 2026-12-31  
**Dimension:** `etalon-core`/`prism` validation & sync, WGSL workgroup/occupancy & `< 32`-step `HOLO` raymarching, staging/readback pooling, `PipelineCache`, bind-group reuse, cross-repo `Device`/`Queue` sharing  
**Navigation:** [← Master Index](README.md) · [CPU & Zero-Heap](01-cpu-memory-zero-heap-hotpaths.md) · [Storage & I/O](03-storage-io-containers.md) · [Cargo & Build](04-cargo-build-dependencies-binary-size.md) · [Etalon Report](06-repo-etalon.md)

> **Invariant Reminder:** All recommendations strictly preserve `etalon-core`/`prism` safe-boundary validation for untrusted WebGPU/WGSL input, the `< 32`-step TDR raymarch cap, and Holographic 10D v2 (`HOLO` `0x0306`) primacy.

---

## 1. Cross-Stack GPU Bottleneck Summary

| Category | Status | Worst Offender(s) | Verification Note (2026-12-31 Rev 2) | Remaining Primary Fix |
|---|---|---|---|---|
| **Draw/Submit Granularity** | `🔴 OPEN` | `webizen-render::render_vertices` (`draw.rs:226-363`), `scene_preview.rs:225-385` | Untouched | Single batched per-frame vertex ring & `RenderPass` |
| **Compute Parallelism** | `🟡 PARTIAL` | `metal_lane/gpu.rs`, `ddgi_blend.wgsl`, `qmsh_v2_unpack.wgsl` | `metal_lane/gpu.rs` `@workgroup_size(256)` + **`ddgi_blend.wgsl` rewritten to `(8, 8, 1)` w/ shared rays (`✅`)!** | Pool argmax buffers/bind-group; fix `qmsh_v2_unpack` 32/64-lane |
| **Fragment / Blur Cost** | `🟡 PARTIAL` | `hud_glass_blur.wgsl`, `holographic.wgsl`, `holographic_standalone.wgsl` | Both `holographic*.wgsl` capped at `31u`; `standalone` + `spectral.wgsl` replaced 7× `pow`; **separable `hud_glass_blur_{horiz,vert}` added!** | Wire callers to `horiz`+`vert` + apron/uniform weights; unify `holographic*.wgsl` |
| **Memory Coalescing** | `🟡 PARTIAL` | `gemm_substrate.wgsl`, `ternary_gemm*.wgsl`, `f16_gemv.wgsl` | `f16_gemv` `unpack2x16float`; `ternary_gemm_2bit` word-load; **`ternary_gemm` byte-level 5-trit unpack!** | Swap `col=gid.x`/`row=gid.y` + 16×16 tiling in `gemm_substrate`; `var<workgroup>` `activations` |
| **Staging & Sync Stalls** | `🔴 OPEN` | `etalon-core` `StagingBuffer::new`, `etalon-wgsl-forge`, `readback.rs`, `picking_readback.rs` | Untouched | Fence-tracked bump staging ring + double-buffered `PollType::Poll` |
| **Caching & Descriptor Churn** | `🔴 OPEN` | Zero `prism::Module` cache, zero `ETALPLCH` wiring, `temporal/execute.rs`, `indirect_slab_hzb.rs` | Untouched (`etalon-core` `iterate_bitvec_indices` & `StatelessTracker` fixed!) | Device-scoped validated IR cache; wire `ETALPLCH`; cache bind groups per resize |
| **Cross-Repo Device Sharing** | `🟡 PARTIAL` | `Aether` (`42b9698` + `c91ad73`), `hypermedia` (`b91fdf30` + `6358af57`), `synth` (`b91fdf30` + `42b9698`) | `vibe-script/Cargo.lock` synced to `b91fdf30`! | Align remaining 3 repos onto `b91fdf3052fd`; reuse `try_shared_gpu()` in `WgpuRenderer::new` |

---

## 2. Updated Tracker & WASM Ring Fixes Landed
- `OPT-ET-13` (`✅`): `etalon-core/src/track/metadata.rs` — `iterate_bitvec_indices` now uses `trailing_zeros()` + `word &= word - 1`.
- `OPT-ET-17` (`✅`): `etalon-wasm/src/sab_ring.rs` — power-of-two assertion + `& self.header.mask()` replacing `% self.header.capacity`.
- `OPT-ET-18` (`✅`): `etalon-core/src/track/stateless.rs` — `Arc::ptr_eq(last, &resource)` fast skip on repeated binds.

## 3. Priority Remaining Open Work
1. `OPT-ET-04` (`P0`): Convert `hud_glass_blur.wgsl` to separable H+V (`867` → `34` loads/px).
2. `OPT-WR-01` (`P0`): Batch `webizen-render::render_vertices` into one per-frame vertex ring & `RenderPass`.
3. `OPT-ET-05` / `OPT-ET-07` (`P1`): Add `prism::Module` validation-preserving LRU cache and plumb `ETALPLCH` `PipelineCache`.
4. `OPT-ET-06` / `OPT-ET-10` (`P1`): Fence-tracked `StagingBuffer` ring, non-blocking `PollType::Poll` readback, and persistent HZB/temporal bind groups.
5. `OPT-ET-09` (`P1`): Fix `gemm_substrate.wgsl` inverted `(row, col)` coalescing + 16×16 tiling.
6. `OPT-ET-11` / `OPT-ET-16` (`P1–P2`): Fix `ddgi_blend.wgsl` (`8×8` + shared rays) and `qmsh_v2_unpack.wgsl` (32/64-lane packing).

> **Neuro-Symbolic Synthesis Integration:** Open items `OPT-ET-03`..`OPT-ET-12`, `OPT-ET-16`, and `OPT-WR-01` are scheduled and architected directly inside [`10-neuro-symbolic-shader-synthesis-plan.md`](10-neuro-symbolic-shader-synthesis-plan.md) (`NS-WP1` modular `.wesl` & ABI synthesis, `NS-WP2` Uniformity Lattice / SLM aliasing / `ETALPLCH` / staging ring, `NS-WP3` bounded E-Graph & `AnvilCapabilityProfile`, `NS-WP4` fused `.p64` kernels, `NS-WP5` `.hmc` cascade & visibility cohorts, `NS-WP6` checkpointed JVP/VJP adjoint IR).
