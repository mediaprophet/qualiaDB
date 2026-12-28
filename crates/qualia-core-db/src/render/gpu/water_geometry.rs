//! Persistent HMC water geometry upload, draw recording, PortalGpu API, and tests.

use super::*;

impl WaterGpu {
    /// `replace_geometry`.
    pub(in crate::render::gpu) fn replace_geometry(
        &mut self,
        device: &etalon::Device,
        positions: &[[f32; 3]],
        indices: &[u32],
    ) -> Result<(), String> {
        self.replace_geometry_with_budget(device, positions, indices, u64::MAX)
    }

    /// `replace_geometry_with_budget`.
    pub(in crate::render::gpu) fn replace_geometry_with_budget(
        &mut self,
        device: &etalon::Device,
        positions: &[[f32; 3]],
        indices: &[u32],
        max_bytes: u64,
    ) -> Result<(), String> {
        if positions.is_empty() || indices.is_empty() {
            self.clear_geometry();
            return Ok(());
        }
        let (bytes, key) = geometry_admission(positions, indices, max_bytes)?;
        if self.geometry_key == Some(key)
            && self.index_count == u32::try_from(indices.len()).unwrap_or(u32::MAX)
        {
            return Ok(());
        }
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for position in positions {
            min[0] = min[0].min(position[0]);
            min[1] = min[1].min(position[2]);
            max[0] = max[0].max(position[0]);
            max[1] = max[1].max(position[2]);
        }
        let span = [
            (max[0] - min[0]).max(f32::EPSILON),
            (max[1] - min[1]).max(f32::EPSILON),
        ];
        let mut shore = vec![0.0; positions.len()];
        let mut edges = vec![0; indices.len() + positions.len()];
        let mut shore_scale = vec![0.0; positions.len()];
        use crate::render::water_surface::{
            shore_distance_accelerated_into, shore_topology_into, spatial_working_bytes,
            ShoreSpatialScratch,
        };
        use etalon_render::water_surface::{Aabb, BvhNode, Point3};
        let topology = shore_topology_into(positions, indices, &mut edges)
            .map_err(|error| format!("water shoreline topology: {error:?}"))?;
        let boundary = topology.boundary_edges();
        let node_capacity = boundary * 2 - 1;
        let working = positions.len() as u64 * 56
            + indices.len() as u64 * 12
            + spatial_working_bytes(boundary)
                .ok_or_else(|| "water spatial budget overflow".to_owned())? as u64;
        if working > 42 * 1024 * 1024 {
            return Err("water spatial upload pass exceeds 42 MiB".into());
        }
        let zero = Aabb::new(Point3::new(0.0, 0.0, 0.0), Point3::new(0.0, 0.0, 0.0));
        let mut bounds = vec![zero; boundary];
        let mut nodes = vec![BvhNode::default(); node_capacity];
        let mut order = vec![0; boundary];
        let mut morton = vec![0; boundary];
        let mut sorting = vec![0; boundary];
        let mut components = vec![0; node_capacity];
        let shoreline = shore_distance_accelerated_into(
            positions,
            &topology,
            &mut shore,
            &mut shore_scale,
            ShoreSpatialScratch {
                bounds: &mut bounds,
                nodes: &mut nodes,
                primitive_order: &mut order,
                morton: &mut morton,
                sort_order: &mut sorting,
                node_components: &mut components,
            },
        )
        .map_err(|error| format!("water spatial shoreline: {error:?}"))?;
        let vertices: Vec<WaterVertex> = positions
            .iter()
            .zip(shore.iter().zip(&shore_scale))
            .map(|(position, (shore, shore_scale))| WaterVertex {
                position: *position,
                uv: [
                    (position[0] - min[0]) / span[0],
                    (position[2] - min[1]) / span[1],
                ],
                shore_distance: *shore,
                shore_scale: *shore_scale,
            })
            .collect();
        let reservation = global_vram_ledger()
            .try_reserve_graphics(VramResourceClass::Geometry, bytes)
            .map_err(|error| format!("HMC water geometry admission failed: {error}"))?;
        let vertex_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("qualia-water-vertices"),
            contents: bytemuck::cast_slice(&vertices),
            usage: etalon::BufferUsages::VERTEX,
        });
        let index_buf = device.create_buffer_init(&etalon::util::BufferInitDescriptor {
            label: Some("qualia-water-indices"),
            contents: bytemuck::cast_slice(indices),
            usage: etalon::BufferUsages::INDEX,
        });
        self.vertex_buf = Some(vertex_buf);
        if self.uniform.wave[3] < etalon_render::water_surface::FLOW_ANGLE_BIAS {
            self.uniform.wave[3] = (shoreline.max_distance * 0.22).clamp(0.0001, 0.008);
        }
        // viewport[3] signals a valid post-opaque scene/depth snapshot (> 0.5), never shoreline distance.
        self.uniform.viewport[3] =
            if !self.seam_safe_refraction_disabled && self.has_real_scene_copy() {
                1.0
            } else {
                0.0
            };
        self.index_buf = Some(index_buf);
        self.index_count =
            u32::try_from(indices.len()).map_err(|_| "water index count overflow")?;
        self.geometry_key = Some(key);
        self.geometry_bytes = bytes;
        self.shoreline_edges = shoreline.boundary_edges as u32;
        self.shoreline_evaluations = shoreline.segment_evaluations;
        self.shoreline_working_bytes = working;
        self.geometry_generation = self.geometry_generation.wrapping_add(1);
        self._geometry_reservation = Some(reservation);
        Ok(())
    }

    fn clear_geometry(&mut self) {
        self.vertex_buf = None;
        self.index_buf = None;
        self.index_count = 0;
        self.geometry_key = None;
        self.geometry_bytes = 0;
        self.shoreline_edges = 0;
        self.shoreline_evaluations = 0;
        self.shoreline_working_bytes = 0;
        self.geometry_generation = self.geometry_generation.wrapping_add(1);
        self._geometry_reservation = None;
    }

    /// `record`.
    pub(in crate::render::gpu) fn record<'a>(
        &'a self,
        pass: &mut etalon::RenderPass<'a>,
        mesh_frame_bind: &'a etalon::BindGroup,
        mesh_model_bind: &'a etalon::BindGroup,
        hdr: bool,
        reverse_z: bool,
    ) -> bool {
        let (Some(vertex_buf), Some(index_buf)) =
            (self.vertex_buf.as_ref(), self.index_buf.as_ref())
        else {
            return false;
        };
        let pipeline = match (hdr, reverse_z) {
            (true, true) => self
                .pipeline_hdr_rev_z
                .as_ref()
                .unwrap_or(&self.pipeline_rev_z),
            (false, true) => &self.pipeline_rev_z,
            (true, false) => self.pipeline_hdr.as_ref().unwrap_or(&self.pipeline),
            (false, false) => &self.pipeline,
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, mesh_frame_bind, &[]);
        pass.set_bind_group(1, mesh_model_bind, &[]);
        pass.set_bind_group(2, &self.uniform_bind, &[]);
        pass.set_vertex_buffer(0, vertex_buf.slice(..));
        pass.set_index_buffer(index_buf.slice(..), etalon::IndexFormat::Uint32);
        pass.draw_indexed(0..self.index_count, 0, 0..1);
        true
    }
}

