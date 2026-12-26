// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Fixed-point `aserti3-2d` target smoothing and AERMP / solar-aware PoUW power scheduling.

pub use anvil_core::power::PowerSchedulerMode;
use anvil_core::{
    PowerTelemetrySample, TELEMETRY_FLAG_SOLAR_SURPLUS, TELEMETRY_FLAG_THERMAL_65C_DEMAND,
};

const RADIX_BITS: u32 = 16;
const RADIX_ONE: u128 = 1u128 << RADIX_BITS;
const POLY_C1: u128 = 195_766_423_245_049;
const POLY_C2: u128 = 971_821_376;
const POLY_C3: u128 = 5_127;

/// Upper tank temperature cutoff (`62.0 C`) below which `THERMAL_65C_DEMAND` is honored.
pub const THERMAL_TANK_CUTOFF_MC: i32 = 62_000;

#[inline]
const fn mul_u128_wide(a: u128, factor: u128) -> (u128, u128) {
    let p_lo = (a & 0xFFFF_FFFF_FFFF_FFFF) * factor;
    let p_hi = (a >> 64) * factor;
    let mid = p_hi + (p_lo >> 64);
    (mid >> 64, (p_lo & 0xFFFF_FFFF_FFFF_FFFF) | (mid << 64))
}

/// Computes the next PoUW difficulty target via `i128`-safe fixed-point `aserti3-2d` (zero floats).
///
/// Splits the exponent with `div_euclid` / `rem_euclid` and evaluates `2^(frac / 2^16)` using the
/// `aserti3-2d` cubic approximation. Faster blocks tighten (lower) the target; slower blocks
/// loosen it, clamped to `[1, u128::MAX]` for non-zero `prev_target`.
pub const fn aserti3_2d_next_target(
    prev_target: u128,
    time_delta_secs: i64,
    height_delta: i64,
    ideal_block_time_secs: i64,
    halflife_secs: i64,
) -> u128 {
    if prev_target == 0 {
        return 0;
    }
    if halflife_secs <= 0 || ideal_block_time_secs < 0 {
        return prev_target;
    }
    let ideal_elapsed = (ideal_block_time_secs as i128).saturating_mul(height_delta as i128);
    let exponent_num = (time_delta_secs as i128).saturating_sub(ideal_elapsed);
    let hl = halflife_secs as i128;

    let shifts = exponent_num.div_euclid(hl);
    let rem = exponent_num.rem_euclid(hl);
    let frac = ((rem as u128) * RADIX_ONE) / (hl as u128);
    let frac2 = frac * frac;
    let poly = (POLY_C1 * frac + POLY_C2 * frac2 + POLY_C3 * frac2 * frac + (1u128 << 47)) >> 48;
    let (hi, lo) = mul_u128_wide(prev_target, RADIX_ONE + poly);
    let net_shift = shifts - (RADIX_BITS as i128);

    if net_shift >= 128 {
        return u128::MAX;
    }
    if net_shift > 0 {
        if hi != 0 {
            return u128::MAX;
        }
        let s = net_shift as u32;
        return match lo.checked_shl(s) {
            Some(v) if (lo >> (128 - s)) == 0 => {
                if v == 0 { 1 } else { v }
            }
            _ => u128::MAX,
        };
    }
    if net_shift == 0 {
        return if hi != 0 {
            u128::MAX
        } else if lo == 0 {
            1
        } else {
            lo
        };
    }
    let rshift = (-net_shift) as u128;
    if rshift >= 256 {
        return 1;
    }
    if rshift >= 128 {
        let res = hi >> ((rshift - 128) as u32);
        return if res == 0 { 1 } else { res };
    }
    let s = rshift as u32;
    if (hi >> s) != 0 {
        return u128::MAX;
    }
    let res = (hi << (128 - s)) | (lo >> s);
    if res == 0 { 1 } else { res }
}

/// Selects the canonical [`PowerSchedulerMode`] from hardware telemetry.
///
/// Strips `TELEMETRY_FLAG_SOLAR_SURPLUS` unless `solar_surplus_milliwatts > 0` and strips
/// `TELEMETRY_FLAG_THERMAL_65C_DEMAND` unless `thermal_tank_temp_mc < 62_000`, then delegates
/// directly to [`PowerTelemetrySample::scheduler_mode`].
#[inline]
pub const fn select_pouw_power_mode(sample: &PowerTelemetrySample) -> PowerSchedulerMode {
    let mut flags = sample.flags;
    if sample.solar_surplus_milliwatts == 0 {
        flags &= !TELEMETRY_FLAG_SOLAR_SURPLUS;
    }
    if sample.thermal_tank_temp_mc >= THERMAL_TANK_CUTOFF_MC {
        flags &= !TELEMETRY_FLAG_THERMAL_65C_DEMAND;
    }
    let sanitized = PowerTelemetrySample {
        instantaneous_milliwatts: sample.instantaneous_milliwatts,
        die_temp_mc: sample.die_temp_mc,
        battery_soc_bps: sample.battery_soc_bps,
        flags,
        exergy_recovered_bps: sample.exergy_recovered_bps,
        energy_source_class: sample.energy_source_class,
        reserved_pad: sample.reserved_pad,
        solar_surplus_milliwatts: sample.solar_surplus_milliwatts,
        thermal_tank_temp_mc: sample.thermal_tank_temp_mc,
        sample_timestamp_ms: sample.sample_timestamp_ms,
    };
    sanitized.scheduler_mode()
}

