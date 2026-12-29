// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0
//! Depth buffer linearization modes and CPU reference matching `post_optics.wgsl`.

use etalon_render::PostOpticsUniform;

/// Depth buffer linearization convention encoded into `PostOpticsUniform.flags_and_aov[3]`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PostOpticsDepthMode {
    #[default]
    StandardZ = 0,
    ReverseZFinite = 1,
    ReverseZInfinite = 2,
    /// Input texture already contains linear view-space depth in meters (e.g. temporal linear depth).
    AlreadyLinear = 3,
}

impl PostOpticsDepthMode {
    pub const fn as_u32(self) -> u32 {
        self as u32
    }

    pub const fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::StandardZ),
            1 => Some(Self::ReverseZFinite),
            2 => Some(Self::ReverseZInfinite),
            3 => Some(Self::AlreadyLinear),
            _ => None,
        }
    }

    pub const fn from_reverse_z_infinite(reverse_z_infinite: bool) -> Self {
        if reverse_z_infinite {
            Self::ReverseZInfinite
        } else {
            Self::StandardZ
        }
    }
}

/// CPU reference matching `load_linear_depth_m` in `post_optics.wgsl`.
pub fn linearize_depth_m(
    raw_z: f32,
    near_m: f32,
    far_m: f32,
    mode: PostOpticsDepthMode,
) -> f32 {
    let near = near_m.max(0.01);
    let far = far_m.max(near + 1.0);
    if !raw_z.is_finite() {
        return far;
    }
    match mode {
        PostOpticsDepthMode::AlreadyLinear => {
            if !(raw_z >= 0.0 && raw_z <= 1.0e30) {
                far
            } else {
                raw_z.clamp(near, far)
            }
        }
        PostOpticsDepthMode::ReverseZInfinite => {
            if raw_z <= 1.0e-6 {
                far
            } else {
                (near / raw_z.clamp(1.0e-6, 1.0)).clamp(near, far)
            }
        }
        PostOpticsDepthMode::ReverseZFinite => {
            let z = raw_z.clamp(0.0, 1.0);
            let denom = (near + z * (far - near)).max(1.0e-4);
            ((near * far) / denom).clamp(near, far)
        }
        PostOpticsDepthMode::StandardZ => {
            let z = raw_z.clamp(1.0e-5, 1.0);
            let denom = (far - z * (far - near)).max(1.0e-4);
            ((near * far) / denom).clamp(near, far)
        }
    }
}

