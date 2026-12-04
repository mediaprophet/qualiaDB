//! Shared GPU context and VRAM ledger for LLM + tensor + render coexistence.
//!
//! **Compute universes** (Track B2): logical partitions on one physical adapter —
//! pinned ledger slots and queue lanes, not multiple `GPUDevice` instances.
//!
//! Qualia-native bindings (graph–tensor SOA, Phase-8 SPSC, Sentinel, ledger pins)
//! live in `compute_universe.rs` — this module owns VRAM accounting and `shared_gpu()`.
//!
//! Operational modes: **Full**, **Eco**, **Reserve** (no heap in hot-path accounting).

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
use std::sync::OnceLock;

#[cfg(test)]
mod migration_contract_tests;
mod reservation;
pub use reservation::{GraphicsReservationError, VramReservation, VramResourceClass};

// `caps` reports wgpu adapter capabilities, so it only compiles when `gpu-runtime`
// pulls in the wgpu crate. `portal` / `wasm-llm` already enable `gpu-runtime`;
// qdnf-only does not, and must not `use wgpu` here.
#[cfg(feature = "gpu-runtime")]
mod caps;
#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "gpu-runtime",
    feature = "wgsl-forge"
))]
pub(crate) use caps::experimental_features_allowed;
#[cfg(feature = "gpu-runtime")]
pub(crate) use caps::requested_native_llm_features;
#[cfg(all(feature = "gpu-runtime", not(target_arch = "wasm32")))]
pub use caps::{
    GpuAdapterCaps, GpuFeatureCaps, GpuLimitCaps, qualia_backend_override,
    recommend_inference_backend,
};
#[cfg(all(feature = "gpu-runtime", target_arch = "wasm32"))]
pub use caps::{GpuAdapterCaps, GpuFeatureCaps, GpuLimitCaps, recommend_inference_backend};

#[cfg(feature = "gpu-runtime")]
pub use etalon_agent::{
    AccessRights as EtalonAccessRights, AccessRights, AllocationId as EtalonAllocationId,
    AllocationId, BufferRegion as EtalonBufferRegion, BufferRegion,
    CapabilityState as EtalonCapabilityState, CapabilityState,
    HalComputeLane as EtalonHalComputeLane, HalComputeLane, MemoryTopology as EtalonMemoryTopology,
    MemoryTopology, QualiaSlabAllocator as EtalonSlabAllocator, QualiaSlabAllocator,
    QueueId as EtalonQueueId, QueueId, SiliconCapability as EtalonSiliconCapability,
    SiliconCapability, SubmissionLease as EtalonSubmissionLease, SubmissionLease,
    SubmissionToken as EtalonSubmissionToken, SubmissionToken,
};

/// Device-per-circuit registry — obtain a `etalon::Device` for a SPECIFIC adapter/circuit
/// (e.g. the integrated GPU), not just the single process-wide primary (STELLAR H3 foundation).
/// Native only; mirrors `try_shared_gpu` — never panics on a missing/failed device.
#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
pub mod device_registry;

/// Desktop / portal operational mode (thermal + VRAM driven).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OperationalMode {
    #[default]
    Full = 0,
    Eco = 1,
    /// Engine-only: inference + queries; viewport particles/bloom off.
    Reserve = 2,
}

impl OperationalMode {
    /// Mode from VRAM pressure ∈ [0, ~1.25]: `Reserve` ≥ 0.92,
    /// `Eco` ≥ 0.72, else `Full`.
    #[inline]
    pub fn from_pressure(pressure: f32) -> Self {
        if pressure >= 0.92 {
            Self::Reserve
        } else if pressure >= 0.72 {
            Self::Eco
        } else {
            Self::Full
        }
    }

    /// Ambient-particle draw cap per mode (50k Full / 8k Eco / 0 Reserve).
    #[inline]
    pub fn max_particles(self) -> u32 {
        match self {
            Self::Full => 50_000,
            Self::Eco => 8_000,
            Self::Reserve => 0,
        }
    }

    /// Whether the bloom post-process is enabled — `Full` only.
    #[inline]
    pub fn bloom_enabled(self) -> bool {
        matches!(self, Self::Full)
    }

    /// Whether this tier can render the full 3D scene. Only [`Self::Full`] does; `Eco`
    /// (VRAM-conservation) and `Reserve` (engine-only) degrade 3D → 2D — the affordability rail.
    /// Single source of the Phase-5 budget rule, shared by `render::authoring` and the portal.
    #[inline]
    pub fn supports_3d(self) -> bool {
        matches!(self, Self::Full)
    }
}

/// Parallel compute plane on shared silicon (maps to 10D **q** / **w** semantics).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ComputeUniverse {
    /// U0 — LLM forward pass, KV cache, weight staging.
    LlmInference = 0,
    /// U1 — baked 10D tensor SOA, kNN / spatial filters.
    Tensor10D = 1,
    /// U2 — projector, ambient, bloom.
    Viewport = 2,
    /// U3 — AcousticPlane; read-only pin on U1 SOA + sonic token SPSC (no extra ledger slice yet).
    AcousticPlane = 3,
}

impl ComputeUniverse {
    pub const ALL: [Self; 4] = [
        Self::LlmInference,
        Self::Tensor10D,
        Self::Viewport,
        Self::AcousticPlane,
    ];

    /// Physical ledger partition index (U3 aliases U1 until acoustic sidecar pins land).
    #[inline]
    pub fn partition_index(self) -> usize {
        match self {
            Self::AcousticPlane => Self::Tensor10D as usize,
            u => u as usize,
        }
    }

    /// Short display label (`"U0 LLM"`, …) for telemetry/receipts.
    #[inline]
    pub fn label(self) -> &'static str {
        match self {
            Self::LlmInference => "U0 LLM",
            Self::Tensor10D => "U1 Tensor10D",
            Self::Viewport => "U2 Viewport",
            Self::AcousticPlane => "U3 AcousticPlane",
        }
    }

    /// Preferred queue lane for this universe's work.
    #[inline]
    pub fn default_queue_lane(self) -> QueueLane {
        match self {
            Self::LlmInference => QueueLane::LlmCompute,
            Self::Tensor10D => QueueLane::TensorCompute,
            Self::Viewport | Self::AcousticPlane => QueueLane::ViewportRender,
        }
    }

    /// The `VramLedgerSlot`s whose bytes count toward this universe.
    #[inline]
    pub fn ledger_slots(self) -> &'static [VramLedgerSlot] {
        match self {
            Self::LlmInference => &[VramLedgerSlot::LlmKvCache, VramLedgerSlot::LlmWeightStaging],
            Self::Tensor10D | Self::AcousticPlane => &[VramLedgerSlot::Tensor10D],
            Self::Viewport => &[VramLedgerSlot::Viewport],
        }
    }
}

/// Pinned VRAM accounting bucket (zero-copy crossover between universes reads, not writes).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VramLedgerSlot {
    LlmKvCache = 0,
    LlmWeightStaging = 1,
    Tensor10D = 2,
    Viewport = 3,
}

/// Preferred async queue on the single `etalon::Device` (spatial concurrency, not MIG).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueLane {
    LlmCompute = 0,
    TensorCompute = 1,
    ViewportRender = 2,
}

/// Immutable consecutive byte range in the logical VRAM ledger (no overlap between universes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VramByteRange {
    pub offset: u64,
    pub size: u64,
}

impl VramByteRange {
    /// Zero-size range at offset 0.
    #[inline]
    pub const fn empty() -> Self {
        Self { offset: 0, size: 0 }
    }

    /// Exclusive end offset (`offset + size`, saturating).
    #[inline]
    pub fn end(&self) -> u64 {
        self.offset.saturating_add(self.size)
    }

    /// True when `[offset, offset+size)` lies entirely inside this partition pin.
    #[inline]
    pub fn contains(&self, alloc_offset: u64, alloc_size: u64) -> bool {
        alloc_size == 0
            || alloc_offset >= self.offset && alloc_offset.saturating_add(alloc_size) <= self.end()
    }
}

