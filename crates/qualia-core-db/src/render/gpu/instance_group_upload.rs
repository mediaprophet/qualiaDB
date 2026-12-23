//! Grouped prototype instance admission, delta-slice updates (`update_mesh_instance_slice`),
//! and stowed-sentinel (`scale <= 0.0105`) shadow/forward culling for `PortalGpu`.

use super::{instance_groups::*, PortalGpu};
use crate::render::instance_culling::GpuInstanceRecord;

impl PortalGpu {
    /// Refresh the matrices of admitted native instances while retaining their draw groups and IDs.
    pub fn update_semantic_assembly_instances(
        &mut self,
        records: &[GpuInstanceRecord],
    ) -> Result<(), String> {
        if self.mesh_instance_groups.is_empty() || records.len() != self.mesh_instance_source.len()
        {
            return Err(
                "Semantic assembly motion requires matching admitted instance groups".into(),
            );
        }
        if records
            .iter()
            .zip(&self.mesh_instance_source)
            .any(|(record, prior)| record.semantic_id_words != prior.semantic_id_words)
        {
            return Err("Semantic assembly motion changed an admitted instance identity".into());
        }
        let bounds = world_bounds(&self.mesh_instance_groups, records)
            .ok_or("Non-finite animated assembly bounds")?;

        let mut next_groups = self.mesh_instance_groups.clone();
        let mut shadow_records = Vec::with_capacity(records.len());
        compact_group_shadow_casters(&mut next_groups, records, &mut shadow_records);
        let shadow_packed = bytemuck::cast_slice(&shadow_records);

        self.visible_mesh_instances
            .replace_culled_packed(
                &self.device,
                &self.queue,
                &self.mesh_instance_layout,
                shadow_packed,
            )
            .map_err(|error| format!("Semantic assembly visibility upload: {error:?}"))?;
        if let Err(error) = self.mesh_instances.replace_culled_packed(
            &self.device,
            &self.queue,
            &self.mesh_instance_layout,
            shadow_packed,
        ) {
            let old = bytemuck::cast_slice(&self.mesh_instance_source);
            let _ = self.visible_mesh_instances.replace_culled_packed(
                &self.device,
                &self.queue,
                &self.mesh_instance_layout,
                old,
            );
            return Err(format!("Semantic assembly shadow upload: {error:?}"));
        }
        self.mesh_instance_groups = next_groups;
        self.mesh_instance_source.copy_from_slice(records);
        self.mesh_base_aabb = Some(crate::render::physics::Aabb {
            min: bounds.0,
            max: bounds.1,
        });
        self.last_visibility_key = None;
        self.shadow_map_dirty = true;
        Ok(())
    }

    /// Descriptors partition index and ABI-record streams as `[first_index, count, first_record, count]`.
    pub fn set_mesh_instance_groups_packed(
        &mut self,
        descriptors: &[u32],
        packed_records: &[u8],
    ) -> Result<(), String> {
        let stride = std::mem::size_of::<GpuInstanceRecord>();
        if packed_records.len() % stride != 0 {
            return Err("invalid native instance record byte length".into());
        }
        let count = packed_records.len() / stride;
        if count == 0 || count > 10_000 {
            return Err("native prototype record count outside 1..=10000".into());
        }
        etalon_render::instance_stream::validate_dirty_ranges_packed(
            packed_records,
            &[etalon_render::instance_stream::DirtyInstanceRange::new(
                0,
                count as u32,
            )],
        )
        .map_err(|e| format!("invalid prototype instance: {e:?}"))?;
        let mesh = self
            .mesh
            .as_ref()
            .ok_or("instance groups require an admitted mesh")?;
        let mut groups = compile_groups(descriptors, &mesh.cpu_positions, &mesh.cpu_indices, count)
            .map_err(String::from)?;
        let records: Vec<GpuInstanceRecord> = packed_records
            .chunks_exact(stride)
            .map(bytemuck::pod_read_unaligned)
            .collect();
        let bounds = world_bounds(&groups, &records).ok_or("nonfinite instanced world bounds")?;

        let mut shadow_records = Vec::with_capacity(records.len());
        compact_group_shadow_casters(&mut groups, &records, &mut shadow_records);
        let shadow_packed = bytemuck::cast_slice(&shadow_records);

        self.visible_mesh_instances
            .replace_culled_packed(
                &self.device,
                &self.queue,
                &self.mesh_instance_layout,
                shadow_packed,
            )
            .map_err(|e| format!("instance stream admission: {e:?}"))?;
        self.mesh_instances
            .replace_culled_packed(
                &self.device,
                &self.queue,
                &self.mesh_instance_layout,
                shadow_packed,
            )
            .map_err(|e| format!("shadow instance stream admission: {e:?}"))?;

        self.mesh_instance_source = records;
        self.pick_group_metadata.clear();
        self.pick_group_iris.clear();
        self.mesh_instance_groups = groups;
        self.mesh_base_aabb = Some(crate::render::physics::Aabb {
            min: bounds.0,
            max: bounds.1,
        });
        self.last_visibility_key = None;
        self.shadow_map_dirty = true;
        self.gi_ddgi.mark_bvh_dirty();
        Ok(())
    }

