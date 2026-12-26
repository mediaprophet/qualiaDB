// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! `#![no_std]` bounded WGSL token-crest validation, `AnvilHwProfile` selection,
//! 64-crest `<= 8 MiB` portfolio budgeting, and frame-time watchdog fallback.

#![no_std]
#![forbid(unsafe_code)]

use anvil_core::AnvilHwProfile;
use hmc_kit::TIER_B_HMC_CREST_MAX_BYTES;
use qualia_token_media::{
    CrestPreset, SemanticTokenCrestRef, MAX_LIPSCHITZ_Q8_8, MAX_WGSL_STEPS_H0,
    MAX_WGSL_STEPS_H1_H3, MAX_WGSL_STEPS_H4_H5,
};

pub const PORTFOLIO_MAX_CRESTS: usize = 64;
pub const PORTFOLIO_GPU_MEMORY_BUDGET_BYTES: u32 = 8 * 1024 * 1024;
pub const PORTFOLIO_WATCHDOG_FRAME_US: u32 = 2_000;
pub const PER_CREST_GPU_SCRATCH_BYTES: u32 = 32_768;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CrestWgslError {
    EmptySource, ForbiddenKeyword, LoopDetectedInIr,
    MissingEntryPoint, WgslParseFailed, WgslValidationFailed,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum CrestRenderTier { Compact2D = 0, StandardParallax = 1, ExtendedVolumetric = 2 }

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

pub const WGSL_CREST_SOFTWARE_RECOUPMENT: &str = concat!(
    "struct CrestUniforms{time_sec:f32,branch_q:u32,calm_reduced_motion:u32,max_steps:u32,iridescence_weight:f32,tilt_x:f32,tilt_y:f32,anchor_seed:u32};",
    "@group(0)@binding(0)var<uniform> u:CrestUniforms;",
    "fn emf(ph:f32)->vec3<f32>{return vec3<f32>(0.5)+vec3<f32>(0.5)*cos(vec3<f32>(ph)+vec3<f32>(0.0,2.0944,4.1888));}",
    "fn osc(t:f32,q:u32,c:u32)->f32{if(c!=0u){return 0.0;}return exp(-0.15*fract(t))*cos(select(1.8,0.8,q>0u)*t);}",
    "@fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{let p=uv*2.0-vec2<f32>(1.0,1.0);let o=osc(u.time_sec,u.branch_q,u.calm_reduced_motion);",
    "let d=abs(length(p)-0.60)-0.09;let m=1.0-smoothstep(-0.02,0.02,d);let matte=select(1.0,0.2,u.branch_q>=2u);",
    "let col=vec3<f32>(0.18,0.44,0.62)+emf(atan2(p.y,p.x)*2.0+o+u.tilt_x+f32(u.anchor_seed&15u)*0.02)*u.iridescence_weight*matte*0.4;return vec4<f32>(col*m,m);}"
);

pub const WGSL_CREST_ESG_CRYSTAL: &str = concat!(
    "struct CrestUniforms{time_sec:f32,branch_q:u32,calm_reduced_motion:u32,max_steps:u32,iridescence_weight:f32,tilt_x:f32,tilt_y:f32,anchor_seed:u32};",
    "@group(0)@binding(0)var<uniform> u:CrestUniforms;",
    "fn emf(ph:f32)->vec3<f32>{return vec3<f32>(0.5)+vec3<f32>(0.5)*cos(vec3<f32>(ph)+vec3<f32>(0.0,2.0944,4.1888));}",
    "fn osc(t:f32,q:u32,c:u32)->f32{if(c!=0u){return 0.0;}return exp(-0.18*fract(t))*cos(select(1.5,0.6,q>0u)*t);}",
    "@fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{let p=uv*2.0-vec2<f32>(1.0,1.0);let o=osc(u.time_sec,u.branch_q,u.calm_reduced_motion);",
    "let d=(abs(p.x)+abs(p.y))*0.7071-0.58;let m=1.0-smoothstep(-0.02,0.02,d);let matte=select(1.0,0.12,u.branch_q>=2u);",
    "let col=vec3<f32>(0.15,0.55,0.42)+emf((p.x-p.y)*3.0+o+u.tilt_y+f32(u.anchor_seed&15u)*0.02)*u.iridescence_weight*matte*0.45;return vec4<f32>(col*m,m);}"
);

pub const WGSL_CREST_BIOREGIONAL_RIPPLE: &str = concat!(
    "struct CrestUniforms{time_sec:f32,branch_q:u32,calm_reduced_motion:u32,max_steps:u32,iridescence_weight:f32,tilt_x:f32,tilt_y:f32,anchor_seed:u32};",
    "@group(0)@binding(0)var<uniform> u:CrestUniforms;",
    "fn emf(ph:f32)->vec3<f32>{return vec3<f32>(0.5)+vec3<f32>(0.5)*cos(vec3<f32>(ph)+vec3<f32>(0.0,2.0944,4.1888));}",
    "fn osc(t:f32,q:u32,c:u32)->f32{if(c!=0u){return 0.0;}return exp(-0.12*fract(t))*cos(select(1.2,0.5,q>0u)*t);}",
    "@fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{let p=uv*2.0-vec2<f32>(1.0,1.0);let o=osc(u.time_sec,u.branch_q,u.calm_reduced_motion);",
    "let r=length(p);let d=min(abs(r-0.36)-0.04,abs(r-0.66)-0.04);let m=1.0-smoothstep(-0.02,0.02,d);let matte=select(1.0,0.18,u.branch_q>=2u);",
    "let col=vec3<f32>(0.12,0.48,0.52)+emf(r*6.0+o+u.tilt_x+f32(u.anchor_seed&15u)*0.02)*u.iridescence_weight*matte*0.4;return vec4<f32>(col*m,m);}"
);

pub const WGSL_CREST_FISCAL_ESCROW: &str = concat!(
    "struct CrestUniforms{time_sec:f32,branch_q:u32,calm_reduced_motion:u32,max_steps:u32,iridescence_weight:f32,tilt_x:f32,tilt_y:f32,anchor_seed:u32};",
    "@group(0)@binding(0)var<uniform> u:CrestUniforms;",
    "fn emf(ph:f32)->vec3<f32>{return vec3<f32>(0.5)+vec3<f32>(0.5)*cos(vec3<f32>(ph)+vec3<f32>(0.0,2.0944,4.1888));}",
    "fn osc(t:f32,q:u32,c:u32)->f32{if(c!=0u){return 0.0;}return exp(-0.20*fract(t))*cos(select(1.1,0.4,q>0u)*t);}",
    "@fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{let p=uv*2.0-vec2<f32>(1.0,1.0);let o=osc(u.time_sec,u.branch_q,u.calm_reduced_motion);",
    "let d=abs(max(abs(p.x)-0.52,abs(p.y)-0.52))-0.05;let m=1.0-smoothstep(-0.02,0.02,d);let matte=select(1.0,0.15,u.branch_q>=2u);",
    "let col=vec3<f32>(0.46,0.38,0.18)+emf((p.x+p.y)*2.5+o+u.tilt_y+f32(u.anchor_seed&15u)*0.02)*u.iridescence_weight*matte*0.35;return vec4<f32>(col*m,m);}"
);

/// `PATCH-VOL3` SDG-3 Open-Medicine double-helix SDF crest with `Q42EMF64` sheen and `Anchor128` ring.
pub const WGSL_CREST_OPEN_MEDICINE_HELIX: &str = concat!(
    "struct CrestUniforms{time_sec:f32,branch_q:u32,calm_reduced_motion:u32,max_steps:u32,iridescence_weight:f32,tilt_x:f32,tilt_y:f32,anchor_seed:u32};",
    "@group(0)@binding(0)var<uniform> u:CrestUniforms;",
    "fn emf(ph:f32)->vec3<f32>{return vec3<f32>(0.5)+vec3<f32>(0.5)*cos(vec3<f32>(ph)+vec3<f32>(0.0,2.0944,4.1888));}",
    "fn osc(t:f32,q:u32,c:u32)->f32{if(c!=0u){return 0.0;}return exp(-0.15*fract(t))*cos(select(1.6,0.75,q>0u)*t);}",
    "@fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{let p=uv*2.0-vec2<f32>(1.0,1.0);let o=osc(u.time_sec,u.branch_q,u.calm_reduced_motion);",
    "let sx=0.16*sin(p.y*4.5+o);let helix=max(min(abs(p.x-sx)*0.78-0.05,abs(p.x+sx)*0.78-0.05),abs(p.y)-0.62);let ring=abs(length(p)-0.78)-0.04;",
    "let m=1.0-smoothstep(-0.02,0.02,min(helix,ring));let matte=select(1.0,0.12,u.branch_q>=2u);",
    "let col=vec3<f32>(0.10,0.52,0.68)+emf(p.y*3.2+o+u.tilt_x+u.tilt_y+f32(u.anchor_seed&15u)*0.02)*u.iridescence_weight*matte*0.48;return vec4<f32>(col*m,m);}"
);

/// `WP-22` Multi-Guild PoUW patronage crest with six-sector harmonic ring and `Q42EMF64` sheen.
pub const WGSL_CREST_GUILD_PATRONAGE: &str = concat!(
    "struct CrestUniforms{time_sec:f32,branch_q:u32,calm_reduced_motion:u32,max_steps:u32,iridescence_weight:f32,tilt_x:f32,tilt_y:f32,anchor_seed:u32};",
    "@group(0)@binding(0)var<uniform> u:CrestUniforms;",
    "fn emf(ph:f32)->vec3<f32>{return vec3<f32>(0.5)+vec3<f32>(0.5)*cos(vec3<f32>(ph)+vec3<f32>(0.0,2.0944,4.1888));}",
    "fn osc(t:f32,q:u32,c:u32)->f32{if(c!=0u){return 0.0;}return exp(-0.14*fract(t))*cos(select(1.4,0.65,q>0u)*t);}",
    "@fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{let p=uv*2.0-vec2<f32>(1.0,1.0);let o=osc(u.time_sec,u.branch_q,u.calm_reduced_motion);",
    "let hex=max(abs(p.x)*0.866+abs(p.y)*0.5,abs(p.y))-0.64;let d=min(abs(hex)-0.045,abs(length(p)-0.28)-0.04);let m=1.0-smoothstep(-0.02,0.02,d);",
    "let matte=select(1.0,0.16,u.branch_q>=2u);let col=vec3<f32>(0.24,0.46,0.54)+emf(atan2(p.y,p.x)*6.0+o+u.tilt_x+f32(u.anchor_seed&15u)*0.02)*u.iridescence_weight*matte*0.42;",
    "return vec4<f32>(col*m,m);}"
);

pub const ALL_CREST_WGSL_TEMPLATES: [(CrestPreset, &str); 6] = [
    (CrestPreset::SoftwareRecoupmentMedallion, WGSL_CREST_SOFTWARE_RECOUPMENT),
    (CrestPreset::EsgContributionCrystal, WGSL_CREST_ESG_CRYSTAL),
    (CrestPreset::BioregionalStewardshipRipple, WGSL_CREST_BIOREGIONAL_RIPPLE),
    (CrestPreset::FiscalEscrowSeal, WGSL_CREST_FISCAL_ESCROW),
    (CrestPreset::OpenMedicineHelix, WGSL_CREST_OPEN_MEDICINE_HELIX),
    (CrestPreset::GuildPatronageEmblem, WGSL_CREST_GUILD_PATRONAGE),
];

#[inline]
pub const fn wgsl_template_for_preset(preset: CrestPreset) -> &'static str {
    match preset {
        CrestPreset::SoftwareRecoupmentMedallion => WGSL_CREST_SOFTWARE_RECOUPMENT,
        CrestPreset::EsgContributionCrystal => WGSL_CREST_ESG_CRYSTAL,
        CrestPreset::BioregionalStewardshipRipple => WGSL_CREST_BIOREGIONAL_RIPPLE,
        CrestPreset::FiscalEscrowSeal => WGSL_CREST_FISCAL_ESCROW,
        CrestPreset::OpenMedicineHelix => WGSL_CREST_OPEN_MEDICINE_HELIX,
        CrestPreset::GuildPatronageEmblem => WGSL_CREST_GUILD_PATRONAGE,
    }
}

