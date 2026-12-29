// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0

//! Zero-heap `#![no_std]` runtime policy rules for `render_fx_sdk`:
//! - Mandatory `EmissiveRole::AppearanceOnly` default
//! - Distance/flux auto-demotion and `AnvilTier` LTC caps (`H0..H2`: `2..=4`)
//! - `OUT-05` Harding duty-of-care (`< 3.0 Hz`) and `reduced_motion` clamping
//! - Deterministic `look.preview_rig` stripping when `EffectScope::Realm`
//! - Fail-closed deprecation guard for untrusted raw WGSL in `surface.shader_fill`

use crate::render_fx_sdk::LOOK_PREVIEW_RIG_IRI_HASH;

/// Minimum effective illuminance proxy (lux) before an emitter auto-demotes to
/// [`EmissiveRole::AppearanceOnly`].
pub const MIN_EMISSIVE_FLUX_LUX: f64 = 0.05;

/// `OUT-05` Harding photosensitivity duty-of-care frequency ceiling (`< 3.0 Hz`).
pub const HARDING_MAX_HZ: f64 = 2.95;

/// Maximum allowed strobe/pulse frequency when `reduced_motion` is active.
pub const REDUCED_MOTION_MAX_HZ: f64 = 1.0;

/// Lighting participation role for calibrated `mat.emissive` materials.
///
/// The mandatory default is [`Self::AppearanceOnly`], ensuring decorative or
/// distant emissives never consume direct LTC or GI lighting budgets unless
/// explicitly promoted and admitted by [`evaluate_emissive_role`].
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EmissiveRole {
    /// Visible surface emission only; no direct LTC area light or GI injection.
    #[default]
    AppearanceOnly = 0,
    /// Analytical linearly-transformed cosine (LTC) direct lighting slot.
    DirectLtc = 1,
    /// Indirect global-illumination injection without a direct LTC slot.
    GiOnly = 2,
    /// Coupled direct LTC area light and indirect GI emission.
    FullCoupled = 3,
}

impl EmissiveRole {
    /// Canonical lowercase snake_case token accepted in `.vibe` cartridges.
    #[inline]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AppearanceOnly => "appearance_only",
            Self::DirectLtc => "direct_ltc",
            Self::GiOnly => "gi_only",
            Self::FullCoupled => "full_coupled",
        }
    }

    /// Parses an exact canonical `emissive_role` token.
    #[inline]
    pub fn from_str_token(token: &str) -> Option<Self> {
        match token {
            "appearance_only" => Some(Self::AppearanceOnly),
            "direct_ltc" => Some(Self::DirectLtc),
            "gi_only" => Some(Self::GiOnly),
            "full_coupled" => Some(Self::FullCoupled),
            _ => None,
        }
    }

    /// Returns `true` if this role consumes a per-asset LTC area-light slot.
    #[inline]
    pub const fn uses_ltc_slot(self) -> bool {
        matches!(self, Self::DirectLtc | Self::FullCoupled)
    }
}

/// Evaluation scope for effect stylesheets and look rigs.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum EffectScope {
    /// Isolated asset inspection/authoring scope (`look.preview_rig` allowed).
    #[default]
    Asset = 0,
    /// Local zone/biome override scope (`look.preview_rig` allowed).
    LocalZone = 1,
    /// Live shared realm/world scope (`look.preview_rig` stripped unconditionally).
    Realm = 2,
}

/// Anvil hardware/quality tier controlling per-asset LTC light budgets.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AnvilTier {
    H0 = 0,
    H1 = 1,
    H2 = 2,
    H3 = 3,
    H4 = 4,
    H5 = 5,
    H6 = 6,
}

impl AnvilTier {
    /// Maximum concurrent LTC emissive slots allowed per asset on this tier.
    #[inline]
    pub const fn ltc_cap_per_asset(self) -> u32 {
        match self {
            Self::H0 => 2,
            Self::H1 => 3,
            Self::H2 => 4,
            Self::H3 => 8,
            Self::H4 => 16,
            Self::H5 | Self::H6 => 32,
        }
    }
}

/// Free-function helper returning the per-asset LTC cap for an [`AnvilTier`].
#[inline]
pub const fn ltc_cap_per_asset(tier: AnvilTier) -> u32 {
    tier.ltc_cap_per_asset()
}

/// Policy error codes returned by zero-trust `render_fx_sdk` guards.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FxPolicyError {
    /// Raw WGSL supplied to deprecated `surface.shader_fill` is disallowed for
    /// portable/visitor player execution; use `surface.wesl_graph` instead.
    RawWgslFillDeprecated = 1,
    /// Caller-supplied output slice is smaller than the retained entry count.
    OutputBufferTooSmall = 2,
}

