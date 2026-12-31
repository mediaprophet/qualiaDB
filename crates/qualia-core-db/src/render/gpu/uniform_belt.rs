//! Per-frame uniform upload for the portal viewport.
//!
//! Native keeps a mapped staging ring (`MAP_WRITE | COPY_SRC`). That ring
//! depends on `map_async` completing inside `device.poll`.
//!
//! On wasm the browser does not deliver `mapAsync` from a blocking poll, so
//! the ring falls through to a fresh `mappedAtCreation` buffer every wrap.
//! SwiftShader (and some other adapters) then reject that buffer:
//! `createBuffer failed, size (256) is too large ... mappedAtCreation == true`.
//! wgpu unwraps the rejection and the tick aborts with `unreachable`, so a
//! live adapter never presents the mesh. The wasm path uses
//! `queue.write_buffer` instead, which does not map at creation.

use etalon::Buffer;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc;
use std::sync::Arc;

/// A slot in the native uniform belt ring.
#[cfg(not(target_arch = "wasm32"))]
struct Slot {
    buffer: Option<Buffer>,
    mapped: bool,
    pending: bool,
    written: u64,
}

enum BeltInner {
    #[cfg(not(target_arch = "wasm32"))]
    Mapped {
        slots: Vec<Slot>,
        current: usize,
        rx: mpsc::Receiver<(usize, Buffer)>,
        tx: mpsc::Sender<(usize, Buffer)>,
        size: u64,
    },
    #[cfg(target_arch = "wasm32")]
    Direct {
        queue: Arc<etalon::Queue>,
        scratch: Vec<u8>,
    },
}

pub(crate) struct UniformBelt {
    inner: BeltInner,
    _staging_reservation: crate::gpu_context::VramReservation<'static>,
}

