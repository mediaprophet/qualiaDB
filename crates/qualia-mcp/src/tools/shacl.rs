//! MCP tools for SHACL Validation, Enumerated Identity, and Credential Gates.
//!
//! Migrated from legacy `mcp_stub_impls.rs` to dedicated library module.
//! Designed according to `AGENTS.md` §0-B (<500 lines).

use crate::types::{parse_quin_slice, parse_tool_args, McpSystemError};
use qualia_core_db::modalities::logic::infosphere_resolver::{
    InfosphereResolver, UtteranceContextFrame,
};
use qualia_core_db::modalities::logic::shacl_extensions::{
    credential_gates_target, degrade_violations, loci_for_shape, shapes_for_locus,
    validate_enumerated_identity, validate_enumerated_identity_firewall, CredentialGate,
    CryptoScheme, EisFirewallInput, EisFirewallVerdict, IdentifierBinding, IdentityValidation,
    OperationMode, ShaclSeverity, ShapeRoute, ShapeViolation, IRI_IDENTIFIES_VIA_INSTRUMENT,
    MAX_IDENTITY_BINDINGS, MAX_SHAPE_ROUTES,
};
use qualia_core_db::modalities::logic::v19_n3_runtime::V19N3Runtime;
use qualia_core_db::modalities::logic::v19_shex_validator::validate_hmc_chronicle_n3;
use qualia_core_db::shacl_compiler::{validate_shacl_property, ShaclConstraint, ShaclDatatype};
use qualia_core_db::verifiable_credential::Credential;
use qualia_core_db::NQuin;
use serde_json::{json, Value};

fn parse_crypto_scheme(s: &str) -> CryptoScheme {
    match s.to_ascii_lowercase().as_str() {
        "ed25519" => CryptoScheme::Ed25519,
        "mldsa65" | "ml-dsa-65" | "mldsa87" | "ml-dsa-87" | "mldsa" => CryptoScheme::MlDsa65,
        "blake3" | "blake3commitment" => CryptoScheme::Blake3Commitment,
        "x25519" => CryptoScheme::X25519,
        _ => CryptoScheme::Unknown,
    }
}

fn parse_shacl_severity(s: &str) -> ShaclSeverity {
    match s.to_ascii_lowercase().as_str() {
        "critical" => ShaclSeverity::Critical,
        "violation" => ShaclSeverity::Violation,
        "warning" => ShaclSeverity::Warning,
        _ => ShaclSeverity::Info,
    }
}

fn parse_shacl_constraints(v: &Value) -> Result<Vec<ShaclConstraint>, McpSystemError> {
    let arr = v
        .get("constraints")
        .and_then(Value::as_array)
        .ok_or(McpSystemError::InvalidParameters)?;
    let mut out = Vec::new();
    for item in arr {
        let kind = item
            .get("kind")
            .or_else(|| item.get("type"))
            .and_then(Value::as_str)
            .unwrap_or("");
        match kind {
            "datatype" | "Datatype" => {
                let dt = item
                    .get("datatype")
                    .and_then(Value::as_str)
                    .unwrap_or("xsd:string");
                let iri = format!("xsd:{dt}");
                if let Some(dt) = ShaclDatatype::from_iri_hash(qualia_core_db::q_hash(&iri)) {
                    out.push(ShaclConstraint::Datatype(dt));
                }
            }
            "minCount" | "MinCount" => {
                let n = item.get("value").and_then(|x| x.as_u64()).unwrap_or(1) as u32;
                out.push(ShaclConstraint::MinCount(n));
            }
            "maxCount" | "MaxCount" => {
                let n = item.get("value").and_then(|x| x.as_u64()).unwrap_or(1) as u32;
                out.push(ShaclConstraint::MaxCount(n));
            }
            "deonticObligate" => out.push(ShaclConstraint::DeonticObligate),
            "deonticPermit" => out.push(ShaclConstraint::DeonticPermit),
            "deonticForbid" => out.push(ShaclConstraint::DeonticForbid),
            "epistemicKnowledge" => {
                let min = item
                    .get("min_certainty")
                    .and_then(|x| x.as_u64())
                    .unwrap_or(128) as u8;
                out.push(ShaclConstraint::EpistemicKnowledge { min_certainty: min });
            }
            "commonKnowledge" => out.push(ShaclConstraint::CommonKnowledge),
            _ => {}
        }
    }
    Ok(out)
}

