//! Section 19 (`IMPO`): Directional Octahedral Impostor Atlas for `.10d` Living Containers.
//!
//! Provides the runtime data container and projection mathematics for Tier 3 rendering
//! (Screen-Space Radius: 8–64 px). At this distance, drawing full geometry or even dense meshlets
//! triggers the GPU 2x2 quad-overdraw penalty. An octahedral impostor replaces the entire geometry
//! with a single camera-facing quad (2 triangles) that samples an offline-baked atlas of directional
//! views.
//!
//! # Mathematical Foundations
//!
//! 1. **Hemi-Octahedral Projection**: Maps upper-hemisphere directional rays $V \in S^2$ ($z \ge 0$)
//!    onto a unit square UV coordinate $[0, 1]^2$:
//!    $$u = \frac{x}{2(|x| + |y| + z)} + 0.5, \quad v = \frac{y}{2(|x| + |y| + z)} + 0.5$$
//!    This provides uniform solid-angle texel distribution with minimal distortion compared to
//!    equirectangular maps.
//!
//! 2. **Barycentric View Interpolation**: At runtime, a camera view vector falls between grid cells.
//!    The runtime determines the 3 closest discrete camera angle viewpoints on the octahedral grid
//!    and blends them with barycentric weights, providing parallax-free rotation without popping.
//!
//! 3. **Packed Channels**:
//!    - Slice 0: Albedo RGB + Radial Depth A (for depth-buffer reconstruction and soft intersections).
//!    - Slice 1: Octahedral normal map + Metallic/Roughness.

use bytemuck::{Pod, Zeroable};

use crate::container_10d::crc32c::crc32c;

pub const IMPOSTOR_SECTION_VERSION: u16 = 1;
pub const IMPOSTOR_SECTION_VERSION_V2: u16 = 2;
pub const IMPOSTOR_MINI_HEADER_SIZE: usize = 64;
pub const IMPOSTOR_V2_HEADER_SIZE: usize = 128;
pub const IMPOSTOR_PLANE_DESCRIPTOR_V2_SIZE: usize = 32;
pub const QAP_IMPOSTOR_PLANE_ALIGN: usize = 64;
pub const MAX_IMPOSTOR_PLANES_V2: usize = 16;
pub const MAGIC_IMPO: [u8; 4] = *b"IMPO";

pub const FLAG_HEMI_OCTAHEDRAL: u16 = 1 << 0;
pub const FLAG_DEPTH_IN_ALPHA: u16 = 1 << 1;
pub const FLAG_OCT32_NORMALS: u16 = 1 << 2;
pub const FLAG_PBR_METALLIC_ROUGHNESS: u16 = 1 << 3;

pub const IMPOSTOR_PLANE_FLAG_NONE: u16 = 0;
pub const IMPOSTOR_PLANE_FLAG_SPLIT_8B: u16 = 1 << 0;
pub const IMPOSTOR_PLANE_FLAG_SPLIT_16B: u16 = 1 << 1;
pub const IMPOSTOR_PLANE_FLAG_ZSTD: u16 = 1 << 2;
pub const IMPOSTOR_PLANE_FLAG_DEFLATE: u16 = 1 << 3;
pub const KNOWN_IMPOSTOR_PLANE_FLAGS: u16 = IMPOSTOR_PLANE_FLAG_SPLIT_8B
    | IMPOSTOR_PLANE_FLAG_SPLIT_16B
    | IMPOSTOR_PLANE_FLAG_ZSTD
    | IMPOSTOR_PLANE_FLAG_DEFLATE;

/// 64-byte POD header encoding octahedral impostor atlas in SectionType::ImpostorAtlas (19).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ImpostorAtlasMiniHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub flags: u16,
    /// Grid dimension along one axis (e.g., 8 for an 8x8 grid = 64 views, 16 for 16x16 = 256 views).
    pub grid_dimension: u16,
    /// Resolution in texels per view (e.g., 64 for 64x64 or 128 for 128x128).
    pub view_resolution: u16,
    /// Local-space bounding sphere center.
    pub sphere_center: [f32; 3],
    /// Local-space bounding sphere radius.
    pub sphere_radius: f32,
    /// Total byte length of the texture payload following this header.
    pub atlas_byte_size: u32,
    /// 0 = RGBA8_UNORM, 1 = BC7, 2 = ASTC_4x4.
    pub channel_format: u8,
    pub reserved: [u8; 31],
}
const _: [(); IMPOSTOR_MINI_HEADER_SIZE] = [(); core::mem::size_of::<ImpostorAtlasMiniHeader>()];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImpostorSectionError {
    PayloadTooShort { need: usize, have: usize },
    BadMagic([u8; 4]),
    UnsupportedVersion(u16),
    BufferTooSmall { need: usize, have: usize },
    InvalidGridDimension(u16),
    PayloadLengthMismatch { declared: usize, actual: usize },
    TooManyPlanes { count: usize, max: usize },
    InvalidPlaneKind(u8),
    InvalidBlockCodec(u8),
    InvalidPlaneScale { index: usize, num: u16, den: u16 },
    UnknownPlaneFlags { index: usize, flags: u16 },
    PlaneUnaligned { index: usize, offset: u32 },
    PlaneOverlap { index: usize, offset: u32, min_offset: usize },
    PlaneOutOfBounds { index: usize, offset: u32, len: u32, total: usize },
    PlaneCrcMismatch { index: usize, expected: u32, actual: u32 },
    NonFiniteFloat,
    SizeOverflow,
    InvalidBlockSize(usize),
    CompressionFailed,
}

