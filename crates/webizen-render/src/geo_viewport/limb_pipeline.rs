// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Etalon GPU Planetary Horizon Limb Pipeline (`limb_pipeline.rs` + `atmosphere_limb.wgsl`).
//!
//! Renders single-scattering Rayleigh, Mie (Henyey-Greenstein), and Ozone (Chappuis band)
//! atmosphere seamlessly from orbital `M0` altitude (`400 km+`) down to ground `M2` (`0–2 km`).

use super::cdlod_pipeline::create_initialized_buffer;
use bytemuck::{Pod, Zeroable};
use etalon_render::geo_viewport::sky_limb::AtmosphereParams;

/// Embedded `prism`-validated WGSL source for the Rayleigh/Mie/Ozone planetary horizon limb pass.
pub const ATMOSPHERE_LIMB_WGSL: &str = include_str!("atmosphere_limb.wgsl");

/// Default Earth Chappuis ozone absorption band coefficients (`1/m` at peak altitude ~`25 km`).
pub const EARTH_BETA_OZONE_PER_M: [f32; 3] = [0.65e-6, 1.881e-6, 0.085e-6];
/// Default triangular ozone layer half-width (`m`).
pub const EARTH_OZONE_HALF_WIDTH_M: f32 = 15_000.0;

/// `std140`-aligned `176`-byte uniform block matching `atmosphere_limb.wgsl::AtmosphereLimbUniforms`.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct AtmosphereLimbUniforms {
    pub inv_view_proj: [[f32; 4]; 4],
    pub cam_from_center_and_alt_m: [f32; 4],
    pub sun_dir_and_intensity: [f32; 4],
    pub radii_and_scales_m: [f32; 4],
    pub beta_rayleigh_and_mie_g: [f32; 4],
    pub beta_mie_and_ozone_h: [f32; 4],
    pub beta_ozone_and_width: [f32; 4],
    pub integrator_and_tone: [f32; 4],
}

const _: () = assert!(core::mem::size_of::<AtmosphereLimbUniforms>() == 176);

impl Default for AtmosphereLimbUniforms {
    fn default() -> Self {
        Self::from_atmosphere_params(
            &AtmosphereParams {
                planet_radius_m: 6_371_008.8,
                atmosphere_top_m: 100_000.0,
                rayleigh_scale_h_m: 8_000.0,
                mie_scale_h_m: 1_200.0,
                beta_rayleigh: [5.802e-6, 13.558e-6, 33.100e-6],
                mie_g: 0.76,
                beta_mie: [21.0e-6, 21.0e-6, 21.0e-6],
                sun_intensity: 20.0,
                sun_dir: [0.35, 0.72, 0.60],
                ozone_peak_h_m: 25_000.0,
            },
            10.0,
            [
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
            ],
            16,
            6,
        )
    }
}

impl AtmosphereLimbUniforms {
    /// Build GPU uniforms from [`AtmosphereParams`] and camera altitude (`m`) above WGS84 surface,
    /// scaling seamlessly from ground (`M2`) to orbital (`M0`).
    pub fn from_atmosphere_params(
        params: &AtmosphereParams,
        camera_altitude_m: f64,
        inv_view_proj: [[f32; 4]; 4],
        view_steps: u32,
        sun_steps: u32,
    ) -> Self {
        let alt_m = camera_altitude_m.max(0.0) as f32;
        let r_p = params.planet_radius_m.max(1000.0);
        Self {
            inv_view_proj,
            cam_from_center_and_alt_m: [0.0, r_p + alt_m, 0.0, alt_m],
            sun_dir_and_intensity: [
                params.sun_dir[0],
                params.sun_dir[1],
                params.sun_dir[2],
                params.sun_intensity,
            ],
            radii_and_scales_m: [
                r_p,
                params.atmosphere_top_m.max(1000.0),
                params.rayleigh_scale_h_m.max(1.0),
                params.mie_scale_h_m.max(1.0),
            ],
            beta_rayleigh_and_mie_g: [
                params.beta_rayleigh[0],
                params.beta_rayleigh[1],
                params.beta_rayleigh[2],
                params.mie_g.clamp(-0.98, 0.98),
            ],
            beta_mie_and_ozone_h: [
                params.beta_mie[0],
                params.beta_mie[1],
                params.beta_mie[2],
                params.ozone_peak_h_m.max(0.0),
            ],
            beta_ozone_and_width: [
                EARTH_BETA_OZONE_PER_M[0],
                EARTH_BETA_OZONE_PER_M[1],
                EARTH_BETA_OZONE_PER_M[2],
                EARTH_OZONE_HALF_WIDTH_M,
            ],
            integrator_and_tone: [
                view_steps.clamp(4, 32) as f32,
                sun_steps.clamp(2, 8) as f32,
                1.0,
                0.22,
            ],
        }
    }
}

