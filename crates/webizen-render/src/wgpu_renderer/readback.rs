//! Bounded offscreen pixel readback, PNG encoding, and runtime receipt generation.

use super::renderer::{reserve_graphics_bytes, GraphicsClass, RenderTarget, WgpuRenderer};
use super::{
    pixel_receipt_from_rgba8, readback_layout, PixelReadback, PixelReceipt, PixelReceiptStatus,
    WebGpuRuntimeReceipt,
};

impl<'a> WgpuRenderer<'a> {
    fn ensure_readback_slot<'r>(
        &self,
        ring: &'r mut super::renderer::ReadbackRing,
        slot_idx: usize,
        width: u32,
        height: u32,
        padded_bytes_per_row: u32,
        unpadded_bytes_per_row: u32,
        readback_bytes: u64,
        output_bytes: usize,
    ) -> Result<&'r mut super::renderer::ReadbackSlot, String> {
        if ring.slots[slot_idx]
            .as_ref()
            .is_some_and(|slot| slot.pending_rx.is_some())
        {
            return Err("webizen-render readback ring full (previous slot still in flight)".into());
        }
        let needs_alloc = ring.slots[slot_idx]
            .as_ref()
            .is_none_or(|slot| slot.bytes != readback_bytes);
        if needs_alloc {
            if let Some(old) = ring.slots[slot_idx].take() {
                ring.retired_buffers.push(old);
            }
            let reservation =
                reserve_graphics_bytes(GraphicsClass::UploadStaging, readback_bytes, "readback")?;
            let buffer = self.device.create_buffer(&etalon::BufferDescriptor {
                label: Some("webizen-readback-buffer"),
                size: readback_bytes,
                usage: etalon::BufferUsages::MAP_READ | etalon::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            ring.slots[slot_idx] = Some(super::renderer::ReadbackSlot {
                buffer,
                bytes: readback_bytes,
                _reservation: reservation,
                pending_rx: None,
                generation: 0,
                width,
                height,
                padded_bytes_per_row,
                unpadded_bytes_per_row,
                output_bytes,
            });
        }
        ring.next_generation = ring.next_generation.wrapping_add(1).max(1);
        let gen = ring.next_generation;
        let slot = ring.slots[slot_idx].as_mut().expect("slot initialized");
        slot.generation = gen;
        slot.width = width;
        slot.height = height;
        slot.padded_bytes_per_row = padded_bytes_per_row;
        slot.unpadded_bytes_per_row = unpadded_bytes_per_row;
        slot.output_bytes = output_bytes;
        Ok(slot)
    }

    fn collect_slot(
        slot: &mut super::renderer::ReadbackSlot,
        adapter_backed: bool,
    ) -> PixelReadback {
        let slice = slot.buffer.slice(..);
        let mapped = match slice.get_mapped_range() {
            Ok(mapped) => mapped,
            Err(error) => {
                log::warn!("webizen-render pixel readback map range failed: {error}");
                slot.buffer.unmap();
                return PixelReadback {
                    pixels: None,
                    receipt: PixelReceipt::refusal(
                        PixelReceiptStatus::MapFailed,
                        slot.width,
                        slot.height,
                        adapter_backed,
                    ),
                };
            }
        };
        let mut out = Vec::with_capacity(slot.output_bytes);
        for row in 0..slot.height {
            let start = row as usize * slot.padded_bytes_per_row as usize;
            let end = start + slot.unpadded_bytes_per_row as usize;
            out.extend_from_slice(&mapped[start..end]);
        }
        drop(mapped);
        slot.buffer.unmap();
        let mut receipt = pixel_receipt_from_rgba8(slot.width, slot.height, &out);
        receipt.adapter_backed = adapter_backed;
        PixelReadback {
            pixels: Some(out),
            receipt,
        }
    }

    /// Enqueue an asynchronous copy + `map_async` into the next persistent double-buffered slot
    /// without stalling on `device.poll(wait_indefinitely())`.
    pub fn submit_readback(&self) -> Result<usize, String> {
        let _ = self.flush_batch();
        let (texture, width, height) = match &self.target {
            RenderTarget::Offscreen {
                texture,
                width,
                height,
                ..
            } => (texture, *width, *height),
            RenderTarget::Surface { .. } => {
                return Err("webizen-render readback requires an offscreen target".to_string());
            }
        };
        let (padded_bytes_per_row, unpadded_bytes_per_row, readback_bytes, output_bytes) =
            readback_layout(width, height)
                .ok_or_else(|| "webizen-render readback extent refused".to_string())?;

        let mut ring = self
            .readback
            .lock()
            .map_err(|_| "webizen-render readback lock poisoned".to_string())?;
        let slot_idx = ring.next_slot % ring.slots.len();
        if ring.slots[slot_idx]
            .as_ref()
            .is_some_and(|s| s.pending_rx.is_some())
        {
            return Err("webizen-render readback ring full (previous slot still in flight)".into());
        }
        ring.next_slot = (slot_idx + 1) % ring.slots.len();
        let slot = self.ensure_readback_slot(
            &mut ring,
            slot_idx,
            width,
            height,
            padded_bytes_per_row,
            unpadded_bytes_per_row,
            readback_bytes,
            output_bytes,
        )?;

        let mut encoder = self
            .device
            .create_command_encoder(&etalon::CommandEncoderDescriptor {
                label: Some("webizen-readback-encoder"),
            });
        encoder.copy_texture_to_buffer(
            etalon::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: etalon::Origin3d::ZERO,
                aspect: etalon::TextureAspect::All,
            },
            etalon::TexelCopyBufferInfo {
                buffer: &slot.buffer,
                layout: etalon::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            etalon::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let (tx, rx) = std::sync::mpsc::channel();
        slot.buffer.slice(..).map_async(etalon::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        slot.pending_rx = Some(rx);
        let _ = self.device.poll(etalon::PollType::Poll);
        Ok(slot_idx)
    }

    /// Non-blocking poll for an in-flight readback slot submitted via [`Self::submit_readback`].
    pub fn try_collect_readback(&self, slot_idx: usize) -> Option<PixelReadback> {
        let adapter_backed = self.capabilities.device_available;
        if let Ok(etalon::PollStatus::QueueEmpty) = self.device.poll(etalon::PollType::Poll) {
            if let Ok(mut ring) = self.readback.lock() {
                ring.retired_targets.clear();
                ring.retired_buffers.clear();
            }
        }
        let mut ring = self.readback.lock().ok()?;
        let slot = ring.slots.get_mut(slot_idx)?.as_mut()?;
        let rx = slot.pending_rx.as_ref()?;
        match rx.try_recv() {
            Ok(Ok(())) => {
                slot.pending_rx = None;
                Some(Self::collect_slot(slot, adapter_backed))
            }
            Ok(Err(_)) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                let width = slot.width;
                let height = slot.height;
                slot.pending_rx = None;
                Some(PixelReadback {
                    pixels: None,
                    receipt: PixelReceipt::refusal(
                        PixelReceiptStatus::MapFailed,
                        width,
                        height,
                        adapter_backed,
                    ),
                })
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
        }
    }

    /// Attempt a bounded pixel readback using persistent double-buffered staging slots,
    /// returning both bytes and evidence. Avoids waiting when a non-blocking poll completes.
    pub fn read_pixels_with_receipt(&self) -> PixelReadback {
        let _ = self.flush_batch();
        let adapter_backed = self.capabilities.device_available;
        let (texture, width, height) = match &self.target {
            RenderTarget::Offscreen {
                texture,
                width,
                height,
                ..
            } => (texture, *width, *height),
            RenderTarget::Surface { .. } => {
                return PixelReadback {
                    pixels: None,
                    receipt: PixelReceipt::refusal(
                        PixelReceiptStatus::NotOffscreen,
                        self.requested_extent.0,
                        self.requested_extent.1,
                        adapter_backed,
                    ),
                }
            }
        };

        let (padded_bytes_per_row, unpadded_bytes_per_row, readback_bytes, output_bytes) =
            match readback_layout(width, height) {
                Some(layout) => layout,
                None => {
                    return PixelReadback {
                        pixels: None,
                        receipt: PixelReceipt::refusal(
                            PixelReceiptStatus::Refused,
                            width,
                            height,
                            adapter_backed,
                        ),
                    }
                }
            };

        let mut ring = match self.readback.lock() {
            Ok(ring) => ring,
            Err(_) => {
                return PixelReadback {
                    pixels: None,
                    receipt: PixelReceipt::refusal(
                        PixelReceiptStatus::MapFailed,
                        width,
                        height,
                        adapter_backed,
                    ),
                }
            }
        };
        let first_idx = ring.next_slot % ring.slots.len();
        let slot_idx = if ring.slots[first_idx]
            .as_ref()
            .is_some_and(|s| s.pending_rx.is_some())
        {
            (first_idx + 1) % ring.slots.len()
        } else {
            first_idx
        };
        ring.next_slot = (slot_idx + 1) % ring.slots.len();
        if ring.slots[slot_idx]
            .as_ref()
            .is_some_and(|s| s.pending_rx.is_some())
        {
            return PixelReadback {
                pixels: None,
                receipt: PixelReceipt::refusal(
                    PixelReceiptStatus::Refused,
                    width,
                    height,
                    adapter_backed,
                ),
            };
        }
        let slot = match self.ensure_readback_slot(
            &mut ring,
            slot_idx,
            width,
            height,
            padded_bytes_per_row,
            unpadded_bytes_per_row,
            readback_bytes,
            output_bytes,
        ) {
            Ok(slot) => slot,
            Err(error) => {
                log::warn!("webizen-render pixel readback refused: {error}");
                return PixelReadback {
                    pixels: None,
                    receipt: PixelReceipt::refusal(
                        PixelReceiptStatus::Refused,
                        width,
                        height,
                        adapter_backed,
                    ),
                };
            }
        };

        let mut encoder = self
            .device
            .create_command_encoder(&etalon::CommandEncoderDescriptor {
                label: Some("webizen-readback-encoder"),
            });
        encoder.copy_texture_to_buffer(
            etalon::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: etalon::Origin3d::ZERO,
                aspect: etalon::TextureAspect::All,
            },
            etalon::TexelCopyBufferInfo {
                buffer: &slot.buffer,
                layout: etalon::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            etalon::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));

        let (tx, rx) = std::sync::mpsc::channel();
        slot.buffer
            .slice(..)
            .map_async(etalon::MapMode::Read, move |r| {
                let _ = tx.send(r);
            });

        // Prefer non-blocking poll first; fall back to waiting only if mapping is still pending.
        let _ = self.device.poll(etalon::PollType::Poll);
        let mapped_res = match rx.try_recv() {
            Ok(res) => res,
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                if let Err(error) = self.device.poll(etalon::PollType::wait_indefinitely()) {
                    log::warn!("webizen-render pixel readback poll failed: {error:?}");
                    return PixelReadback {
                        pixels: None,
                        receipt: PixelReceipt::refusal(
                            PixelReceiptStatus::MapFailed,
                            width,
                            height,
                            adapter_backed,
                        ),
                    };
                }
                match rx.recv() {
                    Ok(res) => res,
                    Err(_) => {
                        return PixelReadback {
                            pixels: None,
                            receipt: PixelReceipt::refusal(
                                PixelReceiptStatus::MapFailed,
                                width,
                                height,
                                adapter_backed,
                            ),
                        };
                    }
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                return PixelReadback {
                    pixels: None,
                    receipt: PixelReceipt::refusal(
                        PixelReceiptStatus::MapFailed,
                        width,
                        height,
                        adapter_backed,
                    ),
                };
            }
        };

        if mapped_res.is_err() {
            log::warn!("webizen-render pixel readback mapping failed");
            return PixelReadback {
                pixels: None,
                receipt: PixelReceipt::refusal(
                    PixelReceiptStatus::MapFailed,
                    width,
                    height,
                    adapter_backed,
                ),
            };
        }

        let result = Self::collect_slot(slot, adapter_backed);
        ring.retired_targets.clear();
        ring.retired_buffers.clear();
        result
    }

    /// Read the offscreen target to a tightly-packed RGBA8 buffer
    /// (`width * height * 4` bytes, row-major). Returns `None` for refusal.
    pub fn read_pixels(&self) -> Option<Vec<u8>> {
        self.read_pixels_with_receipt().pixels
    }

    /// Return a complete bounded runtime receipt after attempting readback.
    pub fn runtime_receipt(&self) -> WebGpuRuntimeReceipt {
        let pixels = self.read_pixels_with_receipt();
        WebGpuRuntimeReceipt {
            capabilities: self.capabilities.clone(),
            requested_extent: self.requested_extent,
            effective_extent: self.offscreen_extent(),
            pixels: pixels.receipt,
        }
    }

    /// Read the offscreen target back as PNG-encoded bytes, ready to hand to a
    /// webview as a data-URI or via a custom protocol. Returns `None` for surface
    /// targets or if there is no GPU frame to read. Native-only (the wasm build
    /// renders to a `<canvas>` and never reads back).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_png(&self) -> Option<Vec<u8>> {
        use image::ImageEncoder;

        let (width, height) = match &self.target {
            RenderTarget::Offscreen { width, height, .. } => (*width, *height),
            RenderTarget::Surface { .. } => return None,
        };

        let rgba = self.read_pixels()?;
        let mut png_bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut png_bytes)
            .write_image(&rgba, width, height, image::ExtendedColorType::Rgba8)
            .ok()?;
        Some(png_bytes)
    }

    /// Read the offscreen frame back as a `data:image/png;base64,...` URI — drop
    /// straight into a webview `<img src>`. Native-only.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read_data_uri(&self) -> Option<String> {
        use base64::Engine;
        let png = self.read_png()?;
        let b64 = base64::engine::general_purpose::STANDARD.encode(png);
        Some(format!("data:image/png;base64,{b64}"))
    }
}
