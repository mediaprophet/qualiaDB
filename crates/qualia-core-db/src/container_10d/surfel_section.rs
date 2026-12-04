//! Section 20 (`SURF1`): Hierarchical Surfel / 3D Gaussian Splat Primitives for `.10d` Living Containers.
//!
//! Provides the runtime data container and offline meshlet-to-surfel fitting mathematics for
//! Tier 4 far-field rendering (Screen-Space Radius: 1–8 px). At this distance, drawing full geometry,
//! LODs, or even impostor billboards causes overdraw and cache thrashing. A hierarchical surfel
//! condenses an entire 64-triangle meshlet cluster into a single 32-byte oriented disc / splat primitive
//! evaluated in a single GPU compute rasterization pass.
//!
//! # 32-Byte POD Binary Layout (`SurfelBinaryRecord`)
//!
//! | Offset | Type | Field | Description |
//! |---|---|---|---|
//! | `0x00` | `[f32; 3]` | `position` | World or local space centroid (12 bytes) |
//! | `0x0C` | `u32` | `normal_oct32` | Octahedral encoded orientation (4 bytes) |
//! | `0x10` | `[u16; 2]` | `radii` | Major and minor splat radii in IEEE 754 f16 (4 bytes) |
//! | `0x14` | `[u16; 3]` | `spectral_coeffs` | Jakob-Hanika $(c_0, c_1, c_2)$ in f16 (6 bytes) |
//! | `0x1A` | `u16` | `roughness` | Aggregate perceptual roughness in f16 (2 bytes) |
//! | `0x1C` | `u32` | `flags` | Material bitmask / hierarchy indices (4 bytes) |

use crate::modalities::evidential_etau::f32_to_f16;
use bytemuck::{bytes_of, cast_slice, Pod, Zeroable};

pub const SURFEL_SECTION_VERSION: u16 = 1;
pub const SURFEL_MINI_HEADER_SIZE: usize = 64;
pub const SURFEL_RECORD_SIZE: usize = 32;
pub const MAGIC_SURF: [u8; 4] = *b"SURF";

pub const FLAG_SURFEL_HIERARCHICAL: u16 = 1 << 0;
pub const FLAG_SURFEL_GAUSSIAN_COVARIANCE: u16 = 1 << 1;

/// Lower 16 bits of `SurfelBinaryRecord::flags` are preserved for caller material/hierarchy metadata.
pub const SURFEL_FLAG_LOW_MASK: u32 = 0x0000_FFFF;

/// Pack tangent-frame rotation angle `theta_rad` in `[-pi/2, pi/2]` into the upper 16 bits
/// of `SurfelBinaryRecord::flags`, preserving the lower 16 bits verbatim.
#[inline]
pub fn pack_surfel_tangent_flags(low_flags: u32, theta_rad: f32) -> u32 {
    let clamped = theta_rad.clamp(-core::f32::consts::FRAC_PI_2, core::f32::consts::FRAC_PI_2);
    let norm = ((clamped + core::f32::consts::FRAC_PI_2) / core::f32::consts::PI).clamp(0.0, 1.0);
    let q16 = (norm * 65535.0).round() as u32;
    (low_flags & SURFEL_FLAG_LOW_MASK) | (q16 << 16)
}

/// Unpack tangent-frame rotation angle `theta_rad` in `[-pi/2, pi/2]` from the upper 16 bits
/// of `SurfelBinaryRecord::flags`.
#[inline]
pub fn decode_surfel_tangent_angle(flags: u32) -> f32 {
    let q16 = (flags >> 16) & 0xFFFF;
    let norm = q16 as f32 / 65535.0;
    norm * core::f32::consts::PI - core::f32::consts::FRAC_PI_2
}

/// 64-byte POD header encoding hierarchical surfel table in SectionType::HierarchicalSurfels (20).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SurfelSectionMiniHeader {
    pub magic: [u8; 4],
    pub version: u16,
    pub flags: u16,
    pub surfel_count: u32,
    pub stride: u32,
    pub sphere_center: [f32; 3],
    pub sphere_radius: f32,
    pub aabb_min: [f32; 3],
    pub aabb_max: [f32; 3],
    pub reserved: [u8; 8],
}

/// 32-byte POD binary record for a single Tier 4 Surfel / 3D Gaussian Splat.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct SurfelBinaryRecord {
    pub position: [f32; 3],
    pub normal_oct32: u32,
    pub radii: [u16; 2],
    pub spectral_coeffs: [u16; 3],
    pub roughness: u16,
    pub flags: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SurfelSectionError {
    PayloadTooShort { need: usize, have: usize },
    BadMagic([u8; 4]),
    UnsupportedVersion(u16),
    BufferTooSmall { need: usize, have: usize },
    StrideMismatch { expected: u32, actual: u32 },
    PayloadLengthMismatch { declared: usize, actual: usize },
    DegenerateCluster,
}

