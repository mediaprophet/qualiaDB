# Anvil Hardware Capability, `NodeProfile64` & Multi-Display Scaling Standard

- **Spec ID:** `WCTS-0040`
- **Version:** `1.0.0` (20 December 2026)
- **Standards Body:** Web Civics Standards Track *(External SDO Liaison: None / TBA)*
- **Maturity Status:** Normative Specification
- **Code Alignment Baseline:**
  - **Implemented (`anvil@main` / `0334faa`):** `anvil-core` (`#![no_std]` `node_profile.rs` `NodeProfile64` N0–N4 layout & advertising gate, `ir.rs` 48-byte `AnvilInstruction` / `AnvilOpcode` / `AnvilDispatchTable`, `id_fabric.rs` `AttestationTier` / `IdentifierKind` / `AnvilContext` / `SanctuaryPolicy`, `register.rs` capability bitmasks & `ComputeUnitDescriptor`, `q42_wire.rs` `Q42Header` & 48-byte `AnvilNquin` SuperBlock), `anvil-gpu` (`adapter_probe.rs` `AdapterReport` / `etalon_bind_gpu`, `specializer.rs` `SpecializerHints` / `hints_for_pci`), `schemas/hardware_ontology.yaml` (5 seeded hardware baseline profiles), `docs/NODE-PROFILE.md`, and `qualiaDB::identity::anvil_policy` N2 fail-closed gate.
  - **Implemented (`anvil@0.0.41.6` rev `1280ad7640b85444279f9ce16eb7c94c6635b820` pinned by `etalon@0.0.41.6`):** `anvil_gpu::AnvilHwProfile` (`H0WasmWebGl2` .. `H5ExhibitionCinema`), `FidelityTier`, `AssuranceClass`, `ColabWorkerProfile`, `EmfSinkOverride`, and `AnvilPipelineOverrides` emitting the 18 canonical `etalon::anvil::overrides` constants consumed by `etalon-wgsl-forge::wesl_stdlib::anvil_bridge`.
  - **Proposed / Queued (`WP-SOTA-17`, `WP-SOTA-21`, `WP-SOTA-22` — status `OPEN` in `WIP/docs/sota-render-work-packets.json`):** End-to-end live-renderer `H0–H5` specializer parity suite (`WP-SOTA-17`); `AnvilHwProfile::H6MultiDisplay`, declarative `display-rig.q42.yaml`, per-adapter `GpuResidencyContext`, `MultiGpuStrategy`, and `OutputAdaptationMode::Out07MultiFrustumDisplay` (`WP-SOTA-21`); `<= 2 KiB` `FrameSyncPacket` networked coordinator/node sync, two-stage global exposure reduction, and PTP/Genlock/`SoftPace` clock-sync ladder (`WP-SOTA-22`).
- **Canonical Namespaces:** `https://ns.civics.au/*` (`anvil:`, `qhmc:`, `qdb:`, bridged to `https://dev.civics.au/ns/anvil#` and `https://dev.civics.au/ns/q42#` in `hardware_ontology.yaml`)
- **License:** Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0 / PC-PAYDOWN-1.0

---

## 1. Scope & Architectural Separation

Anvil is the `#![no_std]` hardware-facts, silicon attestation slot, tile-IR, and GPU/rig specialization layer for the QualiaDB / Etalon / Webizen stack. Anvil strictly observes and reports **hardware facts** without importing QualiaDB semantic types, granting Sanctuary Mode, or independently advertising a hardware-attested vault:

- **Anvil owns:** CPU/SIMD/crypto/entropy/IOMMU probes, seeded hardware SKU ontologies (`assets/anvil_ontology.q42`), machine-local `NodeProfile64` (`NP64`), GPU PCI + Vulkan `deviceUUID` binding (`anvil-gpu`), 48-byte `AnvilInstruction` tile opcodes, and `H0–H6` shader/streaming specialization profiles.
- **QualiaDB owns:** Human Agency consent, `did:q42` / `did:qi` binding, Sanctuary Mode unlock (`grant_sanctuary_mode`), sealed machine-anchor calibration, and fail-closed vault advertising decisions (`identity::anvil_policy`).
- **Master Immutability Invariant:** Hardware tiers `H0–H6` operate strictly as **read-only runtime streaming and shader specialization views** over immutable `.hmc` / `.10d` / `.m64` / `.emf` / `.qac` Masters. Authoring on a phone (`H0`/`H1`) **MUST NEVER** downsample or flatten a canonical Master.

