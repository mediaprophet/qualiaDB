// Copyright (c) 2026 Timothy Charles Holborn
// https://www.linkedin.com/in/ubiquitous/ | timothy.holborn@gmail.com
// License: Attribution-NonCommercial-NoDerivatives 4.0 International (CC BY-NC-ND 4.0)
// Upholds human rights, human dignity, human agency, and moral and material interests
// of the author (UDHR Article 27(2) / ICESCR Article 15(1)(c)).

//! Compile-time `.hmc` VibeScript/WGSL sandbox quotas and embedded Dublin Core
//! (`dcterms:*`) + W3C PROV (`prov:*`) shader header enforcement (`NS-WP6`).
//!
//! All checks fail closed: unbounded loops, dynamic loop bounds, instruction
//! overflows across nested loops, excessive control-flow nesting or workgroup
//! memory, out-of-container or forbidden scene-depth/foreign-buffer accesses,
//! and malformed or injection-tainted metadata headers are rejected before
//! emission or execution. Uses `BTreeMap`/`BTreeSet` exclusively for
//! deterministic ordering.

use core::fmt;

pub mod hmc_limits;

pub use hmc_limits::{
    attach_dc_prov_header, emit_dc_prov_wgsl_header, scan_shader_or_vibe_source,
    verify_dc_prov_wgsl_header, verify_hmc_quota, DcProvHeader, HmcBufferAccess,
    HmcBufferAccessMode, HmcExecutionQuota, HmcLoopBound, HmcProgramSummary,
    HARD_MAX_INSTRUCTIONS, HARD_MAX_NESTING_DEPTH, HARD_MAX_STATIC_LOOP_BOUND,
    HARD_MAX_WORKGROUP_BYTES, MAX_ALLOWED_BUFFERS, MAX_HEADER_VALUE_LEN, MAX_SOURCE_BYTES,
};

/// Fail-closed error returned by `.hmc` sandbox quota, scanner, or DC/PROV checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HmcSandboxError {
    /// Quota definition itself is invalid (zero cap, exceeds hard ceiling, or bad ID).
    InvalidQuota { field: &'static str, detail: String },
    /// Program summary container ID does not match the enforcing quota.
    ContainerIdMismatch { expected: String, actual: String },
    /// Program summary contains internally inconsistent fields.
    InvalidSummary { detail: String },
    /// Static source exceeds the compile-time scanning byte ceiling.
    SourceTooLarge { bytes: usize, limit: usize },
    /// Static source is syntactically malformed or contains unsafe control characters.
    InvalidSource { detail: String },
    /// Loop has no statically verifiable iteration bound (`loop {`, `while`, dynamic `for`).
    UnboundedLoop { label: String },
    /// Static loop bound is zero, which is forbidden for deterministic termination checks.
    ZeroLoopBound { label: String },
    /// Static loop bound exceeds the quota ceiling.
    LoopBoundExceeded { label: String, bound: u32, limit: u32 },
    /// Instruction estimate overflowed `u32` arithmetic across nested loops.
    InstructionOverflow,
    /// Instruction estimate exceeds the quota ceiling.
    InstructionLimitExceeded { estimated: u32, limit: u32 },
    /// Control-flow nesting depth exceeds the quota ceiling.
    NestingDepthExceeded { depth: u32, limit: u32 },
    /// Workgroup shared-memory calculation overflowed `u32` arithmetic.
    WorkgroupOverflow { buffer: String },
    /// Workgroup shared-memory byte usage exceeds the quota ceiling.
    WorkgroupLimitExceeded { bytes: u32, limit: u32 },
    /// Buffer access references a forbidden scene-depth or foreign-host escape channel.
    ForbiddenSceneBufferEscape { buffer: String },
    /// Buffer access targets a different `.hmc` container than the enforcing quota.
    OutOfContainerBufferAccess {
        buffer: String,
        owner: String,
        expected_container: String,
    },
    /// Buffer name is not listed in the quota's `allowed_buffers` allowlist.
    DisallowedBufferAccess { buffer: String },
    /// Required Dublin Core or W3C PROV metadata field is missing or invalid.
    InvalidHeaderField { field: &'static str, detail: String },
    /// Header field contains control characters, line breaks, bidi overrides, or comment escapes.
    HeaderInjectionDetected { field: &'static str },
    /// Embedded DC/PROV header is missing, malformed, or out of canonical order.
    MalformedHeader { detail: String },
    /// SHA-256 digest embedded in DC/PROV header does not match computed content.
    DigestMismatch { field: &'static str },
}

impl fmt::Display for HmcSandboxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidQuota { field, detail } => write!(f, "invalid quota `{field}`: {detail}"),
            Self::ContainerIdMismatch { expected, actual } => {
                write!(f, "container mismatch: expected `{expected}`, got `{actual}`")
            }
            Self::InvalidSummary { detail } => write!(f, "invalid program summary: {detail}"),
            Self::SourceTooLarge { bytes, limit } => {
                write!(f, "source size {bytes} bytes exceeds limit {limit}")
            }
            Self::InvalidSource { detail } => write!(f, "invalid shader/vibe source: {detail}"),
            Self::UnboundedLoop { label } => write!(f, "unbounded loop rejected: `{label}`"),
            Self::ZeroLoopBound { label } => write!(f, "zero loop bound rejected: `{label}`"),
            Self::LoopBoundExceeded { label, bound, limit } => {
                write!(f, "loop `{label}` bound {bound} exceeds quota limit {limit}")
            }
            Self::InstructionOverflow => write!(f, "instruction count overflow across nested loops"),
            Self::InstructionLimitExceeded { estimated, limit } => {
                write!(f, "estimated instructions {estimated} exceed quota limit {limit}")
            }
            Self::NestingDepthExceeded { depth, limit } => {
                write!(f, "nesting depth {depth} exceeds quota limit {limit}")
            }
            Self::WorkgroupOverflow { buffer } => {
                write!(f, "workgroup byte size overflow on `{buffer}`")
            }
            Self::WorkgroupLimitExceeded { bytes, limit } => {
                write!(f, "workgroup bytes {bytes} exceed quota limit {limit}")
            }
            Self::ForbiddenSceneBufferEscape { buffer } => {
                write!(f, "forbidden scene-depth/foreign buffer escape: `{buffer}`")
            }
            Self::OutOfContainerBufferAccess {
                buffer,
                owner,
                expected_container,
            } => write!(
                f,
                "out-of-container buffer `{buffer}` owned by `{owner}` (expected `{expected_container}`)"
            ),
            Self::DisallowedBufferAccess { buffer } => {
                write!(f, "buffer `{buffer}` not permitted by quota allowlist")
            }
            Self::InvalidHeaderField { field, detail } => {
                write!(f, "invalid DC/PROV header field `{field}`: {detail}")
            }
            Self::HeaderInjectionDetected { field } => {
                write!(f, "control/comment-escape injection rejected in header field `{field}`")
            }
            Self::MalformedHeader { detail } => write!(f, "malformed DC/PROV header: {detail}"),
            Self::DigestMismatch { field } => {
                write!(f, "SHA-256 digest mismatch for `{field}`")
            }
        }
    }
}

