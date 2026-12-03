//! CAS AST constructors and parser host binds (`parse`, `c`, `var`, `add`, `sub`,
//! `mul`, `div`, `pow`, `neg`, `sqrt`, `exp`, `ln`, `sin`, `cos`, `tan`).

use super::super::args;
use crate::specialized_libs::symbolic_algebra as sa;
use vibe::{Diagnostic, Span, Value};

fn parse_expr(s: &str, span: Span) -> Result<sa::Expr, Diagnostic> {
    sa::parse(s).map_err(|e| args::bad(span, format!("parse error: {e}")))
}

fn unary(
    args_v: &Value,
    span: Span,
    id: &str,
    op: fn(sa::Expr) -> sa::Expr,
) -> Result<Value, Diagnostic> {
    let expr = args::rec_str(args_v, "expr")
        .ok_or_else(|| args::bad(span, format!("{id} needs expr: string")))?;
    let e = parse_expr(expr, span)?;
    Ok(args::record([("expr", Value::String(op(e).to_string()))]))
}

fn binary(
    args_v: &Value,
    span: Span,
    id: &str,
    op: fn(sa::Expr, sa::Expr) -> sa::Expr,
) -> Result<Value, Diagnostic> {
    let a = args::rec_str(args_v, "a")
        .ok_or_else(|| args::bad(span, format!("{id} needs a: string")))?;
    let b = args::rec_str(args_v, "b")
        .ok_or_else(|| args::bad(span, format!("{id} needs b: string")))?;
    let ea = parse_expr(a, span)?;
    let eb = parse_expr(b, span)?;
    Ok(args::record([(
        "expr",
        Value::String(op(ea, eb).to_string()),
    )]))
}

/// `SymbolicAlgebra.parse` — parse an expression string into canonical form.
/// Args: `{ expr }`. Out: `{ expr }`.
pub fn parse(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr = args::rec_str(args_v, "expr")
        .ok_or_else(|| args::bad(span, "SymbolicAlgebra.parse needs expr: string"))?;
    let e = parse_expr(expr, span)?;
    Ok(args::record([("expr", Value::String(e.to_string()))]))
}

/// `SymbolicAlgebra.c` — constant leaf. Args: `{ value }`. Out: `{ expr }`.
pub fn c(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let value = args::rec_f64(args_v, "value")
        .ok_or_else(|| args::bad(span, "SymbolicAlgebra.c needs value: f64"))?;
    Ok(args::record([(
        "expr",
        Value::String(sa::c(value).to_string()),
    )]))
}

/// `SymbolicAlgebra.var` — named variable leaf. Args: `{ name }`. Out: `{ expr }`.
pub fn var(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let name = args::rec_str(args_v, "name")
        .ok_or_else(|| args::bad(span, "SymbolicAlgebra.var needs name: string"))?;
    if name.is_empty() {
        return Err(args::bad(
            span,
            "SymbolicAlgebra.var: name must be non-empty",
        ));
    }
    Ok(args::record([(
        "expr",
        Value::String(sa::var(name).to_string()),
    )]))
}

/// `SymbolicAlgebra.add` — `a + b` node. Args: `{ a, b }` (expr strings). Out: `{ expr }`.
pub fn add(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    binary(args_v, span, "SymbolicAlgebra.add", sa::add)
}

/// `SymbolicAlgebra.sub` — `a − b` node. Args: `{ a, b }` (expr strings). Out: `{ expr }`.
pub fn sub(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    binary(args_v, span, "SymbolicAlgebra.sub", sa::sub)
}

/// `SymbolicAlgebra.mul` — `a * b` node. Args: `{ a, b }` (expr strings). Out: `{ expr }`.
pub fn mul(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    binary(args_v, span, "SymbolicAlgebra.mul", sa::mul)
}

/// `SymbolicAlgebra.div` — `a / b` node. Args: `{ a, b }` (expr strings). Out: `{ expr }`.
pub fn div(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    binary(args_v, span, "SymbolicAlgebra.div", sa::div)
}

/// `SymbolicAlgebra.pow` — `base ^ exp` with integer exponent.
/// Args: `{ expr, exp }`. Out: `{ expr }`.
pub fn pow(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    let expr = args::rec_str(args_v, "expr")
        .ok_or_else(|| args::bad(span, "SymbolicAlgebra.pow needs expr: string"))?;
    let exp = args::rec_i64(args_v, "exp")
        .ok_or_else(|| args::bad(span, "SymbolicAlgebra.pow needs exp: integer"))?;
    if exp < i32::MIN as i64 || exp > i32::MAX as i64 {
        return Err(args::bad(span, "SymbolicAlgebra.pow: exp out of i32 range"));
    }
    let e = parse_expr(expr, span)?;
    Ok(args::record([(
        "expr",
        Value::String(sa::pow(e, exp as i32).to_string()),
    )]))
}

/// `SymbolicAlgebra.neg` — unary minus.
/// Args: `{ expr }`. Out: `{ expr }`.
pub fn neg(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    unary(args_v, span, "SymbolicAlgebra.neg", sa::neg)
}