/// Hermetic partition: universe ↔ ledger bounds ↔ queue preference.
#[derive(Debug, Clone, Copy)]
pub struct UniversePartition {
    pub universe: ComputeUniverse,
    pub mode: OperationalMode,
    /// Hard cap for this universe (sum of its ledger slots).
    pub vram_budget_bytes: u64,
    /// Pinned consecutive ledger slice — U2 cannot grow into U0's range.
    pub ledger_range: VramByteRange,
    pub queue_lane: QueueLane,
}

/// Orchestrator enforces pinned boundaries on one adapter (Full / Eco / Reserve degrade per universe).
#[derive(Debug, Clone)]
pub struct UniverseOrchestrator {
    pub active_mode: OperationalMode,
    pub partitions: [UniversePartition; 3],
}

impl UniverseOrchestrator {
    /// VRAM split for the active operational mode (consecutive pins, no thrashing).
    #[inline]
    pub fn budget_triplet(total_bytes: u64, mode: OperationalMode) -> (u64, u64, u64) {
        match mode {
            OperationalMode::Reserve => {
                let u2 = total_bytes / 10;
                let rem = total_bytes.saturating_sub(u2);
                let u0 = rem / 2;
                let u1 = rem.saturating_sub(u0);
                (u0, u1, u2)
            }
            OperationalMode::Eco => {
                let u2 = total_bytes / 4;
                let rem = total_bytes.saturating_sub(u2);
                let u0 = rem.saturating_mul(6) / 10;
                let u1 = rem.saturating_sub(u0);
                (u0, u1, u2)
            }
            OperationalMode::Full => {
                let u0 = total_bytes.saturating_mul(55) / 100;
                let u1 = total_bytes.saturating_mul(25) / 100;
                let u2 = total_bytes.saturating_mul(15) / 100;
                (u0, u1, u2)
            }
        }
    }

    /// Build one partition for `universe` spanning
    /// `[offset, offset+size)` of the ledger under `mode`.
    fn partition_at_offset(
        universe: ComputeUniverse,
        mode: OperationalMode,
        offset: u64,
        size: u64,
    ) -> UniversePartition {
        UniversePartition {
            universe,
            mode,
            vram_budget_bytes: size,
            ledger_range: VramByteRange { offset, size },
            queue_lane: universe.default_queue_lane(),
        }
    }

    /// Mode-aware ledger partition (Track B2.2).
    pub fn from_total_budget(total_bytes: u64, mode: OperationalMode) -> Self {
        let (u0, u1, u2) = Self::budget_triplet(total_bytes, mode);
        Self {
            active_mode: mode,
            partitions: [
                Self::partition_at_offset(ComputeUniverse::LlmInference, mode, 0, u0),
                Self::partition_at_offset(ComputeUniverse::Tensor10D, mode, u0, u1),
                Self::partition_at_offset(
                    ComputeUniverse::Viewport,
                    mode,
                    u0.saturating_add(u1),
                    u2,
                ),
            ],
        }
    }

    /// Default split at **Full** fidelity: 55% U0 / 25% U1 / 15% U2 (~5% headroom implicit).
    #[inline]
    pub fn from_total_budget_full(total_bytes: u64) -> Self {
        Self::from_total_budget(total_bytes, OperationalMode::Full)
    }

    /// The pinned partition for `universe` (U3 resolves to the U1
    /// partition via `partition_index`).
    #[inline]
    pub fn partition(&self, universe: ComputeUniverse) -> &UniversePartition {
        &self.partitions[universe.partition_index()]
    }

    /// Global mode mapped per universe — LLM (U0) wins under pressure.
    #[inline]
    pub fn effective_mode(
        &self,
        universe: ComputeUniverse,
        global: OperationalMode,
    ) -> OperationalMode {
        match global {
            OperationalMode::Full => OperationalMode::Full,
            OperationalMode::Eco => match universe {
                ComputeUniverse::Viewport | ComputeUniverse::AcousticPlane => OperationalMode::Eco,
                _ => OperationalMode::Eco,
            },
            OperationalMode::Reserve => match universe {
                ComputeUniverse::LlmInference => OperationalMode::Full,
                ComputeUniverse::Tensor10D => OperationalMode::Eco,
                ComputeUniverse::Viewport | ComputeUniverse::AcousticPlane => {
                    OperationalMode::Reserve
                }
            },
        }
    }

    /// Particle cap for `universe` under `global` pressure (via
    /// `effective_mode`).
    #[inline]
    pub fn max_particles(&self, universe: ComputeUniverse, global: OperationalMode) -> u32 {
        self.effective_mode(universe, global).max_particles()
    }

    /// Whether bloom runs in `universe` under `global` pressure —
    /// Viewport only, and only at effective `Full`.
    #[inline]
    pub fn bloom_enabled(&self, universe: ComputeUniverse, global: OperationalMode) -> bool {
        universe == ComputeUniverse::Viewport
            && self.effective_mode(universe, global).bloom_enabled()
    }
}

/// Universe map derived from adapter budget + live operational mode (recomputed; 3 partitions).
#[inline]
pub fn universe_orchestrator() -> UniverseOrchestrator {
    let ledger = global_vram_ledger();
    UniverseOrchestrator::from_total_budget(ledger.budget().max(1), ledger.mode())
}

/// Alias retained for orchestration call sites.
#[inline]
pub fn global_universe_orchestrator() -> UniverseOrchestrator {
    universe_orchestrator()
}

/// U2-effective operational mode from live `VramLedger` pressure.
#[inline]
pub fn viewport_operational_mode() -> OperationalMode {
    let ledger = global_vram_ledger();
    universe_orchestrator().effective_mode(ComputeUniverse::Viewport, ledger.mode())
}

/// Zero-heap ambient draw throttle — static SSBO, dynamic `instance_count` (instant step-down).
#[inline]
pub fn ambient_draw_instances_for_mode(resident: u32, global: OperationalMode) -> u32 {
    let cap = universe_orchestrator()
        .effective_mode(ComputeUniverse::Viewport, global)
        .max_particles();
    resident.min(cap)
}

/// Live ledger hook for per-frame draw throttling (no buffer resize).
#[inline]
pub fn ambient_draw_instances(resident: u32) -> u32 {
    ambient_draw_instances_for_mode(resident, global_vram_ledger().mode())
}

/// Zero-heap VRAM budget tracker (bytes, atomics).
#[derive(Debug, Default)]
pub struct VramLedger {
    budget_bytes: AtomicU64,
    tensor_bytes: AtomicU64,
    kv_cache_bytes: AtomicU64,
    render_bytes: AtomicU64,
    llm_weight_staging_bytes: AtomicU64,
    /// Live, owned allocations admitted through `try_reserve_graphics`.
    graphics_reservations: etalon_resources::reservation::ReservationPool<6>,
    mode: AtomicU32,
}

impl VramLedger {
    /// Hard cap on tracked KV-cache bytes (448 MiB).
    pub const KV_CACHE_CAP_BYTES: u64 = 448 * 1024 * 1024;

    /// Bytes currently recorded in `slot` (relaxed read).
    #[inline]
    fn load_slot(&self, slot: VramLedgerSlot) -> u64 {
        match slot {
            VramLedgerSlot::LlmKvCache => self.kv_cache_bytes.load(Ordering::Relaxed),
            VramLedgerSlot::LlmWeightStaging => {
                self.llm_weight_staging_bytes.load(Ordering::Relaxed)
            }
            VramLedgerSlot::Tensor10D => self.tensor_bytes.load(Ordering::Relaxed),
            VramLedgerSlot::Viewport => self.render_bytes.load(Ordering::Relaxed),
        }
    }

