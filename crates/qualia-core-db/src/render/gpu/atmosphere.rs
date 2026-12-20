//! Atmosphere + CorrelatedWindField extension uniform (`96 B`) shared by raster passes.

use crate::render::atmosphere::AtmospherePreset;
use etalon_render::AtmosphereWindExtensionGpu;

#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct AtmosphereUniform {
    /// Scene-space fog RGB and base extinction density per world unit.
    pub fog_color_density: [f32; 4],
    /// Base height, exponential height falloff, maximum opacity, enabled.
    pub height: [f32; 4],
    /// Zero-binding-growth `CorrelatedWindField` extension (`64 B`, `WP-SOTA-16`).
    pub wind: AtmosphereWindExtensionGpu,
}

const _: () = assert!(std::mem::size_of::<AtmosphereUniform>() == 96);

impl AtmosphereUniform {
    /// `AtmosphereUniform::from_profile`.
    pub fn from_profile(profile: AtmospherePreset) -> Self {
        Self {
            fog_color_density: [
                profile.fog_rgb[0],
                profile.fog_rgb[1],
                profile.fog_rgb[2],
                profile.fog_density.clamp(0.0, 0.05),
            ],
            height: [0.0, 0.012, 0.92, f32::from(profile.fog_density > 0.0)],
            wind: AtmosphereWindExtensionGpu {
                wind_origin_temp: [0.0, 0.0, 0.0, 293.15],
                wind_dims_rh: [64.0, 32.0, 64.0, 0.45],
                wind_vel_gust: [0.0, 0.0, 0.0, 0.0],
                wind_time_press: [0.0, 0.0, 1.0, 0.0],
            },
        }
    }

    pub fn with_wind(mut self, wind: AtmosphereWindExtensionGpu) -> Self {
        self.wind = wind;
        self
    }
}
