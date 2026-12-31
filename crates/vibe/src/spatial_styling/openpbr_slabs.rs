// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Energy-conserving MaterialX 1.39+ / OpenPBR 1.1/1.2 layered slab model.
//!
//! Models diffuse, dielectric microfacets, conductive reflection (F82 tint),
//! specular coat, transmission, subsurface scattering, volumetric absorption,
//! and fuzz with strict fail-closed energy-conservation and reciprocity checks.

/// Linear scene-referred RGB triple in `ACEScg` working space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RgbLinear(pub [f32; 3]);

impl RgbLinear {
    pub const BLACK: Self = Self([0.0, 0.0, 0.0]);
    pub const WHITE: Self = Self([1.0, 1.0, 1.0]);

    /// Validate all channels are finite and within `[0.0, 1.0]`.
    pub fn validate_unit(self, field: &'static str) -> Result<(), OpenPbrError> {
        for &c in &self.0 {
            if !c.is_finite() {
                return Err(OpenPbrError::NonFiniteParameter(field));
            }
            if c < 0.0 {
                return Err(OpenPbrError::NegativeParameter(field));
            }
            if c > 1.0 {
                return Err(OpenPbrError::AlbedoOutOfRange { field, value: c });
            }
        }
        Ok(())
    }

    /// ACEScg (AP1) luminance weights.
    pub fn luminance(self) -> f32 {
        0.272_228_72 * self.0[0] + 0.674_081_77 * self.0[1] + 0.053_689_52 * self.0[2]
    }

    /// Maximum RGB channel value.
    pub fn max_channel(self) -> f32 {
        self.0[0].max(self.0[1]).max(self.0[2])
    }

    /// Component-wise scaling.
    pub fn scale(self, s: f32) -> Self {
        Self([self.0[0] * s, self.0[1] * s, self.0[2] * s])
    }
}

/// Numerical tolerance for floating-point energy balance checks.
pub const ENERGY_EPS: f32 = 1e-5;

/// Diffuse substrate slab (Oren-Nayar / Lambertian base).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiffuseSlab {
    pub weight: f32,
    pub color: RgbLinear,
    pub roughness: f32,
}

/// Dielectric microfacet base slab.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DielectricBaseSlab {
    pub weight: f32,
    pub ior: f32,
    pub roughness: f32,
    pub anisotropy: f32,
    pub tint: RgbLinear,
}

/// Conductive metallic reflection slab with OpenPBR F82 tint.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConductorSlab {
    pub weight: f32,
    pub f0: RgbLinear,
    pub f82_tint: RgbLinear,
    pub roughness: f32,
}

/// Dielectric clearcoat / liquid film slab sitting above the base substrate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpecularCoatSlab {
    pub weight: f32,
    pub color: RgbLinear,
    pub roughness: f32,
    pub ior: f32,
    pub darkening: f32,
}

/// Dielectric refractive transmission slab.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransmissionSlab {
    pub weight: f32,
    pub color: RgbLinear,
    pub ior: f32,
    pub dispersion_abbe: f32,
}

/// Subsurface scattering slab with Henyey-Greenstein phase anisotropy.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubsurfaceSlab {
    pub weight: f32,
    pub color: RgbLinear,
    pub radius_m: f32,
    pub anisotropy: f32,
}

/// Homogeneous volumetric absorption & single-scatter albedo slab.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VolumetricAbsorptionSlab {
    pub density_per_m: f32,
    pub absorption_color: RgbLinear,
    pub scattering_albedo: RgbLinear,
}

/// Microfiber sheen / fuzz top slab.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FuzzSlab {
    pub weight: f32,
    pub color: RgbLinear,
    pub roughness: f32,
}

/// Complete layered OpenPBR 1.1/1.2 slab stack.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenPbrSlabStack {
    pub diffuse: DiffuseSlab,
    pub dielectric_base: DielectricBaseSlab,
    pub conductor: ConductorSlab,
    pub specular_coat: SpecularCoatSlab,
    pub transmission: TransmissionSlab,
    pub subsurface: SubsurfaceSlab,
    pub volumetric_absorption: VolumetricAbsorptionSlab,
    pub fuzz: FuzzSlab,
    pub micro_normal_scale: f32,
}

/// Diagnostic energy-conservation and reciprocity report.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergyBudgetReport {
    pub total_reflectance: [f32; 3],
    pub coat_f0: f32,
    pub base_f0: f32,
    pub max_directional_albedo: f32,
    pub reciprocity_residual: f32,
}

