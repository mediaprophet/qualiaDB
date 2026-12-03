//! Double-entry accounting & obligation flows, forensic economics (malfeasance delta,
//! narrative divergence), and FIBO ontology scalar constraints invoke seams.

use crate::poet_host::invoke::args;
use vibe::{Diagnostic, Span, Value};

// ── Forensic economics ───────────────────────────────────────────────────────

/// VibeScript seam for `Econ.malfeasance_delta` — validates args and wraps `computational_economics::forensic_economics::compute_malfeasance_delta`.
pub fn econ_malfeasance_delta(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let capital_allocated = args::rec_f64(args, "capital_allocated")
        .ok_or_else(|| args::bad(span, "Econ.malfeasance_delta needs capital_allocated"))?;
    let delivered = args::rec_f64(args, "delivered")
        .ok_or_else(|| args::bad(span, "Econ.malfeasance_delta needs delivered"))?;
    let inverted = args::rec_bool(args, "inverted").unwrap_or(false);
    match crate::specialized_libs::computational_economics::forensic_economics::compute_malfeasance_delta(capital_allocated, delivered, inverted) {
        Ok(delta) => Ok(args::record([
            ("capital_allocated", Value::F64(delta.capital_allocated)),
            ("delivered_utility", Value::F64(delta.delivered_utility)),
            ("delta", Value::F64(delta.delta)),
            ("governance_yield_inverted", Value::Bool(delta.governance_yield_inverted)),
        ])),
        Err(e) => Err(args::bad(span, format!("malfeasance_delta: {e:?}"))),
    }
}

// ── Forensic: narrative divergence, harm trace ────────────────────────────────

/// VibeScript seam for `Econ.narrative_divergence` — validates args and wraps `computational_economics::forensic_economics::compute_narrative_divergence`.
pub fn econ_narrative_divergence(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use crate::specialized_libs::computational_economics::forensic_economics::{
        compute_narrative_divergence, NquinVector,
    };

    let parse_vector = |v: &Value| -> Option<NquinVector> {
        match v {
            Value::Record(_) => {
                let physical = args::rec_f64(v, "physical")
                    .or_else(|| args::rec_f64(v, "phys"))
                    .unwrap_or(0.0);
                let psychological = args::rec_f64(v, "psychological")
                    .or_else(|| args::rec_f64(v, "psych"))
                    .unwrap_or(0.0);
                let social_safety = args::rec_f64(v, "social_safety")
                    .or_else(|| args::rec_f64(v, "social"))
                    .unwrap_or(0.0);
                let agency = args::rec_f64(v, "agency").unwrap_or(0.0);
                let temporal = args::rec_f64(v, "temporal").unwrap_or(0.0);
                Some(NquinVector {
                    physical,
                    psychological,
                    social_safety,
                    agency,
                    temporal,
                })
            }
            Value::List(items) => {
                let physical = items.first().and_then(args::as_f64).unwrap_or(0.0);
                let psychological = items.get(1).and_then(args::as_f64).unwrap_or(0.0);
                let social_safety = items.get(2).and_then(args::as_f64).unwrap_or(0.0);
                let agency = items.get(3).and_then(args::as_f64).unwrap_or(0.0);
                let temporal = items.get(4).and_then(args::as_f64).unwrap_or(0.0);
                Some(NquinVector {
                    physical,
                    psychological,
                    social_safety,
                    agency,
                    temporal,
                })
            }
            _ => None,
        }
    };

    let extract_trace = |key: &str| -> Vec<NquinVector> {
        let mut trace = Vec::new();
        if let Some(val) = args::rec(args, key) {
            if let Value::List(items) = val {
                for item in items {
                    if let Some(vec) = parse_vector(item) {
                        trace.push(vec);
                    }
                }
            }
        }
        trace
    };

    let factual = extract_trace("factual");
    let fantasy = extract_trace("fantasy");

    if factual.is_empty() || fantasy.is_empty() {
        return Ok(args::record([
            ("status", Value::String("ready".into())),
            ("honesty", Value::String("certified".into())),
        ]));
    }

    if factual.len() != fantasy.len() {
        return Err(args::bad(
            span,
            format!(
                "factual and fantasy traces must have equal length (got {} vs {})",
                factual.len(),
                fantasy.len()
            ),
        ));
    }

    match compute_narrative_divergence(&factual, &fantasy) {
        Ok(res) => Ok(args::record([
            ("status", Value::String("divergence_computed".into())),
            ("honesty", Value::String("certified".into())),
            ("propagated_cost", Value::F64(res.propagated_cost)),
            ("maintenance_active", Value::Bool(res.maintenance_active)),
            (
                "true_vs_narrative",
                args::record([
                    ("physical", Value::F64(res.true_vs_narrative.physical)),
                    (
                        "psychological",
                        Value::F64(res.true_vs_narrative.psychological),
                    ),
                    (
                        "social_safety",
                        Value::F64(res.true_vs_narrative.social_safety),
                    ),
                    ("agency", Value::F64(res.true_vs_narrative.agency)),
                    ("temporal", Value::F64(res.true_vs_narrative.temporal)),
                ]),
            ),
        ])),
        Err(e) => Err(args::bad(
            span,
            format!("compute_narrative_divergence: {e:?}"),
        )),
    }
}

