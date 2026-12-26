// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `Basecamp: RERSS` Cooperative Reserve clearing engine and multi-month stress simulator.
//! Zero-float checked integer arithmetic (`u64`/`u128`, `u32` bps) with bounded FRN maturity ring,
//! cooperative liquidity dividends, `tier_a_arrears_cents`, inventory caps, and N3Logic rule table.

use core::fmt;
use serde::{Deserialize, Serialize};

pub const BASIS_POINTS_FULL: u32 = 10_000;
pub const CR_SAFETY_BAND_BPS: u32 = 11_500;
pub const CR_CIRCUIT_BREAKER_BPS: u32 = 10_000;
pub const STRESS_TIER_B_CASH_SHARE_BPS: u32 = 2_500;
pub const MAX_FRN_RING_SLOTS: usize = 64;
pub const DEFAULT_FRN_MATURITY_MONTHS: u16 = 3;
pub const DEFAULT_FRN_DIVIDEND_BPS: u32 = 200;

/// Declarative clearing rule matching N3Logic coverage-ratio thresholds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaterfallRule {
    pub min_cr_bps: u32,
    pub status: ReserveStatus,
    pub tier_b_cash_share_bps: u32,
    pub convert_excess_tier_b_to_frn: bool,
}

/// Ordered descending by `min_cr_bps` (first matching threshold applies).
pub const WATERFALL_RULES: [WaterfallRule; 3] = [
    WaterfallRule { min_cr_bps: CR_SAFETY_BAND_BPS, status: ReserveStatus::Normal, tier_b_cash_share_bps: BASIS_POINTS_FULL, convert_excess_tier_b_to_frn: false },
    WaterfallRule { min_cr_bps: CR_CIRCUIT_BREAKER_BPS, status: ReserveStatus::Stress, tier_b_cash_share_bps: STRESS_TIER_B_CASH_SHARE_BPS, convert_excess_tier_b_to_frn: true },
    WaterfallRule { min_cr_bps: 0, status: ReserveStatus::CircuitBreaker, tier_b_cash_share_bps: 0, convert_excess_tier_b_to_frn: true },
];

#[inline]
pub fn select_waterfall_rule(coverage_ratio_bps: u32) -> &'static WaterfallRule {
    WATERFALL_RULES.iter().find(|r| coverage_ratio_bps >= r.min_cr_bps).unwrap_or(&WATERFALL_RULES[2])
}

/// QUDT-grounded physical utility classes eligible for 1:1 non-cash par clearing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhysicalUtilityClass { CurtailedSolarKwh, ThermalWater65C, TransitOrCampStay }

impl PhysicalUtilityClass {
    pub const fn qudt_unit_iri(&self) -> &'static str {
        match self {
            Self::CurtailedSolarKwh => "http://qudt.org/vocab/unit/KiloW-HR",
            Self::ThermalWater65C => "http://qudt.org/vocab/unit/MegaJ",
            Self::TransitOrCampStay => "http://qudt.org/vocab/unit/DAY",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalParClearingReceipt {
    pub utility_class: PhysicalUtilityClass,
    pub quantity_milliunits: u64,
    pub cleared_par_cents: u64,
    pub remaining_inventory_milliunits: u64,
    pub cash_reserve_draw_cents: u64,
}

/// Clear a physical utility redemption 1:1 at par enforcing inventory bounds and zero cash draw.
pub fn clear_physical_par_redemption(
    utility_class: PhysicalUtilityClass,
    quantity_milliunits: u64,
    par_value_cents: u64,
    available_inventory_milliunits: u64,
) -> Result<PhysicalParClearingReceipt, ReserveClearingError> {
    if quantity_milliunits == 0 { return Err(ReserveClearingError::ZeroPhysicalQuantity); }
    if quantity_milliunits > available_inventory_milliunits {
        return Err(ReserveClearingError::PhysicalInventoryExceeded { requested: quantity_milliunits, available: available_inventory_milliunits });
    }
    let remaining_inventory_milliunits = available_inventory_milliunits.checked_sub(quantity_milliunits).ok_or(ReserveClearingError::ArithmeticUnderflow)?;
    Ok(PhysicalParClearingReceipt { utility_class, quantity_milliunits, cleared_par_cents: par_value_cents, remaining_inventory_milliunits, cash_reserve_draw_cents: 0 })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReserveStatus { #[default] Normal, Stress, CircuitBreaker }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReserveClearingError {
    ArithmeticOverflow, ArithmeticUnderflow, HorizonLengthMismatch, FrnRingCapacityFull, ZeroPhysicalQuantity,
    PhysicalInventoryExceeded { requested: u64, available: u64 },
}

impl fmt::Display for ReserveClearingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ArithmeticOverflow => f.write_str("checked arithmetic overflow in reserve clearing"),
            Self::ArithmeticUnderflow => f.write_str("checked arithmetic underflow in reserve clearing"),
            Self::HorizonLengthMismatch => f.write_str("output slice length is shorter than input horizon"),
            Self::FrnRingCapacityFull => f.write_str("bounded FRN maturity ring capacity exceeded"),
            Self::ZeroPhysicalQuantity => f.write_str("physical utility redemption quantity must be non-zero"),
            Self::PhysicalInventoryExceeded { requested, available } => write!(f, "physical utility inventory exceeded: requested {requested}, available {available}"),
        }
    }
}

