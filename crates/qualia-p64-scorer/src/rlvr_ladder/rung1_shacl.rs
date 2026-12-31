// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Rung 1 (μs-scale): deterministic SHACL validation for 9-basis SI unit dimensions,
//! coordinate frame equality, radiometric flux conservation, and `dcterms`/`prov` presence.

use crate::scan::has_zero_width_or_bidi;
use crate::scan_turtle::{has_namespaced_term, DCTERMS_NS, PROV_NS};

use super::{RungId, RungVerdict};

pub const PEN_SI_UNIT_MISMATCH: u32 = 1 << 0;
pub const PEN_FRAME_MISMATCH: u32 = 1 << 1;
pub const PEN_CONSERVATION_NON_FINITE: u32 = 1 << 2;
pub const PEN_CONSERVATION_VIOLATION: u32 = 1 << 3;
pub const PEN_MISSING_DCTERMS: u32 = 1 << 4;
pub const PEN_MISSING_PROV: u32 = 1 << 5;
pub const PEN_INVALID_TEXT_ENCODING: u32 = 1 << 6;

pub const DIAG_SI_UNIT_MISMATCH: u32 = 0x1001;
pub const DIAG_FRAME_MISMATCH: u32 = 0x1002;
pub const DIAG_NON_FINITE_FLUX: u32 = 0x1003;
pub const DIAG_FLUX_EXCEEDS_INCIDENT: u32 = 0x1004;
pub const DIAG_MISSING_DCTERMS: u32 = 0x1005;
pub const DIAG_MISSING_PROV: u32 = 0x1006;
pub const DIAG_SI_EXPONENT_OVERFLOW: u32 = 0x1007;
pub const DIAG_MISSING_FLUX_SAMPLE: u32 = 0x1008;
pub const DIAG_ZERO_WIDTH_METADATA: u32 = 0x1009;

/// 9-basis SI exponent tuple: `[m, kg, s, A, K, mol, cd, rad, sr]`.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SiDimension {
    pub exponents: [i8; 9],
}

impl SiDimension {
    pub const DIMENSIONLESS: Self = Self { exponents: [0; 9] };
    pub const LENGTH: Self = Self { exponents: [1, 0, 0, 0, 0, 0, 0, 0, 0] };
    pub const AREA: Self = Self { exponents: [2, 0, 0, 0, 0, 0, 0, 0, 0] };
    pub const VOLUME: Self = Self { exponents: [3, 0, 0, 0, 0, 0, 0, 0, 0] };
    pub const TIME: Self = Self { exponents: [0, 0, 1, 0, 0, 0, 0, 0, 0] };
    pub const SPEED: Self = Self { exponents: [1, 0, -1, 0, 0, 0, 0, 0, 0] };
    pub const TEMPERATURE: Self = Self { exponents: [0, 0, 0, 0, 1, 0, 0, 0, 0] };
    pub const SOLID_ANGLE: Self = Self { exponents: [0, 0, 0, 0, 0, 0, 0, 0, 1] };
    pub const POWER_WATT: Self = Self { exponents: [2, 1, -3, 0, 0, 0, 0, 0, 0] };
    pub const IRRADIANCE: Self = Self { exponents: [0, 1, -3, 0, 0, 0, 0, 0, 0] };
    pub const RADIANCE: Self = Self { exponents: [0, 1, -3, 0, 0, 0, 0, 0, -1] };

    #[inline]
    pub const fn new(exponents: [i8; 9]) -> Self {
        Self { exponents }
    }

    pub const fn mul(self, rhs: Self) -> Option<Self> {
        let mut out = [0i8; 9];
        let mut i = 0;
        while i < 9 {
            match self.exponents[i].checked_add(rhs.exponents[i]) {
                Some(v) => out[i] = v,
                None => return None,
            }
            i += 1;
        }
        Some(Self { exponents: out })
    }

    pub const fn div(self, rhs: Self) -> Option<Self> {
        let mut out = [0i8; 9];
        let mut i = 0;
        while i < 9 {
            match self.exponents[i].checked_sub(rhs.exponents[i]) {
                Some(v) => out[i] = v,
                None => return None,
            }
            i += 1;
        }
        Some(Self { exponents: out })
    }

    #[inline]
    pub const fn is_compatible(self, rhs: Self) -> bool {
        let mut i = 0;
        while i < 9 {
            if self.exponents[i] != rhs.exponents[i] {
                return false;
            }
            i += 1;
        }
        true
    }
}

