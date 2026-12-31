// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Pure U3 AcousticPlane uniform and parameter types extracted from `acoustic_plane.rs`.
//!
//! Host-bound `SonicTokenRing`, global ring helpers, and `OperationalMode` orchestration
//! remain in `qualia-core-db::audio::acoustic_plane`.

use bytemuck::{Pod, Zeroable};

use crate::acoustic::{phenomenal_fm_index, phenomenal_voice_frequency_hz};
use crate::audio_spectral_sheet::{preview_bins_from_tensor, SPECTRAL_PREVIEW_BINS};
use crate::dsp_kernel::{configure_voice_from_tensor, ParametricVoiceState};
use crate::hrtf::{binaural_from_position, room_damp_from_manifold};
use qualia_tensor::Tensor10D;

/// Worklet uniform — mirrors `AcousticParams` with fixed preview bins.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct AcousticUniform {
    pub alpha: f32,
    pub mu: f32,
    pub position: [f32; 3],
    pub track_v: f32,
    pub manifold_w: f32,
    pub epistemic_q: f32,
    pub fm_index: f32,
    pub frequency_hz: f32,
    pub enabled: u32,
    pub gain_l: f32,
    pub gain_r: f32,
    pub itd_seconds: f32,
    pub azimuth_rad: f32,
    pub elevation_rad: f32,
    pub room_damp: f32,
    pub stft_frame: f32,
    pub preview_bins: [f32; SPECTRAL_PREVIEW_BINS],
}

impl Default for AcousticUniform {
    fn default() -> Self {
        Self {
            alpha: 0.0,
            mu: 0.0,
            position: [0.0; 3],
            track_v: 0.0,
            manifold_w: 0.0,
            epistemic_q: 0.0,
            fm_index: 0.0,
            frequency_hz: 440.0,
            enabled: 0,
            gain_l: 0.707,
            gain_r: 0.707,
            itd_seconds: 0.0,
            azimuth_rad: 0.0,
            elevation_rad: 0.0,
            room_damp: 1.0,
            stft_frame: 0.0,
            preview_bins: [0.0; SPECTRAL_PREVIEW_BINS],
        }
    }
}

/// Compute binaural gains/ITD/azimuth/elevation from the uniform's position
/// and listener yaw, and set room damping from the manifold weight.
#[inline]
pub fn apply_binaural_to_uniform(u: &mut AcousticUniform, listener_yaw: f32) {
    let g = binaural_from_position(u.position, listener_yaw);
    u.gain_l = g.gain_l;
    u.gain_r = g.gain_r;
    u.itd_seconds = g.itd_seconds;
    u.azimuth_rad = g.azimuth_rad;
    u.elevation_rad = g.elevation_rad;
    u.room_damp = room_damp_from_manifold(u.manifold_w);
}

/// Scalar params extracted from a tensor node (no heap).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticParams {
    pub alpha: f32,
    pub mu: f32,
    pub position: [f32; 3],
    pub track_v: f32,
    pub manifold_w: f32,
    pub epistemic_q: f32,
    pub preview_bins: [f32; SPECTRAL_PREVIEW_BINS],
}

impl AcousticParams {
    /// Extract the acoustic subset of a 10D tensor node (position, velocity
    /// track, manifold weight, epistemic q, spectral preview bins).
    #[inline]
    pub fn from_tensor(t: &Tensor10D) -> Self {
        Self {
            alpha: t.alpha,
            mu: t.mu,
            position: [t.x, t.y, t.z],
            track_v: t.v,
            manifold_w: t.w,
            epistemic_q: t.q,
            preview_bins: preview_bins_from_tensor(t),
        }
    }

    /// Pack the params into a worklet `AcousticUniform`, deriving FM index
    /// and frequency via `configure_voice_from_tensor`. `enabled` sets the
    /// uniform's on/off flag for the synth.
    #[inline]
    pub fn to_uniform(self, enabled: bool) -> AcousticUniform {
        let mut voice = ParametricVoiceState::default();
        configure_voice_from_tensor(
            &mut voice,
            self.epistemic_q,
            self.mu,
            self.alpha,
            &self.preview_bins,
        );
        let mut u = AcousticUniform {
            alpha: self.alpha,
            mu: self.mu,
            position: self.position,
            track_v: self.track_v,
            manifold_w: self.manifold_w,
            epistemic_q: self.epistemic_q,
            fm_index: voice.fm_index,
            frequency_hz: voice.frequency_hz,
            enabled: u32::from(enabled),
            preview_bins: self.preview_bins,
            ..AcousticUniform::default()
        };
        u.enabled = u32::from(enabled);
        u
    }

    /// Phenomenal uniform — σ oracle frequency (P-F2) aligned with `portal_spectral`.
    #[inline]
    pub fn to_phenomenal_uniform(
        self,
        enabled: bool,
        t: &Tensor10D,
        listener_yaw: f32,
    ) -> AcousticUniform {
        let mut u = self.to_uniform(enabled);
        u.frequency_hz = phenomenal_voice_frequency_hz(t);
        u.fm_index = phenomenal_fm_index(t);
        u.stft_frame = (t.t * 32.0).fract() * 32.0;
        apply_binaural_to_uniform(&mut u, listener_yaw);
        u
    }
}