/// `validate_shacl` tool — executes property shape validation against target nodes and property paths.
pub fn validate_shacl(args: &[u8]) -> Result<String, McpSystemError> {
    let v = parse_tool_args(args)?;
    let quins = parse_quin_slice(&v, "quins")?;
    let target_subject = v.get("target_subject").and_then(|x| x.as_u64()).unwrap_or(0);
    let target_property = v.get("target_property").and_then(|x| x.as_u64()).unwrap_or(0);
    if target_subject == 0 || target_property == 0 {
        return Err(McpSystemError::InvalidParameters);
    }
    let constraints = parse_shacl_constraints(&v)?;
    let valid = validate_shacl_property(&quins, target_subject, target_property, &constraints);
    let response = json!({
        "valid": valid,
        "targetSubject": target_subject,
        "targetProperty": target_property,
        "constraintCount": constraints.len(),
    });
    serde_json::to_string(&response).map_err(|_| McpSystemError::ParseError)
}

fn has_eis_firewall_fields(v: &Value) -> bool {
    v.get("enforce_eis_firewall").and_then(Value::as_bool).unwrap_or(false)
        || v.get("entity_dataset_count").is_some()
        || v.get("entity_datasets").is_some()
        || v.get("fiduciary_id").is_some()
        || v.get("fiduciary_uri").is_some()
        || v.get("commercial_platform_owner").is_some()
        || v.get("owl_same_as_person").is_some()
        || v.get("relation_predicate").is_some()
}

fn eval_eis_firewall(v: &Value, bindings: &[IdentifierBinding], min_distinct: u16, min_attested: u16) -> Value {
    let entity_dataset_count = v
        .get("entity_dataset_count")
        .and_then(Value::as_u64)
        .map(|n| n.min(u16::MAX as u64) as u16)
        .or_else(|| {
            v.get("entity_datasets").and_then(Value::as_array).map(|a| {
                a.iter()
                    .filter(|item| item.as_str().is_some_and(|s| !s.trim().is_empty()))
                    .count()
                    .min(u16::MAX as usize) as u16
            })
        })
        .unwrap_or(0);

    let fiduciary_id = v
        .get("fiduciary_id")
        .and_then(Value::as_u64)
        .or_else(|| {
            v.get("fiduciary_uri")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(qualia_core_db::q_hash)
        });

    let has_commercial_platform_owner = match v.get("commercial_platform_owner") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.trim().is_empty(),
        _ => false,
    };

    let rel = v.get("relation_predicate").and_then(Value::as_str).map(str::trim);
    let asserts_owl_same_as_person = v
        .get("owl_same_as_person")
        .and_then(Value::as_bool)
        .unwrap_or(false)
        || rel.is_some_and(|r| r.contains("owl:sameAs") || r.contains("owl#sameAs"));
    let uses_identifies_via_instrument = match rel {
        None => true,
        Some(r) => r == "qrel:identifiesViaInstrument" || r == IRI_IDENTIFIES_VIA_INSTRUMENT,
    };

    let input = EisFirewallInput {
        bindings,
        entity_dataset_count,
        fiduciary_id,
        has_commercial_platform_owner,
        asserts_owl_same_as_person,
        uses_identifies_via_instrument,
    };
    match validate_enumerated_identity_firewall(&input, min_distinct, min_attested) {
        EisFirewallVerdict::Valid {
            distinct,
            attested,
            entity_datasets,
            fiduciary_id,
            aggregate_confidence,
        } => json!({
            "verdict": "valid",
            "distinct": distinct,
            "attested": attested,
            "entityDatasets": entity_datasets,
            "fiduciaryId": fiduciary_id,
            "aggregateConfidence": aggregate_confidence,
        }),
        EisFirewallVerdict::Underdetermined { distinct, attested } => json!({
            "verdict": "underdetermined",
            "distinct": distinct,
            "attested": attested,
            "reason": "EIS requires >= 2 distinct cryptographically attested IdentifierInstruments",
        }),
        EisFirewallVerdict::DefinitiveCollapse => json!({
            "verdict": "definitive_collapse",
            "reason": "a binding asserts certainty (confidence>=1.0); identity must stay a confidence-relation",
        }),
        verdict => {
            let reason = match verdict {
                EisFirewallVerdict::CommercialPlatformCapture => {
                    "qdb:commercialPlatformOwner claim is prohibited on EnumeratedIdentityState"
                }
                EisFirewallVerdict::OwlSameAsPersonCapture => {
                    "owl:sameAs capture assertion on living person or EIS is prohibited"
                }
                EisFirewallVerdict::MissingFiduciary => {
                    "webizen:InformaticsFiduciary stewardship is required for EnumeratedIdentityState"
                }
                EisFirewallVerdict::MissingEntityDataset => {
                    "at least one entity-centric dataset (qrel:bindsEntityCentricDataset) is required"
                }
                EisFirewallVerdict::InvalidInstrumentRelation => {
                    "IdentifierInstruments must bind strictly via qrel:identifiesViaInstrument"
                }
                _ => "EIS firewall violation",
            };
            json!({ "verdict": verdict.code(), "reason": reason })
        }
    }
}

