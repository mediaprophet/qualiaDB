# Domain 4 (`D04`): Linear Recurrences, Hybrid SSMs & Test-Time Memory (`D04-01` .. `D04-50`)

**Navigation:** [← D03](d03-attention-kernels-sparse-masks-ultra-long-context.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D05 →](d05-moe-routing-grouped-kernels-nvme-offloading.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D04` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D04-01` .. `D04-50`) |
| **`ADOPT_DIRECT`** | **`22`** (`44%`) |
| **`ADAPT_TO_ARENA_IR`** | **`16`** (`32%`) |
| **`ALREADY_SUPERSEDED`** | `6` (`12%`) |
| **`REJECT_HINDERANCE`** | `6` (`12%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`38` / `50`** (`76%`) |
| **Mean Architectural Impact Score** | **`7.14 / 10`** (`5` rated `10/10`, `21` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (48), `etalon-forge` (2) |

---

## Top 3 Domain 4 Breakthroughs

1. **Chunkwise C=64 WY-Parallel GatedDeltaNet & KDA VJP (D04-01 + D04-03 + D04-36):** Replaces O(T) sequential BPTT with S_k = (∏ α) S\_{k-1} + W_k^T (U_k - W_k S\_{k-1}), checkpointing only S\_{kC} (64× **state VRAM savings**) while hitting Tensor Cores on Qwen4HybridGdnMoe and QualiaMicroP64.
2. **LaCT Large-Chunk Test-Time Training (D04-08):** Scales inner-loop fast-weight chunks to 2K–1M tokens, pushing GPU utilization from **< 5% → 70%** and running inside airlocked, zeroizable scratch slabs compatible with VaultContainerV2.
3. **Mamba-3 Complex Rotational MIMO SSD (D04-04):** Achieves Mamba-2 perplexity at **half the recurrent state size** with 4× decode arithmetic intensity and full arithmetic state-tracking parity.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Token-by-Token Sequential Python BPTT (D04-45):** Drops Tensor Core utilization by > 20× and stalls WDDM micro-slice budgets under AnvilTdrGuard.
2. **Persisting Mutated TTT Fast-Weights Into Shared .p64 (D04-46):** Creates a catastrophic Sanctuary (Sphere::Selfhood) cross-session egress leak, violating SanctuaryScrubberGate and VaultContainerV2 airlock invariants.

## Global Top-50 Priority Backlog Anchors Originating in D04

- **Rank #06** (`W2`, `D04-01`, `D04-02`, `D04-04`): Chunkwise C=64 WY-Parallel GatedDeltaNet-2 / DeltaProduct (n_h Householder) & KDA Adjoint + 2-Pass CP-GDN → *etalon-train*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D04-01` .. `D04-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d04-01"></a>`D04-01` | GatedDeltaNet Chunked WY-Parallel VJP ([Yang et al., 2024/2025](https://arxiv.org/abs/2412.06464)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Lifts sequential O(T) recurrence into C=64 Tensor-Core matrix contractions, checkpointing only chunk boundaries S\_{kC} (64× lower state VRAM); native to Qwen4HybridGdnMoe and QualiaMicroP64. |
| <a id="d04-02"></a>`D04-02` | DeltaProduct Multi-Householder Transitions ([Siems et al., 2025](https://arxiv.org/abs/2502.10297)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Composes n_h generalized Householder reflections per token step, unlocking non-TC0 state-tracking and parity reasoning inside chunked WY kernels with tunable compute/expressivity. |
| <a id="d04-03"></a>`D04-03` | Kimi Delta Attention (KDA) Channel-Wise Decay ([Kimi Team, 2025](https://arxiv.org/abs/2510.26692)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Extends GatedDeltaNet with fine-grained channel-wise DPLR decay gating; 3:1 KDA:MLA hybrid cuts KV cache 75% and boosts 1M decode TPOT 6.3× while surpassing full attention quality. |
| <a id="d04-04"></a>`D04-04` | Mamba-3 MIMO & Complex Rotational SSD ([Lahoti et al., 2026](https://arxiv.org/abs/2603.15569)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Uses exponential-trapezoidal discretization + RoPE-like complex state rotation (solves state-tracking tasks Mamba-2 cannot) and MIMO (4× decode FLOPs/state); matches Mamba-2 perplexity at **half state size**. |
| <a id="d04-05"></a>`D04-05` | Mamba-2 Structured State Space Duality (SSD) ([Dao & Gu, 2024](https://arxiv.org/abs/2405.21060)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Recasts selective SSM recurrence as block-diagonal/masked matmuls (2–8× faster than Mamba-1); solid baseline kernel template in etalon-train alongside GatedDeltaNet. |
| <a id="d04-06"></a>`D04-06` | RWKV-7 "Goose" Dynamic State Evolution ([Peng et al., 2025](https://arxiv.org/abs/2503.14456)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Vector-valued generalized delta rule with dynamic in-context state evolution recognizing any regular language; compile chunked WKV backward into G1 static arena buffers. |
| <a id="d04-07"></a>`D04-07` | Titans Neural Long-Term Memory ([Behrouz et al., 2024/2025](https://arxiv.org/abs/2501.00663)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Surprise-gated online gradient descent into a fast-weight memory MLP (M_t = α M\_{t-1} - θ ∇ℓ); must run inside an **airlocked per-session scratch slab**, never mutating shared .p64 weights. |
| <a id="d04-08"></a>`D04-08` | LaCT Large-Chunk Test-Time Training ([Zhang et al., 2025](https://arxiv.org/abs/2505.23884)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Updates nonlinear fast weights over large chunks (2K–1M tokens) with sliding-window attention, lifting GPU utilization from < 5% to **70%** and allowing Muon inner updates. |
| <a id="d04-09"></a>`D04-09` | TNT Two-Stage Chunkwise Test-Time Memorization ([arXiv:2511.07343](https://arxiv.org/abs/2511.07343)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Decouples parallel chunk training from sequential state propagation for deep memory modules like Titans; aligns directly with G1 chunk-boundary checkpointing. |
| <a id="d04-10"></a>`D04-10` | TTT-Linear / TTT-MLP Layers ([Sun et al., 2024](https://arxiv.org/abs/2407.04620)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Replaces hidden state with an online-trained linear or 2-layer MLP model; prefer LaCT (D04-08) chunk sizes to avoid tiny-batch Tensor Core underutilization. |
| <a id="d04-11"></a>`D04-11` | Context-Parallel Chunked GDN 2-Pass State Scan | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Computes intra-chunk (A, U, W) locally across H6 GPUs, scans only chunk-boundary states S\_{kC} via AnvilCollective, then runs parallel output contraction with zero NCCL. |
| <a id="d04-12"></a>`D04-12` | 3:1–7:1 GDN:GQA + RopeNope Hybrid Interleaving | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Canonical architecture of Qwen4HybridGdnMoe and QualiaMicroP64; balances O(1) linear memory state with sparse global recall heads inside heterogeneous G1 graphs. |
| <a id="d04-13"></a>`D04-13` | fla-org/flash-linear-attention Kernel Reference ([GitHub](https://github.com/fla-org/flash-linear-attention)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Gold-standard reference math for chunked KDA, GDN, GLA, RetNet, and fused RMSNorm-Gate/Linear-CE; port Triton algorithm structure directly into pure-Rust PTX / AOT CUBINs. |
| <a id="d04-14"></a>`D04-14` | Gated Linear Attention (GLA) ([Yang et al. 2024](https://arxiv.org/abs/2312.06635)) | `ALREADY_SUPERSEDED` | `etalon-train` | **6/10** | Data-dependent diagonal gating linear attention; superseded on new QualiaMicroP64 trunks by GatedDeltaNet (D04-01) and KDA (D04-03) delta-rule erasure. |
| <a id="d04-15"></a>`D04-15` | Gated Slot Attention (GSA) (Zhang et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Uses bounded slot memory (m slots) with softmax readout; interesting for low-VRAM H1/H2 micro-models but less expressive than KDA + GQA. |
| <a id="d04-16"></a>`D04-16` | HGRN2 Gated Linear RNN with State Expansion (Qin et al., 2024) | `ALREADY_SUPERSEDED` | `etalon-train` | **5/10** | Outer-product state expansion for hierarchical gating; superseded by GatedDeltaNet and Mamba-3. |
| <a id="d04-17"></a>`D04-17` | RetNet Multiscale Retention (Sun et al., 2023) | `ALREADY_SUPERSEDED` | `etalon-train` | **5/10** | Fixed exponential decay matrix retention; superseded by data-dependent gating in Mamba-2/3 and GatedDeltaNet. |
| <a id="d04-18"></a>`D04-18` | Griffin / Hawk RG-LRU (De et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Real-gated linear recurrence interleaved with local sliding attention; efficient on TPU/GPU, easy to compile into G1 if ingesting Gemma-adjacent checkpoints. |
| <a id="d04-19"></a>`D04-19` | Beck / Blelloch Work-Efficient Associative Parallel Scan | `ADOPT_DIRECT` | `etalon-forge` | **9/10** | O(log T) parallel prefix scan in shared memory/registers for diagonal recurrences and chunk-boundary S\_{kC} handoffs; maps cleanly to CUDA `__shfl_up_sync` and Vulkan subgroupInclusiveAdd. |
| <a id="d04-20"></a>`D04-20` | Hymba Parallel Head Fusion ([Dong et al., 2024](https://arxiv.org/html/2411.13676v1)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Fuses SSM and attention heads in parallel within the *same* layer (plus meta-tokens), outperforming sequential Samba stacking on small LMs (< 2B). |
| <a id="d04-21"></a>`D04-21` | Samba Sequential Mamba + SWA Layering (Ren et al., 2024) | `ALREADY_SUPERSEDED` | `etalon-train` | **6/10** | Alternating SSM and sliding-window attention; outperformed by Hymba (D04-20) and Kimi Linear 3:1 KDA:MLA (D04-03). |
| <a id="d04-22"></a>`D04-22` | Jamba / Zamba2 Shared-Attention SSM Hybrid (Lieber et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Interleaves Mamba with sparse shared attention layers; Zamba2 weight-shared attention cuts parameters nicely for QualiaMicroP64. |
| <a id="d04-23"></a>`D04-23` | xLSTM (mLSTM + sLSTM) Exponential Gating ([Beck et al., 2024](https://arxiv.org/pdf/2405.04517)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Matrix-memory mLSTM with stabilizer exponential gating parallelizes well; sLSTM scalar mixing breaks chunk parallelism and needs custom SRAM loop. |
| <a id="d04-24"></a>`D04-24` | Hyena / FFT Long Convolutions (Poli et al., 2023) | `ADAPT_TO_ARENA_IR` | `etalon-forge` | **6/10** | O(T log T) causal convolution via spectral_fft; useful for .qac acoustic/signal operators rather than general LLM token backbones. |
| <a id="d04-25"></a>`D04-25` | Short Depthwise CAUSAL_CONV_KERNEL = 4 Pre-Mixing | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Mandatory front-end in GatedDeltaNet and Mamba-2/3; fuses directly into QKV projection load with 4-element circular register shift buffer. |
| <a id="d04-26"></a>`D04-26` | doc_id State-Reset Masking in Packed G1 Recurrences | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Resets S_t ← 0 on-GPU wherever doc_id[t] != doc_id[t-1], enabling zero-padding packed training of hybrid GDN/KDA models inside G1. |
| <a id="d04-27"></a>`D04-27` | Truncated BPTT Chunk-Boundary State Handoff | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Decouples L_infer_max (1M) from L_train_window (4K–16K), carrying detached S\_{end} across consecutive .hmc Chronicle micro-batches. |
| <a id="d04-28"></a>`D04-28` | FP32 Recurrent State Accumulation (S_t) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Keeps chunk-boundary and intra-chunk states S in FP32 registers while storing K/V/outputs in BF16/FP8, preventing exponential decay drift. |
| <a id="d04-29"></a>`D04-29` | L2-Normalization of Q and K in Delta Rule | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Guarantees ‖k_t‖₂ = 1 so Householder transition I - β\_t k_t k_t^T stays contractive (spectral radius ≤ 1) during deep sequence BPTT. |
| <a id="d04-30"></a>`D04-30` | Fused RMSNorm + SiLU Gate Output Epilogue | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Standard output epilogue for GDN/Mamba/KDA layers; avoids materializing un-gated intermediate [T, D] tensor in HBM. |
| <a id="d04-31"></a>`D04-31` | DeltaFormer Tree-Structured Recurrence (2025; [FLA](https://github.com/fla-org/flash-linear-attention)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Extends delta rule to tree/graph paths; interesting fit for .q42 DAG traversals once chunked static layout is validated. |
| <a id="d04-32"></a>`D04-32` | Chunk-Size C=64 vs C=128 Auto-Selection per AnvilHwProfile | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Selects C=64 on H3/H4 (SMEM-bound) and C=128 on H5 (Hopper/Blackwell compute-bound) statically at G1 build time. |
| <a id="d04-33"></a>`D04-33` | Inverse Lower-Triangular (I + L)^(-1) Forward Substitution | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Exact WY representation trick computed in SRAM/registers over 64×64 lower-triangular chunk matrix in log₂(64) = 6 parallel matmul steps. |
| <a id="d04-34"></a>`D04-34` | Multi-Modal LaCT for Novel-View / Video Tokens ([Zhang et al., 2025](https://arxiv.org/pdf/2505.23884)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Treats posed camera frames as large chunks (up to 1M tokens), outperforming 3DGS on sparse views; strong synergy with .10d SURF1 reconstruction. |
| <a id="d04-35"></a>`D04-35` | Linear-Attention O(1) KV-Cache Rollouts in G2 | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Hybrid GDN/KDA layers consume fixed-size S state slots regardless of rollout length, slashing G2 GRPO memory footprint dramatically. |
| <a id="d04-36"></a>`D04-36` | State Checkpointing in BF16 at Chunk Boundaries (64× Savings) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | For T=16,384, C=64, saves only 256 boundary states instead of 16,384 per-token states; recomputes intra-chunk states in SRAM during reverse chunk sweep. |
| <a id="d04-37"></a>`D04-37` | Miras Attentional-Bias Memory Framework (Behrouz et al., 2025) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Generalizes Titans/TTT inner loss beyond L2 regression to Huber/p-norm attentional biases; compile inner objective via ForgePointwiseIR. |
| <a id="d04-38"></a>`D04-38` | S4 / S4D Diagonal HiPPO Initialization (Gu et al., 2022) | `ALREADY_SUPERSEDED` | `etalon-train` | **4/10** | Classic LTI diagonal SSM; superseded by selective/data-dependent Mamba-2/3 and GatedDeltaNet. |
| <a id="d04-39"></a>`D04-39` | RWKV-4/5/6 Scalar/Vector Time-Mixing (Peng et al., 2023/2024) | `ALREADY_SUPERSEDED` | `etalon-train` | **5/10** | Earlier linear RNN generations; superseded directly by RWKV-7 "Goose" (D04-06) and KDA (D04-03). |
| <a id="d04-40"></a>`D04-40` | Megalodon Chunked Complex EMA (Ma et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **6/10** | Complex EMA + normalized attention; higher kernel complexity than Mamba-3 (D04-04) for comparable perplexity. |
| <a id="d04-41"></a>`D04-41` | Log-Domain Stable cumsum(log(α\_t)) Decay | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Computes cumulative decay factors Γ\_{i→j} in FP32 log-space with masking to avoid underflow/NaN in long chunks. |
| <a id="d04-42"></a>`D04-42` | Recurrent O-LoRA Adapter Placement on q,k,v,β,α Projections | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Applies rank-r orthogonal adapters to GDN input/gate projections inside frozen Qwen4HybridGdnMoe trunks with zero interference across DMoS slots. |
| <a id="d04-43"></a>`D04-43` | Bidirectional SSM Scanning for .qac Audio / .m64 1D Profiles | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Runs forward + reverse chunked scan for non-causal offline encoding of medical/acoustic streams inside G1. |
| <a id="d04-44"></a>`D04-44` | GDN State Snapshot Rollback for Speculative GRPO Verification | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Copies compact fixed-size S state slots during MtpDraftHead rejection sampling without touching full KV tables. |
| <a id="d04-45"></a>`D04-45` | Token-by-Token Sequential Python BPTT Loop (for t in range(T):) | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Underutilizes Tensor Cores by > 20×, creates T-deep Python autograd graphs, and triggers massive HBM traffic; banned in favor of C=64 chunkwise WY VJP (D04-01). |
| <a id="d04-46"></a>`D04-46` | Persisting Mutated TTT Fast-Weights Into Shared .p64 / .p64b | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Allows personal session/Sanctuary (FLAG_SANCTUARY) context to leak across users or corrupt Permissive Commons shared trunks; fast-weights MUST stay in zeroized per-session scratch slabs. |
| <a id="d04-47"></a>`D04-47` | Unbounded State Matrix S Allocation Scaled by Context Length | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Materializing all T intermediate states in VRAM destroys the entire memory advantage of linear recurrences; strictly checkpoint only chunk boundaries (D04-36). |
| <a id="d04-48"></a>`D04-48` | Non-Normalized Keys k_t in Unbounded Delta-Rule Updates | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Causes eigenvalues of I - β\_t k_t k_t^T to exceed 1, leading to exponential gradient explosion during chunked BPTT (D04-29). |
| <a id="d04-49"></a>`D04-49` | Host-CPU Sequential state_reset Branching on doc_id | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Splits packed G1 batches into tiny uncaptured variable-length launches; reset must execute via predicated device masking (D04-26). |
| <a id="d04-50"></a>`D04-50` | NaN-Unsafe Linear-Space Cumulative Product ∏ α\_t | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Directly multiplying decay factors underflows to subnormal/zero in BF16/FP16 across C=64 chunks; use FP32 cumsum(log(α\_t)) (D04-41). |

---

**Navigation:** [← D03](d03-attention-kernels-sparse-masks-ultra-long-context.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D05 →](d05-moe-routing-grouped-kernels-nvme-offloading.md)
