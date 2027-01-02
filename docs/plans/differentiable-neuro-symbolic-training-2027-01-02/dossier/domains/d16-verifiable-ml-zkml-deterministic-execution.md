# Domain 16 (`D16`): Verifiable ML, ZKML & Deterministic Execution (`D16-01` .. `D16-50`)

**Navigation:** [← D15](d15-federated-decentralized-low-bandwidth-collective.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D17 →](d17-privacy-preserving-airlocked-local-personalization.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance.

---

## Domain `D16` Quantitative Triage Scorecard

| Metric | Value |
| :--- | :--- |
| **Evaluated Techniques** | `50` (`D16-01` .. `D16-50`) |
| **`ADOPT_DIRECT`** | **`29`** (`58%`) |
| **`ADAPT_TO_ARENA_IR`** | **`11`** (`22%`) |
| **`ALREADY_SUPERSEDED`** | `2` (`4%`) |
| **`REJECT_HINDERANCE`** | `8` (`16%`) |
| **Actionable (`ADOPT` + `ADAPT`)** | **`40` / `50`** (`80%`) |
| **Mean Architectural Impact Score** | **`7.30 / 10`** (`7` rated `10/10`, `24` rated `≥ 9/10`) |
| **Target Ecosystem Crates** | `qualia-pouw` (36), `etalon-train` (8), `qualia-p64-runtime` (1), `qualia-p64-trunks` (1), `qualia-pouw-guilds` (1), `etalon-forge` (1), `qap-compiler` (1), `qualia-core-db` (1) |

---

## Top 3 Domain 16 Breakthroughs

1. **Freivalds Pre-Filter + Plonky3 M31 Circle STARK + LogUp (D16-01, D16-02, D16-04):** Verifier first runs O(n²) Freivalds check C·r == A·(B·r) over M31 extension field (μs latency, soundness error ≤ 2⁻¹²⁰ with 4 rounds), then verifies non-linear Q16.16 GELU/RMSNorm via LogUp multiplicity sum Σ m_j / (α − t_j) = Σ 1 / (α − f_i) inside CirclePcs (< 3.5 ms verify, ≤ 16 MiB L3 RAM, #![no_std] Rust).
2. **Batch-Invariant Fixed-Tree GPU Kernels + Tier V1/V2/V3 Split (D16-05..D16-08):** Fixed binary-tree reductions make G2 RLVR rollouts independent of batch size B (eliminating off-policy log-prob mismatch), while confining slashing strictly to bit-exact INT8×INT8→INT32 + Q16.16 (Tier V1) and auditing heterogeneous float GPUs via 2% OracleTolerance (cos ≥ 0.9995, Tier V3).
3. **Optimistic log₂(N) Bisection over 64B ForgeAutogradTapeEntry (D16-09):** Because every step's operator schedule is already encoded as a fixed-size 64-byte descriptor inside EtalonDeviceArena, disputants bisect N operators in log₂(N) QUIC rounds and execute a single Circle STARK proof over one 64-byte entry—turning 30B-model disputes into millisecond checks.

## Top 2 Dangerous PyTorch Traps (`REJECT_HINDERANCE`)

1. **Cross-Vendor IEEE-754 Float Bit-Hash Slashing (D16-44):** Hashing raw BF16/FP16 gradient buffers across NVIDIA mma.sync/wgmma, AMD v_wmma, and Apple simdgroup_matrix causes guaranteed 100% false slashing from differing hardware fused-accumulation orders.
2. **Proving Full 30B FP16 Transformer Steps in BN254 SNARKs (D16-45):** Attempting monolithic elliptic-curve SNARK proofs of dense floating-point backprop blows past 16 MiB L3 cache by 6 orders of magnitude, breaks < 3.5 ms verification, and relies on non-PQC curves.

## Global Top-50 Priority Backlog Anchors Originating in D16

- **Rank #18** (`W5`, `D16-01`, `D16-04`, `D16-05`): Tier V1 Bit-Exact INT8->INT32 + Q16.16 Consensus Track + Freivalds M31 Pre-Filter + Plonky3 Circle STARKs → *qualia-pouw*
- **Rank #35** (`W3–W5`, `D02-03`, `D16-08`): Ozaki Split-Scheme CRT INT8 Exact GEMM on 16×16×32 CoopMat + Batch-Invariant Fixed-Tile Split-K Reductions → *etalon-forge, qualia-pouw*
- **Rank #49** (`W5`, `D16-09`, `D16-10`): Optimistic log2(N) Interactive Tape Bisection Fraud Proofs + FRI-Folded ML-DSA-65 Guild Attestation Batches → *qualia-pouw, qualia-pouw-guilds*

*(Full global ranking: [`../01-top-50-implementation-priority-backlog.md`](../01-top-50-implementation-priority-backlog.md)).*

---

## Complete 50-Technique Evaluation Matrix (`D16-01` .. `D16-50`)

| ID | Technique & Primary Source | Verdict | Target Crate | Score | Static-Arena / QualiaDB `0.0.41.8` Adaptation |
| :--- | :--- | :--- | :--- | :---: | :--- |
| <a id="d16-01"></a>`D16-01` | Plonky3 Mersenne31 (p = 2³¹ − 1) Circle STARKs CirclePcs ([Plonky3/plonky3](https://github.com/Plonky3/plonky3); Haböck et al. 2024/278 via [DBLP](https://dblp.org/pid/164/7920)) | `ADOPT_DIRECT` | `qualia-pouw` | **10/10** | Already wired in qualia_pouw::stark_m31; delivers < 3.5 ms spot-check verification within the 16 MiB L3 ceiling using native 31-bit arithmetic. |
| <a id="d16-02"></a>`D16-02` | LogUp multivariate logarithmic-derivative lookup arguments (Haböck 2022 via [ResearchGate](https://www.researchgate.net/publication/371339784_Multivariate_lookups_based_on_logarithmic_derivatives_logUp)) | `ADOPT_DIRECT` | `qualia-pouw` | **10/10** | Verifies non-linear Q16.16 GELU, SiLU, RMSNorm, and Exp tables in M31 AIRs via fractional multiplicity sums with zero expensive bit-decomposition gates. |
| <a id="d16-03"></a>`D16-03` | Lasso indexed sparse lookup arguments ([Setty, Thaler, Wahby 2023](https://people.cs.georgetown.edu/jthaler/Lasso-paper.pdf)) | `ADAPT_TO_ARENA_IR` | `qualia-pouw` | **9/10** | Decompose large 16-bit LUTs into sub-tables whose prover commits only to small integer multiplicities, cutting STARK prover RAM for Q16.16 activations. |
| <a id="d16-04"></a>`D16-04` | Freivalds O(n²) randomized M31 matrix-product check ([Freivalds' algorithm](https://en.wikipedia.org/wiki/Freivalds%27_algorithm)) | `ADOPT_DIRECT` | `qualia-pouw` | **10/10** | Verifies C·r == A·(B·r) over M31 extension field in microseconds before triggering full STARK proving, filtering dishonest claims at O(n²) cost. |
| <a id="d16-05"></a>`D16-05` | Tier V1 bit-exact INT8×INT8→INT32 (16×16×32 CoopMat / dp4a) + degree-3 integer-LUT Q16.16 (Spec §9.3) | `ADOPT_DIRECT` | `qualia-pouw` | **10/10** | Sole consensus/slashing track; guarantees 100% bit-identical outputs across CUDA, Vulkan, Metal, and AVX2/NEON CPUs for slashing-free verification. |
| <a id="d16-06"></a>`D16-06` | Tier V2 same-silicon i64 Q24.40 / shared-exponent BFP16 split-K reductions + SHAKE-256 Philox RNG (Spec §9.3) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Achieves exact bit-level training replay on identical GPU silicon via deterministic binary-tree reduction order and counter-based Philox seeds. |
| <a id="d16-07"></a>`D16-07` | Tier V3 cross-vendor float training audit via Tier V1 holdout lift + 2% OracleTolerance (cos ≥ 0.9995) (Spec §9.3) | `ADOPT_DIRECT` | `qualia-pouw` | **10/10** | Validates heterogeneous BF16/FP8 training contributions without false cross-vendor float slashing while capping audit compute overhead at 2%. |
| <a id="d16-08"></a>`D16-08` | Batch-Invariant fixed-tile GPU reduction trees ([He & Thinking Machines 2025](https://thinkingmachines.ai/blog/defeating-nondeterminism-in-llm-inference/)) | `ADOPT_DIRECT` | `etalon-train` | **10/10** | Eliminates batch-size-dependent floating-point reordering in RMSNorm, GEMM, and FlashAttention so RLVR G2 rollouts match training forward passes exactly. |
| <a id="d16-09"></a>`D16-09` | Optimistic log₂(N) interactive bisection fraud-proof game over 64B ForgeAutogradTapeEntry checkpoints (Spec §4.1) | `ADOPT_DIRECT` | `qualia-pouw` | **9/10** | Uses our 64-byte static tape descriptors as natural Merkle-indexed step boundaries, resolving disputes in O(log₂ N) rounds and verifying only 1 disputed operator. |
| <a id="d16-10"></a>`D16-10` | ML-DSA-65 FRI batch signature folding (Spec §2.2 R-10) | `ADOPT_DIRECT` | `qualia-pouw` | **9/10** | Binds batches of Plonky3 Circle STARK proofs into compact post-quantum-authenticated qualia-pouw settlement receipts without BLS/ECDSA assumptions. |
| <a id="d16-11"></a>`D16-11` | Sumcheck + GKR layered linear-time arithmetic circuit proofs ([Thaler, Proofs, Arguments & ZK](https://people.cs.georgetown.edu/jthaler/ProofsArgsAndZK.pdf)) | `ADAPT_TO_ARENA_IR` | `qualia-pouw` | **9/10** | Avoids committing intermediate layer activations when verifying small QualiaMicroP64 or Stage-B (InstanceState64 -> ActiveCue64) MLP micro-models. |
| <a id="d16-12"></a>`D16-12` | RPO-M31 / XHash-M31 arithmetization-friendly Circle STARK hashes ([RPO-M31 / XHash-M31 2025](https://www.researchgate.net/publication/391482413_RPO-M31_and_XHash-M31_Efficient_Hash_Functions_for_Circle_STARKs)) | `ADAPT_TO_ARENA_IR` | `qualia-pouw` | **8/10** | Accelerates Merkle commitment inside M31 Circle STARKs versus Keccak-f; keep SHA3-256/BLAKE3 exclusively on outer .q42/.p64 container headers. |
| <a id="d16-13"></a>`D16-13` | Commitment-bound P64M v5 weight Merkle openings (Spec §2.2 R-06) | `ADOPT_DIRECT` | `qualia-p64-runtime` | **9/10** | Ties every Tier V1 PoUW evaluation proof to exact 16 KiB .p64 weight page Merkle roots inside the 224-byte ML-DSA-65-signed manifest. |
| <a id="d16-14"></a>`D16-14` | Plonky3 BabyBear / KoalaBear 31-bit field alternative ([Plonky3/plonky3](https://github.com/Plonky3/plonky3)) | `ALREADY_SUPERSEDED` | `qualia-pouw` | **5/10** | Valid SIMD small fields, but qualia-pouw already standardizes on Mersenne31 (2³¹ − 1) Circle STARKs where fast shift-and-add reduction beats Montgomery mul. |
| <a id="d16-15"></a>`D16-15` | Plonky3 STIR / WHIR low-query-complexity PCS ([Plonky3/plonky3](https://github.com/Plonky3/plonky3)) | `ADAPT_TO_ARENA_IR` | `qualia-pouw` | **8/10** | Evaluates fewer Merkle openings than vanilla FRI, shrinking qualia-pouw proof parcel sizes over low-bandwidth QUIC relay links. |
| <a id="d16-16"></a>`D16-16` | Plonky3 multivariate STARK (SuperSpartan-style) AIRs ([Plonky3/plonky3](https://github.com/Plonky3/plonky3)) | `ADAPT_TO_ARENA_IR` | `qualia-pouw` | **8/10** | Enables linear-time prover scaling for wide matrix-multiply AIRs without FFT domain blowup in 16 MiB L3 cache. |
| <a id="d16-17"></a>`D16-17` | Fiat-Shamir domain-separated transcript (DSFS) ([Plonky3/plonky3](https://github.com/Plonky3/plonky3)) | `ADOPT_DIRECT` | `qualia-pouw` | **9/10** | Prevents cross-proof replay or transcript malleability when batching M31QuantizedEvalAir and M31LinearAdapterStepAir checks. |
| <a id="d16-18"></a>`D16-18` | Range-check LogUp tables for INT8 / Q16.16 overflow soundness | `ADOPT_DIRECT` | `qualia-pouw` | **9/10** | Proves every accumulator stays inside signed integer bounds without wrap-around cheating in M31 field arithmetic. |
| <a id="d16-19"></a>`D16-19` | SIMD-packed AVX2 / AVX-512 / NEON M31 prover kernels ([Plonky3/plonky3](https://github.com/Plonky3/plonky3)) | `ADOPT_DIRECT` | `qualia-pouw` | **9/10** | Matches anvil-core H4 (AVX-VNNI/i8mm) CPU PoUW tiers to generate spot-check proofs directly on commodity laptops. |
| <a id="d16-20"></a>`D16-20` | Fixed-order deterministic split-K accumulator workspace (no atomicAdd) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Writes partial tile sums to disjoint [split_id, tile] slots inside EtalonDeviceArena and merges via binary tree for Tier V2 replayability. |
| <a id="d16-21"></a>`D16-21` | BFP16 shared-exponent block floating-point arithmetic | `ADAPT_TO_ARENA_IR` | `etalon-train` | **8/10** | Aligns mantissas to a single 8-bit exponent per 32-element block so inner products accumulate in exact integer lanes across heterogeneous ALUs. |
| <a id="d16-22"></a>`D16-22` | Reproducible integer softmax via degree-3 fixed-point LUT + binary-tree max | `ADOPT_DIRECT` | `qualia-pouw` | **9/10** | Powers Tier V1 quantized attention/holdout checks without IEEE-754 expf/fadd vendor drift. |
| <a id="d16-23"></a>`D16-23` | Deterministic Philox-4x32 counter-based RNG keyed by (epoch, step, tape_idx) | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Eliminates stateful RNG race conditions across multi-CTA G1/G2 graphs and guarantees exact dropout/stochastic-rounding replay. |
| <a id="d16-24"></a>`D16-24` | Verifiable linear-layer forward check via committed random projection sketch | `ADAPT_TO_ARENA_IR` | `qualia-pouw` | **8/10** | Extends Freivalds checks across stacked linear layers using SHAKE-256 challenge vectors derived from the .p64 weight commitment. |
| <a id="d16-25"></a>`D16-25` | Proof-of-Learning (PoL) periodic checkpoint chain audit (Jia et al. 2021) | `ADAPT_TO_ARENA_IR` | `qualia-pouw` | **7/10** | Re-runs sampled short segments between ForgeAutogradTapeEntry checkpoints in Tier V3; fragile alone against spoofing, so pair with Tier V1 lift. |
| <a id="d16-26"></a>`D16-26` | Q16.16 i128-accumulator O-LoRA orthogonality certificate (Spec §6.6/§9.3) | `ADOPT_DIRECT` | `qualia-p64-trunks` | **10/10** | Already implemented in check_lora_adapter_orthogonal_to_basis; exact integer inner products prove W_i^T W_j = 0 with zero rounding ambiguity. |
| <a id="d16-27"></a>`D16-27` | ZKML quantized inference circuit optimizer ([Chen et al. 2024 cited in arXiv:2503.22573](https://arxiv.org/html/2503.22573v1)) | `ADAPT_TO_ARENA_IR` | `qualia-pouw` | **7/10** | Borrows fused quantization-scale/lookup layout concepts for small QualiaMicroP64 AIRs while avoiding BN254/Halo2 elliptic-curve overhead. |
| <a id="d16-28"></a>`D16-28` | Dual-execution spot-check tournament (random 2% batch re-simulation) | `ADOPT_DIRECT` | `qualia-pouw-guilds` | **9/10** | Balances security and throughput: catches lazy or dishonest gradient submissions with high probability while paying only 2% redundant FLOPs. |
| <a id="d16-29"></a>`D16-29` | Tier V1 deterministic quantization-aware calibration table hash | `ADOPT_DIRECT` | `qualia-pouw` | **8/10** | Pins exact per-tensor scale/zero-point vectors inside P64M v5 so all verifiers execute the identical integer graph. |
| <a id="d16-30"></a>`D16-30` | Deterministic radix-sort tie-breaking by original token index in G3 MoE | `ADOPT_DIRECT` | `etalon-train` | **9/10** | Ensures etalon-nquin::GpuRadixSorter emits identical expert-grouped token permutations regardless of warp scheduling order. |
| <a id="d16-31"></a>`D16-31` | Exact i64 cross-entropy NLL audit on holdout .q42 tokens | `ADOPT_DIRECT` | `qualia-pouw` | **8/10** | Computes consensus holdout loss ΔR_V1 strictly in integer fixed-point so leaderboard ranking and slashing never depend on float rounding. |
| <a id="d16-32"></a>`D16-32` | Cross-layer recursive STARK folding for multi-step Tier V1 traces | `ADAPT_TO_ARENA_IR` | `qualia-pouw` | **8/10** | Folds per-layer M31 proofs into one constant-size receipt for qualia-pouw-guilds settlement while keeping peak RAM bounded. |
| <a id="d16-33"></a>`D16-33` | Deterministic WGSL / SPIR-V IEEE-strict Tier V2 flags (no fast-math contraction) | `ADOPT_DIRECT` | `etalon-forge` | **8/10** | Disables fused-multiply-add reordering selectively on deterministic_v1_tree flagged ForgeAutogradTapeEntry nodes without polluting prism. |
| <a id="d16-34"></a>`D16-34` | Commitment-scoped .q42 training batch Merkle inclusion proof | `ADOPT_DIRECT` | `qualia-pouw` | **9/10** | Proves sampled RLVR/SFT micro-batches actually came from the authorized SHA3-256 .q42 volume and carry no FLAG_SANCTUARY bits. |
| <a id="d16-35"></a>`D16-35` | Hardware-assisted deterministic cuGraphExec replay hash logger | `ADOPT_DIRECT` | `etalon-train` | **8/10** | Hashes TrainControlUniforms + arena inputs at graph-launch boundaries to detect silent bit-flips or ECC errors during long runs. |
| <a id="d16-36"></a>`D16-36` | Zero-knowledge witness hiding of private evaluation prompt sets | `ADAPT_TO_ARENA_IR` | `qualia-pouw` | **7/10** | Protects anti-cheat holdout sets from memorization gaming while still proving Tier V1 eval correctness via Circle STARKs. |
| <a id="d16-37"></a>`D16-37` | Probabilistic low-degree proximity testing with tuned blowup factor ρ | `ADOPT_DIRECT` | `qualia-pouw` | **8/10** | Tunes FRI blowup (ρ = 1/2 or 1/4) to hit target soundness bits within the < 3.5 ms verifier latency SLA. |
| <a id="d16-38"></a>`D16-38` | Bit-exact Q16.16 cosine-similarity tolerance checker (OracleTolerance) | `ADOPT_DIRECT` | `qualia-pouw` | **9/10** | Evaluates cos(g_claimed, g_ref) ≥ 0.9995 in integer arithmetic during Tier V3 audits, preventing float threshold gaming. |
| <a id="d16-39"></a>`D16-39` | Slashing-proof dispute transcript archival in .qar (QAR\\0 v1) | `ADOPT_DIRECT` | `qap-compiler` | **8/10** | Preserves signed bisection rounds and offending ForgeAutogradTapeEntry records in bitemporal *Evidence Act* cold storage. |
| <a id="d16-40"></a>`D16-40` | Constant-memory streaming Merkle tree builder for STARK trace rows | `ADOPT_DIRECT` | `qualia-pouw` | **8/10** | Avoids heap allocations inside #![no_std] qualia-pouw provers and respects the 16 MiB L3 PoUW working-set ceiling. |
| <a id="d16-41"></a>`D16-41` | Deterministic dp4a / INT8 dot-product length guard in M31 AIRs ([Plonky3 mersenne-31](https://github.com/Plonky3/plonky3)) | `ADOPT_DIRECT` | `qualia-pouw` | **9/10** | Bounds accumulated dot-product lengths strictly below 2³¹ − 1 to prevent silent M31 wrap-around mismatch against hardware INT32 accumulators. |
| <a id="d16-42"></a>`D16-42` | Exact-rational residual verification for small SlgArena rule proofs | `ALREADY_SUPERSEDED` | `qualia-core-db` | **4/10** | Deterministic SlgOpcode bytecode verification already executes natively in zero-heap 42 MiB SlgArena without STARK arithmetization overhead. |
| <a id="d16-43"></a>`D16-43` | Trusted-hardware-only SGX/TDX attestation as sole PoUW proof | `REJECT_HINDERANCE` | `qualia-pouw` | **1/10** | Centralizes trust in vendor enclave keys vulnerable to side-channels and excludes commodity AMD/Apple/consumer GPUs; use math-backed M31 STARKs instead. |
| <a id="d16-44"></a>`D16-44` | Cross-vendor IEEE-754 BF16/FP16 bitwise hash slashing | `REJECT_HINDERANCE` | `qualia-pouw` | **1/10** | Guaranteed 100% false-positive slashing across CUDA mma.sync/wgmma, Vulkan coopmat, and Metal simdgroup_matrix due to divergent internal reduction trees. |
| <a id="d16-45"></a>`D16-45` | Proving full 30B FP16 transformer training steps inside Groth16 / BN254 SNARKs | `REJECT_HINDERANCE` | `qualia-pouw` | **1/10** | Requires terabytes of RAM, hours-per-step proving, trusted setups, and breaks the 16 MiB L3 / < 3.5 ms verifier SLA; use Tier V1 + Freivalds + Circle STARK spot-checks. |
| <a id="d16-46"></a>`D16-46` | Non-deterministic GPU atomicAdd gradients in consensus/slashing mode | `REJECT_HINDERANCE` | `etalon-train` | **1/10** | Violates even Tier V2 same-silicon replayability because warp arrival order shifts low-order mantissa bits every run. |
| <a id="d16-47"></a>`D16-47` | Post-quantum-unsafe ECDSA/BLS12-381 proof signatures in qualia-pouw | `REJECT_HINDERANCE` | `qualia-pouw` | **1/10** | Violates QualiaDB's PQC migration invariant requiring #![no_std] ML-DSA-65 micro-headers and QECP-87 archival verification. |
| <a id="d16-48"></a>`D16-48` | Python-interpreted proof verifier calling scipy/numpy float checks | `REJECT_HINDERANCE` | `qualia-pouw` | **1/10** | Violates #![no_std] portability, CWE-502 safety, and introduces host-library BLAS nondeterminism into consensus verification. |
| <a id="d16-49"></a>`D16-49` | Unbounded proof-size Groth/R1CS circuits exceeding quinn-proto MTU budgets | `REJECT_HINDERANCE` | `qualia-pouw` | **1/10** | Causes QUIC memory exhaustion DoS attacks on guild verifiers validating untrusted peer submissions. |
| <a id="d16-50"></a>`D16-50` | Skipping Tier V1 range checks on M31 witness columns | `REJECT_HINDERANCE` | `qualia-pouw` | **1/10** | Allows malicious provers to forge negative or overflowed Q16.16 logits that wrap modulo 2³¹ − 1 to pass holdout-lift gates illegitimately. |

---

**Navigation:** [← D15](d15-federated-decentralized-low-bandwidth-collective.md) | [Dossier Hub](../README.md) | [Top-50 Backlog](../01-top-50-implementation-priority-backlog.md) | [Crate Matrix](../02-wave-w1-w5-and-crate-ownership-matrix.md) | [D17 →](d17-privacy-preserving-airlocked-local-personalization.md)
