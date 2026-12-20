//! Constant-expression evaluation and SI scalar/vector conversion helpers
//! for Puppeteer AST lowering (`direction`, `cohort`, `wind_field`).

use crate::ast::{Expr, ExprKind, Literal, UnOp};
use crate::error::{DiagCode, Diagnostic};
use crate::span::Span;
use crate::value::Value;
use std::collections::HashMap;

/// Evaluate a pure constant expression into a [`Value`] if statically known.
pub fn eval_static_expr(expr: &Expr, consts: &HashMap<String, Value>) -> Option<Value> {
    match &expr.kind {
        ExprKind::Literal(lit) => match lit {
            Literal::Int(i) => Some(Value::I64(*i)),
            Literal::UInt(u) => Some(Value::U64(*u)),
            Literal::Float(bits) => Some(Value::F64(f64::from_bits(*bits))),
            Literal::Bool(b) => Some(Value::Bool(*b)),
            Literal::String(s) => Some(Value::String(s.clone())),
            Literal::Null => Some(Value::Null),
            Literal::Quantity { value, unit } => Some(Value::Quantity(crate::value::Quantity {
                value: f64::from_bits(*value),
                unit: unit.clone(),
            })),
            Literal::Color(_) => None,
        },
        ExprKind::Ident(name) => consts.get(name).cloned(),
        ExprKind::Unary { op, expr: inner } => {
            let v = eval_static_expr(inner, consts)?;
            match op {
                UnOp::Neg => match v {
                    Value::I64(i) => Some(Value::I64(i.wrapping_neg())),
                    Value::F64(f) => Some(Value::F64(-f)),
                    Value::Quantity(mut q) => {
                        q.value = -q.value;
                        Some(Value::Quantity(q))
                    }
                    _ => None,
                },
                UnOp::Plus => Some(v),
                UnOp::Not => match v {
                    Value::Bool(b) => Some(Value::Bool(!b)),
                    _ => None,
                },
            }
        }
        ExprKind::List(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(eval_static_expr(item, consts)?);
            }
            Some(Value::List(out))
        }
        _ => None,
    }
}

pub(crate) fn value_as_si_f32(v: &Value, prop: &str, span: Span) -> Result<f32, Diagnostic> {
    let raw = match v {
        Value::F64(f) => *f,
        Value::I64(i) => *i as f64,
        Value::U64(u) => *u as f64,
        Value::Quantity(q) => {
            let scale = match q.unit.as_str() {
                "mm" => 1e-3,
                "cm" => 1e-2,
                "km" => 1e3,
                "ms" => 1e-3,
                "kPa" => 1e3,
                "m" | "s" | "Pa" | "K" | "Hz" | "" => 1.0,
                _ => 1.0,
            };
            q.value * scale
        }
        _ => {
            return Err(Diagnostic::new(
                DiagCode::E100,
                span,
                format!("property '{prop}' expects a finite numeric value"),
            ));
        }
    };
    if !raw.is_finite() {
        return Err(Diagnostic::new(
            DiagCode::E100,
            span,
            format!("property '{prop}' must be finite (got {raw})"),
        ));
    }
    let out = raw as f32;
    if !out.is_finite() {
        return Err(Diagnostic::new(
            DiagCode::E100,
            span,
            format!("property '{prop}' overflows f32 physical bounds"),
        ));
    }
    Ok(out)
}

pub(crate) fn value_as_u32(v: &Value, prop: &str, span: Span) -> Result<u32, Diagnostic> {
    match v {
        Value::I64(i) if *i >= 0 && *i <= u32::MAX as i64 => Ok(*i as u32),
        Value::U64(u) if *u <= u32::MAX as u64 => Ok(*u as u32),
        _ => Err(Diagnostic::new(
            DiagCode::E100,
            span,
            format!("property '{prop}' expects a non-negative u32 integer"),
        )),
    }
}

pub(crate) fn value_as_bool(v: &Value, prop: &str, span: Span) -> Result<bool, Diagnostic> {
    match v {
        Value::Bool(b) => Ok(*b),
        _ => Err(Diagnostic::new(
            DiagCode::E100,
            span,
            format!("property '{prop}' expects a boolean value"),
        )),
    }
}

pub(crate) fn value_as_vec3_f32(v: &Value, prop: &str, span: Span) -> Result<[f32; 3], Diagnostic> {
    let Value::List(xs) = v else {
        return Err(Diagnostic::new(
            DiagCode::E100,
            span,
            format!("property '{prop}' expects a 3-element numeric list [x, y, z]"),
        ));
    };
    if xs.len() != 3 {
        return Err(Diagnostic::new(
            DiagCode::E100,
            span,
            format!("property '{prop}' expects exactly 3 elements, got {}", xs.len()),
        ));
    }
    Ok([
        value_as_si_f32(&xs[0], prop, span)?,
        value_as_si_f32(&xs[1], prop, span)?,
        value_as_si_f32(&xs[2], prop, span)?,
    ])
}

pub(crate) fn value_as_vec4_f32(v: &Value, prop: &str, span: Span) -> Result<[f32; 4], Diagnostic> {
    let Value::List(xs) = v else {
        return Err(Diagnostic::new(
            DiagCode::E100,
            span,
            format!("property '{prop}' expects a 4-element numeric list"),
        ));
    };
    if xs.len() != 4 {
        return Err(Diagnostic::new(
            DiagCode::E100,
            span,
            format!("property '{prop}' expects exactly 4 elements, got {}", xs.len()),
        ));
    }
    Ok([
        value_as_si_f32(&xs[0], prop, span)?,
        value_as_si_f32(&xs[1], prop, span)?,
        value_as_si_f32(&xs[2], prop, span)?,
        value_as_si_f32(&xs[3], prop, span)?,
    ])
}

pub(crate) fn value_as_vec3_u32(v: &Value, prop: &str, span: Span) -> Result<[u32; 3], Diagnostic> {
    let Value::List(xs) = v else {
        return Err(Diagnostic::new(
            DiagCode::E100,
            span,
            format!("property '{prop}' expects a 3-element u32 list [nx, ny, nz]"),
        ));
    };
    if xs.len() != 3 {
        return Err(Diagnostic::new(
            DiagCode::E100,
            span,
            format!("property '{prop}' expects exactly 3 elements, got {}", xs.len()),
        ));
    }
    Ok([
        value_as_u32(&xs[0], prop, span)?,
        value_as_u32(&xs[1], prop, span)?,
        value_as_u32(&xs[2], prop, span)?,
    ])
}
