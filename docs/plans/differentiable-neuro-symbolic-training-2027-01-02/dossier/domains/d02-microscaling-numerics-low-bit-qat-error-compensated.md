# Domain 2 (`D02`): Microscaling Numerics, Low-Bit QAT & Error-Compensated Arithmetic (`D02-01` .. `D02-50`)

**Navigation:** [← D01](d01-matrix-orthogonal-kronecker-subspace-optimizers.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D03 →](d03-attention-kernels-sparse-masks-ultra-long-context.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D02` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D02-01` .. `D02-50`) |
| **`ADOPT_DIRECT`** | **`26`** (`52%`) |
| **`ADAPT_TO_ARENA_IR`** | **`13`** (`26%`) |
| **`ALREADY_SUPERSEDED`** | `5` (`10%`) |
| **`REJECT_HINDERANCE`** | `6` (`12%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`39` / `50`** (`78%`) |
| **Mean Architectural Impact Score** | **`7.34 / 10`** (`8` rated `10/10`, `21` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (23), `etalon-model` (18), `etalon-forge` (6), `qualia-pouw` (3) |

---

## Top 3 Domain 2 Breakthroughs

1. **Kahan/Dekker (w_bf16, resid_fp8) + Philox-4x32 Stochastic Rounding (D02-09 + D02-27):** s = w + u; e = u - (s - w); r' = r + e; w' = SR_philox(s, r'). Uses exactly **3 B/param** (vs 4 B/param FP32 master or 16 B/param FP32+AdamW), zero heap, zero host RNG state, and 100% CUgraphExec replay-safe.
2. **HALO Warp-Shuffle Hadamard + Tile-Scaled FP8/MXFP4 (D02-02 + D02-11 + D02-20):** Eliminates delayed per-tensor amax histories via 1×128/128×128 online block scaling + O(d log d) butterfly Hadamard smoothing (1.41–1.82× end-to-end speedup with < 1% accuracy gap).
3. **ParetoQ 1.58-Bit QAT + RaZeR NVFP4 (D02-01 + D02-04):** Remaps redundant -0 in NVFP4 (-31% to -35% PPL loss) and anneals micro-models directly to .p64 TERNARY_158 (0.2 B/param deployed weight footprint) for H1/H2 edge inference.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Delayed Per-Tensor FP8 amax History (D02-45):** Stale global scaling factors overflow on sudden .vibe/MoE activation spikes and force host-synchronized rollback logic that breaks CUgraphExec and WDDM latency budgets.
2. **QuZO / MeZO Zeroth-Order SPSA (D02-46):** Trading exact VJP for noisy finite-difference probes blows up step count by orders of magnitude on > 100M models and destroys multi-physics .10d/.emf convergence.

## Global Top-50 Priority Backlog Anchors Originating in D02

- **Rank #04** (`W2`, `D02-09`, `D02-27`, `D01-33`): Kahan/Dekker (w_bf16, resid_fp8) Master Weights + Philox-4x32 Stochastic Rounding + 8-Bit Blockwise AdamW → *etalon-train*
- **Rank #21** (`W2`, `D02-02`, `D02-01`, `D02-06`): HALO Warp-Shuffle Hadamard FP8/MXFP4 Prologue + RaZeR NVFP4 -0.0 Remapping + Offline SpinQuant Trunk Folding → *etalon-train, etalon-model*
- **Rank #35** (`W3–W5`, `D02-03`, `D16-08`): Ozaki Split-Scheme CRT INT8 Exact GEMM on 16×16×32 CoopMat + Batch-Invariant Fixed-Tile Split-K Reductions → *etalon-forge, qualia-pouw*
- **Rank #37** (`W3–W4`, `D02-04`, `D07-08`): ParetoQ Continual 16b -> 1.58b QAT (.p64 TERNARY_158) + Philox-Regenerated VeRA (< 100 KiB) for H1 Mobile → *etalon-train, etalon-model*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D02-01` .. `D02-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d02-01"></a>`D02-01` | RaZeR Redundant-Zero NVFP4 Remapping ([Chen et al., 2026](https://arxiv.org/html/2501.04052v3)) | `ADAPT_TO_ARENA_IR` | `etalon-model` | **9/10** | Repurposes NVFP4's redundant -0 encoding as a per-block special quantization value, cutting perplexity loss by 31–35% at identical 4-bit footprint; emit lookup-decoded PTX/WGSL epilogue inside etalon-forge. |
| <a id="d02-02"></a>`D02-02` | HALO Warp-Shuffle Hadamard FP8/INT8/FP6 ([Ashkboos et al., 2025](https://arxiv.org/html/2501.02625v3)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Applies fast Walsh-Hadamard transform via warp butterfly shuffles prior to low-bit quantization, achieving 1.41–1.82× training speedup in INT8/FP8 with < 1% gap; integrates seamlessly into G1 fused projections. |
| <a id="d02-03"></a>`D02-03` | Ozaki Scheme II CRT-Modular INT8 GEMM ([Ozaki et al., 2025/2026](https://arxiv.org/abs/2504.08009)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Emulates exact FP32/FP64 matrix products via Chinese Remainder Theorem over 16×16×32 INT8 CoopMat / dp4a tiles; unlocks high-accuracy scientific .emf/.10d adjoints and Tier V1 integer reproducibility. |
| <a id="d02-04"></a>`D02-04` | ParetoQ 16b→1.58b QAT Annealing ([Liu et al., 2025](https://arxiv.org/pdf/2502.02631)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Unifies sub-4-bit quantization grids and optimal FPT→QAT switch ratios for ternary 1.58-bit training; targets .p64 TERNARY_158 micro-models (15–48 MiB) directly for edge H1/H2 deployment. |
| <a id="d02-05"></a>`D02-05` | COAT FP8 Optimizer & Activation Compression ([Xi et al., 2024/2025](https://arxiv.org/abs/2410.19313)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Applies dynamic-range expansion to compress optimizer states and activations in FP8 (1.57× speedup, 1.65× memory cut vs BF16); maps cleanly into fixed EtalonDeviceArena slabs. |
| <a id="d02-06"></a>`D02-06` | SpinQuant Learned Cayley Rotations ([Liu et al., 2024/2025](https://arxiv.org/abs/2405.16406)) | `ADOPT_DIRECT` | `etalon-model` | **9/10** | Learns orthogonal rotations folded offline into adjacent linear weights to suppress activation outliers (45% gap reduction vs QuaRot); zero runtime overhead on .p64 trunks. |
| <a id="d02-07"></a>`D02-07` | OstQuant Orthogonal + Scaling Transforms ([Hu et al., 2025](https://arxiv.org/abs/2501.13987)) | `ADOPT_DIRECT` | `etalon-model` | **9/10** | Jointly optimizes orthogonal rotations and channel scales for W4A4KV4 (32% gap reduction on Llama-3-8B); apply offline during .p64 trunk import in etalon-model-io. |
| <a id="d02-08"></a>`D02-08` | QuaRot Outlier-Free Random Hadamard Folding (Ashkboos et al., 2024) | `ALREADY_SUPERSEDED` | `etalon-model` | **6/10** | Effective offline rotation baseline; superseded for new .p64 trunk imports by SpinQuant (D02-06) and OstQuant (D02-07). |
| <a id="d02-09"></a>`D02-09` | Kahan/Dekker (w_bf16, resid_fp8) + Philox SR (etalon df64 + Micikevicius) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Stores master weights in 3–4 B/param using Knuth two_sum error-free transforms and Philox-4x32 stochastic rounding in registers, eliminating small-update stagnation while streaming 2B/1B weights. |
| <a id="d02-10"></a>`D02-10` | Jetfire Per-Block INT8 Dataflow ([Xi et al., 2024](https://arxiv.org/abs/2403.12422)) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Quantizes activations, weights, and gradients in 32×32 blocks directly in INT8; serves as fallback fast-path on pre-Hopper sm_80/86 (H3) GPUs lacking native FP8 Tensor Cores. |
| <a id="d02-11"></a>`D02-11` | MXFP8 / MXFP6 / MXFP4 OCP Block Scaling (Rouhani et al., 2023) | `ADOPT_DIRECT` | `etalon-model` | **10/10** | Shares E8M0 power-of-two scale per 32-element micro-block, eliminating delayed per-tensor amax syncs; extends etalon-model::ggml::{fp8, mxfp4} directly for Blackwell sm_100a/120 training. |
| <a id="d02-12"></a>`D02-12` | SwitchBack INT8 W/X + BF16 Wgrad ([Wortsman et al., 2023](https://arxiv.org/abs/2304.13013)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Keeps weight-gradient GEMM in BF16 while accelerating forward/input-grad in INT8; useful on H3 RTX 30/40 series when Hadamard HALO overhead is unwanted. |
| <a id="d02-13"></a>`D02-13` | FP6-LLM Quantized Weight-Only Tensor Core (Xia et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-model` | **7/10** | Packs 6-bit weights (E3M2) with bit-sliced dequant in registers; useful for memory-bound H3/H4 decode/LoRA trunks between 4-bit and 8-bit tiers. |
| <a id="d02-14"></a>`D02-14` | QuIP# E8 Lattice Vector Quantization ([Tseng et al. 2024](https://arxiv.org/abs/2402.04396)) | `ADAPT_TO_ARENA_IR` | `etalon-model` | **8/10** | Uses incoherence processing + E8P lattice codebooks for 2-bit trunk weights; read-only LUT fits in L1/constant memory for frozen .p64 trunks during O-LoRA training. |
| <a id="d02-15"></a>`D02-15` | AQLM Additive Codebook Quantization (Egiazarian et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-model` | **6/10** | High quality at 2–3 bits via multi-codebook lookup; dequant ALU overhead hurts throughput on compute-bound H4/H5 training batches compared to NVFP4/MXFP4. |
| <a id="d02-16"></a>`D02-16` | PV-Tuning Fine-Tuning Codebook Quantization (Malinovskii et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Alternates continuous latent updates with discrete codebook assignment; use only offline when sealing static .p64 base trunks, never inside live WDDM user sessions. |
| <a id="d02-17"></a>`D02-17` | DuQuant Dual Rotation + Permutation (Lin et al., 2024) | `ALREADY_SUPERSEDED` | `etalon-model` | **6/10** | Block-diagonal rotations plus channel permutation; largely superseded by SpinQuant (D02-06) and HALO (D02-02) without permutation scatter overhead. |
| <a id="d02-18"></a>`D02-18` | BitNet b1.58 Median/Absmean Scaling (Ma et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Constrains weights to {-1, 0, +1} with per-tensor absmean scale and INT8 activations; enables ultra-low-energy Tier V1 integer inference/PoUW micro-models. |
| <a id="d02-19"></a>`D02-19` | SmoothQuant Static Trunk Migration (Xiao et al., 2023) | `ALREADY_SUPERSEDED` | `etalon-model` | **5/10** | Migrates activation outlier magnitude into weights via diagonal scaling; superseded by orthogonal SpinQuant/OstQuant rotations for sub-8-bit regimes. |
| <a id="d02-20"></a>`D02-20` | DeepSeek-V3 Fine-Grained Tile FP8 Recipe ([DeepSeek-AI, 2024/2025](https://arxiv.org/abs/2412.19437)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Online 1×128 activation and 128×128 weight tile scaling with FP32 promotion every 4 MMA tiles; eliminates delayed amax spikes and runs natively on sm_89..sm_120 with zero host sync. |
| <a id="d02-21"></a>`D02-21` | E4M3 Forward / E5M2 Backward Asymmetric FP8 (Micikevicius et al., 2022) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Matches E4M3 higher mantissa precision to forward weights/activations and E5M2 wider exponent range to backward gradients; baseline hardware contract for etalon-train FP8 path. |
| <a id="d02-22"></a>`D02-22` | FP8 Activation SwiGLU Outlier Clamp (Fishman et al., 2024) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Addresses trillion-token FP8 instability caused by unbounded SwiGLU activation growth via smooth clamping/Smooth-SwiGLU inside fused etalon-forge epilogues. |
| <a id="d02-23"></a>`D02-23` | PTQTP Trit-Plane Quantization ([arXiv:2509.16989](https://arxiv.org/html/2509.16989v3)) | `ADAPT_TO_ARENA_IR` | `etalon-model` | **8/10** | Represents weights as packed trit-planes for multiplier-free SIMD/CoopMat addition; promising for H0/H1 CPU/WebGPU TERNARY_158 decoding paths. |
| <a id="d02-24"></a>`D02-24` | QLoRA NF4 Double Quantization (Dettmers et al., 2023) | `ALREADY_SUPERSEDED` | `etalon-model` | **6/10** | Information-theoretically optimal normal-float 4-bit static trunk codec; superseded on Blackwell/Hopper by hardware-native NVFP4/MXFP4 + RaZeR (D02-01). |
| <a id="d02-25"></a>`D02-25` | GPTQ Second-Order Hessian Weight Rounding (Frantar et al., 2023) | `ADOPT_DIRECT` | `etalon-model` | **7/10** | Offline Cholesky error-compensation rounding during .p64 packing; keep strictly as an offline conversion pass in etalon-model-io rather than runtime training. |
| <a id="d02-26"></a>`D02-26` | AWQ Activation-Aware Channel Scaling (Lin et al., 2023/2024) | `ADOPT_DIRECT` | `etalon-model` | **7/10** | Protects top-1% salient weight channels via per-channel scaling during .p64 quantization; composes cleanly with Q4_K_SOA trunk export. |
| <a id="d02-27"></a>`D02-27` | Philox-4x32 Counter-Based Stochastic Rounding (Salmon et al., 2011) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Stateless deterministic RNG (seed = (step, layer_id, elem_idx)) eliminates bias in low-bit rounding and guarantees exact replay determinism inside CUgraphExec with zero state VRAM. |
| <a id="d02-28"></a>`D02-28` | Block Floating Point BFP16 / Q24.40 Shared-Exponent (Rouhani et al., 2020) | `ADOPT_DIRECT` | `qualia-pouw` | **9/10** | Aligns fixed-point mantissas to a single block exponent so reductions are associative and bit-exact; core enabler for Tier V2 same-silicon deterministic gradient replay. |
| <a id="d02-29"></a>`D02-29` | Two-Sum / Dekker Error-Free Transform (Knuth, 1969; Dekker, 1971) | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | Reuses etalon-wgsl-forge::df64 primitives inside parameter update epilogues to split exact rounding error into the resid_fp8/resid_bf16 companion slab. |
| <a id="d02-30"></a>`D02-30` | Straight-Through Estimator (STE) with Clipped Gradient (Bengio et al., 2013) | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **7/10** | Propagates gradients through discrete ternary/INT4 rounding with hard-tanh clip; tag explicitly in DiffRewriteLegality so Phase-A e-graph rewrites never optimize away the clamp. |
| <a id="d02-31"></a>`D02-31` | Learned Step-Size Quantization (LSQ) (Esser et al., 2020) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Makes quantization step size s trainable with gradient scaling 1/√(N Q_P); pairs naturally with ParetoQ (D02-04) for TERNARY_158 micro-model annealing. |
| <a id="d02-32"></a>`D02-32` | Online Per-Token Activation Absmax via Warp Reduction | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Computes row/tile scaling factors via `__redux_sync`/subgroupMax in registers immediately before quantization, avoiding separate global-memory reduction passes. |
| <a id="d02-33"></a>`D02-33` | Randomized Hadamard Transform (RHT) for NVFP4/MXFP4 | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Fast O(d log d) butterfly rotation fused before MXFP4 GEMMs to Gaussianize channel outliers; requires note that MR-GPTQ warns naive RHT on unrotated NVFP4 can degrade certain calibrated distributions. |
| <a id="d02-34"></a>`D02-34` | INT8 dp4a / 16×16×32 CoopMat Consensus Track | `ADOPT_DIRECT` | `qualia-pouw` | **10/10** | Bit-identical across CUDA, Vulkan CoopMat, Metal, and AVX2/NEON for Tier V1 PoUW evaluation and slashing consensus; zero cross-vendor float divergence. |
| <a id="d02-35"></a>`D02-35` | FP8 E4M3 KV-Cache Compression (vLLM / FA-3) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Cuts KV-cache VRAM in half during G2 RLVR/GRPO rollouts with minimal perplexity delta; pairs with G2 copy-on-write Radix-prefix sharing. |
| <a id="d02-36"></a>`D02-36` | KIVI Per-Channel K / Per-Token V 2-bit KV Quant (Liu et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Extreme KV compression for very long 128K+ decode rollouts; restrict to inference/G2 tail pages because backward requires unquantized/FP8 gradients. |
| <a id="d02-37"></a>`D02-37` | Sub-Byte Bit-Packing (U2/U3/U4) in etalon-model | `ADOPT_DIRECT` | `etalon-model` | **8/10** | Zero-copy packed storage inside 16 KiB .p64 pages using SIMD shift-mask unpack into registers; cuts NVMe streaming bandwidth by 4–8×. |
| <a id="d02-38"></a>`D02-38` | Asymmetric Zero-Point vs Symmetric Scaling | `ADAPT_TO_ARENA_IR` | `etalon-model` | **6/10** | Asymmetric improves INT4 activations after ReLU/GELU, but adds extra offset term to dot products; prefer symmetric post-Hadamard for SwiGLU/RMSNorm transformers. |
| <a id="d02-39"></a>`D02-39` | Dual-Scale NVFP4 (FP32 Tensor × FP8-E4M3 Block-16) | `ADOPT_DIRECT` | `etalon-model` | **9/10** | Hardware-native Blackwell B200/GB200/RTX 50xx 4-bit microscaling format with finer 16-element blocks than OCP MXFP4 (32-element); supported via etalon-inference-kernel::moe::nvfp4. |
| <a id="d02-40"></a>`D02-40` | Dynamic Precision Curriculum (BF16 → FP8 → MXFP4) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Starts training in BF16 for early curvature stability, switches to FP8/MXFP4 mid-run, and finishes in BF16 cooldown; flip precision via static G1 graph selector. |
| <a id="d02-41"></a>`D02-41` | Log-Domain Quantization for Attention Probabilities | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **7/10** | Encodes softmax weights in log₂ space to cover wide dynamic ranges in few bits; useful only when fused into SRAM attention epilogues, never for linear probability SHACL t-norms. |
| <a id="d02-42"></a>`D02-42` | Mixed-Precision Q16.16 Fixed-Point LUT Activations | `ADOPT_DIRECT` | `qualia-pouw` | **9/10** | Degree-3 integer-LUT activations (SiLU, GELU, Exp) guarantee 100% bit-exact Tier V1 PoUW parity across every CPU and GPU architecture. |
| <a id="d02-43"></a>`D02-43` | FP32 Promotion for RMSNorm, Softmax, and ForgeLogLogic | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Stage-1 etalon-forge enforces compile-time FP32 promotion on norms, reductions, and symbolic violation energies, preventing BF16/FP8 underflow and Łukasiewicz dead plateaus. |
| <a id="d02-44"></a>`D02-44` | GGUF Q4_K_SOA Structure-of-Arrays Packing | `ALREADY_SUPERSEDED` | `etalon-model` | **7/10** | Already implemented inside etalon-model; training engine reuses it read-only for frozen trunks without re-inventing custom unpackers. |
| <a id="d02-45"></a>`D02-45` | Delayed Per-Tensor FP8 amax History Sync (TransformerEngine v1) | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Requires cross-step global amax history buffers and host-side scale checks that lag outlier spikes by 1+ steps (causing NaN explosions) and break G1 static CUgraphExec capture. |
| <a id="d02-46"></a>`D02-46` | QuZO / MeZO Zeroth-Order SPSA Training (Malladi et al., 2023) | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Estimates gradients via two perturbed forward passes (O(d) variance blowup); requires 10×–100× more tokens than exact etalon-forge reverse-mode VJP, wasting scarce Colab/laptop joules. |
| <a id="d02-47"></a>`D02-47` | Software-Emulated Posit / Takum Arithmetic on Standard GPUs | `REJECT_HINDERANCE` | `etalon-forge` | **1/10** | No Tensor Core or CoopMat hardware support on NVIDIA/AMD/Apple; software bit-field emulation drops GEMM throughput by 20×–50× and destroys FLOP/joule efficiency. |
| <a id="d02-48"></a>`D02-48` | Linear-Probability BF16/FP8 Fuzzy T-Norm Losses | `REJECT_HINDERANCE` | `etalon-forge` | **1/10** | Product t-norms underflow to 0.0 over multi-hop SlgArena chains and Łukasiewicz hits zero-gradient dead plateaus; hard-banned in favor of FP32 log-domain ForgeLogLogic. |
| <a id="d02-49"></a>`D02-49` | Uncompensated FP8/BF16 Master Weight Updates | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Updates with ∣η g∣ < 2^-8 ∣w∣ round identically to zero, silently freezing fine-tuning convergence after warmup; requires Kahan/Dekker residual + Philox SR (D02-09). |
| <a id="d02-50"></a>`D02-50` | Arbitrary Dynamic Bit-Width Per-Channel Runtime Dispatch | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Causes divergent warp execution, breaks static EtalonDeviceArena byte-offset layout, and invalidates CUgraphExec pointer invariance. |

---

**Navigation:** [← D01](d01-matrix-orthogonal-kronecker-subspace-optimizers.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D03 →](d03-attention-kernels-sparse-masks-ultra-long-context.md)
