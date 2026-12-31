// Copyright (c) 2026 Timothy Charles Holborn — CC BY-NC-ND 4.0.
// Preserves moral and material interests of the author (UDHR Art. 27(2), ICESCR Art. 15(1)(c)).
// Human-rights, human-dignity, human-agency, and Permissive Commons vocabulary exclusively.

//! Dual-Phase Cascaded `.q42` Decoding (`NS-WP4`, Monograph §4.1).
//!
//! 1. **Phase 1 (`draft_parse`)**: unconstrained, single-pass parsing of compact `.q42` `NQuin` /
//!    VibeScript mutation drafts into isolated sub-graph ASTs (plus a zero-heap Tier-1 scanner).
//! 2. **Phase 2 (`shacl_repair`)**: localized grammar/SHACL repair invoked **strictly** on
//!    invalid sub-graphs — valid sibling sub-graphs are never re-decoded or repaired.
//!    Unrecoverable violations (SI-unit mismatch, untransformed frame mismatch, energy/conservation
//!    breach, `.hmc` membrane escape, or corrupted 5-field XOR parity) fail closed.
//! 3. **Compression metrics**: deterministic lexical token estimator and ratio measurement against
//!    canonical raw WGSL shader baselines (target Track 3 band: **10×–30×**).

pub mod draft_parse;
pub mod shacl_repair;

pub use draft_parse::{
    parse_draft_mutations, scan_draft_nquins, seal_nquin, BindOp, DraftMutationBatch,
    DraftScanError, DraftSubGraph, MutationStmt, RefFrame, SiUnits9, C_Q42_MUTATION_PLANE,
    DEFAULT_LOOP_BOUND, HARD_MAX_LOOP_BOUND, HARD_MAX_RAYMARCH_STEPS, P_Q42_CONSERVE,
    P_Q42_DEPTH_READ, P_Q42_ENERGY_RATIO, P_Q42_FRAME, P_Q42_LOOP_MAX, P_Q42_PARAM_PREFIX,
    P_Q42_STEPS, P_Q42_UNIT,
};
pub use shacl_repair::{
    inspect_subgraph, RepairAction, RepairedSubGraph, SubGraphRejection, ViolationKind,
};

use shacl_repair::{process_subgraph, SubGraphOutcome};
use crate::NQuin;

/// Full diagnostic output of Dual-Phase Cascaded `.q42` decoding.
#[derive(Debug, Clone, PartialEq)]
pub struct CascadedDecodeResult {
    /// Sub-graph IDs that passed Phase 1 directly and bypassed Phase 2 repair entirely.
    pub valid_untouched_subgraphs: Vec<String>,
    /// Sub-graph IDs repaired locally in Phase 2 together with applied repair actions.
    pub repaired_subgraphs: Vec<RepairedSubGraph>,
    /// Unrecoverable sub-graphs rejected fail-closed (empty when using [`decode_cascaded_strict`]).
    pub rejected_subgraphs: Vec<SubGraphRejection>,
    /// Exact count of Phase 2 localized repair invocations (`0` when all sub-graphs are valid).
    pub repair_invocations: usize,
    /// Invariant flag: cascaded decode never re-runs full-graph decode on valid siblings.
    pub full_graph_redecoded: bool,
    /// Canonical 48-byte `NQuin` records emitted from accepted sub-graphs (5-field XOR verified).
    pub nquins: Vec<NQuin>,
}

/// Fail-closed error returned by [`decode_cascaded_strict`] when any sub-graph has unrecoverable
/// violations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CascadedDecodeError {
    pub rejected: Vec<SubGraphRejection>,
}

impl core::fmt::Display for CascadedDecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "cascaded .q42 decode rejected {} sub-graph(s) fail-closed",
            self.rejected.len()
        )
    }
}

impl std::error::Error for CascadedDecodeError {}

