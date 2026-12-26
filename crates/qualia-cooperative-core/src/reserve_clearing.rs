// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `Basecamp: RERSS` Cooperative Reserve clearing engine and 12-month stress simulator.
//!
//! Zero-float, checked integer arithmetic in minor units (cents, `u64`/`u128`) and
//! basis points (`u32`, `10_000 = 100.00%`). Models the Sheet 4 (`12M_Reserve_Stress_Test`)
//! dual-rail clearing waterfall:
//! 1. Physical par-clearing utility redemptions (`CurtailedSolarKwh`, `ThermalWater65C`,
//!    `TransitOrCampStay`) clear 1:1 with zero cash reserve draw.
//! 2. Cash waterfall pays 100% of Tier-A claims first, then pays Tier-B claims in full
//!    when coverage ratio `CR >= 11_500` bps (`1.15x`), or sweeps `2_500` bps (`25%`) cash
//!    and converts the remaining `7_500` bps (`75%`) into time-staggered Forward Reserve
//!    Notes (FRNs) when `CR < 11_500` bps.

use core::fmt;
use serde::{Deserialize, Serialize};

/// Full `100.00%` expressed in basis points.
pub const BASIS_POINTS_FULL: u32 = 10_000;

/// Minimum coverage ratio (`1.15x` = `11_500` bps) to clear Tier-B claims 100% in cash.
pub const CR_SAFETY_BAND_BPS: u32 = 11_500;

/// Coverage ratio floor (`1.00x` = `10_000` bps) below which the circuit breaker engages.
pub const CR_CIRCUIT_BREAKER_BPS: u32 = 10_000;

/// Stress-band cash share (`25.00%` = `2_500` bps) paid on Tier-B claims; remainder is FRN.
pub const STRESS_TIER_B_CASH_SHARE_BPS: u32 = 2_500;

/// QUDT-grounded physical utility classes eligible for 1:1 non-cash par clearing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhysicalUtilityClass {
    /// Curtailed behind-the-meter solar electricity (`qudt:KiloW-HR`).
    CurtailedSolarKwh,
    /// Cogenerated thermal water at 65 C (`qudt:MegaJ`).
    ThermalWater65C,
    /// Cooperative transit pass or basecamp overnight stay (`qudt:DAY`).
    TransitOrCampStay,
}

impl PhysicalUtilityClass {
    /// Canonical QUDT unit IRI for the physical utility class.
    pub const fn qudt_unit_iri(&self) -> &'static str {
        match self {
            Self::CurtailedSolarKwh => "http://qudt.org/vocab/unit/KiloW-HR",
            Self::ThermalWater65C => "http://qudt.org/vocab/unit/MegaJ",
            Self::TransitOrCampStay => "http://qudt.org/vocab/unit/DAY",
        }
    }
}

/// Receipt emitted by a 1:1 non-cash physical par-clearing redemption.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalParClearingReceipt {
    pub utility_class: PhysicalUtilityClass,
    pub quantity_milliunits: u64,
    pub cleared_par_cents: u64,
    pub cash_reserve_draw_cents: u64,
}

/// Clear a physical utility redemption 1:1 at par with strictly zero cash reserve draw.
pub const fn clear_physical_par_redemption(
    utility_class: PhysicalUtilityClass,
    quantity_milliunits: u64,
    par_value_cents: u64,
) -> PhysicalParClearingReceipt {
    PhysicalParClearingReceipt {
        utility_class,
        quantity_milliunits,
        cleared_par_cents: par_value_cents,
        cash_reserve_draw_cents: 0,
    }
}

/// Reserve clearing regime determined by the monthly coverage ratio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReserveStatus {
    /// `CR >= 11_500` bps (`1.15x`): 100% Tier-A + 100% Tier-B cash clearing.
    #[default]
    Normal,
    /// `10_000 <= CR < 11_500` bps: 100% Tier-A cash, 25% Tier-B cash + 75% FRNs.
    Stress,
    /// `CR < 10_000` bps (`< 1.00x`): circuit-breaker active, fail-safe Tier-A priority.
    CircuitBreaker,
}