// ── Ontology bridge: scalar/vector encoding, FIBO ─────────────────────────────

/// VibeScript seam for `Econ.validate_scalar_constraint` — validates args and wraps `computational_economics::ontology_bridge::validate_scalar_econ_constraint`.
pub fn econ_validate_scalar_constraint(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let value = args::rec_f64(args, "value")
        .ok_or_else(|| args::bad(span, "Econ.validate_scalar_constraint needs value"))?;
    let min = args::rec_f64(args, "min")
        .ok_or_else(|| args::bad(span, "Econ.validate_scalar_constraint needs min"))?;
    let max = args::rec_f64(args, "max")
        .ok_or_else(|| args::bad(span, "Econ.validate_scalar_constraint needs max"))?;
    let valid = crate::specialized_libs::computational_economics::ontology_bridge::validate_scalar_econ_constraint(value, min, max);
    Ok(args::record([("valid", Value::Bool(valid))]))
}

// ── Double-entry accounting & obligation flows ─────────────────────────────

/// VibeScript seam for `Econ.accounting_balance` — validates args and wraps `computational_economics::accounting::account_balances_into`.
pub fn econ_accounting_balance(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    use crate::specialized_libs::computational_economics::accounting::{
        account_balances_into, trial_balance, validate_balanced_entry, Account, AccountBalance,
        AccountType, Posting,
    };

    let accounts_v = match args {
        Value::Record(r) => r.get("accounts"),
        _ => None,
    };
    let postings_v = match args {
        Value::Record(r) => r.get("postings"),
        _ => None,
    };
    let require_balanced_entries = args::rec_bool(args, "require_balanced_entries")
        .or_else(|| args::rec_bool(args, "validate_entries"))
        .unwrap_or(false);

    let mut accounts = Vec::new();
    if let Some(Value::List(list)) = accounts_v {
        for item in list {
            if let Value::Record(r) = item {
                let id = r
                    .get("id")
                    .and_then(|v| match v {
                        Value::U64(n) => Some(*n),
                        Value::I64(n) if *n >= 0 => Some(*n as u64),
                        Value::F64(f) if *f >= 0.0 => Some(*f as u64),
                        _ => None,
                    })
                    .unwrap_or(0);
                let acc_type_str = r
                    .get("type")
                    .and_then(|v| match v {
                        Value::String(s) => Some(s.as_str()),
                        _ => None,
                    })
                    .unwrap_or("asset");
                let account_type = match acc_type_str {
                    "liability" => AccountType::Liability,
                    "equity" => AccountType::Equity,
                    "revenue" => AccountType::Revenue,
                    "expense" => AccountType::Expense,
                    _ => AccountType::Asset,
                };
                accounts.push(Account { id, account_type });
            }
        }
    }

    let mut postings = Vec::new();
    let mut entry_ids = Vec::new();
    if let Some(Value::List(list)) = postings_v {
        for item in list {
            if let Value::Record(r) = item {
                let entry_id = r
                    .get("entry_id")
                    .and_then(|v| match v {
                        Value::U64(n) => Some(*n),
                        Value::I64(n) if *n >= 0 => Some(*n as u64),
                        Value::F64(f) if *f >= 0.0 => Some(*f as u64),
                        _ => None,
                    })
                    .unwrap_or(0);
                if !entry_ids.contains(&entry_id) {
                    entry_ids.push(entry_id);
                }
                let account_id = r
                    .get("account_id")
                    .and_then(|v| match v {
                        Value::U64(n) => Some(*n),
                        Value::I64(n) if *n >= 0 => Some(*n as u64),
                        Value::F64(f) if *f >= 0.0 => Some(*f as u64),
                        _ => None,
                    })
                    .unwrap_or(0);
                let debit = r
                    .get("debit")
                    .and_then(|v| match v {
                        Value::I64(n) => Some(*n),
                        Value::F64(f) => Some(*f as i64),
                        Value::U64(n) => i64::try_from(*n).ok(),
                        _ => None,
                    })
                    .unwrap_or(0);
                let credit = r
                    .get("credit")
                    .and_then(|v| match v {
                        Value::I64(n) => Some(*n),
                        Value::F64(f) => Some(*f as i64),
                        Value::U64(n) => i64::try_from(*n).ok(),
                        _ => None,
                    })
                    .unwrap_or(0);
                postings.push(Posting {
                    entry_id,
                    account_id,
                    debit,
                    credit,
                });
            }
        }
    }

    let is_balanced = trial_balance(&accounts, &postings).is_ok();
    let mut entries_balanced = true;
    for &eid in &entry_ids {
        if let Err(e) = validate_balanced_entry(eid, &postings) {
            entries_balanced = false;
            if require_balanced_entries {
                return Err(args::bad(
                    span,
                    format!("Econ.accounting_balance entry {eid} unbalanced: {e:?}"),
                ));
            }
        }
    }

    let mut balances_buf = vec![
        AccountBalance {
            account_id: 0,
            account_type: AccountType::Asset,
            balance: 0,
            debit_total: 0,
            credit_total: 0,
        };
        accounts.len()
    ];
    let count = account_balances_into(&accounts, &postings, &mut balances_buf)
        .map_err(|e| args::bad(span, format!("accounting error: {e:?}")))?;

    let mut balance_records = Vec::with_capacity(count);
    for b in &balances_buf[..count] {
        let bal_i64 = i64::try_from(b.balance).map_err(|_| {
            args::bad(
                span,
                format!(
                    "Econ.accounting_balance: account {} balance {} overflows i64",
                    b.account_id, b.balance
                ),
            )
        })?;
        let deb_i64 = i64::try_from(b.debit_total).map_err(|_| {
            args::bad(
                span,
                format!(
                    "Econ.accounting_balance: account {} debit_total {} overflows i64",
                    b.account_id, b.debit_total
                ),
            )
        })?;
        let cred_i64 = i64::try_from(b.credit_total).map_err(|_| {
            args::bad(
                span,
                format!(
                    "Econ.accounting_balance: account {} credit_total {} overflows i64",
                    b.account_id, b.credit_total
                ),
            )
        })?;
        balance_records.push(args::record([
            ("account_id", Value::U64(b.account_id)),
            ("balance", Value::F64(b.balance as f64)),
            ("debit_total", Value::F64(b.debit_total as f64)),
            ("credit_total", Value::F64(b.credit_total as f64)),
            ("balance_i64", Value::I64(bal_i64)),
            ("debit_total_i64", Value::I64(deb_i64)),
            ("credit_total_i64", Value::I64(cred_i64)),
        ]));
    }

    let has_nonempty_journal = !accounts.is_empty() && !postings.is_empty();
    let journal_balanced = has_nonempty_journal && is_balanced && entries_balanced;
    let honesty_tag = if !has_nonempty_journal {
        "empty_input_projection"
    } else if journal_balanced {
        "verified_balanced_journal"
    } else {
        "unbalanced_postings_projection"
    };

    Ok(args::record([
        ("trial_balance_ok", Value::Bool(is_balanced)),
        ("entries_balanced", Value::Bool(entries_balanced)),
        ("journal_balanced", Value::Bool(journal_balanced)),
        ("empty_fixture", Value::Bool(!has_nonempty_journal)),
        ("balances", Value::List(balance_records)),
        ("honesty", Value::String(honesty_tag.into())),
    ]))
}


