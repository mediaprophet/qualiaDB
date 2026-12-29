// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Deterministic headless frame-stepping controller for `Synth`, `Poet`, `qprod`,
//! `h6-master-export`, and CI pixel regression gates (`R1-E`).
//!
//! Runs the exact same `FrameGraph` and VibeScript Look Sheet with locked virtual `dt_s`,
//! `frame_index`, Halton(2,3) camera jitter, STBN slice index, `PCG32` frame seed,
//! locked UTC ephemeris seconds, and multi-subframe accumulation (`16..=64` sub-samples/frame).

use etalon_render::post_optics::halton_jitter_2_3;
use etalon_render::seeded_noise::{pcg32, stbn_slice_index, xxhash32_u4};
use serde::{Deserialize, Serialize};
use core::fmt;

pub const MIN_HEADLESS_SUBFRAMES: u32 = 16;
pub const MAX_HEADLESS_SUBFRAMES: u32 = 64;

/// Validation errors returned fail-closed when constructing a headless stepper.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadlessStepperError {
    InvalidDt,
    InvalidSubframeCount(u32),
    InvalidHaltonPhaseCount(u32),
    InvalidStbnSliceCount,
    InvalidViewport,
    NonFiniteUtcEpoch,
    SubframeOutOfRange { index: u32, count: u32 },
}

impl fmt::Display for HeadlessStepperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidDt => f.write_str("fixed dt_s must be finite and strictly positive"),
            Self::InvalidSubframeCount(n) => {
                write!(f, "subframes_per_output {n} outside supported range [16, 64]")
            }
            Self::InvalidHaltonPhaseCount(n) => {
                write!(f, "halton_phase_count {n} must be 8 or 16")
            }
            Self::InvalidStbnSliceCount => f.write_str("stbn_slice_count must be >= 1"),
            Self::InvalidViewport => f.write_str("viewport dimensions must be >= 1x1"),
            Self::NonFiniteUtcEpoch => f.write_str("start_utc_epoch_s must be finite"),
            Self::SubframeOutOfRange { index, count } => {
                write!(f, "subframe index {index} >= subframes_per_output {count}")
            }
        }
    }
}

impl std::error::Error for HeadlessStepperError {}

/// Deterministic configuration for reproducible headless frame-stepping runs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeadlessStepperConfig {
    /// Fixed virtual timestep per output frame in seconds (e.g. `1.0 / 24.0` or `1.0 / 60.0`).
    pub dt_s: f64,
    /// Number of accumulated sub-samples per output frame (`16..=64`).
    pub subframes_per_output: u32,
    /// Halton(2,3) camera jitter cycle length (`8` or `16`).
    pub halton_phase_count: u32,
    /// Number of slices in the bound STBN 2D-array texture.
    pub stbn_slice_count: u32,
    /// Base deterministic integer seed mixed with `frame_index` via XXHash32 + PCG32.
    pub base_seed: u32,
    /// Locked starting UTC Unix epoch seconds driving astronomical ephemeris.
    pub start_utc_epoch_s: f64,
    /// Starting logical frame index (usually `0`).
    pub start_frame_index: u64,
    /// Output render target width in pixels.
    pub viewport_width: u32,
    /// Output render target height in pixels.
    pub viewport_height: u32,
}

impl Default for HeadlessStepperConfig {
    fn default() -> Self {
        Self {
            dt_s: 1.0 / 24.0,
            subframes_per_output: 16,
            halton_phase_count: 16,
            stbn_slice_count: 64,
            base_seed: 0xC077_E200,
            start_utc_epoch_s: 1_767_225_600.0, // 2026-01-01T00:00:00Z
            start_frame_index: 0,
            viewport_width: 1920,
            viewport_height: 1080,
        }
    }
}

impl HeadlessStepperConfig {
    pub fn validate(&self) -> Result<(), HeadlessStepperError> {
        if !self.dt_s.is_finite() || self.dt_s <= 0.0 {
            return Err(HeadlessStepperError::InvalidDt);
        }
        if !(MIN_HEADLESS_SUBFRAMES..=MAX_HEADLESS_SUBFRAMES).contains(&self.subframes_per_output) {
            return Err(HeadlessStepperError::InvalidSubframeCount(
                self.subframes_per_output,
            ));
        }
        if self.halton_phase_count != 8 && self.halton_phase_count != 16 {
            return Err(HeadlessStepperError::InvalidHaltonPhaseCount(
                self.halton_phase_count,
            ));
        }
        if self.stbn_slice_count == 0 {
            return Err(HeadlessStepperError::InvalidStbnSliceCount);
        }
        if self.viewport_width == 0 || self.viewport_height == 0 {
            return Err(HeadlessStepperError::InvalidViewport);
        }
        if !self.start_utc_epoch_s.is_finite() {
            return Err(HeadlessStepperError::NonFiniteUtcEpoch);
        }
        Ok(())
    }
}

