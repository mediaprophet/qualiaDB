//! Unit tests for Puppeteer ABI contracts, VibeScript parsing/checking/lowering,
//! nomenclature diagnostics, and legacy `keyframe_blend` decoupling.

use super::*;
use crate::animation::{
    evaluate_preset, legacy_compat, list_all_presets, AnimationFamily,
    DEFAULT_TIMELINE_ACTUATE_PRESET,
};
use crate::bind::LocalHost;
use crate::cbor_ast::{decode, encode};
use crate::decompiler::{decompile_program, DecompileOptions};
use crate::diagnose::{diagnose, diagnose_nomenclature, diagnose_nomenclature_diagnostics};
use crate::eval::{Engine, Env};
use crate::parse::parse_program;
use crate::Budget;
use core::mem::{align_of, size_of};

#[test]
fn frozen_abi_sizes_alignments_and_roundtrips() {
    assert_eq!(size_of::<CohortDescriptor>(), 32);
    assert_eq!(align_of::<CohortDescriptor>(), 16);
    assert_eq!(size_of::<FluidPressureField>(), 48);
    assert_eq!(align_of::<FluidPressureField>(), 16);
    assert_eq!(size_of::<InstructiveDirectionEnvelope>(), 64);
    assert_eq!(align_of::<InstructiveDirectionEnvelope>(), 16);

    let cohort = CohortDescriptor {
        instance_offset: 128,
        instance_count: 512,
        diameter_min_m: 0.015,
        diameter_max_m: 0.060,
        matter_id: 7,
        flexural_rigidity_ei: 42.5,
        structural_damping: 0.12,
        flags: CohortFlags::WIND_COUPLED | CohortFlags::ACOUSTIC_EMITTER,
    };
    let c_bytes: [u8; 32] = cohort.to_bytes();
    assert_eq!(c_bytes.as_slice(), cohort.as_bytes());
    assert_eq!(CohortDescriptor::from_bytes(&c_bytes), cohort);
    assert_eq!(CohortDescriptor::from_slice(&c_bytes), Some(cohort));
    assert_eq!(CohortDescriptor::from_slice(&c_bytes[..16]), None);

    let field = FluidPressureField {
        cell_origin: [-50.0, 0.0, -50.0, 294.15],
        cell_dimensions: [2.0, 2.0, 2.0, 0.62],
        grid_resolution: [64, 32, 64, 1024],
    };
    let f_bytes: [u8; 48] = field.to_bytes();
    assert_eq!(f_bytes.as_slice(), field.as_bytes());
    assert_eq!(FluidPressureField::from_bytes(&f_bytes), field);

    let envelope = InstructiveDirectionEnvelope {
        origin_and_radius: [10.0, 15.0, -5.0, 45.0],
        wind_vector_and_gust: [8.5, 0.25, -2.0, -140.0],
        time_bounds_and_phase: [1.5, 12.0, 0.4, -0.05],
        cohort_mask_and_flags: [ALL_COHORTS_MASK, DirectionMode::Pulse.as_u32(), 9, 3],
    };
    let e_bytes: [u8; 64] = envelope.to_bytes();
    assert_eq!(e_bytes.as_slice(), envelope.as_bytes());
    assert_eq!(InstructiveDirectionEnvelope::from_bytes(&e_bytes), envelope);
    assert_eq!(envelope.mode(), Some(DirectionMode::Pulse));
}

