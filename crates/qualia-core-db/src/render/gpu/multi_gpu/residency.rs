//! Per-adapter GPU residency isolation, immutable host-RAM Master mapping, timeline fences,
//! and cross-adapter external surface sharing (`WP-SOTA-21`).
//!
//! Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::MultiGpuError;

/// Host-RAM read-only immutable `.hmc`/`.10d` Master mapping shared across all adapters (`G >= 1`).
///
/// Zero mutable GPU state is ever shared across adapters; every adapter reads from this immutable
/// byte backing and verifies bit-identical `master_sha256` before and after multi-GPU scheduling.
#[derive(Clone, Debug)]
pub struct SharedImmutableMaster {
    bytes: Arc<[u8]>,
    master_sha256: [u8; 32],
}

impl SharedImmutableMaster {
    /// Wraps an owned read-only byte vector and computes its immutable SHA-256 digest.
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self::from_arc(Arc::from(bytes.into_boxed_slice()))
    }

    /// Wraps an existing `Arc<[u8]>` read-only mapping and computes its immutable SHA-256 digest.
    pub fn from_arc(bytes: Arc<[u8]>) -> Self {
        let digest = Sha256::digest(&bytes);
        let mut master_sha256 = [0u8; 32];
        master_sha256.copy_from_slice(&digest);
        Self { bytes, master_sha256 }
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    pub const fn master_sha256(&self) -> [u8; 32] {
        self.master_sha256
    }

    pub fn master_sha256_hex(&self) -> String {
        encode_hex_32(&self.master_sha256)
    }

    /// Re-hashes the host-RAM byte slice and verifies exact bit-identity against `master_sha256`.
    pub fn verify_integrity(&self) -> Result<[u8; 32], MultiGpuError> {
        let digest = Sha256::digest(&self.bytes);
        let mut actual = [0u8; 32];
        actual.copy_from_slice(&digest);
        if actual != self.master_sha256 {
            return Err(MultiGpuError::MasterIntegrityMismatch {
                expected_hex: encode_hex_32(&self.master_sha256),
                actual_hex: encode_hex_32(&actual),
            });
        }
        Ok(actual)
    }
}

/// Type-tagged GPU resource wrapper enforcing hard per-adapter ownership isolation.
///
/// Any attempt to read or submit a handle on a different `GpuResidencyContext` fails closed with
/// [`MultiGpuError::CrossAdapterHandleLeak`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdapterScopedHandle<T> {
    adapter_id: String,
    adapter_index: u32,
    resource_label: String,
    byte_size: u64,
    inner: T,
}

impl<T> AdapterScopedHandle<T> {
    pub fn adapter_id(&self) -> &str {
        &self.adapter_id
    }

    pub const fn adapter_index(&self) -> u32 {
        self.adapter_index
    }

    pub fn resource_label(&self) -> &str {
        &self.resource_label
    }

    pub const fn byte_size(&self) -> u64 {
        self.byte_size
    }

    /// Fail-closed ownership check against a target adapter's identity and index.
    pub fn verify_owner(
        &self,
        ctx_adapter_id: &str,
        ctx_adapter_index: u32,
    ) -> Result<(), MultiGpuError> {
        if self.adapter_id != ctx_adapter_id || self.adapter_index != ctx_adapter_index {
            return Err(MultiGpuError::CrossAdapterHandleLeak {
                handle_adapter_id: self.adapter_id.clone(),
                handle_adapter_index: self.adapter_index,
                target_adapter_id: ctx_adapter_id.to_string(),
                target_adapter_index: ctx_adapter_index,
            });
        }
        Ok(())
    }

    /// Borrows the inner resource only if owned by `ctx`, failing closed otherwise.
    pub fn borrow_for(&self, ctx: &GpuResidencyContext) -> Result<&T, MultiGpuError> {
        self.verify_owner(&ctx.adapter_id, ctx.adapter_index)?;
        Ok(&self.inner)
    }

