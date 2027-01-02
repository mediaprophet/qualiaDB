# Domain 3 (`D03`): Attention Kernels, Sparse Masks & Ultra-Long Context (`D03-01` .. `D03-50`)

**Navigation:** [← D02](d02-microscaling-numerics-low-bit-qat-error-compensated.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D04 →](d04-linear-recurrences-hybrid-ssms-test-time-memory.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D03` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D03-01` .. `D03-50`) |
| **`ADOPT_DIRECT`** | **`28`** (`56%`) |
| **`ADAPT_TO_ARENA_IR`** | **`14`** (`28%`) |
| **`ALREADY_SUPERSEDED`** | `1` (`2%`) |
| **`REJECT_HINDERANCE`** | `7` (`14%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`42` / `50`** (`84%`) |
| **Mean Architectural Impact Score** | **`7.50 / 10`** (`9` rated `10/10`, `24` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (47), `etalon-forge` (3) |

---

## Top 3 Domain 3 Breakthroughs

1. **16-Byte Dual-Accumulator Chunked-SRAM Cross-Entropy + SHACL Illegal-Mass Penalty (D03-20):** Over V_tile = 4,096, each lane tracks (m_all, d_all) and (m_valid, d_valid) (+8 B/lane incremental), computing L_SFT = L_CE,all + λ\_SHACL (LSE_all - LSE_valid) + 1e-4 LSE_all² with **~0 MB logit HBM** (saving **4–12 GiB** on 262K vocabs) inside a single G1 CUgraphExec kernel.
2. **FlashAttention-3/4 Warp-Specialized + 16×16 Tile-Bitmask Symbolic FlexAttention (D03-01 + D03-02 + D03-12):** O(1) tile-mask skipping over ragged cu_seqlens buckets with 1.5–2.0× FP16 / 1.2–1.6 PFLOPS FP8/BF16 Tensor Core utilization and zero Python JIT closure overhead.
3. **MLA + Radix-Prefix PagedAttention G2 Rollout Graph (D03-08 + D03-14 + D03-28):** **93.3%** KV reduction from MLA combined with **87.5%** prompt KV sharing at G=8 GRPO completions inside one static G2 CUgraphExec.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Dynamic Python mask_mod JIT Closures (D03-44):** TorchInductor/Triton traces Python callables on every mask mutation, inducing multi-minute JIT cold-starts and graph breaks that destroy interactive .vibe hot-reloading.
2. **Non-Deterministic Atomic dQ (D03-45):** Unordered FP32 atomicAdd into dQ breaks Tier V2 deterministic replay and masks subtle numerical bugs during FlightRecorderDump triage.

## Global Top-50 Priority Backlog Anchors Originating in D03

- **Rank #01** (`W1–W3`, `D08-06`, `D03-20`): 16-Byte Dual-Accumulator Chunked-SRAM Cross-Entropy + FP32 Annealed Soft-Gödel SHACL Loss (ForgeLogLogic) → *etalon-train, etalon-forge*
- **Rank #15** (`W2`, `D03-01`, `D03-05`, `D03-11`): LP-FA4 Transpose-Invariant Square dS Quantization + Key-Centered SageAttention-2 + Scalar Attention-Sink Bias → *etalon-train*
- **Rank #31** (`W2–W4`, `D03-08`, `D03-14`, `D03-28`): MLA Low-Rank Latent KV Compression + FlashInfer Copy-on-Write Radix-Prefix PagedAttention in G2 Rollouts → *etalon-train, etalon-inference*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D03-01` .. `D03-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d03-01"></a>`D03-01` | FlashAttention-4 Blackwell TMEM & Softmax Overlap ([Zadouri et al., 2026](https://arxiv.org/abs/2603.05451)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Reaches ~1,600 TFLOPS (71% peak B200) by skipping unnecessary online softmax rescaling and overlapping Tensor Core MMA with exp2 SFU; port CuTe-DSL PTX patterns into sm_100a/120 AOT CUBINs. |
| <a id="d03-02"></a>`D03-02` | FlashAttention-3 Warp-Specialized Ping-Pong ([Shah et al., 2024](https://arxiv.org/abs/2407.08608)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Overlaps TMA loads, wgmma, and softmax across producer/consumer warp-groups (1.5–2.0× FP16, ~1.2 PFLOPS FP8 on H100); ship pre-compiled sm_90a AOT CUBIN inside etalon-train. |
| <a id="d03-03"></a>`D03-03` | Native Sparse Attention (NSA) 3-Branch ([Yuan et al., 2025](https://arxiv.org/abs/2502.11089)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Combines compressed block summary, top-k selected fine-grained blocks, and sliding window in one natively differentiable kernel (~9× faster at 64K decode); ideal for long .hmc Chronicle training. |
| <a id="d03-04"></a>`D03-04` | MoBA Mixture of Block Attention ([Lu et al., 2025](https://arxiv.org/abs/2502.13189)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Applies MoE-style dynamic block routing (up to 75% sparsity within 1e-3 loss delta, switching last layers to full attention); reuse GpuRadixSorter tile lists with fixed G1 block capacity. |
| <a id="d03-05"></a>`D03-05` | SageAttention-2 Per-Thread INT4/FP8 ([Zhang et al., 2024/2025](https://arxiv.org/abs/2411.10958)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Key-mean centering + outlier smoothing enables fast INT8/INT4 QK^T and FP8 PV (ICML 2025); use primarily for G2 RLVR rollout prefill and verify backward stability before enabling in G1. |
| <a id="d03-06"></a>`D03-06` | SageAttention-3 Microscaling FP4 Attention ([Zhang et al., 2025](https://arxiv.org/abs/2505.11594)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Brings Blackwell microscaling FP4 to attention with 8-bit training exploration; integrate into H5 sm_100a/120 kernels gated by AnvilHwProfile check. |
| <a id="d03-07"></a>`D03-07` | Differential Attention Dual-Softmax Denoising ([Ye et al., 2024/2025](https://arxiv.org/abs/2410.05258)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Subtracts two softmax maps ((softmax(Q₁K₁^T) - λ softmax(Q₂K₂^T))V) to cancel irrelevant-context noise (~65% parameter efficiency, fewer outliers for quantization); excellent fit for .q42 retrieval micro-models. |
| <a id="d03-08"></a>`D03-08` | Multi-Head Latent Attention (MLA) ([DeepSeek-AI, 2024](https://arxiv.org/abs/2405.04434)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Jointly compresses K/V into a low-rank latent vector c_KV + decoupled RoPE, cutting KV cache by 93.3% while boosting throughput 5.76×; first-class in G2 GRPO rollouts. |
| <a id="d03-09"></a>`D03-09` | YOCO You-Only-Cache-Once Cross-Decoder KV ([Sun et al., 2024](https://www.semanticscholar.org/paper/You-Only-Cache-Once%3A-Decoder-Decoder-Architectures-Sun-Dong/1d4c48335d841014d0145256c3c4e7f6c426b8fb)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Self-decoder builds KV once, cross-decoder reuses it globally; slashes G2 rollout VRAM dramatically on QualiaMicroP64 standalone .p64 architectures. |
| <a id="d03-10"></a>`D03-10` | FoX Forgetting Transformer Softmax + Forget Gate ([Lin et al., 2025](https://arxiv.org/abs/2503.02130)) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Adds a data-dependent scalar forget gate bias to attention logits inside FlashAttention, removing stale context cleanly with zero extra KV memory; matches ICLR 2025 stability. |
| <a id="d03-11"></a>`D03-11` | Learnable Scalar Attention-Sink Bias (Xiao et al., 2024; gpt-oss) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Appends a single learnable scalar sink logit to the softmax denominator per head, preventing massive outlier activations on token 0 and improving FP8/INT4 quantizability. |
| <a id="d03-12"></a>`D03-12` | 16×16 Tile-Bitmask Symbolic FlexAttention + cu_seqlens | `ADOPT_DIRECT` | `etalon-forge` | **10/10** | Packs .q42 doc_id, causal, and qrel:\* adjacency masks into 16×16 hardware tile bitmasks inside G1, skipping empty tiles in O(1) without Python JIT closures. |
| <a id="d03-13"></a>`D03-13` | Context-Parallel Ring / Striped / ZigZag Attention (Liu et al., 2023) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Passes KV blocks around H6MultiDisplay CUDA IPC / Vulkan External Memory rings overlapped with compute, scaling G1 training to 128K–1M token Chronicles without NCCL. |
| <a id="d03-14"></a>`D03-14` | FlashInfer Ragged Paged Attention ([Ye et al., 2025](https://arxiv.org/abs/2501.01005)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Unifies ragged varlen prefill and paged KV decode with block-table indirection; architectural blueprint for G2 Radix-prefix GRPO rollout kernels inside etalon-train. |
| <a id="d03-15"></a>`D03-15` | DuoAttention Retrieval vs Streaming Heads ([Xiao et al., 2024](https://arxiv.org/abs/2410.10819)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Assigns full KV only to retrieval heads and constant sliding-window KV to streaming heads (up to 3.3M ctx on A100); store static head-mask bitvector in P64M v5 header. |
| <a id="d03-16"></a>`D03-16` | XAttention Antidiagonal Block Scoring ([Xu et al., 2025](https://arxiv.org/abs/2503.16428)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Scores sparse blocks using lightweight antidiagonal sums (up to 13.5× attention speedup); adapt inside G2 long-context prefill using fixed tile-score scratchpads. |
| <a id="d03-17"></a>`D03-17` | SeerAttention-R Sparse Reasoning Attention ([Gao et al., 2025](https://arxiv.org/abs/2506.08889)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Learnable gating pools achieve up to 9× decode speedup over FA-3 at 90% sparsity on long reasoning traces; promising for multi-step .vibe RLVR traces. |
| <a id="d03-18"></a>`D03-18` | MInference Dynamic A-Shape / Vertical-Slash ([Jiang et al., 2024](https://arxiv.org/html/2407.02490v1)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Exploits static per-head sparsity patterns for 10× prefill speedup at 1M context; useful for inference/G2 prefill, less clean for general backward than NSA (D03-03). |
| <a id="d03-19"></a>`D03-19` | Quest Query-Aware Page Min/Max Criticality ([Tang et al., 2024](https://arxiv.org/html/2605.18753v1)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Tracks per-page (min, max) key bounds to prune irrelevant KV pages on the fly; stores metadata in 64B-aligned paged KV descriptors inside G2. |
| <a id="d03-20"></a>`D03-20` | Chunked Online-Softmax Cross-Entropy + Logsumexp (Liger / FLA) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Eliminates [B\*T, V] FP32 logit materialization (4–12 GiB saved on 152K–262K vocabs) and fuses 16-byte dual-accumulator SHACL illegal-mass penalty in one SRAM pass (~0 MB logit HBM). |
| <a id="d03-21"></a>`D03-21` | SkipV1Former Value-Head Skip Connection ([arXiv:2510.16807](https://arxiv.org/html/2510.16807v1)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Shares layer-1 value heads across upper layers to cut KV cache 25–50% when composed with GQA/MLA; opt-in architecture option for QualiaMicroP64. |
| <a id="d03-22"></a>`D03-22` | DashAttention Differentiable Adaptive Sparse ([arXiv:2605.18753](https://arxiv.org/html/2605.18753v1)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Differentiable hierarchical sparse attention; evaluate against NSA (D03-03) once fixed-capacity static tile budgets are verified. |
| <a id="d03-23"></a>`D03-23` | Sliding-Window + Global Sink Hybrid (Mistral / Gemma 2) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Alternates local window (W = 512..4096) and full attention layers (Gemma4UnifiedMoe), cutting quadratic FLOPs while preserving global recall; native in G1 cu_seqlens. |
| <a id="d03-24"></a>`D03-24` | QK-RMSNorm Attention Logit Stabilization (Dehghani et al., 2023) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Normalizes Q and K per head before QK^T, preventing entropy collapse and loss spikes at high LR / FP8 precision; fused directly into QKV epilogue. |
| <a id="d03-25"></a>`D03-25` | Logit Soft-Capping (t · tanh(x / t)) (Gemma 2) | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Bounds attention and final logits smoothly without hard clipping; fuses cleanly inside ForgePointwiseIR micro-kernels with zero extra HBM traffic. |
| <a id="d03-26"></a>`D03-26` | z-Loss (10^-4 LSE²) Logit Drift Guard (Chowdhery et al., 2022) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Anchors softmax partition function near 1.0, preventing FP8/BF16 overflow over long runs; computed for free from m_all, d_all inside ForgeLogLogic chunked CE. |
| <a id="d03-27"></a>`D03-27` | Grouped-Query Attention (GQA) Shared KV (Ainslie et al., 2023) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Standard across Qwen3.5/4 and Gemma4; etalon-train implements fused GQA forward/backward directly over packed ragged KV without expanding heads in HBM. |
| <a id="d03-28"></a>`D03-28` | Radix-Tree Copy-on-Write Prompt Prefix Sharing (SGLang) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Shares prompt KV across all G GRPO completions in G2 ((G-1)/G = 87.5% prompt KV savings at G=8); already backed by etalon-inference::runtime::kv::prefix::radix. |
| <a id="d03-29"></a>`D03-29` | FlashAttention-2 Split-SeqLen Parallel Backward (Dao, 2023) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Portable baseline attention VJP across H3/H4 CUDA and Vulkan CoopMat, recomputing P_ij on-chip from saved logsumexp L_i. |
| <a id="d03-30"></a>`D03-30` | Deterministic Split-K / Reduced dQ Workspace | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Replaces atomic dQ accumulation with deterministic per-tile partial buffers reduced in a fixed binary tree for Tier V2 reproducibility. |
| <a id="d03-31"></a>`D03-31` | Decoupled RoPE + RopeNope Hybrid Positioning (DeepSeek-V2 / Qwen4) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Applies RoPE only to a subset of heads/dimensions so MLA KV compression and GatedDeltaNet interleaving work cleanly without rotating latent caches. |
| <a id="d03-32"></a>`D03-32` | YaRN / NTK-Aware Long-Context RoPE Scaling (Peng et al., 2023) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Scales rotary frequencies by dimension band to extend 4K–16K training windows to 128K+ inference without retraining from scratch. |
| <a id="d03-33"></a>`D03-33` | ALiBi Linear Distance Bias (Press et al., 2022) | `ALREADY_SUPERSEDED` | `etalon-train` | **5/10** | Simple extrapolation bias; superseded on modern trunks by FoX learnable forget gate (D03-10) and decoupled RoPE/RopeNope. |
| <a id="d03-34"></a>`D03-34` | FlexDecoding Split-KV Small-Batch Decode | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Splits KV sequence across CTAs to saturate SMs when B·G is small on H3/H4 GPUs; uses fixed split count in G2 to preserve CUgraphExec. |
| <a id="d03-35"></a>`D03-35` | Star Attention Two-Phase Distributed Block Attn (Acharya et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Processes context chunks locally across hosts with a single anchor block, then gathers scalar (m, d, O) stats; fits H6MultiDisplay WAN/IPC setups. |
| <a id="d03-36"></a>`D03-36` | Tree-Attention / Speculative Verify Masking | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Supports MtpDraftHead speculative rollout verification in G2 via packed 16×16 ancestor bitmasks with zero dynamic reallocations. |
| <a id="d03-37"></a>`D03-37` | Document-Boundary Attention Masking (cu_seqlens Packing) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Packs variable-length .q42/.vibe episodes tightly into {1024..16384} buckets (< 3% slack, zero padding FLOPs, zero cross-document leakage). |
| <a id="d03-38"></a>`D03-38` | Cross-Attention Image/Audio Prefix Fusion (Qwen35CompactVlm) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Uses packed block-bidirectional mask over vision/audio tokens inside the same G1 varlen kernel. |
| <a id="d03-39"></a>`D03-39` | In-Kernel V-Transpose via Hopper/Blackwell SMEM Swizzle | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Eliminates standalone global V.transpose() kernel and extra HBM pass before P·V GEMM. |
| <a id="d03-40"></a>`D03-40` | FlashAttention FP8 Incoherent Hadamard Rotation (Q·M, K·M) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Spreads head outliers before FP8 quantization (2.6× lower numerical error in FA-3); fused free with RoPE epilogue. |
| <a id="d03-41"></a>`D03-41` | Paged KV Eviction (H2O / SnapKV) for Rollout Caps | `ADAPT_TO_ARENA_IR` | `etalon-train` | **6/10** | Useful for inference-only extreme-context budgets; avoid during training backward where evicted tokens break exact VJP gradients. |
| <a id="d03-42"></a>`D03-42` | Head-Dim d = 64, 128, 256 Specialized AOT Kernels | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Pre-compiles exact register-tiled CUBINs (sm_80..sm_120) for common head dims, achieving < 0.5 s cold-start. |
| <a id="d03-43"></a>`D03-43` | Sub-Quadratic L2/Cosine Attention for Vision/Geometry | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **6/10** | Alternative attention metric useful in .10d/.emf field matching; compile via ForgePointwiseIR. |
| <a id="d03-44"></a>`D03-44` | Dynamic Python mask_mod / score_mod JIT Closures (FlexAttention PyTorch) | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Invokes Python AST tracing and TorchDynamo/Triton recompilation whenever mask shapes or logic change (20s–3min cold-start + graph breaks); replace with static 16×16 tile bitmasks (D03-12). |
| <a id="d03-45"></a>`D03-45` | Non-Deterministic atomicAdd FP32 dQ Accumulation | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Randomizes atomic arrival order across CTAs, breaking Tier V2 determinism and triggering non-reproducible BF16/FP8 loss divergence in debugging. |
| <a id="d03-46"></a>`D03-46` | Materialized [B, H, T, T] Dense Attention Matrix | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Consumes O(T²) HBM (> 16 GiB at T = 16K), immediately OOMing H3/H4 GPUs; strictly banned in favor of tiled SRAM FlashAttention. |
| <a id="d03-47"></a>`D03-47` | Unpacked 2D Padded Batching ([B, T_max]) for .q42 Subgraphs | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Wastes 40%–75% of Tensor Core FLOPs and KV VRAM on pad tokens for short .vibe/.q42 episodes; superseded by G1 1D ragged cu_seqlens packing (D03-37). |
| <a id="d03-48"></a>`D03-48` | Materialized [B\*T, V] FP32 Logits for 262K Vocab Loss | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Burns 4–12 GiB of HBM in the loss layer alone; banned in favor of chunked-SRAM dual-LSE cross-entropy (D03-20). |
| <a id="d03-49"></a>`D03-49` | Host-Synced top_k Sparse Block Index Transfer Every Layer | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Pulling sparse block indices to CPU breaks CUgraphExec and adds dozens of PCIe round-trips per step; all block selection must remain device-resident. |
| <a id="d03-50"></a>`D03-50` | Unmasked Cross-Document Packing Leakage | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Allows unrelated .q42 triples or Sanctuary/Commons tokens to attend across packed sequence boundaries, corrupting gradients and risking Sanctuary airlock contamination. |

---

**Navigation:** [← D02](d02-microscaling-numerics-low-bit-qat-error-compensated.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D04 →](d04-linear-recurrences-hybrid-ssms-test-time-memory.md)
