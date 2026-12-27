//! Frame-boundary detection for browser device loss.
//!
//! The WebGPU callback only sets an atomic flag. This module observes it on the
//! portal's normal frame thread, drops all invalid device resources, and asks
//! the browser host to replace the context-bound canvas and create a new device.

use super::{BodyRendererBackend, QualiaPortal};

impl QualiaPortal {
    /// Drop invalid WebGPU resources and request host-side surface recreation.
    /// Returns true only on the first frame that observes this device loss.
    pub(crate) fn note_device_loss(&mut self) -> bool {
        let webgpu_lost = self
            .gpu
            .as_ref()
            .map(crate::render::gpu::PortalGpu::is_device_lost)
            .unwrap_or(false);
        let webgl_lost = self
            .anatomy_webgl2
            .as_ref()
            .map(crate::render::anatomy::webgl2::AnatomyWebGl2::is_context_lost)
            .unwrap_or(false);
        if !webgpu_lost && !webgl_lost {
            return false;
        }

        self.drop_invalid_graphics_for_recovery();
        true
    }

    pub(crate) fn drop_invalid_graphics_for_recovery(&mut self) {
        self.gpu = None;
        self.last_emf.invalidate(true);
        self.anatomy_webgl2 = None;
        self.gpu_init_failed = true;
        self.graphics_recovery_requested = true;
        self.graphics_recovery_pending = false;
        self.pending_gpu_pick = false;
        self.present_misses = 0;
        self.tier = 0;
        if matches!(
            self.body_renderer,
            BodyRendererBackend::WebGpu | BodyRendererBackend::WebGl2
        ) {
            self.body_renderer = BodyRendererBackend::CpuCanvas;
        }
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
impl QualiaPortal {
    /// Notify the portal that the browser fired `webglcontextlost` (or an external
    /// surface teardown) on the active canvas so `PortalGpu` is dropped and rebuilt.
    pub fn notify_graphics_context_lost(&mut self) -> bool {
        if self.gpu.is_none()
            && self.anatomy_webgl2.is_none()
            && self.graphics_recovery_requested
        {
            return false;
        }
        self.drop_invalid_graphics_for_recovery();
        true
    }
}