/// CPU ozone Chappuis-band density profile matching `atmosphere_limb.wgsl::ozone_density`.
#[inline]
pub fn evaluate_ozone_density_cpu(altitude_m: f32, peak_h_m: f32, half_width_m: f32) -> f32 {
    let hw = half_width_m.max(1000.0);
    (1.0 - (altitude_m - peak_h_m).abs() / hw).max(0.0)
}

/// CPU reference optical depth `[tau_r, tau_g, tau_b]` combining Rayleigh, Mie, and Ozone
/// extinction along a ray starting at `camera_alt_m` along normalized `view_dir` (`+Y` = local zenith).
pub fn evaluate_limb_optical_depth_cpu(
    uniforms: &AtmosphereLimbUniforms,
    view_dir: [f32; 3],
    max_dist_m: f32,
) -> ([f32; 3], [f32; 3]) {
    let v_len = (view_dir[0] * view_dir[0] + view_dir[1] * view_dir[1] + view_dir[2] * view_dir[2])
        .sqrt()
        .max(1.0e-8);
    let rd = [view_dir[0] / v_len, view_dir[1] / v_len, view_dir[2] / v_len];
    let ro = [
        uniforms.cam_from_center_and_alt_m[0],
        uniforms.cam_from_center_and_alt_m[1],
        uniforms.cam_from_center_and_alt_m[2],
    ];
    let r_p = uniforms.radii_and_scales_m[0].max(1000.0);
    let atmo_h = uniforms.radii_and_scales_m[1].max(1000.0);
    let r_top = r_p + atmo_h;

    let hit_top = ray_sphere_cpu(ro, rd, r_top);
    if hit_top[1] <= 0.0 {
        return ([0.0; 3], [1.0; 3]);
    }
    let t_start = hit_top[0].max(0.0);
    let mut t_end = hit_top[1];
    let hit_planet = ray_sphere_cpu(ro, rd, r_p);
    if hit_planet[0] > t_start && hit_planet[0] < t_end {
        t_end = hit_planet[0];
    }
    t_end = t_end.min(t_start + max_dist_m.max(0.0));
    if t_end <= t_start + 1.0 {
        return ([0.0; 3], [1.0; 3]);
    }

    let n_steps = (uniforms.integrator_and_tone[0] as u32).clamp(4, 32);
    let ds = (t_end - t_start) / n_steps as f32;
    let h_r = uniforms.radii_and_scales_m[2].max(1.0);
    let h_m = uniforms.radii_and_scales_m[3].max(1.0);
    let oz_peak = uniforms.beta_mie_and_ozone_h[3];
    let oz_hw = uniforms.beta_ozone_and_width[3];

    let mut tau = [0.0_f32; 3];
    for i in 0..n_steps {
        let t = t_start + (i as f32 + 0.5) * ds;
        let px = ro[0] + rd[0] * t;
        let py = ro[1] + rd[1] * t;
        let pz = ro[2] + rd[2] * t;
        let h = ((px * px + py * py + pz * pz).sqrt() - r_p).max(0.0);
        if h > atmo_h {
            continue;
        }
        let rho_r = (-h / h_r).exp();
        let rho_m = (-h / h_m).exp();
        let rho_oz = evaluate_ozone_density_cpu(h, oz_peak, oz_hw);
        for c in 0..3 {
            let ext = uniforms.beta_rayleigh_and_mie_g[c] * rho_r
                + uniforms.beta_mie_and_ozone_h[c] * rho_m * 1.11
                + uniforms.beta_ozone_and_width[c] * rho_oz;
            tau[c] += ext * ds;
        }
    }
    let trans = [(-tau[0]).exp(), (-tau[1]).exp(), (-tau[2]).exp()];
    (tau, trans)
}

#[inline]
fn ray_sphere_cpu(ro: [f32; 3], rd: [f32; 3], radius: f32) -> [f32; 2] {
    let b = ro[0] * rd[0] + ro[1] * rd[1] + ro[2] * rd[2];
    let c = (ro[0] * ro[0] + ro[1] * ro[1] + ro[2] * ro[2]) - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return [1.0, -1.0];
    }
    let s = disc.sqrt();
    [-b - s, -b + s]
}