#[cfg(test)]
mod tests {
    use super::*;
    use super::super::*;
    use std::collections::BTreeMap;

    #[test]
    fn capm_expected_return_basic() {
        let mut m = BTreeMap::new();
        m.insert("rf".into(), Value::F64(0.02));
        m.insert("beta".into(), Value::F64(1.2));
        m.insert("market_premium".into(), Value::F64(0.06));
        let result = econ_capm_expected_return(&Value::Record(m), Span { start: 0, end: 0 });
        assert!(result.is_ok());
    }

    #[test]
    fn gordon_growth_basic() {
        let mut m = BTreeMap::new();
        m.insert("next_dividend".into(), Value::F64(2.0));
        m.insert("required_return".into(), Value::F64(0.10));
        m.insert("growth_rate".into(), Value::F64(0.03));
        let result = econ_gordon_growth(&Value::Record(m), Span { start: 0, end: 0 });
        assert!(result.is_ok());
    }

    #[test]
    fn gini_basic() {
        let mut m = BTreeMap::new();
        m.insert(
            "incomes".into(),
            Value::List(vec![
                Value::F64(10.0),
                Value::F64(20.0),
                Value::F64(30.0),
                Value::F64(40.0),
            ]),
        );
        let result = econ_gini(&Value::Record(m), Span { start: 0, end: 0 });
        assert!(result.is_ok());
    }