#[cfg(test)]
mod tests {
    use super::*;
    use anvil_core::{BATTERY_CONSERVATION_THRESHOLD_BPS, TELEMETRY_FLAG_ON_BATTERY};

    #[test]
    fn aserti3_2d_exact_monotonic_and_extremes() {
        let base = 1_000_000u128;
        assert_eq!(aserti3_2d_next_target(0, 60, 1, 120, 60), 0);
        assert_eq!(aserti3_2d_next_target(base, 120, 1, 120, 60), base);
        assert_eq!(aserti3_2d_next_target(base, 60, 1, 120, 60), base / 2);
        assert_eq!(aserti3_2d_next_target(base, 180, 1, 120, 60), base * 2);

        let fast = aserti3_2d_next_target(base, 90, 1, 120, 86_400);
        let steady = aserti3_2d_next_target(base, 120, 1, 120, 86_400);
        let slow = aserti3_2d_next_target(base, 180, 1, 120, 86_400);
        assert!(fast < steady && steady < slow);

        assert_eq!(aserti3_2d_next_target(u128::MAX, 120, 1, 120, 60), u128::MAX);
        assert!(aserti3_2d_next_target(u128::MAX, 119, 1, 120, 60) < u128::MAX);
        assert_eq!(aserti3_2d_next_target(base, i64::MAX, i64::MIN, 120, 1), u128::MAX);
        assert_eq!(aserti3_2d_next_target(base, i64::MIN, i64::MAX, 120, 1), 1);
        assert_eq!(aserti3_2d_next_target(base, i64::MIN, i64::MIN, 120, 1), u128::MAX);
        assert_eq!(aserti3_2d_next_target(base, i64::MAX, i64::MAX, 120, 1), 1);
        assert_eq!(aserti3_2d_next_target(base, 60, 1, 120, 0), base);
    }

    #[test]
    fn power_mode_delegates_to_canonical_anvil_with_physical_guards() {
        let low_bat = PowerTelemetrySample::new(
            BATTERY_CONSERVATION_THRESHOLD_BPS - 1,
            5_000,
            40_000,
            TELEMETRY_FLAG_ON_BATTERY,
        );
        assert_eq!(select_pouw_power_mode(&low_bat), PowerSchedulerMode::ConservationOnly);

        let fake_solar_bat = PowerTelemetrySample::new(
            7_999,
            5_000,
            40_000,
            TELEMETRY_FLAG_ON_BATTERY | TELEMETRY_FLAG_SOLAR_SURPLUS,
        );
        assert_eq!(select_pouw_power_mode(&fake_solar_bat), PowerSchedulerMode::ConservationOnly);

        let mut fake_solar_ac = PowerTelemetrySample::new(10_000, 30_000, 45_000, TELEMETRY_FLAG_SOLAR_SURPLUS);
        fake_solar_ac.solar_surplus_milliwatts = 0;
        assert_eq!(select_pouw_power_mode(&fake_solar_ac), PowerSchedulerMode::BalancedCivic);

        let mut real_solar_bat = fake_solar_bat;
        real_solar_bat.solar_surplus_milliwatts = 12_000;
        assert_eq!(select_pouw_power_mode(&real_solar_bat), PowerSchedulerMode::SolarAbsorption);

        let mut thermal_ok = PowerTelemetrySample::new(
            8_000,
            60_000,
            60_000,
            TELEMETRY_FLAG_ON_BATTERY | TELEMETRY_FLAG_THERMAL_65C_DEMAND,
        );
        thermal_ok.thermal_tank_temp_mc = 61_999;
        assert_eq!(select_pouw_power_mode(&thermal_ok), PowerSchedulerMode::ThermalDemand);

        let mut thermal_full = thermal_ok;
        thermal_full.thermal_tank_temp_mc = 62_000;
        assert_eq!(select_pouw_power_mode(&thermal_full), PowerSchedulerMode::BalancedCivic);

        let balanced = PowerTelemetrySample::new(8_000, 20_000, 45_000, TELEMETRY_FLAG_ON_BATTERY);
        assert_eq!(select_pouw_power_mode(&balanced), PowerSchedulerMode::BalancedCivic);
    }
}