---

## 2. `NodeProfile64` (`NP64`) 64-Byte Binary Wire Format

`NodeProfile64` (`anvil-core/src/node_profile.rs`) is a machine-local 64-byte (`NODE_PROFILE_BYTES = 64`) binary artifact written by `anvil-scraper probe` to `assets/anvil_node_profile.np64` (resolved by QualiaDB via `ANVIL_NODE_PROFILE`, else `{QUALIA_STORAGE_PATH}/anvil_node_profile.np64`). All multi-byte fields are **little-endian**.

### 2.1 Fixed 64-Byte Layout (`#[repr(C)]`)

| Offset | Size | Type | Field | Normative Contract |
| ---: | ---: | :--- | :--- | :--- |
| `0` | `4` | `[u8; 4]` | `magic` | Exact ASCII bytes `NP64` (`NODE_PROFILE_MAGIC`). |
| `4` | `2` | `u16` | `version` | `NODE_PROFILE_VERSION = 1`. |
| `6` | `1` | `u8` | `attestation_tier` | `AttestationTier` discriminant (`0..=4`; values `> 4` fail with `BadTier`). |
| `7` | `1` | `u8` | `flags` | Hardware capability & readiness bitmask (Section 2.2). |
| `8` | `8` | `u64` | `hardware_fingerprint` | 64-bit FNV-1a fingerprint of the machine-anchor body. |
| `16` | `16` | `[u8; 16]` | `gpu_device_uuid` | Vulkan `VkPhysicalDeviceIDProperties::deviceUUID` (`[0; 16]` until Etalon N3 bind; DXGI LUID and WebGPU `adapter.info` **MUST NOT** populate this slot). |
| `32` | `4` | `u32` | `isolation` | Isolation bitmask (`ISO_VTX_EPT`, `ISO_VTD_IOMMU`, `ISO_ARM_EL2_PKVM`, `ISO_ARM_SMMU`, `ISO_INTEL_CET`, `ISO_ARM_PAC_MTE`). |
| `36` | `4` | `u32` | `crypto` | Crypto ISA bitmask (`CRYPTO_VAES`, `VPCLMULQDQ`, `SHA_NI`, `AES_NI`, `ARM_PMULL`, `ARM_SHA2`, `ARM_SHA3`, `KEY_LOCKER`). |
| `40` | `4` | `u32` | `entropy` | Entropy bitmask (`ENTROPY_RDSEED`, `RDRAND`, `ARM_RNDR`, `TPM2`, `SECURE_ENCLAVE`, `TITAN_M2`). |
| `44` | `4` | `u32` | `compute` | Compute bitmask (`CAP_AVX2`, `AVX_VNNI`, `NEON_DOTPROD`, `ARM_I8MM`, `WGSL_DP4A`, `VK_COOP_MATRIX`, `HW_RAY_TRACING`, `WASM_RELAXED_SIMD`). |
| `48` | `2` | `u16` | `vendor_id` | Probed display GPU PCI vendor ID (when `PROFILE_PCI_IS_GPU` is set), else CPU vendor ID. |
| `50` | `2` | `u16` | `device_id` | Probed display GPU PCI device ID, else `0`. |
| `52` | `4` | `u32` | `arch_stepping` | CPUID leaf-1 EAX (family/model/stepping). |
| `56` | `8` | `u64` | `checksum` | 64-bit FNV-1a (`fnv1a64`) computed over bytes `[0..56]`. |

**Ephemeral MAC Exclusion:** Spoofable OS/network MAC addresses **MUST NOT** be serialized into `NodeProfile64`.

### 2.2 `flags` Bitmask