impl std::fmt::Display for ImpostorSectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PayloadTooShort { need, have } => {
                write!(
                    f,
                    "impostor section payload too short: have {have}, need {need}"
                )
            }
            Self::BadMagic(m) => write!(f, "bad impostor section magic: {m:?}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported impostor section version {v}"),
            Self::BufferTooSmall { need, have } => {
                write!(f, "buffer too small: have {have}, need {need}")
            }
            Self::InvalidGridDimension(d) => write!(f, "invalid impostor grid dimension: {d}"),
            Self::PayloadLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "impostor payload length mismatch: declared {declared}, actual {actual}"
                )
            }
            Self::TooManyPlanes { count, max } => {
                write!(f, "too many impostor planes: {count} > {max}")
            }
            Self::InvalidPlaneKind(k) => write!(f, "invalid impostor plane kind: {k}"),
            Self::InvalidBlockCodec(c) => write!(f, "invalid impostor block codec: {c}"),
            Self::InvalidPlaneScale { index, num, den } => {
                write!(f, "invalid scale {num}/{den} on impostor plane {index}")
            }
            Self::UnknownPlaneFlags { index, flags } => {
                write!(f, "unknown flags {flags:#06x} on impostor plane {index}")
            }
            Self::PlaneUnaligned { index, offset } => {
                write!(
                    f,
                    "impostor plane {index} offset {offset} is not {QAP_IMPOSTOR_PLANE_ALIGN}-byte aligned"
                )
            }
            Self::PlaneOverlap { index, offset, min_offset } => {
                write!(
                    f,
                    "impostor plane {index} offset {offset} overlaps prior data ending at {min_offset}"
                )
            }
            Self::PlaneOutOfBounds { index, offset, len, total } => {
                write!(
                    f,
                    "impostor plane {index} [{offset}..+{len}] exceeds section length {total}"
                )
            }
            Self::PlaneCrcMismatch { index, expected, actual } => {
                write!(
                    f,
                    "impostor plane {index} CRC-32C mismatch: expected {expected:#010x}, actual {actual:#010x}"
                )
            }
            Self::NonFiniteFloat => write!(f, "non-finite float in impostor v2 header"),
            Self::SizeOverflow => write!(f, "arithmetic overflow in impostor section layout"),
            Self::InvalidBlockSize(sz) => {
                write!(f, "invalid GPU compressed block size {sz} (expected 8 or 16)")
            }
            Self::CompressionFailed => write!(f, "impostor plane compression or decompression failed"),
        }
    }
}

impl std::error::Error for ImpostorSectionError {}

/// Encode impostor header and binary atlas payload into caller-supplied buffer. Zero heap.
pub fn encode_impostor_section(
    header: &ImpostorAtlasMiniHeader,
    payload: &[u8],
    out: &mut [u8],
) -> Result<usize, ImpostorSectionError> {
    let total_len = IMPOSTOR_MINI_HEADER_SIZE + payload.len();
    if out.len() < total_len {
        return Err(ImpostorSectionError::BufferTooSmall {
            need: total_len,
            have: out.len(),
        });
    }
    let header_bytes = bytemuck::bytes_of(header);
    out[..IMPOSTOR_MINI_HEADER_SIZE].copy_from_slice(header_bytes);
    out[IMPOSTOR_MINI_HEADER_SIZE..total_len].copy_from_slice(payload);
    Ok(total_len)
}

/// Decode impostor header and extract zero-copy slice of atlas payload. Zero heap.
pub fn decode_impostor_section<'a>(
    payload: &'a [u8],
) -> Result<(ImpostorAtlasMiniHeader, &'a [u8]), ImpostorSectionError> {
    if payload.len() < IMPOSTOR_MINI_HEADER_SIZE {
        return Err(ImpostorSectionError::PayloadTooShort {
            need: IMPOSTOR_MINI_HEADER_SIZE,
            have: payload.len(),
        });
    }
    let header: ImpostorAtlasMiniHeader =
        bytemuck::pod_read_unaligned(&payload[..IMPOSTOR_MINI_HEADER_SIZE]);
    if header.magic != MAGIC_IMPO {
        return Err(ImpostorSectionError::BadMagic(header.magic));
    }
    if header.version != IMPOSTOR_SECTION_VERSION {
        return Err(ImpostorSectionError::UnsupportedVersion(header.version));
    }
    if header.grid_dimension == 0 || header.grid_dimension > 64 {
        return Err(ImpostorSectionError::InvalidGridDimension(
            header.grid_dimension,
        ));
    }
    let data_len = payload.len() - IMPOSTOR_MINI_HEADER_SIZE;
    if header.atlas_byte_size as usize != data_len {
        return Err(ImpostorSectionError::PayloadLengthMismatch {
            declared: header.atlas_byte_size as usize,
            actual: data_len,
        });
    }
    Ok((header, &payload[IMPOSTOR_MINI_HEADER_SIZE..]))
}

// ───────────────────────────────────────────────────────────────────────────
//  Hemi-Octahedral Projection Mathematics (Zero-Heap Hot-Path Helpers)
// ───────────────────────────────────────────────────────────────────────────

/// Project a normalized 3D direction vector $V = (x, y, z)$ on the upper hemisphere
/// ($z \ge 0$) onto 2D octahedral UV coordinates $[0.0, 1.0]^2$.
#[inline]
pub fn hemi_octahedral_encode(dir: [f32; 3]) -> [f32; 2] {
    let l1_norm = dir[0].abs() + dir[1].abs() + dir[2].max(0.0);
    if l1_norm < 1e-7 {
        return [0.5, 0.5];
    }
    let inv_l1 = 1.0 / l1_norm;
    let u = (dir[0] - dir[1]) * inv_l1 * 0.5 + 0.5;
    let v = (dir[0] + dir[1]) * inv_l1 * 0.5 + 0.5;
    [u.clamp(0.0, 1.0), v.clamp(0.0, 1.0)]
}

/// Unproject 2D octahedral UV coordinates $[0.0, 1.0]^2$ back to a normalized
/// 3D directional vector on the upper hemisphere.
#[inline]
pub fn hemi_octahedral_decode(uv: [f32; 2]) -> [f32; 3] {
    // Map UV from [0, 1] to [-1, 1]
    let u = uv[0] * 2.0 - 1.0;
    let v = uv[1] * 2.0 - 1.0;
    let x = (u + v) * 0.5;
    let y = (v - u) * 0.5;
    let z = 1.0 - x.abs() - y.abs();
    let len = (x * x + y * y + z * z).sqrt();
    if len < 1e-7 {
        [0.0, 0.0, 1.0]
    } else {
        [x / len, y / len, (z / len).max(0.0)]
    }
}