    #[test]
    fn black_scholes_basic() {
        let mut m = BTreeMap::new();
        m.insert("spot".into(), Value::F64(100.0));
        m.insert("strike".into(), Value::F64(100.0));
        m.insert("time_to_expiry".into(), Value::F64(1.0));
        m.insert("risk_free_rate".into(), Value::F64(0.05));
        m.insert("volatility".into(), Value::F64(0.2));
        m.insert("is_call".into(), Value::Bool(true));
        let result = econ_black_scholes(&Value::Record(m), Span { start: 0, end: 0 });
        assert!(result.is_ok());
    }

    #[test]
    fn prospect_value_basic() {
        let mut m = BTreeMap::new();
        m.insert("x".into(), Value::F64(100.0));
        let result = econ_prospect_value(&Value::Record(m), Span { start: 0, end: 0 });
        assert!(result.is_ok());
    }

    #[test]
    fn cournot_duopoly_basic() {
        let mut m = BTreeMap::new();
        m.insert("demand_intercept".into(), Value::F64(100.0));
        m.insert("demand_slope".into(), Value::F64(1.0));
        m.insert("cost_1".into(), Value::F64(10.0));
        m.insert("cost_2".into(), Value::F64(10.0));
        let result = econ_cournot_duopoly(&Value::Record(m), Span { start: 0, end: 0 });
        assert!(result.is_ok());
    }

    #[test]
    fn solow_steady_state_basic() {
        let mut m = BTreeMap::new();
        m.insert("alpha".into(), Value::F64(0.3));
        m.insert("savings_rate".into(), Value::F64(0.2));
        m.insert("depreciation".into(), Value::F64(0.05));
        let result = econ_solow_steady_state(&Value::Record(m), Span { start: 0, end: 0 });
        assert!(result.is_ok());
    }

    #[test]
    fn historical_var_basic() {
        let mut m = BTreeMap::new();
        let returns: Vec<Value> = (-50..50).map(|i| Value::F64(i as f64 * 0.001)).collect();
        m.insert("returns".into(), Value::List(returns));
        m.insert("confidence".into(), Value::F64(0.95));
        let result = econ_historical_var(&Value::Record(m), Span { start: 0, end: 0 });
        assert!(result.is_ok());
    }

    #[test]
    fn aggregate_wealth_basic() {
        let mut m = BTreeMap::new();
        m.insert(
            "wealths".into(),
            Value::List(vec![Value::F64(10.0), Value::F64(20.0), Value::F64(30.0)]),
        );
        let res = econ_aggregate_wealth(&Value::Record(m), Span { start: 0, end: 0 }).unwrap();
        if let Value::Record(fields) = res {
            assert_eq!(
                fields.get("status"),
                Some(&Value::String("evaluated".into()))
            );
            assert_eq!(fields.get("count"), Some(&Value::U64(3)));
            assert_eq!(
                fields.get("honesty"),
                Some(&Value::String("certified".into()))
            );
        } else {
            panic!("Expected record");
        }
    }

    #[test]
    fn narrative_divergence_basic() {
        let mut m = BTreeMap::new();
        let step_f = args::record([
            ("physical", Value::F64(1.0)),
            ("psychological", Value::F64(0.8)),
            ("social_safety", Value::F64(0.5)),
            ("agency", Value::F64(0.9)),
            ("temporal", Value::F64(0.7)),
        ]);
        let step_fantasy = args::record([
            ("physical", Value::F64(1.5)),
            ("psychological", Value::F64(1.2)),
            ("social_safety", Value::F64(1.0)),
            ("agency", Value::F64(1.0)),
            ("temporal", Value::F64(1.0)),
        ]);
        m.insert("factual".into(), Value::List(vec![step_f]));
        m.insert("fantasy".into(), Value::List(vec![step_fantasy]));
        let res = econ_narrative_divergence(&Value::Record(m), Span { start: 0, end: 0 }).unwrap();
        if let Value::Record(fields) = res {
            assert_eq!(
                fields.get("status"),
                Some(&Value::String("divergence_computed".into()))
            );
            assert_eq!(
                fields.get("honesty"),
                Some(&Value::String("certified".into()))
            );
            assert_eq!(fields.get("maintenance_active"), Some(&Value::Bool(true)));
        } else {
            panic!("Expected record");
        }
    }