/// `validate_enumerated_identity` tool — checks multi-identifier bindings and optional v1.9 4-way EIS firewall.
pub fn validate_enumerated_identity_tool(args: &[u8]) -> Result<String, McpSystemError> {
    let v = parse_tool_args(args)?;
    let arr = v
        .get("bindings")
        .and_then(Value::as_array)
        .ok_or(McpSystemError::InvalidParameters)?;
    let n = arr.len().min(MAX_IDENTITY_BINDINGS);
    let mut buf = [IdentifierBinding {
        identifier: 0,
        scheme: CryptoScheme::Unknown,
        attested: false,
        confidence: 0.0,
    }; MAX_IDENTITY_BINDINGS];
    for (i, b) in arr.iter().take(n).enumerate() {
        let identifier = b
            .get("identifier")
            .and_then(|x| {
                x.as_u64()
                    .or_else(|| x.as_str().map(qualia_core_db::q_hash))
            })
            .unwrap_or(0);
        buf[i] = IdentifierBinding {
            identifier,
            scheme: parse_crypto_scheme(b.get("scheme").and_then(Value::as_str).unwrap_or("unknown")),
            attested: b.get("attested").and_then(Value::as_bool).unwrap_or(false),
            confidence: b.get("confidence").and_then(Value::as_f64).unwrap_or(0.0) as f32,
        };
    }
    let min_distinct = v.get("min_distinct").and_then(|x| x.as_u64()).unwrap_or(2) as u16;
    let min_attested = v.get("min_attested").and_then(|x| x.as_u64()).unwrap_or(1) as u16;

    let response = if has_eis_firewall_fields(&v) {
        eval_eis_firewall(&v, &buf[..n], min_distinct, min_attested)
    } else {
        match validate_enumerated_identity(&buf[..n], min_distinct, min_attested) {
            IdentityValidation::Valid {
                distinct,
                attested,
                aggregate_confidence,
            } => json!({
                "verdict": "valid", "distinct": distinct, "attested": attested,
                "aggregateConfidence": aggregate_confidence,
            }),
            IdentityValidation::Underdetermined { distinct, attested } => json!({
                "verdict": "underdetermined", "distinct": distinct, "attested": attested,
            }),
            IdentityValidation::DefinitiveCollapse => json!({
                "verdict": "definitive_collapse",
                "reason": "a binding asserts certainty (confidence>=1.0); identity must stay a confidence-relation",
            }),
        }
    };
    serde_json::to_string(&response).map_err(|_| McpSystemError::ParseError)
}

