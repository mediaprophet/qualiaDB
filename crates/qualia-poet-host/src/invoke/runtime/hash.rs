//! 60-bit FNV IRI hash — same as lexicon.

use qualia_core_db::lexicon::generate_60bit_token;
use vibe::{DiagCode, Diagnostic, Span, Value};

/// VibeScript seam: IRI from hash.
pub fn iri(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let s = match args {
        Value::String(s) | Value::Iri(s) => s.as_str(),
        Value::Prefixed(pair) => {
            return Ok(Value::U64(generate_60bit_token(
                format!("{}:{}", pair.0, pair.1).as_bytes(),
            )))
        }
        _ => {
            return Err(Diagnostic::new(
                DiagCode::E100,
                span,
                "hash.iri needs a string or IRI",
            ))
        }
    };
    Ok(Value::U64(generate_60bit_token(s.as_bytes())))
}