| Bit | Constant | Mask | Meaning |
| ---: | :--- | :--- | :--- |
| `0` | `PROFILE_HAS_GPU_UUID` | `0x01` | 16-byte Vulkan `gpu_device_uuid` is non-zero. |
| `1` | `PROFILE_HAS_IOMMU` | `0x02` | IOMMU table present (ACPI DMAR/IVRS/IORT, Linux `/sys/class/iommu`, or Apple Silicon DART). |
| `2` | `PROFILE_HAS_VTX` | `0x04` | VT-x / EPT hardware virtualization (`ISO_VTX_EPT`) detected. |
| `3` | `PROFILE_SANCTUARY_HW_READY` | `0x08` | Anvil `verify_sanctuary_policy(SanctuaryPolicy::hardware_isolated())` satisfied — **never** grants Sanctuary Mode alone. |
| `4` | `PROFILE_PCI_IS_GPU` | `0x10` | `vendor_id` / `device_id` represent a probed display GPU PCI pair. |

### 2.3 `AttestationTier` & N1–N4 Hardware-Attested Vault Advertising Gate

| Value | `AttestationTier` | Silicon Provenance Class |
| ---: | :--- | :--- |
| `0` | `SiliconRoot` | Non-exportable silicon root (TPM 2.0 EK, Apple Secure Enclave, Titan M2 StrongBox). |
| `1` | `DieSerial` | Fused die / bus serial (Vulkan `deviceUUID`, NVMe EUI-64, CPUID stepping). |
| `2` | `TimingPuf` | Empirical calibration timing fingerprint. |
| `3` | `BoardTable` | Mutable board tables (SMBIOS / DMI). |
| `4` | `EphemeralHint` | Ephemeral OS / network hints (hostname, active MAC). |

**Four-Stage N1–N4 Gate (`docs/NODE-PROFILE.md`):**
- **N1 (Live Probe):** `anvil-scraper probe` scrapes CPU crypto/entropy/SIMD, IOMMU table presence, and display PCI IDs, leaving `gpu_device_uuid` zeroed.
- **N2 (QualiaDB Fail-Closed Read):** `qualia-core-db::identity::anvil_policy` parses the `.np64` file; a missing, truncated, or checksum-invalid file returns `AttestationClaimError` (never a silent `false`). Unlocking Sanctuary Mode still requires explicit Human Agency consent.
- **N3 (Etalon GPU Die Bind):** Etalon calls `anvil_gpu::etalon_bind_gpu` and `NodeProfile64::bind_gpu_device_uuid(uuid)` with Vulkan `deviceUUID`. Post-seal UUID drift trips Sanctuary hardware readiness.
- **N4 (Advertising Gate):** `NodeProfile64::supports_attested_vault_advertising()` returns `true` **if and only if**:
  1. `attestation_tier <= AttestationTier::DieSerial` (`<= 1`; else `AdvertisingDeny::TierTooWeak`),
  2. `PROFILE_HAS_IOMMU` is set (else `AdvertisingDeny::MissingIommu`), AND
  3. `PROFILE_HAS_GPU_UUID` is set (else `AdvertisingDeny::MissingGpuUuid`).
  Product UI and `webizen-host-attestation` **MUST NOT** emit the claim `"hardware-attested vault"` unless all N2–N4 checks succeed.

---

## 3. `#![no_std]` Tile IR, Dispatch Table & `.q42` Hardware Ontology SuperBlock

### 3.1 48-Byte `AnvilInstruction` & `AnvilOpcode` (`anvil-core/src/ir.rs`)

`AnvilInstruction` (`#[repr(C, align(16))]`, exact size `48` B, matching `NQuin` cache-line geometry) defines the Etalon-facing tile vocabulary:

- **Layout:** `opcode: u16` | `policy_flags: u16` (`POLICY_SANCTUARY = 1<<0`, `POLICY_ZERO_COPY = 1<<1`, `POLICY_DETERMINISTIC_FP = 1<<2`) | `element_count: u32` | `src_a_offset: u64` | `src_b_offset: u64` | `dst_offset: u64` | `inline_params: [u8; 16]`.
- **Opcodes (`AnvilOpcode`):**
  - `0x0101` `OpDot4I8PackedTile`, `0x0102` `OpMatVecQ4KBlock`, `0x0103` `OpNquinSieveSetMatch`
  - `0x0201` `OpManifold10DProject`, `0x0202` `OpRayMarchStepField`
  - `0x0301` `OpAesGcmSealBlock`, `0x0302` `OpSha256HashBlock`
