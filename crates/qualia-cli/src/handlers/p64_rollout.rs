// Copyright (c) 2026 Timothy Charles Holborn. Licensed under CC BY-NC-ND 4.0 during active development, transitioning to finite-recoupment commercial licensing (https://github.com/mediaprophet/license — free for natural persons; preserving moral and material interests under UDHR Art. 27(2) and ICESCR Art. 15(1)(c)).

//! CLI handlers for `score-rollout` and `pack-p64` (`224B` header + `3,309B` `ML-DSA-65` sig + weights).

#![forbid(unsafe_code)]

use std::fs;
use std::io::Read as _;
use std::path::Path;
use ml_dsa::{ExpandedSigningKey, MlDsa65};
use qualia_p64_runtime::{
    q_hash, sign_p64_cartridge_manifest, verify_p64_cartridge_manifest, ActiveCue64,
    HostFamilyArch, P64CartridgeManifestHeader, P64ExecutionModality, ML_DSA_65_SIG_LEN,
    P64_MANIFEST_HEADER_BYTES, P64_MANIFEST_MAGIC, P64_MANIFEST_VERSION,
};
use qualia_p64_scorer::{
    score_rollout, BiomechRange, DomainRuleSet, EmfSampleBps, RolloutInput, RolloutScoreReport,
    TrunkRuleSet, DEFAULT_FORBIDDEN_TOKENS, DEFAULT_PROVENANCE_PREDICATES,
    REASON_ANTI_SUB_SUBSTITUTION, REASON_FORBIDDEN_OWL_TYPING, REASON_INVALID_EVIDENCE_FLAG,
    REASON_MISSING_ABSTENTION, REASON_MISSING_PREFIX, REASON_MISSING_VIBE_BLOCK,
    REASON_SYNTAX_UNBALANCED,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const SIGNED_P64_PREFIX_BYTES: usize = P64_MANIFEST_HEADER_BYTES + ML_DSA_65_SIG_LEN;
const DEFAULT_MAX_GROUND_GAP_MM: u32 = 50;
pub const SCHEMA_SCORE_ROLLOUT: &str = "qualia.p64.rollout_score/v1";

#[derive(Default, Deserialize)]
struct TrunkRulesFile { max_ground_gap_mm: Option<u32>, required_provenance: Option<Vec<String>>, forbidden_tokens: Option<Vec<String>> }
#[derive(Default, Deserialize)]
struct BiomechRangeFile { max_posture_id: u16, max_speed_q16: i32 }
#[derive(Default, Deserialize)]
struct DomainRulesFile {
    #[serde(default)] required_botanical_traits: Vec<String>, #[serde(default)] required_bio_class_tokens: Vec<String>,
    #[serde(default)] required_mother_tongue_tags: Vec<String>, #[serde(default)] forbidden_substitution_tokens: Vec<String>,
    #[serde(default)] out_of_evidence: u8, max_posture_id: Option<u16>, max_speed_q16: Option<i32>,
    biomech_range: Option<BiomechRangeFile>,
}
#[derive(Deserialize)]
struct EmfSampleFile { albedo_bps: u32, absorptivity_bps: u32, transmissivity_bps: u32 }
#[derive(Deserialize)]
struct ActiveCueFile {
    #[serde(default)] source_entity_id: u64, valid_horizon_ms: u32, target_posture_id: u16,
    #[serde(default)] cue_flags: u16, #[serde(default)] acoustic_call_uri_hash: u64, locomotion_vector_q16: [i32; 4],
}
#[derive(Deserialize)]
struct RolloutInputFile {
    text: String, #[serde(default)] aabb_min_y_mm: i32, #[serde(default)] terrain_y_mm: i32,
    #[serde(default)] emf_samples: Vec<EmfSampleFile>, cue: Option<ActiveCueFile>,
}
#[derive(Serialize)]
struct RolloutScoreJson {
    total_bps: u32, js_leak_rejected: bool, syntax_bps: u32, grounding_bps: u32, emf_bps: u32,
    provenance_bps: u32, anti_sub_bps: u32, abstention_bps: u32, cue_bps: u32, passed: bool,
    reason_flags: u32, report_digest_hex: String,
}
impl From<RolloutScoreReport> for RolloutScoreJson {
    fn from(r: RolloutScoreReport) -> Self {
        Self {
            total_bps: r.total_bps, js_leak_rejected: r.js_leak_rejected, syntax_bps: r.syntax_bps,
            grounding_bps: r.grounding_bps, emf_bps: r.emf_bps, provenance_bps: r.provenance_bps,
            anti_sub_bps: r.anti_sub_bps, abstention_bps: r.abstention_bps, cue_bps: r.cue_bps,
            passed: r.passed, reason_flags: r.reason_flags, report_digest_hex: hex::encode(r.report_digest()),
        }
    }
}
#[derive(Deserialize)]
struct ForgeRolloutRequest {
    domain_uri: String, host_profile: String, output_text: String, maturity: String,
    shacl_valid: bool, #[serde(default)] claims_human_attested: bool,
    #[serde(default)] u_p64: u64, #[serde(default)] u_q42: u64,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum StdinScoreRequest {
    Envelope { trunk_rules: TrunkRulesFile, domain_rules: DomainRulesFile, input: RolloutInputFile },
    Forge(ForgeRolloutRequest),
}
#[derive(Serialize)]
struct ForgeRolloutResponse {
    schema: &'static str, domain_uri: String, host_profile: String, syntax_valid: bool,
    shacl_valid: bool, anti_substitution_ok: bool, abstention_ok: bool, passed: bool,
    score_bps: u32, u_p64: u64, u_q42: u64, total_bps: u32, js_leak_rejected: bool,
    syntax_bps: u32, grounding_bps: u32, emf_bps: u32, provenance_bps: u32, anti_sub_bps: u32,
    abstention_bps: u32, cue_bps: u32, reason_flags: u32, report_digest_hex: String,
}
/// Optional v5 cartridge metadata digests and forge energy telemetry for `pack-p64`.
#[derive(Default, Clone, Copy, Debug)]
pub struct PackP64Metadata<'a> {
    pub knowledge_q42_sha256_hex: Option<&'a str>,
    pub rules_q42_sha256_hex: Option<&'a str>,
    pub forge_energy_mwh: Option<u64>,
}

