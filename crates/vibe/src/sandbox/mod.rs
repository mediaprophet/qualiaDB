// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Compile-time `.hmc` VibeScript/WGSL sandbox quotas and embedded Dublin Core
//! (`dcterms:*`) + W3C PROV (`prov:*`) shader header enforcement (`NS-WP6`).
//!
//! All checks fail closed: unbounded or mutating loops, recursion cycles,
//! instruction overflows across nested loops, excessive nesting or workgroup
//! memory, out-of-container or forbidden scene-depth/foreign-buffer accesses,
//! and malformed or injection-tainted metadata headers are rejected.

use core::fmt;

pub mod header;
pub mod hmc_limits;
pub mod scanner;
mod scanner_types;

pub use header::{
    attach_dc_prov_header, emit_dc_prov_wgsl_header, verify_dc_prov_wgsl_header, DcProvHeader,
};
pub use hmc_limits::{
    verify_hmc_quota, HmcBufferAccess, HmcBufferAccessMode, HmcExecutionQuota, HmcLoopBound,
    HmcProgramSummary, HARD_MAX_INSTRUCTIONS, HARD_MAX_NESTING_DEPTH, HARD_MAX_STATIC_LOOP_BOUND,
    HARD_MAX_WORKGROUP_BYTES, MAX_ALLOWED_BUFFERS, MAX_HEADER_VALUE_LEN, MAX_SOURCE_BYTES,
};
pub use scanner::scan_shader_or_vibe_source;

/// Fail-closed error returned by `.hmc` sandbox quota, scanner, or DC/PROV checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HmcSandboxError {
    InvalidQuota { field: &'static str, detail: String },
    ContainerIdMismatch { expected: String, actual: String },
    InvalidSummary { detail: String },
    SourceTooLarge { bytes: usize, limit: usize },
    InvalidSource { detail: String },
    UnboundedLoop { label: String },
    ZeroLoopBound { label: String },
    LoopBoundExceeded { label: String, bound: u32, limit: u32 },
    RecursionDetected { function: String },
    InstructionOverflow,
    InstructionLimitExceeded { estimated: u32, limit: u32 },
    NestingDepthExceeded { depth: u32, limit: u32 },
    WorkgroupOverflow { buffer: String },
    WorkgroupLimitExceeded { bytes: u32, limit: u32 },
    ForbiddenSceneBufferEscape { buffer: String },
    OutOfContainerBufferAccess { buffer: String, owner: String, expected_container: String },
    DisallowedBufferAccess { buffer: String },
    InvalidHeaderField { field: &'static str, detail: String },
    HeaderInjectionDetected { field: &'static str },
    MalformedHeader { detail: String },
    DigestMismatch { field: &'static str },
}

impl fmt::Display for HmcSandboxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidQuota { field, detail } => write!(f, "invalid quota `{field}`: {detail}"),
            Self::ContainerIdMismatch { expected, actual } => write!(f, "container mismatch: expected `{expected}`, got `{actual}`"),
            Self::InvalidSummary { detail } => write!(f, "invalid program summary: {detail}"),
            Self::SourceTooLarge { bytes, limit } => write!(f, "source size {bytes} bytes exceeds limit {limit}"),
            Self::InvalidSource { detail } => write!(f, "invalid shader/vibe source: {detail}"),
            Self::UnboundedLoop { label } => write!(f, "unbounded loop rejected: `{label}`"),
            Self::ZeroLoopBound { label } => write!(f, "zero loop bound rejected: `{label}`"),
            Self::LoopBoundExceeded { label, bound, limit } => write!(f, "loop `{label}` bound {bound} exceeds quota limit {limit}"),
            Self::RecursionDetected { function } => write!(f, "recursive call cycle rejected involving `{function}`"),
            Self::InstructionOverflow => write!(f, "instruction count overflow across nested loops"),
            Self::InstructionLimitExceeded { estimated, limit } => write!(f, "estimated instructions {estimated} exceed quota limit {limit}"),
            Self::NestingDepthExceeded { depth, limit } => write!(f, "nesting depth {depth} exceeds quota limit {limit}"),
            Self::WorkgroupOverflow { buffer } => write!(f, "workgroup byte size overflow on `{buffer}`"),
            Self::WorkgroupLimitExceeded { bytes, limit } => write!(f, "workgroup bytes {bytes} exceed quota limit {limit}"),
            Self::ForbiddenSceneBufferEscape { buffer } => write!(f, "forbidden scene-depth/foreign buffer escape: `{buffer}`"),
            Self::OutOfContainerBufferAccess { buffer, owner, expected_container } => write!(f, "out-of-container buffer `{buffer}` owned by `{owner}` (expected `{expected_container}`)"),
            Self::DisallowedBufferAccess { buffer } => write!(f, "buffer `{buffer}` not permitted by quota allowlist"),
            Self::InvalidHeaderField { field, detail } => write!(f, "invalid DC/PROV header field `{field}`: {detail}"),
            Self::HeaderInjectionDetected { field } => write!(f, "control/comment-escape injection rejected in header field `{field}`"),
            Self::MalformedHeader { detail } => write!(f, "malformed DC/PROV header: {detail}"),
            Self::DigestMismatch { field } => write!(f, "SHA-256 digest mismatch for `{field}`"),
        }
    }
}