#[test]
fn parse_check_lower_bytes_roundtrip_end_to_end() {
    let src = r#"
        const GUST_RADIUS = 35.0;

        cohort secondary_branches {
            cohort_id: 3,
            instance_offset: 64,
            instance_count: 240,
            diameter_min_m: 15mm,
            diameter_max_m: 60mm,
            matter_id: 11,
            flexural_rigidity_ei: 18.25,
            structural_damping: 0.08,
            wind_coupled: true,
            acoustic_emitter: true,
            thermal_active: true,
        }

        wind_field valley_atmosphere {
            cell_origin: [-100.0, 0.0, -100.0],
            ambient_temp_k: 291.5,
            cell_dimensions: [2.5, 2.5, 2.5],
            relative_humidity: 0.68,
            grid_resolution: [80, 40, 80],
            sim_tick_low32: 4096,
        }

        direction aura ridge_breeze {
            origin: [12.0, 18.0, -4.0],
            influence_radius: GUST_RADIUS,
            wind_vector: [6.5, 0.1, -1.2],
            pressure_trough_pa: -85.0,
            start_s: 0.0,
            duration_s: 20.0,
            turbulence_intensity: 0.25,
            moisture_flux_bias: 0.12,
            target_cohort_id: secondary_branches,
            instrument_id: 7,
            flags: 5,
        }

        direction pulse cold_front_gust {
            origin: [0.0, 25.0, 0.0],
            influence_radius: 60.0,
            wind_vector: [14.0, -0.5, 3.0],
            pressure_trough_pa: -220.0,
            start_s: 4.5,
            duration_s: 3.0,
            turbulence_intensity: 0.75,
            target_cohort_id: "all",
            instrument_id: 8,
        }
    "#;

    let report = diagnose(src);
    assert!(report.valid, "expected valid program, got: {}", report.to_json());

    let bundle = compile_puppeteer_program(src).expect("compile puppeteer program");
    assert_eq!(bundle.cohorts.len(), 1);
    assert_eq!(bundle.wind_fields.len(), 1);
    assert_eq!(bundle.directions.len(), 2);

    let (c_name, cohort) = &bundle.cohorts[0];
    assert_eq!(c_name, "secondary_branches");
    assert_eq!(cohort.instance_offset, 64);
    assert_eq!(cohort.instance_count, 240);
    assert!((cohort.diameter_min_m - 0.015).abs() < 1e-6);
    assert!((cohort.diameter_max_m - 0.060).abs() < 1e-6);
    assert_eq!(cohort.matter_id, 11);
    assert_eq!(
        cohort.flags,
        CohortFlags::WIND_COUPLED | CohortFlags::ACOUSTIC_EMITTER | CohortFlags::THERMAL_ACTIVE
    );
    let cohort_rt = CohortDescriptor::from_bytes(&cohort.to_bytes());
    assert_eq!(&cohort_rt, cohort);

    let (w_name, wf) = &bundle.wind_fields[0];
    assert_eq!(w_name, "valley_atmosphere");
    assert_eq!(wf.cell_origin, [-100.0, 0.0, -100.0, 291.5]);
    assert_eq!(wf.cell_dimensions, [2.5, 2.5, 2.5, 0.68]);
    assert_eq!(wf.grid_resolution, [80, 40, 80, 4096]);
    let wf_rt = FluidPressureField::from_bytes(&wf.to_bytes());
    assert_eq!(&wf_rt, wf);

    let (d0_name, d0) = &bundle.directions[0];
    assert_eq!(d0_name, "ridge_breeze");
    assert_eq!(d0.origin_and_radius, [12.0, 18.0, -4.0, 35.0]);
    assert_eq!(d0.wind_vector_and_gust, [6.5, 0.1, -1.2, -85.0]);
    assert_eq!(d0.time_bounds_and_phase, [0.0, 20.0, 0.25, 0.12]);
    assert_eq!(d0.cohort_mask_and_flags, [3, DirectionMode::Aura.as_u32(), 7, 5]);
    assert_eq!(InstructiveDirectionEnvelope::from_bytes(&d0.to_bytes()), *d0);

    let (d1_name, d1) = &bundle.directions[1];
    assert_eq!(d1_name, "cold_front_gust");
    assert_eq!(
        d1.cohort_mask_and_flags,
        [ALL_COHORTS_MASK, DirectionMode::Pulse.as_u32(), 8, 0]
    );
    assert_eq!(InstructiveDirectionEnvelope::from_bytes(&d1.to_bytes()), *d1);
}

#[test]
fn rejects_invalid_physical_bounds_and_modes() {
    let bad_cases = [
        ("negative diameter_min", "cohort c { diameter_min_m: -0.01, diameter_max_m: 0.05 }"),
        ("inverted diameter band", "cohort c { diameter_min_m: 0.08, diameter_max_m: 0.02 }"),
        ("zero influence radius", "direction aura d { influence_radius: 0.0 }"),
        ("negative duration", "direction pulse d { duration_s: -1.5 }"),
        ("humidity above 1", "wind_field w { relative_humidity: 1.25 }"),
        ("humidity below 0", "wind_field w { relative_humidity: -0.1 }"),
        ("non-positive temperature", "wind_field w { ambient_temp_k: 0.0 }"),
        ("zero grid resolution", "wind_field w { grid_resolution: [16, 0, 16] }"),
        ("invalid header mode", "direction wave d { influence_radius: 10.0 }"),
        ("invalid property mode", "direction d { mode: \"wave\", influence_radius: 10.0 }"),
        ("unknown cohort property", "cohort c { bogus_prop: 1 }"),
    ];

    for (label, src) in bad_cases {
        let rep = diagnose(src);
        assert!(
            !rep.valid,
            "expected failure for case '{label}', but got valid program"
        );
    }
}