/// Pipeline creation configuration for [`AtmosphereLimbPipeline`].
#[derive(Debug, Clone, Copy)]
pub struct AtmosphereLimbConfig {
    pub color_format: etalon::TextureFormat,
    pub depth_format: Option<etalon::TextureFormat>,
    pub reverse_z: bool,
    pub sample_count: u32,
}

impl Default for AtmosphereLimbConfig {
    fn default() -> Self {
        Self {
            color_format: etalon::TextureFormat::Rgba8Unorm,
            depth_format: Some(etalon::TextureFormat::Depth32Float),
            reverse_z: true,
            sample_count: 1,
        }
    }
}

/// Live Etalon GPU pipeline for the Rayleigh/Mie/Ozone planetary horizon limb fullscreen pass.
pub struct AtmosphereLimbPipeline {
    pub pipeline: etalon::RenderPipeline,
    pub bind_group_layout: etalon::BindGroupLayout,
    pub uniform_buffer: etalon::Buffer,
    pub bind_group: etalon::BindGroup,
}

impl AtmosphereLimbPipeline {
    /// Compile [`ATMOSPHERE_LIMB_WGSL`] and allocate its uniform buffer and bind group.
    pub fn new(device: &etalon::Device, config: AtmosphereLimbConfig) -> Self {
        let shader = device.create_shader_module(etalon::ShaderModuleDescriptor {
            label: Some("geo-viewport-atmosphere-limb-shader"),
            source: etalon::ShaderSource::Wgsl(ATMOSPHERE_LIMB_WGSL.into()),
        });

        let bind_group_layout =
            device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
                label: Some("geo-viewport-atmosphere-limb-bgl"),
                entries: &[etalon::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: etalon::ShaderStages::FRAGMENT,
                    ty: etalon::BindingType::Buffer {
                        ty: etalon::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: core::num::NonZeroU64::new(
                            core::mem::size_of::<AtmosphereLimbUniforms>() as u64,
                        ),
                    },
                    count: None,
                }],
            });

        let pipeline_layout = device.create_pipeline_layout(&etalon::PipelineLayoutDescriptor {
            label: Some("geo-viewport-atmosphere-limb-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let uniform_buffer = create_initialized_buffer(
            device,
            "geo-viewport-atmosphere-limb-uniforms",
            bytemuck::bytes_of(&AtmosphereLimbUniforms::default()),
            etalon::BufferUsages::UNIFORM | etalon::BufferUsages::COPY_DST,
        );

        let bind_group = device.create_bind_group(&etalon::BindGroupDescriptor {
            label: Some("geo-viewport-atmosphere-limb-bg"),
            layout: &bind_group_layout,
            entries: &[etalon::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        let depth_stencil = config.depth_format.map(|format| etalon::DepthStencilState {
            format,
            depth_write_enabled: Some(false),
            depth_compare: Some(if config.reverse_z {
                etalon::CompareFunction::GreaterEqual
            } else {
                etalon::CompareFunction::LessEqual
            }),
            stencil: etalon::StencilState::default(),
            bias: etalon::DepthBiasState::default(),
        });

        let pipeline = device.create_render_pipeline(&etalon::RenderPipelineDescriptor {
            label: Some("geo-viewport-atmosphere-limb-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: etalon::VertexState {
                module: &shader,
                entry_point: Some("vs_atmosphere_limb"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(etalon::FragmentState {
                module: &shader,
                entry_point: Some("fs_atmosphere_limb"),
                compilation_options: Default::default(),
                targets: &[Some(etalon::ColorTargetState {
                    format: config.color_format,
                    blend: Some(etalon::BlendState::ALPHA_BLENDING),
                    write_mask: etalon::ColorWrites::ALL,
                })],
            }),
            primitive: etalon::PrimitiveState {
                topology: etalon::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: etalon::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: etalon::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil,
            multisample: etalon::MultisampleState {
                count: config.sample_count.max(1),
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        Self {
            pipeline,
            bind_group_layout,
            uniform_buffer,
            bind_group,
        }
    }

    /// Upload updated ephemeris sun direction, camera altitude, and inverse projection matrix.
    pub fn write_uniforms(&self, queue: &etalon::Queue, uniforms: &AtmosphereLimbUniforms) {
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::bytes_of(uniforms));
    }

    /// Draw the fullscreen atmospheric limb pass (`3` vertices, zero vertex buffers).
    pub fn record_draw(&self, pass: &mut etalon::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}