/// Applies `depth_mode` into `PostOpticsUniform.flags_and_aov[3]` without breaking the 96-byte ABI.
pub fn with_depth_mode(
    mut uniform: PostOpticsUniform,
    mode: PostOpticsDepthMode,
) -> PostOpticsUniform {
    uniform.flags_and_aov[3] = mode.as_u32();
    uniform
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(any(feature = "wgsl-forge", feature = "webgl2"))]
    use etalon_render::POST_OPTICS_WGSL;

    #[test]
    fn reverse_z_standard_z_and_linear_depth_linearization_match() {
        let near = 0.1f32;
        let far = 1000.0f32;
        assert!((linearize_depth_m(0.0, near, far, PostOpticsDepthMode::StandardZ) - near).abs() < 1e-3);
        assert!((linearize_depth_m(1.0, near, far, PostOpticsDepthMode::StandardZ) - far).abs() < 1e-2);
        assert!((linearize_depth_m(1.0, near, far, PostOpticsDepthMode::ReverseZInfinite) - near).abs() < 1e-4);
        assert_eq!(linearize_depth_m(0.0, near, far, PostOpticsDepthMode::ReverseZInfinite), far);
        let d_mid = 25.0f32;
        let z_rev_inf = near / d_mid;
        assert!((linearize_depth_m(z_rev_inf, near, far, PostOpticsDepthMode::ReverseZInfinite) - d_mid).abs() < 1e-3);
        assert!((linearize_depth_m(1.0, near, far, PostOpticsDepthMode::ReverseZFinite) - near).abs() < 1e-3);
        assert!((linearize_depth_m(0.0, near, far, PostOpticsDepthMode::ReverseZFinite) - far).abs() < 1e-2);
        let z_rev_fin = (near * (far - d_mid)) / (d_mid * (far - near));
        assert!((linearize_depth_m(z_rev_fin, near, far, PostOpticsDepthMode::ReverseZFinite) - d_mid).abs() < 1e-3);
        // AlreadyLinear bypasses unprojection and clamps safely.
        assert!((linearize_depth_m(42.5, near, far, PostOpticsDepthMode::AlreadyLinear) - 42.5).abs() < 1e-4);
        assert_eq!(linearize_depth_m(0.0, near, far, PostOpticsDepthMode::AlreadyLinear), near);
        assert_eq!(linearize_depth_m(5000.0, near, far, PostOpticsDepthMode::AlreadyLinear), far);
        assert_eq!(linearize_depth_m(-3.0, near, far, PostOpticsDepthMode::AlreadyLinear), far);
        assert_eq!(linearize_depth_m(f32::INFINITY, near, far, PostOpticsDepthMode::AlreadyLinear), far);
        assert_eq!(linearize_depth_m(f32::NAN, near, far, PostOpticsDepthMode::ReverseZInfinite), far);
        assert_eq!(linearize_depth_m(f32::NAN, near, far, PostOpticsDepthMode::AlreadyLinear), far);
    }

    #[test]
    fn depth_mode_encodes_cleanly_in_post_optics_uniform() {
        for mode in [
            PostOpticsDepthMode::StandardZ,
            PostOpticsDepthMode::ReverseZFinite,
            PostOpticsDepthMode::ReverseZInfinite,
            PostOpticsDepthMode::AlreadyLinear,
        ] {
            let u = with_depth_mode(PostOpticsUniform::default_for_viewport(1280, 720, 3), mode);
            assert_eq!(u.flags_and_aov[3], mode.as_u32());
            assert_eq!(PostOpticsDepthMode::from_u32(u.flags_and_aov[3]), Some(mode));
            assert!(u.validate().is_ok());
        }
        assert_eq!(PostOpticsDepthMode::from_u32(99), None);
    }

    #[cfg(any(feature = "wgsl-forge", feature = "webgl2"))]
    #[test]
    fn post_optics_wgsl_preserves_order_and_webgl2_budget() {
        let module = prism::front::wgsl::parse_str(POST_OPTICS_WGSL).expect("WGSL parse");
        prism::valid::Validator::new(
            prism::valid::ValidationFlags::all(),
            prism::valid::Capabilities::all(),
        )
        .validate(&module)
        .expect("WGSL validation");
        let mut texture_units = 0usize;
        let mut ubo_bytes = 0u32;
        for (_, gv) in module.global_variables.iter() {
            match &module.types[gv.ty].inner {
                prism::TypeInner::Image { .. } => texture_units += 1,
                prism::TypeInner::Struct { span, .. }
                    if gv.space == prism::AddressSpace::Uniform =>
                {
                    ubo_bytes += *span;
                }
                _ => {}
            }
        }
        assert!(texture_units <= 5);
        assert!(ubo_bytes < 1024);
        assert!(POST_OPTICS_WGSL.contains("DEPTH_MODE_ALREADY_LINEAR"));
        let frag_body = POST_OPTICS_WGSL.split("fn fragment_main").nth(1).unwrap();
        let i_mb = frag_body.find("gather_velocity_blur").unwrap();
        let i_dof = frag_body.find("gather_physical_dof").unwrap();
        let i_bloom = frag_body.find("FLAG_BLOOM").unwrap();
        let i_exp = frag_body.find("color *= exposure_scale").unwrap();
        let i_lut = frag_body.find("apply_lut_3d").unwrap();
        let i_cas = frag_body.find("apply_cas_5tap").unwrap();
        assert!(i_mb < i_dof && i_dof < i_bloom && i_bloom < i_exp && i_exp < i_lut && i_lut < i_cas);
    }
}
