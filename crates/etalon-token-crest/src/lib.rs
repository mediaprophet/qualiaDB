// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` bounded WGSL token-crest validation, `AnvilHwProfile` selection,
//! 64-crest `<= 8 MiB` portfolio budgeting, and frame-time watchdog fallback.

#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "prism-validate")]
mod ir_guard;
pub mod shaders;

pub use shaders::{
    wgsl_template_for_preset, ALL_CREST_WGSL_TEMPLATES, WGSL_CREST_BIOREGIONAL_RIPPLE,
    WGSL_CREST_ESG_CRYSTAL, WGSL_CREST_FISCAL_ESCROW, WGSL_CREST_GUILD_PATRONAGE,
    WGSL_CREST_OPEN_MEDICINE_HELIX, WGSL_CREST_SOFTWARE_RECOUPMENT,
};

use anvil_core::AnvilHwProfile;
use hmc_kit::TIER_B_HMC_CREST_MAX_BYTES;
use qualia_token_media::{
    SemanticTokenCrestRef, MAX_LIPSCHITZ_Q8_8, MAX_WGSL_STEPS_H0, MAX_WGSL_STEPS_H1,
    MAX_WGSL_STEPS_H2, MAX_WGSL_STEPS_H3_H5,
};

pub const PORTFOLIO_MAX_CRESTS: usize = 64;
pub const PORTFOLIO_GPU_MEMORY_BUDGET_BYTES: u32 = 8 * 1024 * 1024;
pub const PORTFOLIO_WATCHDOG_FRAME_US: u32 = 2_000;
pub const PER_CREST_GPU_SCRATCH_BYTES: u32 = 32_768;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CrestWgslError {
    EmptySource,
    ForbiddenKeyword,
    LoopDetectedInIr,
    MissingEntryPoint,
    WgslParseFailed,
    WgslValidationFailed,
    ValidationBackendUnavailable,
    CallGraphCycleOrRecursion,
    TooManyFunctions,
    ExpandedOpBudgetExceeded,
    CallDepthExceeded,
    LipschitzBoundExceeded,
    UnsupportedSdfExpression,
}

