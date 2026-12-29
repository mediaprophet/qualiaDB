// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Qualia budget/calibration adapter for the canonical temporal renderer.

pub use etalon_render::temporal::{
    TemporalProducerAvailability, TemporalProducerViews, TemporalResolveInputs,
    TemporalSubmissionState,
};

/// Maximum number of localized disocclusion rectangles retained before coalescing.
pub const MAX_PENDING_INVALIDATION_RECTS: usize = 16;

/// Explicit reason why temporal accumulation history was invalidated (ready for `RenderPatchBatch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HistoryInvalidationReason {
    CameraCut,
    LookSheetSwap,
    ScatterUpdate,
    EmissiveToggle,
    Resize,
    Explicit,
}

/// Pixel-space axis-aligned rectangle queued for localized history invalidation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvalidationRect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl InvalidationRect {
    pub const fn new(x: u32, y: u32, width: u32, height: u32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn clamp_to_viewport(self, vp_w: u32, vp_h: u32) -> Option<Self> {
        if self.width == 0 || self.height == 0 || self.x >= vp_w || self.y >= vp_h {
            return None;
        }
        let max_w = vp_w - self.x;
        let max_h = vp_h - self.y;
        Some(Self {
            x: self.x,
            y: self.y,
            width: self.width.min(max_w),
            height: self.height.min(max_h),
        })
    }

    pub fn union(self, other: Self) -> Self {
        let x0 = self.x.min(other.x);
        let y0 = self.y.min(other.y);
        let x1 = self
            .x
            .saturating_add(self.width)
            .max(other.x.saturating_add(other.width));
        let y1 = self
            .y
            .saturating_add(self.height)
            .max(other.y.saturating_add(other.height));
        Self {
            x: x0,
            y: y0,
            width: x1.saturating_sub(x0),
            height: y1.saturating_sub(y0),
        }
    }

    pub const fn contains_pixel(self, px: u32, py: u32) -> bool {
        px >= self.x
            && py >= self.y
            && px < self.x.saturating_add(self.width)
            && py < self.y.saturating_add(self.height)
    }
}

/// Tracks full history resets and localized disocclusion regions across frames.
#[derive(Clone, Debug, Default)]
pub struct HistoryInvalidationState {
    pending_full_reset: bool,
    last_reason: Option<HistoryInvalidationReason>,
    pending_rects: Vec<InvalidationRect>,
}

impl HistoryInvalidationState {
    pub const fn new() -> Self {
        Self {
            pending_full_reset: false,
            last_reason: None,
            pending_rects: Vec::new(),
        }
    }

    pub fn request_full_reset(&mut self, reason: HistoryInvalidationReason) {
        self.pending_full_reset = true;
        self.last_reason = Some(reason);
        self.pending_rects.clear();
    }

    pub fn request_region_invalidation(
        &mut self,
        rect: InvalidationRect,
        viewport: (u32, u32),
        reason: HistoryInvalidationReason,
    ) {
        let Some(clamped) = rect.clamp_to_viewport(viewport.0, viewport.1) else {
            return;
        };
        self.last_reason = Some(reason);
        if self.pending_full_reset {
            return;
        }
        if clamped.x == 0
            && clamped.y == 0
            && clamped.width >= viewport.0
            && clamped.height >= viewport.1
        {
            self.request_full_reset(reason);
            return;
        }
        if self.pending_rects.len() < MAX_PENDING_INVALIDATION_RECTS {
            self.pending_rects.push(clamped);
        } else {
            // Coalesce into a single union bounding box to stay strictly bounded.
            let mut merged = clamped;
            for existing in self.pending_rects.drain(..) {
                merged = merged.union(existing);
            }
            self.pending_rects.push(merged);
        }
    }

    pub const fn requires_full_reset(&self) -> bool {
        self.pending_full_reset
    }

    pub const fn last_reason(&self) -> Option<HistoryInvalidationReason> {
        self.last_reason
    }

    pub fn pending_rects(&self) -> &[InvalidationRect] {
        &self.pending_rects
    }

    pub fn pixel_invalidated(&self, px: u32, py: u32) -> bool {
        self.pending_full_reset
            || self.pending_rects.iter().any(|r| r.contains_pixel(px, py))
    }

    pub fn clear_pending(&mut self) {
        self.pending_full_reset = false;
        self.pending_rects.clear();
    }
}

pub struct TemporalResolveGpu {
    inner: etalon_render::temporal::TemporalResolveGpu<crate::gpu_context::VramReservation<'static>>,
    invalidation: HistoryInvalidationState,
}

