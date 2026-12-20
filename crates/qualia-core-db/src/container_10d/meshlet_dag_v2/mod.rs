//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! `.10d` `MSHL` v2 Hierarchical Watertight Meshlet Cluster DAG module (`WP-SOTA-14`).

pub mod builder;
pub mod codec;
mod simplify;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use super::cluster_dag_section::ClusterDagSectionError;
use super::header::HeaderParseError;
use super::integrity::IntegrityError;
use super::section::SectionTableError;

pub use builder::build_watertight_mshl_v2_dag;
pub use codec::{
    attach_meshlet_dag_v2_section, decode_meshlet_dag_any, encode_mshl_v2_section,
    mshl_v2_encoded_len, read_meshlet_dag_v2_section,
};
pub use simplify::{verify_cut_watertightness, CutWatertightReport};

pub const MAGIC_MSHL: [u8; 4] = *b"MSHL";
pub const MSHL_VERSION_V1: u32 = 1;
pub const MSHL_VERSION_V2: u32 = 2;

pub const MSHL_V2_HEADER_SIZE: usize = 64;
pub const MSHL_V2_GROUP_SIZE: usize = 48;
pub const MSHL_V2_CLUSTER_SIZE: usize = 80;

pub const MSHL_V2_TARGET_MIN_TRIS: usize = 64;
pub const MSHL_V2_MAX_MESHLET_TRIS: usize = 128;
pub const MSHL_V2_MAX_MESHLET_VERTS: usize = 128;
pub const MSHL_NO_PARENT_GROUP: u32 = u32::MAX;
pub const MSHL_ROOT_ERROR_SENTINEL: f32 = 1.0e30;

pub const MAX_MSHL_V2_GROUPS: usize = 65_536;
pub const MAX_MSHL_V2_CLUSTERS: usize = 262_144;