/// `shacl_credential_gate` tool — verifies if a verifiable credential (VC) unlocks a SHACL shape target.
pub fn shacl_credential_gate(args: &[u8]) -> Result<String, McpSystemError> {
    let v = parse_tool_args(args)?;
    let focus_node = v.get("focus_node").and_then(|x| x.as_u64()).unwrap_or(0);
    let g = v.get("gate").ok_or(McpSystemError::InvalidParameters)?;
    let gate = CredentialGate {
        shape: g.get("shape").and_then(|x| x.as_u64()).unwrap_or(0),
        required_claim_predicate: g.get("required_claim_predicate").and_then(|x| x.as_u64()).unwrap_or(0),
        required_claim_object: g.get("required_claim_object").and_then(|x| x.as_u64()).unwrap_or(0),
        accepted_issuer: g.get("accepted_issuer").and_then(|x| x.as_u64()).unwrap_or(0),
    };
    let c = v.get("credential").ok_or(McpSystemError::InvalidParameters)?;
    let mut claims = Vec::new();
    if let Some(items) = c.get("claims").and_then(Value::as_array) {
        for q in items {
            claims.push(NQuin {
                subject: q.get("s").and_then(|x| x.as_u64()).unwrap_or(0),
                predicate: q.get("p").and_then(|x| x.as_u64()).unwrap_or(0),
                object: q.get("o").and_then(|x| x.as_u64()).unwrap_or(0),
                context: 0,
                metadata: 0,
                parity: 0,
            });
        }
    }
    let vc = Credential {
        issuer: c.get("issuer").and_then(|x| x.as_u64()).unwrap_or(0),
        subject: c.get("subject").and_then(|x| x.as_u64()).unwrap_or(0),
        issued_at: c.get("issued_at").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        valid_until: c.get("valid_until").and_then(|x| x.as_u64()).unwrap_or(0) as u32,
        claims,
    };
    let applies = credential_gates_target(&gate, focus_node, &vc);
    let response = json!({ "applies": applies, "focusNode": focus_node, "shape": gate.shape });
    serde_json::to_string(&response).map_err(|_| McpSystemError::ParseError)
}

/// `shacl_degrade_violations` tool — gracefully degrades SHACL constraint violations during off-grid operation.
pub fn shacl_degrade_violations(args: &[u8]) -> Result<String, McpSystemError> {
    const MAX_V: usize = 256;
    let v = parse_tool_args(args)?;
    let arr = v
        .get("violations")
        .and_then(Value::as_array)
        .ok_or(McpSystemError::InvalidParameters)?;
    let n = arr.len().min(MAX_V);
    let mut buf = [ShapeViolation {
        shape: 0,
        focus_node: 0,
        severity: ShaclSeverity::Info,
    }; MAX_V];
    for (i, x) in arr.iter().take(n).enumerate() {
        buf[i] = ShapeViolation {
            shape: x.get("shape").and_then(|k| k.as_u64()).unwrap_or(0),
            focus_node: x.get("focus_node").and_then(|k| k.as_u64()).unwrap_or(0),
            severity: parse_shacl_severity(x.get("severity").and_then(Value::as_str).unwrap_or("info")),
        };
    }
    let mode = if v.get("mode").and_then(Value::as_str).unwrap_or("online").eq_ignore_ascii_case("offgrid") {
        OperationMode::OffGrid
    } else {
        OperationMode::Online
    };
    let mut out = buf;
    let outcome = degrade_violations(&buf[..n], mode, &mut out[..n]);
    let response = json!({
        "blocking": outcome.blocking,
        "degraded": outcome.degraded,
        "subgraphUsable": outcome.subgraph_usable,
    });
    serde_json::to_string(&response).map_err(|_| McpSystemError::ParseError)
}