/// Forward Reserve Note issued when Tier-B claims cannot clear in cash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ForwardReserveNote {
    pub issue_month: u16, pub maturity_month: u16, pub principal_cents: u64, pub dividend_bps: u32,
}

impl ForwardReserveNote {
    pub fn accrued_dividend_cents(&self) -> Result<u64, ReserveClearingError> {
        let num = (self.principal_cents as u128)
            .checked_mul(self.dividend_bps as u128)
            .and_then(|v| v.checked_add((BASIS_POINTS_FULL / 2) as u128))
            .ok_or(ReserveClearingError::ArithmeticOverflow)?;
        u64::try_from(num / (BASIS_POINTS_FULL as u128)).map_err(|_| ReserveClearingError::ArithmeticOverflow)
    }
}

/// Bounded zero-heap FRN maturity ring coalescing identical `(issue, maturity, dividend_bps)` notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrnMaturityRing { notes: [Option<ForwardReserveNote>; MAX_FRN_RING_SLOTS] }

impl Default for FrnMaturityRing { fn default() -> Self { Self::new() } }

impl FrnMaturityRing {
    pub const fn new() -> Self { Self { notes: [None; MAX_FRN_RING_SLOTS] } }

    pub fn issue(&mut self, note: ForwardReserveNote) -> Result<(), ReserveClearingError> {
        if note.principal_cents == 0 { return Ok(()); }
        for slot in self.notes.iter_mut().flatten() {
            if slot.issue_month == note.issue_month && slot.maturity_month == note.maturity_month && slot.dividend_bps == note.dividend_bps {
                slot.principal_cents = slot.principal_cents.checked_add(note.principal_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
                return Ok(());
            }
        }
        for slot in self.notes.iter_mut() {
            if slot.is_none() { *slot = Some(note); return Ok(()); }
        }
        Err(ReserveClearingError::FrnRingCapacityFull)
    }

    pub fn drain_matured_at(&mut self, month: u16) -> Result<(u64, u64), ReserveClearingError> {
        let (mut principal, mut dividend) = (0u64, 0u64);
        for slot in self.notes.iter_mut() {
            if let Some(note) = *slot {
                if note.maturity_month <= month {
                    let div = note.accrued_dividend_cents()?;
                    principal = principal.checked_add(note.principal_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
                    dividend = dividend.checked_add(div).ok_or(ReserveClearingError::ArithmeticOverflow)?;
                    *slot = None;
                }
            }
        }
        Ok((principal, dividend))
    }

    pub fn outstanding_totals(&self) -> Result<(u64, u64), ReserveClearingError> {
        let (mut principal, mut dividend) = (0u64, 0u64);
        for note in self.notes.iter().flatten() {
            let div = note.accrued_dividend_cents()?;
            principal = principal.checked_add(note.principal_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
            dividend = dividend.checked_add(div).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        }
        Ok((principal, dividend))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrnPolicy { pub maturity_months: u16, pub dividend_bps: u32 }

impl Default for FrnPolicy {
    fn default() -> Self { Self { maturity_months: DEFAULT_FRN_MATURITY_MONTHS, dividend_bps: DEFAULT_FRN_DIVIDEND_BPS } }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReserveClearingState { pub frn_ring: FrnMaturityRing, pub tier_a_arrears_cents: u64 }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MonthReserveInput {
    pub month_index: u8,
    pub software_recoupment_inflow_cents: u64,
    pub esg_dvp_inflow_cents: u64,
    pub physical_par_cleared_cents: u64,
    pub tier_a_claim_cents: u64,
    pub tier_b_claim_cents: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MonthReserveOutcome {
    pub month_index: u8,
    pub opening_reserve_cents: u64,
    pub available_liquid_cents: u64,
    pub prior_tier_a_arrears_cents: u64,
    pub matured_frn_principal_cents: u64,
    pub matured_frn_dividend_cents: u64,
    pub total_claims_cents: u64,
    pub coverage_ratio_bps: u32,
    pub status: ReserveStatus,
    pub tier_a_paid_cents: u64,
    pub tier_a_unpaid_cents: u64,
    pub tier_b_cash_paid_cents: u64,
    pub frn_issued_cents: u64,
    pub physical_par_cleared_cents: u64,
    pub closing_reserve_cents: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HorizonReserveSummary {
    pub months_cleared: usize,
    pub final_closing_reserve_cents: u64,
    pub total_software_inflow_cents: u64,
    pub total_esg_inflow_cents: u64,
    pub total_physical_par_cents: u64,
    pub total_tier_a_paid_cents: u64,
    pub final_tier_a_arrears_cents: u64,
    pub total_tier_b_cash_paid_cents: u64,
    pub total_frn_issued_cents: u64,
    pub total_matured_frn_principal_cents: u64,
    pub total_matured_frn_dividend_cents: u64,
    pub outstanding_frn_principal_cents: u64,
    pub outstanding_frn_dividend_cents: u64,
    pub stress_months: u32,
    pub circuit_breaker_months: u32,
}

/// Execute one month of the priority reserve clearing waterfall including FRN maturities,
/// accrued cooperative liquidity dividends, and carried-forward Tier-A arrears.
pub fn clear_month_waterfall_with_state(
    opening_reserve_cents: u64,
    input: &MonthReserveInput,
    state: &mut ReserveClearingState,
    policy: FrnPolicy,
) -> Result<MonthReserveOutcome, ReserveClearingError> {
    let month_num = u16::from(input.month_index);
    let available_liquid_cents = opening_reserve_cents
        .checked_add(input.software_recoupment_inflow_cents)
        .and_then(|v| v.checked_add(input.esg_dvp_inflow_cents))
        .ok_or(ReserveClearingError::ArithmeticOverflow)?;
    let prior_tier_a_arrears_cents = state.tier_a_arrears_cents;
    let effective_tier_a = input.tier_a_claim_cents.checked_add(prior_tier_a_arrears_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
    let (matured_frn_principal_cents, matured_frn_dividend_cents) = state.frn_ring.drain_matured_at(month_num)?;
    let effective_tier_b = input.tier_b_claim_cents
        .checked_add(matured_frn_principal_cents)
        .and_then(|v| v.checked_add(matured_frn_dividend_cents))
        .ok_or(ReserveClearingError::ArithmeticOverflow)?;
    let total_claims_cents = effective_tier_a.checked_add(effective_tier_b).ok_or(ReserveClearingError::ArithmeticOverflow)?;

    let coverage_ratio_bps = if total_claims_cents == 0 {
        u32::MAX
    } else {
        let scaled = (available_liquid_cents as u128).checked_mul(BASIS_POINTS_FULL as u128).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        u32::try_from(scaled / (total_claims_cents as u128)).unwrap_or(u32::MAX)
    };
    let rule = select_waterfall_rule(coverage_ratio_bps);
    let tier_a_paid_cents = available_liquid_cents.min(effective_tier_a);
    let tier_a_unpaid_cents = effective_tier_a.checked_sub(tier_a_paid_cents).ok_or(ReserveClearingError::ArithmeticUnderflow)?;
    let remaining_after_a = available_liquid_cents.checked_sub(tier_a_paid_cents).ok_or(ReserveClearingError::ArithmeticUnderflow)?;
    let tier_b_target_u128 = (effective_tier_b as u128)
        .checked_mul(rule.tier_b_cash_share_bps as u128)
        .ok_or(ReserveClearingError::ArithmeticOverflow)? / (BASIS_POINTS_FULL as u128);
    let tier_b_target = u64::try_from(tier_b_target_u128).map_err(|_| ReserveClearingError::ArithmeticOverflow)?;
    let tier_b_cash_paid_cents = remaining_after_a.min(tier_b_target);
    let tier_b_excess = effective_tier_b.checked_sub(tier_b_cash_paid_cents).ok_or(ReserveClearingError::ArithmeticUnderflow)?;
    let frn_issued_cents = if rule.convert_excess_tier_b_to_frn || tier_b_excess > 0 { tier_b_excess } else { 0 };
    if frn_issued_cents > 0 {
        let maturity_month = month_num.checked_add(policy.maturity_months).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        state.frn_ring.issue(ForwardReserveNote { issue_month: month_num, maturity_month, principal_cents: frn_issued_cents, dividend_bps: policy.dividend_bps })?;
    }
    state.tier_a_arrears_cents = tier_a_unpaid_cents;

    let total_cash_out = tier_a_paid_cents.checked_add(tier_b_cash_paid_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
    let closing_reserve_cents = available_liquid_cents.checked_sub(total_cash_out).ok_or(ReserveClearingError::ArithmeticUnderflow)?;
    Ok(MonthReserveOutcome {
        month_index: input.month_index, opening_reserve_cents, available_liquid_cents,
        prior_tier_a_arrears_cents, matured_frn_principal_cents, matured_frn_dividend_cents,
        total_claims_cents, coverage_ratio_bps, status: rule.status,
        tier_a_paid_cents, tier_a_unpaid_cents, tier_b_cash_paid_cents,
        frn_issued_cents, physical_par_cleared_cents: input.physical_par_cleared_cents, closing_reserve_cents,
    })
}

pub fn clear_month_waterfall(opening_reserve_cents: u64, input: &MonthReserveInput) -> Result<MonthReserveOutcome, ReserveClearingError> {
    let mut state = ReserveClearingState::default();
    clear_month_waterfall_with_state(opening_reserve_cents, input, &mut state, FrnPolicy::default())
}

pub fn simulate_reserve_horizon_with_policy(
    opening_reserve_cents: u64,
    inputs: &[MonthReserveInput],
    policy: FrnPolicy,
    outcomes_out: &mut [MonthReserveOutcome],
) -> Result<HorizonReserveSummary, ReserveClearingError> {
    if outcomes_out.len() < inputs.len() { return Err(ReserveClearingError::HorizonLengthMismatch); }
    let mut state = ReserveClearingState::default();
    let mut current_opening = opening_reserve_cents;
    let (mut total_sw, mut total_esg, mut total_phys, mut total_a, mut total_b_cash, mut total_frn) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let (mut total_mat_p, mut total_mat_d, mut stress_months, mut cb_months) = (0u64, 0u64, 0u32, 0u32);

    for (idx, input) in inputs.iter().enumerate() {
        let o = clear_month_waterfall_with_state(current_opening, input, &mut state, policy)?;
        current_opening = o.closing_reserve_cents;
        total_sw = total_sw.checked_add(input.software_recoupment_inflow_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_esg = total_esg.checked_add(input.esg_dvp_inflow_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_phys = total_phys.checked_add(input.physical_par_cleared_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_a = total_a.checked_add(o.tier_a_paid_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_b_cash = total_b_cash.checked_add(o.tier_b_cash_paid_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_frn = total_frn.checked_add(o.frn_issued_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_mat_p = total_mat_p.checked_add(o.matured_frn_principal_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_mat_d = total_mat_d.checked_add(o.matured_frn_dividend_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        match o.status { ReserveStatus::Normal => {}, ReserveStatus::Stress => stress_months += 1, ReserveStatus::CircuitBreaker => cb_months += 1 }
        outcomes_out[idx] = o;
    }
    let (outstanding_p, outstanding_d) = state.frn_ring.outstanding_totals()?;
    Ok(HorizonReserveSummary {
        months_cleared: inputs.len(), final_closing_reserve_cents: current_opening,
        total_software_inflow_cents: total_sw, total_esg_inflow_cents: total_esg,
        total_physical_par_cents: total_phys, total_tier_a_paid_cents: total_a,
        final_tier_a_arrears_cents: state.tier_a_arrears_cents, total_tier_b_cash_paid_cents: total_b_cash,
        total_frn_issued_cents: total_frn, total_matured_frn_principal_cents: total_mat_p,
        total_matured_frn_dividend_cents: total_mat_d, outstanding_frn_principal_cents: outstanding_p,
        outstanding_frn_dividend_cents: outstanding_d, stress_months, circuit_breaker_months: cb_months,
    })
}

pub fn simulate_reserve_horizon(opening_reserve_cents: u64, inputs: &[MonthReserveInput], outcomes_out: &mut [MonthReserveOutcome]) -> Result<HorizonReserveSummary, ReserveClearingError> {
    simulate_reserve_horizon_with_policy(opening_reserve_cents, inputs, FrnPolicy::default(), outcomes_out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn dollars(d: u64) -> u64 { d * 100 }

    fn sheet4_inputs() -> [MonthReserveInput; 12] {
        let sw = [4500, 4500, 4500, 4500, 4500, 4500, 4500, 4500, 6000, 6200, 6400, 6500];
        let esg = [22000, 22000, 22000, 22000, 22000, 6600, 6600, 6600, 24000, 24500, 25000, 25500];
        let phys = [7500, 8000, 8500, 9000, 9500, 7000, 8000, 8000, 9000, 9500, 9500, 10000];
        let tier_a = [18000, 18000, 18000, 18000, 18000, 22000, 16000, 13000, 14000, 14000, 14500, 14500];
        let tier_b = [18500, 18500, 18500, 18500, 18500, 19000, 12000, 8000, 10000, 10500, 10500, 10500];
        core::array::from_fn(|i| MonthReserveInput {
            month_index: (i + 1) as u8, software_recoupment_inflow_cents: dollars(sw[i]),
            esg_dvp_inflow_cents: dollars(esg[i]), physical_par_cleared_cents: dollars(phys[i]),
            tier_a_claim_cents: dollars(tier_a[i]), tier_b_claim_cents: dollars(tier_b[i]),
        })
    }

    fn next_xorshift64(state: &mut u64) -> u64 {
        let mut x = *state;
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        *state = x; x
    }

    #[test]
    fn physical_par_enforces_inventory_cap_and_zero_cash_draw() {
        let ok = clear_physical_par_redemption(PhysicalUtilityClass::CurtailedSolarKwh, 250, dollars(75), 1_000).unwrap();
        assert_eq!((ok.remaining_inventory_milliunits, ok.cash_reserve_draw_cents), (750, 0));
        assert_eq!(clear_physical_par_redemption(PhysicalUtilityClass::ThermalWater65C, 0, 10, 100), Err(ReserveClearingError::ZeroPhysicalQuantity));
        assert_eq!(clear_physical_par_redemption(PhysicalUtilityClass::TransitOrCampStay, 101, 10, 100), Err(ReserveClearingError::PhysicalInventoryExceeded { requested: 101, available: 100 }));
    }

    #[test]
    fn frn_maturity_dividends_and_circuit_breaker_priority() {
        let inputs = sheet4_inputs();
        let mut outcomes = [MonthReserveOutcome::default(); 12];
        let summary = simulate_reserve_horizon(dollars(85_000), &inputs, &mut outcomes).unwrap();
        assert_eq!(summary.total_frn_issued_cents, summary.total_matured_frn_principal_cents + summary.outstanding_frn_principal_cents);
        assert!(summary.total_matured_frn_principal_cents > 0 && summary.total_matured_frn_dividend_cents > 0);
        let mut state = ReserveClearingState::default();
        let m1 = MonthReserveInput { month_index: 1, software_recoupment_inflow_cents: 1_000, esg_dvp_inflow_cents: 0, physical_par_cleared_cents: 0, tier_a_claim_cents: 10_000, tier_b_claim_cents: 5_000 };
        let o1 = clear_month_waterfall_with_state(5_000, &m1, &mut state, FrnPolicy::default()).unwrap();
        assert_eq!((o1.status, o1.tier_a_paid_cents, o1.tier_a_unpaid_cents, o1.tier_b_cash_paid_cents, o1.frn_issued_cents), (ReserveStatus::CircuitBreaker, 6_000, 4_000, 0, 5_000));
        let m2 = MonthReserveInput { month_index: 2, software_recoupment_inflow_cents: 20_000, esg_dvp_inflow_cents: 0, physical_par_cleared_cents: 0, tier_a_claim_cents: 1_000, tier_b_claim_cents: 0 };
        let o2 = clear_month_waterfall_with_state(o1.closing_reserve_cents, &m2, &mut state, FrnPolicy::default()).unwrap();
        assert_eq!((o2.prior_tier_a_arrears_cents, o2.tier_a_paid_cents, o2.tier_a_unpaid_cents), (4_000, 5_000, 0));
    }

    #[test]
    fn monte_carlo_1000_scenarios_xorshift64_solvency_and_frn_conservation() {
        let base = sheet4_inputs();
        let mut rng: u64 = 0x9E37_79B9_7F4A_7C15;
        for scenario in 0..1_000u32 {
            let drop_bps = 3_000 + u32::try_from(next_xorshift64(&mut rng) % 4_501).unwrap();
            let surge_bps = u32::try_from(next_xorshift64(&mut rng) % 2_501).unwrap();
            let retained_bps = BASIS_POINTS_FULL - drop_bps;
            let mut scenario_inputs = base;
            for (m_idx, item) in scenario_inputs.iter_mut().enumerate() {
                if (5..=7).contains(&m_idx) {
                    item.esg_dvp_inflow_cents = u64::try_from((dollars(22_000) as u128 * retained_bps as u128) / (BASIS_POINTS_FULL as u128)).unwrap();
                }
                item.tier_a_claim_cents = u64::try_from((item.tier_a_claim_cents as u128 * (BASIS_POINTS_FULL + surge_bps) as u128) / (BASIS_POINTS_FULL as u128)).unwrap();
            }
            let mut outcomes = [MonthReserveOutcome::default(); 12];
            let summary = simulate_reserve_horizon(dollars(85_000), &scenario_inputs, &mut outcomes).unwrap();
            assert_eq!(summary.months_cleared, 12);
            assert_eq!(summary.total_frn_issued_cents, summary.total_matured_frn_principal_cents + summary.outstanding_frn_principal_cents, "scenario {scenario}");
            for (idx, o) in outcomes.iter().enumerate() {
                if o.status == ReserveStatus::CircuitBreaker { assert_eq!(o.tier_b_cash_paid_cents, 0); }
                else { assert!(o.closing_reserve_cents > 0, "scenario {scenario} month {}", idx + 1); }
                assert_eq!(o.closing_reserve_cents + o.tier_a_paid_cents + o.tier_b_cash_paid_cents, o.available_liquid_cents);
                assert_eq!(o.tier_a_paid_cents + o.tier_a_unpaid_cents, scenario_inputs[idx].tier_a_claim_cents + o.prior_tier_a_arrears_cents);
                assert_eq!(o.tier_b_cash_paid_cents + o.frn_issued_cents, scenario_inputs[idx].tier_b_claim_cents + o.matured_frn_principal_cents + o.matured_frn_dividend_cents);
            }
        }
    }
}
