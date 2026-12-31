//! Real forward STFT over actual audio samples — Hann-windowed framing through the
//! forge FFT (`crate::wgsl_forge::dispatch::fft_f32`, GPU best-path with `etalon-signal`
//! CPU FFT/DFT floor).
//!
//! This is the genuine forward transform that the cold-path sidecar bake consumes:
//! [`bake_stft_sidecar_from_samples`] reduces the real magnitude spectrum to
//! `SPECTRAL_PREVIEW_BINS` and writes it through the same header machinery as the
//! preview-synthesis bake in [`crate::audio::stft_bake`] — so the sidecar derives
//! from real audio, not from a parametric preview.
//!
//! Heap allocation is fine here: STFT runs at ingest (cold path), never in the
//! zero-heap U3 hot worklet.

use crate::audio::audio_spectral_sheet::{
    AudioSpectralSidecarHeader, SIDECAR_KIND_STFT, SPECTRAL_PREVIEW_BINS, SPECTRAL_SIDECAR_MAGIC,
};
use crate::audio::stft_bake::StftBakeError;
use etalon_signal::audio::{hann_window_sample, stft_one_sided_magnitudes_into};

/// Hann window coefficient `w[i] = 0.5*(1 - cos(2π·i/(N-1)))` for a length-`n` frame,
/// delegated to [`etalon_signal::audio::hann_window_sample`].
#[inline]
fn hann(i: usize, n: usize) -> f32 {
    hann_window_sample(i, n)
}

/// Real forward STFT over `samples`.
///
/// `frame_size` must be a power of two in `[2, 1024]` (the forge FFT's accelerated
/// window; the CPU DFT floor honours the same size), otherwise
/// [`StftBakeError::InvalidFrameCount`].
///
/// For each frame start `s = 0, hop, 2·hop, …` while `s + frame_size ≤ samples.len()`:
/// take `samples[s..s+frame_size]`, apply the Hann window, build the interleaved
/// complex buffer `[re = windowed, im = 0]`, run it through
/// [`crate::wgsl_forge::dispatch::fft_f32`] (or `etalon_signal::audio::stft_frame_into`
/// on non-forge builds), and collect the frame's `frame_size` complex bins as `[re, im]`.
///
/// Returns one inner `Vec<[f32;2]>` (length `frame_size`) per frame.
pub fn forward_stft(
    samples: &[f32],
    frame_size: usize,
    hop: usize,
) -> Result<Vec<Vec<[f32; 2]>>, StftBakeError> {
    if !frame_size.is_power_of_two() || !(2..=1024).contains(&frame_size) {
        return Err(StftBakeError::InvalidFrameCount);
    }
    if hop == 0 {
        return Err(StftBakeError::InvalidFrameCount);
    }

    let mut frames: Vec<Vec<[f32; 2]>> = Vec::new();
    if samples.len() < frame_size {
        return Ok(frames);
    }

    // Reused per-frame interleaved-complex scratch (re, im, re, im, …).
    let mut interleaved = vec![0.0_f32; frame_size * 2];

    let mut s = 0usize;
    while s + frame_size <= samples.len() {
        let win = &samples[s..s + frame_size];
        for (i, &x) in win.iter().enumerate() {
            interleaved[2 * i] = x * hann(i, frame_size);
            interleaved[2 * i + 1] = 0.0;
        }
        // Forge FFT (GPU best-path, CPU DFT floor). On any forge error fft_f32
        // itself falls through to the CPU floor, so this only errors on a bad
        // (odd) length — which `interleaved` never has.
        let spectrum = fft_interleaved(&interleaved)?;

        let mut frame = Vec::with_capacity(frame_size);
        for k in 0..frame_size {
            frame.push([spectrum[2 * k], spectrum[2 * k + 1]]);
        }
        frames.push(frame);

        s += hop;
    }

    Ok(frames)
}

/// FFT of one interleaved-complex frame. Uses the forge (GPU best-path with its
/// own CPU DFT floor) when the `wgsl_forge` module is compiled in; otherwise — on
/// `wasm32`, or with the `wgsl-forge` feature off — delegates to
/// [`etalon_signal::dft::dft_interleaved_into`] with the *identical* forward sign
/// convention (`exp(-2πi·k·j/N)`), so the spectrum is the same transform either way.
#[inline]
fn fft_interleaved(interleaved: &[f32]) -> Result<Vec<f32>, StftBakeError> {
    #[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
    {
        crate::wgsl_forge::dispatch::fft_f32(interleaved)
            .map_err(|_| StftBakeError::InvalidFrameCount)
    }
    #[cfg(not(all(not(target_arch = "wasm32"), feature = "wgsl-forge")))]
    {
        let mut out = vec![0.0_f32; interleaved.len()];
        etalon_signal::dft::dft_interleaved_into(interleaved, &mut out)
            .map_err(|_| StftBakeError::InvalidFrameCount)?;
        Ok(out)
    }
}