    /// Consumes the wrapper and yields `T` only if owned by `ctx`.
    pub fn into_inner_for(self, ctx: &GpuResidencyContext) -> Result<T, MultiGpuError> {
        self.verify_owner(&ctx.adapter_id, ctx.adapter_index)?;
        Ok(self.inner)
    }
}

/// Static configuration for constructing one [`GpuResidencyContext`] per adapter (`G >= 1`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GpuAdapterConfig {
    pub adapter_index: u32,
    pub adapter_id: String,
    /// `0..=6` matching `AnvilHardwareTier::H0..H6`.
    pub hardware_tier: u8,
    pub vram_budget_bytes: u64,
    pub ema_gpu_ms: f64,
    pub attached_display_ids: Vec<String>,
    pub seam_safe_multi_display: bool,
    pub simulated_cross_adapter: bool,
}

/// Isolated per-adapter GPU residency ledger and execution telemetry (`G >= 1`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GpuResidencyContext {
    pub adapter_index: u32,
    pub adapter_id: String,
    pub hardware_tier: u8,
    pub vram_budget_bytes: u64,
    pub vram_allocated_bytes: u64,
    pub ema_gpu_ms: f64,
    pub timeline_value: u64,
    pub seam_safe_multi_display: bool,
    pub simulated_cross_adapter: bool,
    pub attached_display_ids: Vec<String>,
    pub master_sha256: [u8; 32],
}

impl GpuResidencyContext {
    pub fn new(
        cfg: GpuAdapterConfig,
        master: &SharedImmutableMaster,
    ) -> Result<Self, MultiGpuError> {
        if cfg.adapter_id.trim().is_empty() {
            return Err(MultiGpuError::InvalidDisplayRig {
                detail: "adapter_id must be non-empty",
            });
        }
        if cfg.hardware_tier > 6 {
            return Err(MultiGpuError::InvalidDisplayRig {
                detail: "hardware_tier must be within H0..=H6 (0..=6)",
            });
        }
        if cfg.vram_budget_bytes == 0 {
            return Err(MultiGpuError::InvalidDisplayRig {
                detail: "vram_budget_bytes must be > 0",
            });
        }
        if !cfg.ema_gpu_ms.is_finite() || cfg.ema_gpu_ms <= 0.0 {
            return Err(MultiGpuError::InvalidEmaGpuMs {
                adapter_id: cfg.adapter_id,
                ema_gpu_ms: cfg.ema_gpu_ms,
            });
        }
        let digest = master.verify_integrity()?;
        Ok(Self {
            adapter_index: cfg.adapter_index,
            adapter_id: cfg.adapter_id,
            hardware_tier: cfg.hardware_tier,
            vram_budget_bytes: cfg.vram_budget_bytes,
            vram_allocated_bytes: 0,
            ema_gpu_ms: cfg.ema_gpu_ms,
            timeline_value: 0,
            seam_safe_multi_display: cfg.seam_safe_multi_display,
            simulated_cross_adapter: cfg.simulated_cross_adapter,
            attached_display_ids: cfg.attached_display_ids,
            master_sha256: digest,
        })
    }

    pub const fn available_vram_bytes(&self) -> u64 {
        self.vram_budget_bytes.saturating_sub(self.vram_allocated_bytes)
    }

    /// Allocates an adapter-scoped handle against this adapter's isolated VRAM ledger.
    pub fn allocate_handle<T>(
        &mut self,
        resource_label: impl Into<String>,
        byte_size: u64,
        inner: T,
    ) -> Result<AdapterScopedHandle<T>, MultiGpuError> {
        let available = self.available_vram_bytes();
        if byte_size > available {
            return Err(MultiGpuError::VramBudgetExceeded {
                adapter_id: self.adapter_id.clone(),
                requested_bytes: byte_size,
                available_bytes: available,
            });
        }
        self.vram_allocated_bytes = self.vram_allocated_bytes.saturating_add(byte_size);
        Ok(AdapterScopedHandle {
            adapter_id: self.adapter_id.clone(),
            adapter_index: self.adapter_index,
            resource_label: resource_label.into(),
            byte_size,
            inner,
        })
    }