/// Reason attached to an [`EmissiveResolution`].
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EmissiveDemotionReason {
    /// Requested role was retained without demotion.
    None = 0,
    /// Caller requested or defaulted to `AppearanceOnly`.
    DefaultAppearanceOnly = 1,
    /// Distance-attenuated irradiance proxy was below [`MIN_EMISSIVE_FLUX_LUX`].
    BelowFluxThreshold = 2,
    /// One or more radiometric inputs were non-finite, negative, or zero distance.
    NonFiniteRadiometry = 3,
    /// Per-asset `AnvilTier` LTC slot budget was already exhausted.
    LtcCapExceeded = 4,
}

/// Structured input bundle for [`evaluate_emissive_policy`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmissivePolicyInput {
    pub requested_role: EmissiveRole,
    pub luminance_nits: f64,
    pub area_m2: f64,
    pub distance_m: f64,
    pub tier: AnvilTier,
    pub active_ltc_count: u32,
    pub reduced_motion: bool,
    pub requested_hz: f64,
    pub hz_cap: f64,
}

impl Default for EmissivePolicyInput {
    fn default() -> Self {
        Self {
            requested_role: EmissiveRole::AppearanceOnly,
            luminance_nits: 0.0,
            area_m2: 0.0,
            distance_m: 1.0,
            tier: AnvilTier::H0,
            active_ltc_count: 0,
            reduced_motion: false,
            requested_hz: 0.0,
            hz_cap: HARDING_MAX_HZ,
        }
    }
}

/// Outcome of evaluating emissive role, flux demotion, LTC budget, and strobe Hz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EmissiveResolution {
    pub effective_role: EmissiveRole,
    pub flux_lux: f64,
    pub clamped_hz: f64,
    pub demoted: bool,
    pub hz_clamped: bool,
    pub reason: EmissiveDemotionReason,
}

/// Clamps an emitter modulation frequency under `OUT-05` (`< 3.0 Hz`) and
/// optional `reduced_motion` (`<= 1.0 Hz`). Non-finite or non-positive inputs
/// fail closed to `0.0 Hz`.
#[inline]
fn clamp_strobe_hz(requested_hz: f64, hz_cap: f64, reduced_motion: bool) -> (f64, bool) {
    let mut cap = if hz_cap.is_finite() && hz_cap > 0.0 {
        if hz_cap < HARDING_MAX_HZ {
            hz_cap
        } else {
            HARDING_MAX_HZ
        }
    } else {
        0.0
    };

    if reduced_motion && cap > REDUCED_MOTION_MAX_HZ {
        cap = REDUCED_MOTION_MAX_HZ;
    }

    if !requested_hz.is_finite() || requested_hz <= 0.0 {
        return (0.0, requested_hz != 0.0);
    }

    if requested_hz > cap {
        (cap, true)
    } else {
        (requested_hz, false)
    }
}

/// Evaluates an emissive material request against mandatory default policy,
/// distance-attenuated flux proxy (`luminance_nits * area_m2 / distance_m^2`),
/// `AnvilTier` per-asset LTC cap, `OUT-05` Harding limit, and `reduced_motion`.
pub fn evaluate_emissive_role(
    requested_role: EmissiveRole,
    luminance_nits: f64,
    area_m2: f64,
    distance_m: f64,
    tier: AnvilTier,
    active_ltc_count: u32,
    reduced_motion: bool,
    requested_hz: f64,
    hz_cap: f64,
) -> EmissiveResolution {
    let (clamped_hz, hz_clamped) = clamp_strobe_hz(requested_hz, hz_cap, reduced_motion);

    let inputs_valid = luminance_nits.is_finite()
        && luminance_nits >= 0.0
        && area_m2.is_finite()
        && area_m2 >= 0.0
        && distance_m.is_finite()
        && distance_m > 0.0;

    let (flux_valid, flux_lux) = if inputs_valid {
        let dist_sq = distance_m * distance_m;
        if dist_sq.is_finite() && dist_sq > 0.0 {
            let flux = (luminance_nits * area_m2) / dist_sq;
            if flux.is_finite() {
                (true, flux)
            } else {
                (false, 0.0)
            }
        } else {
            (false, 0.0)
        }
    } else {
        (false, 0.0)
    };

    if requested_role == EmissiveRole::AppearanceOnly {
        return EmissiveResolution {
            effective_role: EmissiveRole::AppearanceOnly,
            flux_lux,
            clamped_hz,
            demoted: false,
            hz_clamped,
            reason: EmissiveDemotionReason::DefaultAppearanceOnly,
        };
    }

    if !flux_valid {
        return EmissiveResolution {
            effective_role: EmissiveRole::AppearanceOnly,
            flux_lux: 0.0,
            clamped_hz,
            demoted: true,
            hz_clamped,
            reason: EmissiveDemotionReason::NonFiniteRadiometry,
        };
    }

    if flux_lux < MIN_EMISSIVE_FLUX_LUX {
        return EmissiveResolution {
            effective_role: EmissiveRole::AppearanceOnly,
            flux_lux,
            clamped_hz,
            demoted: true,
            hz_clamped,
            reason: EmissiveDemotionReason::BelowFluxThreshold,
        };
    }

    if requested_role.uses_ltc_slot() && active_ltc_count >= ltc_cap_per_asset(tier) {
        let fallback = if requested_role == EmissiveRole::FullCoupled && tier >= AnvilTier::H2 {
            EmissiveRole::GiOnly
        } else {
            EmissiveRole::AppearanceOnly
        };
        return EmissiveResolution {
            effective_role: fallback,
            flux_lux,
            clamped_hz,
            demoted: true,
            hz_clamped,
            reason: EmissiveDemotionReason::LtcCapExceeded,
        };
    }

    EmissiveResolution {
        effective_role: requested_role,
        flux_lux,
        clamped_hz,
        demoted: false,
        hz_clamped,
        reason: EmissiveDemotionReason::None,
    }
}