fn split_csv(raw: &str) -> Vec<String> {
    raw.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}
fn parse_kv_pairs(raw: &str) -> Vec<(&str, &str)> {
    raw.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once('=').or_else(|| l.split_once(':')))
        .map(|(k, v)| (k.trim(), v.trim())).collect()
}
fn parse_trunk_rules(raw: &str) -> Result<TrunkRulesFile, Box<dyn std::error::Error>> {
    if raw.trim_start().starts_with('{') { return Ok(serde_json::from_str(raw)?); }
    let mut cfg = TrunkRulesFile::default();
    for (k, v) in parse_kv_pairs(raw) {
        match k {
            "max_ground_gap_mm" => cfg.max_ground_gap_mm = Some(v.parse()?),
            "required_provenance" => cfg.required_provenance = Some(split_csv(v)),
            "forbidden_tokens" => cfg.forbidden_tokens = Some(split_csv(v)),
            _ => {}
        }
    }
    Ok(cfg)
}
fn parse_domain_rules(raw: &str) -> Result<DomainRulesFile, Box<dyn std::error::Error>> {
    if raw.trim_start().starts_with('{') { return Ok(serde_json::from_str(raw)?); }
    let mut cfg = DomainRulesFile::default();
    for (k, v) in parse_kv_pairs(raw) {
        match k {
            "required_botanical_traits" => cfg.required_botanical_traits = split_csv(v),
            "required_bio_class_tokens" => cfg.required_bio_class_tokens = split_csv(v),
            "required_mother_tongue_tags" => cfg.required_mother_tongue_tags = split_csv(v),
            "forbidden_substitution_tokens" => cfg.forbidden_substitution_tokens = split_csv(v),
            "out_of_evidence" => cfg.out_of_evidence = v.parse()?,
            "max_posture_id" => cfg.max_posture_id = Some(v.parse()?),
            "max_speed_q16" => cfg.max_speed_q16 = Some(v.parse()?),
            _ => {}
        }
    }
    Ok(cfg)
}
fn parse_rollout_input(raw: &str) -> Result<RolloutInputFile, Box<dyn std::error::Error>> {
    if raw.trim_start().starts_with('{') { return Ok(serde_json::from_str(raw)?); }
    let mut inp = RolloutInputFile { text: raw.to_string(), aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: Vec::new(), cue: None };
    for line in raw.lines().map(str::trim) {
        let Some((k, v)) = line.strip_prefix('#').and_then(|b| b.trim().split_once('=')) else { continue };
        match k.trim() {
            "aabb_min_y_mm" => inp.aabb_min_y_mm = v.trim().parse()?,
            "terrain_y_mm" => inp.terrain_y_mm = v.trim().parse()?,
            "emf" => {
                let p: Vec<&str> = v.split(',').map(str::trim).collect();
                if p.len() != 3 { return Err("emf metadata must be albedo,absorptivity,transmissivity".into()); }
                inp.emf_samples.push(EmfSampleFile { albedo_bps: p[0].parse()?, absorptivity_bps: p[1].parse()?, transmissivity_bps: p[2].parse()? });
            }
            "cue" => {
                let p: Vec<&str> = v.split(',').map(str::trim).collect();
                if p.len() != 8 { return Err("cue metadata must have 8 integer fields".into()); }
                inp.cue = Some(ActiveCueFile {
                    source_entity_id: p[0].parse()?, valid_horizon_ms: p[1].parse()?, target_posture_id: p[2].parse()?,
                    cue_flags: p[3].parse()?, acoustic_call_uri_hash: 0,
                    locomotion_vector_q16: [p[4].parse()?, p[5].parse()?, p[6].parse()?, p[7].parse()?],
                });
            }
            _ => {}
        }
    }
    Ok(inp)
}

