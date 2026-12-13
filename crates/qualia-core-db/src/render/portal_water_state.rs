//! Platform-agnostic water shader, CASE-2 bio-geo-optical, EMF dispersion,
//! obstacle hydrodynamics, and dynamic wake state for `QualiaPortal`.
//!
//! Lives outside the `wasm32`-only `portal` facade so native unit tests verify
//! regime/quality preservation, eucalyptus-blackwater optical profiles, and
//! packed obstacle/wake admission across asynchronous WebGPU adoption/recovery.

use crate::render::water_surface::{
    encode_quality_and_regime, AquaDynamicsUniform, AquaEnvironmentUniform, AquaObstacle,
    AquaObstacleKind, AquaQualityTier, AquaRegime, AquaWake, EmfSpectrumBand, WaterUniformPod,
    MAX_AQUA_OBSTACLES, MAX_AQUA_WAKES,
};

fn extract_metadata_f32(meta: &[u8], key: &[u8]) -> Option<f32> {
    if key.is_empty() || meta.len() < key.len() {
        return None;
    }
    let pos = meta.windows(key.len()).position(|w| w == key)?;
    let mut rest = &meta[pos + key.len()..];
    while let Some(&b) = rest.first() {
        if b == b'"' || b == b':' || b == b' ' || b == b'=' || b == 0 {
            rest = &rest[1..];
        } else {
            break;
        }
    }
    let end = rest
        .iter()
        .position(|&b| !(b.is_ascii_digit() || b == b'.' || b == b'-' || b == b'+' || b == b'e' || b == b'E'))
        .unwrap_or(rest.len())
        .min(32);
    if end == 0 {
        return None;
    }
    core::str::from_utf8(&rest[..end]).ok()?.parse::<f32>().ok()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WaterEmfEnvelopeReceipt {
    pub entry_count: u32,
    pub total_records: u64,
    pub epsilon_relative: f32,
    pub conductivity_s_per_m: f32,
    pub derived_temp_c: f32,
    pub derived_salinity_psu: f32,
}

pub struct PortalWaterState {
    pub positions: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub surface: [f32; 6],
    pub surface_explicit: bool,
    pub quality: u32,
    pub regime: Option<(AquaRegime, Option<f32>)>,
    pub environment: Option<AquaEnvironmentUniform>,
    pub obstacles: Vec<AquaObstacle>,
    pub wakes: Vec<AquaWake>,
    pub emf_receipt: Option<WaterEmfEnvelopeReceipt>,
}

impl Default for PortalWaterState {
    fn default() -> Self {
        Self {
            positions: Vec::new(),
            indices: Vec::new(),
            surface: [0.16, 0.38, 0.42, 0.78, 0.025, 1.0],
            surface_explicit: true,
            quality: 1,
            regime: None,
            environment: None,
            obstacles: Vec::new(),
            wakes: Vec::new(),
            emf_receipt: None,
        }
    }
}

impl PortalWaterState {
    pub fn set_surface(&mut self, surface: [f32; 6], quality: u32) {
        self.surface = surface;
        self.quality = quality;
        self.surface_explicit = true;
    }

    pub fn set_regime(
        &mut self,
        regime: AquaRegime,
        flow_angle_rad: Option<f32>,
    ) -> Result<(), &'static str> {
        if let Some(angle) = flow_angle_rad {
            if !angle.is_finite() {
                return Err("water flow angle must be finite");
            }
        }
        self.regime = Some((regime, flow_angle_rad));
        self.surface_explicit = false;
        self.environment = Some(AquaEnvironmentUniform::for_regime(regime));
        Ok(())
    }

    pub fn set_regime_by_name(
        &mut self,
        name: &str,
        flow_angle_rad: Option<f32>,
    ) -> Result<AquaRegime, &'static str> {
        let regime =
            AquaRegime::parse(name).map_err(|_| "unknown AquaRegime water shader preset")?;
        self.set_regime(regime, flow_angle_rad)?;
        Ok(regime)
    }

    pub fn set_profile(&mut self, profile: &str) -> Result<AquaRegime, &'static str> {
        let trimmed = profile.trim();
        let existing_flow = self.regime.and_then(|(_, angle)| angle);
        let (default_regime, env) = match trimmed {
            "eucalyptus_blackwater" | "eucalyptus-blackwater" | "cotter_blackwater"
            | "australian_river" => (
                AquaRegime::River,
                AquaEnvironmentUniform::eucalyptus_blackwater(),
            ),
            "alluvial_clay_flood" | "alluvial-clay-flood" | "clay_flood" => (
                AquaRegime::RushingWater,
                AquaEnvironmentUniform::alluvial_clay_flood(),
            ),
            "intact_armored_stream" | "intact-armored-stream" | "armored_creek" => (
                AquaRegime::Creek,
                AquaEnvironmentUniform::intact_armored_stream(),
            ),
            "bioluminescent_surf" | "bioluminescent-surf" => (
                AquaRegime::Surf,
                AquaEnvironmentUniform::bioluminescent_surf(),
            ),
            "alpine_border_ice" | "alpine-border-ice" => (
                AquaRegime::RunningWater,
                AquaEnvironmentUniform::alpine_border_ice(),
            ),
            "monsoon_storm" | "monsoon-storm" => {
                (AquaRegime::Waves, AquaEnvironmentUniform::monsoon_storm())
            }
            other => {
                let regime = AquaRegime::parse(other)
                    .map_err(|_| "unknown water bio-optical profile or AquaRegime")?;
                (regime, AquaEnvironmentUniform::for_regime(regime))
            }
        };
        let active_regime = self
            .regime
            .map(|(r, _)| if r == AquaRegime::Auto { default_regime } else { r })
            .unwrap_or(default_regime);
        self.regime = Some((active_regime, existing_flow));
        self.surface_explicit = false;
        self.environment = Some(env);
        Ok(active_regime)
    }

    fn current_env(&self) -> AquaEnvironmentUniform {
        self.environment.unwrap_or_else(|| {
            let regime = self.regime.map(|(r, _)| r).unwrap_or(AquaRegime::Auto);
            AquaEnvironmentUniform::for_regime(regime)
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_constituents(
        &mut self,
        cdom_tannin_g_m3: f32,
        tripton_clay_g_m3: f32,
        chlorophyll_mg_m3: f32,
        dissolved_air: f32,
        water_temp_c: f32,
        salinity_psu: f32,
        thin_film_nm: f32,
    ) -> Result<(), &'static str> {
        let vals = [
            cdom_tannin_g_m3,
            tripton_clay_g_m3,
            chlorophyll_mg_m3,
            dissolved_air,
            water_temp_c,
            salinity_psu,
            thin_film_nm,
        ];
        if !vals.iter().all(|v| v.is_finite()) {
            return Err("water bio-geo-optical constituents must be finite");
        }
        let mut env = self.current_env();
        env.constituents = [
            cdom_tannin_g_m3.max(0.0),
            tripton_clay_g_m3.max(0.0),
            chlorophyll_mg_m3.max(0.0),
            dissolved_air.clamp(0.0, 1.0),
        ];
        env.thermo_env[0] = water_temp_c.clamp(-4.0, 60.0);
        env.thermo_env[1] = salinity_psu.clamp(0.0, 50.0);
        env.surface_films[0] = thin_film_nm.clamp(0.0, 1200.0);
        self.environment = Some(env);
        Ok(())
    }

    pub fn set_emf_band(
        &mut self,
        band_id: u32,
        stokes_polarizer_gain: f32,
        analyzer_angle_rad: f32,
    ) -> Result<(), &'static str> {
        if band_id > 3 {
            return Err("water EMF spectrum band id out of range (0..=3)");
        }
        let env = self
            .current_env()
            .with_emf_band(
                EmfSpectrumBand::from_id(band_id),
                stokes_polarizer_gain,
                analyzer_angle_rad,
            )
            .map_err(|_| "non-finite water EMF / Stokes polarization parameter")?;
        self.environment = Some(env);
        Ok(())
    }

    /// Validates a `Q42EMF64` v4 `.emf` water-optics envelope (`fields/water-optics.emf` inside
    /// `.hmc` river/ocean bundles) fail-closed — checking magic, version `4`, header CRC-32C,
    /// `QUALIA-FIELD-INDEX-v1` BLAKE3 digest, directory entries, and first-brick payload BLAKE3 —
    /// and couples constitutive `epsilon_relative` / `conductivity_s_per_m` into `water.wgsl`'s
    /// Quan–Fry 4-lane `.emf` dispersion and Brewster Stokes environment uniform.
    pub fn admit_emf_optics_envelope(
        &mut self,
        emf_bytes: &[u8],
    ) -> Result<WaterEmfEnvelopeReceipt, &'static str> {
        use crate::q42::field_envelope::{Family, Limits, StructuralView};
        let view = StructuralView::open(emf_bytes, Family::EmfV4Candidate, Limits::default())
            .map_err(|_| "invalid or corrupted Q42EMF64 v4 water-optics envelope")?;
        let entry_count = view.entry_count();
        if entry_count == 0 {
            return Err("Q42EMF64 v4 water-optics envelope contains zero field bricks");
        }
        view.verify_chunk(1)
            .map_err(|_| "Q42EMF64 v4 water-optics brick BLAKE3 digest mismatch")?;
        let mut total_records = 0u64;
        for idx in 1..=entry_count {
            let entry = view
                .entry(idx)
                .map_err(|_| "Q42EMF64 v4 directory index out of bounds")?;
            total_records = total_records.saturating_add(entry.record_count());
        }
        let meta = view.metadata_bytes();
        let eps_r = extract_metadata_f32(meta, b"epsilon_relative")
            .filter(|v| v.is_finite() && *v >= 1.0 && *v <= 120.0)
            .unwrap_or(78.4);
        let cond_s_m = extract_metadata_f32(meta, b"conductivity_s_per_m")
            .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 10.0)
            .unwrap_or(0.018);
        // Malmberg–Maryott liquid-water dielectric inversion & UNESCO conductivity->PSU scaling:
        let derived_temp_c = ((87.740 - eps_r) / 0.375).clamp(-2.0, 45.0);
        let derived_salinity_psu = (cond_s_m * 5.2).clamp(0.0, 50.0);
        let mut env = self.current_env();
        env.thermo_env[0] = derived_temp_c;
        env.thermo_env[1] = derived_salinity_psu;
        self.environment = Some(env);
        let receipt = WaterEmfEnvelopeReceipt {
            entry_count,
            total_records,
            epsilon_relative: eps_r,
            conductivity_s_per_m: cond_s_m,
            derived_temp_c,
            derived_salinity_psu,
        };
        self.emf_receipt = Some(receipt);
        Ok(receipt)
    }

    pub fn set_weather(
        &mut self,
        rain_intensity: f32,
        wind_speed_m_s: f32,
        wind_gustiness: f32,
        wind_angle_rad: f32,
    ) -> Result<(), &'static str> {
        let env = self
            .current_env()
            .with_weather(rain_intensity, wind_speed_m_s, wind_gustiness, wind_angle_rad)
            .map_err(|_| "non-finite water weather parameter")?;
        self.environment = Some(env);
        Ok(())
    }

    pub fn set_cascade(
        &mut self,
        cascade_gain: f32,
        plunge_pool_y: f32,
        plunge_pool_radius_m: f32,
    ) -> Result<(), &'static str> {
        let env = self
            .current_env()
            .with_cascade(cascade_gain, plunge_pool_y, plunge_pool_radius_m)
            .map_err(|_| "non-finite water cascade parameter")?;
        self.environment = Some(env);
        Ok(())
    }

    /// Parses packed `[center_x, crown_y, center_z, half_width_m, half_length_m, axis_x, axis_z, kind_id]`
    /// obstacle records (`<= MAX_AQUA_OBSTACLES`).
    pub fn set_obstacles_packed(&mut self, packed_f32x8: &[f32]) -> Result<usize, &'static str> {
        if packed_f32x8.len() % 8 != 0 {
            return Err("packed water obstacles must be a multiple of 8 floats");
        }
        let count = packed_f32x8.len() / 8;
        if count > MAX_AQUA_OBSTACLES {
            return Err("packed water obstacles exceed MAX_AQUA_OBSTACLES (8)");
        }
        let mut parsed = Vec::with_capacity(count);
        for rec in packed_f32x8.chunks_exact(8) {
            if !rec[7].is_finite() || rec[7] < 0.0 {
                return Err("invalid water obstacle kind id");
            }
            let kind = match rec[7].round() as u32 {
                0 => AquaObstacleKind::Boulder,
                1 => AquaObstacleKind::BridgePier,
                2 => AquaObstacleKind::LogOrWeir,
                3 => AquaObstacleKind::Piling,
                _ => return Err("unknown water obstacle kind id"),
            };
            let obs = AquaObstacle::new(
                [rec[0], rec[2]],
                rec[1],
                rec[3],
                rec[4],
                [rec[5], rec[6]],
                kind,
            )
            .map_err(|_| "invalid or non-finite water obstacle dimensions")?;
            parsed.push(obs);
        }
        self.obstacles = parsed;
        Ok(self.obstacles.len())
    }

    /// Parses packed `[origin_x, origin_z, start_time_s, radius_m, vel_x, vel_z, amplitude_m, kind_id]`
    /// dynamic entity wake records (`<= MAX_AQUA_WAKES`).
    pub fn set_wakes_packed(&mut self, packed_f32x8: &[f32]) -> Result<usize, &'static str> {
        if packed_f32x8.len() % 8 != 0 {
            return Err("packed water wakes must be a multiple of 8 floats");
        }
        let count = packed_f32x8.len() / 8;
        if count > MAX_AQUA_WAKES {
            return Err("packed water wakes exceed MAX_AQUA_WAKES (7)");
        }
        let mut parsed = Vec::with_capacity(count);
        for rec in packed_f32x8.chunks_exact(8) {
            if !rec[7].is_finite() || rec[7] < 0.0 {
                return Err("invalid water wake kind id");
            }
            let wake = match rec[7].round() as u32 {
                0 => AquaWake::radial_splash([rec[0], rec[1]], rec[2], rec[3], rec[6]),
                1 => AquaWake::kelvin_wake(
                    [rec[0], rec[1]],
                    [rec[4], rec[5]],
                    rec[3],
                    rec[6],
                    rec[2],
                ),
                _ => return Err("unknown water wake kind id"),
            }
            .map_err(|_| "invalid or non-finite water wake parameter")?;
            parsed.push(wake);
        }
        self.wakes = parsed;
        Ok(self.wakes.len())
    }

    /// Resolves the deterministic CPU-side water uniforms for native verification.
    pub fn resolved_uniforms(
        &self,
    ) -> (
        WaterUniformPod,
        AquaEnvironmentUniform,
        AquaDynamicsUniform,
    ) {
        let q_tier = AquaQualityTier::from_u32(self.quality);
        let active_regime = self.regime.map(|(r, _)| r).unwrap_or(AquaRegime::Auto);
        let flow_angle = self.regime.and_then(|(_, a)| a);
        let mut uniform = active_regime
            .build_uniform(q_tier, flow_angle)
            .unwrap_or(WaterUniformPod {
                colour_alpha: [0.16, 0.38, 0.42, 0.78],
                wave: [0.0, 0.025, 1.0, 0.0],
                quality: [encode_quality_and_regime(q_tier, active_regime), 0.35, 0.60, 0.70],
                viewport: [1.0, 1.0, 1.0, 1.0],
            });
        if self.surface_explicit || self.regime.is_none() {
            uniform.colour_alpha = [
                self.surface[0].max(0.0),
                self.surface[1].max(0.0),
                self.surface[2].max(0.0),
                self.surface[3].clamp(0.0, 1.0),
            ];
            uniform.wave[1] = self.surface[4].max(0.0);
            uniform.wave[2] = self.surface[5].max(0.0);
        }
        let env = self.current_env();
        let mut dyn_u = AquaDynamicsUniform::default();
        dyn_u.set_obstacles(&self.obstacles);
        dyn_u.set_wakes(&self.wakes);
        (uniform, env, dyn_u)
    }

    #[cfg(feature = "gpu-runtime")]
    pub fn apply_surface_to_gpu(&self, gpu: &mut crate::render::gpu::PortalGpu) {
        gpu.set_water_quality(self.quality);
        if let Some((regime, flow_angle)) = self.regime {
            gpu.set_water_regime(regime, flow_angle);
        }
        if self.surface_explicit || self.regime.is_none() {
            gpu.set_water_surface(
                [self.surface[0], self.surface[1], self.surface[2]],
                self.surface[3],
                self.surface[4],
                self.surface[5],
            );
            gpu.set_water_quality(self.quality);
        }
        if let Some(env) = self.environment {
            gpu.set_water_environment(env);
        }
        gpu.set_water_obstacles(&self.obstacles);
        gpu.set_water_wakes(&self.wakes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::water_surface::{decode_flow_direction, decode_quality_and_regime};

    #[test]
    fn river_eucalyptus_blackwater_and_surface_override_preserve_regime_and_optics() {
        let mut state = PortalWaterState::default();
        state
            .set_regime(AquaRegime::River, Some(1.35))
            .expect("river regime");
        let regime = state
            .set_profile("eucalyptus_blackwater")
            .expect("blackwater profile");
        assert_eq!(regime, AquaRegime::River);
        state.set_surface([0.13, 0.16, 0.09, 0.64, 0.052, 2.2], 2);
        state.set_weather(0.05, 3.4, 0.48, 1.35).expect("weather");
        state
            .set_cascade(1.25, 514.6, 18.0)
            .expect("cascade hydraulics");
        state
            .set_emf_band(0, 0.35, 0.78)
            .expect("stokes polarization");
        let n_obs = state
            .set_obstacles_packed(&[
                -24.0, 515.4, 18.0, 2.4, 2.4, 1.0, 0.0, 0.0, // Boulder
                -19.5, 516.1, -6.0, 0.9, 3.5, 0.0, 1.0, 1.0, // BridgePier
            ])
            .expect("obstacles");
        assert_eq!(n_obs, 2);
        let n_wakes = state
            .set_wakes_packed(&[-22.0, 12.0, 4.0, 1.2, 0.4, 1.6, 0.08, 1.0])
            .expect("wakes");
        assert_eq!(n_wakes, 1);

        let (u, env, dyn_u) = state.resolved_uniforms();
        let (tier, decoded_regime) = decode_quality_and_regime(u.quality[0]).expect("encoded");
        assert_eq!(tier, AquaQualityTier::Cinematic);
        assert_eq!(decoded_regime, AquaRegime::River);
        let flow = decode_flow_direction(u.wave[3]);
        assert!((flow[0].hypot(flow[1]) - 1.0).abs() < 1.0e-5);
        assert!((u.colour_alpha[0] - 0.13).abs() < 1.0e-6);
        assert!(env.constituents[0] > 4.0); // Eucalyptus CDOM tannin
        assert!((env.surface_films[0] - 280.0).abs() < 1.0e-5);
        assert!((env.emf_control[1] - 0.35).abs() < 1.0e-6);
        assert_eq!(dyn_u.counts_and_gains[0] as u32, 2);
        assert_eq!(dyn_u.counts_and_gains[1] as u32, 1);
    }

    #[test]
    fn packed_obstacles_and_wakes_fail_closed_on_malformed_records() {
        let mut state = PortalWaterState::default();
        assert!(state.set_obstacles_packed(&[1.0, 2.0, 3.0]).is_err());
        assert!(state
            .set_obstacles_packed(&[0.0, 0.0, 0.0, -1.0, 1.0, 1.0, 0.0, 0.0])
            .is_err());
        assert!(state
            .set_wakes_packed(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.1, 9.0])
            .is_err());
    }
}
