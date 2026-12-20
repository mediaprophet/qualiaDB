//! Copyright (c) 2026 Timothy Charles Holborn. CC BY-NC-ND 4.0.
//!
//! Binary codec and `.10d` container attach/read helpers for `MSHL` v2 (`WP-SOTA-14`),
//! with backward-compatible read support for `MSHL` v1 and `CDAG` v1.

use super::{
    canon_f32, MshlV2Cluster, MshlV2ContainerError, MshlV2Dag, MshlV2Error, MshlV2Group,
    MAGIC_MSHL, MAX_MSHL_V2_CLUSTERS, MAX_MSHL_V2_GROUPS, MSHL_NO_PARENT_GROUP,
    MSHL_ROOT_ERROR_SENTINEL, MSHL_V2_CLUSTER_SIZE, MSHL_V2_GROUP_SIZE, MSHL_V2_HEADER_SIZE,
    MSHL_VERSION_V1, MSHL_VERSION_V2,
};
use crate::container_10d::cluster_dag_section::{decode_cluster_dag_section, MAGIC_CDAG};
use crate::container_10d::header::{Container10dHeader, MAX_SECTION_COUNT};
use crate::container_10d::integrity::{
    compute_whole_file_crc32c, seal_whole_file_crc32c, IntegrityError,
};
use crate::container_10d::section::{
    encode_container, parse_section_table, AlignmentTier, SectionInput, SectionTableError,
    SectionType,
};