/// `shacl_route` tool — decentralized topological routing of shapes to loci and vice versa.
pub fn shacl_route(args: &[u8]) -> Result<String, McpSystemError> {
    let v = parse_tool_args(args)?;
    let arr = v
        .get("routes")
        .and_then(Value::as_array)
        .ok_or(McpSystemError::InvalidParameters)?;
    let n = arr.len().min(MAX_SHAPE_ROUTES);
    let mut routes = [ShapeRoute { shape: 0, locus: 0 }; MAX_SHAPE_ROUTES];
    for (i, r) in arr.iter().take(n).enumerate() {
        routes[i] = ShapeRoute {
            shape: r.get("shape").and_then(|k| k.as_u64()).unwrap_or(0),
            locus: r.get("locus").and_then(|k| k.as_u64()).unwrap_or(0),
        };
    }
    let mut out = [0u64; MAX_SHAPE_ROUTES];
    let response = if let Some(locus) = v.get("query_locus").and_then(Value::as_u64) {
        let k = shapes_for_locus(&routes[..n], locus, &mut out);
        json!({ "queryLocus": locus, "shapes": out[..k].to_vec() })
    } else if let Some(shape) = v.get("query_shape").and_then(Value::as_u64) {
        let k = loci_for_shape(&routes[..n], shape, &mut out);
        json!({ "queryShape": shape, "loci": out[..k].to_vec() })
    } else {
        return Err(McpSystemError::InvalidParameters);
    };
    serde_json::to_string(&response).map_err(|_| McpSystemError::ParseError)
}

/// `v19_eval_n3_rules` tool — evaluates all 11 QualiaDB v1.9 N3Logic rules over input N3 facts.
pub fn v19_eval_n3_rules(args: &[u8]) -> Result<String, McpSystemError> {
    let v = parse_tool_args(args)?;
    let data_n3 = v
        .get("data_n3")
        .and_then(Value::as_str)
        .ok_or(McpSystemError::InvalidParameters)?;
    let include_uplift = v
        .get("include_legacy_uplift_lexicon")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let runtime = V19N3Runtime::load_canonical().map_err(|_| McpSystemError::ParseError)?;
    let report = runtime
        .evaluate_n3(data_n3, include_uplift)
        .map_err(|_| McpSystemError::ParseError)?;
    serde_json::to_string(&report).map_err(|_| McpSystemError::ParseError)
}

/// `v19_validate_shex_chronicle` tool — validates an `.hmc` Chronicle N3 graph against `v19-containers.shex`.
pub fn v19_validate_shex_chronicle(args: &[u8]) -> Result<String, McpSystemError> {
    let v = parse_tool_args(args)?;
    let data_n3 = v
        .get("data_n3")
        .and_then(Value::as_str)
        .ok_or(McpSystemError::InvalidParameters)?;
    let report = validate_hmc_chronicle_n3(data_n3).map_err(|_| McpSystemError::ParseError)?;
    serde_json::to_string(&report).map_err(|_| McpSystemError::ParseError)
}