impl TemporalResolveGpu {
    pub fn history_valid(&self) -> bool {
        self.inner.history_valid() && !self.invalidation.requires_full_reset()
    }

    pub fn reset_history(&mut self, reason: HistoryInvalidationReason) {
        self.invalidation.request_full_reset(reason);
        self.inner.invalidate_history();
    }

    pub fn invalidate_region(
        &mut self,
        rect: InvalidationRect,
        reason: HistoryInvalidationReason,
    ) {
        let extent = self.inner.extent();
        self.invalidation
            .request_region_invalidation(rect, extent, reason);
    }

    pub fn last_invalidation_reason(&self) -> Option<HistoryInvalidationReason> {
        self.invalidation.last_reason()
    }

    pub fn pending_invalidation_rects(&self) -> &[InvalidationRect] {
        self.invalidation.pending_rects()
    }

    pub fn clear_pending_invalidation(&mut self) {
        self.invalidation.clear_pending();
    }

    pub fn try_new(
        device: &etalon::Device,
        width: u32,
        height: u32,
        scene_format: etalon::TextureFormat,
        output_format: etalon::TextureFormat,
    ) -> Option<Self> {
        if device.limits().max_compute_workgroups_per_dimension == 0 {
            return None;
        }
        etalon_render::temporal::TemporalResolveGpu::try_new(
            device,
            width,
            height,
            scene_format,
            output_format,
            |bytes| {
                crate::gpu_context::global_vram_ledger()
                    .try_reserve_graphics(crate::gpu_context::VramResourceClass::FrameTarget, bytes)
                    .ok()
            },
            crate::render::output::exposure_scale_from_ev,
        )
        .map(|inner| Self {
            inner,
            invalidation: HistoryInvalidationState::new(),
        })
    }

    pub fn record_scheduled_output(
        &mut self,
        device: &etalon::Device,
        queue: &etalon::Queue,
        encoder: &mut etalon::CommandEncoder,
        inputs: TemporalResolveInputs<'_, '_>,
        target: &etalon::TextureView,
        schedule: crate::render::frame_graph::TemporalOutputSchedule,
        exposure_ev: f32,
        white_balance_gains: [f32; 3],
        surface_is_srgb: bool,
    ) -> bool {
        let effective_schedule = if self.invalidation.requires_full_reset() && schedule.enabled {
            schedule.with_reset_history()
        } else {
            schedule
        };
        let recorded = self.inner.record_scheduled_output(
            device,
            queue,
            encoder,
            inputs,
            target,
            adapt_schedule(effective_schedule),
            exposure_ev,
            white_balance_gains,
            surface_is_srgb,
        );
        if recorded {
            self.invalidation.clear_pending();
        }
        recorded
    }

    pub(super) fn scheduled_output_is_admissible(
        &self,
        extent: (u32, u32),
        schedule: crate::render::frame_graph::TemporalOutputSchedule,
        exposure_ev: f32,
        white_balance_gains: [f32; 3],
    ) -> bool {
        let effective_schedule = if self.invalidation.requires_full_reset() && schedule.enabled {
            schedule.with_reset_history()
        } else {
            schedule
        };
        self.inner.scheduled_output_is_admissible(
            extent,
            adapt_schedule(effective_schedule),
            exposure_ev,
            white_balance_gains,
        )
    }
}