/// ASCII identifier token scanner skipping `//` and `/* ... */` comments,
/// rejecting `for`, `while`, `loop`, `continuing`, and `discard`.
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
            if matches!(&b[start..i], b"for" | b"while" | b"loop" | b"continuing" | b"discard") { return true; }
        } else if b[i].is_ascii_alphanumeric() {
            while i < len && (b[i].is_ascii_alphanumeric() || b[i] == b'_') { i += 1; }
        } else { i += 1; }
    }
    false
}

#[cfg(feature = "naga-validate")]
fn block_has_loop(block: &naga::Block) -> bool {
    for stmt in block.iter() {
        let hit = match stmt {
            naga::Statement::Loop { .. } => true,
            naga::Statement::Block(inner) => block_has_loop(inner),
            naga::Statement::If { accept, reject, .. } => block_has_loop(accept) || block_has_loop(reject),
            naga::Statement::Switch { cases, .. } => cases.iter().any(|c| block_has_loop(&c.body)),
            _ => false,
        };
        if hit { return true; }
    }
    false
}

pub fn validate_bounded_crest_wgsl(src: &str) -> Result<(), CrestWgslError> {
    if src.trim().is_empty() {
        return Err(CrestWgslError::EmptySource);
    }
    if contains_forbidden_wgsl_keyword(src) {
        return Err(CrestWgslError::ForbiddenKeyword);
    }
    #[cfg(feature = "naga-validate")]
    {
        let module =
            naga::front::wgsl::parse_str(src).map_err(|_| CrestWgslError::WgslParseFailed)?;
        if module.entry_points.is_empty() {
            return Err(CrestWgslError::MissingEntryPoint);
        }
        if module.functions.iter().any(|(_, f)| block_has_loop(&f.body))
            || module.entry_points.iter().any(|ep| block_has_loop(&ep.function.body))
        {
            return Err(CrestWgslError::LoopDetectedInIr);
        }
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        validator.validate(&module).map_err(|_| CrestWgslError::WgslValidationFailed)?;
    }
    Ok(())
}