/// Execute Dual-Phase Cascaded Decoding, returning partial accepted siblings alongside any
/// rejected sub-graphs so callers/RLVR graders can inspect localized diagnostics.
pub fn decode_cascaded(draft: &str) -> CascadedDecodeResult {
    let batch = parse_draft_mutations(draft);
    let mut valid_untouched_subgraphs = Vec::new();
    let mut repaired_subgraphs = Vec::new();
    let mut rejected_subgraphs = Vec::new();
    let mut repair_invocations = 0usize;
    let mut nquins = Vec::new();

    for sg in &batch.subgraphs {
        match process_subgraph(sg) {
            SubGraphOutcome::ValidUntouched { nquins: emitted } => {
                valid_untouched_subgraphs.push(sg.id.clone());
                nquins.extend(emitted);
            }
            SubGraphOutcome::Repaired {
                actions,
                nquins: emitted,
            } => {
                repair_invocations += 1;
                repaired_subgraphs.push(RepairedSubGraph {
                    subgraph_id: sg.id.clone(),
                    actions,
                });
                nquins.extend(emitted);
            }
            SubGraphOutcome::Rejected(rejection) => {
                repair_invocations += 1;
                rejected_subgraphs.push(rejection);
            }
        }
    }

    CascadedDecodeResult {
        valid_untouched_subgraphs,
        repaired_subgraphs,
        rejected_subgraphs,
        repair_invocations,
        full_graph_redecoded: false,
        nquins,
    }
}

/// Fail-closed Dual-Phase Cascaded Decoding: errors if any sub-graph fails Phase 2 validation.
pub fn decode_cascaded_strict(draft: &str) -> Result<CascadedDecodeResult, CascadedDecodeError> {
    let result = decode_cascaded(draft);
    if !result.rejected_subgraphs.is_empty() {
        return Err(CascadedDecodeError {
            rejected: result.rejected_subgraphs,
        });
    }
    Ok(result)
}

/// Byte and lexical-token compression summary comparing raw WGSL vs equivalent `.q42` mutation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressionMetrics {
    pub raw_wgsl_bytes: usize,
    pub q42_mutation_bytes: usize,
    pub raw_wgsl_tokens: usize,
    pub q42_mutation_tokens: usize,
    pub byte_ratio: f64,
    pub token_ratio: f64,
}

/// Deterministic BPE-approximate token count for WGSL shaders and `.q42` mutation specs.
///
/// Splits identifiers on `_`/camel-case boundaries (long runs chunked at 8 bytes), numeric
/// literals per run, and single punctuation operators as 1 token each.
pub fn estimate_token_count(source: &str) -> usize {
    let bytes = source.as_bytes();
    let mut i = 0usize;
    let mut tokens = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b.is_ascii_alphabetic() {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() && !(bytes[i].is_ascii_uppercase() && bytes[i - 1].is_ascii_lowercase())) {
                i += 1;
            }
            let len = i - start;
            tokens += (len + 7) / 8;
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.' || bytes[i] == b'u' || bytes[i] == b'f' || bytes[i] == b'x' || bytes[i] == b'e' || bytes[i] == b'E') {
                i += 1;
            }
            let len = i - start;
            tokens += (len + 3) / 4;
            continue;
        }
        tokens += 1;
        i += 1;
    }
    tokens
}

/// Compute byte and token compression metrics between raw WGSL and an equivalent `.q42` mutation.
pub fn measure_compression(raw_wgsl: &str, q42_mutation: &str) -> CompressionMetrics {
    let raw_wgsl_bytes = raw_wgsl.len();
    let q42_mutation_bytes = q42_mutation.len();
    let raw_wgsl_tokens = estimate_token_count(raw_wgsl);
    let q42_mutation_tokens = estimate_token_count(q42_mutation);
    let byte_ratio = if q42_mutation_bytes == 0 {
        0.0
    } else {
        raw_wgsl_bytes as f64 / q42_mutation_bytes as f64
    };
    let token_ratio = if q42_mutation_tokens == 0 {
        0.0
    } else {
        raw_wgsl_tokens as f64 / q42_mutation_tokens as f64
    };
    CompressionMetrics {
        raw_wgsl_bytes,
        q42_mutation_bytes,
        raw_wgsl_tokens,
        q42_mutation_tokens,
        byte_ratio,
        token_ratio,
    }
}