- **`AnvilDispatchTable`:** Holds pre-bound host tile pointer `dot_u8_i8_tile: Option<unsafe fn(*const u8, *const i8, usize) -> i32>`, `workgroup_size: u16` (default `64`), and `simd_width: u16` (default `16`).

### 3.2 Hardware Ontology `.q42` SuperBlock (`q42_wire.rs`, `hardware_ontology.yaml`)

- **Header (`Q42Header`, `64` B, `#[repr(C, align(16))]`):** Magic `b"Q42\x01"`, `schema_version = 1`, `flags` (`Q42_FLAG_ONTOLOGY = 1`, `MACHINE_STATE = 2`, `SANCTUARY = 4`), `record_count: u64`, `hardware_fingerprint: u64`, `domain_offsets: [u64; 4]`, `header_checksum: u64` (`fnv1a64(&bytes[..56])`).
- **48-Byte `AnvilNquin`:** `vendor_id: u16`, `device_id: u16`, `arch_stepping: u32`, `domain: u32` (`0x01` Compute, `0x02` Memory, `0x03` Crypto, `0x04` Isolation, `0x05` ID Fabric), and `payload: [u8; 36]` (`ComputeUnitDescriptor` packing EU/SM count, SIMD width, clock, workgroup size, instruction mask, TDP, INT8 GOPS, crossover threshold bytes, subgroup min/max, media engines, NPU revision, and `MemoryRoute`: `0=CpuCacheCoherent`, `1=UnifiedZeroCopyHost`, `2=DiscretePcieDma`, `3=DedicatedAccelerator`).
- **Seeded SKU Baselines (`hardware_ontology.yaml`):** `Intel_i9_14900HX_Package` (`0x8086:0xA788`, workgroup `64`, `UnifiedZeroCopyHost`), `Workstation_AVX2_RTX_A2000` (`0x10DE:0x2531`, workgroup `256`, `coop_matrix`, `hw_ray_tracing`, `DiscretePcieDma`), `Mobile_AVX2_UHD620`, `Apple_Silicon_Unified`, and `Arm64_Mobile_Tensor`.

---

## 4. `H0–H6` Capability Profiles & Adaptive `.hmc` Tier-0..4 Streaming Routing

### 4.1 `H0–H6` Hardware Specialization Matrix

`H0–H5` pipeline override constants are **Implemented** in `anvil-gpu@0.0.41.6` (18 `etalon::anvil::overrides` constants); `H6MultiDisplay` and end-to-end live-renderer wiring are **Proposed / Queued** in `WP-SOTA-17`, `WP-SOTA-21`, and `WP-SOTA-22`:

| Profile | Enum / Target Class | Meshlet Error Cut & SVT Cap | Lighting / Shadows / GI | Implementation Status |
| :--- | :--- | :--- | :--- | :--- |
| **`H0`** | `H0WasmWebGl2` (WebGL2 / Entry Phone) | Static LOD2–3; KTX2 `<= 512²` | 1 sun + 4 local; 1–2 CSM; SH + `64²` sky | **Implemented** (`anvil-gpu` + Prism GLSL ES 300); live parity **Queued** (`WP-SOTA-17`) |
| **`H1`** | `H1MobileWebGpu` (Mobile WebGPU) | Meshlet `<= 4 px`; SVT `<= 1K` | Clustered Forward+ (32); 3 CSM; SH + SSAO | **Implemented** (overrides); live parity **Queued** (`WP-SOTA-17`) |
| **`H2`** | `H2DesktopIgpu` (Desktop iGPU / Unified) | Meshlet `<= 2 px`; SVT `<= 2K` | Clustered (64) + LTC; 4 CSM; DDGI + GTAO | **Implemented** (overrides); live parity **Queued** (`WP-SOTA-17`) |
| **`H3`** | `H3DesktopDgpu` (Discrete Desktop GPU) | Meshlet `<= 1 px`; SVT `<= 4K` | VisBuffer/Clustered (256+); 4 CSM/VSM; DDGI | **Implemented** (overrides); live parity **Queued** (`WP-SOTA-17`) |
| **`H4`** | `H4WorkstationRayQuery` (`RAY_QUERY` / L4) | Meshlet `<= 0.75 px`; SVT `<= 8K` | ReSTIR DI; RT Shadows/Reflections; Surfel GI | **Implemented** (overrides); live parity **Queued** (`WP-SOTA-17`) |
| **`H5`** | `H5ExhibitionCinema` (`A100`/`H100` 4K–8K+) | Meshlet `<= 0.5 px`; SVT `<= 16K` + EXR | Full ReSTIR / Spectral Path-Traced GI (`STU-10`) | **Implemented** (overrides); live parity **Queued** (`WP-SOTA-17`) |
| **`H6`** | `H6MultiDisplay` ($N \ge 1$ displays, $G \ge 1$ GPUs, $K \ge 1$ hosts) | Per-GPU frustum-only meshlets (`<= 0.5–1 px`) + SVT | World-space RT/DDGI (SSR disabled across seams) + `OUT-07` | **Queued** (`WP-SOTA-21`, `WP-SOTA-22`) |

### 4.2 Adaptive `.hmc` `Tier-0..4` Chunk Streaming Routing (`WCTS-0020` / `WP-SOTA-13B`)

Anvil hardware profiles select which 4 KB-aligned `QBDL` v1 chunks from `qhmc:OntologicalIndex` (`tier_chunk_table`) are paged into VRAM without touching the Master:
- **`Tier-0`:** Semantic index, coarse bounding envelopes, and low-poly preview proxies (always streamed first on `H0–H6`).
- **`Tier-1`:** Mobile/WebGL2 `<= 512²`–`1K` KTX2 mip-tails and coarse meshlet cuts (`H0–H1`).
- **`Tier-2`:** Desktop `2K`–`4K` SVT tiles, `MAT5` maps, and full-density meshlet clusters (`H2–H3`).
- **`Tier-3`:** Workstation `8K`–`16K` UDIM tiles, `SKL2` biomechanical/cloth strata, and high-rate `.emf`/`.qac` cubes (`H4–H5`).
- **`Tier-4`:** Archival lossless 16-bit OpenEXR, micro-scale meronymy (`hasCellularSample` / Assistive Micro Lens uplift), and `L6QuantumPhysics` scientific fields (`H5–H6` / burst offload).

---

## 5. Multi-Display, Multi-GPU & Networked Rig Architecture (`H6MultiDisplay` — Proposed / Queued `WP-SOTA-21` & `WP-SOTA-22`)

All multi-screen configurations share one topology-agnostic hierarchy without hardcoded display counts or dome-only assumptions:
**`Rig` -> `Host Node (k = 1..K)` -> `GPU Adapter (g = 1..G_k)` -> `Display / Frustum (n = 1..N)`**.

### 5.1 Declarative Display Rig Manifest (`display-rig.q42.yaml`)

Declares:
- **Host & GPU Inventory:** `node_id`, `QECP` public key, LAN/RDMA endpoint, per-host GPU adapter (`pci_bus_id` / `luid` / `device_uuid`), `AnvilHwProfile`, VRAM budget, and `MultiGpuStrategy`.
- **Per-Display Optical Geometry:** 3D pose and physical dimensions, bezel compensation, asymmetric off-axis frustums or spherical/cylindrical sectors (`OUT-02` + `OUT-07MultiFrustumDisplay`), optional geometric warp mesh + soft-edge photometric blend + black-level lift mask (zero-cost no-op on direct-view monitors), and per-display 3D color LUT + transfer curve (`sRGB`, `DCI-P3`, `Rec.2020 ST-2084 PQ`, `HLG`).
- **Zero-Overhead Local Fast Path ($K=1, G=1, N \in [2..6]$):** Bypasses all networking, warp meshes, and edge-blending against one shared `GpuResidencyContext`.