#[inline]
pub const fn select_wgsl_profile_for_hw(profile: AnvilHwProfile) -> CrestWgslProfile {
    match profile {
        AnvilHwProfile::H0 | AnvilHwProfile::H1 => CrestWgslProfile {
            hw_profile: profile, tier: CrestRenderTier::Compact2D,
            max_wgsl_steps: MAX_WGSL_STEPS_H0, max_lipschitz_q8_8: MAX_LIPSCHITZ_Q8_8,
            enable_volumetric_emf: false, enable_subsurface_m64: false, per_crest_gpu_budget_bytes: 32_768,
        },
        AnvilHwProfile::H2 | AnvilHwProfile::H3 => CrestWgslProfile {
            hw_profile: profile, tier: CrestRenderTier::StandardParallax,
            max_wgsl_steps: MAX_WGSL_STEPS_H1_H3, max_lipschitz_q8_8: MAX_LIPSCHITZ_Q8_8,
            enable_volumetric_emf: true, enable_subsurface_m64: false, per_crest_gpu_budget_bytes: 65_536,
        },
        AnvilHwProfile::H4 | AnvilHwProfile::H5 => CrestWgslProfile {
            hw_profile: profile, tier: CrestRenderTier::ExtendedVolumetric,
            max_wgsl_steps: MAX_WGSL_STEPS_H4_H5, max_lipschitz_q8_8: MAX_LIPSCHITZ_Q8_8,
            enable_volumetric_emf: true, enable_subsurface_m64: true, per_crest_gpu_budget_bytes: 98_304,
        },
    }
}

