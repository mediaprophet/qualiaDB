# Volume 06: Federated Collective Learning, 3-Tier Circle-STARK PoUW & Sanctuary (`Sphere::Selfhood`) Privacy Strategy (`D15`, `D16`, `D17`)

**Navigation:** [← Volume 00: Workspace & ABI Ground Truth](00-workspace-crate-and-abi-ground-truth.md) | [Master Specification v2.0](../QualiaDB-Etalon-Prism-Differentiable-Neuro-Symbolic-Training-Specification-v2.md) | [Dossier Hub (`1,050` Ideas)](../dossier/README.md) | [`D15` Federated](../dossier/domains/d15-federated-decentralized-low-bandwidth-collective.md) | [`D16` Verifiable / ZKML](../dossier/domains/d16-verifiable-ml-zkml-deterministic-execution.md) | [`D17` Sanctuary Privacy](../dossier/domains/d17-privacy-preserving-airlocked-local-personalization.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (USD 0 offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance. *(Target commercial transition instruments `PC-PAYDOWN-1.0`, `qlic:P64SpecialistRemunerationPolicy`, and `qlic:HealthCommonsOpenMedicinePolicy` remain in active development at [`mediaprophet/license`](https://github.com/mediaprophet/license) while repositories remain governed by `CC BY-NC-ND 4.0`.)*

---

## Executive Architectural Thesis

Across the 150 techniques evaluated in Domains [`D15`](../dossier/domains/d15-federated-decentralized-low-bandwidth-collective.md) (`43/50` actionable), [`D16`](../dossier/domains/d16-verifiable-ml-zkml-deterministic-execution.md) (`40/50` actionable), and [`D17`](../dossier/domains/d17-privacy-preserving-airlocked-local-personalization.md) (`41/50` actionable) — totaling **`124` actionable techniques (`79` `ADOPT_DIRECT`, `45` `ADAPT_TO_ARENA_IR`)** and **`22` hard-rejected PyTorch anti-patterns (`REJECT_HINDERANCE`)** — mainstream Python/PyTorch distributed and privacy stacks fail structurally on four fronts:

1. **Datacenter Lock-In & WAN Collapse (`D15`):** PyTorch `DistributedDataParallel` / `FSDP` hard-couple to Linux-only `libnccl.so` C-FFI (breaking Windows WDDM `H3`/`H4`, Apple Silicon `H2`, and cross-vendor Vulkan `H6MultiDisplay`) and execute per-step synchronous `AllReduce` or token-level `All-to-All` MoE routing that leaves Tensor Cores `< 5%` utilized over `30–200 ms` consumer WAN links.
2. **Non-Deterministic Float Slashing vs. Intractable SNARKs (`D16`):** Hardware Tensor Cores (`mma.sync`, `wgmma`, `tcgen05`, `v_wmma`, `VK_KHR_cooperative_matrix`, `simdgroup_matrix`) use incompatible internal fused-accumulation trees, causing `100%` false-positive slashing on raw `BF16`/`FP16` bit-hashes (`D16-44`), while monolithic `BN254`/Groth16 float proofs (`D16-45`) exceed our `16 MiB` L3 / `< 3.5 ms` verifier SLA by six orders of magnitude and rely on quantum-vulnerable elliptic curves (`D16-47`).
3. **Opacus `[B, Param]` VRAM Explosion & Post-Processing Inversion Traps (`D17`):** Naive PyTorch Opacus hooks materialize $B$ copies of model gradients (`64 × 300 MiB = 19.2 GiB` OOM on `H3`/`H4` GPUs, `D17-43`), sample vulnerable IEEE-754 floating-point Box-Muller noise (`Mironov 2012` LSB reconstruction leaks, `D17-47`), and lack compile-time guards preventing matrix-orthogonalizing optimizers (`Muon`/`SOAP`) from running *before* per-sample clipping and noise injection.
4. **Un-Zeroized Caching-Allocator Leakage Across Personal Custody (`D17`):** Standard GPU caching allocators recycle VRAM slabs without cryptographic wiping (`D17-44`), allowing subsequent public or multi-tenant kernels to read residual personal embeddings, prompts, and `.q42` `Sphere::Selfhood` features.

Wave `W5` resolves all four failure modes **without touching a single line of `etalon/prism`** (`#![no_std]`, `#![forbid(unsafe_code)]` safe WebGPU boundary) by uniting:
- **NCCL-Free `AnvilCollective` (`D15`):** Single-host `H6MultiDisplay` CUDA IPC (`cuIpcGetMemHandle`) + cross-vendor Vulkan External Memory (`Win32Handle`/`OpaqueFd` + `TimelineSemaphoreSync`) P2P rings/2-trees with `INT8`/`FP8` block-scaled packets, paired with multi-host **Streaming & Staleness-Compensated Async-`DiLoCo` (`H = 50..100`) + `DeMo` chunked `DCT-II` top-$k$ momentum sync (`85×–500×` WAN reduction) + `EF21`/`Q16.16` error feedback + Federated Orthogonal `O-LoRA` (`2–48 MiB`)** over sans-IO `quinn-proto 0.11.19`.
- **3-Tier Verifiable Determinism & Plonky3 `Mersenne31` Circle-STARK PoUW (`D16`):** Confinement of consensus slashing strictly to **Tier V1** bit-exact `INT8×INT8→INT32` (`16×16×32` CoopMat/`dp4a`, length-guarded `< 2^{31}-1`) + `Q16.16` degree-3 LUTs + `< 45 µs` `O(n²)` Freivalds `M31` extension-field pre-screening + `< 3.5 ms` / `<= 16 MiB` L3 Plonky3 `M31` `CirclePcs` STARKs with `LogUp`/`Lasso` tables and `ML-DSA-65` FRI batch folding; **Tier V2** batch-invariant fixed-tree GPU reductions + `Q24.40` split-K + counter-based Philox-4×32 replay; and **Tier V3** cross-vendor float auditing via $\Delta\mathcal{R}_{\text{V1}} > 0$ holdout lift + `2%` `Q16.16` `OracleTolerance` ($\cos \ge 0.9995$) + `O(log_2 N)` bisection over 64-byte `ForgeAutogradTapeEntry` checkpoints archived in `.qar`.
- **Hardware-Airlocked Sanctuary (`Sphere::Selfhood`) Personalization & Exact Integer DP (`D17`):** **Book-Keeping (`6BTM`) Ghost-Clipping DP-SGD + `FFA-LoRA` (Frozen-A)** strictly ordered *prior* to `NorMuon`/`SOAP`/`AdamW` post-processing, **Discrete Gaussian / Skellam** integer noise + 37-bit/CRT **`BfvEngine`** RLWE homomorphic aggregation gated on **`k >= 1,024` `KAnonShardView`** cohorts, fixed-point `u128` `RDP`/`PRV` accountants + `LiRA`/canary gates in `synth-audit`, 4-slot **`VaultContainerV2`** duress lease freeze, **`SanctuaryScrubberGate`** (`FLAG_SANCTUARY = 0x0040`), **`< 1 ms` synchronous `SanctuaryWritableRegion` VRAM zeroization**, **`HDC1`** 8,192-bit Zero-PHI Bio-PoUW, and **`BlindedHumanitarianCredential`** USD 0 offline natural-person access.

```mermaid
flowchart TD
    subgraph P1["Posture P1: Sanctuary (Sphere::Selfhood) Hardware Airlock"]
        VC2["VaultContainerV2 (4-Slot CBOR, Argon2id 64 MiB + AES-256-GCM, Duress Freeze)"]
        PIN["AnvilPinnedRing (mlock / VirtualLock + ZeroizeOnDrop)"]
        BKDPSGD["FFA-LoRA (Frozen-A) + Book-Keeping 6BTM Per-Sample Clip + OS-CSPRNG Philox Noise"]
        POSTOPT["Post-Processing Only: NorMuon (NS5) / SRAM SOAP / AdamW ( Pub-Var Warmup )"]
        SCRUB["< 1 ms Sync Wipe: cuMemsetD8Async(0) / vkCmdFillBuffer(0) on SanctuaryWritableRegion"]
        VC2 --> PIN --> BKDPSGD --> POSTOPT --> SCRUB
    end

    subgraph SECAGG["Consented Open-Medicine Bridge (Fail-Closed Gate)"]
        DISCDP["Discrete Gaussian / Skellam Integer DP (Zero IEEE-754 LSB Leak)"]
        BFV["BfvEngine RLWE Packed Encrypt (HeCiphertextRef 48B)"]
        KANON["KAnonShardView Gate (k_distinct >= 1,024 Cohort + PRV/LiRA/Canary Audit)"]
        DISCDP --> BFV --> KANON
    end

    subgraph FED["Posture P2: AnvilCollective & Regional PoUW Guilds (D15)"]
        IPC["Intra-Host H6: CUDA IPC + Vulkan ExtMem (Win32Handle/OpaqueFd + TimelineSemaphore) INT8/FP8 Ring/2-Tree"]
        DEMO["Multi-Host WAN: H=50..100 Local G1 Steps -> DeMo Chunked DCT-II Top-k + EF21 Q16.16 over quinn-proto"]
        QUORUM["ML-DSA-65 / QECP-87 Envelope -> Spectral Clip -> Tier V1 Lift -> Q24.40 Centered-Clipping + Trimmed Mean"]
        IPC --> DEMO --> QUORUM
    end

    subgraph POUW["3-Tier Verifiable Execution & Plonky3 M31 Circle STARKs (D16)"]
        V1["Tier V1 (Slashing): INT8xINT8->INT32 (< 2^31-1) + Q16.16 LUT + Freivalds M31 (<45 us) + CirclePcs LogUp (<3.5 ms, <=16 MiB L3)"]
        V2["Tier V2 (Same-Silicon): Batch-Invariant Fixed-Tree Reductions (No atomicAdd) + Q24.40 Split-K + Counter Philox"]
        V3["Tier V3 (Cross-Vendor Float): Delta R_V1 > 0 + 2% Q16.16 OracleTolerance (cos >= 0.9995) + O(log2 N) 64B Tape Bisection -> .qar"]
    end

    SCRUB -->|"Zeroed VRAM Barrier"| IPC
    POSTOPT -.->|"Explicit Human Agency Consent + Scrubber Check"| DISCDP
    KANON --> QUORUM
    QUORUM --> V3
    V3 -->|"Dispute Narrowed to 1 Op"| V1
    V2 --> V3
```

---

## 1. Live `0.0.41.8` Cryptographic, PoUW & Vault Inventory vs. Required Wave `W5` Extensions

### 1.1 Codebase Path Reconciliations Discovered via Live Inspection

Inspecting the live workspaces (`qualiaDB`, `etalon`, `anvil`, `synth`) reveals five physical crate ownership boundaries that Wave `W5` packets MUST target directly rather than editing facade re-exports in `qualia-core-db`:

1. **`VaultContainerV2` Physical Owner:** Lives in [`vault_container.rs`](file:///c:/github/qualiaDB/crates/qualia-client-core/src/wellfair/vault_container.rs) (`421` LOC) and [`sanctuary_vault.rs`](file:///c:/github/qualiaDB/crates/qualia-client-core/src/wellfair/sanctuary_vault.rs) (`1,677` LOC) inside `crates/qualia-client-core`, backed by [`sanctuary_crypto.rs`](file:///c:/github/qualiaDB/crates/qualia-crypto/src/sanctuary_crypto.rs) (`426` LOC) and [`sanctuary_audit.rs`](file:///c:/github/qualiaDB/crates/qualia-crypto/src/sanctuary_audit.rs) (`487` LOC) in `crates/qualia-crypto`. By contrast, [`crates/qualia-vault`](file:///c:/github/qualiaDB/crates/qualia-vault/src/lib.rs) (`3,051` LOC across `8` files) is strictly `#![no_std]` + `#![forbid(unsafe_code)]` (hosting `LeU128`, `VaultMasterSeed` `SHAKE-256` 5-branch PQC KDF, `CanonicalCborWriter`/`Reader` `0x0500`/`0x0501`, `M31` RLN nullifiers, and `3,504 B` `HybridChannelVoucher`).
2. **`BfvEngine` & `DifferentialPrivacy` Physical Owner:** Extracted into [`crates/qualia-sci-libs/src/linear_algebra/privacy/`](file:///c:/github/qualiaDB/crates/qualia-sci-libs/src/linear_algebra/privacy/mod.rs) ([`bfv.rs`](file:///c:/github/qualiaDB/crates/qualia-sci-libs/src/linear_algebra/privacy/bfv.rs) `468` LOC, [`differential_privacy.rs`](file:///c:/github/qualiaDB/crates/qualia-sci-libs/src/linear_algebra/privacy/differential_privacy.rs) `464` LOC, [`mod.rs`](file:///c:/github/qualiaDB/crates/qualia-sci-libs/src/linear_algebra/privacy/mod.rs) `252` LOC) and re-exported through `qualia_core_db::specialized_libs::linear_algebra::privacy`.
3. **`QECP-87`, `DualProof` & CNSA 2.0 `minima` Physical Owner:** Extracted into [`crates/qualia-crypto/src/network/`](file:///c:/github/qualiaDB/crates/qualia-crypto/src/network/mod.rs) ([`qecp.rs`](file:///c:/github/qualiaDB/crates/qualia-crypto/src/network/qecp.rs) `428` LOC, [`minima.rs`](file:///c:/github/qualiaDB/crates/qualia-crypto/src/network/minima.rs) `230` LOC, [`dual_sign.rs`](file:///c:/github/qualiaDB/crates/qualia-crypto/src/network/dual_sign.rs) `129` LOC, [`types.rs`](file:///c:/github/qualiaDB/crates/qualia-crypto/src/network/types.rs) `336` LOC) and re-exported under `qualia_core_db::crypto::network`.
4. **`BlindedHumanitarianCredential` Physical Owner:** Defined in [`crates/qualia-license/src/credential.rs`](file:///c:/github/qualiaDB/crates/qualia-license/src/credential.rs) (`245` LOC) and [`crates/qualia-license/src/lib.rs`](file:///c:/github/qualiaDB/crates/qualia-license/src/lib.rs) (`454` LOC), re-aliased as `BlindedExemptCredential` inside [`crates/qualia-p64-remuneration/src/lib.rs`](file:///c:/github/qualiaDB/crates/qualia-p64-remuneration/src/lib.rs).
5. **`SanctuaryScrubberGate` & `SANCTUARY_POSE_BIT31` Physical Owners:** `SanctuaryScrubberGate` lives in [`c:/github/synth/src/providers/mod.rs`](file:///c:/github/synth/src/providers/mod.rs#L168-L210) (`329` LOC) and [`provenance.rs`](file:///c:/github/synth/src/providers/scrubber/provenance.rs); `SANCTUARY_POSE_BIT31` is defined in `etalon-render::studio_story::studio_previs` and validated zero-egress in `etalon-gate-validator` (`SanctuaryZeroEgressReceipt`).

### 1.2 Comprehensive Live Struct, Trait & Constant Inventory (`0.0.41.8`)

| Crate & Live Files (`LOC`) | Live Structs, Traits, Constants & Cryptographic Guarantees (`0.0.41.8`) | Required Wave `W5` Extensions for Differentiable Training & Collective Learning |
| :--- | :--- | :--- |
| **`qualia-pouw`**<br>[`lib.rs`](file:///c:/github/qualiaDB/crates/qualia-pouw/src/lib.rs) (`456`)<br>[`stark_m31.rs`](file:///c:/github/qualiaDB/crates/qualia-pouw/src/stark_m31.rs) (`196`)<br>[`fri.rs`](file:///c:/github/qualiaDB/crates/qualia-pouw/src/fri.rs) (`389`)<br>[`fri_verify.rs`](file:///c:/github/qualiaDB/crates/qualia-pouw/src/fri_verify.rs) (`177`)<br>[`scheduler.rs`](file:///c:/github/qualiaDB/crates/qualia-pouw/src/scheduler.rs) (`175`) | `#![no_std]`, `#![forbid(unsafe_code)]`, Plonky3 `0.8.0` (`stark-p3`).<br>• `M31_PRIME = 0x7FFF_FFFF`, `BLIND_RANK_R = 4`, `GEMM_TILE = 32`, `FREIVALDS_ROUNDS = 5` (`< 2^-155` base-field soundness).<br>• `blinded_m31_gemm_with_nquin_hook` (via `anvil_core::simd::m31::dot_m31`), `unblind_m31_gemm`, `verify_freivalds_m31`, `NQuinLookupHook`.<br>• `StarkSignatureFoldProof` (`208 B`, `#[repr(C, align(8))]`), `FriQueryWitness`, `fold_and_verify_mldsa65_batch` (`MAX_FRI_BATCH = 16`, `FRI_ROUNDS = 4`, `FRI_NUM_QUERIES = 4`).<br>• `stark_m31::{Blake3Hash, M31Val, M31Challenge = BinomialExtensionField<M31Val, 3>, M31CirclePcs, M31StarkConfig, M31StateTransitionAir, STARK_LOG_BLOWUP = 2, STARK_NUM_QUERIES = 16, prove_m31_transition, verify_m31_transition}`.<br>• `aserti3_2d_next_target` (`u128` zero-float cubic), `select_pouw_power_mode` (`THERMAL_TANK_CUTOFF_MC = 62_000`). | 1. **`M31QuantizedEvalAir` & `M31LinearAdapterStepAir`:** `INT8×INT8→INT32` dot-product length guard (`K_acc <= 65,535`, `< 2^{30}-1` signed isomorphism) + `.p64` 16 KiB page Merkle & `.q42` batch Merkle binding (`FLAG_SANCTUARY == 0`).<br>2. **`LogUp` & `Lasso` `Q16.16` Lookup Tables:** 2×8-bit decomposed LUTs for `GELU`, `SiLU`, `RMSNorm`, `Exp`/`Softmax`, and signed overflow range checks.<br>3. **Cubic Extension-Field Freivalds (`freivalds_ext.rs`):** 2–4 rounds over `BinomialExtensionField<M31Val, 3>` (`<= 2^{-186}..2^{-372}` soundness in `< 45 µs`) + DSFS domain-separated challenger.<br>4. **`OracleTolerance` & `TapeBisectionGame`:** Bit-exact `Q16.16` `cos >= 0.9995` (`i128` + `isqrt_u128`) and `O(log_2 N)` bisection verifier over 64B `ForgeAutogradTapeEntry`.<br>5. **Exact Integer DP Samplers (`dp_discrete.rs`):** `#![no_std]` Discrete Gaussian (Karney/CKS) and Skellam samplers over `NoiseSource`. |
| **`qualia-pouw-guilds`**<br>[`lib.rs`](file:///c:/github/qualiaDB/crates/qualia-pouw-guilds/src/lib.rs) (`453`)<br>[`verifiers.rs`](file:///c:/github/qualiaDB/crates/qualia-pouw-guilds/src/verifiers.rs) (`213`)<br>[`lrat.rs`](file:///c:/github/qualiaDB/crates/qualia-pouw-guilds/src/lrat.rs) (`310`)<br>[`tests.rs`](file:///c:/github/qualiaDB/crates/qualia-pouw-guilds/src/tests.rs) (`142`) | `#![no_std]`, `#![forbid(unsafe_code)]`.<br>• `PouwGuildCharter` (`160 B`, `#[repr(C, align(8))]`), `WorkerGuildAllocation` (`96 B`, `MIN_ALLOCATION_DELAY_EPOCHS = 2`), `GuildRegistry<32>`, `FoundingGuildKind` (`0x0000..=0x0005`).<br>• Hard SLAs: `MAX_GUILD_WORKING_SET_BYTES = 16_777_216` (`16 MiB`), `MAX_GUILD_VERIFY_USECS = 3_500` (`3.5 ms`), `MIN_G0_SELF_CLEAN_BPS = 2_500`, `MAX_GUILD_CONSENSUS_CAP_BPS = 3_500`.<br>• `verify_v1_fri_stark`, `verify_v2_m31_freivalds`, `verify_v3_int_sls_trajectory`, `verify_v4_lrat_proof_check`, `normalize_guild_asert_difficulty`, `select_next_guild_job`. | 1. **`VERIFIER_ML_TIER_V1_STEP = 0x0010`:** Extend `ALL_VERIFIER_MASK` (`0x001F`) to admit neural/physics training guild charters under identical `<= 16 MiB` / `<= 3,500 µs` SLAs.<br>2. **`GuildOuterParcelHeader` (`128 B`) + PQC Auth:** Verify `#![no_std]` `ML-DSA-65` per-round outer pseudo-gradient parcels and `QECP-87` epoch-root checkpoints.<br>3. **Byzantine Quorum Aggregator (`quorum_agg.rs`):** `i64` `Q24.40` Centered-Clipping (`ClippedGossip`) + `Q16.16` Coordinate-Wise Trimmed Mean + 8-step Weiszfeld + 2-step spectral-norm cap.<br>4. **Tier V1 Holdout-Lift & `2%` Spot-Check Gate (`holdout_gate.rs`):** Require $\Delta\mathcal{R}_{\text{V1}} > 0$ (`i64` NLL) + `SHAKE-256` `.q42` shard assignment (`shard_assign.rs`). |
| **`qualia-bio-pouw`**<br>[`lib.rs`](file:///c:/github/qualiaDB/crates/qualia-bio-pouw/src/lib.rs) (`397`)<br>[`hdc.rs`](file:///c:/github/qualiaDB/crates/qualia-bio-pouw/src/hdc.rs) (`234`)<br>[`grid_docking.rs`](file:///c:/github/qualiaDB/crates/qualia-bio-pouw/src/grid_docking.rs) (`412`)<br>[`qubo_sls.rs`](file:///c:/github/qualiaDB/crates/qualia-bio-pouw/src/qubo_sls.rs) (`405`) | `#![no_std]`, `#![forbid(unsafe_code)]`.<br>• `HdcSanctuaryCartridgeHeader` (`64 B`, magic `*b"HDC1"`, `HDC_DIM_BITS = 8_192`, `HDC_PROTOTYPE_BYTES = 1,024`, `<= 1 MiB`, `zero_phi_flag == 1`).<br>• `hdc_bind_xor`, `hdc_permute_cyclic`, `hdc_bundle_majority` (order-independent `BLAKE3` tie-breaker), `hdc_classify_nearest` (`Unique` / `AmbiguousTie`), `verify_hdc_cartridge_signed` (`ML-DSA-65`).<br>• `BioPouwJobDescriptor` (`136 B`), `BioDiscoveryWitness` (`176 B`), `AdmittedBioJob` (`qualia_juris::verify_biosecurity_ibc_clearance`). | 1. **Streaming `HDC1` Continual Prototype Accumulator (`hdc_online.rs`):** Fixed `i16` bipolar counter slab (`[i16; 8192]`, `16 KiB`/class) inside `VaultContainerV2` for one-shot zero-backprop personal adaptation & instant class unlearning.<br>2. **Randomized-Response DP `HDC1` Cohort Export (`hdc_dp.rs`):** Calibrated bit-flip probability $p_{\text{flip}} = \frac{1}{1 + e^{\varepsilon / \Delta_H}}$ for consented `k >= 1,024` Open-Medicine phenotyping cohorts (`D17-28`). |
| **`qualia-vault` & `qualia-client-core::wellfair`**<br>[`qualia-vault/src/*`](file:///c:/github/qualiaDB/crates/qualia-vault/src/lib.rs) (`3,051`)<br>[`vault_container.rs`](file:///c:/github/qualiaDB/crates/qualia-client-core/src/wellfair/vault_container.rs) (`421`)<br>[`sanctuary_vault.rs`](file:///c:/github/qualiaDB/crates/qualia-client-core/src/wellfair/sanctuary_vault.rs) (`1,677`) | • `qualia-vault`: `#![no_std]` `LeU128` (`16 B`), `NQuin` (`48 B`), `VaultMasterSeed` (`Zeroize` on `Drop`, 5-branch `SHAKE-256` KDF), `CanonicalCborWriter`/`Reader` (`0x0500`/`0x0501`), `M31` RLN ZK proofs, `HybridChannelVoucher` (`3,504 B`), `compute_70_20_10_split_u128`.<br>• `VaultContainerV2`: CBOR-native constant-shape `CONTAINER_SLOTS = 4` (`Real`, `Decoy`, `Reserved` CSPRNG size-matched), Argon2id (`64 MiB`, `t=3`, `p=1`) + `AES-256-GCM`, dual-lane equal-work KDF in `open_lane` (zero timing tell), `specialist_leases_frozen` toggled by `freeze_specialist_leases_for_duress()`. | 1. **Binary `.p64` / `HDC1` Cartridge Slot Attachment (`vault_cartridge_slot.rs`):** Store `2–48 MiB` `SLOT_FLAG_SANCTUARY` `FFA-LoRA` weights directly in chunked AEAD-authenticated `VaultContainerV2` binary blobs (eliminating hex-encoding overhead on multi-MiB weight tensors while keeping `CONTAINER_SLOTS = 4` size-matched padding).<br>2. **Duress Lease-Freeze GPU Interrupt Hook:** Wire `are_specialist_leases_frozen()` directly to `etalon-train` / `etalon-inference` to trigger `< 1 ms` `SLOT_FLAG_SANCTUARY` VRAM wipe and switch smoothly to decoy read-only cover.<br>3. **`QECP-87` + `X-Wing` Off-Device Backup (`D17-38`):** Seal recovery shards via `PqAuditKeypair` (`ML-KEM-768 + X25519`). |
| **`qualia-crypto` & `qualia-sci-libs::privacy`**<br>[`qecp.rs`](file:///c:/github/qualiaDB/crates/qualia-crypto/src/network/qecp.rs) (`428`)<br>[`minima.rs`](file:///c:/github/qualiaDB/crates/qualia-crypto/src/network/minima.rs) (`230`)<br>[`bfv.rs`](file:///c:/github/qualiaDB/crates/qualia-sci-libs/src/linear_algebra/privacy/bfv.rs) (`468`)<br>[`differential_privacy.rs`](file:///c:/github/qualiaDB/crates/qualia-sci-libs/src/linear_algebra/privacy/differential_privacy.rs) (`464`) | • `QecpPublicKey87` (`2,624 B`), `QecpSecretKey87` (`ZeroizeOnDrop`), `QecpProof87` (`4,697 B` wire), `QecpProof65` (`3,379 B` wire), `QecpProofRef` (`48 B` `NQuin` Sentinel handle).<br>• `enforce_cnsa_2_0_policy` (`single_algorithm_is_enough == false`, `automatic_classical_retry() == false`, `PROFILE_QPR_PQ_1`).<br>• `BfvEngine` (`MAX_BFV_PACKED_SLOTS = 4,096`, `PLAINTEXT_MODULUS_BITS = 20`, `HeCiphertextRef` `48 B` `Pod` handle, `42 MiB` context cap), `HomomorphicKeyManager` (8-slot).<br>• `DifferentialPrivacy` (`OsNoise`, `PrivacyAccountant` `f64` Basic/Advanced/single-$\alpha$ RDP). | 1. **37-Bit / 2-Limb CRT `BfvEngine` Aggregation Profile (`bfv_agg37.rs`):** Live `20`-bit plaintext modulus (`±524,287`) overflows when summing `k >= 1,024` `Q16.16` gradients; add 2-limb CRT `(t_1 = 1,048,583, t_2 = 1,050,625)` ($t_1 t_2 > 2^{40}$) at $N = 4,096$ + M-of-N threshold decryption.<br>2. **`#![no_std]` Fixed-Point `u128` Multi-Order RDP Accountant (`rdp_fixed_u128.rs`):** 32-order Rényi grid in `Q32.96` integer arithmetic with conservative upward rounding, retiring `f64` `1e-12` rounding slack in consensus gates. |
| **`qualia-core-db`, `qualia-qdnf`, `qualia-p64-*`, `qualia-license`, `qualia-thermodynamics`**<br>[`kanon_shard.rs`](file:///c:/github/qualiaDB/crates/qualia-core-db/src/q42/volume/kanon_shard.rs) (`1,059`)<br>[`quic_pulse.rs`](file:///c:/github/qualiaDB/crates/qualia-qdnf/src/quic_pulse.rs) (`443`)<br>[`qualia-p64-remuneration`](file:///c:/github/qualiaDB/crates/qualia-p64-remuneration/src/lib.rs) (`2,461`)<br>[`qualia-thermodynamics`](file:///c:/github/qualiaDB/crates/qualia-thermodynamics/src/lib.rs) (`544`)<br>[`qualia-p64-trunks`](file:///c:/github/qualiaDB/crates/qualia-p64-trunks/src/verify.rs) (`857`) | • `KAnonShardView` (`Q42KSH01`, 64B `mmap`, `KANON_MIN_ANONYMITY_SET = 1024`, `subtle::ConstantTimeEq` binary search, decoy padding).<br>• `FLAG_SANCTUARY = 0x0040` (`q42_volume.rs`, `publication.rs`), `grant_sanctuary_mode` (`anvil_policy.rs`: IOMMU + 16B GPU `deviceUUID` + `tier <= 1` + `HumanAgencyConsent`).<br>• `quinn_proto 0.11.19` sans-IO adapter (`Blake3ResetKey`, `pad_to_mtu(true)`, `allow_spin(false)`).<br>• `BlindedHumanitarianCredential`, `HumanitarianPresentationToken`, `P64InvocationReceipt` (`3,496 B`), 4-class `ContributionPoolWeights` (`10,000 bps`), `CartridgeRecoupmentLedger`, `SpecialistActivationSpan`, `TransactionMicroLedger` (`160 B`), `check_lora_adapter_orthogonal_to_basis` (`Q16.16` `i128`). | 1. **`KAnonCohortDecryptGate`:** Bind `BfvEngine` threshold share release to verified `KAnonShardView` distinct-donor cardinality $k_{\text{distinct}} \ge 1,024$.<br>2. **Training Stream Classes in `quinn-proto`:** Add `DiLoCoOuterShard`, `PouwSpotCheckChallenge`, and `TapeBisectionRound` stream multiplexers atop `Blake3ResetKey` + `CRY-02` PQ session keys.<br>3. **Gate-Mass-Weighted `SpecialistActivationSpan` (`D21-18`) & Training Forge `TransactionMicroLedger` Folding:** Attribute commercial `DMoS` router activation spans and AERMP `65°C` thermal-exergy training joules into guild recoupment pools. |
| **`etalon`, `anvil` & `synth`**<br>[`cuda_exec_owner.rs`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/cuda_exec_owner.rs) (`427`)<br>[`hw_profile.rs`](file:///c:/github/anvil/crates/anvil-core/src/hw_profile.rs) (`260`)<br>[`synth/src/providers/mod.rs`](file:///c:/github/synth/src/providers/mod.rs) (`329`)<br>`synth-audit` (`35,635`) | • `ExternalMemoryKind::{Win32Handle, OpaqueFd}`, `TimelineSemaphoreSync`, `validate_zero_copy_interop_buffer` (forbids PCIe staging readback).<br>• `MAX_POUW_WORKING_SET_BYTES = 16_777_216`, `MAX_VERIFY_MICROSECONDS = 3_500`, `POLICY_SANCTUARY`, `POLICY_DETERMINISTIC_FP`, `dot_m31`.<br>• `SanctuaryScrubberGate::verify_egress_permitted`, `SANCTUARY_POSE_BIT31`, `SanctuaryZeroEgressReceipt`. | 1. **`crates/etalon-train/src/{collective, privacy}`:** NCCL-free CUDA IPC + Vulkan External Memory `AnvilCollective`, `DeMo` DCT-II kernel, Book-Keeping `6BTM` `FFA-LoRA` DP-SGD, `mlock`/`VirtualLock` `AnvilPinnedRing`, `< 1 ms` `SanctuaryWritableRegion` zeroizer, batch-invariant fixed-tree reduction kernels.<br>2. **`synth-audit::privacy_audit`:** Fixed-point FFT `PRV` accountant, shadow-adapter `LiRA` membership-inference gate, canary secret-insertion gate, and Sanctuary airlock conformance suite. |

---

## 2. NCCL-Free `AnvilCollective` & Low-Bandwidth Federated Guild Protocol (`D15`)

### 2.1 Architectural Rejection of Linux-Only `NCCL` & Per-Step WAN `All-to-All` (`D15-45`..`D15-50`)

Linking `libnccl.so` (`D15-48`) or running PyTorch `gloo` RPC (`D15-46`) is architecturally forbidden across `etalon-train`:
- `libnccl.so` does not exist on Windows `H3`/`H4` workstations (`AnvilTdrGuard` WDDM hosts), Apple Silicon `H2` unified memory, or AMD/Intel Vulkan `H6MultiDisplay` clusters.
- Per-step synchronous WAN `AllReduce` (`D15-45`) and token-level WAN `All-to-All` MoE dispatch (`D15-47`) inject `30–200 ms` internet RTT stalls into every layer, collapsing Tensor Core utilization below `5%`, fracturing `G3` persistent-CTA `CUgraphExec` launch geometry, and triggering Windows `2.0 s` WDDM TDR resets (`DXGI_ERROR_DEVICE_REMOVED`).

`etalon-train::collective::AnvilCollective` replaces both with a **two-tier physical hierarchy** (`D15-28`): microsecond P2P shared-memory rings/trees inside a single `H6MultiDisplay` host every inner step, coupled to `85×–500×` compressed, staleness-compensated, PQC-authenticated `DiLoCo + DeMo` outer synchronization across regional `qualia-pouw-guilds` every $H \in [50, 100]$ inner steps.

### 2.2 Tier-A Single-Host `H6MultiDisplay` Collectives (`CUDA IPC` + `Vulkan External Memory`)

On a multi-GPU workstation or server (`AnvilHwProfile::H6MultiDisplay`, $G \in \{2..16\}$ GPUs), `AnvilCollective` maps peer communication slabs directly into invariant virtual addresses during `EtalonDeviceArena` initialization—requiring **zero `libnccl.so` dependency** and **zero per-step pointer re-binding**:

1. **Native CUDA IPC P2P Path (`D15-12`, Homogeneous NVIDIA `H6`):**
   - At arena boot, each local rank $g \in \{0..G-1\}$ queries `cuDeviceCanAccessPeer(&can_access, dev_g, dev_peer)` and enables direct NVLink / PCIe P2P BAR mapping via `cuCtxEnablePeerAccess(ctx_peer, 0)`.
   - Rank $g$ carves a static `comm_ring_slab` (`2 × 64 MiB` double-buffered 256-byte-aligned slice of `EtalonDeviceArena`) and exports `CUipcMemHandle` (`64` bytes via `cuIpcGetMemHandle`) plus `CUipcEventHandle` (`64` bytes via `cuIpcGetEventHandle` with `CU_EVENT_INTERPROCESS | CU_EVENT_DISABLE_TIMING`) across local in-process channels or multi-process shared memory.
   - Because `peer_ptr[peer]` remains a **constant device virtual pointer** for the entire training run, **1-step Ring `ReduceScatter` + `AllGather` (bandwidth-optimal for large 2D slabs, $\frac{2(G-1)}{G}M$ bytes) and 2-Tree / Butterfly `AllReduce` (`D15-15`, latency-optimal $\log_2 G$ hops for small norm/router vectors)** capture directly inside `G1` and `G3` `CUgraphExec` instances!
   - When direct P2P BAR access is disabled by consumer motherboard IOMMU topology (`can_access == 0`), `AnvilCollective` falls back transparently to a `cuMemHostAlloc(..., CU_MEMHOSTALLOC_PORTABLE | CU_MEMHOSTALLOC_DEVICEMAP)` pinned-host staging ring synchronized by atomic `TimelineSemaphoreSync` counters.

2. **Cross-Vendor Vulkan External Memory + Timeline Semaphore Path (`D15-13`, Heterogeneous AMD + NVIDIA + Intel `H6`):**
   - Extends live [`etalon_wgsl_forge::cuda_exec_owner`](file:///c:/github/etalon/crates/etalon-wgsl-forge/src/cuda_exec_owner.rs#L19-L115) (`ExternalMemoryKind::{Win32Handle, OpaqueFd}`, `TimelineSemaphoreSync`, `validate_zero_copy_interop_buffer`):
   - Allocates shared P2P ring buffers via `VkExportMemoryAllocateInfo` (`VK_EXTERNAL_MEMORY_HANDLE_TYPE_OPAQUE_WIN32_BIT` on Windows, `VK_EXTERNAL_MEMORY_HANDLE_TYPE_OPAQUE_FD_BIT` / `DMA_BUF_BIT_EXT` on Linux) and exports monotonic 64-bit timeline semaphores (`VK_SEMAPHORE_TYPE_TIMELINE`).
   - Peer Vulkan queues (and mixed Vulkan↔CUDA adapters via `cuImportExternalMemory` + `cuImportExternalSemaphore`) execute lock-free butterfly/ring reductions synchronized purely on GPU hardware via `vkCmdPipelineBarrier2` + `TimelineSemaphoreSync::advance_vk_signal`—preserving Windows WDDM `< 250 ms` `AnvilTdrGuard` slices with zero host thread stalls.

3. **Block-Scaled `INT8` (`Q8_0`) / `FP8` (`E4M3`) P2P Ring Packets (`D15-17`):**
   - Before traversing PCIe 4.0/5.0 (`32–64 GB/s`), fused prologue kernels quantize `BF16`/`FP32` gradient tiles into 130-byte micro-blocks (`128 × FP8 E4M3` or `INT8` lanes + `1 × f16` absmax block scale, or `MXFP8` `UE8M0` power-of-two shared exponent in Tier V2 deterministic mode).
   - Receiving ranks dequantize-and-accumulate in `FP32` (or `i64` `Q24.40` in Tier V2) inside registers during `ReduceScatter`, cutting intra-host PCIe bus time by **`2.0×`–`3.9×`** while keeping relative gradient norm error `< 4 \times 10^{-3}`.

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.
#![no_std]

/// Fixed 64-byte P2P ring packet header inside `EtalonDeviceArena` `comm_ring_slab`.
/// Zero raw `u128` or `bool`; cache-line aligned across CUDA IPC and Vulkan External Memory.
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct AnvilP2pRingSlotHeader {
    /// Monotonic timeline semaphore / step sequence value (`> 0`). [0..8)
    pub timeline_step_seq: u64,
    /// Arena byte offset of the payload slice inside `comm_ring_slab`. [8..16)
    pub payload_offset: u64,
    /// Payload byte length (multiple of 130B Q8/FP8 block or 256B raw aligned tile). [16..24)
    pub payload_bytes: u64,
    /// Source local GPU rank (`0..15`) and total local ring world size (`1..16`). [24..28)
    pub src_rank: u16,
    pub world_size: u16,
    /// Packet codec: 0 = BF16, 1 = FP8_E4M3_F16SCALE, 2 = INT8_Q8_0, 3 = BFP16_Q24_40_DET. [28..30)
    pub packet_codec: u16,
    /// Reduction topology: 0 = RingReduceScatter, 1 = RingAllGather, 2 = Butterfly2Tree. [30..32)
    pub topology_phase: u16,
    /// Optional cartridge slot index (`0..15` for O-LoRA, `0xFFFF` for trunk). [32..34)
    pub cartridge_slot: u16,
    /// Explicit zeroed padding to exact 64-byte cache line. [34..64)
    pub _pad0: [u8; 30],
}

const _: () = assert!(core::mem::size_of::<AnvilP2pRingSlotHeader>() == 64);
const _: () = assert!(core::mem::align_of::<AnvilP2pRingSlotHeader>() == 64);
```

### 2.3 Multi-Host Regional Guild Protocol Over Sans-IO `quinn-proto >= 0.11.19`

Across WAN-connected regional guilds (`FoundingGuildKind` `0x0000..=0x0005` and chartered community guilds in `qualia-pouw-guilds`), workers communicate exclusively via pure-Rust sans-IO **`quinn-proto 0.11.19`** (extending [`qualia_qdnf::quic_pulse::quic_adapter`](file:///c:/github/qualiaDB/crates/qualia-qdnf/src/quic_pulse.rs#L389-L443) with `CRY-02` `X-Wing` / `ML-KEM-1024 + X25519` session keys, `Blake3ResetKey`, `pad_to_mtu(true)`, and `allow_spin(false)`):

#### 2.3.1 Streaming & Staleness-Compensated Async-`DiLoCo` (`D15-01`, `D15-02`, `D15-04`, `D15-08`, `D15-34`)

1. **Local Inner Loop ($H = 50..100$ `G1` Steps):** Each guild node $g$ snapshots outer anchor weights $\theta^{(t,0)} = \theta_{\text{outer}}^{(t)}$ and runs $H$ zero-break local `G1` `CUgraphExec` steps using local Polar-Express **`NorMuon`** (`D01-01..03`, `D15-08`) or SRAM **`SOAP`** (`D01-05`) with optional fused **FedProx** drift regularization $\mathcal{L}_{\text{local}}(\theta) + \frac{\mu_{\text{prox}}}{2}\|\theta - \theta^{(t,0)}\|_2^2$ (`D15-23`, zero extra arena slabs) on its `SHAKE-256`-assigned `.q42` SuperBlock partition (`D15-36`). At inner step $H$, node $g$ forms the raw outer pseudo-gradient:
   $$\Delta\theta_g^{(t)} = \theta^{(t,0)} - \theta^{(t,H)}$$
2. **Streaming Shard Overlap (`D15-02`, `D15-34`):** Rather than stalling all GPUs at step $H$ for a monolithic burst upload, trainable adapter/trunk parameters are partitioned into $S = 8$ layer-group shards. Shard $s \in \{0..S-1\}$ triggers its outer pseudo-gradient extraction, `DeMo` compression, `ML-DSA-65` signing, and `AnvilPinnedRing` double-buffered `quinn-proto` transmission at local step $h_s = \lfloor (s + 1) H / S \rfloor$, overlapping `100%` of WAN I/O behind the subsequent $H$ inner `G1` compute launches!
3. **`HeLoCo` Staleness-Compensated Block Alignment (`D15-04`, `D15-50`):** Volunteer workstations and preemptible Colab L4 nodes operate asynchronously without global straggler barriers. When parcel $g$ computed from base outer epoch $t_0 = t - \tau_g$ ($\tau_g \in [0, \tau_{\max}]$, $\tau_{\max} = 8$) arrives at current outer epoch $t$, each parameter block $b$ is aligned against the running outer Nesterov momentum $M_{\text{outer},b}^{(t)}$ in fixed-point `Q16.16`:
   $$\alpha_{g,b} = \frac{\langle \Delta\theta_{g,b},\ M_{\text{outer},b}^{(t)} \rangle}{\|\Delta\theta_{g,b}\|_2 \cdot \|M_{\text{outer},b}^{(t)}\|_2 + \epsilon}, \qquad \widetilde{\Delta\theta}_{g,b} = \begin{cases} (1 + \tau_g)^{-1/2}\,\Delta\theta_{g,b} & \text{if } \alpha_{g,b} \ge 0 \\ (1 + \tau_g)^{-1}\!\left(\Delta\theta_{g,b} - \gamma_{\text{damp}}\,\alpha_{g,b}\,\frac{\|\Delta\theta_{g,b}\|_2}{\|M_{\text{outer},b}^{(t)}\|_2 + \epsilon}\,M_{\text{outer},b}^{(t)}\right) & \text{if } \alpha_{g,b} < 0 \end{cases}$$
   with $\gamma_{\text{damp}} = 0.5$, preserving novel orthogonal subspace directions ($\alpha_{g,b} \approx 0$) while damping stale directional reversals ($\alpha_{g,b} < 0$).

#### 2.3.2 `DeMo` Chunked `DCT-II` Top-$k$ Momentum Compression + `EF21` `Q16.16` Error Feedback (`D15-05`, `D15-07`, `D15-31`)

To cut WAN traffic by **`85×`–`500×`** without Python `einops`/`torch.fft` or dynamic heap allocations:

1. **Decoupled Error-Feedback Momentum Buffer (`EtalonDeviceArena` Static Slab):** For each 2D parameter / `O-LoRA` matrix reshaped into $c \times c$ tiles ($c = 64$, padded cleanly at static compile time):
   $$E_g^{(t)} = \beta_{\text{DeMo}}\,E_g^{(t-1)} + \Delta\theta_g^{(t)}, \qquad \beta_{\text{DeMo}} \in [0.90, 0.99]$$
2. **In-SRAM Separable `DCT-II` via Fixed `64×64` Tensor-Core / CoopMat Contraction:** Using the precomputed orthonormal $64 \times 64$ Type-II Discrete Cosine matrix $C_{64}[u, x] = \omega(u)\cos\!\big(\frac{\pi(2x+1)u}{128}\big)$ resident in constant memory (`16 KiB` total!), transforming every $64 \times 64$ tile executes as two back-to-back $64 \times 64$ register/SLM matrix multiplications:
   $$\widehat{E}_g^{(t)} = C_{64}\,E_g^{(t)}\,C_{64}^T$$
3. **Deterministic Top-$k$ Extraction & `EF21` `Q16.16` Residual Feedback:** Within each chunk of $d_{\text{chunk}} = 4,096$ frequency coefficients, warp bitonic select extracts the $k_{\text{top}} \in [8, 32]$ largest-magnitude frequencies (tie-broken deterministically by lowest flat index `idx`), quantizes amplitudes to `Q16.16` (`i32`, or `i16` normalized by chunk `Q16.16` scale $s_{\text{chunk}}$), and subtracts the exact inverse-transformed reconstruction so **zero gradient energy is ever lost**:
   $$Q_g^{(t)} = \mathcal{Q}_{\text{Q16.16}}\!\left(\operatorname{TopK}_{k_{\text{top}}}\!\left(\widehat{E}_g^{(t)}\right)\right), \qquad E_g^{(t)} \leftarrow E_g^{(t)} - C_{64}^T\,Q_g^{(t)}\,C_{64}$$
   At $k_{\text{top}} = 16$ per $4,096$-element tile (`0.39%` density), each tile requires `4 B` chunk scale + $16 \times (2\text{ B index} + 2\text{ B amplitude}) = 68\text{ B}$ instead of `8,192 B` (`BF16`) or `16,384 B` (`FP32`) — an exact **`120.5×`–`241×` wire compression ratio** (`0.0166 B/param`), reaching **`480×`** at $k_{\text{top}} = 8$!

#### 2.3.3 Federated Orthogonal `O-LoRA` Subspace Partitioning & Zero-Trust PQC Envelopes (`D15-16`, `D15-19`, `D15-29`)

1. **Disjoint Regional Stiefel Parcels (`2–48 MiB`, Zero Cross-Guild Interference):**
   - Under `DMoS` Tier S1 (`Spec v2.0 §6.6, §14.2`), regional or disciplinary guilds train dedicated orthogonal `O-LoRA` cartridges $(A_g, B_g)$ assigned disjoint rank slices of a signed `.p64b` `P64BasisSlab`.
   - Because `etalon-train` applies exact post-step `FP32` Stiefel/QR retraction $A_g \leftarrow \operatorname{QR}\!\big(A_g - (A_g B_{\text{basis}}^T) B_{\text{basis}}\big)$ and `qualia-p64-trunks::verify::check_lora_adapter_orthogonal_to_basis` certifies $|\langle a_{g,i}, a_{g',j}\rangle| \le \text{tol}_{\text{Q16.16}}$ in exact `i128` arithmetic, updates from Indigenous mother-tongue guilds (`EpistemeFormalAndMotherTongue`), watershed pyro-botany guilds (`PyroBotanyWatershedClimate`), and clinical cohorts (`OpenMedicineAndBiosphereHealth`) satisfy $W_g^T W_{g'} = 0$ and compose simultaneously with **zero destructive parameter averaging**!
   - When multiple nodes *within* the same guild collaboratively train the *same* `O-LoRA` subspace $(A_g, B_g)$, `FFA-LoRA` freezes the shared orthonormal $A_g$ (eliminating bilinear $\frac{1}{n}\sum B_i \cdot \frac{1}{n}\sum A_i \neq \frac{1}{n}\sum B_i A_i$ subspace mismatch!) or aligns multi-node $(B_i, A_i)$ via **`KnOTS` joint SVD alignment (`D07-17`)** prior to outer Nesterov updates.

2. **`#![no_std]` `ML-DSA-65` & `QECP-87` Signed Outer Parcel Envelope (`D15-19`):**
   - Every QUIC outer parcel carries a 128-byte `#[repr(C, align(8))]` `GuildOuterParcelHeader` authenticated with `#![no_std]` **`ML-DSA-65`** (`3,309 B`, context `b"qualia:pouw-guilds:outer-parcel:v1"`), bound to the worker's 2-epoch pre-committed [`WorkerGuildAllocation`](file:///c:/github/qualiaDB/crates/qualia-pouw-guilds/src/lib.rs#L96-L103).
   - Every finalized epoch-merged `.p64` / `.p64b` guild checkpoint and `.qap` release bundle is dual-signed under CNSA 2.0 **`QECP-87` (`Ed25519 + ML-DSA-87`, `4,697 B` wire proof, `single_algorithm_is_enough == false`)** via [`qualia_crypto::network::qecp::sign_qecp87_deterministic`](file:///c:/github/qualiaDB/crates/qualia-crypto/src/network/qecp.rs#L172-L181).

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.
#![no_std]

use qualia_vault::LeU128;

pub const CTX_GUILD_OUTER_PARCEL: &[u8] = b"qualia:pouw-guilds:outer-parcel:v1";

/// 128-byte `#![no_std]` outer federated pseudo-gradient parcel header (`ML-DSA-65` signed).
#[repr(C, align(8))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct GuildOuterParcelHeader {
    /// BLAKE3 digest of the worker's `ML-DSA-65` verifying key (matches `WorkerGuildAllocation`). [0..32)
    pub worker_commitment_id: [u8; 32],
    /// SHA-256 / BLAKE3 Merkle root of the base `.p64` trunk + `.p64b` basis at inner step 0. [32..64)
    pub base_checkpoint_root: [u8; 32],
    /// BLAKE3 Merkle root of the compressed `DeMo` / `O-LoRA` payload chunks + `Q16.16` scales. [64..96)
    pub payload_merkle_root: [u8; 32],
    /// Current outer epoch and base outer epoch (`staleness = outer_epoch - base_outer_epoch`). [96..112)
    pub outer_epoch: u64,
    pub base_outer_epoch: u64,
    /// Chartered guild ID (`FoundingGuildKind` or registered community guild). [112..114)
    pub guild_id: u16,
    /// Shard index `s` (`0..S-1`) and total shard count `S` for Streaming DiLoCo. [114..116)
    pub shard_index: u8,
    pub total_shards: u8,
    /// Local inner steps executed (`H in 50..=100`) and compression codec (`1 = DeMo_DCT_Q16`, `2 = FFA_OLoRA_Q16`, `3 = Bfv_RLWE_Agg37`). [116..120)
    pub inner_steps_h: u16,
    pub parcel_codec: u8,
    pub flags: u8,
    /// Verified sample count `n_g` on the `SHAKE-256`-assigned `.q42` shard. [120..124)
    pub verified_sample_count: u32,
    /// Claimed Tier V1 quantized holdout NLL lift `Delta R_V1` in exact integer `Q16.16` nats (`> 0`). [124..128)
    pub claimed_tier_v1_lift_q16: i32,
}

const _: () = assert!(core::mem::size_of::<GuildOuterParcelHeader>() == 128);
const _: () = assert!(core::mem::align_of::<GuildOuterParcelHeader>() == 8);
```

#### 2.3.4 Four-Stage Byzantine-Resilient Quorum & Tier V1 Holdout-Lift Gating (`D15-09`, `D15-10`, `D15-26`, `D15-42`, `D15-43`)

Before any incoming guild parcel $\widetilde{\Delta\theta}_g$ touches the Commons outer iterate, `qualia-pouw-guilds` runs a **100% deterministic integer fixed-point pipeline** surviving up to $f < G_{\text{active}} / 2$ Byzantine peers:

1. **Stage 1 — PQC & Pre-Commitment Admission (`D15-19`, `D15-36`):** Reject fail-closed unless `ML-DSA-65` verifies under `CTX_GUILD_OUTER_PARCEL`, `WorkerGuildAllocation` was pre-committed $\ge 2$ epochs prior (`MIN_ALLOCATION_DELAY_EPOCHS = 2`), `staleness <= 8`, and the `.q42` batch inclusion witness matches the worker's `SHAKE-256(epoch_beacon || worker_commitment_id)` assigned SuperBlock range.
2. **Stage 2 — Spectral-Norm Spike Filter & Tier V1 Holdout-Lift Gate (`D15-42`, `D15-43`):**
   - Run 2 fixed-point power-iteration steps $\mathbf{u} \leftarrow \Delta W_g \mathbf{v} / \|\Delta W_g \mathbf{v}\|_2$, $\mathbf{v} \leftarrow \Delta W_g^T \mathbf{u} / \|\Delta W_g^T \mathbf{u}\|_2$ to bound top singular value $\hat{\sigma}_{\max}(\Delta W_g) \le \sigma_{\text{cap}}$ (defeating rank-1 backdoor spike injections).
   - Verify positive quantized holdout lift $\Delta\mathcal{R}_{\text{V1}}(g) > 0$ on the epoch's deterministic Tier V1 `.q42` holdout probe (and pass the `2%` Tier V3 `OracleTolerance` spot-check tournament; §3.4). Parcels with $\Delta\mathcal{R}_{\text{V1}}(g) \le 0$ receive aggregation weight $w_g = 0$.
3. **Stage 3 — Coordinate-Wise Trimmed Mean Anchor + `Q24.40` Centered-Clipping (`D15-10`, `D15-26`, `D15-09`):**
   - Sort incoming decompressed `Q16.16` coordinates across admitted peers $g \in \{1..n\}$ and trim the top and bottom $\lfloor \beta_{\text{trim}} n \rfloor$ values ($\beta_{\text{trim}} = 0.20$) to initialize robust anchor $v^{(0)}$ in exact `i64` `Q24.40` fixed-point.
   - Execute $L_{\text{cc}} = 4$ bounded **Centered-Clipping (`ClippedGossip`)** iterations in `i64` `Q24.40` (using integer `isqrt_u128` for Euclidean chunk norms):
     $$v^{(l+1)} = v^{(l)} + \frac{1}{W_{\Sigma}}\sum_{g=1}^{n} w_g \left(\widetilde{\Delta\theta}_g - v^{(l)}\right)\min\!\left(1,\ \frac{\tau_{\text{cc}}}{\|\widetilde{\Delta\theta}_g - v^{(l)}\|_2}\right), \qquad W_{\Sigma} = \sum_{g=1}^{n} w_g$$
     where $w_g = \min(n_g, n_{\text{cap}}) \cdot \operatorname{reputation\_bps}(g)$. (For small `O-LoRA` vectors, an 8-iteration Weiszfeld geometric median `D15-09` is available as an optional stricter charter profile.)
4. **Stage 4 — Outer Nesterov Momentum Merge (`D15-01`, `D15-25`):**
   $$M_{\text{outer}}^{(t+1)} = \mu_{\text{outer}}\,M_{\text{outer}}^{(t)} + v^{(L_{\text{cc}})}, \qquad \theta_{\text{outer}}^{(t+1)} = \theta_{\text{outer}}^{(t)} - \eta_{\text{outer}}\!\left(\mu_{\text{outer}}\,M_{\text{outer}}^{(t+1)} + v^{(L_{\text{cc}})}\right)$$
   with canonical defaults $\mu_{\text{outer}} = 0.90, \eta_{\text{outer}} = 0.70$.

---

## 3. 3-Tier Verifiable Determinism & Plonky3 `Mersenne31` Circle-STARK PoUW (`D16`)

### 3.1 Why Cross-Vendor Float Hashing & Elliptic-Curve SNARKs Fail

| Verification Tier | Execution Substrate & Precision | Cross-Vendor Bit-Exact? | Cryptographic / Statistical Proof | Consensus Role |
| :--- | :--- | :---: | :--- | :--- |
| **Tier V1** (`qualia-pouw`) | `INT8×INT8→INT32` (`K_acc <= 65,535`) + `Q16.16` degree-3 LUTs + fixed binary-tree reductions | **YES (`100%`)** (CUDA, Vulkan, Metal, AVX-VNNI, NEON, WASM) | `< 45 µs` `M31^3` Freivalds (`<= 2^{-186}`) + `< 3.5 ms` / `<= 16 MiB` L3 Plonky3 `M31` `CirclePcs` STARK + `LogUp`/`Lasso` + `ML-DSA-65` FRI fold | **Sole Track Permitted for Slashing & Holdout Leaderboard (`ΔR_V1`)** *(AI / Compute Vouchers Only; `NaturalPerson.is_slashable() == false`)* |
| **Tier V2** (`etalon-train`) | Batch-invariant fixed-tile binary-tree reductions (no `atomicAdd`) + `i64` `Q24.40` / `BFP16` split-K + `(epoch, step, tape_idx)` Philox-4×32 + IEEE-strict flags | **Same-Silicon Bit-Exact (`100%`)** | `cuGraphExec` replay hash logger + deterministic radix-sort `(expert_id << 20) \| token_idx` | Exact RLVR `G2` == `G1` log-prob parity, reproducible R&D ablations, & single-vendor cluster replay |
| **Tier V3** (`qualia-pouw` + `qualia-pouw-guilds`) | Native `BF16` / `FP8` / `MXFP4` + Kahan `(w_bf16, resid)` across heterogeneous vendor Tensor Cores | No (bounded hardware ULP drift) | Gate A: Tier V1 lift $\Delta\mathcal{R}_{\text{V1}} > 0$; Gate B: `2%` batch re-sim under `Q16.16` `OracleTolerance` ($\cos \ge 0.9995$); Gate C: `O(log_2 N)` 64B `ForgeAutogradTapeEntry` bisection → Tier V1 STARK → `.qar` | High-throughput decentralized float training admission & optimistic fraud-proof resolution (`0%` false slashing) |

### 3.2 Tier V1: Bit-Exact Integer Consensus, Freivalds `M31^3` Pre-Filter & Plonky3 Circle STARKs

#### 3.2.1 Exact Isomorphism Between Hardware `INT8×INT8→INT32` and `Mersenne31` (`D16-05`, `D16-41`)

In `Mersenne31` ($p = 2^{31} - 1 = 2,147,483,647$), canonical field elements occupy $[0, p - 1]$, representing signed integers in $[-\frac{p-1}{2}, +\frac{p-1}{2}] = [-1,073,741,823,\ +1,073,741,823]$ via the bijection:
$$\phi_{M31}(x) = \begin{cases} x & \text{if } 0 \le x \le 1,073,741,823 \\ p + x & \text{if } -1,073,741,823 \le x < 0 \end{cases}$$
For signed `INT8` operands $a_k, b_k \in [-128, +127]$, every product satisfies $a_k b_k \in [-16,256,\ +16,384]$ (since $(-128)(-128) = +16,384$). Summing $K_{\text{acc}}$ products inside a hardware `INT32` accumulator (`16×16×32` Vulkan `VK_KHR_cooperative_matrix`, CUDA `dp4a` / `mma.sync.aligned.m16n8k32.s32.s8.s8.s32`, x86 `VPDPBUSD`/`AVX-VNNI`, ARM `SMMLA`/`i8mm`) yields:
$$\left|\sum_{k=1}^{K_{\text{acc}}} a_k b_k\right| \le 16,384 \cdot K_{\text{acc}}$$
Enforcing the compile-time and AIR **Dot-Product Length Guard (`D16-41`)** $K_{\text{acc}} \le 65,535$ (chunked into fixed binary-tree tiles of $K_{\text{tile}} = 1,024$ for wide hidden dimensions) guarantees:
$$16,384 \times 65,535 = 1,073,725,440 \le 1,073,741,823 = \frac{p - 1}{2} < 2^{30}$$
Consequently, **no hardware `INT32` overflow and no modulo-`M31` wrap-around can ever occur**: hardware `INT32` GEMM outputs across every GPU and CPU vendor map 1-to-1 with `Mersenne31` ring arithmetic with **zero modulo-reduction quotient columns** inside the linear GEMM trace!

#### 3.2.2 Degree-3 Integer-LUT `Q16.16` Activations & `LogUp` / `Lasso` Arithmetization (`D16-02`, `D16-03`, `D16-18`, `D16-22`)

All non-linear Tier V1 operators (`GELU`, `SiLU`, `Exp` for integer `Softmax`, and reciprocal-square-root `RMSNorm`) execute via pinned `P64M` v5 quantization scale tables (`D16-29`) and piecewise degree-3 fixed-point `Q16.16` polynomials backed by `Lasso`-decomposed `LogUp` tables (`D16-02`, `D16-03`):

1. **2-Limb `Lasso` Range & Activation Decomposition:** Any clamped 16-bit `Q16.16` input $x \in [-32768, +32767]$ decomposes into two 8-bit unsigned limbs $x + 32768 = 256 \cdot x_{\text{hi}} + x_{\text{lo}}$ with $x_{\text{hi}}, x_{\text{lo}} \in [0, 255]$, paired with a `256`-knot degree-3 cubic Hermite LUT $(y_0[x_{\text{hi}}], c_1[x_{\text{hi}}], c_2[x_{\text{hi}}], c_3[x_{\text{hi}}])$ evaluated identically in integer arithmetic and degree-3 `M31` AIR constraints (`max_constraint_degree = 3`, matching live [`M31StateTransitionAir`](file:///c:/github/qualiaDB/crates/qualia-pouw/src/stark_m31.rs#L94-L96)!):
   $$y_{\text{Q16}} = \left(y_0 + \frac{c_1 x_{\text{lo}} + \frac{c_2 x_{\text{lo}}^2 + (c_3 x_{\text{lo}}^3 \gg 8)}{256}}{256}\right)$$
   Remainder bytes $r_1, r_2, r_3 \in [0, 255]$ from right-shifts are range-checked in the exact same `[0..255]` `256`-row `LogUp` byte table (`D16-18`, defeating modulo-`M31` overflow forgery `D16-50`!).
2. **`LogUp` Multiplicity Argument Over `M31Challenge = BinomialExtensionField<Mersenne31, 3>`:** Given DSFS Fiat-Shamir challenges $\beta, \gamma \in \mathbb{F}_{p^3}$ drawn from `M31Challenger`, the auxiliary running-sum column $\sigma$ enforces:
   $$\sigma_{i+1} - \sigma_i = \sum_{u=1}^{U} \frac{1}{\gamma - (f_{u,i} + \beta g_{u,i})} - \frac{m_i}{\gamma - (t_{x,i} + \beta t_{y,i})}, \qquad \sigma_N = \sigma_0 = 0$$
   Because $|T| = 256 \ll N$, lookup overhead adds only `2` extension-field columns (`6` base `M31` columns = `24 B/row`) and **zero 31-bit bit-decomposition columns**.

#### 3.2.3 Microsecond `O(n²)` Freivalds `M31^3` Pre-Filter (`D16-04`)

Before launching Plonky3 `CirclePcs` verification on any matrix tile $C = A \cdot B$ ($n \times n$, e.g., $n = 256..1024$), `qualia-pouw` runs an extension-field generalization of live [`verify_freivalds_m31`](file:///c:/github/qualiaDB/crates/qualia-pouw/src/lib.rs#L276-L343):
- Derives $R_{\text{ext}} = 2$ challenge vectors $\mathbf{r}^{(1)}, \mathbf{r}^{(2)} \in (\mathbb{F}_{p^3})^n$ via unbiased `SHAKE-256` rejection sampling bound to `(epoch_seed, charter_digest, p64_merkle_root, q42_batch_root, transcript_root)` (`D16-17`).
- Checks $C \mathbf{r}^{(m)} \stackrel{?}{=} A (B \mathbf{r}^{(m)})$ over $\mathbb{F}_{p^3}$ using 3-lane SIMD `anvil_core::simd::m31::dot_m31` (`AVX2`/`AVX-VNNI`/`NEON`).
- **Soundness & Latency:** Over $\mathbb{F}_{p^3}$ ($|\mathbb{F}_{p^3}| = (2^{31}-1)^3 \approx 2^{93}$), 2 rounds achieve false-accept probability $(2^{31}-1)^{-6} < \mathbf{2^{-186}} \ll 2^{-120}$ (and 5 base-field rounds in live `FREIVALDS_ROUNDS = 5` already achieve $< 2^{-155}$!). For $n = 512$, $3 n^2$ `M31` multiply-accumulates execute in **`~28 µs`** on a single AVX2 core (`~1.5 MB` working set), filtering out `100%` of invalid GEMM claims before STARK verification even starts.

#### 3.2.4 Strict `< 3.5 ms` Latency & `<= 16 MiB` L3 Working-Set Proof (`qualia-pouw` + `anvil-core`)

Both [`anvil_core::hw_profile`](file:///c:/github/anvil/crates/anvil-core/src/hw_profile.rs#L1-L15) (`MAX_POUW_WORKING_SET_BYTES = 16_777_216`, `MAX_VERIFY_MICROSECONDS = 3_500`) and [`qualia_pouw_guilds`](file:///c:/github/qualiaDB/crates/qualia-pouw-guilds/src/lib.rs#L35-L36) (`MAX_GUILD_WORKING_SET_BYTES = 16_777_216`, `MAX_GUILD_VERIFY_USECS = 3_500`) enforce hard compile-time and charter-admission ceilings. Spot-checked `M31QuantizedEvalAir` / `M31LinearAdapterStepAir` proofs satisfy both ceilings with wide safety margin:

| Resource / Phase | Exact Sizing Formula (`N = 2^{13} = 8,192` rows, `W = 28` `M31` cols, `log_blowup = 2` [`4×` LDE = `32,768`]) | Peak Memory / Latency | Hard SLA Ceiling | Margin |
| :--- | :--- | ---: | ---: | :---: |
| **Prover Main + `LogUp` LDE Matrix** | $32,768 \text{ rows} \times (22 \text{ main} + 6 \text{ ext}) \times 4\text{ B}$ (streaming row-chunked `D16-40`) | `3.67 MiB` | `16.00 MiB` L3 | `4.36×` |
| **Prover Quotient + `BLAKE3` MMCS Tree** | $32,768 \times 3 \text{ deg} \times 12\text{ B} + (2 \times 32,768 - 1) \times 32\text{ B}$ Merkle nodes | `3.13 MiB` | `16.00 MiB` L3 | — |
| **Total Prover L3 Working Set** | Main/LogUp LDE + Quotient + MMCS + `256 KiB` scratch (`#![no_std]` fixed slab) | **`7.05 MiB`** | **`<= 16.00 MiB`** | **`2.27×` headroom** |
| **Verifier Proof Parcel Size (QUIC)** | `16` queries × `15`-level `BLAKE3` sibling paths (deduped top 4 layers) + openings + `208 B` `StarkSignatureFoldProof` | `~18.4 KiB` | `64 KiB` QUIC datagram window | `3.47×` |
| **Verifier Single-Core Execution Time** | `~220` `BLAKE3` compressions (`~85 µs` AVX2) + `16` `CirclePcs` `M31^3` FRI folds (`~310 µs`) + AIR quotient eval (`~95 µs`) + `Freivalds` (`~28 µs`) + `ML-DSA-65` fold check (`~420 µs`) | **`~0.94 ms`** (`938 µs`) | **`< 3.50 ms`** (`3,500 µs`) | **`3.73×` faster** |

### 3.3 Tier V2: Same-Silicon Bit-Exact Replay & Batch-Invariant Fixed-Tree GPU Reductions (`D16-06`, `D16-08`, `D16-20`..`D16-23`, `D16-30`, `D16-33`)

Even on a **single identical GPU**, standard PyTorch / cuBLAS / FlashAttention kernels produce different floating-point outputs when batch size $B$ changes (e.g., `G2` rollout decode at $B \cdot G = 64$ vs. `G1` packed training forward at $T_{\text{bucket}} = 4,096$) because split-K workspace factors and `atomicAdd` warp arrival orders change with grid occupancy ([He & Thinking Machines 2025, `D16-08`](../dossier/domains/d16-verifiable-ml-zkml-deterministic-execution.md#d16-08)). In online RLVR (`Dr.GRPO` / `DAPO`), this causes $\log \pi_{\text{rollout}}(a_t|s_t) \neq \log \pi_{\text{train}}(a_t|s_t)$ even at step 0 ($\theta_{\text{old}} \equiv \theta$), destabilizing importance ratios!

`etalon-train` guarantees `100%` same-silicon bit-exactness across `G1`, `G2`, and `G3` whenever `OP_FLAG_DETERMINISTIC_V1_TREE` (`1 << 5` on `ForgeAutogradTapeEntry::op_flags`) is set:

1. **Batch-Invariant Fixed-Tile Reduction Trees (`D16-08`, `D16-20`, Zero `atomicAdd` `D16-46`):**
   - **RMSNorm & Online Softmax:** Each token row $t$ always reduces across hidden dimension $D$ using a fixed tile width $D_{\text{tile}} = 128$ and a fixed radix-2 intra-warp shuffle (`__shfl_xor_sync` offset `16 → 8 → 4 → 2 → 1`) followed by a fixed power-of-two shared-memory binary tree—completely invariant to total batch size $B$ or packed `cu_seqlens` bucket size!
   - **GEMM & FlashAttention Backward (`dQ`, `dW`):** Dynamic occupancy-dependent split-K is forbidden in Tier V2. Split-K partial tiles write into disjoint static `EtalonDeviceArena` slots `split_accum[split_k, tile_m, tile_n]` (`K_SPLIT_FIXED = 4` or `1`) and reduce via a deterministic binary tree kernel.
2. **Block-Fixed-Point `i64` `Q24.40` / Shared-Exponent `BFP16` Accumulators (`D16-06`, `D16-21`):**
   - For multi-CTA parameter gradient reductions, each 32-element micro-block extracts its shared 8-bit max exponent $e_{\max} = \max_j \lfloor\log_2 |x_j|\rfloor$, aligns mantissas into exact signed 64-bit integers (`Q24.40`), sums associatively across CTAs/ranks (`(a + b) + c == a + (b + c)`!), and normalizes once at writeback.
3. **Stateless Counter-Based `Philox-4×32-10` RNG (`D16-23`), Stable MoE Radix Tie-Breaking (`D16-30`) & IEEE-Strict Backend Flags (`D16-33`):**
   - Every stochastic rounding (`D02-27`), dropout, and MCMC-3DGS relocation draw computes `Philox4x32_10(key = trunc64(SHAKE256("etalon-train/tier-v2-rng/v1" || epoch_seed)), ctr = [epoch_u32, step_u32, tape_idx_u32, global_elem_u32])`—zero mutable RNG state in VRAM!
   - `etalon-nquin::GpuRadixSorter` packs MoE routing keys as `u32_sort_key = ((expert_id as u32) << 20) | (orig_token_idx & 0x000F_FFFF)`, making expert token grouping invariant to warp scheduling.
   - `etalon-forge` lowers `OP_FLAG_DETERMINISTIC_V1_TREE` kernels with PTX explicit `.rn.f32` (disabling opportunistic FMA contraction across reduction boundaries) and SPIR-V `OpDecorate ... NoContraction` **inside `etalon-forge` native emitters** (`prism` remains `0`-line-diff untouched).

### 3.4 Tier V3: Cross-Vendor Float Audit (`OracleTolerance`) & `O(log₂ N)` `ForgeAutogradTapeEntry` Dispute Game (`D16-07`, `D16-09`, `D16-28`, `D16-38`, `D16-39`)

To let an Apple M4 Max (`H2` Metal `simdgroup_matrix`), an AMD Radeon RX 7900 XTX (`H3` Vulkan CoopMat), an NVIDIA RTX 5070 (`H3` WDDM CUDA), and a Colab H100 (`H5` `wgmma` FP8) train together at peak native float throughput with **zero false slashing**:

1. **Gate A — Deterministic Tier V1 Quantized Holdout Lift (`D16-07`, `D16-31`):**
   - After receiving a float outer delta $\Delta\theta_g$, verifiers quantize the candidate updated adapter $\theta^{(0)} - \Delta\theta_g$ using the deterministic `P64M` v5 quantization rule (`D16-29`) and evaluate exact `i64` cross-entropy NLL on the epoch's Tier V1 `.q42` holdout shard (with private witness-hidden anti-cheat prompts `D16-36`), requiring positive lift $\Delta\mathcal{R}_{\text{V1}} > 0$.
2. **Gate B — `2%` Random Micro-Batch Dual-Execution & Bit-Exact `Q16.16` `OracleTolerance` (`D16-28`, `D16-38`):**
   - Epoch beacon `SHAKE-256` selects `2%` of the worker's committed micro-batches (paying only `2%` redundant guild verification FLOPs). An auditor re-simulates those micro-batches in reference `FP32` / `Q24.40`, converts both `g_claimed` and `g_ref` deterministically to `Q16.16` (`i32`), and evaluates **integer cosine similarity + relative $\ell_2$ norm bounds** with **zero floating-point threshold ambiguity**:
   $$\langle g_{\text{claimed}}, g_{\text{ref}} \rangle \ge 0 \quad \wedge \quad \langle g_{\text{claimed}}, g_{\text{ref}} \rangle^2 \cdot 10^8 \ge 99,900,025 \cdot \|g_{\text{claimed}}\|_2^2 \cdot \|g_{\text{ref}}\|_2^2$$
   *(Notice the exact `u128`/`U256` cross-multiplied inequality: $0.9995^2 = 0.99900025 = \frac{99,900,025}{100,000,000}$, verifying $\cos(g_{\text{claimed}}, g_{\text{ref}}) \ge 0.9995$ with **zero square-root rounding error** and **zero float instructions**! Paired with bounded relative norm $|\|g_{\text{claimed}}\|_2 - \|g_{\text{ref}}\|_2| \le 0.015 \|g_{\text{ref}}\|_2$.)*

3. **Gate C — Optimistic `O(log₂ N)` Interactive Bisection Over 64-Byte `ForgeAutogradTapeEntry` (`D16-09`, `D16-39`):**
   - If a submission fails Gate B and the submitter contests rejection, every step's schedule is already a static array of $N$ 64-byte [`ForgeAutogradTapeEntry`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/QualiaDB-Etalon-Prism-Differentiable-Neuro-Symbolic-Training-Specification-v2.md#L129-L154) descriptors ($N \le 4,096 \implies \lceil\log_2 N\rceil \le 12$ rounds).

```mermaid
sequenceDiagram
    participant P as Prover Node (Contested Parcel)
    participant C as Challenger / Guild Verifier
    participant S as qualia-pouw Tier V1 M31 STARK Judge
    participant Q as .qar (QAR\0 v1 Bitemporal Archive)

    P->>C: Commit Step Tape Root M_0..N (N <= 4096 x 64B ForgeAutogradTapeEntry + State Digests S_0..S_N)
    loop k = 1 .. ceil(log2 N) (<= 12 sans-IO quinn-proto rounds)
        C->>P: Query midpoint state digest S_mid (mid = floor((lo + hi)/2))
        P->>C: Signed ML-DSA-65 opening (S_mid, MerklePath_mid)
        Note over C: Re-evaluates [lo..mid]; sets hi = mid if S_mid diverges, else lo = mid
    end
    C->>S: Submit single disputed 64B ForgeAutogradTapeEntry Op_lo + (S_lo, S_{lo+1})
    P->>S: Submit Tier V1 quantized shadow witness + Plonky3 M31 CirclePcs Proof (< 18.4 KiB)
    S-->>C: Deterministic Verdict in < 3.5 ms (<= 16 MiB L3): Valid vs. AI Voucher Slash
    C->>Q: Seal QECP-87 signed BisectionTranscript + ForgeAutogradTapeEntry into .qar (Evidence Act ss 48, 69, 146, 147)
```

---
## 4. Sanctuary (`Sphere::Selfhood`) Hardware Airlock, Local DP-SGD & Secure Aggregation (`D17`)

### 4.1 Critical Mathematical Ordering Analysis: Book-Keeping (`6BTM`) DP-SGD + `FFA-LoRA` vs. Optimizer Post-Processing (`NorMuon` / `SOAP` / `AdamW`)

> [!CAUTION]
> **Non-Negotiable Privacy Ordering Invariant (`etalon-forge` Phase-A/C Compile-Time Gate):**  
> Per-sample (or `NaturalPerson` user/group-level) gradient clipping **AND** on-device OS-CSPRNG noise addition **MUST execute strictly BEFORE** any momentum accumulation ($M_t$), matrix orthogonalization (5-step Newton-Schulz / Polar Express in `Muon` / `NorMuon`), second-moment variance update ($V_t$ in `AdamW` / `SOAP`), or eigenbasis preconditioning ($Q_L^T G Q_R$). Reversing any single step invalidates $(\varepsilon, \delta)$-Differential Privacy catastrophically.

#### 4.1.1 Why `FFA-LoRA` (Frozen-A, `D17-03`) + Book-Keeping (`6BTM`, `D17-02`) Eliminates `[B, Param]` VRAM Bloat

1. **`FFA-LoRA` Halves DP Noise Variance & Preserves `O-LoRA` Stiefel Orthogonality ([Sun et al., ICLR 2024](../dossier/domains/d17-privacy-preserving-airlocked-local-personalization.md#d17-03)):**
   - Standard LoRA parameterizes $\Delta W = B A$ ($A \in \mathbb{R}^{r \times d_{\text{in}}}, B \in \mathbb{R}^{d_{\text{out}} \times r}$). Under standard DP-SGD on both factors, one step yields:
     $$(B - \eta \tilde{G}_B)(A - \eta \tilde{G}_A) = BA - \eta(B\tilde{G}_A + \tilde{G}_B A) + \eta^2 \tilde{G}_B \tilde{G}_A$$
     Because $\tilde{G}_A = \bar{G}_A + Z_A$ and $\tilde{G}_B = \bar{G}_B + Z_B$ carry independent isotropic noise of scale $\sigma C$, the effective parameter dimension doubles to $r(d_{\text{in}} + d_{\text{out}})$, the quadratic cross-term $\eta^2 Z_B Z_A$ injects non-vanishing variance $O(\eta^2 r \sigma^2 C^2)$ at small $\varepsilon$, and $Z_A$ destroys `O-LoRA` row orthogonality ($A_k B_{\text{basis}}^T \neq 0$, forcing post-step projection or leaking private subspace rotations into $A_k$).
   - **`FFA-LoRA` Solution:** Initialize $A_k$ once on **Permissive Commons** `.q42` data via orthogonal `PiSSA`/QR (`D07-03`, `D17-21`) orthogonal to `.p64b` `P64BasisSlab`, **freeze $A_k$ permanently during `Posture P1` (`requires_grad = false`)**, and optimize **only $B_k$**! Noise dimension drops by $2\times$, quadratic $Z_B Z_A$ cross-noise vanishes identically, and $W_k^T W_j = A_k^T B_k^T B_j A_j = 0$ holds at machine precision without ever projecting noisy $A_k$.

2. **Book-Keeping (`6BTM`, [Bu et al. 2022](../dossier/domains/d17-privacy-preserving-airlocked-local-personalization.md#d17-02)) Single-Backward Exact Per-Sample Norms (`0` `[B, Param]` Buffers):**
   - Partition each packed `G1` batch into $M_{\text{priv}}$ disjoint `NaturalPerson` user-session groups $\{\mathcal{S}_1, \dots, \mathcal{S}_{M_{\text{priv}}}\}$ (**Group/User-Level DP `D17-22`**, enforced via `doc_id` boundaries and cross-sample-free `RMSNorm` — **`BatchNorm` is banned fail-closed `D17-18`**).
   - For frozen $A_\ell \in \mathbb{R}^{r \times d_{\text{in}}}$ at layer $\ell$, let $\tilde{X}_{i,\ell} = X_{i,\ell} A_\ell^T \in \mathbb{R}^{T_i \times r}$ (`r <= 64`) be the compact low-rank forward projection and $dY_{i,\ell} = \nabla_{Y_{i,\ell}}\mathcal{L} \in \mathbb{R}^{T_i \times d_{\text{out}}}$ be the upstream output cotangent from the **single** backward pass.
   - Sample $i$'s exact parameter gradient for $B_\ell$ is $G_{i,\ell} = dY_{i,\ell}^T \tilde{X}_{i,\ell} \in \mathbb{R}^{d_{\text{out}} \times r}$. Instead of materializing $[M_{\text{priv}}, d_{\text{out}}, r]$ across all layers (`Opacus` `D17-43`), **Book-Keeping** computes the exact squared Frobenius norm in SRAM registers via the $r \times r$ Gram contraction ($r \le 64 \implies 64 \times 64 \times 4\text{ B} = 16\text{ KiB}$ SLM!):
     $$\|G_{i,\ell}\|_F^2 = \operatorname{tr}\!\Big(\big(\tilde{X}_{i,\ell}^T \tilde{X}_{i,\ell}\big)\big(dY_{i,\ell}^T dY_{i,\ell}\big)\Big) = \sum_{p=1}^{r}\sum_{q=1}^{r} \left(\sum_{t \in \mathcal{S}_i} \tilde{X}_{t,p}\tilde{X}_{t,q}\right)\!\left(\sum_{t \in \mathcal{S}_i} dY_{t,\cdot} \text{ dot via } H_{i,\ell} = dY_{i,\ell}^T \tilde{X}_{i,\ell} \text{ tile-streamed}\right)$$
     Even better: because $r \le 64$ in `FFA-LoRA`, for dense linear layers ($r = d_{\text{in}}$) Book-Keeping uses the $T_i \times T_i$ token-Gram identity $\|dY_i^T X_i\|_F^2 = \langle X_i X_i^T,\ dY_i dY_i^T \rangle_F$, whereas for `FFA-LoRA` ($r \le 64 \ll T_i$), streaming $G_{i,\ell}$ tile-by-tile in CTA registers or contracting $T_i \times r$ costs negligible SRAM and **never runs a second backward pass (`6BTM` total FLOPs vs. `8BTM` two-pass Ghost-Clipping)**!
   - Accumulating global norm $\|g_i\|_2 = \sqrt{\sum_{\ell=1}^{L} \|G_{i,\ell}\|_F^2}$ into `[M_priv]` `f32` scalars (`<= 1 KiB` VRAM!) yields exact clipping factors:
     $$c_i = \min\!\left(1,\ \frac{C}{\|g_i\|_2 + 10^{-12}}\right), \qquad \bar{G}_\ell = \sum_{i=1}^{M_{\text{priv}}} c_i\,dY_{i,\ell}^T \tilde{X}_{i,\ell} = dY_\ell^T \operatorname{diag}(c_{\text{doc}[t]})\,\tilde{X}_\ell$$
     computed as **one single fused Tensor-Core / CoopMat GEMM** with token-wise scale `c_doc[t]`!

#### 4.1.2 Theorem & Proof: Mandatory DP-Before-Optimizer Ordering

**Theorem 4.1 (Subspace Optimizer Post-Processing Invariance):** *Let $\mathcal{M}_t(\mathcal{D}) = \sum_{i \in \mathcal{B}_t} \operatorname{clip}_C(G_{t,i}) + Z_t$ where $\| \operatorname{clip}_C(G_{t,i}) \|_2 \le C$ globally across all trainable tensors and $Z_t \sim \mathcal{N}(0, \sigma^2 C^2 I)$ (or $\mathcal{N}_{\mathbb{Z}}(0, \sigma_{\mathbb{Z}}^2 I)$) is drawn from an independent on-device CSPRNG unknown to any adversary. Then any sequence of state transitions:*
$$(W_t, M_t, V_t, L_t, R_t) = \Psi_t\!\left(W_{t-1}, M_{t-1}, V_{t-1}, L_{t-1}, R_{t-1},\ \mathcal{M}_t(\mathcal{D}),\ \mathcal{S}_{\text{pub}}\right)$$
*where $\mathcal{S}_{\text{pub}}$ depends exclusively on `FLAG_PERMISSIVE_COMMONS` public corpora (e.g., frozen public preconditioner warmup `D17-30`), satisfies the exact same $(\varepsilon, \delta)$-DP / $(\alpha, \rho)$-RDP bound as releasing the raw privatized gradient stream $(\mathcal{M}_1(\mathcal{D}), \dots, \mathcal{M}_T(\mathcal{D}))$ — with **zero** extra privacy expenditure ($\Delta\varepsilon_{\text{opt}} = 0$) for `NorMuon` Newton-Schulz orthogonalization, `SOAP` Kronecker eigenbasis updates, `AdamW` adaptive scaling, or iterate EMA (`D17-41`).*

**Proof & Catastrophic Failure Modes of Reversed Ordering:**
1. **Sufficiency (Forward Proof):** Under add/remove `NaturalPerson` session adjacency $\mathcal{D} \simeq \mathcal{D}'$ ($\mathcal{D}' = \mathcal{D} \cup \{i^*\}$), because `RMSNorm`, attention `cu_seqlens` masking, and `doc_id` `GatedDeltaNet` state resets prevent any cross-session forward/backward coupling, $G_{t,i}(\mathcal{D}) \equiv G_{t,i}(\mathcal{D}')$ for all $i \neq i^*$. Therefore:
   $$\left\|\sum_{i \in \mathcal{B}_t(\mathcal{D}')} \operatorname{clip}_C(G_{t,i}) - \sum_{i \in \mathcal{B}_t(\mathcal{D})} \operatorname{clip}_C(G_{t,i})\right\|_2 = \left\|\operatorname{clip}_C(G_{t,i^*})\right\|_2 \le C$$
   Adding $Z_t$ yields Rényi divergence $D_\alpha(\mathcal{M}_t(\mathcal{D}') \,\|\, \mathcal{M}_t(\mathcal{D})) \le \frac{\alpha C^2}{2 (\sigma C)^2} = \frac{\alpha}{2\sigma^2}$ (amplified by Poisson subsampling rate $q = B / |\mathcal{D}|$). Since $\Psi_t$ reads $\mathcal{D}$ **only** through $\mathcal{M}_t(\mathcal{D})$, the Data-Processing Inequality for Rényi divergence ($D_\alpha(\Psi(P) \,\|\, \Psi(Q)) \le D_\alpha(P \,\|\, Q)$, [Mironov 2017](../dossier/domains/d17-privacy-preserving-airlocked-local-personalization.md#d17-20); Dwork & Roth 2014 Prop. 2.1) guarantees $D_\alpha(\text{Transcript}_T(\mathcal{D}') \,\|\, \text{Transcript}_T(\mathcal{D})) \le \sum_{t=1}^T D_\alpha(\mathcal{M}_t(\mathcal{D}') \,\|\, \mathcal{M}_t(\mathcal{D}))$. $\blacksquare$

2. **Why `Muon` / `NorMuon` Orthogonalization BEFORE Clip+Noise Fails Catastrophically:**
   - Suppose an implementation applies 5-step Newton-Schulz $\operatorname{NS}_5(X) \approx U V^T$ ($X = U \Sigma V^T$) to the unnoised momentum $M_t = \beta M_{t-1} + \sum_i c_i G_{t,i}$ and adds noise *after* $\operatorname{NS}_5(M_t)$:
     - **Sensitivity Blowup ($C \to 2\sqrt{r}$):** Let $\sum_{i \neq i^*} c_i G_{t,i} = \varepsilon_0 I_r$ ($\varepsilon_0 \to 0^+$) and let sample $i^*$'s clipped gradient be $c_{i^*} G_{t,i^*} = -2\varepsilon_0 I_r$ (even when $C \ll 1$!). Then $\operatorname{NS}_5(\varepsilon_0 I_r) = +I_r$ while $\operatorname{NS}_5(-\varepsilon_0 I_r) = -I_r$, so $\|\operatorname{NS}_5(S(\mathcal{D}')) - \operatorname{NS}_5(S(\mathcal{D}))\|_F = \|2 I_r\|_F = \mathbf{2\sqrt{r}}$, **independent of clipping threshold $C$**! Noise calibrated to $C$ under-noises by factor $2\sqrt{r}/C$ (an immediate $10^2\times$–$10^4\times$ privacy breach).
     - **Unprivatized State Contagion:** Because $M_t$ remains unnoised in RAM/VRAM, $i^*$'s exact unnoised gradient persists inside $M_{t+1}, M_{t+2}, \dots, M_T$, spending privacy budget $\varepsilon_t$ on *every subsequent step* even when $i^*$ is never sampled again!
3. **Why `AdamW` / `SOAP` Variance Updates BEFORE Noise Fail Catastrophically:**
   - Computing $g_{\text{adam}} = \frac{\sum_i c_i G_{t,i}}{\sqrt{V_t} + \epsilon}$ with $\epsilon = 10^{-8}$ *before* adding noise inflates coordinate sensitivity on sparse features ($V_{t,jk} \approx 0$) to $C / \epsilon = 10^8 C$, while storing unnoised $V_t$ leaks exact token/feature support of private records. *(To prevent high DP noise variance $\sigma^2 C^2$ from swamping $V_t$ denominators in `DP-AdamW`, `etalon-train` pre-initializes $V_0$ from frozen Permissive Commons variance statistics `D17-30` and applies bias-corrected variance subtraction $\hat{V}_t = \max(V_t - (1-\beta_2^{\text{eff}})\sigma^2 C^2, \tau_{\text{floor}}^2)$ — pure post-processing of $\tilde{G}_t$!)*
4. **Why Public Tier V2 PoUW `SHAKE-256` Seeds Are Forbidden in DP-SGD (`D17-33`):**
   - If $Z_t$ were generated from Tier V2's public `Philox(SHAKE256(epoch_seed))`, any observer holding `epoch_seed` computes $Z_t$ exactly and recovers $\tilde{G}_t - Z_t = \sum_i \operatorname{clip}_C(G_{t,i})$ with zero noise ($\varepsilon = \infty$). `etalon-train` enforces mutual exclusion fail-closed: setting `OP_FLAG_DP_CSPRNG_NOISE` rejects `OP_FLAG_DETERMINISTIC_V1_TREE` at compile time and seeds Philox-4×32 exclusively from an ephemeral 32-byte `ZeroizeOnDrop` key filled via OS `getrandom::fill` (`OsNoise`).

```mermaid
flowchart LR
    A["1. Forward: Y_i = X_i W_0^T + (X_i A_frozen^T) B^T (RMSNorm + cu_seqlens, Zero Cross-Sample Coupling)"]
    B["2. Single Backward (6BTM BK): Compute dY_i and Per-Person Group Norm ||g_i||_2 in SRAM"]
    C["3. Exact Clip & Fused Weighted GEMM: G_bar = sum_i min(1, C / ||g_i||_2) * dY_i^T X_tilde_i"]
    D["4. PRIVACY BOUNDARY: G_tilde = G_bar + Z_t (OS-CSPRNG Philox / Discrete Gaussian, Zero Public Seed)"]
    E["5. FREE POST-PROCESSING (Delta eps = 0): M_t, V_t, NorMuon NS_5(M_t) / SRAM SOAP / AdamW + EMA"]

    A --> B --> C --> D --> E
```

### 4.2 Exact Integer DP (`Discrete Gaussian` / `Skellam`), 37-Bit/CRT `BfvEngine` RLWE & `k >= 1,024` `KAnonShardView` Gate

#### 4.2.1 Eliminating Mironov (2012) Floating-Point LSB Leaks (`D17-05`, `D17-06`, `D17-47`)

Live [`DifferentialPrivacy::release_gaussian_with_noise_into`](file:///c:/github/qualiaDB/crates/qualia-sci-libs/src/linear_algebra/privacy/differential_privacy.rs#L377-L423) currently uses `f64` Box-Muller (`(-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()`). As shown by Mironov (CCS 2012), IEEE-754 floating-point addition rounds low-order mantissa bits onto a data-dependent grid, allowing an attacker inspecting least-significant bits of a single released float vector to reconstruct exact private inputs, and float outputs cannot enter integer Ring-LWE ciphertexts!

Wave `W5` adds `qualia_pouw::dp_discrete` (`#![no_std]`, zero floats, over `NoiseSource`):
1. **Discrete Gaussian Mechanism $\mathcal{N}_{\mathbb{Z}}(0, \sigma_{\mathbb{Z}}^2)$ ([Canonne, Kamath, Steinke 2020](../dossier/domains/d17-privacy-preserving-airlocked-local-personalization.md#d17-05)):**
   - Samples $z \in \mathbb{Z}$ with exact probability $\Pr[Z = z] = \frac{\exp(-z^2 / (2\sigma_{\mathbb{Z}}^2))}{\sum_{y \in \mathbb{Z}} \exp(-y^2 / (2\sigma_{\mathbb{Z}}^2))}$ using Karney/CKS exact rational Bernoulli–Discrete-Laplace rejection sampling over raw CSPRNG bytes (`OsNoise::fill_bytes`)—**zero `f32`/`f64` instructions** and exact Rényi-DP bound $\varepsilon_{\text{RDP}}(\alpha) \le \frac{\alpha \Delta_2^2}{2 \sigma_{\mathbb{Z}}^2}$.
2. **Symmetric Skellam Mechanism $\operatorname{Skellam}(\mu, \mu)$ ([Agarwal, Kairouz, Liu, NeurIPS 2021](../dossier/domains/d17-privacy-preserving-airlocked-local-personalization.md#d17-06)):**
   - For distributed secure aggregation across $k$ consented donors where individual client noise must sum cleanly inside encrypted slots, each donor $m \in \{1..k\}$ quantizes their clipped `Q16.16` delta into integer vector $\Delta q_m \in \mathbb{Z}^d$ ($\|\Delta q_m\|_2 \le C_{\mathbb{Z}}$) and adds $z_m = P_{m,1} - P_{m,2}$ with $P_{m,1}, P_{m,2} \stackrel{\text{i.i.d.}}{\sim} \operatorname{Poisson}(\mu / k)$.
   - By exact reproductive closure of Poisson random variables, the homomorphic sum across $k \ge k_{\min}$ honest donors satisfies:
     $$\sum_{m=1}^{k} (\Delta q_m + z_m) = \left(\sum_{m=1}^{k} \Delta q_m\right) + Z_{\Sigma}, \qquad Z_{\Sigma} \sim \operatorname{Skellam}(k \cdot (\mu/k),\ k \cdot (\mu/k)) = \operatorname{Skellam}(\mu, \mu)$$
     achieving **central-DP utility with distributed zero-trust client noise** (reducing per-client noise variance by factor $k \ge 1,024$)!

#### 4.2.2 Solving the Live `20`-Bit `BfvEngine` Overflow via 2-Limb CRT (`bfv_agg37`, `D17-17`) & `k >= 1,024` `KAnonShardView` Gate (`D17-07`)

Inspecting live [`bfv.rs`](file:///c:/github/qualiaDB/crates/qualia-sci-libs/src/linear_algebra/privacy/bfv.rs#L19-L22) reveals `MAX_BFV_PACKED_SLOTS = 4096` and `PLAINTEXT_MODULUS_BITS = 20` (`signed_plaintext_limit() == ±524,287`). If $k = 1,024$ clients encrypt clipped `Q16.16` integers of scale $\pm 65,536$, the homomorphic sum reaches $\pm 67,108,864 \approx \pm 2^{26}$, wrapping silently modulo $t \approx 2^{20}$!

Wave `W5` resolves this cleanly in `qualia-sci-libs::linear_algebra::privacy::bfv_agg37`:
1. **2-Limb CRT Packed BFV (`40`-Bit Exact Dynamic Range at $N = 4,096$):**
   - Instantiates two independent 128-bit-secure $N = 4,096$ NTT-friendly prime plaintext moduli $(t_1, t_2) = (1,032,193,\ 1,038,337)$ (both $\equiv 1 \pmod{2N}$ so `Encoding::simd()` packs all `4,096` slots!).
   - Their CRT product $T = t_1 \cdot t_2 = 1,071,764,218,945 > 2^{39.96}$ provides an exact signed range $[-535\text{ billion},\ +535\text{ billion}]$, accommodating `Q16.16` fixed-point sums + Skellam noise across up to **$k = 8,192,000$ participants with zero modular wrap-around** while keeping serialized context well below `MAX_SERIALIZED_HE_CONTEXT_BYTES = 42 MiB` and preserving the 48-byte [`HeCiphertextRef`](file:///c:/github/qualiaDB/crates/qualia-sci-libs/src/linear_algebra/privacy/bfv.rs#L35-L43) handle ABI!
2. **Strict `k >= 1,024` `KAnonShardView` Threshold Decryption Gate (`D17-07`, `D17-50`):**
   - Under `LicenseProfile::HealthCommonsOpenMedicine` (`qualia-license`), individual clients encrypt their Skellam-noised `FFA-LoRA` / `HDC1` parcels under the cohort's M-of-N threshold BFV public key (managed by `qualia-crypto` threshold custody; Task `PQC-8`).
   - The aggregation coordinator homomorphically sums ciphertexts (`BfvEngine::add`), tracking distinct authenticated donor anchors inside a 64-byte-aligned [`KAnonShardView`](file:///c:/github/qualiaDB/crates/qualia-core-db/src/q42/volume/kanon_shard.rs#L555-L625) (`KANON_MIN_ANONYMITY_SET = 1024`).
   - **Hard Fail-Closed Rule:** Threshold decryption key shares are **refused by every steward node** unless:
     1. `KAnonShardView::open(shard_bytes)` succeeds with `real_distinct_anchors >= 1_024` (**never** counting `KAnonAnchorKind::DummyDecoyPadding` toward the decryption quorum, and **never** bypassing $k \ge 1,024$ for small rare-disease pools `D17-50`!), and
     2. Every contributor holds an active `HumanAgencyConsent { granted: true }` + `HealthCommonsOpenMedicine` opt-in lease.

#### 4.2.3 Fixed-Point `u128` `RDP` & `PRV` Privacy Accountants + `synth-audit` `LiRA` & Canary Gates (`D17-08`, `D17-15`, `D17-16`, `D17-19`, `D17-20`)

1. **`#![no_std]` `Q32.96` (`u128`) Multi-Order RDP + Fixed-Point FFT `PRV` Accountant:**
   - Replaces `PrivacyBudget::apply_composed_cost`'s `1e-12` `f64` rounding slack with exact upward-rounded (`div_ceil`) `u128` `Q32.96` fixed-point accounting across a 32-point Rényi order lattice $\alpha \in \{1.25, 1.5, 1.75, 2, 3, \dots, 256\}$ (`D17-20`) for online runtime enforcement, paired with the **Privacy Random Variable (`PRV`, [Gopi et al., NeurIPS 2021](../dossier/domains/d17-privacy-preserving-airlocked-local-personalization.md#d17-08))** numerical FFT accountant in `synth-audit` (reporting rigorous `eps_upper` with mesh discretization error $+\Delta\varepsilon_{\text{mesh}}$ included conservatively).
   - **Post-Processing Invariance Manifest Caching (`D17-19`):** Once a DP-trained `.p64` cartridge passes `synth-audit`, its cumulative `(eps_q32_32, delta_q0_64, accountant_proof_blake3)` is sealed immutably into its `P64M` v5 CBOR-LD provenance extension so downstream inference, `SymbolicBusFrame` distillation, and `DMoS` composition consume **zero** additional privacy budget.
2. **Pre-Release Empirical Leakage Audits in `synth-audit` (`D17-15`, `D17-16`):**
   - **Online/Shadow `LiRA` Gate ([Carlini et al., IEEE S&P 2022](../dossier/domains/d17-privacy-preserving-airlocked-local-personalization.md#d17-15)):** Trains $M_{\text{shadow}} = 16$ lightweight `FFA-LoRA` shadow adapters on synthetic `.q42` in/out splits and computes the parametric log-likelihood ratio $\Lambda(x) = \ln p(\ell(x) \mid \text{IN}) - \ln p(\ell(x) \mid \text{OUT})$. Promotion to Permissive Commons fails closed if $\text{TPR}@0.1\%\text{FPR} > 0.005$ (`0.5%`) or $\text{AUC} > 0.520$.
   - **Canary Secret-Insertion Exposure Gate (`D17-16`):** Injects $K_{\text{canary}} = 32$ high-entropy synthetic `NQuin` nonce triples during `synth-audit` staging and verifies Carlini rank-exposure $E_{\text{canary}} = \log_2 | \mathcal{R} | - \log_2 \operatorname{rank}(c) \le 2.0\text{ bits}$ prior to `.qap` `QECP-87` signing.

### 4.3 Multi-Layer Sanctuary Hardware Airlock, Duress Freeze, `< 1 ms` VRAM Zeroization & USD 0 Natural-Person Access

#### 4.3.1 Six-Ring Defense-in-Depth Airlock Lifecycle (`Posture P1` ↔ `Posture P2`)

```mermaid
stateDiagram-v2
    [*] --> QuarantineIntake: Uncategorized Import
    QuarantineIntake --> RejectedFailClosed: URI in sanctuary://intake/uncategorized (D17-29)
    QuarantineIntake --> VaultLocked: Explicit NaturalPerson Sphere::Selfhood Classification

    VaultLocked --> PostureP1_Real: Real PIN (Equal-Work 2x Argon2id 64 MiB + HardwareIsolationFacts + HumanAgencyConsent)
    VaultLocked --> DuressCoverMode: Duress PIN (Equal-Work 2x Argon2id 64 MiB -> Decoy Lane)

    state PostureP1_Real {
        [*] --> PinnedHostLock: mlock / VirtualLock AnvilPinnedRing (Zero Swap)
        PinnedHostLock --> SanctuarySlotTrain: Mount SLOT_FLAG_SANCTUARY (Outbound Sockets Disabled, Shared P64BasisSlab Read-Only)
        SanctuarySlotTrain --> VaultSeal: Chunked AES-256-GCM Write to VaultContainerV2 Real Slot
    }

    DuressCoverMode --> SyncVramScrub: Sets specialist_leases_frozen = true + Appends Blind AuditRecord
    PostureP1_Real --> SyncVramScrub: Exit P1 / Unlearn Slot / Transition to Posture P2

    SyncVramScrub --> PostureP2_Commons: cuMemsetD8Async(0) / vkCmdFillBuffer(0) + Fence (< 1.0 ms) + Host ZeroizeOnDrop
```

1. **4-Slot Constant-Shape `VaultContainerV2` & Silent Duress Freeze (`D17-10`, `D17-38`):**
   - Reuses live [`VaultContainerV2`](file:///c:/github/qualiaDB/crates/qualia-client-core/src/wellfair/vault_container.rs#L158-L214) (`CONTAINER_SLOTS = 4`: `Real`, `Decoy`, and `2 × Reserved` slots padded with size-matched CSPRNG ciphertexts, matching `Argon2id` descriptors `m_cost_kib = 65,536, t_cost = 3, p_cost = 1`, and `AES-256-GCM` tags) and live [`open_lane`](file:///c:/github/qualiaDB/crates/qualia-client-core/src/wellfair/sanctuary_vault.rs#L370-L387) (which **always stretches both Real and Decoy Argon2id KDFs** before checking AEAD verifiers, eliminating the `~2×` KDF timing oracle!).
   - Hardware-attested Sanctuary advertisement is gated fail-closed by [`grant_sanctuary_mode`](file:///c:/github/qualiaDB/crates/qualia-core-db/src/identity/anvil_policy.rs#L94-L96) (`IOMMU` + non-zero 16-byte GPU `deviceUUID` + `attestation_tier <= 1` + `HumanAgencyConsent { granted: true }`).
   - **Silent Duress Freeze:** Entering the duress PIN opens only the `Decoy` lane, calls `VaultContainerV2::freeze_specialist_leases_for_duress()` (`specialist_leases_frozen = true`), seals a blind trace to `audit_log` via `PqAuditPublicKey` (`ML-KEM-768 + X25519` + `XChaCha20-Poly1305`), and synchronously wipes any mounted `SLOT_FLAG_SANCTUARY` VRAM pages in `< 1 ms` while serving benign decoy cover responses with zero visible error or timing anomaly.
2. **Quarantine Preflight (`D17-29`), `SanctuaryScrubberGate` (`D17-11`), Shared-Basis Firewall (`D17-45`) & Zero-Telemetry `Posture P1` (`D17-32`, `D17-39`):**
   - `AnvilIoPipeline` rejects any input residing under `sanctuary://intake/uncategorized` fail-closed before tokenizer or DMA ring staging (`D17-29`), and hard-blocks any `.q42` SuperBlock carrying `FLAG_SANCTUARY = 0x0040` from entering `Posture P2` runs (`D13-19`).
   - Any cartridge trained on `FLAG_SANCTUARY = 0x0040` data sets `sanctuary_tainted_local_only = true`: [`SanctuaryScrubberGate::verify_egress_permitted`](file:///c:/github/synth/src/providers/mod.rs#L173-L210) blocks cloud burst (`Synth-Colab-Ultra`), `Q-CDN` export, and external RLVR APIs (`D17-46`); `P64BasisSlab` is mapped strictly `PROT_READ` (`D17-45`); `Posture P1` capability leases disable outbound sockets (`D17-32`) and redact `FlightRecorderDump` to operator indices and finiteness flags only (`D17-42`, `D17-49`).
   - Host DMA slabs in `AnvilPinnedRing` lock physical pages via POSIX `mlock` + `madvise(MADV_DONTDUMP)` on Linux/macOS and `VirtualLock` on Windows (`D17-39`), preventing OS pagefile/crash-dump leakage.
3. **Physical Proof of `< 1 ms` Synchronous Cryptographic VRAM Zeroization & Slot-Scoped Unlearning (`D17-12`, `D17-25`, `D17-44`):**
   - **Arena Partitioning Design:** A full `16 GiB` `EtalonDeviceArena` at `504 GB/s` HBM bandwidth would take `~31.7 ms` to zeroize in its entirety—violating `< 1 ms`! However, `95%+` of `EtalonDeviceArena` holds the **read-only frozen Permissive Commons trunk + `.p64b` basis slab** (protected from mutation by `requires_grad = false` and separate buffer bindings). `etalon-train` therefore isolates all `Posture P1` mutable state (personal `SLOT_FLAG_SANCTUARY` `FFA-LoRA` pages `2–48 MiB`, `P1` paged KV frames `<= 64 MiB`, and transient activation/cotangent scratch ring `<= 128 MiB`) inside a contiguous **`<= 240 MiB` `SanctuaryWritableRegion`**!
   - **Bandwidth & Latency Math:**
     - **Slot-Scoped Unmount / Duress Wipe / Exact Machine Unlearning (`48 MiB` `FFA-LoRA` slot, `D17-25`):** At `256 GB/s` (`H2` Apple M-series / `H3` laptop RTX 4060) to `672–3,350 GB/s` (`H3` RTX 5070 / `H5` H100), `cuMemsetD8Async(slot_ptr, 0x00, 48 MiB, scrub_stream)` + `cuStreamSynchronize` (or Vulkan `vkCmdFillBuffer(cmd, region_buf, offset, 48 MiB, 0)` + `vkQueueSubmit` + `vkWaitForFences`) completes in **`0.015 ms` – `0.188 ms` (`15–188 µs`)**!
     - **Full `Posture P1 → P2` `SanctuaryWritableRegion` Wipe (`240 MiB`):** Completes in **`0.36 ms`** on RTX 5070 (`672 GB/s`), **`0.48 ms`** on RTX 4070 (`504 GB/s`), and **`0.93 ms`** on `256 GB/s` `H2`/`H3` laptops — **strictly `< 1.0 ms` across every desktop/workstation tier**, followed immediately by volatile `ZeroizeOnDrop` (`core::ptr::write_volatile`) on `AnvilPinnedRing` host slots before `ModelLifecycle::Scrubbing` releases the Posture P2 lock!
4. **`HDC1` 8,192-Bit Zero-PHI Continual Prototypes (`D17-09`), `SANCTUARY_POSE_BIT31` Spatial Redaction (`D17-34`), Constant-Time Padding (`D17-13`, `D17-40`) & `BlindedHumanitarianCredential` USD 0 Access (`D17-24`):**
   - **One-Shot `HDC1` Personalization (`qualia-bio-pouw::hdc`):** On ultra-constrained `H1MobileWebGpu` / edge biosense workflows, personal continual adaptation binds and bundles `8,192`-bit (`1,024 B`/class) hypervectors (`hdc_bind_xor`, `hdc_permute_cyclic`, `hdc_bundle_majority`) inside `<= 1 MiB` `HDC1` cartridges (`zero_phi_flag == 1`), requiring zero backpropagation and instant `< 10 µs` class deletion.
   - **Spatial Location & Pose Redaction (`SANCTUARY_POSE_BIT31 = 0x8000_0000`):** Any `.10d` / `PrevisPixelGuide64` pose channel carrying `SANCTUARY_POSE_BIT31` has world-frame RTK-GNSS / home coordinates stripped and zeroed at the `etalon-gate-validator` (`SanctuaryZeroEgressReceipt`) boundary (`D17-34`).
   - **Side-Channel Suppression (`D17-13`, `D17-40`):** `G1` packs inputs to fixed `{1024, 2048, 4096, 8192, 16384}` token buckets, local-vs-Commons `DMoS` router queries pad to fixed response frames, and `quinn-proto` enforces `cfg.pad_to_mtu(true)`.
   - **USD 0 Natural-Person Access & Thermodynamic Recoupment (`Spec v2.0 §9.4`, `D17-24`):** Offline and online natural persons (`P64AgentObligationClass::NaturalPerson`) and civic researchers (`NonCommercialCivicResearchEdu`) execute all training, personalization, and `DMoS` inference at **exact USD 0 fee** (`obligation_due == LeU128::ZERO`, `RECEIPT_FLAG_EXEMPT_ZERO_FEE`) via unlinkable per-presentation [`BlindedHumanitarianCredential`](file:///c:/github/qualiaDB/crates/qualia-license/src/credential.rs#L17-L26) / `HumanitarianPresentationToken` tokens (carrying zero prompt telemetry). Commercial callers (`CommercialPersonaFicta`, `OrganizationalAgent`) fund the 160-byte [`TransactionMicroLedger`](file:///c:/github/qualiaDB/crates/qualia-thermodynamics/src/lib.rs#L105-L119) resource floor and split finite recoupment across the 4-class `10,000 bps` `ContributionPoolWeights` (`4000 / 2000 / 1500 / 2500 bps`) or `<= 500 bps` `7000/2000/1000` `HealthCommonsOpenMedicine` pool until `ThresholdRecoupmentCertificate` sunset.

---

## 5. Directory-Backed Module Trees (`< 500` LOC/File), Adversarial Test Vectors & Wave `W5` Packet Plan

### 5.1 Directory-Backed Module Trees (Strictly `< 500` Lines Per `.rs` File)

Every new or extended module adheres strictly to `AGENTS.md §0-B` (`< 500` LOC/file), `#![no_std]` core portability, `ZeroizeOnDrop` on all secret/noise key material, and **zero edits to `etalon/prism`**:

```text
c:\github\etalon\crates\etalon-train\src\
├── collective\
│   ├── mod.rs                 (~120 LOC) AnvilCollective facade, rank topology & capability dispatch
│   ├── ipc_cuda.rs            (~340 LOC) cuIpcGetMemHandle / cuIpcOpenMemHandle Ring & 2-Tree inside CUgraphExec
│   ├── ipc_vulkan.rs          (~360 LOC) Win32Handle / OpaqueFd + TimelineSemaphoreSync cross-vendor P2P AllReduce
│   ├── packet_quant.rs        (~280 LOC) Block-scaled INT8 (Q8_0) & FP8 (E4M3/UE8M0) P2P ring pack/unpack kernels
│   ├── diloco.rs              (~390 LOC) Streaming DiLoCo (H=50..100, S=8 shards) + HeLoCo Q16.16 staleness alignment
│   ├── demo_dct.rs            (~350 LOC) DeMo 64x64 DCT-II / IDCT-II Tensor-Core contraction + Top-k EF21 Q16.16
│   └── deterministic_tree.rs  (~380 LOC) Tier V2 batch-invariant fixed-tile binary-tree reductions & Q24.40 split-K
└── privacy\
    ├── mod.rs                 (~110 LOC) Posture P1/P2 state machine & compile-time DP-before-optimizer gate
    ├── ffa_lora.rs            (~260 LOC) Frozen-A orthogonal O-LoRA adapter bindings & public-data PiSSA init
    ├── bk_dpsgd.rs            (~420 LOC) 6BTM Book-Keeping per-NaturalPerson group norm, fused clip GEMM, OS-CSPRNG Philox
    ├── pinned_lock.rs         (~210 LOC) AnvilPinnedRing mlock / VirtualLock + MADV_DONTDUMP + ZeroizeOnDrop
    └── sanctuary_scrub.rs     (~290 LOC) <= 240 MiB SanctuaryWritableRegion < 1 ms cuMemsetD8Async / vkCmdFillBuffer wipe

c:\github\qualiaDB\crates\qualia-pouw\src\
├── freivalds_ext.rs           (~240 LOC) 2..4-round BinomialExtensionField<M31, 3> SIMD Freivalds (< 45 us, <= 2^-186)
├── logup_lut.rs               (~390 LOC) 2x8-bit Lasso/LogUp Q16.16 degree-3 LUTs (GELU, SiLU, RMSNorm, Exp, RangeCheck)
├── air_quant_eval.rs          (~410 LOC) M31QuantizedEvalAir (K_acc <= 65,535 guard, i64 NLL holdout lift, <= 16 MiB L3)
├── air_adapter_step.rs        (~430 LOC) M31LinearAdapterStepAir + .p64 16 KiB Merkle & .q42 batch Merkle (FLAG_SANCTUARY==0)
├── oracle_tol.rs              (~190 LOC) Bit-exact Q16.16 OracleTolerance (cos^2 * 10^8 >= 99,900,025 via integer cross-mul)
├── bisection.rs               (~370 LOC) O(log2 N) interactive bisection verifier over 64B ForgeAutogradTapeEntry -> .qar
└── dp_discrete.rs             (~360 LOC) #![no_std] Karney/CKS Discrete Gaussian & Skellam samplers over NoiseSource

c:\github\qualiaDB\crates\qualia-pouw-guilds\src\
├── parcel_auth.rs             (~280 LOC) 128B GuildOuterParcelHeader + ML-DSA-65 micro-auth & QECP-87 epoch-root verify
├── shard_assign.rs            (~210 LOC) Deterministic SHAKE-256 .q42 SuperBlock guild assignment & anti-Sybil check
├── holdout_gate.rs            (~290 LOC) Tier V1 Delta R_V1 > 0 admission gate + 2% dual-execution spot-check selector
└── quorum_agg.rs              (~410 LOC) 2-step spectral-norm cap + Q16.16 trimmed mean + Q24.40 Centered-Clipping + Nesterov

c:\github\qualiaDB\crates\qualia-sci-libs\src\linear_algebra\privacy\
├── bfv_agg37.rs               (~420 LOC) 2-limb CRT (t1=1032193, t2=1038337, 40-bit) BfvEngine + KAnonShardView (k>=1024) gate
└── rdp_fixed_u128.rs          (~340 LOC) #![no_std] Q32.96 u128 32-order Rényi-DP accountant (upward div_ceil rounding)

c:\github\synth\crates\synth-audit\src\privacy_audit\
├── mod.rs                     (~130 LOC) 4-stage pre-release privacy & Sanctuary conformance runner
├── prv_fft.rs                 (~380 LOC) Fixed-point FFT Privacy Random Variable (PRV) tight (eps, delta) accountant
├── lira_gate.rs               (~390 LOC) 16-shadow-adapter Likelihood Ratio Membership Inference (TPR@0.1%FPR <= 0.5%)
├── canary_exposure.rs         (~270 LOC) 32-nonce NQuin canary exposure rank verifier (E_canary <= 2.0 bits)
└── sanctuary_airlock.rs       (~340 LOC) Automated VRAM readback zero-check, duress freeze, & SANCTUARY_POSE_BIT31 verifier
```

### 5.2 Adversarial Security, Privacy & Soundness Test Vectors (`TV-W5-01` .. `TV-W5-16`)

| Vector ID | Target Subsystem | Adversarial Attack / Edge-Case Payload | Mandatory Fail-Closed Expected Behavior |
| :--- | :--- | :--- | :--- |
| **`TV-W5-01`** | `qualia-pouw::air_quant_eval` | Malicious prover submits `INT8` dot-product with $K_{\text{acc}} = 70,000$ whose sum $+1,073,742,000$ wraps modulo $2^{31}-1$ to a negative logit inflating holdout lift (`D16-41`, `D16-50`). | Rejected at AIR setup (`PouwError::InvalidDimensions` for $K_{\text{acc}} > 65,535$) and rejected by `[0..255]` `LogUp` limb range-check (`PouwError::InvalidStarkProof`). |
| **`TV-W5-02`** | `qualia-pouw::freivalds_ext` | Prover flips 1 LSB in a $512 \times 512$ `M31` GEMM output tile $C[217, 409] \mathrel{\oplus}= 1$ and recomputes `transcript_root`. | Caught in `< 45 µs` by 2-round $\mathbb{F}_{p^3}$ Freivalds (`Err(PouwError::FreivaldsRejected)`, escape prob $< 2^{-186}$). |
| **`TV-W5-03`** | `qualia-pouw::oracle_tol` | Honest AMD Vulkan CoopMat `BF16` worker and NVIDIA `wgmma` `BF16` worker differ by 3 ULPs ($\cos = 0.99987$); lazy worker submits random vector ($\cos = 0.99941$). | Honest cross-vendor worker passes Tier V3 (`0%` false slash); lazy worker rejected deterministically (`cos^2 * 10^8 < 99,900,025`). |
| **`TV-W5-04`** | `qualia-pouw::bisection` | Dishonest worker corrupts operator `tape_idx = 1,337` out of $N = 2,048$ `ForgeAutogradTapeEntry` nodes during a 32-layer backward pass. | Interactive bisection isolates `tape_idx = 1,337` in exactly `11` rounds; Tier V1 STARK judge rejects in `< 3.5 ms` and seals `QECP-87` `.qar` evidence record. |
| **`TV-W5-05`** | `qualia-pouw-guilds::quorum_agg` | $f = 4$ of $n = 11$ guild peers collude to inject a $100\times$ rank-1 backdoor spike aligned 89° from true gradient (`D15-10`, `D15-42`). | 2-step power-iteration spectral cap clips $\sigma_{\max}$, 20% trimmed mean drops extremes, and 4-step `Q24.40` Centered-Clipping bounds angular drift $< 1.5^\circ$. |
| **`TV-W5-06`** | `etalon-train::collective::diloco` | Preempted Colab node submits stale outer parcel with `staleness = 6` whose block 3 opposes current outer momentum ($\alpha_{g,3} = -0.62$) and another parcel with `staleness = 9`. | `staleness = 6` block 3 damped + projected cleanly by `HeLoCo`; `staleness = 9 > 8` rejected fail-closed (`GuildError::ExpiredEndorsement`). |
| **`TV-W5-07`** | `qualia-crypto::network::minima` | Peer offers single-algorithm `Ed25519`-only or `ML-DSA-87`-only parcel bundle (`single_algorithm_is_enough` probe) or attempts classical retry (`D15-49`, `D16-47`). | `enforce_cnsa_2_0_policy` returns `Err(CryptoError::Downgrade)`; `verify_qecp87` rejects 1-bit flip in either `Ed25519` or `ML-DSA-87` half (`Err(CryptoError::Unauthorized)`). |
| **`TV-W5-08`** | `etalon-train::privacy` | Developer constructs a `ForgeTensorGraph` running `NorMuon` Newton-Schulz or `AdamW` $V_t$ update *before* `BookKeepingClipAndNoise` (`§4.1.2`). | Rejected at compile time (`ForgeError::PrivacyOrderingViolation("optimizer preconditioning precedes DP clip+noise boundary")`). |
| **`TV-W5-09`** | `etalon-train::privacy::bk_dpsgd` | Config sets both `OP_FLAG_DP_CSPRNG_NOISE` and `OP_FLAG_DETERMINISTIC_V1_TREE` (attempting to seed DP noise from public `epoch_seed`, `D17-33`). | Rejected fail-closed at graph validation (`TrainError::PublicSeedForbiddenInDpMode`). |
| **`TV-W5-10`** | `etalon-train::privacy::bk_dpsgd` | One `NaturalPerson` contributes 12 packed episodes in a single `cu_seqlens` batch (`D17-18`, `D17-22`); adversarial check tests whether norms clip per-episode ($12 C$) or per-person ($1 C$). | Group-ID aggregator sums squared norms across all 12 `doc_id`s sharing the same `NaturalPerson` handle, bounding total group sensitivity strictly $\le 1.0 \cdot C$. |
| **`TV-W5-11`** | `qualia-pouw::dp_discrete` | Mironov LSB floating-point reconstruction test + Kolmogorov-Smirnov / exact PMF test on $10^6$ draws of `sample_discrete_gaussian(sigma_num=17, sigma_den=4)`. | Zero `f32`/`f64` instructions emitted in disassembly; empirical PMF matches exact analytical $\exp(-z^2/2\sigma^2)$ within $p > 0.05$ chi-squared test. |
| **`TV-W5-12`** | `qualia-sci-libs::bfv_agg37` | Sum $k = 2,048$ encrypted `Q16.16` vectors of amplitude $+65,536$ (`sum = +134,217,728`, overflowing 20-bit `bfv.rs` by $256\times$); attempt decryption at $k_{\text{distinct}} = 1,023$ padded with `500` `DummyDecoyPadding` entries (`D17-07`, `D17-50`). | At $k_{\text{distinct}} = 1,023$: threshold share release fails closed (`Err(KAnonShardError::AnonymitySetTooSmall { provided: 1023, minimum: 1024 })`). At $k_{\text{distinct}} = 2,048$: 2-limb CRT decrypts exact `+134,217,728` (`0` bit error). |
| **`TV-W5-13`** | `qualia-client-core` + `etalon-train` | Coercer forces duress PIN entry while a `48 MiB` `SLOT_FLAG_SANCTUARY` personal `FFA-LoRA` cartridge is resident in GPU VRAM (`D17-10`, `D17-12`). | Equal-work `2×` Argon2id stretch completes without timing delta; `specialist_leases_frozen == true`; `SanctuaryWritableRegion` zeroes to `0x00` in `< 1.0 ms` (verified by raw device DMA readback); decoy lane opens seamlessly. |
| **`TV-W5-14`** | `etalon-train` + `synth::providers` | Job touches `.q42` SuperBlock with `FLAG_SANCTUARY = 0x0040` or `sanctuary://intake/uncategorized`, then attempts (a) `P64BasisSlab` write or (b) `Synth-Colab-Ultra` dispatch (`D17-11`, `D17-29`, `D17-45`). | Uncategorized URI rejected before DMA; `P64BasisSlab` mutation blocked (`PROT_READ`); `SanctuaryScrubberGate::verify_egress_permitted` aborts cloud dispatch with `permission_denied`. |
| **`TV-W5-15`** | `etalon-gate-validator` + `qualia-core-db` | Export `.10d` / OpenEXR guide from a home personalization session with `SANCTUARY_POSE_BIT31` (`0x8000_0000`) set on `PrevisPixelGuide64` (`D17-34`). | Raw home coordinates fail `evaluate_sanctuary_gate` unless scrubbed; scrubbed export emits verified `SanctuaryZeroEgressReceipt`. |
| **`TV-W5-16`** | `synth-audit::privacy_audit` | Intentionally overfit a non-DP adapter ($\varepsilon = \infty$) on a 64-record set containing 32 synthetic `NQuin` canaries and attempt `.qap` release signing (`D17-15`, `D17-16`). | `lira_gate` flags `TPR@0.1%FPR = 0.41 > 0.005` and `canary_exposure` flags `E_canary = 14.8 > 2.0 bits`; `qapc` refuses `QECP-87` `.qap` sealing fail-closed. |

### 5.3 Wave `W5` Disjoint-Ownership Swarm Packet Plan (`W5-PKT-01` .. `W5-PKT-08`)

All eight packets have **strictly disjoint file ownership**, zero `etalon/prism` modifications, and explicit model-tier assignments ready for direct ingestion into `task-registry.json`:

| Packet ID | Model Tier | Owning Repo & Disjoint File Scope (`< 500` LOC/file) | Prerequisites | Core Deliverables & Acceptance Gate |
| :--- | :---: | :--- | :--- | :--- |
| **`W5-PKT-01`** | `pro` | `etalon`: `crates/etalon-train/src/collective/{mod.rs, ipc_cuda.rs, ipc_vulkan.rs, packet_quant.rs, deterministic_tree.rs}` | `W1` (`EtalonDeviceArena`), `W2` (`CUgraphExec`) | NCCL-free CUDA IPC + Vulkan External Memory (`Win32Handle`/`OpaqueFd` + `TimelineSemaphoreSync`) Ring/2-Tree `AllReduce` with `INT8`/`FP8` packets + Tier V2 batch-invariant fixed-tree reductions (`G2 == G1` bit-exact log-probs). |
| **`W5-PKT-02`** | `pro` | `etalon`: `crates/etalon-train/src/collective/{diloco.rs, demo_dct.rs}` + `qualiaDB`: `crates/qualia-qdnf/src/training_streams.rs` | `W2` (`NorMuon`/`SOAP`), `W3` (`O-LoRA`) | Streaming `DiLoCo` ($H=50..100, S=8$) + `HeLoCo` `Q16.16` staleness compensation + `DeMo` `64×64` `DCT-II` top-$k$ + `EF21` `Q16.16` error feedback (`85×–500×` WAN cut) over sans-IO `quinn-proto 0.11.19`. |
| **`W5-PKT-03`** | `pro` | `qualiaDB`: `crates/qualia-pouw/src/{freivalds_ext.rs, logup_lut.rs, air_quant_eval.rs, air_adapter_step.rs}` | Live `qualia-pouw` (`stark_m31.rs`) | Tier V1 `INT8×INT8→INT32` ($K_{\text{acc}} \le 65,535$) + `Lasso`/`LogUp` degree-3 `Q16.16` LUTs + `< 45 µs` $\mathbb{F}_{p^3}$ Freivalds + Plonky3 `M31` `CirclePcs` AIRs verified strictly in `< 3.5 ms` and `<= 16 MiB` L3 (`TV-W5-01`, `TV-W5-02`). |
| **`W5-PKT-04`** | `pro` | `qualiaDB`: `crates/qualia-pouw/src/{oracle_tol.rs, bisection.rs}` + `qap-compiler`: `crates/qap-format-core/src/qar_dispute.rs` | `W1` (`ForgeAutogradTapeEntry`), `W5-PKT-03` | Tier V3 `Q16.16` integer `OracleTolerance` ($\cos \ge 0.9995$) + `O(log_2 N)` interactive bisection over 64B `ForgeAutogradTapeEntry` checkpoints + `QECP-87`-signed bitemporal `.qar` (`QAR\0` v1) dispute archival (`TV-W5-03`, `TV-W5-04`). |
| **`W5-PKT-05`** | `pro` | `qualiaDB`: `crates/qualia-pouw-guilds/src/{parcel_auth.rs, shard_assign.rs, holdout_gate.rs, quorum_agg.rs}` | `W5-PKT-02`, `W5-PKT-03`, `W5-PKT-04` | 128B `GuildOuterParcelHeader` (`ML-DSA-65` / `QECP-87`) + `SHAKE-256` `.q42` shard assignment + 2-step spectral cap + Tier V1 $\Delta\mathcal{R}_{\text{V1}} > 0$ gate + `2%` spot-check + `Q24.40` Centered-Clipping & Trimmed Mean (`TV-W5-05`..`07`). |
| **`W5-PKT-06`** | `pro` | `etalon`: `crates/etalon-train/src/privacy/{mod.rs, ffa_lora.rs, bk_dpsgd.rs, pinned_lock.rs, sanctuary_scrub.rs}` + `qualiaDB`: `crates/qualia-client-core/src/wellfair/vault_cartridge_slot.rs` | `W1`–`W3`, live `VaultContainerV2` | Compile-time DP-before-optimizer gate + `FFA-LoRA` + `6BTM` Book-Keeping group-level DP-SGD + OS-CSPRNG Philox + `mlock`/`VirtualLock` + `VaultContainerV2` binary slot & duress freeze + `< 1 ms` `SanctuaryWritableRegion` wipe (`TV-W5-08`..`10`, `13`, `14`). |
| **`W5-PKT-07`** | `pro` | `qualiaDB`: `crates/qualia-pouw/src/dp_discrete.rs`, `crates/qualia-sci-libs/src/linear_algebra/privacy/{bfv_agg37.rs, rdp_fixed_u128.rs}`, `crates/qualia-bio-pouw/src/{hdc_online.rs, hdc_dp.rs}` | Live `BfvEngine`, `KAnonShardView`, `HDC1` | `#![no_std]` Karney/CKS Discrete Gaussian & Skellam samplers + 2-limb CRT `40`-bit `BfvEngine` secure aggregation gated on `k_distinct >= 1,024` `KAnonShardView` + `Q32.96` `u128` multi-order RDP + online/DP `HDC1` (`TV-W5-11`, `TV-W5-12`). |
| **`W5-PKT-08`** | `pro` | `synth`: `crates/synth-audit/src/privacy_audit/{mod.rs, prv_fft.rs, lira_gate.rs, canary_exposure.rs, sanctuary_airlock.rs}` + `qualiaDB`: `crates/qualia-p64-remuneration/src/dmos_spans.rs` | `W5-PKT-06`, `W5-PKT-07`, live `qualia-p64-remuneration` | Fixed-point FFT `PRV` accountant + 16-shadow `LiRA` gate + 32-canary exposure gate + automated Sanctuary zero-egress/`SANCTUARY_POSE_BIT31` verifier + gate-mass `SpecialistActivationSpan` & AERMP `65°C` `TransactionMicroLedger` recoupment (`TV-W5-15`, `TV-W5-16`). |

---

**Navigation:** [← Volume 00: Workspace & ABI Ground Truth](00-workspace-crate-and-abi-ground-truth.md) | [Master Specification v2.0](../QualiaDB-Etalon-Prism-Differentiable-Neuro-Symbolic-Training-Specification-v2.md) | [Dossier Hub (`1,050` Ideas)](../dossier/README.md) | [Top-50 Priority Backlog](../dossier/01-top-50-implementation-priority-backlog.md) | [Five-Wave & Crate Matrix](../dossier/02-wave-w1-w5-and-crate-ownership-matrix.md)
