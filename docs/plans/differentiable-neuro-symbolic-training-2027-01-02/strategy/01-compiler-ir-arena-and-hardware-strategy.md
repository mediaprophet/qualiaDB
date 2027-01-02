# Volume 01: Compiler IR, Static Arena, 3-Graph `CUgraphExec` & Multi-Vendor Hardware Strategy (`D06`, `D19`)

**Navigation:** [← Volume 00: Workspace & ABI Ground Truth](00-workspace-crate-and-abi-ground-truth.md) | [Master Spec v2.0](../QualiaDB-Etalon-Prism-Differentiable-Neuro-Symbolic-Training-Specification-v2.md) | [Domain `D06` Dossier](../dossier/domains/d06-compiler-ir-autodiff-egraphs-rematerialization.md) | [Domain `D19` Dossier](../dossier/domains/d19-hardware-specific-lowering-desktop-coexistence.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human rights, human dignity, human agency, natural-person freedom (`$0` offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Executive Architectural Summary

This volume establishes the live-codebase-verified implementation strategy for **Specification v2.0 `§4`–`§5`** and Deep-Research Dossier **Domains `D06` (`37/50` actionable, mean `7.98/10`)** and **`D19` (`39/50` actionable, mean `7.28/10`)** on verified branch **`0.0.41.8`**.

Direct source inspection across `c:/github/etalon`, `c:/github/anvil`, and `c:/github/qualiaDB` establishes five foundational architectural invariants that govern Waves `W1`–`W5`:

1. **`etalon/prism` Zero-Modification Safe Boundary (`D06-44`, `D19-45`):** [`prism/src/lib.rs`](file:///c:/github/etalon/prism/src/lib.rs#L106-L107) (`171` files, `133,579` LOC) enforces `#![no_std]` and `#![forbid(unsafe_code)]` as the untrusted-input WebGPU translator shared with Firefox and Servo (`webizen-WWW-engine`). **Zero lines** of `etalon/prism` or `etalon/prism-types` are modified. Portable backends lower in memory via [`lower_compacted_native`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/emit/native_fast_path.rs#L53-L163) (`D06-21`).
2. **Clean Three-Crate Layering (`etalon-wgsl-forge` → `etalon-forge` → `etalon-train`):** Live [`etalon-forge/src/lib.rs`](file:///c:/github/etalon/crates/etalon-forge/src/lib.rs#L1-L18) is currently an `18`-LOC facade re-exporting [`etalon-wgsl-forge`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/lib.rs#L1-L131) (`222` files, `81,766` LOC), where `NS-WP1`–`NS-WP6` (`EGraphArena`, scalar `DiffGraph`, `plan_checkpoints_with_budget`, `AnvilCapabilityProfile`, `slm_aliasing`, `coopmat`, `cuda_exec_owner`) already reside. Rather than bloating `etalon-wgsl-forge`, `etalon-forge` retains `pub use etalon_wgsl_forge::*;` while growing directory-backed `< 500`-LOC modules for the macro **`ForgeTensorGraph`**, `DaCe`/Checkmate DP rematerialization, and IFT/`Revolve` physics adjoints; surgical `< 400`-LOC sibling files in `etalon-wgsl-forge` upgrade micro-level `EGraphArena` and `autodiff`; and new **`crates/etalon-train`** owns `EtalonDeviceArena`, 64-byte `ForgeAutogradTapeEntry`, the unified CUDA substrate, 3-Graph `CUgraphExec` (`G1`/`G2`/`G3`), `AnvilTdrGuard`, and optimizers.
3. **Single Static `EtalonDeviceArena` + Linear-Scan Coloring + `16 KiB` Paged Specialist Pool:** Eliminates all post-init `cuMemAlloc` / `cuMemFree` / Rust heap allocations, aligns macro tensor offsets to `256 B` ([`DEFAULT_BINDING_ALIGNMENT`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/numerical/execute/memory.rs#L64)) so a single 64-byte `ForgeAutogradTapeEntry` table runs identically across CUDA, Vulkan, Metal, and DX12, recycles dead reverse cotangents in place (`25%–35%` lower activation VRAM, `D06-32`), and carves `16 KiB` `slot_page_table` frames (`D21-01`) for zero-recapture `DMoS` specialist hot-swapping and `< 1 ms` Sanctuary VRAM zeroization.
4. **Strict 4-Phase Differentiable IR Pipeline (`D06-04`..`D06-23`):** Runs Enzyme-style pre-AD `ToBeRecorded` (`TBR`) activity pruning *before* bounded Phase-A zero-heap flat-trie `DiffRewriteLegality` saturation (`<= 4,096` nodes, `<= 12` iterations, `<= 5.0 ms` wall-clock cap), Phase-B joint forward+adjoint extraction + `DeviceRoof`-weighted `DaCe`/Checkmate DP (`< 6.4 ms`), Phase-C linear-time $O(|V|)$ SSA `ForgeDiff` (`ReverseVjp` / `ForwardJvp` / dual-number `HVP` / `#[no_grad]` IFT), and Phase-D single-pass acyclic peephole + hashconsing CSE + `<= 40` VGPR checkpointing + two-level lock-free warp→SLM→Split-K gradient reductions (**zero post-AD e-graph saturation**).
5. **Unified `sm_80..sm_120` CUDA + 3-Graph `CUgraphExec` + `< 250 ms` WDDM `AnvilTdrGuard` + Signed `.efatbin` / `ETALFORG` Caches:** Retires legacy `!Send` `crates/etalon-cuda` (`D19-42`) for training, lifts [`execute/cuda.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/numerical/execute/cuda.rs#L703-L738)'s `compute_89` / `.version 8.0` ceiling to unlock Hopper `sm_90a` TMA/`wgmma` and Blackwell `sm_100a`/`sm_120` `tcgen05` TMEM (with static `tcgen05.alloc`/`dealloc` CFG pairing, `D19-33`), dynamically `libloading`s `libcublasLt` (`D19-14`), slices Windows WDDM launches to `< 180 ms` nominal / `< 250 ms` p99 (`D19-04`), and packages Zstd/LZ4-compressed per-arch AOT CUBINs outside git for **`< 0.5–1.5 s` cold-start** without repository or mobile/WASM binary bloat.

---

## 1. Live Codebase Ground-Truth & Gap Ledger (`0.0.41.8`)

### 1.1 Architectural Resolution of `etalon-forge` vs. `etalon-wgsl-forge` vs. `etalon-train`

Inspection of `c:/github/etalon` resolves an apparent structural paradox in Volume 00 (`etalon-forge` having `1` file / `18` LOC while owning `92` actionable Dossier techniques):

- **[`crates/etalon-forge`](file:///c:/github/etalon/crates/etalon-forge/src/lib.rs#L1-L18) (`18` LOC):** Created during `NS-WP2` as the canonical public facade crate (`pub use etalon_wgsl_forge; pub use etalon_wgsl_forge::*;`) forwarding Cargo features (`std`, `wgsl`, `prism-validate`, `dxc`, `cuda`, `runtime`, `gpu-runtime`, `gpu-native-dx12`) in [`etalon-forge/Cargo.toml`](file:///c:/github/etalon/crates/etalon-forge/Cargo.toml#L12-L21).
- **[`crates/etalon-wgsl-forge`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/lib.rs#L1-L131) (`222` files, `81,766` LOC):** Houses the entire live `NS-WP1`–`NS-WP6` implementation (`abi_synthesis`, `anvil_profile`, `arena_passes`, `autodiff`, `egraph`, `emit`, `cuda_exec_owner`, `production_ir`, `specialization_matrix`, `numerical`, and `wesl_*`).

> [!IMPORTANT]
> **Crate Responsibility Split for Waves `W1`–`W5`:**
> 1. **`etalon/prism` (`171` files, `133,579` LOC) & `prism-types` (`6` files, `706` LOC):** **100% frozen safe boundary (`0` lines modified).**
> 2. **`crates/etalon-wgsl-forge`:** Retains all existing `NS-WP1`–`NS-WP6` modules and receives only focused `< 400`-LOC micro-IR sibling extensions inside `src/egraph/` (`diff_legality.rs`, `flat_trie.rs`, `joint_cost.rs`) and `src/autodiff/` (`activity.rs`, `peephole.rs`, `warp_reduce.rs`, `hvp.rs`) that directly extend `EGraphArena` and `DiffGraph`.
> 3. **`crates/etalon-forge`:** Preserves `pub use etalon_wgsl_forge::*;` for 100% backwards compatibility while hosting the new macro-level differentiable compiler packages (`src/tensor_graph/`, `src/remat/`, `src/physics_adjoints/`, `src/pipeline/`, `src/cache_envelope/`), keeping every `.rs` file `< 500` lines.
> 4. **`crates/etalon-train` *(New Workspace Crate)*:** Owns `#![no_std]`-compatible ABI types (`ForgeAutogradTapeEntry`), `EtalonDeviceArena`, unified CUDA runtime + dynamic `libcublasLt`, `G1`/`G2`/`G3` `CUgraphExec` pool, `AnvilTdrGuard` execution loop, AOT `.efatbin` loader, backward/optimizer kernels (`NorMuon`, `SOAP`, `AdamW8Bit`, `GatedDeltaNet` WY, `SonicMoE`, `ChunkedDualLseCrossEntropy`), `AnvilIoPipeline`, and Sanctuary VRAM zeroization.

```mermaid
flowchart TD
    VIBE["qualiaDB (vibe EtalonTrainProvider, .q42 40KiB LZ4, SlgArena) + synth-p64-forge"]
    TRAIN["NEW: crates/etalon-train (EtalonDeviceArena, 64B ForgeAutogradTapeEntry, G1/G2/G3 CUgraphExec, AnvilTdrGuard, Dynamic libcublasLt, AOT .efatbin)"]
    FORGE["EXTENDED FACADE: crates/etalon-forge (ForgeTensorGraph, DaCe/Checkmate Remat, IFT & Revolve Adjoints, ETALFORG Cache Envelope)"]
    WFORGE["LIVE + SURGICAL EXTENSIONS: crates/etalon-wgsl-forge (Flat-Trie DiffRewriteLegality EGraphArena, Enzyme Activity, ForgeDiff VJP/JVP/HVP, <=40 VGPR Checkpointing, Lock-Free Warp-Reduce)"]
    ANVIL["LIVE + PROBES: anvil-core + anvil-gpu + anvil-npu (H0..H6 AnvilHwProfile, AnvilP64ResidencyScheduler, WddmTdrProbe, CudaSmCapsProbe)"]
    PRISM["FROZEN SAFE BOUNDARY (0 LINES TOUCHED): etalon/prism (#![no_std], #![forbid(unsafe_code)]) + etalon-core (ETALPLCH)"]

    VIBE --> TRAIN
    TRAIN --> FORGE
    TRAIN --> ANVIL
    FORGE --> WFORGE
    WFORGE --> ANVIL
    WFORGE -->|"lower_compacted_native (In-Memory prism::Module)"| PRISM
    TRAIN -->|"Direct PTX / CUBIN sm_80..sm_120 + VulkanCudaInterop"| ANVIL
```

### 1.2 File-and-Symbol Ground-Truth & Gap Ledger Across `etalon` and `anvil`

| Subsystem & Live File Path | Exact Live Implementation (`0.0.41.8`) | Concrete Gaps vs. `Spec-v2` (`§4`–`§5`), `D06` & `D19` | Target Owner (`< 500` LOC/file) |
| :--- | :--- | :--- | :--- |
| **Safe Shader Translator**<br>[`etalon/prism/src/lib.rs`](file:///c:/github/etalon/prism/src/lib.rs#L106-L147) (`133,579` LOC across `171` files) | `#![no_std]`, `#![forbid(unsafe_code)]`; `prism::Module`, `prism::proc::Layouter`, `prism::valid::Validator`, `TypeInner::CooperativeMatrix`, `back::{spv, msl, hlsl, glsl}`. | **None — MUST remain at `0` lines touched (`D06-44`, `D19-45`).** All training/AD constructs lower to valid in-memory `prism::Module` or direct PTX/CUDA-C above `prism`. | Untouched (`CI diff == 0`) |
| **Bounded E-Graph Arena**<br>[`egraph/arena.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/egraph/arena.rs#L8-L210) (`338` LOC)<br>[`egraph/mod.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/egraph/mod.rs#L27-L162) (`454` LOC) | `EGraphArena` (`DEFAULT_MAX_NODES = 4_096`, `DEFAULT_MAX_ECLASSES = 2_048`, `DEFAULT_MAX_ITERATIONS = 16`, `HARD_MAX_NODES = 65_536`), `ENode`, `optimize_with_egraph`, `EGraphReport`. | 1. Uses heap `BTreeMap<ENode, EClassId>` & `BTreeSet<ENode>` (`arena.rs:175–176`); needs zero-heap flat open-addressed hashcons + `egglog` semi-naive relational trie (`D06-07`).<br>2. Needs `max_iterations = 12` + deterministic `<= 5.0 ms` wall-clock cap (`D06-05`).<br>3. `ENode` lacks `Exp`, `Log`, `Log1p`, `Abs`, `Max`, `Min`, `Clamp`, `Select`, `Tanh`, `Atan2`. | `etalon-wgsl-forge/src/egraph/flat_trie.rs` |
| **Algebraic & Optical Rules + Extraction**<br>[`egraph/rules_algebra.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/egraph/rules_algebra.rs#L13-L102) (`336` LOC)<br>[`egraph/rules_optics.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/egraph/rules_optics.rs#L14-L118) (`203` LOC)<br>[`egraph/cost_extract.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/egraph/cost_extract.rs#L204-L386) (`428` LOC) | `RewriteLegality` (`fp_reassoc`, `fma_contract`, `domain_nonzero_finite`, `real_algebra_assumed`), Schlick `pow(x, 2..5)` expansion, `extract_optimal` with `InstructionWeightBudget` (`32–64 KB` L1 I-cache guard → `Tier2OverrideDynamicLoop`). | 1. Missing `DiffRewriteLegality` blocking kink-corrupting (`\|x\| -> sqrt(x^2)`), overflow-masking (`ln(exp(x)) -> x`), and `two_sum`/`df64` rounding-barrier rewrites (`D06-13`, `D06-29`).<br>2. `node_local_cost` (`cost_extract.rs:210`) scores forward cost only; Phase B requires joint $C_{\text{fwd}} + C_{\text{vjp}} + \lambda_{\text{reg}}\,\text{vgpr\_tbr}$ (`D06-05`). | `etalon-wgsl-forge/src/egraph/{diff_legality.rs, joint_cost.rs}` |
| **Scalar/Vector Autodiff & VGPR Checkpointing**<br>[`autodiff/mod.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/autodiff/mod.rs#L19-L368) (`421` LOC)<br>[`autodiff/jvp.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/autodiff/jvp.rs) (`453` LOC)<br>[`autodiff/vjp.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/autodiff/vjp.rs#L52-L215) (`454` LOC)<br>[`autodiff/register_checkpoint.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/autodiff/register_checkpoint.rs#L10-L335) (`444` LOC) | `DiffGraph` (`MAX_DIFF_NODES = 4096`), `eval_jvp`, `eval_vjp`, `eval_vjp_checkpointed`, `emit_wgsl_derivative`, `plan_checkpoints_with_budget` (`RDNA_TARGET_VGPR_BUDGET = 40`, `BASE_VJP_VGPRS = 12`, `>= 6` waves/SIMD). | 1. Missing Enzyme pre-AD `ToBeRecorded` activity analysis (`D06-04`) & `#[no_grad]` pruning (`D06-38`).<br>2. Missing dual-number `ForwardJvp`-over-`ReverseVjp` `HVP` (`D06-10`).<br>3. Missing Phase-D acyclic post-AD peephole & hashconsing CSE (`D06-22`, `D06-23`).<br>4. Missing two-level lock-free warp→SLM→Split-K parameter gradient reduction codegen (`D06-12`) and CUDA/PTX emitter. | `etalon-wgsl-forge/src/autodiff/{activity.rs, hvp.rs, peephole.rs, warp_reduce.rs}` |
| **Macro Tensor IR, Remat & Physics Adjoints**<br>[`numerical/ir/graph.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/numerical/ir/graph.rs) (`748` LOC)<br>[`wesl_stdlib/holographic.wesl`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/wesl_stdlib/holographic.wesl#L265-L378) (`422` LOC)<br>[`wesl_stdlib/sdf_aa.wesl`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/wesl_stdlib/sdf_aa.wesl#L1-L10) (`56` LOC) | Forward-only `ComputeGraph` (`MatMul`, `Gemv`, `Elementwise`, `Reduce`, `Broadcast`); forward `<= 31u`-step sphere tracing + 4-tap finite-difference `holo_evaluate_normal`; `aa_sdf_coverage`. | Missing macro differentiable `ForgeTensorGraph` (`D06-18`), sub-graph layer outlining (`D06-39`), `DeviceRoof`-weighted `DaCe`/Checkmate DP rematerialization (`D06-08`, `D06-09`), $O(1)$ IFT `copysign` + Cone-AA `.10d` adjoint (`D06-17`), and $k=16$ `Revolve` binomial checkpoint scheduler (`D06-16`). | `etalon-forge/src/{tensor_graph/*, remat/*, physics_adjoints/*}` |
| **Arena Passes & Multi-Target Native Lowering**<br>[`arena_passes/slm_aliasing.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/arena_passes/slm_aliasing.rs#L8-L55) (`468` LOC)<br>[`arena_passes/canonical_hash.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/arena_passes/canonical_hash.rs#L7-L28) (`436` LOC)<br>[`emit/native_fast_path.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/emit/native_fast_path.rs#L13-L163) (`269` LOC)<br>[`emit/coopmat.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/emit/coopmat.rs#L33-L138) (`216` LOC)<br>[`emit/anvil_npu.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/emit/anvil_npu.rs#L13-L73) (`438` LOC) | `plan_slm_aliasing` (`SLM_CAP_16KB`/`32KB`), `uniformity_lattice`, `CanonicalCacheKey` (BLAKE3), `lower_compacted_native` (`SpirV`, `GlslEs300`, `Msl`, `HlslDxil`, `AnvilNpu`), `CoopMatShape` (`8×8×8` F32, `16×16×16` F16/BF16→F32, `16×16×32` I8→I32, `M <= 4` GEMV bypass). | 1. Extend SLM layout planner with TileLang-style 128-byte XOR bank-conflict-free swizzling for `mma.sync`/`wgmma`/`tcgen05` core matrices (`D06-03`, `D06-26`, `D19-26`).<br>2. Add `VK_NV_cooperative_vector` (`D19-08`) inline MLP descriptor emission and SPIR-V specialization constants for `{1024..16384}` `G1` varlen buckets (`D19-36`). | `etalon-wgsl-forge/src/emit/{coopvec.rs, slm_swizzle.rs}` |
| **Split CUDA Execution & Slab Memory**<br>[`crates/etalon-cuda/src/runtime.rs`](file:///c:/github/etalon/crates/etalon-cuda/src/runtime.rs#L68-L165) (`911` LOC)<br>[`numerical/execute/cuda.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/numerical/execute/cuda.rs#L53-L220) (`1,097` LOC)<br>[`numerical/execute/memory.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/numerical/execute/memory.rs#L29-L185) (`292` LOC)<br>[`cuda_exec_owner.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/cuda_exec_owner.rs#L23-L370) (`427` LOC)<br>[`etalon-inference/.../device.rs`](file:///c:/github/etalon/crates/etalon-inference/src/backends/cuda/device.rs#L28-L65) (`682` LOC) | Legacy `etalon-cuda` (`!Send` `Rc`, blocking copies, `nvcc`). Production `CudaComputeContext` (`cudarc 0.19.8`, `prefetch_stream`, `CapturedCudaGraph`), `QualiaSlabAllocator` (`256 B` ring), `VulkanCudaInterop` (`Win32Handle`/`OpaqueFd` + `TimelineSemaphoreSync`), `MultiWeightDevice` (1-token `Q4K`/`Q8_0` decode graph). | 1. Deprecate `etalon-cuda` for training (`D19-42`); adopt `cuDevicePrimaryCtxRetain` (`D19-29`).<br>2. Lift `arch_for_capability` `compute_89` / `.version 8.0` cap (`execute/cuda.rs:703–738`) & `ptx.rs:37` `.target sm_75` to `sm_80..sm_120` (`wgmma`/TMA/`tcgen05` TMEM paired `alloc`/`dealloc`, `D19-01`, `D19-02`, `D19-33`).<br>3. Add dynamic `libcublasLt` (`D19-14`), `cuMemHostAlloc` `AnvilPinnedRing` (`D19-22`), `cuGraphExecKernelNodeSetParams` (`D19-17`), `cuGraphConditionalHandle`, L2 `PERSISTING` windows (`D19-03`), and `G1`/`G2`/`G3` training graphs. | `etalon-train/src/{arena/*, cuda_driver/*, cublas_lt/*, graphs/*}` |
| **Binary Pipeline Cache**<br>[`etalon-core/src/pipeline_cache.rs`](file:///c:/github/etalon/etalon-core/src/pipeline_cache.rs#L48-L229) (`512` LOC)<br>[`specialization_matrix.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/specialization_matrix.rs#L17-L78) (`269` LOC) | 64-byte `PipelineCacheHeader` (`*b"ETALPLCH"`, `HEADER_VERSION = 1`), `SpecializationMatrix` (`Tier1DynamicUniform`..`Tier4StructuralAst` async worker pool). | `PipelineCacheHeader::hash_space` (`pipeline_cache.rs:137`) uses constant sentinel `0xFEDCBA9_876543210` without payload hashing and `adapter_key` (`L217`) is Vulkan-only! Must wrap persisted caches in BLAKE3-verified `ETALFORG` envelopes (`D19-13`, `D19-50`) and add `ETALFATB` AOT CUBIN fatbin loader (`D19-12`). | `etalon-forge/src/cache_envelope/*`, `etalon-train/src/aot_fatbin/*` |
| **Anvil Hardware Profiles, Residency & Roofline**<br>[`anvil-gpu/src/specializer.rs`](file:///c:/github/anvil/crates/anvil-gpu/src/specializer.rs#L65-L270) (`979` LOC)<br>[`anvil-core/src/p64_residency.rs`](file:///c:/github/anvil/crates/anvil-core/src/p64_residency.rs#L12-L260) (`474` LOC)<br>[`anvil-npu/src/lib.rs`](file:///c:/github/anvil/crates/anvil-npu/src/lib.rs#L13-L39) (`56` LOC)<br>[`device_roof.rs`](file:///c:/github/etalon/crates/etalon-inference-lab/src/device_roof.rs#L1-L32) (`32` LOC) | 7-tier `AnvilHwProfile` (`H0WasmWebGl2`..`H6MultiDisplay`), 64B `HostResidencySlot`, `AnvilP64ResidencyScheduler` (`2,500 ms` lookahead, `512 MiB` adapter cap, `300 MiB` micro-model cap), `AnvilGraphSlot`, `DeviceRoof` (`balance_flop_per_byte`). | 1. `specializer.rs` is `979` LOC—do not append; create `anvil-gpu/src/train_probe/` for WDDM/TCC detection, `< 250 ms` `AnvilTdrGuard` slicing (`D19-04`), CUDA SM/driver feature probing (`D19-24`), and fail-closed `H0WasmWebGl2` training exclusion (`D19-11`).<br>2. Add `SLOT_FLAG_SANCTUARY` (`1 << 2`), `SLOT_FLAG_L2_PERSISTING` (`1 << 3`), and `2,500 ms` dwell hysteresis to `p64_residency`. | `anvil-gpu/src/train_probe/*`, `anvil-core/src/p64_residency/*` |

---

## 2. `EtalonDeviceArena` & 64-Byte `ForgeAutogradTapeEntry` Implementation Blueprint

### 2.1 Normative 64-Byte `#![no_std]` `ForgeAutogradTapeEntry` Wire/Mmap ABI (`D06-27`)

Honoring QualiaDB Volume V zero-copy binary invariants (zero `u128`, zero `bool`, explicit 8-byte alignment, zeroed padding, and compile-time `size_of` / `offset_of!` assertions matching [`HostResidencySlot`](file:///c:/github/anvil/crates/anvil-core/src/p64_residency.rs#L84-L97)), every macro and fused-micro operator in a compiled training schedule is lowered into a flat array of 64-byte cache-line-aligned descriptors:

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Target file: c:/github/etalon/crates/etalon-train/src/abi/tape_entry.rs (< 220 LOC, #![no_std])

use core::mem::{align_of, offset_of, size_of};

pub const TAPE_OFFSET_NONE: u64 = u64::MAX;
pub const SIEVE_SLOT_NONE: u32 = 0xFFFF_FFFF;
pub const CARTRIDGE_SLOT_TRUNK: u16 = 0xFFFF;

// Bitflags for `ForgeAutogradTapeEntry::op_flags` ([4..8))
pub const TAPE_FLAG_REQUIRES_GRAD: u32          = 1 << 0;
pub const TAPE_FLAG_REGISTER_CHECKPOINTED: u32  = 1 << 1; // <= 40 VGPR plan active (D06-11)
pub const TAPE_FLAG_DUAL_LSE_SHACL_FUSED: u32   = 1 << 2; // 16B dual-accumulator CE (Rank #1)
pub const TAPE_FLAG_EMF_ENERGY_CONSERVING: u32  = 1 << 3; // Mueller / Port-Hamiltonian passivity
pub const TAPE_FLAG_IFT_IMPLICIT_SURFACE: u32   = 1 << 4; // O(1) #[no_grad] root + copysign IFT (D06-17)
pub const TAPE_FLAG_DETERMINISTIC_V1_TREE: u32  = 1 << 5; // Fixed-tree Split-K / INT8->I32 PoUW
pub const TAPE_FLAG_REVOLVE_CHECKPOINT: u32     = 1 << 6; // k=16 binomial Revolve wave slot (D06-16)
pub const TAPE_FLAG_CUBIN_FAST_PATH: u32        = 1 << 7; // Shipped AOT CUBIN / libcublasLt node

/// Precision mode encoded in `op_flags` bits `8..=11`.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TapePrecisionMode {
    Bf16KahanSr = 0, // (w_bf16, resid_bf16/fp8) + Philox-4x32 SR (D02-09)
    Fp8E4m3E5m2 = 1, // Fine-grained 1x128 / 128x128 tile FP8 + HALO (D02-02, D02-20)
    Mxfp4Nvfp4  = 2, // Blackwell tcgen05 MXFP4 / RaZeR NVFP4 (D19-01, D02-01)
    Fp32Exact   = 3, // Mandatory for ForgeLogLogic violation energies & Stiefel QR (Spec §7.2)
    Q16M31Exact = 4, // Tier V1 INT8xINT8->I32 + Q16.16 + Mersenne31 STARK track (Spec §9.3)
}

/// 64-byte static autograd tape descriptor addressing invariant `EtalonDeviceArena` offsets.
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ForgeAutogradTapeEntry {
    pub semantic_opcode: u32,      // [0..4)   ForgeTensorOp or canonical e-graph kernel ID
    pub op_flags: u32,             // [4..8)   TAPE_FLAG_* | ((precision as u32) << 8)
    pub fwd_input_a_offset: u64,   // [8..16)  256B-aligned EtalonDeviceArena byte offset
    pub fwd_input_b_offset: u64,   // [16..24) 256B-aligned offset (`TAPE_OFFSET_NONE` if unary)
    pub fwd_output_offset: u64,    // [24..32) 256B-aligned primal output / checkpoint offset
    pub bwd_grad_out_offset: u64,  // [32..40) 256B-aligned upstream cotangent dY offset
    pub bwd_grad_a_offset: u64,    // [40..48) 256B-aligned downstream cotangent dA (`TAPE_OFFSET_NONE` if frozen)
    pub bwd_grad_b_offset: u64,    // [48..56) 256B-aligned param/RHS cotangent dB (`TAPE_OFFSET_NONE` if frozen)
    pub q42_sieve_slot: u32,       // [56..60) Active Q42LEX / SHACL bitmask slot (`SIEVE_SLOT_NONE` if none)
    pub cartridge_slot: u16,       // [60..62) DMoS specialist slot `0..31` (`CARTRIDGE_SLOT_TRUNK` for trunk)
    pub _pad0: u16,                // [62..64) Explicit zeroed padding (must equal 0)
}

const _: () = {
    assert!(size_of::<ForgeAutogradTapeEntry>() == 64);
    assert!(align_of::<ForgeAutogradTapeEntry>() == 8);
    assert!(offset_of!(ForgeAutogradTapeEntry, semantic_opcode) == 0);
    assert!(offset_of!(ForgeAutogradTapeEntry, op_flags) == 4);
    assert!(offset_of!(ForgeAutogradTapeEntry, fwd_input_a_offset) == 8);
    assert!(offset_of!(ForgeAutogradTapeEntry, fwd_input_b_offset) == 16);
    assert!(offset_of!(ForgeAutogradTapeEntry, fwd_output_offset) == 24);
    assert!(offset_of!(ForgeAutogradTapeEntry, bwd_grad_out_offset) == 32);
    assert!(offset_of!(ForgeAutogradTapeEntry, bwd_grad_a_offset) == 40);
    assert!(offset_of!(ForgeAutogradTapeEntry, bwd_grad_b_offset) == 48);
    assert!(offset_of!(ForgeAutogradTapeEntry, q42_sieve_slot) == 56);
    assert!(offset_of!(ForgeAutogradTapeEntry, cartridge_slot) == 60);
    assert!(offset_of!(ForgeAutogradTapeEntry, _pad0) == 62);
};
```

Because every `ForgeAutogradTapeEntry` is a deterministic 64-byte record over invariant arena offsets, `qualia-pouw` optimistic fraud proofs (`D16-09`, Rank #49) can bisect a disputed $N$-step epoch in $\lceil \log_2 N \rceil$ rounds down to a **single 64-byte `ForgeAutogradTapeEntry`** verified in `< 3.5 ms` by Plonky3 `Mersenne31` Circle STARKs.

### 2.2 `EtalonDeviceArena` 7-Region Physical Memory Slab Layout & Alignment Hierarchy

Existing [`QualiaSlabAllocator`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/numerical/execute/memory.rs#L73-L185) implements a runtime bump-and-wrap transient ring for single-pass inference decode, whereas training requires simultaneous persistence of frozen trunks, hot-swappable `16 KiB` `DMoS` specialist pages, forward-to-backward checkpointed primals, ping-pong cotangents, `G2` Radix KV blocks, and `AnvilIoPipeline` DMA landing windows without ever invalidating captured `CUgraphExec` device pointers.

`EtalonDeviceArena` allocates **one** contiguous device backing store per session (`cuMemAlloc_v2` on discrete CUDA, external-memory-exported `VkDeviceMemory` with `Win32Handle`/`OpaqueFd` when `VulkanCudaInterop` is active, or `MTLStorageModeShared` on `H2DesktopIgpu` unified memory) partitioned at compile/plan time into seven non-overlapping regions:

```mermaid
flowchart LR
    subgraph ARENA["EtalonDeviceArena (Single Invariant Base Pointer P_base, Zero Post-Init Alloc)"]
        direction LR
        R0["Region 0: Control & FlightRecorder (64 KiB, 256B align)"]
        R1["Region 1: Static Tape [64B x N] & cu_seqlens / slot_page_table (256B align)"]
        R2["Region 2: Frozen .p64 Trunk Weights (16 KiB page align)"]
        R3["Region 3: 16 KiB Paged Specialist & Kahan Master Pool (L2 PERSISTING + Sanctuary Range)"]
        R4["Region 4: Checkmate/Revolve Colored Primal Checkpoints (L_train_window, 256B align)"]
        R5["Region 5: Reverse-Colored dX/dY + Split-K + 32 MiB cublasLt Workspace (256B align)"]
        R6["Region 6: G2 Radix KV Pool + Double-Buffered 40KiB .q42 & SparseGrad DMA Rings (4 KiB align)"]
    end
    R0 --> R1 --> R2 --> R3 --> R4 --> R5 --> R6
```

#### Mandatory Six-Level Alignment Hierarchy

| Alignment Quantum | Governing Hardware / Ecosystem Constraint | Enforced `EtalonDeviceArena` Scope |
| ---: | :--- | :--- |
| **`16 B`** (`128-bit`) | CUDA `ld.global.v4.b32` / `st.global.v4.b32` & WGSL `vec4<f32>` vectorized coalescing (`D06-36`). | Innermost tensor row pitch & sub-tile vector strides (`row_bytes % 16 == 0`). |
| **`64 B`** (`512-bit`) | CPU/GPU L1/L2 cache line, `ForgeAutogradTapeEntry`, [`P64TensorEntry`](file:///c:/github/etalon/crates/etalon-model/src/p64/layout.rs#L29), [`HostResidencySlot`](file:///c:/github/anvil/crates/anvil-core/src/p64_residency.rs#L70-L82), `.qap`/`.qar` entry boundary. | Every descriptor table row in Region 1 and `FlightRecorderDump` record in Region 0. |
| **`128 B`** (`1,024-bit`) | NVIDIA L2 cache sector (`4 × 32 B`), SLM `8 × 16 B` XOR bank-conflict-free core-matrix swizzle (`D19-26`), and `1×128` / `128×128` FP8/MXFP4 tile scales (`D02-20`). | Shared-memory tile layouts and quantized activation/weight block-scale buffers. |
| **`256 B`** (`2,048-bit`) | WebGPU / Vulkan worst-case `minStorageBufferOffsetAlignment` & `minUniformBufferOffsetAlignment` ([`DEFAULT_BINDING_ALIGNMENT`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/numerical/execute/memory.rs#L64)) + `cuBLASLt` tensor pointer alignment. | **Every** `fwd_*_offset` and `bwd_*_offset` inside `ForgeAutogradTapeEntry` (`offset % 256 == 0`), guaranteeing cross-backend offset portability. |
| **`4,096 B`** (`4 KiB`) | Host OS virtual memory page (`cuMemHostAlloc` `AnvilPinnedRing`, `D19-22`, `D19-49`) and `QBDL` v1 `.hmc` DirectStorage / `io_uring` block boundary. | Region 6 DMA ingress/egress ring slots and host pinned staging rings. |
| **`16,384 B`** (`16 KiB`) | Canonical `.p64` weight page ([`P64_DEFAULT_PAGE_SIZE = 1 << 14`](file:///c:/github/etalon/crates/etalon-model/src/p64/layout.rs#L21-L27)) and `DMoS` `slot_page_table` specialist frame quantum (`D21-01`). | Region 2 frozen trunk pages and Region 3 hot-swappable specialist / master-weight page frames. |

### 2.3 `16 KiB` Paged Specialist Slot Pool, Sanctuary Sub-Range & Concrete VRAM Budgets

Region 3 bridges [`AnvilP64ResidencyScheduler`](file:///c:/github/anvil/crates/anvil-core/src/p64_residency.rs#L210-L338) (`MAX_SLOTS = 32`, `HostResidencySlot`) directly into static `CUgraphExec` execution:

1. **Zero-Recapture `slot_page_table` Indirection (`D21-01`, `D07-07`):** Region 3 pre-allocates $P_{\text{pool}}$ fixed `16 KiB` frames (`e.g., 32,768 frames = 512 MiB` matching [`ADAPTER_STACK_MAX_BYTES`](file:///c:/github/anvil/crates/anvil-core/src/p64_residency.rs#L17)). Device-resident `slot_page_table[32][MAX_PAGES_PER_SLOT]` maps logical `(cartridge_slot, page_idx)` to physical `16 KiB` frame offsets inside Region 3. Hot-loading a `LoD 3` (`~15 MiB` = `960` pages) Matryoshka specialist streams bytes over `prefetch_stream` (`< 1.5 ms` on PCIe 4.0) into free frames and atomically flips bit `cartridge_slot` in `TrainControlUniforms.active_specialist_mask`—**zero `cuMemAlloc` calls and zero `CUgraphExec` recaptures**.
2. **Hardware-Isolated Sanctuary Frame Partition (`D07-27`, `D17-12`):** Frames `[0 .. P_commons)` host Permissive Commons specialists, while frames `[P_commons .. P_pool)` are reserved exclusively for `HostResidencySlot`s carrying `SLOT_FLAG_SANCTUARY` (`1 << 2`). On `VaultContainerV2` unmount, duress PIN entry, or `Posture P1 → P2` transition, `etalon-train` issues `cuMemsetD8Async(P_base + R3_sanctuary_off, 0, sanctuary_bytes, stream)` (or full-arena scrub on session posture switch) + `cuStreamSynchronize` + host `AnvilPinnedRing::zeroize()`, completing cryptographic VRAM scrubbing in **`< 1 ms`**.
3. **Reference `Qwen3.5-0.8B` Full Fine-Tuning VRAM Budget (`3.60 GiB` Total vs. `16.0+ GiB` PyTorch FP32/AdamW):**
   - Region 0 + 1 (Control, `FlightRecorderDump`, `2,048` `ForgeAutogradTapeEntry`s, `cu_seqlens`): **`4.0 MiB`**
   - Region 3 (Kahan `(w_bf16, resid_fp8)` `3 B/param` = `2.24 GiB` + `NorMuon`/`AdamW8Bit` `2 B/param` = `1.49 GiB` → **`3.02 GiB`** with tied embeddings & layer-fused backward-into-optimizer updates)
   - Region 4 (`L_train_window = 4,096` Checkmate-colored primal checkpoints + chunk-64 `GatedDeltaNet` boundary states + `~0 MB` chunked-SRAM dual-LSE logits): **`312.0 MiB`**
   - Region 5 (Linear-scan reverse-colored `dX`/`dY` ping-pong + Split-K + `32 MiB` `libcublasLt` workspace): **`192.0 MiB`**
   - Region 6 (Double-buffered `64 × 40 KiB` `.q42` `NQuinWire` DMA slabs): **`64.0 MiB`**
   - **Total Invariant `EtalonDeviceArena` Allocation:** **`~3.59 GiB`** (fits comfortably on `8 GB` `H2`/`H3` laptops while leaving $> 4\text{ GiB}$ for OS/Aether UI!).

### 2.4 Compile-Time Linear-Scan Lifetime Coloring (`ArenaColorPlanner`, `D06-08`, `D06-32`)

Given the topologically ordered forward operations $0 \dots N-1$ and reverse operations $N \dots 2N-1$:

1. **Exact Liveness Interval Extraction:** Every tensor slab $b$ retained across kernel boundaries (Region 4 saved primals and Region 5 transient forward intermediates / reverse cotangents) receives an exact discrete step interval $[t_{\text{birth}}(b), t_{\text{death}}(b)]$:
   - Forward transient (not in `ToBeRecorded`): $[i,\ \max_{c \in \text{fwd\_users}(i)} c]$.
   - `ToBeRecorded` saved primal (not recomputed): $[i,\ 2N - 1 - \min_{c \in \text{vjp\_users}(i)} c]$.
   - Reverse cotangent $dX_i$: $[\min_{p \in \text{prod}(dX_i)} t_{\text{rev}}(p),\ 2N - 1 - i]$ — **immediately freeing upstream $dY_i$ at step $2N - 1 - i$ so $dX_i$ reuses adjacent/disjoint 256B-aligned offsets (`25%–35%` peak arena reduction, `D06-32`)**.
2. **Size-Stratified Best-Fit Offset Assignment ($O(M \log M)$, Zero Runtime Overhead):**
   - Sorts live intervals by decreasing `aligned_size_256(b)` (breaking ties by `t_birth`, then `tensor_id` for 100% deterministic layout).
   - Assigns each slab $b$ the lowest `256 B`-aligned byte offset $[o_b, o_b + \text{size}_b)$ in its region that does not intersect any already-placed slab $b'$ whose time interval overlaps ($t_{\text{birth}}(b) \le t_{\text{death}}(b') \land t_{\text{birth}}(b') \le t_{\text{death}}(b)$).
   - Runs a fail-closed $O(M^2)$ sweep-line verifier `verify_no_live_interval_aliasing` before sealing `ForgeAutogradTapeEntry` offsets.

---

## 3. Two-Tier Differentiable IR (`ForgeTensorGraph` + `ForgePointwiseIR`) & Strict 4-Phase Pipeline

### 3.1 Pre-IR Dimensional/Ontological Gate & Two-Tier IR Split (`D06-18`, `D06-19`, `D06-39`)

Before any expression enters `ForgeTensorGraph` or `ForgePointwiseIR`:
1. **Dimensional & Ontological Gate (Live `NS-WP3`):** [`PhysicalUnit::checked_add_compat`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/production_ir/contract.rs#L131-L150) (`9`-basis `SiExponents` `[m, kg, s, A, K, mol, cd, sr, nm]`), `CoordFrame`, and `qualia-core-db::wgsl_forge::ontological_verify::verify_graph_zero_heap` (`ShEx → N3Logic → SHACL`) reject dimensionally invalid `.vibe` laws or `owl:Thing` pollution fail-closed. Constant QUDT unit conversion factors (`mm -> m`, `nm -> m`) fold into neighboring epilogue scales (`D06-34`).
2. **Macro-Level `ForgeTensorGraph` (`crates/etalon-forge/src/tensor_graph/`):** Represents coarse tensor and PDE operators (`DequantGemm`, `PagedOLoRaSegGemm`, `FlashAttnVarlen`, `ChunkedGdnWy`, `DroplessMoeGemm`, `ChunkedDualLseCrossEntropy`, `ForgeLogLogicHorn`, `ImplicitSdfIft`, `RevolveWaveStep`, `FusedResidualRmsNormFp8` `D06-06`/`D06-42`) as typed macro-nodes with **certified analytical VJP templates** (including external `libcublasLt` `dA = dY · B^T, dB = A^T · dY` bindings, `D06-41`) and **Sub-Graph Layer Outlining (`D06-39`)**, which compiles one canonical transformer/GDN block body and replays it across $L$ layers via per-layer arena offset strides (slashing compile latency and GPU L1 I-cache footprint by $L\times$).
3. **Micro-Level `ForgePointwiseIR` (`<= 512` ops):** Compiles fused elementwise prologues/epilogues, `.vibe` `LawPackage` residuals, `.emf` Sellmeier/Stokes-Mueller optics, and `.10d` `HOLO`/`SDFB` field evaluators through the **Mandatory 4-Phase Pipeline** below.

```mermaid
flowchart TD
    IN["Validated Pre-IR (9-Basis SiExponents + CoordFrame + Zero-Heap ShEx/N3/SHACL)"]
    ACT["Pre-Pass: Enzyme Read-Only & ToBeRecorded (TBR) Activity Analysis + #[no_grad] Pruning (D06-04, D06-38)"]
    PHA["Phase A: Forward-Only Flat-Trie EGraphArena (<= 4,096 nodes, <= 12 iters, <= 5.0 ms) + DiffRewriteLegality Kink/EFT Guards (D06-05, D06-07, D06-13)"]
    PHB["Phase B: Joint (C_fwd + C_vjp + VGPR_TBR) Extraction (32-64KB I-Cache Guard) + DeviceRoof DaCe/Checkmate DP (< 6.4 ms) (D06-08, D06-09)"]
    PHC["Phase C: Linear-Time O(|V|) SSA ForgeDiff (ReverseVjp / ForwardJvp / Dual-Number HVP / O(1) IFT copysign) (D06-10, D06-17)"]
    PHD["Phase D: Acyclic O(|V|) Peephole + Hashconsing CSE + <= 40 VGPR Checkpointing + Lock-Free Warp->SLM->Split-K Reduce ( ZERO Post-AD E-Graph! )"]

    IN --> ACT --> PHA --> PHB --> PHC --> PHD
```

### 3.2 Pre-Pass: Enzyme-Style Read-Only & `ToBeRecorded` (`TBR`) Activity Analysis (`D06-04`, `D06-38`)

Live [`DiffOp::needs_primal_output_in_vjp`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/autodiff/mod.rs#L94-L99) currently checks only local operator syntax (`Div | Exp | Sqrt | Pow`) and treats all inputs as active. `etalon-wgsl-forge/src/autodiff/activity.rs` adds a two-sweep lattice analysis prior to e-graph extraction and `ForgeDiff`:

1. **Forward Differential Reachability (`ActiveVal[v]`):** `true` iff `v` is a trainable parameter/input or has an `ActiveVal` operand *not* gated by `#[no_grad]` (`D06-38`).
2. **Reverse Adjoint Usefulness (`UsefulAdj[v]`):** `true` iff `v` is a differentiable loss output or feeds an operand $u$ of a consumer $w$ with `UsefulAdj[w] == true` and $\partial w / \partial u \not\equiv 0$ outside `#[no_grad]`. A node is **Differentially Active** iff $\text{Active}[v] = \text{ActiveVal}[v] \land \text{UsefulAdj}[v]$.
3. **Minimum `ToBeRecorded` (`TBR`) Primal Set:** An intermediate primal value $v$ needs storage across the forward→backward boundary **only** if there exists a consumer $w$ with $\text{Active}[w] = \text{true}$ where:
   - $w = \text{Mul}(v, u)$ with $\text{Active}[u] = \text{true}$ (so $d u = d w \cdot v$ requires $v$; note if $u$ is a frozen `.q42` bitmask or constant scale, $\text{Active}[u] = \text{false}$, so **$v$ is NOT recorded!**), or
   - $w \in \{\text{Div}, \text{Pow}, \text{Sin}, \text{Cos}, \text{Exp}, \text{Log}, \text{Sqrt}, \text{Tanh}, \text{Abs}, \text{Max}, \text{Min}, \text{Clamp}\}$ requires $v$ (or $w$'s own primal output) in `visit_partials`.
   - **Impact:** Frees **6–12 VGPRs** per fused neuro-symbolic micro-kernel on non-differentiable `.q42` mask/index chains and prunes `100%` of frozen-trunk cotangent branches before Phase C begins.

### 3.3 Phase A: Zero-Heap Flat-Trie `EGraphArena` & `DiffRewriteLegality` (`D06-05`, `D06-07`, `D06-13`, `D06-29`)

1. **Zero-Heap Flat Relational `EGraphArena` (`flat_trie.rs`, `D06-07`):**
   - Replaces heap `BTreeMap`/`BTreeSet` in [`egraph/arena.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/egraph/arena.rs#L173-L180) with pre-sized stack/caller-slab buffers (`MAX_NODES = 4,096`, `MAX_ECLASSES = 2,048`, open-addressed `hashcons: [u32; 8192]`, `union_find: [EClassId; 2048]`, and operator-partitioned flat relational tables `add_rows`, `mul_rows`, `fma_rows`, `pow_rows`).
   - Implements `egglog`-style **semi-naive delta matching**: iteration $t$ matches rewrite patterns only against tuples containing at least one e-node added or merged in iteration $t - 1$, cutting per-iteration scan work $4\times$–$8\times$.
   - Enforces hard bounds: `max_nodes = 4,096`, `max_eclasses = 2,048`, `max_iterations = 12`, and wall-clock deadline `<= 5.0 ms` (returning deterministic snapshot state `EGraphStopReason::TimeBudget` / `IterationLimit` if reached).
2. **`DiffRewriteLegality` Kink, Overflow & Rounding-Barrier Matrix (`diff_legality.rs`, `D06-13`, `D06-29`, `D06-47`):**

| Algebraic Identity | Real-Number Valid? | IEEE / Autodiff Hazard if Applied Before `ForgeDiff` | `DiffRewriteLegality` Rule |
| :--- | :---: | :--- | :--- |
| $\|x\| \to \sqrt{x^2}$ | Yes | At kink $x = 0$, subgradient `0.0` becomes $x / \sqrt{x^2} = 0.0 / 0.0 = \text{NaN}$! | **FORBIDDEN (`D06-13`, `D06-47`)** |
| $\ln(\exp(x)) \to x$ | Yes | Masks `FP32` $\exp(x) = +\infty$ overflow for $x > 88.72$ in primal/adjoint. | **FORBIDDEN** unless interval analysis proves $\|x\| \le 80.0$ |
| $\ln(1 + \exp(x)) \to \text{naive}$ | Yes | Overflows for $x > 88.7$; loses precision for $x \ll 0$. | Canonicalizes to branchless **`softplus(x)`** ($\max(x,0) + \ln(1 + e^{-\|x\|})$) |
| $\ln(1 - \exp(-v)) \to \text{naive}$ | Yes | Catastrophic cancellation near $v \to 0^+$ in `ForgeLogLogic` negation (`D08-07`). | Canonicalizes to **Mächler `log1mexp(v)`** split at $\ln 2$ |
| $x / x \to 1.0$, $0 \cdot x \to 0.0$ | $x \neq 0, \text{finite}$ | Masks $0/0$ singularity and zeros out $\partial(0 \cdot x)/\partial x$ when $x = \pm\infty/\text{NaN}$. | Gated strictly on `domain_nonzero_finite == true` |
| $(s - (s - x)) \to x$ | Yes | Destroys Knuth `two_sum` / Veltkamp `split` residual term (`df64.rs:47–60`, Kahan master weights). | **FORBIDDEN** on subgraphs tagged `RoundingBarrier::ExactIeeeRn` (`D06-29`) |
| $\text{pow}(x, k) \to \text{mul-tree}$ ($k \in \{2..5\}$) | Yes | Safe and **eliminates** `log(x)` NaN hazard for $x \le 0$ in $\frac{\partial x^k}{\partial x} = k x^{k-1}$! | **ADOPTED (`rules_optics.rs:26–60`)** — preferred by joint cost |

3. **Offline Mirage $\mu$Graph & TileLang Lowering (`D06-01`, `D06-03`, `D06-14`, `D06-46`):** Heavy SMT/superoptimization (`Mirage` $\mu$Graph search) NEVER links C++ Z3, LLVM, or MLIR into `etalon-forge` or `etalon-train` (`D06-46`). Instead, certified $\mu$Graph cross-level fusions (`FusedResidualRmsNormFp8`, `GatedDeltaNet` chunk-64 WY, `DualLseCrossEntropy`) and TileLang declarative `128 B` XOR-swizzled SLM schedules (`D06-03`, `D06-26`) + polyhedral stencil tiles (`D06-14`) are baked into pure-Rust emitters and shipped `.efatbin` templates.

### 3.4 Phase B: Joint Forward + Adjoint Extraction & `DaCe`/Checkmate DP Rematerialization (`D06-05`, `D06-08`, `D06-09`)

1. **Micro-Level Joint Forward + Adjoint Cost Extraction (`joint_cost.rs`):**
   Upgrades [`cost_extract.rs::node_local_cost`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/egraph/cost_extract.rs#L210-L266) so each active `ENode` is scored by both its forward execution cost and the cost of its synthesized VJP + `TBR` register pressure:
   $$C_{\text{joint}}(n) = C_{\text{fwd}}(n, \mathcal{P}) + \mathbb{I}[\text{Active}(n)]\,C_{\text{vjp}}(n, \mathcal{P}) + \lambda_{\text{reg}}\,\max\!\big(0,\ \text{VGPR}_{\text{fwd+tbr}}(n) - B_{\text{vgpr}}(\mathcal{P})\big) + C_{\text{slm}}(n, \mathcal{P})$$
   subject to [`AnvilCapabilityProfile::instruction_weight_budget()`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/anvil_profile.rs#L172-L174) (`32–64 KB` L1 I-cache guard, `D06-20`, `D19-27`).
2. **Macro-Level `DaCe` Array-Container Checkmate DP (`etalon-forge/src/remat/checkmate_dp.rs`, `D06-08`, `D06-09`):**
   - Formulates rematerialization at **coarse `ForgeTensorGraph` array-container granularity** (`DaCe`, `D06-09`: $N_{\text{macro}} \le 256$ slabs rather than $10^5$ scalar ops), solving in **`< 6.4 ms`** via deterministic dynamic programming over segment boundaries under Region-4 budget $M_{\text{R4\_max}}$.
   - Weights every candidate container $u$ using live [`DeviceRoof`](file:///c:/github/etalon/crates/etalon-inference-lab/src/device_roof.rs#L2-L11) (`gemv_gflops`, `upload_gbps`, `balance_flop_per_byte`):
     $$\tau_{\text{remat}}(u) = \max\!\left(\frac{\text{FLOPs}(u)}{\text{GFLOP/s}_{\text{device}} \cdot 10^9},\ \frac{\text{Bytes}_{\text{HBM}}(u)}{\text{BW}_{\text{HBM}}}\right)$$
   - **Canonical Checkpoint Policy Outcomes:**
     - *Always Recomputed (`RematPolicy::RecomputeFused`):* RMSNorm/LayerNorm outputs, RoPE rotations, SwiGLU/GeLU elementwise intermediates, and quantized `FP8` cast views (`high Bytes/FLOP`, cheap to recompute in SRAM).
     - *Always Saved (`RematPolicy::SaveArena`):* Compute-bound GEMM/Attention inputs when $T > M_{\text{crit}}$, `FP32` online-softmax `logsumexp` vectors $L_i \in \mathbb{R}^{H \times T}$ (`~4 MiB`, enabling exact FlashAttention-2/3/4 backward without `[H, T, T]` attention matrices), chunk-boundary `GatedDeltaNet` recurrent states $S_{kC}$ ($C = 64$, **$64\times$ state VRAM drop**), and $k = 16$ Griewank-Walther **`Revolve`** binomial wavefield checkpoints (`D06-16`, shrinking $T = 2,048$ steps of $128^3$ `.qac`/`.emf` grids from **`64 GiB` → `512 MiB`**).

### 3.5 Phase C: Linear-Time $O(|V|)$ SSA `ForgeDiff` (`VJP`/`JVP`/`HVP`) & $O(1)$ IFT Hooks (`D06-10`, `D06-17`)

1. **Linear-Time SSA `ReverseVjp` & `ForwardJvp`:** Walks the single extracted `CanonicalDag` in reverse topological order in $O(|V|)$ time, emitting adjoint nodes only for edges with `Active[operand] == true`.
2. **Dual-Number `ForwardJvp`-over-`ReverseVjp` (`HVP`, `autodiff/hvp.rs`, `D06-10`):** Composes `eval_jvp` / tangent-SSA propagation over the Phase-C `ReverseVjp` DAG to evaluate exact Hessian-vector products $\nabla_\theta (\nabla_\theta \mathcal{L} \cdot \mathbf{v})$ and `.10d` `SDFB` eikonal/mean-curvature losses ($\|\nabla_{\mathbf{p}} f\|_2 - 1$, $\nabla \cdot (\nabla f / \|\nabla f\|)$) in $O(|V|)$ operations and $O(1)$ extra arena buffers.
3. **$O(1)$-Memory `#[no_grad]` Implicit Function Theorem (IFT) + Cone-AA Adjoint (`etalon-forge/src/physics_adjoints/ift_holo.rs`, `D06-17`, `D06-48`):**
   - Replaces unrolled loop AD across [`holographic.wesl`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/wesl_stdlib/holographic.wesl#L356-L378)'s `<= 31u`-step sphere-tracing loop:
     1. Runs the `<= 31u`-step root-finding loop under `#[no_grad]` (`0` saved loop iterations) to find surface root $\mathbf{p}^* = \mathbf{o} + t^* \mathbf{d}$ and closest-approach ray-cone sample $(t_{\min}, \mathbf{p}_{\min}) = \arg\min_i \frac{f(\mathbf{p}_i)}{t_i \Delta\theta_{\text{px}}}$.
     2. Synthesizes one single analytical `ForgeDiff` evaluation at $\mathbf{p}^*$ to obtain exact **unnormalized** $\mathbf{g} = \nabla_{\mathbf{p}} f(\mathbf{p}^*; \theta)$ and parameter Jacobian $\partial f(\mathbf{p}^*; \theta)/\partial \theta$ (simultaneously replacing the noisy 4-tap finite-difference [`holo_evaluate_normal`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/wesl_stdlib/holographic.wesl#L265-L278) with $\hat{\mathbf{n}} = \mathbf{g}/\|\mathbf{g}\|_2$, while preserving $\|\mathbf{g}\|_2 \neq 1$ scale fidelity on non-eikonal `.10d` `HOLO` `0x0306` Bessel/harmonic wavefields).
     3. Applies the branchless WGSL/PTX-safe `copysign` IFT rule (`select(-1.0, 1.0, s >= 0.0)`, avoiding WGSL `sign(0.0) == 0.0` division-by-zero at tangential grazing $\mathbf{g}\cdot\mathbf{d} = \pm 0.0$, `D06-31`):
        $$\frac{\partial \mathbf{p}^*}{\partial \theta} = -\frac{\mathbf{d}}{\operatorname{select}(-1.0,\ 1.0,\ \mathbf{g}\cdot\mathbf{d} \ge 0.0) \cdot \max(|\mathbf{g}\cdot\mathbf{d}|,\ 10^{-3})}\,\frac{\partial f(\mathbf{p}^*; \theta)}{\partial \theta}$$
     4. Differentiates smooth $C^1$ ray-cone silhouette coverage via [`sdf_aa.wesl::aa_sdf_coverage`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/wesl_stdlib/sdf_aa.wesl#L1-L4) on grazing bands $|f(\mathbf{p}_{\min})| \le 2\beta t_{\min}\Delta\theta_{\text{px}}$.

### 3.6 Phase D: Acyclic Peephole, Hashconsing CSE, `<= 40` VGPR Checkpointing & Lock-Free Warp Reductions (`D06-11`, `D06-12`, `D06-22`, `D06-23`, `D06-45`)

> [!WARNING]
> **Hard Prohibition on Post-AD E-Graph Saturation (`D06-45`):** Product and chain rules duplicate primal subtrees across adjoint terms; feeding a Phase-C VJP DAG back into `EGraphArena` with associativity/distributivity triggers $O(3^k)$ combinatorial node blowup past `HARD_MAX_NODES = 65,536` in 5–7 iterations. Phase D MUST remain strictly **acyclic, single-pass, and $O(|V|)$**.

1. **Single-Pass $O(|V|)$ Post-AD Peephole & Hashconsing CSE (`autodiff/peephole.rs`, `D06-22`, `D06-23`, `D06-30`, `D06-31`):**
   - Forward topological sweep with a flat open-addressed hashcons table collapsing duplicate primal/cotangent expressions in $O(1)$ amortized time (`D06-23`), folding `0.0 * dx -> 0.0` (on proven-finite cotangents), `1.0 * dx -> dx`, `dx + 0.0 -> dx`, `-(-dx) -> dx`, contracting `a * b + c -> fma(a, b, c)` outside `RoundingBarrier::ExactIeeeRn`, hoisting loop-invariant scale/mask header loads across `cu_seqlens` tiles (`LICM`, `D06-30`), and lowering `if/else` mask clamps to branchless `select()` (`D06-31`).
2. **Intra-Kernel `<= 40` VGPR Checkpointing & Static SLM Aliasing (`D06-11`, `D06-40`, `D19-06`, `D19-39`):**
   - Invokes live [`plan_checkpoints_with_budget(&graph, &profile, 40)`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/autodiff/register_checkpoint.rs#L256-L328) so every fused backward micro-kernel stays `<= 40` VGPRs (`>= 6` waves/SIMD on RDNA3/4 `wave32` and high warp occupancy on NVIDIA SMs, `spills_to_global == false`), then runs [`plan_slm_aliasing`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/arena_passes/slm_aliasing.rs#L42-L55) verifying total workgroup shared memory `<= min(profile.slm_bytes, 49_152)` (`D06-40`) at compile time.
3. **Two-Level Lock-Free Warp → SLM → Deterministic Split-K Gradient Reduction (`autodiff/warp_reduce.rs`, `D06-12`, `D06-25`, `D06-50`, `D19-32`):**
   - Verified subgroup-uniform by live [`arena_passes::uniformity_lattice`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/arena_passes/uniformity_lattice/mod.rs), every parameter/bias/norm gradient reduction lowers to:
     - **Stage 1 (Register Butterfly / Hardware Reduce, `0` SLM bytes):** 5-step `__shfl_xor_sync(0xFFFF_FFFF, g, offset)` (`redux.sync.add.s32` for `Q24.40` integer accumulators) on CUDA; `subgroupAdd(g)` on Vulkan/Metal/WGSL; `WaveActiveSum(g)` on DX12 (`32×` reduction in shared-memory writes).
     - **Stage 2 (CTA SLM → Fixed-Tree Split-K Workspace, `0` Global Atomics):** Lane `0` of each warp writes `slm_warp_sums[warp_id]`; after one workgroup barrier, warp `0` reduces `slm_warp_sums` and lane `0` writes deterministically to `split_k_workspace[cta_k_slice, param_idx]`, followed by a fixed-radix final reduction kernel (**100% batch-invariant Tier V2 determinism**, eliminating `D06-50` global `atomicAdd` stalls).

---

## 4. 3-Graph `CUgraphExec` (`G1`/`G2`/`G3`), Windows WDDM `AnvilTdrGuard`, AOT Packaging & `H0`–`H6` Lowering

### 4.1 Unifying Etalon CUDA (`sm_80..sm_120`), Static TMEM Verifier & Dynamic `libcublasLt` (`D19-01..03`, `D19-14`, `D19-33`)

1. **Retiring Split CUDA Technical Debt (`R-03`, `D19-29`, `D19-42`):**
   - Freezes legacy `!Send` [`crates/etalon-cuda`](file:///c:/github/etalon/crates/etalon-cuda/src/runtime.rs#L140-L148) (`Rc<DriverApi>`, external `nvcc`) and unifies `etalon-train::cuda_driver` onto `cudarc 0.19.8` (`Arc<CudaContext>`, non-blocking `compute_stream`, `prefetch_stream`, `copy_stream` overlapped via CUDA events `D19-34`) bound via **`cuDevicePrimaryCtxRetain`** (`D19-29`) so co-running inside Aether or Synth shares the primary context without `300–500 MiB` duplicate context VRAM.
2. **Lifting the `compute_89` / `.version 8.0` Cap to Hopper `sm_90a` & Blackwell `sm_100a`/`sm_120` (`D19-01`, `D19-02`, `D19-19`, `D19-20`, `D19-38`):**
   - Replaces [`arch_for_capability`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/numerical/execute/cuda.rs#L703-L713) and [`downgrade_ptx_isa`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/numerical/execute/cuda.rs#L724-L738) with capability-exact lowering:
     - **`sm_80` / `sm_86` (Ampere):** PTX `.version 8.0`, `mma.sync.aligned.m16n8k16`, double-buffered `cp.async` (`D06-37`).
     - **`sm_89` (Ada / Colab L4 `H4`):** PTX `.version 8.4`, `mma.sync` `e4m3`/`e5m2` FP8 + `cudaAccessPolicyWindow` L2 `PERSISTING` (`D19-03`).
     - **`sm_90a` (Hopper H100 `H5`, mandatory `a` suffix):** PTX `.version 8.5`, `ThunderKittens`-style (`D06-02`, `D19-02`) producer-consumer warp-group ping-pong: 1 TMA producer warp (`cp.async.bulk.tensor` + cluster multicast `D19-20`, `setmaxnreg.dec.sync.aligned 40`, `D19-19`) synchronized via hardware `mbarrier` (`D19-38`) feeding 2 consumer MMA warp-groups (`wgmma.mma_async`, `setmaxnreg.inc.sync.aligned 232`).
     - **`sm_100a` / `sm_120` (Blackwell B200 `H5` & RTX 50-series `H3`/`H4`):** PTX `.version 8.7`, `tcgen05.mma` (`m128n256k16` / 2-CTA cooperative MMA) accumulating directly in dedicated **`128 × 512 × 32-bit` Tensor Memory (`TMEM`)** (`D19-01`) with `MXFP4` / `RaZeR` `NVFP4` (`D02-01`) and fused `BF16 → FP8` epilogue casting (`D19-23`).
   - **Compile-Time `tcgen05.alloc` / `tcgen05.dealloc` TMEM CFG Verifier (`D19-33`, `D19-48`):** Because Blackwell hardware **never auto-deallocates TMEM on kernel exit**, `etalon-forge` enforces single-exit post-dominance verification (`verify_tmem_balanced_cfg`): every `tcgen05.alloc` must be post-dominated on **all** control-flow paths (including predicated early exits) by `tcgen05.wait` + `tcgen05.dealloc` prior to `ret;`, rejecting un-paired PTX fail-closed before module load.
3. **Dynamic `libloading` of `libcublasLt` (`etalon-train/src/cublas_lt/`, `D19-14`, `D19-46`):**
   - Resolves `cublasLtCreate`, `cublasLtMatmulDescCreate`, `cublasLtMatrixLayoutCreate`, `cublasLtMatmulAlgoGetHeuristic`, and `cublasLtMatmul` dynamically at runtime (`cublasLt64_13.dll`/`12.dll` on Windows; `libcublasLt.so.13`/`12` on Linux) with **zero compile-time C-linker dependency**.
   - Binds the pre-carved `32 MiB` static workspace slice from `EtalonDeviceArena` Region 5 (`maxWorkspaceBytes = 33_554_432`), enabling stream-capture-safe `cublasLtMatmul` inside `G1`/`G2`/`G3` and seamless fallback to shipped `etalon-train` AOT Tensor-Core `CUBIN`s when only `nvcuda.dll`/`libcuda.so.1` is installed.

### 4.2 3-Graph `CUgraphExec` Topology (`G1`, `G2`, `G3`) & Zero-Sync Conditional Execution

```mermaid
sequenceDiagram
    participant Host as "etalon-train Host (Zero-Alloc Loop)"
    participant Pin as "AnvilPinnedRing (4 KiB Page-Locked)"
    participant G1 as "G1 CUgraphExec Pool (5 cu_seqlens Buckets)"
    participant G2 as "G2 CUgraphExec (Radix Paged KV Rollouts)"
    participant G3 as "G3 CUgraphExec (Persistent-CTA MoE + Cond Optim)"

    Note over Host,G3: Cold Init (< 0.5-1.5 s): Carve 1 EtalonDeviceArena, Load .efatbin, Capture G1[5] + G2 + G3, Pin O-LoRA in L2 PERSISTING
    Host->>Pin: Tier-1 Write TrainControlUniforms (seed, lr, ring_slot) (< 2 us)
    Host->>G2: Online RLVR Step: Launch G2 m=16 Decode Steps (Shared Radix Prompt KV)
    G2-->>Pin: Device writes all_eos_done byte (Polled once per 16 steps)
    Host->>G1: Pack Rollouts / .q42 Episode -> Select Bucket {1024..16384} -> Launch G1 (< 250 ms WDDM Slice)
    G1->>G3: On-GPU GpuRadixSorter expert_offsets[E+1] + Warp-Vote __ballot_sync(!isfinite)
    G3->>G3: CUDA >= 12.4 cuGraphConditionalHandle (or Predicated Fallback): Run NorMuon/SOAP + Stiefel QR iff Finite; else Halve loss_scale & Dump FlightRecorder
```

1. **Graph Family `G1` — 5 Ragged `cu_seqlens` Varlen Buckets ($T_{\text{bucket}} \in \{1024, 2048, 4096, 8192, 16384\}$):**
   - Packs variable-length `.q42` subgraphs and `.vibe` episodes end-to-end into `[T_bucket, D]` (`< 3%` tail slack, `0` padding FLOPs). Device-resident `cu_seqlens` drives FlashAttention-Varlen/FA-3/FA-4 (`16×16` symbolic tile bitmask) while `doc_id[t] != doc_id[t-1]` resets chunked `GatedDeltaNet` states in SRAM (`D04-26`).
   - Pins active `2–48 MiB` Region-3 `O-LoRA` frames in the `32–96 MB` GPU L2 cache via `cudaStreamAttrAccessPolicyWindow` (`hitRatio = 1.0`, `hitProp = PERSISTING`, `missProp = STREAMING`, `D19-03`).
   - Supports **Tier-1 (`< 50 µs`)** `.vibe` uniform patching via `TrainControlUniforms` and **Tier-2 (`< 50 ms`)** `.vibe` `law` loss hot-swapping by recompiling only the terminal fused loss epilogue (`<= 5 ms` `EGraphArena` + background NVRTC `D19-21`) and calling **`cuGraphExecKernelNodeSetParams`** (`D06-24`, `D19-17`) with zero graph recapture.
2. **Graph `G2` — Persistent Copy-on-Write Radix-Prefix PagedAttention Rollout `CUgraphExec`:**
   - Wires [`RadixPrefixIndex`](file:///c:/github/etalon/crates/etalon-inference/src/runtime/kv/prefix/radix.rs#L56-L99) (`RADIX_PAGE_TOKENS = 16`) and `SequenceBlockTable` into Region 6 so all $G = 8$ Dr.GRPO completions share one physical prompt KV prefix (`87.5%` prompt KV savings, `D03-28`, `D11-23`) while `GatedDeltaNet` layers update fixed $O(1)$ recurrent state slots (`D04-35`). Polls mapped `all_eos_done` in `AnvilPinnedRing` once every $m = 16$ replays.
3. **Graph `G3` — Persistent-CTA Dropless MoE & Dual-Mode Conditional Optimizer:**
   - **Persistent-CTA `SonicMoE` (`D05-01`, `D05-07`):** Live [`GpuRadixSorter`](file:///c:/github/etalon/crates/etalon-nquin/src/radix/gpu.rs#L29-L36) sorts routed tokens on-GPU into `TILE_M = 64`-rounded `expert_offsets[E + 1]` (`0` `.item()` host sync). A fixed grid (`num_SMs * occupancy`) dynamically claims `64`-row tiles from `expert_offsets` in VRAM while `SparseCoalescedGradRing` (`D05-08`, `D19-25`) streams deduplicated active NVMe PLE/MoE row deltas over `prefetch_stream`.
   - **Zero-Sync `Inf`/`NaN` Step Gate (`D19-24`):** Selected once at initialization by `anvil-gpu::train_probe`:
     - *CUDA $\ge 12.4$:* Global norm reduction calls device-side `cudaGraphSetConditional(cond_handle, is_finite)` on a `CU_GRAPH_COND_TYPE_IF` subgraph wrapping `NorMuon` / `SOAP` / `AdamW8Bit` + `FP32` Stiefel QR retraction.
     - *CUDA $< 12.4$ & Portable Backends:* Unconditional launch of the fused optimizer kernel with a 1-instruction device predicate header (`if (*global_norm_finite_flag == 0u) { if (gid == 0) backoff_and_record_flight_dump(); return; }`), retiring all blocks in `< 3 µs` with **zero host stall** and identical numerical state transitions.

### 4.3 Windows WDDM `< 250 ms` `AnvilTdrGuard` & 60 FPS Desktop Coexistence (`D19-04`, `D19-05`, `D19-31`)

On consumer Windows laptops and workstations (`CU_DEVICE_ATTRIBUTE_TCC_DRIVER == 0`), submitting a multi-second PyTorch/Triton kernel stalls the desktop DWM compositor and triggers Windows' `2.0 s` Timeout Detection and Recovery (`DXGI_ERROR_DEVICE_REMOVED`, `D19-43`). `AnvilTdrGuard` eliminates this class of failure structurally:

1. **WDDM Detection & `< 180 ms` Nominal / `< 250 ms` Hard Slice Partitioning:**
   - Probes `tcc_driver = cuDeviceGetAttribute(CU_DEVICE_ATTRIBUTE_TCC_DRIVER)` on CUDA (or Windows DXGI/Vulkan non-MCDM display attachment).
   - Computes micro-step budget $N_{\text{micro\_per\_slice}} = \max\!\big(1,\ \lfloor 180\text{ ms} / \hat{t}_{\text{step}} \rfloor\big)$ from `DeviceRoof` + rolling CUDA event / Vulkan timestamp telemetry (`< 250 ms` p99 ceiling = **`8×` safety margin** below the `2.0 s` WDDM watchdog).
   - Whenever a single `T_bucket = 8,192` or `16,384` `G1` graph exceeds `180 ms` on a laptop `H3` GPU, `AnvilTdrGuard` instantiates `G1` as $S \in \{2, 4\}$ chained layer-group `CUgraphExec` segments (`G1_seg[0..S]`), keeping every individual WDDM command packet `< 180 ms` while sharing the exact same `EtalonDeviceArena` offsets!
2. **Medium/Low Queue Priority, Compositor Yields & Thermal Pacing (`D19-05`, `D19-15`, `D19-31`):**
   - Binds background `Posture P1` training to `cuStreamCreateWithPriority(..., min_prio)` / Vulkan `VK_QUEUE_GLOBAL_PRIORITY_MEDIUM_EXT` (below Aether's `HIGH` UI presentation queue, preventing `D19-47` starvation).
   - Inserts a `0.5–1.5 ms` timeline-semaphore / `cuEventQuery` compositor yield window between `< 250 ms` slices whenever Aether/Synth reports active interactive rendering, coupled to [`anvil_core::power`](file:///c:/github/anvil/crates/anvil-core/src/power.rs) `62°C–65°C` clock-hysteresis pacing (`THERMAL_TARGET_MILLICELSIUS = 62_000`, `D19-15`, `D19-31`) logged to 160-byte `TransactionMicroLedger` receipts.

### 4.4 Zero-Bloat AOT `CUBIN` (`.efatbin`) & Hardened BLAKE3 `ETALFORG`/`ETALPLCH` Strategy (`D06-15`, `D19-12`, `D19-13`, `D19-50`)

To achieve **`< 0.5–1.5 s` cold-start** on ephemeral Colab bursts and workstations *without* committing binary blobs into git or bloating WASM/mobile builds:

1. **Zero Fatbins in Git + Parameterized Kernel Canonicalization (`D19-36`):** Git stores **0 bytes** of `.cubin` binaries—only pure-Rust PTX/CUDA-C/WESL template emitters and a compact `QECP-87`-signed digest manifest `aot-fatbin-pins.cborld`. All 5 `G1` varlen buckets `{1024..16384}` share **one** shape-parameterized binary kernel per dtype/tile family (via kernel pointer/dim arguments on CUDA and SPIR-V specialization constants on Vulkan, `D19-36`), bounding the core AOT suite to `~18` canonical kernels (`FA-2/3/4`, `GatedDeltaNet` WY fwd/bwd, `SonicMoE` grouped GEMM, `ChunkedDualLseCrossEntropy`, `ForgeLogLogic`, `FusedResidualRmsNormFp8`, `KahanSrCast`, `NorMuon`, `SramSoap`, `AdamW8Bit`, `StiefelQr`).
2. **Target-Gated `.efatbin` (`*b"ETALFATB"`) Release Pack (`~6–10 MiB` Compressed Across `sm_80..sm_120`):**
   - Built offline by release CI (`cargo xtask build-aot-fatbins`) into a 64-byte-aligned directory container packing `sm_80, sm_86, sm_89, sm_90a, sm_100a, sm_120` slices compressed individually with `lz4_flex`, sealed with per-slice `BLAKE3` digests and a top-level `QECP-87` (`Ed25519 + ML-DSA-87`) signature.
   - Completely omitted on `wasm32`, macOS, and Android (`0 B` overhead). On Windows/Linux/Colab startup, `etalon-train::aot_fatbin` `mmap`s `etalon-train-kernels.efatbin`, verifies and decompresses **only the detected GPU's single SM slice** (`~1.2–1.6 MiB` in `< 5 ms` via SIMD `lz4_flex`), and loads it via `cuModuleLoadData` in `< 120 ms`. Novel user-authored `.vibe` physical laws compile asynchronously on a background NVRTC worker (`SpecializationMatrix` Tier 4, `D19-21`) and cache locally.
3. **Closing the `ETALPLCH` Integrity Gap (`D19-13`, `D19-50`):**
   - Live [`etalon-core/src/pipeline_cache.rs`](file:///c:/github/etalon/etalon-core/src/pipeline_cache.rs#L137-L229) uses a fixed non-cryptographic sentinel `HASH_SPACE_VALUE = 0xFEDCBA9_876543210` and restricts `adapter_key` to Vulkan. Without mutating `etalon-core`'s WebGPU `HEADER_VERSION = 1` layout, `etalon-forge::cache_envelope` wraps every persisted `ETALPLCH` SPIR-V/pipeline blob, Metal binary archive, and local NVRTC CUBIN inside a 64-byte **`ForgeVerifiedCacheEnvelope` (`*b"ETALFORG"`)** storing the full 256-bit `BLAKE3(canonical_dag_hash || anvil_profile.canonical_bytes() || device_uuid || payload_bytes)`. Any bit flip, truncation, or untrusted shader injection fails closed (`Err(CacheIntegrityError::Blake3Mismatch)`) before driver ingestion (`D19-50`).

### 4.5 Multi-Vendor Hardware Refraction Matrix Across `H0`–`H6` (`Spec §5.3`, `D19-06..11`, `D19-16`, `D19-18`, `D19-28`)

| [`anvil_gpu::AnvilHwProfile`](file:///c:/github/anvil/crates/anvil-gpu/src/specializer.rs#L65-L82) | Compiler Lowering Path (`etalon-forge` → Target) | Matrix / Subgroup Primitives & Coexistence Contract | Admitted Training Envelope |
| :--- | :--- | :--- | :--- |
| **`H0WasmWebGl2` (`0`)** | [`lower_compacted_native`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/emit/native_fast_path.rs#L84-L99) → `GlslEs300` (Display only) | **Fail-Closed Compute Exclusion (`D19-11`, `D19-44`):** `anvil-gpu::train_probe::admit_training` returns `Err(WebGl2LacksComputeAndSubgroups)`; preserves `Out06WebGl2Atlas` (`<= 14` TU). | **Inference / Atlas Display Only** (`0` training launches). |
| **`H1MobileWebGpu` (`1`)** | `ForgePointwiseIR` → in-memory `prism::Module` → WebGPU WGSL / SPIR-V | `has_coopmat: false`, `<= 31` raymarch steps, `16 KiB` SLM; TBDR on-chip tile-memory `subgroupAdd` reductions (`D19-18`) avoiding LPDDR round-trips. | `Posture P1` `HDC1` (`8,192`-bit) & `< 100 KiB` Philox `VeRA` (`D07-08`) personal skill vectors (`<= 20 MiB` `FIELD_LEAF_MAX_BYTES`). |
| **`H2DesktopIgpu` (`2`)** | `lower_compacted_native` → `Msl` 2.4 (`Apple`) / `SpirV` (`Xe-LP`/APU) + [`lower_entry_point_to_anvil_npu`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/emit/anvil_npu.rs) | Apple `simdgroup_matrix` + **`MTLStorageModeShared`** (`0` H2D DMA copies on `40,960 B` `.q42` SuperBlocks, `D19-09`); `AnvilNpu` (`AppleAne`/`IntelGna`, `D19-10`, `D19-35`) 2–5 W background `HDC1`/encoder offload. | `Posture P1` local `O-LoRA` ($K \in [2, 4], r \le 32$) & `15–128 MiB` `QualiaMicroP64` adaptation. |
| **`H3DesktopDgpu` (`3`)** | Native CUDA (`sm_86`/`89`/`120` `.efatbin` + `libcublasLt`) **or** `lower_compacted_native` → Vulkan `SpirV` / DX12 `HlslDxil` | **`< 250 ms` `AnvilTdrGuard` + `MEDIUM` queue priority**; Vulkan `VK_KHR_cooperative_matrix` (`16×16×16` F16/BF16→F32, `16×16×32` I8→I32 Tier V1, `D19-07`), `VK_NV_cooperative_vector` inline NTC/micro-MLPs (`D19-08`), RDNA3/4 `v_wmma` `wave32` `<= 40` VGPR (`>= 6` waves, `D19-06`), DX12 `SM 6.0–6.8` Wave/WorkGraphs (`D19-28`), zero-copy [`VulkanCudaInterop`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/cuda_exec_owner.rs#L171-L216) (`D19-16`). | `0.8B` full-FT (`3.6 GiB`), $K \in [2, 4]$ `O-LoRA`, 4K `PennyGS`/`IFT` `.10d`/`.emf` inverse rendering at 60 FPS UI lock. |
| **`H4WorkstationCoop` (`4`)** | Native CUDA `sm_89` `.efatbin` + `libcublasLt` + Vulkan CoopMat / `RAY_QUERY` | Full `G1`/`G2`/`G3` `CUgraphExec`, L2 `PERSISTING` adapter pinning (`D19-03`), `HALO` FP8 (`D02-02`), `SparseCoalescedGradRing` async NVMe prefetch (`D19-25`). | Colab L4 (24 GB): $K \in [4, 8], r \le 48$ `O-LoRA`, Dr.GRPO `G2` rollouts, and **30B+ MoE/PLE fine-tuning from NVMe**. |
| **`H5ExhibitionCinema` (`5`)** | Native CUDA `sm_90a` / `sm_100a` `.efatbin` + `libcublasLt` | Hopper TMA + `wgmma` warp-group ping-pong (`setmaxnreg`, cluster multicast, `mbarrier`) & Blackwell `tcgen05` TMEM + `MXFP4`/`RaZeR` `NVFP4` (`FA-3`/`FA-4`). | Colab A100/H100/B200 (80 GB+): $K \in [8, 16], r \le 64$ `O-LoRA`, full micro-model pretraining, multi-view Stokes `.emf` GRPO. |
| **`H6MultiDisplay` (`6`)** | `H4`/`H5` Per-GPU Engines + **`AnvilCollective`** | NCCL-free single-host CUDA IPC (`cuIpcGetMemHandle`) & Vulkan External Memory P2P Ring/2-Tree `AllReduce` (`D15-12`) + Context-Parallel Ring-Attention / 2-Pass `CP-GDN`. | Multi-GPU workstation (`G > 1`) & WAN `qualia-pouw` Guilds (`Streaming DiLoCo` + `DeMo` DCT over `quinn-proto`). |

---

## 5. Target Directory-Backed Module Tree (`< 500` Lines/File), Oracles & Wave `W1`–`W2` Packets

### 5.1 Planned Directory-Backed Module Trees (`qualiaDB/AGENTS.md` §0-B Compliant)

Every new or extended module is directory-backed and strictly capped at **`< 500` lines per `.rs` file** (note: [`anvil-gpu/src/specializer.rs`](file:///c:/github/anvil/crates/anvil-gpu/src/specializer.rs) is already `979` LOC, so all new training/WDDM/SM probes live in `anvil-gpu/src/train_probe/`):

```text
c:/github/etalon/
├── prism/                                  # 0 FILES TOUCHED, 0 LINES MODIFIED (Safe Boundary)
├── crates/etalon-wgsl-forge/src/
│   ├── egraph/
│   │   ├── flat_trie.rs                    # (~380 LOC) Zero-heap flat hashcons + semi-naive trie (D06-07)
│   │   ├── diff_legality.rs                # (~290 LOC) Kink, overflow & EFT RoundingBarrier guards (D06-13, D06-29)
│   │   └── joint_cost.rs                   # (~260 LOC) Phase-B (C_fwd + C_vjp + VGPR_TBR) extractor (D06-05)
│   ├── autodiff/
│   │   ├── activity.rs                     # (~310 LOC) Enzyme ActiveVal/UsefulAdj/ToBeRecorded + #[no_grad] (D06-04)
│   │   ├── hvp.rs                          # (~240 LOC) Dual-number ForwardJvp-over-ReverseVjp HVP (D06-10)
│   │   ├── peephole.rs                     # (~340 LOC) Phase-D O(|V|) acyclic peephole, LICM & hashcons CSE (D06-22..23)
│   │   └── warp_reduce.rs                  # (~360 LOC) Lock-free __shfl_xor_sync/subgroupAdd -> SLM -> Split-K (D06-12)
│   └── emit/
│       ├── slm_swizzle.rs                  # (~230 LOC) 128B XOR bank-conflict-free core-matrix layouts (D06-03, D19-26)
│       └── coopvec.rs                      # (~250 LOC) VK_NV_cooperative_vector inline NTC/micro-MLP emitter (D19-08)
├── crates/etalon-forge/src/
│   ├── lib.rs                              # (~70 LOC)  Re-exports etalon_wgsl_forge::* + new macro differentiable IR
│   ├── tensor_graph/
│   │   ├── mod.rs                          # (~140 LOC) ForgeTensorGraph & ForgeTensorOp definitions (D06-18)
│   │   ├── vjp_rules.rs                    # (~390 LOC) Certified macro-VJP templates & libcublasLt bindings (D06-41)
│   │   └── outline.rs                      # (~260 LOC) L-layer transformer/GDN sub-graph outlining (D06-39)
│   ├── remat/
│   │   ├── mod.rs                          # (~90 LOC)  RematPolicy & DeviceRoof cost model bridge
│   │   ├── checkmate_dp.rs                 # (~380 LOC) DaCe array-container Checkmate DP (< 6.4 ms) (D06-08, D06-09)
│   │   └── revolve.rs                      # (~310 LOC) Griewank-Walther k=16 binomial Revolve scheduler (D06-16)
│   ├── physics_adjoints/
│   │   ├── mod.rs                          # (~80 LOC)  Multi-physics adjoint registry
│   │   └── ift_holo.rs                     # (~370 LOC) O(1) #[no_grad] .10d HOLO/SDFB IFT copysign + Cone-AA (D06-17)
│   ├── ptx_verify/
│   │   └── tmem_cfg.rs                     # (~240 LOC) Blackwell tcgen05.alloc / tcgen05.dealloc CFG verifier (D19-33)
│   └── cache_envelope/
│       └── mod.rs                          # (~260 LOC) 64B ETALFORG BLAKE3 envelope over ETALPLCH/CUBIN (D19-13, D19-50)
└── crates/etalon-train/                    # NEW WORKSPACE CRATE
    ├── Cargo.toml
    └── src/
        ├── lib.rs                          # (~90 LOC)   Crate root (#![cfg_attr(not(feature = "std"), no_std)])
        ├── abi/
        │   ├── mod.rs                      # (~60 LOC)
        │   ├── tape_entry.rs               # (~210 LOC) 64B ForgeAutogradTapeEntry + offset_of! proofs (D06-27)
        │   └── control_uniforms.rs         # (~240 LOC) TrainControlUniforms + 64B FlightRecorderDump header
        ├── arena/
        │   ├── mod.rs                      # (~120 LOC) EtalonDeviceArena 7-region handle & alignment invariants
        │   ├── color_planner.rs            # (~390 LOC) Linear-scan lifetime coloring + overlap verifier (D06-08, D06-32)
        │   ├── slot_paging.rs              # (~340 LOC) 16 KiB slot_page_table DMoS LoD 3->0 pager (D21-01)
        │   └── sanctuary_scrub.rs          # (~210 LOC) < 1 ms synchronous VRAM & AnvilPinnedRing zeroization (D17-12)
        ├── cuda_driver/
        │   ├── mod.rs                      # (~280 LOC) cudarc 0.19 + cuDevicePrimaryCtxRetain + 3-stream events (D19-29)
        │   ├── pinned_ring.rs              # (~310 LOC) 4 KiB cuMemHostAlloc AnvilPinnedRing + ZeroizeOnDrop (D19-22)
        │   └── l2_persisting.rs            # (~190 LOC) cudaAccessPolicyWindow hitProp=PERSISTING O-LoRA pin (D19-03)
        ├── cublas_lt/
        │   └── mod.rs                      # (~380 LOC) Runtime libloading libcublasLt + 32 MiB static workspace (D19-14)
        ├── aot_fatbin/
        │   └── mod.rs                      # (~350 LOC) ETALFATB sm_80..sm_120 lazy lz4_flex slice loader + bg NVRTC (D19-12)
        ├── graphs/
        │   ├── mod.rs                      # (~110 LOC) ThreeGraphExecutor coordinator
        │   ├── g1_varlen.rs                # (~410 LOC) 5 cu_seqlens buckets + cuGraphExecKernelNodeSetParams (D06-24)
        │   ├── g2_radix_rollout.rs         # (~390 LOC) RadixPrefixIndex + Paged KV + m=16 EOS poll (Spec §4.2)
        │   ├── g3_moe_cond.rs              # (~430 LOC) GpuRadixSorter persistent-CTA SonicMoE + Cond/Pred Optim
        │   └── tdr_slicer.rs               # (~290 LOC) < 250 ms AnvilTdrGuard sub-graph slicer & UI yields (D19-04..05)
        ├── kernels/                        # (< 450 LOC/file) Dual-LSE CE, GDN WY, FA-3/4, Kahan+Philox SR, HALO/RaZeR
        └── optim/                          # (< 420 LOC/file) Polar-Express NorMuon, SRAM SOAP, AdamW8Bit, Stiefel QR

c:/github/anvil/
├── crates/anvil-gpu/src/train_probe/
│   ├── mod.rs                              # (~90 LOC)  Re-exported in anvil-gpu/src/lib.rs (specializer.rs untouched)
│   ├── admission.rs                        # (~160 LOC) Fail-closed H0WasmWebGl2 training rejection (D19-11, D19-44)
│   ├── wddm_tdr.rs                         # (~240 LOC) Windows WDDM vs TCC probe + < 180/250 ms slice budget (D19-04)
│   └── cuda_caps.rs                        # (~260 LOC) sm_80..sm_120, CUDA >= 12.4 CondGraph & CoopVec probe (D19-24)
└── crates/anvil-core/src/p64_residency.rs  # (+25 LOC -> 499 LOC, or split flags/hysteresis into p64_residency/mod.rs)
```

### 5.2 Five Mandatory Verification Oracles (`W1`–`W2` Acceptance Gates)

| Oracle ID | Verification Target | Deterministic Pass Criterion |
| :--- | :--- | :--- |
| **`O1-PRISM-ZERO`** | Safe-Boundary Immutability (`D06-44`, `D19-45`) | `git diff --exit-code etalon/prism etalon/prism-types` equals **`0` lines changed** across all waves. |
| **`O2-AD-PARITY`** | 4-Phase IR + Kink + IFT Numerical Exactness (`D06-13`, `D06-17`, `D06-33`) | `max_rel_err <= 1.0e-5` on [`ParityHarnessCase`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/abi_synthesis/cpu_gpu_parity.rs) CPU vs. CUDA/Vulkan/Metal against central `fp64` finite differences + `qualia-solvers` `ReverseTape`, explicitly testing $x = 0.0$ (`abs`/`clamp`), $x = 100.0$ (`softplus`/`log1mexp`), `two_sum` rounding barriers, and $\mathbf{g}\cdot\mathbf{d} = \pm 0.0$ tangential grazing IFT rays. |
| **`O3-ZERO-ALLOC`** | Bounded Compilation & Zero-Heap Hot Loop (`D06-05`, `D06-07`) | Phase-A `EGraphArena` terminates in **`<= 5.0 ms`** and **`<= 4,096` nodes** on associative stress DAGs; `DaCe`/Checkmate DP solves in **`< 6.4 ms`**; [`assert_no_alloc_calls`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/numerical/allocation_counter.rs) records **`0` heap allocations** across 1,000 `G1`/`G2`/`G3` replays, Tier-1 uniform patches, and `16 KiB` `slot_page_table` swaps. |
| **`O4-STATIC-HW`** | VGPR, SLM, Arena Coloring & Blackwell TMEM (`D06-11`, `D19-33`) | `estimated_peak_vgprs <= 40` (`>= 6` waves/SIMD on `rdna_class`), `aliased_bytes <= profile.slm_bytes`, `verify_no_live_interval_aliasing == Ok(())`, and `verify_tmem_balanced_cfg` rejects un-paired `tcgen05.alloc` early exits 100% fail-closed. |
| **`O5-WDDM-COLD`** | Windows Desktop Coexistence & Sub-Second Startup (`D19-04`, `D19-12`, `D19-50`) | On Windows WDDM (`TCC == 0`), 100% of GPU launches complete in **`< 250 ms` p99** while Aether/Synth maintains **`>= 58–60 FPS`** (`0` TDR resets); `.efatbin` / `ETALFORG` cold-start completes step 1 in **`< 0.5–1.5 s`**, and 1-bit-flipped cache blobs fail closed. |

### 5.3 Disjoint-Ownership Wave `W1` & `W2` Swarm Work-Packet Recommendations

| Packet ID | Wave | Model Tier | Owned Files / Directories (Disjoint Ownership) | Core Deliverables & Anchor IDs |
| :--- | :---: | :---: | :--- | :--- |
| **`WP-W1-A`** | `W1` | `pro` | `etalon-wgsl-forge/src/egraph/{flat_trie.rs, diff_legality.rs, joint_cost.rs}` | Zero-heap flat relational `EGraphArena` (`<= 4,096` nodes, `<= 12` iters, `<= 5 ms`), `DiffRewriteLegality` kink/overflow/`RoundingBarrier` guards, Phase-B joint forward+adjoint extraction (`D06-05`, `D06-07`, `D06-13`, `D06-29`). |
| **`WP-W1-B`** | `W1` | `pro` | `etalon-wgsl-forge/src/autodiff/{activity.rs, hvp.rs, peephole.rs, warp_reduce.rs}`, `src/emit/{slm_swizzle.rs, coopvec.rs}` | Enzyme `ToBeRecorded` activity analysis + `#[no_grad]` pruning, dual-number `HVP`, Phase-D $O(\|V\|)$ acyclic peephole + hashconsing CSE, lock-free warp→SLM→Split-K reduction + 128B XOR swizzle (`D06-04`, `D06-10..12`, `D06-22..23`, `D19-08`, `D19-26`). |
| **`WP-W1-C`** | `W1` | `pro` | `etalon-forge/src/{lib.rs, tensor_graph/*, remat/*, physics_adjoints/*, ptx_verify/*, cache_envelope/*}` | Macro `ForgeTensorGraph`, layer outlining, `DeviceRoof`-weighted `DaCe`/Checkmate DP (`< 6.4 ms`) + `Revolve` ($k=16$), `.10d` $O(1)$ IFT `copysign` + Cone-AA, Blackwell `tmem_cfg` verifier, 64B `ETALFORG` BLAKE3 cache envelope (`D06-08..09`, `D06-16..18`, `D19-13`, `D19-33`, `D19-50`). |
| **`WP-W1-D`** | `W1` | `pro` | `etalon-train/src/{lib.rs, abi/*, arena/*}`, `anvil-gpu/src/train_probe/*` | Bootstrap `crates/etalon-train`; 64B `#![no_std]` `ForgeAutogradTapeEntry`, 7-region `EtalonDeviceArena` (`256 B`/`16 KiB` alignments), linear-scan `ArenaColorPlanner`, `< 1 ms` Sanctuary scrubber, `H0WasmWebGl2` fail-closed gate & `WddmTdrProbe` (`D06-27`, `D06-32`, `D19-04`, `D19-11`, `D19-24`). |
| **`WP-W2-A`** | `W2` | `pro` | `etalon-train/src/{cuda_driver/*, cublas_lt/*, aot_fatbin/*}`, `xtask` `.efatbin` builder | Unified `cudarc 0.19` + `cuDevicePrimaryCtxRetain`, `sm_80..sm_120` lowering, dynamic `libloading` `libcublasLt` (`32 MiB` static workspace), `4 KiB` `AnvilPinnedRing`, L2 `PERSISTING` windows, `.efatbin` lazy `lz4_flex` loader (`< 0.5 s` cold-start, `D19-01..03`, `D19-12`, `D19-14`, `D19-22`, `D19-29`). |
| **`WP-W2-B`** | `W2` | `pro` | `etalon-train/src/graphs/{mod.rs, g1_varlen.rs, g2_radix_rollout.rs, g3_moe_cond.rs, tdr_slicer.rs}` | 3-Graph `CUgraphExec` (`G1` 5 varlen buckets + `cuGraphExecKernelNodeSetParams`, `G2` `RadixPrefixIndex` Paged KV rollouts, `G3` `GpuRadixSorter` persistent-CTA `SonicMoE` + `cuGraphConditionalHandle`/predicated optimizer) & `< 250 ms` `AnvilTdrGuard` slicer (`D06-24`, `D19-04..05`, `D19-17`). |

---

**Navigation:** [← Volume 00: Workspace & ABI Ground Truth](00-workspace-crate-and-abi-ground-truth.md) | [Master Spec v2.0](../QualiaDB-Etalon-Prism-Differentiable-Neuro-Symbolic-Training-Specification-v2.md) | [Domain `D06` Dossier](../dossier/domains/d06-compiler-ir-autodiff-egraphs-rematerialization.md) | [Domain `D19` Dossier](../dossier/domains/d19-hardware-specific-lowering-desktop-coexistence.md)