impl std::error::Error for HmcSandboxError {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn sample_header() -> DcProvHeader {
        DcProvHeader {
            title: "Moss Surface Micro-Shader".into(),
            creator: "did:q42:natural-person-01".into(),
            license: "CC-BY-NC-ND-4.0".into(),
            was_attributed_to: "did:q42:natural-person-01".into(),
            was_generated_by: "urn:qualia:synth:ns-wp6".into(),
            generated_at_time: "2026-12-31T07:08:01Z".into(),
        }
    }

    fn sample_quota(buffers: &[&str]) -> HmcExecutionQuota {
        let mut allowed_buffers = BTreeSet::new();
        for &b in buffers {
            allowed_buffers.insert(b.to_string());
        }
        HmcExecutionQuota {
            max_static_loop_bound: 32,
            max_instructions: 512,
            max_nesting_depth: 4,
            max_workgroup_bytes: 1024,
            allowed_buffers,
            container_id: "hmc:room:moss-capsule".into(),
        }
    }

    fn valid_wgsl() -> &'static str {
        "\
struct TileCell {
    accum: vec4<f32>,
    weight: f32,
}
@group(0) @binding(0) var<storage, read> albedo_in: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> radiance_out: array<vec4<f32>>;
var<workgroup> tile_cache: array<TileCell, 16>;