    /// Write `bytes` into `slot` (KV cache clamped to
    /// `KV_CACHE_CAP_BYTES`) and refresh the operational mode.
    #[inline]
    fn store_slot(&self, slot: VramLedgerSlot, bytes: u64) {
        let bytes = match slot {
            VramLedgerSlot::LlmKvCache => bytes.min(Self::KV_CACHE_CAP_BYTES),
            _ => bytes,
        };
        match slot {
            VramLedgerSlot::LlmKvCache => self.kv_cache_bytes.store(bytes, Ordering::Relaxed),
            VramLedgerSlot::LlmWeightStaging => self
                .llm_weight_staging_bytes
                .store(bytes, Ordering::Relaxed),
            VramLedgerSlot::Tensor10D => self.tensor_bytes.store(bytes, Ordering::Relaxed),
            VramLedgerSlot::Viewport => self.render_bytes.store(bytes, Ordering::Relaxed),
        }
        self.refresh_mode();
    }

    /// Configured total budget in bytes.
    #[inline]
    pub fn budget(&self) -> u64 {
        self.budget_bytes.load(Ordering::Relaxed)
    }

    /// Bytes currently recorded in `slot`.
    #[inline]
    pub fn used_in_slot(&self, slot: VramLedgerSlot) -> u64 {
        self.load_slot(slot)
    }

    /// Record `bytes` as the new usage of `slot` (clamped for KV cache;
    /// refreshes mode).
    #[inline]
    pub fn record_slot(&self, slot: VramLedgerSlot, bytes: u64) {
        self.store_slot(slot, bytes);
    }

    /// Total recorded bytes across `universe`'s slots; the Viewport
    /// universe additionally includes live `try_reserve_graphics`
    /// reservations.
    #[inline]
    pub fn universe_used_bytes(&self, universe: ComputeUniverse) -> u64 {
        let recorded = universe
            .ledger_slots()
            .iter()
            .map(|s| self.load_slot(*s))
            .fold(0u64, u64::saturating_add);
        if universe == ComputeUniverse::Viewport {
            recorded.saturating_add(self.graphics_reservations.total_bytes())
        } else {
            recorded
        }
    }

    /// `universe` used-bytes ÷ its partition budget, clamped to
    /// [0, 1.25] (0 when the partition has no budget).
    #[inline]
    pub fn universe_pressure(
        &self,
        orchestrator: &UniverseOrchestrator,
        universe: ComputeUniverse,
    ) -> f32 {
        let cap = orchestrator.partition(universe).vram_budget_bytes;
        if cap == 0 {
            return 0.0;
        }
        (self.universe_used_bytes(universe) as f32 / cap as f32).clamp(0.0, 1.25)
    }

    /// Whether `extra_bytes` fits both inside `universe`'s partition
    /// range (at the current usage offset) and the global budget.
    #[inline]
    pub fn can_allocate_in_universe(
        &self,
        orchestrator: &UniverseOrchestrator,
        universe: ComputeUniverse,
        extra_bytes: u64,
    ) -> bool {
        let part = orchestrator.partition(universe);
        let used = self.universe_used_bytes(universe);
        if used.saturating_add(extra_bytes) > part.vram_budget_bytes {
            return false;
        }
        part.ledger_range
            .contains(part.ledger_range.offset.saturating_add(used), extra_bytes)
            && self.can_allocate(extra_bytes)
    }

    /// Map a ledger slot to its pinned byte offset inside the adapter ledger.
    #[inline]
    pub fn slot_byte_offset(orchestrator: &UniverseOrchestrator, slot: VramLedgerSlot) -> u64 {
        let universe = match slot {
            VramLedgerSlot::LlmKvCache | VramLedgerSlot::LlmWeightStaging => {
                ComputeUniverse::LlmInference
            }
            VramLedgerSlot::Tensor10D => ComputeUniverse::Tensor10D,
            VramLedgerSlot::Viewport => ComputeUniverse::Viewport,
        };
        let used_before = match slot {
            VramLedgerSlot::LlmWeightStaging => {
                orchestrator
                    .partition(ComputeUniverse::LlmInference)
                    .ledger_range
                    .offset
                    + global_vram_ledger().used_in_slot(VramLedgerSlot::LlmKvCache)
            }
            _ => orchestrator.partition(universe).ledger_range.offset,
        };
        used_before
    }

    /// Record `bytes` into `slot`, asserting it belongs to `universe`.
    #[inline]
    pub fn record_universe(&self, universe: ComputeUniverse, slot: VramLedgerSlot, bytes: u64) {
        debug_assert!(universe.ledger_slots().contains(&slot));
        self.store_slot(slot, bytes);
    }

    /// Ledger with `budget_bytes` total and zeroed usage counters.
    #[inline]
    pub fn new(budget_bytes: u64) -> Self {
        Self {
            budget_bytes: AtomicU64::new(budget_bytes),
            ..Default::default()
        }
    }

    /// Overwrite the total budget (does not refresh mode).
    #[inline]
    pub fn set_budget(&self, bytes: u64) {
        self.budget_bytes.store(bytes, Ordering::Relaxed);
    }

    /// Record Tensor10D (U1) usage bytes.
    #[inline]
    pub fn record_tensor(&self, bytes: u64) {
        self.record_universe(ComputeUniverse::Tensor10D, VramLedgerSlot::Tensor10D, bytes);
    }

    /// Record LLM KV-cache usage bytes (clamped to `KV_CACHE_CAP_BYTES`).
    #[inline]
    pub fn record_kv_cache(&self, bytes: u64) {
        self.record_universe(
            ComputeUniverse::LlmInference,
            VramLedgerSlot::LlmKvCache,
            bytes,
        );
    }

    /// Record Viewport (U2) render usage bytes.
    #[inline]
    pub fn record_render(&self, bytes: u64) {
        self.record_universe(ComputeUniverse::Viewport, VramLedgerSlot::Viewport, bytes);
    }

    /// Record LLM weight-staging usage bytes.
    #[inline]
    pub fn record_llm_staging(&self, bytes: u64) {
        self.record_universe(
            ComputeUniverse::LlmInference,
            VramLedgerSlot::LlmWeightStaging,
            bytes,
        );
    }

    /// Total used bytes — recorded slots plus live graphics
    /// reservations.
    #[inline]
    pub fn used_bytes(&self) -> u64 {
        self.recorded_used_bytes()
            .saturating_add(self.graphics_reservations.total_bytes())
    }

    /// Sum of the four recorded slot counters (excludes graphics
    /// reservations).
    #[inline]
    fn recorded_used_bytes(&self) -> u64 {
        self.tensor_bytes
            .load(Ordering::Relaxed)
            .saturating_add(self.kv_cache_bytes.load(Ordering::Relaxed))
            .saturating_add(self.render_bytes.load(Ordering::Relaxed))
            .saturating_add(self.llm_weight_staging_bytes.load(Ordering::Relaxed))
    }

    /// Global pressure = used ÷ budget, clamped to [0, 1.25] (0 with
    /// no budget configured).
    #[inline]
    pub fn pressure(&self) -> f32 {
        let budget = self.budget_bytes.load(Ordering::Relaxed);
        if budget == 0 {
            return 0.0;
        }
        (self.used_bytes() as f32 / budget as f32).clamp(0.0, 1.25)
    }

    /// Current operational mode (last `refresh_mode` result; `Full`
    /// before any write).
    #[inline]
    pub fn mode(&self) -> OperationalMode {
        match self.mode.load(Ordering::Relaxed) {
            1 => OperationalMode::Eco,
            2 => OperationalMode::Reserve,
            _ => OperationalMode::Full,
        }
    }

    /// Recompute the operational mode from live pressure and store it.
    #[inline]
    pub fn refresh_mode(&self) {
        let m = OperationalMode::from_pressure(self.pressure());
        self.mode.store(m as u32, Ordering::Relaxed);
    }

    /// Whether `extra_bytes` fits inside the global budget
    /// (overflow-safe comparison).
    #[inline]
    pub fn can_allocate(&self, extra_bytes: u64) -> bool {
        let budget = self.budget_bytes.load(Ordering::Relaxed);
        self.used_bytes()
            .checked_add(extra_bytes)
            .is_some_and(|required| required <= budget)
    }
}

/// Process-wide ledger (lazy static).
static LEDGER: std::sync::OnceLock<VramLedger> = std::sync::OnceLock::new();

