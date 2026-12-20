//! Validation and ABI lowering for `direction (aura | pulse) <name> { ... }`
//! declarations into frozen 64-byte [`InstructiveDirectionEnvelope`] parcels.

use crate::ast::{DirectionDecl, DirectionModeAst, ExprKind};
use crate::error::{DiagCode, Diagnostic};
use crate::puppeteer::abi::{DirectionMode, InstructiveDirectionEnvelope, ALL_COHORTS_MASK};
use crate::puppeteer::value_eval::{
    eval_static_expr, value_as_si_f32, value_as_u32, value_as_vec3_f32, value_as_vec4_f32,
};
use crate::value::Value;
use std::collections::{BTreeMap, HashMap};

/// Validate and lower a [`DirectionDecl`] into a frozen 64-byte [`InstructiveDirectionEnvelope`].
pub fn lower_direction_decl(
    decl: &DirectionDecl,
    consts: &HashMap<String, Value>,
    cohort_ids: &BTreeMap<String, u32>,
    require_static: bool,
) -> Result<InstructiveDirectionEnvelope, Diagnostic> {
    let mut mode = match decl.mode {
        DirectionModeAst::Aura => DirectionMode::Aura,
        DirectionModeAst::Pulse => DirectionMode::Pulse,
    };
    let mut env = InstructiveDirectionEnvelope {
        origin_and_radius: [0.0, 0.0, 0.0, 1.0],
        wind_vector_and_gust: [0.0, 0.0, 0.0, 0.0],
        time_bounds_and_phase: [0.0, 0.0, 0.0, 0.0],
        cohort_mask_and_flags: [ALL_COHORTS_MASK, mode.as_u32(), 0, 0],
    };

    for prop in &decl.properties {
        let key = prop.name.as_str();
        // Allow declared cohort identifier references for `target_cohort_id` / `cohort_id`.
        if matches!(key, "target_cohort_id" | "cohort_id") {
            if let ExprKind::Ident(ref cname) = prop.value.kind {
                if let Some(&cid) = cohort_ids.get(cname) {
                    env.cohort_mask_and_flags[0] = cid;
                    continue;
                }
            }
        }
        let val = match eval_static_expr(&prop.value, consts) {
            Some(v) => Some(v),
            None if !require_static => None,
            None => {
                return Err(Diagnostic::new(
                    DiagCode::E100,
                    prop.span,
                    format!(
                        "direction '{}' property '{key}' must be statically evaluable for ABI lowering",
                        decl.name
                    ),
                ));
            }
        };
        match key {
            "origin" => {
                if let Some(v) = val {
                    let xyz = value_as_vec3_f32(&v, key, prop.span)?;
                    env.origin_and_radius[0] = xyz[0];
                    env.origin_and_radius[1] = xyz[1];
                    env.origin_and_radius[2] = xyz[2];
                }
            }
            "influence_radius" | "radius" | "radius_m" => {
                if let Some(v) = val {
                    let r = value_as_si_f32(&v, key, prop.span)?;
                    if r <= 0.0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!(
                                "direction '{}' influence_radius must be > 0.0 m (got {r})",
                                decl.name
                            ),
                        ));
                    }
                    env.origin_and_radius[3] = r;
                }
            }
            "origin_and_radius" => {
                if let Some(v) = val {
                    let v4 = value_as_vec4_f32(&v, key, prop.span)?;
                    if v4[3] <= 0.0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!(
                                "direction '{}' influence_radius must be > 0.0 m (got {})",
                                decl.name, v4[3]
                            ),
                        ));
                    }
                    env.origin_and_radius = v4;
                }
            }
            "wind_vector" | "wind" => {
                if let Some(v) = val {
                    let xyz = value_as_vec3_f32(&v, key, prop.span)?;
                    env.wind_vector_and_gust[0] = xyz[0];
                    env.wind_vector_and_gust[1] = xyz[1];
                    env.wind_vector_and_gust[2] = xyz[2];
                }
            }
            "pressure_trough_pa" | "pressure_trough" => {
                if let Some(v) = val {
                    env.wind_vector_and_gust[3] = value_as_si_f32(&v, key, prop.span)?;
                }
            }
            "start_s" => {
                if let Some(v) = val {
                    let s = value_as_si_f32(&v, key, prop.span)?;
                    if s < 0.0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!("direction '{}' start_s must be >= 0.0 s (got {s})", decl.name),
                        ));
                    }
                    env.time_bounds_and_phase[0] = s;
                }
            }
            "duration_s" => {
                if let Some(v) = val {
                    let d = value_as_si_f32(&v, key, prop.span)?;
                    if d < 0.0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!("direction '{}' duration_s must be >= 0.0 s (got {d})", decl.name),
                        ));
                    }
                    env.time_bounds_and_phase[1] = d;
                }
            }
            "turbulence_intensity" => {
                if let Some(v) = val {
                    let t = value_as_si_f32(&v, key, prop.span)?;
                    if t < 0.0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!(
                                "direction '{}' turbulence_intensity must be >= 0.0 (got {t})",
                                decl.name
                            ),
                        ));
                    }
                    env.time_bounds_and_phase[2] = t;
                }
            }
            "moisture_flux_bias" => {
                if let Some(v) = val {
                    env.time_bounds_and_phase[3] = value_as_si_f32(&v, key, prop.span)?;
                }
            }
            "target_cohort_id" | "cohort_id" => {
                if let Some(v) = val {
                    env.cohort_mask_and_flags[0] = match &v {
                        Value::String(s) if s == "all" => ALL_COHORTS_MASK,
                        _ => value_as_u32(&v, key, prop.span)?,
                    };
                }
            }
            "mode" => {
                if let Some(v) = val {
                    let Value::String(s) = v else {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            "direction 'mode' must be \"aura\" or \"pulse\"",
                        ));
                    };
                    mode = match s.as_str() {
                        "aura" => DirectionMode::Aura,
                        "pulse" => DirectionMode::Pulse,
                        other => {
                            return Err(Diagnostic::new(
                                DiagCode::E100,
                                prop.span,
                                format!("invalid direction mode '{other}'; expected 'aura' or 'pulse'"),
                            ));
                        }
                    };
                    env.cohort_mask_and_flags[1] = mode.as_u32();
                }
            }
            "instrument_id" => {
                if let Some(v) = val {
                    env.cohort_mask_and_flags[2] = value_as_u32(&v, key, prop.span)?;
                }
            }
            "flags" => {
                if let Some(v) = val {
                    env.cohort_mask_and_flags[3] = value_as_u32(&v, key, prop.span)?;
                }
            }
            other => {
                return Err(Diagnostic::new(
                    DiagCode::E100,
                    prop.span,
                    format!("unknown direction property '{other}' on direction '{}'", decl.name),
                ));
            }
        }
    }

    Ok(env)
}