impl PortalGpu {
    /// Uploads water mesh buffers.
    pub fn upload_water_geometry(
        &mut self,
        positions: &[[f32; 3]],
        indices: &[u32],
    ) -> Result<(), String> {
        self.water
            .replace_geometry(&self.device, positions, indices)
    }

    /// Upload persistent water geometry with an explicit admission ceiling.
    /// The previous geometry remains live if validation or budget admission fails.
    pub fn upload_water_geometry_with_budget(
        &mut self,
        positions: &[[f32; 3]],
        indices: &[u32],
        max_bytes: u64,
    ) -> Result<(), String> {
        self.water
            .replace_geometry_with_budget(&self.device, positions, indices, max_bytes)
    }

    /// Drops water geometry.
    pub fn clear_water_geometry(&mut self) {
        let _ = self.water.replace_geometry(&self.device, &[], &[]);
    }

    /// Sets the water surface parameters.
    pub fn set_water_surface(
        &mut self,
        colour: [f32; 3],
        alpha: f32,
        wave_amplitude: f32,
        wave_frequency: f32,
    ) {
        self.water.uniform.colour_alpha = [
            if colour[0].is_finite() {
                colour[0].max(0.0)
            } else {
                0.0
            },
            if colour[1].is_finite() {
                colour[1].max(0.0)
            } else {
                0.0
            },
            if colour[2].is_finite() {
                colour[2].max(0.0)
            } else {
                0.0
            },
            if alpha.is_finite() {
                alpha.clamp(0.0, 1.0)
            } else {
                0.0
            },
        ];
        self.water.uniform.wave[1] = if wave_amplitude.is_finite() {
            wave_amplitude.max(0.0)
        } else {
            0.0
        };
        self.water.uniform.wave[2] = if wave_frequency.is_finite() {
            wave_frequency.max(0.0)
        } else {
            0.0
        };
    }

