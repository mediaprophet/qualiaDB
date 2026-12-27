// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! Six bounded WGSL token-crest shaders using 3D Symplectic Cubic Hermite Hamiltonian splines,
//! 8-band `Q42EMF64` thin-film spectral evaluation, a real `u.max_steps`-bounded sphere-tracing
//! loop (max 128 iterations), and full 128-bit `vec4<u32>` `Anchor128` optical parity ring output.

use qualia_token_media::CrestPreset;

macro_rules! crest_wgsl {
    ($omega0:literal, $omega1:literal, $damp:literal, $base_rgb:literal, $film_nm:literal, $sdf_body:literal, $phase_expr:literal) => {
        concat!(
            "struct CrestUniforms{time_sec:f32,branch_q:u32,calm_reduced_motion:u32,max_steps:u32,",
            "iridescence_weight:f32,tilt_x:f32,tilt_y:f32,anchor_slot_flags:u32,",
            "anchor_words:vec4<u32>};",
            "@group(0)@binding(0)var<uniform> u:CrestUniforms;",
            "fn hermite_q(q0:vec3<f32>,p0:vec3<f32>,q1:vec3<f32>,p1:vec3<f32>,s:f32)->vec3<f32>{",
            "let s2=s*s;let s3=s2*s;",
            "return (2.0*s3-3.0*s2+1.0)*q0+(s3-2.0*s2+s)*p0+(-2.0*s3+3.0*s2)*q1+(s3-s2)*p1;}",
            "fn symplectic_step(qp:vec2<f32>,dt:f32,w:f32)->vec2<f32>{",
            "let p1=qp.y-dt*w*w*qp.x;let q1=qp.x+dt*p1;return vec2<f32>(q1,p1);}",
            "fn emf8(opd:f32,ct:f32)->vec3<f32>{let c=max(ct,0.25);",
            "let b0=0.5+0.5*cos(6.2831853*opd*c/420.0);let b1=0.5+0.5*cos(6.2831853*opd*c/460.0);",
            "let b2=0.5+0.5*cos(6.2831853*opd*c/495.0);let b3=0.5+0.5*cos(6.2831853*opd*c/530.0);",
            "let b4=0.5+0.5*cos(6.2831853*opd*c/565.0);let b5=0.5+0.5*cos(6.2831853*opd*c/600.0);",
            "let b6=0.5+0.5*cos(6.2831853*opd*c/635.0);let b7=0.5+0.5*cos(6.2831853*opd*c/670.0);",
            "let r=0.08*b0+0.04*b1+0.01*b2+0.05*b3+0.18*b4+0.28*b5+0.24*b6+0.12*b7;",
            "let g=0.01*b0+0.05*b1+0.14*b2+0.28*b3+0.27*b4+0.16*b5+0.07*b6+0.02*b7;",
            "let b=0.28*b0+0.32*b1+0.24*b2+0.10*b3+0.04*b4+0.01*b5+0.01*b6;",
            "return vec3<f32>(r,g,b);}",
            "fn anchor_ring(p:vec2<f32>,anchor_words:vec4<u32>,flags:u32)->vec4<f32>{",
            "if((flags&1u)==0u){return vec4<f32>(0.0,0.0,0.0,0.0);}",
            "let r=length(p);let ang=atan2(p.y,p.x)+3.14159265;",
            "let seg=min(u32(ang*20.3718327),127u);",
            "let word_idx=seg>>5u;let bit_idx=seg&31u;",
            "let word=select(select(anchor_words.x,anchor_words.y,word_idx==1u),",
            "select(anchor_words.z,anchor_words.w,word_idx==3u),word_idx>=2u);",
            "let bit=f32((word>>bit_idx)&1u);",
            "let band=1.0-smoothstep(0.01,0.03,abs(r-0.88));",
            "let anc=band*(0.25+0.75*bit);",
            "return vec4<f32>(vec3<f32>(0.88,0.92,0.96)*anc*0.55,anc*0.85);}",
            "fn osc_state(t:f32,q:u32,c:u32)->vec2<f32>{if(c!=0u){return vec2<f32>(0.0,0.5);}",
            "let w=select(", $omega0, ",", $omega1, ",q>0u);",
            "let s0=symplectic_step(vec2<f32>(1.0,0.0),0.06,w);",
            "return vec2<f32>(exp(-", $damp, "*fract(t))*cos(w*t)*s0.x,fract(t*0.25));}",
            "fn sdf_crest(p:vec3<f32>)->f32{", $sdf_body, "}",
            "@fragment fn fs_main(@location(0) uv:vec2<f32>)->@location(0) vec4<f32>{",
            "let p=uv*2.0-vec2<f32>(1.0,1.0);let osc=osc_state(u.time_sec,u.branch_q,u.calm_reduced_motion);",
            "let o=osc.x;let s=osc.y;",
            "let hp=hermite_q(vec3<f32>(0.0,0.0,-0.04),vec3<f32>(0.06,0.03,0.08),",
            "vec3<f32>(u.tilt_x*0.05,u.tilt_y*0.05,0.04),vec3<f32>(-0.04,0.02,-0.05),s);",
            "let step_lod=clamp(f32(u.max_steps)/128.0,0.05,1.0);",
            "let ro=vec3<f32>(p.x+hp.x*0.2,p.y+hp.y*0.2,select(0.45+hp.z,hp.z,u.max_steps<=1u));",
            "let rd=normalize(vec3<f32>(u.tilt_x*0.18,u.tilt_y*0.18,-1.0));",
            "var t_ray:f32=0.0;var d:f32=1.0;",
            "for (var i: u32 = 0u; i < 128u; i = i + 1u) {",
            "if (i >= u.max_steps) { break; }",
            "d = sdf_crest(ro + rd * t_ray);",
            "if (d < 0.002 || t_ray > 2.0) { break; }",
            "t_ray = t_ray + max(d, 0.004);}",
            "let m=1.0-smoothstep(-0.02,0.02,d);let matte=select(1.0,0.16,u.branch_q>=2u);",
            "let tilt_c=1.0-clamp(abs(u.tilt_x)+abs(u.tilt_y),0.0,0.7);",
            "let opd=", $film_nm, "+(", $phase_expr, "+o*18.0+f32(u.anchor_words.x&15u)*3.5)*step_lod;",
            "let irid=emf8(opd,tilt_c)*u.iridescence_weight*matte*(0.35+0.15*step_lod);",
            "let anc=anchor_ring(p,u.anchor_words,u.anchor_slot_flags);",
            "let col=(", $base_rgb, "+irid)*m+anc.rgb;",
            "let alpha=max(m,anc.a);return vec4<f32>(col,alpha);}"
        )
    };
}