/// Process-wide VRAM ledger (lazy static, 6 GiB default budget).
#[inline]
pub fn global_vram_ledger() -> &'static VramLedger {
    LEDGER.get_or_init(|| VramLedger::new(6 * 1024 * 1024 * 1024))
}

// ── Ambient telemetry pulses (atomics, zero-heap) ─────────────────────────────

static LLM_HEAT_MILLI: AtomicU32 = AtomicU32::new(0);
static LOGIC_FLASH_MILLI: AtomicU32 = AtomicU32::new(0);
static BAKE_PULSE_MILLI: AtomicU32 = AtomicU32::new(0);
static NETWORK_RIPPLE_MILLI: AtomicU32 = AtomicU32::new(0);
static PRODUCER_CYCLE_MILLI: AtomicU32 = AtomicU32::new(0);
static CONTEXT_RING_DROP_MILLI: AtomicU32 = AtomicU32::new(0);
static DRAFT_ACCEPT_MILLI: AtomicU32 = AtomicU32::new(0);
static DRAFT_LEN_CUR: AtomicU32 = AtomicU32::new(0);

/// Raise `atom` to at least `strength_milli` (monotonic-max pulse).
#[inline]
fn pulse(atom: &AtomicU32, strength_milli: u32) {
    let cur = atom.load(Ordering::Relaxed);
    atom.store(cur.max(strength_milli), Ordering::Relaxed);
}

/// Read `atom` as a [0,1] fraction, then subtract `decay`
/// (saturating) — per-frame ambient telemetry decay.
#[inline]
fn sample_decay(atom: &AtomicU32, decay: u32) -> f32 {
    let v = atom.load(Ordering::Relaxed);
    atom.store(v.saturating_sub(decay), Ordering::Relaxed);
    (v as f32 / 1000.0).clamp(0.0, 1.0)
}

/// Called once per autoregressive decode step (gguf_bridge hot loop).
#[inline]
pub fn record_llm_decode_step() {
    pulse(&LLM_HEAT_MILLI, 1000);
}

/// SPARQL / GeoSPARQL / rule resolution flash.
#[inline]
pub fn record_logic_flash() {
    pulse(&LOGIC_FLASH_MILLI, 900);
}

/// Tensor / Quin bake or encode event.
#[inline]
pub fn record_bake_pulse() {
    pulse(&BAKE_PULSE_MILLI, 850);
    global_vram_ledger().refresh_mode();
}

/// Mesh / network I/O ripple (daemon fetch, torrent, etc.).
#[inline]
pub fn record_network_ripple() {
    pulse(&NETWORK_RIPPLE_MILLI, 700);
}

/// U1 background producer completed a kNN inject cycle (B3.3).
#[inline]
pub fn record_producer_cycle(pushed_tokens: u32) {
    let strength = (500 + pushed_tokens.min(16) * 25).min(1000);
    pulse(&PRODUCER_CYCLE_MILLI, strength);
}

/// Context inject ring full — lossy drop rather than stalling U0.
#[inline]
pub fn record_context_ring_drop() {
    pulse(&CONTEXT_RING_DROP_MILLI, 800);
}

/// Topological speculative decode: accepted draft tokens this step (B3.1e).
#[inline]
pub fn record_draft_acceptance(accepted: u32, draft_len: u32) {
    if draft_len > 0 {
        let rate = ((accepted as u64) * 1000 / draft_len as u64).min(1000) as u32;
        DRAFT_LEN_CUR.store(draft_len, Ordering::Relaxed);
        pulse(&DRAFT_ACCEPT_MILLI, rate);
    }
}

/// Portal + desktop ambient field sampling (48 B contract subset).
#[inline]
pub fn sample_ambient_telemetry() -> [f32; 11] {
    let ledger = global_vram_ledger();
    [
        ledger.pressure(),
        sample_decay(&NETWORK_RIPPLE_MILLI, 25),
        sample_decay(&BAKE_PULSE_MILLI, 20),
        sample_decay(&LOGIC_FLASH_MILLI, 35),
        sample_decay(&LLM_HEAT_MILLI, 30),
        sample_decay(&PRODUCER_CYCLE_MILLI, 18),
        sample_decay(&CONTEXT_RING_DROP_MILLI, 22),
        0.08,
        0.25,
        ledger.pressure() * 0.5,
        ledger.mode() as u32 as f32,
    ]
}

// ── Shared wgpu device (native: one device per process) ───────────────────────

/// Negotiated rendering capability tier derived from adapter limits and features.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NegotiatedRenderTier {
    DesktopVulkanHigh = 0,
    WebGpuStandard = 1,
    WebGl2Downlevel = 2,
}

#[cfg(feature = "gpu-runtime")]
pub const NEGOTIATED_MAX_TEXTURE_ARRAY_LAYERS: u32 = 2048;

#[cfg(feature = "gpu-runtime")]
pub const NEGOTIATED_MAX_SAMPLED_TEXTURES_PER_STAGE: u32 = 64;

/// Opportunistically selects rendering features supported by `available` without
/// failing device creation on WebGL2 / downlevel adapters that omit them.
#[cfg(feature = "gpu-runtime")]
pub fn negotiate_render_features(available: etalon::Features) -> etalon::Features {
    let desired = etalon::Features::MULTI_DRAW_INDIRECT_COUNT
        | etalon::Features::INDIRECT_FIRST_INSTANCE
        | etalon::Features::TEXTURE_COMPRESSION_BC
        | etalon::Features::TEXTURE_COMPRESSION_ETC2;
    available & desired
}

/// Negotiates device limits safely clamped to `adapter_limits`, unlocking up to
/// 2 GiB+ buffers/storage bindings and 2048 texture array layers when supported
/// while remaining valid on WebGL2 / downlevel adapters.
#[cfg(feature = "gpu-runtime")]
pub fn negotiate_required_limits(adapter_limits: &etalon::Limits) -> etalon::Limits {
    let mut limits = etalon::Limits::default().or_worse_values_from(adapter_limits);
    limits.max_buffer_size = adapter_limits.max_buffer_size;
    limits.max_storage_buffer_binding_size = adapter_limits.max_storage_buffer_binding_size;
    limits.max_texture_array_layers = adapter_limits
        .max_texture_array_layers
        .min(NEGOTIATED_MAX_TEXTURE_ARRAY_LAYERS);
    limits.max_sampled_textures_per_shader_stage = adapter_limits
        .max_sampled_textures_per_shader_stage
        .min(NEGOTIATED_MAX_SAMPLED_TEXTURES_PER_STAGE);
    limits
}

#[cfg(feature = "gpu-runtime")]
impl NegotiatedRenderTier {
    /// Classifies the negotiated render tier from negotiated device limits.
    pub fn from_limits(limits: &etalon::Limits) -> Self {
        if limits.max_storage_buffers_per_shader_stage == 0
            || limits.max_storage_buffer_binding_size == 0
            || limits.max_compute_invocations_per_workgroup == 0
        {
            return Self::WebGl2Downlevel;
        }
        if limits.max_buffer_size >= (1u64 << 30)
            && limits.max_storage_buffer_binding_size >= (512u64 << 20)
            && limits.max_texture_array_layers >= NEGOTIATED_MAX_TEXTURE_ARRAY_LAYERS
        {
            return Self::DesktopVulkanHigh;
        }
        Self::WebGpuStandard
    }

    /// Classifies the negotiated render tier from backend, negotiated limits, and features.
    pub fn classify(
        backend: etalon::Backend,
        limits: &etalon::Limits,
        _features: etalon::Features,
    ) -> Self {
        if backend == etalon::Backend::Gl {
            return Self::WebGl2Downlevel;
        }
        Self::from_limits(limits)
    }
}

