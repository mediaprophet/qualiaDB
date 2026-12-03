//! Welfare & inequality (Gini, Atkinson, Lorenz, poverty, NPV), labor & household production,
//! and environmental/resource economics (social cost of carbon, pollution, abatement) invoke seams.

use crate::poet_host::invoke::args;
use vibe::{Diagnostic, Span, Value};

// ── Welfare ──────────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.gini` — validates args and wraps `computational_economics::welfare::gini_coefficient`.
pub fn econ_gini(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let incomes = args::rec_f64_list(args, "incomes")
        .ok_or_else(|| args::bad(span, "Econ.gini needs incomes"))?;
    match crate::specialized_libs::computational_economics::welfare::gini_coefficient(&incomes) {
        Ok(g) => Ok(args::record([("gini", Value::F64(g))])),
        Err(e) => Err(args::bad(span, format!("gini: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.atkinson` — validates args and wraps `computational_economics::welfare::atkinson_inequality`.
pub fn econ_atkinson(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let incomes = args::rec_f64_list(args, "incomes")
        .ok_or_else(|| args::bad(span, "Econ.atkinson needs incomes"))?;
    let epsilon = args::rec_f64(args, "epsilon")
        .ok_or_else(|| args::bad(span, "Econ.atkinson needs epsilon"))?;
    match crate::specialized_libs::computational_economics::welfare::atkinson_inequality(
        &incomes, epsilon,
    ) {
        Ok(a) => Ok(args::record([("atkinson", Value::F64(a))])),
        Err(e) => Err(args::bad(span, format!("atkinson: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.headcount_poverty` — validates args and wraps `computational_economics::welfare::headcount_poverty`.
pub fn econ_headcount_poverty(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let incomes = args::rec_f64_list(args, "incomes")
        .ok_or_else(|| args::bad(span, "Econ.headcount_poverty needs incomes"))?;
    let line = args::rec_f64(args, "poverty_line")
        .ok_or_else(|| args::bad(span, "Econ.headcount_poverty needs poverty_line"))?;
    match crate::specialized_libs::computational_economics::welfare::headcount_poverty(
        &incomes, line,
    ) {
        Ok((count, rate)) => Ok(args::record([
            ("headcount", Value::U64(count as u64)),
            ("poverty_rate", Value::F64(rate)),
        ])),
        Err(e) => Err(args::bad(span, format!("headcount_poverty: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.poverty_gap` — validates args and wraps `computational_economics::welfare::poverty_gap_ratio`.
pub fn econ_poverty_gap(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let incomes = args::rec_f64_list(args, "incomes")
        .ok_or_else(|| args::bad(span, "Econ.poverty_gap needs incomes"))?;
    let line = args::rec_f64(args, "poverty_line")
        .ok_or_else(|| args::bad(span, "Econ.poverty_gap needs poverty_line"))?;
    match crate::specialized_libs::computational_economics::welfare::poverty_gap_ratio(
        &incomes, line,
    ) {
        Ok(r) => Ok(args::record([("poverty_gap_ratio", Value::F64(r))])),
        Err(e) => Err(args::bad(span, format!("poverty_gap: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.utilitarian_welfare` — validates args and wraps `computational_economics::welfare::utilitarian_welfare`.
pub fn econ_utilitarian_welfare(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let utilities = args::rec_f64_list(args, "utilities")
        .ok_or_else(|| args::bad(span, "Econ.utilitarian_welfare needs utilities"))?;
    match crate::specialized_libs::computational_economics::welfare::utilitarian_welfare(&utilities)
    {
        Ok(w) => Ok(args::record([("welfare", Value::F64(w))])),
        Err(e) => Err(args::bad(span, format!("utilitarian_welfare: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.rawlsian_welfare` — validates args and wraps `computational_economics::welfare::rawlsian_welfare`.
pub fn econ_rawlsian_welfare(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let utilities = args::rec_f64_list(args, "utilities")
        .ok_or_else(|| args::bad(span, "Econ.rawlsian_welfare needs utilities"))?;
    match crate::specialized_libs::computational_economics::welfare::rawlsian_welfare(&utilities) {
        Ok(w) => Ok(args::record([("welfare", Value::F64(w))])),
        Err(e) => Err(args::bad(span, format!("rawlsian_welfare: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.nash_welfare` — validates args and wraps `computational_economics::welfare::nash_welfare`.
pub fn econ_nash_welfare(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let utilities = args::rec_f64_list(args, "utilities")
        .ok_or_else(|| args::bad(span, "Econ.nash_welfare needs utilities"))?;
    match crate::specialized_libs::computational_economics::welfare::nash_welfare(&utilities) {
        Ok(w) => Ok(args::record([("welfare", Value::F64(w))])),
        Err(e) => Err(args::bad(span, format!("nash_welfare: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.npv` — validates args and wraps `computational_economics::welfare::net_present_value`.
pub fn econ_npv(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let benefits = args::rec_f64_list(args, "benefits")
        .ok_or_else(|| args::bad(span, "Econ.npv needs benefits"))?;
    let costs =
        args::rec_f64_list(args, "costs").ok_or_else(|| args::bad(span, "Econ.npv needs costs"))?;
    let rate = args::rec_f64(args, "discount_rate")
        .ok_or_else(|| args::bad(span, "Econ.npv needs discount_rate"))?;
    let n_periods = args::rec_u64(args, "n_periods")
        .ok_or_else(|| args::bad(span, "Econ.npv needs n_periods"))? as usize;
    match crate::specialized_libs::computational_economics::welfare::net_present_value(
        &benefits, &costs, rate, n_periods,
    ) {
        Ok(npv) => Ok(args::record([("npv", Value::F64(npv))])),
        Err(e) => Err(args::bad(span, format!("npv: {e:?}"))),
    }
}

// ── Labor / household ────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.labor_supply` — validates args and wraps `computational_economics::labor_household::labor_supply_cobb_douglas`.
pub fn econ_labor_supply(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let wage = args::rec_f64(args, "wage")
        .ok_or_else(|| args::bad(span, "Econ.labor_supply needs wage"))?;
    let time_endowment = args::rec_f64(args, "time_endowment").unwrap_or(24.0);
    let non_labor_income = args::rec_f64(args, "non_labor_income").unwrap_or(0.0);
    let alpha = args::rec_f64(args, "alpha").unwrap_or(0.5);
    match crate::specialized_libs::computational_economics::labor_household::labor_supply_cobb_douglas(wage, time_endowment, non_labor_income, alpha) {
        Ok((l, c)) => Ok(args::record([
            ("labor", Value::F64(l)),
            ("consumption", Value::F64(c)),
        ])),
        Err(e) => Err(args::bad(span, format!("labor_supply: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.efficiency_units` — validates args and wraps `computational_economics::labor_household::efficiency_units`.
pub fn econ_efficiency_units(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let raw = args::rec_f64(args, "raw_labor")
        .ok_or_else(|| args::bad(span, "Econ.efficiency_units needs raw_labor"))?;
    let hc = args::rec_f64(args, "human_capital")
        .ok_or_else(|| args::bad(span, "Econ.efficiency_units needs human_capital"))?;
    match crate::specialized_libs::computational_economics::labor_household::efficiency_units(
        raw, hc,
    ) {
        Ok(e) => Ok(args::record([("efficiency_units", Value::F64(e))])),
        Err(e) => Err(args::bad(span, format!("efficiency_units: {e:?}"))),
    }
}

// ── Environmental ────────────────────────────────────────────────────────────

/// VibeScript seam for `Econ.social_cost_of_carbon` — validates args and wraps `computational_economics::environmental_resource::social_cost_of_carbon`.
pub fn econ_social_cost_of_carbon(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let emissions = args::rec_f64(args, "emissions")
        .ok_or_else(|| args::bad(span, "Econ.social_cost_of_carbon needs emissions"))?;
    let damage_per_ton = args::rec_f64(args, "damage_per_ton")
        .ok_or_else(|| args::bad(span, "Econ.social_cost_of_carbon needs damage_per_ton"))?;
    match crate::specialized_libs::computational_economics::environmental_resource::social_cost_of_carbon(emissions, damage_per_ton) {
        Ok(scc) => Ok(args::record([("social_cost", Value::F64(scc))])),
        Err(e) => Err(args::bad(span, format!("social_cost_of_carbon: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.optimal_pollution` — validates args and wraps `computational_economics::environmental_resource::optimal_pollution`.
pub fn econ_optimal_pollution(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let baseline_emissions = args::rec_f64(args, "baseline_emissions")
        .ok_or_else(|| args::bad(span, "Econ.optimal_pollution needs baseline_emissions"))?;
    let abatement_coeff = args::rec_f64(args, "abatement_coeff")
        .ok_or_else(|| args::bad(span, "Econ.optimal_pollution needs abatement_coeff"))?;
    let damage_coeff = args::rec_f64(args, "damage_coeff")
        .ok_or_else(|| args::bad(span, "Econ.optimal_pollution needs damage_coeff"))?;
    match crate::specialized_libs::computational_economics::environmental_resource::optimal_pollution(baseline_emissions, abatement_coeff, damage_coeff) {
        Ok(e) => Ok(args::record([("optimal_emissions", Value::F64(e))])),
        Err(e) => Err(args::bad(span, format!("optimal_pollution: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.optimal_abatement` — validates args and wraps `computational_economics::environmental_resource::optimal_abatement`.
pub fn econ_optimal_abatement(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let baseline_emissions = args::rec_f64(args, "baseline_emissions")
        .ok_or_else(|| args::bad(span, "Econ.optimal_abatement needs baseline_emissions"))?;
    let abatement_coeff = args::rec_f64(args, "abatement_coeff")
        .ok_or_else(|| args::bad(span, "Econ.optimal_abatement needs abatement_coeff"))?;
    let damage_coeff = args::rec_f64(args, "damage_coeff")
        .ok_or_else(|| args::bad(span, "Econ.optimal_abatement needs damage_coeff"))?;
    match crate::specialized_libs::computational_economics::environmental_resource::optimal_abatement(baseline_emissions, abatement_coeff, damage_coeff) {
        Ok(a) => Ok(args::record([("optimal_abatement", Value::F64(a))])),
        Err(e) => Err(args::bad(span, format!("optimal_abatement: {e:?}"))),
    }
}

// ── Welfare: Lorenz, distributional NPV, survival floor ───────────────────────

/// VibeScript seam for `Econ.lorenz_curve` — validates args and wraps `computational_economics::welfare::lorenz_curve_into`.
pub fn econ_lorenz_curve(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let incomes = args::rec_f64_list(args, "incomes")
        .ok_or_else(|| args::bad(span, "Econ.lorenz_curve needs incomes"))?;
    let mut out = vec![0.0; incomes.len()];
    match crate::specialized_libs::computational_economics::welfare::lorenz_curve_into(
        &incomes, &mut out,
    ) {
        Ok(n) => Ok(args::record([
            (
                "lorenz_points",
                Value::List(out[..n].iter().map(|v| Value::F64(*v)).collect()),
            ),
            ("count", Value::U64(n as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("lorenz_curve: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.distributional_npv` — validates args and wraps `computational_economics::welfare::distributional_npv`.
pub fn econ_distributional_npv(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let benefits = args::rec_f64_list(args, "benefits")
        .ok_or_else(|| args::bad(span, "Econ.distributional_npv needs benefits"))?;
    let costs = args::rec_f64_list(args, "costs")
        .ok_or_else(|| args::bad(span, "Econ.distributional_npv needs costs"))?;
    let weights = args::rec_f64_list(args, "weights")
        .ok_or_else(|| args::bad(span, "Econ.distributional_npv needs weights"))?;
    let discount_rate = args::rec_f64(args, "discount_rate")
        .ok_or_else(|| args::bad(span, "Econ.distributional_npv needs discount_rate"))?;
    let n_periods = args::rec_u64(args, "n_periods")
        .ok_or_else(|| args::bad(span, "Econ.distributional_npv needs n_periods"))?
        as usize;
    match crate::specialized_libs::computational_economics::welfare::distributional_npv(
        &benefits,
        &costs,
        &weights,
        discount_rate,
        n_periods,
    ) {
        Ok(report) => Ok(args::record([
            ("weighted_npv", Value::F64(report.value)),
            ("unweighted_npv", Value::F64(report.auxiliary)),
            ("assumptions", Value::U64(report.assumptions as u64)),
        ])),
        Err(e) => Err(args::bad(span, format!("distributional_npv: {e:?}"))),
    }
}

// ── Labor: CES household production, human capital ────────────────────────────

/// VibeScript seam for `Econ.household_production_ces` — validates args and wraps `computational_economics::labor_household::household_production_ces`.
pub fn econ_household_production_ces(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let time = args::rec_f64(args, "time")
        .ok_or_else(|| args::bad(span, "Econ.household_production_ces needs time"))?;
    let goods = args::rec_f64(args, "goods")
        .ok_or_else(|| args::bad(span, "Econ.household_production_ces needs goods"))?;
    let alpha = args::rec_f64(args, "alpha")
        .ok_or_else(|| args::bad(span, "Econ.household_production_ces needs alpha"))?;
    let rho = args::rec_f64(args, "rho")
        .ok_or_else(|| args::bad(span, "Econ.household_production_ces needs rho"))?;
    match crate::specialized_libs::computational_economics::labor_household::household_production_ces(time, goods, alpha, rho) {
        Ok(output) => Ok(args::record([("output", Value::F64(output))])),
        Err(e) => Err(args::bad(span, format!("household_production_ces: {e:?}"))),
    }
}

// ── Environmental: pollution damage, marginal damage, abatement net benefit ───

/// VibeScript seam for `Econ.pollution_damage` — validates args and wraps `computational_economics::environmental_resource::pollution_damage`.
pub fn econ_pollution_damage(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let emissions = args::rec_f64(args, "emissions")
        .ok_or_else(|| args::bad(span, "Econ.pollution_damage needs emissions"))?;
    let damage_coeff = args::rec_f64(args, "damage_coeff")
        .ok_or_else(|| args::bad(span, "Econ.pollution_damage needs damage_coeff"))?;
    match crate::specialized_libs::computational_economics::environmental_resource::pollution_damage(
        emissions,
        damage_coeff,
    ) {
        Ok(d) => Ok(args::record([("damage", Value::F64(d))])),
        Err(e) => Err(args::bad(span, format!("pollution_damage: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.marginal_damage` — validates args and wraps `computational_economics::environmental_resource::marginal_damage`.
pub fn econ_marginal_damage(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let emissions = args::rec_f64(args, "emissions")
        .ok_or_else(|| args::bad(span, "Econ.marginal_damage needs emissions"))?;
    let damage_coeff = args::rec_f64(args, "damage_coeff")
        .ok_or_else(|| args::bad(span, "Econ.marginal_damage needs damage_coeff"))?;
    match crate::specialized_libs::computational_economics::environmental_resource::marginal_damage(
        emissions,
        damage_coeff,
    ) {
        Ok(md) => Ok(args::record([("marginal_damage", Value::F64(md))])),
        Err(e) => Err(args::bad(span, format!("marginal_damage: {e:?}"))),
    }
}

/// VibeScript seam for `Econ.abatement_net_benefit` — validates args and wraps `computational_economics::environmental_resource::abatement_net_benefit`.
pub fn econ_abatement_net_benefit(args: &Value, span: Span) -> Result<Value, Diagnostic> {
    let baseline = args::rec_f64(args, "baseline_emissions")
        .ok_or_else(|| args::bad(span, "Econ.abatement_net_benefit needs baseline_emissions"))?;
    let actual = args::rec_f64(args, "actual_emissions")
        .ok_or_else(|| args::bad(span, "Econ.abatement_net_benefit needs actual_emissions"))?;
    let abatement_coeff = args::rec_f64(args, "abatement_coeff")
        .ok_or_else(|| args::bad(span, "Econ.abatement_net_benefit needs abatement_coeff"))?;
    let damage_coeff = args::rec_f64(args, "damage_coeff")
        .ok_or_else(|| args::bad(span, "Econ.abatement_net_benefit needs damage_coeff"))?;
    match crate::specialized_libs::computational_economics::environmental_resource::abatement_net_benefit(baseline, actual, abatement_coeff, damage_coeff) {
        Ok(nb) => Ok(args::record([("net_benefit", Value::F64(nb))])),
        Err(e) => Err(args::bad(span, format!("abatement_net_benefit: {e:?}"))),
    }
}

