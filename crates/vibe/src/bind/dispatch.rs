//! Path dispatch for native Vibe bindings and catalog ids.

use super::Host;
use crate::bind::{call_math, call_quin, call_rdf};
use crate::error::{DiagCode, Diagnostic};
use crate::span::Span;
use crate::value::Value;

/// Dispatches a host call.
pub fn dispatch<H: Host>(
    host: &mut H,
    path: &str,
    args: &[Value],
    named: &[(String, Value)],
    span: Span,
) -> Result<Value, Diagnostic> {
    if let Some(v) = call_math(path, args, span)? {
        return Ok(v);
    }
    if let Some(v) = call_rdf(path, args, span)? {
        return Ok(v);
    }
    if let Some(v) = call_quin(host, path, named, span)? {
        return Ok(v);
    }
    let merged_storage: Vec<Value>;
    let effective_args: &[Value] = if named.is_empty() {
        args
    } else {
        let mut rec = std::collections::BTreeMap::new();
        for (k, v) in named {
            rec.insert(k.clone(), v.clone());
        }
        let mut combined = Vec::with_capacity(args.len() + 1);
        combined.extend_from_slice(args);
        combined.push(Value::Record(rec));
        merged_storage = combined;
        &merged_storage
    };
    if let Some(v) = crate::web_runtime::call_web_or_ui(path, effective_args, span)? {
        return Ok(v);
    }
    if let Some(v) = crate::stdlib_v2::call_stdlib_v2(path, effective_args, span)? {
        return Ok(v);
    }
    if let Some(v) = super::dispatch_ext::dispatch_extended(host, path, args, span)? {
        return Ok(v);
    }
    match path {
        "receipt_empty" => Ok(Value::Receipt),
        "str.eq" => {
            let a = args.first().and_then(|v| v.as_str()).ok_or_else(|| {
                Diagnostic::new(DiagCode::E100, span, "str.eq requires two string arguments")
            })?;
            let b = args.get(1).and_then(|v| v.as_str()).ok_or_else(|| {
                Diagnostic::new(DiagCode::E100, span, "str.eq requires two string arguments")
            })?;
            Ok(Value::Bool(a == b))
        }
        "graph.query" => {
            let take = named
                .iter()
                .find(|(k, _)| k == "take")
                .and_then(|(_, v)| v.as_i64())
                .unwrap_or(0) as u64;
            host.graph_query(args, take, span)
        }
        "graph.stage" => {
            let term = args
                .first()
                .ok_or_else(|| Diagnostic::new(DiagCode::E100, span, "graph.stage needs a term"))?;
            host.graph_stage(term, span)
        }
        "graph.commit" => host.graph_commit(span),
        "aura.validate" => {
            let n = args.first().unwrap_or(&Value::Null);
            let s = args.get(1).unwrap_or(&Value::Null);
            host.aura_validate(n, s, span)
        }
        "pulse.publish" => {
            let topic = match args.first() {
                Some(Value::String(t)) => t.clone(),
                _ => {
                    return Err(Diagnostic::new(
                        DiagCode::E100,
                        span,
                        "pulse.publish topic must be a string",
                    ))
                }
            };
            let payload = args.get(1).cloned().unwrap_or(Value::Null);
            host.pulse_publish(&topic, &payload, span)
        }
        "graph.snapshot" => host.graph_snapshot(span),
        "time.unix" => host.time_unix(span),
        "time.unix_nanos" => host.time_unix_nanos(span),
        "time.monotonic_nanos" => host.time_monotonic_nanos(span),
        "time.now" => host.time_now(span),
        "instant.to_unix_secs" => {
            let inst = match args.first() {
                Some(Value::Instant(i)) => i.clone(),
                _ => {
                    return Err(Diagnostic::new(
                        DiagCode::E100,
                        span,
                        "instant.to_unix_secs needs an Instant argument",
                    ))
                }
            };
            Ok(Value::I64(inst.secs))
        }
        "instant.to_unix_nanos" => {
            let inst = match args.first() {
                Some(Value::Instant(i)) => i.clone(),
                _ => {
                    return Err(Diagnostic::new(
                        DiagCode::E100,
                        span,
                        "instant.to_unix_nanos needs an Instant argument",
                    ))
                }
            };
            Ok(Value::U64(
                (inst.secs as u64) * 1_000_000_000 + inst.nanos as u64,
            ))
        }
        "host.version" => Ok(Value::String(host.host_version().into())),
        "time.proper_time" => {
            let worldline_id = args.first().and_then(|v| v.as_i64()).unwrap_or(0) as u64;
            host.time_proper_time(worldline_id, span)
        }
        "receipt.clock" => host.receipt_clock(span),
        "field.sample" => {
            let field_ref = args.first().and_then(|v| v.as_i64()).unwrap_or(0) as u64;
            let pose = args.get(1).unwrap_or(&Value::Null);
            host.field_sample(field_ref, pose, span)
        }
        "law.apply" => {
            let law_ref = args.first().and_then(|v| v.as_i64()).unwrap_or(0) as u64;
            let law_args: &[Value] = match args.get(1) {
                Some(Value::List(xs)) => xs.as_slice(),
                _ => &[],
            };
            host.law_apply(law_ref, law_args, span)
        }
        "capability.resolve" => {
            let id = match args.first() {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Iri(s)) => s.clone(),
                _ => {
                    return Err(Diagnostic::new(
                        DiagCode::E100,
                        span,
                        "capability.resolve needs a string id",
                    ))
                }
            };
            host.capability_resolve(&id, span)
        }
        "capability.invoke" => {
            let raw_id = match args.first() {
                Some(Value::String(s)) | Some(Value::Iri(s)) => s.clone(),
                _ => {
                    return Err(Diagnostic::new(
                        DiagCode::E100,
                        span,
                        "capability.invoke needs a string id",
                    ))
                }
            };
            let mut payload = args.get(1).cloned().unwrap_or(Value::Null);
            crate::catalog::apply_preset_alias(&raw_id, &mut payload);
            let id = crate::catalog::canonical_id(&raw_id)
                .map(str::to_string)
                .unwrap_or(raw_id);
            host.capability_invoke(&id, &payload, span)
        }
        "conservation.check" => {
            use crate::value::ConservationQuantity;
            let quantity = match args.first() {
                Some(Value::String(s)) => match s.as_str() {
                    "mass" => ConservationQuantity::Mass,
                    "mole" => ConservationQuantity::Mole,
                    "energy" => ConservationQuantity::Energy,
                    "charge" => ConservationQuantity::Charge,
                    "momentum" => ConservationQuantity::Momentum,
                    "angular_momentum" => ConservationQuantity::AngularMomentum,
                    _ => {
                        return Err(Diagnostic::new(
                            DiagCode::E100,
                            span,
                            format!("unknown conserved quantity '{s}'"),
                        ))
                    }
                },
                _ => {
                    return Err(Diagnostic::new(
                        DiagCode::E100,
                        span,
                        "conservation.check needs a quantity name string",
                    ))
                }
            };
            let before = args.get(1).unwrap_or(&Value::Null);
            let after = args.get(2).unwrap_or(&Value::Null);
            let tolerance = named
                .iter()
                .find(|(k, _)| k == "tolerance")
                .and_then(|(_, v)| v.as_f64())
                .unwrap_or(1e-9);
            host.conservation_check(&quantity, before, after, tolerance, span)
        }
        "causal.relation" => {
            let event_a = args.first().unwrap_or(&Value::Null);
            let event_b = args.get(1).unwrap_or(&Value::Null);
            host.causal_relation(event_a, event_b, span)
        }
        "dag.execute" => {
            let pipeline = args.first().unwrap_or(&Value::Null);
            let blackboard = args.get(1).unwrap_or(&Value::Null);
            host.dag_execute(pipeline, blackboard, span)
        }
        "dag.validate" => {
            let pipeline = args.first().unwrap_or(&Value::Null);
            host.dag_validate(pipeline, span)
        }
        "deontic.check" => {
            let capability = match args.first() {
                Some(Value::String(s)) => s.as_str(),
                _ => {
                    return Err(Diagnostic::new(
                        DiagCode::E100,
                        span,
                        "deontic.check needs a capability string",
                    ))
                }
            };
            let phase = match args.get(1) {
                Some(Value::String(s)) => s.as_str(),
                _ => {
                    return Err(Diagnostic::new(
                        DiagCode::E100,
                        span,
                        "deontic.check needs a phase string",
                    ))
                }
            };
            host.deontic_check(capability, phase, span)
        }
        "hid.poll" => host.hid_poll(span),
        "hid.wait" => {
            let timeout_ns = match args.first() {
                Some(Value::U64(n)) => *n,
                Some(Value::I64(n)) => (*n).max(0) as u64,
                _ => 0,
            };
            host.hid_wait(timeout_ns, span)
        }
        "cue.post" => {
            let cue_id = match args.first() {
                Some(Value::String(s)) | Some(Value::Iri(s)) => s.as_str(),
                _ => {
                    return Err(Diagnostic::new(
                        DiagCode::E100,
                        span,
                        "cue.post needs a cue id string",
                    ))
                }
            };
            let payload = args.get(1).unwrap_or(&Value::Null);
            host.cue_post(cue_id, payload, span)
        }
        _ => {
            if let Some(id) = crate::catalog::canonical_id(path) {
                let mut payload = crate::catalog::payload_from_args(args, named);
                crate::catalog::apply_preset_alias(path, &mut payload);
                return host.capability_invoke(id, &payload, span);
            }
            if crate::catalog::looks_like_catalog_path(path) {
                let msg = match crate::catalog::did_you_mean(path) {
                    Some(s) => format!("unknown capability `{path}`; did you mean `{s}`?"),
                    None => format!("unknown capability `{path}`"),
                };
                return Err(Diagnostic::new(DiagCode::E100, span, msg));
            }
            Err(Diagnostic::new(
                DiagCode::E100,
                span,
                format!("unknown binding {path}"),
            ))
        }
    }
}