#[cfg(feature = "gpu-runtime")]
pub struct SharedGpuContext {
    pub provider_lease: etalon_agent::device_lease::DeviceLease,
    pub device: etalon::Device,
    pub queue: etalon::Queue,
    /// The wgpu instance — needed to create surfaces (must be same instance as adapter).
    pub instance: etalon::Instance,
    /// The wgpu adapter — needed to create surfaces and query capabilities.
    pub adapter: etalon::Adapter,
    /// Immutable adapter capability snapshot for diagnostics and feature negotiation.
    pub adapter_caps: GpuAdapterCaps,
    /// Feature subset actually requested on the process-wide device.
    pub enabled_features: GpuFeatureCaps,
    /// Negotiated rendering capability tier for this context.
    pub negotiated_tier: NegotiatedRenderTier,
    /// Whether `TIMESTAMP_QUERY` was negotiated on this device (adapter-dependent).
    /// When false, the LLM GPU profiler degrades to a no-op (CPU wall-clock only).
    pub timestamps_supported: bool,
    /// Nanoseconds per timestamp tick (`Queue::get_timestamp_period`); 0.0 when unsupported.
    pub timestamp_period_ns: f32,
}

#[cfg(feature = "gpu-runtime")]
impl SharedGpuContext {
    /// Negotiated rendering capability tier for this device.
    #[inline]
    pub fn negotiated_render_tier(&self) -> NegotiatedRenderTier {
        self.negotiated_tier
    }

    /// Logical queue lane for universe-tagged dispatch (B2.3).
    /// Single physical `etalon::Queue` today; lane tags preserve driver scheduling intent.
    #[inline]
    pub fn queue_for_lane(&self, lane: QueueLane) -> &etalon::Queue {
        let _ = lane;
        &self.queue
    }

    /// Queue for `universe`'s default lane — same physical queue;
    /// universe tagging is intent metadata today.
    #[inline]
    pub fn queue_for_universe(&self, universe: ComputeUniverse) -> &etalon::Queue {
        self.queue_for_lane(universe.default_queue_lane())
    }

    /// Create an Etalon HAL compute lane borrowing this device and queue.
    pub fn create_etalon_hal_lane(&self) -> etalon_agent::HalComputeLane {
        etalon_agent::HalComputeLane::new(
            std::sync::Arc::new(self.device.clone()),
            std::sync::Arc::new(self.queue.clone()),
            etalon_agent::QueueId(0),
        )
    }

    /// Create an Etalon ring-slab allocator with the requested capacity.
    pub fn create_etalon_slab_allocator(
        &self,
        capacity_bytes: u64,
        label: &str,
    ) -> etalon_agent::QualiaSlabAllocator {
        let _ = (&self.device, label);
        etalon_agent::QualiaSlabAllocator::new(
            capacity_bytes as usize,
            etalon_agent::slab::DEFAULT_BINDING_ALIGNMENT,
        )
    }
}

#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
static SHARED_GPU: OnceLock<Option<SharedGpuContext>> = OnceLock::new();

// WebGPU Device is !Send/!Sync (Rc internals). The browser is single-threaded,
// so the shared context lives in a thread-local leaked slot rather than a Sync OnceLock.
#[cfg(all(target_arch = "wasm32", feature = "gpu-runtime"))]
std::thread_local! {
    static WASM_SHARED_GPU: std::cell::Cell<Option<&'static SharedGpuContext>> =
        const { std::cell::Cell::new(None) };
}

/// Choose the DX12 shader compiler. DX12's legacy FXC compiler cannot compile our flash-attention
/// shader (`fused_attention.wgsl`, X4026) — DXC (the modern compiler) can. Resolution order:
///   1. `QUALIA_DXC_PATH` → `DynamicDxc` at that explicit `dxcompiler.dll` (bespoke override).
///   2. `dxcompiler.dll` beside the current executable (where `build.rs` copies the vendored
///      `vendor/dxc/` DLLs) → `DynamicDxc` at that path (turnkey — no env var needed).
///   3. Otherwise `Auto` (static-DXC → PATH-DXC → FXC) — graceful fallback (Vulkan stays default).
///
/// Resolution order documented above; returns the chosen compiler.
#[cfg(all(
    not(target_arch = "wasm32"),
    feature = "gpu-runtime",
    feature = "gpu-native-dx12"
))]
fn resolve_dx12_compiler() -> etalon::Dx12Compiler {
    if let Ok(p) = std::env::var("QUALIA_DXC_PATH") {
        if !p.trim().is_empty() {
            log::info!("shared_gpu|dx12_compiler|DynamicDxc(env)={p}");
            return etalon::Dx12Compiler::DynamicDxc { dxc_path: p };
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let dll = dir.join("dxcompiler.dll");
            if dll.exists() {
                log::info!(
                    "shared_gpu|dx12_compiler|DynamicDxc(vendored)={}",
                    dll.display()
                );
                return etalon::Dx12Compiler::DynamicDxc {
                    dxc_path: dll.to_string_lossy().into_owned(),
                };
            }
        }
    }
    etalon::Dx12Compiler::Auto
}

/// Native init: request a high-performance adapter (falling back to
/// the default), then build the `SharedGpuContext` for it.
#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
async fn init_shared_gpu_async() -> Result<SharedGpuContext, String> {
    // Inference-pipeline (GPU backend) selection. Default = wgpu's own pick; `QUALIA_WGPU_BACKEND`
    // pins it (e.g. =vulkan for the vendor-neutral path). The capability checker then reports what
    // was actually selected + the recommendation, so "which pipeline is this machine on" is visible.
    // DX12 shader compiler: the legacy FXC (D3DCompile) compiler CANNOT compile our flash-attention
    // shader (`fused_attention.wgsl` — barriers after a per-thread varying-length SDPA loop; FXC
    // error X4026), which is what the long-mislabelled "DX12 decode deadlock" actually was. DXC (the
    // modern DirectX Shader Compiler) compiles it correctly. wgpu's own default is `Auto`
    // (static-DXC → DXC-on-PATH → FXC), so DX12 silently falls back to FXC unless `dxcompiler.dll`
    // is discoverable. `QUALIA_DXC_PATH` points wgpu straight at a `dxcompiler.dll` (with `dxil.dll`
    // alongside it, for DXIL signing) so DX12 uses DXC without needing it on PATH. Absent the var we
    // keep `Auto` (Vulkan stays the working default backend regardless).
    let mut desc = etalon::InstanceDescriptor::new_without_display_handle();
    #[cfg(feature = "gpu-native-dx12")]
    {
        let dx12_compiler = resolve_dx12_compiler();
        desc.backend_options.dx12.shader_compiler = dx12_compiler;
    }
    if let Some(backends) = caps::qualia_backend_override() {
        log::info!("shared_gpu|backend_override|QUALIA_WGPU_BACKEND={backends:?}");
        desc.backends = backends;
    } else if cfg!(target_os = "windows") {
        #[cfg(feature = "gpu-native-dx12")]
        {
            // Windows default = DX12. It is the verified-reliable native path: the DXC compiler fix
            // builds the fused-attention shader, and DX12 decodes Q4_K_M / large models (e.g.
            // llama-3.2-3b) that the Vulkan/SPIR-V path currently HANGS on (tracked bug). Vulkan is
            // still the default off-Windows and remains selectable anywhere via QUALIA_WGPU_BACKEND=vulkan.
            desc.backends = etalon::Backends::DX12;
            log::info!(
                "shared_gpu|backend_default|windows->dx12 (override with QUALIA_WGPU_BACKEND=vulkan)"
            );
        }
        #[cfg(not(feature = "gpu-native-dx12"))]
        {
            // Use VULKAN only by default on Windows portable builds so DiscreteGpu
            // (NVIDIA/AMD) is selected without initializing WGL on the Intel integrated GPU.
            desc.backends = etalon::Backends::VULKAN;
            log::info!("shared_gpu|backend_default|windows->vulkan_portable_build");
        }
    }
    let backends = desc.backends;
    let instance = etalon::Instance::new(desc);
    let pref = std::env::var("SYNTH_GPU_PREFERENCE")
        .or_else(|_| std::env::var("QUALIA_GPU_PREFERENCE"))
        .unwrap_or_else(|_| "discrete".to_string())
        .trim()
        .to_ascii_lowercase();
    let reject_igpu = std::env::var("SYNTH_REJECT_IGPU")
        .or_else(|_| std::env::var("QUALIA_REJECT_IGPU"))
        .map(|v| matches!(v.trim(), "1" | "true" | "yes"))
        .unwrap_or(pref == "discrete-only" || pref == "no-igpu");

    let enumerated = instance.enumerate_adapters(backends).await;
    let picked_from_enum = if let Some(sub) = pref.strip_prefix("name:") {
        let needle = sub.trim();
        enumerated
            .into_iter()
            .find(|a| a.get_info().name.to_ascii_lowercase().contains(needle))
    } else if pref == "integrated" || pref == "igpu" || pref == "low-power" {
        enumerated
            .into_iter()
            .find(|a| a.get_info().device_type == etalon::DeviceType::IntegratedGpu)
    } else {
        // Strictly prefer DiscreteGpu first so we never default to the Intel on-board iGPU
        let mut discrete = None;
        let mut fallback = None;
        for a in enumerated {
            if a.get_info().device_type == etalon::DeviceType::DiscreteGpu {
                discrete = Some(a);
                break;
            }
            if fallback.is_none() && (!reject_igpu || a.get_info().device_type != etalon::DeviceType::IntegratedGpu) {
                fallback = Some(a);
            }
        }
        discrete.or(fallback)
    };

    let adapter = match picked_from_enum {
        Some(a) => a,
        None => {
            if reject_igpu {
                return Err(format!(
                    "No DiscreteGpu found and integrated GPU is disabled (SYNTH_GPU_PREFERENCE={pref})"
                ));
            }
            let power_preference = if pref == "integrated" || pref == "igpu" || pref == "low-power" {
                etalon::PowerPreference::LowPower
            } else {
                etalon::PowerPreference::HighPerformance
            };
            instance
                .request_adapter(&etalon::RequestAdapterOptions {
                    power_preference,
                    ..Default::default()
                })
                .await
                .map_err(|e| format!("Failed to find wgpu adapter: {e}"))?
        }
    };

    // Primary circuit only: size the process-wide VRAM ledger from the best adapter's dedicated
    // memory (Windows/DXGI). The global ledger models the PRIMARY LLM device's budget, so the
    // per-circuit `device_registry` path (auxiliary GPUs) deliberately does NOT touch it.
    #[cfg(target_os = "windows")]
    if let Ok(memory) = crate::directml_bridge::probe_best_adapter_memory() {
        let total_local = memory
            .local_budget_bytes
            .max(memory.dedicated_vram_bytes)
            .max(memory.available_local_bytes());
        if total_local > 0 {
            global_vram_ledger().set_budget(total_local);
        }
    }

    init_shared_gpu_for_adapter(instance, adapter).await
}