    /// Select bounded water shading without allocating or rebuilding resources.
    pub fn set_water_quality(&mut self, tier: u32) {
        use etalon_render::water_surface::{
            decode_quality_and_regime, encode_quality_and_regime, AquaQualityTier, AquaRegime,
        };
        let (_, regime) = decode_quality_and_regime(self.water.uniform.quality[0])
            .unwrap_or((AquaQualityTier::Balanced, AquaRegime::Auto));
        let (tier_u32, reflection, foam, shore) = match tier {
            WATER_QUALITY_CINEMATIC => (WATER_QUALITY_CINEMATIC, 0.55, 0.85, 1.0),
            WATER_QUALITY_BALANCED => (WATER_QUALITY_BALANCED, 0.35, 0.60, 0.70),
            _ => (WATER_QUALITY_LOWER, 0.0, 0.25, 0.35),
        };
        let q_tier = AquaQualityTier::from_u32(tier_u32);
        if regime == AquaRegime::Auto {
            self.water.uniform.quality = [tier_u32 as f32, reflection, foam, shore];
        } else {
            let preset = regime.surface_preset();
            let (r_scale, f_scale, s_scale) = q_tier.factors();
            self.water.uniform.quality = [
                encode_quality_and_regime(q_tier, regime),
                (preset.reflection * r_scale).clamp(0.0, 1.0),
                (preset.foam * f_scale).clamp(0.0, 1.0),
                (preset.shore_response * s_scale).clamp(0.0, 1.0),
            ];
        }
    }

    /// Applies an [`etalon_render::water_surface::AquaRegime`] preset (creeks, rivers, running water,
    /// rushing water, rapids, waves, ocean water, surf, or underwater) with an optional flow direction.
    pub fn set_water_regime(
        &mut self,
        regime: etalon_render::water_surface::AquaRegime,
        flow_angle_rad: Option<f32>,
    ) {
        use etalon_render::water_surface::{
            decode_quality_and_regime, AquaQualityTier, FLOW_ANGLE_BIAS,
        };
        let (q_tier, _) = decode_quality_and_regime(self.water.uniform.quality[0])
            .unwrap_or((AquaQualityTier::Balanced, regime));
        if let Ok(built) = regime.build_uniform(q_tier, flow_angle_rad) {
            self.water.uniform.colour_alpha = built.colour_alpha;
            self.water.uniform.wave[1] = built.wave[1];
            self.water.uniform.wave[2] = built.wave[2];
            if flow_angle_rad.is_some() || self.water.uniform.wave[3] >= FLOW_ANGLE_BIAS {
                self.water.uniform.wave[3] = built.wave[3];
            }
            self.water.uniform.quality = built.quality;
            self.water.env_uniform =
                etalon_render::water_surface::AquaEnvironmentUniform::for_regime(regime);
            self.water.env_dirty = true;
        }
    }

    /// Sets the EMF dispersive, CASE-2 bio-geo-optical, weather, and surface-film water environment.
    pub fn set_water_environment(
        &mut self,
        env: etalon_render::water_surface::AquaEnvironmentUniform,
    ) {
        self.water.env_uniform = env;
        self.water.env_dirty = true;
    }

    /// Returns the active EMF and CASE-2 water environment uniform.
    pub fn water_environment(&self) -> &etalon_render::water_surface::AquaEnvironmentUniform {
        &self.water.env_uniform
    }

    /// Replaces the bounded analytic river/coastal obstacle list (boulders, submerged rocks, bridge piers, weirs).
    pub fn set_water_obstacles(
        &mut self,
        obstacles: &[etalon_render::water_surface::AquaObstacle],
    ) {
        self.water.dynamics_uniform.set_obstacles(obstacles);
        self.water.dynamics_dirty = true;
    }

    /// Clears analytic water obstacles.
    pub fn clear_water_obstacles(&mut self) {
        self.water.dynamics_uniform.set_obstacles(&[]);
        self.water.dynamics_dirty = true;
    }

