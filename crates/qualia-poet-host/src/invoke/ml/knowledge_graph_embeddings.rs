//! Knowledge graph embedding scores (`transe_score`, `distmult_score`,
//! `complex_score`, `rotate_score`) and ranking metrics (`kg_mean_rank`,
//! `kg_mean_reciprocal_rank`, `kg_hits_at_k`).

use super::super::args;
use qualia_core_db::solvers::learning as ml;
use vibe::{Diagnostic, Span, Value};

/// `MachineLearning.transe_score` — TransE knowledge graph score.
/// Args: { h: [f64], r: [f64], t: [f64], p: u64 }
pub fn transe_score(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let h = args::rec_f64_list(args, "h")
        .ok_or_else(|| args::bad(span, "MachineLearning.transe_score needs h"))?;
    let r = args::rec_f64_list(args, "r")
        .ok_or_else(|| args::bad(span, "MachineLearning.transe_score needs r"))?;
    let t = args::rec_f64_list(args, "t")
        .ok_or_else(|| args::bad(span, "MachineLearning.transe_score needs t"))?;
    let p = args::rec_u64(args, "p").unwrap_or(2) as u8;
    Ok(Value::F64(ml::kg_embedding::score::transe_score(
        &h, &r, &t, p,
    )))
}

/// `MachineLearning.distmult_score` — DistMult knowledge graph score.
/// Args: { h: [f64], r: [f64], t: [f64] }
pub fn distmult_score(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let h = args::rec_f64_list(args, "h")
        .ok_or_else(|| args::bad(span, "MachineLearning.distmult_score needs h"))?;
    let r = args::rec_f64_list(args, "r")
        .ok_or_else(|| args::bad(span, "MachineLearning.distmult_score needs r"))?;
    let t = args::rec_f64_list(args, "t")
        .ok_or_else(|| args::bad(span, "MachineLearning.distmult_score needs t"))?;
    Ok(Value::F64(ml::kg_embedding::score::distmult_score(
        &h, &r, &t,
    )))
}

/// `MachineLearning.complex_score` — ComplEx score.
/// Args: { h: [f64], r: [f64], t: [f64], k: u64 }
pub fn complex_score(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let h =
        args::rec_f64_list(args, "h").ok_or_else(|| args::bad(span, "complex_score needs h"))?;
    let r =
        args::rec_f64_list(args, "r").ok_or_else(|| args::bad(span, "complex_score needs r"))?;
    let t =
        args::rec_f64_list(args, "t").ok_or_else(|| args::bad(span, "complex_score needs t"))?;
    let k =
        args::rec_u64(args, "k").ok_or_else(|| args::bad(span, "complex_score needs k"))? as usize;
    Ok(Value::F64(ml::kg_embedding::score::complex_score(
        &h, &r, &t, k,
    )))
}

/// `MachineLearning.rotate_score` — RotatE score.
/// Args: { h: [f64], r: [f64], t: [f64], k: u64 }
pub fn rotate_score(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let h = args::rec_f64_list(args, "h").ok_or_else(|| args::bad(span, "rotate_score needs h"))?;
    let r = args::rec_f64_list(args, "r").ok_or_else(|| args::bad(span, "rotate_score needs r"))?;
    let t = args::rec_f64_list(args, "t").ok_or_else(|| args::bad(span, "rotate_score needs t"))?;
    let k =
        args::rec_u64(args, "k").ok_or_else(|| args::bad(span, "rotate_score needs k"))? as usize;
    Ok(Value::F64(ml::kg_embedding::score::rotate_score(
        &h, &r, &t, k,
    )))
}

fn parse_embedding_table(v: &Value) -> Option<ml::kg_embedding::EmbeddingTable> {
    let model_str = args::rec_str(v, "model")?;
    let p = args::rec_u64(v, "p").unwrap_or(2) as u8;
    let model = match model_str {
        "TransE" => ml::kg_embedding::ScoreModel::TransE { p },
        "DistMult" => ml::kg_embedding::ScoreModel::DistMult,
        "ComplEx" => ml::kg_embedding::ScoreModel::ComplEx,
        "RotatE" => ml::kg_embedding::ScoreModel::RotatE,
        _ => return None,
    };
    let rank = args::rec_u64(v, "rank")? as usize;
    let n_entities = args::rec_u64(v, "n_entities")? as usize;
    let n_relations = args::rec_u64(v, "n_relations")? as usize;
    let entities = args::rec_f64_list(v, "entities")?;
    let relations = args::rec_f64_list(v, "relations")?;
    let (ent_dim, rel_dim) = ml::kg_embedding::ScoreModel::dims(model, rank);
    Some(ml::kg_embedding::EmbeddingTable {
        model,
        rank,
        ent_dim,
        rel_dim,
        n_entities,
        n_relations,
        entities,
        relations,
    })
}