#[cfg(all(target_arch = "wasm32", feature = "gpu-runtime"))]
pub(crate) use etalon_resources::device_caps::webgpu_minimum_limits;

/// Build a [`SharedGpuContext`] from a GIVEN instance + adapter — the reusable core shared by the
/// process-wide primary device ([`init_shared_gpu_async`], which requests its own HighPerformance
/// adapter then delegates here) and the per-circuit [`device_registry`]. Requests only
/// adapter-advertised features, raises buffer-size limits to the adapter maximum, and negotiates
/// timestamps. Never panics; returns `Err` on device-request failure so callers can fall back.
#[cfg(feature = "gpu-runtime")]
pub(crate) async fn init_shared_gpu_for_adapter(
    instance: etalon::Instance,
    adapter: etalon::Adapter,
) -> Result<SharedGpuContext, String> {
    let adapter_caps = GpuAdapterCaps::from_adapter(&adapter);
    log::info!(
        "shared_gpu|adapter|{}|{}",
        adapter_caps.summary_line(),
        adapter_caps.llm_feature_line()
    );
    // Git pin `a8f12b3` has no `anvil_bind`. Local N3 is `--config .cargo/production-core.toml`
    // which path-patches Etalon and sets `--cfg anvil_n3_bind`.
    #[cfg(all(not(target_arch = "wasm32"), anvil_n3_bind))]
    {
        let uuid = etalon_agent::anvil_bind::live_device_uuid(&adapter).await;
        if uuid.iter().any(|b| *b != 0) {
            log::info!("shared_gpu|anvil_n3|deviceUUID bound");
            if let Some(path) = crate::identity::anvil_policy::default_node_profile_path() {
                match crate::identity::anvil_policy::persist_gpu_uuid(&path, uuid) {
                    Ok(true) => log::info!("shared_gpu|anvil_n3|wrote {}", path.display()),
                    Ok(false) => {}
                    Err(e) => log::info!("shared_gpu|anvil_n3|profile unchanged ({e:?})"),
                }
            }
        }
    }
    log::info!(
        "shared_gpu|inference_backend|{}|recommend: {}",
        adapter_caps.backend_label(),
        caps::recommend_inference_backend(&adapter_caps)
    );
    if adapter_caps.is_integrated_gpu()
        && std::env::var("QUALIA_LLM_ALLOW_IGPU").ok().as_deref() != Some("1")
    {
        log::warn!(
            "shared_gpu|adapter|integrated_gpu_selected|set QUALIA_LLM_ALLOW_IGPU=1 to acknowledge this for native LLM runs"
        );
    }

    // Request only features the adapter advertises, and keep the selector in the caps module so
    // native feature policy stays visible. Today only timestamps are used by default; f16,
    // subgroup, pipeline-cache/statistics, cooperative matrix, and render indirect/compression
    // features are enabled opportunistically when advertised by the adapter.
    let available_features = adapter.features();
    let required_features =
        requested_native_llm_features(available_features) | negotiate_render_features(available_features);
    let enabled_features = GpuFeatureCaps::from_features(required_features);
    log::info!(
        "shared_gpu|enabled_features|{}",
        enabled_features.compact_flags()
    );
    if adapter_caps.features.cooperative_matrix && !enabled_features.cooperative_matrix {
        log::info!(
            "shared_gpu|cooperative_matrix_supported_but_disabled|set QUALIA_WGPU_EXPERIMENTAL_FEATURES=1 to request it"
        );
    }
    let _ts_supported = enabled_features.timestamp_query;
    // Modern weight tensors and 16M instanced render buffers exceed the WebGPU baseline defaults
    // (max_buffer_size = 256 MiB, max_storage_buffer_binding_size = 128 MiB). Negotiate higher
    // buffer, storage, array-layer, and sampled-texture limits clamped safely to `adapter_limits`
    // while degrading cleanly on WebGL2 / downlevel adapters.
    let adapter_limits = {
        #[cfg(target_arch = "wasm32")]
        {
            if adapter_caps.backend == etalon::Backend::Noop {
                webgpu_minimum_limits()
            } else if adapter_caps.backend == etalon::Backend::Gl {
                etalon::Limits::downlevel_webgl2_defaults()
            } else {
                adapter.limits()
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            adapter.limits()
        }
    };
    let required_limits = negotiate_required_limits(&adapter_limits);
    let negotiated_tier =
        NegotiatedRenderTier::classify(adapter_caps.backend, &required_limits, required_features);
    let experimental_features = if required_features.intersects(
        etalon::Features::EXPERIMENTAL_COOPERATIVE_MATRIX | etalon::Features::EXPERIMENTAL_RAY_QUERY,
    ) {
        // Safety: experimental capabilities are requested only after intersecting
        // with the selected adapter's advertised feature set. Callers must also
        // explicitly opt in through QUALIA_WGPU_EXPERIMENTAL_FEATURES.
        unsafe { etalon::ExperimentalFeatures::enabled() }
    } else {
        etalon::ExperimentalFeatures::disabled()
    };
    let context = etalon_agent::shared_device::DeviceContext::request(
        instance,
        adapter,
        &etalon::DeviceDescriptor {
            required_features,
            required_limits,
            experimental_features,
            ..Default::default()
        },
    )
    .await?;
    Ok(SharedGpuContext {
        provider_lease: context.lease,
        device: context.device,
        queue: context.queue,
        instance: context.instance,
        adapter: context.adapter,
        adapter_caps: context.adapter_caps,
        enabled_features: context.enabled_features,
        negotiated_tier,
        timestamps_supported: context.timestamps_supported,
        timestamp_period_ns: context.timestamp_period_ns,
    })
}

/// Process-wide wgpu device + queue, or `None` when no usable GPU adapter exists
/// (headless / integrated-only / GPU-less machine, or the tokio runtime can't start).
///
/// Callers that can degrade to CPU MUST use this and fall back on `None`, rather than
/// `shared_gpu()` which aborts the process. The `None` result is cached, so a GPU-less
/// machine probes once. (Init is lazy and reused by QTensorEngine + render.)
#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
pub fn try_shared_gpu() -> Option<&'static SharedGpuContext> {
    #[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
    crate::wgsl_forge::install_device_policy();
    SHARED_GPU
        .get_or_init(|| {
            let handle = match tokio::runtime::Handle::try_current() {
                Ok(h) => h,
                Err(_) => match tokio::runtime::Runtime::new() {
                    Ok(rt) => Box::leak(Box::new(rt)).handle().clone(),
                    Err(_) => return None,
                },
            };
            tokio::task::block_in_place(|| handle.block_on(init_shared_gpu_async()).ok())
        })
        .as_ref()
}