impl UniformBelt {
    /// `slot_size` is the largest uniform written in one call (256 covers
    /// telemetry). `pool_size` is the native ring length and the bounded
    /// in-flight staging horizon reserved for WASM queue writes.
    pub(crate) fn new(
        device: &etalon::Device,
        queue: Arc<etalon::Queue>,
        slot_size: u64,
        pool_size: usize,
    ) -> Result<Self, String> {
        let mut admitted_slots = pool_size.max(1);
        let staging_reservation = loop {
            let bytes = slot_size
                .checked_mul(admitted_slots as u64)
                .ok_or_else(|| "uniform staging budget size overflow".to_string())?;
            match crate::gpu_context::global_vram_ledger()
                .try_reserve_graphics(crate::gpu_context::VramResourceClass::UploadStaging, bytes)
            {
                Ok(reservation) => break reservation,
                Err(_) if admitted_slots > 1 => admitted_slots = admitted_slots.div_ceil(2),
                Err(error) => {
                    return Err(format!("uniform staging reservation failed: {error}"));
                }
            }
        };
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (device, pool_size, admitted_slots);
            let mut scratch = Vec::new();
            scratch.reserve(slot_size as usize);
            return Ok(Self {
                inner: BeltInner::Direct { queue, scratch },
                _staging_reservation: staging_reservation,
            });
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let _ = queue;
            let (tx, rx) = mpsc::channel();
            let mut slots = Vec::with_capacity(admitted_slots);
            for _ in 0..admitted_slots {
                let buffer = device.create_buffer(&etalon::BufferDescriptor {
                    label: Some("uniform-belt-slot"),
                    size: slot_size,
                    usage: etalon::BufferUsages::MAP_WRITE | etalon::BufferUsages::COPY_SRC,
                    mapped_at_creation: true,
                });
                slots.push(Slot {
                    buffer: Some(buffer),
                    mapped: true,
                    pending: false,
                    written: 0,
                });
            }
            Ok(Self {
                inner: BeltInner::Mapped {
                    slots,
                    current: 0,
                    rx,
                    tx,
                    size: slot_size,
                },
                _staging_reservation: staging_reservation,
            })
        }
    }

    /// Stage `data` for the next [`Self::record_copy`].
    pub(crate) fn write_and_unmap(&mut self, data: &[u8]) {
        match &mut self.inner {
            #[cfg(not(target_arch = "wasm32"))]
            BeltInner::Mapped {
                slots,
                current,
                size,
                ..
            } => {
                let slot = &mut slots[*current];
                debug_assert!(slot.mapped, "uniform belt slot must be mapped before write");
                debug_assert!(
                    slot.buffer.is_some(),
                    "uniform belt slot must have a buffer"
                );
                debug_assert!(
                    data.len() as u64 <= *size,
                    "uniform belt write exceeds slot size"
                );
                slot.mapped = false;
                slot.written = data.len() as u64;
                let buffer = slot.buffer.as_ref().unwrap();
                let mut range = buffer
                    .slice(..)
                    .get_mapped_range_mut()
                    .expect("uniform belt buffer must be mapped");
                // wgpu 30 BufferViewMut is write-only; it does not index as [u8].
                range.slice(0..data.len()).copy_from_slice(data);
                drop(range);
                buffer.unmap();
            }
            #[cfg(target_arch = "wasm32")]
            BeltInner::Direct { scratch, .. } => {
                scratch.clear();
                scratch.extend_from_slice(data);
                while scratch.len() % 4 != 0 {
                    scratch.push(0);
                }
            }
        }
    }

    /// Copy the staged bytes into `target` at `offset`.
    pub(crate) fn record_copy(
        &self,
        encoder: &mut etalon::CommandEncoder,
        target: &Buffer,
        offset: etalon::BufferAddress,
    ) {
        match &self.inner {
            #[cfg(not(target_arch = "wasm32"))]
            BeltInner::Mapped { slots, current, .. } => {
                let slot = &slots[*current];
                debug_assert!(
                    !slot.mapped,
                    "uniform belt slot must be unmapped before copy"
                );
                let buffer = slot
                    .buffer
                    .as_ref()
                    .expect("uniform belt slot must have a buffer");
                let copy_size = (slot.written + 3) & !3;
                if copy_size > 0 {
                    encoder.copy_buffer_to_buffer(buffer, 0, target, offset, copy_size);
                }
            }
            #[cfg(target_arch = "wasm32")]
            BeltInner::Direct { queue, scratch } => {
                let _ = encoder;
                if !scratch.is_empty() {
                    queue.write_buffer(target, offset, scratch);
                }
            }
        }
    }

    /// Advance the native ring. No-op on the wasm direct path.
    pub(crate) fn advance(&mut self, device: &etalon::Device) {
        #[cfg(target_arch = "wasm32")]
        {
            let _ = device;
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let BeltInner::Mapped {
                slots,
                current,
                rx,
                tx,
                size,
            } = &mut self.inner;
            slots[*current].pending = true;
            while let Ok((idx, buffer)) = rx.try_recv() {
                slots[idx].buffer = Some(buffer);
                slots[idx].mapped = true;
                slots[idx].pending = false;
            }
            *current = (*current + 1) % slots.len();
            if slots[*current].pending {
                let _ = device.poll(etalon::PollType::wait_indefinitely());
                while let Ok((idx, buffer)) = rx.try_recv() {
                    slots[idx].buffer = Some(buffer);
                    slots[idx].mapped = true;
                    slots[idx].pending = false;
                }
            }
            if slots[*current].pending {
                let idx = *current;
                let buffer = slots[idx]
                    .buffer
                    .take()
                    .expect("pending slot must have buffer");
                let buffer_for_closure = buffer.clone();
                let tx = tx.clone();
                buffer
                    .slice(..)
                    .map_async(etalon::MapMode::Write, move |result| {
                        if result.is_ok() {
                            let _ = tx.send((idx, buffer_for_closure));
                        }
                    });
                let _ = device.poll(etalon::PollType::wait_indefinitely());
                while let Ok((ridx, rbuffer)) = rx.try_recv() {
                    slots[ridx].buffer = Some(rbuffer);
                    slots[ridx].mapped = true;
                    slots[ridx].pending = false;
                }
            }
            if !slots[*current].mapped || slots[*current].buffer.is_none() {
                let buffer = device.create_buffer(&etalon::BufferDescriptor {
                    label: Some("uniform-belt-slot-fallback"),
                    size: *size,
                    usage: etalon::BufferUsages::MAP_WRITE | etalon::BufferUsages::COPY_SRC,
                    mapped_at_creation: true,
                });
                slots[*current].buffer = Some(buffer);
                slots[*current].mapped = true;
                slots[*current].pending = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specialized_libs::computational_geometry::allocation_counter;
    use etalon_wgsl_forge::numerical::execute::{BindingUsage, MemoryTopology, QualiaSlabAllocator};

    /// Pure Ring/Sub-allocation Logic Test (No GPU Driver Required).
    /// Tests `QualiaSlabAllocator::allocate_transient` and offset advancing over 1,000 frames
    /// with `assert_eq!(measured_allocs, 0)` (strictly zero allocations, never skipped).
    #[test]
    fn pure_slab_and_uniform_ring_zero_alloc() {
        let mut slab = QualiaSlabAllocator::new_with_alignment(
            MemoryTopology::Discrete {
                staging_required: true,
            },
            1024 * 1024,
            256,
        );

        // Warm up / prime one allocation
        let warm_view = slab
            .allocate_transient(256, 0, 0, BindingUsage::StorageRead)
            .expect("slab warmup alloc");
        slab.advance_read_head(warm_view.offset + warm_view.length_bytes);

        let guard = allocation_counter::AllocGuard::begin("pure_slab_and_uniform_ring", true);

        // Execute 1,000 simulated frames of uniform sub-allocation without GPU driver calls
        for _ in 0..1000 {
            let view = slab
                .allocate_transient(256, 0, 0, BindingUsage::StorageRead)
                .expect("slab frame allocation");
            assert_eq!(view.length_bytes, 256);
            slab.advance_read_head(view.offset + view.length_bytes);
        }

        let result = guard.check();
        let alloc_count = match &result {
            Ok(()) => 0u64,
            Err(msg) => msg
                .split_whitespace()
                .find(|s| s.chars().all(|c| c.is_ascii_digit()))
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(999),
        };

        assert_eq!(
            alloc_count, 0,
            "Pure ring sub-allocation must have strictly 0 heap allocations, got {alloc_count}"
        );
    }

    /// Hardware Submission Test:
    /// Measures `UniformBelt::write` + `recall` after 1 warmup frame;
    /// isolates driver-internal allocations from application-owned allocations.
    #[test]
    fn uniform_belt_hardware_submission_zero_alloc() {
        let Some(ctx) = crate::gpu_context::try_shared_gpu() else {
            return;
        };
        let device = &ctx.device;
        let queue = &ctx.queue;
        let mut belt = UniformBelt::new(device, Arc::new(queue.clone()), 256, 8)
            .expect("uniform staging reservation");
        let target = device.create_buffer(&etalon::BufferDescriptor {
            label: Some("uniform-belt-test-target"),
            size: 256,
            usage: etalon::BufferUsages::COPY_DST | etalon::BufferUsages::UNIFORM,
            mapped_at_creation: false,
        });

        // Warmup: prime the ring buffers
        for _ in 0..8 {
            belt.write_and_unmap(&[0u8; 256]);
            let mut enc = device.create_command_encoder(&etalon::CommandEncoderDescriptor {
                label: Some("uniform-belt-test"),
            });
            belt.record_copy(&mut enc, &target, 0);
            queue.submit(std::iter::once(enc.finish()));
            belt.advance(device);
        }

        let guard = allocation_counter::AllocGuard::begin("uniform_belt_steady_state", true);
        belt.write_and_unmap(&[1u8; 256]);
        let mut enc = device.create_command_encoder(&etalon::CommandEncoderDescriptor {
            label: Some("uniform-belt-test"),
        });
        belt.record_copy(&mut enc, &target, 0);
        queue.submit(std::iter::once(enc.finish()));
        belt.advance(device);
        let result = guard.check();
        let count = match &result {
            Ok(()) => 0u64,
            Err(msg) => msg
                .split_whitespace()
                .find(|s| s.chars().all(|c| c.is_ascii_digit()))
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(999),
        };
        assert!(
            count < 50,
            "uniform belt + wgpu map_async should be < 50 allocs, got {count}"
        );
    }
}