#[test]
fn cbor_ast_decompiler_and_evaluator_roundtrip() {
    let src = r#"
        cohort canopy_twigs {
            diameter_min_m: 0.002,
            diameter_max_m: 0.008,
            matter_id: 4,
            wind_coupled: true,
        }
        wind_field ridge_wind {
            cell_origin: [0.0, 0.0, 0.0],
            ambient_temp_k: 295.0,
            relative_humidity: 0.55,
        }
        direction pulse gust {
            origin: [1.0, 2.0, 3.0],
            influence_radius: 15.0,
            duration_s: 2.5,
        }
    "#;
    let prog = parse_program(src).expect("parse");
    let encoded = encode(&prog);
    let decoded = decode(&encoded).expect("decode cbor ast");
    assert_eq!(decoded.items.len(), 3);

    let decompiled = decompile_program(&prog, &DecompileOptions::default());
    let reparsed = parse_program(&decompiled).expect("reparse decompiled");
    assert_eq!(reparsed.items.len(), 3);

    let mut host = LocalHost::default();
    let mut env = Env::default();
    let mut engine = Engine::with_program(&mut host, Budget::default(), &prog);
    let val = engine.eval_program(&prog, &mut env).expect("eval");
    assert!(matches!(val, crate::value::Value::Record(_)));
    assert!(env.vars.contains_key("canopy_twigs"));
    assert!(env.vars.contains_key("ridge_wind"));
    assert!(env.vars.contains_key("gust"));
}

#[test]
fn nomenclature_diagnostics_flag_deprecated_and_prohibited_terms() {
    let bad_src = format!(
        "// Legacy 3D asset inside a 3D scene with Living Form, Living World, Trueform, and {0} / {1}\nconst ok = 1;\n",
        concat!("self-", "sover", "eign"),
        concat!("sover", "eign")
    );
    let warnings = diagnose_nomenclature(&bad_src);
    let codes: Vec<&str> = warnings.iter().map(|w| w.code).collect();
    assert_eq!(codes, vec!["N001", "N002", "N003", "N004", "N005", "N006", "N007"]);

    let diags = diagnose_nomenclature_diagnostics(&bad_src);
    assert_eq!(diags.len(), 7);
    assert!(diags.iter().all(|d| d.suggested_fix.is_some()));

    let clean_src = "// Characterized Form (STEM-E) in a Characterized Place (STEP) under fiduciary stewardship.\nconst ok = 1;\n";
    assert!(diagnose_nomenclature(clean_src).is_empty());
}

#[test]
fn stage6_actuate_defaults_to_cohort_envelope_and_preserves_legacy_keyframe_compat() {
    assert_eq!(DEFAULT_TIMELINE_ACTUATE_PRESET, "cohort_envelope_actuate");
    let presets = list_all_presets();
    assert!(presets.iter().any(|p| p.preset == "cohort_envelope_actuate"));
    assert!(!presets.iter().any(|p| p.preset == "keyframe_blend"));

    let cohort_sample = evaluate_preset(
        AnimationFamily::MultiTrackTimelines,
        "cohort_envelope_actuate",
        1.25,
    );
    let default_sample = evaluate_preset(AnimationFamily::MultiTrackTimelines, "", 1.25);
    assert_eq!(cohort_sample, default_sample);
    assert!(cohort_sample.secondary > 0.0);

    // Explicit legacy fallback still functions via animation::legacy_compat.
    let legacy_direct = legacy_compat::eval_legacy_keyframe_blend(1.25);
    let legacy_via_dispatch =
        evaluate_preset(AnimationFamily::MultiTrackTimelines, "keyframe_blend", 1.25);
    assert_eq!(legacy_direct, legacy_via_dispatch);
}