/// Complete deterministic state snapshot for one output frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeadlessFrameState {
    pub frame_index: u64,
    pub dt_s: f64,
    pub virtual_time_s: f64,
    pub utc_ephemeris_s: f64,
    pub jitter_px: [f32; 2],
    pub stbn_slice: u32,
    pub frame_seed: u32,
    pub subframe_count: u32,
    pub subframe_weight: f32,
}

/// Complete deterministic state snapshot for one sub-sample inside an output frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeadlessSubframeState {
    pub output_frame_index: u64,
    pub subframe_index: u32,
    pub sample_index: u64,
    pub virtual_time_s: f64,
    pub utc_ephemeris_s: f64,
    pub jitter_px: [f32; 2],
    pub stbn_slice: u32,
    pub subframe_seed: u32,
    pub accumulation_weight: f32,
}

/// Stateless deterministic seed derivation for a `(base_seed, frame_index, subframe_index)` tuple.
#[inline]
pub const fn derive_headless_seed(base_seed: u32, frame_index: u64, subframe_index: u32) -> u32 {
    let lo = frame_index as u32;
    let hi = (frame_index >> 32) as u32;
    pcg32(xxhash32_u4(base_seed, lo, hi, subframe_index))
}

/// Compute the exact `HeadlessFrameState` at any `frame_index` without mutating a stepper.
pub fn sample_headless_frame_at(
    config: &HeadlessStepperConfig,
    frame_index: u64,
) -> Result<HeadlessFrameState, HeadlessStepperError> {
    config.validate()?;
    let rel_frames = frame_index.saturating_sub(config.start_frame_index);
    let virtual_time_s = (rel_frames as f64) * config.dt_s;
    let utc_ephemeris_s = config.start_utc_epoch_s + virtual_time_s;
    let jitter_px = halton_jitter_2_3(frame_index as u32, config.halton_phase_count)
        .map_err(|_| HeadlessStepperError::InvalidHaltonPhaseCount(config.halton_phase_count))?;
    let stbn_slice = stbn_slice_index(frame_index as u32, config.stbn_slice_count);
    let frame_seed = derive_headless_seed(config.base_seed, frame_index, 0);
    let subframe_weight = 1.0_f32 / (config.subframes_per_output as f32);

    Ok(HeadlessFrameState {
        frame_index,
        dt_s: config.dt_s,
        virtual_time_s,
        utc_ephemeris_s,
        jitter_px,
        stbn_slice,
        frame_seed,
        subframe_count: config.subframes_per_output,
        subframe_weight,
    })
}

/// Stateful deterministic headless frame stepper reproducing identical sequences across runs.
#[derive(Clone, Debug, PartialEq)]
pub struct HeadlessFrameStepper {
    config: HeadlessStepperConfig,
    frame_index: u64,
}

impl HeadlessFrameStepper {
    pub fn new(config: HeadlessStepperConfig) -> Result<Self, HeadlessStepperError> {
        config.validate()?;
        Ok(Self {
            config,
            frame_index: config.start_frame_index,
        })
    }

