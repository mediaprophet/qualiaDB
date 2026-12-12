//! Browser/WASM bindings for the Etalon `water.wgsl` hydrodynamics, CASE-2
//! bio-geo-optics, EMF dispersion/Stokes polarization, river obstacles, and
//! dynamic entity wake controls on `QualiaPortal`.

use super::*;
use crate::render::water_surface::AquaRegime;

#[wasm_bindgen]
impl QualiaPortal {
    /// Applies an `AquaRegime` preset by numeric id (`0=Auto`, `1=Creek`, `2=River`,
    /// `3=RunningWater`, `4=RushingWater`, `5=Rapids`, `6=Waves`, `7=Ocean`,
    /// `8=Surf`, `9=Underwater`) with an optional flow direction angle in radians.
    pub fn set_water_regime(
        &mut self,
        regime_id: u32,
        flow_angle_rad: Option<f32>,
    ) -> Result<(), JsValue> {
        let regime = AquaRegime::from_id(regime_id)
            .map_err(|_| JsValue::from_str("water AquaRegime id outside 0..=9"))?;
        self.graphics
            .set_water_regime(regime, flow_angle_rad, self.gpu.as_mut())
            .map_err(JsValue::from_str)
    }

    /// Applies an `AquaRegime` preset by canonical name (`"river"`, `"creek"`,
    /// `"rapids"`, `"surf"`, `"ocean"`, `"underwater"`, etc.) and returns its `u32` id.
    pub fn set_water_regime_named(
        &mut self,
        regime: &str,
        flow_angle_rad: Option<f32>,
    ) -> Result<u32, JsValue> {
        self.graphics
            .set_water_regime_named(regime, flow_angle_rad, self.gpu.as_mut())
            .map(|r| r as u32)
            .map_err(JsValue::from_str)
    }

    /// Applies a named CASE-2 bio-geo-optical water environment profile
    /// (`"eucalyptus_blackwater"`, `"alluvial_clay_flood"`, `"intact_armored_stream"`,
    /// `"bioluminescent_surf"`, `"alpine_border_ice"`, `"monsoon_storm"`, or any
    /// `AquaRegime` name) and returns the active `AquaRegime` id.
    pub fn set_water_profile(&mut self, profile: &str) -> Result<u32, JsValue> {
        self.graphics
            .set_water_profile(profile, self.gpu.as_mut())
            .map(|r| r as u32)
            .map_err(JsValue::from_str)
    }

    /// Sets explicit CASE-2 bio-geo-optical water constituents (`CDOM` tannin g/m³,
    /// tripton clay/silt g/m³, chlorophyll mg/m³, dissolved air `[0..1]`, water
    /// temperature °C, salinity PSU, and biogenic surface thin-film thickness nm).
    #[allow(clippy::too_many_arguments)]
    pub fn set_water_constituents(
        &mut self,
        cdom_tannin_g_m3: f32,
        tripton_clay_g_m3: f32,
        chlorophyll_mg_m3: f32,
        dissolved_air: f32,
        water_temp_c: f32,
        salinity_psu: f32,
        thin_film_nm: f32,
    ) -> Result<(), JsValue> {
        self.graphics
            .set_water_constituents(
                cdom_tannin_g_m3,
                tripton_clay_g_m3,
                chlorophyll_mg_m3,
                dissolved_air,
                water_temp_c,
                salinity_psu,
                thin_film_nm,
                self.gpu.as_mut(),
            )
            .map_err(JsValue::from_str)
    }

    /// Configures the EMF observer spectrum band (`0=PhotopicVisible`,
    /// `1=RadioMicrowave`, `2=ThermalInfrared`, `3=UltravioletFluorescence`) and
    /// Maxwell-Fresnel Stokes linear polarization analyzer on the water surface.
    pub fn set_water_emf_band(
        &mut self,
        band_id: u32,
        stokes_polarizer_gain: f32,
        analyzer_angle_rad: f32,
    ) -> Result<(), JsValue> {
        self.graphics
            .set_water_emf_band(
                band_id,
                stokes_polarizer_gain,
                analyzer_angle_rad,
                self.gpu.as_mut(),
            )
            .map_err(JsValue::from_str)
    }

    /// Configures raindrop capillary impact ripples and travelling wind-gust catspaws.
    pub fn set_water_weather(
        &mut self,
        rain_intensity: f32,
        wind_speed_m_s: f32,
        wind_gustiness: f32,
        wind_angle_rad: f32,
    ) -> Result<(), JsValue> {
        self.graphics
            .set_water_weather(
                rain_intensity,
                wind_speed_m_s,
                wind_gustiness,
                wind_angle_rad,
                self.gpu.as_mut(),
            )
            .map_err(JsValue::from_str)
    }

    /// Configures slope-driven cascade/waterfall acceleration and plunge-pool boil parameters.
    pub fn set_water_cascade(
        &mut self,
        cascade_gain: f32,
        plunge_pool_y: f32,
        plunge_pool_radius_m: f32,
    ) -> Result<(), JsValue> {
        self.graphics
            .set_water_cascade(
                cascade_gain,
                plunge_pool_y,
                plunge_pool_radius_m,
                self.gpu.as_mut(),
            )
            .map_err(JsValue::from_str)
    }

    /// Replaces the bounded analytic river/coastal obstacle list (`<= 8` records of
    /// `[center_x, crown_y, center_z, half_width_m, half_length_m, axis_x, axis_z, kind_id]`).
    pub fn set_water_obstacles_packed(&mut self, packed_f32x8: &[f32]) -> Result<u32, JsValue> {
        self.graphics
            .set_water_obstacles_packed(packed_f32x8, self.gpu.as_mut())
            .map(|n| n as u32)
            .map_err(JsValue::from_str)
    }

    /// Replaces the bounded dynamic entity wake & radial splash emitters (`<= 7` records of
    /// `[origin_x, origin_z, start_time_s, radius_m, vel_x, vel_z, amplitude_m, kind_id]`).
    pub fn set_water_wakes_packed(&mut self, packed_f32x8: &[f32]) -> Result<u32, JsValue> {
        self.graphics
            .set_water_wakes_packed(packed_f32x8, self.gpu.as_mut())
            .map(|n| n as u32)
            .map_err(JsValue::from_str)
    }
}
