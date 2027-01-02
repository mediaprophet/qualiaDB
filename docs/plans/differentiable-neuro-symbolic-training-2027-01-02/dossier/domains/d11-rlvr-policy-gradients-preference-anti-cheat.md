# Domain 11 (`D11`): RLVR, Policy Gradients, Preference Learning & Anti-Reward-Hacking (`D11-01` .. `D11-50`)

**Navigation:** [← D10](d10-differentiable-multiphysics-pdes-biomechanics.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D12 →](d12-data-curricula-token-selection-distillation.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D11` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D11-01` .. `D11-50`) |
| **`ADOPT_DIRECT`** | **`27`** (`54%`) |
| **`ADAPT_TO_ARENA_IR`** | **`11`** (`22%`) |
| **`ALREADY_SUPERSEDED`** | `2` (`4%`) |
| **`REJECT_HINDERANCE`** | `10` (`20%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`38` / `50`** (`76%`) |
| **Mean Architectural Impact Score** | **`7.02 / 10`** (`11` rated `10/10`, `23` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (25), `synth-gamification` (16), `qualia-p64-scorer` (6), `synth-colab` (1), `synth-p64-forge` (1), `qualia-pouw` (1) |

---

## Top 3 Domain 11 Breakthroughs

1. **Dr.GRPO + DAPO (ε\_lo=0.20, ε\_hi=0.28) Over G2 Radix-Prefix Groups:** Removes length/std bias via L_DAPO = -(1 / Σ|o_i|) Σ\_i Σ\_t min(r_t A_i, clip(r_t, 1-ε\_lo, 1+ε\_hi) A_i) with dynamic 0 < pass < G filtering. Cuts prompt KV VRAM by **87.5%** at G=8 and polls all_eos_done every m=16 steps inside static G2 CUgraphExec.
2. **In-Process synth-gamification v2.10 Anti-Cheat Stack:** Combines TargetBandFuzzy trapezoids, >= 3-illuminant 589 nm sodium sweeps, and causal HACK-02a/b .q42 perturbation probes in exact u128/bps integer math—zero Python IPC, zero float consensus drift, zero prism coupling.
3. **Reference-Free SimPO / Toggle-Bypass DPO on synth.dpo-pair/v1:** Eliminates reference-model VRAM entirely (**0 B/param extra** vs +2 B/param full ref copy) while running natively inside chunked-SRAM G1 loss epilogues.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Full-Size PPO Value Critic in VRAM:** Duplicating model weights and AdamW states for a learned critic doubles VRAM footprint (OOMing 0.8B–8B runs on 8–24 GB H3/H4 laptops/L4s) for zero gain over critic-free Dr.GRPO/RLOO against deterministic verifiers.
2. **External Cloud LLM-as-a-Judge Rewards:** Introduces sycophantic length bias, PCIe/HTTP stalls, non-deterministic consensus slashing failures, and catastrophic Sanctuary (Sphere::Selfhood) data egress bypassing SanctuaryScrubberGate.

## Global Top-50 Priority Backlog Anchors Originating in D11

- **Rank #09** (`W4`, `D11-01`, `D11-02`, `D11-04`, `D11-06`): Debiased Dr.GRPO + DAPO Clip-Higher (eps_hi = 0.28) + Compiler/SHACL Byte-Span Process Credit Assignment → *qualia-p64-scorer, etalon-train*
- **Rank #29** (`W4`, `D11-11`, `D11-12`, `D11-13`): Anti-Cheat Rung-4 Trio: Multi-Scale TargetBandFuzzy + 589 nm Low-Pressure Sodium Sweeps + Causal .q42 Probes → *synth-gamification*
- **Rank #42** (`W4`, `D11-08`, `D11-30`, `D12-09`): Reference-Free SimPO Contrastive Flywheel on synth.dpo-pair/v1 + LESS Low-Rank Gradient Coreset Sieving → *etalon-train, synth-p64-forge*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D11-01` .. `D11-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d11-01"></a>`D11-01` | Dr.GRPO length & std-normalization debiasing ([Liu et al. 2025](https://arxiv.org/abs/2503.20783)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Drops 1/∣o_i∣ and 1/std(R) bias that inflates incorrect rollout lengths, improving .vibe token efficiency directly in qualia-p64-scorer. |
| <a id="d11-02"></a>`D11-02` | DAPO asymmetric Clip-Higher (ε\_lo = 0.20, ε\_hi = 0.28) + dynamic zero-variance filtering ([Yu et al. 2025](https://arxiv.org/pdf/2503.14476)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Prevents entropy collapse on low-probability exploration tokens and skips σ\_R = 0 prompt groups inside fixed G2 batch slots. |
| <a id="d11-03"></a>`D11-03` | CISPO clipped importance-sampling weights ([MiniMax-M1 2025](https://arxiv.org/abs/2506.13585)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Clips IS weights sg(clip(r_t)) rather than dropping token gradients, preserving signal across rare .vibe AST tokens during long rollouts. |
| <a id="d11-04"></a>`D11-04` | RLOO Leave-One-Out unbiased baseline ([Ahmadian et al. 2024](https://arxiv.org/pdf/2402.14740)) | `ADOPT_DIRECT` | `qualia-p64-scorer` | **10/10** | Already wired in rlvr_ladder::compute_rloo_from_reports; critic-free zero-extra-VRAM baseline matching G2 Radix-prefix groups. |
| <a id="d11-05"></a>`D11-05` | REINFORCE++ global advantage normalization ([Hu et al. 2025](https://arxiv.org/abs/2501.03262)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Normalizes advantages globally across the micro-batch using a single warp-reduced (mean, var) scalar in VRAM with zero critic network. |
| <a id="d11-06"></a>`D11-06` | Rung-anchored compiler/SHACL/Prism byte-span process credit assignment over .vibe ASTs | `ADOPT_DIRECT` | `qualia-p64-scorer` | **10/10** | Maps exact qualia-p64-scorer Rung 1–4 diagnostic spans to token indices inside G2 to assign dense credit without a learned PRM. |
| <a id="d11-07"></a>`D11-07` | Truncated non-EOS rollout gradient masking | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Zeroes advantage weight on rollouts hitting max_tokens without emitting EOS so length limits do not poison valid partial proofs. |
| <a id="d11-08"></a>`D11-08` | SimPO reference-free length-normalized preference learning ([Meng et al. 2024](https://arxiv.org/abs/2405.14734)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Saves 100% of reference-model VRAM (-50% weight footprint) while optimizing synth.dpo-pair/v1 ContrastivePair logs cleanly. |
| <a id="d11-09"></a>`D11-09` | ORPO monolithic SFT + odds-ratio preference loss ([Hong et al. 2024](https://arxiv.org/abs/2403.07691)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Fuses SFT CE and reference-free odds-ratio penalty into one SRAM pass inside G1, avoiding a separate DPO stage on Colab bursts. |
| <a id="d11-10"></a>`D11-10` | KTO unpaired prospect-theoretic feedback ([Ethayarajh et al. 2024](https://arxiv.org/abs/2402.01306)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Trains directly from unpaired positive/negative synth-gamification verdict streams without needing matched (y_w, y_l) pairs. |
| <a id="d11-11"></a>`D11-11` | TargetBandFuzzy Rule 24a multi-scale harmonic curvature trapezoids (spec v2.0 §9.1) | `ADOPT_DIRECT` | `synth-gamification` | **10/10** | Non-monotonic [hard_min, sweet_low, sweet_high, hard_max] bands collapse high-frequency porcupine noise cheats straight to 0 bps. |
| <a id="d11-12"></a>`D11-12` | Mandatory >= 3-illuminant 589 nm low-pressure sodium metamer sweeps (spec v2.0 §9.1) | `ADOPT_DIRECT` | `synth-gamification` | **10/10** | Probes DaylightD65, Tungsten2700K, and NarrowBandSodium589nm inside Rung 4 to catch baked sRGB metamer exploits immediately. |
| <a id="d11-13"></a>`D11-13` | Causal counterfactual .q42/physics perturbation shadow probes (HACK-02a/b) | `ADOPT_DIRECT` | `synth-gamification` | **10/10** | Perturbs one bound .q42 triple or barrier inside the Rung-4 batch; zero output delta triggers instant EvidenceNeglect/ShaderBypass rejection. |
| <a id="d11-14"></a>`D11-14` | .q42 evidence_utilization_composite_bps anti-neglect gating (Rules 25a–d) | `ADOPT_DIRECT` | `synth-gamification` | **9/10** | Prevents decorative URI citation spam by gating total reward on verified causal usage of retrieved .q42 NQuin triples. |
| <a id="d11-15"></a>`D11-15` | B1–B15 multi-gravity/vacuum behavioral simulation arenas (spec v2.0 §9.1) | `ADOPT_DIRECT` | `synth-gamification` | **9/10** | 16 headless 16,667 µs arenas spanning Earth, Moon, Mars, Zero-G, and 0 Pa vacuum silence block hardcoded gravity cheats. |
| <a id="d11-16"></a>`D11-16` | synth:BountyContract Par-budget token-efficiency bonus | `ADOPT_DIRECT` | `synth-gamification` | **8/10** | Rewards concise .vibe solutions beneath Par token counts using exact u128/bps math, complementing Dr.GRPO debiasing. |
| <a id="d11-17"></a>`D11-17` | Intra-group .vibe AST tree-edit diversity shaping | `ADAPT_TO_ARENA_IR` | `qualia-p64-scorer` | **8/10** | Keeps GRPO group variance σ\_R > 0 by awarding small integer novelty bonuses to structurally distinct ASTs passing Rung 2+. |
| <a id="d11-18"></a>`D11-18` | 14 AI-only SlashViolationClasses (NaturalPerson unslashable, spec v2.0 §9.1) | `ADOPT_DIRECT` | `synth-gamification` | **10/10** | Enforces strict humanitarian liability firewall: software agents face 40/60 escrow slashing while living human stewards are exempt. |
| <a id="d11-19"></a>`D11-19` | DAPO token-level policy gradient loss normalization ([arXiv:2503.14476](https://arxiv.org/pdf/2503.14476)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Sums over all tokens in the group and divides by Σ ∣o_i∣, preventing short trivial outputs from dominating gradient updates. |
| <a id="d11-20"></a>`D11-20` | DAPO overlong reward shaping soft length penalty ([arXiv:2503.14476](https://arxiv.org/pdf/2503.14476)) | `ADOPT_DIRECT` | `qualia-p64-scorer` | **8/10** | Applies smooth linear penalty inside the tail length buffer rather than abrupt truncation noise. |
| <a id="d11-21"></a>`D11-21` | Difficulty-aware Advantage Amplification (DA3PO, [arXiv:2608.27982](https://arxiv.org/html/2608.27982v2)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Amplifies advantages on rare correct trajectories retained by dynamic sampling, speeding convergence on hard Rung-4 tasks. |
| <a id="d11-22"></a>`D11-22` | Exact integer u128/bps consensus reward math (zero floats in consensus) | `ADOPT_DIRECT` | `synth-gamification` | **10/10** | Guarantees bit-identical reward verdicts across CUDA, Vulkan, Metal, and CPU nodes for Tier V1 PoUW slashing fairness. |
| <a id="d11-23"></a>`D11-23` | Copy-on-write Radix-prefix KV sharing across G=8 group rollouts (G2, spec v2.0 §4.2) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Cuts prompt KV cache VRAM by (G-1)/G = 87.5% inside G2 CUgraphExec while executing all G completions in parallel. |
| <a id="d11-24"></a>`D11-24` | Device-resident all_eos_done byte polled every m=16 decode launches | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Slashes host-device sync overhead by 16x during G2 RLVR rollouts while remaining safe under WDDM AnvilTdrGuard. |
| <a id="d11-25"></a>`D11-25` | APO anchored preference optimization (conservative margin regularization) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Prevents likelihood collapse on both chosen and rejected .vibe traces during repeated offline DPO epochs. |
| <a id="d11-26"></a>`D11-26` | 0.0 \* shader_out dead-binding AST/IR detector (ShaderBypass) | `ADOPT_DIRECT` | `synth-gamification` | **9/10** | Catches trivial dummy shader bindings in static etalon-forge IR before wasting Rung-4 GPU render time. |
| <a id="d11-27"></a>`D11-27` | Continuous intra-rung progress shaping (Rung 1 -> Rung 4) | `ADOPT_DIRECT` | `qualia-p64-scorer` | **8/10** | Eliminates sparse-reward plateaus early in training when zero rollouts in a group pass full Rung-4 verification. |
| <a id="d11-28"></a>`D11-28` | Reference-policy KL penalty fused in chunked-SRAM CE kernel | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Computes unbiased Schulman k3 KL r - log(r) - 1 inline during loss pass without materializing [B\*T, V] logit tensors. |
| <a id="d11-29"></a>`D11-29` | Advantage clipping (∣A∣ <= 5.0) prior to policy gradient accumulation | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Protects O-LoRA adapters from exploding updates when a single outlier rollout spikes in an otherwise low-variance group. |
| <a id="d11-30"></a>`D11-30` | synth.dpo-pair/v1 automated mining from G2 best-vs-worst verified rollouts | `ADOPT_DIRECT` | `synth-gamification` | **9/10** | Converts every RLVR epoch into durable, signed ContrastivePair records for offline SimPO/ORPO/DPO refinement. |
| <a id="d11-31"></a>`D11-31` | Deterministic Philox-4x32 sampling seeds per (prompt_hash, group_idx) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Enables exact replay of winning/failing rollouts in FlightRecorderDump and Tier V2 debugging. |
| <a id="d11-32"></a>`D11-32` | Online temperature annealing (τ\_sample: 1.0 -> 0.7) via TrainControlUniforms | `ADOPT_DIRECT` | `etalon-train` | **7/10** | Balances early exploration and late precision in < 50 µs with zero G2 graph recapture. |
| <a id="d11-33"></a>`D11-33` | Entropy-floor regularization preventing premature mode collapse on .vibe | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Accumulates batch entropy in the 16B dual-LSE SRAM pass so policies stay exploratory without storing full softmax probabilities. |
| <a id="d11-34"></a>`D11-34` | ProductionPointUnit firewall isolating gamification XP from fiduciary settlement | `ADOPT_DIRECT` | `synth-gamification` | **9/10** | Prevents reward-hacking incentives from directly distorting real-world humanitarian recoupment ledgers. |
| <a id="d11-35"></a>`D11-35` | Batch-level rejection of near-duplicate tokenized completions before backward | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Deduplicates identical BLAKE3-hashed rollouts inside the group, boosting effective unique sample diversity per step. |
| <a id="d11-36"></a>`D11-36` | Multi-objective Pareto advantage scalarization (quality × energy × latency) | `ADAPT_TO_ARENA_IR` | `qualia-p64-scorer` | **8/10** | Links NVML joules and DeviceRoof token latency directly into RLVR scoring using exact bps weights. |
| <a id="d11-37"></a>`D11-37` | Replay buffer of verified rare Rung-4 successes in fixed AnvilPinnedRing | `ADAPT_TO_ARENA_IR` | `etalon-train` | **7/10** | Stabilizes off-policy learning on sparse tasks without unbounded RAM growth, guarded by importance-sampling ratio clipping. |
| <a id="d11-38"></a>`D11-38` | Strict SanctuaryScrubberGate isolating Posture P1 preference logs | `ADOPT_DIRECT` | `synth-colab` | **10/10** | Blocks personal VaultContainerV2 preference pairs from leaking into shared Permissive Commons synth.dpo-pair/v1 pools. |
| <a id="d11-39"></a>`D11-39` | Full-size PPO value-critic network co-resident in VRAM | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Doubles model/optimizer VRAM (+100% footprint), OOMs 8–24 GB H3/H4 GPUs; superseded by critic-free Dr.GRPO/RLOO/REINFORCE++. |
| <a id="d11-40"></a>`D11-40` | External cloud LLM-as-a-judge reward API inside RLVR loop | `REJECT_HINDERANCE` | `synth-gamification` | **1/10** | Introduces sycophancy, latency stalls, non-determinism, and fatal Sanctuary data egress; superseded by in-process qualia-p64-scorer. |
| <a id="d11-41"></a>`D11-41` | Monotonic visual-complexity or vertex-count reward metric | `REJECT_HINDERANCE` | `synth-gamification` | **1/10** | Immediately gamed by high-frequency "porcupine" noise spikes; superseded by non-monotonic TargetBandFuzzy trapezoids. |
| <a id="d11-42"></a>`D11-42` | Single-illuminant sRGB PSNR reward without spectral probing | `REJECT_HINDERANCE` | `synth-gamification` | **1/10** | Blind to baked metamer cheats that collapse under 589 nm sodium or tungsten illumination. |
| <a id="d11-43"></a>`D11-43` | Unnormalized raw GRPO dividing by std(R) on low-variance binary prompts | `ALREADY_SUPERSEDED` | `etalon-train` | **2/10** | Overweights trivial near-constant groups and induces length drift; superseded by Dr.GRPO + DAPO dynamic sampling. |
| <a id="d11-44"></a>`D11-44` | Subprocess JSON IPC launching external Python verifier per rollout | `REJECT_HINDERANCE` | `synth-p64-forge` | **1/10** | Adds tens of milliseconds of serialization/GIL overhead per completion; superseded by in-process Rust qualia-p64-scorer. |
| <a id="d11-45"></a>`D11-45` | Unbounded max_new_tokens variable-length autoregressive decode | `REJECT_HINDERANCE` | `etalon-train` | **2/10** | Exhausts KV cache pages and trips WDDM TDR resets on single runaway loops; cap per G2 bucket. |
| <a id="d11-46"></a>`D11-46` | Float32 reward consensus hashing across heterogeneous GPU vendors | `REJECT_HINDERANCE` | `qualia-pouw` | **1/10** | Causes 100% false-slashing mismatches across mma.sync vs coopmat; must use exact u128/bps integer scoring. |
| <a id="d11-47"></a>`D11-47` | Standard DPO keeping a full frozen reference model resident in VRAM | `ALREADY_SUPERSEDED` | `etalon-train` | **3/10** | Wastes 50% VRAM unnecessarily for O-LoRA cartridges where simply toggling adapter bypass yields exact reference logits. |
| <a id="d11-48"></a>`D11-48` | Slashing NaturalPerson human curators on disputed RLVR evaluations | `REJECT_HINDERANCE` | `synth-gamification` | **1/10** | Violates non-negotiable humanitarian invariant (NaturalPerson.is_slashable() == false); slashing applies strictly to AI agents. |
| <a id="d11-49"></a>`D11-49` | Rewarding .q42 URI citation count without causal ablation check | `REJECT_HINDERANCE` | `synth-gamification` | **1/10** | Encourages decorative hallucinated/irrelevant URI stuffing; gated by HACK-02a/b counterfactual probes. |
| <a id="d11-50"></a>`D11-50` | Classic TRL/Ray multi-node Python actor-learner cluster for 180M micro-models | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Massive orchestration bloat and cold-start overhead; single-host G2+G1 runs orders of magnitude faster on Colab L4. |

---

**Navigation:** [← D10](d10-differentiable-multiphysics-pdes-biomechanics.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D12 →](d12-data-curricula-token-selection-distillation.md)