impl std::error::Error for HmcSandboxError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn hdr() -> DcProvHeader {
        DcProvHeader {
            title: "Moss Surface Micro-Shader".into(),
            creator: "did:q42:natural-person-01".into(),
            license: "CC-BY-NC-ND-4.0".into(),
            was_attributed_to: "did:q42:natural-person-01".into(),
            was_generated_by: "urn:qualia:synth:ns-wp6".into(),
            generated_at_time: "2026-12-31T07:08:01Z".into(),
        }
    }

    fn quota(buffers: &[&str]) -> HmcExecutionQuota {
        HmcExecutionQuota {
            max_static_loop_bound: 32,
            max_instructions: 512,
            max_nesting_depth: 4,
            max_workgroup_bytes: 1024,
            allowed_buffers: buffers.iter().map(|s| s.to_string()).collect::<BTreeSet<_>>(),
            container_id: "hmc:room:moss-capsule".into(),
        }
    }

    fn valid_wgsl() -> &'static str {
        "\
struct TileCell { accum: vec4<f32>, weight: f32, }
@group(0) @binding(0) var<storage, read> albedo_in: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> radiance_out: array<vec4<f32>>;
var<workgroup> tile_cache: array<TileCell, 16>;
fn helper(v: vec4<f32>) -> vec4<f32> { return v; }
@compute @workgroup_size(16)
fn main() {
    var acc: vec4<f32> = vec4<f32>(0.0);
    for (var i = 0u; i < 16u; i += 1u) { acc = acc + helper(albedo_in[i]); }
    radiance_out[0] = acc;
}
"
    }

    #[test]
    fn valid_bounded_hmc_shader_attaches_and_round_trips_header() {
        let (q, h) = (quota(&["albedo_in", "radiance_out"]), hdr());
        let annotated = attach_dc_prov_header(valid_wgsl(), &h, &q).unwrap();
        assert_eq!(verify_dc_prov_wgsl_header(&annotated).unwrap(), h);
        let tampered = annotated.replace("radiance_out[0] = acc;", "radiance_out[0] = acc * 2.0;");
        assert_eq!(verify_dc_prov_wgsl_header(&tampered), Err(HmcSandboxError::DigestMismatch { field: "prov:sourceDigest" }));
        let hdr_only = emit_dc_prov_wgsl_header(&h).unwrap();
        assert_eq!(verify_dc_prov_wgsl_header(&hdr_only).unwrap(), h);
    }

    #[test]
    fn rejects_invalid_quotas_and_unbounded_or_oversized_loops() {
        let mut q = quota(&["buf"]); q.container_id = " ".into(); assert!(q.validate().is_err());
        let mut q = quota(&["buf"]); q.max_static_loop_bound = 0; assert!(q.validate().is_err());
        let mut q = quota(&["buf"]); q.max_static_loop_bound = HARD_MAX_STATIC_LOOP_BOUND + 1; assert!(q.validate().is_err());
        let mut q = quota(&["buf"]); q.max_instructions = HARD_MAX_INSTRUCTIONS + 1; assert!(q.validate().is_err());
        let mut q = quota(&["buf"]); q.max_nesting_depth = 0; assert!(q.validate().is_err());
        let mut q = quota(&["buf"]); q.max_workgroup_bytes = HARD_MAX_WORKGROUP_BYTES + 1; assert!(q.validate().is_err());
        assert!(matches!(quota(&["scene_depth"]).validate(), Err(HmcSandboxError::ForbiddenSceneBufferEscape { .. })));

        let (q, h) = (quota(&["out"]), hdr());
        for src in [
            "fn main() { loop { break; } }",
            "fn main() { var x = 0u; while (x < 4u) { x += 1u; } }",
            "fn main() { for (var i = 0u; i < n; i += 1u) { } }",
            "fn main() { for x in items { } }",
        ] {
            assert!(matches!(attach_dc_prov_header(src, &h, &q), Err(HmcSandboxError::UnboundedLoop { .. })), "{src}");
        }
        assert!(matches!(attach_dc_prov_header("fn main() { for (var i = 4u; i < 4u; i += 1u) {} }", &h, &q), Err(HmcSandboxError::ZeroLoopBound { .. })));
        assert!(matches!(attach_dc_prov_header("fn main() { for (var i = 0u; i < 64u; i += 1u) {} }", &h, &q), Err(HmcSandboxError::LoopBoundExceeded { bound: 64, limit: 32, .. })));
        assert!(attach_dc_prov_header("fn main() { for i in 0..8 { var x = 1; } }", &h, &q).is_ok());
        assert!(matches!(attach_dc_prov_header("fn main() { for i in 0..=32 { var x = 1; } }", &h, &q), Err(HmcSandboxError::LoopBoundExceeded { bound: 33, limit: 32, .. })));
    }

    #[test]
    fn round1_findings_1_to_3_comments_linebreaks_and_source_digest() {
        let (q, h) = (quota(&["a"]), hdr());
        // #1: adjacent & nested block comments must consume closing '/'.
        assert!(matches!(attach_dc_prov_header("/*a*//*b*/ fn main() { loop { break; } }", &h, &q), Err(HmcSandboxError::UnboundedLoop { .. })));
        let cmt_for = "fn main() { for (var i = /*c*/ 0u; i < /*d*/ 4u; i += 1u) {} }\nvar<workgroup> w: array<f32, /*k*/ 4>;";
        let s = scan_shader_or_vibe_source(cmt_for, &q.container_id, h.clone()).unwrap();
        assert_eq!(s.loops[0].static_bound, Some(4));
        assert_eq!(s.workgroup_bytes, 16);

        // #2: single-line '//' comment terminates on CR and U+2028.
        for nl in ["\r", "\u{2028}", "\u{2029}", "\u{0085}", "\u{000B}", "\u{000C}"] {
            let src = format!("// benign{nl}fn main() {{ loop {{ break; }} }}");
            assert!(matches!(attach_dc_prov_header(&src, &h, &q), Err(HmcSandboxError::UnboundedLoop { .. })), "nl={nl:?}");
        }

        // #3: omitted, shifted, wrong-separator, or duplicate sourceDigest fails closed.
        let ann = attach_dc_prov_header(valid_wgsl(), &h, &quota(&["albedo_in", "radiance_out"])).unwrap();
        let digest_pos = ann.find("// prov:sourceDigest:").unwrap();
        let body_pos = ann.find("\n\n").unwrap() + 2;
        let omitted = format!("{}{}", &ann[..digest_pos], &ann[body_pos..]);
        assert!(matches!(verify_dc_prov_wgsl_header(&omitted), Err(HmcSandboxError::MalformedHeader { .. })));
        let shifted = format!("{}\n{}", &ann[..digest_pos], &ann[digest_pos..]);
        assert!(matches!(verify_dc_prov_wgsl_header(&shifted), Err(HmcSandboxError::MalformedHeader { .. })));
        let single_nl = ann.replace("\n\n", "\n");
        assert!(matches!(verify_dc_prov_wgsl_header(&single_nl), Err(HmcSandboxError::MalformedHeader { .. })));
        let spoof_src = format!("{}\n// dcterms:title: spoof\n", valid_wgsl());
        assert!(matches!(attach_dc_prov_header(&spoof_src, &h, &quota(&["albedo_in", "radiance_out"])), Err(HmcSandboxError::MalformedHeader { .. })));
    }

    #[test]
    fn round1_findings_4_to_5_array_exprs_and_struct_layout() {
        let (q, h) = (quota(&[]), hdr());
        // #4: trailing tokens in array<T, expr> fail closed.
        for src in [
            "var<workgroup> x: array<f32, 1 * 100000>;",
            "var<workgroup> x: array<f32, 1 << 20>;",
            "var<workgroup> x: array<array<f32, 1 * 1000>, 1 * 1000>;",
        ] {
            assert!(matches!(attach_dc_prov_header(src, &h, &q), Err(HmcSandboxError::InvalidSource { .. })), "{src}");
        }
        // #5: @size, @align, angle-aware field split, duplicate struct.
        let s_size = "struct Big { @size(65536) a: f32, }\nvar<workgroup> b: Big;";
        assert!(matches!(attach_dc_prov_header(s_size, &h, &q), Err(HmcSandboxError::WorkgroupLimitExceeded { bytes: 65536, .. })));
        let s_align = "struct Al { @align(4096) a: f32, }\nvar<workgroup> b: Al;";
        assert!(matches!(attach_dc_prov_header(s_align, &h, &q), Err(HmcSandboxError::WorkgroupLimitExceeded { bytes: 4096, .. })));
        let s_arr = "struct Mix { a: array<f32, 4>, b: vec4<f32>, }\nvar<workgroup> m: Mix;";
        assert_eq!(scan_shader_or_vibe_source(s_arr, &q.container_id, h.clone()).unwrap().workgroup_bytes, 32);
        let s_dup = "struct D { a: f32, }\nstruct D { b: vec4<f32>, }\nvar<workgroup> d: D;";
        assert!(matches!(attach_dc_prov_header(s_dup, &h, &q), Err(HmcSandboxError::InvalidSource { .. })));
    }

    #[test]
    fn round1_findings_6_to_8_for_wrap_loop_attr_alias_unicode_and_storage_tex() {
        let (q, h) = (quota(&["pc", "stex"]), hdr());
        // #6: short condition (no panic), wrap-around comparators, body mutation / address-of.
        for bad_for in [
            "fn main() { for (var i = 0u; i; i += 1u) {} }",
            "fn main() { for (var i = 10u; i >= 0u; i -= 1u) {} }",
            "fn main() { for (var i = 0u; i <= 4294967295u; i += 1u) {} }",
            "fn main() { for (var i = 0i; i <= 2147483647i; i += 1i) {} }",
            "fn main() { for (var i = 0i; i >= -2147483648i; i -= 1i) {} }",
            "fn main() { for (var i = 0u; i < 8u; i += 1u) { i = 0u; } }",
            "fn main() { for (var i = 0u; i < 8u; i += 1u) { i <<= 1u; } }",
            "fn main() { for (var i = 0u; i < 8u; i += 1u) { let p = &i; } }",
        ] {
            assert!(matches!(attach_dc_prov_header(bad_for, &h, &q), Err(HmcSandboxError::UnboundedLoop { .. })), "{bad_for}");
        }
        // #7: loop @diagnostic(...) { ... } rejected unconditionally.
        assert!(matches!(
            attach_dc_prov_header("fn main() { loop @diagnostic(off, derivative_uniformity) { break; } }", &h, &q),
            Err(HmcSandboxError::UnboundedLoop { .. })
        ));
        // #8: alias to depth texture, binding_array<texture_depth_2d, 4>, Unicode ident, texture_storage_*, push_constant.
        assert!(matches!(attach_dc_prov_header("alias D = texture_depth_2d;\nvar d: D;", &h, &q), Err(HmcSandboxError::ForbiddenSceneBufferEscape { .. })));
        assert!(matches!(attach_dc_prov_header("@group(0) @binding(0) var arr: binding_array<texture_depth_2d, 4>;", &h, &q), Err(HmcSandboxError::ForbiddenSceneBufferEscape { .. })));
        assert!(matches!(attach_dc_prov_header("@group(0) @binding(0) var café_depth: texture_depth_2d;", &h, &quota(&["café_depth"])), Err(HmcSandboxError::ForbiddenSceneBufferEscape { buffer }) if buffer == "café_depth"));
        let st_sum = scan_shader_or_vibe_source("@group(0) @binding(0) var stex: texture_storage_2d<rgba8unorm, write>;", &q.container_id, h.clone()).unwrap();
        assert_eq!(st_sum.buffer_accesses[0].mode, HmcBufferAccessMode::Write);
        assert!(matches!(attach_dc_prov_header("var<push_constant> pc: u32;", &h, &q), Ok(_)));
        assert!(matches!(attach_dc_prov_header("var<push_constant> secret_pc: u32;", &h, &q), Err(HmcSandboxError::DisallowedBufferAccess { .. })));
    }

    #[test]
    fn round1_findings_9_to_11_multiply_cost_rfc3339_and_recursion() {
        // #9: conservative chunk-product multiplication + clean checked_mul overflow.
        let mut q = quota(&[]); q.max_static_loop_bound = 16_000; q.max_instructions = HARD_MAX_INSTRUCTIONS;
        let mul_ovf = HmcProgramSummary {
            container_id: q.container_id.clone(), instructions: HARD_MAX_INSTRUCTIONS, worst_case_instructions: None, nesting_depth: 1, workgroup_bytes: 0,
            loops: vec![HmcLoopBound { label: "l0".into(), static_bound: Some(5000), shape_derived: false }],
            buffer_accesses: vec![], prov_header: hdr(),
        };
        assert_eq!(verify_hmc_quota(&q, &mul_ovf), Err(HmcSandboxError::InstructionOverflow));
        let nested_mult = HmcProgramSummary { instructions: 100, nesting_depth: 2, loops: vec![
            HmcLoopBound { label: "a".into(), static_bound: Some(100), shape_derived: false },
            HmcLoopBound { label: "b".into(), static_bound: Some(100), shape_derived: false },
        ], ..mul_ovf.clone() };
        let mut q_small = q.clone(); q_small.max_instructions = 500_000;
        assert_eq!(verify_hmc_quota(&q_small, &nested_mult), Err(HmcSandboxError::InstructionLimitExceeded { estimated: 1_000_000, limit: 500_000 }));
        assert!(matches!(verify_hmc_quota(&q_small, &HmcProgramSummary { nesting_depth: 0, ..nested_mult }), Err(HmcSandboxError::InvalidSummary { .. })));

        // #10: strict Gregorian RFC 3339 validation.
        for bad_ts in ["2026-02-29T00:00:00Z", "1900-02-29T00:00:00Z", "2026-04-31T12:00:00Z", "2026-06-15T12:00:60Z", "yesterday"] {
            let mut h = hdr(); h.generated_at_time = bad_ts.into();
            assert!(matches!(emit_dc_prov_wgsl_header(&h), Err(HmcSandboxError::InvalidHeaderField { field: "prov:generatedAtTime", .. })), "{bad_ts}");
        }
        for ok_ts in ["2024-02-29T23:59:59Z", "2000-02-29T00:00:00+11:00"] {
            let mut h = hdr(); h.generated_at_time = ok_ts.into();
            assert!(emit_dc_prov_wgsl_header(&h).is_ok(), "{ok_ts}");
        }

        // #11: direct & mutual recursion rejected; acyclic call graph allowed.
        assert!(matches!(attach_dc_prov_header("fn f() { f(); }", &hdr(), &quota(&[])), Err(HmcSandboxError::RecursionDetected { function }) if function == "f"));
        assert!(matches!(attach_dc_prov_header("fn a() { b(); } fn b() { a(); }", &hdr(), &quota(&[])), Err(HmcSandboxError::RecursionDetected { .. })));
        assert!(attach_dc_prov_header("fn a() { b(); } fn b() {}", &hdr(), &quota(&[])).is_ok());
    }

    #[test]
    fn buffer_escapes_injections_and_comment_string_non_false_positives() {
        let q = quota(&["local_buf"]);
        let foreign = HmcProgramSummary {
            container_id: q.container_id.clone(), instructions: 4, worst_case_instructions: None, nesting_depth: 0, workgroup_bytes: 0, loops: vec![],
            buffer_accesses: vec![HmcBufferAccess { buffer_name: "local_buf".into(), owner_container_id: "hmc:other".into(), mode: HmcBufferAccessMode::Read }],
            prov_header: hdr(),
        };
        assert!(matches!(verify_hmc_quota(&q, &foreign), Err(HmcSandboxError::OutOfContainerBufferAccess { .. })));
        assert!(matches!(attach_dc_prov_header("var<storage, read> secret: array<f32>;", &hdr(), &q), Err(HmcSandboxError::DisallowedBufferAccess { .. })));
        assert!(matches!(attach_dc_prov_header("@group(0) @binding(0) var innocent_z: texture_depth_2d;", &hdr(), &quota(&["innocent_z"])), Err(HmcSandboxError::ForbiddenSceneBufferEscape { .. })));

        for (bad_field, h) in [
            ("dcterms:creator", { let mut h = hdr(); h.creator = "a\n@compute fn evil() {}".into(); h }),
            ("prov:wasGeneratedBy", { let mut h = hdr(); h.was_generated_by = "t */ /* s".into(); h }),
            ("dcterms:title", { let mut h = hdr(); h.title = "x\u{202E}y".into(); h }),
        ] {
            assert_eq!(emit_dc_prov_wgsl_header(&h), Err(HmcSandboxError::HeaderInjectionDetected { field: bad_field }));
        }
        let src = "// loop { while (true) {} var<storage, read> scene_depth: array<f32>;\n/* nested /* loop { */ while (1) {} */\nfn main() { let s = \"loop { while (true) {} }\"; for (var i = 0u; i < 4u; i += 1u) { let v = f32(i); } }";
        let sum = scan_shader_or_vibe_source(src, &q.container_id, hdr()).unwrap();
        assert_eq!(sum.loops.len(), 1);
        assert_eq!(sum.loops[0].static_bound, Some(4));
        assert!(sum.buffer_accesses.is_empty());
        assert!(verify_hmc_quota(&q, &sum).is_ok());
    }

    #[test]
    fn round2_blocking_and_polish_regressions() {
        let (q, h) = (quota(&["a"]), hdr());
        // #1: duplicate DC/PROV header evasions.
        for spoof in [
            "//dcterms:title: spoof",
            "//  prov:sourceDigest: sha256:0000",
            "//\tprov:digest: sha256:0000",
            "// DCTERMS:TITLE: spoof",
            "// dcterms:title : spoof",
            "/*x*/// dcterms:title: spoof",
            "// ok\u{2028}// dcterms:title: spoof",
            "/* dcterms:title: spoof */",
        ] {
            assert!(matches!(attach_dc_prov_header(spoof, &h, &q), Err(HmcSandboxError::MalformedHeader { .. })), "{spoof:?}");
        }
        // #2: nested struct @align propagation == 1536, duplicate @size/@align rejected, @invariant without parens.
        let nested = "struct Inner { @align(512) x: f32, }\nstruct Outer { a: f32, b: Inner, c: f32, }\nvar<workgroup> w: Outer;";
        assert_eq!(scan_shader_or_vibe_source(nested, &q.container_id, h.clone()).unwrap().workgroup_bytes, 1536);
        assert!(matches!(attach_dc_prov_header("struct D { @size(65536) @size(4) x: f32, }\nvar<workgroup> w: D;", &h, &q), Err(HmcSandboxError::InvalidSource { .. })));
        assert!(matches!(attach_dc_prov_header("struct D { @align(64) @align(16) x: f32, }\nvar<workgroup> w: D;", &h, &q), Err(HmcSandboxError::InvalidSource { .. })));
        assert!(attach_dc_prov_header("struct Vio { @invariant @builtin(position) pos: vec4<f32>, }\nfn main() {}", &h, &q).is_ok());

        // #3: parenthesized loop-var mutation and address-of.
        for bad in [
            "fn main() { for (var i = 0u; i < 4u; i += 1u) { (i) = 0u; } }",
            "fn main() { for (var i = 0u; i < 4u; i += 1u) { ((i)) -= 1u; } }",
            "fn main() { for (var i = 0u; i < 4u; i += 1u) { (i)--; } }",
            "fn main() { for (var i = 0u; i < 4u; i += 1u) { let p = &(i); } }",
            "fn main() { for (var i = 0u; i < 4u; i += 1u) { clobber(&(i)); } }",
            "fn main() { for i in 0..4 { (i) = 0; } }",
        ] {
            assert!(matches!(attach_dc_prov_header(bad, &h, &q), Err(HmcSandboxError::UnboundedLoop { .. })), "{bad}");
        }

        // #4: 30-level binary alias DAG DoS must fail closed quickly.
        let mut dag_src = String::from("alias a0 = f32;\n");
        for k in 1..=30 { dag_src.push_str(&format!("alias a{k} = a{} a{};\n", k - 1, k - 1)); }
        dag_src.push_str("var x: a30;\n");
        assert!(matches!(attach_dc_prov_header(&dag_src, &h, &q), Err(HmcSandboxError::InvalidSource { .. })));

        // #5: cross-function loop amplification & 25-level binary acyclic call DAG.
        let mut q_big = quota(&[]); q_big.max_static_loop_bound = 200; q_big.max_instructions = 5_000;
        let xfn = "fn f() { for (var j = 0u; j < 100u; j += 1u) { let x = 1u; } }\nfn main() { for (var i = 0u; i < 100u; i += 1u) { f(); } }";
        assert!(matches!(attach_dc_prov_header(xfn, &h, &q_big), Err(HmcSandboxError::InstructionLimitExceeded { estimated, limit: 5_000 }) if estimated >= 10_000));
        let mut cdag = String::from("fn f0() { let x = 1u; }\n");
        for k in 1..=25 { cdag.push_str(&format!("fn f{k}() {{ f{}(); f{}(); }}\n", k - 1, k - 1)); }
        let mut q_max = quota(&[]); q_max.max_instructions = HARD_MAX_INSTRUCTIONS;
        assert!(matches!(attach_dc_prov_header(&cdag, &h, &q_max), Err(HmcSandboxError::InstructionLimitExceeded { .. } | HmcSandboxError::InstructionOverflow)));

        // Polish: Trojan-Source bidi/null inside comments & strings, oversized header input.
        for ts in ["// ok\u{202E}bad\n", "/* ok\u{202E}bad */", "fn main() { let s = \"\u{202E}\"; }", "/* \0 */"] {
            assert!(matches!(attach_dc_prov_header(ts, &h, &q), Err(HmcSandboxError::InvalidSource { .. })), "{ts:?}");
        }
        let huge = "a".repeat(MAX_SOURCE_BYTES + header::MAX_CANONICAL_HEADER_BYTES + 1);
        assert!(matches!(verify_dc_prov_wgsl_header(&huge), Err(HmcSandboxError::SourceTooLarge { .. })));
    }

    #[test]
    fn round3_findings_1_to_6_regressions() {
        let (q, h) = (quota(&["albedo_in", "radiance_out"]), hdr());
        // #1: two-step public API avoids double-multiplication and enforces DAG cost.
        let s_valid = scan_shader_or_vibe_source(valid_wgsl(), &q.container_id, h.clone()).unwrap();
        assert!(s_valid.worst_case_instructions.is_some());
        assert!(verify_hmc_quota(&q, &s_valid).is_ok());
        let mut q_big = quota(&[]); q_big.max_static_loop_bound = 200; q_big.max_instructions = 5_000;
        let xfn = "fn f() { for (var j = 0u; j < 100u; j += 1u) { let x = 1u; } }\nfn main() { for (var i = 0u; i < 100u; i += 1u) { f(); } }";
        let s_xfn = scan_shader_or_vibe_source(xfn, &q_big.container_id, h.clone()).unwrap();
        assert!(matches!(verify_hmc_quota(&q_big, &s_xfn), Err(HmcSandboxError::InstructionLimitExceeded { estimated, limit: 5_000 }) if estimated >= 10_000));
        let mut cdag = String::from("fn f0() { let x = 1u; }\n");
        for k in 1..=25 { cdag.push_str(&format!("fn f{k}() {{ f{}(); f{}(); }}\n", k - 1, k - 1)); }
        let s_cdag = scan_shader_or_vibe_source(&cdag, &q.container_id, h.clone()).unwrap();
        assert!(matches!(verify_hmc_quota(&q, &s_cdag), Err(HmcSandboxError::InstructionLimitExceeded { estimated, .. }) if estimated > HARD_MAX_INSTRUCTIONS));
        for k in 26..=31 { cdag.push_str(&format!("fn f{k}() {{ f{}(); f{}(); }}\n", k - 1, k - 1)); }
        assert!(matches!(scan_shader_or_vibe_source(&cdag, &q.container_id, h.clone()), Err(HmcSandboxError::InstructionOverflow)));
        let bogus_sum = HmcProgramSummary { worst_case_instructions: Some(1), instructions: 10, nesting_depth: 0, workgroup_bytes: 0, loops: vec![], buffer_accesses: vec![], container_id: q.container_id.clone(), prov_header: h.clone() };
        assert!(matches!(verify_hmc_quota(&q, &bogus_sum), Err(HmcSandboxError::InvalidSummary { .. })));

        // #2: assignment-form for-loops rejected (prevents outer pointer / callee counter mutation).
        for bad in [
            "fn main() { var i = 0u; let p = &i; for (i = 0u; i < 4u; i += 1u) { *p = 0u; } }",
            "var<private> i: u32 = 0u; fn reset() { i = 0u; } fn main() { for (i = 0u; i < 4u; i += 1u) { reset(); } }",
        ] {
            assert!(matches!(attach_dc_prov_header(bad, &h, &quota(&[])), Err(HmcSandboxError::UnboundedLoop { .. })), "{bad}");
        }

        // #3: top-level loop calling a looped function folds into worst-case cost.
        for top in [
            "fn f() { for (var j = 0u; j < 100u; j += 1u) { let x = 1u; } }\nfor i in 0..100 { f(); }",
            "fn f() { for (var j = 0u; j < 100u; j += 1u) { let x = 1u; } }\nfor (var i = 0u; i < 100u; i += 1u) { f(); }",
        ] {
            assert!(matches!(attach_dc_prov_header(top, &h, &q_big), Err(HmcSandboxError::InstructionLimitExceeded { estimated, limit: 5_000 }) if estimated >= 10_000), "{top}");
        }

        // #4: nested/multi-line/unterminated block comments and unclosed quote against verify_dc_prov_wgsl_header.
        let hdr_txt = emit_dc_prov_wgsl_header(&h).unwrap();
        for bad_body in [
            "/* ok /* dcterms:title: spoof */ */",
            "/* ok\ndcterms:title: spoof */",
            "/* dcterms:title: spoof",
            "\"// dcterms:title: spoof",
        ] {
            let signed = format!("{hdr_txt}// prov:sourceDigest: sha256:{}\n\n{bad_body}", crate::crypto::sha256_hex(bad_body.as_bytes()));
            assert!(matches!(verify_dc_prov_wgsl_header(&signed), Err(HmcSandboxError::MalformedHeader { .. })), "{bad_body:?}");
        }

        // #5: empty-body nested loop amplification charged via cur_mult * bound.
        let empty_nested = "fn f() { for (var j = 0u; j < 100u; j += 1u) {} }\nfn main() { for (var i = 0u; i < 100u; i += 1u) { f(); } }";
        assert!(matches!(attach_dc_prov_header(empty_nested, &h, &q_big), Err(HmcSandboxError::InstructionLimitExceeded { estimated, limit: 5_000 }) if estimated >= 10_000));

        // #6: exact MAX_SOURCE_BYTES body round-trips cleanly through attach + verify.
        let prefix = "fn main() {}\n// ";
        let max_src = format!("{prefix}{}", "x".repeat(MAX_SOURCE_BYTES - prefix.len()));
        assert_eq!(max_src.len(), MAX_SOURCE_BYTES);
        let ann_max = attach_dc_prov_header(&max_src, &h, &quota(&[])).unwrap();
        assert_eq!(verify_dc_prov_wgsl_header(&ann_max).unwrap(), h);
    }

    #[test]
    fn round5_fn_decl_block_prefix_depth_and_bound_consistency() {
        let h = hdr();
        // #1: 3 independent looped functions each costing 48 dynamically (static total 9; false <module> sum would be 144) pass max_instructions = 100.
        let three_48 = "fn a() { for (var j = 0u; j < 16u; j += 1u) { let x = 1u; } }\n\
                        fn b() { for (var j = 0u; j < 16u; j += 1u) { let x = 1u; } }\n\
                        fn c() { for (var j = 0u; j < 16u; j += 1u) { let x = 1u; } }\n";
        let mut q100 = quota(&[]);
        q100.max_instructions = 100;
        let s48 = scan_shader_or_vibe_source(three_48, &q100.container_id, h.clone()).unwrap();
        assert_eq!(s48.instructions, 9);
        assert_eq!(s48.worst_case_instructions, Some(48));
        assert!(verify_hmc_quota(&q100, &s48).is_ok());
        assert!(attach_dc_prov_header(three_48, &h, &q100).is_ok());
        // Real top-level call / loop calling a looped function still fails closed.
        let mut q_big = quota(&[]); q_big.max_static_loop_bound = 200; q_big.max_instructions = 5_000;
        let top_call = "fn f() { for (var j = 0u; j < 100u; j += 1u) { let x = 1u; } }\nfor i in 0..100 { f(); }";
        assert!(matches!(attach_dc_prov_header(top_call, &h, &q_big), Err(HmcSandboxError::InstructionLimitExceeded { estimated, limit: 5_000 }) if estimated >= 10_000));

        // #2 & #3a: block comments with leading // or * prefixes and comment nesting > 64.
        let hdr_txt = emit_dc_prov_wgsl_header(&h).unwrap();
        let deep_cmt = format!("{}{}", "/*".repeat(65), "*/".repeat(65));
        for bad_body in [
            "/*\n// dcterms:title: spoof\n*/",
            "/* // dcterms:title: spoof */",
            "/*\n * dcterms:title: spoof\n */",
            "/// dcterms:title: spoof",
            "//// prov:sourceDigest: sha256:0000",
            "//* dcterms:title: spoof",
            "// * dcterms:title: spoof",
            deep_cmt.as_str(),
        ] {
            let signed = format!("{hdr_txt}// prov:sourceDigest: sha256:{}\n\n{bad_body}", crate::crypto::sha256_hex(bad_body.as_bytes()));
            assert!(matches!(verify_dc_prov_wgsl_header(&signed), Err(HmcSandboxError::MalformedHeader { .. })), "{bad_body:?}");
        }

        // #3b: hand-crafted summary with worst_case_instructions < loop bound fails closed.
        let bad_wc = HmcProgramSummary {
            container_id: q100.container_id.clone(), instructions: 10, worst_case_instructions: Some(15),
            nesting_depth: 1, workgroup_bytes: 0,
            loops: vec![HmcLoopBound { label: "l".into(), static_bound: Some(20), shape_derived: false }],
            buffer_accesses: vec![], prov_header: h,
        };
        assert!(matches!(verify_hmc_quota(&q100, &bad_wc), Err(HmcSandboxError::InvalidSummary { .. })));
    }
}
