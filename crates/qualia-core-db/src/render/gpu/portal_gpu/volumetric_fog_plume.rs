// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Physical ambient scatter + active plume volume synthesis for `VolumetricFogGpu`.

use etalon_render::FroxelHardwareTier;

pub const MAX_FROXEL_LOCAL_EMITTERS: usize = 8;

/// GPU-aligned local emitter record matching `FroxelLocalEmitter` in `froxel_volumetric_fog.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FroxelLocalEmitterGpu {
    pub pos_radius: [f32; 4],
    pub color_intensity: [f32; 4],
    /// `[emissive_role (0=appearance_only), shape, reserved, reserved]`.
    pub role_and_shape: [u32; 4],
}

/// Uniform buffer bound at `@group(0) @binding(7)` in `froxel_volumetric_fog.wgsl` (400 B).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FroxelLocalEmitterUniformGpu {
    pub counts_and_pad: [u32; 4],
    pub emitters: [FroxelLocalEmitterGpu; MAX_FROXEL_LOCAL_EMITTERS],
}

const _: () = assert!(core::mem::size_of::<FroxelLocalEmitterGpu>() == 48);
const _: () = assert!(core::mem::size_of::<FroxelLocalEmitterUniformGpu>() == 400);

impl FroxelLocalEmitterUniformGpu {
    /// Builds a bounded uniform skipping invalid/non-finite entries and honoring `appearance_only`.
    pub fn from_slice(src: &[FroxelLocalEmitterGpu]) -> Self {
        let mut out = Self::default();
        let mut n = 0usize;
        for em in src {
            if n >= MAX_FROXEL_LOCAL_EMITTERS {
                break;
            }
            if em.role_and_shape[0] == 0
                || !em.pos_radius.iter().all(|v| v.is_finite())
                || !em.color_intensity.iter().all(|v| v.is_finite())
                || em.pos_radius[3] <= 0.0
                || em.color_intensity[3] <= 0.0
            {
                continue;
            }
            out.emitters[n] = *em;
            n += 1;
        }
        out.counts_and_pad[0] = n as u32;
        out
    }
}

/// Localized volumetric mist, smoke, or thermal-buoyancy plume emitter in world coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogPlumeSource {
    pub position_m: [f32; 3],
    pub radius_m: f32,
    pub density: f32,
    pub buoyancy_m_s: f32,
}

/// Live wind advection parameters sampled from `WindFieldGpu` for fog, grass, and cohorts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindAdvectionSnapshot {
    pub velocity_m_s: [f32; 3],
    pub origin_m: [f32; 3],
    pub extent_m: [f32; 3],
    pub turbulence: f32,
    pub time_s: f32,
    pub active: bool,
}

/// Returns `true` when `tier` activates froxel volumetric fog (`H2`–`H6`).
#[inline]
pub const fn tier_enables_volumetric_fog(tier: FroxelHardwareTier) -> bool {
    tier.froxel_dimensions().is_some()
}

/// Returns the 3D wind/plume scatter volume dimensions for `tier`.
#[inline]
pub const fn plume_volume_dims_for_tier(tier: FroxelHardwareTier) -> [u32; 3] {
    match tier {
        FroxelHardwareTier::H0 | FroxelHardwareTier::H1 => [4, 4, 4],
        FroxelHardwareTier::H2 => [8, 4, 8],
        FroxelHardwareTier::H3
        | FroxelHardwareTier::H4
        | FroxelHardwareTier::H5
        | FroxelHardwareTier::H6 => [16, 8, 16],
    }
}