    /// Replaces the bounded dynamic entity wake & radial splash emitters.
    pub fn set_water_wakes(&mut self, wakes: &[etalon_render::water_surface::AquaWake]) {
        self.water.dynamics_uniform.set_wakes(wakes);
        self.water.dynamics_dirty = true;
    }

    /// Clears dynamic water wakes.
    pub fn clear_water_wakes(&mut self) {
        self.water.dynamics_uniform.set_wakes(&[]);
        self.water.dynamics_dirty = true;
    }

    /// Configures the EMF observer spectrum band and Stokes linear polarization analyzer on the water surface.
    pub fn set_water_emf_band(
        &mut self,
        band: etalon_render::water_surface::EmfSpectrumBand,
        stokes_polarizer_gain: f32,
        analyzer_angle_rad: f32,
    ) -> Result<(), etalon_render::water_surface::AquaConfigError> {
        self.water.env_uniform = self.water.env_uniform.with_emf_band(
            band,
            stokes_polarizer_gain,
            analyzer_angle_rad,
        )?;
        self.water.env_dirty = true;
        Ok(())
    }

    /// Configures raindrop capillary impact ripples and travelling wind-gust catspaws.
    pub fn set_water_weather(
        &mut self,
        rain_intensity: f32,
        wind_speed_m_s: f32,
        wind_gustiness: f32,
        wind_angle_rad: f32,
    ) -> Result<(), etalon_render::water_surface::AquaConfigError> {
        self.water.env_uniform = self.water.env_uniform.with_weather(
            rain_intensity,
            wind_speed_m_s,
            wind_gustiness,
            wind_angle_rad,
        )?;
        self.water.env_dirty = true;
        Ok(())
    }

    /// Configures slope-driven cascade/waterfall acceleration and plunge-pool boil parameters.
    pub fn set_water_cascade(
        &mut self,
        cascade_gain: f32,
        plunge_pool_y: f32,
        plunge_pool_radius_m: f32,
    ) -> Result<(), etalon_render::water_surface::AquaConfigError> {
        self.water.env_uniform = self.water.env_uniform.with_cascade(
            cascade_gain,
            plunge_pool_y,
            plunge_pool_radius_m,
        )?;
        self.water.env_dirty = true;
        Ok(())
    }

    /// Returns the active [`etalon_render::water_surface::AquaRegime`].
    pub fn water_regime(&self) -> etalon_render::water_surface::AquaRegime {
        etalon_render::water_surface::decode_quality_and_regime(self.water.uniform.quality[0])
            .map(|(_, regime)| regime)
            .unwrap_or(etalon_render::water_surface::AquaRegime::Auto)
    }

    #[allow(dead_code)]
    /// `PortalGpu::water_geometry_state`.
    pub fn water_geometry_state(&self) -> (u64, u64, u32) {
        (
            self.water.geometry_generation,
            self.water.geometry_bytes,
            self.water.index_count / 3,
        )
    }
    /// Shoreline state `(count, lo, hi)`.
    pub fn water_shoreline_state(&self) -> (u32, u64, u64) {
        (
            self.water.shoreline_edges,
            self.water.shoreline_evaluations,
            self.water.shoreline_working_bytes,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{geometry_admission, geometry_key, WATER_QUALITY_BALANCED, WATER_QUALITY_LOWER};

    #[test]
    fn finite_geometry_is_admitted_and_keyed_deterministically() {
        let positions = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let indices = [0, 1, 2];
        let (bytes, key) = geometry_admission(&positions, &indices, 1024).unwrap();
        assert_eq!(
            bytes,
            3 * std::mem::size_of::<super::WaterVertex>() as u64 + 12
        );
        assert_eq!(key, geometry_key(&positions, &indices));
    }

    #[test]
    fn invalid_geometry_fails_before_gpu_admission() {
        let positions = [[0.0, f32::NAN, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        assert!(geometry_admission(&positions, &[0, 1, 2], 1024).is_err());
        assert!(geometry_admission(&[[0.0, 0.0, 0.0]], &[0, 1, 0], 1024).is_err());
    }

    #[test]
    fn quality_tier_values_remain_explicit_lower_and_balanced() {
        assert_eq!(WATER_QUALITY_LOWER, 0);
        assert_eq!(WATER_QUALITY_BALANCED, 1);
    }
}