/// Fail-closed probe when `gpu-runtime` is off (qdnf-only / ontology lite).
/// Returns `None` so CPU floors stay live. Never panics. Does not name wgpu.
#[cfg(not(feature = "gpu-runtime"))]
pub fn try_shared_gpu() -> Option<&'static ()> {
    None
}

/// Install the process-wide WebGPU device (browser). Idempotent.
/// Graph accel, the volumetric renderer, and LLM decode all reuse this device.
#[cfg(all(target_arch = "wasm32", feature = "gpu-runtime"))]
pub async fn ensure_shared_gpu() -> Result<(), String> {
    if WASM_SHARED_GPU.with(|c| c.get().is_some()) {
        return Ok(());
    }
    etalon_wasm::readback::recover_browser_worker()
        .map_err(|error| format!("Browser device recovery: {error:?}"))?;
    let ctx = init_shared_gpu_wasm().await?;
    // Another initializer may have installed the shared device while we awaited the adapter.
    if WASM_SHARED_GPU.with(|c| c.get().is_some()) {
        return Ok(());
    }
    let leaked: &'static SharedGpuContext = Box::leak(Box::new(ctx));
    WASM_SHARED_GPU.with(|c| c.set(Some(leaked)));
    let owner_identity = leaked as *const SharedGpuContext as usize;
    let worker = etalon_wasm::readback::browser_worker();
    leaked.device.set_device_lost_callback(move |reason, message| {
        let retired = WASM_SHARED_GPU.with(|slot| {
            if slot.get().is_some_and(|current| current as *const SharedGpuContext as usize == owner_identity) {
                slot.set(None);
                true
            } else {
                false
            }
        });
        if retired {
            worker.lock().unwrap().notify_device_lost();
            crate::gguf_bridge::WASM_ENGINE_INSTANCE.with(|slot| {
                *slot.borrow_mut() = None;
            });
            log::warn!("shared_gpu|browser_device_lost|{reason:?}|{message}");
        }
    });
    Ok(())
}

/// WASM init: request a BROWSER_WEBGPU adapter (high-performance,
/// falling back to default), then build the `SharedGpuContext` for it.
#[cfg(all(target_arch = "wasm32", feature = "gpu-runtime"))]
async fn init_shared_gpu_wasm() -> Result<SharedGpuContext, String> {
    let mut desc = etalon::InstanceDescriptor::new_without_display_handle();
    desc.backends = etalon::Backends::BROWSER_WEBGPU;
    let instance = etalon::Instance::new(desc);
    let adapter = match instance
        .request_adapter(&etalon::RequestAdapterOptions {
            power_preference: etalon::PowerPreference::HighPerformance,
            ..Default::default()
        })
        .await
    {
        Ok(a) => a,
        Err(high_err) => instance
            .request_adapter(&etalon::RequestAdapterOptions::default())
            .await
            .map_err(|e| {
                format!(
                    "Failed to find WebGPU adapter (high-performance: {high_err}; default: {e})"
                )
            })?,
    };
    init_shared_gpu_for_adapter(instance, adapter).await
}

/// The thread-local shared GPU context, `None` until
/// `ensure_shared_gpu` succeeds (WASM: per-thread slot since `Device`
/// is `!Send`/`!Sync`).
#[cfg(all(target_arch = "wasm32", feature = "gpu-runtime"))]
pub fn try_shared_gpu() -> Option<&'static SharedGpuContext> {
    WASM_SHARED_GPU.with(|c| c.get())
}

/// Shared GPU context — **panics** if init hasn't run; prefer
/// [`try_shared_gpu`] on fallible paths.
#[cfg(all(target_arch = "wasm32", feature = "gpu-runtime"))]
pub fn shared_gpu() -> &'static SharedGpuContext {
    try_shared_gpu().expect("shared wgpu init failed — call ensure_shared_gpu() first")
}

/// Process-wide wgpu device + queue (lazy init). **Panics** if no GPU is available —
/// use only where a device is genuinely mandatory. Prefer [`try_shared_gpu`] on any
/// path that can fall back to CPU.
#[cfg(all(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
pub fn shared_gpu() -> &'static SharedGpuContext {
    try_shared_gpu().expect("shared wgpu init failed")
}

/// Convenience helper to obtain an Etalon HAL compute lane from the shared GPU context,
/// or `None` if GPU runtime is unavailable or failed to initialize.
#[cfg(feature = "gpu-runtime")]
pub fn try_shared_etalon_hal_lane() -> Option<etalon_agent::HalComputeLane> {
    try_shared_gpu().map(|g| g.create_etalon_hal_lane())
}

#[cfg(all(test, not(target_arch = "wasm32"), feature = "gpu-runtime"))]
mod shared_gpu_robustness_tests {
    use super::*;

    #[test]
    fn try_shared_gpu_never_panics_and_is_idempotent() {
        // The point of the fix: probing for a GPU must NOT abort the process on a
        // GPU-less / headless machine, and the None/Some result is cached so repeated
        // calls agree (a GPU-less box probes exactly once).
        let first = try_shared_gpu().is_some();
        let second = try_shared_gpu().is_some();
        assert_eq!(first, second, "try_shared_gpu must be cached + consistent");
    }
}

#[cfg(all(test, not(all(not(target_arch = "wasm32"), feature = "gpu-runtime"))))]
mod try_shared_gpu_fail_closed_tests {
    use super::*;