/// Return `estimated_tokens(raw_wgsl) / estimated_tokens(q42_mutation)`.
pub fn token_compression_ratio(raw_wgsl: &str, q42_mutation: &str) -> f64 {
    measure_compression(raw_wgsl, q42_mutation).token_ratio
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specialized_libs::computational_geometry::allocation_counter::assert_zero_alloc;

    const RAW_PBR_WGSL: &str = r#"
struct PbrUniforms {
    base_color: vec4<f32>,
    roughness: f32,
    metallic: f32,
    coat_weight: f32,
    coat_ior: f32,
    moisture: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};
@group(0) @binding(0) var<uniform> mat: PbrUniforms;
@group(0) @binding(1) var<storage, read> lights: array<vec4<f32>>;
fn distribution_ggx(n_dot_h: f32, rough: f32) -> f32 {
    let a = rough * rough;
    let a2 = a * a;
    let denom = (n_dot_h * n_dot_h) * (a2 - 1.0) + 1.0;
    return a2 / max(3.14159265 * denom * denom, 0.0001);
}
fn geometry_schlick_ggx(n_dot_v: f32, rough: f32) -> f32 {
    let r = rough + 1.0;
    let k = (r * r) * 0.125;
    return n_dot_v / max(n_dot_v * (1.0 - k) + k, 0.0001);
}
fn fresnel_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
    let t = clamp(1.0 - cos_theta, 0.0, 1.0);
    let t2 = t * t;
    return f0 + (vec3<f32>(1.0) - f0) * (t2 * t2 * t);
}
fn eval_openpbr(n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
    let h = normalize(v + l);
    let n_dot_l = max(dot(n, l), 0.0);
    let n_dot_v = max(dot(n, v), 0.0001);
    let n_dot_h = max(dot(n, h), 0.0);
    let wet_dark = mix(1.0, 0.48, mat.moisture);
    let rough_eff = mix(mat.roughness, 0.06, mat.moisture);
    let f0_dielectric = vec3<f32>(pow((mat.coat_ior - 1.0) / (mat.coat_ior + 1.0), 2.0));
    let f0 = mix(f0_dielectric, mat.base_color.xyz, mat.metallic);
    let d = distribution_ggx(n_dot_h, rough_eff);
    let g = geometry_schlick_ggx(n_dot_v, rough_eff) * geometry_schlick_ggx(n_dot_l, rough_eff);
    let f = fresnel_schlick(max(dot(h, v), 0.0), f0);
    let spec = (d * g * f) / max(4.0 * n_dot_v * n_dot_l, 0.0001);
    let kd = (vec3<f32>(1.0) - f) * (1.0 - mat.metallic);
    let diff = kd * mat.base_color.xyz * wet_dark * 0.31830989;
    return (diff + spec) * n_dot_l * (1.0 + mat.coat_weight * 0.15);
}
"#;

    const RAW_RAYMARCH_WGSL: &str = r#"
