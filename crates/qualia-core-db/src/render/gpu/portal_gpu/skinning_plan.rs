// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Unified `4,096`-joint GPU skinning palette capacity planning and `RGBA32F` texel packing
//! shared across WebGPU SSBO (`131,072 B`) and WebGL2 dual-quaternion texture (`256 x 32` `RGBA32F`).

use crate::render::skeletal::GpuSkinMotor32;

pub const MIN_REQUIRED_SKIN_PALETTE_JOINTS: usize = 4_096;
pub const MAX_GPU_SKIN_PALETTE_JOINTS: usize = 4_096;
pub const BONE_PALETTE_TEX_WIDTH: u32 = 256;
pub const BONE_PALETTE_TEX_HEIGHT: u32 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinPaletteBackendKind {
    WebGpuStorageBuffer,
    WebGl2Rgba32fTexture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkinPalettePlan {
    pub joint_capacity: u32,
    pub backend: SkinPaletteBackendKind,
    pub byte_len: u64,
    pub tex_width: u32,
    pub tex_height: u32,
}

impl SkinPalettePlan {
    pub fn for_limits(
        requested_joints: usize,
        max_storage_buffer_binding_size: u64,
        max_texture_dimension_2d: u32,
    ) -> Result<Self, String> {
        let target = requested_joints.max(MIN_REQUIRED_SKIN_PALETTE_JOINTS);
        if target > MAX_GPU_SKIN_PALETTE_JOINTS {
            return Err(format!(
                "requested {target} skinning joints exceeds cap {MAX_GPU_SKIN_PALETTE_JOINTS}"
            ));
        }
        let motor_bytes = std::mem::size_of::<GpuSkinMotor32>() as u64;
        if max_storage_buffer_binding_size > 0 {
            let needed = (target as u64).saturating_mul(motor_bytes);
            if needed > max_storage_buffer_binding_size {
                return Err(format!(
                    "maxStorageBufferBindingSize ({max_storage_buffer_binding_size} B) < {needed} B for {target} joints; refusing silent CPU skinning fallback"
                ));
            }
            let cap = ((max_storage_buffer_binding_size / motor_bytes) as usize)
                .min(MAX_GPU_SKIN_PALETTE_JOINTS)
                .max(target);
            let alloc = target.next_power_of_two().min(cap).max(target);
            return Ok(Self {
                joint_capacity: alloc as u32,
                backend: SkinPaletteBackendKind::WebGpuStorageBuffer,
                byte_len: (alloc as u64) * motor_bytes,
                tex_width: 0,
                tex_height: 0,
            });
        }
        if max_texture_dimension_2d < BONE_PALETTE_TEX_WIDTH {
            return Err(format!(
                "maxTextureDimension2D ({max_texture_dimension_2d}) < {BONE_PALETTE_TEX_WIDTH} for RGBA32F bone palette"
            ));
        }
        let cap = (BONE_PALETTE_TEX_WIDTH as usize * BONE_PALETTE_TEX_HEIGHT as usize) / 2;
        if target > cap {
            return Err(format!("requested {target} joints exceeds RGBA32F capacity {cap}"));
        }
        Ok(Self {
            joint_capacity: cap as u32,
            backend: SkinPaletteBackendKind::WebGl2Rgba32fTexture,
            byte_len: (BONE_PALETTE_TEX_WIDTH as u64) * (BONE_PALETTE_TEX_HEIGHT as u64) * 16,
            tex_width: BONE_PALETTE_TEX_WIDTH,
            tex_height: BONE_PALETTE_TEX_HEIGHT,
        })
    }
}

#[inline]
pub fn bone_palette_texel_coords(joint_index: u32, tex_width: u32) -> ([u32; 2], [u32; 2]) {
    let w = tex_width.max(1);
    let t0 = joint_index.saturating_mul(2);
    let t1 = t0.saturating_add(1);
    ([t0 % w, t0 / w], [t1 % w, t1 / w])
}

pub fn pack_motors_rgba32f_texels(
    motors: &[GpuSkinMotor32],
    tex_width: u32,
    tex_height: u32,
) -> Result<Vec<[f32; 4]>, String> {
    let total = (tex_width as usize)
        .checked_mul(tex_height as usize)
        .ok_or_else(|| "bone palette texture size overflow".to_string())?;
    let max_j = total / 2;
    if motors.len() > max_j {
        return Err(format!(
            "cannot pack {} joints into {tex_width}x{tex_height} RGBA32F (max {max_j})",
            motors.len()
        ));
    }
    let mut out = vec![[0.0f32; 4]; total];
    for j in 0..max_j {
        let m = motors.get(j).copied().unwrap_or_else(GpuSkinMotor32::identity);
        let (c0, c1) = bone_palette_texel_coords(j as u32, tex_width);
        out[(c0[1] * tex_width + c0[0]) as usize] = m.r;
        out[(c1[1] * tex_width + c1[0]) as usize] = m.d;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_4096_joints_packs_and_indexes_rgba32f_and_ssbo_identically() {
        let gl_plan = SkinPalettePlan::for_limits(4_096, 0, 2_048).unwrap();
        assert_eq!(gl_plan.backend, SkinPaletteBackendKind::WebGl2Rgba32fTexture);
        assert_eq!(gl_plan.joint_capacity, 4_096);
        assert_eq!((gl_plan.tex_width, gl_plan.tex_height), (256, 32));

        let gpu_plan = SkinPalettePlan::for_limits(1, 1 << 24, 4_096).unwrap();
        assert_eq!(gpu_plan.backend, SkinPaletteBackendKind::WebGpuStorageBuffer);
        assert_eq!(gpu_plan.joint_capacity, 4_096);

        let motors: Vec<GpuSkinMotor32> = (0..4_096u32)
            .map(|i| GpuSkinMotor32 {
                r: [1.0, i as f32, (i * 2) as f32, 0.5],
                d: [0.0, -(i as f32), 0.25, (i + 7) as f32],
            })
            .collect();
        let texels = pack_motors_rgba32f_texels(&motors, gl_plan.tex_width, gl_plan.tex_height).unwrap();
        for idx in [0u32, 127, 128, 1_024, 2_047, 4_095] {
            let (c0, c1) = bone_palette_texel_coords(idx, gl_plan.tex_width);
            assert_eq!(texels[(c0[1] * gl_plan.tex_width + c0[0]) as usize], motors[idx as usize].r);
            assert_eq!(texels[(c1[1] * gl_plan.tex_width + c1[0]) as usize], motors[idx as usize].d);
        }
    }

    #[test]
    fn palette_fails_loudly_when_adapter_cannot_allocate_or_exceeds_max() {
        assert!(SkinPalettePlan::for_limits(4_096, 4_096, 2_048)
            .unwrap_err()
            .contains("refusing silent CPU skinning fallback"));
        assert!(SkinPalettePlan::for_limits(4_096, 0, 128)
            .unwrap_err()
            .contains("maxTextureDimension2D"));
        assert!(SkinPalettePlan::for_limits(4_097, 1 << 24, 4_096).is_err());
    }
}