/// Viewpoint blending information for smooth camera interpolation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImpostorBlendSample {
    /// 3 nearest view grid indices (row * grid_dimension + col).
    pub view_indices: [u16; 3],
    /// Barycentric weights summing to 1.0.
    pub weights: [f32; 3],
}

/// Calculate the 3 closest discrete camera viewpoints on the octahedral grid and their
/// barycentric blending weights.
pub fn sample_impostor_blend_weights(view_dir: [f32; 3], grid_dim: u16) -> ImpostorBlendSample {
    if grid_dim < 2 {
        return ImpostorBlendSample {
            view_indices: [0, 0, 0],
            weights: [1.0, 0.0, 0.0],
        };
    }
    let uv = hemi_octahedral_encode(view_dir);
    let n = (grid_dim - 1) as f32;
    let gx = (uv[0] * n).clamp(0.0, n);
    let gy = (uv[1] * n).clamp(0.0, n);

    let x0 = gx.floor() as u16;
    let y0 = gy.floor() as u16;
    let x1 = (x0 + 1).min(grid_dim - 1);
    let y1 = (y0 + 1).min(grid_dim - 1);

    let fx = gx - x0 as f32;
    let fy = gy - y0 as f32;

    let idx00 = y0 * grid_dim + x0;
    let idx10 = y0 * grid_dim + x1;
    let idx01 = y1 * grid_dim + x0;
    let idx11 = y1 * grid_dim + x1;

    // Split quad into two triangles along diagonal
    if fx + fy <= 1.0 {
        ImpostorBlendSample {
            view_indices: [idx00, idx10, idx01],
            weights: [1.0 - fx - fy, fx, fy],
        }
    } else {
        ImpostorBlendSample {
            view_indices: [idx11, idx10, idx01],
            weights: [fx + fy - 1.0, 1.0 - fy, 1.0 - fx],
        }
    }
}

// ───────────────────────────────────────────────────────────────────────────
//  IMPO v2: 64-Byte QAP_ENTRY_ALIGN Plane-Split Impostor Section
// ───────────────────────────────────────────────────────────────────────────

/// Semantic / optical plane role inside an `ImpostorSectionV2` (`IMPO` v2).
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImpostorPlaneKind {
    G0DepthCoverage = 0,
    G1OctNormalRoughness = 1,
    G2DirectionalVisAo = 2,
    E0VisibleSpectralBasis = 3,
    E1BioOpticalUvNirSwirLwir = 4,
    E2PolarimetricRf = 5,
}

impl ImpostorPlaneKind {
    #[inline]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::G0DepthCoverage),
            1 => Some(Self::G1OctNormalRoughness),
            2 => Some(Self::G2DirectionalVisAo),
            3 => Some(Self::E0VisibleSpectralBasis),
            4 => Some(Self::E1BioOpticalUvNirSwirLwir),
            5 => Some(Self::E2PolarimetricRf),
            _ => None,
        }
    }

    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// GPU texture block or raw texel encoding carried by an `ImpostorPlaneDescriptorV2`.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImpostorBlockCodec {
    RawRgba8 = 0,
    Bc3RgbaUnorm = 1,
    Bc5RgUnorm = 2,
    Bc7RgbaUnorm = 3,
    Etc2Rgba8Unorm = 4,
    EacRg11Unorm = 5,
}

impl ImpostorBlockCodec {
    #[inline]
    pub const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            0 => Some(Self::RawRgba8),
            1 => Some(Self::Bc3RgbaUnorm),
            2 => Some(Self::Bc5RgUnorm),
            3 => Some(Self::Bc7RgbaUnorm),
            4 => Some(Self::Etc2Rgba8Unorm),
            5 => Some(Self::EacRg11Unorm),
            _ => None,
        }
    }

    #[inline]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Compressed 4x4 block size in bytes, or `None` for uncompressed `RawRgba8`.
    #[inline]
    pub const fn block_byte_size(self) -> Option<usize> {
        match self {
            Self::RawRgba8 => None,
            Self::Bc3RgbaUnorm
            | Self::Bc5RgUnorm
            | Self::Bc7RgbaUnorm
            | Self::Etc2Rgba8Unorm
            | Self::EacRg11Unorm => Some(16),
        }
    }
}

/// 32-byte POD descriptor for one 64-byte-aligned plane inside `ImpostorSectionV2`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Pod, Zeroable)]
pub struct ImpostorPlaneDescriptorV2 {
    pub plane_kind: u8,
    pub codec: u8,
    pub res_scale_num: u16,
    pub res_scale_den: u16,
    pub plane_split_flags: u16,
    pub aligned_offset_u32: u32,
    pub byte_len_u32: u32,
    pub uncompressed_len_u32: u32,
    pub plane_crc32c: u32,
    pub reserved: [u8; 8],
}

const _: () = assert!(
    core::mem::size_of::<ImpostorPlaneDescriptorV2>() == IMPOSTOR_PLANE_DESCRIPTOR_V2_SIZE
);

/// 128-byte (`2 * 64`) POD header for `ImpostorSectionV2` (`IMPO` v2).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ImpostorSectionV2Header {
    pub magic: [u8; 4],
    pub version: u16,
    pub flags: u16,
    pub crop_wh: [u16; 2],
    pub grid_dim: u16,
    pub view_resolution: u16,
    pub sphere_center: [f32; 3],
    pub sphere_radius: f32,
    pub wind_trunk_stiffness: f32,
    pub wind_phase_height: f32,
    pub total_payload_bytes: u32,
    pub epistemic_class: u8,
    pub band_validity_mask: u8,
    pub plane_count: u8,
    pub reserved_u8: u8,
    pub emf_companion_blake3: [u8; 32],
    pub reserved: [u8; 48],
}

