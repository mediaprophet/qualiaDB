// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Native GPU `IndexFormat::Uint16` / `Uint32` selection, packing, and sidecar telemetry.
//! Keeps every mesh with `vertex_count <= 65_536` and all indices `<= u16::MAX` in 16-bit
//! GPU indices (50% index VRAM/bandwidth reduction) while falling back to `Uint32` automatically.

/// Maximum vertex count eligible for native GPU `IndexFormat::Uint16` addressing.
pub const U16_MAX_VERTICES: usize = 65_536;

/// Maximum representable index value inside `IndexFormat::Uint16` (`65_535`).
pub const U16_MAX_INDEX: u32 = u16::MAX as u32;

/// Selects `IndexFormat::Uint16` iff `vertex_count <= 65_536` and every index fits in `u16`.
#[inline]
pub fn select_index_format(vertex_count: usize, indices: &[u32]) -> etalon::IndexFormat {
    if vertex_count <= U16_MAX_VERTICES && indices.iter().all(|&i| i <= U16_MAX_INDEX) {
        etalon::IndexFormat::Uint16
    } else {
        etalon::IndexFormat::Uint32
    }
}

/// Byte stride per index element (`2` for `Uint16`, `4` for `Uint32`).
#[inline]
pub const fn index_stride_bytes(format: etalon::IndexFormat) -> u64 {
    match format {
        etalon::IndexFormat::Uint16 => 2,
        etalon::IndexFormat::Uint32 => 4,
    }
}

/// Packed index buffer bytes ready for GPU upload (4-byte aligned for WebGPU copy rules).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompactIndexData {
    pub format: etalon::IndexFormat,
    pub index_count: u32,
    /// Little-endian packed bytes, zero-padded to a 4-byte multiple when `Uint16` count is odd.
    pub bytes: Vec<u8>,
    /// Logical byte footprint without 4-byte alignment tail padding (`count * stride`).
    pub unpadded_bytes: u64,
    /// Equivalent `IndexFormat::Uint32` byte footprint (`count * 4`).
    pub baseline_u32_bytes: u64,
    /// Logical byte savings vs. `Uint32` (`baseline_u32_bytes - unpadded_bytes`).
    pub saved_bytes: u64,
}

impl CompactIndexData {
    #[inline]
    pub const fn stride_bytes(&self) -> u64 {
        index_stride_bytes(self.format)
    }
}

/// Validates indices fail-closed against `vertex_count` and returns `(format, index_count, unpadded_bytes, baseline_u32_bytes, saved_bytes)`.
fn validate_and_measure_indices(
    vertex_count: usize,
    indices: &[u32],
) -> Result<(etalon::IndexFormat, u32, u64, u64, u64), &'static str> {
    let vert_u32 = u32::try_from(vertex_count).map_err(|_| "vertex count exceeds u32")?;
    let index_count = u32::try_from(indices.len()).map_err(|_| "index count exceeds u32")?;
    if indices.iter().any(|&i| i >= vert_u32) {
        return Err("mesh index out of vertex bounds");
    }
    let format = select_index_format(vertex_count, indices);
    let stride = index_stride_bytes(format);
    let unpadded_bytes = (indices.len() as u64)
        .checked_mul(stride)
        .ok_or("compact index byte size overflow")?;
    let baseline_u32_bytes = (indices.len() as u64)
        .checked_mul(4)
        .ok_or("baseline u32 index byte size overflow")?;
    let saved_bytes = baseline_u32_bytes.saturating_sub(unpadded_bytes);
    Ok((format, index_count, unpadded_bytes, baseline_u32_bytes, saved_bytes))
}

/// Validates indices fail-closed against `vertex_count` and packs into `Uint16` or `Uint32`.
pub fn pack_compact_indices(
    vertex_count: usize,
    indices: &[u32],
) -> Result<CompactIndexData, &'static str> {
    let (format, index_count, unpadded_bytes, baseline_u32_bytes, saved_bytes) =
        validate_and_measure_indices(vertex_count, indices)?;
    let padded_len = usize::try_from(unpadded_bytes.next_multiple_of(4))
        .map_err(|_| "compact index buffer exceeds usize")?;
    let mut bytes = Vec::with_capacity(padded_len);
    match format {
        etalon::IndexFormat::Uint16 => {
            for &idx in indices {
                let narrowed = u16::try_from(idx).map_err(|_| "index overflowed u16")?;
                bytes.extend_from_slice(&narrowed.to_le_bytes());
            }
            bytes.resize(padded_len, 0);
        }
        etalon::IndexFormat::Uint32 => {
            for &idx in indices {
                bytes.extend_from_slice(&idx.to_le_bytes());
            }
        }
    }
    Ok(CompactIndexData {
        format,
        index_count,
        bytes,
        unpadded_bytes,
        baseline_u32_bytes,
        saved_bytes,
    })
}

