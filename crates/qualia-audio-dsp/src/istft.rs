//! Real inverse STFT — resynthesise a time-domain signal from two-sided
//! complex frames (such as `qualia_core_db::audio::stft::forward_stft` output).
//!
//! This is the cold-path inverse companion to the forward STFT: it delegates to
//! the caller-buffered WOLA resynthesiser in
//! [`etalon_signal::audio::istft_overlap_add_into`] (weighted overlap-add normalised by
//! the running Σ analysis·synthesis window product), so reconstruction is exact
//! over the fully-overlapped interior regardless of whether the window+hop
//! strictly satisfy COLA.
//!
//! Heap allocation is fine here: ISTFT runs at ingest / edit (cold path), never
//! in the zero-heap U3 hot worklet.

use crate::stft_bake::StftBakeError;
use etalon_signal::{
    audio::{hann_window_sample, istft_overlap_add_into},
    SignalError,
};

/// Hann window coefficient `w[i] = 0.5*(1 - cos(2π·i/(N-1)))` for a length-`n`
/// frame — identical to `qualia_core_db::audio::stft`'s analysis window, so the same
/// window drives both the analysis and synthesis args of the WOLA resynthesis.
#[inline]
fn hann(i: usize, n: usize) -> f32 {
    hann_window_sample(i, n)
}

/// Inverse STFT of two-sided complex frames (such as
/// `qualia_core_db::audio::stft::forward_stft` output) back into a single time-domain signal.
///
/// - `spec`: `num_frames` frames, each a length-`frame_size` two-sided spectrum
///   of \[re, im\] bins.
/// - `frame_size`: `N`, a power of two; the analysis/synthesis frame length.
/// - `hop`: sample advance between frames (`> 0`). A COLA Hann at `hop = N/2`
///   gives exact interior reconstruction.
///
/// The frames are flattened into a `num_frames × 2·N` interleaved-complex buffer
/// (`[re, im, …]`), a length-`N` Hann window is built for both the analysis and
/// synthesis arguments, and the WOLA resynthesiser
/// [`etalon_signal::audio::istft_overlap_add_into`] is invoked with caller-owned
/// norm/out buffers (`out_len = (num_frames − 1)·hop + N`).
///
/// Returns the reconstructed samples (length `out_len`), or an empty `Vec` when
/// `spec` is empty.
#[cfg(not(target_arch = "wasm32"))]
pub fn inverse_stft(
    spec: &[Vec<[f32; 2]>],
    frame_size: usize,
    hop: usize,
) -> Result<Vec<f32>, StftBakeError> {
    if !frame_size.is_power_of_two() || frame_size == 0 || hop == 0 {
        return Err(StftBakeError::InvalidFrameCount);
    }
    let num_frames = spec.len();
    if num_frames == 0 {
        return Ok(Vec::new());
    }
    // Every frame must be a full two-sided spectrum of `frame_size` bins.
    for frame in spec {
        if frame.len() != frame_size {
            return Err(StftBakeError::InvalidFrameCount);
        }
    }

    let two_n = 2 * frame_size;
    // Flatten frames into `num_frames × 2N` interleaved complex `[re, im, …]`.
    let mut spectra = vec![0.0_f32; num_frames * two_n];
    for (f, frame) in spec.iter().enumerate() {
        let seg = &mut spectra[f * two_n..(f + 1) * two_n];
        for (k, &[re, im]) in frame.iter().enumerate() {
            seg[2 * k] = re;
            seg[2 * k + 1] = im;
        }
    }

    // Length-N Hann for both analysis and synthesis window args.
    let window: Vec<f32> = (0..frame_size).map(|i| hann(i, frame_size)).collect();

    let out_len = (num_frames - 1)
        .checked_mul(hop)
        .and_then(|v| v.checked_add(frame_size))
        .ok_or(StftBakeError::InvalidFrameCount)?;

    let mut norm = vec![0.0_f32; out_len];
    let mut out = vec![0.0_f32; out_len];

    let written = istft_overlap_add_into(
        &mut spectra,
        frame_size,
        hop,
        &window,
        &mut norm,
        &mut out,
    )
    .map_err(map_signal_err)?;

    out.truncate(written);
    Ok(out)
}

#[cfg(not(target_arch = "wasm32"))]
#[inline]
fn map_signal_err(e: SignalError) -> StftBakeError {
    match e {
        SignalError::LengthMismatch => StftBakeError::OutputTooSmall,
        _ => StftBakeError::InvalidFrameCount,
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn istft_empty_spec_yields_empty() {
        let empty: Vec<Vec<[f32; 2]>> = Vec::new();
        let out = inverse_stft(&empty, 256, 128).expect("empty ok");
        assert!(out.is_empty());
    }

    #[test]
    fn istft_rejects_non_power_of_two() {
        let spec = vec![vec![[0.0f32; 2]; 48]];
        assert_eq!(
            inverse_stft(&spec, 48, 16),
            Err(StftBakeError::InvalidFrameCount)
        );
    }

    #[test]
    fn istft_rejects_wrong_frame_width() {
        // Frame length (10) disagrees with frame_size (256).
        let spec = vec![vec![[0.0f32; 2]; 10]];
        assert_eq!(
            inverse_stft(&spec, 256, 128),
            Err(StftBakeError::InvalidFrameCount)
        );
    }
}
