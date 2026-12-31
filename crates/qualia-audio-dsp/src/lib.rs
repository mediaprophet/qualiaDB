// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Acyclic pure audio DSP core extracted from `qualia-core-db::audio` and
//! `qualia-core-db::render::acoustic`.
//!
//! Contains traditional DAW DSP primitives, HRTF binaural synthesis, parametric
//! epistemic voice kernels, spectral sheet headers/views, STFT/CQT preview bake,
//! native inverse STFT, bioacoustic observation compilation, time-frequency
//! surfaces and geometric surface edits, phenomenal σ↔Hz acoustic parity,
//! bounded PCM cue cycle scheduling, and QAC continuum numerical / HOA spatial
//! DSP providers.
//!
//! Host-coupled adapters (`acoustic_plane` sonic ring & mode orchestrator,
//! `acoustic_sab`, `audio_sidecar_link`, `audio_spectral_sheet_v3`, `holosonic`,
//! `stft` forge FFT dispatch, `scene_audio_graph`, and `q42`/`sensing` QAC
//! container layers) remain in `qualia-core-db`.

pub mod acoustic;
pub mod acoustic_params;
pub mod audio_spectral_sheet;
pub mod bioacoustics;
pub mod cqt_bake;
pub mod cycle;
pub mod dsp;
pub mod dsp_kernel;
pub mod hrtf;
#[cfg(not(target_arch = "wasm32"))]
pub mod istft;
pub mod qac;
pub mod stft_bake;
pub mod tf_surface;
pub mod tf_surface_edit;