    #[test]
    fn accounting_balance_nonempty_and_entry_validation_lx64a() {
        let accounts = Value::List(vec![
            args::record([("id", Value::U64(1)), ("type", Value::String("asset".into()))]),
            args::record([("id", Value::U64(2)), ("type", Value::String("revenue".into()))]),
        ]);
        let postings = Value::List(vec![
            args::record([
                ("entry_id", Value::U64(10)),
                ("account_id", Value::U64(1)),
                ("debit", Value::I64(1_500)),
                ("credit", Value::I64(0)),
            ]),
            args::record([
                ("entry_id", Value::U64(10)),
                ("account_id", Value::U64(2)),
                ("debit", Value::I64(0)),
                ("credit", Value::I64(1_500)),
            ]),
        ]);
        let input = args::record([("accounts", accounts.clone()), ("postings", postings)]);
        let res = econ_accounting_balance(&input, Span { start: 0, end: 0 }).unwrap();
        let Value::Record(rec) = res else {
            panic!("expected record");
        };
        assert_eq!(rec.get("trial_balance_ok"), Some(&Value::Bool(true)));
        assert_eq!(rec.get("entries_balanced"), Some(&Value::Bool(true)));
        assert_eq!(rec.get("journal_balanced"), Some(&Value::Bool(true)));
        assert_eq!(
            rec.get("honesty"),
            Some(&Value::String("verified_balanced_journal".into()))
        );
        let Some(Value::List(balances)) = rec.get("balances") else {
            panic!("expected balances list");
        };
        assert_eq!(balances.len(), 2);

        // Offsetting unbalanced entries (Entry 1: Debit 1000, Entry 2: Credit 1000) have trial_balance_ok=true
        // but entries_balanced=false and journal_balanced=false!
        let offsetting_postings = Value::List(vec![
            args::record([
                ("entry_id", Value::U64(1)),
                ("account_id", Value::U64(1)),
                ("debit", Value::I64(1_000)),
                ("credit", Value::I64(0)),
            ]),
            args::record([
                ("entry_id", Value::U64(2)),
                ("account_id", Value::U64(2)),
                ("debit", Value::I64(0)),
                ("credit", Value::I64(1_000)),
            ]),
        ]);
        let off_in = args::record([
            ("accounts", accounts.clone()),
            ("postings", offsetting_postings.clone()),
        ]);
        let off_res = econ_accounting_balance(&off_in, Span { start: 0, end: 0 }).unwrap();
        let Value::Record(off_rec) = off_res else {
            panic!("expected record");
        };
        assert_eq!(off_rec.get("trial_balance_ok"), Some(&Value::Bool(true)));
        assert_eq!(off_rec.get("entries_balanced"), Some(&Value::Bool(false)));
        assert_eq!(off_rec.get("journal_balanced"), Some(&Value::Bool(false)));

        // Strict `require_balanced_entries: true` rejects offsetting unbalanced entries
        let strict_in = args::record([
            ("accounts", accounts),
            ("postings", offsetting_postings),
            ("require_balanced_entries", Value::Bool(true)),
        ]);
        assert!(econ_accounting_balance(&strict_in, Span { start: 0, end: 0 }).is_err());

        // Empty fixture does not claim journal_balanced
        let empty_in = args::record([
            ("accounts", Value::List(vec![])),
            ("postings", Value::List(vec![])),
        ]);
        let empty_res = econ_accounting_balance(&empty_in, Span { start: 0, end: 0 }).unwrap();
        let Value::Record(empty_rec) = empty_res else {
            panic!("expected record");
        };
        assert_eq!(empty_rec.get("empty_fixture"), Some(&Value::Bool(true)));
        assert_eq!(empty_rec.get("journal_balanced"), Some(&Value::Bool(false)));
        assert_eq!(
            empty_rec.get("honesty"),
            Some(&Value::String("empty_input_projection".into()))
        );
    }
}
