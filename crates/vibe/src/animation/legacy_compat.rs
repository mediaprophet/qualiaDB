//! Explicit Legacy-Compatibility Animation Evaluators.
//!
//! Traditional CG keyframe-spline blending (`keyframe_blend`) is decoupled from
//! the primary `STAGE-6:ACTUATE` cohort/envelope actuation pipeline in
//! [`crate::animation::families::timeline`]. Callers that explicitly request
//! `"keyframe_blend"` for historical compatibility route through this module;
//! new VibeScript weaves should declare first-class `direction aura|pulse`
//! envelopes and `cohort` selectors (`cohort_envelope_actuate`).

use crate::animation::curves::EasingCurve;
use crate::animation::pga::Motor;
use crate::animation::presets::AnimationSample;

/// Legacy preset identifier retained strictly for explicit backward compatibility.
pub const LEGACY_KEYFRAME_BLEND_PRESET: &str = "keyframe_blend";

/// Evaluate the legacy Hermite/cubic multi-channel keyframe spline blend at `t` (seconds).
pub fn eval_legacy_keyframe_blend(t: f64) -> AnimationSample {
    let cycle = (t * 0.5) % 3.0;
    let idx = cycle.floor() as usize;
    let frac = cycle - cycle.floor();
    let ease = EasingCurve::CubicInOut.eval(frac);
    let val = (idx as f64) + ease;
    AnimationSample {
        scalar: val,
        vector: [val, ease, 1.0 - ease],
        motor: Motor::identity(),
        secondary: frac,
        settled: false,
    }
}

/// Dispatch an explicit legacy-compatibility preset name if recognized.
pub fn eval_legacy_preset(preset: &str, t: f64) -> Option<AnimationSample> {
    match preset {
        LEGACY_KEYFRAME_BLEND_PRESET => Some(eval_legacy_keyframe_blend(t)),
        _ => None,
    }
}
