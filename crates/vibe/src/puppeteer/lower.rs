//! Type-validation and lowering of Puppeteer `cohort` and `wind_field` AST
//! items plus full [`Program`] bundle lowering into frozen cross-agent ABI structs.

use crate::ast::{CohortDecl, Item, Program, WindFieldDecl};
use crate::error::{DiagCode, Diagnostic};
use crate::puppeteer::abi::{
    CohortDescriptor, CohortFlags, FluidPressureField, InstructiveDirectionEnvelope,
};
use crate::puppeteer::lower_direction::lower_direction_decl;
use crate::puppeteer::value_eval::{
    eval_static_expr, value_as_bool, value_as_si_f32, value_as_u32, value_as_vec3_f32,
    value_as_vec3_u32,
};
use crate::value::Value;
use std::collections::{BTreeMap, HashMap};

/// Lowered binary-ABI bundle produced from a validated VibeScript [`Program`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PuppeteerBundle {
    pub cohorts: Vec<(String, CohortDescriptor)>,
    pub wind_fields: Vec<(String, FluidPressureField)>,
    pub directions: Vec<(String, InstructiveDirectionEnvelope)>,
    pub cohort_ids: BTreeMap<String, u32>,
}

/// Validate and lower a [`CohortDecl`] into its optional logical `cohort_id` and frozen
/// 32-byte [`CohortDescriptor`]. When `require_static` is `false` (during typechecking),
/// dynamically computed property expressions are allowed through after type/effect walking.
pub fn lower_cohort_decl(
    decl: &CohortDecl,
    consts: &HashMap<String, Value>,
    require_static: bool,
) -> Result<(Option<u32>, CohortDescriptor), Diagnostic> {
    let mut desc = CohortDescriptor::default();
    let mut cohort_id: Option<u32> = None;
    let mut has_max = false;
    let mut has_min = false;

    for prop in &decl.properties {
        let key = prop.name.as_str();
        let val = match eval_static_expr(&prop.value, consts) {
            Some(v) => Some(v),
            None if !require_static => None,
            None => {
                return Err(Diagnostic::new(
                    DiagCode::E100,
                    prop.span,
                    format!(
                        "cohort '{}' property '{key}' must be statically evaluable for ABI lowering",
                        decl.name
                    ),
                ));
            }
        };
        match key {
            "cohort_id" => {
                if let Some(v) = val {
                    cohort_id = Some(value_as_u32(&v, key, prop.span)?);
                }
            }
            "instance_offset" => {
                if let Some(v) = val {
                    desc.instance_offset = value_as_u32(&v, key, prop.span)?;
                }
            }
            "instance_count" => {
                if let Some(v) = val {
                    desc.instance_count = value_as_u32(&v, key, prop.span)?;
                }
            }
            "diameter_min_m" => {
                if let Some(v) = val {
                    let d = value_as_si_f32(&v, key, prop.span)?;
                    if d < 0.0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!(
                                "cohort '{}' diameter_min_m must be >= 0.0 (got {d})",
                                decl.name
                            ),
                        ));
                    }
                    desc.diameter_min_m = d;
                    has_min = true;
                }
            }
            "diameter_max_m" => {
                if let Some(v) = val {
                    let d = value_as_si_f32(&v, key, prop.span)?;
                    if d < 0.0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!(
                                "cohort '{}' diameter_max_m must be >= 0.0 (got {d})",
                                decl.name
                            ),
                        ));
                    }
                    desc.diameter_max_m = d;
                    has_max = true;
                }
            }
            "matter_id" => {
                if let Some(v) = val {
                    desc.matter_id = value_as_u32(&v, key, prop.span)?;
                }
            }
            "flexural_rigidity_ei" => {
                if let Some(v) = val {
                    let ei = value_as_si_f32(&v, key, prop.span)?;
                    if ei < 0.0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!(
                                "cohort '{}' flexural_rigidity_ei must be >= 0.0 (got {ei})",
                                decl.name
                            ),
                        ));
                    }
                    desc.flexural_rigidity_ei = ei;
                }
            }
            "structural_damping" => {
                if let Some(v) = val {
                    let damp = value_as_si_f32(&v, key, prop.span)?;
                    if damp < 0.0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!(
                                "cohort '{}' structural_damping must be >= 0.0 (got {damp})",
                                decl.name
                            ),
                        ));
                    }
                    desc.structural_damping = damp;
                }
            }
            "flags" => {
                if let Some(v) = val {
                    desc.flags |= value_as_u32(&v, key, prop.span)?;
                }
            }
            "wind_coupled" => {
                if let Some(v) = val {
                    if value_as_bool(&v, key, prop.span)? {
                        desc.flags |= CohortFlags::WIND_COUPLED;
                    } else {
                        desc.flags &= !CohortFlags::WIND_COUPLED;
                    }
                }
            }
            "acoustic_emitter" => {
                if let Some(v) = val {
                    if value_as_bool(&v, key, prop.span)? {
                        desc.flags |= CohortFlags::ACOUSTIC_EMITTER;
                    } else {
                        desc.flags &= !CohortFlags::ACOUSTIC_EMITTER;
                    }
                }
            }
            "thermal_active" => {
                if let Some(v) = val {
                    if value_as_bool(&v, key, prop.span)? {
                        desc.flags |= CohortFlags::THERMAL_ACTIVE;
                    } else {
                        desc.flags &= !CohortFlags::THERMAL_ACTIVE;
                    }
                }
            }
            other => {
                return Err(Diagnostic::new(
                    DiagCode::E100,
                    prop.span,
                    format!("unknown cohort property '{other}' on cohort '{}'", decl.name),
                ));
            }
        }
    }

    if has_min && !has_max {
        desc.diameter_max_m = desc.diameter_min_m;
    }
    if has_max && desc.diameter_max_m < desc.diameter_min_m {
        return Err(Diagnostic::new(
            DiagCode::E100,
            decl.span,
            format!(
                "cohort '{}' diameter_max_m ({}) must be >= diameter_min_m ({})",
                decl.name, desc.diameter_max_m, desc.diameter_min_m
            ),
        ));
    }

    Ok((cohort_id, desc))
}