const _: () = assert!(core::mem::size_of::<ImpostorSectionV2Header>() == IMPOSTOR_V2_HEADER_SIZE);

impl Default for ImpostorSectionV2Header {
    fn default() -> Self {
        Self {
            magic: MAGIC_IMPO,
            version: IMPOSTOR_SECTION_VERSION_V2,
            flags: FLAG_HEMI_OCTAHEDRAL | FLAG_DEPTH_IN_ALPHA,
            crop_wh: [64, 64],
            grid_dim: 12,
            view_resolution: 64,
            sphere_center: [0.0; 3],
            sphere_radius: 1.0,
            wind_trunk_stiffness: 1.0,
            wind_phase_height: 0.0,
            total_payload_bytes: 0,
            epistemic_class: 0,
            band_validity_mask: 0,
            plane_count: 0,
            reserved_u8: 0,
            emf_companion_blake3: [0u8; 32],
            reserved: [0u8; 48],
        }
    }
}

/// Caller input descriptor + borrowed byte slice for [`encode_impostor_section_v2`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImpostorPlaneInputV2<'a> {
    pub plane_kind: ImpostorPlaneKind,
    pub codec: ImpostorBlockCodec,
    pub res_scale_num: u16,
    pub res_scale_den: u16,
    pub plane_split_flags: u16,
    pub uncompressed_len_u32: u32,
    pub bytes: &'a [u8],
}

/// Round `offset` up to the next `QAP_IMPOSTOR_PLANE_ALIGN` (64-byte) boundary.
#[inline]
pub const fn align_up_impostor_64(offset: usize) -> Option<usize> {
    let mask = QAP_IMPOSTOR_PLANE_ALIGN - 1;
    match offset.checked_add(mask) {
        Some(v) => Some(v & !mask),
        None => None,
    }
}

/// Return `true` when `slice`'s base pointer is 64-byte aligned for direct GPU staging.
#[inline]
pub fn is_impostor_plane_64b_aligned(slice: &[u8]) -> bool {
    (slice.as_ptr() as usize) % QAP_IMPOSTOR_PLANE_ALIGN == 0
}

fn validate_v2_header_fields(header: &ImpostorSectionV2Header) -> Result<(), ImpostorSectionError> {
    if header.magic != MAGIC_IMPO {
        return Err(ImpostorSectionError::BadMagic(header.magic));
    }
    if header.version != IMPOSTOR_SECTION_VERSION_V2 {
        return Err(ImpostorSectionError::UnsupportedVersion(header.version));
    }
    if header.grid_dim == 0 || header.grid_dim > 64 {
        return Err(ImpostorSectionError::InvalidGridDimension(header.grid_dim));
    }
    if header.sphere_center.iter().any(|v| !v.is_finite())
        || !header.sphere_radius.is_finite()
        || header.sphere_radius < 0.0
        || !header.wind_trunk_stiffness.is_finite()
        || !header.wind_phase_height.is_finite()
    {
        return Err(ImpostorSectionError::NonFiniteFloat);
    }
    Ok(())
}

