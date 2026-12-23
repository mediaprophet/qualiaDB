use super::*;

#[wasm_bindgen]
impl QualiaPortal {
    /// Bind exact prototype triangle spans to disjoint native instance-record spans on WebGPU
    /// (`PortalGpu`) or WebGL2 (`AnatomyWebGl2` hardware `drawElementsInstanced`).
    pub fn set_mesh_instance_groups(
        &mut self,
        abi_version: u32,
        descriptors: &[u32],
        packed_records: &[u8],
    ) -> Result<JsValue, JsValue> {
        if !self.preserve_authored_frame {
            return Err(JsValue::from_str(
                "prototype groups require the preserved authored scene frame",
            ));
        }
        if abi_version != crate::render::instance_culling::GPU_INSTANCE_RECORD_ABI_VERSION {
            return Err(JsValue::from_str(
                "mesh_instance_record_abi_version_unsupported",
            ));
        }
        self.adopt_pending_gpu();
        let (groups, source, visible, triangles) = if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_mesh_instance_groups_packed(descriptors, packed_records)
                .map_err(|e| JsValue::from_str(&e))?;
            gpu.mesh_instance_group_counts()
        } else if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            webgl2
                .set_mesh_instance_groups_packed(descriptors, packed_records)
                .map_err(|e| JsValue::from_str(&e))?;
            webgl2.mesh_instance_group_counts()
        } else {
            return Err(JsValue::from_str("native GPU instance groups unavailable"));
        };
        let receipt = js_sys::Object::new();
        for (key, value) in [
            ("prototype_groups", groups as f64),
            ("source_instances", source as f64),
            ("visible_instances", visible as f64),
            ("expanded_triangles", triangles as f64),
        ] {
            Reflect::set(&receipt, &key.into(), &JsValue::from_f64(value))?;
        }
        Reflect::set(
            &receipt,
            &"frame".into(),
            &"preserved authored coordinates".into(),
        )?;
        Ok(receipt.into())
    }

    /// Updates sub-slice `[first_instance .. first_instance + count]` of the resident mesh instance
    /// stream on WebGPU (`PortalGpu`) or WebGL2 (`AnatomyWebGl2`) without re-sending static
    /// instances across WASM FFI.
    pub fn update_mesh_instance_slice(
        &mut self,
        first_instance: u32,
        packed_records: &[u8],
    ) -> Result<(), JsValue> {
        if !self.preserve_authored_frame {
            return Err(JsValue::from_str(
                "prototype groups require the preserved authored scene frame",
            ));
        }
        self.adopt_pending_gpu();
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.update_mesh_instance_slice(first_instance, packed_records)
                .map_err(|e| JsValue::from_str(&e))
        } else if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            webgl2
                .update_mesh_instance_slice(first_instance, packed_records)
                .map_err(|e| JsValue::from_str(&e))
        } else {
            Err(JsValue::from_str("native GPU instance groups unavailable"))
        }
    }

    /// Uploads packed 12-float clustered local/spot lights (`[pos_x, pos_y, pos_z, range_m,
    /// color_r, color_g, color_b, intensity, dir_x, dir_y, dir_z, cone_cos]`) for `cluster_light.wgsl`.
    pub fn set_scene_lights_packed(&mut self, lights_f32: &[f32]) {
        self.adopt_pending_gpu();
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_scene_lights_packed(lights_f32);
        }
    }

    /// Clears all active clustered local/spot scene lights.
    pub fn clear_scene_lights(&mut self) {
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.clear_scene_lights();
        }
    }

    /// Modulates base terrain organ (`0 .. base_organ_index_end`) opacity (`[0.15, 1.0]`,
    /// semi-translucent when `< 0.99`) for live Rhizosphere X-Ray ground cutaway on WebGPU & WebGL2.
    pub fn set_ground_cutaway_opacity(&mut self, opacity: f32) {
        self.adopt_pending_gpu();
        if let Some(gpu) = self.gpu.as_mut() {
            gpu.set_ground_cutaway_opacity(opacity);
        }
        if let Some(webgl2) = self.anatomy_webgl2.as_mut() {
            webgl2.set_ground_cutaway_opacity(opacity);
        }
    }
}
