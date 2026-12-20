//! Multi-Track Timelines & `STAGE-6:ACTUATE` Cohort/Envelope Actuation Family.

use crate::animation::curves::EasingCurve;
use crate::animation::legacy_compat;
use crate::animation::pga::Motor;
use crate::animation::presets::AnimationSample;

/// Default `STAGE-6:ACTUATE` actuation preset driven by hierarchical cohort envelopes.
pub const DEFAULT_STAGE6_ACTUATE_PRESET: &str = "cohort_envelope_actuate";

/// Evaluates the multi-track timeline / cohort actuation family.
pub fn eval(preset: &str, t: f64) -> AnimationSample {
    match preset {
        "polymetric_sync" => {
            let p3 = (t * 3.0).sin();
            let p4 = (t * 4.0).sin();
            let p5 = (t * 5.0).sin();
            let composite = (p3 + p4 + p5) / 3.0;
            AnimationSample {
                scalar: composite,
                vector: [p3, p4, p5],
                motor: Motor::identity(),
                secondary: p3 * p5,
                settled: false,
            }
        }
        "cohort_envelope_actuate" | "stage6_actuate" | "" => {
            // Reduced-order phase-lagged cohort response (primary trunk -> secondary branch -> terminal twig).
            let env = 1.0 - (-t.max(0.0) * 1.6).exp();
            let primary = env * (t * 0.85).sin();
            let secondary = env * ((t - 0.18) * 1.95).sin();
            let terminal = env * ((t - 0.32) * 4.20).sin();
            let energy = (primary * primary + secondary * secondary + terminal * terminal) / 3.0;
            AnimationSample {
                scalar: primary * 0.5 + secondary * 0.35 + terminal * 0.15,
                vector: [primary, secondary, terminal],
                motor: Motor::identity(),
                secondary: energy,
                settled: false,
            }
        }
        "stagger_cascade" => {
            let n = 5;
            let stagger = 0.15;
            let mut sum = 0.0;
            for i in 0..n {
                let delay = i as f64 * stagger;
                let active = (t - delay).clamp(0.0, 1.0);
                sum += EasingCurve::BackOut.eval(active);
            }
            let avg = sum / n as f64;
            AnimationSample {
                scalar: avg,
                vector: [avg, sum, 0.0],
                motor: Motor::identity(),
                secondary: sum,
                settled: t >= (n as f64 * stagger + 1.0),
            }
        }
        other => legacy_compat::eval_legacy_preset(other, t).unwrap_or_default(),
    }
}