/// Per-frame one-sided magnitude spectrum: the first `frame_size/2 + 1` bins
/// (DC … Nyquist) of `|X[k]| = sqrt(re² + im²)`, delegated to
/// [`etalon_signal::audio::stft_one_sided_magnitudes_into`].
pub fn stft_magnitudes(spec: &[Vec<[f32; 2]>]) -> Vec<Vec<f32>> {
    spec.iter()
        .map(|frame| {
            if frame.is_empty() {
                return Vec::new();
            }
            let half = frame.len() / 2 + 1;
            let mut out = vec![0.0_f32; half];
            let flat: &[f32] = bytemuck::cast_slice(frame.as_slice());
            if stft_one_sided_magnitudes_into(flat, &mut out).is_ok() {
                out
            } else {
                frame
                    .iter()
                    .take(half)
                    .map(|&[re, im]| (re * re + im * im).sqrt())
                    .collect()
            }
        })
        .collect()
}

/// Reduce a single frame's one-sided magnitude spectrum to `SPECTRAL_PREVIEW_BINS`
/// by averaging contiguous source bins into each preview bin (group/average).
fn magnitudes_to_preview(mags: &[f32]) -> [f32; SPECTRAL_PREVIEW_BINS] {
    let mut out = [0.0_f32; SPECTRAL_PREVIEW_BINS];
    if mags.is_empty() {
        return out;
    }
    let n = mags.len();
    for (b, slot) in out.iter_mut().enumerate() {
        // Even split of [0, n) into SPECTRAL_PREVIEW_BINS contiguous groups.
        let lo = b * n / SPECTRAL_PREVIEW_BINS;
        let hi = ((b + 1) * n / SPECTRAL_PREVIEW_BINS).max(lo + 1).min(n);
        let mut sum = 0.0_f32;
        let mut cnt = 0u32;
        for &m in &mags[lo..hi] {
            sum += m;
            cnt += 1;
        }
        *slot = if cnt > 0 { sum / cnt as f32 } else { 0.0 };
    }
    out
}