fn evaluate_configs(trunk_cfg: &TrunkRulesFile, domain_cfg: &DomainRulesFile, input_cfg: &RolloutInputFile) -> RolloutScoreReport {
    let prov: Vec<&str> = trunk_cfg.required_provenance.as_ref().map(|v| v.iter().map(String::as_str).collect()).unwrap_or_else(|| DEFAULT_PROVENANCE_PREDICATES.to_vec());
    let forbid: Vec<&str> = trunk_cfg.forbidden_tokens.as_ref().map(|v| v.iter().map(String::as_str).collect()).unwrap_or_else(|| DEFAULT_FORBIDDEN_TOKENS.to_vec());
    let (bot, bio): (Vec<&str>, Vec<&str>) = (domain_cfg.required_botanical_traits.iter().map(String::as_str).collect(), domain_cfg.required_bio_class_tokens.iter().map(String::as_str).collect());
    let (lang, subs): (Vec<&str>, Vec<&str>) = (domain_cfg.required_mother_tongue_tags.iter().map(String::as_str).collect(), domain_cfg.forbidden_substitution_tokens.iter().map(String::as_str).collect());
    let biomech_range = match &domain_cfg.biomech_range {
        Some(b) => BiomechRange { max_posture_id: b.max_posture_id, max_speed_q16: b.max_speed_q16 },
        None => BiomechRange { max_posture_id: domain_cfg.max_posture_id.unwrap_or(0), max_speed_q16: domain_cfg.max_speed_q16.unwrap_or(0) },
    };
    let emf: Vec<EmfSampleBps> = input_cfg.emf_samples.iter().map(|s| EmfSampleBps { albedo_bps: s.albedo_bps, absorptivity_bps: s.absorptivity_bps, transmissivity_bps: s.transmissivity_bps }).collect();
    let cue = input_cfg.cue.as_ref().map(|c| ActiveCue64 {
        source_entity_id: c.source_entity_id, valid_horizon_ms: c.valid_horizon_ms, target_posture_id: c.target_posture_id,
        cue_flags: c.cue_flags, acoustic_call_uri_hash: c.acoustic_call_uri_hash, locomotion_vector_q16: c.locomotion_vector_q16, reserved: [0u8; 24],
    });
    let trunk = TrunkRuleSet { max_ground_gap_mm: trunk_cfg.max_ground_gap_mm.unwrap_or(DEFAULT_MAX_GROUND_GAP_MM), required_provenance: &prov, forbidden_tokens: &forbid };
    let domain = DomainRuleSet { required_botanical_traits: &bot, required_bio_class_tokens: &bio, required_mother_tongue_tags: &lang, forbidden_substitution_tokens: &subs, out_of_evidence: domain_cfg.out_of_evidence, biomech_range };
    score_rollout(&trunk, &domain, &RolloutInput { text: &input_cfg.text, aabb_min_y_mm: input_cfg.aabb_min_y_mm, terrain_y_mm: input_cfg.terrain_y_mm, emf_samples: &emf, cue: cue.as_ref() })
}

/// Loads rule sets and rollout input, returning deterministic basis-point JSON.
pub fn score_rollout_to_json(
    trunk_rules_path: &Path, domain_rules_path: &Path, input_path: &Path,
) -> Result<String, Box<dyn std::error::Error>> {
    let trunk_cfg = parse_trunk_rules(&fs::read_to_string(trunk_rules_path)?)?;
    let domain_cfg = parse_domain_rules(&fs::read_to_string(domain_rules_path)?)?;
    let input_cfg = parse_rollout_input(&fs::read_to_string(input_path)?)?;
    Ok(serde_json::to_string_pretty(&RolloutScoreJson::from(evaluate_configs(&trunk_cfg, &domain_cfg, &input_cfg)))?)
}