impl std::ops::Deref for TemporalResolveGpu {
    type Target =
        etalon_render::temporal::TemporalResolveGpu<crate::gpu_context::VramReservation<'static>>;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl std::ops::DerefMut for TemporalResolveGpu {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

fn adapt_schedule(
    schedule: crate::render::frame_graph::TemporalOutputSchedule,
) -> etalon_render::temporal::TemporalOutputSchedule {
    etalon_render::temporal::TemporalOutputSchedule {
        enabled: schedule.enabled,
        reset_history: schedule.reset_history,
        reads_history: schedule.reads_history,
        publish_history: schedule.publish_history,
        final_output: schedule.final_output,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_budget_is_bounded_and_format_aware() {
        let rgba8 =
            etalon_render::temporal::target_bytes(64, 32, etalon::TextureFormat::Rgba8Unorm)
                .unwrap();
        let rgba16 =
            etalon_render::temporal::target_bytes(64, 32, etalon::TextureFormat::Rgba16Float)
                .unwrap();
        assert_eq!(rgba16 - rgba8, 64 * 32 * 8);
        assert!(rgba16 < 64 * 32 * 40);
    }

    #[test]
    fn invalidation_reason_full_reset_and_localized_rects() {
        let mut state = HistoryInvalidationState::new();
        assert!(!state.requires_full_reset());
        assert_eq!(state.last_reason(), None);

        state.request_region_invalidation(
            InvalidationRect::new(100, 120, 40, 30),
            (640, 480),
            HistoryInvalidationReason::EmissiveToggle,
        );
        assert!(!state.requires_full_reset());
        assert_eq!(
            state.last_reason(),
            Some(HistoryInvalidationReason::EmissiveToggle)
        );
        assert!(state.pixel_invalidated(110, 130));
        assert!(!state.pixel_invalidated(10, 10));

        // Out-of-viewport rect is ignored cleanly.
        state.request_region_invalidation(
            InvalidationRect::new(900, 900, 50, 50),
            (640, 480),
            HistoryInvalidationReason::ScatterUpdate,
        );
        assert_eq!(state.pending_rects().len(), 1);

        // Coalescing bounds rect count strictly to <= MAX_PENDING_INVALIDATION_RECTS.
        for i in 0..24 {
            state.request_region_invalidation(
                InvalidationRect::new(i * 10, 0, 8, 8),
                (640, 480),
                HistoryInvalidationReason::ScatterUpdate,
            );
        }
        assert!(state.pending_rects().len() <= MAX_PENDING_INVALIDATION_RECTS);

        // Full reset clears rects and records reason.
        state.request_full_reset(HistoryInvalidationReason::CameraCut);
        assert!(state.requires_full_reset());
        assert_eq!(state.last_reason(), Some(HistoryInvalidationReason::CameraCut));
        assert!(state.pending_rects().is_empty());
        assert!(state.pixel_invalidated(0, 0));

        // Clear pending resets flags while preserving last_reason telemetry.
        state.clear_pending();
        assert!(!state.requires_full_reset());
        assert_eq!(state.last_reason(), Some(HistoryInvalidationReason::CameraCut));
    }

    #[test]
    fn full_viewport_rect_promotes_to_full_reset() {
        let mut state = HistoryInvalidationState::new();
        state.request_region_invalidation(
            InvalidationRect::new(0, 0, 1920, 1080),
            (1920, 1080),
            HistoryInvalidationReason::LookSheetSwap,
        );
        assert!(state.requires_full_reset());
        assert_eq!(
            state.last_reason(),
            Some(HistoryInvalidationReason::LookSheetSwap)
        );
    }

    #[test]
    fn producer_availability_requires_every_real_input() {
        let producers = TemporalProducerViews {
            extent: (64, 64),
            current_linear_depth: None,
            motion_vectors: None,
            reactive_mask: None,
        };
        assert_eq!(
            producers.availability(true),
            TemporalProducerAvailability {
                scene_color: true,
                linear_depth: false,
                motion_vectors: false,
                reactive_mask: false,
            }
        );
        assert!(!producers.availability(true).all_available());
        assert!(!producers.availability(false).all_available());
        assert!(!producers.has_required_host_producers());
    }

    #[test]
    fn host_producer_contract_never_admits_a_partial_pair() {
        for (motion_vectors, reactive_mask) in [(true, false), (false, true)] {
            let availability = TemporalProducerAvailability {
                scene_color: true,
                linear_depth: true,
                motion_vectors,
                reactive_mask,
            };
            assert!(!availability.host_producers_available());
            assert!(!availability.all_available());
        }
    }

    #[cfg(any(feature = "wgsl-forge", feature = "webgl2"))]
    #[test]
    fn temporal_shaders_pass_prism_validation() {
        fn validate(source: &str) {
            let module = prism::front::wgsl::parse_str(source).expect("WGSL parse");
            prism::valid::Validator::new(
                prism::valid::ValidationFlags::all(),
                prism::valid::Capabilities::all(),
            )
            .validate(&module)
            .expect("WGSL validation");
        }

        validate(crate::shaders::viewport::TEMPORAL_RESOLVE_WGSL);
        validate(crate::shaders::viewport::TEMPORAL_DEPTH_WGSL);
        validate(crate::shaders::viewport::TEMPORAL_OUTPUT_WGSL);
        validate(crate::shaders::viewport::TEMPORAL_MOTION_WGSL);
        validate(crate::shaders::viewport::TEMPORAL_REACTIVE_WGSL);
    }
}