/// Bake an STFT sidecar from REAL audio `samples`.
///
/// Computes the genuine forward STFT, reduces each frame's one-sided magnitude
/// spectrum to `SPECTRAL_PREVIEW_BINS` (group/average), and writes the sidecar
/// through the same [`AudioSpectralSidecarHeader`] machinery as
/// [`crate::audio::stft_bake::bake_stft_sidecar_from_preview`] — mirroring its
/// layout exactly (header + `frame_count` × `SPECTRAL_PREVIEW_BINS` f32 raster),
/// but with `_pad = SIDECAR_KIND_STFT` and frame data derived from real audio.
///
/// Returns the number of bytes written into `out`.
pub fn bake_stft_sidecar_from_samples(
    samples: &[f32],
    frame_size: usize,
    hop: usize,
    sample_rate: u32,
    out: &mut [u8],
) -> Result<usize, StftBakeError> {
    let spec = forward_stft(samples, frame_size, hop)?;
    let mags = stft_magnitudes(&spec);
    let frame_count = mags.len() as u32;
    if frame_count == 0 || frame_count > 4096 {
        return Err(StftBakeError::InvalidFrameCount);
    }

    let header = AudioSpectralSidecarHeader {
        magic: SPECTRAL_SIDECAR_MAGIC,
        version: AudioSpectralSidecarHeader::VERSION,
        _pad: SIDECAR_KIND_STFT,
        bin_count: SPECTRAL_PREVIEW_BINS as u32,
        frame_count,
        sample_rate,
    };
    let need = std::mem::size_of::<AudioSpectralSidecarHeader>() + header.payload_bytes();
    if out.len() < need {
        return Err(StftBakeError::OutputTooSmall);
    }
    out[..std::mem::size_of::<AudioSpectralSidecarHeader>()]
        .copy_from_slice(bytemuck::bytes_of(&header));
    let payload_off = std::mem::size_of::<AudioSpectralSidecarHeader>();
    for (f, frame_mags) in mags.iter().enumerate() {
        let preview = magnitudes_to_preview(frame_mags);
        let off = payload_off + f * SPECTRAL_PREVIEW_BINS * 4;
        out[off..off + SPECTRAL_PREVIEW_BINS * 4].copy_from_slice(bytemuck::cast_slice(&preview));
    }
    Ok(need)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::audio_spectral_sheet::parse_sidecar_header;

    /// A pure cosine at bin BIN must place the STFT magnitude peak at bin BIN.
    /// This also exercises the forge `fft_f32` end-to-end (GPU best-path / CPU floor).
    #[test]
    fn cosine_peaks_at_expected_bin() {
        const FRAME: usize = 64;
        const BIN: usize = 8;
        // Three full frames of a pure cosine at exactly `BIN` cycles/frame.
        let samples: Vec<f32> = (0..FRAME * 3)
            .map(|i| {
                (core::f32::consts::TAU * BIN as f32 * (i % FRAME) as f32 / FRAME as f32).cos()
            })
            .collect();
        let spec = forward_stft(&samples, FRAME, FRAME).expect("stft");
        let mags = stft_magnitudes(&spec);
        assert!(!mags.is_empty());
        // Peak bin of the first frame (one-sided spectrum has FRAME/2+1 = 33 bins).
        let first = &mags[0];
        let (peak, _) = first
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap();
        assert!(
            peak.abs_diff(BIN) <= 1,
            "expected STFT peak near bin {BIN}, got {peak}"
        );
    }

    /// Frame count must equal (len - frame_size)/hop + 1.
    #[test]
    fn frame_count_matches_formula() {
        const FRAME: usize = 64;
        const HOP: usize = 16;
        let samples = vec![0.25_f32; 64 * 5 + 7];
        let spec = forward_stft(&samples, FRAME, HOP).expect("stft");
        let expected = (samples.len() - FRAME) / HOP + 1;
        assert_eq!(spec.len(), expected, "frame count mismatch");
    }

    #[test]
    fn rejects_non_power_of_two_frame() {
        let samples = vec![0.0_f32; 256];
        assert_eq!(
            forward_stft(&samples, 48, 16),
            Err(StftBakeError::InvalidFrameCount)
        );
        assert_eq!(
            forward_stft(&samples, 2048, 16),
            Err(StftBakeError::InvalidFrameCount)
        );
    }

    #[test]
    fn magnitudes_are_one_sided() {
        const FRAME: usize = 64;
        let samples = vec![0.1_f32; FRAME * 2];
        let spec = forward_stft(&samples, FRAME, FRAME).expect("stft");
        let mags = stft_magnitudes(&spec);
        assert_eq!(mags[0].len(), FRAME / 2 + 1);
    }

    #[test]
    fn bake_from_real_samples_produces_valid_stft_header() {
        const FRAME: usize = 64;
        const BIN: usize = 8;
        let samples: Vec<f32> = (0..FRAME * 4)
            .map(|i| {
                (core::f32::consts::TAU * BIN as f32 * (i % FRAME) as f32 / FRAME as f32).cos()
            })
            .collect();
        // Header (20 bytes) + up to 4 frames × 64 bins × 4 bytes.
        let mut buf = [0u8; 20 + 64 * 4 * 4];
        let n =
            bake_stft_sidecar_from_samples(&samples, FRAME, FRAME, 44_100, &mut buf).expect("bake");
        let h = parse_sidecar_header(&buf).expect("valid header");
        assert_eq!(h.bin_count, SPECTRAL_PREVIEW_BINS as u32);
        assert_eq!(h._pad, SIDECAR_KIND_STFT);
        assert_eq!(h.sample_rate, 44_100);
        assert!(h.frame_count >= 1);
        assert_eq!(
            n,
            std::mem::size_of::<AudioSpectralSidecarHeader>()
                + h.frame_count as usize * SPECTRAL_PREVIEW_BINS * 4
        );
        // The baked preview carries real energy (cosine is not silence).
        let payload_off = std::mem::size_of::<AudioSpectralSidecarHeader>();
        let frame0: &[f32] =
            bytemuck::cast_slice(&buf[payload_off..payload_off + SPECTRAL_PREVIEW_BINS * 4]);
        assert!(frame0.iter().any(|&v| v > 0.0), "real STFT energy present");
    }

    /// GOLDEN round trip: `forward_stft` → `inverse_stft` reconstructs the original
    /// signal over the steady-state (fully-overlapped) interior with a COLA Hann at
    /// hop = N/2 (mean-abs-error < 1e-2). Also proves no conjugate fix is needed.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn istft_round_trip_reconstructs_interior() {
        use crate::audio::istft::inverse_stft;
        use core::f32::consts::TAU;
        const N: usize = 256;
        const HOP: usize = N / 2; // COLA Hann
        let fs = 16_000.0f32;
        let len = 4096usize;
        let signal: Vec<f32> = (0..len)
            .map(|i| {
                let t = i as f32 / fs;
                0.6 * (TAU * 440.0 * t).sin() + 0.35 * (TAU * 1234.0 * t).cos()
            })
            .collect();

        let spec = forward_stft(&signal, N, HOP).expect("forward stft");
        let recon = inverse_stft(&spec, N, HOP).expect("inverse stft");

        // Steady-state interior [N, out_len - N): every sample seen by full overlap.
        let out_len = recon.len();
        assert!(out_len >= 2 * N + 1, "not enough overlap for interior test");
        let (lo, hi) = (N, out_len - N);
        let mut mae = 0.0f64;
        for k in lo..hi {
            mae += (recon[k] - signal[k]).abs() as f64;
        }
        mae /= (hi - lo) as f64;
        assert!(mae < 1e-2, "round-trip steady-state MAE {mae} exceeds 1e-2");
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn istft_output_length_matches_formula() {
        use crate::audio::istft::inverse_stft;
        const N: usize = 64;
        const HOP: usize = 32;
        let signal = vec![0.2f32; N * 5];
        let spec = forward_stft(&signal, N, HOP).expect("forward");
        let num_frames = spec.len();
        let recon = inverse_stft(&spec, N, HOP).expect("inverse");
        assert_eq!(recon.len(), (num_frames - 1) * HOP + N);
    }
}