/// Errors returned by checked integer reserve clearing operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReserveClearingError {
    ArithmeticOverflow,
    ArithmeticUnderflow,
    HorizonLengthMismatch,
}

impl fmt::Display for ReserveClearingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ArithmeticOverflow => f.write_str("checked arithmetic overflow in reserve clearing"),
            Self::ArithmeticUnderflow => f.write_str("checked arithmetic underflow in reserve clearing"),
            Self::HorizonLengthMismatch => f.write_str("output slice length is shorter than input horizon"),
        }
    }
}

/// Single-month inputs to the cooperative reserve clearing waterfall (integer cents).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MonthReserveInput {
    pub month_index: u8,
    pub software_recoupment_inflow_cents: u64,
    pub esg_dvp_inflow_cents: u64,
    pub physical_par_cleared_cents: u64,
    pub tier_a_claim_cents: u64,
    pub tier_b_claim_cents: u64,
}

/// Deterministic clearing outcome for one month (integer cents and basis points).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MonthReserveOutcome {
    pub month_index: u8,
    pub opening_reserve_cents: u64,
    pub available_liquid_cents: u64,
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

/// Aggregated summary over a multi-month clearing horizon (zero-heap).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HorizonReserveSummary {
    pub months_cleared: usize,
    pub final_closing_reserve_cents: u64,
    pub total_software_inflow_cents: u64,
    pub total_esg_inflow_cents: u64,
    pub total_physical_par_cents: u64,
    pub total_tier_a_paid_cents: u64,
    pub total_tier_b_cash_paid_cents: u64,
    pub total_frn_issued_cents: u64,
    pub stress_months: u32,
    pub circuit_breaker_months: u32,
}