/// Snapshot telemetry proving native `IndexFormat::Uint16` adoption and bandwidth savings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IndexFormatTelemetry {
    pub active_format_is_u16: bool,
    pub active_stride_bytes: u64,
    pub active_unpadded_bytes: u64,
    pub active_baseline_u32_bytes: u64,
    pub active_saved_bytes: u64,
    pub u16_index_meshes_count: u64,
    pub u32_index_meshes_count: u64,
    pub index_bandwidth_saved_bytes: u64,
}

/// Pure zero-GPU-allocation telemetry tracker matching `etalon_render::mesh::MeshBuffers`'s
/// native `IndexFormat::Uint16` / `Uint32` packing inside `mesh.index_buf`.
pub(in crate::render::gpu) struct CompactIndexSidecar {
    pub(in crate::render::gpu) format: etalon::IndexFormat,
    pub(in crate::render::gpu) mesh_generation: u64,
    pub(in crate::render::gpu) index_count: u32,
    pub(in crate::render::gpu) unpadded_bytes: u64,
    pub(in crate::render::gpu) baseline_u32_bytes: u64,
    pub(in crate::render::gpu) saved_bytes: u64,
    pub(in crate::render::gpu) u16_index_meshes_count: u64,
    pub(in crate::render::gpu) u32_index_meshes_count: u64,
    pub(in crate::render::gpu) cumulative_saved_bytes: u64,
}

impl Default for CompactIndexSidecar {
    fn default() -> Self {
        Self {
            format: etalon::IndexFormat::Uint32,
            mesh_generation: 0,
            index_count: 0,
            unpadded_bytes: 0,
            baseline_u32_bytes: 0,
            saved_bytes: 0,
            u16_index_meshes_count: 0,
            u32_index_meshes_count: 0,
            cumulative_saved_bytes: 0,
        }
    }
}

impl CompactIndexSidecar {
    /// Records index-format telemetry directly from `(vertex_count, indices)` without allocating
    /// any duplicate GPU buffer or staging `Vec`.
    pub(in crate::render::gpu) fn record_for_mesh(
        &mut self,
        mesh_generation: u64,
        vertex_count: usize,
        indices: &[u32],
    ) -> Result<etalon::IndexFormat, &'static str> {
        let (format, index_count, unpadded_bytes, baseline_u32_bytes, saved_bytes) =
            validate_and_measure_indices(vertex_count, indices)?;
        self.mesh_generation = mesh_generation;
        self.format = format;
        self.index_count = index_count;
        self.unpadded_bytes = unpadded_bytes;
        self.baseline_u32_bytes = baseline_u32_bytes;
        self.saved_bytes = saved_bytes;
        match format {
            etalon::IndexFormat::Uint16 => {
                self.u16_index_meshes_count = self.u16_index_meshes_count.saturating_add(1);
                self.cumulative_saved_bytes =
                    self.cumulative_saved_bytes.saturating_add(saved_bytes);
            }
            etalon::IndexFormat::Uint32 => {
                self.u32_index_meshes_count = self.u32_index_meshes_count.saturating_add(1);
            }
        }
        Ok(format)
    }

    pub(in crate::render::gpu) fn clear_for_generation(&mut self, mesh_generation: u64) {
        self.format = etalon::IndexFormat::Uint32;
        self.mesh_generation = mesh_generation;
        self.index_count = 0;
        self.unpadded_bytes = 0;
        self.baseline_u32_bytes = 0;
        self.saved_bytes = 0;
    }

    #[inline]
    pub(in crate::render::gpu) const fn index_stride_bytes(&self) -> u64 {
        index_stride_bytes(self.format)
    }

    #[inline]
    pub(in crate::render::gpu) fn telemetry(&self) -> IndexFormatTelemetry {
        IndexFormatTelemetry {
            active_format_is_u16: self.format == etalon::IndexFormat::Uint16,
            active_stride_bytes: self.index_stride_bytes(),
            active_unpadded_bytes: self.unpadded_bytes,
            active_baseline_u32_bytes: self.baseline_u32_bytes,
            active_saved_bytes: self.saved_bytes,
            u16_index_meshes_count: self.u16_index_meshes_count,
            u32_index_meshes_count: self.u32_index_meshes_count,
            index_bandwidth_saved_bytes: self.cumulative_saved_bytes,
        }
    }
}
