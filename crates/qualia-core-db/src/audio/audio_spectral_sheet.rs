// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Spectral-first audio truth layer re-exported from `qualia-audio-dsp`, plus the
//! host-coupled native `bake_spectral_v2_from_samples` entry point.

pub use qualia_audio_dsp::audio_spectral_sheet::*;
#[cfg(not(target_arch = "wasm32"))]
pub use super::spectral_sheet_bake_v2::bake_spectral_v2_from_samples;