fn parse_triples(v: &Value) -> Option<Vec<(usize, usize, usize)>> {
    let list = args::rec(v, "triples")?;
    let items = args::list(&list)?;
    let mut out = Vec::new();
    for item in items {
        let vals = args::f64s(item)?;
        if vals.len() >= 3 {
            out.push((vals[0] as usize, vals[1] as usize, vals[2] as usize));
        }
    }
    Some(out)
}

/// `MachineLearning.kg_mean_rank` — mean rank of test triples.
/// Args: { table: {...}, triples: [[u64; 3]], candidates: [u64] }
pub fn kg_mean_rank(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let table_val =
        args::rec(args, "table").ok_or_else(|| args::bad(span, "kg_mean_rank needs table"))?;
    let table = parse_embedding_table(table_val)
        .ok_or_else(|| args::bad(span, "kg_mean_rank: invalid embedding table"))?;
    let triples =
        parse_triples(args).ok_or_else(|| args::bad(span, "kg_mean_rank needs triples"))?;
    let candidates_u64 = args::rec_u64_list(args, "candidates").unwrap_or_default();
    let candidates: Vec<usize> = candidates_u64.iter().map(|&c| c as usize).collect();
    match ml::kg_embedding::predict::mean_rank(&table, &triples, &candidates) {
        Ok(mr) => Ok(Value::F64(mr)),
        Err(e) => Err(args::bad(span, format!("kg_mean_rank: {e:?}"))),
    }
}

/// `MachineLearning.kg_mean_reciprocal_rank` — MRR of test triples.
pub fn kg_mean_reciprocal_rank(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let table_val = args::rec(args, "table")
        .ok_or_else(|| args::bad(span, "kg_mean_reciprocal_rank needs table"))?;
    let table = parse_embedding_table(table_val)
        .ok_or_else(|| args::bad(span, "kg_mean_reciprocal_rank: invalid embedding table"))?;
    let triples = parse_triples(args)
        .ok_or_else(|| args::bad(span, "kg_mean_reciprocal_rank needs triples"))?;
    let candidates_u64 = args::rec_u64_list(args, "candidates").unwrap_or_default();
    let candidates: Vec<usize> = candidates_u64.iter().map(|&c| c as usize).collect();
    match ml::kg_embedding::predict::mean_reciprocal_rank(&table, &triples, &candidates) {
        Ok(mrr) => Ok(Value::F64(mrr)),
        Err(e) => Err(args::bad(span, format!("kg_mean_reciprocal_rank: {e:?}"))),
    }
}

/// `MachineLearning.kg_hits_at_k` — Hits@k of test triples.
/// Args: { table: {...}, triples: [[u64; 3]], candidates: [u64], k: u64 }
pub fn kg_hits_at_k(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let table_val =
        args::rec(args, "table").ok_or_else(|| args::bad(span, "kg_hits_at_k needs table"))?;
    let table = parse_embedding_table(table_val)
        .ok_or_else(|| args::bad(span, "kg_hits_at_k: invalid embedding table"))?;
    let triples =
        parse_triples(args).ok_or_else(|| args::bad(span, "kg_hits_at_k needs triples"))?;
    let candidates_u64 = args::rec_u64_list(args, "candidates").unwrap_or_default();
    let candidates: Vec<usize> = candidates_u64.iter().map(|&c| c as usize).collect();
    let k =
        args::rec_u64(args, "k").ok_or_else(|| args::bad(span, "kg_hits_at_k needs k"))? as usize;
    match ml::kg_embedding::predict::hits_at_k(&table, &triples, &candidates, k) {
        Ok(h) => Ok(Value::F64(h)),
        Err(e) => Err(args::bad(span, format!("kg_hits_at_k: {e:?}"))),
    }
}
