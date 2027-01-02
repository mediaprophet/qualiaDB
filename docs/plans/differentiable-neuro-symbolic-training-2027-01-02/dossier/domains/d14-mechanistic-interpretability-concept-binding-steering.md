# Domain 14 (`D14`): Mechanistic Interpretability, Concept Binding & Activation Steering (`D14-01` .. `D14-50`)

**Navigation:** [← D13](d13-zero-copy-binary-io-tokenization-graph-sampling.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D15 →](d15-federated-decentralized-low-bandwidth-collective.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D14` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D14-01` .. `D14-50`) |
| **`ADOPT_DIRECT`** | **`24`** (`48%`) |
| **`ADAPT_TO_ARENA_IR`** | **`11`** (`22%`) |
| **`ALREADY_SUPERSEDED`** | `4` (`8%`) |
| **`REJECT_HINDERANCE`** | `11` (`22%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`35` / `50`** (`70%`) |
| **Mean Architectural Impact Score** | **`6.54 / 10`** (`6` rated `10/10`, `20` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (20), `synth-audit` (15), `etalon-inference` (3), `qualia-p64-runtime` (3), `qualia-p64-scorer` (2), `qualia-vault` (2), `synth-colab` (2), `qualia-core-db` (1), `qualia-pouw` (1), `synth-p64-forge` (1) |

---

## Top 3 Domain 14 Breakthroughs

1. **Inline Matryoshka + JumpReLU SAEs Anchored to Q42LEX (qrel:activatesConcept):** Combines JumpReLU\_θ(z) = z·H(z - θ) (eliminating L1 shrinkage) with nested Matryoshka prefixes (M_1 < ... < M_n) to eliminate feature absorption while mapping atoms straight to .q42 NQuin IDs. Runs inside fixed EtalonDeviceArena slabs using CTA-SLM bitonic Top-K (< 15 µs/layer) with zero prism edits.
2. **Closed-Form Streaming LEACE (P = I - Σ\_XZ...) + AtP\* Single-Backward Localization:** Strips residual JS/owl:Thing linear subspaces in one streaming covariance pass (**0 GB activation disk cache**) and localizes causal circuits in 2 fwd + 1 bwd passes (grad \* Δact with QK recomputation).
3. **Sparse Crosscoders & do(...) Causal Scrubbing in synth-audit:** Audits exact representation diffs between base trunks and .p64 O-LoRA cartridges while verifying genuine .q42 triple reliance before ML-DSA-65 signing.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Exporting Personal Sanctuary SAE Feature Activations to Public Telemetry:** Even sparse monosemantic feature indices directly leak sensitive Sphere::Selfhood concepts (health, identity, private notes), breaching the VaultContainerV2 airlock and SanctuaryScrubberGate.
2. **Unconstrained Post-Hoc Activation Steering on Multi-Physics Models:** Injecting raw additive vectors into hidden states without physical projection can push .emf/.m64 material outputs outside α + ρ + τ <= 1, breaking energy conservation and failing 589 nm metamer verification.

## Global Top-50 Priority Backlog Anchors Originating in D14

- **Rank #40** (`W4`, `D14-02`, `D14-03`, `D14-05`, `D14-10`, `D14-29`): Inline JumpReLU/Matryoshka SAEs Bound to Q42LEX NQuins + Closed-Form Streaming LEACE JS/owl:Thing Erasure → *etalon-train, synth-audit*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D14-01` .. `D14-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d14-01"></a>`D14-01` | BatchTopK Sparse Autoencoders ([Bussmann et al. 2024](https://arxiv.org/abs/2412.06410)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Relaxes top-k to batch level for better reconstruction at fixed average sparsity; inference uses one pre-estimated global threshold θ inside G1. |
| <a id="d14-02"></a>`D14-02` | JumpReLU Sparse Autoencoders ([Rajamanoharan et al. 2024](https://arxiv.org/abs/2407.14435)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Separates feature detection from magnitude using STE-trained L0 penalty (z \* H(z - θ)), eliminating L1 shrinkage cleanly in SRAM. |
| <a id="d14-03"></a>`D14-03` | Matryoshka Sparse Autoencoders ([Bussmann et al. 2025](https://arxiv.org/abs/2503.17547)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Trains nested dictionary prefixes simultaneously, drastically reducing feature absorption and matching our 4-tier Matryoshka .p64 LoD hierarchy. |
| <a id="d14-04"></a>`D14-04` | Top-K Sparse Autoencoders with AuxK dead-feature revival (cited in [arXiv:2407.14435](https://arxiv.org/abs/2407.14435)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Direct fixed-k compute bound maps perfectly to static EtalonDeviceArena buffers and G1 CUgraphExec launch grids. |
| <a id="d14-05"></a>`D14-05` | Inline .q42-anchored SAE binding (qrel:activatesConcept, p64:featureMonosemanticityBps, spec v2.0 §8.4) | `ADOPT_DIRECT` | `qualia-core-db` | **10/10** | Binds monosemantic SAE dictionary atoms directly to Q42LEX NQuin concept IDs inside .qap metadata for verifiable interpretability. |
| <a id="d14-06"></a>`D14-06` | Skip Transcoders extracting MLP input-output circuit rules ([Dunefsky et al. 2024](https://arxiv.org/abs/2406.11944), [arXiv:2501.18823](https://arxiv.org/html/2501.18823v2)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Adds W_skip \* x affine bypass around sparse MLP replacements, lifting circuit interpretability on SAEBench without losing reconstruction. |
| <a id="d14-07"></a>`D14-07` | Cross-Layer Transcoders (CLTs) & Attribution Graphs ([Lindsey et al. 2025](https://transformer-circuits.pub/2025/attribution-graphs/methods.html)) | `ADAPT_TO_ARENA_IR` | `synth-audit` | **9/10** | Reads residual at layer l and writes to all subsequent MLP outputs, exporting compact computational circuit graphs into .q42 audit records. |
| <a id="d14-08"></a>`D14-08` | Sparse Crosscoders for base-trunk vs .p64 cartridge model diffing ([Lindsey et al. 2024](https://transformer-circuits.pub/2024/crosscoders/index.html)) | `ADAPT_TO_ARENA_IR` | `synth-audit` | **9/10** | Learns one shared dictionary across frozen trunk and fine-tuned O-LoRA cartridge to isolate newly acquired vs altered features cleanly. |
| <a id="d14-09"></a>`D14-09` | Attribution Patching (AtP\*) single-backward circuit localization ([Kramar et al. 2024](https://arxiv.org/abs/2403.00745)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Localizes causal circuits in 2 fwd + 1 bwd pass (grad \* Δact) with attention-softmax QK recomputation fixing saturated-attention blind spots. |
| <a id="d14-10"></a>`D14-10` | LEACE exact closed-form Linear Concept Erasure ([Belrose et al. 2023/2025](https://arxiv.org/abs/2306.03819)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Obliterates residual JS/owl:Thing linear subspaces in closed form via cross-covariance null-space projection P = I - Σ\_XZ ... on .p64 heads. |
| <a id="d14-11"></a>`D14-11` | Contrastive Activation Addition (CAA) steering vectors ([Rimsky et al. 2024](https://arxiv.org/abs/2312.06681)) | `ADAPT_TO_ARENA_IR` | `etalon-inference` | **8/10** | Computes mean activation difference vectors over curated pairs; strictly gated by .q42 context flags and bounded magnitude norms. |
| <a id="d14-12"></a>`D14-12` | Causal do(...) interventional scrubbing verifying genuine .q42 reliance (spec v2.0 §8.4) | `ADOPT_DIRECT` | `synth-audit` | **10/10** | Swaps/ablates bound .q42 triples mid-inference and measures output delta to separate causal reasoning from surface shortcuts. |
| <a id="d14-13"></a>`D14-13` | Linear Epistemic-Uncertainty / Hallucination Probes feeding qualia-p64-scorer abstention gates | `ADOPT_DIRECT` | `qualia-p64-scorer` | **9/10** | Tiny O(D) linear probe over residual streams outputs calibrated abstention scores in microseconds, triggering DMoS slot lookup or refusal. |
| <a id="d14-14"></a>`D14-14` | Gated Sparse Autoencoders solving L1 shrinkage ([Rajamanoharan et al. 2024](https://arxiv.org/abs/2404.16014)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Decouples detection from magnitude (2x fewer active features at parity); JumpReLU is preferred for lower inference compute. |
| <a id="d14-15"></a>`D14-15` | Orthogonality audits between SAE dictionary atoms & .p64b O-LoRA task subspaces | `ADOPT_DIRECT` | `synth-audit` | **9/10** | Verifies new specialist cartridges do not overwrite orthogonal safety/ontology directions inside qualia-p64-trunks. |
| <a id="d14-16"></a>`D14-16` | Pre-release trojan/backdoor activation-clustering scan in synth-audit | `ADOPT_DIRECT` | `synth-audit` | **9/10** | Clusters rare high-magnitude outlier activations on held-out clean + perturbed prompts before ML-DSA-65 P64M v5 signing. |
| <a id="d14-17"></a>`D14-17` | CLT-Forge sparse-decode training layout ([arXiv:2603.21014](https://arxiv.org/html/2603.21014v1)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Uses feature sharding and cached disk slabs for cross-layer transcoder training on H4/H5 GPUs without OOMing. |
| <a id="d14-18"></a>`D14-18` | P64RoutingSignature *Arrow* SVD right-singular-vector prototype check (spec v2.0 §14.3) | `ADOPT_DIRECT` | `qualia-p64-runtime` | **9/10** | Reuses compact 4–16 KiB SVD vectors for both training-free DMoS routing and mechanistic subspace inspection. |
| <a id="d14-19"></a>`D14-19` | Mahalanobis / Energy OOD abstention detector over active specialist layers | `ADOPT_DIRECT` | `qualia-p64-runtime` | **9/10** | Uses precomputed low-rank precision statistics to abstain cleanly when input falls outside a specialist's training manifold. |
| <a id="d14-20"></a>`D14-20` | Automated interpretability (autointerp) fuzzing/detection score calibration | `ADAPT_TO_ARENA_IR` | `synth-audit` | **7/10** | Evaluates monosemanticity strictly locally using Rung-4 or QualiaMicroP64 judges (zero external cloud egress of Sanctuary activations). |
| <a id="d14-21"></a>`D14-21` | Feature-absorption diagnostic matrix (parent→child hierarchy checks, [arXiv:2503.17547](https://arxiv.org/abs/2503.17547)) | `ADOPT_DIRECT` | `synth-audit` | **8/10** | Verifies Matryoshka SAE features mirror .q42 RDFS class hierarchies without collapsing general concepts into rare children. |
| <a id="d14-22"></a>`D14-22` | Attention-head QK-circuit attribution for .q42 triple retrieval verification | `ADOPT_DIRECT` | `synth-audit` | **8/10** | Checks whether retrieval heads genuinely attend to bound NQuin spans rather than recency/position artifacts. |
| <a id="d14-23"></a>`D14-23` | Decoder unit-norm constraint projection fused into SAE optimizer epilogue | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Prevents degenerate norm scaling tricks during L1/L0 SAE optimization with zero extra kernel launches. |
| <a id="d14-24"></a>`D14-24` | Quantized INT8 linear probe evaluation inside Tier V1 qualia-pouw audit | `ADOPT_DIRECT` | `qualia-pouw` | **8/10** | Guarantees deterministic cross-vendor verification of hallucination/safety probes under bit-exact dp4a/M31 arithmetic. |
| <a id="d14-25"></a>`D14-25` | Cross-layer L1-of-L2-norms sparsity loss in Crosscoders ([Lindsey et al. 2024](https://transformer-circuits.pub/2024/crosscoders/index.html)) | `ADOPT_DIRECT` | `synth-audit` | **8/10** | Cleanly separates trunk-shared features from cartridge-exclusive features when diffing .p64 updates. |
| <a id="d14-26"></a>`D14-26` | FlightRecorderDump top-k abnormal SAE feature spike snapshot on NaN/divergence | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Logs which conceptual features saturated right before a training instability, accelerating root-cause .vibe fixes. |
| <a id="d14-27"></a>`D14-27` | Randomized null-space erasure control baseline ([Belrose et al. 2023](https://arxiv.org/abs/2306.03819)) | `ADOPT_DIRECT` | `synth-audit` | **8/10** | Confirms LEACE concept removal cuts targeted subspace info far more than an equal-rank random projection. |
| <a id="d14-28"></a>`D14-28` | Gate6DecentralisedRoutingCalibration unit-variance adapter gain check (spec v2.0 §14.5) | `ADOPT_DIRECT` | `synth-p64-forge` | **9/10** | Ensures independently trained community .p64 cartridges have matched activation norms before DMoS composition. |
| <a id="d14-29"></a>`D14-29` | Low-rank covariance streaming accumulation for closed-form LEACE | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Computes Σ\_XX and Σ\_XZ in one streaming pass (O(D^2) fixed arena slab) instead of caching 500 GB of hidden states on disk. |
| <a id="d14-30"></a>`D14-30` | AuxK dead-latent recycling via residual reconstruction error | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Keeps >98% of fixed-slab SAE dictionary atoms active without dynamic allocation or resizing. |
| <a id="d14-31"></a>`D14-31` | Residual-stream norm-preserving spherical steering (slerp/clamped norm) | `ADAPT_TO_ARENA_IR` | `etalon-inference` | **7/10** | Prevents additive CAA steering vectors from pushing activations out of RMSNorm operating regimes. |
| <a id="d14-32"></a>`D14-32` | Subspace alignment cosine score comparing S1 O-LoRA vs S2 SymbolicBusFrame | `ADOPT_DIRECT` | `synth-audit` | **7/10** | Tracks representation drift across multi-host Qwen4 <-> Gemma4 specialist upgrades in .qar archives. |
| <a id="d14-33"></a>`D14-33` | Local-only VaultContainerV2 SAE inspection for personal Posture P1 hygiene | `ADOPT_DIRECT` | `qualia-vault` | **9/10** | Lets natural-person stewards audit their own local Sanctuary model features offline with zero telemetry egress. |
| <a id="d14-34"></a>`D14-34` | bfloat16 GEMM + FP32 accumulation fused encoder/decoder SAE kernels | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Doubles Tensor Core throughput during inline SAE training while avoiding sparsity-threshold quantization jitter. |
| <a id="d14-35"></a>`D14-35` | Exact-TopK warp-bitonic select inside CTA SLM for k <= 64 | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Replaces slow global sorts with deterministic intra-CTA selection inside G1, keeping latency < 15 µs per layer. |
| <a id="d14-36"></a>`D14-36` | Standard vanilla ReLU + L1-penalty SAE (Bricken et al. 2023 baseline) | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Suffers severe magnitude shrinkage and poor FVU/L0 Pareto frontier; superseded by JumpReLU / BatchTopK / Matryoshka SAEs. |
| <a id="d14-37"></a>`D14-37` | Exporting personal Sanctuary SAE feature activations to public telemetry | `REJECT_HINDERANCE` | `synth-colab` | **1/10** | Severe privacy breach reconstructing sensitive Sphere::Selfhood concepts; blocked fail-closed by SanctuaryScrubberGate. |
| <a id="d14-38"></a>`D14-38` | Unconstrained post-hoc activation steering breaking .emf physical passivity | `REJECT_HINDERANCE` | `etalon-inference` | **1/10** | Perturbing hidden states arbitrarily can violate α + ρ + τ <= 1 and 589 nm sodium physics laws downstream. |
| <a id="d14-39"></a>`D14-39` | Brute-force full-network activation patching per neuron (2.7e9 fwd passes) | `REJECT_HINDERANCE` | `synth-audit` | **1/10** | Computationally intractable; superseded by single-backward AtP\* prefiltering + targeted verification. |
| <a id="d14-40"></a>`D14-40` | Caching 500 GB of uncompressed multi-layer activations to disk for LEACE | `ALREADY_SUPERSEDED` | `etalon-train` | **2/10** | Exhausts laptop/Colab NVMe; superseded by single-pass streaming covariance Σ\_XX/Σ\_XZ accumulation. |
| <a id="d14-41"></a>`D14-41` | Calling external cloud LLM APIs to auto-label Posture P1 SAE features | `REJECT_HINDERANCE` | `synth-colab` | **1/10** | Egresses private activating token snippets from VaultContainerV2, violating Sanctuary airlock invariants. |
| <a id="d14-42"></a>`D14-42` | Runtime dynamic torch.nn.Module forward hooks for steering in Rust | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Induces dynamic dispatch and breaks static G1/G2 CUgraphExec capture; fuse steering vectors into static slot uniforms. |
| <a id="d14-43"></a>`D14-43` | Hard-pruning NaturalPerson / species concepts via LEACE erasure | `REJECT_HINDERANCE` | `synth-audit` | **1/10** | Corrupts required humanitarian/biosphere ontologies; LEACE targets only invalid residual JS/owl:Thing subspaces. |
| <a id="d14-44"></a>`D14-44` | Unbounded dictionary-size growth / dynamic feature-splitting allocations | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Breaks static EtalonDeviceArena memory bounds; use fixed-size Matryoshka dictionaries + AuxK recycling. |
| <a id="d14-45"></a>`D14-45` | Unverified linear probe overriding hard Rung-4 SHACL/Prism verification | `REJECT_HINDERANCE` | `qualia-p64-scorer` | **1/10** | Probabilistic probes are abstention signals only, never replacements for deterministic symbolic/compiler gates. |
| <a id="d14-46"></a>`D14-46` | Storing unencrypted personal CAA steering vectors outside VaultContainerV2 | `REJECT_HINDERANCE` | `qualia-vault` | **1/10** | Leaks private user preference directions across sessions; must live inside AES-256-GCM vault slots with duress zeroization. |
| <a id="d14-47"></a>`D14-47` | Naive L1-only Cross-Layer Transcoder without W_skip affine bypass | `ALREADY_SUPERSEDED` | `synth-audit` | **3/10** | Wastes dictionary capacity reconstructing linear maps; superseded by Skip Transcoders. |
| <a id="d14-48"></a>`D14-48` | Using global dense softmax steering masks across unrelated DMoS slots | `REJECT_HINDERANCE` | `qualia-p64-runtime` | **2/10** | Cross-contaminates independent community specialists and breaks W_i^T W_j = 0 isolation guarantees. |
| <a id="d14-49"></a>`D14-49` | Training interpretability probes on uncalibrated floating-point outliers | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Skewed covariance matrices reduce probe AUROC; always apply after RMSNorm / QK-Norm. |
| <a id="d14-50"></a>`D14-50` | Skipping pre-release backdoor activation scans on third-party Q-CDN cartridges | `REJECT_HINDERANCE` | `synth-audit` | **1/10** | Violates collect != activate security posture; synth-audit MUST scan before activation. |

---

**Navigation:** [← D13](d13-zero-copy-binary-io-tokenization-graph-sampling.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D15 →](d15-federated-decentralized-low-bandwidth-collective.md)