/// Validate and lower a [`WindFieldDecl`] into a frozen 48-byte [`FluidPressureField`].
pub fn lower_wind_field_decl(
    decl: &WindFieldDecl,
    consts: &HashMap<String, Value>,
    require_static: bool,
) -> Result<FluidPressureField, Diagnostic> {
    let mut field = FluidPressureField {
        cell_origin: [0.0, 0.0, 0.0, 293.15],
        cell_dimensions: [1.0, 1.0, 1.0, 0.5],
        grid_resolution: [1, 1, 1, 0],
    };

    for prop in &decl.properties {
        let key = prop.name.as_str();
        let val = match eval_static_expr(&prop.value, consts) {
            Some(v) => Some(v),
            None if !require_static => None,
            None => {
                return Err(Diagnostic::new(
                    DiagCode::E100,
                    prop.span,
                    format!(
                        "wind_field '{}' property '{key}' must be statically evaluable for ABI lowering",
                        decl.name
                    ),
                ));
            }
        };
        match key {
            "cell_origin" => {
                if let Some(v) = val {
                    let xyz = value_as_vec3_f32(&v, key, prop.span)?;
                    field.cell_origin[0] = xyz[0];
                    field.cell_origin[1] = xyz[1];
                    field.cell_origin[2] = xyz[2];
                }
            }
            "ambient_temp_k" => {
                if let Some(v) = val {
                    let temp = value_as_si_f32(&v, key, prop.span)?;
                    if temp <= 0.0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!(
                                "wind_field '{}' ambient_temp_k must be > 0.0 K (got {temp})",
                                decl.name
                            ),
                        ));
                    }
                    field.cell_origin[3] = temp;
                }
            }
            "cell_dimensions" => {
                if let Some(v) = val {
                    let dims = value_as_vec3_f32(&v, key, prop.span)?;
                    if dims[0] <= 0.0 || dims[1] <= 0.0 || dims[2] <= 0.0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!(
                                "wind_field '{}' cell_dimensions must all be > 0.0 m",
                                decl.name
                            ),
                        ));
                    }
                    field.cell_dimensions[0] = dims[0];
                    field.cell_dimensions[1] = dims[1];
                    field.cell_dimensions[2] = dims[2];
                }
            }
            "relative_humidity" => {
                if let Some(v) = val {
                    let rh = value_as_si_f32(&v, key, prop.span)?;
                    if !(0.0..=1.0).contains(&rh) {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!(
                                "wind_field '{}' relative_humidity must be in [0.0, 1.0] (got {rh})",
                                decl.name
                            ),
                        ));
                    }
                    field.cell_dimensions[3] = rh;
                }
            }
            "grid_resolution" => {
                if let Some(v) = val {
                    let res = value_as_vec3_u32(&v, key, prop.span)?;
                    if res[0] == 0 || res[1] == 0 || res[2] == 0 {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            prop.span,
                            format!(
                                "wind_field '{}' grid_resolution axes must each be >= 1",
                                decl.name
                            ),
                        ));
                    }
                    field.grid_resolution[0] = res[0];
                    field.grid_resolution[1] = res[1];
                    field.grid_resolution[2] = res[2];
                }
            }
            "sim_tick_low32" | "sim_tick" => {
                if let Some(v) = val {
                    field.grid_resolution[3] = value_as_u32(&v, key, prop.span)?;
                }
            }
            other => {
                return Err(Diagnostic::new(
                    DiagCode::E100,
                    prop.span,
                    format!(
                        "unknown wind_field property '{other}' on wind_field '{}'",
                        decl.name
                    ),
                ));
            }
        }
    }

    Ok(field)
}

/// Lower every Puppeteer declaration in a checked [`Program`] into frozen ABI structs.
pub fn lower_program(program: &Program) -> Result<PuppeteerBundle, Diagnostic> {
    let mut consts: HashMap<String, Value> = HashMap::new();
    let mut bundle = PuppeteerBundle::default();

    for item in &program.items {
        if let Item::Const(c) = item {
            if let Some(v) = eval_static_expr(&c.value, &consts) {
                consts.insert(c.name.clone(), v);
            }
        }
    }

    // Lower cohorts first so directions can resolve named cohort references.
    for item in &program.items {
        if let Item::Cohort(c) = item {
            let (cid, desc) = lower_cohort_decl(c, &consts, true)?;
            let assigned = cid.unwrap_or(bundle.cohorts.len() as u32);
            bundle.cohort_ids.insert(c.name.clone(), assigned);
            bundle.cohorts.push((c.name.clone(), desc));
        }
    }

    for item in &program.items {
        match item {
            Item::WindField(w) => {
                let wf = lower_wind_field_decl(w, &consts, true)?;
                bundle.wind_fields.push((w.name.clone(), wf));
            }
            Item::Direction(d) => {
                let env = lower_direction_decl(d, &consts, &bundle.cohort_ids, true)?;
                bundle.directions.push((d.name.clone(), env));
            }
            _ => {}
        }
    }

    Ok(bundle)
}
