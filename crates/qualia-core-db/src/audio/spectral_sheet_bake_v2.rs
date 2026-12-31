// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Host-coupled Q4AU-v2 sidecar bake (requires `stft::forward_stft` forge FFT
//! dispatch and `qualia-audio` mel/MFCC feature extraction).
//!
//! Kept in `qualia-core-db` and re-exported through
//! `crate::audio::audio_spectral_sheet::bake_spectral_v2_from_samples`.

#[cfg(not(target_arch = "wasm32"))]
use qualia_audio_dsp::audio_spectral_sheet::{
    checked_v2_sidecar_size, AudioSpectralSidecarHeader, SpectralV2SubHeader, SIDECAR_KIND_STFT,
    SPECTRAL_SIDECAR_MAGIC, SPECTRAL_V2_SUBHEADER_MAGIC,
};
#[cfg(not(target_arch = "wasm32"))]
use qualia_audio_dsp::stft_bake::StftBakeError;

/// Bake a Q4AU-**v2** sidecar from REAL audio `samples`.
///
/// Layout: the unchanged v1 header (`version = 2`, `bin_count = frame_size/2 + 1`,
/// `_pad = SIDECAR_KIND_STFT`) + plane-0 (the one-sided STFT magnitude spectrum,
/// `frame_count × bin_count` f32, from `forward_stft()` + `stft_magnitudes()`);
/// then a [`SpectralV2SubHeader`]; then a mel plane (`frame_count × n_mel`) and an
/// MFCC plane (`frame_count × n_mfcc`) computed per frame from the power spectrum
/// (`|X|²`) via a triangular mel bank built once with
/// [`build_mel_bank`](qualia_audio::features::mel::build_mel_bank)
/// (`0 … sample_rate/2` Hz).
///
/// A v1 reader reads plane-0 correctly and stops at `payload_bytes()` — the
/// appended planes are invisible to it.
///
/// Returns the number of bytes written into `out`. Native only.
#[cfg(not(target_arch = "wasm32"))]
pub fn bake_spectral_v2_from_samples(
    samples: &[f32],
    frame_size: usize,
    hop: usize,
    sample_rate: u32,
    n_mel: usize,
    n_mfcc: usize,
    out: &mut [u8],
) -> Result<usize, StftBakeError> {
    use crate::audio::stft::{forward_stft, stft_magnitudes};
    use qualia_audio::features::mel::{build_mel_bank, mel_bands, mfcc};

    if n_mel == 0 || n_mfcc == 0 || n_mfcc > n_mel {
        return Err(StftBakeError::InvalidFrameCount);
    }

    let spec = forward_stft(samples, frame_size, hop)?;
    let mags = stft_magnitudes(&spec);
    let frame_count = mags.len();
    if frame_count == 0 || frame_count > 4096 {
        return Err(StftBakeError::InvalidFrameCount);
    }
    let bin_count = frame_size / 2 + 1;

    let need = checked_v2_sidecar_size(frame_count, bin_count, n_mel, n_mfcc)
        .ok_or(StftBakeError::InvalidFrameCount)?;
    if out.len() < need {
        return Err(StftBakeError::OutputTooSmall);
    }

    // Triangular mel bank over the one-sided spectrum, built once (cold path).
    let mut bank = vec![0.0f32; n_mel * bin_count];
    build_mel_bank(
        bin_count,
        n_mel,
        sample_rate as f32,
        0.0,
        sample_rate as f32 * 0.5,
        &mut bank,
    )
    .map_err(|_| StftBakeError::InvalidFrameCount)?;

    let header = AudioSpectralSidecarHeader {
        magic: SPECTRAL_SIDECAR_MAGIC,
        version: AudioSpectralSidecarHeader::VERSION_V2,
        _pad: SIDECAR_KIND_STFT,
        bin_count: bin_count as u32,
        frame_count: frame_count as u32,
        sample_rate,
    };

    let header_bytes = std::mem::size_of::<AudioSpectralSidecarHeader>();
    out[..header_bytes].copy_from_slice(bytemuck::bytes_of(&header));

    // Plane-0: one-sided magnitude spectrum, frame-major.
    let mut off = header_bytes;
    for frame_mags in &mags {
        // Each frame carries exactly bin_count one-sided bins.
        if frame_mags.len() != bin_count {
            return Err(StftBakeError::InvalidFrameCount);
        }
        out[off..off + bin_count * 4].copy_from_slice(bytemuck::cast_slice(frame_mags));
        off += bin_count * 4;
    }

    // v2 sub-header.
    let sub = SpectralV2SubHeader {
        magic: SPECTRAL_V2_SUBHEADER_MAGIC,
        n_mel: n_mel as u32,
        n_mfcc: n_mfcc as u32,
    };
    out[off..off + std::mem::size_of::<SpectralV2SubHeader>()]
        .copy_from_slice(bytemuck::bytes_of(&sub));
    off += std::mem::size_of::<SpectralV2SubHeader>();

    // Mel plane, then MFCC plane. Power = |X|².
    let mel_base = off;
    let mfcc_base = mel_base + frame_count * n_mel * 4;
    let mut power = vec![0.0f32; bin_count];
    let mut mel_out = vec![0.0f32; n_mel];
    let mut mfcc_out = vec![0.0f32; n_mfcc];
    let mut scratch = vec![0.0f32; 2 * n_mel];
    for (f, frame_mags) in mags.iter().enumerate() {
        for (p, &m) in power.iter_mut().zip(frame_mags.iter()) {
            *p = m * m;
        }
        mel_bands(&power, &bank, n_mel, &mut mel_out)
            .map_err(|_| StftBakeError::InvalidFrameCount)?;
        mfcc(&power, &bank, n_mel, n_mfcc, &mut mfcc_out, &mut scratch)
            .map_err(|_| StftBakeError::InvalidFrameCount)?;

        let mel_off = mel_base + f * n_mel * 4;
        out[mel_off..mel_off + n_mel * 4].copy_from_slice(bytemuck::cast_slice(&mel_out));
        let mfcc_off = mfcc_base + f * n_mfcc * 4;
        out[mfcc_off..mfcc_off + n_mfcc * 4].copy_from_slice(bytemuck::cast_slice(&mfcc_out));
    }

    Ok(need)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use qualia_audio_dsp::audio_spectral_sheet::{
        parse_sidecar_header, parse_v2_subheader, sidecar_frame_view, sidecar_mel_frame_view,
        sidecar_mfcc_frame_view, v2_sidecar_size,
    };

    #[test]
    fn v2_bake_round_trips_and_tone_energy_is_concentrated() {
        use core::f32::consts::TAU;
        const FRAME: usize = 256;
        const HOP: usize = 128;
        const N_MEL: usize = 26;
        const N_MFCC: usize = 13;
        let sr = 16_000u32;
        // A single tone at ~2 kHz over several frames.
        let freq = 2000.0f32;
        let samples: Vec<f32> = (0..FRAME * 6)
            .map(|i| (TAU * freq * i as f32 / sr as f32).sin())
            .collect();

        let bin_count = FRAME / 2 + 1;
        // Frame count = (len - FRAME)/HOP + 1.
        let frame_count = (samples.len() - FRAME) / HOP + 1;
        let mut buf = vec![0u8; v2_sidecar_size(frame_count, bin_count, N_MEL, N_MFCC)];
        let n = bake_spectral_v2_from_samples(&samples, FRAME, HOP, sr, N_MEL, N_MFCC, &mut buf)
            .expect("v2 bake");
        assert_eq!(n, buf.len());

        let header = parse_sidecar_header(&buf).expect("v2 header parses");
        assert_eq!(header.version, AudioSpectralSidecarHeader::VERSION_V2);
        assert_eq!(header.bin_count as usize, bin_count);
        assert_eq!(header.frame_count as usize, frame_count);

        let sub = parse_v2_subheader(&buf).expect("v2 subheader parses");
        assert_eq!(sub.n_mel as usize, N_MEL);
        assert_eq!(sub.n_mfcc as usize, N_MFCC);

        // Frame views return the right widths.
        let mel = sidecar_mel_frame_view(&buf, 1).expect("mel frame 1");
        assert_eq!(mel.len(), N_MEL);
        let mfcc_v = sidecar_mfcc_frame_view(&buf, 1).expect("mfcc frame 1");
        assert_eq!(mfcc_v.len(), N_MFCC);
        // Out-of-range frame → None.
        assert!(sidecar_mel_frame_view(&buf, header.frame_count).is_none());

        // Known tone: mel energy concentrated — the peak mel band carries a large
        // share of the total, and its index maps to a sane (mid-band) region.
        let total: f32 = mel.iter().sum();
        assert!(total > 0.0, "mel energy present for a tone");
        let (peak_idx, &peak_val) = mel
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap();
        assert!(
            peak_val > 0.25 * total,
            "tone not concentrated: peak {peak_val} vs total {total}"
        );
        // ~2 kHz on a 0..8 kHz mel axis sits in the interior, not at an edge.
        assert!(
            peak_idx > 0 && peak_idx < N_MEL - 1,
            "peak mel band {peak_idx} at edge"
        );
    }

    #[test]
    fn v1_reader_reads_plane0_of_v2_file() {
        use core::f32::consts::TAU;
        const FRAME: usize = 256;
        const HOP: usize = 128;
        let sr = 16_000u32;
        let samples: Vec<f32> = (0..FRAME * 4)
            .map(|i| (TAU * 1000.0 * i as f32 / sr as f32).sin())
            .collect();
        let bin_count = FRAME / 2 + 1;
        let frame_count = (samples.len() - FRAME) / HOP + 1;
        let mut buf = vec![0u8; v2_sidecar_size(frame_count, bin_count, 20, 10)];
        bake_spectral_v2_from_samples(&samples, FRAME, HOP, sr, 20, 10, &mut buf).expect("bake");

        // A v1-style reader (parse_sidecar_header + sidecar_frame_view, bounded by
        // payload_bytes) reads plane-0 correctly and never crosses into v2 planes.
        let header = parse_sidecar_header(&buf).expect("header");
        assert_eq!(header.bin_count as usize, bin_count);
        let frame0 = sidecar_frame_view(&buf, 0).expect("plane-0 frame 0");
        assert_eq!(frame0.len(), bin_count);
        assert!(
            frame0.iter().any(|&v| v > 0.0),
            "plane-0 has real STFT energy"
        );
        // The last plane-0 frame is still within payload_bytes().
        let last = sidecar_frame_view(&buf, header.frame_count - 1).expect("last plane-0 frame");
        assert_eq!(last.len(), bin_count);
    }
}