    #[test]
    fn try_shared_gpu_is_none_without_gpu_runtime() {
        assert!(try_shared_gpu().is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reports which GPU backend the engine's shared device actually selected for inference on this
    /// machine (default, or pinned by `QUALIA_WGPU_BACKEND`). Run default vs `QUALIA_WGPU_BACKEND=vulkan`
    /// in separate processes to confirm the override drives the real device.
    #[cfg(all(not(target_arch = "wasm32"), feature = "gpu-runtime"))]
    #[test]
    #[serial_test::serial(gpu)]
    fn report_inference_backend() {
        if !crate::wgsl_forge::test_gpu_available() {
            return;
        }
        let g = shared_gpu();
        eprintln!(
            "[inference-backend] selected = {} | recommend: {}",
            g.adapter_caps.backend_label(),
            recommend_inference_backend(&g.adapter_caps),
        );
        eprintln!("[inference-backend] {}", g.adapter_caps.summary_line());
        // The device must really exist (a backend was selected and an adapter acquired).
        assert!(!g.adapter_caps.backend_label().is_empty());
    }

    #[test]
    fn pressure_triggers_eco_and_reserve() {
        let ledger = VramLedger::new(1000);
        ledger.record_tensor(500);
        assert_eq!(ledger.mode(), OperationalMode::Full);
        ledger.record_kv_cache(300);
        assert_eq!(ledger.mode(), OperationalMode::Eco);
        ledger.record_render(200);
        assert_eq!(ledger.mode(), OperationalMode::Reserve);
    }

    #[test]
    fn universe_partitions_sum_below_total() {
        let orch = UniverseOrchestrator::from_total_budget_full(10_000);
        let sum: u64 = orch.partitions.iter().map(|p| p.vram_budget_bytes).sum();
        assert!(sum <= 10_000);
        assert_eq!(
            orch.partition(ComputeUniverse::LlmInference)
                .vram_budget_bytes,
            5500
        );
    }

    #[test]
    fn reserve_mode_caps_u2_at_ten_percent() {
        let orch = UniverseOrchestrator::from_total_budget(10_000, OperationalMode::Reserve);
        assert_eq!(
            orch.partition(ComputeUniverse::Viewport).vram_budget_bytes,
            1_000
        );
        assert_eq!(
            orch.partition(ComputeUniverse::LlmInference)
                .vram_budget_bytes,
            4_500
        );
        assert_eq!(orch.active_mode, OperationalMode::Reserve);
    }

    #[test]
    fn ledger_ranges_are_consecutive_non_overlapping() {
        let orch = UniverseOrchestrator::from_total_budget(10_000, OperationalMode::Eco);
        let u0 = orch.partition(ComputeUniverse::LlmInference).ledger_range;
        let u1 = orch.partition(ComputeUniverse::Tensor10D).ledger_range;
        let u2 = orch.partition(ComputeUniverse::Viewport).ledger_range;
        assert_eq!(u0.offset, 0);
        assert_eq!(u1.offset, u0.end());
        assert_eq!(u2.offset, u1.end());
        assert!(u2.end() <= 10_000);
    }

    #[test]
    fn u2_cannot_evict_u0_kv_under_reserve() {
        let orch = UniverseOrchestrator::from_total_budget_full(10_000);
        assert_eq!(
            orch.effective_mode(ComputeUniverse::LlmInference, OperationalMode::Reserve),
            OperationalMode::Full
        );
        assert_eq!(
            orch.effective_mode(ComputeUniverse::Viewport, OperationalMode::Reserve),
            OperationalMode::Reserve
        );
    }

    #[test]
    fn universe_budget_isolated() {
        let ledger = VramLedger::new(10_000);
        let orch = UniverseOrchestrator::from_total_budget_full(10_000);
        ledger.record_render(2000);
        assert!(ledger.can_allocate_in_universe(&orch, ComputeUniverse::LlmInference, 5000));
        assert!(!ledger.can_allocate_in_universe(&orch, ComputeUniverse::Viewport, 2000));
    }

    #[test]
    fn ambient_draw_instant_step_by_mode() {
        let orch =
            UniverseOrchestrator::from_total_budget(6 * 1024 * 1024 * 1024, OperationalMode::Full);
        assert_eq!(
            orch.max_particles(ComputeUniverse::Viewport, OperationalMode::Full),
            50_000
        );
        assert_eq!(
            orch.max_particles(ComputeUniverse::Viewport, OperationalMode::Eco),
            8_000
        );
        assert_eq!(
            orch.max_particles(ComputeUniverse::Viewport, OperationalMode::Reserve),
            0
        );

        let resident = 50_000_u32;
        assert_eq!(
            ambient_draw_instances_for_mode(resident, OperationalMode::Full),
            50_000
        );
        assert_eq!(
            ambient_draw_instances_for_mode(resident, OperationalMode::Eco),
            8_000
        );
        assert_eq!(
            ambient_draw_instances_for_mode(resident, OperationalMode::Reserve),
            0
        );
        assert_eq!(
            ambient_draw_instances_for_mode(3_000, OperationalMode::Eco),
            3_000
        );
    }

    #[cfg(feature = "gpu-runtime")]
    #[test]
    fn negotiate_limits_scales_up_to_desktop_vulkan_high_and_clamps_layers() {
        let two_gib = 2u64 * 1024 * 1024 * 1024;
        let mut vulkan_adapter = etalon::Limits::default();
        vulkan_adapter.max_buffer_size = two_gib;
        vulkan_adapter.max_storage_buffer_binding_size = two_gib;
        vulkan_adapter.max_texture_array_layers = 4096;
        vulkan_adapter.max_sampled_textures_per_shader_stage = 128;

        let negotiated = negotiate_required_limits(&vulkan_adapter);
        assert!(negotiated.check_limits(&vulkan_adapter));
        assert_eq!(negotiated.max_buffer_size, two_gib);
        assert_eq!(negotiated.max_storage_buffer_binding_size, two_gib);
        assert_eq!(
            negotiated.max_texture_array_layers,
            NEGOTIATED_MAX_TEXTURE_ARRAY_LAYERS
        );
        assert_eq!(
            negotiated.max_sampled_textures_per_shader_stage,
            NEGOTIATED_MAX_SAMPLED_TEXTURES_PER_STAGE
        );
        assert_eq!(
            NegotiatedRenderTier::from_limits(&negotiated),
            NegotiatedRenderTier::DesktopVulkanHigh
        );
        assert_eq!(
            NegotiatedRenderTier::classify(
                etalon::Backend::Vulkan,
                &negotiated,
                etalon::Features::empty()
            ),
            NegotiatedRenderTier::DesktopVulkanHigh
        );
    }

    #[cfg(feature = "gpu-runtime")]
    #[test]
    fn negotiate_limits_preserves_webgpu_standard_tier() {
        let webgpu_adapter = etalon::Limits::default();
        let negotiated = negotiate_required_limits(&webgpu_adapter);
        assert!(negotiated.check_limits(&webgpu_adapter));
        assert_eq!(negotiated.max_buffer_size, 256 << 20);
        assert_eq!(negotiated.max_storage_buffer_binding_size, 128 << 20);
        assert_eq!(negotiated.max_texture_array_layers, 256);
        assert_eq!(negotiated.max_sampled_textures_per_shader_stage, 16);
        assert_eq!(
            NegotiatedRenderTier::from_limits(&negotiated),
            NegotiatedRenderTier::WebGpuStandard
        );
        assert_eq!(
            NegotiatedRenderTier::classify(
                etalon::Backend::BrowserWebGpu,
                &negotiated,
                etalon::Features::empty()
            ),
            NegotiatedRenderTier::WebGpuStandard
        );
    }

    #[cfg(feature = "gpu-runtime")]
    #[test]
    fn negotiate_limits_safe_for_webgl2_downlevel() {
        let webgl2_adapter = etalon::Limits::downlevel_webgl2_defaults();
        let negotiated = negotiate_required_limits(&webgl2_adapter);
        assert!(
            negotiated.check_limits(&webgl2_adapter),
            "negotiated limits must never exceed WebGL2 downlevel adapter limits"
        );
        assert_eq!(negotiated.max_storage_buffer_binding_size, 0);
        assert_eq!(negotiated.max_storage_buffers_per_shader_stage, 0);
        assert_eq!(
            NegotiatedRenderTier::from_limits(&negotiated),
            NegotiatedRenderTier::WebGl2Downlevel
        );
        assert_eq!(
            NegotiatedRenderTier::classify(
                etalon::Backend::Gl,
                &etalon::Limits::default(),
                etalon::Features::empty()
            ),
            NegotiatedRenderTier::WebGl2Downlevel
        );
    }

    #[cfg(feature = "gpu-runtime")]
    #[test]
    fn negotiate_render_features_is_strict_subset_of_adapter_features() {
        assert_eq!(
            negotiate_render_features(etalon::Features::empty()),
            etalon::Features::empty()
        );
        let available = etalon::Features::MULTI_DRAW_INDIRECT_COUNT
            | etalon::Features::TEXTURE_COMPRESSION_BC
            | etalon::Features::SHADER_F16;
        let selected = negotiate_render_features(available);
        assert!(selected.contains(etalon::Features::MULTI_DRAW_INDIRECT_COUNT));
        assert!(selected.contains(etalon::Features::TEXTURE_COMPRESSION_BC));
        assert!(!selected.contains(etalon::Features::TEXTURE_COMPRESSION_ETC2));
        assert!(!selected.contains(etalon::Features::SHADER_F16));
        assert!(available.contains(selected));
    }
}