@compute @workgroup_size(16)
fn main() {
    var acc: vec4<f32> = vec4<f32>(0.0);
    for (var i = 0u; i < 16u; i += 1u) {
        acc = acc + albedo_in[i];
    }
    radiance_out[0] = acc;
}
"
    }

    #[test]
    fn valid_bounded_hmc_shader_attaches_and_round_trips_header() {
        let quota = sample_quota(&["albedo_in", "radiance_out"]);
        let header = sample_header();
        let annotated = attach_dc_prov_header(valid_wgsl(), &header, &quota).unwrap();
        assert!(annotated.contains("// dcterms:title: Moss Surface Micro-Shader\n"));
        assert!(annotated.contains("// dcterms:creator: did:q42:natural-person-01\n"));
        assert!(annotated.contains("// dcterms:license: CC-BY-NC-ND-4.0\n"));
        assert!(annotated.contains("// prov:wasAttributedTo: did:q42:natural-person-01\n"));
        assert!(annotated.contains("// prov:wasGeneratedBy: urn:qualia:synth:ns-wp6\n"));
        assert!(annotated.contains("// prov:generatedAtTime: 2026-12-31T07:08:01Z\n"));
        assert!(annotated.contains("// prov:digest: sha256:"));
        assert!(annotated.contains("// prov:sourceDigest: sha256:"));

        let parsed = verify_dc_prov_wgsl_header(&annotated).unwrap();
        assert_eq!(parsed, header);

        // Tampering with the WGSL body must fail digest verification.
        let tampered = annotated.replace("radiance_out[0] = acc;", "radiance_out[0] = acc * 2.0;");
        assert_eq!(
            verify_dc_prov_wgsl_header(&tampered),
            Err(HmcSandboxError::DigestMismatch { field: "prov:sourceDigest" })
        );

        // Header-only output also round-trips cleanly.
        let hdr_only = emit_dc_prov_wgsl_header(&header).unwrap();
        assert_eq!(verify_dc_prov_wgsl_header(&hdr_only).unwrap(), header);
    }

    #[test]
    fn rejects_invalid_quotas_fail_closed() {
        let mut q = sample_quota(&["buf"]);
        q.container_id = "   ".into();
        assert!(matches!(q.validate(), Err(HmcSandboxError::InvalidQuota { field: "container_id", .. })));

        let mut q = sample_quota(&["buf"]);
        q.max_static_loop_bound = 0;
        assert!(matches!(q.validate(), Err(HmcSandboxError::InvalidQuota { field: "max_static_loop_bound", .. })));

        let mut q = sample_quota(&["buf"]);
        q.max_static_loop_bound = HARD_MAX_STATIC_LOOP_BOUND + 1;
        assert!(matches!(q.validate(), Err(HmcSandboxError::InvalidQuota { field: "max_static_loop_bound", .. })));

        let mut q = sample_quota(&["buf"]);
        q.max_instructions = HARD_MAX_INSTRUCTIONS + 1;
        assert!(matches!(q.validate(), Err(HmcSandboxError::InvalidQuota { field: "max_instructions", .. })));

        let mut q = sample_quota(&["buf"]);
        q.max_nesting_depth = 0;
        assert!(matches!(q.validate(), Err(HmcSandboxError::InvalidQuota { field: "max_nesting_depth", .. })));

        let mut q = sample_quota(&["buf"]);
        q.max_workgroup_bytes = HARD_MAX_WORKGROUP_BYTES + 1;
        assert!(matches!(q.validate(), Err(HmcSandboxError::InvalidQuota { field: "max_workgroup_bytes", .. })));

        let q_depth = sample_quota(&["scene_depth"]);
        assert!(matches!(q_depth.validate(), Err(HmcSandboxError::ForbiddenSceneBufferEscape { .. })));
    }

    #[test]
    fn rejects_unbounded_zero_and_oversized_loops() {
        let quota = sample_quota(&["out"]);
        let header = sample_header();

        for src in [
            "fn main() { loop { break; } }",
            "fn main() { var x = 0u; while (x < 4u) { x += 1u; } }",
            "fn main() { for (var i = 0u; i < n; i += 1u) { } }",
            "fn main() { for x in dynamic_items { } }",
        ] {
            let err = attach_dc_prov_header(src, &header, &quota).unwrap_err();
            assert!(matches!(err, HmcSandboxError::UnboundedLoop { .. }), "src={src} err={err:?}");
        }

        let zero_loop = "fn main() { for (var i = 4u; i < 4u; i += 1u) { } }";
        assert!(matches!(
            attach_dc_prov_header(zero_loop, &header, &quota),
            Err(HmcSandboxError::ZeroLoopBound { .. })
        ));

        let big_loop = "fn main() { for (var i = 0u; i < 64u; i += 1u) { } }";
        assert!(matches!(
            attach_dc_prov_header(big_loop, &header, &quota),
            Err(HmcSandboxError::LoopBoundExceeded { bound: 64, limit: 32, .. })
        ));

        let vib_range_ok = "fn main() { for i in 0..8 { var x = 1; } }";
        assert!(attach_dc_prov_header(vib_range_ok, &header, &quota).is_ok());

        let vib_range_big = "fn main() { for i in 0..=32 { var x = 1; } }";
        assert!(matches!(
            attach_dc_prov_header(vib_range_big, &header, &quota),
            Err(HmcSandboxError::LoopBoundExceeded { bound: 33, limit: 32, .. })
        ));
    }

    #[test]
    fn rejects_instruction_overflow_limits_nesting_and_workgroup_excess() {
        let mut quota = sample_quota(&["out"]);
        quota.max_static_loop_bound = 2048;
        quota.max_instructions = 1_000_000;
        let overflow_summary = HmcProgramSummary {
            container_id: quota.container_id.clone(),
            instructions: 10,
            nesting_depth: 3,
            workgroup_bytes: 0,
            loops: vec![
                HmcLoopBound { label: "l0".into(), static_bound: Some(2000), shape_derived: true },
                HmcLoopBound { label: "l1".into(), static_bound: Some(2000), shape_derived: true },
                HmcLoopBound { label: "l2".into(), static_bound: Some(2000), shape_derived: true },
            ],
            buffer_accesses: vec![],
            prov_header: sample_header(),
        };
        assert_eq!(verify_hmc_quota(&quota, &overflow_summary), Err(HmcSandboxError::InstructionOverflow));

        // Checked addition overflow between static instructions and loop iterations.
        let add_overflow = HmcProgramSummary {
            instructions: u32::MAX,
            nesting_depth: 1,
            loops: vec![HmcLoopBound { label: "l0".into(), static_bound: Some(1), shape_derived: false }],
            ..overflow_summary.clone()
        };
        let mut max_q = quota.clone();
        max_q.max_instructions = HARD_MAX_INSTRUCTIONS;
        assert!(matches!(
            verify_hmc_quota(&max_q, &add_overflow),
            Err(HmcSandboxError::InstructionLimitExceeded { .. } | HmcSandboxError::InstructionOverflow)
        ));

        let excess_instr = HmcProgramSummary {
            instructions: 20,
            nesting_depth: 2,
            loops: vec![
                HmcLoopBound { label: "a".into(), static_bound: Some(1500), shape_derived: false },
                HmcLoopBound { label: "b".into(), static_bound: Some(1500), shape_derived: false },
            ],
            ..overflow_summary.clone()
        };
        assert!(matches!(
            verify_hmc_quota(&quota, &excess_instr),
            Err(HmcSandboxError::InstructionLimitExceeded { .. })
        ));

        // Non-empty loops claiming nesting_depth 0 must fail closed.
        let lying_depth = HmcProgramSummary { nesting_depth: 0, ..excess_instr };
        assert!(matches!(verify_hmc_quota(&quota, &lying_depth), Err(HmcSandboxError::InvalidSummary { .. })));

        // Excess nesting depth.
        let deep = "fn main() { if (a) { if (b) { if (c) { if (d) { if (e) { } } } } } }";
        assert!(matches!(
            attach_dc_prov_header(deep, &sample_header(), &sample_quota(&[])),
            Err(HmcSandboxError::NestingDepthExceeded { depth: 5, limit: 4 })
        ));

        // Excess workgroup shared memory.
        let wg_big = "var<workgroup> scratch: array<vec4<f32>, 128>;\nfn main() {}";
        assert!(matches!(
            attach_dc_prov_header(wg_big, &sample_header(), &sample_quota(&[])),
            Err(HmcSandboxError::WorkgroupLimitExceeded { bytes: 2048, limit: 1024 })
        ));

        // Unknown workgroup struct fails closed so hidden shared memory cannot bypass quota.
        let wg_unknown = "var<workgroup> mystery: ExternalStruct;\nfn main() {}";
        assert!(matches!(
            attach_dc_prov_header(wg_unknown, &sample_header(), &sample_quota(&[])),
            Err(HmcSandboxError::InvalidSource { .. })
        ));
    }

    #[test]
    fn rejects_out_of_container_unlisted_and_scene_depth_buffer_escapes() {
        let quota = sample_quota(&["local_buf"]);

        let foreign = HmcProgramSummary {
            container_id: quota.container_id.clone(),
            instructions: 4,
            nesting_depth: 0,
            workgroup_bytes: 0,
            loops: vec![],
            buffer_accesses: vec![HmcBufferAccess {
                buffer_name: "local_buf".into(),
                owner_container_id: "hmc:other-container".into(),
                mode: HmcBufferAccessMode::Read,
            }],
            prov_header: sample_header(),
        };
        assert!(matches!(
            verify_hmc_quota(&quota, &foreign),
            Err(HmcSandboxError::OutOfContainerBufferAccess { .. })
        ));

        let unlisted = "var<storage, read> secret_table: array<f32>;\nfn main() {}";
        assert!(matches!(
            attach_dc_prov_header(unlisted, &sample_header(), &quota),
            Err(HmcSandboxError::DisallowedBufferAccess { buffer }) if buffer == "secret_table"
        ));

        let scene_depth = "@group(0) @binding(0) var scene_depth: texture_depth_2d;\nfn main() {}";
        assert!(matches!(
            attach_dc_prov_header(scene_depth, &sample_header(), &quota),
            Err(HmcSandboxError::ForbiddenSceneBufferEscape { buffer }) if buffer == "scene_depth"
        ));

        let foreign_tex = "@group(0) @binding(1) var foreign_buffer: texture_external;\nfn main() {}";
        assert!(matches!(
            attach_dc_prov_header(foreign_tex, &sample_header(), &quota),
            Err(HmcSandboxError::ForbiddenSceneBufferEscape { buffer }) if buffer == "foreign_buffer"
        ));

        // Even renaming a depth texture and listing it in allowed_buffers must fail closed.
        let sneak_quota = sample_quota(&["innocent_z"]);
        let sneak_depth = "@group(0) @binding(0) var innocent_z: texture_depth_2d;\nfn main() {}";
        assert!(matches!(
            attach_dc_prov_header(sneak_depth, &sample_header(), &sneak_quota),
            Err(HmcSandboxError::ForbiddenSceneBufferEscape { buffer }) if buffer == "innocent_z"
        ));

        // Malformed prov:sourceDigest prefix must fail closed instead of skipping body verification.
        let valid_annotated = attach_dc_prov_header(valid_wgsl(), &sample_header(), &sample_quota(&["albedo_in", "radiance_out"])).unwrap();
        let bad_prefix = valid_annotated.replace("// prov:sourceDigest: sha256:", "// prov:sourceDigest: md5:");
        assert!(matches!(verify_dc_prov_wgsl_header(&bad_prefix), Err(HmcSandboxError::MalformedHeader { .. })));
    }

    #[test]
    fn rejects_missing_dc_prov_fields_and_header_injections() {
        let mut h = sample_header();
        h.title = "  ".into();
        assert!(matches!(
            emit_dc_prov_wgsl_header(&h),
            Err(HmcSandboxError::InvalidHeaderField { field: "dcterms:title", .. })
        ));

        let mut h = sample_header();
        h.generated_at_time = "yesterday".into();
        assert!(matches!(
            emit_dc_prov_wgsl_header(&h),
            Err(HmcSandboxError::InvalidHeaderField { field: "prov:generatedAtTime", .. })
        ));

        let mut h = sample_header();
        h.creator = "alice\n@compute fn evil() {}".into();
        assert_eq!(
            emit_dc_prov_wgsl_header(&h),
            Err(HmcSandboxError::HeaderInjectionDetected { field: "dcterms:creator" })
        );

        let mut h = sample_header();
        h.was_generated_by = "tool */ @group(0) /* spoof".into();
        assert_eq!(
            emit_dc_prov_wgsl_header(&h),
            Err(HmcSandboxError::HeaderInjectionDetected { field: "prov:wasGeneratedBy" })
        );

        let mut h = sample_header();
        h.license = "https://creativecommons.org/licenses/by-nc-nd/4.0/".into();
        assert!(emit_dc_prov_wgsl_header(&h).is_ok());

        let mut h = sample_header();
        h.title = "bad\u{202E}title".into();
        assert_eq!(
            emit_dc_prov_wgsl_header(&h),
            Err(HmcSandboxError::HeaderInjectionDetected { field: "dcterms:title" })
        );
    }

    #[test]
    fn comment_and_string_literals_with_loop_keywords_do_not_false_positive() {
        let src = r#"
// loop { while (true) {} var<storage, read> scene_depth: array<f32>;
/* nested /* loop { */ while (1) { } */
fn main() {
    let note = "loop { while (true) { for (var i = 0u; i < n; i += 1u) {} } }";
    let single = 'loop { while x }';
    for (var i = 0u; i < 4u; i += 1u) {
        let v = f32(i);
    }
}
"#;
        let quota = sample_quota(&[]);
        let summary = scan_shader_or_vibe_source(src, &quota.container_id, sample_header()).unwrap();
        assert_eq!(summary.loops.len(), 1);
        assert_eq!(summary.loops[0].static_bound, Some(4));
        assert!(summary.buffer_accesses.is_empty());
        assert!(verify_hmc_quota(&quota, &summary).is_ok());
    }
}