### 5.2 Multi-GPU Residency & Scheduling (`MultiGpuStrategy`, $G > 1$)

- Immutable `.hmc` Masters are memory-mapped once in shared host RAM; every physical GPU owns an isolated `GpuResidencyContext` (handles created on GPU A are **never** bound on GPU B). Cross-GPU ordering uses hardware timeline semaphores (`VK_KHR_external_semaphore` / DX12 Shared Fences / Metal `MTLSharedEvent`).
- **Four Admitted Strategies (Naive AFR Disallowed):** `PerDisplayAffinity` *(default)*, `CrossAdapterPresent` (DMA-BUF / DXGI shared handle / `VK_KHR_external_memory` / PCIe P2P), `SplitFrameTile` (weighted by `ema_gpu_ms` with guard-band overlap), and `HeterogeneousOffload` (secondary GPU async DDGI/DAG/SVT/XPBD/path-trace). Naive Alternate-Frame Rendering (AFR) is **FORBIDDEN** because it breaks temporal TAA/GTAO/DDGI coherence.

### 5.3 Networked Control Plane (`<= 2 KiB` `FrameSyncPacket`) & Sync Ladder ($K > 1$)

- **`FrameSyncPacket` (`<= 2 KiB/frame`, `< 1 Mbps/node` at 60–120 Hz):** Broadcast by the Rig Coordinator over mutual-`QECP`/`CRY-02` QUIC or authenticated UDP multicast carrying `frame_id`, `target_present_tai_ns`, `sim_tick_ns`, `rig_root_pga_motor`, `halton_jitter_idx`, `global_exposure_ev`, `global_sun_sky_state`, `scene_mutation_seq`, and `qecp_session_mac`.
- **Two-Stage Hierarchical Global Exposure Lock:** Each GPU reduces a `256-bin` (`1 KiB`) luminance histogram -> host reduction -> Coordinator global reduction into a single `(exposure_ev, white_balance_rgb, bloom_threshold)` with `OUT-05` Harding `< 3 Hz` guard applied to `frame_id + 1`. Per-screen auto-exposure is **FORBIDDEN** across linked displays.
- **Sync Degradation Ladder:** Hardware Genlock (`Quadro Sync` / `FirePro S400` / `SMPTE ST 2059`) -> **IEEE-1588 PTP (`ptp4l`)** software swap barrier -> **LAN RTT-calibrated phase lock (`SoftPace`)**.
- **`ClusterSyncPolicy`:** `StrictGenlock` (hold last frame cleanly on missed deadline), `SoftPace` (non-stalling interactive multi-machine desk), and `HeadlessTilePool` (work-stealing remote tile offload for `H6-Master`).
- **Seam-Free Shading:** Screen-space reflections (SSR) and screen-Y fog are disabled across multi-frustum seams in favor of world-space RT/cubemap reflections, world-space DDGI/Surfel GI, and optional `5–10%` overscan guard-bands; target seam delta `< 1 LSB` (`< 0.002` linear).

---

## 6. Conformance Requirements

1. **`NodeProfile64` Binary Conformance (Implemented):** Exact 64-byte size, `NP64` magic, FNV-1a checksum verification over `[0..56]`, `AttestationTier` range check (`0..=4`), and fail-closed N2/N4 advertising gate rejecting missing IOMMU, zero GPU UUID, or `tier > DieSerial`.
2. **Tile IR & Ontology Conformance (Implemented):** `size_of::<AnvilInstruction>() == 48`, `align_of == 16`, `Q42Header` `64` B checksum validation, and `AnvilNquin` `48` B round-trip.
3. **Multi-Tier & `H6MultiDisplay` Conformance (Queued `WP-SOTA-17/21/22`):** Same-Master parity across `H0..H5` under `ETALON_STRICT_NO_FALLBACK=1`, `FrameSyncPacket <= 2,048` B, and `2×2` / `4×4` multi-frustum seam delta `< 1 LSB`.