#[inline]
fn read_u32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
#[inline]
fn read_u16(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
#[inline]
fn read_f32(b: &[u8], o: usize) -> f32 {
    f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

pub fn mshl_v2_encoded_len(dag: &MshlV2Dag) -> Option<usize> {
    let g = dag.groups.len().checked_mul(MSHL_V2_GROUP_SIZE)?;
    let c = dag.clusters.len().checked_mul(MSHL_V2_CLUSTER_SIZE)?;
    let v = dag.vertex_indices.len().checked_mul(4)?;
    let t = dag.triangle_micro_indices.len();
    MSHL_V2_HEADER_SIZE
        .checked_add(g)?
        .checked_add(c)?
        .checked_add(v)?
        .checked_add(t)
}

pub fn encode_mshl_v2_section(dag: &MshlV2Dag) -> Result<Vec<u8>, MshlV2Error> {
    dag.validate()?;
    if dag.version != MSHL_VERSION_V2 {
        return Err(MshlV2Error::UnsupportedVersion(dag.version));
    }
    let total = mshl_v2_encoded_len(dag).ok_or(MshlV2Error::CountLimitExceeded)?;
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&MAGIC_MSHL);
    out.extend_from_slice(&MSHL_VERSION_V2.to_le_bytes());
    out.extend_from_slice(&dag.flags.to_le_bytes());
    out.extend_from_slice(&dag.master_vertex_count.to_le_bytes());
    out.extend_from_slice(&dag.master_triangle_count.to_le_bytes());
    out.extend_from_slice(&dag.cohort_count.to_le_bytes());
    out.extend_from_slice(&(dag.groups.len() as u32).to_le_bytes());
    out.extend_from_slice(&(dag.clusters.len() as u32).to_le_bytes());
    out.extend_from_slice(&(dag.vertex_indices.len() as u32).to_le_bytes());
    out.extend_from_slice(&(dag.triangle_micro_indices.len() as u32).to_le_bytes());
    out.extend_from_slice(&dag.max_lod_level.to_le_bytes());
    out.extend_from_slice(&[0u8; 20]);

    for g in &dag.groups {
        out.extend_from_slice(&g.group_id.to_le_bytes());
        out.extend_from_slice(&g.parent_group_id.to_le_bytes());
        out.extend_from_slice(&g.lod_level.to_le_bytes());
        out.extend_from_slice(&g.first_cluster.to_le_bytes());
        out.extend_from_slice(&g.cluster_count.to_le_bytes());
        out.extend_from_slice(&g.cohort_id.to_le_bytes());
        for v in g.error_sphere {
            out.extend_from_slice(&canon_f32(v).to_le_bytes());
        }
        out.extend_from_slice(&canon_f32(g.error_m).to_le_bytes());
        out.extend_from_slice(&g.flags.to_le_bytes());
    }
    for c in &dag.clusters {
        out.extend_from_slice(&c.cluster_id.to_le_bytes());
        out.extend_from_slice(&c.group_id.to_le_bytes());
        out.extend_from_slice(&c.parent_group_id.to_le_bytes());
        out.extend_from_slice(&c.lod_level.to_le_bytes());
        out.extend_from_slice(&c.cohort_id.to_le_bytes());
        out.extend_from_slice(&c.material_slot.to_le_bytes());
        for v in c.bounding_sphere {
            out.extend_from_slice(&canon_f32(v).to_le_bytes());
        }
        for v in c.parent_error_sphere {
            out.extend_from_slice(&canon_f32(v).to_le_bytes());
        }
        out.extend_from_slice(&canon_f32(c.lod_error_self_m).to_le_bytes());
        let p_err = if c.lod_error_parent_m.is_infinite() {
            MSHL_ROOT_ERROR_SENTINEL
        } else {
            canon_f32(c.lod_error_parent_m)
        };
        out.extend_from_slice(&p_err.to_le_bytes());
        out.extend_from_slice(&c.vertex_offset.to_le_bytes());
        out.extend_from_slice(&c.triangle_offset.to_le_bytes());
        out.extend_from_slice(&c.vertex_count.to_le_bytes());
        out.extend_from_slice(&c.triangle_count.to_le_bytes());
        out.extend_from_slice(&c.flags.to_le_bytes());
    }
    for &vi in &dag.vertex_indices {
        out.extend_from_slice(&vi.to_le_bytes());
    }
    out.extend_from_slice(&dag.triangle_micro_indices);
    debug_assert_eq!(out.len(), total);
    Ok(out)
}

pub fn decode_meshlet_dag_any(bytes: &[u8]) -> Result<MshlV2Dag, MshlV2Error> {
    if bytes.len() < 8 {
        return Err(MshlV2Error::BufferTooSmall {
            needed: 8,
            available: bytes.len(),
        });
    }
    let magic = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if magic == MAGIC_CDAG {
        return decode_legacy_cdag(bytes);
    }
    if magic != MAGIC_MSHL {
        return Err(MshlV2Error::BadMagic(magic));
    }
    match read_u32(bytes, 4) {
        MSHL_VERSION_V2 => decode_mshl_v2(bytes),
        MSHL_VERSION_V1 => {
            let mut patched = bytes.to_vec();
            patched[0..4].copy_from_slice(&MAGIC_CDAG);
            decode_legacy_cdag(&patched)
        }
        other => Err(MshlV2Error::UnsupportedVersion(other)),
    }
}

fn decode_mshl_v2(bytes: &[u8]) -> Result<MshlV2Dag, MshlV2Error> {
    if bytes.len() < MSHL_V2_HEADER_SIZE {
        return Err(MshlV2Error::BufferTooSmall {
            needed: MSHL_V2_HEADER_SIZE,
            available: bytes.len(),
        });
    }
    if bytes[44..64].iter().any(|&b| b != 0) {
        return Err(MshlV2Error::NonZeroReserved);
    }
    let flags = read_u32(bytes, 8);
    let master_vertex_count = read_u32(bytes, 12);
    let master_triangle_count = read_u32(bytes, 16);
    let cohort_count = read_u32(bytes, 20);
    let group_count = read_u32(bytes, 24) as usize;
    let cluster_count = read_u32(bytes, 28) as usize;
    let v_count = read_u32(bytes, 32) as usize;
    let t_count = read_u32(bytes, 36) as usize;
    let max_lod_level = read_u32(bytes, 40);

    if group_count > MAX_MSHL_V2_GROUPS || cluster_count > MAX_MSHL_V2_CLUSTERS {
        return Err(MshlV2Error::CountLimitExceeded);
    }
    let expected = MSHL_V2_HEADER_SIZE
        .checked_add(
            group_count
                .checked_mul(MSHL_V2_GROUP_SIZE)
                .ok_or(MshlV2Error::CountLimitExceeded)?,
        )
        .and_then(|n| n.checked_add(cluster_count.checked_mul(MSHL_V2_CLUSTER_SIZE)?))
        .and_then(|n| n.checked_add(v_count.checked_mul(4)?))
        .and_then(|n| n.checked_add(t_count))
        .ok_or(MshlV2Error::CountLimitExceeded)?;
    if bytes.len() < expected {
        return Err(MshlV2Error::BufferTooSmall {
            needed: expected,
            available: bytes.len(),
        });
    }
    if bytes.len() > expected {
        return Err(MshlV2Error::TrailingBytes {
            expected,
            actual: bytes.len(),
        });
    }

    let mut off = MSHL_V2_HEADER_SIZE;
    let mut groups = Vec::with_capacity(group_count);
    for _ in 0..group_count {
        groups.push(MshlV2Group {
            group_id: read_u32(bytes, off),
            parent_group_id: read_u32(bytes, off + 4),
            lod_level: read_u32(bytes, off + 8),
            first_cluster: read_u32(bytes, off + 12),
            cluster_count: read_u32(bytes, off + 16),
            cohort_id: read_u32(bytes, off + 20),
            error_sphere: [
                read_f32(bytes, off + 24),
                read_f32(bytes, off + 28),
                read_f32(bytes, off + 32),
                read_f32(bytes, off + 36),
            ],
            error_m: read_f32(bytes, off + 40),
            flags: read_u32(bytes, off + 44),
        });
        off += MSHL_V2_GROUP_SIZE;
    }
    let mut clusters = Vec::with_capacity(cluster_count);
    for _ in 0..cluster_count {
        clusters.push(MshlV2Cluster {
            cluster_id: read_u32(bytes, off),
            group_id: read_u32(bytes, off + 4),
            parent_group_id: read_u32(bytes, off + 8),
            lod_level: read_u32(bytes, off + 12),
            cohort_id: read_u32(bytes, off + 16),
            material_slot: read_u32(bytes, off + 20),
            bounding_sphere: [
                read_f32(bytes, off + 24),
                read_f32(bytes, off + 28),
                read_f32(bytes, off + 32),
                read_f32(bytes, off + 36),
            ],
            parent_error_sphere: [
                read_f32(bytes, off + 40),
                read_f32(bytes, off + 44),
                read_f32(bytes, off + 48),
                read_f32(bytes, off + 52),
            ],
            lod_error_self_m: read_f32(bytes, off + 56),
            lod_error_parent_m: read_f32(bytes, off + 60),
            vertex_offset: read_u32(bytes, off + 64),
            triangle_offset: read_u32(bytes, off + 68),
            vertex_count: read_u16(bytes, off + 72),
            triangle_count: read_u16(bytes, off + 74),
            flags: read_u32(bytes, off + 76),
        });
        off += MSHL_V2_CLUSTER_SIZE;
    }
    let mut vertex_indices = Vec::with_capacity(v_count);
    for _ in 0..v_count {
        vertex_indices.push(read_u32(bytes, off));
        off += 4;
    }
    let triangle_micro_indices = bytes[off..off + t_count].to_vec();
    let dag = MshlV2Dag {
        version: MSHL_VERSION_V2,
        flags,
        master_vertex_count,
        master_triangle_count,
        cohort_count,
        max_lod_level,
        groups,
        clusters,
        vertex_indices,
        triangle_micro_indices,
    };
    dag.validate()?;
    Ok(dag)
}

fn decode_legacy_cdag(bytes: &[u8]) -> Result<MshlV2Dag, MshlV2Error> {
    use crate::container_10d::cluster_dag_section::{
        MeshletClusterNode, CLUSTER_DAG_HEADER_SIZE, MESHLET_CLUSTER_NODE_SIZE,
    };
    if bytes.len() < CLUSTER_DAG_HEADER_SIZE {
        return Err(MshlV2Error::BufferTooSmall {
            needed: CLUSTER_DAG_HEADER_SIZE,
            available: bytes.len(),
        });
    }
    let max_nodes = (bytes.len() - CLUSTER_DAG_HEADER_SIZE) / MESHLET_CLUSTER_NODE_SIZE;
    let mut nodes = vec![bytemuck::Zeroable::zeroed(); max_nodes];
    let (hdr, count) =
        decode_cluster_dag_section(bytes, &mut nodes).map_err(MshlV2Error::LegacyClusterDag)?;
    let clusters = nodes[..count]
        .iter()
        .enumerate()
        .map(|(idx, n): (usize, &MeshletClusterNode)| MshlV2Cluster {
            cluster_id: idx as u32,
            group_id: idx as u32,
            parent_group_id: MSHL_NO_PARENT_GROUP,
            lod_level: u32::from(n.lod_level),
            cohort_id: 0,
            material_slot: u32::from(n.material_slot),
            bounding_sphere: n.bounding_sphere,
            parent_error_sphere: n.parent_error_sphere,
            lod_error_self_m: n.lod_error_self,
            lod_error_parent_m: n.lod_error_parent,
            vertex_offset: n.vertex_data_offset,
            triangle_offset: n.triangle_data_offset,
            vertex_count: u16::from(n.vertex_count),
            triangle_count: u16::from(n.triangle_count),
            flags: 0,
        })
        .collect();
    let dag = MshlV2Dag {
        version: MSHL_VERSION_V1,
        flags: 0,
        master_vertex_count: 0,
        master_triangle_count: 0,
        cohort_count: 1,
        max_lod_level: u32::from(hdr.max_lod_depth),
        groups: Vec::new(),
        clusters,
        vertex_indices: Vec::new(),
        triangle_micro_indices: Vec::new(),
    };
    dag.validate()?;
    Ok(dag)
}

pub fn attach_meshlet_dag_v2_section(
    container: &[u8],
    dag: &MshlV2Dag,
) -> Result<Vec<u8>, MshlV2ContainerError> {
    let header = Container10dHeader::parse(container)?;
    let actual_crc = compute_whole_file_crc32c(container);
    if actual_crc != header.header_crc32c {
        return Err(IntegrityError::WholeFileCrcMismatch {
            expected: header.header_crc32c,
            got: actual_crc,
        }
        .into());
    }
    let descriptors = parse_section_table(container, &header)?;
    if descriptors
        .iter()
        .any(|d| d.typ() == Some(SectionType::ClusterDag))
    {
        return Err(MshlV2ContainerError::AlreadyPresent);
    }
    if descriptors.len() >= MAX_SECTION_COUNT as usize {
        return Err(MshlV2ContainerError::TooManySections);
    }
    let dag_bytes = encode_mshl_v2_section(dag)?;
    let mut inputs = Vec::with_capacity(descriptors.len() + 1);
    for d in descriptors {
        let start = d.byte_offset as usize;
        let end = start
            .checked_add(d.byte_length as usize)
            .filter(|&e| e <= container.len())
            .ok_or(SectionTableError::OutOfBounds {
                index: 0,
                offset: d.byte_offset,
                length: d.byte_length,
                file_len: container.len(),
            })?;
        inputs.push(SectionInput {
            section_type: d.typ().ok_or(SectionTableError::UndefinedSectionType {
                index: 0,
                got: d.section_type,
            })?,
            alignment_tier: d.tier().ok_or(SectionTableError::UndefinedAlignmentTier {
                index: 0,
                got: d.alignment_tier,
            })?,
            stride: d.stride,
            element_count: d.element_count,
            payload: &container[start..end],
        });
    }
    inputs.push(SectionInput {
        section_type: SectionType::ClusterDag,
        alignment_tier: AlignmentTier::CacheLine,
        stride: 0,
        element_count: 0,
        payload: &dag_bytes,
    });
    let needed = match encode_container(&header, &inputs, &mut []) {
        Err(SectionTableError::OutputBufferTooSmall { needed, .. }) => needed,
        Ok(size) => size,
        Err(err) => return Err(err.into()),
    };
    let mut output = vec![0u8; needed];
    let written = encode_container(&header, &inputs, &mut output)?;
    output.truncate(written);
    seal_whole_file_crc32c(&mut output);
    Ok(output)
}

pub fn read_meshlet_dag_v2_section(container: &[u8]) -> Result<MshlV2Dag, MshlV2ContainerError> {
    let header = Container10dHeader::parse(container)?;
    let actual_crc = compute_whole_file_crc32c(container);
    if actual_crc != header.header_crc32c {
        return Err(IntegrityError::WholeFileCrcMismatch {
            expected: header.header_crc32c,
            got: actual_crc,
        }
        .into());
    }
    let descriptors = parse_section_table(container, &header)?;
    let d = descriptors
        .iter()
        .find(|d| d.typ() == Some(SectionType::ClusterDag))
        .ok_or(MshlV2ContainerError::Missing)?;
    let start = d.byte_offset as usize;
    let end = start
        .checked_add(d.byte_length as usize)
        .filter(|&e| e <= container.len())
        .ok_or(SectionTableError::OutOfBounds {
            index: 0,
            offset: d.byte_offset,
            length: d.byte_length,
            file_len: container.len(),
        })?;
    Ok(decode_meshlet_dag_any(&container[start..end])?)
}