impl core::fmt::Display for SurfelSectionError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::PayloadTooShort { need, have } => {
                write!(
                    f,
                    "surfel section payload too short: have {have}, need {need}"
                )
            }
            Self::BadMagic(m) => write!(f, "bad surfel section magic: {m:?}"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported surfel section version {v}"),
            Self::BufferTooSmall { need, have } => {
                write!(f, "buffer too small: have {have}, need {need}")
            }
            Self::StrideMismatch { expected, actual } => {
                write!(
                    f,
                    "surfel stride mismatch: expected {expected}, actual {actual}"
                )
            }
            Self::PayloadLengthMismatch { declared, actual } => {
                write!(
                    f,
                    "surfel payload length mismatch: declared {declared}, actual {actual}"
                )
            }
            Self::DegenerateCluster => write!(f, "degenerate cluster geometry"),
        }
    }
}

impl std::error::Error for SurfelSectionError {}

/// Encode a surfel section into a caller-supplied byte buffer. Zero-heap.
pub fn encode_surfel_section(
    header: &SurfelSectionMiniHeader,
    records: &[SurfelBinaryRecord],
    out: &mut [u8],
) -> Result<usize, SurfelSectionError> {
    let needed = SURFEL_MINI_HEADER_SIZE + records.len() * SURFEL_RECORD_SIZE;
    if out.len() < needed {
        return Err(SurfelSectionError::BufferTooSmall {
            need: needed,
            have: out.len(),
        });
    }

    out[..SURFEL_MINI_HEADER_SIZE].copy_from_slice(bytes_of(header));
    let records_bytes: &[u8] = cast_slice(records);
    out[SURFEL_MINI_HEADER_SIZE..needed].copy_from_slice(records_bytes);

    Ok(needed)
}

/// Zero-copy parser for a surfel section. Returns a borrowed reference to header and records.
pub fn decode_surfel_section<'a>(
    bytes: &'a [u8],
) -> Result<(&'a SurfelSectionMiniHeader, &'a [SurfelBinaryRecord]), SurfelSectionError> {
    if bytes.len() < SURFEL_MINI_HEADER_SIZE {
        return Err(SurfelSectionError::PayloadTooShort {
            need: SURFEL_MINI_HEADER_SIZE,
            have: bytes.len(),
        });
    }

    let header_bytes = &bytes[..SURFEL_MINI_HEADER_SIZE];
    let header: &SurfelSectionMiniHeader = bytemuck::from_bytes(header_bytes);

    if header.magic != MAGIC_SURF {
        return Err(SurfelSectionError::BadMagic(header.magic));
    }
    if header.version != SURFEL_SECTION_VERSION {
        return Err(SurfelSectionError::UnsupportedVersion(header.version));
    }
    if header.stride != SURFEL_RECORD_SIZE as u32 {
        return Err(SurfelSectionError::StrideMismatch {
            expected: SURFEL_RECORD_SIZE as u32,
            actual: header.stride,
        });
    }

    let declared_bytes = header.surfel_count as usize * SURFEL_RECORD_SIZE;
    let actual_payload = bytes.len() - SURFEL_MINI_HEADER_SIZE;
    if actual_payload != declared_bytes {
        return Err(SurfelSectionError::PayloadLengthMismatch {
            declared: declared_bytes,
            actual: actual_payload,
        });
    }

    let records_bytes = &bytes[SURFEL_MINI_HEADER_SIZE..];
    let records: &[SurfelBinaryRecord] = cast_slice(records_bytes);

    Ok((header, records))
}

// ───────────────────────────────────────────────────────────────────────────
//  Meshlet Cluster to Surfel Generator (Pure Rust, Zero Heap)
// ───────────────────────────────────────────────────────────────────────────

