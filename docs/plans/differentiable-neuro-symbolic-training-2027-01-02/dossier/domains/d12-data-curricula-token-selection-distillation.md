# Domain 12 (`D12`): Data Curricula, Token Selection & Knowledge Distillation (`D12-01` .. `D12-50`)

**Navigation:** [← D11](d11-rlvr-policy-gradients-preference-anti-cheat.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D13 →](d13-zero-copy-binary-io-tokenization-graph-sampling.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D12` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D12-01` .. `D12-50`) |
| **`ADOPT_DIRECT`** | **`19`** (`38%`) |
| **`ADAPT_TO_ARENA_IR`** | **`16`** (`32%`) |
| **`ALREADY_SUPERSEDED`** | `6` (`12%`) |
| **`REJECT_HINDERANCE`** | `9` (`18%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`35` / `50`** (`70%`) |
| **Mean Architectural Impact Score** | **`6.40 / 10`** (`3` rated `10/10`, `15` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (29), `synth-p64-forge` (5), `qualia-core-db` (3), `etalon-model-io` (3), `etalon-model` (2), `synth-colab` (2), `synth-transpile` (1), `qualia-p64-runtime` (1), `etalon-forge` (1), `synth-gamification` (1), `vibe` (1), `qap-compiler` (1) |

---

## Top 3 Domain 12 Breakthroughs

1. **"Free-Reference" Rho-1 Excess-Loss Masking in SRAM:** Computes ΔL_t = L_frozen(x_t) - L_adapter(x_t) directly via adapter-bypass toggle inside G1, masking the lowest-salience tokens in registers (0 B/param extra reference VRAM, 5×–10× faster target accuracy).
2. **4-Tier Matryoshka (15:48:128:300 MiB) Prefix-Sliced Nested Distillation:** Optimizes L = Σ\_{s ∈ {1..4}} w_s (CE_s + KL_s) in one static G1 graph, unlocking < 1.5 ms LoD 3 specialist paging inside DMoS with zero CUgraphExec recapture.
3. **Cross-Tokenizer ULD / DSKD + Path C2 kept_idx Gather:** Enables Qwen4 ↔ Gemma4 ↔ QualiaMicroP64 distillation with O(k log k) 1D Wasserstein transport (W_1 = Σ |p\_{σ\_S(i)} - q\_{σ\_T(i)}|) and cuts teacher-logit HBM by 60%–75%.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Unverified Raw Synthetic LLM Data Autophagy:** Feeding unverified model outputs back into training causes recursive tail collapse and compounds factual errors; QualiaDB mandates deterministic Rung-4 (qualia-p64-scorer) rejection sampling on every synthetic trace.
2. **Distilling Static World Encyclopedias Into .p64 Weights:** Re-couples factual recall into opaque neural parameters, destroying the 10×–100× parameter savings and verifiability of .q42 NQuin factorization.

## Global Top-50 Priority Backlog Anchors Originating in D12

- **Rank #16** (`W2`, `D12-01`): "Free-Reference" Rho-1 Excess-Loss Selective Token Masking on Frozen O-LoRA Trunks in SRAM → *etalon-train*
- **Rank #39** (`W2–W4`, `D12-02`, `D12-06`, `D12-08`): On-Policy GKD Student Rollout Distillation + ULD 1D Wasserstein Cross-Tokenizer Alignment + 4-Tier Matryoshka → *etalon-train*
- **Rank #42** (`W4`, `D11-08`, `D11-30`, `D12-09`): Reference-Free SimPO Contrastive Flywheel on synth.dpo-pair/v1 + LESS Low-Rank Gradient Coreset Sieving → *etalon-train, synth-p64-forge*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D12-01` .. `D12-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d12-01"></a>`D12-01` | "Free-Reference" Rho-1 excess-loss selective token masking ([Lin et al. 2024](https://arxiv.org/abs/2404.07965)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Compares frozen trunk vs trunk+adapter logits in SRAM (5–10x faster convergence) to train only on high-excess-loss tokens with zero extra ref VRAM. |
| <a id="d12-02"></a>`D12-02` | On-Policy GKD Generalized Knowledge Distillation ([Agarwal et al. 2024](https://arxiv.org/abs/2306.13649)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Distills teacher distributions over student self-generated G2 Radix rollouts, eliminating exposure bias on .vibe code synthesis. |
| <a id="d12-03"></a>`D12-03` | MiniLLM reverse-KL mode-seeking distillation ([Gu et al. 2024](https://arxiv.org/abs/2306.08543)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Minimizes KL[q\_θ ‖ p] so compact 15–300 MiB QualiaMicroP64 students focus on major accurate teacher modes rather than smearing mass. |
| <a id="d12-04"></a>`D12-04` | DoReMi / Group-DRO dynamic domain reweighting ([Xie et al. 2023](https://arxiv.org/abs/2305.10429)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Updates .q42 domain sampling weights via TrackAndStopBandit in TrainControlUniforms (< 50 µs hot-patch, 2.6x–4x faster baseline). |
| <a id="d12-05"></a>`D12-05` | RegMix regression-guided mixture optimization ([Liu et al. 2024](https://arxiv.org/abs/2407.01492)) | `ADAPT_TO_ARENA_IR` | `synth-p64-forge` | **8/10** | Fits lightweight linear/tree predictors on small 15 MiB LoD 3 proxy runs to choose optimal domain mixes before Colab L4/A100 bursts. |
| <a id="d12-06"></a>`D12-06` | ULD cross-tokenizer 1D Wasserstein optimal-transport distillation ([Boizard et al. 2025](https://arxiv.org/abs/2402.12030)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Enables direct Qwen4 <-> Gemma4 <-> QualiaMicroP64 logit distillation via O(k log k) sorted top-k probability W1 transport in VRAM. |
| <a id="d12-07"></a>`D12-07` | DSKD dual-space cross-tokenizer distillation ([Zhang et al. 2024/2025](https://arxiv.org/abs/2406.17328)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Projects teacher hidden states via one tiny linear matrix W\_{t->s} to unify teacher/student logit spaces across mismatched vocabularies. |
| <a id="d12-08"></a>`D12-08` | 4-Tier Matryoshka (15:48:128:300 MiB, LoD 3 -> LoD 0) prefix-sliced nested KL+CE (spec v2.0 §11.1) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Trains all 4 progressive DMoS LoD slices simultaneously inside one G1 forward/backward pass so LoD 3 activates in < 1.5 ms. |
| <a id="d12-09"></a>`D12-09` | LESS low-rank r=16 projected gradient-similarity coreset sieving ([Xia et al. 2024](https://arxiv.org/abs/2402.04333)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Uses O-LoRA gradients + Johnson-Lindenstrauss random projections to select top-5% high-influence .q42 episodes before Colab bursts. |
| <a id="d12-10"></a>`D12-10` | RSQ token-salience-weighted .p64 Q4_K_SOA/NVFP4 PTQ calibration ([Sung et al. 2025](https://arxiv.org/abs/2503.01820)) | `ADAPT_TO_ARENA_IR` | `etalon-model` | **8/10** | Weights calibration Hessians by attention/excess-loss salience so critical .vibe/Q42LEX tokens survive 4-bit quantization cleanly. |
| <a id="d12-11"></a>`D12-11` | synth-transpile 4-view fixed-point SceneIR teacher scaffolding (spec v2.0 §9.2) | `ADOPT_DIRECT` | `synth-transpile` | **9/10** | Generates verified multi-view deterministic teacher bundles for spatial/3D .p64 specialists with zero external LLM calls. |
| <a id="d12-12"></a>`D12-12` | Dataset Cartography confidence/variability hard-example mining ([Swayamdipta et al. 2020](https://arxiv.org/abs/2009.10795)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Tracks per-episode (mean_p, std_p) in fixed host-ring stats to prioritize ambiguous learnable examples and quarantine mislabeled noise. |
| <a id="d12-13"></a>`D12-13` | Hard-negative .q42 NQuin type-consistent link corruption curricula | `ADOPT_DIRECT` | `qualia-core-db` | **9/10** | Generates type-valid false triples on GPU via GpuNQuinSieve to sharpen fine-grained ontological discrimination without trivial errors. |
| <a id="d12-14"></a>`D12-14` | Progressive sequence-bucket curriculum (T_bucket: 1024 -> 16384) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Steps smoothly across the 5 static G1 cu_seqlens buckets, cutting early epoch compute by 4x with zero padding FLOPs. |
| <a id="d12-15"></a>`D12-15` | Self-Distillation with Deterministic Rung-4 Rejection Sampling (RAFT/STaR) | `ADAPT_TO_ARENA_IR` | `synth-p64-forge` | **9/10** | Filters self-generated G2 traces strictly through qualia-p64-scorer Rung 4 before recycling into SFT/GKD, preventing drift. |
| <a id="d12-16"></a>`D12-16` | Path C2 kept_idx dual-model GPU teacher-logit gather (spec v2.0 §11.1) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Gathers only pruned Q42LEX-surviving teacher logits directly on GPU, cutting KL HBM and bandwidth by 60%–75%. |
| <a id="d12-17"></a>`D12-17` | Top-k (k=64) sparse teacher-logit caching in compressed QBDL .hmc | `ADAPT_TO_ARENA_IR` | `etalon-model-io` | **8/10** | Stores sparse BF16 (token_id, logit) tails on NVMe so large 35B+ teachers need not stay co-resident during student training. |
| <a id="d12-18"></a>`D12-18` | Jensen-Shannon divergence (JSD) hybrid forward/reverse KL in GKD | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Smoothly interpolates β ∈ [0, 1] via TrainControlUniforms to balance mode-covering diversity and mode-seeking precision. |
| <a id="d12-19"></a>`D12-19` | TrackAndStopBandit multi-armed domain scheduler (etalon-inference-lab) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Reuses our existing live bandit crate to adapt .q42 curriculum sampling rates dynamically with < 50 µs overhead. |
| <a id="d12-20"></a>`D12-20` | Exact BLAKE3 deduplication + MinHash-LSH near-dedup on .q42 intake | `ADOPT_DIRECT` | `qualia-core-db` | **8/10** | Prevents memorized boilerplate loops from inflating Rho-1/loss signals during continual specialist fine-tuning. |
| <a id="d12-21"></a>`D12-21` | Cross-host 152B SymbolicBusFrame structured distillation (spec v2.0 §9.2) | `ADOPT_DIRECT` | `qualia-p64-runtime` | **9/10** | Transfers task competence across incompatible architectures (Qwen4 ↔ Gemma4) using zero-hidden-state symbolic packets. |
| <a id="d12-22"></a>`D12-22` | Temperature-scaled teacher softmax smoothing (T_kd = 1.5..2.0) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Exposes dark-knowledge relational structure across rare tokens inside the fused chunked-SRAM KL kernel. |
| <a id="d12-23"></a>`D12-23` | Multi-scale difficulty bucketing aligned to qualia-p64-scorer Rungs 1–4 | `ADOPT_DIRECT` | `synth-p64-forge` | **8/10** | Schedules Rung-1 syntax before Rung-4 multi-physics tasks, stabilizing early gradient SNR in QualiaMicroP64. |
| <a id="d12-24"></a>`D12-24` | Online EGraphArena AST canonicalization of .vibe training examples | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Collapses redundant syntactic variants of equivalent .vibe laws so data efficiency climbs sharply. |
| <a id="d12-25"></a>`D12-25` | Self-paced curriculum weight decay tied to loss_scale stability | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Gently downweights ultra-high-loss corrupt samples inside ForgeAutogradTapeEntry epilogues without dropping batches. |
| <a id="d12-26"></a>`D12-26` | B1–B15 gravity/vacuum domain randomization curriculum | `ADOPT_DIRECT` | `synth-gamification` | **8/10** | Ensures physics/biomechanical .p64 specialists generalize across unseen environmental constants rather than memorizing g = 9.81. |
| <a id="d12-27"></a>`D12-27` | Contrastive hard-negative mining from FlightRecorderDump failures | `ADOPT_DIRECT` | `synth-p64-forge` | **8/10** | Feeds exact failing .q42/.hmc sample hashes back into targeted remediation micro-epochs. |
| <a id="d12-28"></a>`D12-28` | Weighted cross-entropy emphasizing Q42LEX IRIs and QUDT Quantity tokens | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Multiplies per-token loss weight inside SRAM via a 1-bit is_structural flag in the packed cu_seqlens slab. |
| <a id="d12-29"></a>`D12-29` | Token-dropout regularization on prompt context during SFT/distillation | `ADOPT_DIRECT` | `etalon-train` | **7/10** | Uses Philox masks in registers to reduce overfitting on repeated system instructions inside compact specialist datasets. |
| <a id="d12-30"></a>`D12-30` | Balanced task-sampling quota via qualia-p64-remuneration dataset lineage | `ADAPT_TO_ARENA_IR` | `qualia-core-db` | **7/10** | Ensures underrepresented Indigenous/community corpora retain minimum sampling floors regardless of raw token volume. |
| <a id="d12-31"></a>`D12-31` | Character-span optimal transport alignment for cross-tokenizer ULD | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Precomputes byte-boundary alignment spans on host threads before streaming aligned (t_idx, s_idx) pairs into AnvilPinnedRing. |
| <a id="d12-32"></a>`D12-32` | Online gradient-norm EMA outlier clipping per domain cohort | `ADOPT_DIRECT` | `etalon-train` | **7/10** | Keeps noisy web-derived text from starving clean .q42 verified deductions during joint training. |
| <a id="d12-33"></a>`D12-33` | Layer-wise cosine feature alignment (FitNets) for same-family pruning | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Aligns intermediate residual streams when distilling Qwen3.5 down to smaller layer counts without storing full hidden buffers. |
| <a id="d12-34"></a>`D12-34` | Synthetic .vibe unit-conversion augmentation via SiExponents | `ADOPT_DIRECT` | `vibe` | **8/10** | Deterministically generates exact equivalent physical problems across SI prefixes (mm/m/km, mPa/Pa/kPa). |
| <a id="d12-35"></a>`D12-35` | Exponential moving average (EMA) teacher self-distillation for Posture P1 | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Uses (w_bf16, ema_bf16) inside Schedule-Free style slots for continual local personalization with zero forgetting. |
| <a id="d12-36"></a>`D12-36` | Static epoch-fixed random uniform data shuffling across mixed .q42 domains | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Ignores domain convergence rates; superseded by online DoReMi/TrackAndStopBandit + Rho-1 token masking. |
| <a id="d12-37"></a>`D12-37` | Materializing full dense [B, T, V=262K] FP32 teacher logits on disk | `REJECT_HINDERANCE` | `etalon-model-io` | **1/10** | Consumes terabytes of NVMe and saturates PCIe; use sparse top-64 tails or on-the-fly kept_idx GPU gather. |
| <a id="d12-38"></a>`D12-38` | Distilling static world encyclopedias back into .p64 neural weights | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Directly defeats QualiaDB .q42 epistemic factorization, inflating model sizes 10x–100x and inducing factual hallucination. |
| <a id="d12-39"></a>`D12-39` | Unverified raw synthetic LLM data autophagy (model collapse loop) | `REJECT_HINDERANCE` | `synth-p64-forge` | **1/10** | Training recursively on unverified LLM outputs collapses tails; all synthetic data MUST pass Rung-4 deterministic verification. |
| <a id="d12-40"></a>`D12-40` | Storing full-rank dense gradient datastores for LESS influence scoring | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Exhausts disk and VRAM on 1B+ models; must use r=16 O-LoRA + JL random projections. |
| <a id="d12-41"></a>`D12-41` | Cross-vocabulary naive KL divergence without ULD/DSKD/mapping alignment | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Compares unrelated token indices mathematically, corrupting student gradients completely. |
| <a id="d12-42"></a>`D12-42` | Pure random token dropping (blind dropout) instead of Rho-1 excess loss | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Discards high-information IRI/AST tokens equally with filler; superseded by Free-Reference Rho-1 masking. |
| <a id="d12-43"></a>`D12-43` | Training Posture P2 Commons students on FLAG_SANCTUARY teacher traces | `REJECT_HINDERANCE` | `synth-colab` | **1/10** | Violates Sanctuary airlock via distillation extraction; blocked fail-closed by SanctuaryScrubberGate. |
| <a id="d12-44"></a>`D12-44` | Offline Python HuggingFace datasets Arrow streaming cache bloat | `REJECT_HINDERANCE` | `etalon-model-io` | **2/10** | Breaks pure-Rust zero-Torch policy and duplicates storage; superseded by AnvilIoPipeline .q42/QBDL rings. |
| <a id="d12-45"></a>`D12-45` | Full-sequence forward-KL distillation over off-policy verbose CoT essays | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Causes mass-covering blur on compact micro-models; superseded by on-policy GKD + reverse-KL on compressed .vibe traces. |
| <a id="d12-46"></a>`D12-46` | Unfiltered scraped social/web chat-slop token retention in etalon-tokenizer | `ALREADY_SUPERSEDED` | `etalon-model` | **2/10** | Wastes 60%–75% of embedding/LM-head FLOPs; superseded by Path C2 Q42LEX vocabulary pruning. |
| <a id="d12-47"></a>`D12-47` | Synchronous multi-process CPU token-scoring queue stalling GPU steps | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Adds GIL/IPC bubbles inside G1; Rho-1 excess-loss scoring belongs in SRAM on the GPU. |
| <a id="d12-48"></a>`D12-48` | Hard-coding teacher logits inside .qap deployable specialist packages | `REJECT_HINDERANCE` | `qap-compiler` | **1/10** | Bloats signed .qap artifacts needlessly; archive training intermediates in .qar cold storage instead. |
| <a id="d12-49"></a>`D12-49` | Unbalanced LoD 0-only training ignoring LoD 3..1 Matryoshka prefixes | `ALREADY_SUPERSEDED` | `etalon-train` | **2/10** | Destroys instant < 1.5 ms DMoS specialist activation; always train nested 15:48:128:300 MiB prefixes. |
| <a id="d12-50"></a>`D12-50` | Single-pass uncurated full-epoch dump into ephemeral Colab burst | `ALREADY_SUPERSEDED` | `synth-colab` | **3/10** | Burns Colab compute on low-influence boilerplate; superseded by LESS coreset sieving + Rho-1 masking. |

---

**Navigation:** [← D11](d11-rlvr-policy-gradients-preference-anti-cheat.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D13 →](d13-zero-copy-binary-io-tokenization-graph-sampling.md)
