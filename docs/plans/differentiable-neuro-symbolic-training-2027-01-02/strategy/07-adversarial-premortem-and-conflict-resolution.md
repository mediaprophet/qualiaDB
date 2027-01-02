# Volume 07: Adversarial Pre-Mortem, Cross-Stack Dependency & Mathematical Conflict Resolution (`ADV-01` .. `ADV-24`)

**Navigation:** [Strategy Hub](README.md) | [Vol 00: Workspace Ground Truth](00-workspace-crate-and-abi-ground-truth.md) | [Vol 01: Compiler & Arena](01-compiler-ir-arena-and-hardware-strategy.md) | [Vol 02: Numerics & Kernels](02-numerics-optimizers-attention-ssm-moe-strategy.md) | [Vol 03: `DMoS`, PEFT & I/O](03-dmos-peft-and-zero-copy-binary-io-strategy.md) | [Vol 04: Logic, Rendering & `L6`](04-neuro-symbolic-rendering-multiphysics-and-l6-strategy.md) | [Vol 05: RLVR, Interp & `.vibe`](05-rlvr-distillation-interpretability-and-live-vibe-ux-strategy.md) | [Vol 06: Federated, PoUW & Sanctuary](06-federated-pouw-zkml-and-sanctuary-privacy-strategy.md) | [Vol 08: Critical Path & Swarm Packets →](08-critical-path-triage-funnel-and-packet-architecture.md) | [Master Spec v2.0](../QualiaDB-Etalon-Prism-Differentiable-Neuro-Symbolic-Training-Specification-v2.md) | [Dossier Hub (`1,050` Ideas)](../dossier/README.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human rights, human dignity, human agency, natural-person freedom (`USD 0` offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance. *(Target finite-recoupment commercial transition instruments `PC-PAYDOWN-1.0`, `qlic:P64SpecialistRemunerationPolicy`, and `qlic:HealthCommonsOpenMedicinePolicy` remain in active development at [`mediaprophet/license`](https://github.com/mediaprophet/license) while repositories remain governed strictly by `CC BY-NC-ND 4.0`.)*

---

## Executive Red-Team Verdict & Binding Authority Rule

This volume records the findings of a ruthless, read-only cross-volume adversarial audit across all seven strategy documents ([`00`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/00-workspace-crate-and-abi-ground-truth.md)–[`06`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/06-federated-pouw-zkml-and-sanctuary-privacy-strategy.md)), [`Spec-v2.md`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/QualiaDB-Etalon-Prism-Differentiable-Neuro-Symbolic-Training-Specification-v2.md), the 29-volume [`dossier/`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/dossier/README.md) (`1,050` evaluated techniques), and live `Cargo.toml` / Rust source ground truth on disk across `anvil`, `etalon`, `qualiaDB`, `vibe-script`, `qap-compiler`, `Aether`, `hypermedia-production`, and `synth` (branch **`0.0.41.8`**).

> [!CAUTION]
> **Binding Precedence Rule for All Waves `W1`–`W5` Swarm Coding Agents:**  
> Whenever any struct byte layout, bitflag index, Cargo dependency edge, arena region boundary, module file path, mathematical operator ordering, or wave assignment in Volumes `01`–`06` conflicts with a Resolution Contract (`ADV-01`..`ADV-24`) in this volume, **Volume 07 supersedes Volumes `01`–`06` fail-closed**. No Wave `W1` pull request may merge until the authoritative `#![no_std]` ABI headers, Dependency-Inversion Traits, and 8-region `EtalonDeviceArena` memory map defined herein are landed as the single source of truth.

### Summary of Discovered Pre-Implementation Blockers (`24` Real Flaws Caught Before Line 1 of Code)

1. **Six Cross-Repo & Intra-Workspace Cargo Cycle / Split-Brain Traps (`ADV-01`..`ADV-06`):** Caught upward dependency proposals from `etalon-train` into `qualia-p64-*` / `qualia-specialized-libs` / `qualia-q-forge` / `qualia-qdnf` / `qualia-client-core` / `synth-gamification` (which would deadlock `etalon <-> qualiaDB <-> synth`), uncovered a live dual-repo `vibescript-abi` `[patch]` split-brain (`etalon/Cargo.toml:215` vs `qualiaDB`), caught a `qualiaDB -> Aether -> qualiaDB` cycle if `Aether/refract` (`0` deps, `edition = "2024"`, `rust-version = "1.88"`) imports training crates, protected `qap-compiler`'s zero-ecosystem-dep standalone boundary (`fips204 0.4` vs `ml-dsa 0.1.3`), caught intra-workspace `qualia-medical -> qualia-core-db` and `etalon-model-io -> etalon-forge` cycle traps, and documented live git `rev` diamond skew.
2. **Six Binary `#[repr(C)]`, Bit-Flag, Arena-Map & Alignment Collisions (`ADV-07`..`ADV-12`):** Caught **two completely incompatible 256-byte `TrainControlUniforms` definitions** in Vol 02 §4.3 vs Vol 05 §5.3 colliding across bytes `[8..256)`; locked unassigned `ForgeAutogradTapeEntry::op_flags` bits and fixed a `cartridge_slot` `32` vs `16` VRAM out-of-bounds bug; resolved a **3-way `EtalonDeviceArena` fracture** (Vol 01 scattered 7-region map vs Vol 03 `u16` `1,023.9 MiB` page-frame overflow vs Vol 06 contiguous `<= 240 MiB` `< 1 ms` `SanctuaryWritableRegion`); caught a direct bit-3 (`1 << 3`) collision on `HostResidencySlot::flags` (`SLOT_FLAG_L2_PERSISTING` vs `SLOT_FLAG_DMA_INFLIGHT`); eliminated 4-way duplicate module paths inside `crates/etalon-train`; and fixed a `64 B` header-prefix misalignment (`64 % 128 != 0`, `40,864 % 4096 != 0`) in `AnvilPinnedRing`.
3. **Nine Subtle Mathematical, Statistical & Hardware Interaction Traps (`ADV-13`..`ADV-21`):** Resolved WDDM `< 250 ms` layer-group slicing vs 2-layer fused backward-into-optimizer irreversible `NaN` weight mutation; caught a **multi-layer non-linearity fallacy in Vol 05 §3.1's single-pass `"Free-Reference"` `Rho-1` SRAM shortcut** and reconciled single-pass vs standalone sub-network 4-tier Matryoshka (`LoD 3..0`); verified `6BTM` DP-SGD + `FFA-LoRA` post-processing invariance under DGKS/Stiefel QR while patching **three hidden unnoised-sign/inner-product DP leaks** (`Cautious` mask & `PCGrad`); caught `SonicMoE` `TILE_M = 64` secondary tail-dropping shattering `Tier V2` batch-invariance (`G2` decode vs `G1` `DAPO` step-0 importance ratio drift); prevented Windows `PleNvmeReader` `mmap` major page-fault TDR/60-FPS stalls and step-lag RAW races; sized Region-4 `O-LoRA` activations to `r_max` so live `LoD 3 -> LoD 0` rank promotion never overflows static tape offsets; unified Dual-LSE `z-loss` vs `logit_softcap` and cut 4-tier Matryoshka `W_head` HBM reads `4×` via incremental prefix-sum dot products; prevented `42 MiB` `SlgArena` exhaustion from `32–64 MiB` `XGrammar-2` bitmasks and Windows `1 MiB` stack overflows from stack-allocated `EGraphArena`; and collapsed a `5,184`-CUBIN (`~200 MiB` / `90-min` `ptxas`) `.efatbin` cross-product down to an arch-gated `<= 12 MiB` `CoreBootPack`.
4. **Three Wave `W1`–`W2` Scope-Creep & Schedule Paradoxes (`ADV-22`..`ADV-24`):** Decoupled Tier-B research architectures (`FA-4` `tcgen05`, `Ozaki` CRT, `ParetoQ`, `MLA`/`NSA`, `DeltaProduct`/`KDA`/`Mamba-3`/`LaCT`, and a `W2 -> W5` `CP-GDN` temporal inversion) from `W2-CORE`, resolved the `Vol 02` (`W2`) vs `Vol 05` (`W4`/`W5`) Stage-D RLVR contradiction so `synth_forge_train.py` (`1,468` LOC) is deleted 100% at Wave `W2` exit, and enforced pre-flight directory splits on 7 live files already near or over the `500`-LOC ceiling.

---

## 1. Cross-Repository & Intra-Workspace Cargo Cyclic-Dependency Audit (`ADV-01` .. `ADV-06`)

### 1.1 Empirical Ground-Truth Cargo DAG Verified on Disk (`0.0.41.8`)

Direct inspection of every `Cargo.toml` across all eight workspaces establishes the **actual live dependency partial order** (which differs critically from informal diagrams in Volumes `02`–`06`):

| Stratum | Repository & Root `Cargo.toml` | Verified Outbound Cross-Repository Dependencies on Disk | Critical Live Constraints Uncovered |
| :---: | :--- | :--- | :--- |
| **L0 (Pure Leaves)** | [`anvil`](file:///c:/github/anvil/Cargo.toml)<br>[`qap-compiler`](file:///c:/github/qap-compiler/Cargo.toml)<br>[`Aether/refract`](file:///c:/github/Aether/refract/Cargo.toml) | **`0` cross-repo dependencies.** (`qap-compiler` links only crates.io `fips204 0.4`, `ed25519-dalek`, `ciborium`, `memmap2`; `Aether/refract` has **empty `[dependencies]`**, `edition = "2024"`, `rust-version = "1.88"`.) | Adding *any* `qualia-*`, `etalon-*`, or `synth-*` dependency to `anvil`, `qap-compiler`, or `Aether/refract` breaks leaf isolation or triggers instant workspace cycles. |
| **L1 (GPU & Compute)** | [`etalon`](file:///c:/github/etalon/Cargo.toml#L211-L215) | • `anvil.git` (`anvil-core`, `anvil-gpu` at `rev = 821d20f`)<br>• `vibe-script.git` (`vibescript-abi 0.0.41` at `rev = 7e079df`, `#![no_std]` 0-dep ABI leaf) | **`0` dependencies on `qualiaDB`, `synth`, `qap-compiler`, `Aether`, or `hypermedia-production`.** `prism` (`133,579` LOC) is `#![no_std]` + `#![forbid(unsafe_code)]`. |
| **L2 (UI Toolkit)** | [`Aether`](file:///c:/github/Aether/Cargo.toml#L126-L243) | • `etalon.git` (`rev = f447757`)<br>• `hypermedia-production.git` (`rev = 2499812`, patched locally to `vendor/hypermedia/*` to avoid cycling through `qualiaDB`) | [`Aether/Cargo.toml:126`](file:///c:/github/Aether/Cargo.toml#L126) explicitly **excludes** `packages/qualia-host` because `qualiaDB` already depends on `Aether.git`! |
| **L3 (Foundation DB)** | [`qualiaDB`](file:///c:/github/qualiaDB/Cargo.toml#L89-L375) | • `anvil.git` (`anvil-core`, `rev = 821d20f`)<br>• `etalon.git` (`18` crates at `rev = f0a6261`)<br>• `Aether.git` (`aether =0.8.0-alpha.3` at `rev = 733c0f4`)<br>• `[patch.".../vibe-script.git"]` → `crates/vibescript-abi` | Owns canonical `crates/vibe` and `crates/vibescript-abi`. Internal hierarchy: `qualia-specialized-libs` / `qualia-medical` / `qualia-solvers` → `qualia-core-db` → `qualia-client-core` / `qualia-q-forge` / `qualia-vision`. |
| **L4 (Tooling & Studio)** | [`vibe-script`](file:///c:/github/vibe-script/Cargo.toml#L1-L17)<br>[`hypermedia-production`](file:///c:/github/hypermedia-production/Cargo.toml#L35-L36) | • `vibe-script`: path-depends on `../qualiaDB/crates/{vibe, vibescript-abi}` (`excludes` local `crates/vibescript-abi`)<br>• `hypermedia-production`: `qualiaDB.git` (`rev = 66c59ab`) + `etalon.git` | `vibe-script` cannot be depended upon by `etalon` at HEAD without pulling `qualiaDB` unless pointing strictly to the isolated 0-dep `vibescript-abi` commit or a standalone ABI repo/path. |
| **L5 (Top Orchestrator)** | [`synth`](file:///c:/github/synth/Cargo.toml#L26-L111) | • `qualiaDB.git` (`rev = 66c59ab`)<br>• `etalon.git` (`rev = f0a6261`)<br>• `hypermedia-production.git` (`rev = 5ccaf5b`)<br>• `Aether.git` (`rev = ce199ae`) | **Sole top-level binary orchestrator** where `etalon-train`, `qualia-p64-*`, `qualia-pouw*`, `synth-gamification`, `qap-format-core`, and `Aether` UI lenses legally converge! |

```mermaid
flowchart TD
    L0A["L0: anvil (anvil-core, anvil-gpu, anvil-npu) — 0 External Deps"]
    L0B["L0: qap-compiler (qap-format-core, qap-compiler-engine) — 0 Ecosystem Deps"]
    L0C["L0: Aether/refract — 0 Crate Deps (Rust 1.88 / Edition 2024)"]
    L0D["L0 ABI Leaf: vibescript-abi (#![no_std], 0 Deps)"]

    L1["L1: etalon (prism [0 edits] -> etalon-model[-io] -> etalon-wgsl-forge -> etalon-forge -> etalon-train -> etalon-vibe)"]
    L2["L2: Aether Workspace (aether, aether-native; excludes packages/qualia-host)"]
    L3["L3: qualiaDB (qualia-vault -> qualia-p64-* / qualia-pouw* / qualia-specialized-libs -> qualia-core-db / vibe -> qualia-client-core)"]
    L4A["L4: vibe-script (vibe-lsp, vibe-tooling)"]
    L4B["L4: hypermedia-production (1,300 Morphisms)"]
    L5["L5: synth (synth-gamification -> synth-p64-forge [In-Process Host Wiring] & synth-audit)"]

    L0A --> L1
    L0D --> L1
    L1 --> L2
    L0C --> L2
    L0A --> L3
    L0D --> L3
    L1 --> L3
    L2 --> L3
    L3 --> L4A
    L1 --> L4B
    L3 --> L4B
    L0B --> L5
    L1 --> L5
    L2 --> L5
    L3 --> L5
    L4B --> L5
```

---

### 1.2 Detailed Dependency Findings & Dependency-Inversion Contracts (`ADV-01` .. `ADV-06`)

#### `ADV-01` (`CRITICAL` — `ADV-DAG-01`): Upward Dependency Cycle Trap From `etalon-train` Into `qualiaDB` & `synth`
- **Conflicting Passages:**
  1. [Vol 02 §7.1](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/02-numerics-optimizers-attention-ssm-moe-strategy.md#L448-L450) & `PKT-W2-N7`: Places `grpo_driver.rs` (*"`G2` rollout -> in-process `qualia-p64-scorer` + `synth-gamification` v2.10 Rung 4 -> `Dr.GRPO` / `DAPO` step"*) inside `etalon-train/src/rlvr/`.
  2. [Vol 02 §7.2 `PKT-W2-N3`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/02-numerics-optimizers-attention-ssm-moe-strategy.md#L459) & [Vol 03 §3.3](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/03-dmos-peft-and-zero-copy-binary-io-strategy.md#L384): Have `etalon-train`'s adapter exporter invoke `qualia_p64_trunks::verify::check_lora_adapter_orthogonal_to_basis` in-process.
  3. [Vol 04 §6.1](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/04-neuro-symbolic-rendering-multiphysics-and-l6-strategy.md#L497-L498): Places `cpks_scf_bridge.rs` (*"Implicit DIIS/Broyden CPKS adjoint + VQE statevector bridge"*) inside `etalon-train/src/l6_science/`, coupling to `qualia-specialized-libs` and `qualia-q-forge` (which itself depends on `qualia-core-db`!).
  4. [Vol 06 §5.3 `W5-PKT-02` & `W5-PKT-06`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/06-federated-pouw-zkml-and-sanctuary-privacy-strategy.md#L565-L570): Couples `etalon-train::collective::diloco` to `qualia-qdnf` (`quinn-proto`) and `etalon-train::privacy` to `qualia-client-core::wellfair::VaultContainerV2`.
- **Failure Mechanism:** Because [`qualiaDB/Cargo.toml`](file:///c:/github/qualiaDB/Cargo.toml#L234-L250) and [`synth/Cargo.toml`](file:///c:/github/synth/Cargo.toml#L103) depend on `etalon.git` (and `qualiaDB/crates/vibe` + `synth-p64-forge` will depend on `etalon-train`), adding **even one** `qualia-*` or `synth-*` crate to `etalon-train/Cargo.toml` creates a fatal cross-repository Cargo cycle (`etalon -> qualiaDB -> etalon` and `etalon -> synth -> etalon`).
- **Mandatory Resolution Contract:**
  1. **Hard `Cargo.toml` Allowlist for `crates/etalon-train`:** `etalon-train` may depend **ONLY** on `etalon-*` workspace crates, `anvil-core`, `anvil-gpu`, `vibescript-abi`, `cudarc`, `libloading`, `lz4_flex`, `sha2`, `blake3`, and `zeroize` (**`0` `qualia-*`, `0` `synth-*`, `0` `qap-*`, `0` `aether-*`, and `0` PQC crates**).
  2. **Four `#![no_std]` `#[repr(C)]` Dependency-Inversion Trait Boundaries (`etalon-train/src/hooks.rs`):** `etalon-train` defines `#![no_std]` traits over `#[repr(C)]` slices; `synth-p64-forge` and `qualiaDB` implement and inject them upward:

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Canonical boundary: c:/github/etalon/crates/etalon-train/src/hooks.rs (< 180 LOC, #![no_std])

#[repr(C, align(8))]
#[derive(Copy, Clone, Debug)]
pub struct RolloutTokenSpanView {
    pub utf8_ptr_offset: u32,
    pub utf8_byte_len: u32,
    pub token_count: u16,
    pub eos_terminated: u8,
    pub group_slot: u8,
    pub prompt_qhash: u64,
}

#[repr(C, align(8))]
#[derive(Copy, Clone, Debug)]
pub struct RolloutConsensusVerdict {
    pub shaped_score_bps: i32,      // Exact integer bps from qualia-p64-scorer + synth-gamification
    pub highest_rung_passed: u8,    // 0..=4
    pub slash_class_code: u8,       // 0 if clean or NaturalPerson (unslashable)
    pub span_credit_count: u16,     // Number of offending UTF-8 diagnostic spans written
}

/// 1. Implemented in `synth-p64-forge::live_rlvr` combining `qualia-p64-scorer` + `synth-gamification` v2.10.
pub trait RolloutScorerHook: Send + Sync {
    fn score_group_batch(
        &self,
        utf8_arena: &[u8],
        rollouts: &[RolloutTokenSpanView],
        out_verdicts: &mut [RolloutConsensusVerdict],
        out_token_advantages_f32: &mut [f32],
    ) -> Result<u32, u32>; // Returns active non-zero-variance group bitmask
}

/// 2. Implemented in `qualia-p64-trunks` (Q16.16 `i128` dot-product + `ML-DSA-65` `.p64b` signature check).
pub trait OrthogonalBasisAdmissionHook: Send + Sync {
    fn verify_q16_orthogonality_and_sig(
        &self,
        adapter_q16: &[i32],
        basis_q16: &[i32],
        adapter_rows: usize,
        basis_rows: usize,
        cols: usize,
        tol_q16: i32,
    ) -> Result<(), u32>;
}

/// 3. Sans-IO frame transport implemented in `qualia-qdnf::training_streams` over `quinn-proto 0.11.19`.
pub trait CollectiveWanTransportHook: Send + Sync {
    fn poll_outbound_shard(&self, shard_idx: u8, payload: &[u8]) -> Result<(), u32>;
    fn poll_inbound_parcel(&self, out_buf: &mut [u8]) -> Result<Option<usize>, u32>;
}

/// 4. Implemented by `qualia-client-core::wellfair::VaultContainerV2` duress lease monitor.
pub trait SanctuaryDuressMonitorHook: Send + Sync {
    /// Returns `true` immediately if duress PIN was entered (`specialist_leases_frozen == true`).
    fn is_duress_freeze_latched(&self) -> bool;
}
```
  *(Note: For `L6` quantum chemistry & VQE in Vol 04 §5.2–5.3, `cpks_scf_bridge` lives in a dedicated `qualiaDB` bridge module inside `qualia-core-db` or `qualia-extensions` calling downward into `etalon-train` and `qualia-specialized-libs` — never inside `etalon-train`!)*

---

#### `ADV-02` (`HIGH` — `ADV-DAG-02`): Dual-Fork `vibescript-abi` Split-Brain & `[patch]` Type-Identity Trap
- **Verified Disk Reality:** [`etalon/Cargo.toml:215`](file:///c:/github/etalon/Cargo.toml#L215) resolves `vibescript-abi` from `vibe-script.git` (`rev = 7e079df`, `3,145` LOC), whereas [`vibe-script/Cargo.toml:3`](file:///c:/github/vibe-script/Cargo.toml#L3) excludes `crates/vibescript-abi` and joins [`qualiaDB/Cargo.toml:374`](file:///c:/github/qualiaDB/Cargo.toml#L374), [`synth/Cargo.toml:106`](file:///c:/github/synth/Cargo.toml#L106), and [`hypermedia-production/Cargo.toml:35`](file:///c:/github/hypermedia-production/Cargo.toml#L35) in patching `vibe-script.git` to `qualiaDB/crates/vibescript-abi` (`5,017` LOC).
- **Failure Mechanism:** (a) If [`etalon-vibe/src/train.rs`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/05-rlvr-distillation-interpretability-and-live-vibe-ux-strategy.md#L378) references any symbol added only to `qualiaDB/crates/vibescript-abi`, standalone `cargo clippy` in `c:\github\etalon` fails to compile; (b) if `etalon` pointed `vibescript-abi` directly at `qualiaDB.git`, Cargo would cycle `etalon.git <-> qualiaDB.git`; (c) if `synth` and `qualiaDB` resolve two different commits of `vibescript-abi`, Rust treats `VibeNamespaceProvider` as two incompatible traits (`E0308`).
- **Mandatory Resolution Contract:**
  1. Author `EtalonTrainProvider` (`etalon-vibe/src/train.rs`) strictly against the frozen `0.0.41` `ProviderDescriptor::const_new` / `FuncDescriptor::const_new` / `VibeValue` surface already present in `rev = 7e079df` (`0` new `vibescript-abi` symbols required).
  2. If `vibescript-abi` ever adds a descriptor field, mirror the zero-dep `#![no_std]` `crates/vibescript-abi` directory byte-for-byte to `vibe-script.git` *first*, bump `etalon/Cargo.toml:215`, and enforce `cargo tree -d -p vibescript-abi` == empty in CI.

---

#### `ADV-03` (`HIGH` — `ADV-DAG-03`): `Aether/refract` Zero-Dependency Purity & `qualiaDB -> Aether` Reverse-Cycle Trap
- **Conflicting Passage:** [Vol 05 §5.4 & §6.1](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/05-rlvr-distillation-interpretability-and-live-vibe-ux-strategy.md#L384) assigns `Aether/refract/src/train_hud.rs` (`<= 380` LOC) to render `AnvilPinnedRing` telemetry, `ConstellationView` (`synth-gamification`), and `Q42LEX` SAE feeds.
- **Verified Disk Reality:** [`Aether/refract/Cargo.toml`](file:///c:/github/Aether/refract/Cargo.toml#L1-L16) has **zero `[dependencies]`** (`edition = "2024"`, `rust-version = "1.88"`), and [`qualiaDB/Cargo.toml:186`](file:///c:/github/qualiaDB/Cargo.toml#L186) already depends on `Aether.git`!
- **Mandatory Resolution Contract:** Keep `Aether/refract/Cargo.toml` at **`0` external dependencies**. Define a pure `#![no_std]` `#[repr(C, align(64))]` `TrainHudTelemetryFrame` (`512 B`) in `etalon-train::abi`, and place the concrete `refract::Lens` / `QuinWindow<256>` HUD projection (`train_hud.rs`) in **`synth/src/ui/train_hud.rs`** (and `qualia-poet-host`), leaving `Aether/refract` 100% generic and dependency-free.

---

#### `ADV-04` (`HIGH` — `ADV-DAG-04`): `qap-compiler` Zero-Ecosystem-Dep Boundary & `fips204` vs `ml-dsa` Crate Split
- **Conflicting Passages:** [Vol 03 §5.1](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/03-dmos-peft-and-zero-copy-binary-io-strategy.md#L649) (`qap-format-core/src/dmos_quarantine.rs`), [Vol 05 §6.1](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/05-rlvr-distillation-interpretability-and-live-vibe-ux-strategy.md#L385) (`qap-format-core/src/negative_finding.rs` referencing `160B` `TransactionMicroLedger`), and [Vol 06 §5.3 `W5-PKT-04`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/06-federated-pouw-zkml-and-sanctuary-privacy-strategy.md#L567) (`qap-format-core/src/qar_dispute.rs` archiving `ForgeAutogradTapeEntry` + `qualia-pouw` `BisectionTranscript`).
- **Verified Disk Reality:** [`qap-compiler/Cargo.toml`](file:///c:/github/qap-compiler/Cargo.toml#L15-L29) has **`0` dependencies** on `anvil`, `etalon`, `qualiaDB`, or `synth`, and uses `fips204 = "0.4"` rather than `qualiaDB`'s `ml-dsa = "0.1.3"`.
- **Mandatory Resolution Contract:** `qap-format-core` MUST retain **`0` dependencies** on `qualiaDB`, `etalon`, `anvil`, and `synth`. `dmos_quarantine.rs`, `negative_finding.rs`, and `qar_dispute.rs` in `qap-format-core` accept canonical fixed-size byte payloads (`tape_entry_wire: [u8; 64]`, `micro_ledger_wire: [u8; 160]`, deterministic CBOR-LD `0xD9 0x0501` envelopes) validated by schema shape and signed via `qap-format-core::qecp`. Top-level `synth-p64-forge` performs the struct-to-byte marshaling.

---

#### `ADV-05` (`HIGH` — `ADV-DAG-05`): Intra-Workspace Cargo Cycles (`qualia-medical -> qualia-core-db` & `etalon-model-io -> etalon-forge`)
- **Conflicting Passages & Disk Reality:**
  1. In `qualiaDB`: [`qualia-core-db/Cargo.toml`](file:///c:/github/qualiaDB/crates/qualia-core-db/Cargo.toml) depends on `qualia-medical`, `qualia-solvers`, and `qualia-specialized-libs`, while `qualia-client-core` depends on `qualia-core-db`. Yet [Vol 04 §5.4](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/04-neuro-symbolic-rendering-multiphysics-and-l6-strategy.md#L444) describes `qualia-medical::dicom_part10::zero_phi_scrubber` binding `VaultContainerV2` (in `qualia-client-core`) and `KAnonShardView` (in `qualia-core-db`) — **an instant intra-workspace Cargo cycle**!
  2. In `etalon`: [`etalon-model-io/Cargo.toml`](file:///c:/github/etalon/crates/etalon-model-io/Cargo.toml) is a 2-dep leaf (`sha2`, `memmap2`) depended upon by `etalon-inference`. Yet [Vol 02 `PKT-W1-N1`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/02-numerics-optimizers-attention-ssm-moe-strategy.md#L455) and [Vol 03 §4.2](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/03-dmos-peft-and-zero-copy-binary-io-strategy.md#L569) propose lowering `ONNX` into `ForgeTensorGraph` and running `SpinQuant` tensor rotations inside `etalon-model-io`, which would pull `etalon-forge` / `etalon-wgsl-forge` (`cudarc`, `prism`, `etalon`) down into `etalon-model-io`!
- **Mandatory Resolution Contract:**
  1. `qualia-medical::zero_phi_scrubber` takes `pseudonym_salt: &[u8; 32]` (`Zeroize` slice) and `kanon_distinct_count: u32` (`>= 1024` check) by value — **`0` imports from `qualia-core-db` or `qualia-client-core`**.
  2. `etalon-model-io` may depend **at most** on `#![no_std]` `etalon-model` (`default-features = false`) and `anvil-npu` (`56` LOC). `ONNX -> ForgeTensorGraph` lowering lives in `etalon-forge/src/onnx_import/` and `SpinQuant` folding lives in `etalon-train/src/io_pipeline/spinquant_fold.rs`.

---

#### `ADV-06` (`MEDIUM` — `ADV-DAG-06`): Cross-Repository Git `rev` Skew & Duplicate-Crate Diamond Hazard
- **Verified Disk Reality:** Today on `0.0.41.8`, `qualiaDB` pins `etalon.git` at `f0a6261` and `Aether.git` at `733c0f4`; `Aether` pins `etalon.git` at `f447757`; `synth` pins `etalon.git` at `f0a6261`, `qualiaDB.git` at `66c59ab` (behind `712a84163`), and `Aether.git` at `ce199ae`.
- **Mandatory Resolution Contract:** Enforce a strict **5-Stage Bottom-Up Wave Commit & Pin-Bump Protocol** at the close of each wave (`1. anvil` → `2. etalon` + `qap-compiler` → `3. Aether` → `4. qualiaDB` → `5. vibe-script` + `hypermedia-production` + `synth`), gated by `cargo tree --duplicate` asserting **`0` duplicate instances** of any `anvil-*`, `etalon-*`, `qualia-*`, or `vibescript-abi` crate in `synth`.

---

## 2. Cross-Volume `#[repr(C)]` Struct, Bit-Flag, Module & Arena Collision Audit (`ADV-07` .. `ADV-12`)

#### `ADV-07` (`CRITICAL` — `ADV-ABI-01`): Irreconcilable 256-Byte `TrainControlUniforms` Layout Collision (`Vol 02 §4.3` vs `Vol 05 §5.3`)
- **The Exact Byte-Level Collision:**
  - [Vol 02 §4.3](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/02-numerics-optimizers-attention-ssm-moe-strategy.md#L168-L199) and [Vol 05 §5.3](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/05-rlvr-distillation-interpretability-and-live-vibe-ux-strategy.md#L305-L337) both declare `#[repr(C, align(64))] pub struct TrainControlUniforms` (`256 B`) in `crates/etalon-train`, colliding across **every byte from `[8..256)`**:
    - `[8..24)`: Vol 02 uses 64-bit `philox_epoch_seed` + `base_lr`/`weight_decay`; Vol 05 uses 128-bit `(philox_seed_lo, philox_seed_hi)`.
    - `[64..128)`: Vol 02 places `polar_express_abc: [[f32; 3]; 5]` (`60 B`) + `polar_pre_norm_safety: f32`; Vol 05 **overwrites `[64..128)`** with `domain_weights_bps: [u16; 16]`, `lod_loss_weights_bps: [u16; 4]`, `complete_p_width_mult_q16: [u32; 4]`, and `active_ring_slot_offset: u64` (deleting `NorMuon`'s Polar Express polynomial table!).
    - `[128..256)`: Vol 02 places `cartridge_lr_scale: [f32; 16]` + `lora_plus_b_ratio: [f32; 16]`; Vol 05 overwrites with `cartridge_lr_scale_bps: [u16; 16]`, `cartridge_grad_clip_q16: [u32; 16]`, and `epilogue_kernel_digest: [u8; 32]`.
- **Mandatory Resolution Contract:**
  1. Move the **invariant** 5-step minimax polynomial coefficients `(a_k, b_k, c_k)` (`15 × f32 + safety = 64 B`, which never mutate per step during Tier-1 `< 50 µs` `.vibe` slider drags!) into a dedicated `64 B` constant-memory struct `PolarExpressLut64` at `[256..320)` in `EtalonDeviceArena` Region 0.
  2. Keep per-cartridge `lora_plus_ratio`, `grad_clip`, and `loss_scale` in Vol 03's `IsolatedCartridgeTrainState[16]` (`16 × 64 B = 1,024 B` in Region 0), freeing enough space inside `TrainControlUniforms` (`[0..256)`) to unify **100% of dynamic scalars from Vol 01, Vol 02, Vol 03, Vol 04, Vol 05, and Vol 06** with zero overlap:

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// AUTHORITATIVE UNIFIED DEFINITION: c:/github/etalon/crates/etalon-train/src/abi/control_uniforms.rs
#![no_std]

use core::mem::{align_of, offset_of, size_of};

pub const CTRL_FLAG_CAUTIOUS_MASK: u32      = 1 << 0; // D01-04 (auto-cleared when DP SNR < 0.5)
pub const CTRL_FLAG_NESTEROV_MUON: u32      = 1 << 1; // D01-39
pub const CTRL_FLAG_NORMUON_EQUALIZE: u32   = 1 << 2; // D01-03
pub const CTRL_FLAG_FICTION_PERMITTED: u32  = 1 << 3; // D20-12 (0 = reject LawKind::Fictional fail-closed)
pub const CTRL_FLAG_DP_PRIVATE_RNG: u32     = 1 << 4; // D17-33 (Posture P1 OS-CSPRNG key active)
pub const CTRL_FLAG_SONIC_PAD_UP_EXACT: u32 = 1 << 5; // ADV-16 (Tier V2 / RLVR dropless pad-up mode)

/// 64-byte static minimax polynomial LUT for 5-step Symmetric Gram-NS Polar Express (Region 0 [256..320)).
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PolarExpressLut64 {
    pub abc_steps: [[f32; 3]; 5],      // [0..60)  5 x (a_k, b_k, c_k) minimax odd polynomial triples
    pub pre_norm_safety_divisor: f32,  // [60..64) default 1.01f32 (ensures sigma_max < 0.9901)
}

/// 256-byte (4 x 64B cache lines) unified Tier-1 (< 50 us) zero-recapture control slab (Region 0 [0..256)).
/// Zero `bool`, zero raw `u128`; IEEE-754 f32 scalars stored as `u32` bits for bitwise `Eq` determinism.
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct TrainControlUniforms {
    // --- Cache Line 0 [0..64): Step, 128-bit Philox Seed, Active Masks & Core Optimizer Scalars ---
    pub global_step: u64,                   // [0..8)
    pub philox_seed_lo: u64,                // [8..16)
    pub philox_seed_hi: u64,                // [16..24)
    pub active_specialist_mask: u32,        // [24..28) Bit s in 0..15 enables hot slot s (0 == frozen-trunk ref!)
    pub control_flags: u32,                 // [28..32) CTRL_FLAG_* bitset
    pub base_lr_f32_bits: u32,              // [32..36)
    pub weight_decay_f32_bits: u32,         // [36..40)
    pub beta1_f32_bits: u32,                // [40..44)
    pub beta2_f32_bits: u32,                // [44..48)
    pub schedule_free_c_t_f32_bits: u32,    // [48..52) D01-14 primal/averaged interpolation weight
    pub paretoq_qat_alpha_f32_bits: u32,    // [52..56) D02-04 0.0 -> 1.0 TERNARY_158 QAT blend
    pub router_bias_gamma_f32_bits: u32,    // [56..60) D05-06 DeepSeek aux-loss-free bias step
    pub matryoshka_active_mask: u8,         // [60]     0x0F == all 4 nested LoD 3..0 tiers
    pub pg_surrogate_mode: u8,              // [61]     0=DAPO_DRGRPO, 1=RLOO, 2=CISPO, 3=SIMPO, 4=TOGGLE_DPO
    pub sanctuary_posture: u8,              // [62]     1=PostureP1_VaultAirlocked, 2=PostureP2_PermissiveCommons
    pub active_bucket_id: u8,               // [63]     0..4 -> {1024, 2048, 4096, 8192, 16384}

    // --- Cache Line 1 [64..128): Symbolic, Physics, Dual-LSE, Softcap, RLVR & Distillation Scalars ---
    pub lambda_shacl_f32_bits: u32,         // [64..68) D03-20 / D08-06 Dual-LSE SHACL illegal-mass weight
    pub lambda_phys_f32_bits: u32,          // [68..72) D09/D10 .10d IFT / .emf / .qac residual weight
    pub z_loss_coeff_f32_bits: u32,         // [72..76) D03-26 default 1e-4 (auto-zeroed if logit_softcap > 0)
    pub logit_softcap_f32_bits: u32,        // [76..80) D03-25 0.0 disabled, 30.0 Gemma-4
    pub tau_soft_godel_f32_bits: u32,       // [80..84) D08-06 ForgeLogLogic temperature (1.0 -> 0.05)
    pub tau_sample_f32_bits: u32,           // [84..88) D11-32 G2 rollout sampling temperature (1.0 -> 0.7)
    pub dp_noise_sigma_f32_bits: u32,       // [88..92) D17-02 Book-Keeping DP-SGD noise multiplier sigma*C
    pub dp_clip_norm_c_f32_bits: u32,       // [92..96) D17-02 Per-NaturalPerson group clip threshold C
    pub dapo_eps_lo_bps: u16,               // [96..98)  default 2_000 (0.20)
    pub dapo_eps_hi_bps: u16,               // [98..100) default 2_800 (0.28)
    pub rho1_keep_ratio_bps: u16,           // [100..102) default 5_000 (top-50% excess-loss tokens)
    pub jsd_beta_bps: u16,                  // [102..104) GKD forward/reverse KL blend [0..10_000]
    pub lod_loss_weights_bps: [u16; 4],     // [104..112) [2000, 2000, 2500, 3500] for LoD 3..0
    pub active_ring_slot_offset: u64,       // [112..120) Current 40,960B SuperBlock DMA offset
    pub active_ring_record_count: u32,      // [120..124) Verified live quins/tokens in active slab
    pub reserved_cl1: u32,                  // [124..128) Must equal 0

    // --- Cache Line 2 [128..192): DoReMi Bandit Weights, CompleteP Module Scales & Per-Slot LR ---
    pub domain_weights_bps: [u16; 16],      // [128..160) TrackAndStopBandit .q42 domain weights (sum == 10_000)
    pub complete_p_width_mult_q16: [u32; 4],// [160..176) CompleteP/uP LR scales [Gqa, GDN, MoE, Head]
    pub cartridge_lr_scale_bps: [u16; 8],   // [176..192) Slots 0..7 Tier-1 LR multipliers (10_000 == 1.0x)

    // --- Cache Line 3 [192..256): Slots 8..15 LR, Tier-2 Epilogue Digest & Sequence Swap Epoch ---
    pub cartridge_lr_scale_hi_bps: [u16; 8],// [192..208) Slots 8..15 Tier-1 LR multipliers
    pub sequence_swap_epoch: u64,           // [208..216) Monotonic DMoS LoD swap epoch (D21-30)
    pub do_intervention_mask: u64,          // [216..224) Counterfactual `do(...)` causal edge mask (D08-33)
    pub epilogue_kernel_digest: [u8; 32],   // [224..256) BLAKE3 of active Tier-2 (< 50 ms) .vibe loss epilogue
}

const _: () = {
    assert!(size_of::<PolarExpressLut64>() == 64);
    assert!(align_of::<PolarExpressLut64>() == 64);
    assert!(size_of::<TrainControlUniforms>() == 256);
    assert!(align_of::<TrainControlUniforms>() == 64);
    assert!(offset_of!(TrainControlUniforms, lambda_shacl_f32_bits) == 64);
    assert!(offset_of!(TrainControlUniforms, domain_weights_bps) == 128);
    assert!(offset_of!(TrainControlUniforms, cartridge_lr_scale_hi_bps) == 192);
    assert!(offset_of!(TrainControlUniforms, epilogue_kernel_digest) == 224);
};
```

---

#### `ADV-08` (`HIGH` — `ADV-ABI-02`): `ForgeAutogradTapeEntry` (`64 B`) Orphaned `op_flags` Bits & `cartridge_slot` `32`-vs-`16` VRAM OOB Bug
- **Conflicting Passages:**
  1. [Vol 01 §2.1](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/01-compiler-ir-arena-and-hardware-strategy.md#L97-L115) assigns `op_flags` bits `0..=11`, while [Vol 02 §4.2](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/02-numerics-optimizers-attention-ssm-moe-strategy.md#L130-L162) (`AMO` NS-depth & `D05-33` MoE activation checkpoint), [Vol 04 §2.1–2.2](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/04-neuro-symbolic-rendering-multiphysics-and-l6-strategy.md#L120-L165) (`HornGradMode` & Belnap `0x30` dual-energy), and [Vol 06 §4.1.2 `TV-W5-09`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/06-federated-pouw-zkml-and-sanctuary-privacy-strategy.md#L541) (`OP_FLAG_DP_CSPRNG_NOISE`) reference unindexed flag bits!
  2. [Vol 01 §2.1 & §2.3](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/01-compiler-ir-arena-and-hardware-strategy.md#L127-L185) permits `cartridge_slot` `0..31` (`32` slots), whereas `DmosArenaPagingUniforms` (`DMOS_MAX_HOT_SLOTS = 16`, Vol 03 §2.3) and `IsolatedCartridgeTrainState[16]` (Vol 03 §3.1) allocate **`16` hot VRAM slots (`0..15`)** — causing an **out-of-bounds GPU array read/write** if `cartridge_slot` in `16..=31` ever reaches `G1`/`G3`!
- **Mandatory Resolution Contract:**
  1. Separate `ANVIL_HOST_CATALOG_SLOTS: usize = 32` (host `ColdNvme + WarmRam + HotVram` in `anvil-core`) from `DMOS_MAX_HOT_VRAM_SLOTS: u16 = 16` (`0..=15`, plus `CARTRIDGE_SLOT_TRUNK = 0xFFFF`). Tape verification rejects `cartridge_slot >= 16 && cartridge_slot != 0xFFFF` fail-closed.
  2. Lock the complete 32-bit `ForgeAutogradTapeEntry::op_flags` register (`[4..8)`):
     - `bit 0`: `TAPE_FLAG_REQUIRES_GRAD`
     - `bit 1`: `TAPE_FLAG_REGISTER_CHECKPOINTED` (`<= 40` VGPR plan)
     - `bit 2`: `TAPE_FLAG_DUAL_LSE_SHACL_FUSED` (`16 B` dual-accumulator CE)
     - `bit 3`: `TAPE_FLAG_EMF_ENERGY_CONSERVING` (Mueller / Port-Hamiltonian simplex)
     - `bit 4`: `TAPE_FLAG_IFT_IMPLICIT_SURFACE` (`O(1)` `#[no_grad]` root + `copysign` IFT)
     - `bit 5`: `TAPE_FLAG_DETERMINISTIC_V1_TREE` (`OP_FLAG_DETERMINISTIC_V1_TREE`: fixed-tree Split-K / `INT8->I32`)
     - `bit 6`: `TAPE_FLAG_REVOLVE_CHECKPOINT` (`k = 16` binomial wave slot)
     - `bit 7`: `TAPE_FLAG_CUBIN_FAST_PATH` (AOT `.efatbin` / `libcublasLt` node)
     - `bits 8..=11`: `TapePrecisionMode` (`0..=4`)
     - `bit 12`: `TAPE_FLAG_DP_CSPRNG_NOISE` (`OP_FLAG_DP_CSPRNG_NOISE` — **compile-time mutually exclusive with `bit 5`!**)
     - `bit 13`: `TAPE_FLAG_MOE_ACT_CHECKPOINT` (`D05-33` SwiGLU expert recompute)
     - `bit 14`: `TAPE_FLAG_HORN_MODUS_TOLLENS` (`0` = default `ModusPonens` `stop_grad` body; `1` = `ModusTollens` disjointness)
     - `bit 15`: `TAPE_FLAG_BELNAP_DUAL_ENERGY` (Belnap `0x30` `(v+, v-)` paraconsistent pair)
     - `bits 16..=18`: `AMO_NS_STEPS_MINUS_3` (`D01-30` adaptive Newton-Schulz steps `3..=8`, default `2 => 5 steps`)
     - `bit 19`: `TAPE_FLAG_SPINQUANT_PREFOLDED` (`I-03`: **forbids runtime `RHT` prologue** on `RaZeR` `NVFP4` trunks!)
     - `bits 20..=31`: Reserved (`MUST equal 0`, checked fail-closed on mmap load).

---

#### `ADV-09` (`CRITICAL` — `ADV-ABI-03`): 3-Way `EtalonDeviceArena` Memory-Map Fracture (`Vol 01` 7-Region Scatter vs `Vol 03` `u16` `1,023.9 MiB` Overflow vs `Vol 06` Contiguous `<= 240 MiB` `SanctuaryWritableRegion`)
- **Three Simultaneous Structural Defects:**
  1. **Scattered Sanctuary State Breaks `< 1.0 ms` Zeroization (`Vol 01 §2.2` vs `Vol 06 §4.3.1`):** Vol 01 places `SLOT_FLAG_SANCTUARY` weights in `R3`, activations in `R4`, cotangents in `R5`, and `P1` Radix KV + `.q42` DMA landing slabs in `R6` — scattered across four non-contiguous regions spanning `3.6–16+ GiB` (`~31.7 ms` full wipe, violating `< 1.0 ms`, while Vol 03's slot-only `R3` wipe leaves private `Posture P1` prompt activations and KV pages un-scrubbed in `R4`/`R5`/`R6`!).
  2. **`u16` Frame-Index `1,023.98 MiB` Overflow (`Vol 03 §2.3`):** `slot_page_table` uses `u16` frame IDs (`DMOS_INVALID_FRAME = 0xFFFF`), capping Region 3 at `65,535 × 16 KiB = 1,023.98 MiB` — overflowing on `Qwen3.5-0.8B` full-FT (`3.02 GiB` in `R3`, Vol 01 §2.3) and on `H5` 16-slot `Tier S2` pools (`4.8 GiB`)!
  3. **Undersized `64 KiB` `R0` Control Region (`Vol 01 §2.2` vs `Vol 03 §2.2`):** `R0` was budgeted at `64 KiB`, omitting Vol 03's `256 KiB` L2-pinned `P64RoutingSignature` slab (`16 × 16 KiB`), `192 B` `DmosArenaPagingUniforms`, and `1,024 B` `IsolatedCartridgeTrainState[16]`.
- **Mandatory Resolution Contract — Unified 8-Region `EtalonDeviceArena` Physical Memory Map & `u32` Frame Table:**
  - Upgrade `slot_page_table` entries from `u16` to **`u32`** (`DMOS_INVALID_FRAME: u32 = u32::MAX`, `4 B/page` = `384 KiB` for `98,304` pages = `1.5 GiB`, scaling cleanly to `64 TiB`).
  - Isolate **100% of `Posture P1` mutable state** (`R7a` Sanctuary specialist frames + `R7b` P1 primal/cotangent scratch window + `R7c` P1 KV & DMA landing slabs) inside **Region `R7` (`SanctuaryWritableRegion`, contiguous `<= 240 MiB` tail `[arena_bytes - R7_bytes .. arena_bytes)`)**:

```mermaid
flowchart LR
    R0["R0: Control, PolarLut64, IsolatedState[16], DmosPaging192B, FlightRec & 256KiB RoutingSig (512 KiB, 256B align)"]
    R1["R1: Static Tape [64B x N], u32 slot_page_table, cu_seqlens & GrammarBitmaskSlab (8-16 MiB, 256B align)"]
    R2["R2: Frozen .p64 Trunk & PROT_READ .p64b P64BasisSlab (16 KiB page align)"]
    R3["R3: Permissive Commons (P2) 16 KiB Specialist & Kahan Master Pool (L2 PERSISTING, 16 KiB align)"]
    R4["R4: Commons (P2) Checkmate/Revolve Colored Primal Checkpoints (256B align)"]
    R5["R5: Commons (P2) Reverse-Colored dX/dY + Fixed Split-K + 32 MiB cublasLt Workspace (256B align)"]
    R6["R6: Commons (P2) G2 Radix KV Pool + 40,960B .q42 & SparseGrad DMA Rings (4,096B align)"]
    R7["R7: CONTIGUOUS SanctuaryWritableRegion (<= 240 MiB Tail: R7a <=48MiB P1 Slots + R7b <=128MiB P1 Act/Grad + R7c <=64MiB P1 KV/DMA)"]

    R0 --> R1 --> R2 --> R3 --> R4 --> R5 --> R6 --> R7
```

  - **Single-Call `< 1.0 ms` Scrub Guarantee:** Any `Posture P1 -> P2` transition or `VaultContainerV2` duress freeze issues **one** contiguous `cuMemsetD8Async(P_base + R7_offset, 0x00, R7_bytes, high_prio_stream)` (`<= 240 MiB` = `0.36–0.93 ms` across `256–672+ GB/s` GPUs) + `cuStreamSynchronize` + volatile host `AnvilPinnedRing::zeroize()`, wiping **weights, activations, cotangents, KV pages, and DMA buffers** atomically without disturbing `R2..R6` Permissive Commons slots!

---

#### `ADV-10` (`HIGH` — `ADV-ABI-04`): `HostResidencySlot::flags` (`u8`) Bit `1 << 3` Collision (`Vol 01` vs `Vol 03`)
- **The Exact Collision:** On [`anvil-core/src/p64_residency.rs:23-24`](file:///c:/github/anvil/crates/anvil-core/src/p64_residency.rs#L23-L24), bits `0..=1` are live. [Vol 01 §1.2](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/01-compiler-ir-arena-and-hardware-strategy.md#L76) defines `SLOT_FLAG_L2_PERSISTING = 1 << 3`, while [Vol 03 §1.1](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/03-dmos-peft-and-zero-copy-binary-io-strategy.md#L56) defines `SLOT_FLAG_DMA_INFLIGHT = 1 << 3`! Treating an in-flight half-transferred DMA slot as L2-pinned active weights causes torn-weight NaNs.
- **Mandatory Resolution Contract (`anvil-core::p64_residency` Canonical `u8` Flag Map):**
  - `1 << 0`: `SLOT_FLAG_ACTIVE` *(Live)*
  - `1 << 1`: `SLOT_FLAG_WARM_RETAINABLE` *(Live)*
  - `1 << 2`: `SLOT_FLAG_SANCTUARY` *(Routed strictly to `EtalonDeviceArena` Region `R7a`)*
  - `1 << 3`: `SLOT_FLAG_DMA_INFLIGHT` *(Blocks Level-2 dispatch until `cuEventQuery` clears at sequence boundary)*
  - `1 << 4`: `SLOT_FLAG_LOD3_PINNED`
  - `1 << 5`: `SLOT_FLAG_STICKY_DWELL`
  - `1 << 6`: `SLOT_FLAG_L2_PERSISTING` *(Reassigned from bit 3 to bit 6)*
  - `1 << 7`: `SLOT_FLAG_TAINTED_FAST_WEIGHT` *(Non-exportable `LaCT` test-time memory slab, Vol 02 §5.4)*

---

#### `ADV-11` (`MEDIUM` — `ADV-ABI-05`): 4-Way Duplicate Module-Path Collisions Inside `crates/etalon-train` & `etalon-forge`
- **The Exact Collision:** Volumes `01`, `02`, `03`, `04`, `05`, and `06` independently invent conflicting paths for the **same** subsystems inside `crates/etalon-train/src/`:
  - *ABI headers:* `abi/*` (Vol 01) vs `control/*` (Vol 02) vs `live_vibe/*` (Vol 05);
  - *CUDA & Graphs:* `{cuda_driver, cublas_lt, aot_fatbin, graphs}/*` (Vol 01) vs `backend/{tdr_guard, aot_cache, cuda_ffi/*}` (Vol 02);
  - *Sanctuary Scrubber:* `arena/sanctuary_scrub.rs` (Vol 01) vs `arena/sanctuary_wipe.rs` (Vol 02) vs `dmos/sanctuary_wipe.rs` (Vol 03) vs `privacy/sanctuary_scrub.rs` (Vol 06);
  - *Pinned DMA Ring:* `cuda_driver/pinned_ring.rs` (Vol 01) vs `arena/pinned_ring.rs` (Vol 02) vs `io_pipeline/pinned_ring.rs` (Vol 03) vs `privacy/pinned_lock.rs` (Vol 06);
  - *Physics Adjoints (`IFT` & `Revolve`):* `crates/etalon-forge/src/{physics_adjoints, remat}/*` (Vol 01) vs `crates/etalon-wgsl-forge/src/physics_adjoints/*` (Vol 04).
- **Mandatory Resolution Contract — Single-Owner Canonical Directory Map (`< 500` LOC/file):**
  - **`crates/etalon-wgsl-forge/src/`:** Micro-IR only (`egraph/{flat_trie, diff_legality, joint_cost}.rs`, `autodiff/{activity, hvp, peephole, warp_reduce}.rs`, `log_logic/*`, `emit/{slm_swizzle, coopvec}.rs`).
  - **`crates/etalon-forge/src/`:** Macro-IR & physics adjoints (`tensor_graph/*`, `remat/{checkmate_dp, revolve}.rs`, `physics_adjoints/{sdf_ift_cone_aa, stokes_sellmeier, pga_motor_lie, gatr_equivariant}.rs`, `onnx_import/*`, `ptx_verify/tmem_cfg.rs`, `law_gate.rs`, `cache_envelope/mod.rs`).
  - **`crates/etalon-train/src/`:** Single canonical owner per module: `hooks.rs` (`ADV-01`), `abi/{tape_entry, control_uniforms, profiles, telemetry_frame}.rs`, `arena/{mod, color_planner, pinned_ring, sanctuary_scrub}.rs` (**sole** owner of `AnvilPinnedRing` `mlock`/`VirtualLock` and `R7` `< 1 ms` scrubber!), `backend/{mod, cuda_driver, cublas_lt, aot_fatbin, graphs_g1_g2_g3, tdr_slicer}.rs`, `io_pipeline/{mod, feistel, beta_schedule, warp_lz4, spinquant_fold}.rs`, `numerics/*`, `optim/*`, `attention/*`, `recurrent/*`, `moe/*` (including `sparse_grad_ring.rs`), `peft/*` (including `stiefel_qr.rs`), `dmos/{mod, page_pool, level2_router}.rs`, `loss/{dual_lse_shacl, matryoshka_4tier, provenance_topk}.rs`, `grammar/*`, `splat_train/*`, `physics_surrogates/*`, `rlvr/*`, `distill/*`, `interp/*`, `stability/*`, `flight_recorder/*`, `live_vibe/*`, `collective/*`, `privacy/{mod, ffa_lora, bk_dpsgd}.rs`.

---

#### `ADV-12` (`HIGH` — `ADV-ABI-06`): `AnvilPinnedRing` `QualiaSuperBlock` (`40,960 B`) Header-Prefix Misalignment Bug
- **Conflicting Passage:** [Vol 03 §4.1](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/03-dmos-peft-and-zero-copy-binary-io-strategy.md#L502-L534) places a `64 B` `AnvilPinnedSlabHeader` immediately preceding each stripped `40,800 B` (`850 × 48 B`) `NQuin` payload (`64 + 40,800 = 40,864 B` or `40,832 B`).
- **Arithmetic Failure:** (1) Starting the `NQuin` payload at byte offset `64` violates **`128 B` CUDA L2 sector alignment** (`64 % 128 == 64`) and **`256 B` Vulkan/WebGPU `minStorageBufferOffsetAlignment`** (`DEFAULT_BINDING_ALIGNMENT = 256`, `64 % 256 == 64`)! (2) Slot stride `40,864 B` (or `40,896 B`) is **not a multiple of `4,096 B`** (`40,864 % 4096 = 4000`), breaking Linux `io_uring_register_buffers`, Windows `IoRing`, and `VirtualLock` page alignment on slots `1..N-1`!
- **Mandatory Resolution Contract — Split Header Table + Exact `40,960 B` (`10 × 4,096 B`) Payload Slots:**
  - Store `headers: [AnvilPinnedSlabHeader; RING_SLOTS]` in a dedicated contiguous `4,096 B`-aligned control page at the front of `AnvilPinnedRing`.
  - Store each stripped `40,800 B` (`850 × 48 B`) payload at `payload_base + slot_idx * 40_960` (with `[40_800 .. 40_960)` zero-padded). Because $\gcd(40\,960,\ 4\,096) = 4\,096$ and $40\,960 = 160 \times 256 = 320 \times 128$, **every single ring slot simultaneously satisfies `64 B`, `128 B`, `256 B`, and `4,096 B` alignment**!

---

## 3. Mathematical, Statistical & Hardware-Execution Interaction Audit (`ADV-13` .. `ADV-21`)

#### `ADV-13` (`CRITICAL` — `ADV-MATH-01`): Windows WDDM `< 250 ms` Slicing vs. 2-Layer Fused Backward-Into-Optimizer Irreversible `NaN` Corruption
- **The Multi-Volume Seam Trap:**
  - [Vol 01 §4.3](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/01-compiler-ir-arena-and-hardware-strategy.md#L397-L407) slices heavy `T_bucket = 8,192 / 16,384` `G1` passes on Windows WDDM into $S \in \{2, 4\}$ chained layer-group `CUgraphExec` segments (`G1_seg[0..S]`), while [Vol 02 §6 `I-10`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/02-numerics-optimizers-attention-ssm-moe-strategy.md#L393) accumulates across micro-slices `1..A-1` and fires `G3`'s `cuGraphConditionalHandle` optimizer **only after slice `A`** if `accum_has_nonfinite == 0`.
  - **Conflict With Vol 02 §5.2 Mode A (`3.60 GiB` `0.8B` Full-FT):** Mode A shrinks gradient VRAM to `0.121 GiB` by **fusing backward directly into per-layer optimizer weight mutation `(w_bf16, resid_i8)` every 2 layers**! If layers `27..14` already mutate their master weights during backward segment `G1_seg[2]` before layer `3` overflows to `NaN` in `G1_seg[3]` (or during micro-slice `1` of `A = 4`), **`G3` cannot roll back the already-overwritten upper layers**, corrupting the checkpoint and breaking `A > 1` gradient accumulation!
- **Mandatory Resolution Contract:**
  1. **Default Safe `3.60 GiB` Path (`Mode B-Safe`, `A >= 1` & WDDM Slicing Compatible):** Use Vol 02 §5.2's **full-model `MXFP8` gradient accumulation slab (`0.735 GiB`) + `APOLLO-Mini` / `COAT FP8` optimizer (`0.09–0.45 GiB`)**, which still fits `Qwen3.5-0.8B` strictly inside **`<= 3.60 GiB` total VRAM** while deferring **100% of `(w_bf16, resid_i8)` master-weight writes** to `G3` behind `accum_has_nonfinite == 0` (preserving `Schedule-Free` fixed evaluation point $y_t$ across all $A$ micro-slices and all $S$ WDDM layer segments!).
  2. **Restricted `A == 1` Layer-Fused Mode A:** Permitted *only* when `grad_accum_steps == 1` and paired with a double-buffered `2-layer` shadow rollback ring + per-layer pre-writeback `__ballot_sync(!isfinite)` latch halting lower layers on fault.

---

#### `ADV-14` (`CRITICAL` — `ADV-MATH-02`): Multi-Layer Non-Linearity Fallacy in Vol 05 §3.1's `"Free-Reference"` `Rho-1` SRAM Shortcut & 4-Tier Matryoshka (`LoD 3..0`) Sub-Network Fidelity
- **Mathematical Proof of the Flaw in Vol 05 §3.1:**
  - [Vol 05 §3.1](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/05-rlvr-distillation-interpretability-and-live-vibe-ux-strategy.md#L186-L189) proposes computing frozen-trunk vs. adapter excess loss $\Delta \mathcal{L}_t = \mathcal{L}_{\text{CE}}^{\text{frozen}}(x_t) - \mathcal{L}_{\text{CE}}^{\text{adapter}}(x_t)$ in **one** `G1` forward pass by evaluating $\mathbf{h}_t^{\text{base}}$ and $\Delta\mathbf{h}_t^{\text{adapter}} = B_k A_k \mathbf{x}_t$ at the terminal LM-head SRAM pass.
  - **Why That Equation Is False for Multi-Layer `O-LoRA`:** Let $F_\ell(\mathbf{h}; \Delta W_\ell)$ denote transformer/GDN block $\ell \in \{0..L-1\}$ (containing non-linear `RMSNorm`, `Softmax`, `SwiGLU`, and $(I + L_c)^{-1}$). Because `O-LoRA` adapts all $L$ blocks (`Q, K, V, O, Gate, Up, Down`), the terminal hidden state is the $L$-fold non-linear composition $\mathbf{h}_L^{\text{adapter}} = (F_{L-1}(\cdot; \Delta W_{L-1}) \circ \dots \circ F_0(\cdot; \Delta W_0))(\mathbf{h}_0) \neq \mathbf{h}_L^{\text{frozen}} + B_{k,L-1} A_{k,L-1} \mathbf{x}_{L-1}$! Subtracting only the final layer's adapter delta does **not** recover $\mathcal{L}_{\text{CE}}^{\text{frozen}}(x_t)$; as earlier-layer adapters learn, the bogus "reference" tracks the student and collapses `Rho-1` excess loss toward `0`!
  - **Paired `LoD 3..0` Sub-Network Mismatch (`Vol 03 §3.2` vs `Vol 05 §3.3`):** Similarly, slicing `h_L[0..d_s] @ W_head[0..d_s, ..]` *only* at the LM head (Vol 05 §3.3) trains a Matryoshka representation head, **not** a standalone `15 MiB` `Tier S2` `LoD 3` micro-model whose internal layers `0..L-1` only load `[0..d_3, 0..d_3]` weight prefixes from NVMe (`< 1.5 ms` `DMoS` contract)!
- **Mandatory Resolution Contract:**
  1. **Exact `"Free-Reference"` `Rho-1` (`0 B/param` Reference VRAM, Exact Multi-Layer Trunk NLL):**
     - *Epoch 1 (or On-Policy Streaming):* Run one `#[no_grad]` rank-0 bypass forward sweep (`TrainControlUniforms.active_specialist_mask = 0`, zero saved checkpoints, adding `~20%` step FLOPs and **`0 B` extra model VRAM**), writing **only** the 1D target scalar `nll_frozen: [f32; T_bucket]` (`64 KiB` at `T = 16,384`!) into Region 5; on Epochs `2..E` over `.q42`/`QBDL` cohorts, cache `nll_frozen_f16` (`2 B/token`) in the Tier IO-2 `QBDL` ring for **`0` extra forward FLOPs**!
  2. **True Multi-Layer 4-Tier Matryoshka (`LoD 3..0`) Training Without $4\times$ VRAM:**
     - *`Tier S1` `O-LoRA` (`r in {8, 16, 32, 64}`):* Couple terminal 4-prefix head supervision with **Stochastic Multi-Layer Prefix Sampling** (internal layers `0..L-2` execute prefix rank $r_{\text{step}} \in \{8, 16, 32, 64\}$ drawn per micro-step via Philox with weights `[0.20, 0.20, 0.25, 0.35]`, or 2-way packed `[r=8, r=64]` when $T \le M_{\text{crit}}/2$), guaranteeing standalone `r = 8` (`LoD 3`) end-to-end calibration.
     - *`Tier S2` `QualiaMicroP64` (`15:48:128:300 MiB`):* Enforce **Nested Block-Triangular / Sub-Network Width Masking (`Matformer`)** across all internal projections (`y[0..d_s]` depends *only* on `x[0..d_s]` and `W[0..d_s, 0..d_s]`, sampled per micro-step across $s \in \{3, 2, 1, 0\}$ with `CompleteP` width scaling `D / d_s`), so streaming the first `15 MiB` (`LoD 3`) yields an exact self-contained sub-network!

---

#### `ADV-15` (`CRITICAL` — `ADV-MATH-03`): `6BTM` Book-Keeping DP-SGD + `FFA-LoRA` (`Vol 06 §4.1`) vs. `Cautious` Sign-Masking, `PCGrad`, `Kahan` SR & `Stiefel/QR` Retraction (`Vol 02` & `Vol 03`)
- **Rigorous RDP Post-Processing Verification & Three Hidden Privacy Leaks Caught:**
  1. **Stiefel/QR & DGKS Retraction Verification (`PASS` Under Public Basis Lock):** Let $\tilde{G}_{B,t} = \sum_{i=1}^{M_{\text{priv}}} \operatorname{clip}_C(G_{B,t,i}) + Z_t$ be the privatized gradient output. Under `FFA-LoRA` (Frozen-$A_k$, Vol 06 §4.1.1), $A_k$ is initialized on public `FLAG_PERMISSIVE_COMMONS` data and frozen (`requires_grad = false`), so $A_k U_{\text{basis}}^T = 0$ holds **without touching $A_k$ at all**. Even if full $(A_k, B_k)$ DP-SGD is enabled, running 2-pass DGKS projection $A_k \leftarrow A_k - (A_k U_{\text{basis}}^T) U_{\text{basis}}$ + CTA-SRAM Stiefel QR + `Q16.16` LSB polish *strictly after* noise injection $Z_t$ against a **`PROT_READ` public `P64BasisSlab` $U_{\text{basis}}$** is a deterministic function $\Psi(\tilde{G}_t, W_{t-1}, U_{\text{basis}}^{\text{pub}})$ — **preserving $(\alpha, \rho)$-Rényi DP with $\Delta\varepsilon = 0$ by the Data-Processing Inequality**!
  2. **Hidden Leak A — `Cautious` Masking Sign Test (`Vol 02 §5.2`, `D01-04`):** In `NorMuon` Step 4, $\Phi_{i,j} = \mathbb{I}[\hat{X}_{i,j} \cdot G_{t,i,j} > 0]$. If $G_{t,i,j}$ reads the **unnoised** clipped gradient $\bar{G}_{t,i,j}$ instead of the **privatized** gradient $\tilde{G}_{t,i,j}$, every coordinate leaks 1 bit of unnoised private sign ($\varepsilon = \infty$)! Moreover, even on privatized $\tilde{G}_t$, when DP noise dominates ($\sigma C \sqrt{d} > 2 \|\tilde{G}_t\|_2$), $\Pr[\hat{X}_{i,j} \tilde{G}_{t,i,j} > 0] \approx 0.5$ injects pure Bernoulli masking variance that degrades DP convergence.
  3. **Hidden Leak B — Batch-Level `PCGrad` Before Per-Person Clipping (`Vol 03 §3.3`, `D07-10`):** Computing $\langle g^{\text{aux}}, g^{\text{task}} \rangle$ across a batch *before* per-`NaturalPerson` `6BTM` norm clipping couples person $i$'s gradient direction to person $j$'s auxiliary residual, violating `NaturalPerson`-level sensitivity $C$!
  4. **Hidden Leak C — Shared Public Philox Rounding Seed (`Vol 02 §5.1`):** Using a public PoUW `philox_seed` for Kahan stochastic rounding inside `Posture P1` `VaultContainerV2` creates a deterministic rounding-grid fingerprint.
- **Mandatory Resolution Contract:**
  - In `etalon-forge::law_gate` (`TAPE_FLAG_DP_CSPRNG_NOISE` active):
    1. **Single-Person `PCGrad` or Split-Budget Post-Processing:** Either combine per-person `g_i = g_{i,task} + lambda * g_{i,aux}` *prior* to per-person `6BTM` clipping $\|g_i\|_2 \le C$ (`1×` noise channel), OR clip and noise `G_task` and `G_aux` independently with sensitivity $C/\sqrt{2}$ each *before* running `PCGrad` as post-processing.
    2. **Overwrite Unnoised $\bar{G}_t$ In-Place With $\tilde{G}_t = \bar{G}_t + Z_t$ Before Any Optimizer Epilogue:** Zero out `CTRL_FLAG_CAUTIOUS_MASK` automatically whenever `TAPE_FLAG_DP_CSPRNG_NOISE` is set and $\sigma \ge 0.5$.
    3. **Ephemeral OS-CSPRNG Philox Key:** Populate both DP Gaussian/Discrete-Gaussian noise AND Kahan SR Philox keys from a `ZeroizeOnDrop` 32-byte `getrandom` seed in `Posture P1`.

---

#### `ADV-16` (`HIGH` — `ADV-MATH-04`): `SonicMoE` `TILE_M = 64` Token Rounding & Dynamic Router Bias vs. `Tier V2` Batch-Invariant Determinism (`Vol 02 §5.5` vs `Vol 06 §3.3`)
- **The Seam Failure:**
  - [Vol 06 §3.3](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/06-federated-pouw-zkml-and-sanctuary-privacy-strategy.md#L276-L280) mandates **Tier V2 batch-invariant determinism** so online RLVR `G2` decode ($B \cdot G = 64$ tokens across $E = 64$ experts $\implies \bar{c}_e \approx 1$) and `G1` packed training ($T_{\text{bucket}} = 4,096$ tokens $\implies \bar{c}_e \approx 64$) evaluate **bit-identical** $\log \pi_{\text{G2}}(a_t|s_t) \equiv \log \pi_{\text{G1}}(a_t|s_t)$ at step 0 (`r_{i,t} == 1.0`).
  - However, [Vol 02 §5.5 (`SonicMoE`, `D05-01`)](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/02-numerics-optimizers-attention-ssm-moe-strategy.md#L351-L355) rounds expert token counts to `TILE_M = 64` boundaries (exempting only `top-1` + Shared Expert). If secondary `top-2..k` assignments are **down-rounded** to a `64`-token tile boundary, whether token $t$ executes its 2nd–8th expert changes with the batch neighbor distribution (`c_e = 2` in `G2` vs `c_e = 71 -> 64` in `G1`), **breaking Tier V2 batch-invariance and corrupting `DAPO` importance ratios at step 0**! Likewise, if `128×128` or `64×128` cross-token `FP8` activation scaling is used across `TILE_M`, neighbor tokens alter token $t$'s quantization scale!
- **Mandatory Resolution Contract:**
  1. Whenever `CTRL_FLAG_SONIC_PAD_UP_EXACT` (`TAPE_FLAG_DETERMINISTIC_V1_TREE` or `RLVR` mode) is set, `SonicMoE` MUST round **strictly UP** ($\tilde{c}_e = \lceil c_e / 64 \rceil \cdot 64$ with `X_pad = 0, gate_weight = 0.0`, **zero dropped `top-1..k` assignments**) and restrict activation scaling strictly to **per-token row tiles (`1×128`)**.
  2. Freeze DeepSeek dynamic router bias $b_e^{(t)}$ across the entire `G2` rollout + `G1` `DAPO` evaluation pair, mutating $b_e^{(t+1)}$ strictly once inside `G3` at step completion.

---

#### `ADV-17` (`HIGH` — `ADV-SYS-01`): `30B+` `PleNvmeReader` `mmap` Major Page-Fault Stalls & `SparseCoalescedGradRing` Step-Lag RAW Hazards vs. Windows WDDM `< 250 ms` TDR & `60 FPS` Aether UI
- **Physical System Failure Mode:**
  1. On Windows (`H3DesktopDgpu`), [`PleNvmeReader::gather_rows_into`](file:///c:/github/etalon/crates/etalon-inference/src/qwen/ple_nvme.rs#L170-L238) reads scattered n-gram rows via `ModelLease` `mmap`. Gathering `16,384` unique `160`-wide rows across a `16–40 GB` NVMe `.p64` triggers thousands of synchronous `4 KiB` OS major page faults (`40–180 ms` nominal, spiking to **`400–1,200 ms`** during consumer QLC/TLC SSD SLC-cache flush!), while concurrent PCIe H2D/D2H transfers contend with WDDM VidMm paging and Aether's `16.67 ms` (`60 FPS`) swapchain.
  2. In [Vol 02 §5.5](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/02-numerics-optimizers-attention-ssm-moe-strategy.md#L357-L377), prefetching batch `t + 1` while host `AVX-VNNI` threads apply step-lag Lazy-AdamW to batch `t` creates a **Read-After-Write (RAW) race** whenever high-frequency `.vibe` bigrams (`@prefix`, `aura`, `did:q42:`) appear in consecutive micro-batches!
- **Mandatory Resolution Contract:**
  1. **Pin Top-`65,536` Zipfian PLE Rows (`~21 MiB`) in Sharded Lock-Free Host RAM (`HotPleRowCache`):** Partitioned across $W$ host `AVX-VNNI` threads by `row_id & (W - 1)` (`> 88%` hit rate, zero mutexes). When batch `t + 1` requests a row currently queued in batch `t`'s `SparseCoalescedGradRing`, the owning shard worker **flushes that row's Lazy-AdamW update first** (eliminating stale-read RAW drift!).
  2. **Async `IoRing` Gather Strictly Outside `CUgraphExec` Submissions + `40%` PCIe Bandwidth Pacer:** Cold NVMe misses prefetch on a dedicated host I/O pool *before* `G1` slice launch (`0` `mmap` faults on render/CUDA threads!). If NVMe tail latency exceeds `12 ms`, `AnvilTdrGuard` yields between `< 180 ms` slices so WDDM GPU queue depth never exceeds `1` and Aether holds a rock-solid `60 FPS`, throttling `prefetch_stream` to `<= 40%` `DeviceRoof::upload_gbps` during active user UI input.

---

#### `ADV-18` (`HIGH` — `ADV-MATH-05`): `DMoS` Live `LoD 3 -> LoD 0` Rank Promotion & `k = 16` `Revolve` vs. Fixed `ForgeAutogradTapeEntry` Offsets
- **Two Static-Offset Traps:**
  1. **Region-4 Buffer Overflow on Live `LoD` Upgrade (`Vol 01 §2.4` vs `Vol 03 §2.3`):** During training (`G1`), `O-LoRA` records intermediate $Z_{k,\ell} = X_\ell A_{k,\ell}^T \in \mathbb{R}^{T_{\text{bucket}} \times r}$ in Region 4 for backward $dB_k = dY_\ell^T Z_{k,\ell}$. If `ArenaColorPlanner` packs `fwd_output_offset` for `LoD 3` ($r = 8$) and `DmosArenaPagingUniforms.slot_active_rank[s]` upgrades dynamically to `LoD 0` ($r = 64$) with **`0` `CUgraphExec` recaptures**, $Z_{k,\ell}$ grows $8\times$ and **overwrites adjacent saved primal checkpoints in Region 4**!
  2. **`Revolve` Variable Substep Topology (`Vol 04 §4.4`):** Unrolling $T = 2,048$ 3D FDTD steps + $t \le 4$ binomial recomputations (`~6,500` stencil launches) into one static `CUgraphExec` exceeds Windows WDDM `< 250 ms` by `15–40×`.
- **Mandatory Resolution Contract:**
  1. **Max-Rank Envelope Coloring (`r_alloc = r_max_hw_profile`):** `ArenaColorPlanner` MUST allocate Region-4 `O-LoRA` saved intermediates at fixed `[T_bucket, r_max]` pitch (`r_max = 32` on `H2`/`H3`, `48` on `H4`, `64` on `H5`; only `512 KiB`/projection at $T=4096, r=64$), while tiled kernels loop `0..slot_active_rank[s]`.
  2. **Two-Template Parameterized `Revolve` Graph Execution:** Capture two compact WDDM-safe graphs (`G_wave_fwd_16` and `G_wave_adj_1`, `< 25 ms` per launch) reading `(checkpoint_src_slot, checkpoint_dst_slot)` from `AnvilPinnedRing`, driven by the zero-heap host `Revolve` state machine with `0` graph recaptures.

---

#### `ADV-19` (`MEDIUM` — `ADV-MATH-06`): Dual-LSE `z-Loss` vs. `logit_softcap` Discrepancy (`Vol 02` vs `Vol 04`) & 4-Tier Matryoshka `4×` `W_head` HBM Bandwidth Blowup (`Vol 05 §3.3`)
- **Two Loss-Epilogue Defects:**
  1. [Vol 04 §2.4](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/04-neuro-symbolic-rendering-multiphysics-and-l6-strategy.md#L218) hardcodes `1.0e-4 * lse_all * lse_all` without `logit_softcap`, contradicting [Vol 02 §5.3 & §6 `I-06`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/02-numerics-optimizers-attention-ssm-moe-strategy.md#L389) (which zeroes `z_loss_coeff` whenever `Gemma-4` `logit_softcap = 30.0` is active).
  2. Sweeping a `1.80 GiB` `W_head` (`[262144, 3584]` `BF16`) independently across 4 Matryoshka tiers (`LoD 3..0`) × 2 Dual-LSE passes reads **`14.4 GiB` of HBM per micro-step (`4×` slowdown)**!
- **Mandatory Resolution Contract:**
  1. Drive both `z_loss_coeff` and `logit_softcap` exclusively from unified `TrainControlUniforms` (`effective_z_loss = (u.logit_softcap > 0.0) ? 0.0 : u.z_loss_coeff`).
  2. **Incremental 4-Block Prefix-Sum Dot Product (`1.0×` FLOPs & `1.0×` `W_head` HBM Traffic!):** Because Matryoshka widths $d_3 < d_2 < d_1 < d_0 = D$ are nested prefixes of the **same** inner product, load each `W_head[V_tile, D]` tile from HBM **once per pass**, accumulate the 4 disjoint column blocks $s_0 = \mathbf{h}_{[0:d_3]}\cdot\mathbf{w}_{[0:d_3]}$, $s_1 = \mathbf{h}_{[d_3:d_2]}\cdot\mathbf{w}_{[d_3:d_2]}$, $s_2 = \mathbf{h}_{[d_2:d_1]}\cdot\mathbf{w}_{[d_2:d_1]}$, $s_3 = \mathbf{h}_{[d_1:D]}\cdot\mathbf{w}_{[d_1:D]}$ in registers, and take their 4-scalar prefix sum $(z^{(3)}, z^{(2)}, z^{(1)}, z^{(0)}) = (s_0,\ s_0+s_1,\ s_0+s_1+s_2,\ s_0+s_1+s_2+s_3)$ — **evaluating all 4 Matryoshka tiers at `0%` extra GEMM FLOPs and `0%` extra `W_head` HBM bandwidth**!

---

#### `ADV-20` (`HIGH` — `ADV-SYS-02`): `42 MiB` `SlgArena` `XGrammar-2` Exhaustion, Windows `1 MiB` Stack Overflow in `EGraphArena` & Gaming-GPU `1/64`-Rate `FP64` `LEACE`
- **Three Resource-Envelope Traps Verified Against Disk:**
  1. **`42 MiB` `SlgArena` Overflow (`Vol 04 §2.5`):** Live [`qualia-core-db/src/governance/webizen/mod.rs:35-46`](file:///c:/github/qualiaDB/crates/qualia-core-db/src/governance/webizen/mod.rs#L35-L46) already allocates **`32.00 MiB`** (`524,288 × 64 B`) to `ArenaSlot`s, leaving `< 10 MiB` for `ArenaScratch`. Placing `XGrammar-2` dense token bitmasks (`1,024–2,048` pushdown DFA states × `32 KiB/state` on `262K` `Gemma-4` vocab = **`32–64 MiB`**) inside `SlgArena` immediately exceeds the `42 MiB` Prolog Sentinel ceiling!
  2. **Windows `1.0 MiB` Thread Stack Overflow (`Vol 01 §3.3`):** Placing zero-heap `EGraphArena` (`4,096` `ENode`s + `hashcons: [u32; 8192]` + 4 relational operator tables + union-find = **`~550–780 KiB`**) on the Rust call stack triggers `STATUS_STACK_OVERFLOW` (`0xC00000FD`) on Windows (`1.0 MiB` default thread stack)!
  3. **`1/64`-Rate `FP64` `LEACE` Bottleneck on Consumer `H3` GPUs (`Vol 05 §4.2`):** Gaming GPUs (RTX 4070/5070, RDNA3/4) throttle native `FP64` FMA to `1/64th` of `FP32` throughput (`~0.5 TFLOP/s`), and multi-layer $D = 4,096$ `FP64` $\Sigma_{XX}$ consumes `134 MiB/layer`.
- **Mandatory Resolution Contract:**
  1. Keep `SlgArena` (`<= 42 MiB`) strictly for `.q42` `NQuin` symbolic reasoning; place `XGrammar-2` tables in `EtalonDeviceArena` Region `R1` (`GrammarBitmaskSlab`) using **Adaptive Sparse/Dense Row Encoding** (CSR `u32` token list when allowed/forbidden `< 5%`, dense bitset only on mixed states — bounding even `262K`-vocab grammars to **`<= 3.5 MiB`**).
  2. Pass `&mut EGraphScratchSlab` (pre-allocated once at engine boot via `Box` outside the hot loop; `0` hot-path allocs, `< 4 KiB` stack frame) and enable `#![deny(clippy::large_stack_arrays)]` (`16 KiB` threshold) across `etalon-wgsl-forge`, `etalon-forge`, and `etalon-train`.
  3. Accumulate `LEACE` covariance $\Sigma_{XX}$ strictly at the terminal pre-head layer (`1` slab) using paired-`f32` **`DF64`** (`df64.rs`, full `FP32` GPU rate!) or host `AVX2` `f64` tiles.

---

#### `ADV-21` (`MEDIUM` — `ADV-SYS-03`): `.efatbin` `5,184`-CUBIN Cross-Product Bloat & `90-Minute` `ptxas` Build Trap (`Vol 01 §4.4` vs `Vol 02 §4.2`)
- **The Multiplication Trap:** Crossing `6` SMs (`sm_80..sm_120`) × `3` head dims (`64, 128, 256`) × `4` precision codecs (`BF16, FP8, MXFP4, NVFP4`) × `2` determinism modes × `2` passes (`Fwd/Bwd`) × `18` kernels yields **`5,184` CUBIN slices (`~140–260 MiB` compressed, `45–90 min` CI `ptxas` build)** — shattering Vol 01 §4.4's `6–10 MiB` estimate!
- **Mandatory Resolution Contract:**
  1. **Hardware-Capability Pruning (`-72%` Permutations):** Never compile `FP8` for `sm_80/86`, never compile `wgmma` for `sm_80..89` or `sm_100a/120`, and never compile `tcgen05` `MXFP4` for `sm_80..90a`.
  2. **Two-Tier Packaging (`CoreBootPack <= 12 MiB` + Lazy `ETALFORG` Disk Cache):** Ship only the `<= 32` canonical Tier-A kernels per SM in `etalon-train-boot.efatbin` (`<= 12 MiB` total, `< 4 min` parallel `ptxas`, `< 0.5 s` cold-start), passing `T_bucket`, `r_active`, `logit_softcap`, and `SonicRoundingMode` via runtime descriptors (`TrainControlUniforms`). Compile Tier-B research topologies (`MLA`, `NSA`, `DeltaProduct`, `Mamba-3`, `Ozaki` CRT) lazily on background NVRTC first-use into `BLAKE3`-verified `ETALFORG` disk cache.

---

## 4. Scope-Creep & Wave `W1`–`W2` Sequencing Pre-Mortem (`ADV-22` .. `ADV-24`)

#### `ADV-22` (`HIGH` — `ADV-SCOPE-01`): Tier-B Research Couplings & `W2 -> W5` Temporal Inversion Blocking `synth_forge_train.py` Retirement
- **Detected Over-Coupling in `W1`–`W2`:**
  - [Vol 02 §7.2 `PKT-W2-N2/N4/N5`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/02-numerics-optimizers-attention-ssm-moe-strategy.md#L458-L461) bundles exotic Tier-B research kernels (`FA-4` Blackwell `tcgen05` TMEM, `Ozaki` CRT exact `INT8`, `ParetoQ` `1.58b` QAT, `MLA`, `NSA`, `DeltaProduct`, `KDA`, `Mamba-3` complex SSD, `LaCT`, and **`2-pass CP-GDN` which depends on Wave `W5`'s `AnvilCollective`!**) into the critical Wave `W2` packets required to retire `synth_forge_train.py` (`1,468` LOC)! Similarly, [Vol 01 `WP-W1-C`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/01-compiler-ir-arena-and-hardware-strategy.md#L481) bundles Wave `W3`'s `.10d` `IFT` and `Revolve` adjoints into Wave `W1`.
- **Mandatory Resolution Contract — Hard `W2-CORE` (`Zero-Python Gate`) Decoupling Split:**
  - **`W1` + `W2-CORE` (Strictly Scoped to the 9 Canonical Host Profiles in `synth_forge_train.py` L35–92):** Implements `.p64` `64 TiB` + `.p64b` + Win/Unix `ModelLease` + `SafeTensors`/`GGUF` + `C2VocabPruner`; unified 8-region `EtalonDeviceArena` + `64B` tape + unified `256B` `TrainControlUniforms` + 4-phase `EGraphArena`/`ForgeDiff`; `cudarc` `sm_80..sm_90a` + `libcublasLt` + `G1`/`G2`/`G3` + `AnvilTdrGuard`; Kahan `(w_bf16, resid_i8)` + `HALO` `FP8` + `NorMuon`/`SRAM-SOAP`/`ADOPT-8Bit` + DGKS/QR `Q16.16` retraction + Stage-B `CueMicroMlpTrainer`; `FA-2` + `G2` `RadixPrefixIndex` + `16B` Dual-LSE CE + prefix-sum 4-tier Matryoshka C2 distiller + exact `#[no_grad]` `Rho-1`; `qwen_delta` `C=64` WY `GatedDeltaNet` VJP + `SonicMoE` (`PadUpDroplessExact`) + `HotPleRowCache`/`SparseCoalescedGradRing`.
  - **Cleanly Deferred Off the Python-Retirement Critical Path:** `.10d` `IFT`, `Revolve`, `Ozaki` CRT, `ParetoQ`, `MLA`/`NSA`, `DeltaProduct`/`KDA`/`Mamba-3`/`LaCT` move to **`W3`**; `FA-3`/`FA-4` (`sm_90a`/`tcgen05` TMEM) & `VK_NV_cooperative_vector` move to **`W3`/`W4`**; `2-pass CP-GDN` moves to **`W5`** immediately after `W5-PKT-01` (`AnvilCollective`).

---

#### `ADV-23` (`HIGH` — `ADV-SCOPE-02`): Wave `W2` vs. Wave `W4`/`W5` Stage-D RLVR & Python-Deletion Schedule Paradox (`Vol 02` vs `Vol 05`)
- **The Schedule Contradiction:** [Vol 02 `PKT-W2-N7`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/02-numerics-optimizers-attention-ssm-moe-strategy.md#L463) schedules in-process `G2` RLVR (`Dr.GRPO`/`DAPO`) and **100% deletion of `synth_forge_train.py` in Wave `W2`**, whereas [Vol 05 `PKT-V05-W4-01/02` & `PKT-V05-W5-01`](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/05-rlvr-distillation-interpretability-and-live-vibe-ux-strategy.md#L403-L409) postpones `etalon-train/src/rlvr/*`, `dapo.rs`, `live_rlvr.rs`, and deletion of `synth_forge_train.py` to **Waves `W4`–`W5`**!
- **Mandatory Resolution Contract:**
  - **`W2-RLVR-CORE` (Executes in Wave `W2`):** Ships `G2` `RadixPrefixIndex` rollout + `Dr.GRPO`/`DAPO` (`dapo.rs`) + `RolloutScorerHook` (`ADV-01`) wired in `synth-p64-forge` to **already-live** `qualia-p64-scorer` + `synth-gamification` v2.10 evaluators — achieving **100% feature parity and deleting/archiving `vendor/colab/synth_forge_train.py` (`1,468` LOC) into `.qar` at Wave `W2` exit**!
  - **`W4-RLVR-ADV` (Executes in Wave `W4`):** Layers compiler UTF-8 `span_credit.rs` process credit, automated counterfactual `.q42` shadow probes, `CISPO`/`SimPO` contrastive flywheel, cross-tokenizer `ULD`/`DSKD`, `Matryoshka` SAEs/`LEACE`, and Two-Speed `.vibe` + `synth/src/ui/train_hud.rs`.

---

#### `ADV-24` (`MEDIUM` — `ADV-SCOPE-03`): Seven Live Target Files Near or Over the `< 500` LOC Hard Ceiling (`AGENTS.md §0-B`)
- **Verified Live Line Counts on Disk:**
  1. `etalon/crates/etalon-model/src/p64/layout.rs` — **`617` LOC** *(already `> 500`)*
  2. `etalon/crates/etalon-wgsl-forge/src/numerical/execute/cuda.rs` — **`1,097` LOC** *(already `> 500`)*
  3. `anvil/crates/anvil-gpu/src/specializer.rs` — **`979` LOC** *(already `> 500`)*
  4. `qualiaDB/crates/qualia-client-core/src/wellfair/sanctuary_vault.rs` — **`1,677` LOC** *(already `> 500`)*
  5. `qualiaDB/crates/qualia-core-db/src/q42/volume/kanon_shard.rs` — **`1,059` LOC** *(already `> 500`)*
  6. `anvil/crates/anvil-core/src/p64_residency.rs` — **`474` LOC** *(`26` lines below `500`)*
  7. `synth/crates/synth-p64-forge/src/forge.rs` — **`453` LOC** *(`47` lines below `500`)*
- **Mandatory Resolution Contract:** Zero inline feature additions are permitted inside those seven files! Before or during first touch, extract new logic into directory-backed `< 400`-LOC sibling files (`etalon-model/src/p64/page_indexed.rs`, `etalon-train/src/backend/cuda_driver.rs`, `anvil-gpu/src/train_probe/*`, `wellfair/vault_cartridge_slot.rs`, `volume/kanon_decrypt_gate.rs`, `anvil-core/src/p64_residency/*`, and `synth-p64-forge/src/forge/{mod, native_pipeline, config}.rs`).

---

## 5. Master Adversarial Resolution Ledger (`ADV-01` .. `ADV-24`) & Pre-Wave `W1` Sign-Off Gate

### 5.1 Complete `ADV-01` .. `ADV-24` Audit & Resolution Matrix

| ID | Category & Severity | Affected Volumes & Crates | Root Flaw / Cross-Volume Conflict Discovered | Binding Resolution Contract | Blocking Wave Gate |
| :--- | :---: | :--- | :--- | :--- | :---: |
| **`ADV-01`** | `DAG` · **CRITICAL** | Vol `02, 03, 04, 06` · `etalon-train` ↔ `qualiaDB` / `synth` | `etalon-train` proposed calling `qualia-p64-scorer`, `qualia-p64-trunks`, `qualia-specialized-libs`, `qualia-q-forge`, `qualia-qdnf`, `VaultContainerV2`, and `synth-gamification`, creating `etalon <-> qualiaDB <-> synth` Cargo cycles. | `etalon-train/Cargo.toml` forbids all `qualia-*`/`synth-*`/`qap-*`/`aether-*` deps; invert via 4 `#![no_std]` `#[repr(C)]` traits in `etalon-train/src/hooks.rs` wired upward in `synth-p64-forge` / `qualiaDB`. | **Pre-`W1`** |
| **`ADV-02`** | `DAG` · **HIGH** | Vol `05` · `etalon-vibe` ↔ `vibescript-abi` | `etalon/Cargo.toml:215` pulls `vibe-script.git` (`7e079df`, `3,145`L) while `qualiaDB`/`synth` patch `vibescript-abi` to `qualiaDB` (`5,017`L), risking standalone build failure or duplicate-trait `E0308`. | Keep `EtalonTrainProvider` strictly on frozen `0.0.41` `vibescript-abi` primitives; enforce `cargo tree -d -p vibescript-abi == 0` in CI. | **`W1` / `W4`** |
| **`ADV-03`** | `DAG` · **HIGH** | Vol `05` · `Aether/refract` ↔ `qualiaDB` / `synth` | `Aether/refract` has `0` deps (`edition 2024`, `rustc 1.88`) and `qualiaDB` already depends on `Aether.git`; adding training deps to `refract` creates a 3-repo cycle. | Keep `Aether/refract` at `0` deps; emit `#![no_std]` `TrainHudTelemetryFrame` (`512 B`) in `etalon-train::abi` and host concrete `train_hud.rs` lenses in `synth/src/ui/` & `qualia-poet-host`. | **`W4`** |
| **`ADV-04`** | `DAG` · **HIGH** | Vol `03, 05, 06` · `qap-format-core` | `qap-compiler` has `0` ecosystem deps and uses `fips204 0.4` (vs `ml-dsa 0.1.3`); importing `ForgeAutogradTapeEntry` or `TransactionMicroLedger` breaks standalone `qapc`. | Keep `qap-format-core` at `0` ecosystem deps; define `.qap` quarantine & `.qar` dispute/negative-finding records over `[u8; 64]` / `[u8; 160]` & CBOR-LD `0xD9 0x0501` byte envelopes. | **`W4` / `W5`** |
| **`ADV-05`** | `DAG` · **HIGH** | Vol `02, 03, 04` · `qualia-medical`, `etalon-model-io` | `qualia-medical` importing `KAnonShardView`/`VaultContainerV2` cycles `qualia-core-db -> qualia-medical`; `etalon-model-io` lowering `ONNX -> ForgeTensorGraph` drags `etalon-forge` into leaf leases. | Pass `pseudonym_salt: &[u8; 32]` & `kanon_count: u32` by value into `zero_phi_scrubber`; place `ONNX -> ForgeTensorGraph` in `etalon-forge` and `SpinQuant` in `etalon-train`. | **`W1` / `W4`** |
| **`ADV-06`** | `DAG` · **MEDIUM** | All Repos (`Cargo.toml` git `rev`s) | Live `0.0.41.8` pins divergent `etalon.git`, `Aether.git`, and `qualiaDB.git` commits across repos, risking duplicate Cargo crate compilation in `synth`. | Enforce 5-stage bottom-up wave rev-bump protocol (`anvil -> etalon/qapc -> Aether -> qualiaDB -> vibe-script/hypermedia/synth`) + `cargo tree --duplicate` CI gate. | **Every Wave** |
| **`ADV-07`** | `ABI` · **CRITICAL** | Vol `01, 02, 05, 06` · `TrainControlUniforms` (`256 B`) | Vol 02 §4.3 and Vol 05 §5.3 define two mutually incompatible `256 B` `TrainControlUniforms` layouts colliding across bytes `[8..256)` (`polar_express_abc` overwritten!). | Adopt the single unified `256 B` `TrainControlUniforms` + `64 B` static `PolarExpressLut64` defined in Vol 07 §2 (`ADV-07`) with `offset_of!` assertions. | **Pre-`W1`** |
| **`ADV-08`** | `ABI` · **HIGH** | Vol `01..06` · `ForgeAutogradTapeEntry` (`64 B`) | Unassigned `op_flags` bits (`DP_CSPRNG_NOISE`, `AMO`, MoE ckpt, `HornGradMode`, Belnap, `SpinQuant`) and `cartridge_slot` `0..31` vs `16`-slot VRAM arrays (`OOB` read/write). | Lock 32-bit `op_flags` bit map (`bits 0..=19`, `[20..=31] == 0`) and enforce `DMOS_MAX_HOT_VRAM_SLOTS = 16` (`slot < 16 \|\| slot == 0xFFFF`) fail-closed. | **Pre-`W1`** |
| **`ADV-09`** | `ABI` · **CRITICAL** | Vol `01, 03, 06` · `EtalonDeviceArena` & `slot_page_table` | (1) Scattered `R3..R6` `P1` state breaks `< 1 ms` wipe; (2) `u16` `slot_page_table` overflows at `1,023.98 MiB` (`0.8B` needs `3.02 GiB`); (3) `64 KiB` `R0` omits `256 KiB` `RoutingSig` slab. | Adopt Unified 8-Region `EtalonDeviceArena` (`R0 = 512 KiB`, `u32` `slot_page_table`, and contiguous `<= 240 MiB` tail `R7` `SanctuaryWritableRegion` wiped in 1 `< 1 ms` memset). | **Pre-`W1`** |
| **`ADV-10`** | `ABI` · **HIGH** | Vol `01, 03` · `anvil-core` `HostResidencySlot::flags` | Bit `1 << 3` (`0x08`) assigned to both `SLOT_FLAG_L2_PERSISTING` (Vol 01) and `SLOT_FLAG_DMA_INFLIGHT` (Vol 03), risking L2 dispatch on half-copied DMA frames. | Keep `SLOT_FLAG_DMA_INFLIGHT = 1 << 3`; reassign `SLOT_FLAG_L2_PERSISTING = 1 << 6` and `SLOT_FLAG_TAINTED_FAST_WEIGHT = 1 << 7`. | **`W1`** |
| **`ADV-11`** | `ABI` · **MEDIUM** | Vol `01..06` · `etalon-train` & `etalon-forge` trees | 4-way duplicate `.rs` paths for `AnvilPinnedRing`, Sanctuary scrubber, ABI headers, CUDA graphs, and `IFT`/`Revolve` physics adjoints across parallel packets. | Enforce Single-Owner Canonical Directory Map in Vol 07 §2 (`ADV-11`); micro-IR in `etalon-wgsl-forge`, macro/physics in `etalon-forge`, single-owner paths in `etalon-train`. | **`W1`** |
| **`ADV-12`** | `ABI` · **HIGH** | Vol `03` · `AnvilPinnedRing` (`40,960 B` `.q42`) | Prefixing `64 B` `AnvilPinnedSlabHeader` directly ahead of `40,800 B` `NQuin` payload misaligns payload to `64` (`% 128 != 0`, `% 256 != 0`) and breaks `4,096 B` OS page stride. | Separate contiguous `AnvilPinnedSlabHeader[N]` control array + `40,960 B` (`10 × 4,096 B`) payload slots (`% 64 == % 128 == % 256 == % 4096 == 0`). | **`W1` / `W3`** |
| **`ADV-13`** | `MATH/SYS` · **CRITICAL** | Vol `01, 02, 05` · WDDM Slicing × Fused Optimizer | Mode A 2-layer fused backward-into-optimizer mutates upper layers `(w_bf16, resid_i8)` *before* lower layers or later micro-slices hit `NaN`, defeating `G3` atomic rollback. | Default to `<= 3.60 GiB` `MXFP8` full-grad accumulation + `G3`-only master writeback behind `accum_has_nonfinite == 0`; restrict 2-layer fused mode to `A == 1` with 2-layer rollback ring. | **`W2`** |
| **`ADV-14`** | `MATH` · **CRITICAL** | Vol `02, 03, 05` · `Rho-1` SRAM × 4-Tier Matryoshka | Subtracting only layer-$L$ $B_k A_k \mathbf{x}$ fails to recover true multi-layer frozen-trunk logits; head-only `0..d_s` slicing fails to train standalone `15 MiB` `LoD 3` internal layers. | Compute exact `nll_frozen` via 1 `#[no_grad]` rank-0 sweep (`64 KiB` buffer, cached in `QBDL` on Epochs `2+`); train internal layers via stochastic rank-prefix (`S1`) / `Matformer` sub-network masking (`S2`). | **`W2`** |
| **`ADV-15`** | `MATH` · **CRITICAL** | Vol `02, 03, 06` · `6BTM` DP-SGD × `Cautious` / `PCGrad` / QR | DGKS/Stiefel QR against `PROT_READ` public `.p64b` preserves RDP ($\Delta\varepsilon = 0$), **but** unnoised `Cautious` sign test and batch-level pre-clip `PCGrad` leak private gradients! | Overwrite $\bar{G}_t$ with privatized $\tilde{G}_t$ before all optimizer epilogues; disable `Cautious` at $\sigma \ge 0.5$; apply `PCGrad` per-person pre-clip or post-noise; use OS-CSPRNG SR key. | **`W5`** |
| **`ADV-16`** | `MATH` · **HIGH** | Vol `02, 06` · `SonicMoE` `TILE_M=64` × `Tier V2` / RLVR | Down-rounding secondary `top-2..k` experts to `64`-row tiles makes logits depend on packed batch neighbors (`G2` decode $\neq$ `G1` packed train, corrupting step-0 `DAPO` ratios). | Enforce `SonicRoundingMode::PadUpDroplessExact` ($\lceil c_e/64\rceil\cdot 64$, `1×128` per-token scaling) under `Tier V2` & `RLVR`, and freeze router bias $b_e^{(t)}$ across `G2 -> G1`. | **`W2` / `W5`** |
| **`ADV-17`** | `SYS` · **HIGH** | Vol `01, 02, 03` · `PleNvmeReader` × WDDM & 60 FPS UI | Scattered Windows `mmap` faults (`40–1,200 ms` on TLC/QLC SLC flush) + PCIe DMA saturation stall Aether 60 FPS / WDDM, and `t+1` prefetch races with `t` host Lazy-AdamW. | Pin top-`65,536` Zipfian PLE rows (`~21 MiB`) in sharded single-owner `HotPleRowCache` (flushing pending ring deltas before read); async `IoRing` gather between slices + `40%` PCIe UI pacer. | **`W2`** |
| **`ADV-18`** | `MATH/SYS` · **HIGH** | Vol `01, 03, 04` · `LoD 3->0` & `Revolve` × Static Tape | Dynamic `LoD 3 -> LoD 0` rank promotion (`8 -> 64`) overflows Region-4 saved $Z_{k,\ell}$ if colored at $r=8$; `2,048`-step monolithic `Revolve` graph exceeds WDDM `< 250 ms`. | Color Region-4 `O-LoRA` intermediates at fixed `[T_bucket, r_max]` envelope; execute `Revolve` via 2 compact parameterized `CUgraphExec` templates (`G_wave_fwd_16`, `G_wave_adj_1`). | **`W1` / `W3`** |
| **`ADV-19`** | `MATH` · **MEDIUM** | Vol `02, 04, 05` · Dual-LSE `z-Loss` & 4-Tier `W_head` BW | Vol 04 hardcodes `1e-4` $z$-loss without `logit_softcap` guard; 4 independent Matryoshka sweeps read `1.80 GiB` `W_head` `8×` (`14.4 GiB`/step). | Drive `z_loss` & `logit_softcap` from unified `TrainControlUniforms`; compute all 4 Matryoshka tiers in **1 `W_head` sweep** via 4-block incremental prefix-sum dot products (`0%` extra HBM/FLOPs). | **`W2`** |
| **`ADV-20`** | `SYS` · **HIGH** | Vol `01, 04, 05` · `42 MiB` `SlgArena`, Win Stack & `FP64` `LEACE` | `SlgArena` (`32 MiB` slots used) OOMs on `32–64 MiB` `XGrammar-2` bitmasks; `~650 KiB` stack `EGraphArena` overflows Windows `1 MiB` thread stack; gaming GPUs throttle `FP64` `64×`. | Place sparse/dense RLE `XGrammar-2` (`<= 3.5 MiB`) in `EtalonDeviceArena` `R1`; pass `&mut EGraphScratchSlab` (`#[deny(clippy::large_stack_arrays)]`); run 1-layer `LEACE` in `DF64` / host `AVX2`. | **`W1` / `W3` / `W4`** |
| **`ADV-21`** | `SYS` · **MEDIUM** | Vol `01, 02` · `.efatbin` Combinatorial Bloat | Naive `6 SM × 3 d × 4 dtype × 2 det × 2 dir × 18` cross-product produces `5,184` CUBINs (`~200 MiB`, `90-min` `ptxas`). | Prune invalid SM×dtype pairs (`-72%`), ship `<= 32` Tier-A kernels/SM in `etalon-train-boot.efatbin` (`<= 12 MiB`), and compile Tier-B kernels lazily into `BLAKE3` `ETALFORG` disk cache. | **`W2`** |
| **`ADV-22`** | `SCOPE` · **HIGH** | Vol `01, 02` · `W1`–`W2` Critical-Path Bloat | `FA-4` `tcgen05`, `Ozaki` CRT, `ParetoQ`, `MLA`/`NSA`, `DeltaProduct`/`KDA`/`Mamba-3`/`LaCT`, `.10d` `IFT`/`Revolve`, and `W5`-dependent `CP-GDN` block `W2` Python retirement. | Enforce `W2-CORE` (`9` canonical `synth_forge_train.py` profiles only); move Tier-B physics/architectures to `W3`/`W4` and `2-pass CP-GDN` to `W5` after `AnvilCollective`. | **`W1` / `W2`** |
| **`ADV-23`** | `SCOPE` · **HIGH** | Vol `02` vs `Vol 05` · Stage-D RLVR Wave Paradox | Vol 02 deletes `synth_forge_train.py` in `W2` while Vol 05 delays `G2` RLVR & `DAPO` (needed for Stage D parity) until `W4`/`W5`. | Ship `W2-RLVR-CORE` (`G2` Radix + `Dr.GRPO`/`DAPO` + `RolloutScorerHook` over live `qualia-p64-scorer` & `synth-gamification`) in **`W2`**, deleting `synth_forge_train.py` at `W2` exit; ship `W4-RLVR-ADV` in `W4`. | **`W2`** |
| **`ADV-24`** | `SCOPE` · **MEDIUM** | All Vols · `< 500` LOC File-Size Ceiling (`AGENTS.md §0-B`) | 7 target files (`layout.rs` `617`L, `cuda.rs` `1097`L, `specializer.rs` `979`L, `sanctuary_vault.rs` `1677`L, `kanon_shard.rs` `1059`L, `p64_residency.rs` `474`L, `forge.rs` `453`L) exceed or sit near `500` LOC. | Mandate directory-backed `< 400`-LOC sibling module extraction prior to adding any Wave `W1`–`W5` code. | **Pre-`W1`** |

---

### 5.2 Mandatory Pre-Wave `W1` Go/No-Go Engineering Sign-Off Checklist

Before dispatching parallel subagent swarm packets for Wave `W1`, the release coordinator MUST verify all eight pre-implementation invariants:

- [ ] **Gate 01 — Safe Boundary Lock (`O1-PRISM-ZERO`):** CI pre-commit hook verifies `git diff --exit-code etalon/prism etalon/prism-types` (`0` lines modified across all waves).
- [ ] **Gate 02 — Acyclic `Cargo.toml` Dependency Lock (`ADV-01`..`ADV-06`):** `etalon-train/Cargo.toml`, `Aether/refract/Cargo.toml`, `qap-format-core/Cargo.toml`, and `anvil-core/Cargo.toml` pass automated manifest lint (`0` upward `qualia-*`/`synth-*` dependencies; `cargo tree --duplicate` reports `0` duplicate ecosystem crates).
- [ ] **Gate 03 — Single Authoritative ABI Headers (`ADV-07`, `ADV-08`, `ADV-10`):** Unified `256 B` `TrainControlUniforms` + `64 B` `PolarExpressLut64` + `64 B` `ForgeAutogradTapeEntry` (`bits 0..=19` locked) + disjoint `u8` `HostResidencySlot::flags` compile cleanly under `#![no_std]` on `x86_64`, `aarch64`, and `wasm32` with `offset_of!` assertions.
- [ ] **Gate 04 — Unified 8-Region `EtalonDeviceArena` & `40,960 B` Ring Alignment (`ADV-09`, `ADV-12`, `ADV-18`):** `u32` `slot_page_table` active; Region `R7` (`SanctuaryWritableRegion`, `<= 240 MiB` contiguous tail) verified `< 1.0 ms` single-memset scrub; Region `R4` `O-LoRA` slots colored to `r_max`; `AnvilPinnedRing` payload slots aligned to `40,960 B` (`% 256 == % 4096 == 0`).
- [ ] **Gate 05 — Single-Owner Module Tree & `< 500` LOC Split (`ADV-11`, `ADV-24`):** `p64_residency.rs` (`474`L) and `synth-p64-forge/src/forge.rs` (`453`L) decomposed into `< 400`-LOC directory modules; `#![deny(clippy::large_stack_arrays)]` (`16 KiB` cap, `ADV-20`) enabled across `etalon-wgsl-forge`, `etalon-forge`, and `etalon-train`.
- [ ] **Gate 06 — Numerical & Statistical Correctness Guards (`ADV-13`..`ADV-16`, `ADV-19`):** `G3`-deferred master-weight writeback active for `A > 1` / WDDM slices; exact `#[no_grad]` rank-0 `Rho-1` NLL + 4-block prefix-sum Matryoshka active; `SonicRoundingMode::PadUpDroplessExact` enforced on `Tier V2` & `RLVR`; compile-time `TAPE_FLAG_DP_CSPRNG_NOISE` post-processing & mutual-exclusion gates active.
- [ ] **Gate 07 — `W2-CORE` Zero-Python Scope Discipline (`ADV-22`, `ADV-23`):** `task-registry.json` gates `vendor/colab/synth_forge_train.py` (`1,468` LOC) deletion + `.qar` evidentiary archival strictly on `W2-CORE` + `W2-RLVR-CORE` without waiting on `W3`–`W5` Tier-B research kernels.
- [ ] **Gate 08 — Licensing & Human-Rights Vocabulary Hygiene:** `synth-audit` confirms `Copyright (c) 2026–2027 Timothy Charles Holborn` (`CC BY-NC-ND 4.0`) headers, `NaturalPerson.is_slashable() == false`, `USD 0` `BlindedHumanitarianCredential` offline natural-person exemption, zero `owl:Thing` on living beings, and strictly `0` banned terminology occurrences.

---

**Navigation:** [← Volume 06: Federated, PoUW & Sanctuary Strategy](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/06-federated-pouw-zkml-and-sanctuary-privacy-strategy.md) | [← Volume 00: Workspace & ABI Ground Truth](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/strategy/00-workspace-crate-and-abi-ground-truth.md) | [Master Spec v2.0](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/QualiaDB-Etalon-Prism-Differentiable-Neuro-Symbolic-Training-Specification-v2.md) | [Dossier Hub (`1,050` Ideas)](file:///c:/github/qualiaDB/docs/plans/differentiable-neuro-symbolic-training-2027-01-02/dossier/README.md)
