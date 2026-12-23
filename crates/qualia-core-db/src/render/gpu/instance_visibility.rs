//! Camera-driven visibility submission for the retained instanced mesh.
//!
//! The complete source stream remains resident for cascaded shadow casters. A compact stable
//! subset is uploaded to a second stream for camera-facing forward and AO passes. All host buffers
//! are preallocated at renderer construction, and an unchanged camera/model/mesh key skips work.

use super::*;
use crate::render::instance_culling::{compact_visible_records, select_visible_mesh_instances};

impl PortalGpu {
    /// `update_mesh_instance_visibility`.
    pub(super) fn update_mesh_instance_visibility(&mut self) {
        let view_projection = self.active_camera_uniform(false).view_projection;
        let model_from_mesh = motor_to_mat4_col(self.last_admitted);
        let key = (view_projection, model_from_mesh);
        if self.last_visibility_key == Some(key) {
            return;
        }
        if !self.mesh_instance_groups.is_empty() {
            self.update_group_visibility(model_from_mesh, view_projection);
            return;
        }

        let source_count = self.mesh_instance_source.len();
        let selection = match self.mesh_base_aabb {
            Some(bounds) if self.mesh.is_some() => Some(select_visible_mesh_instances(
                bounds.min,
                bounds.max,
                model_from_mesh,
                view_projection,
                &self.mesh_instance_source,
                &mut self.visible_instance_indices[..source_count],
            )),
            _ => None,
        };
        let raw_visible_count = match selection {
            Some(Ok(count)) => count,
            Some(Err(_)) | None => {
                for (index, output) in self.visible_instance_indices[..source_count]
                    .iter_mut()
                    .enumerate()
                {
                    *output = index as u32;
                }
                source_count
            }
        };
        let mut visible_count = 0usize;
        for read_idx in 0..raw_visible_count {
            let slot = self.visible_instance_indices[read_idx];
            if self
                .mesh_instance_source
                .get(slot as usize)
                .is_some_and(instance_groups::instance_record_is_unstowed)
            {
                self.visible_instance_indices[visible_count] = slot;
                visible_count += 1;
            }
        }

        let compacted = compact_visible_records(
            &self.mesh_instance_source,
            &self.visible_instance_indices[..visible_count],
            &mut self.visible_instance_scratch[..visible_count],
        );
        let compacted_count = if compacted.is_ok() {
            visible_count
        } else {
            let mut count = 0usize;
            for (index, rec) in self.mesh_instance_source.iter().enumerate() {
                if instance_groups::instance_record_is_unstowed(rec) {
                    self.visible_instance_indices[count] = index as u32;
                    self.visible_instance_scratch[count] = *rec;
                    count += 1;
                }
            }
            count
        };
        let packed = bytemuck::cast_slice(&self.visible_instance_scratch[..compacted_count]);
        if self
            .visible_mesh_instances
            .replace_culled_packed(
                &self.device,
                &self.queue,
                &self.mesh_instance_layout,
                packed,
            )
            .is_ok()
        {
            self.last_visibility_key = Some(key);
        } else {
            // The source stream remains the correctness fallback if a device budget changes
            // between scene upload and visibility update. Retry on the next frame.
            self.last_visibility_key = None;
        }
    }
}
