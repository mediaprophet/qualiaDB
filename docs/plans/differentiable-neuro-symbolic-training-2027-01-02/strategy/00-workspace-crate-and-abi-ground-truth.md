# Volume 00: Multi-Repository Workspace Crate & ABI Ground-Truth Inventory (`0.0.41.8`)

> **Copyright (c) 2026–2027 Timothy Charles Holborn** — [CC BY-NC-ND 4.0](https://creativecommons.org/licenses/by-nc-nd/4.0/legalcode) (honoring UDHR Article 27(2) / ICESCR Article 15(1)(c), human dignity, human agency, natural-person freedom, sanctuary / selfhood custody, and Permissive Commons governance).

## 1. Dossier Target-Crate Resolution Matrix (`36` Actionable Crates vs. Live Cargo Workspaces)

| Dossier Target Crate | Actionable Ideas | Live Workspace Status | Owning Repo & Exact Path | `.rs` Files | Rust LOC |
| :--- | ---: | :--- | :--- | ---: | ---: |
| `etalon-train` | `439` | **NEW / ALIAS** | Candidates: `etalon` | `0` | `0` |
| `etalon-forge` | `92` | **LIVE PACKAGE** | `etalon` (`c:/github/etalon/crates/etalon-forge`) | `1` | `18` |
| `qualia-pouw` | `36` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-pouw`) | `5` | `1,508` |
| `etalon-model` | `33` | **LIVE PACKAGE** | `etalon` (`c:/github/etalon/crates/etalon-model`) | `101` | `18,834` |
| `qualia-pouw-guilds` | `20` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-pouw-guilds`) | `4` | `1,198` |
| `qualia-core-db` | `19` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-core-db`) | `3001` | `809,613` |
| `qualia-p64-runtime` | `19` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-p64-runtime`) | `3` | `1,185` |
| `synth-audit` | `15` | **LIVE PACKAGE** | `synth` (`c:/github/synth/crates/synth-audit`) | `84` | `35,635` |
| `anvil-core` | `14` | **LIVE PACKAGE** | `anvil` (`c:/github/anvil/crates/anvil-core`) | `31` | `8,118` |
| `synth-gamification` | `14` | **LIVE PACKAGE** | `synth` (`c:/github/synth/crates/synth-gamification`) | `110` | `34,800` |
| `synth-p64-forge` | `14` | **LIVE PACKAGE** | `synth` (`c:/github/synth/crates/synth-p64-forge`) | `7` | `2,812` |
| `etalon-model-io` | `11` | **LIVE PACKAGE** | `etalon` (`c:/github/etalon/crates/etalon-model-io`) | `17` | `2,937` |
| `etalon-render` | `10` | **LIVE PACKAGE** | `etalon` (`c:/github/etalon/crates/etalon-render`) | `259` | `107,643` |
| `qualia-p64-scorer` | `9` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-p64-scorer`) | `10` | `4,031` |
| `qualia-sci-libs` | `8` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-sci-libs`) | `79` | `37,380` |
| `etalon-sim` | `6` | **LIVE PACKAGE** | `etalon` (`c:/github/etalon/crates/etalon-sim`) | `70` | `29,460` |
| `vibe` | `6` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/vibe`) | `269` | `103,914` |
| `qap-compiler` | `5` | **NEW / ALIAS** | Candidates: `layout-nodegraph-compiler`, `qap-compiler-engine` | `0` | `0` |
| `qualia-audio` | `4` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-audio`) | `260` | `34,180` |
| `qualia-medical` | `4` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-medical`) | `93` | `20,882` |
| `qualia-p64-remuneration` | `4` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-p64-remuneration`) | `7` | `2,461` |
| `qualia-vault` | `3` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-vault`) | `8` | `3,051` |
| `Aether` | `2` | **NEW / ALIAS** | Candidates: New crate required | `0` | `0` |
| `anvil-gpu` | `2` | **LIVE PACKAGE** | `anvil` (`c:/github/anvil/crates/anvil-gpu`) | `5` | `1,561` |
| `etalon-inference` | `2` | **LIVE PACKAGE** | `etalon` (`c:/github/etalon/crates/etalon-inference`) | `266` | `46,926` |
| `qualia-bio-pouw` | `2` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-bio-pouw`) | `4` | `1,546` |
| `qualia-solvers` | `2` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-solvers`) | `172` | `35,167` |
| `etalon-core` | `1` | **LIVE PACKAGE** | `etalon` (`c:/github/etalon/etalon-core`) | `79` | `54,129` |
| `etalon-nquin` | `1` | **LIVE PACKAGE** | `etalon` (`c:/github/etalon/crates/etalon-nquin`) | `8` | `1,415` |
| `qualia-p64-trunks` | `1` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-p64-trunks`) | `2` | `857` |
| `qualia-q-forge` | `1` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-q-forge`) | `5` | `904` |
| `qualia-thermodynamics` | `1` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-thermodynamics`) | `2` | `544` |
| `qualia-vision` | `1` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/qualia-vision`) | `111` | `15,444` |
| `synth-colab` | `1` | **NEW / ALIAS** | Candidates: `synth` | `0` | `0` |
| `synth-transpile` | `1` | **LIVE PACKAGE** | `qualiaDB` (`c:/github/qualiaDB/crates/synth-transpile`) | `6` | `2,019` |

## 2. `c:/github/anvil` Complete File & Public Symbol Snapshot (Reference for Sandboxed Agents)

- **`c:/github/anvil/crates/anvil-core/src/burst_offload.rs`** (`326` lines): `pub enum BurstOffloadTarget {`, `pub const fn as_canonical_tag(self) -> &'static str {`, `pub fn parse_tag(raw: &str) -> Result<Self, BurstOffloadError> {`, `pub const fn max_supported_tier(self) -> AnvilHardwareTier {`, `pub enum BurstJobKind {`, `pub const fn as_canonical_tag(self) -> &'static str {`, `pub fn parse_tag(raw: &str) -> Result<Self, BurstOffloadError> {`, `pub const fn min_target_tier(self) -> AnvilHardwareTier {`, `pub enum BurstOffloadError {`, `pub struct BurstOffloadRequest {`, `pub const fn validate(&self) -> Result<(), BurstOffloadError> {`, `pub const fn is_mobile_burst_uplift(&self) -> bool {`
- **`c:/github/anvil/crates/anvil-core/src/calibrate.rs`** (`73` lines): `pub struct CalibrationSample {`, `pub fn calibrate_cpu_tile(payload: &[u8]) -> CalibrationSample {`, `pub fn fill_synthetic(out: &mut [u8]) {`
- **`c:/github/anvil/crates/anvil-core/src/cluster_sync.rs`** (`446` lines): `pub const FRAME_SYNC_MAGIC: [u8; 4] = *b"QFSP";`, `pub const FRAME_SYNC_VERSION: u16 = 1;`, `pub const FRAME_SYNC_PACKET_MAX_BYTES: usize = 2048;`, `pub const FRAME_SYNC_WIRE_BYTES: usize = 134;`, `pub const SEAM_GATE_MAX_DELTA_LINEAR: f32 = 0.002;`, `pub enum ClusterSyncError {`, `pub struct FrameSyncPacket {`, `pub const fn requires_network_broadcast(&self) -> bool {`, `pub fn validate(&self) -> Result<(), ClusterSyncError> {`, `pub fn encode_bytes(&self, out: &mut [u8]) -> Result<usize, ClusterSyncError> {`, `pub fn decode_bytes(bytes: &[u8]) -> Result<Self, ClusterSyncError> {`, `pub struct ExposureHistogramSummary {`
- **`c:/github/anvil/crates/anvil-core/src/crypto_probe.rs`** (`130` lines): `pub fn probe_cpu_vendor_stepping() -> (u16, u32) {`, `pub fn probe_crypto() -> CryptoIsolationBits {`
- **`c:/github/anvil/crates/anvil-core/src/display_rig/topology.rs`** (`381` lines): `pub fn schedule_split_frame_tiles_vec(`, `pub enum DisplayProjectionKind {`, `pub fn bypasses_warp_and_blend(&self) -> bool {`, `pub fn overscan_guard_band(&self) -> f32 {`, `pub fn lut_3d_id(&self) -> Option<&str> {`, `pub fn warp_mesh_uri(&self) -> Option<&str> {`, `pub fn validate(&self) -> Result<(), DisplayRigError> {`, `pub struct DisplayFrustumSpec {`, `pub fn validate(&self) -> Result<(), DisplayRigError> {`, `pub struct GpuAdapterSpec {`, `pub struct HostNodeSpec {`, `pub struct DisplayRigTopology {`
- **`c:/github/anvil/crates/anvil-core/src/display_rig/yaml.rs`** (`495` lines): `pub fn parse_display_rig_yaml(yaml: &str) -> Result<DisplayRigTopology, DisplayR`
- **`c:/github/anvil/crates/anvil-core/src/display_rig.rs`** (`493` lines): `pub const RECOMMENDED_OVERSCAN_MIN: f32 = 0.05;`, `pub const RECOMMENDED_OVERSCAN_MAX: f32 = 0.10;`, `pub enum DisplayRigError {`, `pub enum MultiGpuStrategy {`, `pub const fn as_canonical_tag(self) -> &'static str {`, `pub fn parse_tag(raw: &str) -> Result<Self, DisplayRigError> {`, `pub enum ClusterSyncPolicy {`, `pub const fn as_canonical_tag(self) -> &'static str {`, `pub fn parse_tag(raw: &str) -> Result<Self, DisplayRigError> {`, `pub enum ClockSyncLadder {`, `pub const fn as_canonical_tag(self) -> &'static str {`, `pub fn parse_tag(raw: &str) -> Result<Self, DisplayRigError> {`
- **`c:/github/anvil/crates/anvil-core/src/hmc_streaming.rs`** (`426` lines): `pub const HMC_PAGE_ALIGN_4096: u64 = 4096;`, `pub const QBDL_HEADER_BYTES: u64 = 64;`, `pub enum HmcStreamingTier {`, `pub const fn as_u8(self) -> u8 {`, `pub const fn from_u8(raw: u8) -> Option<Self> {`, `pub const fn as_canonical_label(self) -> &'static str {`, `pub enum AnvilHardwareTier {`, `pub const fn from_u8(raw: u8) -> Option<Self> {`, `pub const fn as_canonical_tag(self) -> &'static str {`, `pub const fn from_node_profile(profile: NodeProfile64, vram_mib: u32) -> Self {`, `pub struct HmcChunkSliceRequest {`, `pub const fn new(tier: HmcStreamingTier, byte_offset: u64, byte_length: u64) -> `
- **`c:/github/anvil/crates/anvil-core/src/host_probe.rs`** (`248` lines): `pub fn probe_live_profile() -> NodeProfile64 {`
- **`c:/github/anvil/crates/anvil-core/src/hw_profile.rs`** (`260` lines): `pub const MAX_POUW_WORKING_SET_BYTES: u32 = 16_777_216;`, `pub const MAX_VERIFY_MICROSECONDS: u32 = 3_500;`, `pub const STEP_CAP_COMPACT: u32 = 24;`, `pub const STEP_CAP_STANDARD: u32 = 64;`, `pub const STEP_CAP_EXTENDED: u32 = 128;`, `pub enum AnvilHwProfile {`, `pub const fn from_u8(value: u8) -> Option<Self> {`, `pub const fn as_u8(self) -> u8 {`, `pub const fn step_cap(self) -> u32 {`, `pub const fn simd_width_bits(self) -> u16 {`, `pub const fn clamp_steps(self, requested: u32) -> u32 {`, `pub const fn recommended_tile_bytes(self) -> u32 {`
- **`c:/github/anvil/crates/anvil-core/src/id_fabric.rs`** (`265` lines): `pub enum AttestationTier {`, `pub const fn from_u8(value: u8) -> Option<Self> {`, `pub enum IdentifierKind {`, `pub struct IdentifierRecord {`, `pub const fn empty(tier: AttestationTier, kind: IdentifierKind) -> Self {`, `pub const fn is_empty(self) -> bool {`, `pub struct SanctuaryPolicy {`, `pub const fn hardware_isolated() -> Self {`, `pub struct AnvilContext {`, `pub const fn empty() -> Self {`, `pub fn probe_host() -> Self {`, `pub fn bind_gpu_device_uuid(&mut self, uuid: [u8; 16]) {`
- **`c:/github/anvil/crates/anvil-core/src/ir.rs`** (`133` lines): `pub const POLICY_SANCTUARY: u16 = 1 << 0;`, `pub const POLICY_ZERO_COPY: u16 = 1 << 1;`, `pub const POLICY_DETERMINISTIC_FP: u16 = 1 << 2;`, `pub enum AnvilOpcode {`, `pub const fn from_u16(value: u16) -> Option<Self> {`, `pub const fn as_u16(self) -> u16 {`, `pub struct AnvilInstruction {`, `pub const fn new(opcode: AnvilOpcode, element_count: u32) -> Self {`, `pub const fn requires_sanctuary(self) -> bool {`, `pub struct AnvilDispatchTable {`, `pub const fn empty() -> Self {`
- **`c:/github/anvil/crates/anvil-core/src/lib.rs`** (`132` lines): module index
- **`c:/github/anvil/crates/anvil-core/src/maturity_gate.rs`** (`340` lines): `pub enum CommonsMaturityTier {`, `pub const fn as_canonical_tag(self) -> &'static str {`, `pub fn from_canonical_tag(tag: &str) -> Option<Self> {`, `pub struct MaturityGateClaim {`, `pub enum MaturityGateError {`, `pub const fn validate_maturity_claim(claim: &MaturityGateClaim) -> Result<(), Ma`, `pub enum WavebandDomain {`, `pub const fn as_canonical_tag(self) -> &'static str {`, `pub fn from_canonical_tag(tag: &str) -> Option<Self> {`, `pub struct WavebandRangeDescriptor {`, `pub const fn new(domain: WavebandDomain, min_freq_hz: f64, max_freq_hz: f64) -> `, `pub enum WavebandRangeError {`
- **`c:/github/anvil/crates/anvil-core/src/node_profile.rs`** (`407` lines): `pub const NODE_PROFILE_MAGIC: [u8; 4] = *b"NP64";`, `pub const NODE_PROFILE_VERSION: u16 = 1;`, `pub const NODE_PROFILE_BYTES: usize = 64;`, `pub const PROFILE_HAS_GPU_UUID: u8 = 1 << 0;`, `pub const PROFILE_HAS_IOMMU: u8 = 1 << 1;`, `pub const PROFILE_HAS_VTX: u8 = 1 << 2;`, `pub const PROFILE_SANCTUARY_HW_READY: u8 = 1 << 3;`, `pub const PROFILE_PCI_IS_GPU: u8 = 1 << 4;`, `pub enum NodeProfileError {`, `pub enum AdvertisingDeny {`, `pub struct NodeProfile64 {`, `pub const fn empty() -> Self {`
- **`c:/github/anvil/crates/anvil-core/src/ontology.rs`** (`146` lines): `pub const BASELINE_COUNT: usize = 6;`, `pub fn sku_hx_cpu() -> ComputeUnitDescriptor {`, `pub fn sku_xe_lp_igpu() -> ComputeUnitDescriptor {`, `pub fn sku_rtx_a2000() -> ComputeUnitDescriptor {`, `pub fn sku_uhd_620() -> ComputeUnitDescriptor {`, `pub fn sku_apple_unified_gpu() -> ComputeUnitDescriptor {`, `pub fn sku_tensor_mobile_gpu() -> ComputeUnitDescriptor {`, `pub fn seeded_ontology() -> [AnvilNquin; BASELINE_COUNT] {`, `pub fn lookup(vendor_id: u16, device_id: u16) -> Option<ComputeUnitDescriptor> {`
- **`c:/github/anvil/crates/anvil-core/src/p64_residency.rs`** (`474` lines): `pub const MIB: u64 = 1024 * 1024;`, `pub const GIB: u64 = 1024 * MIB;`, `pub const MATRYOSHKA_LOOKAHEAD_MS: u64 = 2_500;`, `pub const FIELD_PHASE_DEFAULT_UNIFIED_BUDGET_BYTES: u64 = 6 * GIB;`, `pub const FIELD_PHASE_MAX_UNIFIED_BUDGET_BYTES: u64 = 8 * GIB;`, `pub const FIELD_LEAF_MAX_BYTES: u64 = 20 * MIB;`, `pub const ADAPTER_STACK_MAX_BYTES: u64 = 512 * MIB;`, `pub const MICRO_MODEL_MAX_BYTES: u64 = 300 * MIB;`, `pub const LOD0_THRESHOLD_MM: u32 = 10_000;`, `pub const LOD1_THRESHOLD_MM: u32 = 30_000;`, `pub const LOD2_THRESHOLD_MM: u32 = 80_000;`, `pub const SLOT_FLAG_ACTIVE: u8 = 1 << 0;`
- **`c:/github/anvil/crates/anvil-core/src/p64_residency_tests.rs`** (`170` lines): module index
- **`c:/github/anvil/crates/anvil-core/src/power.rs`** (`470` lines): `pub const TELEMETRY_FLAG_ON_BATTERY: u16 = 1 << 0;`, `pub const TELEMETRY_FLAG_SOLAR_SURPLUS: u16 = 1 << 1;`, `pub const TELEMETRY_FLAG_THERMAL_65C_DEMAND: u16 = 1 << 2;`, `pub const BPS_SCALE: u64 = 10_000;`, `pub const BATTERY_CONSERVATION_THRESHOLD_BPS: u16 = 8_000;`, `pub const MAX_GUILD_CONSENSUS_CAP_BPS: u16 = 3_500;`, `pub const THERMAL_TARGET_MILLICELSIUS: i32 = 62_000;`, `pub enum PowerError {`, `pub enum EnergySourceClass {`, `pub const fn from_u8(value: u8) -> Option<Self> {`, `pub enum PowerSchedulerMode {`, `pub const fn from_u8(value: u8) -> Option<Self> {`
- **`c:/github/anvil/crates/anvil-core/src/power_linux.rs`** (`174` lines): `pub fn read_intel_rapl_energy_uj() -> Option<u64> {`, `pub fn read_intel_rapl_max_energy_range_uj() -> Option<u64> {`, `pub fn read_hwmon_package_temp_mc() -> Option<i32> {`, `pub fn read_hwmon_power_mw() -> Option<u32> {`, `pub fn read_linux_power_sample(sample_timestamp_ms: u64) -> Option<PowerTelemetr`
- **`c:/github/anvil/crates/anvil-core/src/power_tests.rs`** (`63` lines): module index
- **`c:/github/anvil/crates/anvil-core/src/q42_wire.rs`** (`227` lines): `pub const Q42_MAGIC: [u8; 4] = [0x51, 0x34, 0x32, 0x01];`, `pub const Q42_SCHEMA_VERSION: u16 = 0x0001;`, `pub const Q42_HEADER_BYTES: usize = 64;`, `pub const Q42_FLAG_ONTOLOGY: u16 = 1 << 0;`, `pub const Q42_FLAG_MACHINE_STATE: u16 = 1 << 1;`, `pub const Q42_FLAG_SANCTUARY: u16 = 1 << 2;`, `pub enum Q42ParseError {`, `pub const fn fnv1a64(bytes: &[u8]) -> u64 {`, `pub struct Q42Header {`, `pub const fn empty_ontology() -> Self {`, `pub fn write_to(&self, out: &mut [u8; Q42_HEADER_BYTES]) {`, `pub fn parse(bytes: &[u8]) -> Result<Self, Q42ParseError> {`
- **`c:/github/anvil/crates/anvil-core/src/register.rs`** (`242` lines): `pub const DOMAIN_COMPUTE: u32 = 0x01;`, `pub const DOMAIN_MEMORY: u32 = 0x02;`, `pub const DOMAIN_CRYPTO: u32 = 0x03;`, `pub const DOMAIN_ISOLATION: u32 = 0x04;`, `pub const DOMAIN_ID_FABRIC: u32 = 0x05;`, `pub const CAP_AVX2: u32 = 1 << 0;`, `pub const CAP_AVX_VNNI: u32 = 1 << 1;`, `pub const CAP_NEON_DOTPROD: u32 = 1 << 2;`, `pub const CAP_ARM_I8MM: u32 = 1 << 3;`, `pub const CAP_WGSL_DP4A: u32 = 1 << 4;`, `pub const CAP_VK_COOP_MATRIX: u32 = 1 << 5;`, `pub const CAP_HW_RAY_TRACING: u32 = 1 << 6;`
- **`c:/github/anvil/crates/anvil-core/src/simd/m31.rs`** (`263` lines): `pub const M31: u32 = (1u32 << 31) - 1;`, `pub const fn reduce_m31_u32(x: u32) -> u32 {`, `pub const fn reduce_m31_u64(x: u64) -> u32 {`, `pub const fn add_m31(a: u32, b: u32) -> u32 {`, `pub const fn sub_m31(a: u32, b: u32) -> u32 {`, `pub const fn mul_m31(a: u32, b: u32) -> u32 {`, `pub fn dot_m31_scalar(a: &[u32], b: &[u32]) -> u32 {`, `pub fn dot_m31(a: &[u32], b: &[u32]) -> u32 {`
- **`c:/github/anvil/crates/anvil-core/src/simd/mod.rs`** (`92` lines): `pub trait AnvilVectorEngine {`
- **`c:/github/anvil/crates/anvil-core/src/simd/scalar.rs`** (`52` lines): `pub struct ScalarEngine;`
- **`c:/github/anvil/crates/anvil-core/src/simd/x86.rs`** (`71` lines): `pub fn detect_avx2() -> bool {`, `pub fn detect_avx_vnni() -> bool {`
- **`c:/github/anvil/crates/anvil-core/tests/burst_offload.rs`** (`208` lines): module index
- **`c:/github/anvil/crates/anvil-core/tests/cluster_sync.rs`** (`267` lines): module index
- **`c:/github/anvil/crates/anvil-core/tests/display_rig.rs`** (`597` lines): module index
- **`c:/github/anvil/crates/anvil-core/tests/terminology.rs`** (`47` lines): module index
- **`c:/github/anvil/crates/anvil-gpu/src/adapter_probe.rs`** (`113` lines): `pub struct AdapterReport {`, `pub const fn new(vendor_id: u16, device_id: u16) -> Self {`, `pub fn memory_route(self) -> MemoryRoute {`, `pub const fn from_pci_uuid(vendor_id: u16, device_id: u16, device_uuid: [u8; 16]`, `pub fn bind_gpu_into_profile(`, `pub fn etalon_bind_gpu(ctx: &mut AnvilContext, report: &AdapterReport) {`
- **`c:/github/anvil/crates/anvil-gpu/src/lib.rs`** (`35` lines): module index
- **`c:/github/anvil/crates/anvil-gpu/src/specializer.rs`** (`979` lines): `pub enum OutputAdaptationMode {`, `pub const fn as_u32(self) -> u32 {`, `pub const fn from_u32(value: u32) -> Option<Self> {`, `pub const fn as_canonical_tag(self) -> &'static str {`, `pub enum AnvilHwProfile {`, `pub const fn to_hardware_tier(self) -> AnvilHardwareTier {`, `pub const fn from_hardware_tier(tier: AnvilHardwareTier) -> Self {`, `pub const fn hmc_streaming_budget(self) -> AnvilHmcTierBudget {`, `pub const fn default_fidelity_tier(self) -> FidelityTier {`, `pub const fn default_max_volumetric_steps(self) -> u32 {`, `pub const fn default_workgroup_size_x(self) -> u16 {`, `pub const fn default_output_adaptation_mode(self) -> OutputAdaptationMode {`
- **`c:/github/anvil/crates/anvil-gpu/tests/h0_h6_parity_matrix.rs`** (`173` lines): module index
- **`c:/github/anvil/crates/anvil-gpu/tests/h6_multi_display.rs`** (`261` lines): module index
- **`c:/github/anvil/crates/anvil-npu/src/lib.rs`** (`56` lines): `pub enum NpuKind {`, `pub struct AnvilGraphSlot {`, `pub const fn from_unit(unit: ComputeUnitDescriptor, shape_hash: u64) -> Option<S`
- **`c:/github/anvil/crates/anvil-wasm/src/lib.rs`** (`92` lines): `pub struct WasmProbe {`, `pub const fn empty() -> Self {`, `pub const fn resolved_hw_profile_tier(self) -> u8 {`, `pub const fn max_webgl2_texture_units(self) -> u8 {`, `pub fn apply(self, ctx: &mut AnvilContext) {`
- **`c:/github/anvil/tools/anvil-scraper/src/main.rs`** (`97` lines): module index

## 3. Legacy Python Bridge Target for 100% Retirement: `c:/github/synth/vendor/colab/synth_forge_train.py` (`1468` lines)

- L4: `from __future__ import annotations`
- L6: `import hashlib`
- L7: `import importlib`
- L8: `import json`
- L9: `import math`
- L10: `import os`
- L11: `import struct`
- L12: `import subprocess`
- L13: `import tempfile`
- L14: `from dataclasses import dataclass, field`
- L15: `from pathlib import Path`
- L16: `from typing import Any, Dict, Iterable, List, Mapping, Optional, Sequence, Tuple`
- L45: `def _p(model_name: str, gguf_file: Optional[str], gguf_packed: bool, host_arch: str, compile_path: str,`
- L137: `def _rotr32(x: int, n: int) -> int:`
- L140: `def _b3_g(s: List[int], a: int, b: int, c: int, d: int, mx: int, my: int) -> None:`
- L146: `def _b3_compress(cv: Sequence[int], block: bytes, counter: int, block_len: int, flags: int) -> List[int]:`
- L160: `def blake3_digest(data: bytes) -> bytes:`
- L204: `def q_hash_u64(term: str) -> int:`
- L208: `def _to_u64_id(val: Any) -> int:`
- L213: `def encode_q42_nquins_binary(records: Sequence[Dict[str, Any]]) -> bytes:`
- L233: `def resolve_host_profile(host_key: str) -> Tuple[str, Dict[str, Any]]:`
- L239: `def sha256_bytes(data: bytes) -> str:`
- L242: `def sha256_file(path: Path | str) -> str:`
- L249: `def _lazy_import_ml_backends() -> Tuple[Optional[Any], Optional[Any], Optional[Any], Optional[Any]]:`
- L258: `def _is_torch_tensor(obj: Any) -> bool:`
- L261: `def load_trunk_basis_safe(basis_path: Optional[str | Path], torch_mod: Any, ortho_lambda: float) -> Dict[str, Any]:`
- L271: `def _validate_distinct_teacher(student_model: Any, teacher_model: Optional[Any], kl_alpha: float) -> None:`
- L278: `def orthogonal_subspace_penalty(lora_a_new: Sequence[Sequence[float]] | Any, lora_a_old: Sequence[Sequence[float]] | Any, ortho_lambda: float = 1.0) -> Any:`
- L297: `def compute_torch_olora_loss(model: Any, basis_dict: Dict[str, Any], ortho_lambda: float) -> Any:`
- L313: `def is_protected_domain_token(token: str, extra_domain_tokens: Iterable[str] = ()) -> bool:`
- L318: `def prune_chat_vocabulary(vocab_tokens: Sequence[str], domain_tokens: Iterable[str] = (), target_prune_ratio: float = 0.68) -> Dict[str, Any]:`
- L347: `def matryoshka_nested_distillation_loss(student_vec: Sequence[float] | Any, teacher_vec: Sequence[float] | Any,`
- L375: `def _pack_state_cue_pair(idx: int, target_posture: int, vx_q16: int, vy_q16: int, turn_q16: int, accel_q16: int) -> Tuple[bytes, bytes]:`
- L380: `def synthesize_stage_b_episodes(domain_uri: str, seed_facts: Sequence[Dict[str, Any]], eucalyptus_requested: bool = True,`
- L461: `def _is_hex_color(text: str, idx: int) -> bool:`
- L467: `def _strip_comments_and_check_balance(text: str, splice_comments: bool = False, mask_literals: bool = False) -> Tuple[str, bool]:`
- L539: `def _contains_token_ci(text_low: str, tok_low: str, word_start: bool) -> bool:`
- L547: `def _has_js_or_legacy_leak(raw_text: str) -> Tuple[bool, bool]:`
- L580: `def _is_token_boundary_char(ch: str) -> bool:`
- L583: `def _is_catch_all_predicate(pred: str) -> bool:`
- L591: `def _mask_strings_keep_iris(code_text: str) -> str:`
- L616: `def _resolve_prefixes(code_text: str) -> Dict[str, str]:`
- L617: `import re as _re`
- L635: `def _has_ns_term(raw_text: str, ns_iri: str, default_alias: str, local: str) -> bool:`
- L640: `import re as _re`
- L653: `def _has_turtle_lang_tag(stripped_text: str, tag: str) -> bool:`
- L681: `def _count_anti_sub_tokens(stripped_text: str, targets: Sequence[str], req_a: Sequence[str], req_b: Sequence[str]) -> int:`
- L751: `def _isqrt_int(n: int) -> int:`
- L754: `def _deterministic_rollout_check(rollout_payload: Dict[str, Any]) -> Dict[str, Any]:`
- L755: `import re as _re`
- L820: `def _matches_forbidden_sub(tok: str) -> bool:`
- L873: `def clamp_score_bps(raw_bps: int, shacl_valid: bool = True) -> int:`
- L876: `def compute_grpo_reward(score_report: Dict[str, Any]) -> float:`
- L881: `def score_rollout_via_cli(rollout_payload: Dict[str, Any], cli_bin: str = "qualia-cli", trunk_rules_path: Optional[Path | str] = None,`
- L902: `def _secure_unlink_seed_file(path: str) -> None:`
- L916: `def _write_temp_seed_file(seed_hex: str) -> str:`
- L937: `def _validate_cartridge_uri(uri: Optional[str]) -> str:`
- L945: `def pack_p64_via_cli(weights_path: Path | str, output_path: Path | str, matryoshka_lods: Sequence[int], host_arch: str, modality: str,`
- L977: `def pack_cartridge(weights_path: Path | str, output_path: Path | str, matryoshka_lods: Sequence[int], host_arch: str, modality: str, **kwargs: Any) -> str:`
- L987: `def run_stage_d_grpo_loop(episodes: Sequence[Dict[str, Any]], domain_uri: str, host_profile_id: str, work_dir: Path,`

## 4. Relevant Live Packages in `etalon`, `qualiaDB`, `synth`, `vibe-script`, `qap-compiler`, and `Aether`

### `etalon` (`84` Cargo packages)
- `etalon-benchmark` (`benches`, `12` files, `2,634` LOC)
- `wgpu` (`compat/wgpu`, `1` files, `2` LOC)
- `etalon-agent` (`crates/etalon-agent`, `20` files, `3,158` LOC)
- `etalon-browser-demo` (`crates/etalon-browser-demo`, `30` files, `5,058` LOC)
- `etalon-cuda` (`crates/etalon-cuda`, `6` files, `1,874` LOC)
- `etalon-diagnostics` (`crates/etalon-diagnostics`, `9` files, `1,101` LOC)
- `etalon-forge` (`crates/etalon-forge`, `1` files, `18` LOC)
- `etalon-gate-validator` (`crates/etalon-gate-validator`, `2` files, `2,447` LOC)
- `etalon-inference` (`crates/etalon-inference`, `266` files, `46,926` LOC)
- `etalon-inference-contract` (`crates/etalon-inference-contract`, `14` files, `2,576` LOC)
- `etalon-inference-kernel` (`crates/etalon-inference-kernel`, `63` files, `9,918` LOC)
- `etalon-inference-lab` (`crates/etalon-inference-lab`, `37` files, `5,902` LOC)
- `etalon-model` (`crates/etalon-model`, `101` files, `18,834` LOC)
- `etalon-model-io` (`crates/etalon-model-io`, `17` files, `2,937` LOC)
- `etalon-nquin` (`crates/etalon-nquin`, `8` files, `1,415` LOC)
- `etalon-qualification` (`crates/etalon-qualification`, `5` files, `1,275` LOC)
- `etalon-reconstruct` (`crates/etalon-reconstruct`, `10` files, `3,648` LOC)
- `etalon-render` (`crates/etalon-render`, `259` files, `107,643` LOC)
- `etalon-resources` (`crates/etalon-resources`, `16` files, `2,101` LOC)
- `etalon-sense` (`crates/etalon-sense`, `1` files, `38` LOC)
- `etalon-sense-ble` (`crates/etalon-sense-ble`, `10` files, `1,942` LOC)
- `etalon-sense-camera` (`crates/etalon-sense-camera`, `6` files, `1,902` LOC)
- `etalon-sense-camera-windows` (`crates/etalon-sense-camera-windows`, `7` files, `1,614` LOC)
- `etalon-sense-cellular` (`crates/etalon-sense-cellular`, `5` files, `750` LOC)
- `etalon-sense-core` (`crates/etalon-sense-core`, `70` files, `16,348` LOC)
- `etalon-sense-cpu` (`crates/etalon-sense-cpu`, `2` files, `239` LOC)
- `etalon-sense-gpu` (`crates/etalon-sense-gpu`, `17` files, `2,475` LOC)
- `etalon-sense-host` (`crates/etalon-sense-host`, `4` files, `732` LOC)
- `etalon-sense-nfc` (`crates/etalon-sense-nfc`, `3` files, `432` LOC)
- `etalon-sense-pcsc` (`crates/etalon-sense-pcsc`, `2` files, `377` LOC)
- `etalon-sense-runtime` (`crates/etalon-sense-runtime`, `2` files, `759` LOC)
- `etalon-sense-sdr` (`crates/etalon-sense-sdr`, `6` files, `1,628` LOC)
- `etalon-sense-wasapi` (`crates/etalon-sense-wasapi`, `12` files, `1,909` LOC)
- `etalon-sense-wifi` (`crates/etalon-sense-wifi`, `5` files, `805` LOC)
- `etalon-sense-windows-sensors` (`crates/etalon-sense-windows-sensors`, `5` files, `1,096` LOC)
- `etalon-signal` (`crates/etalon-signal`, `48` files, `9,534` LOC)
- `etalon-sim` (`crates/etalon-sim`, `70` files, `29,460` LOC)
- `etalon-tensor` (`crates/etalon-tensor`, `20` files, `3,981` LOC)
- `etalon-vibe` (`crates/etalon-vibe`, `11` files, `3,943` LOC)
- `etalon-wasm` (`crates/etalon-wasm`, `6` files, `881` LOC)
- `etalon-wgsl-forge` (`crates/etalon-wgsl-forge`, `222` files, `81,766` LOC)
- `etalon` (`etalon`, `217` files, `42,998` LOC)
- `etalon-core` (`etalon-core`, `79` files, `54,129` LOC)
- `etalon-core-deps-apple` (`etalon-core/platform-deps/apple`, `1` files, `1` LOC)
- `etalon-core-deps-emscripten` (`etalon-core/platform-deps/emscripten`, `1` files, `1` LOC)
- `etalon-core-deps-linux-android-bsd` (`etalon-core/platform-deps/linux-android-bsd`, `1` files, `1` LOC)
- `etalon-core-deps-wasm` (`etalon-core/platform-deps/wasm`, `1` files, `1` LOC)
- `etalon-core-deps-windows` (`etalon-core/platform-deps/windows`, `1` files, `1` LOC)
- `etalon-core-remote` (`etalon-core-remote`, `13` files, `3,997` LOC)
- `etalon-core-remote-types` (`etalon-core-remote-types`, `7` files, `1,317` LOC)
- `etalon-hal` (`etalon-hal`, `82` files, `60,680` LOC)
- `etalon-info` (`etalon-info`, `6` files, `698` LOC)
- `etalon-prism-bridge` (`etalon-prism-bridge`, `1` files, `334` LOC)
- `etalon-sync` (`etalon-sync`, `4` files, `485` LOC)
- `etalon-types` (`etalon-types`, `34` files, `17,431` LOC)
- `etalon-bug-repro-01-texture-atomic-bug` (`examples/bug-repro/01_texture_atomic_bug`, `1` files, `352` LOC)
- `etalon-bug-repro-02-present-bugs` (`examples/bug-repro/02_present_bugs`, `1` files, `147` LOC)
- `etalon-examples` (`examples/features`, `43` files, `15,491` LOC)
- `etalon-example-01-hello-compute` (`examples/standalone/01_hello_compute`, `1` files, `255` LOC)
- `etalon-example-02-hello-window` (`examples/standalone/02_hello_window`, `1` files, `219` LOC)
- `etalon-example-03-hdr-surface` (`examples/standalone/03_hdr_surface`, `2` files, `683` LOC)
- `etalon-example-custom-backend` (`examples/standalone/custom_backend`, `2` files, `467` LOC)
- `lock-analyzer` (`lock-analyzer`, `1` files, `322` LOC)
- `player` (`player`, `3` files, `1,902` LOC)
- `prism` (`prism`, `171` files, `133,579` LOC)
- `prism-fuzz` (`prism/fuzz`, `5` files, `99` LOC)
- `hlsl-snapshots` (`prism/hlsl-snapshots`, `1` files, `127` LOC)
- `prism-xtask` (`prism/xtask`, `8` files, `885` LOC)
- `prism-cli` (`prism-cli`, `1` files, `1,078` LOC)
- `prism-test` (`prism-test`, `1` files, `487` LOC)
- `prism-types` (`prism-types`, `6` files, `706` LOC)
- `etalon-sense-deployment` (`sensing-vendor-adapters/etalon-sense-deployment`, `9` files, `1,014` LOC)
- `etalon-sense-dsp` (`sensing-vendor-adapters/etalon-sense-dsp`, `2` files, `765` LOC)
- `etalon-sense-dsp-hexagon` (`sensing-vendor-adapters/etalon-sense-dsp-hexagon`, `2` files, `220` LOC)
- `etalon-sense-dsp-service` (`sensing-vendor-adapters/etalon-sense-dsp-service`, `3` files, `462` LOC)
- `etalon-sense-dsp-wire` (`sensing-vendor-adapters/etalon-sense-dsp-wire`, `2` files, `386` LOC)
- `etalon-sense-fastrpc` (`sensing-vendor-adapters/etalon-sense-fastrpc`, `6` files, `930` LOC)
- `etalon-sense-npu` (`sensing-vendor-adapters/etalon-sense-npu`, `1` files, `275` LOC)
- `etalon-sense-qnn` (`sensing-vendor-adapters/etalon-sense-qnn`, `1` files, `231` LOC)
- `etalon-sense-rtlsdr` (`sensing-vendor-adapters/etalon-sense-rtlsdr`, `14` files, `2,388` LOC)
- `etalon-sense-npu` (`sensing-vendor-drafts-archive/etalon-sense-npu`, `1` files, `166` LOC)
- `etalon-sense-qnn` (`sensing-vendor-drafts-archive/etalon-sense-qnn`, `1` files, `126` LOC)
- `etalon-test` (`tests`, `155` files, `42,921` LOC)
- `etalon-xtask` (`xtask`, `12` files, `3,216` LOC)

### `qualiaDB` (`97` Cargo packages)
- `qualia-sensing-inspect` (`applications/sensing-inspect`, `10` files, `1,215` LOC)
- `etalon-token-crest` (`crates/etalon-token-crest`, `3` files, `1,016` LOC)
- `hmc-kit` (`crates/hmc-kit`, `3` files, `933` LOC)
- `qualia-acoustic-ble-mesh` (`crates/qualia-acoustic-ble-mesh`, `9` files, `3,133` LOC)
- `qualia-anatomy-pack` (`crates/qualia-anatomy-pack`, `1` files, `14` LOC)
- `qualia-app-contract` (`crates/qualia-app-contract`, `12` files, `1,653` LOC)
- `qualia-audio` (`crates/qualia-audio`, `260` files, `34,180` LOC)
- `qualia-audio-dsp` (`crates/qualia-audio-dsp`, `40` files, `7,687` LOC)
- `qualia-authority` (`crates/qualia-authority`, `4` files, `921` LOC)
- `qualia-bio-pouw` (`crates/qualia-bio-pouw`, `4` files, `1,546` LOC)
- `qualia-broker` (`crates/qualia-broker`, `4` files, `951` LOC)
- `qualia-carriage` (`crates/qualia-carriage`, `3` files, `1,098` LOC)
- `qualia-cli` (`crates/qualia-cli`, `75` files, `21,653` LOC)
- `qualia-client-core` (`crates/qualia-client-core`, `253` files, `85,815` LOC)
- `qualia-compliance` (`crates/qualia-compliance`, `3` files, `906` LOC)
- `qualia-computer-vision` (`crates/qualia-computer-vision`, `103` files, `11,095` LOC)
- `qualia-cooperative-core` (`crates/qualia-cooperative-core`, `48` files, `14,284` LOC)
- `qualia-core-db` (`crates/qualia-core-db`, `3001` files, `809,613` LOC)
- `qualia-core-types` (`crates/qualia-core-types`, `2` files, `743` LOC)
- `qualia-crypto` (`crates/qualia-crypto`, `146` files, `32,931` LOC)
- `qualia-crypto-library` (`crates/qualia-crypto-library`, `44` files, `11,340` LOC)
- `qualia-currency` (`crates/qualia-currency`, `4` files, `1,317` LOC)
- `qualia-domain-licence` (`crates/qualia-domain-licence`, `5` files, `1,273` LOC)
- `qualia-esg` (`crates/qualia-esg`, `4` files, `1,351` LOC)
- `qualia-etalon-sensing-bridge` (`crates/qualia-etalon-sensing-bridge`, `38` files, `9,712` LOC)
- `qualia-extensions` (`crates/qualia-extensions`, `16` files, `7,473` LOC)
- `qualia-fx-bridge` (`crates/qualia-fx-bridge`, `3` files, `1,077` LOC)
- `qualia-geometry` (`crates/qualia-geometry`, `171` files, `101,099` LOC)
- `qualia-geospatial` (`crates/qualia-geospatial`, `20` files, `4,648` LOC)
- `qualia-hypermedia-authoring` (`crates/qualia-hypermedia-authoring`, `10` files, `2,908` LOC)
- `qualia-inference-kernel` (`crates/qualia-inference-kernel`, `1` files, `3` LOC)
- `qualia-juris` (`crates/qualia-juris`, `4` files, `1,011` LOC)
- `qualia-license` (`crates/qualia-license`, `5` files, `1,860` LOC)
- `qualia-mcp` (`crates/qualia-mcp`, `40` files, `7,573` LOC)
- `qualia-medical` (`crates/qualia-medical`, `93` files, `20,882` LOC)
- `qualia-mobile-harness` (`crates/qualia-mobile-harness`, `2` files, `543` LOC)
- `qualia-nlp` (`crates/qualia-nlp`, `28` files, `5,307` LOC)
- `qualia-p64-remuneration` (`crates/qualia-p64-remuneration`, `7` files, `2,461` LOC)
- `qualia-p64-runtime` (`crates/qualia-p64-runtime`, `3` files, `1,185` LOC)
- `qualia-p64-scorer` (`crates/qualia-p64-scorer`, `10` files, `4,031` LOC)
- `qualia-p64-trunks` (`crates/qualia-p64-trunks`, `2` files, `857` LOC)
- `qualia-peer` (`crates/qualia-peer`, `10` files, `1,461` LOC)
- `qualia-poet-host` (`crates/qualia-poet-host`, `346` files, `87,350` LOC)
- `qualia-pouw` (`crates/qualia-pouw`, `5` files, `1,508` LOC)
- `qualia-pouw-guilds` (`crates/qualia-pouw-guilds`, `4` files, `1,198` LOC)
- `qualia-q-forge` (`crates/qualia-q-forge`, `5` files, `904` LOC)
- `qualia-qdnf` (`crates/qualia-qdnf`, `7` files, `2,536` LOC)
- `qualia-qdnf-types` (`crates/qualia-qdnf-types`, `8` files, `1,007` LOC)
- `qualia-research` (`crates/qualia-research`, `12` files, `2,485` LOC)
- `qualia-sci-libs` (`crates/qualia-sci-libs`, `79` files, `37,380` LOC)
- `qualia-science-validation` (`crates/qualia-science-validation`, `7` files, `3,314` LOC)
- `qualia-seal-10d` (`crates/qualia-seal-10d`, `8` files, `2,050` LOC)
- `qualia-semantic-library` (`crates/qualia-semantic-library`, `16` files, `2,767` LOC)
- `qualia-sim` (`crates/qualia-sim`, `1` files, `46` LOC)
- `qualia-snow` (`crates/qualia-snow`, `5` files, `1,521` LOC)
- `qualia-solid-bridge` (`crates/qualia-solid-bridge`, `7` files, `1,595` LOC)
- `qualia-solvers` (`crates/qualia-solvers`, `172` files, `35,167` LOC)
- `qualia-specialized-libs` (`crates/qualia-specialized-libs`, `121` files, `49,677` LOC)
- `qualia-storage-primitives` (`crates/qualia-storage-primitives`, `3` files, `1,983` LOC)
- `qualia-tax` (`crates/qualia-tax`, `5` files, `1,314` LOC)
- `qualia-tax-vault` (`crates/qualia-tax-vault`, `5` files, `1,808` LOC)
- `qualia-tensor` (`crates/qualia-tensor`, `16` files, `4,037` LOC)
- `qualia-thermodynamics` (`crates/qualia-thermodynamics`, `2` files, `544` LOC)
- `qualia-token-media` (`crates/qualia-token-media`, `8` files, `2,391` LOC)
- `qualia-utxo` (`crates/qualia-utxo`, `8` files, `3,004` LOC)
- `qualia-vault` (`crates/qualia-vault`, `8` files, `3,051` LOC)
- `qualia-vision` (`crates/qualia-vision`, `111` files, `15,444` LOC)
- `synth-transpile` (`crates/synth-transpile`, `6` files, `2,019` LOC)
- `vibe` (`crates/vibe`, `269` files, `103,914` LOC)
- `vibe-lsp` (`crates/vibe-lsp`, `3` files, `844` LOC)
- `vibe-wasm` (`crates/vibe-wasm`, `2` files, `1,816` LOC)
- `vibescript-abi` (`crates/vibescript-abi`, `14` files, `5,017` LOC)
- `webizen-component-harvester` (`crates/webizen-component-harvester`, `2` files, `2,313` LOC)
- `webizen-lite-wasm` (`crates/webizen-lite-wasm`, `2` files, `2,943` LOC)
- `webizen-render` (`crates/webizen-render`, `47` files, `12,721` LOC)
- `webizen-runtime` (`crates/webizen-runtime`, `7` files, `995` LOC)
- `webizen-studio` (`crates/webizen-studio`, `528` files, `81,754` LOC)
- `qualia-wasm` (`crates/webizen-web`, `3` files, `933` LOC)
- `wellfare-core` (`crates/wellfare-core`, `51` files, `22,846` LOC)
- `work-graph` (`crates/work-graph`, `8` files, `1,460` LOC)
- `acquisition-mapper-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/acquisition-bridge/private-mapper-harness`, `2` files, `38` LOC)
- `acquisition-contract-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/acquisition-contracts/private-harness`, `2` files, `76` LOC)
- `acquisition-storage-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/acquisition-serialization/private-harness`, `2` files, `72` LOC)
- `dicom-source-preservation-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/dicom-float-padding/private-harness`, `1` files, `91` LOC)
- `emf-current-writer-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/emf-current-writer`, `1` files, `24` LOC)
- `emf-profiles-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/emf-profiles`, `1` files, `23` LOC)
- `field-envelope-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/field-envelope`, `1` files, `25` LOC)
- `field-envelope-writer-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/field-envelope-writer`, `1` files, `33` LOC)
- `field-semantics-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/field-semantics`, `1` files, `31` LOC)
- `field-spectrum-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/field-spectrum`, `1` files, `24` LOC)
- `hypermedia-current-helper-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/hypermedia-current`, `2` files, `34` LOC)
- `portal-qac-helper-harness` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/portal-qac`, `1` files, `25` LOC)
- `qualia-etalon-sensing-bridge` (`docs/plans/emf-qac-evolution-2026-11-13/evidence/shutdown-2026-11-13/source-snapshot/qualiaDB/crates/qualia-etalon-sensing-bridge`, `7` files, `1,328` LOC)
- `c04-digest` (`docs/plans/emf-qac-evolution-2026-11-13/vectors/tools/checker/digest`, `1` files, `16` LOC)
- `qualia-accelerator-harness` (`tools/accelerator-harness`, `3` files, `485` LOC)
- `qualia-container-format-conformance` (`tools/container-format-conformance`, `1` files, `22` LOC)
- `qualia-qbdl-stream-conformance` (`tools/qbdl-stream-conformance`, `16` files, `2,416` LOC)

### `anvil` (`5` Cargo packages)
- `anvil-core` (`crates/anvil-core`, `31` files, `8,118` LOC)
- `anvil-gpu` (`crates/anvil-gpu`, `5` files, `1,561` LOC)
- `anvil-npu` (`crates/anvil-npu`, `1` files, `56` LOC)
- `anvil-wasm` (`crates/anvil-wasm`, `1` files, `92` LOC)
- `anvil-scraper` (`tools/anvil-scraper`, `1` files, `97` LOC)

### `poet` (`6` Cargo packages)
- `poet-geometry` (`crates/geometry`, `9` files, `2,428` LOC)
- `poet-aether-ui` (`crates/poet-aether-ui`, `116` files, `36,172` LOC)
- `poet-spatial-authoring` (`crates/spatial-authoring`, `11` files, `3,093` LOC)
- `poet-mobile-wasm` (`mobile-wasm`, `1` files, `463` LOC)
- `poet-cli` (`native`, `30` files, `8,425` LOC)
- `poet` (`wasm`, `702` files, `186,118` LOC)

### `synth` (`4` Cargo packages)
- `synth` (`.`, `606` files, `183,646` LOC)
- `synth-audit` (`crates/synth-audit`, `84` files, `35,635` LOC)
- `synth-gamification` (`crates/synth-gamification`, `110` files, `34,800` LOC)
- `synth-p64-forge` (`crates/synth-p64-forge`, `7` files, `2,812` LOC)

### `vibe-script` (`5` Cargo packages)
- `vibe-docs` (`crates/vibe-docs`, `1` files, `361` LOC)
- `vibe-lsp` (`crates/vibe-lsp`, `16` files, `5,415` LOC)
- `vibe-play` (`crates/vibe-play`, `2` files, `407` LOC)
- `vibe-tooling` (`crates/vibe-tooling`, `5` files, `709` LOC)
- `vibescript-abi` (`crates/vibescript-abi`, `10` files, `3,145` LOC)

### `qap-compiler` (`3` Cargo packages)
- `qap-compiler-engine` (`crates/qap-compiler-engine`, `3` files, `1,905` LOC)
- `qap-format-core` (`crates/qap-format-core`, `7` files, `4,834` LOC)
- `qapc-cli` (`crates/qapc-cli`, `2` files, `699` LOC)
