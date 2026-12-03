//! Game theory (Nash, Cournot, Bertrand, Stackelberg, repeated games), behavioral economics,
//! mechanism design (VCG, IR, budget balance, strategy-proofness), and dynamic programming invoke seams.

use crate::poet_host::invoke::args;
use vibe::{Diagnostic, Span, Value};

// ── Behavioral ───────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.prospect_value` — validates args and wraps `computational_economics::behavioral::prospect_value`.
pub fn econ_prospect_value(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x =
        args::rec_f64(args, "x").ok_or_else(|| args::bad(span, "Econ.prospect_value needs x"))?;
    let alpha = args::rec_f64(args, "alpha").unwrap_or(0.88);
    let beta = args::rec_f64(args, "beta").unwrap_or(0.88);
    let lambda = args::rec_f64(args, "lambda").unwrap_or(2.25);
    match crate::specialized_libs::computational_economics::behavioral::prospect_value(
        x, alpha, beta, lambda,
    ) {
        Ok(v) => Ok(args::record([("value", Value::F64(v))])),
        Err(e) => Err(args::bad(span, format!("prospect_value: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.probability_weight` — validates args and wraps `computational_economics::behavioral::probability_weight`.
pub fn econ_probability_weight(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let p = args::rec_f64(args, "p")
        .ok_or_else(|| args::bad(span, "Econ.probability_weight needs p"))?;
    let gamma = args::rec_f64(args, "gamma").unwrap_or(0.65);
    match crate::specialized_libs::computational_economics::behavioral::probability_weight(p, gamma)
    {
        Ok(w) => Ok(args::record([("weight", Value::F64(w))])),
        Err(e) => Err(args::bad(span, format!("probability_weight: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.hyperbolic_discount` — validates args and wraps `computational_economics::behavioral::hyperbolic_discount`.
pub fn econ_hyperbolic_discount(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let t = args::rec_u64(args, "t")
        .ok_or_else(|| args::bad(span, "Econ.hyperbolic_discount needs t"))? as u32;
    let beta = args::rec_f64(args, "beta").unwrap_or(0.7);
    let delta = args::rec_f64(args, "delta").unwrap_or(0.99);
    match crate::specialized_libs::computational_economics::behavioral::hyperbolic_discount(
        t, beta, delta,
    ) {
        Ok(d) => Ok(args::record([("discount", Value::F64(d))])),
        Err(e) => Err(args::bad(span, format!("hyperbolic_discount: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.endowment_effect` — validates args and wraps `computational_economics::behavioral::endowment_effect_wta`.
pub fn econ_endowment_effect(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let wtp = args::rec_f64(args, "wtp")
        .ok_or_else(|| args::bad(span, "Econ.endowment_effect needs wtp"))?;
    let lambda = args::rec_f64(args, "lambda").unwrap_or(2.25);
    match crate::specialized_libs::computational_economics::behavioral::endowment_effect_wta(
        wtp, lambda,
    ) {
        Ok(wta) => Ok(args::record([("wta", Value::F64(wta))])),
        Err(e) => Err(args::bad(span, format!("endowment_effect: {e:?}"))),
    }
}

// ── Game theory ──────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.mixed_nash_2x2` — validates args and wraps `computational_economics::game_theory::mixed_nash_2x2`.
pub fn econ_mixed_nash_2x2(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64_list(args, "payoff_matrix_a")
        .ok_or_else(|| args::bad(span, "Econ.mixed_nash_2x2 needs payoff_matrix_a (4 values)"))?;
    let b = args::rec_f64_list(args, "payoff_matrix_b")
        .ok_or_else(|| args::bad(span, "Econ.mixed_nash_2x2 needs payoff_matrix_b (4 values)"))?;
    if a.len() < 4 || b.len() < 4 {
        return Err(args::bad(
            span,
            "Econ.mixed_nash_2x2: matrices need 4 values each",
        ));
    }
    match crate::specialized_libs::computational_economics::game_theory::mixed_nash_2x2(&a, &b) {
        Ok((p_row, p_col, exp_row, exp_col)) => Ok(args::record([
            ("row_player_p", Value::F64(p_row)),
            ("col_player_q", Value::F64(p_col)),
            ("expected_row_payoff", Value::F64(exp_row)),
            ("expected_col_payoff", Value::F64(exp_col)),
        ])),
        Err(e) => Err(args::bad(span, format!("mixed_nash_2x2: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.cournot_duopoly` — validates args and wraps `computational_economics::game_theory::cournot_duopoly`.
pub fn econ_cournot_duopoly(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64(args, "demand_intercept")
        .ok_or_else(|| args::bad(span, "Econ.cournot_duopoly needs demand_intercept"))?;
    let b = args::rec_f64(args, "demand_slope")
        .ok_or_else(|| args::bad(span, "Econ.cournot_duopoly needs demand_slope"))?;
    let c1 = args::rec_f64(args, "cost_1")
        .ok_or_else(|| args::bad(span, "Econ.cournot_duopoly needs cost_1"))?;
    let c2 = args::rec_f64(args, "cost_2")
        .ok_or_else(|| args::bad(span, "Econ.cournot_duopoly needs cost_2"))?;
    match crate::specialized_libs::computational_economics::game_theory::cournot_duopoly(
        a, b, c1, c2,
    ) {
        Ok((q1, q2, price)) => Ok(args::record([
            ("quantity_1", Value::F64(q1)),
            ("quantity_2", Value::F64(q2)),
            ("market_price", Value::F64(price)),
        ])),
        Err(e) => Err(args::bad(span, format!("cournot_duopoly: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.bertrand_duopoly` — validates args and wraps `computational_economics::game_theory::bertrand_duopoly`.
pub fn econ_bertrand_duopoly(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let c1 = args::rec_f64(args, "cost_1")
        .ok_or_else(|| args::bad(span, "Econ.bertrand_duopoly needs cost_1"))?;
    let c2 = args::rec_f64(args, "cost_2")
        .ok_or_else(|| args::bad(span, "Econ.bertrand_duopoly needs cost_2"))?;
    match crate::specialized_libs::computational_economics::game_theory::bertrand_duopoly(c1, c2) {
        Ok((p1, p2)) => Ok(args::record([
            ("price_1", Value::F64(p1)),
            ("price_2", Value::F64(p2)),
        ])),
        Err(e) => Err(args::bad(span, format!("bertrand_duopoly: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.stackelberg_duopoly` — validates args and wraps `computational_economics::game_theory::stackelberg_duopoly`.
pub fn econ_stackelberg_duopoly(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64(args, "demand_intercept")
        .ok_or_else(|| args::bad(span, "Econ.stackelberg_duopoly needs demand_intercept"))?;
    let b = args::rec_f64(args, "demand_slope")
        .ok_or_else(|| args::bad(span, "Econ.stackelberg_duopoly needs demand_slope"))?;
    let c1 = args::rec_f64(args, "cost_leader")
        .ok_or_else(|| args::bad(span, "Econ.stackelberg_duopoly needs cost_leader"))?;
    let c2 = args::rec_f64(args, "cost_follower")
        .ok_or_else(|| args::bad(span, "Econ.stackelberg_duopoly needs cost_follower"))?;
    match crate::specialized_libs::computational_economics::game_theory::stackelberg_duopoly(
        a, b, c1, c2,
    ) {
        Ok((q1, q2, price)) => Ok(args::record([
            ("leader_quantity", Value::F64(q1)),
            ("follower_quantity", Value::F64(q2)),
            ("market_price", Value::F64(price)),
        ])),
        Err(e) => Err(args::bad(span, format!("stackelberg_duopoly: {e:?}"))),
    }
}

// ── Mechanism design ─────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.check_ir` — validates args and wraps `computational_economics::mechanism::check_individual_rationality`.
pub fn econ_check_ir(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let valuations = args::rec_f64_list(args, "valuations")
        .ok_or_else(|| args::bad(span, "Econ.check_ir needs valuations"))?;
    let payments = args::rec_f64_list(args, "payments")
        .ok_or_else(|| args::bad(span, "Econ.check_ir needs payments"))?;
    match crate::specialized_libs::computational_economics::mechanism::check_individual_rationality(
        &valuations,
        &payments,
    ) {
        Ok(ir) => Ok(args::record([("individual_rationality", Value::Bool(ir))])),
        Err(e) => Err(args::bad(span, format!("check_ir: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.check_budget_balance` — validates args and wraps `computational_economics::mechanism::check_budget_balance`.
pub fn econ_check_budget_balance(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let payments = args::rec_f64_list(args, "payments")
        .ok_or_else(|| args::bad(span, "Econ.check_budget_balance needs payments"))?;
    match crate::specialized_libs::computational_economics::mechanism::check_budget_balance(
        &payments,
    ) {
        Ok((balanced, surplus)) => Ok(args::record([
            ("balanced", Value::Bool(balanced)),
            ("surplus", Value::F64(surplus)),
        ])),
        Err(e) => Err(args::bad(span, format!("check_budget_balance: {e:?}"))),
    }
}

// ── Dynamic programming ──────────────────────────────────────────────────────

/// VibeScript seam for `Econ.bellman_update` — validates args and wraps `computational_economics::dynamic_programming::bellman_update`.
pub fn econ_bellman_update(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let rewards = args::rec_f64_list(args, "rewards")
        .ok_or_else(|| args::bad(span, "Econ.bellman_update needs rewards"))?;
    let transitions = args::rec_f64_list(args, "transitions")
        .ok_or_else(|| args::bad(span, "Econ.bellman_update needs transitions"))?;
    let discount = args::rec_f64(args, "discount")
        .ok_or_else(|| args::bad(span, "Econ.bellman_update needs discount"))?;
    let values = args::rec_f64_list(args, "values")
        .ok_or_else(|| args::bad(span, "Econ.bellman_update needs values"))?;
    let n_states = args::rec_u64(args, "n_states")
        .ok_or_else(|| args::bad(span, "Econ.bellman_update needs n_states"))?
        as usize;
    let n_actions = args::rec_u64(args, "n_actions")
        .ok_or_else(|| args::bad(span, "Econ.bellman_update needs n_actions"))?
        as usize;
    let state = args::rec_u64(args, "state")
        .ok_or_else(|| args::bad(span, "Econ.bellman_update needs state"))?
        as usize;
    match crate::specialized_libs::computational_economics::dynamic_programming::bellman_update(
        &rewards,
        &transitions,
        discount,
        &values,
        n_states,
        n_actions,
        state,
    ) {
        Ok(v) => Ok(args::record([("updated_value", Value::F64(v))])),
        Err(e) => Err(args::bad(span, format!("bellman_update: {e:?}"))),
    }
}

// ── Behavioral: present-biased, reference-dependent ───────────────────────────

/// VibeScript seam for `Econ.present_biased_utility` — validates args and wraps `computational_economics::behavioral::present_biased_utility`.
pub fn econ_present_biased_utility(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let utilities = args::rec_f64_list(args, "utilities")
        .ok_or_else(|| args::bad(span, "Econ.present_biased_utility needs utilities"))?;
    let beta = args::rec_f64(args, "beta").unwrap_or(0.7);
    let delta = args::rec_f64(args, "delta").unwrap_or(0.99);
    match crate::specialized_libs::computational_economics::behavioral::present_biased_utility(
        &utilities, beta, delta,
    ) {
        Ok(u) => Ok(args::record([("utility", Value::F64(u))])),
        Err(e) => Err(args::bad(span, format!("present_biased_utility: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.reference_dependent_utility` — validates args and wraps `computational_economics::behavioral::reference_dependent_utility`.
pub fn econ_reference_dependent_utility(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let x = args::rec_f64(args, "x")
        .ok_or_else(|| args::bad(span, "Econ.reference_dependent_utility needs x"))?;
    let r = args::rec_f64(args, "reference")
        .ok_or_else(|| args::bad(span, "Econ.reference_dependent_utility needs reference"))?;
    let alpha = args::rec_f64(args, "alpha").unwrap_or(0.88);
    let beta = args::rec_f64(args, "beta").unwrap_or(0.88);
    let lambda = args::rec_f64(args, "lambda").unwrap_or(2.25);
    match crate::specialized_libs::computational_economics::behavioral::reference_dependent_utility(
        x, r, alpha, beta, lambda,
    ) {
        Ok(u) => Ok(args::record([("utility", Value::F64(u))])),
        Err(e) => Err(args::bad(
            span,
            format!("reference_dependent_utility: {e:?}"),
        )),
    }
}

// ── Game theory: pure Nash, dominated strategies, repeated games ──────────────

/// VibeScript seam for `Econ.pure_nash_equilibria` — validates args and wraps `computational_economics::game_theory::pure_nash_equilibria_into`.
pub fn econ_pure_nash_equilibria(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let row = args::rec_f64_list(args, "payoff_row")
        .ok_or_else(|| args::bad(span, "Econ.pure_nash_equilibria needs payoff_row"))?;
    let col = args::rec_f64_list(args, "payoff_col")
        .ok_or_else(|| args::bad(span, "Econ.pure_nash_equilibria needs payoff_col"))?;
    let n_row = args::rec_u64(args, "n_row")
        .ok_or_else(|| args::bad(span, "Econ.pure_nash_equilibria needs n_row"))?
        as usize;
    let n_col = args::rec_u64(args, "n_col")
        .ok_or_else(|| args::bad(span, "Econ.pure_nash_equilibria needs n_col"))?
        as usize;
    let mut out: Vec<(usize, usize)> = vec![(0, 0); n_row * n_col];
    match crate::specialized_libs::computational_economics::game_theory::pure_nash_equilibria_into(
        &row, &col, n_row, n_col, &mut out,
    ) {
        Ok(count) => {
            let eqs: Vec<Value> = out[..count]
                .iter()
                .map(|(r, c)| {
                    args::record([
                        ("row", Value::U64(*r as u64)),
                        ("col", Value::U64(*c as u64)),
                    ])
                })
                .collect();
            Ok(args::record([
                ("equilibria", Value::List(eqs)),
                ("count", Value::U64(count as u64)),
            ]))
        }
        Err(e) => Err(args::bad(span, format!("pure_nash_equilibria: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.repeated_game_payoff` — validates args and wraps `computational_economics::game_theory::repeated_game_payoff`.
pub fn econ_repeated_game_payoff(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let stage_payoffs = args::rec_f64_list(args, "stage_payoffs")
        .ok_or_else(|| args::bad(span, "Econ.repeated_game_payoff needs stage_payoffs"))?;
    let discount = args::rec_f64(args, "discount")
        .ok_or_else(|| args::bad(span, "Econ.repeated_game_payoff needs discount"))?;
    let n_rounds = args::rec_u64(args, "n_rounds").unwrap_or(stage_payoffs.len() as u64) as usize;
    match crate::specialized_libs::computational_economics::game_theory::repeated_game_payoff(
        &stage_payoffs,
        discount,
        n_rounds,
    ) {
        Ok(payoff) => Ok(args::record([("total_payoff", Value::F64(payoff))])),
        Err(e) => Err(args::bad(span, format!("repeated_game_payoff: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.bertrand_with_demand` — validates args and wraps `computational_economics::game_theory::bertrand_duopoly_with_demand`.
pub fn econ_bertrand_with_demand(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let a = args::rec_f64(args, "demand_intercept")
        .ok_or_else(|| args::bad(span, "Econ.bertrand_with_demand needs demand_intercept"))?;
    let b = args::rec_f64(args, "demand_slope")
        .ok_or_else(|| args::bad(span, "Econ.bertrand_with_demand needs demand_slope"))?;
    let c1 = args::rec_f64(args, "cost_1")
        .ok_or_else(|| args::bad(span, "Econ.bertrand_with_demand needs cost_1"))?;
    let c2 = args::rec_f64(args, "cost_2")
        .ok_or_else(|| args::bad(span, "Econ.bertrand_with_demand needs cost_2"))?;
    match crate::specialized_libs::computational_economics::game_theory::bertrand_duopoly_with_demand(a, b, c1, c2) {
        Ok((price, quantity)) => Ok(args::record([
            ("price", Value::F64(price)),
            ("quantity", Value::F64(quantity)),
        ])),
        Err(e) => Err(args::bad(span, format!("bertrand_with_demand: {e:?}"))),
    }
}

// ── Mechanism: VCG, strategy-proofness, report ────────────────────────────────

/// VibeScript seam for `Econ.vcg_payment` — validates args and wraps `computational_economics::mechanism::vickrey_clarke_groves_payment_into`.
pub fn econ_vcg_payment(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let valuations = args::rec_f64_list(args, "valuations")
        .ok_or_else(|| args::bad(span, "Econ.vcg_payment needs valuations"))?;
    let n_agents = valuations.len();
    let mut out = vec![0.0; n_agents];
    match crate::specialized_libs::computational_economics::mechanism::vickrey_clarke_groves_payment_into(&valuations, &mut out) {
        Ok(total_revenue) => Ok(args::record([
            ("payments", Value::List(out.iter().map(|v| Value::F64(*v)).collect())),
            ("total_revenue", Value::F64(total_revenue)),
        ])),
        Err(e) => Err(args::bad(span, format!("vcg_payment: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.strategy_proofness` — validates args and wraps `computational_economics::mechanism::check_strategy_proofness_2x2`.
pub fn econ_strategy_proofness(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let valuations = args::rec_f64_list(args, "valuations")
        .ok_or_else(|| args::bad(span, "Econ.strategy_proofness needs valuations (2x2)"))?;
    let allocation = args::rec_bool_list(args, "allocation")
        .ok_or_else(|| args::bad(span, "Econ.strategy_proofness needs allocation (2x2 bools)"))?;
    let payments = args::rec_f64_list(args, "payments")
        .ok_or_else(|| args::bad(span, "Econ.strategy_proofness needs payments (2x2)"))?;
    match crate::specialized_libs::computational_economics::mechanism::check_strategy_proofness_2x2(
        &valuations,
        &allocation,
        &payments,
    ) {
        Ok(proof) => Ok(args::record([("strategy_proof", Value::Bool(proof))])),
        Err(e) => Err(args::bad(span, format!("strategy_proofness: {e:?}"))),
    }
}

// ── Dynamic programming: value iteration, policy iteration ────────────────────

/// VibeScript seam for `Econ.value_iteration` — validates args and wraps `computational_economics::dynamic_programming::value_iteration_into`.
pub fn econ_value_iteration(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let rewards = args::rec_f64_list(args, "rewards")
        .ok_or_else(|| args::bad(span, "Econ.value_iteration needs rewards"))?;
    let transitions = args::rec_f64_list(args, "transitions")
        .ok_or_else(|| args::bad(span, "Econ.value_iteration needs transitions"))?;
    let discount = args::rec_f64(args, "discount")
        .ok_or_else(|| args::bad(span, "Econ.value_iteration needs discount"))?;
    let n_states = args::rec_u64(args, "n_states")
        .ok_or_else(|| args::bad(span, "Econ.value_iteration needs n_states"))?
        as usize;
    let n_actions = args::rec_u64(args, "n_actions")
        .ok_or_else(|| args::bad(span, "Econ.value_iteration needs n_actions"))?
        as usize;
    let max_iter = args::rec_u64(args, "max_iter").unwrap_or(1000) as u32;
    let tolerance = args::rec_f64(args, "tolerance").unwrap_or(1e-6);
    let mut values = vec![0.0; n_states];
    let mut policy = vec![0u32; n_states];
    match crate::specialized_libs::computational_economics::dynamic_programming::value_iteration_into(&rewards, &transitions, discount, n_states, n_actions, max_iter, tolerance, &mut values, &mut policy) {
        Ok(_) => Ok(args::record([
            ("values", Value::List(values.iter().map(|v| Value::F64(*v)).collect())),
            ("policy", Value::List(policy.iter().map(|v| Value::U64(*v as u64)).collect())),
        ])),
        Err(e) => Err(args::bad(span, format!("value_iteration: {e:?}"))),
    }
}