/// Outer boundaries of every parent group were seam-locked during coarsening.
pub const FLAG_MSHL_SEAM_LOCKED: u32 = 1 << 0;
/// `LOD0` clusters losslessly partition the Master mesh topology.
pub const FLAG_MSHL_LOSSLESS_LOD0: u32 = 1 << 1;
/// Clusters carry validated `cohort_id` bindings linked to `qhmc:StructuralCohortSelector`.
pub const FLAG_MSHL_HAS_COHORTS: u32 = 1 << 2;
pub const MSHL_KNOWN_FLAGS: u32 =
    FLAG_MSHL_SEAM_LOCKED | FLAG_MSHL_LOSSLESS_LOD0 | FLAG_MSHL_HAS_COHORTS;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MshlV2Group {
    pub group_id: u32,
    pub parent_group_id: u32,
    pub lod_level: u32,
    pub first_cluster: u32,
    pub cluster_count: u32,
    pub cohort_id: u32,
    pub error_sphere: [f32; 4],
    pub error_m: f32,
    pub flags: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MshlV2Cluster {
    pub cluster_id: u32,
    pub group_id: u32,
    pub parent_group_id: u32,
    pub lod_level: u32,
    pub cohort_id: u32,
    pub material_slot: u32,
    pub bounding_sphere: [f32; 4],
    pub parent_error_sphere: [f32; 4],
    pub lod_error_self_m: f32,
    pub lod_error_parent_m: f32,
    pub vertex_offset: u32,
    pub triangle_offset: u32,
    pub vertex_count: u16,
    pub triangle_count: u16,
    pub flags: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MshlV2Dag {
    pub version: u32,
    pub flags: u32,
    pub master_vertex_count: u32,
    pub master_triangle_count: u32,
    pub cohort_count: u32,
    pub max_lod_level: u32,
    pub groups: Vec<MshlV2Group>,
    pub clusters: Vec<MshlV2Cluster>,
    pub vertex_indices: Vec<u32>,
    pub triangle_micro_indices: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MshlV2Error {
    BufferTooSmall {
        needed: usize,
        available: usize,
    },
    TrailingBytes {
        expected: usize,
        actual: usize,
    },
    BadMagic([u8; 4]),
    UnsupportedVersion(u32),
    UnknownFlags(u32),
    NonZeroReserved,
    CountLimitExceeded,
    InvalidSphere,
    NonMonotonicError,
    CycleDetected {
        group_id: u32,
    },
    InvalidGroupReference {
        cluster_id: u32,
        group_id: u32,
    },
    InvalidParentReference {
        group_id: u32,
        parent_group_id: u32,
    },
    CohortOutOfRange {
        id: u32,
        cohort_count: u32,
    },
    MeshletLimitsExceeded {
        cluster_id: u32,
        verts: u16,
        tris: u16,
    },
    StreamOutOfBounds {
        cluster_id: u32,
    },
    VertexIndexOutOfRange {
        cluster_id: u32,
        index: u32,
    },
    MicroIndexOutOfRange {
        cluster_id: u32,
        local_index: u8,
    },
    SiblingCutMismatch {
        group_id: u32,
    },
    LegacyClusterDag(ClusterDagSectionError),
    EmptyMesh,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MshlV2ContainerError {
    Header(HeaderParseError),
    Integrity(IntegrityError),
    Section(SectionTableError),
    Dag(MshlV2Error),
    AlreadyPresent,
    Missing,
    TooManySections,
}

impl From<HeaderParseError> for MshlV2ContainerError {
    fn from(v: HeaderParseError) -> Self {
        Self::Header(v)
    }
}
impl From<IntegrityError> for MshlV2ContainerError {
    fn from(v: IntegrityError) -> Self {
        Self::Integrity(v)
    }
}
impl From<SectionTableError> for MshlV2ContainerError {
    fn from(v: SectionTableError) -> Self {
        Self::Section(v)
    }
}
impl From<MshlV2Error> for MshlV2ContainerError {
    fn from(v: MshlV2Error) -> Self {
        Self::Dag(v)
    }
}

#[inline]
pub(super) fn canon_f32(v: f32) -> f32 {
    if v == 0.0 {
        0.0
    } else {
        v
    }
}

#[inline]
fn valid_sphere(s: [f32; 4]) -> bool {
    s.iter().all(|v| v.is_finite()) && s[3] >= 0.0
}

#[inline]
fn valid_error(e: f32, allow_root_sentinel: bool) -> bool {
    if e.is_nan() || e < 0.0 {
        return false;
    }
    if e.is_infinite() {
        return allow_root_sentinel && e.is_sign_positive();
    }
    true
}

impl MshlV2Dag {
    /// Enforces every structural, geometric, cohort, and acyclicity invariant fail-closed.
    pub fn validate(&self) -> Result<(), MshlV2Error> {
        if (self.flags & !MSHL_KNOWN_FLAGS) != 0 {
            return Err(MshlV2Error::UnknownFlags(self.flags & !MSHL_KNOWN_FLAGS));
        }
        if self.groups.len() > MAX_MSHL_V2_GROUPS || self.clusters.len() > MAX_MSHL_V2_CLUSTERS {
            return Err(MshlV2Error::CountLimitExceeded);
        }
        if self.version != MSHL_VERSION_V2 && self.version != MSHL_VERSION_V1 {
            return Err(MshlV2Error::UnsupportedVersion(self.version));
        }
        let enforce_cohorts = (self.flags & FLAG_MSHL_HAS_COHORTS) != 0;
        let max_cohort = if enforce_cohorts {
            self.cohort_count
        } else {
            self.cohort_count.max(1)
        };

        for (idx, g) in self.groups.iter().enumerate() {
            if g.group_id as usize != idx {
                return Err(MshlV2Error::InvalidGroupReference {
                    cluster_id: 0,
                    group_id: g.group_id,
                });
            }
            if !valid_sphere(g.error_sphere) || !valid_error(g.error_m, false) {
                return Err(MshlV2Error::InvalidSphere);
            }
            if enforce_cohorts && g.cohort_id >= max_cohort {
                return Err(MshlV2Error::CohortOutOfRange {
                    id: g.cohort_id,
                    cohort_count: self.cohort_count,
                });
            }
            if g.parent_group_id != MSHL_NO_PARENT_GROUP {
                let p_idx = g.parent_group_id as usize;
                let Some(parent) = self.groups.get(p_idx) else {
                    return Err(MshlV2Error::InvalidParentReference {
                        group_id: g.group_id,
                        parent_group_id: g.parent_group_id,
                    });
                };
                if parent.lod_level <= g.lod_level || parent.error_m <= g.error_m {
                    return Err(MshlV2Error::NonMonotonicError);
                }
            }
        }

        // Explicit 3-color cycle detection across parent_group_id pointers.
        let mut color = vec![0u8; self.groups.len()];
        for start in 0..self.groups.len() {
            if color[start] != 0 {
                continue;
            }
            let mut cur = start;
            let mut path = Vec::new();
            loop {
                if color[cur] == 1 {
                    return Err(MshlV2Error::CycleDetected {
                        group_id: cur as u32,
                    });
                }
                if color[cur] == 2 {
                    break;
                }
                color[cur] = 1;
                path.push(cur);
                let next = self.groups[cur].parent_group_id;
                if next == MSHL_NO_PARENT_GROUP {
                    break;
                }
                cur = next as usize;
            }
            for node in path {
                color[node] = 2;
            }
        }

        let mut group_sibling_ref: HashMap<u32, (u32, [u32; 4], u32, u32)> = HashMap::new();
        for c in &self.clusters {
            if !valid_sphere(c.bounding_sphere)
                || !valid_sphere(c.parent_error_sphere)
                || !valid_error(c.lod_error_self_m, false)
                || !valid_error(c.lod_error_parent_m, true)
            {
                return Err(MshlV2Error::InvalidSphere);
            }
            if c.lod_error_parent_m <= c.lod_error_self_m {
                return Err(MshlV2Error::NonMonotonicError);
            }
            if enforce_cohorts && c.cohort_id >= max_cohort {
                return Err(MshlV2Error::CohortOutOfRange {
                    id: c.cohort_id,
                    cohort_count: self.cohort_count,
                });
            }
            if self.version == MSHL_VERSION_V2 {
                let g = self.groups.get(c.group_id as usize).ok_or(
                    MshlV2Error::InvalidGroupReference {
                        cluster_id: c.cluster_id,
                        group_id: c.group_id,
                    },
                )?;
                if g.parent_group_id != c.parent_group_id
                    || g.lod_level != c.lod_level
                    || canon_f32(c.lod_error_self_m).to_bits() != canon_f32(g.error_m).to_bits()
                {
                    return Err(MshlV2Error::SiblingCutMismatch {
                        group_id: c.group_id,
                    });
                }
                if g.parent_group_id == MSHL_NO_PARENT_GROUP {
                    if c.lod_error_parent_m < 1.0e20 && !c.lod_error_parent_m.is_infinite() {
                        return Err(MshlV2Error::NonMonotonicError);
                    }
                } else {
                    if !c.lod_error_parent_m.is_finite() {
                        return Err(MshlV2Error::NonMonotonicError);
                    }
                    let parent = &self.groups[g.parent_group_id as usize];
                    let parent_sphere_bits = parent.error_sphere.map(|v| canon_f32(v).to_bits());
                    let cluster_parent_sphere_bits =
                        c.parent_error_sphere.map(|v| canon_f32(v).to_bits());
                    if cluster_parent_sphere_bits != parent_sphere_bits
                        || canon_f32(c.lod_error_parent_m).to_bits()
                            != canon_f32(parent.error_m).to_bits()
                    {
                        return Err(MshlV2Error::SiblingCutMismatch {
                            group_id: c.group_id,
                        });
                    }
                }
                let sig = (
                    c.parent_group_id,
                    c.parent_error_sphere.map(|v| canon_f32(v).to_bits()),
                    canon_f32(c.lod_error_self_m).to_bits(),
                    canon_f32(c.lod_error_parent_m).to_bits(),
                );
                if let Some(&prev) = group_sibling_ref.get(&c.group_id) {
                    if prev != sig {
                        return Err(MshlV2Error::SiblingCutMismatch {
                            group_id: c.group_id,
                        });
                    }
                } else {
                    group_sibling_ref.insert(c.group_id, sig);
                }
                if c.vertex_count == 0
                    || usize::from(c.vertex_count) > MSHL_V2_MAX_MESHLET_VERTS
                    || c.triangle_count == 0
                    || usize::from(c.triangle_count) > MSHL_V2_MAX_MESHLET_TRIS
                {
                    return Err(MshlV2Error::MeshletLimitsExceeded {
                        cluster_id: c.cluster_id,
                        verts: c.vertex_count,
                        tris: c.triangle_count,
                    });
                }
                let v_start = c.vertex_offset as usize;
                let v_end = v_start.checked_add(usize::from(c.vertex_count)).ok_or(
                    MshlV2Error::StreamOutOfBounds {
                        cluster_id: c.cluster_id,
                    },
                )?;
                let t_start = c.triangle_offset as usize;
                let t_end = t_start
                    .checked_add(usize::from(c.triangle_count) * 3)
                    .ok_or(MshlV2Error::StreamOutOfBounds {
                        cluster_id: c.cluster_id,
                    })?;
                if v_end > self.vertex_indices.len() || t_end > self.triangle_micro_indices.len() {
                    return Err(MshlV2Error::StreamOutOfBounds {
                        cluster_id: c.cluster_id,
                    });
                }
                for &v_idx in &self.vertex_indices[v_start..v_end] {
                    if v_idx >= self.master_vertex_count {
                        return Err(MshlV2Error::VertexIndexOutOfRange {
                            cluster_id: c.cluster_id,
                            index: v_idx,
                        });
                    }
                }
                for &local_idx in &self.triangle_micro_indices[t_start..t_end] {
                    if u16::from(local_idx) >= c.vertex_count {
                        return Err(MshlV2Error::MicroIndexOutOfRange {
                            cluster_id: c.cluster_id,
                            local_index: local_idx,
                        });
                    }
                }
            }
        }
        Ok(())
    }

    pub fn cluster_triangles(&self, cluster_idx: usize) -> Vec<[u32; 3]> {
        let Some(c) = self.clusters.get(cluster_idx) else {
            return Vec::new();
        };
        let v_off = c.vertex_offset as usize;
        let Some(v_end) = v_off.checked_add(usize::from(c.vertex_count)) else {
            return Vec::new();
        };
        let t_off = c.triangle_offset as usize;
        let Some(t_end) = t_off.checked_add(usize::from(c.triangle_count) * 3) else {
            return Vec::new();
        };
        let (Some(verts), Some(micro)) = (
            self.vertex_indices.get(v_off..v_end),
            self.triangle_micro_indices.get(t_off..t_end),
        ) else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(usize::from(c.triangle_count));
        for tri in micro.chunks_exact(3) {
            let (Some(&a), Some(&b), Some(&d)) = (
                verts.get(usize::from(tri[0])),
                verts.get(usize::from(tri[1])),
                verts.get(usize::from(tri[2])),
            ) else {
                return Vec::new();
            };
            out.push([a, b, d]);
        }
        out
    }

    pub fn reconstruct_lod0_triangles(&self) -> Vec<[u32; 3]> {
        let mut out = Vec::with_capacity(self.master_triangle_count as usize);
        for (idx, c) in self.clusters.iter().enumerate() {
            if c.lod_level == 0 {
                out.extend(self.cluster_triangles(idx));
            }
        }
        out
    }

    pub fn build_gpu_cluster_buffers(&self) -> (Vec<u32>, Vec<etalon_render::MeshletClusterGpu>) {
        let mut indices = Vec::new();
        let mut gpu_clusters = Vec::with_capacity(self.clusters.len());
        for (idx, c) in self.clusters.iter().enumerate() {
            let first_index = indices.len() as u32;
            let tris = self.cluster_triangles(idx);
            for tri in &tris {
                indices.extend_from_slice(tri);
            }
            let group_sphere = self
                .groups
                .get(c.group_id as usize)
                .map(|g| g.error_sphere)
                .unwrap_or(c.bounding_sphere);
            gpu_clusters.push(etalon_render::MeshletClusterGpu {
                group_error_sphere: group_sphere,
                parent_error_sphere: c.parent_error_sphere,
                error_params: [
                    c.lod_error_self_m,
                    if c.lod_error_parent_m.is_infinite() {
                        MSHL_ROOT_ERROR_SENTINEL
                    } else {
                        c.lod_error_parent_m
                    },
                    0.0,
                    0.0,
                ],
                draw_meta: [
                    first_index,
                    (tris.len() * 3) as u32,
                    c.lod_level,
                    c.cohort_id,
                ],
                dag_meta: [c.group_id, c.parent_group_id, c.cluster_id, c.material_slot],
            });
        }
        (indices, gpu_clusters)
    }
}
