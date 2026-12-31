//! Spectral-first audio truth layer — mmap sidecar headers + zero-heap hot views.
//!
//! Cold path: STFT/CQT sheets under `{storage}/spectral/audio/{hash}.bin`.
//! Hot path: fixed `SPECTRAL_PREVIEW_BINS` stack preview derived from `Tensor10D`.

use bytemuck::{Pod, Zeroable};

use qualia_tensor::Tensor10D;

pub const SPECTRAL_SIDECAR_MAGIC: u32 = 0x5134_4155; // "Q4AU"
pub const SPECTRAL_PREVIEW_BINS: usize = 64;

/// Sidecar transform kind stored in `AudioSpectralSidecarHeader._pad`.
pub const SIDECAR_KIND_STFT: u16 = 0;
pub const SIDECAR_KIND_CQT: u16 = 1;

/// Cold mmap header for STFT/CQT sidecars (frames follow as `f32` raster).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct AudioSpectralSidecarHeader {
    /// Format magic `"Q4AU"` (`SPECTRAL_SIDECAR_MAGIC`).
    pub magic: u32,
    /// Layout version: `VERSION` (v1) or `VERSION_V2` (appended mel/MFCC planes).
    pub version: u16,
    /// Carries the `SIDECAR_KIND_*` transform tag (STFT = 0, CQT = 1).
    pub _pad: u16,
    /// Frequency bins per frame.
    pub bin_count: u32,
    /// Number of frames in the raster.
    pub frame_count: u32,
    /// Source sample rate.
    pub sample_rate: u32,
}

impl AudioSpectralSidecarHeader {
    pub const VERSION: u16 = 1;
    /// Q4AU-v2: plane-0 (unchanged v1 layout) plus appended mel + MFCC planes.
    /// See the [`SpectralV2SubHeader`] layout (`bake_spectral_v2_from_samples` lives in `qualia-core-db`).
    pub const VERSION_V2: u16 = 2;

    /// Header initialised with magic + v1, zero frame geometry, 48 kHz.
    #[inline]
    pub const fn empty() -> Self {
        Self {
            magic: SPECTRAL_SIDECAR_MAGIC,
            version: Self::VERSION,
            _pad: 0,
            bin_count: 0,
            frame_count: 0,
            sample_rate: 48_000,
        }
    }

    /// Byte size of the frame raster following the header
    /// (`bin_count × frame_count × 4`, saturating).
    #[inline]
    pub fn payload_bytes(&self) -> usize {
        (self.bin_count as usize)
            .saturating_mul(self.frame_count as usize)
            .saturating_mul(4)
    }

    /// True when magic, version (v1 or v2), and non-zero frame geometry are
    /// all consistent.
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.magic == SPECTRAL_SIDECAR_MAGIC
            && (self.version == Self::VERSION || self.version == Self::VERSION_V2)
            && self.bin_count > 0
            && self.frame_count > 0
    }
}

/// Parse sidecar header from a byte slice (cold ingest / mmap pin).
#[inline]
pub fn parse_sidecar_header(bytes: &[u8]) -> Option<AudioSpectralSidecarHeader> {
    if bytes.len() < std::mem::size_of::<AudioSpectralSidecarHeader>() {
        return None;
    }
    let header = bytemuck::pod_read_unaligned::<AudioSpectralSidecarHeader>(
        &bytes[..std::mem::size_of::<AudioSpectralSidecarHeader>()],
    );
    header.is_valid().then_some(header)
}

/// Zero-heap generative sheet view for U3 worklet / parametric DSP.
#[derive(Debug, Clone, Copy)]
pub struct AudioSpectralSheetView<'a> {
    /// Tensor alpha channel (generative gain control).
    pub alpha: f32,
    /// Tensor mu channel (parametric morph weight).
    pub mu: f32,
    /// Spectral bins (borrowed — typically a sidecar frame or preview array).
    pub bins: &'a [f32],
    /// Emitter position from the tensor xyz channels.
    pub position: [f32; 3],
    /// Track velocity quantized to u8.
    pub track_v: u8,
    /// Manifold weight quantized to u8.
    pub manifold_w: u8,
}