struct RayParams {
    origin: vec3<f32>,
    _pad0: f32,
    dir: vec3<f32>,
    max_dist: f32,
    sun_dir: vec3<f32>,
    density: f32,
};
@group(0) @binding(0) var<uniform> params: RayParams;
fn sdf_field(p: vec3<f32>) -> f32 {
    let sphere = length(p) - 1.0;
    let ripple = sin(p.x * 3.0) * sin(p.z * 3.0) * 0.08;
    return sphere + ripple;
}
fn estimate_normal(p: vec3<f32>) -> vec3<f32> {
    let e = 0.002;
    let dx = sdf_field(p + vec3<f32>(e, 0.0, 0.0)) - sdf_field(p - vec3<f32>(e, 0.0, 0.0));
    let dy = sdf_field(p + vec3<f32>(0.0, e, 0.0)) - sdf_field(p - vec3<f32>(0.0, e, 0.0));
    let dz = sdf_field(p + vec3<f32>(0.0, 0.0, e)) - sdf_field(p - vec3<f32>(0.0, 0.0, e));
    return normalize(vec3<f32>(dx, dy, dz));
}
fn march_holographic() -> vec4<f32> {
    var t = 0.0;
    var step_idx = 0u;
    loop {
        if (step_idx >= 24u || t > params.max_dist) { break; }
        let p = params.origin + params.dir * t;
        let d = sdf_field(p);
        if (d < 0.001) {
            let n = estimate_normal(p);
            let ndl = max(dot(n, normalize(params.sun_dir)), 0.0);
            let col = vec3<f32>(0.18, 0.44, 0.62) * (0.15 + 0.85 * ndl);
            return vec4<f32>(col * exp(-t * params.density), 1.0);
        }
        t = t + max(d, 0.02);
        step_idx = step_idx + 1u;
    }
    return vec4<f32>(0.02, 0.04, 0.08, 0.0);
}
"#;

    #[test]
    fn valid_batch_bypasses_phase2_repair_completely() {
        let draft = "\
@node sky frame=WorldSpace unit=W.sr-1.m-2.nm-1 steps=16 loop_max=31 depth_read=false conserve=true
@node water frame=WorldSpace unit=W.sr-1.m-2.nm-1 steps=24 loop_max=31 depth_read=false conserve=true energy_ratio=0.92
@set rock rough=0.45 metal=0.05 moisture=0.82 ior=1.52
";
        let res = decode_cascaded_strict(draft).expect("all valid");
        assert_eq!(res.repair_invocations, 0);
        assert!(!res.full_graph_redecoded);
        assert_eq!(res.valid_untouched_subgraphs, vec!["sky", "water", "rock"]);
        assert!(res.repaired_subgraphs.is_empty());
        assert!(res.nquins.iter().all(|q| q.verify_ecc_parity()));
    }

    #[test]
    fn localized_repair_fixes_only_invalid_subgraph_without_touching_valid_siblings() {
        let draft = "\
@node sky frame=WorldSpace unit=W.sr-1.m-2.nm-1 steps=16 loop_max=31 depth_read=false conserve=true
@node fog frame=world unit=spectral_radiance steps=64
@node rock frame=TangentSpace unit=W.m-2 steps=8 loop_max=16 depth_read=false conserve=true
";
        let res = decode_cascaded_strict(draft).expect("repairable");
        assert!(!res.full_graph_redecoded);
        assert_eq!(res.valid_untouched_subgraphs, vec!["sky", "rock"]);
        assert_eq!(res.repair_invocations, 1);
        assert_eq!(res.repaired_subgraphs.len(), 1);
        assert_eq!(res.repaired_subgraphs[0].subgraph_id, "fog");
        let actions = &res.repaired_subgraphs[0].actions;
        assert!(actions.iter().any(|a| matches!(a, RepairAction::ClampedRaymarchSteps { from: 64, to: 31 })));
        assert!(actions.iter().any(|a| matches!(a, RepairAction::NormalizedFrameAlias { to: RefFrame::WorldSpace, .. })));
        assert!(actions.iter().any(|a| matches!(a, RepairAction::NormalizedUnitAlias { to: SiUnits9::SPECTRAL_RADIANCE, .. })));
        assert!(res.nquins.iter().all(|q| q.verify_ecc_parity()));
    }

    #[test]
    fn unrecoverable_violations_fail_closed() {
        let bad_unit = "@bind b1 src=rad dst=scalar op=add frame=WorldSpace src_unit=W.sr-1.m-2.nm-1 dst_unit=1";
        let err = decode_cascaded_strict(bad_unit).unwrap_err();
        assert!(matches!(err.rejected[0].violations[0], ViolationKind::SiUnitMismatch { .. }));

        let bad_frame = "@bind b2 src=a dst=b op=add src_frame=WorldSpace dst_frame=ViewSpace";
        let err = decode_cascaded_strict(bad_frame).unwrap_err();
        assert!(matches!(err.rejected[0].violations[0], ViolationKind::FrameMismatch { .. }));

        let bad_energy = "@node blow frame=WorldSpace unit=W.m-2 loop_max=16 depth_read=false conserve=true energy_ratio=1.25";
        let err = decode_cascaded_strict(bad_energy).unwrap_err();
        assert!(matches!(err.rejected[0].violations[0], ViolationKind::ConservationViolation { .. }));

        let bad_membrane = "@node rogue frame=WorldSpace unit=W.m-2 loop_max=16 depth_read=true conserve=true";
        let err = decode_cascaded_strict(bad_membrane).unwrap_err();
        assert!(matches!(err.rejected[0].violations[0], ViolationKind::MembraneEscape { .. }));

        let bad_parity = "@nquin p1 0x11 0x22 0x33 parity=0xdeadbeef";
        let err = decode_cascaded_strict(bad_parity).unwrap_err();
        assert!(matches!(err.rejected[0].violations[0], ViolationKind::ParityMismatch { .. }));
    }

    #[test]
    fn zero_heap_scan_draft_nquins_passes_assert_zero_alloc() {
        let s = 0x11u64;
        let p = 0x22u64;
        let o = 0x33u64;
        let expected_parity = NQuin::calculate_parity(s, p, o, C_Q42_MUTATION_PLANE, 7);
        let draft = format!("@nquin e1 0x11 0x22 0x33 clock=7 parity={expected_parity:#x}\n");
        let mut buf = [NQuin::default(); 4];
        let mut count = 0usize;
        assert_zero_alloc("cascaded_q42_decode::scan_draft_nquins", || {
            count = scan_draft_nquins(&draft, &mut buf).expect("zero-heap scan");
        });
        assert_eq!(count, 1);
        assert!(buf[0].verify_ecc_parity());
        assert_eq!(buf[0].metadata, 7);

        let corrupted = "@nquin e1 0x11 0x22 0x33 clock=7 parity=0x1\n";
        assert!(matches!(
            scan_draft_nquins(corrupted, &mut buf),
            Err(DraftScanError::ParityMismatch { line: 1 })
        ));
    }

    #[test]
    fn token_compression_hits_10x_to_30x_band_on_realistic_wgsl() {
        let pbr_full_mut = "\
@node rock_pbr target=rock.wgsl frame=WorldSpace unit=W.sr-1.m-2.nm-1 steps=16 loop_max=31 depth_read=false conserve=true
@set rock_pbr rough=0.22 metal=0.04 ior=1.52 coat=0.82 moisture=0.82";
        let pbr_metrics = measure_compression(RAW_PBR_WGSL, pbr_full_mut);
        eprintln!("PBR full mutation compression: {pbr_metrics:?}");
        assert!(
            (10.0..=30.0).contains(&pbr_metrics.token_ratio),
            "PBR full compression ratio {} outside 10x..=30x ({pbr_metrics:?})",
            pbr_metrics.token_ratio
        );

        let pbr_delta = "@set rock rough=0.22 metal=0.04 ior=1.52 coat=0.82 moisture=0.82";
        let pbr_delta_metrics = measure_compression(RAW_PBR_WGSL, pbr_delta);
        eprintln!("PBR @set delta compression: {pbr_delta_metrics:?}");
        assert!(pbr_delta_metrics.token_ratio >= 10.0);

        let ray_mut = "@node holo frame=WorldSpace unit=W.sr-1.m-2.nm-1 steps=24 loop_max=31 depth_read=false conserve=true";
        let ray_metrics = measure_compression(RAW_RAYMARCH_WGSL, ray_mut);
        eprintln!("Raymarch mutation compression: {ray_metrics:?}");
        assert!(
            (10.0..=30.0).contains(&ray_metrics.token_ratio),
            "Raymarch compression ratio {} outside 10x..=30x ({ray_metrics:?})",
            ray_metrics.token_ratio
        );
    }

    #[cfg(all(not(target_arch = "wasm32"), feature = "wgsl-forge"))]
    #[test]
    fn converts_cleanly_with_ns_wp3_ontological_verify_types() {
        let u = SiUnits9::SPECTRAL_RADIANCE;
        let v: crate::wgsl_forge::ontological_verify::SiUnitVector = u.into();
        assert_eq!(SiUnits9::from(v), u);
        let f = RefFrame::GeocentricECEF;
        let cf: crate::wgsl_forge::ontological_verify::CoordFrame = f.into();
        assert_eq!(RefFrame::from(cf), f);
    }

    #[test]
    fn round1_regressions_empty_transform_coat_ior_alias_and_scan_equivalence() {
        // 1. Empty transform= must NOT bypass FrameMismatch.
        let empty_tx = "@bind b src=a dst=b op=add src_frame=WorldSpace dst_frame=ViewSpace transform=";
        let err = decode_cascaded_strict(empty_tx).unwrap_err();
        assert!(matches!(err.rejected[0].violations[0], ViolationKind::FrameMismatch { .. }));

        // 2. coat_ior=1.52 accepted, coat_ior=0.5 rejected.
        assert!(decode_cascaded_strict("@set rock coat_ior=1.52").is_ok());
        assert!(decode_cascaded_strict("@set rock coat_ior=0.5").is_err());

        // Nit: Bind preserves raw alias string.
        let aliased = decode_cascaded_strict("@bind b src=a dst=b src_frame=world dst_frame=WorldSpace src_unit=spectral_radiance dst_unit=W.sr-1.m-2.nm-1").unwrap();
        assert!(aliased.repaired_subgraphs[0].actions.iter().any(|a| matches!(a, RepairAction::NormalizedFrameAlias { from, .. } if from == "world")));
        assert!(aliased.repaired_subgraphs[0].actions.iter().any(|a| matches!(a, RepairAction::NormalizedUnitAlias { from, .. } if from == "spectral_radiance")));

        // 3. scan_draft_nquins matches parse_draft_mutations bit-for-bit across all token forms.
        let equiv_draft = "\
@nquin d1 42 urn:p:int 123 ctx=7 clock=9
@nquin d2 urn:s:bool urn:p:b true ctx=urn:c:1 meta=0x1A
@nquin d3 0xab 0XCD 1.5 ctx=0X0F clock=3
@nquin d4 urn:s:f urn:p:f false
";
        let ast_quins = decode_cascaded_strict(equiv_draft).expect("ast decode").nquins;
        let mut scan_buf = [NQuin::default(); 8];
        let mut scan_len = 0usize;
        assert_zero_alloc("cascaded_q42_decode::scan_equivalence", || {
            scan_len = scan_draft_nquins(equiv_draft, &mut scan_buf).expect("scan decode");
        });
        assert_eq!(scan_len, ast_quins.len());
        assert_eq!(&scan_buf[..scan_len], ast_quins.as_slice());
        assert!(scan_buf[..scan_len].iter().all(|q| q.verify_ecc_parity()));
    }

    #[test]
    fn round3_regressions_duplicate_node_and_bind_keys_fail_closed() {
        for bad in [
            "@node n frame=WorldSpace frame=Mars loop_max=16 depth_read=false conserve=true",
            "@node n unit=W.m-2 unit=bogus_unit loop_max=16 depth_read=false conserve=true",
            "@node n depth_read=true depth_read=false loop_max=16 conserve=true",
            "@node n conserve=false conserve=true loop_max=16 depth_read=false",
            "@node n energy_ratio=99.0 energy_ratio=0.5 loop_max=16 depth_read=false conserve=true",
            "@node n loop_max=0 loop_max=16 depth_read=false conserve=true",
            "@bind b src=a dst=c src_frame=WorldSpace src_frame=ViewSpace",
            "@bind b src=a dst=c frame=WorldSpace src_frame=WorldSpace",
        ] {
            assert!(
                decode_cascaded_strict(bad).is_err(),
                "expected fail-closed rejection for: {bad}"
            );
        }
        // Single unknown frame token still routes cleanly to UnknownFrame in shacl_repair.
        let err = decode_cascaded_strict("@node n frame=Mars loop_max=16 depth_read=false conserve=true").unwrap_err();
        assert!(matches!(err.rejected[0].violations[0], ViolationKind::UnknownFrame { .. }));
    }
}