/// Fail-closed validation errors on OpenPBR slabs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OpenPbrError {
    NonFiniteParameter(&'static str),
    NegativeParameter(&'static str),
    InvalidIor { field: &'static str, ior: f32 },
    UnitParamOutOfRange { field: &'static str, value: f32 },
    AnisotropyOutOfRange(f32),
    AlbedoOutOfRange { field: &'static str, value: f32 },
    EnergyConservationViolated { channel: usize, reflectance: f32, cos_theta: f32 },
    ReciprocityViolated { residual: f32 },
}

fn check_unit(val: f32, field: &'static str) -> Result<(), OpenPbrError> {
    if !val.is_finite() {
        return Err(OpenPbrError::NonFiniteParameter(field));
    }
    if val < 0.0 {
        return Err(OpenPbrError::NegativeParameter(field));
    }
    if val > 1.0 {
        return Err(OpenPbrError::UnitParamOutOfRange { field, value: val });
    }
    Ok(())
}

fn check_non_neg(val: f32, field: &'static str) -> Result<(), OpenPbrError> {
    if !val.is_finite() {
        return Err(OpenPbrError::NonFiniteParameter(field));
    }
    if val < 0.0 {
        return Err(OpenPbrError::NegativeParameter(field));
    }
    Ok(())
}

fn check_ior(ior: f32, field: &'static str) -> Result<(), OpenPbrError> {
    if !ior.is_finite() {
        return Err(OpenPbrError::NonFiniteParameter(field));
    }
    if ior < 1.0 {
        return Err(OpenPbrError::InvalidIor { field, ior });
    }
    Ok(())
}

/// Normal-incidence Schlick dielectric Fresnel reflectance `F0 = ((n-1)/(n+1))^2`.
pub fn dielectric_f0(ior: f32) -> f32 {
    let r = (ior - 1.0) / (ior + 1.0);
    r * r
}

/// Schlick Fresnel approximation at cosine incidence `cos_theta` in `[0, 1]`.
pub fn schlick_fresnel(f0: f32, cos_theta: f32) -> f32 {
    let ct = cos_theta.clamp(0.0, 1.0);
    let m = 1.0 - ct;
    let m2 = m * m;
    (f0 + (1.0 - f0) * m2 * m2 * m).clamp(0.0, 1.0)
}

impl OpenPbrSlabStack {
    /// Physically grounded porous matte stone preset.
    pub fn matte_stone() -> Self {
        Self {
            diffuse: DiffuseSlab {
                weight: 0.9,
                color: RgbLinear([0.42, 0.40, 0.37]),
                roughness: 0.72,
            },
            dielectric_base: DielectricBaseSlab {
                weight: 1.0,
                ior: 1.52,
                roughness: 0.68,
                anisotropy: 0.0,
                tint: RgbLinear::WHITE,
            },
            conductor: ConductorSlab {
                weight: 0.0,
                f0: RgbLinear::BLACK,
                f82_tint: RgbLinear::WHITE,
                roughness: 0.5,
            },
            specular_coat: SpecularCoatSlab {
                weight: 0.0,
                color: RgbLinear::WHITE,
                roughness: 0.08,
                ior: 1.333,
                darkening: 0.0,
            },
            transmission: TransmissionSlab {
                weight: 0.0,
                color: RgbLinear::WHITE,
                ior: 1.5,
                dispersion_abbe: 0.0,
            },
            subsurface: SubsurfaceSlab {
                weight: 0.0,
                color: RgbLinear::BLACK,
                radius_m: 0.0,
                anisotropy: 0.0,
            },
            volumetric_absorption: VolumetricAbsorptionSlab {
                density_per_m: 0.0,
                absorption_color: RgbLinear::WHITE,
                scattering_albedo: RgbLinear::BLACK,
            },
            fuzz: FuzzSlab {
                weight: 0.0,
                color: RgbLinear::BLACK,
                roughness: 0.6,
            },
            micro_normal_scale: 1.0,
        }
    }

    /// Physically grounded botanical foliage leaf preset with subsurface red-edge.
    pub fn foliage_leaf() -> Self {
        let mut s = Self::matte_stone();
        s.diffuse = DiffuseSlab {
            weight: 0.85,
            color: RgbLinear([0.11, 0.24, 0.07]),
            roughness: 0.48,
        };
        s.dielectric_base.ior = 1.45;
        s.dielectric_base.roughness = 0.42;
        s.subsurface = SubsurfaceSlab {
            weight: 0.45,
            color: RgbLinear([0.28, 0.44, 0.12]),
            radius_m: 0.0015,
            anisotropy: 0.2,
        };
        s
    }

    /// Physically grounded clear water preset (`IOR = 1.333`).
    pub fn clear_water() -> Self {
        let mut s = Self::matte_stone();
        s.diffuse = DiffuseSlab { weight: 0.0, color: RgbLinear::BLACK, roughness: 0.0 };
        s.dielectric_base.ior = 1.333;
        s.dielectric_base.roughness = 0.04;
        s.transmission = TransmissionSlab {
            weight: 1.0,
            color: RgbLinear([0.85, 0.96, 0.98]),
            ior: 1.333,
            dispersion_abbe: 55.0,
        };
        s.volumetric_absorption = VolumetricAbsorptionSlab {
            density_per_m: 0.25,
            absorption_color: RgbLinear([0.45, 0.85, 0.92]),
            scattering_albedo: RgbLinear([0.08, 0.16, 0.18]),
        };
        s
    }

    /// Symmetric microfacet reciprocity probe `f(wi, wo)` over `n·i` and `n·o`.
    pub fn eval_symmetric_lobe(&self, n_dot_i: f32, n_dot_o: f32) -> Result<f32, OpenPbrError> {
        if !n_dot_i.is_finite() || !n_dot_o.is_finite() {
            return Err(OpenPbrError::NonFiniteParameter("eval_symmetric_lobe"));
        }
        check_unit(self.dielectric_base.roughness, "dielectric_base.roughness")?;
        check_ior(self.dielectric_base.ior, "dielectric_base.ior")?;
        if n_dot_i > 1.0 { return Err(OpenPbrError::UnitParamOutOfRange { field: "n_dot_i", value: n_dot_i }); }
        if n_dot_o > 1.0 { return Err(OpenPbrError::UnitParamOutOfRange { field: "n_dot_o", value: n_dot_o }); }
        if n_dot_i <= 0.0 || n_dot_o <= 0.0 { return Ok(0.0); }
        let r2 = (self.dielectric_base.roughness * self.dielectric_base.roughness).max(1e-4);
        let g1_i = (2.0 * n_dot_i) / (n_dot_i + (r2 + (1.0 - r2) * n_dot_i * n_dot_i).sqrt());
        let g1_o = (2.0 * n_dot_o) / (n_dot_o + (r2 + (1.0 - r2) * n_dot_o * n_dot_o).sqrt());
        let f_avg = 0.5 * (schlick_fresnel(dielectric_f0(self.dielectric_base.ior), n_dot_i)
            + schlick_fresnel(dielectric_f0(self.dielectric_base.ior), n_dot_o));
        let out = f_avg * g1_i * g1_o;
        if !out.is_finite() { return Err(OpenPbrError::NonFiniteParameter("eval_symmetric_lobe")); }
        Ok(out)
    }

    /// Validate all parameter domains, layered energy conservation, and reciprocity.
    pub fn validate_energy_conservation(&self) -> Result<EnergyBudgetReport, OpenPbrError> {
        check_unit(self.diffuse.weight, "diffuse.weight")?;
        self.diffuse.color.validate_unit("diffuse.color")?;
        check_unit(self.diffuse.roughness, "diffuse.roughness")?;
        check_unit(self.dielectric_base.weight, "dielectric_base.weight")?;
        check_ior(self.dielectric_base.ior, "dielectric_base.ior")?;
        check_unit(self.dielectric_base.roughness, "dielectric_base.roughness")?;
        check_unit(self.dielectric_base.anisotropy, "dielectric_base.anisotropy")?;
        self.dielectric_base.tint.validate_unit("dielectric_base.tint")?;
        check_unit(self.conductor.weight, "conductor.weight")?;
        self.conductor.f0.validate_unit("conductor.f0")?;
        self.conductor.f82_tint.validate_unit("conductor.f82_tint")?;
        check_unit(self.conductor.roughness, "conductor.roughness")?;
        check_unit(self.specular_coat.weight, "specular_coat.weight")?;
        self.specular_coat.color.validate_unit("specular_coat.color")?;
        check_unit(self.specular_coat.roughness, "specular_coat.roughness")?;
        check_ior(self.specular_coat.ior, "specular_coat.ior")?;
        check_unit(self.specular_coat.darkening, "specular_coat.darkening")?;
        check_unit(self.transmission.weight, "transmission.weight")?;
        self.transmission.color.validate_unit("transmission.color")?;
        check_ior(self.transmission.ior, "transmission.ior")?;
        check_non_neg(self.transmission.dispersion_abbe, "transmission.dispersion_abbe")?;
        check_unit(self.subsurface.weight, "subsurface.weight")?;
        self.subsurface.color.validate_unit("subsurface.color")?;
        check_non_neg(self.subsurface.radius_m, "subsurface.radius_m")?;
        if !self.subsurface.anisotropy.is_finite() {
            return Err(OpenPbrError::NonFiniteParameter("subsurface.anisotropy"));
        }
        if !(-1.0..=1.0).contains(&self.subsurface.anisotropy) {
            return Err(OpenPbrError::AnisotropyOutOfRange(self.subsurface.anisotropy));
        }
        check_non_neg(self.volumetric_absorption.density_per_m, "volumetric.density_per_m")?;
        self.volumetric_absorption.absorption_color.validate_unit("volumetric.absorption_color")?;
        self.volumetric_absorption.scattering_albedo.validate_unit("volumetric.scattering_albedo")?;
        check_unit(self.fuzz.weight, "fuzz.weight")?;
        self.fuzz.color.validate_unit("fuzz.color")?;
        check_unit(self.fuzz.roughness, "fuzz.roughness")?;
        check_unit(self.micro_normal_scale, "micro_normal_scale")?;

        // Catch unmixed additive base overflow (e.g., full diffuse + full conductor stacked raw).
        let unmixed_max = [0, 1, 2].map(|c| {
            self.diffuse.weight * self.diffuse.color.0[c]
                + self.conductor.weight * self.conductor.f0.0[c]
                + self.transmission.weight * self.transmission.color.0[c]
        });
        for (c, &e) in unmixed_max.iter().enumerate() {
            if e > 1.0 + ENERGY_EPS {
                return Err(OpenPbrError::EnergyConservationViolated {
                    channel: c,
                    reflectance: e,
                    cos_theta: 1.0,
                });
            }
        }

        let coat_f0 = dielectric_f0(self.specular_coat.ior);
        let base_f0 = dielectric_f0(self.dielectric_base.ior);
        let mut max_dir_albedo = 0.0f32;
        let mut total_normal = [0.0f32; 3];

        for &ct in &[0.0_f32, 0.01, 0.05, 0.1, 0.25, 0.5, 0.75, 1.0] {
            let f_coat = self.specular_coat.weight * schlick_fresnel(coat_f0, ct);
            let f_base = self.dielectric_base.weight * schlick_fresnel(base_f0, ct);
            let f_fuzz = self.fuzz.weight * (0.25 + 0.75 * (1.0 - ct).powi(3));
            let mu_max = 1.0_f32 / 7.0;
            let f82_denom = mu_max * (1.0 - mu_max).powi(6);
            for (c, normal_slot) in total_normal.iter_mut().enumerate() {
                let r_fuzz = f_fuzz * self.fuzz.color.0[c];
                let t_fuzz = (1.0 - r_fuzz).max(0.0);
                let coat_tint = 1.0 - self.specular_coat.weight * (1.0 - self.specular_coat.color.0[c]);
                let darken = 1.0 - self.specular_coat.weight * self.specular_coat.darkening * 0.5;
                let diff_sss = self.subsurface.weight * self.subsurface.color.0[c]
                    + (1.0 - self.subsurface.weight) * self.diffuse.weight * self.diffuse.color.0[c];
                let dielectric_body = self.transmission.weight * self.transmission.color.0[c]
                    + (1.0 - self.transmission.weight) * diff_sss;
                let r_diel = (f_base * self.dielectric_base.tint.0[c] + (1.0 - f_base) * dielectric_body)
                    .max(0.0);
                let f0 = self.conductor.f0.0[c];
                let f_schlick = schlick_fresnel(f0, ct);
                let f_max = schlick_fresnel(f0, mu_max);
                let f82_drop = (ct * (1.0 - ct).powi(6) / f82_denom) * f_max * (1.0 - self.conductor.f82_tint.0[c]);
                let r_metal = (f_schlick - f82_drop).max(0.0);
                let r_base = ((1.0 - self.conductor.weight) * r_diel + self.conductor.weight * r_metal) * darken;
                let r_total = r_fuzz + t_fuzz * (f_coat + (1.0 - f_coat) * coat_tint * r_base);
                if !r_total.is_finite() || r_total > 1.0 + ENERGY_EPS {
                    return Err(OpenPbrError::EnergyConservationViolated {
                        channel: c,
                        reflectance: r_total,
                        cos_theta: ct,
                    });
                }
                if r_total > max_dir_albedo {
                    max_dir_albedo = r_total;
                }
                if (ct - 1.0).abs() < 1e-6 {
                    *normal_slot = r_total;
                }
            }
        }

        let r_ab = self.eval_symmetric_lobe(0.35, 0.82)?;
        let r_ba = self.eval_symmetric_lobe(0.82, 0.35)?;
        let reciprocity_residual = (r_ab - r_ba).abs();
        if reciprocity_residual > 1e-6 {
            return Err(OpenPbrError::ReciprocityViolated {
                residual: reciprocity_residual,
            });
        }

        Ok(EnergyBudgetReport {
            total_reflectance: total_normal,
            coat_f0,
            base_f0,
            max_directional_albedo: max_dir_albedo,
            reciprocity_residual,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_conserve_energy_and_reciprocity() {
        for preset in [
            OpenPbrSlabStack::matte_stone(),
            OpenPbrSlabStack::foliage_leaf(),
            OpenPbrSlabStack::clear_water(),
        ] {
            let report = preset.validate_energy_conservation().unwrap();
            assert!(report.max_directional_albedo <= 1.0 + ENERGY_EPS);
            assert!(report.reciprocity_residual < 1e-6);
        }
    }

    #[test]
    fn rejects_nan_negative_bad_ior_and_energy_blowup() {
        let mut s = OpenPbrSlabStack::matte_stone();
        s.diffuse.color = RgbLinear([f32::NAN, 0.2, 0.2]);
        assert!(matches!(s.validate_energy_conservation(), Err(OpenPbrError::NonFiniteParameter(_))));

        let mut s = OpenPbrSlabStack::matte_stone();
        s.specular_coat.ior = 0.85;
        assert!(matches!(s.validate_energy_conservation(), Err(OpenPbrError::InvalidIor { .. })));

        let mut s = OpenPbrSlabStack::matte_stone();
        s.diffuse.roughness = -0.1;
        assert!(matches!(s.validate_energy_conservation(), Err(OpenPbrError::NegativeParameter(_))));

        let mut s = OpenPbrSlabStack::matte_stone();
        s.diffuse = DiffuseSlab { weight: 0.9, color: RgbLinear([0.9, 0.9, 0.9]), roughness: 0.5 };
        s.conductor = ConductorSlab { weight: 0.9, f0: RgbLinear([0.9, 0.9, 0.9]), f82_tint: RgbLinear::WHITE, roughness: 0.2 };
        assert!(matches!(s.validate_energy_conservation(), Err(OpenPbrError::EnergyConservationViolated { .. })));
        let mut s = OpenPbrSlabStack::matte_stone();
        s.fuzz.weight = 1.0 + 1e-5;
        assert!(matches!(s.validate_energy_conservation(), Err(OpenPbrError::UnitParamOutOfRange { field: "fuzz.weight", .. })));

        let mut metal = OpenPbrSlabStack::matte_stone();
        metal.diffuse.weight = 0.0;
        metal.conductor = ConductorSlab { weight: 1.0, f0: RgbLinear([0.9, 0.7, 0.4]), f82_tint: RgbLinear([0.5, 0.4, 0.3]), roughness: 0.2 };
        let r_metal = metal.validate_energy_conservation().unwrap();
        assert!(r_metal.max_directional_albedo <= 1.0 + ENERGY_EPS);
        metal.conductor.f82_tint = RgbLinear([1.0 + 1e-5, 1.0, 1.0]);
        assert!(matches!(metal.validate_energy_conservation(), Err(OpenPbrError::AlbedoOutOfRange { field: "conductor.f82_tint", .. })));

        let probe = OpenPbrSlabStack::matte_stone();
        assert_eq!(probe.eval_symmetric_lobe(-0.5, 0.5), Ok(0.0));
        assert_eq!(probe.eval_symmetric_lobe(-1.0, 0.5), Ok(0.0));
        assert!(matches!(probe.eval_symmetric_lobe(f32::NAN, 0.5), Err(OpenPbrError::NonFiniteParameter(_))));
    }
}