impl<'a> AudioSpectralSheetView<'a> {
    /// Build a view over caller-supplied `bins` from a tensor's scalar
    /// channels; v/w are clamped to the u8 range.
    #[inline]
    pub fn from_tensor_preview(t: &Tensor10D, bins: &'a [f32]) -> Self {
        Self {
            alpha: t.alpha,
            mu: t.mu,
            bins,
            position: [t.x, t.y, t.z],
            track_v: t.v.clamp(0.0, 255.0) as u8,
            manifold_w: t.w.clamp(0.0, 255.0) as u8,
        }
    }
}

/// Map 10D tensor channels to 64-bin spectral preview (stack only, no heap).
#[inline]
pub fn preview_bins_from_tensor(t: &Tensor10D) -> [f32; SPECTRAL_PREVIEW_BINS] {
    let src = [t.q, t.v, t.w, t.x, t.y, t.z, t.t, t.alpha, t.mu, t.sigma];
    let mut out = [0.0_f32; SPECTRAL_PREVIEW_BINS];
    for i in 0..SPECTRAL_PREVIEW_BINS {
        let f = (i as f32 / SPECTRAL_PREVIEW_BINS as f32) * 10.0;
        let idx = f.floor() as usize;
        let next = (idx + 1).min(9);
        let frac = f - idx as f32;
        out[i] = src[idx] * (1.0 - frac) + src[next] * frac;
    }
    out
}

/// Frame column from mmap sidecar at `frame_index` (cold playback).
#[inline]
pub fn sidecar_frame_view(bytes: &[u8], frame_index: u32) -> Option<&[f32]> {
    let header = parse_sidecar_header(bytes)?;
    let frame_count = usize::try_from(header.frame_count).ok()?;
    let bins = usize::try_from(header.bin_count).ok()?;
    let start = std::mem::size_of::<AudioSpectralSidecarHeader>();
    let end = start.checked_add(spectral_plane_bytes(frame_count, bins)?)?;
    spectral_frame_view(bytes.get(start..end)?, frame_index, frame_count, bins)
}

// All reader extents are checked before slicing; borrowed floats require alignment.
#[inline]
fn spectral_plane_bytes(frame_count: usize, width: usize) -> Option<usize> {
    frame_count
        .checked_mul(width)?
        .checked_mul(std::mem::size_of::<f32>())
}

#[inline]
fn spectral_frame_view(
    plane: &[u8],
    frame_index: u32,
    frame_count: usize,
    width: usize,
) -> Option<&[f32]> {
    let frame_index = usize::try_from(frame_index).ok()?;
    if frame_index >= frame_count {
        return None;
    }
    let frame_bytes = spectral_plane_bytes(1, width)?;
    let start = frame_index.checked_mul(frame_bytes)?;
    let end = start.checked_add(frame_bytes)?;
    bytemuck::try_cast_slice(plane.get(start..end)?).ok()
}

/// Copy one sidecar frame into a fixed preview bin array (hot U3 path, zero-heap).
#[inline]
pub fn copy_sidecar_frame_to_preview_bins(
    bytes: &[u8],
    frame_index: u32,
    out: &mut [f32; SPECTRAL_PREVIEW_BINS],
) -> bool {
    let Some(frame) = sidecar_frame_view(bytes, frame_index) else {
        return false;
    };
    let n = frame.len().min(SPECTRAL_PREVIEW_BINS);
    out[..n].copy_from_slice(&frame[..n]);
    for slot in out.iter_mut().skip(n) {
        *slot = 0.0;
    }
    true
}

// ----------------------------------------------------------------------------
// Q4AU-v2 sidecar planes: mel + MFCC appended after the unchanged v1 plane-0.
// ----------------------------------------------------------------------------

/// Magic for the v2 sub-header that precedes the mel/MFCC planes ("Q4M2").
pub const SPECTRAL_V2_SUBHEADER_MAGIC: u32 = 0x324D_3451;

/// Fixed 12-byte sub-header introducing the appended v2 planes. Sits immediately
/// after plane-0 (`header + frame_count × bin_count` f32); followed by the mel
/// plane (`frame_count × n_mel` f32) then the MFCC plane (`frame_count × n_mfcc`
/// f32). All f32, row-major by frame.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SpectralV2SubHeader {
    pub magic: u32,
    pub n_mel: u32,
    pub n_mfcc: u32,
}