    /// Releases an adapter-scoped handle back to this adapter's VRAM ledger (fail-closed on leak).
    pub fn release_handle<T>(&mut self, handle: AdapterScopedHandle<T>) -> Result<T, MultiGpuError> {
        handle.verify_owner(&self.adapter_id, self.adapter_index)?;
        self.vram_allocated_bytes = self.vram_allocated_bytes.saturating_sub(handle.byte_size);
        Ok(handle.inner)
    }

    /// Verifies handle ownership and borrows the underlying adapter-local resource.
    pub fn verify_handle<'a, T>(
        &self,
        handle: &'a AdapterScopedHandle<T>,
    ) -> Result<&'a T, MultiGpuError> {
        handle.borrow_for(self)
    }

    /// Monotonically advances this adapter's local timeline counter.
    pub fn advance_timeline(&mut self, next_value: u64) -> Result<u64, MultiGpuError> {
        if next_value <= self.timeline_value {
            return Err(MultiGpuError::TimelineNotMonotonic {
                adapter_id: self.adapter_id.clone(),
                current: self.timeline_value,
                attempted: next_value,
            });
        }
        self.timeline_value = next_value;
        Ok(self.timeline_value)
    }

    /// Updates exponentially weighted moving average GPU frame time (`ema_gpu_ms`).
    pub fn update_ema_gpu_ms(&mut self, measured_ms: f64, alpha: f64) -> Result<f64, MultiGpuError> {
        if !measured_ms.is_finite() || measured_ms <= 0.0 || !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err(MultiGpuError::InvalidEmaGpuMs {
                adapter_id: self.adapter_id.clone(),
                ema_gpu_ms: measured_ms,
            });
        }
        self.ema_gpu_ms = alpha * measured_ms + (1.0 - alpha) * self.ema_gpu_ms;
        Ok(self.ema_gpu_ms)
    }
}

/// Monotonic cross-adapter timeline semaphore state machine (`VK_KHR_timeline_semaphore` / D3D12 fence).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrossAdapterFence {
    pub fence_id: String,
    pub signaling_adapter_id: String,
    pub signaling_adapter_index: u32,
    pub current_value: u64,
}

impl CrossAdapterFence {
    pub fn new(
        fence_id: impl Into<String>,
        signaling_adapter_id: impl Into<String>,
        signaling_adapter_index: u32,
    ) -> Self {
        Self {
            fence_id: fence_id.into(),
            signaling_adapter_id: signaling_adapter_id.into(),
            signaling_adapter_index,
            current_value: 0,
        }
    }

    /// Signals a strictly greater monotonic timeline value.
    pub fn signal(&mut self, next_value: u64) -> Result<u64, MultiGpuError> {
        if next_value <= self.current_value {
            return Err(MultiGpuError::TimelineNotMonotonic {
                adapter_id: self.signaling_adapter_id.clone(),
                current: self.current_value,
                attempted: next_value,
            });
        }
        self.current_value = next_value;
        Ok(self.current_value)
    }

    /// Waits for `required_value` to be signaled (fail-closed when unsatisfied).
    pub fn wait(&self, required_value: u64) -> Result<(), MultiGpuError> {
        if self.current_value < required_value {
            return Err(MultiGpuError::TimelineWaitUnsatisfied {
                required: required_value,
                current: self.current_value,
            });
        }
        Ok(())
    }
}

/// Metadata describing an exported cross-adapter HDR/linear surface.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedSurfaceDescriptor {
    pub surface_id: String,
    pub source_adapter_index: u32,
    pub width_px: u32,
    pub height_px: u32,
    pub bytes_per_pixel: u32,
    pub timeline_value: u64,
    pub simulated_cross_adapter: bool,
}