pub fn estimate_portfolio_gpu_bytes(
    profile: AnvilHwProfile,
    crest_refs: &[SemanticTokenCrestRef],
) -> CrestPortfolioBudget {
    let hw = select_wgsl_profile_for_hw(profile);
    let max_tier_bytes = TIER_B_HMC_CREST_MAX_BYTES as u32;
    let slot_cap = hw.per_crest_gpu_budget_bytes.saturating_add(PER_CREST_GPU_SCRATCH_BYTES);
    let (mut total, mut i) = (0u32, 0usize);
    while i < crest_refs.len() {
        let clamped = crest_refs[i].container_byte_len.min(max_tier_bytes);
        let slot_bytes = clamped.saturating_add(PER_CREST_GPU_SCRATCH_BYTES).min(slot_cap);
        total = total.saturating_add(slot_bytes);
        i += 1;
    }
    let count = crest_refs.len().min(u16::MAX as usize) as u16;
    CrestPortfolioBudget {
        crest_count: count,
        total_gpu_bytes: total,
        within_8mib_budget: crest_refs.len() <= PORTFOLIO_MAX_CRESTS
            && total <= PORTFOLIO_GPU_MEMORY_BUDGET_BYTES,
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
        derive_inline_sdf_thumb, ACCESS_FLAG_CALM_REDUCED_MOTION, CONTAINER_FORMAT_HMC_V1_1,
    };

    #[test]
    fn all_crest_wgsl_templates_validate_loop_free() {
        for (preset, src) in ALL_CREST_WGSL_TEMPLATES {
            assert_eq!(wgsl_template_for_preset(preset), src);
            assert!(!contains_forbidden_wgsl_keyword(src));
            assert_eq!(validate_bounded_crest_wgsl(src), Ok(()));
        }
    }

    #[test]
    fn rejects_forbidden_wgsl_loops_and_discard() {
        assert_eq!(validate_bounded_crest_wgsl("for(var i=0;i<9;i++){}"), Err(CrestWgslError::ForbiddenKeyword));
        assert_eq!(validate_bounded_crest_wgsl("loop\n{}"), Err(CrestWgslError::ForbiddenKeyword));
        assert_eq!(validate_bounded_crest_wgsl("discard;"), Err(CrestWgslError::ForbiddenKeyword));
        assert!(!contains_forbidden_wgsl_keyword("// for loop while continuing discard\nlet for_each = 1u;"));
    }

    #[test]
    fn hw_step_caps_portfolio_budget_and_watchdog_fallback() {
        assert_eq!(select_wgsl_profile_for_hw(AnvilHwProfile::H0).max_wgsl_steps, 24);
        assert_eq!(select_wgsl_profile_for_hw(AnvilHwProfile::H2).max_wgsl_steps, 64);
        assert_eq!(select_wgsl_profile_for_hw(AnvilHwProfile::H5).max_wgsl_steps, 128);
        let qhash = CrestPreset::OpenMedicineHelix.ontology_qhash();
        let sample = SemanticTokenCrestRef {
            token_ontology_qhash: qhash, crest_container_blake3: [0x22; 32],
            inline_sdf_thumb_64: derive_inline_sdf_thumb(CrestPreset::OpenMedicineHelix, qhash, 0),
            container_byte_len: 65_536, container_format: CONTAINER_FORMAT_HMC_V1_1,
            active_branch_q: 0, hardware_min_profile: 0,
            accessibility_flags: ACCESS_FLAG_CALM_REDUCED_MOTION, qdnf_locator_hint: 5, reserved_pad: 0,
        };
        let portfolio = [sample; PORTFOLIO_MAX_CRESTS];
        for hw in [AnvilHwProfile::H0, AnvilHwProfile::H2, AnvilHwProfile::H5] {
            let est = estimate_portfolio_gpu_bytes(hw, &portfolio);
            assert_eq!(est.crest_count, 64);
            assert!(est.total_gpu_bytes < PORTFOLIO_GPU_MEMORY_BUDGET_BYTES);
            assert!(est.within_8mib_budget);
        }
        assert!(evaluate_watchdog_fallback(&sample, 1_900).is_none());
        let fb = evaluate_watchdog_fallback(&sample, 2_150).expect("watchdog fallback");
        assert!(fb.watchdog_triggered && fb.calm_static_only && fb.matte_relief_only);
        assert_eq!(fb.inline_sdf_thumb_64, sample.inline_sdf_thumb_64);
        assert_eq!(fb.preset_id, CrestPreset::OpenMedicineHelix.as_u8());
    }
}