impl SpectralV2SubHeader {
    /// True when the `"Q4M2"` magic matches and both plane widths are
    /// non-zero.
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.magic == SPECTRAL_V2_SUBHEADER_MAGIC && self.n_mel > 0 && self.n_mfcc > 0
    }
}

/// Byte offset of the v2 sub-header (end of plane-0). `None` unless the header is
/// a valid v2 header and plane-0 fits within `bytes`.
#[inline]
fn v2_subheader_offset(bytes: &[u8]) -> Option<(AudioSpectralSidecarHeader, usize)> {
    let header = parse_sidecar_header(bytes)?;
    if header.version != AudioSpectralSidecarHeader::VERSION_V2 {
        return None;
    }
    let header_bytes = std::mem::size_of::<AudioSpectralSidecarHeader>();
    let plane0_bytes = spectral_plane_bytes(
        usize::try_from(header.frame_count).ok()?,
        usize::try_from(header.bin_count).ok()?,
    )?;
    let plane0_end = header_bytes.checked_add(plane0_bytes)?;
    if bytes.len() < plane0_end.checked_add(std::mem::size_of::<SpectralV2SubHeader>())? {
        return None;
    }
    Some((header, plane0_end))
}

/// Parse the v2 sub-header from a v2 sidecar (validates magic and counts).
#[inline]
pub fn parse_v2_subheader(bytes: &[u8]) -> Option<SpectralV2SubHeader> {
    let (_, off) = v2_subheader_offset(bytes)?;
    let end = off.checked_add(std::mem::size_of::<SpectralV2SubHeader>())?;
    let sub = bytemuck::pod_read_unaligned::<SpectralV2SubHeader>(bytes.get(off..end)?);
    sub.is_valid().then_some(sub)
}

/// Validate both declared feature planes before exposing a borrowed frame.
#[inline]
fn v2_feature_planes(
    bytes: &[u8],
) -> Option<(
    AudioSpectralSidecarHeader,
    SpectralV2SubHeader,
    &[u8],
    &[u8],
)> {
    let (header, sub_off) = v2_subheader_offset(bytes)?;
    let sub = parse_v2_subheader(bytes)?;
    let frames = usize::try_from(header.frame_count).ok()?;
    let mel_bytes = spectral_plane_bytes(frames, usize::try_from(sub.n_mel).ok()?)?;
    let mfcc_bytes = spectral_plane_bytes(frames, usize::try_from(sub.n_mfcc).ok()?)?;
    let mel_start = sub_off.checked_add(std::mem::size_of::<SpectralV2SubHeader>())?;
    let mfcc_start = mel_start.checked_add(mel_bytes)?;
    let end = mfcc_start.checked_add(mfcc_bytes)?;
    Some((
        header,
        sub,
        bytes.get(mel_start..mfcc_start)?,
        bytes.get(mfcc_start..end)?,
    ))
}

/// Mel band vector for `frame_index` from a v2 sidecar (`n_mel` f32), or `None`
/// if the file is not a valid v2 sidecar or the index/planes are out of range.
#[inline]
pub fn sidecar_mel_frame_view(bytes: &[u8], frame_index: u32) -> Option<&[f32]> {
    let (header, sub, mel, _) = v2_feature_planes(bytes)?;
    spectral_frame_view(
        mel,
        frame_index,
        usize::try_from(header.frame_count).ok()?,
        usize::try_from(sub.n_mel).ok()?,
    )
}

/// MFCC coefficient vector for `frame_index` from a v2 sidecar (`n_mfcc` f32), or
/// `None` if the file is not a valid v2 sidecar or the index/planes are out of range.
#[inline]
pub fn sidecar_mfcc_frame_view(bytes: &[u8], frame_index: u32) -> Option<&[f32]> {
    let (header, sub, _, mfcc) = v2_feature_planes(bytes)?;
    spectral_frame_view(
        mfcc,
        frame_index,
        usize::try_from(header.frame_count).ok()?,
        usize::try_from(sub.n_mfcc).ok()?,
    )
}

