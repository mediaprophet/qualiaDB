# Domain 5 (`D05`): MoE Routing, Grouped Kernels & NVMe/Host Offloading (`D05-01` .. `D05-50`)

**Navigation:** [← D04](d04-linear-recurrences-hybrid-ssms-test-time-memory.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D06 →](d06-compiler-ir-autodiff-egraphs-rematerialization.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D05` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D05-01` .. `D05-50`) |
| **`ADOPT_DIRECT`** | **`29`** (`58%`) |
| **`ADAPT_TO_ARENA_IR`** | **`11`** (`22%`) |
| **`ALREADY_SUPERSEDED`** | `3` (`6%`) |
| **`REJECT_HINDERANCE`** | `7` (`14%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`40` / `50`** (`80%`) |
| **Mean Architectural Impact Score** | **`6.92 / 10`** (`5` rated `10/10`, `17` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (47), `etalon-model` (2), `qualia-pouw` (1) |

---

## Top 3 Domain 5 Breakthroughs

1. **SonicMoE Tile-Aware Rounding + GpuRadixSorter Persistent-CTA G3 (D05-01 + D05-07):** Cuts activation memory by **45%**, delivers **1.86× compute throughput** over ScatterMoE with zero dropped tokens and zero host .item() syncs inside one static G3 CUgraphExec.
2. **SparseCoalescedGradRing Over ExpertResidency & PleNvmeReader (D05-04 + D05-08):** Streams only active deduplicated (row_id, grad_row) deltas to host RAM/NVMe for async AVX-VNNI Lazy-AdamW/Muon, making **30B+ MoE/PLE fine-tuning possible on 8–24 GB laptops** without dense SSD swap wear.
3. **DeepSeek Aux-Loss-Free Dynamic Router Bias + Shared Expert (D05-05 + D05-06):** b_i ← b_i + γ·sign(load_target - load_i) balances routing in-VRAM with zero interfering auxiliary loss gradient, preserving clean task/SHACL convergence.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Host expert_counts.cpu() Sync (D05-44):** Forces 30–60 PCIe synchronization barriers per step, shattering CUgraphExec and spiking frame times past desktop compositor budgets.
2. **ZeRO-Infinity Dense SSD Swapping (D05-45):** Writes gigabytes of cold dense optimizer states to NVMe every step, accelerating SSD endurance exhaustion while running 10× slower than sparse active-row streaming.

## Global Top-50 Priority Backlog Anchors Originating in D05

- **Rank #10** (`W2`, `D05-08`, `D05-04`, `D13-17`): SparseCoalescedGradRing + SCONE/Q42LEX Contextual N-Gram Offloading Over ExpertResidency & PleNvmeReader → *etalon-train, etalon-inference*
- **Rank #17** (`W2`, `D05-01`, `D05-05`, `D05-07`): Persistent-CTA GpuRadixSorter Dropless MoE (G3) + SonicMoE TILE_M=64 Rounding + ScatterMoE Zero-Copy Gather → *etalon-train, etalon-nquin*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D05-01` .. `D05-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d05-01"></a>`D05-01` | SonicMoE Tile-Aware Token Rounding ([Guo et al., 2025/2026](https://arxiv.org/abs/2512.14080)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Reduces activation memory by **45%** and boosts Hopper throughput **1.86×** over ScatterMoE via IO/tile-aware TILE_M=64 rounding; integrates directly into G3 persistent-CTA MoE kernels. |
| <a id="d05-02"></a>`D05-02` | ScatterMoE Zero-Copy Gather-GEMM-Scatter ([Tan et al., 2024](https://arxiv.org/abs/2403.08245)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Eliminates intermediate permuted activation copy buffers via fused ParallelLinear gather/scatter indexing; reduces G3 peak VRAM inside EtalonDeviceArena. |
| <a id="d05-03"></a>`D05-03` | ReMoE Differentiable ReLU Routing + Adaptive L1 ([Wang et al., 2024/2025](https://arxiv.org/abs/2412.14711)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Replaces discontinuous TopK routing with continuous ReLU + adaptive λ\_i L1 sparsity (ICLR 2025); store λ\_i on-device inside TrainControlUniforms with zero host sync. |
| <a id="d05-04"></a>`D05-04` | SCONE + Q42LEX Contextualized N-gram PLE on NVMe ([arXiv:2612.37972](https://arxiv.org/html/2612.37972); [arXiv:2612.13575](https://arxiv.org/html/2612.13575v1)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Streams contextualized per-layer n-gram embeddings from NVMe via PleNvmeReader + SparseCoalescedGradRing, offloading static lexical memory out of scarce GPU VRAM. |
| <a id="d05-05"></a>`D05-05` | DeepSeekMoE Shared + Fine-Grained Routed Experts ([DeepSeek-AI, 2024](https://arxiv.org/abs/2405.04434)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Isolates always-on shared expert(s) to capture common knowledge while fine-grained routed experts specialize; overlaps shared-expert GEMM with GpuRadixSorter token permutation. |
| <a id="d05-06"></a>`D05-06` | DeepSeek Aux-Loss-Free Dynamic Router Bias ([DeepSeek-AI, 2024/2025](https://arxiv.org/abs/2412.19437)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Balances expert load by nudging per-expert bias b_i ← b_i ± γ sign(load_target - load_i) instead of polluting the main loss with interference-prone auxiliary terms; updated on-device inside G3. |
| <a id="d05-07"></a>`D05-07` | GpuRadixSorter Persistent-CTA Dropless MoE (etalon-nquin) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Histograms and sorts routed token IDs on-device (expert_offsets[E+1], zero .item() sync) for a static-grid persistent CTA worker pool inside G3 CUgraphExec. |
| <a id="d05-08"></a>`D05-08` | SparseCoalescedGradRing Over 512-Slot ExpertResidency | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Deduplicates active PLE/MoE row IDs on GPU, streams compact (row_id, grad_row) deltas to host RAM/NVMe for async AVX-VNNI Lazy-AdamW/Muon; unlocks **30B+ MoE fine-tuning on 8–24 GB GPUs**. |
| <a id="d05-09"></a>`D05-09` | SMEAR Soft Expert Merging at Tiny Batch T ≤ 16 (Muqeeth et al., 2023) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Merges expert weights linearly before matmul when batch size is tiny (T ≤ 16), turning sparse decode into one dense GEMM; helpful for H3 single-user Posture P1 adaptation. |
| <a id="d05-10"></a>`D05-10` | Expert-Choice Routing Causal-Leakage Guard (Zhou et al., 2022) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **5/10** | Expert-choice lets experts pick future tokens, leaking future context in causal autoregressive LMs; only permit in bidirectional vision/graph encoders, never causal .vibe decoders. |
| <a id="d05-11"></a>`D05-11` | Lory Causal Segment MoE (Zhong et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Performs soft expert merging over causal sequence segments to enable differentiable routing without leakage; interesting for QualiaMicroP64 standalone MoEs. |
| <a id="d05-12"></a>`D05-12` | MegaBlocks Dropless Block-Sparse MoE (Gale et al., 2023) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Casts variable expert token counts as block-sparse CSR/BSR matrices with zero dropped tokens; foundational layout pattern inside G3 persistent CTAs. |
| <a id="d05-13"></a>`D05-13` | Tutel All-to-All Hierarchical Dispatch (Hwang et al., 2023) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **6/10** | Overlapping All-to-All for multi-GPU MoE; adapt only for H6MultiDisplay IPC P2P rings without NCCL/Python bindings. |
| <a id="d05-14"></a>`D05-14` | Router z-Loss Stabilization (Zoph et al., 2022) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Penalizes squared router logsumexp (10^-3 LSE²) to keep gating logits bounded in FP8/BF16 without forcing uniform collapse. |
| <a id="d05-15"></a>`D05-15` | Cold-Expert Wake-Up & L2 Residency Prefetch Heuristics | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Tracks exponential hit frequency in ExpertResidency (512-slot LRU) to keep hot experts pinned in VRAM/L2 and prefetch warming experts asynchronously on prefetch_stream. |
| <a id="d05-16"></a>`D05-16` | Device-Limited Routing (M ≤ 4 Devices per Token) (DeepSeek-V2/V3) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Caps cross-GPU expert fanout per token on H6MultiDisplay, cutting P2P IPC traffic dramatically. |
| <a id="d05-17"></a>`D05-17` | Expert-Parallel Load-Histogram Telemetry in FlightRecorderDump | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Captures per-expert token counts and router entropy in pinned host ring every N steps without stalling GPU. |
| <a id="d05-18"></a>`D05-18` | Shared-Expert O-LoRA vs Routed-Expert Frozen Trade-off | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Adapting always-on shared experts + attention yields 80–90% of full MoE fine-tuning quality at < 10% of the adapter bytes and zero NVMe expert-grad churn. |
| <a id="d05-19"></a>`D05-19` | FP8/MXFP4 Grouped-GEMM Expert Weights | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Doubles resident expert capacity in 8–24 GB VRAM (ExpertResidency) with native Hopper/Blackwell grouped Tensor Core MMA. |
| <a id="d05-20"></a>`D05-20` | Capacity-Factor C=∞ Dropless Training on .vibe Syntax | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Preserves exact delimiter/URI tokens (@prefix, aura, }) that token-dropping destroys when routed to overloaded experts. |
| <a id="d05-21"></a>`D05-21` | SwiGLU Expert FFN Activation Recompute vs Store | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Pairs with SonicMoE (D05-01) to cut MoE intermediate activation memory by 45% inside tight H3/H4 VRAM budgets. |
| <a id="d05-22"></a>`D05-22` | MomentumSMoE Router-Aware Momentum (2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Smooths router gradient oscillations across sparse steps using momentum feedback; fold into G3 bias update. |
| <a id="d05-23"></a>`D05-23` | MoE Upcycling from Dense Checkpoint (Komatsuzaki et al., 2023) | `ADAPT_TO_ARENA_IR` | `etalon-model` | **7/10** | Clones dense FFN into E experts with symmetry-breaking noise in .p64 offline packer; useful to spawn specialized DMoS seeds. |
| <a id="d05-24"></a>`D05-24` | Expert Specialization via .q42 Namespace Affinity Hint | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Optional soft routing prior derived from Q42LEX predicate namespace (L0–L6) accelerates early MoE specialization without locking out cross-domain transfer. |
| <a id="d05-25"></a>`D05-25` | Asynchronous AVX2/AVX-VNNI Host Lazy-AdamW for PLE Rows | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Applies optimizer steps strictly to touched rows inside SparseCoalescedGradRing, overlapping CPU work with next GPU micro-step. |
| <a id="d05-26"></a>`D05-26` | G3 Static expert_offsets Descriptor Ring | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Pre-allocates tile-descriptor pool (max_tiles = T\*top_k/TILE_M + E) so persistent CTAs never touch cuMemAlloc. |
| <a id="d05-27"></a>`D05-27` | Top-1 Switch vs Top-2/Top-8 Fine-Grained Routing | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Top-8 of 64/128 fine-grained experts (DeepSeek style) outperforms Top-1 of 8 at matched active FLOPs with better load balance. |
| <a id="d05-28"></a>`D05-28` | Sigmoid-Gated Router Normalization (DeepSeek-V3) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Uses independent sigmoid(s) affinity normalized over top-k instead of global softmax, preventing competition collapse across many experts. |
| <a id="d05-29"></a>`D05-29` | Expert Pruning & Dead-Expert Re-Initialization | `ADAPT_TO_ARENA_IR` | `etalon-train` | **6/10** | Re-seeds experts receiving < 0.1% tokens over an epoch by copying the hottest expert + orthogonal noise during offline checkpoint maintenance. |
| <a id="d05-30"></a>`D05-30` | Deterministic Fixed-Order Scatter-Add for Expert Outputs | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Writes each token's k expert outputs into a [T, k, D] scratch slot and reduces in fixed order 0..k-1, eliminating atomic race drift (Tier V2). |
| <a id="d05-31"></a>`D05-31` | Fused gate_up Dual-Projection Grouped GEMM | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Concatenates W_gate and W_up into one grouped GEMM launch per layer, halving persistent CTA scheduling overhead. |
| <a id="d05-32"></a>`D05-32` | NVMe Direct Read-Ahead for Sequential .q42 + Expert Prefetch | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Schedules PleNvmeReader reads concurrently with AnvilIoPipeline LZ4 decompression across independent queue depths. |
| <a id="d05-33"></a>`D05-33` | MoE Activation-Checkpoint Flag per ForgeAutogradTapeEntry | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Bit-flag controlled inside Checkmate DP planner so H3 recomputes MoE FFN while H5 keeps activations resident. |
| <a id="d05-34"></a>`D05-34` | Group-Aware Token Padding (mod TILE_M) Masking | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Pads only within tile-descriptor bounds without materializing padded global tensors (SonicMoE style). |
| <a id="d05-35"></a>`D05-35` | Cross-Layer Expert Prefetch via Router Lookahead | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Uses lightweight early-layer predictor to pre-stage cold NVMe experts into ExpertResidency before layer l executes; reduces PCIe stalls on 30B+ laptop runs. |
| <a id="d05-36"></a>`D05-36` | Fine-Grained Quantized Expert Delta Checkpointing | `ADOPT_DIRECT` | `etalon-model` | **8/10** | Saves only mutated expert IDs into incremental .p64 delta pages during checkpointing, minimizing SSD write wear. |
| <a id="d05-37"></a>`D05-37` | MoE-Jet / Dynamic Batch-Aware Kernel Selection | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Switches statically between SMEAR (T ≤ 16) and grouped-GEMM (T > 16) via G1/G3 graph bucket selector. |
| <a id="d05-38"></a>`D05-38` | Expert-Dropout Regularization on Small Specialist Corpora | `ADOPT_DIRECT` | `etalon-train` | **7/10** | Masks a small fraction of candidate experts during fine-tuning to prevent over-reliance on a single expert on compact .q42 datasets. |
| <a id="d05-39"></a>`D05-39` | Bit-Exact Q16.16 Router Verification for Tier V1 PoUW | `ADOPT_DIRECT` | `qualia-pouw` | **8/10** | Runs integer top-k tie-breaking (lowest expert ID wins ties) so consensus eval routes identically across all vendors. |
| <a id="d05-40"></a>`D05-40` | Partitioned Expert-Slot Isolation for FLAG_SANCTUARY | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Never allows Sanctuary (Sphere::Selfhood) gradients to mutate shared public experts inside SparseCoalescedGradRing; isolates private delta rows inside VaultContainerV2. |
| <a id="d05-41"></a>`D05-41` | GShard Auxiliary Load-Balance Loss (Lepikhin et al., 2021) | `ALREADY_SUPERSEDED` | `etalon-train` | **4/10** | Interferes directly with task cross-entropy gradients; superseded by DeepSeek aux-loss-free dynamic bias (D05-06). |
| <a id="d05-42"></a>`D05-42` | Hash-Based Static Token Routing (Roller et al., 2021) | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Zero learned specialization; superseded by learned aux-loss-free routing and Q42LEX soft hints (D05-24). |
| <a id="d05-43"></a>`D05-43` | Switch Transformer Classic Top-1 Drop-Overflow (Fedus et al., 2022) | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Drops overloaded tokens and destabilizes small/structured batches; superseded by dropless MegaBlocks/SonicMoE (D05-01, D05-12). |
| <a id="d05-44"></a>`D05-44` | Host expert_counts.cpu() PCIe Sync Per Layer | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Classic PyTorch MoE killer: stalls GPU 30–60× per step to copy histograms to CPU and allocate per-expert tensors, completely destroying CUgraphExec and WDDM latency. |
| <a id="d05-45"></a>`D05-45` | DeepSpeed ZeRO-Infinity Dense SSD-Wearing Optimizer Swap | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Streams full multi-GB dense weights and FP32 AdamW states to/from NVMe every step, thrashing consumer laptop SSDs and collapsing throughput to PCIe/NVMe bandwidth; use SparseCoalescedGradRing (D05-08). |
| <a id="d05-46"></a>`D05-46` | Token-Drop Capacity Factor (C=1.0..1.25) on .vibe Code | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Drops syntactic delimiters and typed IRIs during peak routing bursts, corrupting exact AST / SlgArena SHACL reward loops (D05-20). |
| <a id="d05-47"></a>`D05-47` | Python for e in range(E): Sequential Expert Kernel Loop | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Launches E tiny fragmented kernels per layer (128+ launches/layer on DeepSeek-style MoE), bottlenecking entirely on CPU dispatch overhead. |
| <a id="d05-48"></a>`D05-48` | Unsorted Scatter-Atomic MoE Backward (dW Contention) | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Severe atomic contention on hot experts causes non-deterministic dW drift and 3–5× slowdown vs GpuRadixSorter-sorted grouped GEMM. |
| <a id="d05-49"></a>`D05-49` | Unconstrained Expert-Choice Routing in Autoregressive Decoders | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Future-token lookahead leaks targets during causal training, yielding illusory low training loss and collapsed autoregressive generation (D05-10). |
| <a id="d05-50"></a>`D05-50` | Dynamic cuMemAlloc for Variable Per-Expert Scratch Buffers | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Fragments VRAM and invalidates captured G3 CUgraphExec pointers; use fixed EtalonDeviceArena tile pools (D05-26). |

---

**Navigation:** [← D04](d04-linear-recurrences-hybrid-ssms-test-time-memory.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D06 →](d06-compiler-ir-autodiff-egraphs-rematerialization.md)
