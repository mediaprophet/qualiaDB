# Volume 03: Decentralised Hot-Swappable Mixture-of-Specialists (`DMoS`), Multi-Adapter PEFT & Zero-Copy Binary I/O Strategy (`D07`, `D13`, `D21`)

**Navigation:** [← Volume 00: Workspace Crate & ABI Ground Truth](00-workspace-crate-and-abi-ground-truth.md) | [Master Spec v2.0](../QualiaDB-Etalon-Prism-Differentiable-Neuro-Symbolic-Training-Specification-v2.md) | [D07 PEFT Dossier](../dossier/domains/d07-multi-adapter-peft-orthogonal-subspaces-merging.md) | [D13 Binary I/O Dossier](../dossier/domains/d13-zero-copy-binary-io-tokenization-graph-sampling.md) | [D21 DMoS Dossier](../dossier/domains/d21-decentralised-composable-hotswappable-dmos.md)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [LinkedIn](https://www.linkedin.com/in/ubiquitous/) | `timothy.holborn@gmail.com`  
> **License:** Creative Commons Attribution-NonCommercial-NoDerivatives 4.0 International ([CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode)), honoring the moral and material interests of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)), human dignity, human agency, natural-person freedom (`USD 0` offline natural-person access), sanctuary / selfhood custody, and Permissive Commons governance. *(Target commercial transition instruments `PC-PAYDOWN-1.0`, `qlic:P64SpecialistRemunerationPolicy`, and `qlic:HealthCommonsOpenMedicinePolicy` remain in development at [`mediaprophet/license`](https://github.com/mediaprophet/license) while repositories remain governed strictly by `CC BY-NC-ND 4.0`.)*

---

## Executive Architectural Summary

Conventional datacenter Mixture-of-Experts (`MoE`) systems co-train `64–256` experts inside an indivisible `40–400 GB` checkpoint bound to one centrally trained router, serialize checkpoints through `CWE-502`-vulnerable Python `pickle` files (`*_trunk_basis.pt`), stream training batches through GIL-bound `DataLoader` multiprocessing pipes, and destroy captured CUDA Graphs (`CUgraphExec`) whenever an adapter is loaded or resized.

This volume specifies the complete, zero-PyTorch production engineering strategy across **Domain `D21` (`DMoS` Decentralised Specialists, `39/50` actionable)**, **Domain `D07` (Multi-Adapter Orthogonal PEFT & Merging, `36/50` actionable)**, and **Domain `D13` (Zero-Copy Binary I/O, Pickle-Free Codecs & `Q42LEX`/`BLT-D` Tokenization, `36/50` actionable)** — uniting **`111` actionable techniques** across `etalon`, `anvil`, `qualiaDB`, `qap-compiler`, and `synth` without altering a single byte of any frozen `#[repr(C)]` wire ABI or touching a single line of `etalon/prism`:

1. **Zero-Break `16 KiB` Fixed-Frame `DMoS` Paging & `< 1.5 ms` Matryoshka `LoD 3 → LoD 0` Streaming (`Rank #07`):** Pre-carves `16,384 B`-aligned physical frames in `EtalonDeviceArena` indexed by `slot_page_table` and `active_specialist_mask`. Hot-swapping a `Tier S1` (`2–48 MiB` `O-LoRA`) or `Tier S2` (`15–300 MiB` micro-specialist) streams `LoD 3` (`~15 MiB` or `r = 8`) in **`0.45–1.20 ms`** over PCIe 4.0 while `LoD 2..0` stream asynchronously — executing **`0` `cuMemAlloc` calls and `0` `CUgraphExec` recaptures**.
2. **Zero-Retrain `P64RoutingSignature` (`4 KiB` Compact / `16 KiB` Full) + `Gate 6` Calibration (`Rank #12`, `Rank #43`):** Combines `512-bit` positive & negative-exclusion `Q42LEX` bloom filters, *Arrow* top-$r_s$ right-singular subspace vectors, `< 4 KiB` (`3,456 B`) `PHATGOOSE` post-hoc sigmoid self-gates, and calibrated Mahalanobis + Energy OOD abstention bounds signed under `ML-DSA-65`, staged by `AnvilP64ResidencyScheduler` (`2,500 ms` 3D velocity-cone lookahead + `W-TinyLFU` `512 B` L1 sketch + sticky dwell hysteresis).
3. **Cross-Backbone `152 B` `SymbolicBusFrame` Collaboration, `< 1 ms` Sanctuary Duress Wipe & Gate-Mass Recoupment (`Rank #27`):** Decouples heterogeneous `Tier S2` micro-models (`QualiaMicroP64` ↔ `Qwen4` ↔ `Gemma4`) during `Live10dSimulation` and `FieldCaptureAndMobile`, routes deductive sub-tasks to `0-param` `Tier S3` `.q42` `SlgArena` instruments, wipes `SLOT_FLAG_SANCTUARY` personal page frames in **`< 1.0 ms`** on exit or duress PIN without interrupting Commons specialists, and attributes exact integer-bps `SpecialistActivationSpan` recoupment.
4. **Roofline-Gated `K`-Cartridge `O-LoRA` + `LoRA+` + `rsLoRA` + `PiSSA`/`LoRA-GA` + `DoRA`/`RTOFT` + `VeRA` + `.p64b` Basis Slabs (`Rank #22`, `Rank #37`, `Rank #46`):** Enforces isolated `[K]` optimizer/clipping states, intra-cartridge low-rank `PCGrad` (`< 5 µs`/layer), and double-reorthogonalized `FP32` DGKS + Stiefel QR retraction guaranteed to pass `qualia-p64-trunks` `i128` `Q16.16` admission against 64B-aligned `P64BasisSlab` (`.p64b`) files (permanently retiring `*_trunk_basis.pt`).
5. **3-Tier Cross-Platform `AnvilIoPipeline`, `64 TiB` `.p64` Page Offsets & `Q42LEX` Path C2 / `BLT-D` Tokenization (`Rank #10`, `Rank #24`, `Rank #48`):** Extends `etalon-model-io::ModelLease` from Windows-NTFS-only to POSIX (`Linux`/`macOS`/`Colab`), schedules `40,960 B` `lz4_flex` `.q42` `QualiaSuperBlock`s via `MariusGNN` `BETA` cyclic partition buffering (`3×–6×` fewer NVMe reads) + `0 B` RAM 4-round Feistel shuffling + `NQuinSchemaTag` disambiguation, scales `.p64` single-file capacity from `4 GiB → 64 TiB` via `P64_FLAG_PAGE_INDEXED_OFFSETS`, and cuts LM-head FLOPs/VRAM by `60%–75%` via `Q42LEX` Path C2 pruning while preserving Indigenous oral BCP-47 mother tongues via `BLT-D` entropy-patched byte slabs.

---

## 1. Live Codebase & Frozen `#[repr(C)]` ABI Ground-Truth Inventory

Direct file-and-line inspection across `qualiaDB`, `etalon`, `anvil`, `qap-compiler`, and `synth` on branch `0.0.41.8` establishes the exact binary layout of every frozen struct, what is already operational today, and the exact non-breaking extension points used by this strategy.

### 1.1 Master Frozen `#[repr(C)]` ABI Audit Ledger

| Struct / Container | Owning Crate & Live File | Exact Size & Alignment | Magic & Version | Verified Byte-Offset Map (`offset_of!`) | Live Status vs. Required Non-Breaking Extension |
| :--- | :--- | :--- | :--- | :--- | :--- |
| **`P64WeightHeader`** | `etalon-model` (`src/p64/layout.rs:178`, re-exported by `qualia-core-db/src/q42/p64_weight/layout.rs:3`) | **`64 B`**, `#[repr(C, align(64))]` | `*b"p64\0"`, `v4` (`u16`) | `[0..4)` `magic`, `[4..6)` `version`, `[6..8)` `flags`, `[8..12)` `role_table_offset`, `[12..16)` `tensor_table_offset`, `[16..20)` `tokenizer_offset`, `[20..24)` `hparams_offset`, `[24..28)` `string_table_offset`, `[28..32)` `checksum_offset`, `[32..36)` `manifold_table_offset`, `[36..40)` `tensor_count`, `[40..44)` `page_size`, `[44..64)` `reserved: [u8; 20]` | **Frozen `64 B` preserved.** Bits `0..=6` of `flags` are live; bits `7..=15` are free. Add `P64_FLAG_PAGE_INDEXED_OFFSETS = 1 << 7` (`64 TiB`, mutually exclusive with `P64_FLAG_LAYER_PACK = 1 << 5`) and `P64_FLAG_ROUTING_SIG_PAGE = 1 << 8` (`reserved[0..4]` = `routing_sig_page_idx: u32`, `reserved[4..8]` = `routing_sig_byte_len: u32`). |
| **`P64TensorEntry`** | `etalon-model` (`src/p64/layout.rs:201`) | **`64 B`**, `#[repr(C, align(64))]` | N/A (directory row) | `[0..4)` `name_offset`, `[4..6)` `role_id`, `[6..8)` `dtype`, `[8..12)` `manifold_idx`, `[12..16)` `rank`, `[16..32)` `dimensions: [u32; 4]`, `[32..36)` `blob_offset: u32`, `[36..40)` `blob_size: u32`, `[40..48)` `source_offset: u64`, `[48..56)` `source_name_hash: u64`, `[56..58)` `alt_dtype: u16`, `[58..60)` `precision_views_mask: u16`, `[60..64)` `alt_blob_offset: u32` | **Frozen `64 B` preserved.** When `P64_FLAG_PAGE_INDEXED_OFFSETS` is set in `P64WeightHeader::flags`, `blob_offset` and `alt_blob_offset` scale by `header.page_size as u64` (`16 KiB` default → `64 TiB` ceiling). Add `O-LoRA`/`DoRA`/`VeRA` role IDs `0x30..=0x37`. |
| **`P64LayerScheduleEntry`** | `etalon-model` (`src/p64/layout.rs:119`) | **`64 B`**, `#[repr(C, align(64))]` | N/A (schedule row) | `[0..4)` `layer: u32`, `[4..8)` `blob_begin: u32`, `[8..12)` `blob_end: u32`, `[12..14)` `tensor_count: u16`, `[14..16)` `roles_mask: u16`, `[16..64)` `reserved: [u8; 48]` | **Frozen `64 B` preserved.** `blob_begin` and `blob_end` scale by `header.page_size as u64` under `P64_FLAG_PAGE_INDEXED_OFFSETS`. |
| **`P64CartridgeManifestHeader`** | `qualia-p64-runtime` (`src/lib.rs:208`) | **`224 B`**, `#[repr(C, align(8))]` | `*b"P64M"`, `v5` (`u16`) | `[0..4)` `magic`, `[4..6)` `version`, `[6)` `modality`, `[7)` `host_arch`, `[8)` `has_host_backbone`, `[9)` `active_param_tier`, `[10..12)` `flags: u16`, `[12..16)` `reserved0: u32`, `[16..24)` `cartridge_uri_qhash`, `[24..56)` `cartridge_sha256`, `[56..88)` `host_backbone_sha256`, `[88..120)` `matryoshka_lod_offsets: [u64; 4]`, `[120..152)` `cbor_ld_knowledge_q42_sha256`, `[152..184)` `shacl_n3_rules_q42_sha256`, `[184..192)` `forge_energy_mwh`, `[192..224)` `issuer_pk_digest` | **Frozen `224 B` preserved.** Live `validate_manifest_header` (`lib.rs:232`) currently rejects `flags != 0`. Replace hard `flags != 0` check with `(header.flags & !P64M_V5_KNOWN_FLAGS_MASK) != 0`, unlocking `P64M_FLAG_HAS_ROUTING_SIG`, `P64M_FLAG_GATE6_CALIBRATED`, `P64M_FLAG_SANCTUARY_LOCAL_ONLY`, `P64M_FLAG_VERA_PHILOX`, and `P64M_FLAG_DORA_EPILOGUE` while keeping `flags == 0` 100% valid. |
| **`SymbolicBusFrame`** | `qualia-p64-runtime` (`src/lib.rs:304`) | **`152 B`**, `#[repr(C, align(8))]` | N/A (`frame_kind: 1..=4`) | `[0..48)` `nquin_bytes: [u8; 48]`, `[48..80)` `vibe_ast_diff_digest: [u8; 32]`, `[80..144)` `cue_bytes: [u8; 64]`, `[144)` `source_host_arch`, `[145)` `target_host_arch`, `[146)` `frame_kind`, `[147..152)` `reserved_pad: [u8; 5]` | **Frozen `152 B` preserved.** Add `SymbolicBusRing<const N: usize>` lock-free SPSC/MPMC zero-heap dispatcher and `SymbolicFrameKind::SemanticInstrumentQuery = 5` / `SemanticInstrumentProof = 6` (`from_u8` extension, `reserved_pad == [0; 5]` invariant retained). |
| **`InstanceState64` & `ActiveCue64`** | `qualia-p64-runtime` (`src/lib.rs:107, 127`) | **`64 B`** each, `#[repr(C, align(64))]` | N/A | `InstanceState64`: `[0..8)` `entity_nquin_id`, `[8..10)` `kinematic_regime`, `[10)` `active_lod_tier`, `[11)` `state_flags`, `[12..20)` `vigilance_arousal_f16`, `[20..32)` `physiological_state_f16`, `[32..64)` `recurrent_digest`. `ActiveCue64`: `[0..8)` `source_entity_id`, `[8..12)` `valid_horizon_ms`, `[12..14)` `target_posture_id`, `[14..16)` `cue_flags`, `[16..24)` `acoustic_call_uri_hash`, `[24..40)` `locomotion_vector_q16: [i32; 4]`, `[40..64)` `reserved: [u8; 24]` | **Frozen `64 B` preserved.** Wired directly to Stage-B `(InstanceState64 -> ActiveCue64)` micro-MLP trainer and `EthologyMobScheduler` (`Rational60HzClock`, `16,666 + 40/60 µs`). |
| **`HostResidencySlot` & `MatryoshkaPrefetchPlan`** | `anvil-core` (`src/p64_residency.rs:76, 111`) | **`64 B`** & **`32 B`**, `#[repr(C)]` (`align = 8`) | N/A | `HostResidencySlot`: `[0..8)` `slot_id`, `[8..16)` `byte_len`, `[16..48)` `lod_offsets: [u64; 4]`, `[48)` `kind`, `[49)` `tier`, `[50)` `current_lod`, `[51)` `target_lod`, `[52)` `flags`, `[53)` `last_phase`, `[54..56)` `_pad`, `[56..64)` `_reserved`. `MatryoshkaPrefetchPlan`: `[0..8)` `start_offset`, `[8..16)` `slice_len`, `[16..20)` `projected_distance_mm`, `[20..24)` `lookahead_ms`, `[24)` `recommended_lod`, `[25)` `requires_nvme_prefetch`, `[26..32)` `_pad` | **Frozen `64 B` & `32 B` preserved.** Bits `2..=5` of `flags: u8` (`0..1` live: `SLOT_FLAG_ACTIVE`, `SLOT_FLAG_WARM_RETAINABLE`) add `SLOT_FLAG_SANCTUARY = 1 << 2`, `SLOT_FLAG_DMA_INFLIGHT = 1 << 3`, `SLOT_FLAG_LOD3_PINNED = 1 << 4`, `SLOT_FLAG_STICKY_DWELL = 1 << 5`. Fix active LoD byte charging + add zero-heap `W-TinyLFU` & hysteresis sidecar arrays inside `AnvilP64ResidencyScheduler`. |
| **`OrthogonalBasisDescriptor` & `SeedEpisodeMeta`** | `qualia-p64-trunks` (`src/lib.rs:116, 73`) | **`80 B`** & **`48 B`**, `#[repr(C, align(8))]` | Domain-tagged SHA-256 | `OrthogonalBasisDescriptor`: `[0)` `host_arch`, `[1..4)` `reserved0`, `[4..8)` `rank_r`, `[8..12)` `hidden_dim`, `[12..16)` `reserved1`, `[16..48)` `basis_sha256`, `[48..80)` `corpus_root_sha256` | **Frozen `80 B` & `48 B` preserved.** `basis_sha256` binds directly to the new 64B-aligned `.p64b` (`P64BasisSlab`) container verified by `verify::check_lora_orthogonality` (`i128` `Q32.32`). |
| **`P64InvocationReceipt`** | `qualia-p64-remuneration` (`src/receipt.rs:58`) | **`3,496 B`**, `#[repr(C, align(8))]` | `ML-DSA-65` (`3,309 B` sig) | `[0..32)` `cartridge_sha256`, `[32..64)` `issuer_pk_digest`, `[64..80)` `obligation_due: LeU128`, `[80..144)` `pool_splits: [LeU128; 4]`, `[144..152)` `u_p64`, `[152..160)` `u_q42`, `[160..168)` `epoch`, `[168..176)` `nonce`, `[176)` `host_tier_id`, `[177)` `recoupment_phase`, `[178..180)` `flags`, `[180..184)` `reserved_pad`, `[184..3493)` `mldsa_sig`, `[3493..3496)` `trailing_pad` | **Frozen `3,496 B` preserved.** Add `DmosActivationBatchAttributor` normalizing multi-slot gate mass into per-cartridge `SpecialistActivationSpan` slices (`sum_k alpha_k_bps <= 10_000`) feeding each specialist's `CartridgeRecoupmentLedger`. |
| **`Q42VolumeHeader` & `QualiaSuperBlock`** | `qualia-core-db` (`src/q42/q42_volume.rs:146`, `src/lib.rs:1085`) | **`256 B`** (`packed`) & **`40,960 B`** (`align(4096)`) | `*b"Q42\0"`, `v3`/`v4` | `Q42VolumeHeader` (`256 B`): `magic`, `version`, `flags` (`FLAG_BLOCKS_LZ4 = 0x0001`, `FLAG_PERMISSIVE_COMMONS = 0x0020`, `FLAG_SANCTUARY = 0x0040`), `lex/bidx/block_dir/data` ranges, `merkle_root`, DID offsets, `_reserved: [u8; 80]`. `QualiaSuperBlock` (`40,960 B`): `[0..160)` header + `[160..40960)` `850 × 48 B` `NQuin` | **Frozen `256 B` & `40,960 B` preserved.** `AnvilIoPipeline` enforces `FLAG_SANCTUARY` fail-closed preflight, strips the `160 B` header into `128 B`-aligned `850 × 48 B` `NQuinWire` DMA slabs, and tags every ring slot with `NQuinSchemaTag`. |
| **`QBDL` v1 (`.hmc`) vs. `HMC1` (`hmc-kit`)** | `qualia-core-db` (`src/bundle/format.rs:41`) vs. `hmc-kit` | **`64 B` header**, `64 B` or **`4,096 B`** entry align (`BUNDLE_FLAG_PAGE_ALIGN_4096 = 0x0001`) | `*b"QBDL"`, `v1` | `[0..4)` `magic`, `[4..6)` `version`, `[6..8)` `flags`, `[8..12)` `entry_count`, `[12..20)` `index_offset`, `[20..28)` `index_length`, `[28..36)` `total_length`, `[36..40)` `crc32c`, `[40..64)` `reserved` | **Frozen `64 B` header & `4,096 B` alignment preserved.** `AnvilIoPipeline` Tier IO-2 streams `QBDL` v1 (`BUNDLE_FLAG_PAGE_ALIGN_4096`) via `io_uring`/`IoRing`; `hmc-kit` (`65,536 B` cap) is never used for `.p64` streaming (`D13-40`). |
| **`.qap` (`QAP\0` v1) & `.qar` (`QAR\0` v1)** | `qap-format-core` (`src/lib.rs:28, 41`) | **`64 B` header**, **`64 B`** entry align (`QAP_ENTRY_ALIGN = 64`) | `*b"QAP\0"` / `*b"QAR\0"`, `v1` | `[0..4)` `magic`, `[4..6)` `version`, `[6..8)` `flags`, `[8..12)` `entry_count`, `[12..20)` `index_offset`, `[20..28)` `index_length`, `[28..36)` `total_length`, `[36..40)` `crc32c`, `[40..64)` `digest_prefix` | **Frozen `64 B` alignment & `QECP-87` (`Ed25519 + ML-DSA-87`) envelope preserved.** Enforces `sanctuary://qap/staging/collected` (`collect != activate`) quarantine prior to `DMoS` router registration. |

### 1.2 Critical Codebase Discrepancies Uncovered During Live Inspection

1. **`etalon-model-io::ModelLease` Is Currently Windows-NTFS-Only (`#[cfg(windows)]`):**
   In [`etalon-model-io/src/lease/backing.rs`](file:///c:/github/etalon/crates/etalon-model-io/src/lease/backing.rs#L68-L73), `ModelLease::open` returns `Err(LeaseError::UnsupportedPlatform)` on all non-Windows targets (`Linux`, `macOS`, `Colab` VMs), and [`etalon-model-io/Cargo.toml`](file:///c:/github/etalon/crates/etalon-model-io/Cargo.toml#L15-L17) gates `memmap2` behind `[target.'cfg(windows)'.dependencies]`. Wave `W1` MUST add `lease/platform_unix.rs` (`#[cfg(unix)]`) implementing read-only descriptor verification (`open` with `O_RDONLY | O_CLOEXEC`, `fstat` regular-file check, `fstatfs` local-filesystem / explicit `ColabReadOnlyMount` policy, `memmap2::Mmap`, and chunked 64 KiB SHA-256 verification) while keeping Windows NTFS `NtQueryVolumeInformationFile` + `FILE_SHARE_READ` write-exclusion intact.
2. **Three Distinct 48-Byte `NQuin` Layouts & Three Distinct `q_hash` Functions Across Crates:**
   Live inspection revealed three incompatible 48-byte `#[repr(C)]` quin structs and three distinct 64-bit hash functions:
   - `qualia_core_types::NQuin` ([`qualia-core-types/src/lib.rs:95`](file:///c:/github/qualiaDB/crates/qualia-core-types/src/lib.rs#L95-L110)) & `etalon_nquin::NQuinWire` ([`etalon-nquin/src/layout.rs:7`](file:///c:/github/etalon/crates/etalon-nquin/src/layout.rs#L7-L15)): `[subject, predicate, object, context, metadata, parity]` where `parity = subject ^ predicate ^ object ^ context ^ metadata` and `q_hash` is **60-bit FNV-1a** (`& 0x0FFF_FFFF_FFFF_FFFF`).
   - `qualia_vault::NQuin` ([`qualia-vault/src/abi.rs:157`](file:///c:/github/qualiaDB/crates/qualia-vault/src/abi.rs#L157-L172)): `[subject_id, predicate_id, object_id, graph_context_id, temporal_epoch, flags_and_tier]` (used inside `SymbolicBusFrame` and `qualia-p64-trunks`), where `qualia_vault::q_hash` is **64-bit domain-separated BLAKE3** (`b"qualia-vault/q42lex/v1\0"`).
   - `qap_format_core::NQuin48` ([`qap-format-core/src/lib.rs:64`](file:///c:/github/qap-compiler/crates/qap-format-core/src/lib.rs#L64-L98)): `[subject, predicate, object, graph_context, temporal_epoch, parity_and_flags]` with rotated XOR `| 0x4200_0000_0000_0000` and FNV-1a folded `h ^ (h >> 31)`.
   Passing a `qualia_vault::NQuin` slab into a 5-field XOR GPU parity sieve fails 100% of records (`D13-46`). Section 4.2 introduces mandatory **`NQuinSchemaTag`** + **`QHashDomainTag`** inside every `AnvilPinnedRing` slab header.
3. **`AnvilP64ResidencyScheduler` Full-Byte Charging vs. Progressive Matryoshka `LoD 3` Residency:**
   In [`anvil-core/src/p64_residency.rs:251`](file:///c:/github/anvil/crates/anvil-core/src/p64_residency.rs#L251-L306), `used_bytes_in_tier` and `mount_slot` charge `slot.byte_len` (`~300 MiB` `LoD 0`) immediately upon mounting into `HotDeviceVram`, even though `current_lod` initializes to `3` (`lod_offsets[0]`, `~15 MiB`)! Section 2.2 adds `resident_bytes_for_lod(&HostResidencySlot) -> u64` (`lod_offsets[(3 - current_lod) as usize]`) so `HotDeviceVram` admission and graceful `LoD 0 → LoD 3` pressure demotion account for exact resident page frames (`20×` higher `LoD 3` specialist concurrency within the same `6 GiB` / `8 GiB` field budget).
4. **`etalon-model` Zero-PQC Dependency Boundary (`etalon-model/Cargo.toml`):**
   `etalon-model` carries zero cryptographic dependencies (`default = []` is `#![no_std]` + `alloc` with clean-room `crc32c`). Therefore, `etalon-model` owns the `#![no_std]` `.p64b` (`P64BasisSlab`) binary layout, bounds/CRC-32C validation, and a zero-dependency `BasisSignatureVerifier` trait, while `qualia-p64-trunks` and `qualia-p64-runtime` (which already link `ml-dsa = "0.1.3"` and `blake3 = "1.8.3"`) supply the concrete `ML-DSA-65` signer and pinned-key verifier.

---

## 2. End-to-End `DMoS` Architecture & Zero-Retrain Routing Strategy (`D21`)

```mermaid
flowchart TD
    QCDN["Q-CDN / .qap Bundle (QECP-87 Verified) -> sanctuary://qap/staging/collected (collect != activate)"]
    STEWARD["Natural-Person Steward Explicit Activation + ML-DSA-65 P64M v5 & P64RoutingSignature Verify"]
    L1["Level-1 Coarse Router: AnvilP64ResidencyScheduler (2.5s 3D Velocity Cone + 512b Q42LEX Bloom + W-TinyLFU + 2.5s Sticky Dwell)"]
    S3["Tier S3: 0-Param .q42 SemanticInstrument (42 MiB SlgArena Deductive Dispatch — 0 Neural VRAM)"]
    DMA["Async prefetch_stream Pinned DMA: LoD 3 (~15 MiB / r=8 in < 1.5 ms) -> Background LoD 2..0 Upgrade"]
    ARENA["EtalonDeviceArena Fixed 16 KiB Frame Pool (slot_page_table + active_specialist_mask — 0 cuMemAlloc, 0 CUgraphExec Recapture)"]
    L2["Level-2 Warp-Resident Fine Router (< 5 us in VRAM): Arrow Top-r_s SVD + < 4 KiB PHATGOOSE Self-Gate + Mahalanobis/Energy OOD"]
    EXEC["Tier S1 Segmented Paged O-LoRA GEMM (CaraServe/S-LoRA) || Tier S2 Standalone Micro-Model (152B SymbolicBusFrame)"]
    ATTR["Device Gate-Mass Accumulator -> SpecialistActivationSpan (10,000 bps Pool) || < 1 ms SLOT_FLAG_SANCTUARY Duress Wipe"]

    QCDN --> STEWARD
    STEWARD --> L1
    L1 -->|"Statutory / QUDT / Taxonomic"| S3
    L1 -->|"ColdNvmeMmap -> WarmHostRamMmap -> HotDeviceVram"| DMA
    DMA --> ARENA
    ARENA --> L2
    L2 -->|"In-Distribution Top-k (k in 1..3)"| EXEC
    L2 -->|"All-Slot OOD Abstention"| S3
    EXEC --> ATTR
```

### 2.1 Exact Binary Schema (`#[repr(C)]`) for `P64RoutingSignature` (`4 KiB` Compact / `16 KiB` Full)

Every `DMoS`-enabled `.p64` specialist embeds a cache-line-aligned (`64 B`) and page-aligned (`4,096 B` compact or `16,384 B` full = **1 standard `16 KiB` `.p64` page**) **`P64RoutingSignature`** block signed deterministically under FIPS 204 `ML-DSA-65` (`3,309 B` signature) with domain separation `b"qualia-p64-runtime/routing-signature/v1"`.

To preserve the frozen `224 B` `P64CartridgeManifestHeader` and `64 B` `P64WeightHeader` ABIs:
- In `qualia-p64-runtime`, `P64CartridgeManifestHeader::flags` defines `pub const P64M_FLAG_HAS_ROUTING_SIG: u16 = 1 << 0;` and `pub const P64M_FLAG_GATE6_CALIBRATED: u16 = 1 << 2;`.
- In `etalon-model`, `P64WeightHeader::flags` defines `pub const P64_FLAG_ROUTING_SIG_PAGE: u16 = 1 << 8;`, encoding the `16 KiB`-aligned page index in `P64WeightHeader::reserved[0..4]` (`u32` LE) and exact byte length (`4,096`, `8,192`, or `16,384`) in `P64WeightHeader::reserved[4..8]` (`u32` LE).

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.
#![no_std]

use core::mem::{align_of, offset_of, size_of};

pub const P64_ROUTING_SIG_MAGIC: [u8; 4] = *b"P64R";
pub const P64_ROUTING_SIG_VERSION: u16 = 1;
pub const P64_ROUTING_SIG_MLDSA_CTX: &[u8] = b"qualia-p64-runtime/routing-signature/v1";
pub const P64_ROUTING_SIG_DIGEST_DOMAIN: &[u8] = b"qualia-p64-runtime/routing-sig-digest/v1\0";

pub const P64_ROUTING_SIG_COMPACT_BYTES: usize = 4_096;   // 4 KiB (Tier S2 / H1 mobile)
pub const P64_ROUTING_SIG_FULL_BYTES: usize = 16_384;     // 16 KiB (1 .p64 page, Tier S1 d<=4096)
pub const P64_PHATGOOSE_MAX_BYTES: usize = 3_456;         // Strictly < 4 KiB (4,096 B)

/// 256-byte (4 x 64B cache lines) header for `P64RoutingSignature`.
/// Zero raw `bool` or `u128` fields; mmap-safe across x86_64, aarch64, wasm32, and GPU UBO/SSBO.
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct P64RoutingSignatureHeader {
    pub magic: [u8; 4],                          // [0..4)   *b"P64R"
    pub version: u16,                            // [4..6)   1
    pub total_bytes_4k_units: u8,                // [6..7)   1 (4 KiB), 2 (8 KiB), or 4 (16 KiB)
    pub host_arch: u8,                           // [7..8)   HostFamilyArch (1..=4)
    pub d_model: u16,                            // [8..10)  e.g. 4096 (Qwen4), 3584 (Gemma4), 768 (Micro)
    pub arrow_rank_rs: u8,                       // [10..11) Top-r_s SVD vectors (1..=4)
    pub arrow_quant_kind: u8,                    // [11..12) 1 = Int8SymPerVec, 2 = Fp16
    pub phatgoose_tap_count: u8,                 // [12..13) Number of gated layer groups (1..=16)
    pub qhash_domain_tag: u8,                    // [13..14) 1 = CoreFnv60, 2 = VaultBlake3_64
    pub routing_flags: u16,                      // [14..16) bit 0: Gate6Calibrated, bit 1: HasNegMask, bit 2: SanctuaryLocal
    pub cartridge_uri_qhash: u64,                // [16..24) Must match P64CartridgeManifestHeader::cartridge_uri_qhash
    pub cartridge_sha256: [u8; 32],              // [24..56) Must match P64CartridgeManifestHeader::cartridge_sha256
    pub issuer_pk_digest: [u8; 32],              // [56..88) Must match P64CartridgeManifestHeader::issuer_pk_digest
    /// 512-bit (8 x u64) k=4 register-resident positive Q42LEX predicate/class bloom filter (D21-20).
    pub q42lex_positive_bloom: [u64; 8],         // [88..152)
    /// 512-bit (8 x u64) signed negative-domain exclusion mask rejecting out-of-scope namespaces (D21-36).
    pub q42lex_negative_exclusion_bloom: [u64; 8], // [152..216)
    /// Exact 64B-aligned byte offsets within this P64RoutingSignature block:
    pub arrow_subspace_offset: u16,              // [216..218) 256
    pub mahalanobis_stats_offset: u16,           // [218..220) e.g. 8512 (Full) / 512 (Compact)
    pub phatgoose_gate_offset: u16,              // [220..222) e.g. 9536 (Full) / 576 (Compact)
    pub trailer_sig_offset: u16,                 // [222..224) e.g. 12992 (Full) / 704 (Compact)
    /// Gate 6 calibrated OOD & norm-matching parameters (Q16.16 / Q15 fixed-point):
    pub ood_mahalanobis_max_q16: u32,            // [224..228) Max whitened squared distance tau_M
    pub ood_energy_floor_q16: i32,               // [228..232) Min negative free-energy floor tau_E
    pub platt_temperature_q16: u32,              // [232..236) Calibrated temperature T_k > 0
    pub unit_variance_gain_q16: u32,             // [236..240) Gate 6 output norm equalizer g_k
    pub phatgoose_bias_q16: i32,                 // [240..244) Sigmoid gate scalar bias b_k
    pub abstention_min_gate_q15: u16,            // [244..246) Minimum post-sigmoid confidence in [0..32767]
    pub max_top_k_blend: u8,                     // [246..247) 1..=3
    pub reserved_pad: [u8; 9],                   // [247..256) Must be all-zero (fail-closed)
}

/// 3,392-byte (53 x 64B cache lines) cryptographic signature trailer at `trailer_sig_offset`.
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct P64RoutingSignatureTrailer {
    pub payload_blake3: [u8; 32],                // [0..32)    BLAKE3 over [0..trailer_sig_offset)
    pub mldsa65_sig: [u8; 3_309],                // [32..3341) FIPS 204 ML-DSA-65 deterministic signature
    pub trailing_zero_pad: [u8; 51],             // [3341..3392) Zeroed padding to 64B boundary
}

const _: () = {
    assert!(size_of::<P64RoutingSignatureHeader>() == 256);
    assert!(align_of::<P64RoutingSignatureHeader>() == 64);
    assert!(offset_of!(P64RoutingSignatureHeader, q42lex_positive_bloom) == 88);
    assert!(offset_of!(P64RoutingSignatureHeader, q42lex_negative_exclusion_bloom) == 152);
    assert!(offset_of!(P64RoutingSignatureHeader, arrow_subspace_offset) == 216);
    assert!(offset_of!(P64RoutingSignatureHeader, ood_mahalanobis_max_q16) == 224);
    assert!(offset_of!(P64RoutingSignatureHeader, reserved_pad) == 247);
    assert!(size_of::<P64RoutingSignatureTrailer>() == 3_392);
    assert!(align_of::<P64RoutingSignatureTrailer>() == 64);
};
```

#### Exact Cache-Line-Aligned Byte Map (`4,096 B` Compact vs. `16,384 B` Full Profile)

| Section | `16,384 B` (`16 KiB` Full `Tier S1`, $d \le 4,096$) | `4,096 B` (`4 KiB` Compact `Tier S2` / `H1`) | Contents & Precision |
| :--- | :--- | :--- | :--- |
| **`Header`** | `[0 .. 256)` (`256 B`) | `[0 .. 256)` (`256 B`) | `P64RoutingSignatureHeader` (`512b` pos + `512b` neg `Q42LEX` bloom, OOD & Gate 6 scalars, SHA-256 bindings) |
| ***Arrow* SVD Prototypes** (`D21-02`) | `[256 .. 8,512)` (`8,256 B`) | `[256 .. 512)` (`256 B`) | Top-$r_s$ right singular vectors $V_{1..r_s}$ of $\Delta W = B_k A_k$: Full stores $r_s = 2 \times 4,096 \text{ B}$ `INT8` + `64 B` `FP32` scales; Compact stores $r_s = 1 \times 192 \text{ B}$ bottleneck projection + `64 B` scale |
| **Mahalanobis Centroid** (`D21-04`) | `[8,512 .. 9,536)` (`1,024 B`) | `[512 .. 576)` (`64 B`) | Pooled feature centroid $\mu_k$ + inverse standard deviation $\sigma_k^{-1}$ (`256` dims in `FP16` = `1,024 B`; `16` principal dims in `FP16` = `64 B`) |
| **`PHATGOOSE` Self-Gate** (`D21-03`) | `[9,536 .. 12,992)` (**`3,456 B` `< 4 KiB`**) | `[576 .. 704)` (`128 B`) | Author-trained post-hoc sigmoid token self-gate $v_k$ (`INT8` block-scaled across up to `3,392` dims + `64 B` scales, strictly `< 4,096 B`) |
| **`ML-DSA-65` Trailer** (`D21-29`) | `[12,992 .. 16,384)` (`3,392 B`) | `[704 .. 4,096)` (`3,392 B`) | `P64RoutingSignatureTrailer` (`32 B` BLAKE3 + `3,309 B` `ML-DSA-65` + `51 B` zero pad) |

**Fail-Closed Mount Verification (`D21-19`, `D21-29`, `D21-48`):**
1. Any `.qap` or `.p64` downloaded over `Q-CDN` lands inside `sanctuary://qap/staging/collected` (`collect != activate`). Auto-registration into `AnvilP64ResidencyScheduler` on network receipt is **forbidden at compile time** (`QuarantinedArtifact` state type cannot coerce to `ActivatedSpecialistLease` without a signed steward capability transition).
2. On mount, `qualia_p64_runtime::verify_p64_routing_signature` verifies constant-time equality `ct_eq_32(&sig_hdr.cartridge_sha256, &manifest_hdr.cartridge_sha256)`, `ct_eq_32(&sig_hdr.issuer_pk_digest, &manifest_hdr.issuer_pk_digest)`, `reserved_pad == [0; 9]`, `trailing_zero_pad == [0; 51]`, `platt_temperature_q16 > 0`, and the `ML-DSA-65` signature under `issuer_vk` before copying `[0 .. trailer_sig_offset)` into the device L2-resident signature slab.

---

### 2.2 Two-Level Zero-Retrain Routing Pipeline (`AnvilP64ResidencyScheduler` → Warp-Resident Scoring)

#### Level-1 Coarse Host Prefetch & `W-TinyLFU` Admission (`anvil-core::p64_residency`)
Level-1 narrows thousands of cold `Q-CDN` / local NVMe cartridges down to $K \le 16$ `HotDeviceVram` slots at `60 Hz` frame or prompt boundaries (`64 × 64 B = 4 KiB` slot table fits 100% in CPU L1d cache, `D21-38`):

1. **512-Bit `Q42LEX` Positive & Negative-Exclusion Bloom Filter (`O(1)` ~4 ns/specialist, `D21-20`, `D21-36`):**
   - Given active `.q42` workspace predicates, `.vibe` `using` namespaces, and Place graph class hashes, compute `query_bloom: [u64; 8]` (4 bit probes per 64-bit word via SplitMix64 double hashing).
   - **Hard Negative Exclusion:** If `(neg_mask & query_explicit_domain_bloom) != 0`, the specialist is immediately excluded (preventing generalist creative cartridges from mis-routing clinical, statutory, or `L6QuantumPhysics` queries).
   - **Positive Overlap Score:** `popcnt_overlap = sum_{w=0..7} (query_bloom[w] & pos_bloom[w]).count_ones()`.
2. **3D Velocity-Cone Spatial Lookahead (`MATRYOSHKA_LOOKAHEAD_MS = 2,500 ms`, `D21-09`):**
   - Extends `anvil_core::p64_residency::plan_matryoshka_prefetch` (`10,000 mm` `LoD 0`, `30,000 mm` `LoD 1`, `80,000 mm` `LoD 2`) from scalar closing speed to a 3D velocity-cone frustum test: given visitor pose $\mathbf{p}_0 \in \mathbb{Z}^3\text{ (mm)}$, velocity $\mathbf{v}\text{ (mm/s)}$, and angular yaw rate $\omega$, any Place-bound specialist whose `.10d`/`.q42` AABB intersects the `2,500 ms` swept cone receives a prefetch plan promoting `ColdNvmeMmap → WarmHostRamMmap → HotDeviceVram` (`LoD 3` first).
3. **`W-TinyLFU` Frequency-Recency Admission + `2,500 ms` Sticky Hysteresis + `LoD 3` Pinning (`D21-09`, `D21-24`, `D21-42`):**
   - Naive LRU ping-pongs catastrophically on alternating two-domain prompts. `AnvilP64ResidencyScheduler<MAX_SLOTS>` adds zero-heap sidecar state (leaving `HostResidencySlot` **unchanged at 64 B**):
     - `freq_sketch: [u8; 512]` (`1,024 × 4-bit` saturating Count-Min counters halved periodically every `8,192` events — `512 B` stack/struct footprint, zero heap!).
     - `sticky_until_ms: [u64; MAX_SLOTS]`: every newly promoted `HotDeviceVram` slot sets `sticky_until_ms[idx] = now_ms + MATRYOSHKA_LOOKAHEAD_MS` (`2,500 ms`). During its sticky window, a slot cannot be evicted by speculative prefetches (only by hard `Live10dSimulation` / `FieldCaptureAndMobile` phase caps or Sanctuary unmount).
     - **Two-Stage Graceful Demotion:** Under `HotDeviceVram` pressure, slots with `SLOT_FLAG_WARM_RETAINABLE` and `current_lod < 3` first demote **`LoD 0/1/2 → LoD 3`** (releasing `~285 MiB` of `16 KiB` frames while keeping the `~15 MiB` `LoD 3` prefix pinned in VRAM with `SLOT_FLAG_LOD3_PINNED`), evicting to `WarmHostRamMmap` only if a new victim has strictly higher `W-TinyLFU` sketch frequency (`freq(candidate) > freq(victim)`).

#### Level-2 Warp-Resident Intrinsic Scoring (`< 5 µs`, Zero PCIe Sync, `D21-02`, `D21-03`, `D21-04`, `D21-27`, `D21-50`)
Running router scoring on the CPU per token (`D21-50`, `REJECT_HINDERANCE`) adds `100–500 µs` PCIe round-trips. Instead, `EtalonDeviceArena` dedicates a static **`256 KiB` L2-pinned device slab** (`16 slots × 16 KiB`) holding the verified `P64RoutingSignature` payloads of all `HotDeviceVram` slots. One single-CTA / warp-cooperative kernel scores active slots against hidden/pooled representation $\mathbf{u}_t \in \mathbb{R}^d$ (`\hat{\mathbf{u}}_t = \mathbf{u}_t / (\|\mathbf{u}_t\|_2 + \epsilon)`):

1. ***Arrow* Linear Subspace Alignment (`Ostapenko et al., 2024`):**
   $$s_{\text{Arrow}}(\mathbf{u}_t, k) = \max_{j \in \{1..r_s\}} \left|\mathbf{v}_{k,j}^\top \hat{\mathbf{u}}_t\right|$$
   computed via `dp4a` / subgroup `INT8 × INT8` dot products + `__shfl_xor_sync` warp reduction.
2. **`PHATGOOSE` Post-Hoc Sigmoid Token Self-Gate (`Muqeeth et al., ICML 2024`):**
   $$g_{\text{PG}}(\mathbf{u}_t, k) = \sigma\!\left(\frac{\mathbf{w}_k^\top \hat{\mathbf{u}}_t + b_k}{T_k}\right)$$
   where $T_k > 0$ (`platt_temperature_q16`) is calibrated by `Gate 6`.
3. **Mahalanobis + Free-Energy Out-of-Distribution (OOD) Abstention Filter (`D21-04`, `D21-33`):**
   $$d_M^2(\mathbf{u}_t, k) = \sum_{m=1}^{d_M} \left(\frac{(P\mathbf{u}_t)_m - \mu_{k,m}}{\sigma_{k,m}}\right)^2, \qquad \operatorname{in\_dist}(k) \iff \Big(d_M^2(\mathbf{u}_t, k) \le \tau_{M,k}\Big) \wedge \Big(g_{\text{PG}}(\mathbf{u}_t, k) \ge \tau_{\text{gate},k}\Big)$$
4. **Entropy-Margin Adaptive Top-$k$ Composition ($k \in \{1, 2, 3\}$):**
   For slots passing `in_dist(k)`, combined score $c_k = g_{\text{PG}}(\mathbf{u}_t, k) \cdot s_{\text{Arrow}}(\mathbf{u}_t, k)$ is ranked across the $K \le 16$ lanes of a single warp. If top-1 margin $c_{(1)} - c_{(2)} \ge \Delta_{\text{solo}}$, only $k = 1$ specialist fires (saving $66\%$ adapter FLOPs); otherwise top-$k \in \{2, 3\}$ specialists blend with normalized integer basis-point weights:
   $$\alpha_{k,\text{bps}} = \left\lfloor \frac{10{,}000 \cdot c_k}{\sum_{j \in \mathcal{A}_t} c_j} \right\rfloor$$
   If $\mathcal{A}_t = \emptyset$ (all resident slots abstain OOD), `active_token_mask` routes cleanly to the base trunk or `Tier S3` `.q42` `SlgArena` (`D21-33`) and writes the token's `q42_context_qhash` into a 16-entry lock-free `MissedDomainPrefetchRing` polled asynchronously by the host scheduler every $m = 16$ decode steps.

---

### 2.3 Fixed-Geometry `16 KiB` `slot_page_table` Paging in `EtalonDeviceArena` (`0` `cuMemAlloc`, `0` `CUgraphExec` Recapture)

Dynamic `cuMemAlloc` / `cuMemFree` on specialist load/unload invalidates captured CUDA Graph pointers (`D21-45`, `D07-50`). `EtalonDeviceArena` eliminates all dynamic allocation by pre-carving a **Fixed-Geometry `16 KiB` Specialist Page Pool**:

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.
#![no_std]

pub const DMOS_MAX_HOT_SLOTS: usize = 16;
pub const DMOS_FRAME_BYTES: usize = 16_384; // 16 KiB == P64_DEFAULT_PAGE_SIZE
/// Max pages per slot: 19,200 x 16 KiB = 300 MiB (MICRO_MODEL_MAX_BYTES).
/// Note: u16 physical frame IDs address up to 65,534 x 16 KiB = 1,023.9 MiB of specialist pool!
pub const DMOS_INVALID_FRAME: u16 = 0xFFFF;
pub const DMOS_MAX_S1_ADAPTER_PAGES: usize = 3_072; // 3,072 x 16 KiB = 48 MiB per O-LoRA slot

/// Device-resident uniform control block updated via pinned DMA or `cuGraphExecKernelNodeSetParams`
/// between `cuGraphLaunch` calls in < 2 us with ZERO graph recapture.
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct DmosArenaPagingUniforms {
    /// Bitmask of currently active hot specialist slots (`bit s == 1` => slot `s` enabled). [0..4)
    pub active_specialist_mask: u32,
    /// Bitmask of slots carrying `SLOT_FLAG_SANCTUARY` (hardware-isolated personal VaultContainerV2). [4..8)
    pub sanctuary_slot_mask: u32,
    /// Monotonic sequence-boundary epoch preventing mid-generation weight tearing (D21-30). [8..16)
    pub sequence_swap_epoch: u64,
    /// Active Matryoshka LoD tier per slot (`3` = LoD 3 r=8 / 15 MiB .. `0` = LoD 0 r=64 / 300 MiB). [16..32)
    pub slot_active_lod: [u8; DMOS_MAX_HOT_SLOTS],
    /// Active O-LoRA rank slice per slot (`{8, 16, 32, 48, 64}`, `0` if Tier S2 standalone). [32..48)
    pub slot_active_rank: [u8; DMOS_MAX_HOT_SLOTS],
    /// Gate 6 unit-variance output equalizer gain in Q4.12 (`4096 == 1.0`). [48..80)
    pub slot_gain_q12: [u16; DMOS_MAX_HOT_SLOTS],
    /// Base row offset into `slot_page_table_vram` for each slot `0..16`. [80..144)
    pub slot_page_table_row_offset: [u32; DMOS_MAX_HOT_SLOTS],
    /// Number of currently mapped 16 KiB physical frames per slot. [144..176)
    pub slot_mapped_pages: [u16; DMOS_MAX_HOT_SLOTS],
    pub reserved_pad: [u8; 16], // [176..192) -> exact 3 x 64B cache lines
}

const _: () = assert!(core::mem::size_of::<DmosArenaPagingUniforms>() == 192);
```

#### Operational Guarantees of the Fixed-Slot Arena Pager
1. **`CaraServe` / `S-LoRA` Rank-Heterogeneous Segmented Paged GEMM (`D07-07`):**
   Inside captured graphs `G1` (training/distillation) and `G2` (rollout/inference), the persistent-CTA `GroupedPagedOloraGemm` kernel never reads dynamic device pointers: it indexes `arena_frame_pool_base + (slot_page_table[row_off + virtual_page] as usize) * 16_384`, iterating `r in 0..slot_active_rank[s]`. Consequently, slot `0` can execute at `LoD 3` (`r = 8`), slot `1` at `LoD 1` (`r = 32`), and slot `2` at `LoD 0` (`r = 64`) inside the **exact same captured `CUgraphExec`**.
2. **CUDA L2 Cache Persistence Pinning (`D19-03`):**
   On `sm_80..sm_120` GPUs (`32–96 MB` L2 cache), `etalon-train` binds a `CUaccessPolicyWindow` (`hitRatio = 1.0`, `hitProp = CU_ACCESS_PROPERTY_PERSISTING`, `missProp = CU_ACCESS_PROPERTY_STREAMING`) over the active `LoD 3` / `O-LoRA` frame sub-pool (`2–48 MiB`), eliminating redundant HBM reads across multiplexed token tiles (`1.3×–1.8×` adapter bandwidth speedup).
3. **Sub-`1.5 ms` Instant `LoD 3` Activation, Atomic Sequence-Boundary Promotion & Pan Cancellation (`D21-06`, `D21-30`, `D21-37`):**
   - **Latency Proof:** Streaming a `Tier S1` `LoD 3` slice (`r = 8`, `~3.5 MiB`) or `Tier S2` `LoD 3` micro-model prefix (`15.0 MiB` = `960 × 16 KiB` frames) from `AnvilPinnedRing` / `WarmHostRamMmap` over PCIe 4.0 x16 (`~25 GB/s` sustained async `cuMemcpyHtoDAsync` on `prefetch_stream`) completes in **`0.14 ms` (`S1`) to `0.63 ms` (`S2`)** — and **`1.23 ms`** even on 8-lane PCIe 4.0 laptop GPUs — strictly beating the **`< 1.5 ms`** SLA.
   - **Tear-Free Atomic Promotion:** While `LoD 2..0` (`960..19,200` frames) stream in `256 KiB` (`16`-frame) chunks on `prefetch_stream`, `slot_active_lod[s]` remains `3`. Only after `cuEventQuery(lod_tier_ready_event)` succeeds **between completed `G1`/`G2` sequence launches** does the host flip `slot_active_lod[s]` (`3 → 2 → 1 → 0`) and `slot_active_rank[s]` (`8 → 16 → 32 → 64`) in `DmosArenaPagingUniforms` (`D21-30`).
   - **Instant Pan Cancellation (`D21-37`):** Each slot's background loader checks an `AtomicU64` `prefetch_generation[s]` before enqueuing each `256 KiB` chunk on `prefetch_stream`. If a visitor pans rapidly away in a `.10d` scene or shifts topic, bumping `prefetch_generation[s]` aborts remaining `LoD 2..0` chunks within `< 15 µs` and recycles the unpromoted frames immediately into the free-frame bitmap.

---

### 2.4 Cross-Backbone `Tier S2` (`152 B` `SymbolicBusFrame`), `Tier S3` `SemanticInstrument`, `Gate 6`, `< 1 ms` Sanctuary Wipe & Recoupment

1. **Zero-Hidden-State Cross-Backbone Collaboration (`D21-07`, `D21-34`, `D21-44`):**
   - Passing raw hidden states between `Qwen4HybridGdnMoe` ($d = 4,096$), `Gemma4UnifiedMoe` ($d = 3,584$), and `QualiaMicroP64` ($d = 768$) fails immediately (`D21-44`, `REJECT_HINDERANCE`).
   - During `P64ResidencyPhase::Live10dSimulation` (`16,667 µs` `Rational60HzClock` frame budget) and `FieldCaptureAndMobile` (`6 GiB` default / `8 GiB` max unified budget), `AnvilP64ResidencyScheduler` enforces **`ResidencyError::LargeHostForbiddenInLiveSim`** and **`LargeHostForbiddenInFieldPhase`** (`anvil-core/src/p64_residency.rs:265, 274`). All multi-GB LLM trunks evict atomically (`transition_to_live_simulation`), leaving `Tier S2` standalone micro-models (`15–300 MiB`, e.g., `QualiaMicroP64` ethology, `.qac` bioacoustics, FNO fluid/wind surrogates) exchanging exclusively **frozen `152 B` `SymbolicBusFrame` packets** (`48 B` `NQuin` + `32 B` `vibe_ast_diff_digest` + `64 B` `ActiveCue64` + `8 B` header).
2. **`Tier S3` Deterministic `0-Param` `.q42` `SemanticInstrument` Fallback (`D21-08`, `D21-33`):**
   - Whenever Level-1 detects a statutory, jural, QUDT unit-conversion, or taxonomic lineage predicate (`lic:*`, `tax:*`, `qudt:*`, `sh:*`), or Level-2 triggers all-slot OOD abstention, dispatch routes straight to `qualia-core-db`'s `42 MiB` zero-heap `SlgArena` (`SlgOpcode` / `WebizenOpcode`) — consuming **`0 B` neural VRAM**, **`0` Tensor Core FLOPs**, and emitting a deterministic `SymbolicBusFrame` (`SymbolicFrameKind::NQuinAssertion`).
3. **`Gate6DecentralisedRoutingCalibration` (`synth-p64-forge`, `D21-05`, `D21-25`, `D21-39`, `D07-28`):**
   - Extends `synth_p64_forge::arena::ArenaGateId` (`arena.rs:29`) with a mandatory 6th pre-signing gate `Gate6DecentralisedRoutingCalibration` evaluated across Node A and Node B prior to `ML-DSA-65` signing:
     1. *Unit-Variance Output Gain Normalization:* Measures empirical RMS adapter gain $g_{\text{emp}} = \sqrt{\mathbb{E}_{\mathbf{u} \sim \mathcal{D}_{\text{cal}}}\big[\|\Delta W_k \mathbf{u}\|_2^2 / \|\mathbf{u}\|_2^2\big]}$, stores `unit_variance_gain_q16 = round(65536 / g_emp)`, and rejects any cartridge whose post-scaled gain deviates from `[0.95, 1.05]` (`9,500..10,500 bps`) — preventing "loud" third-party adapters from hijacking top-$k$ merges (`D21-46`).
     2. *Platt / Temperature Calibration:* Fits scalar temperature $T_k$ (`platt_temperature_q16`) on a 256-sample calibration cohort (`128` positive domain + `128` hard-negative sibling-guild episodes) and requires Expected Calibration Error $\text{ECE} \le 250\text{ bps}$ (`2.5%`).
     3. *OOD Abstention & Multi-Guild Non-Regression:* Requires `>= 9,500 bps` (`95%`) true-negative abstention on out-of-domain probes and `< 100 bps` degradation on pairwise co-residency tests with the top-4 Commons specialists (`D21-39`).
4. **Slot-Scoped `SLOT_FLAG_SANCTUARY` Co-Residency & `< 1 ms` Duress Zeroization (`D21-17`, `D07-27`, `D17-12`, `D17-25`):**
   - Personal `VaultContainerV2` (`Sphere::Selfhood`) specialists mount with `SLOT_FLAG_SANCTUARY = 1 << 2` in `HostResidencySlot::flags` and bit `s` set in `DmosArenaPagingUniforms::sanctuary_slot_mask`. Their `16 KiB` frames are allocated from a dedicated high-index partition of `EtalonDeviceArena` (`frames[N_COMMONS..N_TOTAL]`) and barred fail-closed from Q-CDN upload, shared `.p64b` basis mutation (`D07-46`), or `WarmHostRamMmap` swapfiles.
   - On session exit, `Posture P1 → P2` transition, or duress PIN entry (`DuressDecoyCoverActive`), `etalon-train` / `etalon-inference` clears bit `s` in `active_specialist_mask`, zeroes **only** that slot's physical frames via `cuMemsetD8Async(sanctuary_partition_ptr, 0, slot_bytes, high_prio_stream)` + `cuStreamSynchronize` (or Vulkan `vkCmdFillBuffer(..., 0)` + fence wait), and invokes `Zeroize::zeroize` on its `AnvilPinnedRing` staging buffer and `P64RoutingSignature` slot. At `500+ GB/s` device HBM bandwidth, scrubbing a `48 MiB` Sanctuary slot takes **`~0.096 ms`** (`< 0.45 ms` including driver stream sync — strictly **`< 1.0 ms`**) while co-resident Permissive Commons slots (`0..N_COMMONS`) continue serving with zero interruption!
5. **Gate-Mass-Weighted `SpecialistActivationSpan` Recoupment (`D21-18`, `D07-38`):**
   - During commercial execution (`P64AgentObligationClass::{CommercialPersonaFicta, OrganizationalAgent}`; natural persons and civic research remain `USD 0` exempt via `BlindedHumanitarianCredential`), the Level-2 router kernel atomically adds each token's integer gate weight $\alpha_{s,\text{bps}}$ into a 16-slot `u64` device counter `slot_cum_alpha_bps[16]` and increments `slot_active_tokens[16]`.
   - At task completion, `DmosActivationBatchAttributor` converts non-zero counters into `qualia_p64_remuneration::SpecialistActivationSpan`:
     $$\text{tokens\_or\_cues}_s = N_{\text{tok},s}, \qquad \bar{\alpha}_{s,\text{bps}} = \left\lfloor \frac{\sum_{t} \alpha_{s,t,\text{bps}}}{N_{\text{tok},s}} \right\rfloor \in [0, 10{,}000]$$
     and calls `compute_u_p64(&[span_s])` + `CartridgeRecoupmentLedger::record_commercial_invocation_at_epoch` per contributing `cartridge_sha256`, distributing the 4-class `10,000 bps` pool (`4000 / 2000 / 1500 / 2500`) proportionally to the specific guild and citizen authors whose specialists solved the task (with offline `synth-audit` Monte-Carlo Shapley estimation available for high-value multi-guild dispute audits, `D21-32`).

---

## 3. Multi-Adapter Orthogonal PEFT & Model Merging Strategy (`D07`)

### 3.1 Roofline-Gated `K`-Cartridge Multiplexing & Isolated `[K]` Device States (`D07-09`, `D07-33`, `D07-34`, `D07-47`)

`etalon-train` distinguishes two physical multiplexing regimes across all seven linear projection targets (`Q, K, V, O, Gate, Up, Down`, `D07-30`, including 4-bit `NVFP4`/`MXFP4` frozen QLoRA trunks, `D07-41`):

1. **Regime M1 — Shared-Context Multi-Specialist Sweep (`D07-33`, `D21-28`):** Evaluates or distills $K$ adapters over an identical `.q42`/`.vibe` prompt tensor $X \in \mathbb{R}^{T \times D_{\text{in}}}$, amortizing **$100\%$ of frozen-trunk GEMM FLOPs and copy-on-write prompt KV cache VRAM**.
2. **Regime M2 — Disjoint-Corpus Segmented Grouped-GEMM (`D07-34`):** Trains $K$ domain cartridges concurrently on distinct packed domain micro-batches $[X_1; \dots; X_K]$. Whenever $\sum_{k=1}^K T_k \le M_{\text{crit}} \approx 512$ (the GPU's ridge-point arithmetic intensity $I_{\text{ridge}} = \text{FLOP/s} / \text{BW}_{\text{HBM}}$), reading frozen $W_{\text{base}}$ once from HBM across all $K$ token segments amortizes trunk bandwidth nearly $K\times$.

| `anvil-gpu::AnvilHwProfile` | Reference Hardware (`VRAM` / `L2`) | Max Concurrent Cartridges $K$ | Max Rank $r$ (`Matryoshka` Slices) | Max Ragged Tokens $\sum T_k$ | Canonical PEFT Mode |
| :--- | :--- | :---: | :---: | :---: | :--- |
| **`H1MobileWebGpu`** | Mobile TBDR WebGPU (`4–8 GB` unified) | **`1`** | $r \le 8$ (`VeRA` $r=256$ diag) | `1,024` | Philox-regenerated **`VeRA`** (`< 100 KiB`) / **`LoRA-XS`** (`r×r` core) |
| **`H2DesktopIgpu` / `H3DesktopDgpu`** | Apple M-series / 8–16 GB RTX & RDNA (`32–48 MB` L2) | **`2 – 4`** | $r \in \{8, 16, 32\}$ | `4,096` | `O-LoRA` + `LoRA+` + `rsLoRA` + fused `DoRA` |
| **`H4WorkstationCoop`** | Colab L4 / 24 GB Workstation (`48 MB` L2) | **`4 – 8`** | $r \in \{8, 16, 32, 48\}$ | `8,192` | `O-LoRA` + `LoRA+` + `rsLoRA` + `RTOFT` + `SparseCoalescedGradRing` |
| **`H5ExhibitionCinema` / `H6`** | A100 / H100 / B200 (`40–192 GB`, `50–96 MB` L2) | **`8 – 16`** | $r \in \{8, 16, 32, 48, 64\}$ | `32,768` | Full 4-LoD Matryoshka `O-LoRA` + SRAM `SOAP` + `RTOFT`/`BOFT` |

**Strict `[K]` Optimizer & Loss-Scale Isolation (`D07-09` vs. `D07-47` Trap):**
Sharing one global `grad_norm` or `loss_scale` across $K$ co-trained cartridges allows a single unstable cartridge's gradient spike to zero out updates for $K-1$ healthy cartridges (`D07-47`). `EtalonDeviceArena` allocates a fixed 1,024-byte `CartridgeControlState` array (`16 × 64 B`, one cache line per cartridge $k \in \{0..15\}$):

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.
#![no_std]

/// 64-byte isolated per-cartridge optimizer, gradient-norm, and loss-scale state in VRAM (D07-09).
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug)]
pub struct IsolatedCartridgeTrainState {
    pub grad_norm_sq_task: f32,     // [0..4)   Accumulated ||g_task||_2^2 for cartridge k
    pub grad_norm_sq_aux: f32,      // [4..8)   Accumulated ||g_aux||_2^2 (ForgeLogLogic / physics)
    pub grad_dot_task_aux: f32,     // [8..12)  Inner product <g_task, g_aux> for PCGrad (D07-10)
    pub loss_scale: f32,            // [12..16) Independent dynamic FP8/BF16 loss scale
    pub base_lr_a: f32,             // [16..20) Learning rate eta_A for matrix A_k
    pub lora_plus_ratio: f32,       // [20..24) eta_B / eta_A = 16.0 default (LoRA+, D07-01)
    pub weight_decay_zero: f32,     // [24..28) Decay anchored strictly to 0.0, not W_0 (D07-36)
    pub rtoft_spectral_drift: f32,  // [28..32) Tracked ||S_k||_2 for drift-triggered retraction (D07-06)
    pub step_t: u64,                // [32..40) Monotonic step counter (advances iff finite_flag == 1)
    pub philox_seed_lo: u64,        // [40..48) Stateless Philox-4x32 seed for VeRA / SR / BPE-Dropout
    pub finite_flag: u32,           // [48..52) 1 = finite step, 0 = NaN/Inf isolated skip
    pub active_lod_mask: u8,        // [52..53) Bitmask of nested Matryoshka ranks {8,16,32,48,64}
    pub peft_variant: u8,           // [53..54) 0=OLoRA, 1=DoRA, 2=RTOFT, 3=BOFT, 4=VeRA, 5=FFALoRA
    pub _pad: [u8; 10],             // [54..64) Explicit zero padding to 64B cache line
}

const _: () = assert!(core::mem::size_of::<IsolatedCartridgeTrainState>() == 64);
```

---

### 3.2 High-Velocity PEFT Suite (`LoRA+`, `rsLoRA`, `PiSSA`/`LoRA-GA`, `DoRA`/`RTOFT`/`BOFT`, `VeRA`)

1. **`LoRA+` Asymmetric Learning Rate (`D07-01`) & `rsLoRA` Rank-Stabilized Nested Prefix Scaling (`D07-17`, `D07-25`):**
   - Standard LoRA ($\eta_B = \eta_A$, scale $\alpha / r$) suffers $O(1/D)$ feature-learning slowdown at width $D \ge 3,584$ and collapses at $r = 64$. `etalon-train` mandates **`LoRA+`** ($\eta_B = 16.0 \cdot \eta_A$, zero extra FLOPs/VRAM, `1.5×–2.0×` faster convergence) paired with **`rsLoRA`** ($\gamma_r = \alpha / \sqrt{r}$) across nested **Matryoshka rank prefixes** $\mathcal{R} = \{8, 16, 32, 64\}$ (`LoD 3 → LoD 0`):
     $$\Delta \mathbf{y}_t^{(m)} = \frac{\alpha}{\sqrt{r_m}} B_{k,[:, 0:r_m]} \Big(A_{k,[0:r_m, :]} \mathbf{x}_t\Big), \qquad \mathcal{L}_{\text{Matryoshka}} = \sum_{m=0}^{3} w_m\,\mathcal{L}_{\text{SFT+SHACL}}\!\left(\mathbf{y}_{\text{base}} + \Delta \mathbf{y}^{(m)}\right)$$
     Because every prefix $r_m$ is trained simultaneously in one `G1` pass (`Rank #39`), streaming `LoD 3` (`r_3 = 8`) alone yields a coherent, calibrated specialist in `< 1.5 ms`.
2. **Orthogonal `PiSSA` (`D07-03`) & `LoRA-GA` Gradient-Aligned Initialization (`D07-16`):**
   - Before `G1` `CUgraphExec` capture, `etalon-train` runs one calibration micro-batch to accumulate projected full-weight gradient $\tilde{G}_0 = \nabla_W \mathcal{L}(W_0) (I - U_{\text{basis}}^\top U_{\text{basis}})$ in the orthogonal complement of `P64BasisSlab`, initializes $(A_k^{(0)}, B_k^{(0)})$ from the top-$r$ rank-aligned SVD factors of $\tilde{G}_0$ (`LoRA-GA`, or residual-compensated $W_0$ for `PiSSA` when forging new trunks), accelerating early-step loss drop by **`2×–4×`** without touching frozen quantized $W_{\text{base}}$ during `DMoS` deployment.
3. **Fused GEMM-Epilogue `DoRA` (`D07-04`), Cayley Butterfly `BOFT` (`D07-05`) & Drift-Triggered Tangent `RTOFT` (`D07-06`):**
   - **`DoRA` without HBM Materialization:** Materializing $W' = W_0 + \gamma_r B_k A_k \in \mathbb{R}^{D_{\text{out}} \times D_{\text{in}}}$ to compute column norms burns gigabytes of HBM. Instead, `etalon-model` precomputes static base column norm squared $c_{0,i} = \|W_{0,[i,:]}\|_2^2$ (`4 B/row`), and `etalon-forge` fuses $\|W'_{i,:}\|_2 = \sqrt{c_{0,i} + 2\gamma_r (W_{0,[i,:]} A_k^\top) B_{k,[i,:]}^\top + \gamma_r^2 \|B_{k,[i,:]} A_k\|_2^2}$ (`O(r)` per output row using cached $P_k = W_0 A_k^\top \in \mathbb{R}^{D_{\text{out}} \times r}$) and learnable magnitude scale $m_i / \|W'_{i,:}\|_2$ directly into the GEMM epilogue!
   - **`RTOFT` & `BOFT` for Energy-Conserving `.emf` / `.qac` Physics Adapters (`Rank #46`):** Wave-optics Mueller/Sellmeier (`.emf`) and acoustic FDTD (`.qac`) surrogates require norm-preserving hyperspherical transforms ($\|W'\mathbf{x}\|_2 = \|W_0\mathbf{x}\|_2$). `RTOFT` parameterizes a low-rank/block-butterfly skew-symmetric generator $S_k = Q_k - Q_k^\top$ ($S_k^\top = -S_k$) and applies the first-order tangent update $W'\mathbf{x} = W_0(\mathbf{x} + S_k \mathbf{x})$ at LoRA speed, triggering an exact Cayley retraction $(I - \frac{1}{2}S_k)^{-1}(I + \frac{1}{2}S_k)$ in CTA SRAM **only** when `rtoft_spectral_drift` $\|S_k\|_2 > \tau = 0.10$ (`~1` retraction every `25–50` steps).
4. **Philox-4x32 Register-Regenerated `VeRA` (`< 100 KiB`, `D07-08`) & `FFA-LoRA` (`D17-03`):**
   - For `H1MobileWebGpu` and compact `VaultContainerV2` personal skills (`Rank #37`), **`VeRA`** stores **zero** $(A, B)$ matrices: fixed Kaiming-uniform $(A, B)$ tiles regenerate on-the-fly in GPU registers from `philox_4x32(cartridge_seed, layer_id, tile_idx)` while training only diagonal scaling vectors $(\mathbf{d}_k \in \mathbb{R}^{r}, \mathbf{b}_k \in \mathbb{R}^{D_{\text{out}}})$. Across 28 layers $\times$ 7 projections at $r = 256, D_{\text{out}} = 2,048$ in `FP16`, total `.p64` payload is **`< 96 KiB`** (fitting 40+ personal Sanctuary skills inside `< 4 MiB`). Under differentially private `Posture P1` training, **`FFA-LoRA`** freezes $A_k$ and applies Book-Keeping DP-SGD strictly to $B_k$, halving DP noise variance.

---

### 3.3 Intra-Cartridge Low-Rank `PCGrad` & Exact `FP32` Stiefel/QR Retraction (`Q16.16`-Verified)

1. **Intra-Cartridge Low-Rank `PCGrad` (`< 5 µs`/layer, `D07-10`):**
   Each cartridge $k$ accumulates task cotangents $(G_{A,k}^{\text{task}}, G_{B,k}^{\text{task}})$ and auxiliary neuro-symbolic/physics cotangents $(G_{A,k}^{\text{aux}}, G_{B,k}^{\text{aux}})$ in low-rank space (`2 × r × (D_in + D_out)` elements — only **`1–4 MiB`** total across a 7B/35B trunk!). One warp reduction computes $\langle g_k^{\text{aux}}, g_k^{\text{task}} \rangle$ and $\|g_k^{\text{task}}\|_2^2$ into `IsolatedCartridgeTrainState`; whenever the inner product is negative, the fused optimizer prologue projects out conflicting auxiliary components before `Muon` / SRAM-`SOAP` (`D01-05`) updates:
   $$g_k^{\text{aux},\perp} = g_k^{\text{aux}} - \frac{\min\!\big(0,\ \langle g_k^{\text{aux}}, g_k^{\text{task}} \rangle\big)}{\|g_k^{\text{task}}\|_2^2 + 10^{-12}}\,g_k^{\text{task}}, \qquad g_k^{\text{total}} = g_k^{\text{task}} + \lambda_{\text{aux}}\,g_k^{\text{aux},\perp}$$
2. **Exact Post-Step `FP32` DGKS Double-Projection + Stiefel QR Retraction (`D07-02`, `D07-11`, `D07-35`, `D07-42`):**
   Soft $\lambda_{\text{orth}} \|A_k U_{\text{basis}}^\top\|_F^2$ penalties (`synth_forge_train.py:278–311`, `D07-35`) leave $10^{-3}$–$10^{-2}$ residual inner products that **fail** `qualia_p64_trunks::verify::check_lora_adapter_orthogonal_to_basis` (`verify.rs:116`). After every optimizer step inside `G1`/`G3`, `etalon-train` executes an exact 3-step device-resident retraction in `FP32`:
   - **Step R1 — Two-Pass DGKS Null-Space Projection Against `P64BasisSlab` ($U_{\text{basis}} \in \mathbb{R}^{R_B \times D_{\text{in}}}$) & Co-Trained Lower-Index Siblings ($\hat{A}_{0..k-1}$):**
     $$A_k^{(1)} = A_k - \big(A_k U_{\text{basis}}^\top\big) U_{\text{basis}}, \qquad A_k^{(2)} = A_k^{(1)} - \big(A_k^{(1)} U_{\text{basis}}^\top\big) U_{\text{basis}}$$
     By the Daniel–Gragg–Kaufman–Stewart (`DGKS`) theorem, two classical Gram-Schmidt passes on Tensor Cores/FMA achieve full `FP32` machine precision $\|A_k^{(2)} U_{\text{basis}}^\top\|_{\max} \le 2 \epsilon_{\text{mach}} \approx 2.38 \times 10^{-7}$ regardless of conditioning!
   - **Step R2 — CTA-SRAM Stiefel QR Retraction & Output-Preserving $R$-Absorption:**
     Factorize $A_k^{(2)} = R_k \hat{A}_k$ where $\hat{A}_k \hat{A}_k^\top = I_r$ ($\hat{A}_k \in \operatorname{St}(r, D_{\text{in}})$) via Cholesky-QR2 / Modified Gram-Schmidt inside `16 KiB` CTA shared memory ($r \le 64 \implies r \times r \times 4\text{ B} = 16\text{ KiB}$), setting $A_k \leftarrow \hat{A}_k$ and optionally absorbing $B_k \leftarrow B_k R_k$ so forward predictions $\Delta W_k = B_k A_k$ do not jump discontinuously.
   - **Step R3 — Exact `Q16.16` Export Polish Guaranteeing `qualia-p64-trunks` Admission:**
     `qualia_p64_trunks::verify::checked_dot_q32` (`verify.rs:39`) evaluates `sum_{c=0..D_in-1} (a_q16[c] as i128) * (b_q16[c] as i128)` against `tol_q32 = (tol_q16 as u128) << 16` (at `tol_q16 = 16`, `tol_q32 = 1,048,576`, i.e. $2.44 \times 10^{-4}$). Across $D_{\text{in}} = 4,096$, naive round-to-nearest `FP32 → Q16.16` quantization error ($\pm 0.5 \cdot 2^{-16}$ per element) has worst-case Cauchy-Schwarz dot-product drift $\frac{1}{2} \cdot 2^{-16} \sqrt{D_{\text{in}}} = 32 \cdot 2^{-16} \approx 4.88 \times 10^{-4}$ (`32` LSBs in `Q16.16`!). To guarantee **100% deterministic pass even at tight `tol_q16 = 4..16`**, the `.p64` / `.p64b` exporter runs a 2-sweep integer `i128` coordinate-descent LSB polish (adjusting the largest-support entries by $\pm 1$ `Q16.16` LSB (`1.52 \times 10^{-5}`) until `dot_q32.abs_diff(target) <= (1u128 << 16)`), then invokes `check_lora_orthogonality` and `check_lora_adapter_orthogonal_to_basis` directly in-process before signing!

---

### 3.4 Offline Guild Merging (`KnOTS` + `DARE` + `TIES` + `Model-Stock`) & `.p64b` (`P64BasisSlab`) Container

#### Offline Permissive Commons Guild Consolidation (`D07-12` .. `D07-15`, `D07-46`)
When a guild consolidates $M$ historical micro-patches $\{\Delta W_m = \gamma_m B_m A_m\}_{m=1}^M$ into one canonical `Tier S1` slot or updates a `FundamentalsTrunk`:
1. **Hard Sanctuary Airlock Gate (`D07-46`):** Preflight rejects any input manifest with `P64M_FLAG_SANCTUARY_LOCAL_ONLY` or `SLOT_FLAG_SANCTUARY` fail-closed (`MergeError::SanctuaryAdapterForbiddenInSharedMerge`), preventing personal `VaultContainerV2` weights from ever leaking into Permissive Commons artefacts.
2. **`KnOTS` Joint-SVD Subspace Alignment (`Stoica et al., 2024`, `D07-12`):** Concatenates $[B_1 A_1, \dots, B_M A_M]$ in low-rank factored QR form ($O(M r^2 (D_{\text{in}} + D_{\text{out}}))$, avoiding `[D_out, M*D_in]` dense allocation!) to extract a shared orthonormal basis $U_{\text{shared}}$ and aligned task representations $\{V_m\}_{m=1}^M$.
3. **Philox-Seeded `DARE` + `TIES` Sign-Election + `Model-Stock` Spherical Centering (`D07-13..15`):** Applies deterministic Philox drop-and-rescale ($p_{\text{drop}} \in [0.5, 0.9]$) + top-$20\%$ magnitude trimming + majority sign election across $\{V_m\}$, scales toward the `Model-Stock` geometric center anchored to $W_0$ as $\cos\theta$ similarity determines, and re-projects onto `P64BasisSlab` via Step R1–R3.

#### Exact Binary Specification for `.p64b` (`P64BasisSlab`, Retiring `*_trunk_basis.pt`, `D07-24`, `D13-15`, `D07-48`)
Owned by `etalon-model::p64::basis_slab` (`#![no_std]` zero-copy parser + CRC-32C) and signed/verified by `qualia-p64-trunks` (`ML-DSA-65`), `.p64b` stores **both** `FP32` (for zero-conversion GPU DGKS projection in `etalon-train`) and canonical `Q16.16` `i32` (for zero-float `qualia-p64-trunks` admission) basis rows on `64 B` / `4,096 B` boundaries:

```rust
// Copyright (c) 2026-2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.
#![no_std]

pub const P64_BASIS_SLAB_MAGIC: [u8; 4] = *b"p64b";
pub const P64_BASIS_SLAB_VERSION: u16 = 1;
pub const P64_BASIS_SLAB_MLDSA_CTX: &[u8] = b"etalon-model/p64-basis-slab/v1";

/// 128-byte (2 x 64B cache lines) header for a `.p64b` orthonormal basis container.
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct P64BasisSlabHeader {
    pub magic: [u8; 4],                    // [0..4)    *b"p64b"
    pub version: u16,                      // [4..6)    1
    pub flags: u16,                        // [6..8)    bit 0: LE, bit 1: DualFp32AndQ16, bit 2: InfLoRaDualGpm
    pub host_arch: u8,                     // [8..9)    HostFamilyArch (1..=4)
    pub max_tol_q16: u8,                   // [9..10)   Certified Q16.16 tolerance (<= 16)
    pub reserved0: [u8; 2],                // [10..12)  0
    pub layer_entry_count: u32,            // [12..16)  Number of P64BasisLayerEntry rows
    pub layer_table_offset: u64,           // [16..24)  128 (64B-aligned)
    pub data_blob_offset: u64,             // [24..32)  4096-byte page-aligned start of FP32 + Q16.16 blobs
    pub trailer_offset: u64,               // [32..40)  64B-aligned offset of CRC-32C + ML-DSA-65 trailer
    pub total_file_bytes: u64,             // [40..48)  Exact file length
    pub host_backbone_sha256: [u8; 32],    // [48..80)  Bound frozen trunk SHA-256
    pub corpus_root_sha256: [u8; 32],      // [80..112) Matches OrthogonalBasisDescriptor::corpus_root_sha256
    pub epoch: u64,                        // [112..120) Monotonic trunk/guild epoch
    pub header_crc32c: u32,                // [120..124) CRC-32C over [0..120)
    pub reserved1: [u8; 4],                // [124..128) 0
}

/// 64-byte directory row describing one adapted linear projection's orthonormal basis U_l in St(R_B, D_in).
#[repr(C, align(64))]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct P64BasisLayerEntry {
    pub layer_idx: u16,                    // [0..2)    Transformer/GDN block index
    pub role_id: u16,                      // [2..4)    P64_ROLE_ATTN_{Q,K,V,OUTPUT} | P64_ROLE_FFN_{GATE,UP,DOWN}
    pub basis_rank_rb: u32,                // [4..8)    Accumulated orthonormal basis rows R_B
    pub in_dim_cols: u32,                  // [8..12)   Input dimension D_in
    pub fp32_crc32c: u32,                  // [12..16)  CRC-32C of FP32 matrix slice
    pub fp32_blob_offset: u64,             // [16..24)  256B-aligned offset of [R_B, D_in] f32 LE bytes
    pub fp32_blob_bytes: u64,              // [24..32)  R_B * D_in * 4
    pub q16_blob_offset: u64,              // [32..40)  256B-aligned offset of [R_B, D_in] i32 Q16.16 LE bytes
    pub q16_blob_bytes: u64,               // [40..48)  R_B * D_in * 4
    pub q16_crc32c: u32,                   // [48..52)  CRC-32C of Q16.16 matrix slice
    pub active_guild_mask: u32,            // [52..56)  Bitmask of guild epochs merged into R_B
    pub reserved: [u8; 8],                 // [56..64)  0
}

const _: () = {
    assert!(core::mem::size_of::<P64BasisSlabHeader>() == 128);
    assert!(core::mem::size_of::<P64BasisLayerEntry>() == 64);
};
```

*(Note: Appended at `trailer_offset` is a `3,456 B` `P64BasisSlabTrailer` carrying `issuer_pk_digest: [u8; 32]`, `basis_sha256: [u8; 32]` matching `qualia_p64_trunks::OrthogonalBasisDescriptor::basis_sha256`, `mldsa65_sig: [u8; 3_309]`, and `83 B` zeroed padding to a `64 B` boundary.)*

---

## 4. 3-Tier `AnvilIoPipeline`, Pickle-Free Codecs & `Q42LEX`/`BLT-D` Tokenization Strategy (`D13`)

```mermaid
flowchart LR
    Q42[".q42 v3/v4 Volume (256B Header, SHA3/SHA256 Merkle, BIDX/FIDX, Variable-Len lz4_flex 40,960B Blocks)"]
    GATE["Preflight Airlock: Reject FLAG_SANCTUARY (0x0040) on P2 + QECP-87 .qap Verify + BIDX Bloom Skip"]
    BETA["MariusGNN BETA Cyclic Partition Schedule (3x-6x Fewer NVMe Reads) + 4-Round Feistel 0-RAM Shuffle"]
    TIER1["Tier IO-1 (Win/Linux/Colab): Cross-Platform ModelLease mmap + 4-Core SIMD lz4_flex (>10 GB/s)"]
    TIER2["Tier IO-2 (Hot Uncompressed Cache): 4,096B QBDL v1 .hmc via Linux io_uring Fixed-Buf / Win IoRing"]
    TIER3["Tier IO-3 (Apple M-Series / APU): Direct Decode into MTLStorageModeShared Unified RAM (0 H2D Copy)"]
    GPU_LZ4["Fallback: Clean-Room GPU Warp-Cooperative LZ4 + Fused CRC-32C + 5-Field XOR Parity"]
    RING["Double-Buffered AnvilPinnedRing (ZeroizeOnDrop, NQuinSchemaTag, 160B Strip -> 850 x 48B 128B-Aligned Slabs)"]
    PACK["G1 Static Ragged cu_seqlens + doc_id[T_bucket] Packing (T in 1024..16384, <3% Slack, 0 Pad FLOPs)"]

    Q42 --> GATE --> BETA
    BETA --> TIER1 --> RING
    BETA --> TIER2 --> RING
    BETA --> TIER3 --> PACK
    BETA --> GPU_LZ4 --> PACK
    RING -->|"Async prefetch_stream H2D DMA || Tensor Core Compute"| PACK
```

### 4.1 3-Tier Cross-Platform `AnvilIoPipeline` (`40,960 B` `.q42` + `4,096 B` `QBDL` v1 `.hmc`)

1. **Cross-Platform `ModelLease` (`Windows` NTFS + `Unix` Linux/macOS/Colab, `D13-06`):**
   - Preserves `etalon-model-io/src/lease/platform.rs` (`NtQueryVolumeInformationFile` + `FILE_SHARE_READ`) on Windows, and adds `lease/platform_unix.rs` (`#[cfg(unix)]`): opens with `O_RDONLY | O_CLOEXEC | O_NOFOLLOW`, validates `S_ISREG(st.st_mode)` and `st_size > 0`, rejects untrusted network filesystems via `fstatfs` unless `LeaseBackingPolicy::VerifiedDigestImmutableRead` is explicitly configured for Colab read-only mounts, maps `PROT_READ, MAP_PRIVATE`, advises `POSIX_FADV_WILLNEED`, and verifies the caller-supplied full-file `SHA-256` in 64 KiB cancelable chunks before exposing `&[u8]`.
2. **Preflight Sanctuary & Integrity Gate (`D13-19`, `D13-20`, `D13-31`, `D13-35`):**
   - Inspects the `256 B` `Q42VolumeHeader` (`q42_volume.rs:146`). If `execution_posture != Posture::P1SanctuaryLocal` and `(header.flags & FLAG_SANCTUARY) != 0` (`0x0040`), `AnvilIoPipeline::open` aborts fail-closed (`IoPipelineError::SanctuaryVolumeForbiddenInCommonsPosture`).
   - Evaluates `BIDX`, `FIDX` (`FLAG_FIELD_RANGES`), and `BlockFieldPostings` (`FLAG_FIELD_POSTINGS`) against the curriculum predicate filter **before** decompressing any `BlockDirectoryEntry`, skipping irrelevant `40,960 B` blocks at `0` LZ4 cost (`D13-35`).
3. **`MariusGNN` `BETA` Cyclic Partition-Buffer Scheduling (`D13-01`, `D13-30`) + Zero-RAM 4-Round Feistel Shuffling (`D13-13`):**
   - **Why:** Random multi-hop `qrel:*` sampling across a `50 GB` `.q42` graph causes `O(|E|)` random NVMe page faults. Partitioning the `block_count` SuperBlocks into $P$ contiguous SuperBlock macro-partitions and buffering $B_{\text{mem}} \le P$ partitions in `AnvilPinnedRing` under `MariusGNN`'s **Balanced Efficient Tree / Cyclic (`BETA`)** schedule (paired with `COMET` edge-bucket ordering for link-prediction tasks) guarantees every partition pair $(p_i, p_j)$ co-resides in memory once per epoch while **cutting physical NVMe SuperBlock reads `3×–6×`**.
   - **Zero-RAM Bijective Feistel Permutation (`0 B` Index Array vs. `800 MB+` `Vec<u64>`):** Within any epoch `e` and active dataset cardinality $N$ (even $N = 10^9$ `NQuin` rows), let $2^{2b}$ be the smallest even power of two $\ge N$ ($b = \lceil \frac{1}{2}\log_2 \max(N, 4) \rceil$, mask $M = 2^b - 1$). Sample index $i \in [0, N)$ maps bijectively in $O(1)$ registers via 4-round unbalanced/balanced Feistel + cycle-walking:
     ```rust
     #[inline(always)]
     pub const fn feistel_permute_zero_ram(mut idx: u64, n: u64, epoch_key: u64, half_bits: u32) -> u64 {
         if n <= 1 { return 0; }
         let mask = (1u64 << half_bits) - 1;
         loop {
             let mut l = idx & mask;
             let mut r = (idx >> half_bits) & mask;
             let mut round = 0u32;
             while round < 4 {
                 // SplitMix64 round PRF keyed by (epoch_key, round)
                 let mut z = r.wrapping_add(epoch_key).wrapping_add((round as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                 z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                 z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                 let f = (z ^ (z >> 31)) & mask;
                 let next_l = r;
                 r = l ^ f;
                 l = next_l;
                 round += 1;
             }
             idx = (r << half_bits) | l;
             if idx < n { return idx; } // Expected <= 2.0 iterations by tight 4-power bound (< 4 iterations worst-case)
         }
     }
     ```
4. **`NQuinSchemaTag` Disambiguation, `160 B` Header Stripping & `ZeroizeOnDrop` `AnvilPinnedRing` (`D13-06..09`, `D13-18`, `D13-22`, `D13-32`):**
   - **Tier IO-1 (Default Windows/Linux/Colab):** 4 host worker threads decompress `lz4_flex` `prepend_size` blocks (`> 10 GB/s` AVX2/NEON), verify CRC-32C + per-quin parity, strip the `160 B` `QualiaSuperBlock` header (`q42_volume.rs:117`), and write `live_quin_count <= 850` 48-byte quins directly into **`128 B`-aligned (`40,832 B` = `40,800 B` payload + `32 B` aligned descriptor)** double-buffered `cuMemHostAlloc` / Vulkan host-pinned ring slots (`AnvilPinnedRing`). Every ring slot carries a mandatory `AnvilRingSlabHeader` preventing schema/hash confusion (`D13-46`):

   ```rust
   // Copyright (c) 2026-2027 Timothy Charles Holborn — CC BY-NC-ND 4.0.
   #![no_std]

   #[repr(u8)]
   #[derive(Copy, Clone, Debug, PartialEq, Eq)]
   pub enum NQuinSchemaTag {
       /// `qualia_core_types::NQuin` / `etalon_nquin::NQuinWire` (5-field XOR parity, 60-bit FNV-1a `q_hash`).
       CoreParity5Field = 1,
       /// `qualia_vault::NQuin` (TAI64N `temporal_epoch` + `flags_and_tier`, 64-bit BLAKE3 `q_hash`).
       VaultTemporalEpoch = 2,
       /// `qap_format_core::NQuin48` (rotated-XOR `| 0x4200_0000_0000_0000` parity, folded FNV-1a).
       QapRotatedHamming = 3,
       /// Pre-tokenized W3C CBOR-LD (`0xD9 0x0501`) binary `.vibe` AST episode stream (D13-04).
       CborLdVibeAst0501 = 4,
   }

   /// 64-byte cache-line-aligned header preceding each 128B-aligned 40,800B payload in `AnvilPinnedRing`.
   #[repr(C, align(64))]
   #[derive(Copy, Clone, Debug, PartialEq, Eq)]
   pub struct AnvilPinnedSlabHeader {
       pub superblock_seq_id: u64,   // [0..8)
       pub live_record_count: u32,   // [8..12)  0..=850 for NQuin, or token/node count for CBOR-LD AST
       pub payload_crc32c: u32,      // [12..16) Verified CRC-32C over stripped payload bytes
       pub schema_tag: u8,           // [16..17) NQuinSchemaTag (1..=4; 0 rejected fail-closed!)
       pub qhash_domain: u8,         // [17..18) 1=Fnv60, 2=VaultBlake3_64, 3=QapFoldedFnv64
       pub posture_flags: u8,        // [18..19) bit 0: PermissiveCommons, bit 1: SanctuaryLocalP1
       pub _pad0: [u8; 13],          // [19..32) Zeroed
       pub source_volume_sha256: [u8; 32], // [32..64) Provenance binding to ModelLease identity
   }

   const _: () = assert!(core::mem::size_of::<AnvilPinnedSlabHeader>() == 64);
   ```
   - `AnvilPinnedRing` implements `ZeroizeOnDrop` (`D13-32`), deterministically overwriting all pinned DMA pages with `0x00` + `compiler_fence(Ordering::SeqCst)` before freeing or switching from `Posture P1` to `Posture P2`.
   - **Tier IO-2 (`4,096 B` `QBDL` v1 `.hmc` Chronicles via `io_uring` / `IoRing`, `D13-07`, `D13-25`, `D13-26`, `D13-36`):** Multi-epoch pre-sieved `NQuinWire` cohorts, `.10d`, `.emf`, `.m64`, and `.p64` Matryoshka streams pack into `QBDL` v1 `.hmc` bundles with `BUNDLE_FLAG_PAGE_ALIGN_4096 = 0x0001` (`qualia-core-db/src/bundle/format.rs:58`) and stream via Linux `io_uring_register_buffers` / Windows `IoRing` directly into `AnvilPinnedRing` (with dynamic `libcufile.so` GPUDirect Storage enabled strictly as an opt-in `H5` Linux datacenter accelerator).
   - **Tier IO-3 (Apple Metal `MTLStorageModeShared` & Integrated APUs, `D13-08`) & Clean-Room GPU Warp-Cooperative LZ4 Fallback (`D13-03`):** On `H2DesktopIgpu` unified-memory targets, `lz4_flex` decodes directly into `MTLStorageModeShared` / `HOST_VISIBLE | DEVICE_LOCAL` arena buffers (`0` H2D DMA copies). When PCIe/NVMe outpaces host CPU cores on `H4`/`H5`, `etalon-train` dispatches a clean-room 32-lane warp-cooperative LZ4 block decompressor (`1` SuperBlock = `40,960 B` per CTA in `48 KiB` SLM) fused with warp-parallel CRC-32C and 5-field `NQuinWire::is_parity_valid()` verification (`etalon-nquin/src/layout.rs:58`).
   - **Static `cu_seqlens` + `doc_id[T_bucket]` Ragged Packing (`D13-27`, `D13-33`) & On-GPU CSR `GpuNQuinSieve` (`D13-11`):** Packs variable-length subgraphs and CBOR-LD `0xD9 0x0501` `.vibe` ASTs (`D13-04`) end-to-end into $T_{\text{bucket}} \in \{1024, 2048, 4096, 8192, 16384\}$ (`< 3%` tail slack, `0` padding FLOPs, `doc_id` preventing cross-episode FlashAttention/GDN leakage) while `etalon-nquin::GpuNQuinSieve` draws $k$-hop typed `qrel:*` neighborhoods directly in VRAM.

---

### 4.2 `64 TiB` `.p64` (`P64_FLAG_PAGE_INDEXED_OFFSETS`), Pure-Rust Pickle-Free Codecs & `SparseCoalescedGradRing`

1. **Scaling `.p64` From `4 GiB` to `64 TiB` With Zero ABI Change (`D13-14`, `D13-48`):**
   In `etalon-model/src/p64/layout.rs`, `P64TensorEntry::{blob_offset, alt_blob_offset}` and `P64LayerScheduleEntry::{blob_begin, blob_end}` are `u32` fields (`4 GiB` byte ceiling), while front-of-file metadata (`P64WeightHeader`..`checksum_offset`) is always `< 16 MiB` and every tensor in a non-`LAYER_PACK` `.p64` is already `page_size`-aligned (`16,384 B` default).
   - Define `pub const P64_FLAG_PAGE_INDEXED_OFFSETS: u16 = 1 << 7;` in `etalon-model/src/p64/layout.rs`.
   - **Fail-Closed Mutual Exclusion (`D13-48`):** Because `P64_FLAG_LAYER_PACK` (`1 << 5`) uses `256 B` intra-layer alignment rather than `page_size` alignment (`reader.rs:181`), setting `(header.flags & P64_FLAG_PAGE_INDEXED_OFFSETS != 0) && (header.flags & P64_FLAG_LAYER_PACK != 0)` MUST return `Err(P64Error::MutuallyExclusiveOffsetFlags)` immediately during `P64View::parse`!
   - **Exact Byte-Range Resolution Helper:**
     ```rust
     #[inline]
     pub fn resolve_p64_blob_range_u64(
         header: &P64WeightHeader,
         raw_offset_field: u32,
         blob_size_bytes: u32,
     ) -> Result<core::ops::Range<u64>, P64Error> {
         let scale: u64 = if (header.flags & P64_FLAG_PAGE_INDEXED_OFFSETS) != 0 {
             header.page_size as u64
         } else {
             1u64
         };
         let start = (raw_offset_field as u64)
             .checked_mul(scale)
             .ok_or(P64Error::ArithmeticOverflow(P64OverflowContext::TensorBlob))?;
         let end = start
             .checked_add(blob_size_bytes as u64)
             .ok_or(P64Error::ArithmeticOverflow(P64OverflowContext::TensorBlob))?;
         Ok(start..end)
     }
     ```
     At `page_size = 16,384` (`16 KiB`), `u32::MAX * 16,384 = 70,368,744,161,280 B` (**`64 TiB`** across thousands of `< 4 GiB` individual tensor shards; on 32-bit `wasm32`, `usize::try_from(end)` cleanly rejects files `> 4 GiB` with `P64Error::ArithmeticOverflow`).
2. **Pure-Rust Pickle-Free Checkpoint & Scientific Datacube Codecs in `etalon-model-io` (`D13-10`, `D13-16`, `D13-21`, `D13-24`, `D13-29`, `D13-39`, `D13-45`):**
   - **Multi-Shard `SafeTensors` Zero-Copy `ModelLease` Reader & Streaming Writer (`D13-16`, `D13-45`):** Reads the 8-byte `u64` LE header length $L_{\text{hdr}}$, enforces **`L_hdr <= 64 * 1024 * 1024` (`64 MiB` DoS/OOM hard cap)** before parsing JSON metadata, verifies every tensor `[data_offsets[0], data_offsets[1])` is `<= lease.identity().byte_len`, non-negative, non-overlapping, and matches `shape.product() * dtype_bytes`, and maps `model.safetensors.index.json` multi-shard directories directly into `ModelLease` slices with **zero Python `torch.load` / `pickle` (`D13-39`)**.
   - **Pure-Rust `GGUF` v2/v3 Quantized & LoRA Writer (`D13-21`):** Complements `etalon-model::gguf` zero-copy reader with a streaming writer emitting `Q4_K` / `UD-Q4_K_XL` / `Q8_0` / `MXFP4` / `TERNARY_158` trunks and `GGUF` LoRA adapters — retiring `save_pretrained_gguf` in `synth_forge_train.py`.
   - **Bounded Static-Shape `ONNX` Subset Importer → `AnvilNpuGraph` (`D13-24`):** Parses static-shape operator DAGs (`MatMul`, `Gemm`, `Conv`, `LayerNorm`, `Relu`, `Silu`, `Gelu`, `Add`, `Mul`, `Transpose`, `Reshape` with compile-time constant dims) via a minimal zero-heap Protobuf wire reader into `anvil_npu` / `ForgeTensorGraph`, failing closed on dynamic control-flow (`If`, `Loop`, `Scan`, data-dependent `NonZero`).
   - **Pure-Rust `Zarr v3` (`ZEP0009` Sharded) 3D/4D Datacube Streamer + GPU Bitshuffle-LZ4 (`D13-10`, `D13-29`):** Parses `zarr.json` v3 chunk grids and inner shard index footers (`sharding_indexed` codec), streaming Zero-PHI 3D DICOM CT/MRI, climate, and `.m64` matter bricks into `EtalonDeviceArena` with warp bitshuffle + LZ4 decoding (`2×–4×` higher compression on smooth `FP16`/`FP32` scientific fields).
3. **`PleNvmeReader` + `SparseCoalescedGradRing` for 30B+ PLE/MoE Training on 8–24 GB GPUs (`D13-17`, `Rank #10`):**
   - Extends [`etalon-inference/src/qwen/ple_nvme.rs`](file:///c:/github/etalon/crates/etalon-inference/src/qwen/ple_nvme.rs#L42-L234) (`PleNvmeReader::from_lease` + `gather_rows_into`) with a bidirectional training ring: `etalon-nquin::GpuRadixSorter` sorts and run-length-deduplicates active n-gram row IDs per micro-batch (`<= 16,384` unique rows out of `30M+` total rows), gathers forward embeddings via `prefetch_stream`, reduces backward cotangents on-GPU per unique `row_id`, and streams compact `(u64 row_id, [bf16; 160] grad_row)` packets (`328 B/row` ≈ `5.1 MiB/step`) to host `AVX2`/`AVX-VNNI` threads applying sparse Lazy-AdamW / Muon updates into a mutable `QBDL` delta journal.

---

### 4.3 Universal `etalon-tokenizer`, `Q42LEX` Path C2 Pruning (`60%–75%`) & `BLT-D` Oral Mother-Tongue Byte Slabs

1. **Upgrading `etalon-model::tokenizer` (`TOKENIZER_SEMANTICS_VERSION = 2`, `D13-12`, `D13-23`, `D13-28`):**
   - Live [`etalon-model/src/tokenizer/`](file:///c:/github/etalon/crates/etalon-model/src/tokenizer/mod.rs) implements caller-buffered GPT-2/SmolLM GGUF tokenization (`TOKENIZER_SEMANTICS_VERSION = 1`). Wave `W1` extends `etalon-model::tokenizer` (keeping `v1` bit-identical!) with pure-Rust `tokenizer.json` and GGUF metadata support for **Qwen 3.5/4 Tiktoken-BPE**, **Gemma 4 SentencePiece-BPE**, and **Viterbi Unigram**, plus training-time **BPE-Dropout** ($p_{\text{drop}} = 0.10$ via stateless Philox seeds, `D13-12`, improving low-resource morphological robustness by `+2–3 BLEU`).
   - **Unicode Combining-Mark Fidelity (`D13-28`):** Explicitly forbids destructive `NFKC` normalization on multilingual/Indigenous spans so tonal diacritics, glottal stops (`ʼ` `U+02BC`), and combining marks survive round-trip encoding losslessly.
2. **Deterministic Path C2 `Q42LEX` Vocabulary Pruner (`60%–75%` LM-Head Reduction, `D13-05`):**
   - Replaces `is_protected_domain_token` and `prune_chat_vocabulary` in `synth_forge_train.py` (`L313–345`). Given a `152K–262K` base vocabulary (`V_teacher`), `prune_vocabulary_path_c2` retains `V_student` (`38K–84K` tokens, **`60%–75%` reduction in embedding + LM-head VRAM and chunked-CE FLOPs**) via a deterministic 5-tier retention lattice:
     1. *Mandatory Byte & Control Basis:* All `256` single-byte fallback tokens + declared `BOS`/`EOS`/structural control IDs.
     2. *VibeScript & RDF/SHACL Grammar Core:* All tokens covering `@prefix`, `@base`, `aura`, `pulse`, `law`, `using`, `did:q42:`, `urn:`, CURIE delimiters, SI/QUDT unit glyphs, and mathematical/WESL operators.
     3. *Mounted `Q42LEX` v4 Ontology & Namespace Terms:* Every subword reachable when tokenizing all namespace prefixes and local names inside the target domain's `.q42` `Q42LEX` v4 pages (`q42_lex_ns.rs`).
     4. *Protected BCP-47 & Indigenous Mother-Tongue Subwords:* All tokens tagged by or covering protected BCP-47 language corpora and IPA/orthographic registries (preventing majority-language frequency pruning from erasing minority human languages!).
     5. *Empirical Domain Corpus Top-$K$ Fill:* Ranked by domain `.q42`/`.vibe` TF-IDF log-likelihood up to target `(1 - r_prune) * V_teacher` (padded to a multiple of `128` for Tensor Core tile alignment!).
   - Emits a deterministic W3C CBOR-LD (`0xD9 0x0501`) table **`token_id_remap.cborld`** sealed inside `.p64` (`tokenizer_offset..checksum_offset`) mapping `student_id: u32 -> (teacher_id: u32, q42lex_fnv60_hash: u64, q42lex_blake3_hash: u64)` so GPU `DualModelMatryoshkaDistiller` gathers teacher logits in $O(1)$ and `ForgeLogLogic` dual-LSE SHACL sieves index `Q42LEX` bitmasks directly.
3. **`BLT-D` Dynamic Entropy-Patched Byte Latent Slabs for Orthography-Free Indigenous Oral Languages (`D13-02`, `D13-50`, `Rank #48`):**
   - Many Indigenous and endangered oral mother tongues lack standardized whitespace orthographies or are severely over-fragmented (`4–8×` token fertility penalty) by English/CJK-centric BPE merges (`D13-50`).
   - `etalon-model::tokenizer::blt_patch` implements **Byte Latent Transformer Dynamic Patching (`BLT-D`)**: a lightweight `2-layer` `GatedDeltaNet` byte-entropy micro-scorer (`< 2 MiB` weights) computes next-byte predictive Shannon entropy $H(b_t \mid b_{<t})$ in parallel across raw UTF-8 / phonetic IPA byte streams, placing patch boundaries wherever:
     $$H(b_t \mid b_{<t}) > \theta_{\text{global}} \quad \lor \quad H(b_t \mid b_{<t}) - H(b_{t-1} \mid b_{<t-1}) > \theta_{\text{monotonic}}$$
     (capped at `max_patch_bytes = 16`). A cross-attention / pooled n-gram hash encoder packs variable-length byte slabs into `[T_patches, D_model]` governed by static `patch_cu_seqlens` inside `G1` — achieving tokenization-free parity across all human languages while cutting autoregressive decode bandwidth by **`> 50%`**.

---

## 5. Module Decomposition (`< 500` Lines/File), Cross-Repo Dependency Ordering & Wave `W1`/`W3`/`W4` Packet Plan

### 5.1 Strict `< 500` LOC Directory-Backed Module Decomposition (`AGENTS.md` §0-B Compliant)

Every new or extended module across the five repositories is decomposed into single-responsibility files strictly **`< 500` lines/file** with disjoint ownership for parallel subagent execution:

| Repository & Crate | File Path (New or Extended) | Budgeted LOC | Single Responsibility & Frozen-ABI Contract |
| :--- | :--- | ---: | :--- |
| **`etalon` / `etalon-model`** | `src/p64/layout.rs` *(extend)* | `~485` *(split helpers to `layout_page64.rs` `~140` LOC so `<500`!)* | Note: `layout.rs` is currently `617` lines — extract new `P64_FLAG_PAGE_INDEXED_OFFSETS` (`1<<7`), `P64_FLAG_ROUTING_SIG_PAGE` (`1<<8`), `resolve_p64_blob_range_u64`, and `O-LoRA`/`VeRA`/`DoRA` role constants into `src/p64/page_indexed.rs` (`~180` LOC) with a 6-line re-export! |
| **`etalon` / `etalon-model`** | `src/p64/reader.rs` *(extend)* | `~360` | Enforce `MutuallyExclusiveOffsetFlags` (`LAYER_PACK & PAGE_INDEXED_OFFSETS`) and `u64` page-scaled bounds checking in `P64View::parse`. |
| **`etalon` / `etalon-model`** | `src/p64/basis_slab/{mod.rs, layout.rs, reader.rs, writer.rs}` | `~120 / ~240 / ~310 / ~290` | `#![no_std]` `.p64b` (`P64BasisSlabHeader` 128B, `P64BasisLayerEntry` 64B), dual `FP32`+`Q16.16` views, CRC-32C, `BasisSignatureVerifier` trait (0 PQC deps in `etalon-model`). |
| **`etalon` / `etalon-model`** | `src/tokenizer/{json_bpe.rs, unigram.rs, prune_c2.rs, blt_patch.rs}` | `~390 / ~310 / ~340 / ~360` | `tokenizer.json` Tiktoken/SentencePiece BPE + Philox BPE-Dropout, Unigram, Path C2 `60%–75%` `Q42LEX`/BCP-47 pruner + `token_id_remap.cborld`, and `BLT-D` byte patcher. |
| **`etalon` / `etalon-model-io`** | `src/lease/platform_unix.rs` | `~260` | POSIX (`Linux`, `macOS`, `Colab`) read-only `ModelLease` (`O_RDONLY|O_CLOEXEC`, `fstat`/`fstatfs`, `memmap2`, chunked SHA-256). |
| **`etalon` / `etalon-model-io`** | `src/safetensors/{mod.rs, reader.rs, writer.rs}` | `~90 / ~340 / ~280` | Multi-shard zero-copy `SafeTensors` over `Arc<ModelLease>` (`<= 64 MiB` header DoS cap, bounds validation) & streaming writer. |
| **`etalon` / `etalon-model-io`** | `src/gguf_writer/{mod.rs, quant_emit.rs, lora_emit.rs}` | `~110 / ~370 / ~240` | Pure-Rust `GGUF` v2/v3 quantized (`UD-Q4_K_XL`, `Q8_0`, `MXFP4`, `TERNARY_158`) & LoRA exporter retiring `save_pretrained_gguf`. |
| **`etalon` / `etalon-model-io`** | `src/onnx_subset/{mod.rs, wire.rs, lower.rs}` | `~80 / ~290 / ~320` | Zero-heap Protobuf reader & static-shape `ONNX` operator lowering to `AnvilNpuGraph` (fail-closed on dynamic control flow). |
| **`etalon` / `etalon-model-io`** | `src/zarr_v3/{mod.rs, shard_index.rs, bitshuffle_lz4.rs}` | `~100 / ~310 / ~290` | `Zarr v3` (`ZEP0009`) sharded 3D/4D scientific & Zero-PHI DICOM streamer + bitshuffle-LZ4 pre-filter. |
| **`etalon` / `etalon-model-io`** | `src/qbdl_io/{mod.rs, ioring_linux.rs, ioring_win.rs}` | `~130 / ~320 / ~310` | Tier IO-2 `4,096 B` `QBDL` v1 `.hmc` registered fixed-buffer async streamer (`io_uring` / Windows `IoRing` + opt-in `cuFile` FFI). |
| **`etalon` / `etalon-train`** | `src/io_pipeline/{mod.rs, feistel.rs, beta_schedule.rs, pinned_ring.rs, warp_lz4.rs}` | `~150 / ~140 / ~320 / ~380 / ~390` | 3-Tier `AnvilIoPipeline`, `FLAG_SANCTUARY` preflight gate, 4-round Feistel 0-RAM shuffle, `MariusGNN` `BETA` scheduler, `ZeroizeOnDrop` `AnvilPinnedRing` (`NQuinSchemaTag`), and GPU warp-LZ4 fallback. |
| **`etalon` / `etalon-train`** | `src/peft/{mod.rs, isolated_state.rs, olora_grouped.rs, pcgrad.rs, stiefel_qr.rs, dora_rtoft.rs, vera_philox.rs, merge_knots.rs}` | `~120 / ~210 / ~420 / ~230 / ~380 / ~390 / ~260 / ~370` | Roofline `K`-cartridge `O-LoRA` (`LoRA+`, `rsLoRA`, `PiSSA`/`LoRA-GA`), `[K]` state isolation, `< 5 µs` `PCGrad`, 2-pass DGKS + SRAM QR + `Q16.16` LSB polish, fused `DoRA`/`RTOFT`/`BOFT`, `< 100 KiB` `VeRA`, and `KnOTS`+`DARE`+`TIES` merger. |
| **`etalon` / `etalon-train`** | `src/dmos/{mod.rs, page_pool.rs, level2_router.rs, sanctuary_wipe.rs, ple_grad_ring.rs}` | `~130 / ~390 / ~410 / ~240 / ~380` | `16 KiB` `slot_page_table` (`DmosArenaPagingUniforms`, `0` recapture), CUDA L2 `PERSISTING` window, warp-resident *Arrow*+`PHATGOOSE`+Mahalanobis router, `< 1 ms` `SLOT_FLAG_SANCTUARY` zeroizer, and `SparseCoalescedGradRing`. |
| **`anvil` / `anvil-core`** | `src/p64_residency/{mod.rs, slot.rs, prefetch_cone.rs, w_tinylfu.rs, scheduler.rs}` | `~90 / ~190 / ~260 / ~280 / ~410` | Refactor `p64_residency.rs` (`474` LOC) into directory module keeping `HostResidencySlot` (`64 B`) & `MatryoshkaPrefetchPlan` (`32 B`) frozen; add `SLOT_FLAG_SANCTUARY`, active-LoD byte charging, 3D velocity-cone lookahead, `512 B` `W-TinyLFU` sketch, `2,500 ms` sticky hysteresis, and pan-cancellation epochs. |
| **`qualiaDB` / `qualia-p64-runtime`** | `src/routing_sig.rs` & `src/symbolic_bus_ring.rs` | `~390 / ~270` | `P64RoutingSignatureHeader` (`256 B`) + `P64RoutingSignatureTrailer` (`3,392 B`), `ML-DSA-65` sign/verify, `P64M_V5_KNOWN_FLAGS_MASK` update in `lib.rs`, and zero-heap `SymbolicBusRing` over `152 B` `SymbolicBusFrame`. |
| **`qualiaDB` / `qualia-p64-trunks`** | `src/basis_slab_auth.rs` | `~290` | Concrete `ML-DSA-65` `BasisSignatureVerifier` + `.p64b` dual `FP32`+`Q16.16` trunk exporter verified by `verify::check_lora_orthogonality`. |
| **`qualiaDB` / `qualia-p64-scorer`** | `src/ood_abstention.rs` | `~250` | `#![no_std]` `Q16.16` Mahalanobis + Free-Energy OOD abstention oracle & ECE calibration scorer shared with `Gate 6`. |
| **`qualiaDB` / `qualia-p64-remuneration`** | `src/dmos_attribution.rs` | `~280` | Multi-slot gate-mass normalization (`DmosActivationBatchAttributor`) emitting exact `SpecialistActivationSpan` slices per `cartridge_sha256`. |
| **`qualiaDB` / `qualia-core-db`** | `src/q42/nquin_schema_tag.rs` & `src/inference/s3_instrument_router.rs` | `~210 / ~330` | `NQuinSchemaTag` adapter across Core/Vault/QAP quins and `Tier S3` `0-param` `.q42` `SlgArena` deterministic `SemanticInstrument` dispatcher. |
| **`qap-compiler` / `qap-format-core`** | `src/dmos_quarantine.rs` | `~240` | `QuarantinedDmosPackage` → `ActivatedDmosLease` (`collect != activate` enforcement over `sanctuary://qap/staging/collected` + `QECP-87` preflight). |
| **`synth` / `synth-p64-forge`** | `src/gate6_routing_cal.rs` | `~380` | `ArenaGateId::Gate6DecentralisedRoutingCalibration` (unit-variance gain `[9500..10500 bps]`, Platt temperature `ECE <= 250 bps`, `>= 9500 bps` OOD abstention, pairwise Commons non-regression) & `PHATGOOSE` post-hoc gate fitter. |

---

### 5.2 Cross-Repository Dependency DAG & Zero-Cycle Layering

```mermaid
flowchart TD
    ANVIL["1. anvil (anvil-core: 64B HostResidencySlot, W-TinyLFU, 3D Cone; anvil-gpu: H0-H6 Profiles) — #![no_std], 0 PQC deps"]
    EMODEL["2. etalon (etalon-model: 64-TiB .p64 Page Offsets, .p64b BasisSlab Layout, Q42LEX Path C2 & BLT-D Tokenizer) — 0 PQC deps"]
    EMODELIO["3. etalon (etalon-model-io: Win+Unix ModelLease, SafeTensors, GGUF Writer, ONNX Subset, Zarr v3, QBDL io_uring/IoRing)"]
    ETRAIN["4. etalon (etalon-forge + etalon-train + etalon-nquin: AnvilIoPipeline, K-Cartridge O-LoRA/DoRA/RTOFT/VeRA, 16 KiB DMoS Pager & Level-2 Warp Router)"]
    QDB["5. qualiaDB (qualia-vault -> qualia-p64-runtime [P64RoutingSignature ML-DSA-65, 152B SymbolicBusFrame] -> qualia-p64-trunks [.p64b Signer] / scorer / remuneration / qualia-core-db [Tier S3 SlgArena])"]
    QAPC["6. qap-compiler (qap-format-core: 64B .qap/.qar QECP-87 + collect != activate DMoS Quarantine)"]
    SYNTH["7. synth (synth-p64-forge: Gate 1..6 Arena Calibration, PHATGOOSE Fitter, 100% Retirement of synth_forge_train.py)"]

    ANVIL --> ETRAIN
    EMODEL --> EMODELIO --> ETRAIN
    EMODEL --> QDB
    ANVIL --> QDB
    ETRAIN --> SYNTH
    QDB --> SYNTH
    QAPC --> SYNTH
```

**Strict Architectural Boundary Rules Preserved:**
1. **`etalon/prism` & `prism-types`:** **`0` lines modified** (`#![no_std]`, `#![forbid(unsafe_code)]` WebGPU boundary remains completely untouched).
2. **No Circular `etalon ↔ qualiaDB` Cargo Dependencies:** `etalon-model` and `etalon-train` operate over pure `#[repr(C)]` byte layouts (`P64BasisSlabHeader`, `P64RoutingSignatureHeader`, `NQuinWire`, `AnvilPinnedSlabHeader`) without depending on `qualia-core-db` or `ml-dsa`; `qualiaDB` and `synth` depend upward on `etalon` and inject `ML-DSA-65` / `QECP-87` cryptographic verification and `.q42` `SlgArena` bindings cleanly.

---

### 5.3 Phased Wave `W1` / `W3` / `W4` (and `W5` Hook) Swarm Execution Packet Plan

| Packet ID | Wave | Target Repo & Crate(s) | Anchoring Dossier IDs | Disjoint Owned Files | Deterministic Verification & Release Gate |
| :--- | :---: | :--- | :--- | :--- | :--- |
| **`PKT-W1-IO1`** | **`W1`** | `etalon` (`etalon-model`) | `D13-14`, `D13-15`, `D07-24`, `D13-48` | `crates/etalon-model/src/p64/{page_indexed.rs, reader.rs, basis_slab/*}` | `64 B` `P64WeightHeader`/`P64TensorEntry` ABI assertions pass; `LAYER_PACK \| PAGE_INDEXED_OFFSETS` fails closed; simulated `> 4 GiB` (`64 TiB` offset math) & `.p64b` dual `FP32`+`Q16.16` CRC-32C roundtrip pass with `0` heap allocs on `P64View::parse`. |
| **`PKT-W1-IO2`** | **`W1`** | `etalon` (`etalon-model-io`) | `D13-06`, `D13-10`, `D13-16`, `D13-21`, `D13-24`, `D13-45` | `crates/etalon-model-io/src/{lease/platform_unix.rs, safetensors/*, gguf_writer/*, onnx_subset/*, zarr_v3/*}` | Windows NTFS + Unix `ModelLease` parity; `SafeTensors` rejects `> 64 MiB` & out-of-bounds headers fail-closed; CWE-502-free multi-shard `SafeTensors` ↔ `.p64` ↔ `GGUF` lossless roundtrip. |
| **`PKT-W1-TOK`** | **`W1`** | `etalon` (`etalon-model`) + `qualiaDB` (`qualia-p64-trunks`) | `D13-05`, `D13-12`, `D13-23`, `D13-28`, `D07-42` | `crates/etalon-model/src/tokenizer/{json_bpe.rs, unigram.rs, prune_c2.rs}`, `crates/qualia-p64-trunks/src/basis_slab_auth.rs` | Exact Tiktoken/SentencePiece parity vs. golden Qwen4/Gemma4 vectors; Path C2 prunes `60%–75%` tokens while retaining `100%` of `@prefix`/`aura`/`pulse`/`Q42LEX` v4/BCP-47 Indigenous fixtures; `.p64b` passes `ML-DSA-65` + `check_lora_orthogonality`. |
| **`PKT-W3-PIPE`** | **`W3`** | `etalon` (`etalon-model-io`, `etalon-train`) + `qualiaDB` (`qualia-core-db`) | `D13-01`, `D13-03`, `D13-04`, `D13-06..09`, `D13-13`, `D13-18..20`, `D13-27`, `D13-32..35` | `crates/etalon-model-io/src/qbdl_io/*`, `crates/etalon-train/src/io_pipeline/*`, `crates/qualia-core-db/src/q42/nquin_schema_tag.rs` | `> 10 GB/s` 4-core `lz4_flex` `.q42` throughput; `FLAG_SANCTUARY = 0x0040` hard-blocked on Posture P2; 4-round Feistel bijectivity verified over $10^7$ indices (`0 B` index RAM); `BETA` cuts SuperBlock loads `>= 3×`; `ZeroizeOnDrop` verified on `AnvilPinnedRing`. |
| **`PKT-W3-PEFT`** | **`W3`** | `etalon` (`etalon-train`, `etalon-model`) | `D07-01..06`, `D07-08..17`, `D07-25`, `D07-30`, `D07-33..36`, `D07-41`, `D13-02` | `crates/etalon-train/src/peft/*`, `crates/etalon-model/src/tokenizer/blt_patch.rs` | Concurrent $K$-cartridge training (`H3: K=4`, `H4: K=8`, `H5: K=16`) with injected NaN in slot `0` leaving slots `1..K-1` bit-exact (`IsolatedCartridgeTrainState`); post-step DGKS+QR+LSB polish passes `qualia-p64-trunks` `Q16.16` `tol_q16 <= 16` `100%` of steps; `VeRA` `< 100 KiB`; `BLT-D` byte-slab parity on oral BCP-47 test pack. |
| **`PKT-W4-RES`** | **`W4`** | `anvil` (`anvil-core`) + `qap-compiler` (`qap-format-core`) | `D21-06`, `D21-09`, `D21-19`, `D21-24`, `D21-30`, `D21-34..38` | `crates/anvil-core/src/p64_residency/*`, `crates/qap-format-core/src/dmos_quarantine.rs` | `HostResidencySlot` (`64 B`) ABI unchanged; `W-TinyLFU` + `2,500 ms` sticky dwell eliminates 2-domain ping-pong thrashing; `LargeHostForbiddenInLiveSim` / `FieldPhase` enforced; `collect != activate` blocks unapproved `.qap` routing fail-closed. |
| **`PKT-W4-DMOS`** | **`W4`** | `qualiaDB` (`qualia-p64-runtime`, `scorer`, `core-db`) + `etalon` (`etalon-train`) | `D21-01..04`, `D21-07..08`, `D21-17`, `D21-20`, `D21-26..29`, `D21-33`, `D07-07`, `D07-27`, `D13-17` | `crates/qualia-p64-runtime/src/{routing_sig.rs, symbolic_bus_ring.rs}`, `crates/qualia-p64-scorer/src/ood_abstention.rs`, `crates/qualia-core-db/src/inference/s3_instrument_router.rs`, `crates/etalon-train/src/dmos/*` | **`< 1.5 ms`** `LoD 3` specialist hot-swap with **`0` `cuMemAlloc` and `0` `CUgraphExec` recaptures** across 1,000 continuous swaps; `< 5 µs` warp-resident *Arrow*+`PHATGOOSE` scoring; `152 B` `SymbolicBusFrame` Qwen4↔Gemma4↔MicroP64 roundtrip; **`< 1.0 ms`** `SLOT_FLAG_SANCTUARY` duress zeroization verified while Commons slots continue uninterrupted. |
| **`PKT-W4-G6`** | **`W4`→`W5`** | `synth` (`synth-p64-forge`) + `qualiaDB` (`qualia-p64-remuneration`) | `D21-05`, `D21-18`, `D21-25`, `D21-39`, `D07-28`, `D07-38` | `crates/synth-p64-forge/src/gate6_routing_cal.rs`, `crates/qualia-p64-remuneration/src/dmos_attribution.rs` | `Gate 6` rejects `10×` norm-inflated rogue adapters fail-closed, enforces `ECE <= 250 bps` & `>= 9500 bps` OOD abstention, signs `P64M` v5 + `P64RoutingSignature` across distinct Node A/B keys, and reconciles multi-specialist gate-mass `SpecialistActivationSpan` `3,496 B` receipts with zero-leakage `10,000 bps` pool conservation (completing 100% retirement of `vendor/colab/synth_forge_train.py`). |

---

## 6. Hard CI Anti-Regression Guardrails (`D07`, `D13`, `D21` `REJECT_HINDERANCE` Locks)

To prevent PyTorch anti-patterns from ever re-entering `etalon`, `qualiaDB`, `anvil`, `qap-compiler`, or `synth`, `synth-audit` (`synth_audit_codebase` & `synth_audit_conform`) enforces eight fail-closed CI checks across Waves `W1`–`W5`:

1. **Frozen ABI Size & Offset Lock:** Compile-time `const _: () = assert!(...)` guards verify `P64WeightHeader == 64`, `P64TensorEntry == 64`, `P64CartridgeManifestHeader == 224`, `SymbolicBusFrame == 152`, `InstanceState64 == 64`, `ActiveCue64 == 64`, `HostResidencySlot == 64`, `P64InvocationReceipt == 3_496`, `Q42VolumeHeader == 256`, and `QualiaSuperBlock == 40_960` on `x86_64`, `aarch64`, and `wasm32`.
2. **Zero `etalon/prism` Diff Gate:** `git diff --exit-code etalon/prism etalon/prism-types` MUST pass with `0` changed lines across every training/PEFT/`DMoS` PR.
3. **Zero Pickle / Python `torch.load` (`CWE-502`) Gate (`D07-48`, `D13-39`):** Static codebase scan rejects `.pt`, `.pth`, `.pkl`, `torch.load`, `pickle`, and `num_workers` outside archival migration tests, accepting only `SafeTensors`, `.p64`, `.p64b`, `GGUF`, `Zarr v3`, `.q42`, `QBDL` v1 `.hmc`, and `.qap`/`.qar`.
4. **Zero `cuMemAlloc` / Zero `CUgraphExec` Recapture During `DMoS` Hot-Swap (`D07-45`, `D07-50`, `D21-45`):** Driver allocation-hook counters assert `alloc_calls == 0` and `graph_exec_instantiate_calls == 0` across steady-state `G1`/`G2`/`G3` training steps and `LoD 3 ↔ LoD 0` specialist swaps (banning `AdaLoRA`-style mid-run shape mutation).
5. **Sanctuary Airlock & `< 1 ms` Zeroization Gate (`D07-46`, `D13-19`, `D21-17`, `D21-47`):** Adversarial unit tests verify that `FLAG_SANCTUARY = 0x0040` `.q42` blocks fail closed in Posture P2 `AnvilIoPipeline`, `SLOT_FLAG_SANCTUARY` cartridges fail closed in `KnOTS`/`TIES` `.p64b` merges and Q-CDN uploads, and duress unmount reads back `100%` `0x00` across every scrubbed `16 KiB` device frame and `AnvilPinnedRing` slot in `< 1,000 µs`.
6. **Mandatory `NQuinSchemaTag` & Mutual-Exclusion Flag Gate (`D13-46`, `D13-48`):** `AnvilPinnedRing` rejects `schema_tag == 0` slabs, and `P64View::parse` rejects `P64_FLAG_LAYER_PACK | P64_FLAG_PAGE_INDEXED_OFFSETS` fail-closed.
7. **Zero Raw `.q42` Disk-to-GPU Uncompressed DMA & Zero `hmc-kit` `.p64` Misuse (`D13-38`, `D13-40`):** Raw `cuFile` is restricted strictly to uncompressed `4,096 B`-aligned `QBDL` v1 cohorts on opt-in Linux `H5` nodes (never `.q42` LZ4 SuperBlocks), and `hmc-kit` retains its `65,536 B` `TIER_B_HMC_CREST_MAX_BYTES` ceiling.
8. **Human-Rights Vocabulary & Zero Banned Terminology Gate:** `synth-audit` enforces `CC BY-NC-ND 4.0` attribution headers, `USD 0` `BlindedHumanitarianCredential` natural-person exemption parity, and strictly zero banned terminology hits across all code, schemas, and documentation.
