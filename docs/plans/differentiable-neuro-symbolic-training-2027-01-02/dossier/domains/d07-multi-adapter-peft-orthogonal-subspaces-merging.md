# Domain 7 (`D07`): Multi-Adapter PEFT, Continual Orthogonal Subspaces & Model Merging (`D07-01` .. `D07-50`)

**Navigation:** [← D06](d06-compiler-ir-autodiff-egraphs-rematerialization.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D08 →](d08-differentiable-neuro-symbolic-logic-grammar.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D07` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D07-01` .. `D07-50`) |
| **`ADOPT_DIRECT`** | **`28`** (`56%`) |
| **`ADAPT_TO_ARENA_IR`** | **`8`** (`16%`) |
| **`ALREADY_SUPERSEDED`** | `8` (`16%`) |
| **`REJECT_HINDERANCE`** | `6` (`12%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`36` / `50`** (`72%`) |
| **Mean Architectural Impact Score** | **`7.38 / 10`** (`9` rated `10/10`, `25` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (35), `etalon-model` (9), `synth-p64-forge` (2), `qualia-p64-runtime` (1), `etalon-wgsl-forge` (1), `qualia-p64-remuneration` (1), `qualia-p64-trunks` (1) |

---

## Top 3 Domain 7 Breakthroughs

1. **Roofline-Gated K-Cartridge O-LoRA + PCGrad + Exact FP32 Stiefel/QR Retraction (D07-09 + D07-10 + D07-11):** g_aux^⊥ = g_aux - [min(0, ⟨g_aux, g_task⟩)/(‖g_task‖₂² + ε)] g_task followed by A_k ← A_k - (A_k B_basis^T) B_basis, guaranteeing W_i^T W_j = 0 for Q16.16 qualia-p64-trunks admission while capping K (2–4 on H2/H3, 4–8 on H4, 8–16 on H5) with isolated [K] states.
2. **LoRA+ + rsLoRA + LoRA-GA + RTOFT (D07-01 + D07-06 + D07-16 + D07-17):** Combines η\_B = 16 η\_A, α/√r rank stabilization, gradient-aligned SVD init (2–4× faster convergence), and drift-triggered W(I+S) tangent updates (τ=0.10) for norm-preserving .emf/.qac adapters at LoRA speed.
3. **Zero-Break slot_page_table Paging + Matryoshka LoD 3→0 + < 1 ms Sanctuary Zeroization (D07-07 + D07-25 + D07-27):** Pre-carved 16 KiB page frames in EtalonDeviceArena hot-swap LoD 3 (r=8, < 1.5 ms) and scrub SLOT_FLAG_SANCTUARY (cuMemsetD8Async(0)) with **zero CUgraphExec recapture**.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **AdaLoRA Dynamic Mid-Run Shape Mutation (D07-45):** Shrinking/growing adapter ranks mid-run mutates buffer extents, destroying invariant ForgeAutogradTapeEntry byte offsets and forcing continuous CUgraphExec recapture.
2. **Merging FLAG_SANCTUARY Adapters Into Shared .p64b (D07-46):** Violates the fundamental VaultContainerV2 / SanctuaryScrubberGate airlock, leaking private personal adaptations into Permissive Commons artefacts.

## Global Top-50 Priority Backlog Anchors Originating in D07

- **Rank #07** (`W4`, `D21-01`, `D07-07`, `D21-06`): Fixed-Geometry 16 KiB slot_page_table CUgraphExec Paging + < 1.5 ms Matryoshka LoD 3 -> LoD 0 Streaming → *etalon-train, anvil-core*
- **Rank #22** (`W3`, `D07-01`, `D07-02`, `D07-03`, `D07-09`, `D07-11`): Roofline-Gated K-Cartridge O-LoRA + LoRA+ (eta_B = 16 eta_A) + Orthogonal PiSSA Init + Stiefel QR Retraction → *etalon-train, synth-p64-forge*
- **Rank #37** (`W3–W4`, `D02-04`, `D07-08`): ParetoQ Continual 16b -> 1.58b QAT (.p64 TERNARY_158) + Philox-Regenerated VeRA (< 100 KiB) for H1 Mobile → *etalon-train, etalon-model*
- **Rank #46** (`W3`, `D07-05`, `D07-04`): Cayley Butterfly Orthogonal Fine-Tuning (BOFT) + Fused GEMM-Epilogue DoRA Magnitude-Direction Decomposition → *etalon-train*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D07-01` .. `D07-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d07-01"></a>`D07-01` | LoRA+ Asymmetric LR (η\_B = 16 · η\_A) ([Hayou et al., 2024](https://arxiv.org/abs/2402.12354)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Restores optimal feature learning at large width by scaling η\_B ≫ η\_A (1–2% accuracy gain, up to **2× speedup**, zero extra VRAM/FLOPs); store [K] ratio scalars in TrainControlUniforms. |
| <a id="d07-02"></a>`D07-02` | InfLoRA Orthogonalized Continual Subspace ([Liang & Li, 2024](https://arxiv.org/abs/2404.00228)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Constrains new task adapter B_t orthogonal to prior-task DualGPM gradient space; maps directly onto .p64b P64BasisSlab (W_i^T W_j = 0) for zero-interference DMoS composition. |
| <a id="d07-03"></a>`D07-03` | PiSSA Principal Singular-Value Init ([Meng et al. 2024](https://arxiv.org/abs/2404.02948)) | `ADOPT_DIRECT` | `etalon-model` | **9/10** | Initializes A, B from top-r singular vectors of W₀ (leaving residual W_res = W₀ - BA frozen), accelerating early convergence; compute offline when forging .p64b slabs. |
| <a id="d07-04"></a>`D07-04` | DoRA Magnitude-Direction Decomposition ([Liu et al., 2024](https://arxiv.org/abs/2402.09353)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Decouples learnable column magnitude m from LoRA directional update V + BA; fuse column-norm + scale into the GEMM epilogue inside etalon-forge to eliminate extra HBM passes. |
| <a id="d07-05"></a>`D07-05` | BOFT / OFT Cayley Butterfly Orthogonal FT ([Qiu et al., 2023; Liu et al., 2024](https://arxiv.org/html/2405.17484v3)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Preserves hyperspherical energy norms between neurons (‖W'x‖ = ‖Wx‖), ideal for physically-constrained .emf/.qac adapters; use sparse butterfly factors in static arena buffers. |
| <a id="d07-06"></a>`D07-06` | RTOFT Drift-Triggered Tangent OFT ([arXiv:2611.33589](https://arxiv.org/html/2611.33589v1)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Replaces per-step matrix inversion with cheap skew-symmetric tangent step W(I + S) restored only when spectral drift ‖S‖₂ > τ=0.10, matching LoRA step speed while beating OFTv2 by +1.09 pts. |
| <a id="d07-07"></a>`D07-07` | CaraServe / S-LoRA / Punica Paged Segmented GEMM ([arXiv:2612.25800](https://arxiv.org/html/2612.25800)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Multiplexes rank-heterogeneous adapters across shared frozen trunks via slot_page_table indirection inside EtalonDeviceArena with zero cuMemAlloc churn and zero CUgraphExec recapture. |
| <a id="d07-08"></a>`D07-08` | VeRA Philox Random-Projection Scaling ([Kopiczko et al., 2023/2024](https://arxiv.org/abs/2310.11454)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Freezes shared random (A, B) and trains only tiny diagonal vectors (d, b) (10× smaller than LoRA); regenerate (A, B) via Philox-4x32 in registers for ultra-compact H1MobileWebGpu Sanctuary personalization. |
| <a id="d07-09"></a>`D07-09` | Roofline-Gated K-Cartridge Multiplexing (H2/H3: 2–4, H4: 4–8, H5: 8–16) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Bounds concurrent O-LoRA cartridges to hardware L2/VRAM roofs with isolated [K] grad_norm, loss_scale, lr, and step_t scalars in VRAM (zero cross-cartridge spike pollution). |
| <a id="d07-10"></a>`D07-10` | Intra-Cartridge Low-Rank PCGrad Projection | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Projects conflicting symbolic/physics auxiliary gradients onto normal plane of g_task inside (A_k, B_k) space (O(rD) < 5 µs/layer), resolving multi-objective tension cleanly. |
| <a id="d07-11"></a>`D07-11` | Exact FP32 Stiefel/QR Basis Retraction (Q16.16 Verified) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Applies exact A_k ← A_k - (A_k B_basis^T) B_basis + QR retraction after every step, guaranteeing machine-precision W_i^T W_j = 0 that passes qualia-p64-trunks Q16.16 admission. |
| <a id="d07-12"></a>`D07-12` | KnOTS SVD-Aligned LoRA Merging ([Stoica et al., 2024](https://arxiv.org/html/2410.19735v1)) | `ADOPT_DIRECT` | `etalon-model` | **9/10** | Concatenates and SVD-aligns misaligned LoRA task updates into a shared subspace before merging (+4.3% over baseline TIES/DARE); ideal for offline guild consolidation into .p64 packs. |
| <a id="d07-13"></a>`D07-13` | TIES-Merging Trim-Elect-Merge (Yadav et al., 2023) | `ADOPT_DIRECT` | `etalon-model` | **8/10** | Resolves sign interference and magnitude trimming when consolidating multiple Commons specialists offline inside synth-p64-forge. |
| <a id="d07-14"></a>`D07-14` | DARE Random Drop & Rescale ([Yu et al., 2023/2024](https://arxiv.org/html/2311.03099v3)) | `ADAPT_TO_ARENA_IR` | `etalon-model` | **8/10** | Drops 90–99% of redundant SFT delta parameters and rescales before merging; compose atop KnOTS (D07-12) using deterministic Philox seeds for reproducible guild merges. |
| <a id="d07-15"></a>`D07-15` | Model-Stock Geometric Center Merging ([Jang et al. 2024](https://arxiv.org/abs/2403.19522)) | `ADOPT_DIRECT` | `etalon-model` | **8/10** | Interpolates fine-tuned variants toward the center of the weight-space sphere anchored to W₀; low-cost guild stabilization pass. |
| <a id="d07-16"></a>`D07-16` | LoRA-GA Gradient-Aligned Initialization ([Wang et al., 2024](https://arxiv.org/html/2407.05000v2)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Aligns initial (A, B) SVD factors to full-FT gradient on one calibration batch (2–4× faster convergence, approaching full-FT on GSM8K/HumanEval); run once before static G1 capture. |
| <a id="d07-17"></a>`D07-17` | rsLoRA Rank-Stabilized α/√r Scaling ([Kalajdzievski, 2023](https://arxiv.org/abs/2312.03732)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Replaces α/r with α/√r to prevent update collapse at higher ranks (r = 32..64) on H4/H5 adapters; mandatory default scaling inside etalon-train. |
| <a id="d07-18"></a>`D07-18` | FourierFT Spectral Basis Adapters (Gao et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Learns sparse 2D DFT coefficients inverted to weight deltas; ultra-compact for .p64 edge delivery but slightly slower per step than LoRA/VeRA. |
| <a id="d07-19"></a>`D07-19` | ReFT / LoReFT Representation Interventions (Wu et al., 2024) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Modifies low-rank subspaces of *hidden states* rather than weights (10–50× fewer params than LoRA); strong candidate for tiny .q42 concept-steering modules. |
| <a id="d07-20"></a>`D07-20` | LoRA-XS SVD-Core Adaptation (Bałazy et al., 2024) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Freezes truncated SVD (U, V) of W₀ and trains only an r×r core matrix R; fits tiny H1/H2 devices with near-zero optimizer state. |
| <a id="d07-21"></a>`D07-21` | LoRASC Slow-Fast Cascading Adapters ([arXiv:2407.01491](https://arxiv.org/pdf/2407.01491)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | EMA-merges a fast-updating adapter into a slow generalized adapter periodically; fits cleanly with Schedule-Free (D01-14) buffers. |
| <a id="d07-22"></a>`D07-22` | HRA Householder Reflection Adaptation ([Yuan et al., 2024](https://arxiv.org/html/2405.17484v3)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Bridges low-rank and orthogonal adaptation via r learnable Householder reflections, avoiding O(b³) Cayley matrix inversion. |
| <a id="d07-23"></a>`D07-23` | LoRA-SB / Exact Gradient-Match Low-Rank (2025) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Aligns low-rank trajectory closely to full fine-tuning via small core matrix scaling; evaluate against LoRA-GA (D07-16). |
| <a id="d07-24"></a>`D07-24` | .p64b Signed Dual FP32 + Q16.16 Basis Slab Container | `ADOPT_DIRECT` | `etalon-model` | **10/10** | Replaces pickle-based `*_trunk_basis.pt` files with 64B-aligned, ML-DSA-65-signed zero-copy basis slabs; foundational Wave W1 Python-retirement deliverable. |
| <a id="d07-25"></a>`D07-25` | Matryoshka Rank-Prefix Slicing (r = 8, 16, 32, 48, 64) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Nested prefix training inside O-LoRA lets DMoS stream LoD 3 (r=8) in < 1.5 ms and progressively widen to LoD 0 (r=64) with zero recapture. |
| <a id="d07-26"></a>`D07-26` | P64RoutingSignature (*Arrow* SVD Subspace Prototype) | `ADOPT_DIRECT` | `qualia-p64-runtime` | **9/10** | Embeds top-r_s right singular vectors of A_k + Q42LEX bloom filter (4–16 KiB) for training-free dynamic routing of newly activated Q-CDN cartridges. |
| <a id="d07-27"></a>`D07-27` | Slot-Scoped Sanctuary Unmount & < 1 ms Zeroization | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Mounts VaultContainerV2 personal adapters in isolated SLOT_FLAG_SANCTUARY page frames; executes cuMemsetD8Async(0) < 1 ms on exit or duress PIN without touching Commons slots. |
| <a id="d07-28"></a>`D07-28` | Gate6DecentralisedRoutingCalibration Norm Matching | `ADOPT_DIRECT` | `synth-p64-forge` | **9/10** | Verifies unit-variance adapter output gain and calibrated energy abstention before signing, preventing loud community adapters from hijacking top-k composition. |
| <a id="d07-29"></a>`D07-29` | Fused O-LoRA Forward/Backward Epilogue (p64_fused) | `ALREADY_SUPERSEDED` | `etalon-wgsl-forge` | **9/10** | Already live for forward in etalon-wgsl-forge::numerical::p64_fused; extend with backward dA, dB grouped kernels in etalon-train. |
| <a id="d07-30"></a>`D07-30` | O-LoRA on Q, K, V, O, Gate, Up, Down Linear Layers | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Full-linear adaptation matches full-FT far better than Q,V-only LoRA on code/.vibe/reasoning tasks at modest VRAM cost. |
| <a id="d07-31"></a>`D07-31` | Task Arithmetic Linear Vector Composition (Ilharco et al., 2023) | `ALREADY_SUPERSEDED` | `etalon-model` | **6/10** | Naive sum of fine-tuned deltas causes interference; superseded by O-LoRA orthogonality (D07-11) and KnOTS-TIES (D07-12). |
| <a id="d07-32"></a>`D07-32` | SLERP Spherical Linear Interpolation (2-Model Merge) | `ALREADY_SUPERSEDED` | `etalon-model` | **5/10** | Only merges pairs smoothly without alignment; superseded for N > 2 guilds by KnOTS (D07-12) and Model-Stock (D07-15). |
| <a id="d07-33"></a>`D07-33` | Shared-Context Multi-Specialist Sweep (100% Shared Trunk FLOPs) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Evaluates/distills K adapters over identical .q42 prompt tokens simultaneously, amortizing 100% of frozen-trunk FLOPs and KV cache. |
| <a id="d07-34"></a>`D07-34` | Disjoint-Corpus Segmented Grouped-GEMM (W_base Read Amortization) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Amortizes frozen W_base HBM reads across K domain batches whenever Σ T_k ≤ M_crit ≈ 512. |
| <a id="d07-35"></a>`D07-35` | Soft λ\_orth Penalty Alone Without Exact Projection | `ALREADY_SUPERSEDED` | `etalon-train` | **4/10** | Leaves floating-point drift that fails qualia-p64-trunks Q16.16 orthogonality gate; must pair with exact FP32 retraction (D07-11). |
| <a id="d07-36"></a>`D07-36` | Adapter Weight-Decay Anchored to Zero (Not W₀) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Keeps unused subspace directions clean and bounded for smooth DMoS hot-unloading. |
| <a id="d07-37"></a>`D07-37` | Cross-Backbone Adapter Transfer via SymbolicBusFrame Distillation | `ADOPT_DIRECT` | `synth-p64-forge` | **9/10** | Transfers specialist behavior across Qwen4 ↔ Gemma4 ↔ QualiaMicroP64 using 152-byte zero-hidden-state frames instead of incompatible weight spaces. |
| <a id="d07-38"></a>`D07-38` | Per-Specialist SpecialistActivationSpan Recoupment Tag | `ADOPT_DIRECT` | `qualia-p64-remuneration` | **8/10** | Logs active DMoS slot IDs per task to route 10,000 bps commercial recoupment micro-units to actual contributing authors. |
| <a id="d07-39"></a>`D07-39` | LoRA-FA Frozen Random A Matrix (Zhang et al., 2023) | `ALREADY_SUPERSEDED` | `etalon-train` | **5/10** | Halves activation memory slightly; superseded by VeRA (D07-08) and LoRA-XS (D07-20) with much stronger byte savings. |
| <a id="d07-40"></a>`D07-40` | LoRA Dropout Zero-Out on Small Ranks (r ≤ 16) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **6/10** | Minor regularization; often redundant with Cautious masking (D01-04) and Q42 data diversity, and consumes RNG registers. |
| <a id="d07-41"></a>`D07-41` | QLoRA Backprop Through Frozen NVFP4/MXFP4 Trunk | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Keeps trunk weights frozen in 4-bit while computing dX on-the-fly in BF16/FP8 for O-LoRA adapters (dA, dB). |
| <a id="d07-42"></a>`D07-42` | Exact Integer i128 Q16.16 Orthogonality Verifier (qualia-p64-trunks) | `ALREADY_SUPERSEDED` | `qualia-p64-trunks` | **10/10** | Already live; serves as the final release gate verifying W_i^T W_j = 0 before ML-DSA-65 signing. |
| <a id="d07-43"></a>`D07-43` | Prefix-Tuning / Prompt-Tuning Virtual Tokens (Li & Liang, 2021) | `ALREADY_SUPERSEDED` | `etalon-train` | **4/10** | Consumes scarce context window and underperforms O-LoRA/LoReFT at equivalent bytes. |
| <a id="d07-44"></a>`D07-44` | IA3 Learned Elementwise Scaling Vectors (Liu et al., 2022) | `ALREADY_SUPERSEDED` | `etalon-train` | **4/10** | Extremely parameter-limited; superseded by VeRA (D07-08) and LoRA-XS (D07-20). |
| <a id="d07-45"></a>`D07-45` | AdaLoRA Dynamic Mid-Run SVD Rank Pruning/Reallocation (Zhang et al., 2023) | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Mutates tensor shapes (A_l, B_l) mid-training, shattering fixed EtalonDeviceArena byte offsets and forcing continuous CUgraphExec recapture. |
| <a id="d07-46"></a>`D07-46` | Merging FLAG_SANCTUARY Adapters Into Shared .p64b / Commons Packs | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Directly breaches Sphere::Selfhood airlock (SanctuaryScrubberGate), permanently exfiltrating personal VaultContainerV2 patterns into shared Permissive Commons bases. |
| <a id="d07-47"></a>`D07-47` | Unisolated Shared Global Grad-Clip / Loss-Scale Across K Cartridges | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Allows a single unstable cartridge's gradient spike to zero out or halve loss_scale for all K-1 innocent co-resident cartridges; violates D07-09 isolation. |
| <a id="d07-48"></a>`D07-48` | Loading PyTorch `*_trunk_basis.pt` Pickle Files in Production | `REJECT_HINDERANCE` | `etalon-model` | **1/10** | Exposes arbitrary code execution (CWE-502) and requires Python runtime; banned in favor of signed .p64b P64BasisSlab (D07-24). |
| <a id="d07-49"></a>`D07-49` | Uncalibrated Naive Top-k Summing of Community Adapters | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Mismatched logit norms let one overconfident adapter drown out others and trigger out-of-domain hallucinations; prevented by Gate 6 calibration (D07-28). |
| <a id="d07-50"></a>`D07-50` | Per-Step cuMemAlloc/cuMemFree When Hot-Swapping DMoS Slots | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Invalidates captured CUgraphExec pointers and fragments desktop VRAM; use fixed 16 KiB paged slot_page_table frames (D07-07). |

---

**Navigation:** [← D06](d06-compiler-ir-autodiff-egraphs-rematerialization.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D08 →](d08-differentiable-neuro-symbolic-logic-grammar.md)