/// Total byte size of a Q4AU-v2 sidecar with the given geometry.
/// Returns `usize::MAX` if the extent is not representable.
#[inline]
pub fn v2_sidecar_size(frame_count: usize, bin_count: usize, n_mel: usize, n_mfcc: usize) -> usize {
    checked_v2_sidecar_size(frame_count, bin_count, n_mel, n_mfcc).unwrap_or(usize::MAX)
}

/// Checked byte size of all v2 planes; `None` when any extent overflows.
#[inline]
pub fn checked_v2_sidecar_size(
    frame_count: usize,
    bin_count: usize,
    n_mel: usize,
    n_mfcc: usize,
) -> Option<usize> {
    std::mem::size_of::<AudioSpectralSidecarHeader>()
        .checked_add(spectral_plane_bytes(frame_count, bin_count)?)?
        .checked_add(std::mem::size_of::<SpectralV2SubHeader>())?
        .checked_add(spectral_plane_bytes(frame_count, n_mel)?)?
        .checked_add(spectral_plane_bytes(frame_count, n_mfcc)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_header_size_and_magic() {
        assert_eq!(std::mem::size_of::<AudioSpectralSidecarHeader>(), 20);
        let h = AudioSpectralSidecarHeader::empty();
        assert_eq!(h.magic, SPECTRAL_SIDECAR_MAGIC);
    }

    #[test]
    fn preview_bins_len_fixed() {
        let t = Tensor10D::new(0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0);
        let bins = preview_bins_from_tensor(&t);
        assert_eq!(bins.len(), SPECTRAL_PREVIEW_BINS);
        assert!(bins[0] > 0.0);
        assert!(bins[63] > 0.0);
    }

    #[test]
    fn parse_header_rejects_short_slice() {
        assert!(parse_sidecar_header(&[0u8; 8]).is_none());
    }

    #[test]
    fn parse_header_accepts_valid() {
        let h = AudioSpectralSidecarHeader {
            magic: SPECTRAL_SIDECAR_MAGIC,
            version: 1,
            _pad: 0,
            bin_count: 64,
            frame_count: 100,
            sample_rate: 48_000,
        };
        let bytes = bytemuck::bytes_of(&h);
        let parsed = parse_sidecar_header(bytes).expect("valid header");
        assert_eq!(parsed.bin_count, 64);
        assert_eq!(parsed.payload_bytes(), 64 * 100 * 4);
    }

    #[test]
    fn v2_subheader_size_is_12() {
        assert_eq!(std::mem::size_of::<SpectralV2SubHeader>(), 12);
    }

    #[test]
    fn v1_header_still_valid_after_widening() {
        // A pure v1 header (version == 1) must still parse after is_valid widened.
        let h = AudioSpectralSidecarHeader {
            magic: SPECTRAL_SIDECAR_MAGIC,
            version: AudioSpectralSidecarHeader::VERSION,
            _pad: SIDECAR_KIND_STFT,
            bin_count: 64,
            frame_count: 4,
            sample_rate: 48_000,
        };
        let mut buf = vec![0u8; std::mem::size_of::<AudioSpectralSidecarHeader>() + 64 * 4 * 4];
        buf[..std::mem::size_of::<AudioSpectralSidecarHeader>()]
            .copy_from_slice(bytemuck::bytes_of(&h));
        // Put a marker in frame 2 so the frame view is observably correct.
        let po = std::mem::size_of::<AudioSpectralSidecarHeader>();
        let f2 = po + 2 * 64 * 4;
        buf[f2..f2 + 4].copy_from_slice(&7.5f32.to_le_bytes());
        let parsed = parse_sidecar_header(&buf).expect("v1 still valid");
        assert_eq!(parsed.version, 1);
        let frame = sidecar_frame_view(&buf, 2).expect("frame 2");
        assert_eq!(frame.len(), 64);
        assert_eq!(frame[0], 7.5);
        // A v1 file has no v2 planes.
        assert!(parse_v2_subheader(&buf).is_none());
        assert!(sidecar_mel_frame_view(&buf, 0).is_none());
    }
}

#[cfg(test)]
#[path = "audio_spectral_sheet_view_tests.rs"]
mod view_tests;
