# Domain 21 (`D21`): Decentralised, Composable & Hot-Swappable Mixture-of-Specialists (DMoS) (`D21-01` .. `D21-50`)

**Navigation:** [← D20](d20-training-stability-flight-recorder-live-dsl-ux.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [Top-50 Priority Backlog →](../01-top-50-implementation-priority-backlog.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D21` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D21-01` .. `D21-50`) |
| **`ADOPT_DIRECT`** | **`29`** (`58%`) |
| **`ADAPT_TO_ARENA_IR`** | **`10`** (`20%`) |
| **`ALREADY_SUPERSEDED`** | `3` (`6%`) |
| **`REJECT_HINDERANCE`** | `8` (`16%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`39` / `50`** (`78%`) |
| **Mean Architectural Impact Score** | **`7.34 / 10`** (`15` rated `10/10`, `27` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `etalon-train` (14), `qualia-p64-runtime` (14), `anvil-core` (12), `synth-p64-forge` (3), `qualia-p64-remuneration` (2), `qualia-p64-scorer` (1), `qualia-core-db` (1), `qap-compiler` (1), `etalon-model` (1), `qualia-vault` (1) |

---

## Top 3 Domain 21 Breakthroughs

1. **Zero-Break Fixed-Slot EtalonDeviceArena + Progressive Matryoshka LoD 3→0 (D21-01, D21-06, D21-09):** Pre-carves 16 KiB-aligned page frames indexed by slot_page_table and active_specialist_mask. Hot-loading LoD 3 (~15 MiB) hits **< 1.5 ms** over PCIe 4.0 while LoD 2..0 (~300 MiB) stream asynchronously—**0 cuMemAlloc**, **0 CUgraphExec recapture**, and **2,500 ms** W-TinyLFU sticky hysteresis.
2. **Zero-Retrain *Arrow* + PHATGOOSE + Q42LEX Hybrid Routing (D21-02, D21-03, D21-04, D21-05):** Each guild signs a 4–16 KiB P64RoutingSignature (bloom filter + top-r_s SVD vector of B·A + < 4 KiB sigmoid gate + calibrated energy threshold), verified by Gate6DecentralisedRoutingCalibration. Newly activated Q-CDN cartridges route immediately in μs with zero central retraining and clean OOD abstention.
3. **152-Byte Zero-Hidden-State SymbolicBusFrame + Slot-Scoped Sanctuary Unmount (D21-07, D21-17, D21-18):** Decouples heterogeneous S2 micro-models (48B NQuin + 32B .vibe AST diff + 64B ActiveCue64 + 8B header) with zero hidden-dim coupling, enables < 1 ms duress wipe of *only* SLOT_FLAG_SANCTUARY page frames, and logs exact integer-bps SpecialistActivationSpan recoupment.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Monolithic Co-Trained 200 GB MoE Central-Router Lock-In (D21-43):** Coupling all experts to one jointly trained linear router destroys independent guild authorship, requires massive retraining per domain update, and cannot fit on consumer 8–24 GB H3/H4 GPUs.
2. **Raw Hidden-State Cross-Model Coupling (D21-44):** Passing latent tensors directly between Qwen4, Gemma4, and QualiaMicroP64 breaks silently across incompatible dimensions, layer norms, and RoPE frequencies—use 152-byte SymbolicBusFrames instead.

## Global Top-50 Priority Backlog Anchors Originating in D21

- **Rank #07** (`W4`, `D21-01`, `D07-07`, `D21-06`): Fixed-Geometry 16 KiB slot_page_table CUgraphExec Paging + < 1.5 ms Matryoshka LoD 3 -> LoD 0 Streaming → *etalon-train, anvil-core*
- **Rank #12** (`W4`, `D21-02`, `D21-03`, `D21-04`): Zero-Retrain P64RoutingSignature: Arrow Top-r_s SVD Subspace + < 4 KiB PHATGOOSE Self-Gates + Mahalanobis OOD → *qualia-p64-runtime, synth-p64-forge*
- **Rank #27** (`W4`, `D21-07`, `D21-08`): 152-Byte Zero-Hidden-State SymbolicBusFrame Cross-Backbone Collaboration + Tier S3 0-Param SemanticInstruments → *qualia-p64-runtime, qualia-core-db*
- **Rank #43** (`W4–W5`, `D21-05`, `D21-09`, `D21-18`, `D21-19`): Gate 6 Decentralised Routing Calibration + W-TinyLFU 3D Velocity-Cone Lookahead (2,500 ms) + Gate-Mass Attribution → *synth-p64-forge, anvil-core, qualia-p64-remuneration*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D21-01` .. `D21-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d21-01"></a>`D21-01` | Fixed-geometry 16 KiB slot_page_table + active_specialist_mask in EtalonDeviceArena (Spec §14.4) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Hot-loads/unloads specialists via prefetch_stream DMA + uniform bitmask flip with **0 cuMemAlloc calls and 0 CUgraphExec recapture**. |
| <a id="d21-02"></a>`D21-02` | *Arrow* training-free top-r_s SVD subspace LoRA routing ([Ostapenko et al. 2024](https://arxiv.org/abs/2405.11157)) | `ADOPT_DIRECT` | `qualia-p64-runtime` | **10/10** | Stores top-r_s right singular vectors of B·A inside 4–16 KiB P64RoutingSignature; newly downloaded Q-CDN cartridges route immediately with zero co-training. |
| <a id="d21-03"></a>`D21-03` | PHATGOOSE post-hoc author-trained sigmoid token self-gates ([Muqeeth et al. ICML 2024](https://arxiv.org/abs/2402.05859)) | `ADOPT_DIRECT` | `qualia-p64-runtime` | **10/10** | Freezes LoRA and trains < 4 KiB gate vector v per module (σ(v^T u_t)); composes independently published guild cartridges with zero central router. |
| <a id="d21-04"></a>`D21-04` | Mahalanobis + Energy OOD abstention thresholds (Spec §14.3) | `ADOPT_DIRECT` | `qualia-p64-scorer` | **10/10** | Triggers clean abstention or async slot page-in when resident specialists score below calibrated in-distribution energy floors, curbing hallucination. |
| <a id="d21-05"></a>`D21-05` | Gate6DecentralisedRoutingCalibration unit-variance gain & temperature gate (Spec §14.5) | `ADOPT_DIRECT` | `synth-p64-forge` | **10/10** | Normalizes independently trained guild adapter norms and energy temperatures prior to ML-DSA-65 signing so no loud specialist hijacks top-k merges. |
| <a id="d21-06"></a>`D21-06` | Progressive Matryoshka < 1.5 ms LoD 3 (~15 MiB) → LoD 0 (~300 MiB) streaming (Spec §14.4) | `ADOPT_DIRECT` | `anvil-core` | **10/10** | Serves immediately from LoD 3 prefix over PCIe 4.0 while LoD 2..0 stream asynchronously; demotes LoD 0 → LoD 3 gracefully under VRAM pressure. |
| <a id="d21-07"></a>`D21-07` | Cross-backbone 152-byte zero-hidden-state SymbolicBusFrame (Spec §14.2) | `ADOPT_DIRECT` | `qualia-p64-runtime` | **10/10** | 48B NQuin + 32B .vibe AST diff + 64B ActiveCue64 + 8B header decouples Tier S2 micro-models from host trunks (LargeHostForbiddenInLiveSim). |
| <a id="d21-08"></a>`D21-08` | Tier S3 0-Param .q42 SemanticInstrument deterministic routing (Spec §14.2) | `ADOPT_DIRECT` | `qualia-core-db` | **10/10** | Dispatches statutory, jural, QUDT dimensional, and taxonomic tasks straight to 42 MiB SlgArena bytecode at 0 neural VRAM and 0 token cost. |
| <a id="d21-09"></a>`D21-09` | W-TinyLFU frequency-recency admission + 3D velocity-cone lookahead (2,500 ms, 10/30/80 m) (Spec §14.3/14.4) | `ADOPT_DIRECT` | `anvil-core` | **10/10** | AnvilP64ResidencyScheduler prefetches Place-bound specialists before interaction and applies 2,500 ms sticky hysteresis to stop NVMe thrashing. |
| <a id="d21-10"></a>`D21-10` | Branch-Train-Merge (BTM) parallel independent domain training ([Li et al. 2022](https://arxiv.org/abs/2208.03306)) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Embarrassingly parallel guild training of domain specialists from a shared trunk without cross-guild gradient communication during training. |
| <a id="d21-11"></a>`D21-11` | Branch-Train-MiX (BTX) asynchronous guild lineage ([Sukhbaatar et al. 2024](https://arxiv.org/abs/2403.07816)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **9/10** | Combines independently trained BTM FFNs into optional sparse MoE trunks via lightweight router tuning while preserving standalone .p64 modularity. |
| <a id="d21-12"></a>`D21-12` | LoRAHub dynamic task-level LoRA weight composition ([Huang et al. 2023/2024](https://arxiv.org/abs/2307.13269)) | `ADAPT_TO_ARENA_IR` | `qualia-p64-runtime` | **8/10** | Optimizes scalar mixing weights w_k over resident O-LoRA slots on a tiny few-shot calibration set inside TrainControlUniforms (no trunk backprop). |
| <a id="d21-13"></a>`D21-13` | MoLE Mixture-of-LoRA-Experts learned layer-wise gating ([Wu et al. 2024](https://arxiv.org/abs/2404.13628)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Strong intra-layer composition when all K experts are co-present; adapt via optional guild-local router head rather than mandatory global co-training. |
| <a id="d21-14"></a>`D21-14` | LoraRetriever input-aware embedding retrieval & composition ([Zhao et al. 2024](https://arxiv.org/abs/2402.09997)) | `ADAPT_TO_ARENA_IR` | `anvil-core` | **9/10** | Maps directly onto Level-1 AnvilP64ResidencyScheduler prefetching using Q42LEX bloom filters + compact prototype cosine match. |
| <a id="d21-15"></a>`D21-15` | AdapterSoup domain-cluster weight averaging ([Chronopoulou et al. EACL 2023](https://arxiv.org/abs/2302.07027)) | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Merges compatible sibling adapters within the same orthogonal basis subspace (P64BasisSlab) to serve novel hybrid tasks with zero extra slot RAM. |
| <a id="d21-16"></a>`D21-16` | Model Soups greedy/uniform fine-tuned weight averaging ([Wortsman et al. ICML 2022](https://arxiv.org/abs/2203.05482)) | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Averages hyperparameter-varied checkpoints of one specialist guild cartridge before release to flatten loss basins at zero inference cost. |
| <a id="d21-17"></a>`D21-17` | Slot-scoped < 1 ms SLOT_FLAG_SANCTUARY VaultContainerV2 co-residency & duress zeroization (Spec §14.5) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Mounts personal specialists alongside public Commons slots; duress PIN wipes **only** that slot's 16 KiB page frames (cuMemsetD8Async(0) < 1 ms). |
| <a id="d21-18"></a>`D21-18` | Normalized router-gate-mass SpecialistActivationSpan attribution (Spec §14.5) | `ADOPT_DIRECT` | `qualia-p64-remuneration` | **10/10** | Logs exact per-slot active spans in integer bps so 4-class commercial recoupment rewards the specific authors whose specialists solved each task. |
| <a id="d21-19"></a>`D21-19` | collect != activate Q-CDN quarantine staging (Spec §14.1) | `ADOPT_DIRECT` | `qap-compiler` | **10/10** | Downloads signed .p64/.qap specialists into cold quarantine without auto-routing until steward explicitly verifies and enables them. |
| <a id="d21-20"></a>`D21-20` | Q42LEX 64-bit predicate/class bloom filter inside P64RoutingSignature (Spec §14.3) | `ADOPT_DIRECT` | `qualia-p64-runtime` | **9/10** | Filters candidate ColdNvmeMmap specialists in O(1) nanoseconds using .q42 BIDX namespace overlap before running any SVD dot product. |
| <a id="d21-21"></a>`D21-21` | Pack-of-LLMs / weighted probability merging across independent trunks ([Mavromatis et al. 2024](https://arxiv.org/abs/2404.11531)) | `ADAPT_TO_ARENA_IR` | `qualia-p64-runtime` | **7/10** | Works only when merging outputs at vocabulary/symbolic level; inside QualiaDB keep cross-backbone exchange on 152B SymbolicBusFrames to avoid logit alignment cost. |
| <a id="d21-22"></a>`D21-22` | CoE (Composition-of-Experts) layer-free model routing (SambaNova 2024) | `ADAPT_TO_ARENA_IR` | `anvil-core` | **8/10** | Maps cleanly to Tier S2 standalone 15–300 MiB micro-models swapped via HostResidencySlot without retaining unused LLM trunks. |
| <a id="d21-23"></a>`D21-23` | Exact post-step Stiefel/QR orthogonality (W_i^T W_j = 0) across S1 cartridges (Spec §6.6/14.2) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Eliminates cross-cartridge interference when K = 2..16 O-LoRA specialists run concurrently inside EtalonDeviceArena. |
| <a id="d21-24"></a>`D21-24` | SLOT_FLAG_WARM_RETAINABLE LoD 3 pinning before WarmHostRamMmap eviction (Spec §14.4) | `ADOPT_DIRECT` | `anvil-core` | **9/10** | Retains tiny 15 MiB LoD 3 stubs for frequently revisited specialists so re-activation hits instant sub-ms latency instead of NVMe seek. |
| <a id="d21-25"></a>`D21-25` | Cross-specialist logit temperature calibration (Platt/vector scaling) | `ADOPT_DIRECT` | `synth-p64-forge` | **9/10** | Run inside Gate6DecentralisedRoutingCalibration on held-out calibration sets so overconfident specialists cannot drown out calibrated peers. |
| <a id="d21-26"></a>`D21-26` | Hierarchical coarse-to-fine router (Level-1 Spatial/Ontology → Level-2 *Arrow*/PHATGOOSE) | `ADOPT_DIRECT` | `anvil-core` | **10/10** | Cuts active candidate set from thousands of Q-CDN specialists down to K ≤ 16 HotDeviceVram slots before microsecond warp-level scoring. |
| <a id="d21-27"></a>`D21-27` | Top-k adaptive routing k ∈ {1, 2, 3} gated by entropy margin | `ADAPT_TO_ARENA_IR` | `qualia-p64-runtime` | **8/10** | Invokes only k=1 specialist on unambiguous prompts (saving FLOPs) and blends k=2..3 on cross-disciplinary queries inside static mask bounds. |
| <a id="d21-28"></a>`D21-28` | Copy-on-write shared trunk KV cache across concurrent S1 adapters | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Evaluates or distills K O-LoRA specialists on one shared prompt context while paying trunk FLOPs and prompt KV VRAM only once. |
| <a id="d21-29"></a>`D21-29` | P64M v5 signed routing signature integrity check on mount | `ADOPT_DIRECT` | `qualia-p64-runtime` | **9/10** | Prevents adversarial spoofed routing vectors (router-hijacking attacks) by verifying ML-DSA-65 over the 4–16 KiB P64RoutingSignature block. |
| <a id="d21-30"></a>`D21-30` | Specialist version pinning & atomic swap at sequence boundaries | `ADOPT_DIRECT` | `anvil-core` | **9/10** | Upgrades v1 → v2 cartridges strictly between completed G1/G2 calls so mid-generation token distributions never tear. |
| <a id="d21-31"></a>`D21-31` | Task-arithmetic / TIES / DARE offline adapter merging for cold S1 consolidation | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Compresses many historical guild micro-patches into one clean signed O-LoRA slot when approaching hardware K-caps. |
| <a id="d21-32"></a>`D21-32` | Shapley-value sampling estimate for cooperative multi-specialist attribution | `ADAPT_TO_ARENA_IR` | `qualia-p64-remuneration` | **7/10** | More exact than raw gate mass for disputed high-value tasks, run asynchronously offline on synth-audit rather than per-token hot path. |
| <a id="d21-33"></a>`D21-33` | Graceful fallback to Tier S3 .q42 SlgArena or host trunk on all-slot OOD abstention | `ADOPT_DIRECT` | `qualia-p64-runtime` | **9/10** | Prevents silent wrong-specialist routing when user jumps abruptly into an uncached domain. |
| <a id="d21-34"></a>`D21-34` | LargeHostForbiddenInLiveSim & LargeHostForbiddenInFieldPhase enforcement (Spec §14.2) | `ADOPT_DIRECT` | `anvil-core` | **10/10** | Guarantees 16,667 µs live 10D simulation and mobile field phases run strictly on S2 micro-models (≤ 300 MiB) and S3 .q42 rules. |
| <a id="d21-35"></a>`D21-35` | Memory-budgeted FIELD_PHASE_DEFAULT_UNIFIED_BUDGET_BYTES (6 GiB / 8 GiB max) | `ADOPT_DIRECT` | `anvil-core` | **9/10** | Hard admission controller preventing DMoS resident sets from exceeding mobile/integrated GPU unified RAM ceilings. |
| <a id="d21-36"></a>`D21-36` | Signed negative-domain exclusion filters inside P64RoutingSignature | `ADOPT_DIRECT` | `qualia-p64-runtime` | **8/10** | Lets specialist authors declare explicit out-of-scope namespaces so generalists do not mis-route medical/legal queries. |
| <a id="d21-37"></a>`D21-37` | Async background LoD upgrade cancellation on rapid camera/topic pan | `ADOPT_DIRECT` | `anvil-core` | **8/10** | Aborts in-flight LoD 2→0 DMA reads immediately when velocity cone shifts away, saving PCIe bandwidth for the new destination. |
| <a id="d21-38"></a>`D21-38` | 64 B HostResidencySlot cache-line-aligned descriptor table | `ADOPT_DIRECT` | `anvil-core` | **9/10** | Fits 64 slot descriptors in 4 KiB L1 cache for zero-miss scheduler scans at 60 Hz frame boundaries. |
| <a id="d21-39"></a>`D21-39` | Multi-guild conflict-resolution test pack in synth arena (Gate 6) | `ADOPT_DIRECT` | `synth-p64-forge` | **8/10** | Evaluates pairwise combinations of new cartridges against top resident Commons specialists to detect subtle steering regressions. |
| <a id="d21-40"></a>`D21-40` | Centralized jointly-trained linear MoE router table spanning all community guilds | `ALREADY_SUPERSEDED` | `qualia-p64-runtime` | **2/10** | Forces full retraining whenever one guild publishes or updates a cartridge; superseded by *Arrow*/PHATGOOSE + Q42LEX zero-retrain routing. |
| <a id="d21-41"></a>`D21-41` | Static single-model monolith bundling all domain skills in one 40–400 GB file | `ALREADY_SUPERSEDED` | `etalon-model` | **2/10** | Cannot fit on 8–24 GB H3/H4 devices, blocks independent authorship, and defeats slot-scoped Sanctuary zeroization. |
| <a id="d21-42"></a>`D21-42` | Naive LRU eviction with zero hysteresis on ColdNvmeMmap experts | `ALREADY_SUPERSEDED` | `anvil-core` | **3/10** | Causes severe NVMe ping-pong thrashing on alternating two-domain prompts; superseded by W-TinyLFU + 2,500 ms sticky hysteresis. |
| <a id="d21-43"></a>`D21-43` | Monolithic co-trained 200 GB MoE central-router lock-in | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Eliminates citizen/guild modularity, requires datacenter retraining per domain update, and prevents independent ML-DSA-65 licensing attribution. |
| <a id="d21-44"></a>`D21-44` | Raw hidden-state cross-model coupling between heterogeneous backbones (Qwen↔Gemma) | `REJECT_HINDERANCE` | `qualia-p64-runtime` | **1/10** | Breaks immediately across mismatched hidden dimensions, RoPE bases, and vocabularies; use 152-byte zero-hidden-state SymbolicBusFrames. |
| <a id="d21-45"></a>`D21-45` | Dynamic cuMemAlloc/cuMemFree per specialist load/unload inside CUgraph | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Invalidates captured CUgraphExec handles, fragments VRAM rapidly, and inserts millisecond driver stalls on every domain switch. |
| <a id="d21-46"></a>`D21-46` | Uncalibrated un-normalized router logits from untrusted third-party guilds | `REJECT_HINDERANCE` | `qualia-p64-runtime` | **1/10** | Lets malicious or poorly tuned guilds inflate output norms by 10× to steal top-k routing traffic and qualia-p64-remuneration payouts. |
| <a id="d21-47"></a>`D21-47` | Storing private VaultContainerV2 Sanctuary adapters inside shared Q-CDN caches | `REJECT_HINDERANCE` | `qualia-vault` | **1/10** | Breaks hardware airlock and exposes personal adaptation weights to external nodes; Sanctuary slots remain strictly local. |
| <a id="d21-48"></a>`D21-48` | Loading unverified unsigned community .p64 routing vectors straight into HotDeviceVram | `REJECT_HINDERANCE` | `qualia-p64-runtime` | **1/10** | Enables stealth router hijacking and malicious prompt steering bypassing collect != activate and ML-DSA-65 checks. |
| <a id="d21-49"></a>`D21-49` | Allowing S1 adapters from un-orthogonalized arbitrary ranks to mutate shared trunk | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Causes destructive weight interference across concurrent cartridges and fails qualia-p64-trunks Q16.16 orthogonality admission. |
| <a id="d21-50"></a>`D21-50` | Running DMoS router-gate scoring on CPU with PCIe sync per generated token | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Adds 100–500 µs PCIe round-trips per token; scoring must stay warp-resident in VRAM over P64RoutingSignature. |

---

**Navigation:** [← D20](d20-training-stability-flight-recorder-live-dsl-ux.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [Top-50 Priority Backlog →](../01-top-50-implementation-priority-backlog.md)