/// `SymbolicAlgebra.sqrt` — square root node.
/// Args: `{ expr }`. Out: `{ expr }`.
pub fn sqrt(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    unary(args_v, span, "SymbolicAlgebra.sqrt", sa::sqrt)
}

/// `SymbolicAlgebra.exp` — exponential node.
/// Args: `{ expr }`. Out: `{ expr }`.
pub fn exp(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    unary(args_v, span, "SymbolicAlgebra.exp", sa::exp)
}

/// `SymbolicAlgebra.ln` — natural log node.
/// Args: `{ expr }`. Out: `{ expr }`.
pub fn ln(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    unary(args_v, span, "SymbolicAlgebra.ln", sa::ln)
}

/// `SymbolicAlgebra.sin` — sine node.
/// Args: `{ expr }`. Out: `{ expr }`.
pub fn sin(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    unary(args_v, span, "SymbolicAlgebra.sin", sa::sin)
}

/// `SymbolicAlgebra.cos` — cosine node.
/// Args: `{ expr }`. Out: `{ expr }`.
pub fn cos(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    unary(args_v, span, "SymbolicAlgebra.cos", sa::cos)
}

/// `SymbolicAlgebra.tan` — tangent node.
/// Args: `{ expr }`. Out: `{ expr }`.
pub fn tan(args_v: &Value, span: Span) -> Result<Value, Diagnostic> {
    unary(args_v, span, "SymbolicAlgebra.tan", sa::tan)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn span() -> Span {
        Span { start: 0, end: 0 }
    }

    fn expr_arg(s: &str) -> Value {
        let mut m = BTreeMap::new();
        m.insert("expr".into(), Value::String(s.into()));
        Value::Record(m)
    }

    fn pair(a: &str, b: &str) -> Value {
        let mut m = BTreeMap::new();
        m.insert("a".into(), Value::String(a.into()));
        m.insert("b".into(), Value::String(b.into()));
        Value::Record(m)
    }

    #[test]
    fn parse_sum() {
        let mut m = BTreeMap::new();
        m.insert("expr".into(), Value::String("1 + 2".into()));
        let out = parse(&Value::Record(m), span()).unwrap();
        let s = args::rec_str(&out, "expr").unwrap();
        assert!(s.contains('1') && s.contains('2'), "got {s}");
    }

    #[test]
    fn parse_rejects_empty() {
        let mut m = BTreeMap::new();
        m.insert("expr".into(), Value::String("".into()));
        assert!(parse(&Value::Record(m), span()).is_err());
    }

    #[test]
    fn c_const_leaf() {
        let mut m = BTreeMap::new();
        m.insert("value".into(), Value::F64(3.0));
        let out = c(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_str(&out, "expr"), Some("3"));
    }

    #[test]
    fn var_leaf() {
        let mut m = BTreeMap::new();
        m.insert("name".into(), Value::String("x".into()));
        let out = var(&Value::Record(m), span()).unwrap();
        assert_eq!(args::rec_str(&out, "expr"), Some("x"));
    }

    #[test]
    fn add_sub_mul_div_nodes() {
        assert_eq!(
            args::rec_str(&add(&pair("x", "1"), span()).unwrap(), "expr"),
            Some("(x + 1)")
        );
        assert_eq!(
            args::rec_str(&sub(&pair("x", "1"), span()).unwrap(), "expr"),
            Some("(x - 1)")
        );
        assert_eq!(
            args::rec_str(&mul(&pair("x", "2"), span()).unwrap(), "expr"),
            Some("(x * 2)")
        );
        assert_eq!(
            args::rec_str(&div(&pair("x", "2"), span()).unwrap(), "expr"),
            Some("(x / 2)")
        );
    }

    #[test]
    fn pow_neg_sqrt_exp_ln_trig_nodes() {
        let mut m = BTreeMap::new();
        m.insert("expr".into(), Value::String("x".into()));
        m.insert("exp".into(), Value::I64(2));
        assert_eq!(
            args::rec_str(&pow(&Value::Record(m), span()).unwrap(), "expr"),
            Some("(x^2)")
        );
        assert_eq!(
            args::rec_str(&neg(&expr_arg("3"), span()).unwrap(), "expr"),
            Some("(-3)")
        );
        assert_eq!(
            args::rec_str(&sqrt(&expr_arg("x"), span()).unwrap(), "expr"),
            Some("sqrt(x)")
        );
        assert_eq!(
            args::rec_str(&exp(&expr_arg("x"), span()).unwrap(), "expr"),
            Some("exp(x)")
        );
        assert_eq!(
            args::rec_str(&ln(&expr_arg("x"), span()).unwrap(), "expr"),
            Some("ln(x)")
        );
        assert_eq!(
            args::rec_str(&sin(&expr_arg("x"), span()).unwrap(), "expr"),
            Some("sin(x)")
        );
        assert_eq!(
            args::rec_str(&cos(&expr_arg("x"), span()).unwrap(), "expr"),
            Some("cos(x)")
        );
        assert_eq!(
            args::rec_str(&tan(&expr_arg("x"), span()).unwrap(), "expr"),
            Some("tan(x)")
        );
    }
}