impl SharedSurfaceDescriptor {
    pub fn expected_byte_len(&self) -> Result<usize, MultiGpuError> {
        let px = usize::try_from(self.width_px)
            .ok()
            .and_then(|w| usize::try_from(self.height_px).ok().and_then(|h| w.checked_mul(h)))
            .and_then(|n| usize::try_from(self.bytes_per_pixel).ok().and_then(|b| n.checked_mul(b)));
        px.filter(|&n| n > 0).ok_or(MultiGpuError::InvalidDisplayRig {
            detail: "surface dimensions and bytes_per_pixel must be positive and non-overflowing",
        })
    }
}

/// Trait abstracting native `VK_KHR_external_memory_fd`/DMA-BUF or `DXGI_SHARED_RESOURCE` surface
/// sharing vs deterministic CPU-pinned staging in headless single-adapter CI.
pub trait ExternalSurfaceShare {
    /// Returns `true` when operating in simulated cross-adapter staging mode (never silently hidden).
    fn is_simulated_cross_adapter(&self) -> bool;

    fn export_surface(
        &mut self,
        desc: SharedSurfaceDescriptor,
        surface_bytes: &[u8],
    ) -> Result<String, MultiGpuError>;

    fn import_surface(
        &self,
        surface_id: &str,
        fence: &CrossAdapterFence,
        required_timeline: u64,
    ) -> Result<(SharedSurfaceDescriptor, Vec<u8>), MultiGpuError>;
}

/// Deterministic CPU-pinned staging implementation for headless single-adapter CI.
///
/// Explicitly marks `simulated_cross_adapter = true` on every exported descriptor and telemetry
/// record so CI never falsely claims hardware DMA-BUF / DXGI shared-resource transfers.
#[derive(Clone, Debug, Default)]
pub struct DeterministicStagingShare {
    surfaces: BTreeMap<String, (SharedSurfaceDescriptor, Vec<u8>)>,
}

impl DeterministicStagingShare {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn staged_surface_count(&self) -> usize {
        self.surfaces.len()
    }
}

impl ExternalSurfaceShare for DeterministicStagingShare {
    fn is_simulated_cross_adapter(&self) -> bool {
        true
    }

    fn export_surface(
        &mut self,
        mut desc: SharedSurfaceDescriptor,
        surface_bytes: &[u8],
    ) -> Result<String, MultiGpuError> {
        if desc.surface_id.trim().is_empty() {
            return Err(MultiGpuError::InvalidDisplayRig {
                detail: "surface_id must be non-empty",
            });
        }
        let expected = desc.expected_byte_len()?;
        if surface_bytes.len() != expected {
            return Err(MultiGpuError::ExternalSurfaceSizeMismatch {
                expected_bytes: expected,
                actual_bytes: surface_bytes.len(),
            });
        }
        desc.simulated_cross_adapter = true;
        let id = desc.surface_id.clone();
        self.surfaces.insert(id.clone(), (desc, surface_bytes.to_vec()));
        Ok(id)
    }

    fn import_surface(
        &self,
        surface_id: &str,
        fence: &CrossAdapterFence,
        required_timeline: u64,
    ) -> Result<(SharedSurfaceDescriptor, Vec<u8>), MultiGpuError> {
        fence.wait(required_timeline)?;
        let (desc, bytes) = self.surfaces.get(surface_id).ok_or_else(|| {
            MultiGpuError::ExternalSurfaceMissing { surface_id: surface_id.to_string() }
        })?;
        if fence.signaling_adapter_index != desc.source_adapter_index {
            return Err(MultiGpuError::CrossAdapterHandleLeak {
                handle_adapter_id: format!("adapter-{}", desc.source_adapter_index),
                handle_adapter_index: desc.source_adapter_index,
                target_adapter_id: fence.signaling_adapter_id.clone(),
                target_adapter_index: fence.signaling_adapter_index,
            });
        }
        Ok((desc.clone(), bytes.clone()))
    }
}

pub(crate) fn encode_hex_32(digest: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for &b in digest {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}