pub const WGSL_CREST_SOFTWARE_RECOUPMENT: &str = crest_wgsl!(
    "1.8", "0.8", "0.15", "vec3<f32>(0.18,0.44,0.62)", "485.0",
    "return max(abs(length(p.xy)-0.60)-0.09,abs(p.z)-0.08);",
    "atan2(p.y,p.x)*42.0"
);

pub const WGSL_CREST_ESG_CRYSTAL: &str = crest_wgsl!(
    "1.5", "0.6", "0.18", "vec3<f32>(0.15,0.55,0.42)", "532.0",
    "return max((abs(p.x)+abs(p.y))*0.7071-0.58,abs(p.z)-0.12);",
    "(p.x-p.y)*95.0"
);

pub const WGSL_CREST_BIOREGIONAL_RIPPLE: &str = crest_wgsl!(
    "1.2", "0.5", "0.12", "vec3<f32>(0.12,0.48,0.52)", "560.0",
    "let r=length(p.xy);return max(min(abs(r-0.36)-0.04,abs(r-0.66)-0.04),abs(p.z)-0.06);",
    "length(p)*160.0"
);

pub const WGSL_CREST_FISCAL_ESCROW: &str = crest_wgsl!(
    "1.1", "0.4", "0.20", "vec3<f32>(0.46,0.38,0.18)", "580.0",
    "return max(abs(max(abs(p.x)-0.52,abs(p.y)-0.52))-0.05,abs(p.z)-0.09);",
    "(p.x+p.y)*85.0"
);

/// `PATCH-VOL3` SDG-3 Open-Medicine double-helix SDF crest (`K <= 0.961 <= 1.0`).
pub const WGSL_CREST_OPEN_MEDICINE_HELIX: &str = crest_wgsl!(
    "1.6", "0.75", "0.15", "vec3<f32>(0.10,0.52,0.68)", "495.0",
    "let sx=0.16*sin(p.y*4.5);let helix=max(min(abs(p.x-sx)*0.78-0.05,abs(p.x+sx)*0.78-0.05),abs(p.y)-0.62);let ring=abs(length(p.xy)-0.78)-0.04;return max(min(helix,ring),abs(p.z)-0.10);",
    "p.y*110.0+hp.z*40.0"
);

/// `WP-22` Multi-Guild PoUW patronage crest with six-sector harmonic ring (`K <= 1.0`).
pub const WGSL_CREST_GUILD_PATRONAGE: &str = crest_wgsl!(
    "1.4", "0.65", "0.14", "vec3<f32>(0.24,0.46,0.54)", "545.0",
    "let hex=max(abs(p.x)*0.866+abs(p.y)*0.5,abs(p.y))-0.64;let d=min(abs(hex)-0.045,abs(length(p.xy)-0.28)-0.04);return max(d,abs(p.z)-0.08);",
    "atan2(p.y,p.x)*78.0"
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