/// `v19_resolve_infosphere` tool — resolves `UtteranceContextFrame`, `LexicalFossilization`,
/// `JurisdictionalLayer`, or `HolisticPraxisConcept` against the v1.9 Infosphere lexicon.
pub fn v19_resolve_infosphere(args: &[u8]) -> Result<String, McpSystemError> {
    let v = parse_tool_args(args)?;
    let mode = v
        .get("mode")
        .and_then(Value::as_str)
        .ok_or(McpSystemError::InvalidParameters)?;
    let mut resolver =
        InfosphereResolver::with_v19_defaults().map_err(|_| McpSystemError::ParseError)?;
    if let Some(extra_n3) = v.get("extra_n3").and_then(Value::as_str) {
        resolver
            .ingest_n3(extra_n3)
            .map_err(|_| McpSystemError::ParseError)?;
    }

    let response = match mode.to_ascii_lowercase().as_str() {
        "utterance" => {
            let token = v
                .get("token")
                .and_then(Value::as_str)
                .ok_or(McpSystemError::InvalidParameters)?;
            let frame = UtteranceContextFrame {
                orthographic_token: token.to_string(),
                language_tag: v.get("language_tag").and_then(Value::as_str).map(str::to_string),
                temporal_epoch: v.get("temporal_epoch").and_then(Value::as_str).map(str::to_string),
                medium_class: v.get("medium_class").and_then(Value::as_str).map(str::to_string),
                geographic_locus: v.get("geographic_locus").and_then(Value::as_str).map(str::to_string),
                genealogical_vernacular: v
                    .get("genealogical_vernacular")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            };
            json!({ "mode": "utterance", "senses": resolver.resolve_utterance(&frame) })
        }
        "fossilization" => {
            let query = v.get("query").and_then(Value::as_str).unwrap_or("");
            json!({ "mode": "fossilization", "fossilizations": resolver.resolve_fossilization(query) })
        }
        "jurisdiction" => {
            let filter = v.get("filter").and_then(Value::as_str);
            json!({ "mode": "jurisdiction", "layers": resolver.resolve_jurisdictional_layers(filter) })
        }
        "praxis" => {
            let query = v.get("query").and_then(Value::as_str).unwrap_or("");
            json!({ "mode": "praxis", "concepts": resolver.resolve_holistic_praxis(query) })
        }
        _ => return Err(McpSystemError::InvalidParameters),
    };
    serde_json::to_string(&response).map_err(|_| McpSystemError::ParseError)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call_eis(v: Value) -> Value {
        let bytes = serde_json::to_vec(&v).unwrap();
        let out = validate_enumerated_identity_tool(&bytes).unwrap();
        serde_json::from_str(&out).unwrap()
    }

    #[test]
    fn eis_tool_valid_and_legacy_modes() {
        let legacy = call_eis(json!({
            "bindings": [
                {"identifier": 101, "scheme": "ed25519", "attested": true, "confidence": 0.6},
                {"identifier": 202, "scheme": "ml-dsa-65", "attested": true, "confidence": 0.7}
            ],
            "min_distinct": 2,
            "min_attested": 2
        }));
        assert_eq!(legacy["verdict"], "valid");

        let valid_eis = call_eis(json!({
            "bindings": [
                {"identifier": "did:qi:a", "scheme": "ed25519", "attested": true, "confidence": 0.6},
                {"identifier": "did:qi:b", "scheme": "ml-dsa-87", "attested": true, "confidence": 0.75}
            ],
            "entity_datasets": ["sanctuary://vault/family.q42"],
            "fiduciary_uri": "did:qi:webizen-fiduciary",
            "relation_predicate": "qrel:identifiesViaInstrument"
        }));
        assert_eq!(valid_eis["verdict"], "valid");
        assert_eq!(valid_eis["entityDatasets"], 1);
    }

    #[test]
    fn eis_tool_rejects_underdetermined_and_definitive_collapse() {
        let under = call_eis(json!({
            "bindings": [
                {"identifier": 1, "scheme": "ed25519", "attested": true, "confidence": 0.6}
            ],
            "entity_dataset_count": 1,
            "fiduciary_id": 77
        }));
        assert_eq!(under["verdict"], "underdetermined");

        let collapse = call_eis(json!({
            "bindings": [
                {"identifier": 1, "scheme": "ed25519", "attested": true, "confidence": 0.6},
                {"identifier": 2, "scheme": "ml-dsa-65", "attested": true, "confidence": 1.0}
            ],
            "entity_dataset_count": 1,
            "fiduciary_id": 77
        }));
        assert_eq!(collapse["verdict"], "definitive_collapse");
    }

    #[test]
    fn eis_tool_rejects_commercial_owner_owl_same_as_missing_fiduciary_and_relation() {
        let base_bindings = json!([
            {"identifier": 1, "scheme": "ed25519", "attested": true, "confidence": 0.6},
            {"identifier": 2, "scheme": "ml-dsa-65", "attested": true, "confidence": 0.7}
        ]);

        let commercial = call_eis(json!({
            "bindings": base_bindings,
            "entity_dataset_count": 1,
            "fiduciary_id": 77,
            "commercial_platform_owner": "corp:platform"
        }));
        assert_eq!(commercial["verdict"], "commercial_platform_capture");

        let same_as = call_eis(json!({
            "bindings": base_bindings,
            "entity_dataset_count": 1,
            "fiduciary_id": 77,
            "owl_same_as_person": true
        }));
        assert_eq!(same_as["verdict"], "owl_same_as_person_capture");

        let missing_fid = call_eis(json!({
            "bindings": base_bindings,
            "entity_dataset_count": 1,
            "enforce_eis_firewall": true
        }));
        assert_eq!(missing_fid["verdict"], "missing_fiduciary");

        let missing_ds = call_eis(json!({
            "bindings": base_bindings,
            "fiduciary_id": 77,
            "enforce_eis_firewall": true
        }));
        assert_eq!(missing_ds["verdict"], "missing_entity_dataset");

        let bad_rel = call_eis(json!({
            "bindings": base_bindings,
            "entity_dataset_count": 1,
            "fiduciary_id": 77,
            "relation_predicate": "ex:ownsPerson"
        }));
        assert_eq!(bad_rel["verdict"], "invalid_instrument_relation");
    }

    #[test]
    fn v19_mcp_tools_evaluate_n3_shex_and_infosphere() {
        let n3_req = serde_json::to_vec(&json!({
            "data_n3": ":lens a qdb:SpatialLens . :req a synth:SynthesisRequest ; synth:rawRequestedType \"3D asset\" ."
        }))
        .unwrap();
        let n3_res: Value = serde_json::from_str(&v19_eval_n3_rules(&n3_req).unwrap()).unwrap();
        assert_eq!(n3_res["rules_loaded"], 11);
        let fired = n3_res["fired_rules"].as_array().unwrap();
        assert!(fired.iter().any(|r| r == "v19_rule_4"));
        assert!(fired.iter().any(|r| r == "v19_rule_5"));

        let shex_req = serde_json::to_vec(&json!({
            "data_n3": ":w a qdb:CausalTemporalWeave ; qdb:nquinHypergraph :g1 ."
        }))
        .unwrap();
        let shex_res: Value =
            serde_json::from_str(&v19_validate_shex_chronicle(&shex_req).unwrap()).unwrap();
        assert_eq!(shex_res["conforms"], true);
        assert_eq!(shex_res["weaves_checked"], 1);

        let info_req = serde_json::to_vec(&json!({
            "mode": "utterance",
            "token": "air",
            "language_tag": "id"
        }))
        .unwrap();
        let info_res: Value =
            serde_json::from_str(&v19_resolve_infosphere(&info_req).unwrap()).unwrap();
        assert_eq!(
            info_res["senses"][0]["iri"],
            "qctx:Sense_Air_IndonesianWater"
        );

        let praxis_req = serde_json::to_vec(&json!({
            "mode": "praxis",
            "query": "jikiringi"
        }))
        .unwrap();
        let praxis_res: Value =
            serde_json::from_str(&v19_resolve_infosphere(&praxis_req).unwrap()).unwrap();
        assert_eq!(
            praxis_res["concepts"][0]["iri"],
            "poiesis:Praxis_AustralianSoapTreeCleanser"
        );
    }
}