/// Scores a `--stdin-json` request matching either `synth-p64-forge` or explicit rule envelopes.
pub fn score_rollout_stdin_json_str(raw: &str) -> Result<String, Box<dyn std::error::Error>> {
    match serde_json::from_str::<StdinScoreRequest>(raw)? {
        StdinScoreRequest::Envelope { trunk_rules, domain_rules, input } => {
            Ok(serde_json::to_string_pretty(&RolloutScoreJson::from(evaluate_configs(&trunk_rules, &domain_rules, &input)))?)
        }
        StdinScoreRequest::Forge(req) => {
            let domain_cfg = DomainRulesFile { out_of_evidence: u8::from(req.maturity == "env:DraftScaffold"), ..Default::default() };
            let input_cfg = RolloutInputFile { text: req.output_text, aabb_min_y_mm: 0, terrain_y_mm: 0, emf_samples: Vec::new(), cue: None };
            let r = evaluate_configs(&TrunkRulesFile::default(), &domain_cfg, &input_cfg);
            let syntax_valid = (r.reason_flags & (REASON_SYNTAX_UNBALANCED | REASON_MISSING_VIBE_BLOCK | REASON_MISSING_PREFIX | REASON_FORBIDDEN_OWL_TYPING)) == 0 && !r.js_leak_rejected;
            let anti_substitution_ok = !r.js_leak_rejected && (r.reason_flags & (REASON_FORBIDDEN_OWL_TYPING | REASON_ANTI_SUB_SUBSTITUTION)) == 0;
            let draft_claim_conflict = req.maturity == "env:DraftScaffold" && req.claims_human_attested;
            let abstention_ok = (r.reason_flags & (REASON_MISSING_ABSTENTION | REASON_INVALID_EVIDENCE_FLAG)) == 0 && !draft_claim_conflict;
            let score_bps = if draft_claim_conflict { r.total_bps.saturating_sub(r.abstention_bps) } else { r.total_bps };
            let resp = ForgeRolloutResponse {
                schema: SCHEMA_SCORE_ROLLOUT, domain_uri: req.domain_uri, host_profile: req.host_profile,
                syntax_valid, shacl_valid: req.shacl_valid, anti_substitution_ok, abstention_ok,
                passed: r.passed && req.shacl_valid && syntax_valid && anti_substitution_ok && abstention_ok,
                score_bps, u_p64: req.u_p64, u_q42: req.u_q42, total_bps: r.total_bps, js_leak_rejected: r.js_leak_rejected,
                syntax_bps: r.syntax_bps, grounding_bps: r.grounding_bps, emf_bps: r.emf_bps, provenance_bps: r.provenance_bps,
                anti_sub_bps: r.anti_sub_bps, abstention_bps: r.abstention_bps, cue_bps: r.cue_bps,
                reason_flags: r.reason_flags, report_digest_hex: hex::encode(r.report_digest()),
            };
            Ok(serde_json::to_string_pretty(&resp)?)
        }
    }
}

pub fn handle_score_rollout_stdin_json() -> Result<(), Box<dyn std::error::Error>> {
    let mut raw = String::new();
    std::io::stdin().read_to_string(&mut raw)?;
    println!("{}", score_rollout_stdin_json_str(&raw)?);
    Ok(())
}

pub fn handle_score_rollout(trunk_rules_path: &Path, domain_rules_path: &Path, input_path: &Path) -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", score_rollout_to_json(trunk_rules_path, domain_rules_path, input_path)?);
    Ok(())
}

fn parse_hex32(raw: &str, flag: &str) -> Result<[u8; 32], Box<dyn std::error::Error>> {
    let decoded = hex::decode(raw.trim().strip_prefix("0x").unwrap_or(raw.trim())).map_err(|e| format!("invalid {flag} hex: {e}"))?;
    if decoded.len() != 32 { return Err(format!("{flag} must decode to 32 bytes (got {})", decoded.len()).into()); }
    Ok(read_arr(&decoded))
}
fn parse_seed_or_entropy(seed_hex: Option<&str>) -> Result<[u8; 32], Box<dyn std::error::Error>> {
    if let Some(raw) = seed_hex { return parse_hex32(raw, "--seed-hex"); }
    let mut seed = [0u8; 32];
    getrandom::fill(&mut seed).map_err(|e| format!("OS entropy failure: {e}"))?;
    Ok(seed)
}
fn parse_matryoshka_lods(raw: &str) -> Result<[u64; 4], Box<dyn std::error::Error>> {
    let parts: Vec<&str> = raw.split(',').map(str::trim).collect();
    if parts.len() != 4 { return Err(format!("--matryoshka-lods must have 4 offsets L3,L2,L1,L0 (got {})", parts.len()).into()); }
    let mut lods = [0u64; 4];
    for (dst, s) in lods.iter_mut().zip(parts.iter()) { *dst = s.replace('_', "").parse::<u64>().map_err(|e| format!("invalid LoD offset '{s}': {e}"))?; }
    Ok(lods)
}
fn parse_host_arch(raw: &str) -> Result<HostFamilyArch, Box<dyn std::error::Error>> {
    let norm: String = raw.trim().chars().filter(|c| !matches!(c, '-' | '_' | '.')).flat_map(char::to_lowercase).collect();
    match norm.as_str() {
        "1" | "qwen4" | "qwen4hybridgdnmoe" => Ok(HostFamilyArch::Qwen4HybridGdnMoe),
        "2" | "gemma4" | "gemma4unifiedmoe" => Ok(HostFamilyArch::Gemma4UnifiedMoe),
        "3" | "qwen35" | "qwen35compactvlm" => Ok(HostFamilyArch::Qwen35CompactVlm),
        "4" | "qualiamicro" | "qualiamicrop64" | "qualiamicro64" => Ok(HostFamilyArch::QualiaMicroP64),
        _ => Err(format!("unknown --host-arch '{raw}'").into()),
    }
}
fn parse_modality(raw: &str) -> Result<P64ExecutionModality, Box<dyn std::error::Error>> {
    let norm: String = raw.trim().chars().filter(|c| !matches!(c, '-' | '_')).flat_map(char::to_lowercase).collect();
    match norm.as_str() {
        "1" | "hostlora" | "hostlorastack" | "lora" => Ok(P64ExecutionModality::HostLoRaStack),
        "2" | "standalone" | "standaloneontology" => Ok(P64ExecutionModality::StandaloneOntology),
        "3" | "behavioural" | "behavioral" | "behaviouralmicromodel" | "behavioralmicromodel" | "micro" => Ok(P64ExecutionModality::BehaviouralMicroModel),
        _ => Err(format!("unknown --modality '{raw}'").into()),
    }
}
fn read_arr<const N: usize>(slice: &[u8]) -> [u8; N] { let mut o = [0u8; N]; o.copy_from_slice(slice); o }
fn sha256_bytes(data: &[u8]) -> [u8; 32] { read_arr(&Sha256::digest(data)) }