    /// Updates sub-slice `[first_instance .. first_instance + count]` of the resident mesh instance
    /// stream without re-sending static instances across FFI, culling `scale <= 0.0105` sentinels
    /// from both forward visibility and CSM shadow passes.
    pub fn update_mesh_instance_slice(
        &mut self,
        first_instance: u32,
        packed_records: &[u8],
    ) -> Result<(), String> {
        if packed_records.is_empty() {
            return Ok(());
        }
        let stride = std::mem::size_of::<GpuInstanceRecord>();
        if packed_records.len() % stride != 0 {
            return Err("invalid instance slice byte length".into());
        }
        let slice_count = packed_records.len() / stride;
        let first = first_instance as usize;
        let end = first
            .checked_add(slice_count)
            .ok_or("instance slice range overflow")?;
        if end > self.mesh_instance_source.len() {
            return Err(format!(
                "instance slice {first}..{end} exceeds resident instance count {}",
                self.mesh_instance_source.len()
            ));
        }
        etalon_render::instance_stream::validate_dirty_ranges_packed(
            packed_records,
            &[etalon_render::instance_stream::DirtyInstanceRange::new(
                0,
                slice_count as u32,
            )],
        )
        .map_err(|e| format!("invalid instance slice transform: {e:?}"))?;

        let mut unstowed_mask_unchanged = !self.mesh_instance_groups.is_empty()
            && self
                .mesh_instance_groups
                .last()
                .is_some_and(|g| g.shadow.end == self.mesh_instance_source.len() as u32);
        for (i, chunk) in packed_records.chunks_exact(stride).enumerate() {
            let next_rec: GpuInstanceRecord = bytemuck::pod_read_unaligned(chunk);
            let prev_unstowed = instance_record_is_unstowed(&self.mesh_instance_source[first + i]);
            let next_unstowed = instance_record_is_unstowed(&next_rec);
            if !prev_unstowed || !next_unstowed {
                unstowed_mask_unchanged = false;
            }
            self.mesh_instance_source[first + i] = next_rec;
        }

        if unstowed_mask_unchanged {
            // Fast sub-buffer write directly into the exact dirty byte slice `[first..end]`.
            let full_packed = bytemuck::cast_slice(&self.mesh_instance_source);
            self.mesh_instances
                .update_dirty_ranges_packed(
                    &self.device,
                    &self.queue,
                    &self.mesh_instance_layout,
                    full_packed,
                    &[etalon_render::instance_stream::DirtyInstanceRange::new(
                        first_instance,
                        slice_count as u32,
                    )],
                    etalon_render::instance_stream::DirtyUploadPolicy::default(),
                )
                .map_err(|e| format!("instance slice GPU write failed: {e:?}"))?;
        } else if !self.mesh_instance_groups.is_empty() {
            let mut shadow_records = Vec::with_capacity(self.mesh_instance_source.len());
            compact_group_shadow_casters(
                &mut self.mesh_instance_groups,
                &self.mesh_instance_source,
                &mut shadow_records,
            );
            self.mesh_instances
                .replace_culled_packed(
                    &self.device,
                    &self.queue,
                    &self.mesh_instance_layout,
                    bytemuck::cast_slice(&shadow_records),
                )
                .map_err(|e| format!("shadow instance stream update failed: {e:?}"))?;
        } else {
            let shadow_filtered: Vec<GpuInstanceRecord> = self
                .mesh_instance_source
                .iter()
                .copied()
                .filter(instance_record_is_unstowed)
                .collect();
            self.mesh_instances
                .replace_culled_packed(
                    &self.device,
                    &self.queue,
                    &self.mesh_instance_layout,
                    bytemuck::cast_slice(&shadow_filtered),
                )
                .map_err(|e| format!("shadow instance stream update failed: {e:?}"))?;
        }

        if !self.mesh_instance_groups.is_empty() {
            if let Some(bounds) =
                world_bounds(&self.mesh_instance_groups, &self.mesh_instance_source)
            {
                self.mesh_base_aabb = Some(crate::render::physics::Aabb {
                    min: bounds.0,
                    max: bounds.1,
                });
            }
        }
        self.last_visibility_key = None;
        self.shadow_map_dirty = true;
        Ok(())
    }