/// Evaluates an [`EmissivePolicyInput`] bundle using [`evaluate_emissive_role`].
#[inline]
pub fn evaluate_emissive_policy(input: &EmissivePolicyInput) -> EmissiveResolution {
    evaluate_emissive_role(
        input.requested_role,
        input.luminance_nits,
        input.area_m2,
        input.distance_m,
        input.tier,
        input.active_ltc_count,
        input.reduced_motion,
        input.requested_hz,
        input.hz_cap,
    )
}

/// Discriminant tag for entries inside a fixed-layout [`EffectSheetEntry`].
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectEntryKind {
    Pass = 0,
    Group = 1,
    Preset = 2,
    ScatterField = 3,
    LookStack = 4,
    LookStyle = 5,
    MotionBlur = 6,
    Bloom = 7,
    LensOptics = 8,
    ColorGrade = 9,
    Tonemap = 10,
    PreviewRig = 11,
    Emissive = 12,
    MaterialSlab = 13,
    MaterialVariant = 14,
    WeslGraph = 15,
}

/// Fixed-size zero-heap entry in an `fx.stylesheet` or `look.stack`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectSheetEntry {
    pub entry_kind: EffectEntryKind,
    pub emissive_role: EmissiveRole,
    pub scope: EffectScope,
    pub iri_hash: u64,
}

impl EffectSheetEntry {
    /// Constructs a new entry with default [`EmissiveRole::AppearanceOnly`].
    #[inline]
    pub const fn new(entry_kind: EffectEntryKind, iri_hash: u64, scope: EffectScope) -> Self {
        Self {
            entry_kind,
            emissive_role: EmissiveRole::AppearanceOnly,
            scope,
            iri_hash,
        }
    }

    /// Returns `true` when this entry represents a `look.preview_rig` by either
    /// kind tag or canonical IRI hash.
    #[inline]
    pub const fn is_preview_rig(&self) -> bool {
        matches!(self.entry_kind, EffectEntryKind::PreviewRig)
            || self.iri_hash == LOOK_PREVIEW_RIG_IRI_HASH
    }
}

/// Deterministically strips every `look.preview_rig` entry when
/// `active_scope == EffectScope::Realm`.
///
/// Writes retained entries into `out` without heap allocation and returns
/// `(kept_count, stripped_count)`. If `out` is smaller than the retained set,
/// writing stops at `out.len()` so `kept_count` always reflects the number of
/// valid elements written to `out`.
pub fn strip_preview_rig_for_scope(
    entries: &[EffectSheetEntry],
    active_scope: EffectScope,
    out: &mut [EffectSheetEntry],
) -> (usize, usize) {
    let strip_rig = active_scope == EffectScope::Realm;
    let mut kept = 0usize;
    let mut stripped = 0usize;

    let mut i = 0usize;
    while i < entries.len() {
        let entry = entries[i];
        if strip_rig && entry.is_preview_rig() {
            stripped += 1;
        } else if kept < out.len() {
            out[kept] = entry;
            kept += 1;
        }
        i += 1;
    }

    (kept, stripped)
}

/// Checked variant of [`strip_preview_rig_for_scope`] that returns
/// `Err(FxPolicyError::OutputBufferTooSmall)` without mutating `out` when `out`
/// cannot hold every retained entry.
pub fn strip_preview_rig_for_scope_checked(
    entries: &[EffectSheetEntry],
    active_scope: EffectScope,
    out: &mut [EffectSheetEntry],
) -> Result<(usize, usize), FxPolicyError> {
    let strip_rig = active_scope == EffectScope::Realm;
    let mut needed = 0usize;
    let mut i = 0usize;
    while i < entries.len() {
        if !(strip_rig && entries[i].is_preview_rig()) {
            needed += 1;
        }
        i += 1;
    }
    if out.len() < needed {
        return Err(FxPolicyError::OutputBufferTooSmall);
    }
    Ok(strip_preview_rig_for_scope(entries, active_scope, out))
}

/// Fail-closed deprecation guard rejecting untrusted raw WGSL fills inside
/// portable visitor-player scope.
#[inline]
pub const fn deprecate_raw_wgsl_fill(source_is_raw_wgsl: bool) -> Result<(), FxPolicyError> {
    if source_is_raw_wgsl {
        Err(FxPolicyError::RawWgslFillDeprecated)
    } else {
        Ok(())
    }
}