pub fn encode_p64_header_le(h: &P64CartridgeManifestHeader) -> [u8; P64_MANIFEST_HEADER_BYTES] {
    let mut o = Vec::with_capacity(P64_MANIFEST_HEADER_BYTES);
    o.extend_from_slice(&h.magic); o.extend_from_slice(&h.version.to_le_bytes());
    o.extend_from_slice(&[h.modality, h.host_arch, h.has_host_backbone, h.active_param_tier]);
    o.extend_from_slice(&h.flags.to_le_bytes()); o.extend_from_slice(&h.reserved0.to_le_bytes());
    o.extend_from_slice(&h.cartridge_uri_qhash.to_le_bytes());
    o.extend_from_slice(&h.cartridge_sha256); o.extend_from_slice(&h.host_backbone_sha256);
    for off in &h.matryoshka_lod_offsets { o.extend_from_slice(&off.to_le_bytes()); }
    o.extend_from_slice(&h.cbor_ld_knowledge_q42_sha256); o.extend_from_slice(&h.shacl_n3_rules_q42_sha256);
    o.extend_from_slice(&h.forge_energy_mwh.to_le_bytes()); o.extend_from_slice(&h.issuer_pk_digest);
    debug_assert_eq!(o.len(), P64_MANIFEST_HEADER_BYTES);
    read_arr(&o)
}
pub fn decode_p64_header_le(b: &[u8; P64_MANIFEST_HEADER_BYTES]) -> P64CartridgeManifestHeader {
    P64CartridgeManifestHeader {
        magic: read_arr(&b[0..4]), version: u16::from_le_bytes(read_arr(&b[4..6])),
        modality: b[6], host_arch: b[7], has_host_backbone: b[8], active_param_tier: b[9],
        flags: u16::from_le_bytes(read_arr(&b[10..12])), reserved0: u32::from_le_bytes(read_arr(&b[12..16])),
        cartridge_uri_qhash: u64::from_le_bytes(read_arr(&b[16..24])),
        cartridge_sha256: read_arr(&b[24..56]), host_backbone_sha256: read_arr(&b[56..88]),
        matryoshka_lod_offsets: [
            u64::from_le_bytes(read_arr(&b[88..96])), u64::from_le_bytes(read_arr(&b[96..104])),
            u64::from_le_bytes(read_arr(&b[104..112])), u64::from_le_bytes(read_arr(&b[112..120])),
        ],
        cbor_ld_knowledge_q42_sha256: read_arr(&b[120..152]), shacl_n3_rules_q42_sha256: read_arr(&b[152..184]),
        forge_energy_mwh: u64::from_le_bytes(read_arr(&b[184..192])), issuer_pk_digest: read_arr(&b[192..224]),
    }
}

/// Packs raw weights with a signed v5 `P64CartridgeManifestHeader` (`224B`) and `ML-DSA-65`
/// signature (`3,309B`), then roundtrip-verifies via `qualia_p64_runtime`.
pub fn handle_pack_p64(
    input: &Path, output: &Path, matryoshka_lods: &str, host_arch: &str,
    modality: &str, host_sha256_hex: Option<&str>, seed_hex: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    handle_pack_p64_with_metadata(input, output, matryoshka_lods, host_arch, modality, host_sha256_hex, seed_hex, PackP64Metadata::default())
}