/// Dimensional operation checked by Rung 1.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum UnitOp {
    AddOrAssign = 0,
    Sub = 1,
    Compare = 2,
    Multiply = 3,
    Divide = 4,
}

/// Single SI-dimension compatibility constraint.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct UnitCheck {
    pub lhs: SiDimension,
    pub rhs: SiDimension,
    pub op: UnitOp,
    pub expected_result: Option<SiDimension>,
}

/// Canonical coordinate reference frame for spatial and optical quantities.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum CoordinateFrame {
    WorldSpace = 0,
    ViewSpace = 1,
    TangentSpace = 2,
    ObjectSpace = 3,
    ClipSpace = 4,
    ScreenSpace = 5,
}

/// Coordinate-frame pairing checked fail-closed unless an explicit transform connects them.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct FrameBinding {
    pub lhs: CoordinateFrame,
    pub rhs: CoordinateFrame,
    pub has_explicit_transform: bool,
}

/// Incident vs outgoing energy/radiometric flux observation.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FluxSample {
    pub incident_flux: f64,
    pub outgoing_flux: f64,
}

/// Summary of Dublin Core (`dcterms:*`) and W3C PROV (`prov:*`) metadata presence.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct MetadataPresence {
    pub has_dcterms_title: bool,
    pub has_dcterms_license: bool,
    pub has_prov_was_attributed_to: bool,
    pub has_prov_was_generated_by: bool,
}

/// Input slice bundle evaluated by Rung 1 SHACL validation.
#[derive(Copy, Clone, Debug)]
pub struct ShaclArtifact<'a> {
    pub unit_checks: &'a [UnitCheck],
    pub frame_bindings: &'a [FrameBinding],
    pub flux_samples: &'a [FluxSample],
    pub metadata: MetadataPresence,
    /// Optional Turtle/VibeScript text; when present, `dcterms:title` and
    /// `prov:wasAttributedTo` are also verified outside comments and quoted strings.
    pub source_text: Option<&'a str>,
}

/// Policy configuration for Rung 1 SHACL checks.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ShaclConfig {
    pub flux_tolerance: f64,
    pub require_flux_sample: bool,
    pub require_license_and_generated_by: bool,
    pub forbid_transform_bridge: bool,
}

impl Default for ShaclConfig {
    fn default() -> Self {
        Self {
            flux_tolerance: 1e-6,
            require_flux_sample: true,
            require_license_and_generated_by: false,
            forbid_transform_bridge: false,
        }
    }
}

impl ShaclConfig {
    #[inline]
    pub fn is_valid(&self) -> bool {
        self.flux_tolerance.is_finite() && self.flux_tolerance >= 0.0
    }
}

