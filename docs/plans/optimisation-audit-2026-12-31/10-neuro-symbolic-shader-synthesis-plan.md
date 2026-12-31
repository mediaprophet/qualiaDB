# Neuro-Symbolic Physical & Compute Synthesis (v3.0) — Implementation Plan

**Plan Date:** 2026-12-31 · **Revision 5 (Wave 1–4 Complete — `NS-WP1`–`NS-WP6` All `ACCEPT` on `0.0.41.8`):** 2026-12-31  
**Verified Status:** `NS-WP1` (`etalon` `ea1aa120`, `qualiaDB` `8afb5e85`, `vibe-script` `e86b61e2`) · `NS-WP2` (`etalon` `5c77ca21`) · `NS-WP3` (`qualiaDB` `292ec8ff`, `etalon` `cd8f281c`) · `NS-WP4` (`etalon` `6369dc44` + `f3469750`, `qualiaDB` `dbf32d16` + `60bf0ba8`, `synth` `6ea66cf8`) · `NS-WP5` (`etalon` `10f54b07`, `Aether` `c15b1bbf`, `qualiaDB` `d008ce1c` + `14f095e8`) · `NS-WP6` (`etalon` `e085861f`, `qualiaDB` `420b8f93`, `synth` `889e890e`).  
**Canonical Path:** `docs/plans/optimisation-audit-2026-12-31/10-neuro-symbolic-shader-synthesis-plan.md`  
**Source Monograph:** [Semantic WGSL Generation & Neuro-Symbolic Shader Synthesis for QualiaDB & Etalon.md](research/Semantic%20WGSL%20Generation%20&%20Neuro-Symbolic%20Shader%20Synthesis%20for%20QualiaDB%20&%20Etalon.md) *(Monograph v3.0, `Abstract` + `§§1–9.2`)*  
**Target Repositories:** [`etalon`](file:///C:/github/etalon) (`etalon-wgsl-forge` → uplifted `etalon-forge`, `etalon-core`, `etalon-render`, `etalon-inference`) · [`qualiaDB`](file:///C:/github/qualiaDB) (`qualia-core-db`, `vibe`, `vibe-wasm`, `qualia-p64-scorer`) · [`synth`](file:///C:/github/synth) · [`hypermedia-production`](file:///C:/github/hypermedia-production) · [`Aether`](file:///C:/github/Aether) · [`vibe-script`](file:///C:/github/vibe-script) (`vibe-lsp`)  
**Navigation:** [← Master Index](README.md) · [CPU & Zero-Heap](01-cpu-memory-zero-heap-hotpaths.md) · [GPU & Etalon](02-gpu-etalon-rendering-compute.md) · [Storage & I/O](03-storage-io-containers.md) · [Cargo & Build](04-cargo-build-dependencies-binary-size.md) · [QualiaDB & VibeScript](05-repo-qualiadb-and-vibescript.md) · [Etalon](06-repo-etalon.md) · [Synth](08-repo-synth.md)

> **License & Architectural Invariants:** Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0. All work packages preserve `etalon-core`/`prism` safe-boundary validation for untrusted WebGPU/WGSL input, the 42 MiB `SlgArena` Sentinel Tier-1 zero-heap contract, the authoritative 48-byte `NQuin` ABI with 5-field XOR parity, `< 32`-step (`<= 31u`) TDR raymarch caps, Holographic 10D v2 (`HOLO` `0x0306`), `qualiaDB` §0-B directory-backed module limits (`< 500` LOC/file), and human-rights vocabulary.

---

## 1. Executive Overview & Optimisation Audit Synergy Matrix

Rather than building a parallel shader compiler, this plan **extends existing foundations** in `etalon-wgsl-forge` (uplifted as `etalon-forge` with `etalon_wgsl_forge` compatibility re-export), `qualia-core-db/src/wgsl_forge`, `crates/vibe`, `vibe-lsp`, `qualia-p64-scorer`, and `anvil-core`/`anvil-gpu` to close the host–driver compiler gap across all five coupled physical/neural containers (`.emf`, `.m64`, `.qac`, `.10d`, `.p64`) orchestrated by `.q42` knowledge graphs and `.hmc` spatial capsules.

Executing the 6 Work Packages (`NS-WP1`..`NS-WP6`) directly resolves, migrates, or supersedes **14 open/partial findings** from the Revision 3 Optimisation Audit:

| Work Package | Monograph Phase | Audit Findings Resolved / Superseded | Primary Outcome |
|---|---|---|---|
| **`NS-WP1`** | Phase 1: Single-Source ABI & Modular `.wesl` | `OPT-ET-03` *(dedup)*, `OPT-ET-04` *(migrate new separable `horiz`/`vert` + apron)*, `OPT-ET-08` *(remaining)*, `OPT-ET-11` *(migrate new `8×8` `ddgi_blend.wgsl`)*, `OPT-ET-16`, `OPT-BLD-01` *(prereq)*, `OPT-VS-02` *(LSP `.wesl`/`aura`)* | Generated `#[repr(C)]` + WGSL §14.4.1 structs + `BindGroupLayoutDescriptor`; unified `.wesl` leaf packages; dual CPU/GPU `cargo test` parity harness; `wgsl-analyzer` / `vibe-lsp` integration |
| **`NS-WP2`** | Phase 2: `etalon-forge` Arena Linker & Native Fast Paths | `OPT-ET-05`, `OPT-ET-06`, `OPT-ET-07`, `OPT-ET-10` | `etalon-forge` uplift, Uniformity Lattice auto-lower, barrier-interval SLM aliasing, `@location` packing, zero-parse IR→SPIR-V/MSL/DXIL/PTX/NPU, BLAKE3 canonical cache, `ETALPLCH` `PipelineCache`, 4-Tier Specialization Matrix |
| **`NS-WP3`** | Phase 3: `.q42` `ShEx`/`SHACL`/PROV Verifier & E-Graph | `OPT-QDB-01` *(prereq)*, `OPT-ET-09` *(algebraic fusion)* | 3-stage `ShEx → N3Logic → SHACL` SI-unit/frame/membrane/PROV gate, coupled `.emf`/`.m64`/`.qac`/`.10d` + `.p64` surrogate lowering, `#![no_std]` `AnvilCapabilityProfile`, bounded `EGraphArena` over `production_ir::rewrites` |
| **`NS-WP4`** | Phase 4: Bidirectional LLM, RLVR/GRPO/RLOO & `.p64` | `OPT-QDB-10g`, `OPT-ET-09` *(remaining GEMM)*, `OPT-ET-12`, `OPT-VIBE-03` | Dual-Phase Cascaded `.q42` decode (10×–30× token compression), persistent `.q42` working-memory offload, microsecond 4-Rung RLVR (`GRPO` & `RLOO`) Reward Ladder, fused INT4/INT8/FP8 + `subgroupMatrixMultiplyAccumulate` + O-LoRA `.p64` kernels |
| **`NS-WP5`** | Phase 5: `.hmc` Spatial Styling Cascade & Poet Loop | `OPT-WR-01` *(visibility cohort batching)*, `OPT-ET-10` *(bindless Tier 3)* | Hierarchical `.hmc` cascade (`ACEScg` + `AgX`), SHACL Shadow-Boundary Membrane, OpenPBR 1.1/1.2 slabs, coupled `aura`/`pulse`, relational puppeteer selectors, visibility-buffer binning, Bounded Stylistic Lenses, Two-Speed Poet Live Polish |
| **`NS-WP6`** | Phase 6: Adjoint IR, Inverse Polish & Sandbox | `OPT-ET-01` / `OPT-ET-02` *(runtime synergy)* | Checkpointed JVP/VJP arena Adjoint IR (VGPR-budgeted recomputation), Inverse Semantic Polish (`∂Loss/∂aura`) & world-model `∂State/∂Action`, deterministic `.hmc` VibeScript quotas + Dublin Core/W3C PROV headers |

```mermaid
flowchart TB
    Q42[".q42 Knowledge Graph (48 B NQuin, 5-field parity, DC/PROV)"]
    MEM["NS-WP4: Persistent .q42 Working Memory Offload"]
    SHACL["NS-WP3: ShEx -> N3Logic -> SHACL (SI Units / Frames / .hmc Membrane)"]
    ANVIL["NS-WP3: Anvil #![no_std] Capability Profile"]
    HMC["NS-WP5: .hmc Cascade (ACEScg/AgX) + aura/pulse + OpenPBR + Lenses"]
    FORGE["NS-WP2/3: etalon-forge Arena IR + E-Graph + Uniformity Lattice + SLM Alias"]
    ABI["NS-WP1: Single-Source ABI + Poet .wesl Leaves + Dual CPU/GPU Tests + LSP"]
    VIS["NS-WP5: Visibility Buffer (instance, prim, mat) + Cohort Compute"]
    ADJ["NS-WP6: Checkpointed Adjoint IR (JVP/VJP) & Inverse Polish"]
    NATIVE["Zero-Parse Native Fast Path (SPIR-V / MSL / DXIL / PTX / Anvil NPU)"]
    WASM["WebGPU Target (WGSL / WESL <= 1.2-1.5 MiB Compactor)"]
    LLM["NS-WP4: Synth Cascaded Decode (10x-30x) + 4-Rung RLVR (GRPO/RLOO, .p64)"]

    Q42 <--> MEM
    MEM <--> LLM
    Q42 --> SHACL
    HMC --> SHACL
    SHACL --> FORGE
    ABI --> FORGE
    ANVIL --> FORGE
    FORGE --> NATIVE
    FORGE --> WASM
    FORGE --> VIS
    FORGE --> ADJ
    ADJ -->|"dLoss/daura & dState/dAction"| LLM
    LLM -->|"Q42 mutations"| Q42
    SHACL -.->|"Rung 1"| LLM
    FORGE -.->|"Rungs 2-3"| LLM
    NATIVE -.->|"Rung 4 + telemetry"| LLM
```

---

## 2. Verified Codebase Baseline vs. Net-New Gap Inventory

Build directly on verified existing infrastructure (do not duplicate):

| Subsystem | Already Exists in Repo (Extend, Do Not Duplicate) | Net-New Gap to Implement |
|---|---|---|
| **ABI, Layout & CPU/GPU Parity** | [layout_verifier.rs](file:///C:/github/etalon/crates/etalon-wgsl-forge/src/layout_verifier.rs) (`verify_wgsl_struct_layout` over `prism::proc::Layouter`), [semantic_capsules/mod.rs](file:///C:/github/etalon/crates/etalon-wgsl-forge/src/semantic_capsules/mod.rs) (`Matter64Record`, `EmfWaveState`, `CohortDescriptor`, `FluidPressureField`, `InstructiveDirectionEnvelope`) | Code generator emitting matching Rust `#[repr(C)]`, WGSL §14.4.1 structs, `BindGroupLayoutDescriptor`, and dual CPU/GPU `cargo test` parity harness (`NS-WP1`) |
| **Modular WESL, LSP & Leaf Kernels** | [wesl_linker.rs](file:///C:/github/etalon/crates/etalon-wgsl-forge/src/wesl_linker.rs) (`WeslModuleRegistry`, `validate_linked_multi_backend`), `src/wesl_triads/` (16 `.wesl` files), `src/wesl_stdlib/`, `vibe-lsp` (`LineIndex`, `DEFAULT_COMPLETIONS`) | Migrate consolidated `holographic` (`31u`), newly added separable `hud_glass_blur_{horiz,vert}` + apron, newly optimized `(8,8,1)` `ddgi_blend`, and packed `qmsh_v2_unpack` into `.wesl`; add `wgsl-analyzer`/`vibe-lsp` `.wesl` + `aura`/`pulse` tooling (`NS-WP1`) |
| **Safe Effect Graph, IR & Forge Identity** | [certified_wesl_graph.rs](file:///C:/github/etalon/crates/etalon-wgsl-forge/src/certified_wesl_graph.rs), [production_ir/contract.rs](file:///C:/github/etalon/crates/etalon-wgsl-forge/src/production_ir/contract.rs) (`PhysicalUnit`, `Effects`, `ProductionContract`), [production_ir/rewrites.rs](file:///C:/github/etalon/crates/etalon-wgsl-forge/src/production_ir/rewrites.rs) (`RewriteRequest`, `apply_guarded`) | Uplift `etalon-wgsl-forge` → `etalon-forge` (compat alias); expand `PhysicalUnit` to full SI exponents; add Uniformity Lattice, SLM aliasing, `@location` packing, zero-parse native backends incl. NPU (`NS-WP2`), and bounded `EGraphArena` (`NS-WP3`) |
| **Backend Emission & Caching** | `src/emit/` & `src/numerical/emit/` (WGSL, HLSL/DXC, MSL, CUDA/PTX, SPIR-V), `ETALFORG` `cache.rs`, `etalon-core/src/pipeline_cache.rs` (`ETALPLCH`) | Device-scoped validated `prism::Module` / HAL cache (`OPT-ET-05`), `ETALPLCH` plumbing (`OPT-ET-07`), and `CacheKey = BLAKE3(CanonicalIR \|\| Hash(AnvilCapabilityProfile))` (`NS-WP2`) |
| **`.q42` Bridge, `ShEx`/SHACL/PROV & Anvil** | [q42_bridge.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/wgsl_forge/ir/q42_bridge.rs) (`ComputeGraph` ↔ 48 B `NQuin`, opcodes `0x10..0x1F`), `anvil-core`/`anvil-gpu` (`rev = "821d20ff1488"`), [shacl_compiler.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/query/shacl_compiler.rs) | 3-stage `ShEx → N3Logic → SHACL` SI/frame/membrane + `dcterms:*`/`prov:*` gate, coupled `.emf` (Stokes)/`.m64` (Sellmeier/Cauchy)/`.qac`/`.10d`/`.p64` lowering, `#![no_std]` `AnvilCapabilityProfile` (`NS-WP3`) |
| **RLVR Scoring & `.p64` Inference** | [qualia-p64-scorer/src/lib.rs](file:///C:/github/qualiaDB/crates/qualia-p64-scorer/src/lib.rs) (dup token list removed), `etalon-inference` (`weight_cache` `Arc`, `256`-lane argmax, `weights/parallel.rs`), `f16_gemv` (`unpack2x16float`), `ternary_gemm{,_2bit}` (word/byte unpack) | Cascaded `.q42` decode, persistent `.q42` working memory offload, 4-Rung RLVR (`GRPO`/`RLOO`) ladder, `subgroupMatrixMultiplyAccumulate` + fused INT4/INT8/FP8 + O-LoRA kernels (`NS-WP4`) |
| **VibeScript `aura` / `pulse` & Spatial Styling** | [bind/dispatch.rs](file:///C:/github/qualiaDB/crates/vibe/src/bind/dispatch.rs#L75-L92) (`aura.validate`, `pulse.publish`), `crates/vibe/src/animation/` (`direction aura\|pulse`), `eval_router.rs` (`builtin_providers()` `OnceLock`) | `.hmc` cascade (`ACEScg` + `AgX`), SHACL Shadow-Boundary Membrane, OpenPBR 1.1/1.2 slab stack, cohort puppeteer selectors + SDF spatial index, visibility-buffer binning, Bounded Stylistic Lenses, Poet Two-Speed Live Polish (`NS-WP5`) |
| **Automatic Differentiation** | `etalon-wgsl-forge/src/wesl_sota/visbuffer_autodiff.rs` (analytical reverse-mode Cook-Torrance BRDF) | General arena-IR forward (JVP) & reverse (VJP) passes with VGPR-pressure recomputation checkpoints + Inverse Semantic Polish + `.hmc` sandbox quotas (`NS-WP6`) |

### Authoritative 48-Byte `NQuin` ABI Reconciliation Note
Monograph §3.1 shows conceptual fields `(subject, predicate, object, context, certainty, time)`. QualiaDB's **authoritative 48-byte ABI** ([lib.rs](file:///C:/github/qualiaDB/crates/qualia-core-db/src/lib.rs#L1131-L1161)) MUST remain unchanged:
- `subject`, `predicate`, `object`, `context` (`4 × u64`)
- `metadata` (`u64`: `[61..62]` routing lane, `[32..60]` 29-bit Lamport clock, `[0..31]` modality/certainty/expiry payload)
- `parity` (`u64`: **5-field XOR** `subject ^ predicate ^ object ^ context ^ metadata`, unified under `OPT-QDB-01`)

Full-precision sensor variance/uncertainty and microsecond simulation epochs attach as companion `q42:*` / `prov:*` `NQuin` records sharing the node `subject` rather than modifying the 48-byte wire struct.

---

## 3. Six-Phase Engineering Work Packages (`NS-WP1`..`NS-WP6`)

All new modules follow `qualiaDB` §0-B: directory-backed libraries (`< 500` LOC/file) and zero-heap Tier-1 hot paths where touching `SlgArena` or GPU/WASM ABIs.

### `NS-WP1` (Phase 1) — Single-Source ABI Generator, Modular `.wesl` Leaves, Dual CPU/GPU Harness & LSP Tooling
- **Goal:** Eliminate manual Rust↔WGSL §14.4.1 padding drift, consolidate `.wgsl` kernels into verified `.wesl` leaves, verify CPU/GPU algorithmic parity under `cargo test`, and wire `.wesl` / `aura` / `pulse` editor tooling.
- **Target Module Paths:**
  - `C:\github\etalon\crates\etalon-wgsl-forge\src\abi_synthesis\{mod.rs, schema.rs, rust_emit.rs, wgsl_emit.rs, bind_layout.rs, cpu_gpu_parity.rs}`
  - `C:\github\etalon\crates\etalon-wgsl-forge\src\wesl_stdlib\{holographic.wesl, glass_blur_separable.wesl, ddgi_blend.wesl, qmsh_v2_unpack.wesl}`
  - `C:\github\vibe-script\crates\vibe-lsp\src\wesl_intel.rs` (complementing `wgsl-analyzer` diagnostics for `.wesl` imports, `@if` flags, and `aura`/`pulse` directives)
- **Core Types:** `AbiStructSchema`, `AbiField`, `AbiScalarOrVec` (`F32`, `F16`, `Vec3F32`, `Vec2F16`, `Snorm10_10_10_2`), `EmittedAbiBundle { rust_src, wgsl_src, bind_group_layout_desc }`, `ParityHarnessCase`.
- **Audit Findings Resolved:** `OPT-ET-03` (dedup `holographic*.wgsl`), `OPT-ET-04` (promote Rev 3 separable `hud_glass_blur_{horiz,vert}` with `var<workgroup>` apron + uniform Gaussian weights), `OPT-ET-08` (`holographic.wgsl` `pow`/Voronoi + `@interpolate(flat)`), `OPT-ET-11` (migrate newly optimized Rev 3 `8×8` `ddgi_blend.wgsl`), `OPT-ET-16` (`qmsh_v2_unpack.wgsl` 32/64-lane packing), `OPT-VS-02` (LSP `.wesl` integration).
- **Engineering Tasks:**
  1. `OPT-BLD-01` prerequisite **COMPLETE & COMMITTED (Rev 4):** `qualiaDB` (`50aa44d46`), `etalon` (`25eabc9567dc`), `hypermedia-production` (`bc2e813cf276`), `synth` (`05eadcf1`), `Aether` (`54813346013d`), and `vibe-script` (`883dd09`) now share one canonical `etalon` revision (`25eabc9567dc`), unblocking immediate `NS-WP1` execution.
  2. Implement `AbiStructSchema` lowering enforcing WGSL §14.4.1 (`vec3<f32>` 16 B align / 12 B size, nested uniform 16 B rounding, 16 B array stride). Emit matching `#[repr(C, align(16))]` Rust structs, WGSL structs with explicit `_pad*` fields, and `BindGroupLayoutDescriptor`.
  3. Cross-check every schema automatically via `layout_verifier::verify_wgsl_struct_layout` (`prism::proc::Layouter`) inside CI tests.
  4. Migrate `semantic_capsules` frozen ABI records (`Matter64Record`, `EmfWaveState`, `CohortDescriptor`, `FluidPressureField`, `InstructiveDirectionEnvelope`) to declare/verify via `AbiStructSchema`.
  5. Build `cpu_gpu_parity.rs` (`wgsl-rs`-style dual-target execution) running identical leaf-kernel math under CPU `cargo test` and GPU oracle tolerances.
  6. Consolidate `holographic.wgsl` + `holographic_standalone.wgsl` into one parameterized `wesl_stdlib::holographic` module strictly enforcing `max_steps <= 31u`, guarding `proc_voronoi_f1_3d`, replacing `pow(d, 2.0)` with `d * d` (matching Rev 3 `spectral.wgsl`), and hoisting `prim_type`/`r` to `@interpolate(flat)`.
  7. Promote the Rev 3 separable `hud_glass_blur_{horiz,vert}` (adding `var<workgroup>` tile aprons + uniform-precomputed Gaussian weights), Rev 3 `8×8` `ddgi_blend`, and 32/64-lane `qmsh_v2_unpack` into `wesl_stdlib`.
  8. Wire `.wesl` import / `@if` / `aura` / `pulse` completion, hover, and diagnostic forwarding in `vibe-lsp/src/wesl_intel.rs` (interoperating cleanly with `wgsl-analyzer` and `wesl-rs` linking).
- **Verification Gate:** CI test running `WeslModuleRegistry::link` + `validate_linked_multi_backend` across WGSL, SPIR-V, and GLSL ES 300, zero ABI layout mismatches, `max_steps <= 31u` assertion, and CPU/GPU leaf parity pass.

### `NS-WP2` (Phase 2) — `etalon-forge` Uplift, Arena Linker, Uniformity Lattice, SLM Aliasing, 4-Tier Specialization & Zero-Parse Native Fast Paths
- **Goal:** Uplift `etalon-wgsl-forge` as `etalon-forge`, eliminate WGSL text re-parsing on native targets (incl. NPU lowering), auto-repair divergent-branch uniformity errors, alias SLM slabs, and unify pipeline/staging caches.
- **Target Module Paths:**
  - `C:\github\etalon\crates\etalon-wgsl-forge\src\arena_passes\{mod.rs, uniformity_lattice.rs, slm_aliasing.rs, interpolator_pack.rs, canonical_hash.rs, source_map.rs}`
  - `C:\github\etalon\crates\etalon-wgsl-forge\src\emit\anvil_npu.rs` (Anvil NPU tensor-graph lowering alongside `SPIR-V`/`MSL`/`DXIL`/`CUDA PTX`)
  - `C:\github\etalon\crates\etalon-core\src\device\{resource.rs, stage_compiler.rs, queue.rs}` (caches & staging ring)
- **Core Types:** `UniformityLevel { Uniform, SubgroupUniform, Varying }`, `SlmLifetimeInterval { var_id, first_use, last_use, barrier_epoch }`, `CanonicalCacheKey([u8; 32])`, `SpecializationTier { Tier1DynamicUniform, Tier2OverrideConst, Tier3BindlessTable, Tier4StructuralAst }`, `DebugSourceMap`.
- **Audit Findings Resolved:** `OPT-ET-05` (validated `prism::Module` / HAL cache), `OPT-ET-06` (`StagingBuffer` bump ring + lock ordering), `OPT-ET-07` (`ETALPLCH` `PipelineCache`), `OPT-ET-10` (persistent bind groups & non-blocking readback).
- **Engineering Tasks:**
  1. Expose `etalon-forge` crate identity / workspace alias over `etalon-wgsl-forge` while preserving `etalon_wgsl_forge` compatibility re-exports. Keep **zero modifications to core `prism::Expression` or `prism::TypeInner` enums** (`§8.6` modular pass side-tables).
  2. Implement `uniformity_lattice.rs` tracking `Uniform < SubgroupUniform < Varying` across CFG blocks; auto-transform non-uniform `textureSample()` into hoisted `dpdx`/`dpdy` + `textureSampleGrad()` or explicit `textureSampleLevel()`.
  3. Implement `slm_aliasing.rs` computing callgraph-aware barrier-separated lifetimes (`Offset(Phase_B) = 0` when `Lifetime(Phase_A) ∩ Lifetime(Phase_B) = ∅`) keeping total SLM within 16–32 KB device limits.
  4. Implement `interpolator_pack.rs` pruning unused fragment inputs and packing surviving `@location(n)` pairs into `vec2<f16>` / `snorm10-10-10-2` where precision permits.
  5. Implement `canonical_hash.rs` alpha-normalizing SSA IDs after dead-code compaction and computing `BLAKE3(CanonicalIR(Module) || Hash(AnvilCapabilityProfile))`.
  6. Bypass WGSL text emission on native targets: pass compacted in-memory `prism::Module` directly to `SPIR-V`, `MSL`, `DXIL`, `CUDA PTX`, and `Anvil NPU` emitters (`forge::back::wgsl` reserved strictly for WASM/debug). Maintain bidirectional `DebugSourceMap` (`Handle<Expression>` ↔ `NQuin` / Poet symbol) + `@diagnostic` annotations + `insert_debug_marker` scopes.
  7. Wire `etalon-core` device-scoped LRU cache for `Arc<ValidatedPrismModule>` (`OPT-ET-05`), `ETALPLCH` `PipelineCache` (`OPT-ET-07`), and `PendingWrites` fence-tracked 4–16 MiB staging ring (`OPT-ET-06`) backing Tier 1 uniform updates.
  8. Implement the **4-Tier Specialization Matrix** dispatcher: Tier 1 (`write_buffer` uniforms), Tier 2 (`override` constants), Tier 3 (bindless material tables), Tier 4 (async background worker pool with instant Tier 3 bindless ubershader fallback — zero main-thread PSO hitching).
- **Verification Gate:** Zero driver uniformity rejections on divergent-branch fuzz suite; SLM usage ≤ 16 KB/32 KB target caps; cache-hit native pipeline creation skips parse/validate/text-emit entirely; RenderDoc/PIX debug markers map back to Poet/`NQuin` IDs.

### `NS-WP3` (Phase 3) — 3-Stage `.q42` (`ShEx → N3Logic → SHACL`/PROV) Verifier, 5-Container Coupled Lowering & Anvil-Guided E-Graph
- **Goal:** Enforce dimensional, frame, epistemic provenance, and isolation axioms before IR allocation; fold coupled `.emf`/`.m64`/`.qac`/`.10d`/`.p64` physics; and eliminate compiler phase ordering via bounded equality saturation.
- **Target Module Paths:**
  - `C:\github\qualiaDB\crates\qualia-core-db\src\wgsl_forge\ontological_verify\{mod.rs, shex_hmc_gate.rs, si_units.rs, coord_frames.rs, prov_dc_gate.rs, hmc_isolation.rs, n3_specialize.rs}`
  - `C:\github\etalon\crates\etalon-wgsl-forge\src\anvil_profile.rs` (`#![no_std]` bridge over `anvil-core`/`anvil-gpu`)
  - `C:\github\etalon\crates\etalon-wgsl-forge\src\egraph\{mod.rs, arena.rs, rules_algebra.rs, rules_optics.rs, cost_extract.rs}`
- **Core Types:** Extend `production_ir::contract::PhysicalUnit` with SI exponents `[m, kg, s, A, K, mol, cd, sr, nm]` (covering radiance `W·sr⁻¹·m⁻²·nm⁻¹`, irradiance, heat flux, acoustic impedance); `CoordFrame { WorldSpace, ViewSpace, TangentSpace, GeocentricECEF }`; `AnvilCapabilityProfile { subgroup_width, has_subgroup_matrix, has_coopmat, has_f16, slm_bytes, tbdr_tile_budget }`; `EGraphArena` (bounded fixed capacity); `InstructionWeightBudget` (32–64 KB L1 I-cache guard).
- **Audit Findings Resolved:** Builds directly on `OPT-QDB-01` (5-field `NQuin` parity) and extends `production_ir::rewrites` legality guards (`fp_reassoc`, `fma_contract`).
- **Engineering Tasks:**
  1. Implement the 3-stage **`ShEx → N3Logic → SHACL`** gate in `ontological_verify` (zero-heap Tier-1 Sentinel compliant):
     - **ShEx (`shex_hmc_gate.rs`):** cyclic/streaming `.hmc` shape pruning & port-contract validation.
     - **SI Units & Frames (`si_units.rs`, `coord_frames.rs`):** reject invalid dimensional sums and missing frame transforms before IR allocation.
     - **Provenance & Licensing (`prov_dc_gate.rs`):** verify **Dublin Core (`dcterms:*`) + W3C PROV (`prov:*`)** origin, model-weight checkpoint, and license constraints across composite `.hmc` graphs.
     - **Container Isolation (`hmc_isolation.rs`):** block untrusted `.hmc` requests for scene depth, out-of-scope buffers, or unbounded loops.
  2. Implement `n3_specialize.rs` coupled multi-physics lowering across **all 5 physical/neural containers**:
     - **`.emf`:** continuous multi-band spectral radiance + **Stokes-vector `[S0, S1, S2, S3]` polarization states & coherent phase relationships** across dielectric interfaces; collapses to static scalar evaluations under monochromatic/narrowband N3Logic axioms.
     - **`.m64`:** **Sellmeier & Cauchy complex index-of-refraction dispersion** ($n(\lambda) + i\kappa(\lambda)$) + differential solar thermal absorption (dark matte alloys vs reflective dielectric coatings) in unified optical+thermal passes.
     - **`.qac`:** **wave-equation boundary parameters, frequency-dependent absorption lattices, and spatial impulse response fields** coupled directly to scene boundaries & `.m64` densities.
     - **`.10d`:** **dequantized high-order spatial derivatives, strain tensors, spatial curvature, and 10D phase-space trajectories** (`HOLO` `0x0306`) with bit-packed stream SIMD slice unpacking.
     - **`.p64` On-Chip Surrogate Inlining (Tier 4):** inline compact `.p64` neural weight cartridges (small MLPs / low-rank adapters) directly inside surface/volumetric shaders to evaluate learned **non-exponential volumetric transmittance** and **high-frequency BRDF lobes** on-chip.
  3. Define `#![no_std]` `AnvilCapabilityProfile` bridging `anvil-gpu` attestation (`subgroupAdd`, `subgroupBallot`, `subgroupBroadcast`, `subgroupMatrixMultiplyAccumulate`, `enable f16;` → `vec4<f16>`, TBDR SLM budgeting).
  4. Implement bounded `EGraphArena` reusing `production_ir::rewrites::{ArithmeticModel, AssumptionKind}` legality gates: associative matrix-chain re-association, Fresnel/Schlick/trig relations, and spectral/tensor quadrature folding into FMA.
  5. Score extracted DAGs using Anvil's hardware cost model (VGPR pressure, native `f16`, SLM latency, **Instruction Weight Unit cap guarding 32–64 KB L1 I-cache** — inhibiting inlining, preserving subroutines, and falling back to Tier 2 `override` dynamic loops when oversized, `§8.4`). Keep WASM `wesl-rs` + arena compactor footprint **`<= 1.2–1.5 MiB`** with AOT/edge offload for heavy e-graph passes (`§8.5`).
- **Verification Gate:** Reject tests for radiance+dimensionless sum, `WorldSpace`+`ViewSpace` add, missing `dcterms`/`prov` metadata, and rogue `.hmc` scene-depth read; deterministic e-graph termination with identical BLAKE3 canonical hashes across runs; WASM compactor size ≤ 1.5 MiB.

### `NS-WP4` (Phase 4) — Bidirectional LLM Acceleration, Persistent `.q42` Working Memory, 4-Rung RLVR (`GRPO`/`RLOO`) & Fused `.p64` Kernels
- **Goal:** Achieve 10×–30× token compression for Synth agents, offload spatial working memory to `.q42`, replace sparse GPU-rollout rewards with deterministic microsecond RLVR feedback (`GRPO` and `RLOO`), and specialize local `.p64` inference kernels.
- **Target Module Paths:**
  - `C:\github\qualiaDB\crates\qualia-core-db\src\inference\cascaded_q42_decode\{mod.rs, draft_parse.rs, shacl_repair.rs}`
  - `C:\github\qualiaDB\crates\qualia-core-db\src\inference\q42_working_memory\{mod.rs, entity_store.rs, mcp_bridge.rs}` *(§4.5 persistent working memory offload)*
  - `C:\github\qualiaDB\crates\qualia-p64-scorer\src\rlvr_ladder\{mod.rs, rung1_shacl.rs, rung2_uniformity.rs, rung3_sol_cost.rs, rung4_oracle.rs, policy_hooks.rs}` (`#![no_std]` core; `GRPO` & `RLOO` adapters)
  - `C:\github\etalon\crates\etalon-wgsl-forge\src\numerical\p64_fused\{mod.rs, dequant_matmul.rs, flash_attn_kv.rs, fused_olora.rs}`
- **Audit Findings Resolved:** `OPT-QDB-10g` (replaces redundant comment-strip token loops), `OPT-ET-09` (remaining `gemm_substrate.wgsl` coalescing + `var<workgroup>` `activations`; `f16_gemv`, `ternary_gemm`, and `ternary_gemm_2bit` already upgraded in Rev 3!), `OPT-ET-12` (fused quant dot over mmap slices, model-sized `ParallelScratch`), `OPT-VIBE-03` (typed slice ABI fast paths over `builtin_providers()`).
- **Engineering Tasks:**
  1. Implement Dual-Phase Cascaded Decoding (`synth` + `qualia-core-db`): fast unconstrained draft emission of `.q42` `NQuin` / VibeScript mutations first, invoking localized grammar/SHACL repair strictly on invalid sub-graphs.
  2. Implement `q42_working_memory/` (`§4.5`): persistent MCP/host query+mutation bridge offloading multi-turn spatial entity state, reference frames, and physical invariants into `.q42` to prevent attention-window saturation and spatial entity drift.
  3. Implement the deterministic 4-Rung Reward Ladder inside `qualia-p64-scorer` supporting both **GRPO** and **RLOO**:
     - **Rung 1 (μs):** SHACL SI unit, frame, and conservation diagnostics.
     - **Rung 2 (μs):** `etalon-forge` arena type, Uniformity Lattice, and `.hmc` isolation validation.
     - **Rung 3 (μs, static):** Anvil-attested speed-of-light cost (VGPR pressure, SLM bank conflicts, I-cache line estimate, memory stall score) without GPU dispatch.
     - **Rung 4:** Analytical reference kernel & energy-reciprocity oracle alignment.
  4. Synthesize hardware-specialized `.p64` inference kernels driven by `AnvilCapabilityProfile`: register-fused INT4/INT8/FP8 dequant-matmul (plus Rev 3 byte/word ternary unpack & `unpack2x16float`), SLM-tiled FlashAttention KV-cache gather using `subgroupBroadcast` + **`subgroupMatrixMultiplyAccumulate`**, and single-pass fused base + O-LoRA adapter pass.
  5. Record observed execution timings and Joules-per-token back into `.q42` as `NQuin` telemetry (`urn:qualia:etalon:eval:*` extending `q42_bridge.rs`) to warm-start future `EGraphArena` cost extraction.
- **Verification Gate:** Benchmark raw WGSL prompting vs `.q42` mutation prompting verifying 10×–30× token compression & Pass@1 lift; Rungs 1–3 < 1 ms deterministic; multi-turn entity consistency test over `.q42` working memory; tok/s & J/tok improvement on fused `.p64` kernels.

### `NS-WP5` (Phase 5) — Ontological Spatial Styling Cascade (`.hmc`), OpenPBR Slabs, Visibility Buffers, Puppeteer Selectors & Poet Two-Speed Live Polish
- **Goal:** Solve the "pre-CSS spatial browser" composition problem so untrusted third-party `.hmc` capsules harmonize radiometrically under `ACEScg` + `AgX` without magic floats, exposure clashes, or PSO hitching.
- **Target Module Paths:**
  - `C:\github\qualiaDB\crates\vibe\src\spatial_styling\{mod.rs, cascade.rs, shadow_membrane.rs, openpbr_slabs.rs, aura_lowering.rs, puppeteer_selectors.rs, spatial_index.rs, lenses.rs}`
  - `C:\github\qualiaDB\crates\qualia-core-db\src\render\gpu\visibility_cohorts.rs`
  - `C:\github\Aether` / Poet Two-Speed scrubbing hooks (paired with `refract` `QuinSlot` fast paths)
- **Core Types:** `HmcStyleScope { RootWorld, RegionRoom, NestedObject }`, `ColorimetricContract { working_space: ACEScg, display_transform: AgX, peak_nits }`, `ShadowMembranePortContract`, `SpecificityKey { explicit_id, cohort_class, inherited_cascade, prov_timestamp }`, `VisibilityPayload { instance_id, primitive_id, material_id }`, `OpenPbrSlabStack`, `StylisticLensPhase { PreScatter, PostRadiometric, DisplayReferred }`, `PolishSpeed { Speed1LiveUniform, Speed2SealedCompaction }`.
- **Audit Findings Resolved:** Aligns with `OPT-WR-01` (batched rendering), `OPT-ET-10` (bindless Tier 3 stability), and `OPT-VIBE-01`/`02` (lean VibeScript runtime).
- **Engineering Tasks:**
  1. Implement top-down `.hmc` environmental cascade (`Root World/Biome` → `Region/Room` → `Nested Object`) with root **`ACEScg` linear working space + `AgX` display-referred tone-mapping & peak-nit ceiling**, gated by **SHACL Shadow-Boundary Membrane** port contracts (e.g., propagate acoustics while blocking outdoor rain).
  2. Enforce deterministic specificity ladder: `Element ID > Cohort Class > Inherited Cascade`, breaking ties by cryptographically signed W3C PROV timestamps (`§8.7`).
  3. Build `openpbr_slabs.rs` modeling energy-conserving **MaterialX 1.39+ / OpenPBR 1.1/1.2** layered slabs (diffuse, dielectric microfacets, conductive reflection, specular coat, transmission, subsurface scattering, volumetric absorption, fuzz).
  4. Lower coupled `aura`/`pulse` directives via N3Logic + `.m64` slab rules:
     - **Moisture coupling:** `aura surface.moisture = 0.82` simultaneously lowers to (a) substrate pore darkening, (b) `IOR ≈ 1.333` liquid dielectric top-coat, (c) micro-normal damping, (d) increased heat capacity/evaporative cooling.
     - **Radiometric lock:** shared `.emf` solar-sky tensor locks sky, Rayleigh/Mie aerosol mist, and water reflection roughness coherently across diurnal/weather transitions.
  5. Implement `spatial_index.rs` + relational cohort puppeteer selectors (`select [ ?entity a bio:Flora ; bio:branch_diameter ?d ] where { ?d < 0.015 } apply aura { ... }`, `spatial:distance_to(env:WaterSurface)`, `?rock.cavity`, `wicking_gradient(smoothstep(...))`, `contact_foam(env:WaveEnergy, ...)`, `wind_flutter(frequency, spatial_noise(?entity))`, `subsurface_transmittance(red_edge_boost, thickness)`).
  6. Implement **Visibility Buffers & Compute Material Binning** (`visibility_cohorts.rs`, `§2.5`/`§7.3`): lightweight geometry rasterization writes packed `(instance_id, primitive_id, material_id)`, restricting geometry PSOs to **`O(VertexFormats)`**; spatial tile compute passes bin active pixels by material ID and dispatch `CohortDescriptor`-backed shading/kinematics.
  7. Implement **Bounded Stylistic Lenses** at three typed hooks: `PreScatter` (normals/incidence), `PostRadiometric` (SHACL ceiling enforcing outgoing ≤ incident flux), and `DisplayReferred` (downstream of exposure contract).
  8. Wire the **Two-Speed Live Polish Loop** in Poet: *Speed 1* maps scrubbed `aura` values to Tier 1 uniforms / Tier 2 overrides (`60–120 Hz`, zero recompilation); *Speed 2* freezes constants on `.hmc` seal and invokes `NS-WP3` e-graph compaction.
- **Verification Gate:** Cross-container fuzz test verifying indoor museum `.hmc` blocks parent rain while inheriting ambient acoustics; rogue `.hmc` cannot override `ACEScg`/`AgX` contract, leak unbounded bloom, or violate SHACL energy ceilings; visibility pass maintains `O(VertexFormats)` PSO count.

### `NS-WP6` (Phase 6) — First-Class Arena Adjoint IR (Checkpointed JVP/VJP), Inverse Semantic Polish & Bounded `.hmc` Sandbox
- **Goal:** Enable register-safe inverse rendering, differentiable world-model grounding for Synth agents, and compile-time sandboxed third-party `.hmc` VibeScript execution with embedded DC/PROV headers.
- **Target Module Paths:**
  - `C:\github\etalon\crates\etalon-wgsl-forge\src\autodiff\{mod.rs, jvp.rs, vjp.rs, register_checkpoint.rs}` (generalizing `wesl_sota::visbuffer_autodiff`)
  - `C:\github\synth\src\inverse_polish\{mod.rs, loss_moments.rs, vibe_delta_emit.rs}`
  - `C:\github\qualiaDB\crates\vibe\src\sandbox\hmc_limits.rs`
- **Core Types:** `AdjointMode { ForwardJvp, ReverseVjp }`, `CheckpointPlan { recompute_nodes, max_vgpr_budget }`, `AuraGradientDelta { selector, param, delta, prov_ref }`, `HmcExecutionQuota { max_static_loop_bound, max_instructions, allowed_buffers }`.
- **Engineering Tasks:**
  1. Generalize `visbuffer_autodiff` into arena-IR `jvp.rs` (forward-mode directional derivatives) and `vjp.rs` (reverse-mode analytical adjoints).
  2. Implement `register_checkpoint.rs` driven by Anvil's VGPR-pressure heuristic to insert recomputation checkpoints rather than spilling reverse-mode tapes to global memory (target: ~40 VGPRs / 6 waves per SIMD vs ~96 VGPRs / 2 waves on RDNA-class hardware).
  3. Build `synth/src/inverse_polish/` translating natural-language/reference-photo goals into radiance-moment loss functions, back-propagating VJP gradients through Adjoint IR to emit inspectable, physically valid VibeScript `aura` deltas with W3C PROV attribution.
  4. Expose differentiable step gradients (`∂State/∂Action`) to `.q42`/Synth reasoning loops over coupled `.emf`/`.m64`/`.10d` micro-simulations (`§4.4`).
  5. Enforce deterministic `.hmc` VibeScript sandbox quotas at compile time: static shape-derived loop bounds, instruction ceilings, container-scoped buffers, and embedded **Dublin Core (`dcterms:*`) + W3C PROV (`prov:*`)** headers in compiled shader outputs.
- **Verification Gate:** Finite-difference gradient check across forward JVP and checkpointed reverse VJP on BSDF + thermal micro-scenes; verify `register_checkpoint` stays below VGPR threshold; sandbox reject tests for unbounded loops and out-of-container buffer access.

---

## 4. Risk & Failure-Mode Mitigation Matrix (All Monograph `§8.1–§8.7` Items)

| Monograph | Failure Mode | Concrete Mitigation Enforced | Owning WP |
|---|---|---|---|
| **`§8.1`** | Combinatorial PSO explosion & frame-time hitching | 4-Tier Specialization Matrix restricts recompiles to Tier 4 structural changes; async background worker pool + instant Tier 3 bindless ubershader fallback | `NS-WP2` |
| **`§8.2`** | Opaque SSA debugging (`_e24`, `_e108`) & profiler friction | Bidirectional `DebugSourceMap` (`Handle<Expression>` ↔ `NQuin`/Poet symbol), debug-mode human-readable aliases, `@diagnostic` annotations, `insert_debug_marker` scopes | `NS-WP2` |
| **`§8.3`** | WGSL Uniformity Lattice rejections in divergent branches | `Uniform < SubgroupUniform < Varying` analyzer hoists `dpdx`/`dpdy` → `textureSampleGrad()` or lowers to explicit `textureSampleLevel()` | `NS-WP2` |
| **`§8.4`** | GPU L1 I-cache thrashing (32–64 KB) & unbounded e-graph | Hard e-graph iteration/node caps + Instruction Weight Unit heuristic inhibiting inlining, preserving discrete subroutines, converting unrolled loops to Tier 2 `override` dynamic loops | `NS-WP3` |
| **`§8.5`** | Browser/WASM payload & cold-start latency (10–30 MB C++) | Ship `wesl-rs` + lightweight `etalon-forge` arena compactor (`~1.2–1.5 MiB` WASM); offload heavy e-graph/multi-physics lowering to AOT or edge nodes | `NS-WP3` |
| **`§8.6`** | Upstream WGSL spec drift vs custom IR enums | Zero edits to core `prism::Expression` or `prism::TypeInner` enums; implement intrinsics, adjoint passes, and isolation checks as modular pass side-tables | `NS-WP2`, `NS-WP6` |
| **`§8.7`** | Cascade specificity conflicts & cross-container style bleed | `.hmc` SHACL Shadow-Boundary Membrane port contracts + deterministic specificity (`Element ID > Cohort Class > Inherited Cascade`) + signed W3C PROV timestamp tie-break | `NS-WP5` |

---

## 5. Falsifiable 5-Track Benchmark & `synth-audit` Verification Harness

Integrate all 5 monograph evaluation tracks (`§9.1`) into `synth-audit` (zero Playwright / zero JS eval, pure VibeScript + hardware GPU):

| Track | Metrics Measured | Pass Target / Gate | Owning WP |
|---|---|---|---|
| **Track 1: Graphics & Multi-Physics SOL** | VGPRs/thread, waves/SIMD, SLM bytes post-aliasing, p99 frame time (`.emf`/`.m64`/`.10d` stress scene) | Occupancy increase (e.g. 2 → 6 waves/SIMD class), SLM ≤ device cap, `max_steps <= 31u` | `NS-WP1`, `NS-WP2` |
| **Track 2: Conservation & Epistemic Fidelity** | BRDF energy reciprocity, multi-material thermal equilibrium convergence, `.hmc` membrane fuzzing | Zero energy blowups above SHACL ceiling; 0 cross-container depth/buffer escapes | `NS-WP3`, `NS-WP5`, `NS-WP6` |
| **Track 3: LLM Synthesis & RLVR Convergence** | Generated token count, Pass@1 compile rate, Rungs 1–3 latency, GRPO/RLOO reward curve | **10×–30×** token compression vs raw WGSL; Rungs 1–3 < 1 ms | `NS-WP4` |
| **Track 4: Edge LLM Inference Throughput** | TTFT, sustained decode tok/s, Joules/token (generic WGSL vs Anvil-attested fused `.p64`) | Measurable tok/s & J/tok improvement over baseline un-fused kernels | `NS-WP4` |
| **Track 5: Authoring Velocity & Coherence** | Poet live-scrub FPS, PSO hitch count, cross-container `ACEScg`/`AgX` exposure/albedo sweep | **60+ FPS**, 0 main-thread PSO hitches on Tier 1/2 edits, consistent exposure across third-party `.hmc` | `NS-WP5`, `NS-WP6` |

---

## 6. Section-by-Section Monograph Traceability (`Abstract` + `§§1–9.2`)

| Monograph Section | Topic | Covered In |
|---|---|---|
| `Abstract`, `§1` | Host–driver compiler gap; `.emf`, `.m64`, `.qac`, `.10d`, `.p64` coupling | `§1`, `NS-WP3` |
| `§2.1` | WESL (`wesl-rs`, `@if`, SLM reuse) + LSP (`wgsl-analyzer` / `vibe-lsp`) | `NS-WP1`, `NS-WP2` |
| `§2.2` | Khronos Slang parity (interfaces/generics, cross-compile, JVP/VJP) | `NS-WP2`, `NS-WP6` |
| `§2.3` | `wgsl-rs` / `shame` parity (Rust POD validation + dual CPU/GPU `cargo test`) | `NS-WP1` (`cpu_gpu_parity.rs`) |
| `§2.4`, `§2.7` | MaterialX 1.39+ / OpenPBR 1.1/1.2 slabs vs imperative TSL node graphs | `NS-WP5` (`openpbr_slabs.rs`) |
| `§2.5`, `§7.3` | Visibility buffer `(instance_id, primitive_id, material_id)` + compute binning | `NS-WP5` (`visibility_cohorts.rs`) |
| `§2.6` | `subgroupBroadcast`, `subgroupMatrixMultiplyAccumulate`, cascaded decode, RLVR | `NS-WP3`, `NS-WP4` |
| `§3.1` | 48 B `NQuin` ABI note + `ShEx`/SHACL SI units, frames, DC/PROV, `.hmc` isolation | `§2`, `NS-WP3` |
| `§3.2` | Bounded `EGraphArena` equality saturation (associative, Fresnel, quadrature) | `NS-WP3` |
| `§3.3` | Coupled `.emf` (Stokes)/`.m64` (Sellmeier/Cauchy)/`.qac`/`.10d`/`.p64` lowering | `NS-WP3` |
| `§3.4` | First-class Adjoint IR (JVP/VJP) + VGPR-checkpointed recomputation | `NS-WP6` |
| `§3.5` | `#![no_std]` `AnvilCapabilityProfile`, `etalon-forge` uplift, NPU target | `NS-WP2`, `NS-WP3` |
| `§3.6` | Deterministic VibeScript `aura`/`pulse` sandboxing + DC/PROV headers | `NS-WP6` |
| `§4.1` | 10×–30× token compression & Dual-Phase Cascaded Decoding | `NS-WP4` |
| `§4.2` | 4-Rung Verifiable Reward Ladder (`GRPO` & `RLOO`) for `.p64` specialists | `NS-WP4` |
| `§4.3` | Fused INT4/INT8/FP8, FlashAttention KV-gather, O-LoRA, telemetry feedback | `NS-WP4` |
| `§4.4` | Differentiable world-model grounding (`∂State/∂Action`) | `NS-WP6` |
| `§4.5` | Persistent `.q42` working memory offload & entity-drift prevention | `NS-WP4` (`q42_working_memory/`) |
| `§5.1` | `.hmc` environmental cascade (`ACEScg` + `AgX`) + SHACL Shadow Membrane | `NS-WP5` |
| `§5.2` | Coupled `aura`/`pulse` (moisture 4-way + `.emf` sky/fog/water lock) | `NS-WP5` |
| `§5.3` | Relational cohort puppeteer selectors & SDF/cavity spatial index | `NS-WP5` (`spatial_index.rs`) |
| `§5.4` | Two-Speed Live Polish Loop (Poet Tier 1/2 → `.hmc` seal compaction) | `NS-WP5` |
| `§5.5` | Bounded Stylistic Lenses (`PreScatter`, `PostRadiometric`, `DisplayReferred`) | `NS-WP5` |
| `§5.6` | Inverse Semantic Polish (natural language/image → VJP `∂Loss/∂aura`) | `NS-WP6` |
| `§6.1`–`§6.5` | VGPR occupancy, `@location` packing, SLM aliasing, zero-parse, ABI synth | `NS-WP1`, `NS-WP2`, `NS-WP6` |
| `§7.1`–`§7.4` | 4-Tier Matrix (incl. `.p64` Tier 4), Poet/Synth boundary, visibility, BLAKE3 cache | `NS-WP2`, `NS-WP3`, `NS-WP5` |
| `§8.1`–`§8.7` | All 7 failure modes & mitigations (PSO, SSA, uniformity, I-cache, WASM, spec, bleed) | `§4` (dedicated matrix) |
| `§9.1`–`§9.2` | 5-Track `synth-audit` benchmark harness & 6-phase roadmap | `§3`, `§5`, `§7` |

---

## 7. Recommended Execution Order & Sequencing Dependencies

1. **Prerequisites (from Audit Phase 1):** `OPT-BLD-01` (`etalon` `25eabc9567dc`, `hypermedia-production` `bc2e813cf276`, `qualiaDB` `50aa44d4671f` unification) is **complete and committed**, unblocking immediate `NS-WP1` start. Remaining minor items: `OPT-BLD-03` (`synth` `cgu = 1` + opt-in `cuda` and `hypermedia` `cgu = 1`) and `OPT-QDB-01` (5-field `NQuin` parity unification, prereq for `NS-WP3`).
2. **`NS-WP1` (Weeks 1–2):** Single-source ABI synthesis + dual CPU/GPU parity harness + promote Rev 3 `holographic`/`hud_glass_blur`/`ddgi_blend` & packed `qmsh_v2_unpack` into `wesl_stdlib` + `vibe-lsp` `.wesl` support.
3. **`NS-WP2` (Weeks 3–4):** `etalon-forge` uplift, Uniformity Lattice, SLM aliasing, `@location` packing, BLAKE3 canonical IR cache, `ETALPLCH` `PipelineCache`, staging ring, zero-parse native backends (incl. Anvil NPU), and 4-Tier Specialization Matrix.
4. **`NS-WP3` (Weeks 5–7):** 3-stage `ShEx → N3Logic → SHACL` + DC/PROV gate, 5-container coupled lowering (incl. `.p64` surrogate inlining), `#![no_std]` `AnvilCapabilityProfile`, and bounded `EGraphArena` (I-cache guard + `<= 1.5 MiB` WASM compactor).
5. **`NS-WP4` (Weeks 7–9):** Cascaded `.q42` decode, persistent `.q42` working memory offload, 4-Rung RLVR (`GRPO`/`RLOO`) ladder in `qualia-p64-scorer`, and Anvil-fused `.p64` inference kernels (`subgroupMatrixMultiplyAccumulate`).
6. **`NS-WP5` (Weeks 8–10):** `.hmc` cascade (`ACEScg` + `AgX`), Shadow-Boundary Membrane, OpenPBR 1.1/1.2 slabs, `aura`/`pulse` + puppeteer spatial index, visibility-buffer binning, Bounded Stylistic Lenses, and Poet Two-Speed Live Polish.
7. **`NS-WP6` (Weeks 11–13):** Checkpointed JVP/VJP arena Adjoint IR, Inverse Semantic Polish + `∂State/∂Action`, and `.hmc` compile-time sandbox quotas + DC/PROV headers.