    pub fn mesh_instance_group_counts(&self) -> (u32, u32, u32, u64) {
        if self.mesh_instance_groups.is_empty() {
            let source = if self.mesh.is_some() {
                self.mesh_instance_source.len() as u32
            } else {
                0
            };
            let visible = if self.mesh.is_some() {
                self.visible_mesh_instances.count()
            } else {
                0
            };
            let triangles = self
                .mesh
                .as_ref()
                .map_or(0, |m| m.cpu_indices.len() as u64 / 3);
            return (0, source, visible, triangles * u64::from(source));
        }
        let triangles = self
            .mesh_instance_groups
            .iter()
            .map(|g| {
                u64::from((g.indices.end - g.indices.start) / 3)
                    * u64::from(g.source.end - g.source.start)
            })
            .sum();
        (
            self.mesh_instance_groups.len() as u32,
            self.mesh_instance_source.len() as u32,
            self.mesh_instance_groups
                .iter()
                .map(|g| g.visible.end - g.visible.start)
                .sum(),
            triangles,
        )
    }

    /// Current forward mesh submission, not pixels, shadow work, or authored expanded totals.
    pub fn mesh_submitted_triangle_count(&self) -> u64 {
        let (_, source, visible, _) = self.mesh_instance_group_counts();
        let triangles = self
            .mesh
            .as_ref()
            .map_or(0, |m| m.cpu_indices.len() as u64 / 3);
        triangle_workload(&self.mesh_instance_groups, triangles, source, visible).1
    }

    pub(super) fn refresh_instance_group_bounds(&mut self) {
        self.refresh_instance_group_bounds_in_vertex_span(0, u32::MAX);
    }

    pub(super) fn refresh_instance_group_bounds_in_vertex_span(
        &mut self,
        first_vertex: u32,
        end_vertex: u32,
    ) {
        if self.mesh_instance_groups.is_empty() || first_vertex >= end_vertex {
            return;
        }
        let Some(mesh) = self.mesh.as_ref() else {
            return;
        };
        let mut any_touched = false;
        for group in &mut self.mesh_instance_groups {
            if group.vertex_max < first_vertex || group.vertex_min >= end_vertex {
                continue;
            }
            if let Ok((min, max)) = geometry_bounds(
                &mesh.cpu_positions,
                &mesh.cpu_indices[group.indices.start as usize..group.indices.end as usize],
            ) {
                group.bounds_min = min;
                group.bounds_max = max;
                any_touched = true;
            }
        }
        if any_touched {
            if let Some((min, max)) =
                world_bounds(&self.mesh_instance_groups, &self.mesh_instance_source)
            {
                self.mesh_base_aabb = Some(crate::render::physics::Aabb { min, max });
            }
        }
    }

    /// Returns `true` if `indices` has at least one active (`scale > 0.0105`) resident instance.
    pub fn has_active_instances_for_index_range(&self, indices: std::ops::Range<u32>) -> bool {
        if self.mesh_instance_groups.is_empty() {
            if self.mesh_instance_source.is_empty() {
                return true;
            }
            return self
                .mesh_instance_source
                .iter()
                .any(instance_record_is_unstowed);
        }
        for group in &self.mesh_instance_groups {
            if group.indices.start < indices.end && group.indices.end > indices.start {
                if !group.shadow.is_empty() {
                    return true;
                }
            }
        }
        false
    }
}