/// Compute exact byte length of an `ImpostorSectionV2` payload with 64-byte padded planes.
pub fn impostor_v2_encoded_len(
    planes: &[ImpostorPlaneInputV2<'_>],
) -> Result<usize, ImpostorSectionError> {
    if planes.len() > MAX_IMPOSTOR_PLANES_V2 {
        return Err(ImpostorSectionError::TooManyPlanes {
            count: planes.len(),
            max: MAX_IMPOSTOR_PLANES_V2,
        });
    }
    let table_end = IMPOSTOR_V2_HEADER_SIZE
        .checked_add(
            planes
                .len()
                .checked_mul(IMPOSTOR_PLANE_DESCRIPTOR_V2_SIZE)
                .ok_or(ImpostorSectionError::SizeOverflow)?,
        )
        .ok_or(ImpostorSectionError::SizeOverflow)?;
    let mut cursor = table_end;
    for (index, plane) in planes.iter().enumerate() {
        if plane.res_scale_num == 0 || plane.res_scale_den == 0 {
            return Err(ImpostorSectionError::InvalidPlaneScale {
                index,
                num: plane.res_scale_num,
                den: plane.res_scale_den,
            });
        }
        if plane.plane_split_flags & !KNOWN_IMPOSTOR_PLANE_FLAGS != 0 {
            return Err(ImpostorSectionError::UnknownPlaneFlags {
                index,
                flags: plane.plane_split_flags,
            });
        }
        let aligned = align_up_impostor_64(cursor).ok_or(ImpostorSectionError::SizeOverflow)?;
        if u32::try_from(aligned).is_err() || u32::try_from(plane.bytes.len()).is_err() {
            return Err(ImpostorSectionError::SizeOverflow);
        }
        cursor = aligned
            .checked_add(plane.bytes.len())
            .ok_or(ImpostorSectionError::SizeOverflow)?;
    }
    let total_payload = cursor - IMPOSTOR_V2_HEADER_SIZE;
    if u32::try_from(total_payload).is_err() {
        return Err(ImpostorSectionError::SizeOverflow);
    }
    Ok(cursor)
}

/// Encode `ImpostorSectionV2Header`, descriptor table, and 64-byte-aligned planes into `out`.
/// Zero heap allocation.
pub fn encode_impostor_section_v2(
    header: &ImpostorSectionV2Header,
    planes: &[ImpostorPlaneInputV2<'_>],
    out: &mut [u8],
) -> Result<usize, ImpostorSectionError> {
    validate_v2_header_fields(header)?;
    let total_len = impostor_v2_encoded_len(planes)?;
    if out.len() < total_len {
        return Err(ImpostorSectionError::BufferTooSmall {
            need: total_len,
            have: out.len(),
        });
    }
    out[..total_len].fill(0);

    let mut sealed_header = *header;
    sealed_header.plane_count = planes.len() as u8;
    sealed_header.total_payload_bytes = (total_len - IMPOSTOR_V2_HEADER_SIZE) as u32;
    out[..IMPOSTOR_V2_HEADER_SIZE].copy_from_slice(bytemuck::bytes_of(&sealed_header));

    let mut cursor = IMPOSTOR_V2_HEADER_SIZE + planes.len() * IMPOSTOR_PLANE_DESCRIPTOR_V2_SIZE;
    for (index, plane) in planes.iter().enumerate() {
        let aligned = align_up_impostor_64(cursor).ok_or(ImpostorSectionError::SizeOverflow)?;
        let plane_len = plane.bytes.len();
        let desc = ImpostorPlaneDescriptorV2 {
            plane_kind: plane.plane_kind as u8,
            codec: plane.codec as u8,
            res_scale_num: plane.res_scale_num,
            res_scale_den: plane.res_scale_den,
            plane_split_flags: plane.plane_split_flags,
            aligned_offset_u32: aligned as u32,
            byte_len_u32: plane_len as u32,
            uncompressed_len_u32: plane.uncompressed_len_u32,
            plane_crc32c: crc32c(plane.bytes),
            reserved: [0u8; 8],
        };
        let desc_off = IMPOSTOR_V2_HEADER_SIZE + index * IMPOSTOR_PLANE_DESCRIPTOR_V2_SIZE;
        out[desc_off..desc_off + IMPOSTOR_PLANE_DESCRIPTOR_V2_SIZE]
            .copy_from_slice(bytemuck::bytes_of(&desc));
        out[aligned..aligned + plane_len].copy_from_slice(plane.bytes);
        cursor = aligned + plane_len;
    }

    Ok(total_len)
}

/// Decode and verify an `ImpostorSectionV2` payload into caller-owned descriptor storage.
/// Verifies 64-byte alignment (`aligned_offset_u32 % 64 == 0`), bounds, non-overlap, and
/// per-plane CRC-32C. Zero heap allocation.
pub fn decode_impostor_section_v2(
    payload: &[u8],
    descriptors_out: &mut [ImpostorPlaneDescriptorV2],
) -> Result<(ImpostorSectionV2Header, usize), ImpostorSectionError> {
    if payload.len() < IMPOSTOR_V2_HEADER_SIZE {
        return Err(ImpostorSectionError::PayloadTooShort {
            need: IMPOSTOR_V2_HEADER_SIZE,
            have: payload.len(),
        });
    }
    let header: ImpostorSectionV2Header =
        bytemuck::pod_read_unaligned(&payload[..IMPOSTOR_V2_HEADER_SIZE]);
    validate_v2_header_fields(&header)?;

    let plane_count = header.plane_count as usize;
    if plane_count > MAX_IMPOSTOR_PLANES_V2 {
        return Err(ImpostorSectionError::TooManyPlanes {
            count: plane_count,
            max: MAX_IMPOSTOR_PLANES_V2,
        });
    }
    let declared_payload = header.total_payload_bytes as usize;
    let actual_payload = payload.len() - IMPOSTOR_V2_HEADER_SIZE;
    if declared_payload != actual_payload {
        return Err(ImpostorSectionError::PayloadLengthMismatch {
            declared: declared_payload,
            actual: actual_payload,
        });
    }
    let table_end = IMPOSTOR_V2_HEADER_SIZE + plane_count * IMPOSTOR_PLANE_DESCRIPTOR_V2_SIZE;
    if payload.len() < table_end {
        return Err(ImpostorSectionError::PayloadTooShort {
            need: table_end,
            have: payload.len(),
        });
    }
    if descriptors_out.len() < plane_count {
        return Err(ImpostorSectionError::BufferTooSmall {
            need: plane_count,
            have: descriptors_out.len(),
        });
    }

    let mut min_offset = align_up_impostor_64(table_end).ok_or(ImpostorSectionError::SizeOverflow)?;
    for index in 0..plane_count {
        let desc_off = IMPOSTOR_V2_HEADER_SIZE + index * IMPOSTOR_PLANE_DESCRIPTOR_V2_SIZE;
        let desc: ImpostorPlaneDescriptorV2 = bytemuck::pod_read_unaligned(
            &payload[desc_off..desc_off + IMPOSTOR_PLANE_DESCRIPTOR_V2_SIZE],
        );
        if ImpostorPlaneKind::from_u8(desc.plane_kind).is_none() {
            return Err(ImpostorSectionError::InvalidPlaneKind(desc.plane_kind));
        }
        if ImpostorBlockCodec::from_u8(desc.codec).is_none() {
            return Err(ImpostorSectionError::InvalidBlockCodec(desc.codec));
        }
        if desc.res_scale_num == 0 || desc.res_scale_den == 0 {
            return Err(ImpostorSectionError::InvalidPlaneScale {
                index,
                num: desc.res_scale_num,
                den: desc.res_scale_den,
            });
        }
        if desc.plane_split_flags & !KNOWN_IMPOSTOR_PLANE_FLAGS != 0 {
            return Err(ImpostorSectionError::UnknownPlaneFlags {
                index,
                flags: desc.plane_split_flags,
            });
        }
        let offset = desc.aligned_offset_u32 as usize;
        if offset % QAP_IMPOSTOR_PLANE_ALIGN != 0 {
            return Err(ImpostorSectionError::PlaneUnaligned {
                index,
                offset: desc.aligned_offset_u32,
            });
        }
        if offset < min_offset {
            return Err(ImpostorSectionError::PlaneOverlap {
                index,
                offset: desc.aligned_offset_u32,
                min_offset,
            });
        }
        let byte_len = desc.byte_len_u32 as usize;
        let end = offset
            .checked_add(byte_len)
            .ok_or(ImpostorSectionError::SizeOverflow)?;
        if end > payload.len() {
            return Err(ImpostorSectionError::PlaneOutOfBounds {
                index,
                offset: desc.aligned_offset_u32,
                len: desc.byte_len_u32,
                total: payload.len(),
            });
        }
        let actual_crc = crc32c(&payload[offset..end]);
        if actual_crc != desc.plane_crc32c {
            return Err(ImpostorSectionError::PlaneCrcMismatch {
                index,
                expected: desc.plane_crc32c,
                actual: actual_crc,
            });
        }
        min_offset = align_up_impostor_64(end).ok_or(ImpostorSectionError::SizeOverflow)?;
        descriptors_out[index] = desc;
    }

    Ok((header, plane_count))
}

/// Borrow a validated 64-byte-offset-aligned zero-copy slice for one decoded plane.
pub fn impostor_plane_slice_v2<'a>(
    section_payload: &'a [u8],
    desc: &ImpostorPlaneDescriptorV2,
) -> Result<&'a [u8], ImpostorSectionError> {
    let offset = desc.aligned_offset_u32 as usize;
    if offset % QAP_IMPOSTOR_PLANE_ALIGN != 0 {
        return Err(ImpostorSectionError::PlaneUnaligned {
            index: 0,
            offset: desc.aligned_offset_u32,
        });
    }
    let end = offset
        .checked_add(desc.byte_len_u32 as usize)
        .ok_or(ImpostorSectionError::SizeOverflow)?;
    section_payload
        .get(offset..end)
        .ok_or(ImpostorSectionError::PlaneOutOfBounds {
            index: 0,
            offset: desc.aligned_offset_u32,
            len: desc.byte_len_u32,
            total: section_payload.len(),
        })
}