#[inline]
fn sign_not_zero(val: f32) -> f32 {
    if val < 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// Encode a 3D unit normal vector into a 32-bit octahedral representation (two i16s packed into u32).
#[inline]
pub fn encode_octahedral_normal(normal: [f32; 3]) -> u32 {
    let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    let (mut x, mut y, z) = if len > 1e-6 {
        (normal[0] / len, normal[1] / len, normal[2] / len)
    } else {
        (0.0, 0.0, 1.0)
    };

    let l1 = x.abs() + y.abs() + z.abs();
    x /= l1;
    y /= l1;

    let mut ox = x;
    let mut oy = y;
    if z < 0.0 {
        ox = (1.0 - y.abs()) * sign_not_zero(x);
        oy = (1.0 - x.abs()) * sign_not_zero(y);
    }

    let ix = (ox.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
    let iy = (oy.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;

    (ix as u16 as u32) | ((iy as u16 as u32) << 16)
}

/// Decode a 32-bit octahedral normal back into a normalized 3D vector.
#[inline]
pub fn decode_octahedral_normal(packed: u32) -> [f32; 3] {
    let ix = (packed & 0xFFFF) as i16;
    let iy = ((packed >> 16) & 0xFFFF) as i16;

    let mut x = (ix as f32 / i16::MAX as f32).max(-1.0);
    let mut y = (iy as f32 / i16::MAX as f32).max(-1.0);
    let z = 1.0 - x.abs() - y.abs();

    if z < 0.0 {
        let old_x = x;
        x = (1.0 - y.abs()) * sign_not_zero(old_x);
        y = (1.0 - old_x.abs()) * sign_not_zero(y);
    }

    let len = (x * x + y * y + z * z).sqrt();
    if len > 1e-6 {
        [x / len, y / len, z / len]
    } else {
        [0.0, 0.0, 1.0]
    }
}

/// Deterministic 1:1 generator mapping a meshlet triangle cluster into a 32-byte Tier 4 Surfel.
///
/// Computes:
/// 1. **Area-weighted Centroid**: $\mathbf{p} = \frac{\sum A_i \mathbf{c}_i}{\sum A_i}$.
/// 2. **Area-weighted Normal**: $\mathbf{n} = \frac{\sum A_i \mathbf{n}_i}{\|\sum A_i \mathbf{n}_i\|}$.
/// 3. **Covariance Matrix & Tangent Radii**: Computes the $3 \times 3$ covariance of cluster vertices,
///    projects onto the tangent plane perpendicular to $\mathbf{n}$, and calculates major/minor splat radii.
pub fn generate_surfel_from_cluster(
    vertices: &[[f32; 3]],
    indices: &[u32],
    spectral_coeffs: [f32; 3],
    roughness: f32,
    flags: u32,
) -> Result<SurfelBinaryRecord, SurfelSectionError> {
    if indices.len() < 3 || indices.len() % 3 != 0 {
        return Err(SurfelSectionError::DegenerateCluster);
    }

    let mut total_area = 0.0f32;
    let mut weighted_centroid = [0.0f32; 3];
    let mut weighted_normal = [0.0f32; 3];

    let tri_count = indices.len() / 3;
    for t in 0..tri_count {
        let i0 = indices[t * 3] as usize;
        let i1 = indices[t * 3 + 1] as usize;
        let i2 = indices[t * 3 + 2] as usize;

        if i0 >= vertices.len() || i1 >= vertices.len() || i2 >= vertices.len() {
            return Err(SurfelSectionError::DegenerateCluster);
        }

        let v0 = vertices[i0];
        let v1 = vertices[i1];
        let v2 = vertices[i2];

        let e1 = [v1[0] - v0[0], v1[1] - v0[1], v1[2] - v0[2]];
        let e2 = [v2[0] - v0[0], v2[1] - v0[1], v2[2] - v0[2]];

        let cross = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];

        let area2 = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        let area = area2 * 0.5;

        if area > 1e-8 {
            total_area += area;
            let tri_centroid = [
                (v0[0] + v1[0] + v2[0]) / 3.0,
                (v0[1] + v1[1] + v2[1]) / 3.0,
                (v0[2] + v1[2] + v2[2]) / 3.0,
            ];
            weighted_centroid[0] += tri_centroid[0] * area;
            weighted_centroid[1] += tri_centroid[1] * area;
            weighted_centroid[2] += tri_centroid[2] * area;

            weighted_normal[0] += cross[0];
            weighted_normal[1] += cross[1];
            weighted_normal[2] += cross[2];
        }
    }

    if total_area <= 1e-8 {
        return Err(SurfelSectionError::DegenerateCluster);
    }

    let centroid = [
        weighted_centroid[0] / total_area,
        weighted_centroid[1] / total_area,
        weighted_centroid[2] / total_area,
    ];

    let norm_len = (weighted_normal[0] * weighted_normal[0]
        + weighted_normal[1] * weighted_normal[1]
        + weighted_normal[2] * weighted_normal[2])
        .sqrt();

    let unit_normal = if norm_len > 1e-6 {
        [
            weighted_normal[0] / norm_len,
            weighted_normal[1] / norm_len,
            weighted_normal[2] / norm_len,
        ]
    } else {
        [0.0, 0.0, 1.0]
    };

    let normal_oct = encode_octahedral_normal(unit_normal);

    // Deterministic tangent-plane ONB perpendicular to `unit_normal`.
    let [nx, ny, nz] = unit_normal;
    let sign = if nz >= 0.0 { 1.0 } else { -1.0 };
    let a = -1.0 / (sign + nz);
    let b = nx * ny * a;
    let t_basis = [1.0 + sign * nx * nx * a, sign * b, -sign * nx];
    let b_basis = [b, sign + ny * ny * a, -ny];

    // Compute 2x2 tangent-plane covariance weighted uniformly across distinct referenced vertices
    // (or unique-per-cluster vertex weights, zero-heap via first-seen check on small clusters).
    let mut c_uu = 0.0f32;
    let mut c_uv = 0.0f32;
    let mut c_vv = 0.0f32;
    let mut count = 0.0f32;
    for (pos, &idx) in indices.iter().enumerate() {
        if indices[..pos].contains(&idx) {
            continue;
        }
        let v = vertices[idx as usize];
        let d = [v[0] - centroid[0], v[1] - centroid[1], v[2] - centroid[2]];
        let u = d[0] * t_basis[0] + d[1] * t_basis[1] + d[2] * t_basis[2];
        let w = d[0] * b_basis[0] + d[1] * b_basis[1] + d[2] * b_basis[2];
        c_uu += u * u;
        c_uv += u * w;
        c_vv += w * w;
        count += 1.0;
    }
    if count > 0.0 {
        c_uu /= count;
        c_uv /= count;
        c_vv /= count;
    }

    // Closed-form eigenvalues/eigenvectors of symmetric 2x2 tangent covariance.
    let trace = c_uu + c_vv;
    let diff = c_uu - c_vv;
    let disc = (diff * diff + 4.0 * c_uv * c_uv).sqrt();
    let lambda1 = (0.5 * (trace + disc)).max(0.0);
    let lambda2 = (0.5 * (trace - disc)).max(0.0);
    let theta_rad = if c_uv.abs() > 1e-10 || diff.abs() > 1e-10 {
        0.5 * (2.0 * c_uv).atan2(diff)
    } else {
        0.0
    };

    let major_val = lambda1.sqrt().max(1e-3);
    let minor_val = lambda2.sqrt().max(5e-4).min(major_val);

    // Pack IEEE 754 half-floats guaranteeing `f16_to_f32(r_major) >= f16_to_f32(r_minor) > 0.0`.
    let r_major = f32_to_f16(major_val);
    let mut r_minor = f32_to_f16(minor_val);
    if crate::modalities::evidential_etau::f16_to_f32(r_minor)
        > crate::modalities::evidential_etau::f16_to_f32(r_major)
    {
        r_minor = r_major;
    }

    let c0 = f32_to_f16(spectral_coeffs[0]);
    let c1 = f32_to_f16(spectral_coeffs[1]);
    let c2 = f32_to_f16(spectral_coeffs[2]);
    let rough = f32_to_f16(roughness.clamp(0.0, 1.0));
    let packed_flags = pack_surfel_tangent_flags(flags, theta_rad);

    Ok(SurfelBinaryRecord {
        position: centroid,
        normal_oct32: normal_oct,
        radii: [r_major, r_minor],
        spectral_coeffs: [c0, c1, c2],
        roughness: rough,
        flags: packed_flags,
    })
}

/// Configuration for anisotropic 2DGS surfel consolidation (`consolidate_anisotropic_surfels`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfelConsolidationConfig {
    pub knn: usize,
    pub floater_radius_factor: f32,
    pub min_density_neighbors: usize,
    pub snap_strength: f32,
    pub visibility_grid_res: usize,
    pub enable_visibility_filter: bool,
}

impl Default for SurfelConsolidationConfig {
    fn default() -> Self {
        Self {
            knn: 6,
            floater_radius_factor: 6.0,
            min_density_neighbors: 2,
            snap_strength: 0.65,
            visibility_grid_res: 48,
            enable_visibility_filter: true,
        }
    }
}

/// Result metrics from [`consolidate_anisotropic_surfels`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfelConsolidationReport {
    pub input_count: usize,
    pub kept_count: usize,
    pub pruned_floater_count: usize,
    pub pruned_occluded_count: usize,
    pub snapped_count: usize,
    pub mean_anisotropy_ratio: f32,
}