/// Builds a deterministic RGBA8 3D plume volume (`rgb` = encoded wind direction, `a` = scatter
/// density `[0..255]`) combining boundary-layer ambient aerosol scatter with active plume sources.
pub(crate) fn build_plume_volume_rgba8(
    dims: [u32; 3],
    ambient_density: f32,
    wind: Option<WindAdvectionSnapshot>,
    sources: &[FogPlumeSource],
) -> Vec<u8> {
    let [nx, ny, nz] = [dims[0].max(1), dims[1].max(1), dims[2].max(1)];
    let total = (nx as usize) * (ny as usize) * (nz as usize);
    let mut out = vec![0u8; total * 4];

    let (vel, origin, extent, turb, time_s) = match wind {
        Some(w) if w.active => (
            w.velocity_m_s,
            w.origin_m,
            [
                w.extent_m[0].max(1.0),
                w.extent_m[1].max(1.0),
                w.extent_m[2].max(1.0),
            ],
            w.turbulence.clamp(0.0, 2.0),
            w.time_s.max(0.0),
        ),
        _ => ([0.0; 3], [-32.0, 0.0, -32.0], [64.0, 32.0, 64.0], 0.15, 0.0),
    };
    let speed = (vel[0] * vel[0] + vel[1] * vel[1] + vel[2] * vel[2]).sqrt();
    let dir = if speed > 1.0e-4 {
        [vel[0] / speed, vel[1] / speed, vel[2] / speed]
    } else {
        [0.0, 0.0, 0.0]
    };
    let dir_rgb = [
        ((dir[0] * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((dir[1] * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
        ((dir[2] * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8,
    ];
    let base_amb = ambient_density.clamp(0.02, 1.0);

    for z in 0..nz {
        let uz = (z as f32 + 0.5) / (nz as f32);
        let wz = origin[2] + uz * extent[2];
        for y in 0..ny {
            let uy = (y as f32 + 0.5) / (ny as f32);
            let wy = origin[1] + uy * extent[1];
            let boundary_layer = (-uy * 1.45).exp();
            for x in 0..nx {
                let ux = (x as f32 + 0.5) / (nx as f32);
                let wx = origin[0] + ux * extent[0];
                let gust_phase = (wx * 0.17 + wz * 0.13) - speed * time_s * 0.25;
                let gust_mod = 1.0 + 0.12 * turb * gust_phase.sin();
                let mut density = base_amb * boundary_layer * gust_mod;
                for src in sources {
                    if !src.density.is_finite() || src.density <= 0.0 || src.radius_m <= 1.0e-3 {
                        continue;
                    }
                    // Shift plume core slightly downwind and upward with thermal buoyancy.
                    let adv_x = src.position_m[0] + vel[0] * 0.35;
                    let adv_y = src.position_m[1] + (vel[1] + src.buoyancy_m_s) * 0.35;
                    let adv_z = src.position_m[2] + vel[2] * 0.35;
                    let dx = wx - adv_x;
                    let dy = wy - adv_y;
                    let dz = wz - adv_z;
                    let r2 = (dx * dx + dy * dy + dz * dz) / (src.radius_m * src.radius_m);
                    if r2 < 12.0 {
                        density += src.density * (-r2).exp();
                    }
                }
                let alpha = (density.clamp(0.0, 1.0) * 255.0).round() as u8;
                let idx = ((z * ny + y) * nx + x) as usize * 4;
                out[idx] = dir_rgb[0];
                out[idx + 1] = dir_rgb[1];
                out[idx + 2] = dir_rgb[2];
                out[idx + 3] = alpha.max(1);
            }
        }
    }
    out
}

pub(super) fn create_froxel_fog_layout(device: &etalon::Device) -> etalon::BindGroupLayout {
    let cs = etalon::ShaderStages::COMPUTE;
    let uniform_entry = |binding| etalon::BindGroupLayoutEntry {
        binding,
        visibility: cs,
        ty: etalon::BindingType::Buffer {
            ty: etalon::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    device.create_bind_group_layout(&etalon::BindGroupLayoutDescriptor {
        label: Some("portal-froxel-fog-layout"),
        entries: &[
            uniform_entry(0),
            uniform_entry(1),
            etalon::BindGroupLayoutEntry {
                binding: 2,
                visibility: cs,
                ty: etalon::BindingType::Texture {
                    sample_type: etalon::TextureSampleType::Depth,
                    view_dimension: etalon::TextureViewDimension::D2Array,
                    multisampled: false,
                },
                count: None,
            },
            etalon::BindGroupLayoutEntry {
                binding: 3,
                visibility: cs,
                ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Comparison),
                count: None,
            },
            etalon::BindGroupLayoutEntry {
                binding: 4,
                visibility: cs,
                ty: etalon::BindingType::Texture {
                    sample_type: etalon::TextureSampleType::Float { filterable: true },
                    view_dimension: etalon::TextureViewDimension::D3,
                    multisampled: false,
                },
                count: None,
            },
            etalon::BindGroupLayoutEntry {
                binding: 5,
                visibility: cs,
                ty: etalon::BindingType::Sampler(etalon::SamplerBindingType::Filtering),
                count: None,
            },
            etalon::BindGroupLayoutEntry {
                binding: 6,
                visibility: cs,
                ty: etalon::BindingType::StorageTexture {
                    access: etalon::StorageTextureAccess::WriteOnly,
                    format: etalon::TextureFormat::Rgba16Float,
                    view_dimension: etalon::TextureViewDimension::D3,
                },
                count: None,
            },
            uniform_entry(7),
        ],
    })
}

pub(super) fn upload_plume_volume_3d(
    queue: &etalon::Queue,
    plume_tex: &etalon::Texture,
    plume_dims: [u32; 3],
    ambient_density: f32,
    wind: Option<WindAdvectionSnapshot>,
    sources: &[FogPlumeSource],
) {
    let plume_bytes = build_plume_volume_rgba8(plume_dims, ambient_density, wind, sources);
    queue.write_texture(
        etalon::TexelCopyTextureInfo {
            texture: plume_tex,
            mip_level: 0,
            origin: etalon::Origin3d::ZERO,
            aspect: etalon::TextureAspect::All,
        },
        &plume_bytes,
        etalon::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(plume_dims[0] * 4),
            rows_per_image: Some(plume_dims[1]),
        },
        etalon::Extent3d {
            width: plume_dims[0],
            height: plume_dims[1],
            depth_or_array_layers: plume_dims[2],
        },
    );
}

impl super::super::PortalGpu {
    /// Configures tier-adaptive Froxel Volumetric Fog (`160x90x64` H3-H6, `64x36x24` H2, off H0-H1).
    pub fn configure_volumetric_fog(
        &mut self,
        tier: FroxelHardwareTier,
        uniform: etalon_render::FroxelFogUniform,
        sun_cascade: etalon_render::FroxelSunShadowUniform,
    ) -> Result<(), String> {
        if tier.froxel_dimensions().is_none() {
            if let Some(vf) = self.sota16.volumetric_fog.as_mut() {
                vf.apply_tier(&self.device, tier);
            }
            return Ok(());
        }
        let vf = self.sota16.ensure_volumetric_fog(&self.device);
        vf.configure(&self.device, tier, uniform, sun_cascade)
    }

    /// Updates active localized mist/thermal plume sources for the 3D froxel plume texture.
    pub fn set_volumetric_fog_plume_sources(&mut self, sources: &[FogPlumeSource]) {
        self.sota16
            .ensure_volumetric_fog(&self.device)
            .set_plume_sources(sources);
    }

    /// Updates bounded local/emissive fog scatter emitters (`@binding(7)`).
    pub fn set_volumetric_fog_local_emitters(&mut self, emitters: &[FroxelLocalEmitterGpu]) {
        self.sota16
            .ensure_volumetric_fog(&self.device)
            .set_local_emitters(emitters);
    }

    /// Returns `true` when tier-adaptive froxel volumetric fog is currently enabled.
    pub fn volumetric_fog_enabled(&self) -> bool {
        self.sota16
            .volumetric_fog
            .as_ref()
            .is_some_and(|vf| vf.is_enabled())
    }

    /// Reads back one `(x, y)` column `[scatter.rgb, transmittance]` from the GPU 3D froxel volume.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn readback_froxel_column(&mut self, x: u32, y: u32) -> Result<Vec<[f32; 4]>, String> {
        self.sota16
            .readback_froxel_column(&self.device, &self.queue, x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_policy_enables_volumetric_fog_for_h2_through_h6() {
        assert!(!tier_enables_volumetric_fog(FroxelHardwareTier::H0));
        assert!(!tier_enables_volumetric_fog(FroxelHardwareTier::H1));
        for tier in [
            FroxelHardwareTier::H2,
            FroxelHardwareTier::H3,
            FroxelHardwareTier::H4,
            FroxelHardwareTier::H5,
            FroxelHardwareTier::H6,
        ] {
            assert!(tier_enables_volumetric_fog(tier));
        }
    }

    #[test]
    fn plume_volume_populates_nonzero_ambient_and_localized_source_density() {
        let dims = plume_volume_dims_for_tier(FroxelHardwareTier::H3);
        let ambient_only = build_plume_volume_rgba8(dims, 0.2, None, &[]);
        assert_eq!(ambient_only.len(), (dims[0] * dims[1] * dims[2] * 4) as usize);
        assert!(ambient_only.chunks_exact(4).all(|px| px[3] > 0));

        let src = FogPlumeSource {
            position_m: [0.0, 4.0, 0.0],
            radius_m: 12.0,
            density: 0.75,
            buoyancy_m_s: 0.5,
        };
        let with_plume = build_plume_volume_rgba8(dims, 0.2, None, &[src]);
        let sum_amb: u64 = ambient_only.chunks_exact(4).map(|p| u64::from(p[3])).sum();
        let sum_plume: u64 = with_plume.chunks_exact(4).map(|p| u64::from(p[3])).sum();
        assert!(sum_plume > sum_amb);
    }
}