pub fn handle_pack_p64_with_metadata(
    input: &Path, output: &Path, matryoshka_lods: &str, host_arch: &str,
    modality: &str, host_sha256_hex: Option<&str>, seed_hex: Option<&str>, metadata: PackP64Metadata<'_>,
) -> Result<(), Box<dyn std::error::Error>> {
    let weights = fs::read(input).map_err(|e| format!("failed to read input '{}': {e}", input.display()))?;
    if weights.is_empty() { return Err("input weights file must not be empty".into()); }
    let lods = parse_matryoshka_lods(matryoshka_lods)?;
    if lods[3] > weights.len() as u64 {
        return Err(format!("LoD offset L0 ({}) exceeds weights length ({})", lods[3], weights.len()).into());
    }
    let arch = parse_host_arch(host_arch)?;
    let mode = parse_modality(modality)?;
    if matches!((arch, mode), (HostFamilyArch::QualiaMicroP64, P64ExecutionModality::HostLoRaStack)) {
        return Err("QualiaMicroP64 cannot use HostLoRaStack modality".into());
    }
    let (has_host_backbone, host_backbone_sha256) = match host_sha256_hex {
        Some(h) => (1u8, parse_hex32(h, "--host-sha256-hex")?),
        None => (0u8, [0u8; 32]),
    };
    let cbor_ld_knowledge_q42_sha256 = match metadata.knowledge_q42_sha256_hex {
        Some(h) => parse_hex32(h, "--knowledge-q42-sha256-hex")?,
        None => [0u8; 32],
    };
    let shacl_n3_rules_q42_sha256 = match metadata.rules_q42_sha256_hex {
        Some(h) => parse_hex32(h, "--rules-q42-sha256-hex")?,
        None => [0u8; 32],
    };
    let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&parse_seed_or_entropy(seed_hex)?.into());
    let vk = sk.verifying_key().clone();
    let stem = output.file_stem().and_then(|s| s.to_str()).unwrap_or("cartridge");
    let header = P64CartridgeManifestHeader {
        magic: P64_MANIFEST_MAGIC, version: P64_MANIFEST_VERSION, modality: mode.as_u8(),
        host_arch: arch.as_u8(), has_host_backbone, active_param_tier: 0, flags: 0, reserved0: 0,
        cartridge_uri_qhash: q_hash(&format!("qualia://p64/{stem}/v5")),
        cartridge_sha256: sha256_bytes(&weights), host_backbone_sha256, matryoshka_lod_offsets: lods,
        cbor_ld_knowledge_q42_sha256, shacl_n3_rules_q42_sha256,
        forge_energy_mwh: metadata.forge_energy_mwh.unwrap_or(0), issuer_pk_digest: [0u8; 32],
    };
    let (signed, sig) = sign_p64_cartridge_manifest(header, &sk, &vk).map_err(|e| format!("P64 signing failed: {e:?}"))?;
    let mut packed = Vec::with_capacity(SIGNED_P64_PREFIX_BYTES + weights.len());
    packed.extend_from_slice(&encode_p64_header_le(&signed));
    packed.extend_from_slice(&sig);
    packed.extend_from_slice(&weights);
    let rt_hdr = decode_p64_header_le(&read_arr::<P64_MANIFEST_HEADER_BYTES>(&packed[..P64_MANIFEST_HEADER_BYTES]));
    let rt_sig = read_arr::<ML_DSA_65_SIG_LEN>(&packed[P64_MANIFEST_HEADER_BYTES..SIGNED_P64_PREFIX_BYTES]);
    verify_p64_cartridge_manifest(&rt_hdr, &rt_sig, &vk, &signed.issuer_pk_digest).map_err(|e| format!("P64 roundtrip failed: {e:?}"))?;
    if sha256_bytes(&packed[SIGNED_P64_PREFIX_BYTES..]) != rt_hdr.cartridge_sha256 { return Err("P64 payload SHA-256 mismatch".into()); }
    if let Some(parent) = output.parent().filter(|p| !p.as_os_str().is_empty()) { fs::create_dir_all(parent)?; }
    fs::write(output, &packed).map_err(|e| format!("failed to write '{}': {e}", output.display()))?;
    println!("Packed & Verified P64 v5 Cartridge: {} ({} bytes)", output.display(), packed.len());
    println!("  Host Arch: {arch:?} | Modality: {mode:?} | Payload SHA-256: {}", hex::encode(signed.cartridge_sha256));
    println!("  Issuer PK Digest: {}", hex::encode(signed.issuer_pk_digest));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    const ROLLOUT_BODY: &str = "@prefix dcterms: <http://purl.org/dc/terms/> .\n@prefix env: <https://ns.webcivics.net/env#> .\naura AlpineRidgeClearing {\n  dcterms:title \"Alpine Ridge Clearing\"@en-AU ;\n  prov:wasAttributedTo \"qualia://guild/alpine\" ;\n  env:maturityLevel env:FieldObserved ;\n  lic:usageFramework \"CC-BY-NC-ND-4.0\" ;\n  env:traits \"PendulousFalcateLanceolate DoubleSidedAlphaCutoutTranslucency SmoothRibboningMottled 46,XX @en-AU\" ;\n}\n";

    #[test]
    fn score_rollout_cli_determinism_kv_json_and_hard_zero() {
        let dir = tempfile::tempdir().unwrap();
        let (trunk_json, domain_json) = (dir.path().join("trunk.json"), dir.path().join("domain.json"));
        let (trunk_kv, domain_kv) = (dir.path().join("trunk.kv"), dir.path().join("domain.kv"));
        fs::write(&trunk_json, r#"{"max_ground_gap_mm":50}"#).unwrap();
        fs::write(&domain_json, r#"{"required_botanical_traits":["PendulousFalcateLanceolate","DoubleSidedAlphaCutoutTranslucency","SmoothRibboningMottled"],"required_bio_class_tokens":["46,XX"],"required_mother_tongue_tags":["@en-AU"],"forbidden_substitution_tokens":["Pinaceae"],"out_of_evidence":0,"biomech_range":{"max_posture_id":7,"max_speed_q16":131072}}"#).unwrap();
        fs::write(&trunk_kv, "max_ground_gap_mm = 50\n").unwrap();
        fs::write(&domain_kv, "required_botanical_traits = PendulousFalcateLanceolate, SmoothRibboningMottled\nmax_posture_id = 7\nmax_speed_q16 = 131072\n").unwrap();

        let mut baseline = None;
        for host in ["Qwen4", "Gemma4", "Qwen3.5", "QualiaMicroP64"] {
            let inp = dir.path().join(format!("{host}.vibe"));
            fs::write(&inp, format!("# host_arch={host}\n# aabb_min_y_mm=10\n# terrain_y_mm=0\n# emf=3000,5000,2000\n# cue=1,4000,3,1,65536,0,0,0\n{ROLLOUT_BODY}")).unwrap();
            let t0 = Instant::now();
            let out = score_rollout_to_json(&trunk_json, &domain_json, &inp).unwrap();
            assert!(t0.elapsed().as_millis() < 20);
            let parsed: serde_json::Value = serde_json::from_str(&out).unwrap();
            assert_eq!(parsed["total_bps"], 10_000);
            assert_eq!(parsed["passed"], true);
            if let Some(ref b) = baseline { assert_eq!(&out, b); } else { baseline = Some(out); }
        }

        let json_inp = dir.path().join("rollout.json");
        let payload = serde_json::json!({"text": ROLLOUT_BODY, "aabb_min_y_mm": 0, "terrain_y_mm": 0, "emf_samples": [{"albedo_bps": 4000, "absorptivity_bps": 4000, "transmissivity_bps": 2000}], "cue": {"source_entity_id": 1, "valid_horizon_ms": 4000, "target_posture_id": 2, "cue_flags": 0, "acoustic_call_uri_hash": 0, "locomotion_vector_q16": [1000, 0, 0, 0]}});
        fs::write(&json_inp, payload.to_string()).unwrap();
        let kv_out: serde_json::Value = serde_json::from_str(&score_rollout_to_json(&trunk_kv, &domain_kv, &json_inp).unwrap()).unwrap();
        assert_eq!(kv_out["passed"], true);
        assert_eq!(kv_out["total_bps"], 10_000);

        let leak = dir.path().join("leak.vibe");
        fs::write(&leak, format!("{ROLLOUT_BODY}\nnew THREE.BufferGeometry();\n")).unwrap();
        let leak_v: serde_json::Value = serde_json::from_str(&score_rollout_to_json(&trunk_json, &domain_json, &leak).unwrap()).unwrap();
        assert_eq!(leak_v["total_bps"], 0);
        assert_eq!(leak_v["js_leak_rejected"], true);
        assert_eq!(leak_v["passed"], false);
        handle_score_rollout(&trunk_json, &domain_json, &leak).unwrap();
    }

    #[test]
    fn pack_p64_standalone_host_bound_and_tamper_rejection() {
        let dir = tempfile::tempdir().unwrap();
        let (weights_path, weights) = (dir.path().join("weights.bin"), vec![0x5Au8; 1_024]);
        fs::write(&weights_path, &weights).unwrap();
        let (seed_hex, host_hex, zero_hex) = ("22".repeat(32), "ab".repeat(32), "00".repeat(32));
        let sk = ExpandedSigningKey::<MlDsa65>::from_seed(&[0x22u8; 32].into());
        let vk = sk.verifying_key().clone();

        let standalone = dir.path().join("standalone.p64");
        handle_pack_p64(&weights_path, &standalone, "128,256,512,1024", "qualiamicro-p64", "standalone-ontology", None, Some(&seed_hex)).unwrap();
        let raw = fs::read(&standalone).unwrap();
        assert_eq!(raw.len(), SIGNED_P64_PREFIX_BYTES + weights.len());
        let hdr = decode_p64_header_le(&read_arr::<P64_MANIFEST_HEADER_BYTES>(&raw[..P64_MANIFEST_HEADER_BYTES]));
        let sig = read_arr::<ML_DSA_65_SIG_LEN>(&raw[P64_MANIFEST_HEADER_BYTES..SIGNED_P64_PREFIX_BYTES]);
        assert_eq!(hdr.has_host_backbone, 0);
        verify_p64_cartridge_manifest(&hdr, &sig, &vk, &hdr.issuer_pk_digest).unwrap();

        let host_bound = dir.path().join("host.p64");
        handle_pack_p64(&weights_path, &host_bound, "128,256,512,1024", "Qwen4", "host-lora-stack", Some(&host_hex), Some(&seed_hex)).unwrap();
        let h_raw = fs::read(&host_bound).unwrap();
        let h_hdr = decode_p64_header_le(&read_arr::<P64_MANIFEST_HEADER_BYTES>(&h_raw[..P64_MANIFEST_HEADER_BYTES]));
        assert_eq!(h_hdr.has_host_backbone, 1);

        let mut bad_hdr = h_hdr; bad_hdr.matryoshka_lod_offsets[3] += 1;
        let h_sig = read_arr::<ML_DSA_65_SIG_LEN>(&h_raw[P64_MANIFEST_HEADER_BYTES..SIGNED_P64_PREFIX_BYTES]);
        assert!(verify_p64_cartridge_manifest(&bad_hdr, &h_sig, &vk, &h_hdr.issuer_pk_digest).is_err());
        let mut bad_sig = h_sig; bad_sig[3] ^= 0x01;
        assert!(verify_p64_cartridge_manifest(&h_hdr, &bad_sig, &vk, &h_hdr.issuer_pk_digest).is_err());
        let mut bad_w = h_raw[SIGNED_P64_PREFIX_BYTES..].to_vec(); bad_w[0] ^= 0xFF;
        assert_ne!(sha256_bytes(&bad_w), h_hdr.cartridge_sha256);

        assert!(handle_pack_p64(&weights_path, &dir.path().join("f1.p64"), "128,256,512,1024", "Qwen4", "host-lora-stack", None, Some(&seed_hex)).is_err());
        assert!(handle_pack_p64(&weights_path, &dir.path().join("f2.p64"), "128,256,512,1024", "Qwen4", "host-lora-stack", Some(&zero_hex), Some(&seed_hex)).is_err());
        assert!(handle_pack_p64(&weights_path, &dir.path().join("f3.p64"), "512,256,128,1024", "Gemma4", "standalone", None, Some(&seed_hex)).is_err());
        assert!(handle_pack_p64(&weights_path, &dir.path().join("f4.p64"), "128,256,512,1024", "Qwen3.5", "behavioural-micro-model", None, Some("abcd")).is_err());
        assert!(handle_pack_p64(&weights_path, &dir.path().join("f5.p64"), "128,256,512,1025", "Qwen4", "standalone", None, Some(&seed_hex)).is_err());
        assert!(handle_pack_p64(&weights_path, &dir.path().join("f6.p64"), "128,256,512,1024", "qualiamicro-p64", "host-lora-stack", Some(&host_hex), Some(&seed_hex)).is_err());
        let empty = dir.path().join("empty.bin"); fs::write(&empty, &[]).unwrap();
        assert!(handle_pack_p64(&empty, &dir.path().join("f7.p64"), "0,0,0,0", "Qwen4", "standalone", None, Some(&seed_hex)).is_err());
        let (k_hex, r_hex, meta_out) = ("cd".repeat(32), "ef".repeat(32), dir.path().join("meta.p64"));
        handle_pack_p64_with_metadata(&weights_path, &meta_out, "128,256,512,1024", "Qwen4", "standalone", None, Some(&seed_hex), PackP64Metadata { knowledge_q42_sha256_hex: Some(&k_hex), rules_q42_sha256_hex: Some(&r_hex), forge_energy_mwh: Some(420) }).unwrap();
        let m_raw = fs::read(&meta_out).unwrap();
        let m_hdr = decode_p64_header_le(&read_arr::<P64_MANIFEST_HEADER_BYTES>(&m_raw[..P64_MANIFEST_HEADER_BYTES]));
        assert_eq!((m_hdr.cbor_ld_knowledge_q42_sha256, m_hdr.shacl_n3_rules_q42_sha256, m_hdr.forge_energy_mwh), ([0xCDu8; 32], [0xEFu8; 32], 420));
    }

    #[test]
    fn score_rollout_stdin_json_supports_forge_and_envelope() {
        let forge_ok = serde_json::json!({"domain_uri":"qualia://d/1","host_profile":"qwen4-35b-a3b","output_text":ROLLOUT_BODY,"maturity":"env:ComputedVerified","shacl_valid":true,"claims_human_attested":false,"u_p64":160,"u_q42":48}).to_string();
        let out: serde_json::Value = serde_json::from_str(&score_rollout_stdin_json_str(&forge_ok).unwrap()).unwrap();
        assert_eq!((out["schema"].as_str(), out["passed"].as_bool(), out["score_bps"].as_u64()), (Some(SCHEMA_SCORE_ROLLOUT), Some(true), Some(10_000)));
        let forge_bad = serde_json::json!({"domain_uri":"qualia://d/1","host_profile":"qwen4-35b-a3b","output_text":ROLLOUT_BODY,"maturity":"env:DraftScaffold","shacl_valid":true,"claims_human_attested":true,"u_p64":10,"u_q42":2}).to_string();
        let bad: serde_json::Value = serde_json::from_str(&score_rollout_stdin_json_str(&forge_bad).unwrap()).unwrap();
        assert_eq!((bad["abstention_ok"].as_bool(), bad["passed"].as_bool()), (Some(false), Some(false)));
        let env = serde_json::json!({"trunk_rules":{"max_ground_gap_mm":50},"domain_rules":{"out_of_evidence":0},"input":{"text":ROLLOUT_BODY}}).to_string();
        let env_out: serde_json::Value = serde_json::from_str(&score_rollout_stdin_json_str(&env).unwrap()).unwrap();
        assert_eq!((env_out["total_bps"].as_u64(), env_out["passed"].as_bool()), (Some(10_000), Some(true)));
    }
}