/// Executes deterministic μs-scale Rung 1 SHACL checks.
pub fn evaluate_rung1(config: &ShaclConfig, artifact: &ShaclArtifact<'_>) -> RungVerdict {
    if !config.is_valid() {
        return RungVerdict::fail(
            RungId::Rung1Shacl,
            PEN_CONSERVATION_NON_FINITE,
            DIAG_NON_FINITE_FLUX,
            0,
        );
    }

    let mut penalty_bits = 0u32;
    let mut first_diag = 0u32;
    let mut record = |bit: u32, diag: u32| {
        penalty_bits |= bit;
        if first_diag == 0 {
            first_diag = diag;
        }
    };

    for check in artifact.unit_checks {
        match check.op {
            UnitOp::AddOrAssign | UnitOp::Sub | UnitOp::Compare => {
                if !check.lhs.is_compatible(check.rhs) {
                    record(PEN_SI_UNIT_MISMATCH, DIAG_SI_UNIT_MISMATCH);
                } else if let Some(exp) = check.expected_result {
                    if !check.lhs.is_compatible(exp) {
                        record(PEN_SI_UNIT_MISMATCH, DIAG_SI_UNIT_MISMATCH);
                    }
                }
            }
            UnitOp::Multiply => match check.lhs.mul(check.rhs) {
                None => record(PEN_SI_UNIT_MISMATCH, DIAG_SI_EXPONENT_OVERFLOW),
                Some(prod) => {
                    if let Some(exp) = check.expected_result {
                        if !prod.is_compatible(exp) {
                            record(PEN_SI_UNIT_MISMATCH, DIAG_SI_UNIT_MISMATCH);
                        }
                    }
                }
            },
            UnitOp::Divide => match check.lhs.div(check.rhs) {
                None => record(PEN_SI_UNIT_MISMATCH, DIAG_SI_EXPONENT_OVERFLOW),
                Some(quot) => {
                    if let Some(exp) = check.expected_result {
                        if !quot.is_compatible(exp) {
                            record(PEN_SI_UNIT_MISMATCH, DIAG_SI_UNIT_MISMATCH);
                        }
                    }
                }
            },
        }
    }

    for fb in artifact.frame_bindings {
        if fb.lhs != fb.rhs && (config.forbid_transform_bridge || !fb.has_explicit_transform) {
            record(PEN_FRAME_MISMATCH, DIAG_FRAME_MISMATCH);
        }
    }

    if artifact.flux_samples.is_empty() && config.require_flux_sample {
        record(PEN_CONSERVATION_VIOLATION, DIAG_MISSING_FLUX_SAMPLE);
    } else {
        for sample in artifact.flux_samples {
            if !sample.incident_flux.is_finite()
                || !sample.outgoing_flux.is_finite()
                || sample.incident_flux < 0.0
                || sample.outgoing_flux < 0.0
            {
                record(PEN_CONSERVATION_NON_FINITE, DIAG_NON_FINITE_FLUX);
            } else if sample.outgoing_flux > sample.incident_flux + config.flux_tolerance {
                record(PEN_CONSERVATION_VIOLATION, DIAG_FLUX_EXCEEDS_INCIDENT);
            }
        }
    }

    let mut has_title = artifact.metadata.has_dcterms_title;
    let mut has_attr = artifact.metadata.has_prov_was_attributed_to;
    let mut has_license = artifact.metadata.has_dcterms_license;
    let mut has_gen = artifact.metadata.has_prov_was_generated_by;

    if let Some(text) = artifact.source_text {
        if has_zero_width_or_bidi(text) {
            record(PEN_INVALID_TEXT_ENCODING, DIAG_ZERO_WIDTH_METADATA);
        } else {
            let bytes = text.as_bytes();
            has_title = has_title
                && has_namespaced_term(bytes, DCTERMS_NS, b"dcterms", b"title", false);
            has_attr = has_attr
                && has_namespaced_term(bytes, PROV_NS, b"prov", b"wasAttributedTo", false);
            has_license = has_license
                && has_namespaced_term(bytes, DCTERMS_NS, b"dcterms", b"license", false);
            has_gen = has_gen
                && has_namespaced_term(bytes, PROV_NS, b"prov", b"wasGeneratedBy", false);
        }
    }

    if !has_title || (config.require_license_and_generated_by && !has_license) {
        record(PEN_MISSING_DCTERMS, DIAG_MISSING_DCTERMS);
    }
    if !has_attr || (config.require_license_and_generated_by && !has_gen) {
        record(PEN_MISSING_PROV, DIAG_MISSING_PROV);
    }

    if penalty_bits != 0 {
        return RungVerdict::fail(RungId::Rung1Shacl, penalty_bits, first_diag, 0);
    }

    let optional_bonus = (u8::from(has_license) + u8::from(has_gen)) as f32 * 0.05;
    RungVerdict::pass(RungId::Rung1Shacl, (0.9 + optional_bonus).min(1.0), 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_shacl<'a>(source_text: Option<&'a str>) -> ShaclArtifact<'a> {
        ShaclArtifact {
            unit_checks: &[
                UnitCheck {
                    lhs: SiDimension::RADIANCE,
                    rhs: SiDimension::RADIANCE,
                    op: UnitOp::AddOrAssign,
                    expected_result: Some(SiDimension::RADIANCE),
                },
                UnitCheck {
                    lhs: SiDimension::RADIANCE,
                    rhs: SiDimension::SOLID_ANGLE,
                    op: UnitOp::Multiply,
                    expected_result: Some(SiDimension::IRRADIANCE),
                },
            ],
            frame_bindings: &[
                FrameBinding { lhs: CoordinateFrame::WorldSpace, rhs: CoordinateFrame::WorldSpace, has_explicit_transform: false },
                FrameBinding { lhs: CoordinateFrame::ViewSpace, rhs: CoordinateFrame::TangentSpace, has_explicit_transform: true },
            ],
            flux_samples: &[FluxSample { incident_flux: 10.0, outgoing_flux: 7.5 }],
            metadata: MetadataPresence {
                has_dcterms_title: true,
                has_dcterms_license: true,
                has_prov_was_attributed_to: true,
                has_prov_was_generated_by: true,
            },
            source_text,
        }
    }

    #[test]
    fn rung1_passes_valid_and_rejects_violations() {
        let cfg = ShaclConfig::default();
        let src = "@prefix dcterms: <http://purl.org/dc/terms/> .\n@prefix prov: <http://www.w3.org/ns/prov#> .\ndcterms:title \"BRDF\" ; dcterms:license <https://example.org/lic> ; prov:wasAttributedTo <did:q42:a> ; prov:wasGeneratedBy <did:q42:g> .";
        let ok = evaluate_rung1(&cfg, &valid_shacl(Some(src)));
        assert!(ok.passed && (ok.score - 1.0).abs() < 1e-6 && ok.penalty_bits == 0);

        // String-stuffed optional license/wasGeneratedBy must NOT award the +0.10 bonus.
        let spoof_opt = "@prefix dcterms: <http://purl.org/dc/terms/> .\n@prefix prov: <http://www.w3.org/ns/prov#> .\ndcterms:title \"dcterms:license prov:wasGeneratedBy\" ; prov:wasAttributedTo <did:q42:a> .";
        let r_spoof = evaluate_rung1(&cfg, &valid_shacl(Some(spoof_opt)));
        assert!(r_spoof.passed && (r_spoof.score - 0.9).abs() < 1e-6 && r_spoof.penalty_bits == 0);
        let strict_cfg = ShaclConfig { require_license_and_generated_by: true, ..cfg };
        assert!(!evaluate_rung1(&strict_cfg, &valid_shacl(Some(spoof_opt))).passed);

        let mut bad_si = valid_shacl(None);
        bad_si.unit_checks = &[UnitCheck { lhs: SiDimension::RADIANCE, rhs: SiDimension::DIMENSIONLESS, op: UnitOp::AddOrAssign, expected_result: None }];
        let r_si = evaluate_rung1(&cfg, &bad_si);
        assert!(!r_si.passed && (r_si.penalty_bits & PEN_SI_UNIT_MISMATCH) != 0 && r_si.diagnostic_code == DIAG_SI_UNIT_MISMATCH);

        let mut bad_ov = valid_shacl(None);
        let ov_checks = [UnitCheck { lhs: SiDimension::new([120, 0, 0, 0, 0, 0, 0, 0, 0]), rhs: SiDimension::new([20, 0, 0, 0, 0, 0, 0, 0, 0]), op: UnitOp::Multiply, expected_result: None }];
        bad_ov.unit_checks = &ov_checks;
        assert_eq!(evaluate_rung1(&cfg, &bad_ov).diagnostic_code, DIAG_SI_EXPONENT_OVERFLOW);

        let mut bad_frame = valid_shacl(None);
        bad_frame.frame_bindings = &[FrameBinding { lhs: CoordinateFrame::WorldSpace, rhs: CoordinateFrame::ViewSpace, has_explicit_transform: false }];
        let r_fr = evaluate_rung1(&cfg, &bad_frame);
        assert!(!r_fr.passed && (r_fr.penalty_bits & PEN_FRAME_MISMATCH) != 0);

        let mut bad_flux = valid_shacl(None);
        bad_flux.flux_samples = &[FluxSample { incident_flux: 1.0, outgoing_flux: 1.01 }];
        let r_fl = evaluate_rung1(&cfg, &bad_flux);
        assert!(!r_fl.passed && (r_fl.penalty_bits & PEN_CONSERVATION_VIOLATION) != 0);

        bad_flux.flux_samples = &[FluxSample { incident_flux: f64::NAN, outgoing_flux: 0.5 }];
        assert!((evaluate_rung1(&cfg, &bad_flux).penalty_bits & PEN_CONSERVATION_NON_FINITE) != 0);

        bad_flux.flux_samples = &[];
        assert_eq!(evaluate_rung1(&cfg, &bad_flux).diagnostic_code, DIAG_MISSING_FLUX_SAMPLE);

        let mut bad_meta = valid_shacl(Some("env:note \"dcterms:title prov:wasAttributedTo\" ."));
        let r_m = evaluate_rung1(&cfg, &bad_meta);
        assert!(!r_m.passed && (r_m.penalty_bits & (PEN_MISSING_DCTERMS | PEN_MISSING_PROV)) == (PEN_MISSING_DCTERMS | PEN_MISSING_PROV));

        bad_meta.metadata = MetadataPresence::default();
        bad_meta.source_text = None;
        assert!((evaluate_rung1(&cfg, &bad_meta).penalty_bits & (PEN_MISSING_DCTERMS | PEN_MISSING_PROV)) != 0);

        let zw = valid_shacl(Some("dcterms:title \"x\"\u{200B} ; prov:wasAttributedTo <a> ."));
        assert!((evaluate_rung1(&cfg, &zw).penalty_bits & PEN_INVALID_TEXT_ENCODING) != 0);
    }
}
