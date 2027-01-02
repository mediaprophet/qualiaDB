# Domain 6 (`D06`): Compiler IR, Autodiff, E-Graphs & Rematerialization (`D06-01` .. `D06-50`)

**Navigation:** [← D05](d05-moe-routing-grouped-kernels-nvme-offloading.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D07 →](d07-multi-adapter-peft-orthogonal-subspaces-merging.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D06` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D06-01` .. `D06-50`) |
| **`ADOPT_DIRECT`** | **`32`** (`64%`) |
| **`ADAPT_TO_ARENA_IR`** | **`5`** (`10%`) |
| **`ALREADY_SUPERSEDED`** | `6` (`12%`) |
| **`REJECT_HINDERANCE`** | `7` (`14%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`37` / `50`** (`74%`) |
| **Mean Architectural Impact Score** | **`7.98 / 10`** (`14` rated `10/10`, `33` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-forge` (38), `etalon-train` (11), `etalon/prism` (1) |

---

## Top 3 Domain 6 Breakthroughs

1. **4-Phase DiffRewriteLegality EGraphArena + Enzyme-Style Activity Analysis (D06-04 + D06-05 + D06-13):** Bounds Phase-A saturation (≤ 4,096 nodes, ≤ 5 ms), prevents O(3^k) post-AD explosion, eliminates dead primals before Phase-C linear-time O(|V|) AD, and preserves **untouched etalon/prism**.
2. **Bandwidth-Weighted Checkmate DP + Revolve + O(1) IFT (D06-08 + D06-16 + D06-17):** Cuts T=2,048 dissipative .qac/.emf/.m64 wavefields from **64 GiB → 512 MiB** (128× VRAM drop) and differentiates .10d HOLO raymarching in **1 evaluation** (O(1) tape memory).
3. **AOT CUBIN sm_80..sm_120 + ETALPLCH + ThunderKittens Warp-Group Templates (D06-02 + D06-15):** Delivers **< 0.5 s cold-start** (vs 20s–3min PyTorch/Triton JIT) and peak Hopper/Blackwell utilization inside static CUgraphExec.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Polluting etalon/prism Safe Boundary (D06-44):** Injecting autograd, CUDA, or .q42 nodes into #![forbid(unsafe_code)] prism breaks WebGPU security auditing and downstream Servo/Firefox compatibility.
2. **Unrestricted Post-AD E-Graph Saturation (D06-45):** Triggers combinatorial O(3^k) node blowup past 65,536 nodes in 5–7 iterations, freezing .vibe hot-reloads and risking OOM during compilation.

## Global Top-50 Priority Backlog Anchors Originating in D06

- **Rank #02** (`W2`, `D19-12`, `D19-13`, `D06-15`): Shipped AOT CUBIN Fatbins (sm_80..sm_120) + BLAKE3 ETALPLCH SPIR-V Binary Caches + Dynamic libcublasLt → *etalon-train, etalon-core*
- **Rank #08** (`W1`, `D06-05`, `D06-04`, `D06-13`): 4-Phase DiffRewriteLegality EGraphArena (<= 5 ms) + Enzyme Activity Analysis + Zero Post-AD Saturation → *etalon-forge*
- **Rank #32** (`W2`, `D19-01`, `D19-02`, `D06-02`): Hopper TMA/wgmma & Blackwell tcgen05 + TMEM Producer-Consumer Warp-Group Ping-Pong Templates in etalon-forge → *etalon-forge, etalon-train*
- **Rank #34** (`W1–W2`, `D06-05`, `D06-06`, `D06-08`): Fused Residual + Next-RMSNorm Writeback Prologue + DeviceRoof Bandwidth-Weighted Checkmate Linear-Scan Aliasing → *etalon-forge*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D06-01` .. `D06-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d06-01"></a>`D06-01` | Mirage Hierarchical μGraph Tile Superoptimization ([Wu et al., 2024/2025](https://arxiv.org/abs/2405.05751)) | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **10/10** | Discovers cross-kernel/block/thread fusions (up to **3.3×** speedup, OSDI'25); run **offline** to synthesize certified μGraph templates baked into etalon-forge AOT CUBINs (never live Z3 SMT in user hot-path). |
| <a id="d06-02"></a>`D06-02` | ThunderKittens Producer-Consumer Warp-Group Ping-Pong ([Spector et al., 2024/2025](https://arxiv.org/html/2511.13940v1)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Structures 16×16 register/SMEM tiles with async TMA warp-specialization; ideal PTX lowering template for etalon-train FlashAttention-3/4, GDN, and multi-GPU persistent kernels. |
| <a id="d06-03"></a>`D06-03` | TileLang Composable Tiled Layout Inference ([Wang et al., 2025](https://arxiv.org/html/2504.17577v2)) | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **9/10** | Separates dataflow tile ops from explicit memory-hierarchy scheduling (alloc_shared, Pipelined, use_swizzle); adopt its declarative swizzle/layout rules inside etalon-forge codegen. |
| <a id="d06-04"></a>`D06-04` | Enzyme Read-Only & Differential Activity Analysis ([Moses & Churavy, 2020](https://enzyme.mit.edu/)) | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Runs pre-AD activity and differential-use analysis (to-be-recorded minimization) prior to Phase-C ForgeDiff, avoiding caching dead primals and slashing tape VRAM. |
| <a id="d06-05"></a>`D06-05` | 4-Phase DiffRewriteLegality EGraphArena + ForgeDiff | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Strictly bounds Phase-A forward saturation (max_nodes = 4,096, ≤ 5 ms), Phase-B joint Fwd+VJP extraction, Phase-C linear-time O(∣V∣) SSA AD, and Phase-D acyclic peephole (zero post-AD saturation). |
| <a id="d06-06"></a>`D06-06` | Fused Delta Attention Residuals (AttnRes) + RMSNorm ([arXiv:2605.18855](https://arxiv.org/html/2605.18855v1)) | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **8/10** | Routes over per-sublayer deltas (h_l + Σ α\_i v_i) to avoid routing collapse while keeping additive residual preservation; fuse writeback with next-layer RMSNorm in ForgePointwiseIR. |
| <a id="d06-07"></a>`D06-07` | egglog Flat Relational Trie E-Matching ([Willsey et al., 2023](https://arxiv.org/abs/2304.04332)) | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **9/10** | Unifies Datalog semi-naive evaluation with equality saturation; port the relational trie e-matching loop into **zero-heap** fixed-capacity EGraphArena arrays (no HashMap heap allocs). |
| <a id="d06-08"></a>`D06-08` | Bandwidth-Weighted Checkmate DP + Linear-Scan Aliasing ([Jain et al., 2020](https://arxiv.org/abs/1910.02653)) | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Solves optimal rematerialization over ForgeTensorGraph macro-nodes (up to **5.1×** larger inputs) weighted by DeviceRoof HBM cost, paired with linear-scan buffer coloring into one EtalonDeviceArena. |
| <a id="d06-09"></a>`D06-09` | DaCe Array-Level Container Remat AD ([arXiv:2509.02197](https://arxiv.org/html/2509.02197v1)) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Assigns rematerialization decision variables at coarse array/tensor-slab granularity instead of scalar ops, shrinking solver runtime to < 6.4 ms and supporting scientific PDE loops. |
| <a id="d06-10"></a>`D06-10` | Dual-Number ForwardJvp-over-ReverseVjp HVP | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Computes exact Hessian-vector products in O(1) memory overhead for .10d curvature/eikonal regularization losses without materializing dense Hessians. |
| <a id="d06-11"></a>`D06-11` | Register-Budgeted (≤ 40 VGPR) Intra-Kernel Checkpointing | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Extends autodiff::register_checkpoint::plan_checkpoints_with_budget to keep >= 6 waves/SIMD on RDNA3/4 and NVIDIA SM occupancy during fused physics/loss backward passes. |
| <a id="d06-12"></a>`D06-12` | Two-Level Lock-Free Warp-Reduce → SLM → Split-K | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Reduces parameter gradients via `__redux_sync`/`__shfl_xor_sync` (subgroupAdd on Vulkan/Metal/WGSL) → CTA SLM → deterministic split-K workspace, avoiding global atomic stalls. |
| <a id="d06-13"></a>`D06-13` | Algebraic Kink-Guarding (abs, sqrt, atan2, log1p) | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Phase-A DiffRewriteLegality blocks ∣x∣ → √(x²) and ln(exp(x)) → x rewrites that produce 0/0 = NaN subgradients or mask FP32 exp overflow (x > 88.7). |
| <a id="d06-14"></a>`D06-14` | Polyhedral Affine Loop Tile Fusion | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **8/10** | Fuses nested spatial stencil loops (.emf Maxwell-Yee, .qac FDTD, .m64 thermal) into single-pass L1/SLM tiles prior to Revolve checkpointing. |
| <a id="d06-15"></a>`D06-15` | AOT CUBIN sm_80..sm_120 + ETALPLCH SPIR-V Pre-Warming | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Ships pre-compiled fatbins and BLAKE3-keyed SPIR-V binary caches inside signed binaries for **< 0.5 s cold-start**; reserves background NVRTC strictly for novel user .vibe laws. |
| <a id="d06-16"></a>`D06-16` | Griewank-Walther Revolve Binomial Checkpointing | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Schedules T = 2,048 dissipative .m64/.qac/.emf timesteps across k = 16 static arena slots (64 GiB → 512 MiB VRAM). |
| <a id="d06-17"></a>`D06-17` | Implicit Function Theorem (IFT) #[no_grad] Root Loop AD | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Differentiates < 32-step .10d HOLO/SDFB sphere-tracing in **one single evaluation (O(1) tape memory)** using unnormalized g = ∇\_p f(p\*) with WGSL-safe select(-1, 1, s >= 0) copysign. |
| <a id="d06-18"></a>`D06-18` | ForgeTensorGraph + ForgePointwiseIR Two-Level Split | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Isolates coarse certified macro-VJPs (GEMM, FA, GDN, MoE) from ≤ 512-op micro-kernel e-graphs, keeping compile times bounded and deterministic. |
| <a id="d06-19"></a>`D06-19` | SiExponents & CoordFrame Pre-IR Dimensional Gate (NS-WP3) | `ALREADY_SUPERSEDED` | `etalon-forge` | **9/10** | Already live on 0.0.41.8; rejects dimensionally inconsistent .vibe/.emf/.10d laws before e-graph saturation or autodiff begins. |
| <a id="d06-20"></a>`D06-20` | AnvilCapabilityProfile L1 I-Cache Cost Model (32–64 KB) | `ALREADY_SUPERSEDED` | `etalon-forge` | **9/10** | Already live; prevents aggressive unrolling/inlining from thrashing GPU L1 instruction caches during Phase-B extraction. |
| <a id="d06-21"></a>`D06-21` | Zero-Parse lower_compacted_native → prism::Module | `ALREADY_SUPERSEDED` | `etalon-forge` | **10/10** | Already live; lowers validated IR directly in memory to Vulkan/Metal/DX12/WebGPU with **0 lines changed in etalon/prism**. |
| <a id="d06-22"></a>`D06-22` | Dead-Cotangent Pruning & Zero/One Folding (Phase-D) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Linear-time O(∣V∣) post-AD pass eliminates zero-gradient branches (frozen trunk parameters) and folds `0*dx`, `1*dx`, and fma contractions. |
| <a id="d06-23"></a>`D06-23` | Hashconsing Common Subexpression Elimination (CSE) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Collapses identical primal/adjoint subtrees in O(1) amortized per node inside Phase-D without risking e-graph blowup. |
| <a id="d06-24"></a>`D06-24` | cuGraphExecKernelNodeSetParams Tier-2 Hot-Patching | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Swaps only the recompiled loss epilogue kernel node in-place in **< 50 ms** on .vibe law edits with zero weight reallocation. |
| <a id="d06-25"></a>`D06-25` | Uniformity Lattice Analysis (NS-WP2) for Subgroup Ops | `ALREADY_SUPERSEDED` | `etalon-forge` | **9/10** | Already live; proves warp/subgroup-uniform control flow before emitting `__redux_sync` or subgroupAdd reductions. |
| <a id="d06-26"></a>`D06-26` | SLM Bank-Conflict Swizzling & Lifetime Aliasing | `ALREADY_SUPERSEDED` | `etalon-forge` | **9/10** | Already live in etalon-wgsl-forge::arena_passes::slm_aliasing; extend with TileLang-style XOR swizzle layouts for mma.sync/wgmma tiles. |
| <a id="d06-27"></a>`D06-27` | Static 64-Byte ForgeAutogradTapeEntry ABI | `ADOPT_DIRECT` | `etalon-train` | **10/10** | #[repr(C, align(8))] cache-line-aligned descriptor encoding invariant EtalonDeviceArena byte offsets; mmap-safe with zero u128/bool UB. |
| <a id="d06-28"></a>`D06-28` | Canonical BLAKE3 Kernel Deduplication Key | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Keys ETALPLCH SPIR-V and AOT CUBIN caches on canonical hashed DAG + AnvilHwProfile, enabling instant warm startup. |
| <a id="d06-29"></a>`D06-29` | Fused FMA + Rounding-Mode Annotation (rn/rz) | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Preserves IEEE rounding boundaries where two_sum error-free transforms require non-contracted a + b / a \* b. |
| <a id="d06-30"></a>`D06-30` | Loop-Invariant Code Motion (LICM) Across cu_seqlens Tiles | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Hoists scale factors, inverse dims, and Q42LEX mask header loads out of inner K/V tile loops. |
| <a id="d06-31"></a>`D06-31` | Branchless select() Predication Inside Pointwise Epilogues | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Eliminates warp divergence on SHACL mask checks and copysign grazing clamps in WGSL/PTX. |
| <a id="d06-32"></a>`D06-32` | Reverse-Pass In-Place Buffer Reuse (Linear-Scan Coloring) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Immediately recycles dead upstream cotangent slabs dY into dX buffers along the static tape, shrinking peak activation arena by 25–35%. |
| <a id="d06-33"></a>`D06-33` | Dual CPU / GPU ParityHarnessCase Verification (NS-WP1) | `ALREADY_SUPERSEDED` | `etalon-forge` | **9/10** | Already live; extend with fp64 finite-difference gradient checks (max_rel_err ≤ 1e-5) for Wave W1 AD gate. |
| <a id="d06-34"></a>`D06-34` | Fused Epilogue Codegen for QUDT Unit Conversions | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Folds constant SI scale factors (mm → m, nm → m) into neighboring GEMM/loss epilogues at zero runtime cost. |
| <a id="d06-35"></a>`D06-35` | Constant-Memory Broadcasting of Small Uniforms (≤ 64 KiB) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Places TrainControlUniforms and Polar Express coefficients in CUDA constant/uniform cache for single-cycle broadcast across all threads. |
| <a id="d06-36"></a>`D06-36` | Vectorized ld.global.v4.b32 (128-bit) Memory Coalescing | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Enforces 16-byte/64-byte alignment in EtalonDeviceArena so every load/store emits peak-bandwidth 128-bit transactions. |
| <a id="d06-37"></a>`D06-37` | Async cp.async / TMA Double-Buffered SMEM Pipeline | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Hides global HBM latency behind Tensor Core MMA on Ampere (cp.async), Hopper/Blackwell (TMA). |
| <a id="d06-38"></a>`D06-38` | Explicit #[no_grad] Annotation Propagation | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Allows users and .vibe laws to prune non-differentiable index/root-finding subgraphs automatically in Phase-C. |
| <a id="d06-39"></a>`D06-39` | Sub-Graph Outlining for Repeated Transformer Layers | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Compiles one canonical layer body and replays it L times via offset table inside G1, cutting compile time and I-cache pressure by L×. |
| <a id="d06-40"></a>`D06-40` | Static Shared-Memory Budget Verification (≤ 48 KB Portable) | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Enforces backend-specific SLM caps across H1–H5 at compile time, failing cleanly before driver launch errors. |
| <a id="d06-41"></a>`D06-41` | Custom VJP Registration for External libcublasLt Calls | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Pairs every macro DequantGemm node with exact analytical (dA = dY B^T, dB = A^T dY) lowering without tracing inside vendor BLAS. |
| <a id="d06-42"></a>`D06-42` | Epilogue Fusion of RMSNorm + FP8 Quantization | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Writes normalized activations directly as quantized E4M3 + block scale, eliminating an entire BF16 HBM round-trip per layer. |
| <a id="d06-43"></a>`D06-43` | Inline PTX Escape Hatch in etalon-forge (CUDA Backend Only) | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Exposes tcgen05, wgmma, and `__redux_sync` strictly inside etalon-train/etalon-forge CUDA emitters—never inside prism. |
| <a id="d06-44"></a>`D06-44` | Polluting etalon/prism AST With Autodiff / .q42 / PTX Nodes | `REJECT_HINDERANCE` | `etalon/prism` | **1/10** | Violates etalon/AGENTS.md and NS-WP2 safe-boundary invariant (#![no_std], #![forbid(unsafe_code)] shared with Servo/Firefox). prism/ MUST have **0 lines modified**. |
| <a id="d06-45"></a>`D06-45` | Unrestricted Post-AD E-Graph Equality Saturation | `REJECT_HINDERANCE` | `etalon-forge` | **1/10** | Product and chain rules duplicate forward subexpressions; post-AD associativity/distributivity blows up O(3^k) past HARD_MAX_NODES = 65,536 in 5–7 iterations, hanging the compiler. |
| <a id="d06-46"></a>`D06-46` | Linking Heavy C++ LLVM / MLIR / Z3 JIT at Runtime | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Adds 100+ MB binary bloat, C++ ABI fragility, multi-second JIT stalls, and breaks #![no_std]/WASM/portable safety; run superoptimization offline only (D06-01). |
| <a id="d06-47"></a>`D06-47` | Unchecked Real-Number Algebraic Rewrites (∣x∣ → √(x²)) | `REJECT_HINDERANCE` | `etalon-forge` | **1/10** | Turns valid subgradient 0.0 at x=0 into 0/0 = NaN and masks exp(x) overflow past 88.7; forbidden by DiffRewriteLegality (D06-13). |
| <a id="d06-48"></a>`D06-48` | Full-Tape Uncheckpointed Storage Inside ≤ 31-Step Raymarching | `REJECT_HINDERANCE` | `etalon-forge` | **1/10** | Explodes register pressure past 96+ VGPRs (dropping occupancy to 1–2 waves) and yields 0.0 silhouette gradients on discontinuous discard; use O(1) IFT + Cone-AA (D06-17). |
| <a id="d06-49"></a>`D06-49` | Python-Ast/Bytecode Tracing Autograd (torch.fx / Dynamo) | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Reintroduces graph breaks, host GIL overhead, and dynamic shape recompilation storms; replaced by static two-level etalon-forge IR. |
| <a id="d06-50"></a>`D06-50` | Non-Deterministic Global atomicAdd Gradient Reductions | `REJECT_HINDERANCE` | `etalon-forge` | **2/10** | Contends heavily across CTAs and destroys Tier V2 determinism; use two-level lock-free warp→SLM→split-K reduction (D06-12). |

---

**Navigation:** [← D05](d05-moe-routing-grouped-kernels-nvme-offloading.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D07 →](d07-multi-adapter-peft-orthogonal-subspaces-merging.md)