/// Aligned with `etalon/crates/etalon-render/src/token_crest.rs::CrestRenderTier`.
#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CrestRenderTier {
    MatteInlineThumb = 0,
    Compact2D = 1,
    StandardParallax = 2,
    ExtendedVolumetric = 3,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CrestWgslProfile {
    pub hw_profile: AnvilHwProfile,
    pub tier: CrestRenderTier,
    pub max_wgsl_steps: u16,
    pub max_lipschitz_q8_8: u16,
    pub enable_volumetric_emf: bool,
    pub enable_subsurface_m64: bool,
    pub per_crest_gpu_budget_bytes: u32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct CrestPortfolioBudget {
    pub crest_count: u16,
    pub total_gpu_bytes: u32,
    pub within_8mib_budget: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MatteStaticThumbFallback {
    pub inline_sdf_thumb_64: [u8; 32],
    pub preset_id: u8,
    pub branch_q: u8,
    pub calm_static_only: bool,
    pub matte_relief_only: bool,
    pub watchdog_triggered: bool,
}

fn parse_ident_slice(b: &[u8], mut i: usize) -> Option<(&[u8], usize)> {
    while i < b.len() && b[i].is_ascii_whitespace() { i += 1; }
    let start = i;
    if i >= b.len() || !(b[i].is_ascii_alphabetic() || b[i] == b'_') { return None; }
    i += 1;
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
    Some((&b[start..i], i))
}

fn parse_u32_lit_bytes(raw: &[u8]) -> Option<u32> {
    let mut s = raw;
    while let Some(&first) = s.first() { if first.is_ascii_whitespace() { s = &s[1..]; } else { break; } }
    while let Some(&last) = s.last() { if last.is_ascii_whitespace() { s = &s[..s.len() - 1]; } else { break; } }
    let digits = s.strip_suffix(b"u")?;
    if digits.is_empty() || !digits.iter().all(|c| c.is_ascii_digit()) { return None; }
    let mut acc = 0u32;
    for &d in digits {
        acc = acc.checked_mul(10)?.checked_add(u32::from(d - b'0'))?;
    }
    Some(acc)
}

fn is_bounded_sphere_trace_for(b: &[u8], after_for: usize) -> Option<usize> {
    let mut j = after_for;
    while j < b.len() && b[j].is_ascii_whitespace() { j += 1; }
    if j >= b.len() || b[j] != b'(' { return None; }
    let open = j;
    let (mut depth, mut close) = (0usize, None);
    while j < b.len() {
        if b[j] == b'(' { depth += 1; }
        else if b[j] == b')' { depth -= 1; if depth == 0 { close = Some(j); break; } }
        j += 1;
    }
    let close = close?;
    let header = &b[open + 1..close];
    let mut parts = header.split(|&c| c == b';');
    let (init, cond, step, None) = (parts.next()?, parts.next()?, parts.next()?, parts.next()) else { return None; };
    let (kw, p) = parse_ident_slice(init, 0)?;
    if kw != b"var" { return None; }
    let (var_name, mut p) = parse_ident_slice(init, p)?;
    while p < init.len() && init[p].is_ascii_whitespace() { p += 1; }
    if init.get(p) != Some(&b':') { return None; }
    let (ty, mut p) = parse_ident_slice(init, p + 1)?;
    if ty != b"u32" { return None; }
    while p < init.len() && init[p].is_ascii_whitespace() { p += 1; }
    if init.get(p) != Some(&b'=') || parse_u32_lit_bytes(&init[p + 1..]) != Some(0) { return None; }
    let (cv, mut p) = parse_ident_slice(cond, 0)?;
    if cv != var_name { return None; }
    while p < cond.len() && cond[p].is_ascii_whitespace() { p += 1; }
    if cond.get(p) != Some(&b'<') { return None; }
    let bound = parse_u32_lit_bytes(&cond[p + 1..])?;
    if bound == 0 || bound > 128 { return None; }
    let (sv, mut p) = parse_ident_slice(step, 0)?;
    if sv != var_name { return None; }
    while p < step.len() && step[p].is_ascii_whitespace() { p += 1; }
    if step.get(p..p + 2) == Some(b"+=") {
        if parse_u32_lit_bytes(&step[p + 2..]) != Some(1) { return None; }
    } else if step.get(p) == Some(&b'=') {
        let (rv, mut p) = parse_ident_slice(step, p + 1)?;
        if rv != var_name { return None; }
        while p < step.len() && step[p].is_ascii_whitespace() { p += 1; }
        if step.get(p) != Some(&b'+') || parse_u32_lit_bytes(&step[p + 1..]) != Some(1) { return None; }
    } else { return None; }
    let mut k = close + 1;
    while k < b.len() && b[k].is_ascii_whitespace() { k += 1; }
    if b.get(k) != Some(&b'{') { return None; }
    Some(close + 1)
}

/// ASCII identifier token scanner skipping `//` and nested `/* ... */` comments, rejecting
/// `while`, `loop`, `continuing`, `discard`, and any `for` header that is not strictly bounded
/// to `0u..N` (`1 <= N <= 128`, step `+ 1u`).
pub fn contains_forbidden_wgsl_keyword(src: &str) -> bool {
    let b = src.as_bytes();
    let (len, mut i, mut block_depth) = (b.len(), 0usize, 0usize);
    while i < len {
        if block_depth > 0 {
            if i + 1 < len && b[i] == b'/' && b[i + 1] == b'*' { block_depth += 1; i += 2; }
            else if i + 1 < len && b[i] == b'*' && b[i + 1] == b'/' { block_depth -= 1; i += 2; }
            else { i += 1; }
        } else if i + 1 < len && b[i] == b'/' && b[i + 1] == b'/' {
            i += 2;
            while i < len && b[i] != b'\n' { i += 1; }
        } else if i + 1 < len && b[i] == b'/' && b[i + 1] == b'*' {
            block_depth = 1; i += 2;
        } else if b[i].is_ascii_alphabetic() || b[i] == b'_' {
            let start = i;
            i += 1;
            while i < len && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
            match &b[start..i] {
                b"while" | b"loop" | b"continuing" | b"discard" => return true,
                b"for" => match is_bounded_sphere_trace_for(b, i) {
                    Some(next) => i = next,
                    None => return true,
                },
                _ => {}
            }
        } else if b[i].is_ascii_alphanumeric() {
            while i < len && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
        } else {
            i += 1;
        }
    }
    block_depth != 0
}

/// Validates a bounded token-crest WGSL shader.
///
/// Uses `prism::valid::Capabilities::empty()`, enforces acyclic call-graph / expanded-op budget
/// and static Lipschitz `K <= 1.0`, and **fails closed** if `prism-validate` is disabled.
pub fn validate_bounded_crest_wgsl(src: &str) -> Result<(), CrestWgslError> {
    if src.trim().is_empty() {
        return Err(CrestWgslError::EmptySource);
    }
    if contains_forbidden_wgsl_keyword(src) {
        return Err(CrestWgslError::ForbiddenKeyword);
    }
    #[cfg(feature = "prism-validate")]
    {
        let module =
            prism::front::wgsl::parse_str(src).map_err(|_| CrestWgslError::WgslParseFailed)?;
        if module.entry_points.is_empty() {
            return Err(CrestWgslError::MissingEntryPoint);
        }
        ir_guard::verify_prism_ir_invariants(&module)?;
        let mut validator = prism::valid::Validator::new(
            prism::valid::ValidationFlags::all(),
            prism::valid::Capabilities::empty(),
        );
        validator.validate(&module).map_err(|_| CrestWgslError::WgslValidationFailed)?;
        Ok(())
    }
    #[cfg(not(feature = "prism-validate"))]
    {
        Err(CrestWgslError::ValidationBackendUnavailable)
    }
}

#[inline]
pub const fn select_wgsl_profile_for_hw(profile: AnvilHwProfile) -> CrestWgslProfile {
    match profile {
        AnvilHwProfile::H0 => CrestWgslProfile {
            hw_profile: profile, tier: CrestRenderTier::MatteInlineThumb,
            max_wgsl_steps: MAX_WGSL_STEPS_H0, max_lipschitz_q8_8: MAX_LIPSCHITZ_Q8_8,
            enable_volumetric_emf: false, enable_subsurface_m64: false, per_crest_gpu_budget_bytes: 32_768,
        },
        AnvilHwProfile::H1 => CrestWgslProfile {
            hw_profile: profile, tier: CrestRenderTier::Compact2D,
            max_wgsl_steps: MAX_WGSL_STEPS_H1, max_lipschitz_q8_8: MAX_LIPSCHITZ_Q8_8,
            enable_volumetric_emf: false, enable_subsurface_m64: false, per_crest_gpu_budget_bytes: 32_768,
        },
        AnvilHwProfile::H2 => CrestWgslProfile {
            hw_profile: profile, tier: CrestRenderTier::StandardParallax,
            max_wgsl_steps: MAX_WGSL_STEPS_H2, max_lipschitz_q8_8: MAX_LIPSCHITZ_Q8_8,
            enable_volumetric_emf: true, enable_subsurface_m64: false, per_crest_gpu_budget_bytes: 65_536,
        },
        AnvilHwProfile::H3 | AnvilHwProfile::H4 | AnvilHwProfile::H5 => CrestWgslProfile {
            hw_profile: profile, tier: CrestRenderTier::ExtendedVolumetric,
            max_wgsl_steps: MAX_WGSL_STEPS_H3_H5, max_lipschitz_q8_8: MAX_LIPSCHITZ_Q8_8,
            enable_volumetric_emf: true,
            enable_subsurface_m64: matches!(profile, AnvilHwProfile::H4 | AnvilHwProfile::H5),
            per_crest_gpu_budget_bytes: 98_304,
        },
    }
}

/// Estimates portfolio GPU memory honestly without clamping oversized containers (`> 65_536 B`).
/// Any container above `TIER_B_HMC_CREST_MAX_BYTES` forces `within_8mib_budget = false`.
pub fn estimate_portfolio_gpu_bytes(
    profile: AnvilHwProfile,
    crest_refs: &[SemanticTokenCrestRef],
) -> CrestPortfolioBudget {
    let _hw = select_wgsl_profile_for_hw(profile);
    let max_tier_bytes = TIER_B_HMC_CREST_MAX_BYTES as u32;
    let mut total: u64 = 0;
    let mut any_over_tier_b = false;
    let mut i = 0usize;
    while i < crest_refs.len() {
        let len = crest_refs[i].container_byte_len;
        if len > max_tier_bytes {
            any_over_tier_b = true;
        }
        let slot_bytes = u64::from(len).saturating_add(u64::from(PER_CREST_GPU_SCRATCH_BYTES));
        total = total.saturating_add(slot_bytes);
        i += 1;
    }
    let count = crest_refs.len().min(u16::MAX as usize) as u16;
    CrestPortfolioBudget {
        crest_count: count,
        total_gpu_bytes: total.min(u64::from(u32::MAX)) as u32,
        within_8mib_budget: !any_over_tier_b
            && crest_refs.len() <= PORTFOLIO_MAX_CRESTS
            && total <= u64::from(PORTFOLIO_GPU_MEMORY_BUDGET_BYTES),
    }
}

#[inline]
pub const fn evaluate_watchdog_fallback(
    crest_ref: &SemanticTokenCrestRef,
    elapsed_frame_us: u32,
) -> Option<MatteStaticThumbFallback> {
    if elapsed_frame_us > PORTFOLIO_WATCHDOG_FRAME_US {
        Some(MatteStaticThumbFallback {
            inline_sdf_thumb_64: crest_ref.inline_sdf_thumb_64,
            preset_id: crest_ref.inline_sdf_thumb_64[0],
            branch_q: crest_ref.active_branch_q,
            calm_static_only: true,
            matte_relief_only: true,
            watchdog_triggered: true,
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qualia_token_media::{
        derive_inline_sdf_thumb, CrestPreset, ACCESS_FLAG_CALM_REDUCED_MOTION,
        CONTAINER_FORMAT_HMC_V1_1,
    };

    #[test]
    fn all_crest_wgsl_templates_validate_loop_free_and_tier_discriminants_aligned() {
        assert_eq!(CrestRenderTier::MatteInlineThumb as u8, 0);
        assert_eq!(CrestRenderTier::Compact2D as u8, 1);
        assert_eq!(CrestRenderTier::StandardParallax as u8, 2);
        assert_eq!(CrestRenderTier::ExtendedVolumetric as u8, 3);
        for (preset, src) in ALL_CREST_WGSL_TEMPLATES {
            assert_eq!(wgsl_template_for_preset(preset), src);
            assert!(!contains_forbidden_wgsl_keyword(src));
            #[cfg(feature = "prism-validate")]
            assert_eq!(validate_bounded_crest_wgsl(src), Ok(()));
            #[cfg(not(feature = "prism-validate"))]
            assert_eq!(
                validate_bounded_crest_wgsl(src),
                Err(CrestWgslError::ValidationBackendUnavailable)
            );
        }
    }

    #[test]
    fn rejects_forbidden_loops_recursion_and_steep_lipschitz() {
        assert_eq!(validate_bounded_crest_wgsl("for(var i=0;i<9;i++){}"), Err(CrestWgslError::ForbiddenKeyword));
        assert_eq!(validate_bounded_crest_wgsl("loop\n{}"), Err(CrestWgslError::ForbiddenKeyword));
        assert_eq!(validate_bounded_crest_wgsl("discard;"), Err(CrestWgslError::ForbiddenKeyword));
        assert!(!contains_forbidden_wgsl_keyword("// for loop while continuing discard\nlet for_each = 1u;"));
        #[cfg(feature = "prism-validate")]
        {
            let rec = "fn a(x:f32)->f32{return a(x);} @fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return vec4<f32>(a(uv.x));}";
            assert!(matches!(
                validate_bounded_crest_wgsl(rec),
                Err(CrestWgslError::WgslParseFailed | CrestWgslError::CallGraphCycleOrRecursion)
            ));
            let base = "fn b(x:f32)->f32{return x;} fn a(x:f32)->f32{return b(x);} @fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return vec4<f32>(a(uv.x));}";
            let mut module = prism::front::wgsl::parse_str(base).expect("parse base");
            let a_handle = module
                .functions
                .iter()
                .find(|(_, f)| f.name.as_deref() == Some("a"))
                .map(|(h, _)| h)
                .expect("fn a");
            for stmt in module.functions[a_handle].body.iter_mut() {
                if let prism::Statement::Call { function, .. } = stmt {
                    *function = a_handle;
                }
            }
            assert_eq!(
                ir_guard::verify_prism_ir_invariants(&module),
                Err(CrestWgslError::CallGraphCycleOrRecursion)
            );
            let steep = "fn sdf_bad(p:vec3<f32>)->f32{return abs(p.x)*2.5-0.5;} @fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return vec4<f32>(sdf_bad(vec3<f32>(uv,0.0)));}";
            assert_eq!(validate_bounded_crest_wgsl(steep), Err(CrestWgslError::LipschitzBoundExceeded));
            let l1_steep = "fn sdf_l1(p:vec3<f32>)->f32{return abs(p.x)+abs(p.y)-0.5;} @fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return vec4<f32>(sdf_l1(vec3<f32>(uv,0.0)));}";
            assert_eq!(validate_bounded_crest_wgsl(l1_steep), Err(CrestWgslError::LipschitzBoundExceeded));
            // Red-team bypasses: rename, Compose, Mix varying t, Swizzle p.xxxx, Splat, Select, unknown expr.
            let renamed = "fn dist(p:vec3<f32>)->f32{return abs(p.x)*2.5-0.5;} @fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return vec4<f32>(dist(vec3<f32>(uv,0.0)));}";
            assert_eq!(validate_bounded_crest_wgsl(renamed), Err(CrestWgslError::LipschitzBoundExceeded));
            let compose = "fn dist(p:vec3<f32>)->f32{return length(vec3<f32>(p.x*100.0,0.0,0.0));} @fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return vec4<f32>(dist(vec3<f32>(uv,0.0)));}";
            assert_eq!(validate_bounded_crest_wgsl(compose), Err(CrestWgslError::LipschitzBoundExceeded));
            let mix_var = "fn dist(p:vec3<f32>)->f32{return mix(0.0,100.0,p.x);} @fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return vec4<f32>(dist(vec3<f32>(uv,0.0)));}";
            assert_eq!(validate_bounded_crest_wgsl(mix_var), Err(CrestWgslError::LipschitzBoundExceeded));
            let swiz = "fn dist(p:vec3<f32>)->f32{return length(p.xxxx);} @fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return vec4<f32>(dist(vec3<f32>(uv,0.0)));}";
            assert_eq!(validate_bounded_crest_wgsl(swiz), Err(CrestWgslError::LipschitzBoundExceeded));
            let splat_b = "fn dist(p:vec3<f32>)->f32{return length(vec3<f32>(p.x));} @fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return vec4<f32>(dist(vec3<f32>(uv,0.0)));}";
            assert_eq!(validate_bounded_crest_wgsl(splat_b), Err(CrestWgslError::LipschitzBoundExceeded));
            let sel_var = "fn dist(p:vec3<f32>)->f32{return select(0.0,100.0,p.x>0.0);} @fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return vec4<f32>(dist(vec3<f32>(uv,0.0)));}";
            assert_eq!(validate_bounded_crest_wgsl(sel_var), Err(CrestWgslError::LipschitzBoundExceeded));
            let unsup = "fn dist(p:vec3<f32>)->f32{return fract(p.x);} @fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{return vec4<f32>(dist(vec3<f32>(uv,0.0)));}";
            assert_eq!(validate_bounded_crest_wgsl(unsup), Err(CrestWgslError::UnsupportedSdfExpression));
        }
        assert!(contains_forbidden_wgsl_keyword("for (var i: u32 = 0u; i < 129u; i = i + 1u) {}"));
        assert!(!contains_forbidden_wgsl_keyword("for (var i: u32 = 0u; i < 128u; i = i + 1u) {}"));
    }

    #[test]
    fn hw_step_caps_honest_budget_and_watchdog_fallback() {
        assert_eq!(select_wgsl_profile_for_hw(AnvilHwProfile::H0).max_wgsl_steps, 1);
        assert_eq!(select_wgsl_profile_for_hw(AnvilHwProfile::H1).max_wgsl_steps, 24);
        assert_eq!(select_wgsl_profile_for_hw(AnvilHwProfile::H2).max_wgsl_steps, 64);
        assert_eq!(select_wgsl_profile_for_hw(AnvilHwProfile::H3).max_wgsl_steps, 128);
        assert_eq!(select_wgsl_profile_for_hw(AnvilHwProfile::H5).max_wgsl_steps, 128);
        let qhash = CrestPreset::OpenMedicineHelix.ontology_qhash();
        let sample = SemanticTokenCrestRef {
            token_ontology_qhash: qhash, crest_container_blake3: [0x22; 32],
            inline_sdf_thumb_64: derive_inline_sdf_thumb(CrestPreset::OpenMedicineHelix, qhash, 0),
            container_byte_len: 65_536, container_format: CONTAINER_FORMAT_HMC_V1_1,
            active_branch_q: 0, hardware_min_profile: 2,
            accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION, qdnf_locator_hint: 5, reserved_pad: 0,
        };
        let portfolio = [sample; PORTFOLIO_MAX_CRESTS];
        for hw in [AnvilHwProfile::H0, AnvilHwProfile::H2, AnvilHwProfile::H5] {
            let est = estimate_portfolio_gpu_bytes(hw, &portfolio);
            assert_eq!(est.crest_count, 64);
            assert_eq!(est.total_gpu_bytes, 64 * (65_536 + PER_CREST_GPU_SCRATCH_BYTES));
            assert!(est.within_8mib_budget);
        }
        let oversized = SemanticTokenCrestRef { container_byte_len: 65_537, ..sample };
        let honest = estimate_portfolio_gpu_bytes(AnvilHwProfile::H0, &[oversized]);
        assert!(!honest.within_8mib_budget);
        assert_eq!(honest.total_gpu_bytes, 65_537 + PER_CREST_GPU_SCRATCH_BYTES);
        assert!(evaluate_watchdog_fallback(&sample, 1_900).is_none());
        let fb = evaluate_watchdog_fallback(&sample, 2_150).expect("watchdog fallback");
        assert!(fb.watchdog_triggered && fb.calm_static_only && fb.matte_relief_only);
        assert_eq!(fb.preset_id, CrestPreset::OpenMedicineHelix.as_u8());
    }
}