    pub fn config(&self) -> &HeadlessStepperConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.frame_index = self.config.start_frame_index;
    }

    pub fn current_frame_index(&self) -> u64 {
        self.frame_index
    }

    pub fn current_frame_state(&self) -> HeadlessFrameState {
        // Config is validated at construction.
        sample_headless_frame_at(&self.config, self.frame_index)
            .expect("validated headless stepper config")
    }

    /// Return the current frame state and advance `frame_index` by exactly one fixed `dt_s`.
    pub fn step_frame(&mut self) -> HeadlessFrameState {
        let state = self.current_frame_state();
        self.frame_index = self.frame_index.saturating_add(1);
        state
    }

    /// Compute the deterministic sub-sample state for `subframe_index` inside the current frame.
    pub fn subframe_state(
        &self,
        subframe_index: u32,
    ) -> Result<HeadlessSubframeState, HeadlessStepperError> {
        let count = self.config.subframes_per_output;
        if subframe_index >= count {
            return Err(HeadlessStepperError::SubframeOutOfRange {
                index: subframe_index,
                count,
            });
        }
        let sample_index = self
            .frame_index
            .saturating_mul(u64::from(count))
            .saturating_add(u64::from(subframe_index));
        let rel_frames = self
            .frame_index
            .saturating_sub(self.config.start_frame_index);
        let sub_dt = self.config.dt_s / f64::from(count);
        let virtual_time_s = (rel_frames as f64) * self.config.dt_s + f64::from(subframe_index) * sub_dt;
        let utc_ephemeris_s = self.config.start_utc_epoch_s + virtual_time_s;
        let jitter_px = halton_jitter_2_3(sample_index as u32, self.config.halton_phase_count)
            .map_err(|_| {
                HeadlessStepperError::InvalidHaltonPhaseCount(self.config.halton_phase_count)
            })?;
        let stbn_slice = stbn_slice_index(sample_index as u32, self.config.stbn_slice_count);
        let subframe_seed =
            derive_headless_seed(self.config.base_seed, self.frame_index, subframe_index);
        Ok(HeadlessSubframeState {
            output_frame_index: self.frame_index,
            subframe_index,
            sample_index,
            virtual_time_s,
            utc_ephemeris_s,
            jitter_px,
            stbn_slice,
            subframe_seed,
            accumulation_weight: 1.0_f32 / (count as f32),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_configurations_fail_closed() {
        let base = HeadlessStepperConfig::default();
        assert!(HeadlessFrameStepper::new(base).is_ok());

        for bad_dt in [0.0, -0.01, f64::NAN, f64::INFINITY] {
            let mut c = base;
            c.dt_s = bad_dt;
            assert_eq!(
                HeadlessFrameStepper::new(c).unwrap_err(),
                HeadlessStepperError::InvalidDt
            );
        }
        for bad_sf in [0, 1, 15, 65, 128] {
            let mut c = base;
            c.subframes_per_output = bad_sf;
            assert_eq!(
                HeadlessFrameStepper::new(c).unwrap_err(),
                HeadlessStepperError::InvalidSubframeCount(bad_sf)
            );
        }
        let mut c = base;
        c.halton_phase_count = 12;
        assert_eq!(
            HeadlessFrameStepper::new(c).unwrap_err(),
            HeadlessStepperError::InvalidHaltonPhaseCount(12)
        );
        c = base;
        c.stbn_slice_count = 0;
        assert_eq!(
            HeadlessFrameStepper::new(c).unwrap_err(),
            HeadlessStepperError::InvalidStbnSliceCount
        );
        c = base;
        c.viewport_width = 0;
        assert_eq!(
            HeadlessFrameStepper::new(c).unwrap_err(),
            HeadlessStepperError::InvalidViewport
        );
        c = base;
        c.start_utc_epoch_s = f64::NAN;
        assert_eq!(
            HeadlessFrameStepper::new(c).unwrap_err(),
            HeadlessStepperError::NonFiniteUtcEpoch
        );
    }

    #[test]
    fn repeat_runs_produce_bit_identical_frame_and_subframe_sequences() {
        let cfg = HeadlessStepperConfig {
            subframes_per_output: 32,
            stbn_slice_count: 16,
            ..HeadlessStepperConfig::default()
        };
        let mut run_a = HeadlessFrameStepper::new(cfg).unwrap();
        let mut run_b = HeadlessFrameStepper::new(cfg).unwrap();

        for i in 0..24u64 {
            let fa = run_a.current_frame_state();
            let fb = run_b.current_frame_state();
            assert_eq!(fa, fb);
            assert_eq!(fa.frame_index, i);
            assert!((-0.5..=0.5).contains(&fa.jitter_px[0]));
            assert!((-0.5..=0.5).contains(&fa.jitter_px[1]));
            assert!(fa.stbn_slice < cfg.stbn_slice_count);

            let mut weight_sum = 0.0_f32;
            for s in 0..cfg.subframes_per_output {
                let sa = run_a.subframe_state(s).unwrap();
                let sb = run_b.subframe_state(s).unwrap();
                assert_eq!(sa, sb);
                weight_sum += sa.accumulation_weight;
            }
            assert!((weight_sum - 1.0).abs() < 1.0e-5);
            assert_eq!(
                run_a.subframe_state(cfg.subframes_per_output).unwrap_err(),
                HeadlessStepperError::SubframeOutOfRange {
                    index: cfg.subframes_per_output,
                    count: cfg.subframes_per_output,
                }
            );
            assert_eq!(run_a.step_frame(), run_b.step_frame());
        }

        // Stateless random access matches stepped run and reset reproduces frame 0.
        let jumped = sample_headless_frame_at(&cfg, 0).unwrap();
        run_a.reset();
        assert_eq!(run_a.current_frame_state(), jumped);
        assert_ne!(
            sample_headless_frame_at(&cfg, 0).unwrap().frame_seed,
            sample_headless_frame_at(&cfg, 1).unwrap().frame_seed
        );
    }

    #[test]
    fn utc_ephemeris_advances_linearly_with_fixed_dt() {
        let cfg = HeadlessStepperConfig {
            dt_s: 0.25,
            start_utc_epoch_s: 1_000.0,
            start_frame_index: 10,
            subframes_per_output: 16,
            ..HeadlessStepperConfig::default()
        };
        let mut s = HeadlessFrameStepper::new(cfg).unwrap();
        let f0 = s.step_frame();
        let f1 = s.step_frame();
        assert_eq!(f0.frame_index, 10);
        assert_eq!(f0.virtual_time_s, 0.0);
        assert_eq!(f0.utc_ephemeris_s, 1_000.0);
        assert_eq!(f1.frame_index, 11);
        assert_eq!(f1.virtual_time_s, 0.25);
        assert_eq!(f1.utc_ephemeris_s, 1_000.25);
    }
}