// ───────────────────────────────────────────────────────────────────────────
//  Reversible Endpoint / Selector Plane-Splitting for 8B & 16B GPU Blocks
// ───────────────────────────────────────────────────────────────────────────

const LANE_ORDER_8B: [usize; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
const LANE_ORDER_16B: [usize; 16] = [
    0, 1, 8, 9, 10, 11, 2, 3, 4, 5, 6, 7, 12, 13, 14, 15,
];

/// Reversibly transpose `8`-byte or `16`-byte GPU compressed blocks into homogeneous
/// endpoint-first and selector-second byte-planes for high-ratio lossless compression.
/// Zero heap allocation.
pub fn split_block_planes_8b_16b(
    raw_blocks: &[u8],
    block_bytes: usize,
    out: &mut [u8],
) -> Result<usize, ImpostorSectionError> {
    let lane_order: &[usize] = match block_bytes {
        8 => &LANE_ORDER_8B,
        16 => &LANE_ORDER_16B,
        _ => return Err(ImpostorSectionError::InvalidBlockSize(block_bytes)),
    };
    let len = raw_blocks.len();
    if len % block_bytes != 0 {
        let aligned_len = (len / block_bytes) * block_bytes;
        return Err(ImpostorSectionError::PayloadLengthMismatch {
            declared: aligned_len,
            actual: len,
        });
    }
    if out.len() < len {
        return Err(ImpostorSectionError::BufferTooSmall {
            need: len,
            have: out.len(),
        });
    }
    let block_count = len / block_bytes;
    for (out_lane, &src_byte) in lane_order.iter().enumerate() {
        let plane_dst = &mut out[out_lane * block_count..(out_lane + 1) * block_count];
        for (block_idx, dst_byte) in plane_dst.iter_mut().enumerate() {
            *dst_byte = raw_blocks[block_idx * block_bytes + src_byte];
        }
    }
    Ok(len)
}

/// Invert [`split_block_planes_8b_16b`] losslessly into caller-supplied `out`.
/// Zero heap allocation.
pub fn unsplit_block_planes_8b_16b(
    split_planes: &[u8],
    block_bytes: usize,
    out: &mut [u8],
) -> Result<usize, ImpostorSectionError> {
    let lane_order: &[usize] = match block_bytes {
        8 => &LANE_ORDER_8B,
        16 => &LANE_ORDER_16B,
        _ => return Err(ImpostorSectionError::InvalidBlockSize(block_bytes)),
    };
    let len = split_planes.len();
    if len % block_bytes != 0 {
        let aligned_len = (len / block_bytes) * block_bytes;
        return Err(ImpostorSectionError::PayloadLengthMismatch {
            declared: aligned_len,
            actual: len,
        });
    }
    if out.len() < len {
        return Err(ImpostorSectionError::BufferTooSmall {
            need: len,
            have: out.len(),
        });
    }
    let block_count = len / block_bytes;
    for (in_lane, &dst_byte) in lane_order.iter().enumerate() {
        let plane_src = &split_planes[in_lane * block_count..(in_lane + 1) * block_count];
        for (block_idx, &src_byte) in plane_src.iter().enumerate() {
            out[block_idx * block_bytes + dst_byte] = src_byte;
        }
    }
    Ok(len)
}

/// Plane-split `raw_blocks` (`block_bytes` in `{8, 16}`) and compress with Zstd.
#[cfg(not(target_arch = "wasm32"))]
pub fn compress_split_blocks_zstd(
    raw_blocks: &[u8],
    block_bytes: usize,
    level: i32,
) -> Result<Vec<u8>, ImpostorSectionError> {
    let mut split = vec![0u8; raw_blocks.len()];
    split_block_planes_8b_16b(raw_blocks, block_bytes, &mut split)?;
    zstd::bulk::compress(&split, level).map_err(|_| ImpostorSectionError::CompressionFailed)
}

/// Decompress a Zstd-compressed plane-split block stream and unsplit back into raw GPU blocks.
#[cfg(not(target_arch = "wasm32"))]
pub fn decompress_split_blocks_zstd(
    compressed: &[u8],
    block_bytes: usize,
    uncompressed_len: usize,
) -> Result<Vec<u8>, ImpostorSectionError> {
    if block_bytes != 8 && block_bytes != 16 {
        return Err(ImpostorSectionError::InvalidBlockSize(block_bytes));
    }
    if uncompressed_len % block_bytes != 0 {
        return Err(ImpostorSectionError::PayloadLengthMismatch {
            declared: (uncompressed_len / block_bytes) * block_bytes,
            actual: uncompressed_len,
        });
    }
    let split = zstd::bulk::decompress(compressed, uncompressed_len)
        .map_err(|_| ImpostorSectionError::CompressionFailed)?;
    if split.len() != uncompressed_len {
        return Err(ImpostorSectionError::PayloadLengthMismatch {
            declared: uncompressed_len,
            actual: split.len(),
        });
    }
    let mut out = vec![0u8; uncompressed_len];
    unsplit_block_planes_8b_16b(&split, block_bytes, &mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(C, align(64))]
    struct AlignedBuffer<const N: usize>([u8; N]);

    #[test]
    fn test_impostor_header_roundtrip() {
        let header = ImpostorAtlasMiniHeader {
            magic: MAGIC_IMPO,
            version: IMPOSTOR_SECTION_VERSION,
            flags: FLAG_HEMI_OCTAHEDRAL | FLAG_DEPTH_IN_ALPHA,
            grid_dimension: 16,
            view_resolution: 64,
            sphere_center: [0.0, 1.5, 0.0],
            sphere_radius: 2.2,
            atlas_byte_size: 16,
            channel_format: 0,
            reserved: [0; 31],
        };
        let dummy_payload = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16];
        let mut buffer = [0u8; 128];

        let written = encode_impostor_section(&header, &dummy_payload, &mut buffer).unwrap();
        assert_eq!(written, 64 + 16);

        let (decoded_hdr, decoded_data) = decode_impostor_section(&buffer[..written]).unwrap();
        assert_eq!(decoded_hdr, header);
        assert_eq!(decoded_data, &dummy_payload);
        let mut unaligned = [0u8; 129];
        unaligned[1..1 + written].copy_from_slice(&buffer[..written]);
        assert_eq!(
            decode_impostor_section(&unaligned[1..1 + written])
                .unwrap()
                .0,
            header
        );
    }

    #[test]
    fn test_hemi_octahedral_projection_cardinal() {
        // Up direction (0, 0, 1) should map to center (0.5, 0.5)
        let uv = hemi_octahedral_encode([0.0, 0.0, 1.0]);
        assert!((uv[0] - 0.5).abs() < 1e-4);
        assert!((uv[1] - 0.5).abs() < 1e-4);

        let recovered = hemi_octahedral_decode(uv);
        assert!((recovered[0] - 0.0).abs() < 1e-4);
        assert!((recovered[1] - 0.0).abs() < 1e-4);
        assert!((recovered[2] - 1.0).abs() < 1e-4);
    }

    #[test]
    fn test_barycentric_blend_weights() {
        let sample = sample_impostor_blend_weights([0.0, 0.0, 1.0], 8);
        let sum = sample.weights[0] + sample.weights[1] + sample.weights[2];
        assert!((sum - 1.0).abs() < 1e-5);
    }

    #[test]
    fn test_impostor_v2_64b_alignment_and_zero_copy_decode() {
        assert_eq!(core::mem::size_of::<ImpostorSectionV2Header>(), 128);
        assert_eq!(core::mem::size_of::<ImpostorPlaneDescriptorV2>(), 32);

        let plane0 = [0x11u8; 19]; // Odd non-multiple-of-64 length
        let plane1 = [0x22u8; 73];
        let plane2 = [0x33u8; 128];

        let header = ImpostorSectionV2Header {
            crop_wh: [96, 128],
            grid_dim: 12,
            view_resolution: 128,
            sphere_center: [0.0, 2.5, 0.0],
            sphere_radius: 3.75,
            wind_trunk_stiffness: 0.42,
            wind_phase_height: 1.85,
            epistemic_class: 1,
            band_validity_mask: 0b0011_1111,
            emf_companion_blake3: [0xAB; 32],
            ..ImpostorSectionV2Header::default()
        };
        let inputs = [
            ImpostorPlaneInputV2 {
                plane_kind: ImpostorPlaneKind::G0DepthCoverage,
                codec: ImpostorBlockCodec::EacRg11Unorm,
                res_scale_num: 1,
                res_scale_den: 1,
                plane_split_flags: IMPOSTOR_PLANE_FLAG_SPLIT_16B,
                uncompressed_len_u32: 19,
                bytes: &plane0,
            },
            ImpostorPlaneInputV2 {
                plane_kind: ImpostorPlaneKind::G1OctNormalRoughness,
                codec: ImpostorBlockCodec::Bc5RgUnorm,
                res_scale_num: 1,
                res_scale_den: 2,
                plane_split_flags: IMPOSTOR_PLANE_FLAG_NONE,
                uncompressed_len_u32: 73,
                bytes: &plane1,
            },
            ImpostorPlaneInputV2 {
                plane_kind: ImpostorPlaneKind::E0VisibleSpectralBasis,
                codec: ImpostorBlockCodec::Bc7RgbaUnorm,
                res_scale_num: 1,
                res_scale_den: 1,
                plane_split_flags: IMPOSTOR_PLANE_FLAG_SPLIT_16B | IMPOSTOR_PLANE_FLAG_ZSTD,
                uncompressed_len_u32: 256,
                bytes: &plane2,
            },
        ];

        // 128 header + 3 * 32 descriptors = 224 bytes -> first plane must pad to 256 (% 64 == 0).
        let mut aligned_buf = AlignedBuffer([0u8; 1024]);
        let written = encode_impostor_section_v2(&header, &inputs, &mut aligned_buf.0).unwrap();
        let section_bytes = &aligned_buf.0[..written];

        let mut out_descs = [ImpostorPlaneDescriptorV2::zeroed(); 4];
        let (decoded_hdr, count) =
            decode_impostor_section_v2(section_bytes, &mut out_descs).unwrap();
        assert_eq!(count, 3);
        assert_eq!(decoded_hdr.grid_dim, 12);
        assert_eq!(decoded_hdr.crop_wh, [96, 128]);
        assert_eq!(decoded_hdr.emf_companion_blake3, [0xAB; 32]);
        assert_eq!(decoded_hdr.band_validity_mask, 0b0011_1111);
        assert_eq!(out_descs[0].aligned_offset_u32, 256);

        for (i, expected) in [plane0.as_slice(), &plane1, &plane2].into_iter().enumerate() {
            assert_eq!(
                out_descs[i].aligned_offset_u32 as usize % QAP_IMPOSTOR_PLANE_ALIGN,
                0
            );
            let slice = impostor_plane_slice_v2(section_bytes, &out_descs[i]).unwrap();
            assert!(is_impostor_plane_64b_aligned(slice));
            assert_eq!(slice, expected);
        }

        // Verify unaligned descriptor offset is rejected fail-closed.
        let mut bad_buf = aligned_buf.0[..written].to_vec();
        let bad_offset = 257u32.to_le_bytes();
        let off_pos = IMPOSTOR_V2_HEADER_SIZE + 8;
        bad_buf[off_pos..off_pos + 4].copy_from_slice(&bad_offset);
        assert!(matches!(
            decode_impostor_section_v2(&bad_buf, &mut out_descs),
            Err(ImpostorSectionError::PlaneUnaligned { index: 0, offset: 257 })
        ));
    }

    #[test]
    fn test_split_unsplit_8b_and_16b_lossless() {
        let mut raw_8b = [0u8; 8 * 17];
        for (i, byte) in raw_8b.iter_mut().enumerate() {
            *byte = ((i * 37 + 11) & 0xFF) as u8;
        }
        let mut split_8b = [0u8; 8 * 17];
        let mut recovered_8b = [0u8; 8 * 17];
        assert_eq!(
            split_block_planes_8b_16b(&raw_8b, 8, &mut split_8b).unwrap(),
            raw_8b.len()
        );
        assert_eq!(
            unsplit_block_planes_8b_16b(&split_8b, 8, &mut recovered_8b).unwrap(),
            raw_8b.len()
        );
        assert_eq!(recovered_8b, raw_8b);

        let mut raw_16b = [0u8; 16 * 23];
        for (i, byte) in raw_16b.iter_mut().enumerate() {
            *byte = ((i * 73 + 5) & 0xFF) as u8;
        }
        let mut split_16b = [0u8; 16 * 23];
        let mut recovered_16b = [0u8; 16 * 23];
        assert_eq!(
            split_block_planes_8b_16b(&raw_16b, 16, &mut split_16b).unwrap(),
            raw_16b.len()
        );
        assert_eq!(
            unsplit_block_planes_8b_16b(&split_16b, 16, &mut recovered_16b).unwrap(),
            raw_16b.len()
        );
        assert_eq!(recovered_16b, raw_16b);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn test_foliage_plane_split_zstd_ratio_under_22_percent() {
        // Simulate 64x64 texels = 16x16 = 256 coherent foliage BC3/BC7 16-byte blocks (4096 bytes)
        // plus 256 coherent 8-byte blocks (2048 bytes). Foliage clusters repeat green/olive endpoints
        // and smooth 2-bit/3-bit silhouette selectors across local canopy neighborhoods.
        let num_blocks = 256usize;
        let mut foliage_16b = vec![0u8; num_blocks * 16];
        for b in 0..num_blocks {
            let row = b / 16;
            let col = b % 16;
            let cluster = ((row / 2) * 3 + (col / 2)) % 4;
            let off = b * 16;
            // Alpha endpoints & smooth 3-bit coverage mask
            foliage_16b[off] = 255;
            foliage_16b[off + 1] = if (row + col) % 5 == 0 { 16 } else { 224 };
            let alpha_sel = [0x00, 0x49, 0x92, 0x24, 0x49, 0x92][cluster % 6];
            foliage_16b[off + 2..off + 8].fill(alpha_sel);
            // Color endpoints (coherent Eucalyptus olive-green RGB565)
            foliage_16b[off + 8] = 0x28 + (cluster as u8) * 2;
            foliage_16b[off + 9] = 0x5B;
            foliage_16b[off + 10] = 0x05;
            foliage_16b[off + 11] = 0x3A;
            // 2-bit color selectors
            foliage_16b[off + 12..off + 16].copy_from_slice(&[0x55, 0xAA, 0x55, 0x00]);
        }

        let compressed_16b = compress_split_blocks_zstd(&foliage_16b, 16, 6).unwrap();
        let ratio_16b = (compressed_16b.len() as f64) / (foliage_16b.len() as f64);
        assert!(
            ratio_16b <= 0.22,
            "16B foliage plane-split Zstd ratio {:.4} exceeded 0.22 ({} / {} bytes)",
            ratio_16b,
            compressed_16b.len(),
            foliage_16b.len()
        );
        let roundtrip_16b =
            decompress_split_blocks_zstd(&compressed_16b, 16, foliage_16b.len()).unwrap();
        assert_eq!(roundtrip_16b, foliage_16b);

        let mut foliage_8b = vec![0u8; num_blocks * 8];
        for b in 0..num_blocks {
            let off = b * 8;
            let cluster = ((b / 16) / 2 + (b % 16) / 2) % 3;
            foliage_8b[off] = 0x2A + cluster as u8;
            foliage_8b[off + 1] = 0x5E;
            foliage_8b[off + 2] = 0x04;
            foliage_8b[off + 3] = 0x39;
            foliage_8b[off + 4..off + 8].copy_from_slice(&[0x55, 0xAA, 0xFF, 0x00]);
        }
        let compressed_8b = compress_split_blocks_zstd(&foliage_8b, 8, 6).unwrap();
        let ratio_8b = (compressed_8b.len() as f64) / (foliage_8b.len() as f64);
        assert!(
            ratio_8b <= 0.22,
            "8B foliage plane-split Zstd ratio {:.4} exceeded 0.22 ({} / {} bytes)",
            ratio_8b,
            compressed_8b.len(),
            foliage_8b.len()
        );
        let roundtrip_8b =
            decompress_split_blocks_zstd(&compressed_8b, 8, foliage_8b.len()).unwrap();
        assert_eq!(roundtrip_8b, foliage_8b);
    }
}