#[inline]
fn f16_bits_to_f32(bits: u16) -> f32 {
    crate::modalities::evidential_etau::f16_to_f32(bits)
}

/// Consolidate anisotropic 2DGS surfels (`SURF1`) with zero heap allocation:
/// 1. $k$-NN density-protected floater pruning.
/// 2. Local planar manifold snapping onto the density-weighted tangent patch.
/// 3. Multi-view orthographic Z-buffer visibility filtering (culling trapped internal surfels).
/// 4. Compaction + 3D Morton (`Z`-order) reordering via `morton_encode_3d`.
///
/// Caller scratch slices `keep_scratch`, `morton_scratch`, and `pos_scratch` must each have
/// length `>= surfels.len()`.
pub fn consolidate_anisotropic_surfels(
    surfels: &mut [SurfelBinaryRecord],
    config: SurfelConsolidationConfig,
    keep_scratch: &mut [u8],
    morton_scratch: &mut [u64],
    pos_scratch: &mut [[f32; 3]],
) -> Result<SurfelConsolidationReport, SurfelSectionError> {
    use crate::specialized_libs::computational_geometry::morton_encode_3d;

    let n = surfels.len();
    if keep_scratch.len() < n {
        return Err(SurfelSectionError::BufferTooSmall {
            need: n,
            have: keep_scratch.len(),
        });
    }
    if morton_scratch.len() < n {
        return Err(SurfelSectionError::BufferTooSmall {
            need: n,
            have: morton_scratch.len(),
        });
    }
    if pos_scratch.len() < n {
        return Err(SurfelSectionError::BufferTooSmall {
            need: n,
            have: pos_scratch.len(),
        });
    }
    if n == 0 {
        return Ok(SurfelConsolidationReport {
            input_count: 0,
            kept_count: 0,
            pruned_floater_count: 0,
            pruned_occluded_count: 0,
            snapped_count: 0,
            mean_anisotropy_ratio: 1.0,
        });
    }

    let k = config.knn.clamp(1, 16);
    let mut sum_major = 0.0f32;
    for i in 0..n {
        let p = surfels[i].position;
        pos_scratch[i] = p;
        keep_scratch[i] = 1;
        sum_major += f16_bits_to_f32(surfels[i].radii[0]).max(1e-4);
    }
    let mean_major = (sum_major / n as f32).max(1e-4);
    let min_neighbors = config.min_density_neighbors.min(n.saturating_sub(1));

    // Pass 1: k-NN density-protected floater pruning.
    let mut pruned_floater_count = 0usize;
    if n > min_neighbors && config.min_density_neighbors > 0 {
        for i in 0..n {
            let pi = pos_scratch[i];
            let ni = decode_octahedral_normal(surfels[i].normal_oct32);
            let ri = f16_bits_to_f32(surfels[i].radii[0]).max(mean_major);
            let cutoff = (ri * config.floater_radius_factor.max(1.0)).max(mean_major * 2.0);
            let cutoff_sq = cutoff * cutoff;

            let mut best_d2 = [f32::INFINITY; 16];
            let mut density_hits = 0usize;
            for j in 0..n {
                if i == j {
                    continue;
                }
                let pj = pos_scratch[j];
                let d2 = (pj[0] - pi[0]).powi(2) + (pj[1] - pi[1]).powi(2) + (pj[2] - pi[2]).powi(2);
                if d2 <= cutoff_sq {
                    let nj = decode_octahedral_normal(surfels[j].normal_oct32);
                    let align = ni[0] * nj[0] + ni[1] * nj[1] + ni[2] * nj[2];
                    if align >= -0.2 {
                        density_hits += 1;
                    }
                }
                if d2 < best_d2[k - 1] {
                    best_d2[k - 1] = d2;
                    let mut m = k - 1;
                    while m > 0 && best_d2[m] < best_d2[m - 1] {
                        best_d2.swap(m, m - 1);
                        m -= 1;
                    }
                }
            }
            if density_hits < config.min_density_neighbors
                && best_d2[min_neighbors.saturating_sub(1)] > cutoff_sq
            {
                keep_scratch[i] = 0;
                pruned_floater_count += 1;
            }
        }
    }

    // Pass 2: Local planar manifold snapping on kept surfels.
    let snap = config.snap_strength.clamp(0.0, 1.0);
    let mut snapped_count = 0usize;
    if snap > 0.0 && n > 1 {
        for i in 0..n {
            if keep_scratch[i] == 0 {
                continue;
            }
            let pi = pos_scratch[i];
            let ni = decode_octahedral_normal(surfels[i].normal_oct32);
            let ri = f16_bits_to_f32(surfels[i].radii[0]).max(mean_major);
            let r_snap = ri * 3.0;
            let r_snap_sq = r_snap * r_snap;

            let mut best_idx = [usize::MAX; 16];
            let mut best_d2 = [f32::INFINITY; 16];
            for j in 0..n {
                if i == j || keep_scratch[j] == 0 {
                    continue;
                }
                let pj = pos_scratch[j];
                let d2 = (pj[0] - pi[0]).powi(2) + (pj[1] - pi[1]).powi(2) + (pj[2] - pi[2]).powi(2);
                if d2 <= r_snap_sq && d2 < best_d2[k - 1] {
                    let nj = decode_octahedral_normal(surfels[j].normal_oct32);
                    if ni[0] * nj[0] + ni[1] * nj[1] + ni[2] * nj[2] > 0.25 {
                        best_d2[k - 1] = d2;
                        best_idx[k - 1] = j;
                        let mut m = k - 1;
                        while m > 0 && best_d2[m] < best_d2[m - 1] {
                            best_d2.swap(m, m - 1);
                            best_idx.swap(m, m - 1);
                            m -= 1;
                        }
                    }
                }
            }

            let mut w_sum = 1.0f32;
            let mut mean_p = pi;
            let mut mean_n = ni;
            let sig2 = (r_snap * 0.5).max(1e-4).powi(2);
            for slot in 0..k {
                let j = best_idx[slot];
                if j == usize::MAX {
                    break;
                }
                let w = (-best_d2[slot] / (2.0 * sig2)).exp();
                let pj = pos_scratch[j];
                let nj = decode_octahedral_normal(surfels[j].normal_oct32);
                for a in 0..3 {
                    mean_p[a] += pj[a] * w;
                    mean_n[a] += nj[a] * w;
                }
                w_sum += w;
            }
            if w_sum > 1.0 + 1e-4 {
                for a in 0..3 {
                    mean_p[a] /= w_sum;
                }
                let n_len = (mean_n[0].powi(2) + mean_n[1].powi(2) + mean_n[2].powi(2)).sqrt();
                if n_len > 1e-6 {
                    for a in 0..3 {
                        mean_n[a] /= n_len;
                    }
                    let offset = (pi[0] - mean_p[0]) * mean_n[0]
                        + (pi[1] - mean_p[1]) * mean_n[1]
                        + (pi[2] - mean_p[2]) * mean_n[2];
                    for a in 0..3 {
                        surfels[i].position[a] = pi[a] - snap * offset * mean_n[a];
                    }
                    let blended_n = [
                        ni[0] * (1.0 - 0.5 * snap) + mean_n[0] * (0.5 * snap),
                        ni[1] * (1.0 - 0.5 * snap) + mean_n[1] * (0.5 * snap),
                        ni[2] * (1.0 - 0.5 * snap) + mean_n[2] * (0.5 * snap),
                    ];
                    surfels[i].normal_oct32 = encode_octahedral_normal(blended_n);
                    snapped_count += 1;
                }
            }
        }
    }

    // Pass 3: Zero-heap multi-view orthographic Z-buffer / 3D-DDA visibility filter.
    let mut pruned_occluded_count = 0usize;
    let kept_now = keep_scratch[..n].iter().filter(|&&b| b != 0).count();
    if config.enable_visibility_filter && kept_now > 12 {
        const VIEWS: [[f32; 3]; 14] = [
            [1.0, 0.0, 0.0],
            [-1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            [0.57735, 0.57735, 0.57735],
            [-0.57735, 0.57735, 0.57735],
            [0.57735, -0.57735, 0.57735],
            [-0.57735, -0.57735, 0.57735],
            [0.57735, 0.57735, -0.57735],
            [-0.57735, 0.57735, -0.57735],
            [0.57735, -0.57735, -0.57735],
            [-0.57735, -0.57735, -0.57735],
        ];
        let res = config.visibility_grid_res.clamp(8, 64);
        let mut vis_min = [f32::INFINITY; 3];
        let mut vis_max = [f32::NEG_INFINITY; 3];
        for i in 0..n {
            if keep_scratch[i] == 0 {
                continue;
            }
            let p = surfels[i].position;
            for axis in 0..3 {
                vis_min[axis] = vis_min[axis].min(p[axis]);
                vis_max[axis] = vis_max[axis].max(p[axis]);
            }
        }
        let center = [
            0.5 * (vis_min[0] + vis_max[0]),
            0.5 * (vis_min[1] + vis_max[1]),
            0.5 * (vis_min[2] + vis_max[2]),
        ];
        let extent = (vis_max[0] - vis_min[0])
            .max(vis_max[1] - vis_min[1])
            .max(vis_max[2] - vis_min[2])
            .max(mean_major * 2.0);
        let half_ext = extent * 0.55;
        let pix_size = (2.0 * half_ext) / res as f32;

        // Track in `keep_scratch`: value 1 = candidate, value 2 = observed visible in >=1 view.
        let mut zbuf = [f32::INFINITY; 64 * 64];
        let mut zowner = [u32::MAX; 64 * 64];

        for dir in VIEWS {
            let d_len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
            let fwd = [dir[0] / d_len, dir[1] / d_len, dir[2] / d_len];
            let ref_up = if fwd[1].abs() < 0.9 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
            let r_raw = [
                fwd[1] * ref_up[2] - fwd[2] * ref_up[1],
                fwd[2] * ref_up[0] - fwd[0] * ref_up[2],
                fwd[0] * ref_up[1] - fwd[1] * ref_up[0],
            ];
            let rl = (r_raw[0].powi(2) + r_raw[1].powi(2) + r_raw[2].powi(2)).sqrt().max(1e-6);
            let right = [r_raw[0] / rl, r_raw[1] / rl, r_raw[2] / rl];
            let up = [
                right[1] * fwd[2] - right[2] * fwd[1],
                right[2] * fwd[0] - right[0] * fwd[2],
                right[0] * fwd[1] - right[1] * fwd[0],
            ];

            zbuf[..res * res].fill(f32::INFINITY);
            zowner[..res * res].fill(u32::MAX);

            for i in 0..n {
                if keep_scratch[i] == 0 {
                    continue;
                }
                let p = surfels[i].position;
                let rel = [p[0] - center[0], p[1] - center[1], p[2] - center[2]];
                // Depth along incoming viewing ray `-fwd` (small = closer to exterior camera along `+fwd`).
                let depth = -(rel[0] * fwd[0] + rel[1] * fwd[1] + rel[2] * fwd[2]);
                let u = ((rel[0] * right[0] + rel[1] * right[1] + rel[2] * right[2]) + half_ext)
                    / (2.0 * half_ext);
                let v =
                    ((rel[0] * up[0] + rel[1] * up[1] + rel[2] * up[2]) + half_ext) / (2.0 * half_ext);
                let r_splat = f16_bits_to_f32(surfels[i].radii[0]);
                let rad_px = (r_splat / pix_size).ceil() as isize;
                let cx_px = (u * res as f32).floor() as isize;
                let cy_px = (v * res as f32).floor() as isize;
                for dy in -rad_px.min(4)..=rad_px.min(4) {
                    for dx in -rad_px.min(4)..=rad_px.min(4) {
                        let px = cx_px + dx;
                        let py = cy_px + dy;
                        if px >= 0 && px < res as isize && py >= 0 && py < res as isize {
                            let zi = (py as usize) * res + (px as usize);
                            if depth < zbuf[zi] {
                                zbuf[zi] = depth;
                                zowner[zi] = i as u32;
                            }
                        }
                    }
                }
            }

            // Mark surfels visible when they lie within epsilon of the front Z-buffer surface
            // OR sit close to its center pixel unoccluded.
            for i in 0..n {
                if keep_scratch[i] != 1 {
                    continue;
                }
                let p = surfels[i].position;
                let rel = [p[0] - center[0], p[1] - center[1], p[2] - center[2]];
                let depth = -(rel[0] * fwd[0] + rel[1] * fwd[1] + rel[2] * fwd[2]);
                let u = ((rel[0] * right[0] + rel[1] * right[1] + rel[2] * right[2]) + half_ext)
                    / (2.0 * half_ext);
                let v =
                    ((rel[0] * up[0] + rel[1] * up[1] + rel[2] * up[2]) + half_ext) / (2.0 * half_ext);
                let px = (u * res as f32).floor() as isize;
                let py = (v * res as f32).floor() as isize;
                if px < 0 || px >= res as isize || py < 0 || py >= res as isize {
                    keep_scratch[i] = 2;
                    continue;
                }
                let zi = (py as usize) * res + (px as usize);
                let ri = f16_bits_to_f32(surfels[i].radii[0]).max(mean_major);
                if zowner[zi] == i as u32 || depth <= zbuf[zi] + ri * 2.5 {
                    keep_scratch[i] = 2;
                }
            }
        }

        for i in 0..n {
            if keep_scratch[i] == 1 {
                keep_scratch[i] = 0;
                pruned_occluded_count += 1;
            }
        }
    }

    // Pass 4: Compact survivors and reorder along 3D Morton (Z-order) space-filling curve.
    let mut kept_count = 0usize;
    let mut k_min = [f32::INFINITY; 3];
    let mut k_max = [f32::NEG_INFINITY; 3];
    for i in 0..n {
        if keep_scratch[i] != 0 {
            let p = surfels[i].position;
            for axis in 0..3 {
                k_min[axis] = k_min[axis].min(p[axis]);
                k_max[axis] = k_max[axis].max(p[axis]);
            }
            if kept_count != i {
                surfels[kept_count] = surfels[i];
            }
            kept_count += 1;
        }
    }

    if kept_count == 0 {
        return Ok(SurfelConsolidationReport {
            input_count: n,
            kept_count: 0,
            pruned_floater_count,
            pruned_occluded_count,
            snapped_count,
            mean_anisotropy_ratio: 1.0,
        });
    }

    let extent_k = [
        (k_max[0] - k_min[0]).max(1e-6),
        (k_max[1] - k_min[1]).max(1e-6),
        (k_max[2] - k_min[2]).max(1e-6),
    ];
    for i in 0..kept_count {
        let p = surfels[i].position;
        let qx = (((p[0] - k_min[0]) / extent_k[0]).clamp(0.0, 1.0) * 65535.0 + 0.5) as u16;
        let qy = (((p[1] - k_min[1]) / extent_k[1]).clamp(0.0, 1.0) * 65535.0 + 0.5) as u16;
        let qz = (((p[2] - k_min[2]) / extent_k[2]).clamp(0.0, 1.0) * 65535.0 + 0.5) as u16;
        morton_scratch[i] = morton_encode_3d(qx, qy, qz);
    }

    // Deterministic insertion/selection-free in-place sort synced by Morton codes.
    // Zero-heap comb/shell or selection/cycle sort over `surfels[..kept_count]` and `morton_scratch[..kept_count]`.
    let mut gap = kept_count;
    let mut swapped = true;
    while gap > 1 || swapped {
        gap = (gap * 10) / 13;
        if gap < 1 {
            gap = 1;
        }
        swapped = false;
        for i in 0..(kept_count.saturating_sub(gap)) {
            let j = i + gap;
            if morton_scratch[i] > morton_scratch[j] {
                morton_scratch.swap(i, j);
                surfels.swap(i, j);
                swapped = true;
            }
        }
    }

    let mut ratio_sum = 0.0f32;
    for s in surfels[..kept_count].iter() {
        let r_maj = f16_bits_to_f32(s.radii[0]);
        let r_min = f16_bits_to_f32(s.radii[1]).max(1e-6);
        ratio_sum += r_maj / r_min;
    }

    Ok(SurfelConsolidationReport {
        input_count: n,
        kept_count,
        pruned_floater_count,
        pruned_occluded_count,
        snapped_count,
        mean_anisotropy_ratio: ratio_sum / kept_count as f32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sizes_and_alignment() {
        assert_eq!(std::mem::size_of::<SurfelSectionMiniHeader>(), 64);
        assert_eq!(std::mem::size_of::<SurfelBinaryRecord>(), 32);
    }

    #[test]
    fn test_octahedral_normal_roundtrip() {
        for n in [
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.57735, 0.57735, 0.57735],
            [-0.57735, 0.57735, -0.57735],
        ] {
            let packed = encode_octahedral_normal(n);
            let recovered = decode_octahedral_normal(packed);
            let dot = n[0] * recovered[0] + n[1] * recovered[1] + n[2] * recovered[2];
            assert!(dot > 0.999, "normal roundtrip dot error: {dot}");
        }
    }

    #[test]
    fn test_surfel_section_encode_decode() {
        let header = SurfelSectionMiniHeader {
            magic: MAGIC_SURF,
            version: SURFEL_SECTION_VERSION,
            flags: FLAG_SURFEL_HIERARCHICAL,
            surfel_count: 2,
            stride: 32,
            sphere_center: [0.0, 1.0, 0.0],
            sphere_radius: 5.0,
            aabb_min: [-5.0, -4.0, -5.0],
            aabb_max: [5.0, 6.0, 5.0],
            reserved: [0; 8],
        };

        let records = [
            SurfelBinaryRecord {
                position: [1.0, 2.0, 3.0],
                normal_oct32: encode_octahedral_normal([0.0, 1.0, 0.0]),
                radii: [f32_to_f16(0.5), f32_to_f16(0.3)],
                spectral_coeffs: [f32_to_f16(0.1), f32_to_f16(-0.2), f32_to_f16(0.4)],
                roughness: f32_to_f16(0.8),
                flags: 0,
            },
            SurfelBinaryRecord {
                position: [-1.0, 0.5, 2.0],
                normal_oct32: encode_octahedral_normal([1.0, 0.0, 0.0]),
                radii: [f32_to_f16(0.6), f32_to_f16(0.4)],
                spectral_coeffs: [f32_to_f16(0.0), f32_to_f16(0.0), f32_to_f16(0.5)],
                roughness: f32_to_f16(0.2),
                flags: 1,
            },
        ];

        let mut buf = [0u8; 128];
        let bytes_written = encode_surfel_section(&header, &records, &mut buf).unwrap();
        assert_eq!(bytes_written, 64 + 64);

        let (dec_header, dec_records) = decode_surfel_section(&buf[..bytes_written]).unwrap();
        assert_eq!(dec_header.surfel_count, 2);
        assert_eq!(dec_records.len(), 2);
        assert_eq!(dec_records[0].position, [1.0, 2.0, 3.0]);
    }

    #[test]
    fn test_generate_surfel_from_cluster() {
        let vertices = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0],
        ];
        let indices = [0, 1, 2, 1, 3, 2]; // 2 triangles forming a quad on z=0

        let surfel =
            generate_surfel_from_cluster(&vertices, &indices, [0.1, -0.5, 0.8], 0.4, 0).unwrap();

        assert!((surfel.position[0] - 0.5).abs() < 1e-4);
        assert!((surfel.position[1] - 0.5).abs() < 1e-4);
        assert!((surfel.position[2] - 0.0).abs() < 1e-4);

        let normal = decode_octahedral_normal(surfel.normal_oct32);
        assert!(normal[2] > 0.99); // Normal points along +Z
    }

    #[test]
    fn anisotropic_covariance_elongated_ribbon_and_floater_pruning() {
        // Elongated quad 4.0m along X, 0.2m along Y -> 2x2 covariance should yield r_major ~ 2.0, r_minor ~ 0.1.
        let vertices = [
            [-2.0, -0.1, 0.0],
            [2.0, -0.1, 0.0],
            [2.0, 0.1, 0.0],
            [-2.0, 0.1, 0.0],
        ];
        let indices = [0, 1, 2, 0, 2, 3];
        let surfel =
            generate_surfel_from_cluster(&vertices, &indices, [0.2, 0.3, 0.4], 0.5, 0x12).unwrap();
        let r_maj = f16_bits_to_f32(surfel.radii[0]);
        let r_min = f16_bits_to_f32(surfel.radii[1]);
        assert!(r_maj >= r_min * 10.0, "expected strong anisotropy: major={r_maj}, minor={r_min}");
        assert!((r_maj - 2.0).abs() < 0.05, "expected r_major ~ 2.0, got {r_maj}");
        assert!((r_min - 0.1).abs() < 0.02, "expected r_minor ~ 0.1, got {r_min}");
        assert_eq!(surfel.flags & SURFEL_FLAG_LOW_MASK, 0x12);

        // Dense planar patch + 1 isolated spatial floater -> floater pruned, survivors Morton ordered.
        let mut records = Vec::new();
        for iy in 0..4 {
            for ix in 0..4 {
                records.push(SurfelBinaryRecord {
                    position: [ix as f32 * 0.1, iy as f32 * 0.1, if (ix + iy) % 2 == 0 { 0.01 } else { -0.01 }],
                    normal_oct32: encode_octahedral_normal([0.0, 0.0, 1.0]),
                    radii: [f32_to_f16(0.08), f32_to_f16(0.06)],
                    spectral_coeffs: [f32_to_f16(0.5); 3],
                    roughness: f32_to_f16(0.4),
                    flags: pack_surfel_tangent_flags(1, 0.0),
                });
            }
        }
        // Far floater with zero nearby support.
        records.push(SurfelBinaryRecord {
            position: [50.0, 50.0, 50.0],
            normal_oct32: encode_octahedral_normal([0.0, 0.0, 1.0]),
            radii: [f32_to_f16(0.05), f32_to_f16(0.04)],
            spectral_coeffs: [f32_to_f16(0.5); 3],
            roughness: f32_to_f16(0.4),
            flags: pack_surfel_tangent_flags(1, 0.0),
        });

        let mut keep = vec![0u8; records.len()];
        let mut morton = vec![0u64; records.len()];
        let mut pos_scratch = vec![[0.0f32; 3]; records.len()];
        let rep = consolidate_anisotropic_surfels(
            &mut records,
            SurfelConsolidationConfig::default(),
            &mut keep,
            &mut morton,
            &mut pos_scratch,
        )
        .unwrap();
        assert_eq!(rep.input_count, 17);
        assert_eq!(rep.pruned_floater_count, 1);
        assert_eq!(rep.kept_count, 16);
        assert!(rep.snapped_count > 0);
        // Verify strictly monotonic Morton order of survivors.
        for w in morton[..rep.kept_count].windows(2) {
            assert!(w[0] <= w[1], "Morton order violated: {} > {}", w[0], w[1]);
        }
    }
}