/// Execute one month of the `Basecamp: RERSS` priority reserve clearing waterfall.
pub fn clear_month_waterfall(
    opening_reserve_cents: u64,
    input: &MonthReserveInput,
) -> Result<MonthReserveOutcome, ReserveClearingError> {
    let available_liquid_cents = opening_reserve_cents
        .checked_add(input.software_recoupment_inflow_cents)
        .and_then(|v| v.checked_add(input.esg_dvp_inflow_cents))
        .ok_or(ReserveClearingError::ArithmeticOverflow)?;
    let total_claims_cents = input.tier_a_claim_cents.checked_add(input.tier_b_claim_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;

    let coverage_ratio_bps = if total_claims_cents == 0 {
        u32::MAX
    } else {
        let scaled = (available_liquid_cents as u128).checked_mul(BASIS_POINTS_FULL as u128).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        let ratio = scaled / (total_claims_cents as u128);
        if ratio > u32::MAX as u128 { u32::MAX } else { ratio as u32 }
    };

    let (status, tier_a_paid_cents, tier_a_unpaid_cents, tier_b_cash_paid_cents, frn_issued_cents) =
        if coverage_ratio_bps >= CR_SAFETY_BAND_BPS {
            (ReserveStatus::Normal, input.tier_a_claim_cents, 0, input.tier_b_claim_cents, 0)
        } else {
            let status = if coverage_ratio_bps < CR_CIRCUIT_BREAKER_BPS { ReserveStatus::CircuitBreaker } else { ReserveStatus::Stress };
            let tier_a_paid = available_liquid_cents.min(input.tier_a_claim_cents);
            let tier_a_unpaid = input.tier_a_claim_cents.checked_sub(tier_a_paid).ok_or(ReserveClearingError::ArithmeticUnderflow)?;
            let remaining = available_liquid_cents.checked_sub(tier_a_paid).ok_or(ReserveClearingError::ArithmeticUnderflow)?;
            let tier_b_target_u128 = (input.tier_b_claim_cents as u128)
                .checked_mul(STRESS_TIER_B_CASH_SHARE_BPS as u128)
                .ok_or(ReserveClearingError::ArithmeticOverflow)?
                / (BASIS_POINTS_FULL as u128);
            let tier_b_target = u64::try_from(tier_b_target_u128).map_err(|_| ReserveClearingError::ArithmeticOverflow)?;
            let tier_b_cash = remaining.min(tier_b_target);
            let frn_issued = input.tier_b_claim_cents.checked_sub(tier_b_cash).ok_or(ReserveClearingError::ArithmeticUnderflow)?;
            (status, tier_a_paid, tier_a_unpaid, tier_b_cash, frn_issued)
        };

    let total_cash_out = tier_a_paid_cents.checked_add(tier_b_cash_paid_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
    let closing_reserve_cents = available_liquid_cents.checked_sub(total_cash_out).ok_or(ReserveClearingError::ArithmeticUnderflow)?;

    Ok(MonthReserveOutcome {
        month_index: input.month_index,
        opening_reserve_cents,
        available_liquid_cents,
        total_claims_cents,
        coverage_ratio_bps,
        status,
        tier_a_paid_cents,
        tier_a_unpaid_cents,
        tier_b_cash_paid_cents,
        frn_issued_cents,
        physical_par_cleared_cents: input.physical_par_cleared_cents,
        closing_reserve_cents,
    })
}

/// Simulate a multi-month horizon in place with zero heap allocation.
pub fn simulate_reserve_horizon(
    opening_reserve_cents: u64,
    inputs: &[MonthReserveInput],
    outcomes_out: &mut [MonthReserveOutcome],
) -> Result<HorizonReserveSummary, ReserveClearingError> {
    if outcomes_out.len() < inputs.len() {
        return Err(ReserveClearingError::HorizonLengthMismatch);
    }

    let mut current_opening = opening_reserve_cents;
    let mut total_sw: u64 = 0;
    let mut total_esg: u64 = 0;
    let mut total_phys: u64 = 0;
    let mut total_a: u64 = 0;
    let mut total_b_cash: u64 = 0;
    let mut total_frn: u64 = 0;
    let mut stress_months: u32 = 0;
    let mut cb_months: u32 = 0;

    for (idx, input) in inputs.iter().enumerate() {
        let outcome = clear_month_waterfall(current_opening, input)?;
        current_opening = outcome.closing_reserve_cents;
        total_sw = total_sw.checked_add(input.software_recoupment_inflow_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_esg = total_esg.checked_add(input.esg_dvp_inflow_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_phys = total_phys.checked_add(input.physical_par_cleared_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_a = total_a.checked_add(outcome.tier_a_paid_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_b_cash = total_b_cash.checked_add(outcome.tier_b_cash_paid_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        total_frn = total_frn.checked_add(outcome.frn_issued_cents).ok_or(ReserveClearingError::ArithmeticOverflow)?;
        match outcome.status {
            ReserveStatus::Normal => {}
            ReserveStatus::Stress => stress_months += 1,
            ReserveStatus::CircuitBreaker => cb_months += 1,
        }
        outcomes_out[idx] = outcome;
    }

    Ok(HorizonReserveSummary {
        months_cleared: inputs.len(),
        final_closing_reserve_cents: current_opening,
        total_software_inflow_cents: total_sw,
        total_esg_inflow_cents: total_esg,
        total_physical_par_cents: total_phys,
        total_tier_a_paid_cents: total_a,
        total_tier_b_cash_paid_cents: total_b_cash,
        total_frn_issued_cents: total_frn,
        stress_months,
        circuit_breaker_months: cb_months,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn dollars(d: u64) -> u64 {
        d * 100
    }

    fn sheet4_inputs() -> [MonthReserveInput; 12] {
        let sw = [4500, 4500, 4500, 4500, 4500, 4500, 4500, 4500, 6000, 6200, 6400, 6500];
        let esg = [22000, 22000, 22000, 22000, 22000, 6600, 6600, 6600, 24000, 24500, 25000, 25500];
        let phys = [7500, 8000, 8500, 9000, 9500, 7000, 8000, 8000, 9000, 9500, 9500, 10000];
        let tier_a = [18000, 18000, 18000, 18000, 18000, 22000, 16000, 13000, 14000, 14000, 14500, 14500];
        let tier_b = [18500, 18500, 18500, 18500, 18500, 19000, 12000, 8000, 10000, 10500, 10500, 10500];

        let mut out = [MonthReserveInput::default(); 12];
        let mut i = 0;
        while i < 12 {
            out[i] = MonthReserveInput {
                month_index: (i + 1) as u8,
                software_recoupment_inflow_cents: dollars(sw[i]),
                esg_dvp_inflow_cents: dollars(esg[i]),
                physical_par_cleared_cents: dollars(phys[i]),
                tier_a_claim_cents: dollars(tier_a[i]),
                tier_b_claim_cents: dollars(tier_b[i]),
            };
            i += 1;
        }
        out
    }

    #[test]
    fn physical_par_redemption_draws_zero_cash() {
        let classes = [
            PhysicalUtilityClass::CurtailedSolarKwh,
            PhysicalUtilityClass::ThermalWater65C,
            PhysicalUtilityClass::TransitOrCampStay,
        ];
        for cls in classes {
            let receipt = clear_physical_par_redemption(cls, 250_000, dollars(7_500));
            assert_eq!(receipt.utility_class, cls);
            assert_eq!(receipt.cleared_par_cents, dollars(7_500));
            assert_eq!(receipt.cash_reserve_draw_cents, 0);
            assert!(!cls.qudt_unit_iri().is_empty());
        }
    }

    #[test]
    fn sheet4_12m_reserve_stress_test_exact_balances() {
        let inputs = sheet4_inputs();
        let mut outcomes = [MonthReserveOutcome::default(); 12];

        let mut phys_sum_cents = 0u64;
        for (idx, inp) in inputs.iter().enumerate() {
            let cls = match idx % 3 {
                0 => PhysicalUtilityClass::CurtailedSolarKwh,
                1 => PhysicalUtilityClass::ThermalWater65C,
                _ => PhysicalUtilityClass::TransitOrCampStay,
            };
            let receipt = clear_physical_par_redemption(cls, 1_000, inp.physical_par_cleared_cents);
            assert_eq!(receipt.cash_reserve_draw_cents, 0);
            phys_sum_cents += receipt.cleared_par_cents;
        }
        assert_eq!(phys_sum_cents, dollars(103_500));

        let summary = simulate_reserve_horizon(dollars(85_000), &inputs, &mut outcomes)
            .expect("Sheet 4 12M stress test must clear without overflow");

        assert_eq!(summary.months_cleared, 12);
        assert_eq!(summary.total_software_inflow_cents, dollars(61_100));
        assert_eq!(summary.total_esg_inflow_cents, dollars(228_800));
        assert_eq!(summary.total_physical_par_cents, dollars(103_500));
        assert_eq!(summary.total_tier_a_paid_cents, dollars(198_000));
        assert_eq!(summary.total_tier_b_cash_paid_cents, dollars(143_750));
        assert_eq!(summary.total_frn_issued_cents, dollars(29_250));
        assert_eq!(summary.stress_months, 3);
        assert_eq!(summary.circuit_breaker_months, 0);
        assert_eq!(summary.final_closing_reserve_cents, dollars(33_150));

        // Every month pays 100% of Tier-A claims.
        for (idx, o) in outcomes.iter().enumerate() {
            assert_eq!(o.tier_a_paid_cents, inputs[idx].tier_a_claim_cents);
            assert_eq!(o.tier_a_unpaid_cents, 0);
        }

        // Exact M6..M8 stress-band FRNs, Tier-B cash, and closing balances.
        let expected_stress = [(5, 14_250, 4_750, 19_350), (6, 9_000, 3_000, 11_450), (7, 6_000, 2_000, 7_550)];
        for (idx, frn, cash, closing) in expected_stress {
            assert_eq!(outcomes[idx].status, ReserveStatus::Stress);
            assert_eq!(outcomes[idx].frn_issued_cents, dollars(frn));
            assert_eq!(outcomes[idx].tier_b_cash_paid_cents, dollars(cash));
            assert_eq!(outcomes[idx].closing_reserve_cents, dollars(closing));
        }
        assert_eq!(outcomes[11].status, ReserveStatus::Normal);
        assert_eq!(outcomes[11].closing_reserve_cents, dollars(33_150));
    }

    fn next_xorshift64(state: &mut u64) -> u64 {
        let mut x = *state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        *state = x;
        x
    }

    #[test]
    fn monte_carlo_50_scenarios_xorshift64_reserve_safety() {
        let base = sheet4_inputs();
        let mut rng: u64 = 0x9E37_79B9_7F4A_7C15;

        for _scenario in 0..50 {
            let drop_bps = 3_000 + (next_xorshift64(&mut rng) % 5_501) as u32; // 30%..=85%
            let surge_bps = (next_xorshift64(&mut rng) % 5_001) as u32; // 0%..=+50% Tier-A surge
            let retained_bps = BASIS_POINTS_FULL - drop_bps;

            let mut scenario_inputs = base;
            for (m_idx, item) in scenario_inputs.iter_mut().enumerate() {
                if (5..=7).contains(&m_idx) {
                    item.esg_dvp_inflow_cents =
                        (dollars(22_000) * retained_bps as u64) / (BASIS_POINTS_FULL as u64);
                }
                let tier_a_surge = (item.tier_a_claim_cents as u128
                    * (BASIS_POINTS_FULL + surge_bps) as u128)
                    / (BASIS_POINTS_FULL as u128);
                item.tier_a_claim_cents = tier_a_surge as u64;
            }

            let mut outcomes = [MonthReserveOutcome::default(); 12];

            let summary = simulate_reserve_horizon(dollars(85_000), &scenario_inputs, &mut outcomes)
                .expect("scenario must complete with zero arithmetic panics");
            assert_eq!(summary.months_cleared, 12);

            for (idx, o) in outcomes.iter().enumerate() {
                assert!(o.closing_reserve_cents > 0 || o.status == ReserveStatus::CircuitBreaker, "month {}", idx + 1);
                assert_eq!(o.closing_reserve_cents + o.tier_a_paid_cents + o.tier_b_cash_paid_cents, o.available_liquid_cents);
                assert_eq!(o.tier_b_cash_paid_cents + o.frn_issued_cents, scenario_inputs[idx].tier_b_claim_cents);
                assert_eq!(o.tier_a_paid_cents + o.tier_a_unpaid_cents, scenario_inputs[idx].tier_a_claim_cents);
            }
        }
    }

    #[test]
    fn zero_claims_and_circuit_breaker_edge_cases() {
        let zero_in = MonthReserveInput {
            month_index: 1,
            software_recoupment_inflow_cents: 1_000,
            esg_dvp_inflow_cents: 2_000,
            physical_par_cleared_cents: 500,
            tier_a_claim_cents: 0,
            tier_b_claim_cents: 0,
        };
        let zero_out = clear_month_waterfall(5_000, &zero_in).unwrap();
        assert_eq!(zero_out.coverage_ratio_bps, u32::MAX);
        assert_eq!(zero_out.status, ReserveStatus::Normal);
        assert_eq!(zero_out.closing_reserve_cents, 8_000);

        let deficit_in = MonthReserveInput {
            month_index: 2,
            software_recoupment_inflow_cents: 1_000,
            esg_dvp_inflow_cents: 0,
            physical_par_cleared_cents: 0,
            tier_a_claim_cents: 10_000,
            tier_b_claim_cents: 5_000,
        };
        let cb_out = clear_month_waterfall(5_000, &deficit_in).unwrap();
        assert_eq!(cb_out.status, ReserveStatus::CircuitBreaker);
        assert_eq!(cb_out.tier_a_paid_cents, 6_000);
        assert_eq!(cb_out.tier_a_unpaid_cents, 4_000);
        assert_eq!(cb_out.tier_b_cash_paid_cents, 0);
        assert_eq!(cb_out.frn_issued_cents, 5_000);
        assert_eq!(cb_out.closing_reserve_cents, 0);
    }
}
